# AET-062 · Pré-requisitos de vínculo QuickCore, recorte 3C

Implementação local após build 92. [Plano e investigação](contratos-vinculo-plano.md). Nenhuma alteração na concessão de sessão, Binder, zygote, worker, display, confinamento ou dono efetivo de permissões.

## Implementação em validação local

- Depois da reautenticação do recibo 3A/3B e seleção vinculada da origem imutável de Settings, o diagnóstico `install --verify` avalia as projeções puras de launcher, provider de vínculo, propriedades do produto (low-RAM e densidade), mudanças de compatibilidade SDK e escala suportada (`visual/binding_check.rs`). Reutiliza `app_info::launcher_info`, `app_info::binding_provider`, `configuration::low_ram`, `CompatibilityInfo::for_device` e `system_profile::compat_changes`. Preserva a comparação de pacote, UID e launcher da identidade selecionada. Agrega lacunas independentes de produtor, sem construir Activity, Intent de lançamento, DisplayConfiguration ou credencial de worker. Ao terminar, reconfere receipt, estado, código, owner/inodes e origem de Settings sob a reserva. Retorno positivo continua declarando admissão de execução pendente.
- A comparação de permissões extrai a mesma composição de `settings::initial::scan` para `image_permissions`, usada tanto pelo instalador existente (sem mudança de ordem ou semântica) quanto pelo diagnóstico frio. Reconstrói, a partir da imagem fixada, a projeção integral de definições da instalação, incluindo demais pacotes em ordem de scan. Produz separadamente a mesma projeção que `regime::quickcore` hoje usa (framework + manifesto, com regras low-RAM do produto). Compara nomes/flags/filtros/split, definição com dono/proteção e resposta de `Permissions::check` para o UID próprio em ambas as projeções. Se nenhuma permissão for solicitada nos dois lados, dispensa a leitura da imagem integral. Divergência ou falta de suporte gera diagnóstico explícito, sem alterar concessões ou fornecer registro de permissões ao worker. Não inventa equivalência quando o nome é desconhecido por apenas um dos donos.
- `--verify` continua sendo verificação da instalação parada. Um launcher/provider/compatibilidade/permissão não modelada pode reprovar os pré-requisitos de vínculo QuickCore sem invalidar a instalação persistente ou torná-la executável. `--preflight`, `--check`, `list`, `run`, `resolve` mantêm seus papéis. O diagnóstico não determina os serviços que um APK efetivamente requisitará, nem substitui as provas dos consumidores e dos regimes.

## Controles preparados

| Controle | Resultado esperado |
|---|---|
| `permission_comparison_preserves_denials_and_detects_missing_image_owner` | Definição normal de um pacote da imagem ausente do registro runtime produz divergência nomeada; registro idêntico passa; nome desconhecido continua negado. Nenhuma alteração em `Permissions`. |
| `launcher_and_provider_checks_use_the_existing_manifest_contract` | Manifesto próprio Counter com launcher esperado e provider de vínculo modelados passa; launcher diferente e provider múltiplo são recusados pelos produtores. |
| [binding_cases.py](binding_cases.py), identidade AETP2 retida | Reautenticação e pré-requisitos do APK próprio anterior passam, instalação intacta e pendente. |
| Fixture própria positiva, permissão VIBRATE | Instalação persistente e diagnóstico passam; compara projeções de permissão da imagem e runtime com solicitação real, sem lançar worker. |
| Fixture deliberadamente incompatível | APK próprio instalado e parado, declaração de orientação fora do perfil de launcher e dois providers explícitos. Verificação 3 com ambas as recusas independentes; VIBRATE não gera divergência. Snapshot preservado, resolve recusado, lista permanece pendente. |

A geração dessas fixtures reutiliza o builder do APK próprio de AET-062. Os providers da negativa são declarações de controle sem execução; não ajustar manifestação inválida para obter aprovação. A sequência não tenta lançar o app. As provas agrupadas e de CLI são registradas abaixo.

## Dependências subsequentes

A comparação de permissões solicitadas é uma avaliação estática seletiva do mesmo perfil, não uma mudança do registro real de execução. Se houver divergência, o consumidor e o dono que a produz exigem correção/prova em AET-169 antes da concessão. Operações de permissões runtime, serviços, recursos, Activity lifecycle, isolamento host e igualdade por geração/identidade continuam na matriz de sessão e nos três regimes. A próxima etapa precisa concretizar o transporte de identidade sob autorização do Core, coordenando os consumidores `FixturePrincipal`, `Domain`, Zygote, driver e adaptador, mantendo admissão fechada até as provas. [Investigação](identidade-sessao-investigacao.md).

## Build 93 · Contratos estáticos de vínculo em fixtures próprias

Revisão `09155660`, CLI `0.10.16`, SHA-256 `f247e647cbed5003edb8fbe449ab22848309de764c9ead852bfa6e7451bfc81a`, Darwin 27 ARM64, JDK 25, SDK Build Tools 36.1.0. `binding_cases.py` via evidence-run com umask restaurado. Lote `20261221-023554-a7ed66860f`, registro `233554.D5oyeXiI`, **8/8**, exit 0.

- AETP2 anterior reautenticou com o mesmo volume, bytes e estado parado.
- A fixture própria positiva com `android.permission.VIBRATE` foi instalada e reautenticada, com projeções ordenadas de permissões de ambos os modelos equivalentes para sua solicitação, launcher/provider/compatibilidade conferidos, sem iniciar app.
- A fixture negativa com atributo de orientação não modelado e dois providers instalou (execução pendente). `--verify` retornou 3 com ambos os diagnósticos independentes: `provider: requires a single simple provider` e `launcher: unknown or duplicate launcher attribute`; comparação de permissões sem divergência. O estado e os bytes permaneceram iguais e `list` continua mostrando pendência, com `resolve` e `--check` recusados.

A prova é local, sem execução convidada. Os logs completos de cada subcomando permanecem no lote com retenção normal. As instalações próprias ficam privadas, sem lançamento.

## Build 93 · Instalação de APKs externos pinados do catálogo

[catalog_installation.py](catalog_installation.py) foi executado após a fixture, sob autorização do mantenedor, sem abrir os APKs. Lote `20261221-023606-8cfdafca6a`, evidence-run `233606.hGCc45mK`, exit 1. Resultado **4/8 aprovados, 2 falhas de contrato, 2 dependentes bloqueados**. Entradas comparadas aos hashes e assinantes [AET-154](../154/catalogo.md).

| App | Preflight | Install | Lista/check/resolve | Verify |
|---|---|---|---|---|
| Fossify Notes 1.7.0 | 0, v2, digest/certificado pinados, perfil estático compatível | **0, instalado inativo** | 0, pendente; check/resolve 3 | 3, `launcher: unknown or duplicate launcher attribute` |
| OpenCalc 3.2.0 | 0, v3, digest/certificado pinados, perfil estático compatível | 3, `application property, process declaration or library`; nenhuma instalação final | Bloqueado (dependente da instalação) | Bloqueado |

O volume `target/differential/installed-org.fossify.notes` foi preservado para a próxima investigação, a partir de pacote pinado, com base.apk/CE/DE/owner conferidos e sem `launcher-v1`. OpenCalc preserva o mesmo APK de origem. Nenhuma execução externa nova foi feita. Os dois resultados de falha não foram reclassificados como aprovação.

### Primeira causa de cada recusa

`aapt2 dump xmltree --file AndroidManifest.xml` no APK pinado OpenCalc (evidence-run `233631.KvSpSMSy`, exit 0) evidencia dois `uses-library` na aplicação: `androidx.window.extensions` e `androidx.window.sidecar`, ambos `android:required=false`. O parser de Aether agrega `property`, `uses-library`, `library` e `processes` em `has_library_process_or_property`, recusado em `app_info::parse_declarations`. A ausência de suporte está no modelo de declaração/resolução de bibliotecas compartilhadas, não na assinatura ou ABI.

A [documentação Android do elemento uses-library](https://developer.android.com/guide/topics/manifest/uses-library-element) distingue a biblioteca obrigatória da opcional. O AOSP Android 15 r1 `SharedLibrariesImpl.java` (SHA-256 `31d177bc81478c989b84f72773a8ba35d6ba3fb03bd3bc79750adc57c41dcf9d`, fonte oficial de `frameworks/base`, linhas 937–940 e 988–1002) resolve a lista opcional sem exigir presença da biblioteca; a obrigatória indisponível reprova instalação. `ParsingPackageUtils.java` r1 2696–2717 captura nome não derivado de recurso, `required` padrão true, e mantém requerimento forte quando declaração duplicada aparece. Para adaptar o contrato, primeiro demonstrar catálogo de bibliotecas compartilhadas realmente disponível na imagem pinada, incluindo configurações `SystemConfig` e manifestos, e preservar recusa de requisitos obrigatórios ou biblioteca presente sem classpath/contrato implementado. Não tratar declarações de biblioteca como ausentes pelo nome do app.

`aapt2` no Notes (evidence-run `233739.KkEgxqij`, exit 0) identifica `android:launchMode=2` em `SplashActivity`, destino do alias habilitado Green. O modelo `app_info::launcher_info` não inclui esse atributo no conjunto suportado; `ActivityInfo.launch_mode` é padrão no modelo atual. O modo singleTask exige o contrato de seleção/reutilização de tarefa e atividade antes de ampliar a projeção. A investigação depende da autoridade Activity, preservando o volume parado.

O recorte 3D de [prova instalada possuída](prova-instalada-plano.md) pode seguir independentemente. As duas lacunas concretas acima entram no plano de compatibilidade por contrato, com decisões e provas do dono antes de corrigir. Nenhuma concessão de execução se deriva da instalação do Notes.
