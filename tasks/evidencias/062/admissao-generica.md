# AET-062 · Instalação por perfil e identidade

Investigação e plano de 20/12/2026, campanha Pós-M06, revisão f400fb92 com integração G12.4bg/bh em andamento. O mantenedor pediu generalizar a instalação de APKs externos. A AET-062 permanece aberta. A execução integrada ocorre nas etapas D/F do ADR 085. A etapa C admite implementação, análise estática e controles unitários.

## Comportamento existente

Fluxo reconstruído pela leitura do código e da documentação, em macOS ARM64 com perfil Android 15/API 35.

| Operação | Dono e caminho | Dependência ou limite |
|---|---|---|
| Entrada CLI | `src/interfaces/cli/mod.rs`, `visual` | Ocupa o mesmo caminho para os três regimes. `install --check` chama `check_visual_source`; `install` chama `install_visual`; `run` escolhe o regime e a origem. |
| Resolução | `core/app/activity/visual.rs`, `named`, `source`, `list_apps`, `resolve_visual` | Nome, digest e identidade vêm de `AdmittedApp`; a leitura exige arquivo regular, no máximo 16 MiB e digest conhecido. O comando de verificação atual só consulta esse registro. |
| Identidade | `subsystems/android/admission.rs`, `AdmittedApp::all/from_digest/tag` | Registro incorporado em compilação de fixtures e linhas revisadas. A posição cabe em u8, conjunto limitado a 64. Uma linha identifica digest, arquivo, certificado, pacote, versão, launcher, SDK. |
| Inventário e diagnóstico | `android/package/inspection.rs`, `manifest.rs`, `core/app/doctor.rs` | ZIP validado antes de extração, DEX e AXML, bibliotecas por ABI. Limite 256 MiB de entrada e de soma extraída; DEX/biblioteca até 64 MiB e manifesto 4 MiB. Doctor verifica também cabeçalhos ELF ARM64 com páginas de 16 KiB. A inspeção indica dependências declaradas; símbolos, classes e serviços requerem evidência em execução. |
| Assinatura | `interfaces/cli/inspect/signature.rs`, `VerifyApk.java`, AET-073 | SDK 36.1.0 local fixado por digest do apksig. Verificação da API 35, esquemas v2/v3, digest do APK e certificados/linhagem. Hoje é saída textual de diagnóstico independente do Core. A linha revisada da admissão fixa os resultados obtidos fora do runtime. |
| Perfil visual | `core/app/activity/catalog.rs`, `admit` | Conferência do inventário com a identidade e o primeiro MAIN/LAUNCHER habilitado, alias com alvo declarado, sem sharedUserId e sem processo além do principal. Código nativo exige ARM64. O manifesto pode conter outros contratos que só serão admitidos por capacidade demonstrada. |
| Instalação | `visual::create`, `install_temporary`, `package_cache::stage_code/publish_initial`, `package::settings::initial::Product` | Reserva a raiz privada, publica cópia do APK, volume, código e inventário. SystemServer instala pelo caminho original de provisionamento; QuickCore já possui preparação nativa da instalação descartável. `installd::DataRequest` e recibo de instalação ligam os dados ao UID e ambiente. |
| Publicação | `catalog::Entry::resolve`, `visual_request::verified_code` | `launcher-v1` é publicado por último após instalação comprometida. Ligação com identidade do diretório/volume, inode e digest. A lista e a resolução públicas ainda dependem dos registros compilados. |
| Lançamento | `visual_request::VisualRequest/InstalledCode`, `app_worker::WorkerSpec`, `regime::quickcore`, `zygote.rs`, `binder::FixturePrincipal`, `install_receipt.rs` | A mesma identidade chega aos domínios Binder, à especialização, recibos, caminhos, configuração de compatibilidade e autorização de memória executável. O adaptador de referência em `tools/android_session/session.py` também cruza o registro. Uma linha dinâmica persistida sozinha não estabelece essa cadeia. |
| Confinamento | `app_worker::profile/hosted_base`, `platforms/macos/confinement.rs` e AET-149 | Perfil composto pelo Core, aplicação no worker antes do linker, escrita nos dados privados do app, concessões e negações já verificadas. A evidência deve acompanhar a generalização de identidade, inclusive armazenamento temporário e persistente. |

### Fatos e precedentes

A AET-149 registra a aprovação do caminho confinado com fixtures e a Calculator, com controles negativos originados no código nativo do convidado. A AET-118 registrou instalações recusadas antes de qualquer ambiente novo para artefatos sem linha revisada. A AET-073 aprovou 38/38 verificações de assinatura em 16/12, com SDK fixado e controles de APK sem assinatura, assinatura somente v1, adulteração e identidades incompatíveis. Referências em [AET-073](../073-assinatura.md), [AET-149](../../149-confinamento-hospedado.md) e [matriz AET-118](../118/matrix.md). A [AET-154](../154/catalogo.md) verificou versões e assinantes de cinco APKs em 20/12. F-Droid declara target 37 e mais componentes; Fossify Music Player declara áudio e serviço de reprodução; Music.apk da referência é um cliente por intenção de áudio sem launcher. O inventário não demonstra compatibilidade funcional desses apps.

AET-062 exige ao mesmo tempo integridade, diagnóstico de incompatibilidade, restrições do host e documentação do perfil. ADRs 009/010 permitem guardar pacotes externos e manter a execução bloqueada até a admissão. ADRs 076/079 exigem isolamento efetivo, ADR 085 mantém autoridade por operação e os três regimes. Solicitação do mantenedor autoriza ampliar a instalação por perfil. A ampliação por identidade não implica autorização automática para qualquer execução.

## Plano de implementação em dependência

### 1. Preflight autenticado e reutilizável (C, recorte aprovado)

Manter a semântica e os códigos de saída de `install --check` (perfil compilado), `install`, `run`, `doctor` e `inspect --signature`. Introduzir `install --preflight <apk>` com leitura de arquivo regular limitada, reaproveitamento do inventário/ELF de Doctor e do verificador apksig em API 35 com resultado tipado. O novo comando identifica se o APK satisfaz as condições estáticas do perfil visual atual e distingue a admissão existente. Ele não cria ambiente, toca CE/DE, concede execução nem altera o registro. O preflight separado preserva as recusas que a matriz AET-118 utiliza para `--check`.

- `subsystems/android/package/signature.rs`: identidade comprovada, esquema, certificados, linhagem e digest; parse estrito da resposta do verificador. Mesmos bytes usados para assinatura e inventário. Preservar recusas v1, erro de assinatura e erros de ferramenta.
- `core/app/doctor.rs`: extrair a variante interna sobre bytes (inventário e controles), mantendo a API e saída pública originais.
- `core/app/admission_check.rs`: compor verificação estática e criptográfica sem concessão. Perfil visual comum ao catálogo, recusa de nomes/identidades/SDK não representáveis, limites de tamanho/ABI/ELF, launcher e componentes. Um único signatário no recorte inicial, plataforma API 35. Linhagem observada não autoriza atualização. Resposta autenticada apenas se digest coincide integralmente.
- `core/app/activity/catalog.rs` e módulo `android/admission.rs`: fatorar somente a regra comum de launcher/processo/ABI, preservando as recusas atuais. APIs e tipos pequenos. O comando novo expõe condições fora da compilação; a existência de assinatura, inclusive autossinada, não estabelece aprovação de execução.
- CLI apresenta resultado verificado, causas de incompatibilidade, ou indisponibilidade do verificador. Ausência do SDK é erro de host, sem tratamento como aprovação.

A ferramenta local permanece a verificação de assinatura AET-073 já fixada. Para incorporá-la à autorização de instalação futura, ligar também a identidade da ferramenta e sua configuração ao mecanismo de integridade do runtime. AET-062 continua pendente.

### 2. Instalação autenticada persistente com execução pendente

Após o instrumento, reutilizar volume, reserva, publicação privada e autoridade de pacote. Proposta para a próxima implementação, condicionada à adaptação dos donos que recebem identidade.

- Tratar o resultado de inspeção e assinatura como o contrato da identidade instalada. Derivar nomes de destino de identificadores validados. Recusar colisões com o namespace do runtime, componentes de plataforma, outra identidade instalada e conflito entre nomes que o sistema de arquivos considera iguais. Nunca aceitar o nome do arquivo como autoridade.
- Guardar os bytes autenticados sem modificações no próprio ambiente; revalidar digest/identidade sob a reserva antes de provisionar. Vincular o registro à geração, à identidade do volume e ao contrato de plataforma. Publicar estado único somente quando o estado Android e o recibo estiverem comprometidos. Usar o proprietário existente do índice. Instalação interrompida continua incompleta, sem estado de execução.
- A CLI diferencia instalação efetiva, análise/guarda pendente e execução admitida. Uma cópia de APK guardada não equivale à instalação Android. O procedimento convencional verifica antes de atualizar. Atualização, splits, rotação de certificado, downgrade e apps que exijam mais processos pedem seus contratos próprios e ficam recusados enquanto o perfil não os representar. Não criar segunda autoridade de pacotes.
- O modo sem SystemServer usa o mesmo proprietário de `package_cache`, `Product::files`, installd e `publish_initial`; separar aquisição de dados de aquisição gráfica. O comando explícito do mantenedor autoriza a operação de instalação, de acordo com a política da AET-083.

### 3. Identidade de sessão e admissão de execução

Migrar o identificador de linha compilada para uma identidade selecionada pelo Core. A tabela histórica fica como pin de fixtures e referências, inclusive suas tags atuais. Evitar uma tabela mutável global ou carregada pelo convidado. A seleção por ambiente tem digest, certificado, pacote, versão, launcher, SDK, UID e geração, com transporte nos canais privados de composição já existentes. A credencial efetiva continua vinculada aos recursos e ao domínio Binder.

Proprietários: visual_request, package_cache, app_worker, install_receipt, zygote/requisição de especialização e política/transportes Binder, estado dos pacotes, installd, mapeamento ELF e projeções gráficas. No controle SystemServer, ajustar o adaptador a consumir a mesma identidade conferida pelo Core; não inferir aprovação de dados fornecidos pelo próprio convidado. A reabertura após restart, revogação e reconstrução do volume seguem AET-171 e as garantias do QGK. Explicitamente manter validação do perfil, autorização antes de iniciar worker, o host deny-by-default e ausência de fallback. Custo de identidade e de hashing pertence à instalação/verificação da geração, sem registro ou intermediário em caminho frequente.

## Matriz e controles

| Critério | Controles locais C | Validação posterior D/F |
|---|---|---|
| Identidade e assinatura | Resposta apksig válida v2/v3/v3.1, digest divergente, múltiplos signatários, esquema desconhecido, campo/linha duplicado, saída truncada, ferramenta ausente. Preservar os casos existentes. | Fixture própria com assinatura de teste e controle Android; atualização válida e conflitos de identidade quando a operação estiver implementada. |
| Perfil e limites | ZIP/AXML/DEX inválidos, entrada regular limitada, launcher ausente ou alias inconsistente, processo secundário, sharedUserId, ABI sem ARM64, ELF incompatível, identidade reservada. A variação do nome externo não altera as verificações. | APK próprio do perfil compatível instalado, instalado sem lançamento, outro pacote/certificado recusado, diagnóstico para contrato não implementado. |
| Estado/isolamento | Registro vinculado e validação sob reserva; ausência de escrita no preflight e preservação das recusas de `--check`. | Interrupção antes da publicação, substituição/alteração de artefato, colisões, reabertura AET-171. Confinamento efetivo positivo e negativo AET-149 com identidades diferentes, sem conceder acesso a outros ambientes e sem início do worker para recusas. |
| Compatibilidade e regimes | Nada executado em C. | Provas por consumidor nos três regimes, sem inferir paridade por mero exit 0. Calculator, Notes/OpenCalc, clientes de áudio e F-Droid progressivamente conforme AET-154. Controle de contratos de instalação, de recursos e do ciclo de vida, ADR 084 e regressão conforme plano do lote. |

### Riscos e reversão

A interação entre identidade, selo de instalação e autoridade é a dependência crítica. A abertura por uma identidade de disco não verificada não está no plano. Preservar registros antigos sem inferir nova autorização. A recusa estática do perfil visual é mais restrita que a instalação Android em geral; estender apenas após representar o contrato. Falhas de assinatura, colisão ou divergência de estado impedem publicação/execução. Não trocar as negações do host para aceitar um APK. O comando novo pode ser removido sem alterar os registros instalados, e os recortes de identidade e armazenamento devem ser reversíveis em uma sessão nova por versão de esquema, conservando dados da instalação anterior.

No momento, implementável de forma independente na etapa C está o recorte 1. A adaptação dos donos de identidade e do armazenamento nos recortes 2 e 3 exige coordenar as áreas da AET-169 ainda em integração. A execução externa ampla só entra após a matriz de isolamento com identidade e estado efetivos. Os três critérios oficiais da AET-062 ficam abertos.
