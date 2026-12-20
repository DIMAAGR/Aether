# AET-169 — QuickCore como autoridade fundamental do ambiente hospedado

**Estado:** etapa C em `quickcore/aet-169`, revisão em 20/12/2026. Sessão visual direta composta com lançamento pelo catálogo e por APK temporário. [AET-170](170-configuracao-de-compatibilidade.md) prepara a nova referência. Integração parcial, sem aceite. Restam consumidores e donos em C e as etapas D–G. Decisão: [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado). Subordinada ao [ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk) e aplicada pelo método de transição do [ADR 077](../docs/decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação). Frente estrutural de longo prazo do Pós-M06. Não amplia o escopo de builds já em andamento.

## Pedido do mantenedor (19/12/2026)

- O QuickCore é o núcleo operacional do Aether, não uma infraestrutura auxiliar subordinada ao SystemServer.
- Não reimplementar o SystemServer em Rust. Identificar, preservar e implementar os contratos Android que os aplicativos usam, numa arquitetura própria orientada pelo QGK e pelo hospedeiro.
- O Aether não administra um aparelho Android completo. O que o hospedeiro já faz continua sob a autoridade dele.
- Cada responsabilidade do SystemServer vai para um destino: Aether (QuickCore ou autoridade de subsistema), hospedeiro, sob demanda pelo QGK, ou omissão por contrato de compatibilidade correto.
- O SystemServer original fica como referência diferencial, com coexistência controlada e execução independente.
- Nenhuma duplicação de autoridade sobre o mesmo estado.
- A produção final executa os aplicativos sem o SystemServer original. Ele pode continuar no laboratório.
- O QuickCore é concebido para o Aether, não para reproduzir a arquitetura interna do Android.

## Insumos existentes (não refazer)

| Insumo | Conteúdo | Uso aqui |
|---|---|---|
| [closure.tsv](evidencias/125/closure.tsv) (AET-116/125) | 146 classes do SystemServer, alcance por operação (instalar, resolver, executar, apresentar, encerrar) e destinos propostos: 97 upstream por precaução, 18 hospedeiro, 14 Rust, 15 elimináveis, 2 fronteiras de processo | Ponto de partida do inventário. Os 97 "upstream" precisam de novo destino, porque o upstream só fica como transição |
| [AET-168](168-auditoria-servicos-system-server.md) | Custos medidos do SystemServer ocioso, threads mortas, reconectores e classificação inicial | Medição e classificação dos itens com custo ou falha |
| [AET-119](119-substituicao-seletiva-componentes.md) | Autoridade nativa de janelas em Rust, parcial | Primeiro caso concreto de transferência de autoridade |
| [AET-125](125-qgk-servicos-sob-demanda.md), [AET-130](130-consolidacao-qgk.md) | Catálogo local do QuickCore, seleção antes dos workers, concessões por geração | Mecanismos do QGK já existentes para Gate IN e retirada |
| [AET-156](156-binder-jni-canonico.md) | Um JNI canônico por processo | Base de compatibilidade do lado do app, que não muda |

## Complemento do mantenedor (19/12/2026)

[ADR 085, complemento](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado):

- **QuickCore mínimo** coordenando autoridades distribuídas, sem correspondência obrigatória de serviço Android para serviço Rust.
- **Ordem de preferência:** autoridade existente do Aether, hospedeiro, Rust direto e upstream isolado com vantagem demonstrada.
- **Três regimes:** Híbrido, SystemServer e QuickCore, com a baseline histórica à parte.
- **Execução em lote** nas etapas A–G.
- **Branch dedicado** para a implementação.

A unidade de investigação é a **responsabilidade**, não a classe nem o serviço. Esta é a tarefa coordenadora única do objetivo.

Classes de responsabilidade usadas na matriz:

- fundamental do QuickCore;
- já exercida por autoridade do Aether;
- do hospedeiro;
- sob demanda;
- contrato Android com fachada de compatibilidade;
- legitimamente indisponível;
- infraestrutura interna dispensável do SystemServer;
- exige investigação.

Tipos de dependência distinguidos em cada responsabilidade:

1. necessária aos aplicativos;
2. necessária aos contratos fundamentais do ambiente hospedado;
3. existe só porque usamos o SystemServer original;
4. desaparece quando outra responsabilidade passa ao QuickCore.

## Etapa A — investigação integral (sem alterar implementação)

- [ ] A0. *(parcial: falta a medida de cliques, ver resultados)* **Baseline imutável** do build atual (55): binários, bibliotecas, manifests, configurações, fixtures e evidências de desempenho, com digests e um lote de medição fixado.
- [x] A1. **Auditoria das otimizações existentes**, cada uma classificada como reutilizável integralmente, reutilizável com adaptação, específica do SystemServer, dispensável ou dependente de investigação. Itens: Binder e Parcel, JNI canônico, deduplicação de bibliotecas e autoridades, carregador ELF, TLS, memória, execução ARM64, renderização e Metal, latência, confinamento, armazenamento, threads, encerramento ordenado e integração ao QGK.
- [x] A2. **Inventário das responsabilidades** (Q1), cobrindo as 146 classes, os serviços iniciados e os contratos fora do mapa estático. Para cada uma: responsabilidade real, contratos públicos e internos, consumidores diretos e indiretos, dependências (Java, JNI, Binder, ART, nativas, Linux), papel na inicialização, execução e encerramento, estado persistente e integridade, identidade e autorização, custos, autoridade equivalente no Aether, capacidade equivalente no macOS e necessidade real.
- [x] A3. **Consistência da coluna `iniciado_b54`.** A primeira passagem só reconheceu os serviços iniciados por `SystemServiceManager: Starting`. Os construídos diretamente (por exemplo `PackageManagerService`, `ActivityManagerService` e `WindowManagerService`) aparecem como "não", e isso está errado. É preciso separar os serviços realmente não iniciados dos não identificados pelos marcadores.
- [x] A4. **Dependências invisíveis ao fecho estático:** chamadas internas entre serviços, JNI, reflexão, callbacks, broadcasts, contratos Binder e AIDL, e trabalho assíncrono e agendado (jobs, alarmes, handlers). Nenhuma classe fica "sob demanda" ou "dispensável" só por não aparecer nas cinco operações.
- [x] A5. **Revisão dirigida** das responsabilidades de permissões, integridade, concessões de URI, identidade, notificações, áudio, armazenamento e tarefas em segundo plano.
- [x] A6. **Contratos usados por aplicativos fora do catálogo** (SDK público e AIDL), além dos que as fixtures exercitam.
- [x] A7. **Mapa de estado e de donos** (Q2): leitores, escritores e persistência por estado, como base do dono único no regime Híbrido.
- [ ] A8. *(parcial: boot e repouso medidos; contagem Binder depende do instrumento da C3)* **Custos por responsabilidade:** CPU, memória, threads, wakeups e Binder, com os instrumentos da AET-168 e a contagem Binder sob demanda.
- [x] A9. **Host Native First por domínio:** áudio e multimídia, câmera, energia, temperatura, armazenamento, janelas e displays, entrada, notificações, localização, rede, estatísticas, gerenciamento de aplicativos, processos e ciclo de vida de atividades.

## Etapa B — projeto completo

- [x] B1. Arquitetura do QuickCore e fronteiras das autoridades dos subsistemas, com a composição pelo QGK (Gate IN, Await, Couple, Execute, Gate OUT, Free, Retain e Trim, identidade e geração, consumidores, prontidão, inspeção, revogação).
- [x] B2. Matriz de responsabilidades: contratos preservados, responsabilidades eliminadas, autoridades reutilizadas e fachadas de compatibilidade.
- [x] B3. Apresentação dos serviços aos apps (nome, descritor e semântica Binder), a questão aberta do ADR 085.
- [x] B4. Seleção explícita e isolada dos três regimes, sem condicionais espalhadas, com os mesmos insumos.
- [x] B5. Plano integral de implementação, ordem de dependência, commits por conjunto de responsabilidades, riscos e estratégia de reversão.
- [x] B6. Reavaliação das tarefas coordenadas (AET-125, 146, 148, 149, 153, 154, 156, 157, 165, 168) diante da arquitetura definitiva.
- [x] B7. Matriz de validação e de desempenho: as métricas do pedido nos três regimes, os controles negativos e o custo do primeiro uso.

## Etapa C — implementação integral em lote (branch dedicado)

- [ ] C1. Responsabilidades do escopo da migração, reutilizando as autoridades existentes e integradas ao QGK.
- [ ] C2. Os três regimes e a seleção explícita.
- [x] C3. Instrumentos de comparação sob demanda.
- [ ] C4. Só verificações rápidas: `cargo check`, clippy e testes unitários locais.

Grupos do [plano B5](../docs/architecture/quickcore.md#10-plano-de-implementação-b5), no branch `quickcore/aet-169`:

- [x] G1. Instrumentos (C3):
  - I-169-1: o apresentador termina o quadro em voo antes de encerrar a revogação (a6b33635);
  - contador Binder sob demanda (`AETHER_BINDER_COUNT=1`) e `contrato ausente`, com [binder_count.py](../tests/differential/binder_count.py) (a0692b2d);
  - manifesto `regime.json` (da291425).
- [ ] G2. Regimes (C2). Seleção experimental liberada pelo mantenedor no [build 56](evidencias/169/regimes.md). Híbrido ainda sem transferência nova, QuickCore com composição visual, catálogo e APK temporário no [build 73](evidencias/169/regimes.md#build-73), sem SystemServer. Faltam G11 e G12.
  - G2 experimental, solicitação do mantenedor em 19/12 para disponibilizar os seletores antes da bateria. Manter SystemServer padrão, tornar visível a periferia já hospedada no Híbrido, executar a preparação própria de pacote e permissões no QuickCore. Interceptar tanto APK temporário antes do provisionamento quanto app instalado sob lease. Nunca iniciar o supervisor original no QuickCore. Recusar antes de criar um trabalhador sem dono de instalação e identidade, mantendo a causa e saída não zero. Conferir flags, caminhos, perfil fixado, versão e manifesto. Sem antecipar D. Reversão pelo regime padrão.
- [x] G3. Transporte do `host_service`: ordem oneway, reentrada, pool de fios, morte nos dois sentidos e chamada a nós do app.
  - O que já existe: chamada oneway a nós do app (`notify_parcel`), vigilância de morte (`watch`/`forget`) e consulta com retenção (`lookup`). A maior parte de `IApplicationThread` é oneway (G4).
  - [G3.1 no modelo](evidencias/169/transporte-g3.md). Primeiro consumidor de chamada síncrona em answer, troca G12.4ah. Adaptada a [proposta](evidencias/169/patches/g3-host-service-call.patch) ao call_void e HELD_SLOT existentes. Recusar reentrada síncrona com INVALID_OPERATION, liberar só o buffer interno, seguir à resposta original e manter morte como falha. Controle local no canal privado com reentrada repetida, sucesso e morte. Não criar pool ou slot adicional.
  - [G3.2 no broker local](evidencias/169/transporte-g3.md). Usar dois canais privados da mesma sessão, política de teste conferida por quadro, handles anônimos retidos e dois TIDs. Verificar FIFO oneway até free_buffer, retorno aninhado apenas na pilha original, morte nos dois sentidos, confirmação única e liberação. Sem ampliar o pool, mexer no escalonamento ou iniciar convidados. Reversão restrita ao módulo de testes.
  - Restrição medida no código: um parcel tem no máximo 28 KiB (`MAX_PARCEL`). Respostas grandes de PMS precisam de `ParceledListSlice` (G5).
  - Ordem FIFO de oneway por nó e um fio por autoridade verificados no broker local. Verificação integrada em D, custo em G.
- [x] G4. Tabelas AIDL r1.
  - [aidl_tables.py](../tests/differential/aidl_tables.py) gera [aidl/r1-transactions.tsv](../tests/differential/aidl/r1-transactions.tsv): 1777 métodos de 19 interfaces, com o digest de cada fonte.
  - [binder_count.py](../tests/differential/binder_count.py) `--aidl` nomeia os códigos.
  - **Validação:** os códigos do Counter na baseline ganham nomes coerentes com o fluxo de abertura:
    - `activity`: 25 `attachApplication`, 26 `finishAttachApplication`, 30 `getContentProvider` (settings) e 257 `checkPermissionForDevice`;
    - `activity_task`: 17 `getActivityClientController`;
    - `package`: 3 `getPackageInfo`, 9 `getApplicationInfo`, 20 `getPackagesForUid`, 104 `hasSystemFeature`, 110 `notifyDexLoad` (oneway), 145 `getSdkSandboxPackageName` e 209 `queryProperty`;
    - `window`: 4 `openSession`, 41 `getCurrentAnimatorScale` e 73 `hasNavigationBar`;
    - `display`: 1 `getDisplayInfo`, 5 `registerCallbackWithEventMask`, 41 `getPreferredWideGamutColorSpaceId` e 55 `getOverlaySupport`.
  - **Captura de referência (19/12)**, uma sessão do Counter no regime SystemServer, com exit 0:
    - Fixtures: [r1-counter-captures.txt](../tests/fixtures/quickcore/r1-counter-captures.txt), com 48 pedidos e 43 respostas. Só há caminhos do convidado.
    - Contagem: [binder-count-capture-g5.tsv](evidencias/169/binder-count-capture-g5.tsv). O app fez 130 chamadas ao sistema numa abertura com `--hold 3`.
    - A tabela ganhou `IActivityClientController` (16 interfaces). Nos 50 pares interface/código nomeados na contagem, o flag oneway observado concorda com o r1 em **50 de 50**.
    - As respostas ficam bem abaixo do limite de 28 KiB: `getPackageInfo` 1428 B, `getApplicationInfo` 1208 B e `getContentProvider` 1252 B.
    - O system_server consultou 108 vezes `dropbox` e 51 vezes `stats` sem binder (A5).
[Conferência da implementação de G5, G6.6, G8 e G12](evidencias/169/cobertura-c.md). A comparação integrada permanece em D.

- [x] G5. Parcelables com igualdade byte a byte.
  - [x] `ApplicationInfo` e `PackageInfo` r1 ([parcel_info.rs](../src/subsystems/android/package/parcel_info.rs)). A leitura e a reescrita das respostas reais de `getApplicationInfo` e `getPackageInfo` dão **igualdade byte a byte**. Duas respostas para o mesmo pacote só diferem em `createTimestamp`, que a comparação da D deve tratar como campo variável. Formas fora do que a referência produziu (componentes, assinaturas, bundles e referências comprimidas) são recusadas como não suportadas.
  - [x] `Bundle` do `call` de settings ([bundle.rs](../src/subsystems/android/settings/bundle.rs)): ordem de `String.hashCode` do `ArrayMap`, `MemoryIntArray` com descritor; as três respostas capturadas saem iguais byte a byte (G8.3).
  - [x] Os demais Parcelables do fluxo: `ContentProviderHolder` (activity 30), `DisplayInfo` (display 1) e as transações de `IApplicationThread`.
- [x] G6. Autoridades de usuários e de pacotes. Fontes r1 lidas: `ParsingPackageUtils.parseBaseApplication`/`parseBaseAppBasicFlags`/`parseSupportScreens`, `PackageImpl.toAppInfoWithoutStateWithoutFlags` e getters de telas, `PackageInfoUtils.generateApplicationInfo`/`updateApplicationInfo`/`initForUser`/`appInfoFlags*`, `PackageManagerServiceUtils.getNextCodePath`, `SELinuxMMAC`, `SystemConfig`, `ComputerEngine` e `public-final.xml` (ids dos atributos).
  - [x] G6.1 Manifesto: atributos de `<manifest>`, `<application>`, `<supports-screens>` e `<profileable>` lidos pelo id do recurso, com os padrões r1 por `targetSdkVersion` ([manifest.rs](../src/subsystems/android/package/manifest.rs), `Declared`). Os filhos que mudariam uma resposta e ainda não têm modelo (`<processes>`, `<property>`, bibliotecas, splits) ficam em `unmodelled`, e a derivação os recusa. `<meta-data>` da aplicação só é recusado quando o pedido traz `GET_META_DATA`.
  - [x] G6.2 Estado de instalação ([app_info.rs](../src/subsystems/android/package/app_info.rs), `PackageState`): caminho de código no formato r1 (`~~<16 bytes base64url>/<pacote>-<16 bytes base64url>`), UID, `seInfo`, volume interno (`UUID_DEFAULT`), datas e `stopped`.
    - **Observação a verificar na D.** O `seInfo` da referência é `default:targetSdkVersion=10000`. Pelo r1, `SELINUX_LATEST_CHANGES` é `@Disabled`, e o esperado seria `targetSdkVersion=35`. Hipótese: o `PlatformCompat` deste ambiente não carrega o XML de compatibilidade e trata a mudança desconhecida como habilitada. O valor fica como entrada da composição até essa verificação. **Explicada em 19/12 pela [AET-170](170-configuracao-de-compatibilidade.md) (passo 4a):** sem `compatconfig`, o `SELINUX_LATEST_CHANGES` ficava ativo. Com os XML, o seinfo traz o target SDK do pacote.
  - [x] G6.3 `ApplicationInfo` e `PackageInfo` derivados do manifesto e do estado. **O APK do Counter com o estado da referência reproduz byte a byte as respostas capturadas de `getApplicationInfo` (flags `GET_META_DATA`) e de `getPackageInfo` (`MATCH_DIRECT_BOOT_AUTO`)**, com o `createTimestamp` da resposta. Flags de pedido que pedem componentes, assinaturas, GIDs ou permissões são recusadas.
  - [x] G6.4 Recursos do sistema ([system_features.rs](../src/subsystems/android/package/system_features.rs)): `<feature>` (maior versão, `notLowRam`) e `<unavailable-feature>` dos XML, mais os recursos que `readAllPermissions` deriva do estado do aparelho. O leitor de XML recusa DOCTYPE, CDATA e entidades externas. Os XML dos perfis de referência não declaram nenhum `<feature>`, o que explica as três respostas `false` capturadas. A lista completa da referência (`getSystemAvailableFeatures`) será comparada na D.
  - [x] G6.5 Autoridade de pacotes ([authority.rs](../src/subsystems/android/package/authority.rs)) como `Service` do `host_service`: códigos 3, 9, 20, 104, 110 (oneway), 145 e 209. **Os 12 pedidos `IPackageManager` capturados recebem as 12 respostas capturadas, byte a byte.** O que a autoridade não sabe responder com fidelidade (outro UID, pacote desconhecido que pode ser do sistema, usuário diferente de 0, flags sem modelo, propriedade de pacote do sistema) é recusado com `UnsupportedOperationException` e registrado como `package-authority: unanswered`, para a contagem de contrato ausente. Código fora da tabela recebe `UNKNOWN_TRANSACTION`. O `notifyDexLoad` ficou fora da captura do G5; ele não tem efeito observável aqui, porque o runtime não faz dexopt em segundo plano.
    - Os módulos do G5 e do G6 levam `expect(dead_code)` até a composição do regime QuickCore (G12).
    - [G6.5a no modelo](evidencias/169/pacotes-g6.md). IPackageManager 11 sob demanda para o launcher próprio e destino do alias no usuário 0. Preservar exportação, permissão, filtros de boot e afinidade original. Recusar código de classe fora do recorte, outro UID, flags desconhecidas e Parcel inválido. Conferir dados de referência em D.
    - [G6.5b no modelo](evidencias/169/pacotes-g6.md). Consultar sob demanda o único provedor privado do processo por IPackageManager 15. Preservar strings de metadados apenas quando solicitadas. Validar classe, autoridade, usuário, UID, filtros e atributos. Rejeitar ambiguidade, exportação e concessões. Separar listagem no vínculo e publicação AMS 31.
    - [G6.5c no modelo](evidencias/169/pacotes-g6.md). IPM 14 para classe de serviço comprovadamente ausente no pacote próprio. Confirmar nomes completos, usuário, UID e flags. Não construir ServiceInfo nem ativar Room. Recusar declaração presente ou nomes incompletos, sem relógio ou inventário do produto.
    - [G6.5d no modelo](evidencias/169/pacotes-g6.md). IPM 35 por Intent implícito de ação simples. Conferir os filtros da imagem fixada e do pacote próprio antes de responder lista vazia. Não iniciar provedores. Recusar inventário inconclusivo, seletor, outro usuário, objeto, flags ou tipo sem modelo. Reusar o codec do Intent sem dependência circular.
  - [x] G6.6 Autoridade de usuários (usuário 0). Primeiro consumidor em G10, Fossify Calculator, SharedPreferences. A contagem da referência registra user 77.
    - [G6.6a no modelo](evidencias/169/pacotes-g6.md). Oferecer user 77 pelo domínio já admitido, com o cache de bindApplication e a concessão CE viva, sem estado de desbloqueio paralelo. Recusar terceiros, outro usuário, operação desconhecida, entrada malformada e revogação. Em D comparar aquisição, PID e saída de Application.onCreate. Retirar nó e oferta juntos na reversão.
  - [x] G6.7 Escritor único de `packages.list` e `packages.xml` no regime QuickCore. Composto em G6.7z para a instalação temporária. Prova funcional em D.
    - G6.7a. [Leitor implementado no build 57](evidencias/169/regimes.md#build-57). Consumir a instalação existente sem reescrevê-la. Reutilizar a conferência de réplicas do cache e o leitor ABX. Settings.writePackageLPr r1 3172–3214. Exigir pacote único, versão, SDK, UID ordinário e exclusivo e codePath da base admitida sob lease. Não conceder autorização por esses metadados. Testar tipos, UID compartilhado, caminho, truncamento, colisão e o registro real com o leitor local. A instalação temporária espera o escritor. Reverter sem tocar o volume.
    - G6.7b. [Leitor implementado no build 58](evidencias/169/regimes.md#build-58). Projetar PackageState do usuário 0 sob o mesmo lease, sem iniciar outros serviços ou alterar stopped. Settings.writePackageRestrictionsLPr r1 2376–2478. Rejeitar estado desconhecido, não instalado, suspenso, oculto ou com substituições por componente. Conferir tipos, tempos, ABI e seInfo do perfil AET-170. Testar a leitura e a recusa localmente, deixar a transição persistente para o escritor. Reversão pelo leitor anterior sem migração.
    - [G6.7c no modelo](evidencias/169/pacotes-g6.md). Modelar a linha r1 de packages.list para o aplicativo comum do usuário 0 em app_info, recebendo GIDs ordenados e origem da instalação. Confrontar Counter com o verificador independente do adaptador. Recusar pacote, seInfo, UID, origem e diretório incompatíveis. Não publicar lista parcial nem escrever o volume na abertura. Restam linhas do sistema, origem real dos GIDs, ABX, publicação e recuperação. Reversão restrita ao produtor.
    - [G6.7d no modelo](evidencias/169/pacotes-g6.md). Modelar a transição do registro plano de usuário 0 pelo primeiro uso em TaskFragment.notifyComponentUsed. Retirar apenas stopped e nl verdadeiros, refazer os índices ABX sem converter UTF modificado, conferir preservação de registros não alvo e ausência de alteração na reabertura. Recusar duplicatas, filhos, truncamento e flags desconhecidas. Nenhuma gravação antes de integrar a publicação atômica de réplicas sob o lease.
    - [G6.7e no modelo](evidencias/169/pacotes-g6.md). Substituir o par primário e reserva de um registro existente em uma única geração de IntegrityEnvironment. Preservar modo e objeto comum, recusar nomes iguais, backup, divergência e tamanho excedido. Verificar reabertura em diretório temporário e ausência de publicação em erro. Reusar o commit selado, sem mudar o formato do volume.
    - [G6.7f no modelo](evidencias/169/pacotes-g6.md). Compor o primeiro uso depois das ofertas e antes da liberação do worker instalado. Projetar o estado ativo para o vínculo e o pacote, sem escrita em preparação, cancelamento prévio ou reabertura. Reconferir lease, identidade, código e estado selado para o pacote parado. Recusar instalador que exigiria notificação. Provar reabertura do par, estado divergente e preservação do registro em falha em volume temporário. Sem modificar a referência ou disparar instalação.
    - [G6.7g no modelo](evidencias/169/pacotes-g6.md). Verificar no perfil publicado os grupos globais e os de permissões aplicáveis ao escritor. GIDs de processo (cache, compartilhado, everybody) não entram em packages.list. Recusar no produtor uma configuração com grupos ainda não modelados, sem interferir em features, splits ou operações sem consumo. Usar a sessão G10 com Fossify como controle dos 14 registros e cobrir XML de partição sem autorização.
    - [G6.7h no modelo](evidencias/169/pacotes-g6.md). Derivar as linhas de sistema de packages.xml e reunir com o aplicativo na ordem r1. Condicionar ao inventário revisado, negar tipos ou identidade divergentes e colisões de hash. Comparar os bytes com a captura G10 e a revisão de todos os APKs. Sem escrita antecipada, publicação em recorte posterior.
    - [G6.7i no modelo](evidencias/169/pacotes-g6.md). Gerar package-restrictions.xml inicial do usuário 0 a partir dos metadados do dono da instalação, com os módulos APEX ausentes da lista textual. Reusar o internamento ABX e a transição de primeiro uso. Controlar duplicação, colisão de hashes, nomes, tempos, pares CE e DE e separação de inodes. No laboratório reconstruir a partir dos campos da captura G10 e comparar os bytes após o primeiro uso. Sem importar dados de referência na execução, sem reescrita no lançamento ou publicação antes do conjunto completo. Reversão local ao leitor.
    - [G6.7j no modelo](evidencias/169/pacotes-g6.md). Conferir o par ceDataInode e deDataInode da réplica selada contra os diretórios presos pelo Core e o recibo OPN1 no domínio direto. Reusar a conferência de app_data e as leituras existentes. Antes de exigir o par verificar a disponibilidade nas instalações locais, sem criar ou migrar estado. Recusar troca de ordem, colisão, mudança de geração ou recibo de criação. Preservar AET-171 sem persistir número de dispositivo. Reversão pelo leitor anterior.
    - [G6.7k no modelo](evidencias/169/pacotes-g6.md). Gerar os atributos de package para instalação simples na sessão temporária a partir do manifesto, identidade e tempos da instalação. Reutilizar as validações da leitura, separar flags do usuário e pacote e confrontar tipos, ordem e valores com o ABX preservado. Recusar caminho indevido, identidade e tempos inválidos. Sem publicação até compor assinaturas e inventário.
    - [G6.7l no modelo](evidencias/169/pacotes-g6.md). Para o escritor temporário, recuperar certificado e chave pública somente dos bytes do APK já admitido por digest e signatário. Reusar o limite do diretório ZIP e o catálogo. Sem novo verificador ou concessão, sem Java no lançamento. Conferir v2 e v3 com arquivos locais. Recusar ambiguidades, rotação, revisão incompatível, identidade divergente ou incompleta. Em seguida deduplicar na ordem do documento como PackageSignatures.writeXml. Reversão antes da publicação sem alterar volumes.
    - [G6.7m no modelo](evidencias/169/pacotes-g6.md). Compor os registros de assinatura e os conjuntos unitários de chaves da instalação inicial. Alocar por instalação e deduplicar certificados na ordem de escrita. Conferir com APKs revisados da imagem e app admitido, comparando subárvores ABX com G6.7h após reindexar nomes. Recusar referência pendente e distinguir certificado novo com a mesma chave. Não publicar antes do inventário integral.
    - [G6.7n no modelo](evidencias/169/pacotes-g6.md). Reusar as definições de G7 na seção permissions do documento inicial. Conferir pacotes da imagem, precedência de proprietário, nível normal implícito, ordem e flags do produto na instalação de G6.7h. Recusar árvores não representadas e colisões sem ordem comprovada. Sem ativar permissões em produção por causa da escrita.
    - [G6.7o no modelo](evidencias/169/pacotes-g6.md). Fixar a ordem de varredura revisada com o perfil imutável e conferir o manifesto de cada entrada. Reservar UID compartilhado de sistema e shell só nos membros esperados. Alocar IDs ordinários na ordem da instalação limpa. Repetir a reconstrução de permissões e assinaturas sem consultar ut ou UID de referência para gerá-las. Recusar falta, duplicação e tentativa de compartilhamento por app. Em D comparar variações de ordem e reabertura sem realocar IDs.
    - [G6.7p no modelo](evidencias/169/pacotes-g6.md). Emitir as duas versões de volume e a identificação das partições a partir do PropertyReader existente. Usar CommonCrypto no macOS somente para o formato legado do Android. Nenhum efeito na admissão ou integridade. Comparar prefixo ABX e recusar propriedade inválida sem substituir erro de leitura por ausência.
    - [G6.7q no modelo](evidencias/169/pacotes-g6.md). Derivar flags, caminhos de código e diretórios nativos dos 13 pacotes da imagem a partir das fontes verificadas. Separar system e product, privilégios e assinatura da plataforma. Confrontar atributos tipados com o ABX preservado sem usar os flags da referência como entrada. Limitar persistent à plataforma revisada, preservar recusa de identidade compartilhada e privilégios em apps comuns.
    - [G6.7r no modelo](evidencias/169/pacotes-g6.md). Isolar WouldBlock entre aberturas seguidas no controle de primeiro uso. Comprovar recusa com escritor vivo, distinguir erros de identidade e comparar a geração depois da liberação. Usar a espera limitada de AET-149 só na reabertura de leitura do teste. Nenhuma repetição de escrita ou alteração da exclusão em produção.
    - [G6.7s no modelo](evidencias/169/pacotes-g6.md). Integrar versões, permissões, pacotes, usuários compartilhados, domínios e conjuntos de chaves no documento inicial ABX. Gerar identificador por pacote e APEX, recusar verificação automática fora do perfil e preservar a ordem r1. Comparar o arquivo inteiro por replay de tempos, IDs de domínio e caminho voláteis, além de reabrir com dados novos. Impedir que entradas de laboratório sejam usadas em produção. Sem publicação nesta etapa.
    - [G6.7t no modelo](evidencias/169/pacotes-g6.md). Trazer a leitura limitada dos APKs fixados para o proprietário do perfil, verificar versão antes e depois e digest dos bytes usados, analisar o manifesto uma vez e ordenar pelas identidades esperadas. Preservar o controle independente das propriedades e ações nos testes. Recusar ausência, duplicata ou troca, sem inicializar o inventário nas consultas ou aberturas já instaladas.
    - [G6.7u no modelo](evidencias/169/pacotes-g6.md). Gerar juntos packages.xml, packages.list e restrições do usuário 0 a partir do inventário admitido, código aleatório, relógio da transação, datas dos descritores e pares CE/DE do dono. Omitir dados somente para módulos e SDK sandbox do produto. Verificar lista inteira, datas reais, identidade e primeira ativação em memória. Recusar inodes ausentes ou repetidos. Sem publicação ou boot.
    - [G6.7v no modelo](evidencias/169/pacotes-g6.md). Derivar um único lote tipado de pedidos de dados para installd a partir dos registros de instalação. Compartilhar seInfo com a lista, acrescentar o sufixo de usuário na chamada e exigir a cardinalidade e a ordem dos resultados. Conferir UID, alvo, seapp, pares CE/DE reais e recusas em diretório de teste privado. Preservar a fronteira de processo, a política por operação e OPN1. A conexão do processo é posterior.
    - [G6.7w no modelo](evidencias/169/pacotes-g6.md). Compor criação única de CE e DE em processo installd separado. Reutilizar o domínio local do principal installd, o avaliador da imagem, o descritor de dados da concessão e o formato CreateAppDataArgs. Só aceitar lote limitado, usuário 0 e volume novo preparado, exigir EOF, identidade, ordem e sucesso integral. Testar canal privado, recusa da política, troca, truncamento e reuso sem boot. Não alterar a abertura instalada.
    - [G6.7x no modelo](evidencias/169/pacotes-g6.md). Criar os dois pares de registros selados do volume novo em uma geração, validar a lista separadamente e publicar identity por último. Reutilizar a política do proprietário e impedir colisões, nomes ilegais, volume não vazio e sobreposição de identidade. Conferir reabertura com volume privado e recusa de segunda criação.
    - [G6.7y no modelo](evidencias/169/pacotes-g6.md). Preparar layout em volume vazio com Lease e código admitido sob os dois nomes aleatórios, sem extração para bibliotecas alinhadas de carga direta. Reutilizar layout e identidades Android, verificar SHA e metadados pelo leitor instalado antes de publicar. Ligar a prova privada de dados à mesma árvore e conferir o par com o volume publicado. Recusar nova preparação, ABI sem suporte ou dependência de extração ainda sem prova.
    - [G6.7z no modelo](evidencias/169/pacotes-g6.md). Compor instalação descartável de APK por caminho no regime QuickCore com inventário da imagem, propriedades de build, canal de dados isolado, réplicas, catálogo e abertura normal. Manter os outros regimes e a reabertura persistente. Configuração inicial em memória vinculada aos recursos do SettingsProvider fixado, Global limitada às ausências comprovadas, sem substituir tabela persistente faltante. Conferir projeção do vínculo, chaves globais, recusa de chave sem contrato, logs fatais e matriz da instalação na etapa C. Em D exercitar o caminho completo com e sem retenção.
- [ ] G7. Autoridade de permissões. Consumidor observado: `activity` 257 `checkPermissionForDevice`, 4 chamadas do Counter (`STATUS_BAR_SERVICE` duas vezes, `INTERACT_ACROSS_USERS` e `INTERACT_ACROSS_USERS_FULL`), todas respondidas com `PERMISSION_DENIED` (-1). Fontes r1: `PermissionManagerServiceImpl.restorePermissionState`, `Permission`, `PermissionInfo`, `ParsingPackageUtils.parseUsesPermission`, `SystemConfig` (`split-permission`) e `ActivityManager.checkComponentPermission`.
  - [x] G7.1 Definições ([permission_decl.rs](../src/subsystems/android/package/permission_decl.rs)): `<permission>` com `protectionLevel` (`fixProtectionLevel`, `maxSdkVersion`, flags de assinatura em outra base recusadas). O manifesto da plataforma entra por `inspection::platform_manifest`, a única entrada que aceita o nome `android`; a admissão continua recusando esse nome. [G6.7n](evidencias/169/pacotes-g6.md) distingue as **969 definições efetivas** no produto sem tabelas de flags das **976 declarações brutas** do `framework-res.apk` (96 normal, 42 dangerous, 724 signature, 114 internal). Os níveis lidos são `STATUS_BAR_SERVICE` 0x2000002, `INTERACT_ACROSS_USERS` 0x4000032 e `INTERACT_ACROSS_USERS_FULL` 0x4400102.
  - [x] G7.2 Permissões pedidas com as regras r1: `minSdkVersion`/`maxSdkVersion`, `requiredFeature`/`requiredNotFeature`, `uses-permission-sdk-23`/`-m`, duplicatas e flags conflitantes, `COMPAT_PERMS` e `<split-permission>`. Elas vêm de [system_config.rs](../src/subsystems/android/package/system_config.rs), antes `system_features.rs`, aceitas só nas partições com `ALLOW_PERMISSIONS`. Os filhos `<required-feature>` de `<uses-permission>` são recusados como não modelados.
  - [x] G7.3 Concessão na instalação ([permissions/mod.rs](../src/subsystems/android/permissions/mod.rs)): `normal` concedida; `signature` e `internal` da plataforma negadas; `signature` do próprio pacote concedida, salvo se `privileged`; `dangerous` registrada sem concessão; permissão desconhecida ignorada. O registro mantém o primeiro dono de cada nome. Recusados como não suportados: `targetSdkVersion` < 23, app ID reutilizado e permissão `signature` de outro pacote (exige comparar certificados).
    - [G7.3a implementada no modelo](evidencias/169/regimes.md#permissões-por-operação). Avaliar features só diante de condição ativa e consultar splits somente após existir pedido aplicável, inclusive implícito. Adiar publicação das definições até o sucesso da operação inteira. Testar ausência de consulta no Counter, dependência indisponível, concessão anterior preservada e registro inalterado em recusa. Sem persistência ou mudança no regime original.
    - [G7.3b no build 60](evidencias/169/regimes.md#build-60). Preparar em memória as permissões do UID conferido, sem gravar concessões no volume. Consultar apenas as fontes de splits publicadas nas partições autorizadas. Mesmo conjunto de pinos da imagem, sem montar partições. Confrontar o Counter com o registro real de framework-res e as três permissões observadas, conferir o caso da Calculadora com pedido explícito.
  - [x] G7.4 `checkPermission`/`checkPermissionForDevice` pela regra de `checkComponentPermission`: permissão nula negada; UID 0 e 1000 concedidos; UIDs isolados (90000–99999) negados; app pelo estado concedido, com `FULLER_PERMISSION_MAP`. **As 4 verificações capturadas do Counter dão as respostas da referência (-1).** Recusados como não suportados: dispositivo virtual, usuário ≠ 0, UID sem pacote admitido e consulta sobre outro app (visibilidade).
  - [ ] G7.5 AppOps (modo padrão) e concessões de URI: o app não as chamou. Entram com o primeiro consumidor, pelo critério 1 do QGK.
  - [ ] G7.6 Permissões em tempo de execução (questão da A5): o QuickCore as responde como não concedidas. O pedido ao usuário depende do PermissionController e fica como limitação declarada do regime, a medir na D.
- [x] G8. Configurações (`settings` e `content`), decisão dependente de prova.
  - [x] G8.1 Decisão com a captura: três `GET_global` com geração, valores nulos, nenhum `content`. **Autoridade Rust restrita à leitura com geração**; o restante é contrato ausente contado. Contingência: SettingsProvider num processo ART. Registro em [quickcore.md §7](../docs/architecture/quickcore.md#7-configurações-settings) e [settings-g8.md](evidencias/169/settings-g8.md).
  - [x] G8.2 Armazém: `settings_global.xml` do usuário 0 lido pelo leitor ABX existente (`binary_xml`): nome e valor nulo ou presente, em unidades UTF-16 decodificadas do UTF-8 modificado. `valueBase64` é recusado (0 ocorrências em 44 tabelas reais de `target/differential`). As tabelas `secure` e `system` ficam para quando houver consumidor: a captura não as lê. Código: `src/subsystems/android/settings/table.rs`.
  - [x] G8.3 `call` 21 `GET_global`: pedido (`AttributionSource`, autoridade, método, argumento, `Bundle` de extras) e resposta `Bundle` em ordem de `String.hashCode`, com `enforceSettingReadable` sobre a tabela de chaves r1 (`tests/fixtures/quickcore/r1-settings-global.tsv`, gerada por `tests/differential/settings_tables.py`: 575 chaves, 516 legíveis). As três respostas capturadas saem iguais byte a byte, só com o número do descritor mascarado. `GET_secure`, `GET_system`, `GET_config` e escritas são recusados com a `UnsupportedOperationException` do `DatabaseUtils` e contados. Código: `src/subsystems/android/settings/`.
  - [x] G8.4 Geração: o hospedeiro cria a memória compartilhada (16 KiB, rótulo UUID v4 aleatório como o `MemoryIntArray` r1), guarda o único mapeamento gravável e exporta o descritor somente leitura que o broker transporta como `SharedRegion::Settings`. Índice por chave no primeiro espaço livre, valor inicial 1, e o índice compartilhado `""` para chaves não declaradas e nulas. Sem região, a resposta sai sem dados de geração, como no r1 sem armazenamento. Teste: o app lê pelo descritor exportado o que a autoridade grava. Código: `src/subsystems/android/settings/generation.rs`.
  - [x] G8.5 `getContentProvider("settings")` (activity 30): feito no G9.7. G12.3 deriva os metadados da imagem sem mudar a recusa de sharedUserId em apps comuns.
  - [x] G8.6 Exceto a leitura pública LIST_config de G12.2ad, escritas, `LIST_*`, `RESET_*`, monitores, as tabelas `secure`, `system` e `config` e os demais códigos do provedor: recusados com a `UnsupportedOperationException` do `DatabaseUtils` e registrados como `unanswered` (teste `what_cannot_be_answered_is_refused`). Observadores (`content` 1–3, `IContentService`): nenhuma chamada na captura; o serviço entra no G10 como fachada ausente e contada.
- [ ] G9. Autoridade de atividades. Fluxo medido do Counter (contagem do G5): o app chama `activity` 25, 26, 30 e 257 e `activity_task` 17, depois `IActivityClientController` 1, 2, 4, 5, 7, 10, 21 e 46. O sistema chama `IApplicationThread` 5, 41, 44 e 54.
  - [x] G9.1 Captura de referência dos nós anônimos e das fachadas ([capture_g9.py](evidencias/169/capture_g9.py)): `IActivityClientController`, `IApplicationThread` 41/44/54, `IWindowSession` e as interfaces do G10. Coleta de fixture, não bateria. Sessão `20261219-160644-capture-g9` (fixada com `.keep`): exit 0, sem logs fatais, 82 pedidos e 61 respostas, sem caminhos do hospedeiro. Fixture: [r1-counter-captures-g9.txt](../tests/fixtures/quickcore/r1-counter-captures-g9.txt). Contagem: [binder-count-capture-g9.tsv](evidencias/169/binder-count-capture-g9.tsv).
  - [x] G9.2 Codificadores r1 do `bindApplication` (5): `Configuration`, `WindowConfiguration`, `CompatibilityInfo`, mapa de serviços em ordem de `ArrayMap`, `Bundle` de `coreSettings` (inteiros e floats), `long[]` de mudanças de compatibilidade e `SharedMemory` do mapa de fontes ([activity/bind.rs](../src/subsystems/android/activity/bind.rs)). **O pedido capturado de 4820 bytes é relido e reescrito byte a byte**, só com o cabeçalho do chamador (política de strict mode e work source) e o conteúdo dos 21 objetos mascarados; as palavras de estabilidade são comparadas. O `Bundle` passou para `binder/bundle.rs`, com dois consumidores.
  - [x] G9.3 Codificadores r1 do `ClientTransaction` (54): `LaunchActivityItem` (com `Intent`, `ActivityInfo`, as duas `Configuration` e `ActivityWindowInfo`), `ResumeActivityItem`, `TopResumedActivityChangeItem`, `PauseActivityItem` e `DestroyActivityItem` ([transaction.rs](../src/subsystems/android/activity/transaction.rs), [intent.rs](../src/subsystems/android/activity/intent.rs), `ActivityInfo` em [parcel_info.rs](../src/subsystems/android/package/parcel_info.rs)). **As quatro transações capturadas (lançar+retomar, perda de foco, foco+pausa, destruir) são relidas e reescritas byte a byte**, com a mesma máscara do G9.2. O que o recorte não escreve (extras, URI, estado salvo, resultados, layout de janela) é recusado na leitura.
  - [x] G9.4 `attachApplication` (25) e `finishAttachApplication` (26) ([authority.rs](../src/subsystems/android/activity/authority.rs)): só o processo iniciado (uid, pid e `startSeq` da composição) se liga; a autoridade guarda o `IApplicationThread`, envia `bindApplication` e `setProcessState(CACHED_EMPTY)`, e no `finishAttachApplication` envia lançar+retomar, foco e `setProcessState(TOP)`. O pedido ao zygote fica com a composição (G12), que entrega `uid`, `pid` e `startSeq`.
  - [x] G9.5 `getActivityClientController` (17) e o nó `IActivityClientController`: 1, 2, 4, 5, 7, 10, 21 e 46, com o token da atividade conferido. **A reencenação da conversa capturada dá as 12 respostas da referência e as 7 chamadas ao app, byte a byte com a máscara do G9.2, terminando em `Destroyed`** (`the_captured_conversation_is_reproduced`). Os dois `scheduleEnterAnimationComplete` (44) vêm da transição de janela e entram com o acoplamento de janelas.
  - [x] G9.6 `checkPermissionForDevice` (257) pela verificação injetada da autoridade de permissões do G7; os quatro pedidos capturados recebem -1.
  - [x] G9.7 `getContentProvider("settings")` (30): `ContentProviderHolder` com `ProviderInfo` (novo `ComponentInfo` comum a `ActivityInfo`), o handle do nó da autoridade de settings, a conexão como binder simples e `noReleaseNeeded`. Só o processo ligado, com o próprio pacote, autoridade `settings` e usuário 0. **A resposta capturada sai byte a byte**; a reencenação passa a 13 respostas. O `ProviderInfo` do SettingsProvider entra pela composição (G12.3).
  - [ ] G9.8 Encerramento ordenado conduzido pelo QuickCore. Feito na autoridade: `finish()` envia perda de foco e pausa, `activityPaused` traz a destruição e `activityDestroyed` fecha o estado. O supervisor já coordena a saída no caminho direto. Falta observar a saída real na etapa D.
    - [G9.8a no modelo](evidencias/169/encerramento-g9.md). Encerrar o atendimento da atividade apenas depois do aviso de destruição ou de uma falha explícita. Liberar a referência do IApplicationThread uma vez e distinguir morte prematura, erro no envio e perda do transporte de uma drenagem normal. A saída efetiva pertence ao supervisor do processo.
    - [G9.8b no modelo](evidencias/169/encerramento-g9.md). Ligar o pedido de encerramento do dono da sessão ao laço existente da autoridade. Recusar nova geração, cancelamento, EOF e comando fora de ordem. Verificar o resultado antes de liberar o worker. Não provocar saída do Looper do app.
    - [G9.8c no modelo](evidencias/169/encerramento-g9.md). O worker só pode receber a liberação QuickCore depois da confirmação de activityDestroyed do mesmo PID e startSeq. Consumir a confirmação uma vez, verificar status e recusar morte prematura ou prazo vencido. Controles locais com filho próprio do teste, sem processo convidado. A composição G12 ainda deve conduzir a operação.
    - [G9.8d no modelo](evidencias/169/encerramento-g9.md). Manter processo e autoridade juntos da abertura até a confirmação de destruição. Recusar divergência de PID ou sequência antes do registro, morte prematura e falha de transporte sem sinalizar prontidão. Verificar coleta do filho local.
    - [G9.8e no modelo](evidencias/169/encerramento-g9.md). Antes de attach ainda não existe observação de morte do IApplicationThread. A saída do único cliente visual deve revogar o display reservado no domínio direto, inclusive antes do handshake. Observar essa revogação na espera da autoridade e na publicação, preservar o prazo de drenagem e deixar os regimes de referência intactos.
    - [G9.8f no modelo](evidencias/169/encerramento-g9.md). Supervisionar a janela AppKit já existente por PID, recibo inicial e fechamento após o último quadro. Transferir ao worker só os eventos privados de apresentação e resize. Retirar a sessão por perda do apresentador e manter o pedido de finish vivo até o retorno da atividade.
  - [x] G9.9 Acoplamento com a autoridade de janelas (seção 10 do [plano](../docs/architecture/quickcore.md)), pelos códigos da captura do G9.1.
    - [x] G9.9.1 `display` 1, 5, 41 e 55 ([display_manager.rs](../src/subsystems/android/display/display_manager.rs)). O `DisplayInfo` r1 do display embutido é derivado da `DisplayConfiguration` (tamanhos, densidade, taxa e forma). Os demais campos são os que o r1 informa sobre o SurfaceFlinger do Aether: um modo, sem cutout, HDR nem cantos arredondados, e sempre ligado. Há um callback por processo, como no r1, retido até a morte do processo. Um novo registro só troca a máscara. Eventos que exigem `MANAGE_DISPLAYS` e callback nulo são recusados. **As 17 respostas capturadas saem byte a byte**: 13 `getDisplayInfo`, 2 registros, o espaço de cor e o `OverlayProperties`.
    - [x] G9.9.2 `window` 4, 41 e 73 ([window_manager.rs](../src/subsystems/android/display/window_manager.rs)):
      - `openSession` dá um nó próprio de `IWindowSession` só a processos iniciados pela composição. Os demais recebem a `IllegalStateException` do `Session` r1. O callback fica retido até a liberação do nó ou a morte do processo, e os nós não são reutilizados.
      - `getCurrentAnimatorScale` devolve o ajuste `animator_duration_scale`.
      - `hasNavigationBar` é falso.

      **As três respostas capturadas saem byte a byte**, com a máscara do G9.2. Os códigos de janela da sessão ficam com a [sessão de janelas](../src/subsystems/android/display/window_session.rs) (G9.9.3b.4). Até a composição do G12.5, o nó de sessão só responde a ping e interface.
    - Fato da captura: o Counter roda com escala de compatibilidade 0,9 (quadros de 1200×2667). A causa, lida no r1, é a falta de `etc/compatconfig` na sessão ([AET-170](170-configuracao-de-compatibilidade.md)). Os codecs e a autoridade de janelas tomam a escala do `CompatibilityInfo` como entrada.
    - [x] G9.9.3 `IWindowSession` 2 (`addToDisplayAsUser`, com `InputChannel`), 6 (`relayout`, com `SurfaceControl`), 10 (`finishDrawing`), 40 (`setOnBackInvokedCallbackInfo`) e 4 (`remove`), sobre a autoridade de janelas e o SurfaceFlinger Rust.
      - [x] G9.9.3a Codecs r1 da sessão de janelas ([window_parcels.rs](../src/subsystems/android/display/window_parcels.rs)):
        - leitura do `WindowManager.LayoutParams`, inclusive os dois booleanos de taxa de quadros que o r1 escreve sob flag;
        - escrita do `InputChannel` nativo, com nome, socket e token;
        - escrita do `InsetsState` de um display sem barras, cutout nem cantos, visto pela escala inversa do app (`InsetsState.scale` do r1: o `NO_CUTOUT` escalado vira um cutout vazio com a escala);
        - escrita de `ClientWindowFrames`, `SurfaceControl` (parte Java e nativa) e `WindowRelayoutResult`.

        **Os três `LayoutParams` capturados são lidos até o fim**, e as respostas do `addToDisplayAsUser` e dos dois `relayout` saem byte a byte, com a máscara do G9.2. Spans no título, insets fornecidos e parâmetros por rotação são recusados. O `ActivityWindowInfo` ganhou um escritor comum.
      - [x] G9.9.3b Autoridade da sessão: a camada e o cliente de composição no SurfaceFlinger Rust, o canal de entrada, `finishDrawing`, o callback de voltar e `remove`. Investigação de 19/12 (leitura de código):
        - **Fato:** o SurfaceFlinger Rust só admite três principais, definidos por uid e contexto SELinux fixos (`surface_flinger.rs`, `dispatch`): o `system_server`, a HOME e os probes 10009/10010. As camadas de uma janela de app são criadas pelo cliente de composição do `system_server`. A cena aceita canais de entrada só do uid 1000 e com escala 1,1111112 ([AET-170](170-configuracao-de-compatibilidade.md)).
        - **Fato:** na referência, o `InputDispatcher` do `libandroid_servers`, dentro do `system_server`, cria o par do canal e guarda o lado servidor. Ele recebe as `WindowInfo` do SurfaceFlinger como ouvinte. Sem o `system_server`, o regime QuickCore precisa de um dono para esse lado.
        - **Opções:**
          - (a) o principal da autoridade de janelas é admitido no SurfaceFlinger Rust como criador de camadas em nome do app, com dono e geração;
          - (b) a autoridade de janelas e a cena compartilham o estado no mesmo serviço hospedeiro, sem uma travessia Binder interna;
          - (c) entrada por um despachante Rust no protocolo `InputTransport` r1 (`InputMessage` sobre o par de sockets), com confirmação `finished` e ANR. Alternativa: hospedar o `libinputflinger` num processo nativo auxiliar.
        - **Decisão (19/12), aplicação da ordem de preferência do [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado), sem ADR novo:** (b) para camada e cena e (c) para a entrada.
          - (b) reaproveita uma autoridade que já existe (item 1 da ordem) e não cria principal Binder novo (critério 2 do QGK). A fronteira de segurança do SurfaceFlinger Rust fica como está.
          - (c) implementa a entrada em Rust (item 3). Hospedar o `libinputflinger` (item 4) exige vantagem demonstrada, que ainda não existe: o despachante dele depende da política que o `system_server` implementa por JNI e do ouvinte de `WindowInfo` do `libgui`.
          - **Condição de revisão:** se a etapa D mostrar que o despachante Rust não reproduz o observável da referência (lote de movimentos, reamostragem, ANR, foco), reabrir o item 4 com custo medido.
          - Continuam pendentes para a etapa D: medir na referência a ordem `addToDisplay` → `setInputWindows` → `finishDrawing` e comparar o `InputMessage` com teste diferencial. Depende do ADR 066 e do G11.
        - [x] G9.9.3b.1 Codec r1 do `InputMessage` ([input_message.rs](../src/subsystems/android/display/input_message.rs)). Escreve tecla, movimento (só os `pointerCount` ponteiros, `PointerCoords` por `BitSet64`), foco e modo de toque. Lê `finished` e a linha do tempo gráfica, com as validações do r1 (tamanho exato e apresentação depois da GPU). Os padding ficam zerados, como no `InputPublisher` r1. O HMAC fica zero, porque o app só o confere por `InputManager.verifyInputEvent`, fora deste recorte. **Os 8 testes repetem os offsets e tamanhos do `StructLayout_test.cpp` r1**: tecla 96, ponteiro 144, movimento 160 + 144·n, mensagem máxima 2472, foco e modo de toque 8. Leitura de código, não teste diferencial: o formato ainda precisa ser comparado com a referência na etapa D. O codec também serve de oráculo se a condição de revisão levar ao item 4.
        - [x] G9.9.3b.2 Camada da janela de app no estado compartilhado com a cena ([window_authority.rs](../src/subsystems/android/display/window_authority.rs)).
          - `open_app_window` cria o que o `WindowSurfaceController` r1 cria: uma camada de buffer oculta, com `OWNER_UID`, `WINDOW_TYPE` e `OWNER_PID` do app, sob um contêiner no display que leva o fator de compatibilidade. A referência mostra a mesma forma: camada #49, `0x44004`, com 3 metadados.
          - O dono é `AUTHORITY` (0). Nenhum cliente Binder pode tê-lo, porque `connect` recusa o pid 0. Assim, um cliente com o mesmo pid do app não altera a janela.
          - `show_app_window` só aceita o canal do app para o qual a janela foi aberta, recortado pelo próprio contêiner. A cena confere o produtor pelos metadados. `close_app_window` cuida do `remove` e da morte do processo.
          - Fator fora do conjunto r1 é recusado.
          - O SF passa a chamar `released_reference`. Uma camada da autoridade sobrevive às referências do app, como o `SurfaceControl` do WMS no r1, e só aposenta o produtor. Para as demais camadas, o comportamento é o de antes.
          - Testes: o ciclo abrir, mostrar, travar, perder referências e fechar, a escala 0,9 com região do display inteira, e as recusas.
          - O cliente de composição do app (o `client` do `SurfaceControl`) entra com a sessão (G9.9.3b.4), pelo `connect` que já existe.
        - [x] G9.9.3b.3 Despachante Rust sobre o par de sockets ([input_dispatcher.rs](../src/subsystems/android/display/input_dispatcher.rs)). É uma conexão por janela, sobre um `PacketStream`: o Darwin não tem `SOCK_SEQPACKET`, e o convidado vê a outra ponta como um por meio do `publish_input_channel`, que já existe.
          - A sequência começa em 1 e nunca usa 0. Todo evento, inclusive de foco e de modo de toque, espera o `finished` do próprio seq, em qualquer ordem. Um `finished` sem evento correspondente é ignorado, como no `finishDispatchCycleLocked` do r1.
          - O ANR acontece quando o evento mais antigo passa dos 5 s do `WindowInfo`. A fila tem limite de 64. A conexão quebra quando o app fecha a ponta. Um evento vindo do app é recusado.
          - Testes: numeração e respostas fora de ordem, ANR pelo mais antigo, limite da fila, quebra e recusa, linha do tempo.
          - **Para a composição (G12):** o domínio Binder hoje só deixa um canal de entrada sair de uma resposta do principal `SystemServer` (`domain.rs`, `parcel.input_channel`). No regime QuickCore, quem responde ao `addToDisplayAsUser` é a autoridade de janelas no serviço hospedeiro. A regra passa a admitir esse principal, e só nesse regime, sem afrouxar as demais condições: resposta com arquivos, `window_add` do chamador e `window_channel()` válido.
        - [x] G9.9.3b.4 Sessão: `addToDisplayAsUser`, `relayout`, `finishDrawing` (chama `window_drawn`), callback de voltar e `remove` ([window_session.rs](../src/subsystems/android/display/window_session.rs)).
          - Pela decisão (b), a sessão age direto sobre a `WindowAuthority` do compositor. Os nós dela (token do canal e cliente de composição do app) saem do contador do próprio SurfaceFlinger. O `SurfaceControl` passa a levar nós locais, e não handles: o tipo do objeto muda, o resto do parcel não.
          - `addToDisplayAsUser` só aceita a janela base da atividade de um processo admitido pela composição: token da atividade, display 0, usuário do uid, uma janela por processo. A autoridade abre a janela oculta com o fator de compatibilidade, cria o par do canal, guarda a ponta servidora numa `Connection` e devolve a do app com `ADD_FLAG_IN_TOUCH_MODE | ADD_FLAG_APP_VISIBLE` (3). O `IWindow` fica vigiado, e a morte dele fecha a janela.
          - `relayout` só visível. O primeiro devolve `RELAYOUT_RES_FIRST_TIME | RELAYOUT_RES_SURFACE_CHANGED` (3) e os seguintes 0, com o quadro na escala inversa do app. O formato é `TRANSLUCENT` para janela com aceleração por hardware, como no `WindowStateAnimator` r1. Esconder a janela fica com o caminho de parada (G9.8).
          - `finishDrawing` lê a `Transaction` pós-desenho (codec novo) e só aceita uma que não muda nada, como a da referência, que só nomeia a transação do app que incorporou. O primeiro mostra a janela com o canal e informa o pid para o `window_drawn`. Os seguintes não repetem.
          - O callback de voltar fica registrado (codec `OnBackInvokedCallbackInfo`). O despacho de voltar entra com o caminho de entrada, na etapa D. `remove` fecha a janela, desconecta o cliente de composição e fecha o canal. Um token desconhecido é ignorado, como no `removeClientToken` r1.
          - Os erros que o r1 devolve como resultado negativo (`ADD_BAD_APP_TOKEN`, `ADD_DUPLICATE_ADD`) saem como exceção. Nenhum caso observado precisa do código, e os parâmetros de saída deles não têm captura de referência.
          - Constantes lidas no `WindowManagerGlobal.java` r1. Formatos lidos no `SurfaceComposerClient.cpp`, no `LayerState.cpp` e no `OnBackInvokedCallbackInfo.java` r1, todos de android-15.0.0_r1.
          - **Testes, sobre a conversa capturada do Counter (54, 59, 61, 64, 70, 79 e 80):**
            - a resposta do `addToDisplayAsUser` é igual à captura no resultado e em tudo depois do canal;
            - a do primeiro `relayout` é igual à captura em tudo depois do nome da camada;
            - o canal entrega uma mensagem de foco ao app, e o app vê o canal fechar no `remove`;
            - as recusas cobrem outro uid, token alheio, processo não admitido, janela duplicada, `relayout` sem janela, desenho antes da superfície e janela escondida;
            - morte do `IWindow` e liberação da sessão fecham a janela.

            Leitura de código e captura, não teste diferencial. A ordem `addToDisplay` → `finishDrawing` → entrada ainda será medida na etapa D.
    - [x] G9.9.4 Os dois `scheduleEnterAnimationComplete` (`IApplicationThread` 44). Leitura do r1: sem transições do Shell (não há SystemUI), `ActivityRecord.setVisibility(true)` avisa uma vez que não há animação de entrada, e o `AppTransition` legado avisa de novo ao terminar. As duas chamadas levam o mesmo token, logo após o primeiro `finishDrawing`. A autoridade expõe `window_drawn()`, que envia as duas uma única vez e só com a atividade retomada. A sessão de janelas chama esse método (G9.9.3b). **A reencenação passa a reproduzir as 9 chamadas ao app, byte a byte.** Num aparelho com Shell, o aviso seria único pela `Transition`. A diferença é da referência sem SystemUI e fica registrada para a etapa D.
- [ ] G10. Fachadas e ofertas sob demanda.
  - [x] G10.1 As cinco fachadas observadas no Counter, num serviço com um nó por fachada ([facades.rs](../src/subsystems/android/facades.rs)). A resposta de cada uma foi tirada do código r1, para a capacidade inativa:
    - `accessibility` 3, 19, 25 e 26: sem serviço de acessibilidade, UI automation nem tracing, e com as configurações seguras padrão, o estado do cliente, os eventos relevantes e os tempos recomendados são 0. O destaque de foco usa os recursos r1: 4 dp na densidade do display (11 px a 420 dpi, por `complexToDimensionPixelSize`) e `#bf39b500`.
    - `input_method` 1, 13 e 25: o cliente registrado é retido, com notificação de morte. Sem método de entrada selecionado, um início com janela, editor e usuário 0 recebe `InputBindResult.NO_IME` pelo `onStartInputResult` (`IInputMethodClient` 2), com o `startInputSeq` do pedido. O tracing do IME fica desligado.
    - `connectivity` 32: sem proxy global nem rede, o proxy de qualquer rede é nulo.
    - `network_management` 31: o app pode repetir a própria política de cleartext padrão (`ACCEPT`), sem efeito. Outro uid exige `NETWORK_STACK`, e outra política exigiria o netd. Os dois casos são recusados.
    - `voiceinteraction` 51 (oneway): sem serviço de interação por voz, os eventos de atividade são aceitos e descartados.

    **As nove respostas capturadas e o `onStartInputResult` saem byte a byte**, e os quatro oneway são aceitos (`the_captured_answers_are_reproduced`). Os casos fora desses recortes são recusados com `UnsupportedOperationException` e registrados como `unanswered`: cliente desconhecido ou morto, outro app, outro usuário, início sem janela ou sem editor, e política de cleartext de outro uid ou diferente de `ACCEPT` (`what_the_facades_cannot_answer_is_refused`). O foco da janela no início do IME depende do G9.9.
  - [ ] G10.2 As outras 12 fachadas da matriz B2: `audio`, `clipboard`, `font`, `location`, `notification`, `power`, `dropbox`, `serial`, `uimode`, `search`, `slice` e `usagestats`. O Counter não as chama. Antes de cada resposta, capturar a referência com um app do catálogo que as chame, como a calculadora ou o uptodown.
    - Descoberta de 19/12 (lote `20261219-215927-discover-g10`, [contagem](evidencias/169/binder-count-discover-g10.tsv)): na abertura e no fechamento, a calculadora não chama nenhuma das 12. Ela chama, fora do que a etapa C já cobre: `activity_task` 1 (`startActivity`, da Splash para a Main), `IActivityClientController` 15 (`finishActivity`), `package` 11, 14, 15 e 35, `activity` 31 (`publishContentProviders`), `user` 77 e `mount` 30 e 35. Elas entram no G9 e no G6 quando a calculadora for o primeiro consumidor. A próxima coleta usa o build `counter-audit` com o roteiro, para exercitar a interação.
  - [ ] G10.3 As 89 responsabilidades sob demanda, pelo mecanismo da [AET-125](125-qgk-servicos-sob-demanda.md).
    - G10.3a, instrumento de preparação implementado. Reconciliar as 89 linhas de B2 com as seis aberturas preservadas do build 55. Usar `service_inventory.inventory` para vincular oferta e primeiro despacho por nome e geração e distinguir o PID do app. Separar múltiplos nomes por classe e resolver constantes por classe. Recusar lote divergente, sessão ausente, repetida ou sem evidência, dono ambíguo e despacho sem oferta. O resultado orienta a revisão de donos, sem alimentar a política de execução. Reverter retirando só o instrumento e sua projeção.
    - [Resultado de 19/12](evidencias/169/ofertas-g10.md). 92 nomes, 87 com oferta observada nas seis aberturas do build 55 e cinco sem oferta registrada. Sem primeiro despacho observado nesses nomes. O cruzamento com A4 encontrou 43 arestas em 21 classes e 23 publicações diretas fora da cobertura. Os 10 unitários passaram. Falta conferir os cinco casos sem oferta e os quatro vínculos do ActivityManagerService antes de estabelecer os donos e integrar o ciclo de vida. A contagem de G10.3 não avança com a inspeção.
    - G10.3b, revisão por consumidor e operação. Cruzar as 43 arestas A4 com os pontos de consulta no Java r1, preservar distinção entre consulta e uso e separar os cinco nomes ausentes nos seis logs do build 55 por condição de perfil ou falha. Validar nome, classe, linha, proveniência e ausência de aresta perdida. O resultado serve para orientar composição e controles D. Sem ativação por tabela ou por APK. No vínculo de atividade, conferir se dados de identificação são necessários no target admitido e em que momento seriam usados. Recusar qualquer caminho não demonstrado antes de adquirir recursos. Reversão por recorte, sem mudar SystemServer.
    - G10.3c, vínculo do processo. No r1 `ActivityManagerService.attachApplicationLocked` usa o serial antigo somente para app não instantâneo com target abaixo de P. No catálogo atual (35 e 36) eliminar o argumento livre de serial, escrever `Build.UNKNOWN` pela regra r1 e recusar o caso legado sem dono antes de observar a morte do Binder. Não consultar o serial do Mac. Controles com targets 27, 28 e 35, flag instantânea, ausência de envio e de observador após recusa e igualdade com a captura G9. O acesso explícito por `getSerialForPackage` continua um contrato separado. Para concessões de URI, testar a recusa de dados, ClipData e extras na fronteira do Intent já existente. Etapa D deve comparar com a referência em sessão.
    - [G10.3d no modelo](evidencias/169/operacoes-g10.md). Separar consumidor e dono por PID e papel nas observações. Resolver a oferta delegada de window pelo objeto do compositor. Provar deduplicação, reoferta e colisão de nós sem alterar a aquisição ou o gate de pacotes.
    - [G10.3e no modelo](evidencias/169/operacoes-g10.md). Projetar getCurrentAnimatorScale na preparação visual autorizada. Usar Settings da sessão e política efetiva de animação, sem iniciar PowerManager ou acrescentar chaves a bind. Testar ausência, limites, valores inválidos, política e falta de provedor. Em D comparar resposta do compositor e referência com escala alterada e desativada.
    - [G10.3f no modelo](evidencias/169/operacoes-g10.md). Filtrar gênero gramatical antes de copiar Configuration para bind, processo e atividade. Consumir preferência do app ou propriedade do perfil e consultar a autoridade de permissões somente quando a flag e a ausência de override exigirem. Impedir exposição do sistema sem autorização de entrega. Conferir sonda com valor global distinto, UID desconhecido, grant insuficiente e valores inválidos. Em D comparar configuração de processo e override de atividade com r1.
    - [G10.3g por consumidor](evidencias/169/operacoes-g10.md). Atribuir as chamadas de armazenamento nas capturas G5, G9 e G10 por método e consumidor. Separar reconciliação do sistema e abertura de um pacote já instalado.
    - [G10.3h por consumidor](evidencias/169/operacoes-g10.md). Distinguir as chamadas do produtor ao alocador e a primeira requisição EGL.
    - [G10.3i por consumidor](evidencias/169/operacoes-g10.md). Oferta de display e aquisição do callback.
    - [G10.3j por consumidor](evidencias/169/operacoes-g10.md). Consultas ao pacote sem iniciar o SDK sandbox.
    - [G10.3k por consumidor](evidencias/169/operacoes-g10.md). Ofertas da sessão sem inicializar IME ou rede.
    - [G10.3l por consumidor](evidencias/169/operacoes-g10.md). Modo de toque sob demanda no display do app.
    - [G10.3m por consumidor](evidencias/169/operacoes-g10.md). Fontes pré-instaladas no vínculo visual.
    - [G10.3n por consumidor](evidencias/169/operacoes-g10.md). Grupos de packages.list apenas no escritor.
    - [G10.3o por consumidor](evidencias/169/operacoes-g10.md). DeviceConfig no primeiro ponteiro.
    - [G10.3p por consumidor](evidencias/169/operacoes-g10.md). Estado do usuário na aquisição de SharedPreferences.
    - [G10.3q por consumidor](evidencias/169/operacoes-g10.md). Identidade da Activity do próprio aplicativo.
    - [G10.3r por consumidor](evidencias/169/operacoes-g10.md). Consulta ao provedor privado e publicação pelo processo.
    - [G10.3s por consumidor](evidencias/169/operacoes-g10.md). Preservar ADR 021, recusa de elevação do app e negativo AET-030. Comparar precedência Mach, classe QoS e prioridade relativa, disco, latência, nice do processo e thread vizinha antes, durante e após restauração em pthread descartável. Nenhuma concessão nova.
    - [G10.3t por consumidor](evidencias/169/operacoes-g10.md). Consulta de serviço ausente pelo próprio aplicativo.
    - [G10.3u por consumidor](evidencias/169/operacoes-g10.md). Resolução implícita de provedores por ação.
    - [G10.3v por consumidor](evidencias/169/operacoes-g10.md). Volume primário ausente e diretório externo recusado.
    - [G10.3w por consumidor](evidencias/169/operacoes-g10.md). Transição explícita antes da primeira janela.
    - [G10.3x por consumidor](evidencias/169/operacoes-g10.md). Medir em threads descartáveis se a classe pedida atravessa a criação usada no clone Bionic, comparar prioridade base e verificar a filha depois da restauração. Sem alterar permissões, herança ou política em produção.
    - [G10.3y por consumidor](evidencias/169/operacoes-g10.md). Consumidor demonstrado em G12.5x. Publicar audio pela fachada da sessão. Responder à consulta 182 pelo estado r1 anterior a qualquer habilitação. Validar o pedido 51 unidirecional por usuário e efeito, respeitar o ajuste da sessão e distinguir efeito desativado de saída não concedida (ADR 071). Sem iniciar servidor, mixer ou dispositivo. Negar códigos alheios, contexto inválido e chamadas após revogação. Reversão pela retirada da oferta. Na D comparar com o Counter, sem confundir a consulta com reprodução.
    - [G10.3z por consumidor](evidencias/169/operacoes-g10.md). Fossify em NestedScrollView exige input. Projetar somente a estratégia de VelocityTracker na fachada da atividade a partir de DeviceConfig da sessão. Verificar ausência, override, interface, argumentos e códigos alheios. Em D comparar o primeiro toque com rolagem, demais operações e ciclo de vida. Reverter retirando a oferta. Sem alterar concessões de entrada ou escalonamento.
    - [G10.3aa por consumidor](evidencias/169/operacoes-g10.md). Histórico M06 76bd65b4, input 1, 24, 3 e 2 no Counter. Separar o mapa virtual da estratégia. Coletar a resposta r1 em sessão de referência explícita com uma tecla local, sem evento global. Exigir foco, log e resposta por id. Em C verificar ABI, primeira aquisição, morte do ouvinte e liberação. Não publicar lista vazia artificial, não aceitar injeção. Reverter pelo laboratório e recorte da fachada.
    - [G10.3ad por consumidor](evidencias/169/operacoes-g10.md). Expor no input 3 e 2 o teclado virtual do despachante local. Gerar dados tipados a partir do Virtual.kcm fixado e KeyEvent.java r1, conferir hashes, modificadores, fallback, ordem e ABI. A sessão só serializa o mapa sob consulta autorizada de -1. Ausente para outro id, negar objeto, SID inválido e injeção. Reverter os dois códigos juntos. Confrontar a referência do G10.3aa antes de aceitar, em D comparar texto e atalhos.
    - [G10.3ac por consumidor](evidencias/169/operacoes-g10.md). Fossify e71a9734 consulta input_method 36 ao ocultar IME. Para sessão sem IME, declarar ausência de rastreador em consulta vazia autenticada. Verificar Parcel, perfil, SID, objetos e operação vizinha. Reverter retirando o código 36. Em D comparar fluxo de ocultação e erros de transação com r1.
    - [G10.3ab por consumidor](evidencias/169/operacoes-g10.md). 9876ac69 Fossify, AbsListView exige content 2 em DeviceConfig. Aceitar somente URI canônica de namespace público da sessão, usuário 0, SDK e identidade conferidos. Reter um observador por handle até unregister, morte ou fim. Sem mutações, callbacks artificiais, contas ou sincronização. Controles de URI, objetos, usuário, identidade e recusa de escrita. Reverter pela oferta. Em D observar o menu, a janela subsequente e a liberação.
    - [Resultados G10.3b–c](evidencias/169/operacoes-g10.md). Revisão das 43 relações e controles locais do vínculo implementados. Composição das ofertas e validação pendentes.
- [ ] G11. Regime Híbrido.
  - [G11.1 no modelo](evidencias/169/hibrido-g11.md). Manifesto das sessões visuais administradas, a partir das decisões de produto já existentes. Registrar os donos previstos do núcleo e das operações de relógio e a indisponibilidade de câmera e classificador pela política efetiva. Separar oferta observada e política. Conferir IDs de B2 e recusar sobreposição nos testes, incluindo Counter, Input e terceiro. Sem nova transferência nem mudança da referência.
  - [G11.2 no laboratório](evidencias/169/hibrido-g11.md). No laboratório, relacionar a identidade do PID gerenciado a cada tentativa de oferta nas sessões preservadas. Recusar gerações repetidas, PID estranho, sobreposição, ausência inesperada e manifesto antigo para comparação. Não aprovar sessões ou medir ganho por oferta.
  - [G11.3](evidencias/169/hibrido-g11.md). Distinguir o dono de input do canal por janela. Confrontar B2 e oferta gerenciada única com o PID do proprietário. Manter input parcial no QuickCore e sem transferência nos regimes gerenciados. Controlar PID alheio, duplicação, ausência e revogação de display. Reversão conjunta dos manifestos e verificador.
  - [G11.8](evidencias/169/hibrido-g11.md). Investigar NetworkStack e tethering por intenção. Reusar a inspeção offline dos APKs autenticados para conferir as duas ações r1 e as duas variantes InProcess, mantendo o controle positivo do sandbox. Registrar eventual candidato, sem autorizar UID, rede ou publicação. Preservar as falhas de boot em D. Reversão restrita à instrumentação.
  - [G11.7](evidencias/169/hibrido-g11.md). AltitudeService.java:107 requer a declaração framework VINTF r1 de IAltitudeService/default v2 nas sessões gerenciadas. Selecionar apenas o fragmento upstream, preservar IStats, keystore e vendor e excluir o caminho direto. Conferir XML, resolução do nome DEX e PID, duplicação e omissão. Em D confrontar a oferta com o resultado de addService. Reverter fragmento e plano.
  - [G11.6](evidencias/169/hibrido-g11.md). HardwarePropertiesManagerService r1 exige nativeInit antes da oferta. Sem HAL térmica, declarar indisponibilidade e retornar coleções tipadas vazias somente após a autorização Java. Não exportar métricas do Mac. Atualizar o plano gerenciado e conferir PID único, ABI, símbolos e catálogo. D exige ausência de falha, oferta única, negação ao app normal e ausência de dados físicos. Reverter receita, lock, catálogo e plano juntos.
  - [G11.5](evidencias/169/hibrido-g11.md). Tratar a consulta global de conversão HDR de DisplayManagerService.systemReady nos dois regimes gerenciados. Responder pelo perfil SDR do adaptador JNI canônico, sem solicitar display, converter ou alterar o Java r1. Preservar os binários de A0 por nome e digest, conferir ABI, ELF, RELRO, donos, lock e reprodução. Em D exigir ausência da falha e observar o passo seguinte. Reversão conjunta da receita, lock e catálogo.
  - [G11.4](evidencias/169/hibrido-g11.md). Cruzar falhas explícitas no PID gerenciado com as tentativas de oferta. Separar declaração do recurso infravermelho no XML fixado, oferta e prontidão. Preservar falhas antigas em modo de observação e recusar comparação positiva mesmo com ofertas corretas. Controlar PID estranho, log vazio, erros novos, oferta sem prontidão e casos independentes. Sem caminho de inicialização novo, reversão no laboratório.
- [ ] G12. Regime QuickCore completo.
  - [x] G12.1 Broker: aceitar `SharedRegion::Settings` na resposta do principal da autoridade de configurações, além do `SystemServer`, com as mesmas condições de chamador (`settings_read`, arquivos permitidos, resposta não só de status). O principal só existe com a composição (critério 1 do QGK).
    - [G12.1a no modelo](evidencias/169/settings-g12.md). Na composição de settings, adquirir a região de geração somente no primeiro GET_global autorizado com rastreamento. Compartilhar a região por tabela, manter o escritor privado, provar ausência de criação em recusa, leitura simples ou preparação de coreSettings e soltar com a autoridade.
    - [G12.1b no modelo](evidencias/169/settings-g12.md). Exportar o nó anônimo do provedor com o endpoint da atividade, como na captura r1. O estado e as respostas continuam exclusivos de SettingsAuthority. Sem lookup, thread ou registro de serviço global. Conferir o retorno 30 e repetir as três leituras de geração, com negativa de outro PID e UID.
    - [G12.1c no modelo](evidencias/169/settings-g12.md). Conferir consumidor, operação, nó e autoridade na autorização da região no broker, mantendo a referência original separada. O vínculo não deve adquirir serviços para materializar o mapa de settings.
    - [G12.1d no modelo](evidencias/169/settings-g12.md). Exercitar a primeira captura GET_global no broker com o provedor hospedado, política simulada de fd use, negações de status, arquivos e leitura, descarte por cancelamento e região somente leitura no destinatário.
  - [x] G12.2 Removidas as expectativas de código morto na composição do G5 ao G9 com keystore. [Conferência](evidencias/169/cobertura-c.md).
    - [G12.2a no modelo](evidencias/169/vinculo-g12.md). Substituir o callback da operação 257 por consulta direta ao dono G7. Separar UID do processo consultado e UID de transporte. Exercitar grant, negativa, permissão nula, dispositivo virtual, visibilidade e as quatro respostas do Counter. Em D comparar no perfil real, sem ativar AppOps ou serviço global por causa da aresta.
    - [G12.2b no modelo](evidencias/169/vinculo-g12.md). Mover o dono das permissões do vínculo para a mesma sessão de atividade, conferindo UID e pacote. Registrar os dois nomes, publicar window após o compositor e só então entregar o pedido de parada ao supervisor. Recusar plano incompleto, identidade divergente, prazos inválidos e canal perdido antes da prontidão. Provar ciclo positivo no lote integrado.
    - [G12.2c no modelo](evidencias/169/vinculo-g12.md). Selecionar SessionProduct::Visual para o par hospedado validado sem criar canal ActivityLaunch. Recusar mistura de papéis, canal de propriedades do SystemServer, dono incorreto e display sem projeção ou revogado antes de abrir áreas. Revalidar na fronteira Binder. Preservar os produtos do adaptador. Em D comparar propriedades e recusas por regime.
    - [G12.2d no modelo](evidencias/169/vinculo-g12.md). Manter o APK verificado vivo até o fim da preparação. Reusar o controle de CE e DE, exigir a prova privada ICE1 e APP1 para a admissão direta e conferir novamente nome, versão e volume após a espera. Preservar a prova adicional do adaptador no caminho gerenciado. Testar troca, rótulo incorreto, inodes divergentes e cancelamento. Entrega real em D.
    - [G12.2e no modelo](evidencias/169/vinculo-g12.md). Verificar identidade, UID, SDK, componente exportado, autoridade de settings e permissões antes da criação do processo. Preservar conferência posterior do PID. Testar recusa antes de executar o comando com destinos incoerentes.
    - [G12.2f no modelo](evidencias/169/vinculo-g12.md). Compor a admissão direta com a projeção de arquivo do app e WorkerSpec, conferindo a reserva do volume e liberando canais em falha. Validar que processos e endpoints não são adquiridos em caso de recusa. Execução integrada em D.
    - [G12.2g no modelo](evidencias/169/vinculo-g12.md). O PID é necessário para preparar a janela, mas o convidado só pode iniciar após publicar activity, activity_task e window e entregar o controle de saída. Sincronizar o filho direto pelo pipe privado existente antes do linker. Cobrir EOF, comando errado e recusa de prontidão sem alterar o caminho gerenciado.
    - [G12.2h no modelo](evidencias/169/vinculo-g12.md). Abertura instalada sem reconciliação. Conferir CE e DE em installd por descritor, política, identidade e seapp do catálogo. Recusar ausências, troca de dono, modo ou rótulo e acesso negado, preservando caches e sandbox. A criação permanece no fluxo de instalação.
    - [G12.2i no modelo](evidencias/169/vinculo-g12.md). Distinguir prova de abertura da prova de criação no canal privado após ICE1. Exigir pacote, UID, SDK, inodes, EOF e unicidade. Manter o protocolo gerenciado e recusar intercâmbio. Preservar as demais exigências de volume e desbloqueio.
    - [G12.2j no modelo](evidencias/169/vinculo-g12.md). Vincular o pedido de abertura à mesma reserva de display e volume. Entregar a installd o descritor de data que Lease já mantém aberto, conferir catálogo e seapp e excluir duplicação de FD. Verificar por construção do comando, falha antes de ICE1 e tentativa de emissão dupla, sem iniciar Android.
    - [G12.2k no modelo](evidencias/169/vinculo-g12.md). Restringir a preparação interna de IVold ao listener da sessão, reset, usuário 0 de serial 0 e CE interno. Conferir nó, direção, flags, objetos, argumentos completos e ausência de descritor antes da política Binder. Preservar o bloqueio geral entre os papéis e excluir mídia, chaves, montagem e manutenção.
    - [G12.2l no modelo](evidencias/169/vinculo-g12.md). Enviar a sequência pelo endpoint da abertura, sem expor activity antes da preparação. Manter listener e sinal de preparação vivos, verificar erros, revogação e ordem de ICE1, CE e OPN1. Sem exigir mídia externa de apps sem consumidor.
    - [G12.2m no modelo](evidencias/169/vinculo-g12.md). Consumir ICE1, preparar CE no endpoint ainda sem nomes e reter a mesma conexão e a concessão de IVold até a drenagem. Conferir revogação antes de OPN1, canais, spawn e liberação. Falhas de canal ou de preparação não publicam serviços nem autorizam o convidado.
    - [G12.2n no modelo](evidencias/169/vinculo-g12.md). Compor o comando de vold após ICE1 com inventário validado, canal de geração e sem mídia. Observar a retirada do armazenamento durante o atendimento.
    - [G12.2o no modelo](evidencias/169/vinculo-g12.md). Executar installd e vold pelos comandos fixados somente ao abrir o instalado. Retirar installd após o testemunho e antes de ceder os canais ao filho. Reter vold até o fim da sessão visual. Tratar saída antecipada e falhas de entrega com coleta dos processos do recorte.
    - [G12.2p no modelo](evidencias/169/vinculo-g12.md). Acordar o compositor e a abertura direta pela publicação autorizada de servicemanager.ready. Tratar cancelamento anterior, pedido inválido, recusa da política e retirada. Preservar o atendimento do produto gerenciado.
    - [G12.2q no modelo](evidencias/169/vinculo-g12.md). Compor os pares e descritores por papel no domínio direto, com área privada e avaliador de política da mesma sessão. Testar posse, notificações e falha de preparação sem iniciar o convidado.
    - [G12.2r no modelo](evidencias/169/vinculo-g12.md). Supervisionar broker e registro até a saída do consumidor na mesma reserva. Exigir publicação e filho vivo, limitar espera e testar cancelamento, expiração e retirada com processos locais.
    - [G12.2s no modelo](evidencias/169/vinculo-g12.md). Vincular o alocador ao produtor visual após as provas de armazenamento. Exigir publicação VINTF em canal privado, recusar marcador inválido ou duplicado, encerrar após o produtor.
    - [G12.2t no modelo](evidencias/169/vinculo-g12.md). Compor reserva, domínio e atividade com o provedor ANGLE existente. Observar a primeira demanda sem consumir o protocolo. EOF sem SDK, bibliotecas verificadas somente sob demanda, retirada após o produtor e propagação de falhas.
    - [G12.2u no modelo](evidencias/169/vinculo-g12.md). Preparar área privada da reserva direta, boot-id, APEX do app, VINTF gráfico e inventário do volume sem provisionar pacotes, serviços ou propriedades privadas do SystemServer. Testar o recorte e a recusa de escrita sem autoridade.
    - [G12.2v no build 64](evidencias/169/regimes.md#build-64). Compor a sessão instalada na CLI, conferir proprietário ao retornar, recibos e falhas fatais antes de retirar os logs. Manter captura de laboratório fora do broker direto e negar instalação avulsa sem escritor.
    - [G12.2w no modelo](evidencias/169/vinculo-g12.md). Oferecer display pelo endpoint da sessão visual e vincular o nó local ao cache do app. Validar PID, UID, revogação, objeto local e retirada do callback na morte e no fim do vínculo. Manter window como handle do compositor.
    - [G12.2x no modelo](evidencias/169/vinculo-g12.md). Reutilizar o estado admitido e a leitura de SystemConfig no PackageManager. Separar inventário de propriedades e papel SDK sandbox das consultas de identidade, sem iniciar os serviços consultados. Recusar fonte indisponível.
    - [G12.2y no modelo](evidencias/169/vinculo-g12.md). Derivar do perfil fixado o pacote que oferece a interface SDK sandbox e os nomes de propriedades declaradas. Garantir que um APK novo ou alterado invalide o inventário. Tratar propriedades dos componentes do próprio aplicativo de forma conservadora.
    - [G12.2z no modelo](evidencias/169/vinculo-g12.md). Oferecer as cinco fachadas G10.1 no endpoint já autorizado, conforme o perfil de Settings. Usar a densidade vigente, reservar a referência IME na inscrição, retirar na morte ou drain e testar que um perfil fora do recorte não recebe resposta padrão.
    - [G12.2aa no modelo](evidencias/169/vinculo-g12.md). Separar os leitores de comparação dos codecs de produção. Remover supressões da composição com keystore, distinguir o escritor G6.7 e o evento TouchMode ainda sem produtor e verificar perfis com e sem keystore.
    - [G12.2ab no modelo](evidencias/169/vinculo-g12.md). Ligar a observação A8 ao broker direto apenas com logs completos e contar com AETHER_BINDER_COUNT=1. Conservar o arquivo de diagnóstico privado no dono. Não capturar parcelas, não emitir fim de contagem parcial e manter a tradução de window.
    - [G12.2ac no build 66](evidencias/169/regimes.md#build-66). Corrigir a projeção de /data/system antes do statfs e distinguir perda da conexão de prazo esgotado. Confrontar os dois manifestos manuais b65, acrescentar controles do produtor e do leitor nativo, preservar a recusa de recurso ausente e impedir autoridade ou serviço extra. Verificar build, Clippy e testes locais sem abrir app.
    - [G12.2ad no modelo](evidencias/169/vinculo-g12.md). Atender LIST_config do caminho de ponteiro pelo provedor da sessão. Restringir UID, prefixos públicos e overrides, conferir mapa Parcel, recusa e rastreamento sob demanda. Em D comparar toque, resize e imagem dos três regimes.
    - [G12.2ae no build 67](evidencias/043/cli.md). AET-043 mede entrada da CLI até apresentação, com retirada separada. Entrega pública 0.7.0+67 pelo ADR 078, inclui G12.2ad. Sem validação integrada.
    - [G12.2af no modelo](evidencias/169/vinculo-g12.md). [Provedor privado do processo](evidencias/169/operacoes-g10.md). Preparar aceitação de AMS 31 vinculada ao processo e só então entregar a lista em bindApplication. Recusar identidade divergente, colisão, autoridade inesperada, duplicação e referências vencidas. Preservar Counter sem provedores.
    - [G12.2ag no modelo](evidencias/169/vinculo-g12.md). IStorageManager 30 e 35 pela concessão CE viva. Ofertar mount somente no cache do processo. Reproduzir volume primário removido do produto sem montagem e SecurityException no caminho /sdcard medido. Conferir flags, usuário, UID, PID, SID, vínculo, localidade e revogação. Nenhum acesso a arquivos do host ou nova concessão.
  - [x] G12.3 Derivar da imagem o `ProviderInfo` do SettingsProvider (`ApplicationInfo` de pacote de sistema: uid 1000, `sharedUserId`, `privapp`). [Modelo conferido com a captura](evidencias/169/settings-g12.md). Ligação à sessão pendente.
    - [G12.3c no modelo](evidencias/169/settings-g12.md). Reunir coreSettings e a oferta de Settings da mesma sessão visual instalada. Validar o APK da imagem e usar uptime de criação antes de entregar os dados ao processo. Sem serviço, região ou pedido Binder antecipado. Comparar o modelo da imagem local à captura e testar a identidade antes de tocar na imagem. Em D conferir o holder efetivo.
    - [G12.3b no modelo](evidencias/169/settings-g12.md). Separar vínculo e aquisição do provedor. Autorizar o nó anônimo só depois do pedido 30 válido pelo processo ligado. Verificar PID, usuário, pacote e handle, repetição e leitura antes da aquisição. Manter a composição da imagem fora do atendimento Binder. Em D comparar a ordem com a captura.
    - G12.3a, confrontar o APK fixado por package_cache.lock com o ProviderInfo da resposta 30 em r1-counter-captures-g9. Reutilizar o AXML e a derivação G6 no dono de pacotes. Manter recusas de sharedUserId em apps comuns, exigir identidade, origem e atributos do provedor da imagem. Separar estado do scan, dados do manifesto e timestamp. Controles com APK alheio, perfil alterado, atributos não suportados e comparação integral do modelo. Nenhum acesso a arquivo por pedido Binder. Reverter sem afetar o regime original. Composição e prova de sessão separadas.
  - [x] G12.4 Entregar à autoridade de atividades os modelos de `bindApplication` e do lançamento: serviços comuns presentes no regime, `Configuration` do display, `coreSettings`, mapa de fontes e `ActivityInfo` do pacote. Composição inicial no [build 65](evidencias/169/regimes.md#build-65), com fontes pré-instaladas e mapa nulo no perfil G12.4o. Comparação funcional pendente.
    - G12.4a. AMS r1 2870–2918 e 4790–4794. Projetar no vínculo do app comum de usuário 0 apenas os serviços visíveis já retidos pela composição. Sem consultar o manager ou iniciar serviço no codec. Preservar ArrayMap e os 20 nomes da captura dentre 21 candidatos. Negativos com nome estranho, mapa vazio, duplicata, handle zero, identidade incompatível e processo isolado fora do perfil. A presença do mapa de fontes vem da própria região de leitura. Reutilizar a validação do transporte e testar ausência, tamanho, descritor gravável, ordem e liberação. A coleta do mapa pelo dono de fontes e a aquisição dos handles na sessão ficam separadas da codificação. Reversão sem mudar a oferta original.
    - [G12.4a implementada no modelo](evidencias/169/vinculo-g12.md). Sem consulta no vínculo. O controle confere o mapa e o descritor de fontes, sem produzir a região da sessão.
    - G12.4b. Construir a cópia inicial de coreSettings no dono G8 a partir de Store, sem exportar acesso a outras tabelas ao app. CoreSettingsObserver r1 79–212 e 265–325. Combinar apenas chaves listadas de Secure, System, Global, propriedades efetivas de DeviceConfig e padrões do produto. Sem observador, escrita ou serviço novo no perfil imutável. Testar valores ausentes, tabela incorreta, substituição, UTF-16, recusa de dados não representados e reprodução da mensagem G9. Integração deve provar a origem da vista efetiva, inclusive sobrescritas e geração, antes do vínculo.
    - [Resultado G12.4b](evidencias/169/vinculo-g12.md#configurações-iniciais). Cópia inicial com 20 valores reproduzida no modelo. Falta compor as vistas e padrões na sessão.
    - G12.4c. DisplayContent.computeScreenAppConfiguration e Configuration.reduceScreenLayout r1. Projetar o display lógico de sessão sem barras ou recorte, tela cheia e rotação nativa, em global, override completo e ActivityWindowInfo. Receber os campos não geométricos e as sequências do dono da sessão. Usar override também como merged só nesse perfil. Separar o fator de compatibilidade do app do cálculo de dp do display. Comparar mensagens 2, 22 e 61. Controles com dimensões, densidades, direção e classes distintas e configuração incompatível antes de abrir a janela. Reversão local, sem mudar SystemServer ou o canal de entrada.
    - [G12.4d implementada no modelo](evidencias/169/vinculo-g12.md#atividade-inicial). Derivar ActivityInfo do launcher no dono de pacotes a partir de Manifest e ApplicationInfo de G6. Conferir todos os campos com o LaunchActivityItem de G9. Recusar alias, ambiguidade, atributos e filhos sem modelo, pacote diferente e atividade não exportada sem afetar o inventário. A composição informa o perfil de memória. Sem iniciar serviço ou mudar o codec. Reverter a projeção sem tocar o volume.
    - [G12.4e implementada no modelo](evidencias/169/vinculo-g12.md#intent-visual). Projetar o Intent entregue pelo início explícito do perfil visual, sem consultar serviços. Aplicar ActivityStarter r1 2507–2517 e 3071–3111 ao pedido do launcher. Comparar captura 22, modos de documento e recusar componente, pacote ou UID divergente antes de observar a thread ou enviar dados. Sem mudar o caminho de referência.
    - [G12.4f implementada no modelo](evidencias/169/vinculo-g12.md#transação-inicial). Compor LaunchActivityItem do perfil visual com o manifesto, vínculo, geometria e identidade do registro. ActivityTaskSupervisor r1 931–939, ActivityRecord 10538–10545. Referrer shell só quando visível, tokens atribuídos pelo dono G9. Substituir a entrada de lançamento gravada na reprodução unitária e exigir os mesmos bytes e offsets, preservando a comparação com o original.
    - [G12.4g implementada no modelo](evidencias/169/vinculo-g12.md#mudanças-de-compatibilidade). CompatConfig r1 139–186 e CompatChange 238–258. Derivar listas ordenadas do vínculo com o SDK da plataforma e do app, sem overrides no perfil. Consumir XML autenticados de sistema, ART e permission, sem ativar APEX por procura. Conferir a lista histórica sem ART, novas projeções 35/36, conflitos e falhas de leitura. Reverter somente a projeção, preservando a publicação da AET-170.
    - [G12.4h no build 59](evidencias/169/regimes.md#build-59). Compor no percurso instalado ApplicationInfo e os dois vetores do perfil. Usar SystemClock.uptimeMillis (ApplicationInfo r1 1943 e 2019), com o mesmo relógio do convidado. Testar unidade, falha de relógio e recusa de início antes do processo. Evitar ativar configuração e permissões para a instalação temporária ainda indisponível.
    - [G12.4i implementada no modelo](evidencias/169/vinculo-g12.md#densidade-do-dispositivo). CompatibilityInfo do display do perfil visual moderno, sem TV, override do usuário ou provedor de escala. Usar as mudanças do app, a densidade do dispositivo de DisplayMetrics (independente da lógica) e a mesma tabela do compositor. Comparar a captura com inversão, o perfil AET-170 sem escala, dimensões alternativas e recusa de legado ou escala sem suporte na cena. Sem iniciar o compositor.
    - [G12.4j no modelo](evidencias/169/vinculo-g12.md). Verificar bindApplication com mapa de fontes no broker para o par hospedado. Recusar outro app, sentido inverso, código, processo ou direção incompatível. Preservar as condições da referência e a política de descritores.
    - [G12.4k no modelo](evidencias/169/vinculo-g12.md). Projetar o DeviceConfig r1 por chave consumida no vínculo, com precedência local antes da conversão de tipo. Cobrir valores nulos, vazios, sem base, inválidos, escopo de namespace e ausência de leitura do restante da tabela.
    - [G12.4l no modelo](evidencias/169/vinculo-g12.md). Reconhecer no ABX de SettingsState a seção de hashes posterior a settings, sem misturar registros, aceitar outras raízes ou alterar a política do leitor de pacotes. Testar arquivo truncado, injeção de setting na seção de hashes e repetição. Inspecionar somente a estrutura dos volumes existentes.
    - [G12.4m no modelo](evidencias/169/vinculo-g12.md). Derivar o chamador da tabela Global do ApplicationInfo admitido. Recusar UID fora do perfil e impedir que outro usuário com o mesmo appId adquira o contexto. Materializar o índice de chaves apenas quando a operação o requer.
    - [G12.4n no build 61](evidencias/169/regimes.md#build-61). Preparar coreSettings na CLI instalada a partir da reserva do volume, versões dos arquivos e perfil verificado. Reutilizar o dono Global, soltar as outras vistas, permitir apenas Config ausente. Recusar links, troca de origem, dados inválidos e recuperação pendente. Não escrever no volume, iniciar Android ou declarar suporte funcional.
    - [G12.4o no modelo](evidencias/169/vinculo-g12.md). Para o worker visual com font-assets.lock e sem atualizações de fontes, montar Start com o caminho r1 de fontes pré-instaladas. Validar PID, sequência, app, launcher e SDK, sem importar handles da referência. Preservar o caso com mapa compartilhado. Em D confrontar famílias, métricas e pixels com os mesmos artefatos e separar custo em G.
    - [G12.4p no modelo](evidencias/169/vinculo-g12.md). Separar a construção do comando visual e o filho supervisionado do transporte do adaptador. Manter admissão antes de receber os descritores, perfil de confinamento, ordem de Binder e EGL, stdin, controle e coleta. Testar o controlador de referência e o encerramento direto com filho local.
    - [G12.4q no modelo](evidencias/169/vinculo-g12.md). Derivar bind e launch da mesma configuração e do mesmo display. Amostrar uptime e elapsed conforme ProcessList r1 antes de criar o processo. Vincular a um filho vivo pelo PID e sequência, sem controles do adaptador. Conferir relógios, nome, UID, geometria variável, saída prematura e prazo de destruição com processo local.
    - [G12.4q1 no controle local](evidencias/169/vinculo-g12.md). No controle local do monitor de pressão, distinguir pipe aberto de EOF depois do finalizador durante criação concorrente de processos. Exigir o marcador, WouldBlock com escritor vivo e EOF após espera limitada. Sem mudança no monitor de produção.
    - [G12.4r no modelo](evidencias/169/vinculo-g12.md). Produzir escala e peso de fonte do vínculo a partir das mesmas tabelas de usuário e prova de imagem do coreSettings. Separar chaves do Bundle, verificar precedência, flag, valores negativos e conversões fora do perfil. Conferir propagação antes de gerar os dois layouts. Comparar configurações em D.
    - [G12.4s no modelo](evidencias/169/vinculo-g12.md). Centralizar a configuração do display lógico no perfil visual do Core. Broker e adaptador Python usam o mesmo padrão. Preservar largura e altura explícitas, limites de entrada e oráculos diferenciais independentes. Testar outra densidade, orientação, ausência, valor inválido e ambiguidade de segmento. Em D comparar os três regimes recompilados com o mesmo perfil.
    - [G12.4t no modelo](evidencias/169/vinculo-g12.md). Conferir a densidade estável em snapshots preservados. Usar PropertyReader e as regras de SystemProperties.getInt com precedência de qemu sobre ro e padrão r1. Distinguir ausência de área, inteiro inválido e erro de leitura. Testar prioridade, conversão, limites e modelo da imagem no perfil instalado. Em D comparar densidade e escala visíveis.
    - [G12.4u no modelo](evidencias/169/vinculo-g12.md). Projetar entrada, cor e modo de interface do produto visual sem serviços especulativos. Ler o método de entrada e o modo noturno no Secure conforme a conclusão do setup. Validar estados de economia, teclado, padrão da imagem e modo não modelado. Comparar bind e lançamento com a captura G9 e em D com o regime original.
    - [G12.4v no modelo](evidencias/169/vinculo-g12.md). Projetar system_locales do mesmo usuário no bind usando a lista herdada do produto quando ausente. Distinguir vazio, deduplicar e calcular direção com o primeiro idioma e força RTL. Recusar formatos fora do recorte. Comparar com G9 e em D com o regime original.
    - [G12.4w no modelo](evidencias/169/vinculo-g12.md). Construir a configuração inicial no vínculo a partir do perfil da sessão, sequências e tabelas. Eliminar o parâmetro de configuração integral. Conferir contra G9, rejeitar sequências inválidas e reservar a comparação funcional para D.
    - [G12.4x no modelo](evidencias/169/vinculo-g12.md). Resolver low RAM do launcher com a área de propriedades da sessão e a regra de ActivityManager. Compartilhar a leitura booleana com lmkd, preservar erros de área e testar curto-circuito de propriedades de desenvolvimento, variações de memória e perfil fixado.
    - [G12.4y no modelo](evidencias/169/vinculo-g12.md). Conferir a origem Shell do lançamento no registro de pacotes selado segundo AppsFilterBase e o estado do usuário, sem importar visibilidade de G9 ou criar consulta Binder. Cobrir origem ausente e divergente. Comparar em D.
    - [G12.4z no build 62](evidencias/169/regimes.md#build-62). Compor InitialActivity na CLI instalada com uma configuração por sessão e projeção única de compatibilidade. Conferir o ponto de parada sem worker para Counter e Calculadora, sem iniciar a validação D. Isolar os três regimes e reter os controles de aplicação recusada.
    - [G12.4aa no build 63](evidencias/169/regimes.md#build-63). Projetar o alias exportado MAIN/LAUNCHER com destino direto e anterior, sem tornar o destino público. Manter o componente do Intent, separar targetActivity, copiar tema e usar o ícone do alias. Recusar ambiguidade, redirecionamento, filtros e atributos não suportados. Controles locais e projeção dos APKs instalados. Em D confrontar ActivityInfo e Intent entregues com a referência.
    - [G12.4ab inspecionada](evidencias/169/vinculo-g12.md). Auditar no laboratório a origem e a cobertura das duas configurações de fontes do worker visual. Detectar falta de fonte ativa mesmo se também mencionada em família ignorada. Sem criar nova dependência do lançamento.
    - [G12.4ac inspecionada](evidencias/170/geometria.md). Conferir as geometrias de Counter antes e depois da AET-170 e no QuickCore. Cruzar alocação, escala do Mac e primeiro recibo sem tomar apresentação como evidência de pixels ou sucesso. Observar fontes e distinguir o processo que lê o XML. Casos negativos de divergência, descarte e revogação.
    - [G12.4ad · coleta falhou, ordem recuperada](evidencias/169/vinculo-g12.md). Coletar na referência os argumentos de startActivity e finishActivity da calculadora e a ordem de scheduleTransaction, vínculo, publicação e consultas. Necessário para implementar a troca de Activity no mesmo processo. Sem roteiro de entrada ou validação funcional. Conferir retirada e falhas separadamente.
    - [G12.4ae no modelo](evidencias/169/vinculo-g12.md). Projetar dados da Activity privada explícita no pacote vinculado. Recusar declaração ambígua, desabilitada ou com filhos sem modelo. Preservar identidade, exportação e afinidade.
    - [G12.4af no modelo](evidencias/169/vinculo-g12.md). Aceitar no gerenciador de janelas a substituição do token pelo publicador da sessão, mediante posse do anterior e sem janela ativa. Recusar replay, cliente alheio, callback e alias de token. Fixar o novo antes de retirar o anterior. Verificar referências e falha de aquisição.
    - [G12.4ag no modelo](evidencias/169/vinculo-g12.md). Em activity/authority conferir startActivity e finishActivity da G12.4ad por principal, thread, pacote, token, objetos e Intent. Projetar destino privado pelo dono do pacote apenas no pedido. Recusar extras, concessões e troca concorrente.
    - [G12.4ah no modelo](evidencias/169/vinculo-g12.md). Integrar pausa, substituição e destruição antiga no mesmo processo. Separar tokens, estado e drenagem da sessão. Falha de transferência interrompe a transição sem fallback. Em D comparar as duas sequências com a referência, incluindo encerramento, morte e recusa.
  - [x] G12.5 Compor a sessão de janelas no serviço hospedeiro do SurfaceFlinger (decisão (b) do G9.9.3b):
    - [G12.5a implementada no modelo](evidencias/169/janelas-g12.md#identidade-da-sessão). Antes do roteamento, conferir UID e PID autenticados da sessão e a forma de entrega r1. Nos dois códigos oneway o broker entrega PID zero. Não permitir que outro PID do mesmo UID remova, crie ou redimensione janelas. Testar recusa anterior a efeito e a conversa G9 com a identidade real de transporte.
    - [G12.5b no modelo](evidencias/169/janelas-g12.md). Equilibrar a retenção de IWindow e IWindowSessionCallback. Um watch por callback vivo no mesmo processo, forget na última liberação ou morte, sem impedir a limpeza local por falha do transporte. Testar liberação parcial, repetição, remoção e morte, preservando o contador de nós e a ordem de autorização.
    - [G12.5c no modelo](evidencias/169/janelas-g12.md). Compor WindowManager e WindowSessions no modelo do hospedeiro. Uma tabela de processos, uma fonte de nós do compositor e uma cena emprestada por chamada. Roteamento de interface, códigos e drawn pelo nó real. Conferir abertura, janela, primeira apresentação, morte, recusa após liberação e contador intercalado. Preservar o caminho original sem registro automático.
    - [G12.5d no modelo](evidencias/169/janelas-g12.md). O token da atividade é local somente no próprio endpoint. Manter a forma Binder resolvida pelo broker na admissão da composição. Observar e reter o handle remoto, sem aceitar identificadores fornecidos pelo app como prova. Testar colisão numérica, troca no relayout, morte, substituição de PID e limpeza. A entrega autenticada do token continua necessária na composição.
    - [G12.5g no modelo](evidencias/169/janelas-g12.md). Exportar o nó de `window` do compositor somente após aquisição do token no próprio endpoint e admissão. A política fixada nega add de window_service ao compositor. A autoridade de atividades autorizada publica a referência remota uma vez. Separar os cookies dos listeners. Rotear respostas, mortes, liberação e revogação no dono da cena. Provar retirada de sessão e token sem dupla liberação. Preservar contador e serviços no caminho original.
    - [G12.5h no modelo](evidencias/169/janelas-g12.md). Transferir o token da atividade para o compositor no Binder, reter a resposta antes de liberar o buffer e publicar a referência remota pelo Service Manager original. Recusar handles alheios, respostas inválidas e falhas de política.
    - [G12.5k no modelo](evidencias/169/janelas-g12.md). Distinguir o PID do supervisor dos processos do Android no transporte do compositor e da atividade. Conferir o PID com o kernel depois da saudação. Recusar PID alheio e provar que a saída dos dois canais não substitui nem remove um membro do mesmo PID.
    - [G12.5l no modelo](evidencias/169/janelas-g12.md). Vincular uma única projeção ao display ativo de mesma geometria. No supervisor, exigir participante hospedado e cliente correspondentes, manager com prontidão, compositor interno e ausência do canal de launch original. Conferir política antes da autorização do app. Transferir o plano ao compositor existente sem novo worker. Cobrir negação, revogação, duplicidade, troca de app e de regime.
    - [G12.5m no modelo](evidencias/169/janelas-g12.md). O lookup de window depende da confirmação das publicações do compositor. Entregar um sinal único só à composição hospedada e aguardar apenas ao publicar window. Testar cancelamento dos dois lados, prazo, sucesso e segunda espera. Nenhum polling ou autorização por sinal.
    - [G12.5n no modelo](evidencias/169/janelas-g12.md). Romper o ciclo broker → PID da janela → worker → testemunho de installd → broker. Reservar display para o aplicativo admitido antes do PID. Entregar projeção uma vez após a admissão. Adquirir WindowManager no offer sem bloquear o compositor. Recusar outro app, revogação, entrega perdida ou repetida. Conferir prontidão antes e depois do PID e preservar as recusas de Binder.
    - [G12.5o no modelo](evidencias/169/janelas-g12.md). Incorporar a reserva antes do início do broker ao plano direto, verificar o display antes de conceder os endpoints e entregar a projeção do processo vivo. Impedir nova abertura ou publicação a partir de uma reserva desvinculada. Comparar a ordem em D.
    - [G12.5p no modelo](evidencias/169/janelas-g12.md). Entregar foco após finishDrawing da única janela local elegível. Identidade da camada, validação do canal e publicação antes da autorização de entrada. Recusar janela não focável, morte, repetição e colisão com foco remoto.
    - [G12.5q no modelo](evidencias/169/janelas-g12.md). Consumir respostas da conexão pela espera nativa do compositor, com o prazo do evento mais antigo. Tratar fechamento sem espera ativa, preservar revogação CE e retirar o display se o compositor direto morrer.
    - [G12.5r no modelo](evidencias/169/janelas-g12.md). Derivar a coordenada do gesto do display ativo. Conferir centro, bordas, orientação horizontal e recorte sem mudar as referências do laboratório (AET-170).
    - [G12.5s no modelo](evidencias/169/janelas-g12.md). Entregar teclado e toque localmente após foco, primeiro recibo e validação de camada, processo e canal. Preservar o listener e o formato remoto. Conferir origem, downTime e transformação de escala r1.
    - [G12.5t no modelo](evidencias/169/janelas-g12.md). Atender leitura e mudança do modo de toque do display da instalação. Exigir foco e identidade do remetente na mudança, publicar InputMessage 7 uma vez, refletir no próximo add e preservar o estado em falha.
    - [G12.5u no modelo](evidencias/169/janelas-g12.md). Eliminar a geometria fixa na conferência de crop do painel de entrada. Usar o display associado ao latch e recusar recorte de outra geometria. Conferir o pedido relayout inteiro antes de tocar a janela, incluindo a sequência final. Negativos de truncamento e controles de nova geometria.
    - [G12.5v no modelo](evidencias/169/janelas-g12.md). Seguir resize do AppKit ao ViewRoot, relayout, camada, região de entrada e recibo. Distinguir display lógico da área da janela. Preservar a identidade da superfície e isolar alterações indevidas. Não imputar o encerramento original ao redimensionamento sem evidência.
    - [G12.5w no modelo](evidencias/169/janelas-g12.md). Enviar a extensão em todos os quadros interativos pelo formato já aceito. A janela oculta deve aguardar o primeiro tamanho validado antes de solicitar layout. Preservar leitor anterior, teto de memória, preview, recibos e descarte dos descritores. Verificar transporte local com tamanho explícito, antigo, incompatível e fora dos limites. Reversão pelo emissor anterior.
    - [G12.5x no modelo](evidencias/169/janelas-g12.md). Diagnóstico de um clique solicitado em 20/12. Relacionar recibo, gesto, primeira recusa Binder ou exceção e retirada. Reusar app-script só no laboratório counter-audit com log integral, sem benchmark. Conservar validação do binário, PID, foco, leitura do drawable e autorização de cada operação. Um único toque local seguido de observação e fechamento, sem evento global. Coletar após a junção, preservar falha e adiar aceite. Reverter removendo a ligação do laboratório.
    - [G12.5y no modelo](evidencias/169/janelas-g12.md). Autorizar notificações Binder pelo UID e SID do domínio visual ativo com PID zero conforme o transporte. Separar das chamadas síncronas e conferir pacote, voz e áudio. Manter a análise dos campos de transação gráfica em G12.5z.
    - [G12.5z no modelo](evidencias/169/janelas-g12.md). Distinguir no prefixo r1 uma única camada de uma retirada de cache. Exigir objeto local traduzido e sequência para identificar a máscara sem expor o parcel. Preservar a recusa de transações fora do contrato, sem reter ou liberar buffers. Exercitar retirada simples, alterações, mistura, truncamento e ausência de tradução. Na coleta seguinte identificar a operação por máscara antes de decidir o suporte.
    - [Observação manual no build 72](evidencias/169/janelas-g12.md). Despachos de áudio e duas mudanças de tamanho com recibo. Valor do incremento, pixels do ripple e término integral pendentes.
    - ativar o registro com a autorização da composição no supervisor;
    - rotear os códigos de sessão para `WindowSessions`, com o contador de nós do compositor;
    - [G12.5f no modelo](evidencias/169/janelas-g12.md). Derivar a admissão remota do Start, conferir a mesma identidade do attach, escala e geometria de bind e launch. Recusar troca de PID no aviso de primeiro desenho e duplicata. Usar captura G9 e controles de plano divergente.
    - [G12.5i no modelo](evidencias/169/janelas-g12.md). Levar o primeiro desenho ao dono da atividade pelo token retido, sem outra fila. Conferir nó, SID, UID, entrega oneway e PID do processo da janela. Recusar outro emissor, forma inválida ou repetição sem alterar a sequência G9.
    - [G12.5j no modelo](evidencias/169/janelas-g12.md). Projetar os dados da janela antes da publicação sem emprestar Start durante o laço do compositor. Manter o PID real do publicador, recusar display divergente e consumir a admissão uma única vez, só após receber o token autenticado. A autoridade pode seguir para attach com a posse exclusiva do plano.
    - [G12.5e no modelo](evidencias/169/janelas-g12.md). Restringir a resposta com `input_channel` (G9.9.3b.3) ao par de principais da composição. Validar chamada e resposta, app distinto, sentido, oneway, código e interface. Manter o padrão do domínio original e as verificações de descritores. Ligar a seleção somente com a admissão real.

## Etapas D a G — validação, correção, revalidação e desempenho

- [ ] D. Primeira bateria integrada, com todas as falhas coletadas e classificadas.
- [ ] E. Correções em lote por causa compartilhada, sem soluções específicas de fixture.
- [ ] F. Revalidação seletiva e depois matrizes completas (ADR 084, controles negativos e M00).
- [ ] G. Comparação intercalada dos três regimes, com medianas, percentis e dispersão, e com os ganhos separados por origem.

## Resultados da etapa A

### Q1 — primeira passagem (19/12)

Tabela: [responsabilidades-q1.tsv](evidencias/169/responsabilidades-q1.tsv). Ela traz as 146 classes do `closure.tsv` com:

- se o serviço foi iniciado no build 54 (127 dos 128 serviços iniciados estão no mapa);
- as operações que alcançam a classe;
- o custo de fases de boot medido;
- um destino preliminar pelo ADR 085.

| Destino preliminar | Classes | Origem |
|---|---|---|
| Aether (autoridade Rust) | 14 | Candidatos `rust` da AET-125 |
| Aether (fronteira de processo) | 2 | `Installer` (installd) e `LockSettingsService` (credenciais) |
| Hospedeiro | 18 | Candidatos `host` |
| Omissão por contrato | 15 | Candidatos `eliminavel` |
| Sob demanda (QGK) | 90 | `upstream` que nenhuma das cinco operações alcança |
| A decidir, no caminho de uma operação | 7 | `upstream` alcançados: `AlarmManagerService`, `DevicePolicyManagerService`, `InputMethodManagerService`, `PackageInstallerService`, `PermissionPolicyService`, `StagingManager` e a base `SystemService` |

**Ressalva de método.** O alcance vem do fecho estático das raízes declaradas, como registrado na AET-116. JNI, reflexão, Binder, callbacks e broadcasts podem criar dependências que ele não vê. "Sob demanda" é, portanto, um candidato, não uma decisão. Cada item precisa de um consumidor medido (ou da ausência medida dele) antes de mudar de destino. O próximo passo do Q1 cruza a tabela com os consumidores Binder reais por operação: a contagem Binder sob demanda da AET-168 é o instrumento.

### A0 — baseline imutável do build 55 (19/12)

- **Fonte:** tag `baseline/b55` em 93032cec. `src`, `tests`, `tools` e `Cargo.*` estão idênticos até 8819ac34; os commits seguintes só mudaram documentação.
- **Insumos fora do git:** [baseline-b55.tsv](evidencias/169/baseline-b55.tsv) registra 7362 arquivos e 2.551.375.045 bytes: binários release, DEX fixados do framework-probe, `libandroid_servers` canônico, perfil AOSP, APEX e Store endereçada por SHA-256. A cópia está em `target/baselines/b55`, feita por clones APFS (sem custo de disco), somente leitura e com `.keep`. O binário de auditoria (`counter-audit`, 577766d8…) está em [baseline-b55-audit.tsv](evidencias/169/baseline-b55-audit.tsv). O build normal refeito depois dele deu o mesmo digest (17cb63ca…).
- **Conferência:** `python3 tasks/evidencias/169/baseline.py check b55` devolveu 0 arquivos alterados e 0 insumos vivos diferentes. O mesmo comando, a qualquer momento, diz o que mudou em relação à baseline.
- **Lote de medição fixado:** `target/differential/suites/aet-169/20261219-084249-baseline-b55` ([measure.py](evidencias/169/measure.py)), Mac15,12, macOS 27.0, usuário ocioso de 562 a 708 s e carga média de 3,4 a 7,2 (VS Code e WindowServer ativos). Seis aberturas públicas do Counter, todas com código 0 ([baseline-b55-launch.tsv](evidencias/169/baseline-b55-launch.tsv)). Valores em ms, contados desde `session.prepare`:

  | Intervalo | Mediana | Mín | Máx |
  |---|---:|---:|---:|
  | CLI até `session.prepare` | 627,4 | 547,1 | 1181,2 |
  | até `managed.spawn` (Core) | 503,1 | 474,9 | 520,0 |
  | até `package.offers.observed` (boot do SystemServer) | 4848,7 | 4604,2 | 5382,8 |
  | até `activity.spawn` | 8548,5 | 8138,7 | 10089,9 |
  | até o primeiro quadro apresentado | 10905,2 | 10686,1 | 12614,9 |
  | fechamento até `session.readiness.withdrawn` | 320,0 | 272,6 | 529,9 |

  Dezesseis workers em todas as aberturas. A memória do SystemServer não sai do `activation.jsonl`, porque a última amostra do worker `managed` é anterior ao exec. Por isso, a referência de memória e de CPU ociosa é o regime estacionário da [AET-168](168-auditoria-servicos-system-server.md): 803 a 855 ms de CPU a cada 40 s, footprint de 134 a 142 MiB e 133 threads do host. Os lotes `steady-b55` e `steady-b55-host` estão fixados.
- **Cliques: bloqueado pelo instrumento.** As duas sessões de 40 cliques com saída 0 reprovaram na verificação estrita do `counter_clicks.py`. O SurfaceFlinger registrou como visível o quadro 692, enviado ao apresentador logo antes do fechamento e nunca exibido. É a corrida de fim de sessão já registrada na [AET-152](152-latencia-de-interacao.md) no build 48. A verificação não foi relaxada. A terceira sessão foi revogada por perda de foco quando o usuário voltou (`counter failure=focus`), e o lote parou antes da quarta. **I-169-1:** o apresentador de auditoria deve fechar só depois que o quadro em voo for apresentado ou devolvido. A correção é de instrumento (C3) e será aplicada igualmente aos três regimes, com a baseline de cliques remedida a partir de `baseline/b55` mais o instrumento corrigido. A referência histórica até lá é o build 49: 44,5 ms de mediana do toque até a tela.

### A1 — auditoria das otimizações (19/12)

[otimizacoes-a1.md](evidencias/169/otimizacoes-a1.md) classifica 30 itens:

- 18 reutilizáveis integralmente, contando as partes R dos itens 4 e 12: transporte Binder, carregamento, memória, execução ARM64, gráficos, confinamento, artefatos, threads, QGK e as autoridades Rust existentes;
- 6 reutilizáveis com adaptação, em que a prontidão ou o efeito deixa de vir do SystemServer;
- 7 específicos do SystemServer: adaptador Python, HeadlessServer, JNI do r1 ligado, cache do parser, injeção de entrada pelo InputManager e o `ShutdownThread`;
- 2 dispensáveis.

Nenhuma otimização R ou A depende de código Java do SystemServer. Ficam dois contratos para a A4 e a A9: entrada entregue direto ao InputChannel do app e verificação de assinatura fora do PackageInstaller.

### A3 — consistência de `iniciado_b54` (19/12)

[iniciados_a3.py](evidencias/169/iniciados_a3.py) cruzou três sessões do build 55 com o `SystemServer.java` r1 (sha256 9c25841942a67ba8…). Cada bloco `traceBegin`/`traceEnd` foi mapeado às classes que ele inicia. Resultado em [iniciados-a3.tsv](evidencias/169/iniciados-a3.tsv), com as três sessões concordando em todas as classes:

- 136 iniciadas: 125 por `SystemServiceManager: Starting`, 8 por `SystemServerTiming` (entre elas `PackageManagerService`, `WindowManagerService`, `InputManagerService` e `SystemServiceManager`) e 3 por tag de log;
- 54 que a primeira passagem marcava "não" estão iniciadas. A coluna Q1 só contava as linhas `Starting` de uma sessão incompleta;
- 10 sem marcador:
  - 7 componentes internos de serviços iniciados: `UserController` e `ActivityTaskSupervisor` (AMS/ATMS), `DisplayContent` e `RootWindowContainer` (WMS), `InitAppsHelper`, `PackageInstallerService` e `StagingManager` (PMS);
  - a base abstrata `SystemService`;
  - `CameraServiceProxy` e `TextClassificationManagerService`, não iniciados porque o perfil do Aether publica `config.disable_cameraservice` e `config.disable_systemtextclassifier` (`properties/service.rs`). A Q1 marcava a câmera como iniciada.

**Consequência para a Q1:** a coluna `iniciado_b54` deve ser lida pela A3. "Sob demanda" continua sendo candidato até a A4.

### A4 — dependências invisíveis ao fecho estático (19/12)

[dependencias_a4.py](evidencias/169/dependencias_a4.py) lê as fontes r1 das 146 classes: `frameworks/base/services` (arquivo gitiles d62ed5cf…), `frameworks/base/apex` (bb449ffd…) e os 15 serviços Mainline de `packages/modules`. Para cada classe considera o próprio arquivo e os do mesmo diretório com o mesmo prefixo. Resultado em [dependencias-a4.tsv](evidencias/169/dependencias-a4.tsv), com estas colunas:

- chamadas internas por `LocalServices`, resolvidas para a classe que publica a interface;
- nomes Binder usados, resolvidos para quem os publica;
- métodos JNI;
- ações de broadcast escutadas;
- callbacks registrados;
- reflexão;
- trabalho agendado (alarmes, jobs, mensagens atrasadas, executores);
- dependentes iniciados no boot.

É leitura de código por padrões, não teste diferencial. Cada aresta precisa de caso diferencial antes de uma transferência.

| Destino da Q1 | Classes | Com dependentes iniciados | JNI | Broadcasts | Callbacks | Agendado |
|---|---:|---:|---:|---:|---:|---:|
| Aether (autoridade Rust) | 14 | 8 | 0 | 7 | 12 | 11 |
| Aether (fronteira de processo) | 2 | 1 | 0 | 1 | 1 | 2 |
| A decidir | 7 | 4 | 1 | 5 | 4 | 4 |
| Hospedeiro | 18 | 9 | 5 | 5 | 12 | 8 |
| Omissão por contrato | 15 | 5 | 1 | 6 | 12 | 6 |
| Sob demanda (QGK) | 90 | **28** | 5 | 31 | 49 | 28 |

**Conclusões:**

- **28 das 90 classes "sob demanda" são chamadas por serviços iniciados no boot.** Exemplos: `UriGrantsManagerService` (AMS, ATMS, Clipboard, Notification, Shortcut), `UsageStatsService` (Alarm, DPM, JobScheduler, Notification…), `DeviceIdleController` (Alarm, AMS, JobScheduler, Notification), `JobSchedulerService`, `TrustManagerService`, `RoleService` (AudioService), `ConnectivityServiceInitializer` e `StatsPullAtomService` (AMS). Elas saem da lista "sob demanda" pura. Cada uma precisa de uma destas saídas: fachada sempre presente com o contrato mínimo que o dependente usa, ativação pelo QGK no primeiro pedido do dependente, ou a transferência do próprio dependente.
- **Cinco classes de "omissão por contrato" têm dependentes:** `PinnerService` (StatsPull), `AdbService` (TestHarness), `DreamManagerService` (UiMode) e `LauncherAppsService` (Notification). Para elas, omitir exige um contrato de compatibilidade com esses dependentes. O caso `SystemServer` é artefato do mapa, porque é ele quem publica `SystemServiceManager` como serviço local.
- **Nove destinos "hospedeiro" têm dependentes:** Battery, Audio, Font, Location, Notification, Power, Thermal, DeviceStorageMonitor e TimeZoneDetector. Neles, a autoridade do hospedeiro precisa oferecer aos dependentes o mesmo contrato interno (`*Internal`) ou a mesma interface Binder.
- **Dependências nativas pedidas por serviços iniciados:**
  - já atendidas por autoridades Rust: `installd`, `vold` e `gatekeeper`;
  - `storaged` parcial: o Rust atende só `onUserStarted`, e o StatsPull pede também estatísticas;
  - ausentes: `logd` (LogcatManager), `dumpstate` (Bugreport), `apexservice` (BinaryTransparency), `incident` e `platform_compat` (PMS).
- **Mainline:** `STATS_MANAGER`, `CONNECTIVITY_SERVICE` e `ROLE_SERVICE` são pedidos por serviços do núcleo, o que liga `StatsCompanion`, Connectivity e Role ao boot.
- O JNI se concentra em `HintManagerService` (13), `PowerManagerService` (7), `VibratorManagerService` (7), `SensorService` (6) e `AlarmManagerService` (5). Esses são candidatos naturais a hospedeiro ou Rust, já que a parte nativa é o contrato com o hardware.

### A2 — inventário integral das responsabilidades (19/12)

[responsabilidades-a2.tsv](evidencias/169/responsabilidades-a2.tsv), gerado por [inventario_a2.py](evidencias/169/inventario_a2.py), tem uma linha por classe das 146. Reúne a Q1, a A3 e a A4 com o que a fonte r1 declara:

- responsabilidade, na primeira frase do Javadoc (128 classes; 18 não têm Javadoc de classe);
- contratos publicados, Binder e locais;
- estado persistente (17 classes);
- permissões verificadas;
- threads próprias (32 classes, para cruzar com a CPU por thread da AET-168);
- ganchos de boot e de usuário;
- ganchos de encerramento;
- operações e custo de boot da Q1;
- domínio, autoridade do Aether e capacidade do macOS (A9).

Os consumidores diretos são os dependentes da A4 e os nomes Binder publicados, que os apps alcançam pelo SDK. O custo em execução por responsabilidade fica com a A8. A coluna de estado persistente reconhece só os padrões `AtomicFile`, XML e `/data/system`. Ela não vê nomes montados em tempo de execução (por exemplo, o `userlist.xml` do `UserManagerService`), e a A7 completa essa parte.

### A9 — Host Native First por domínio (19/12)

[host-native-a9.md](evidencias/169/host-native-a9.md) com a junção [dominios-a9.tsv](evidencias/169/dominios-a9.tsv). São 16 domínios e cada classe está em exatamente um. Propostas para a etapa B:

- **Núcleo fundamental do QuickCore:** processos e ciclo de vida, gerenciamento de aplicativos e permissões. São 57 classes, 51 iniciadas, e concentram 17 das 24 classes com operação.
- **Autoridades existentes estendidas:** janelas, entrada (despacho direto ao InputChannel), energia e armazenamento.
- **Hospedeiro:** áudio (AET-153), localização e tempo, rede, notificações e temperatura.
- **Omissão por contrato com recusa limpa:** estatísticas e diagnóstico (o laço do statsd medido na AET-168), sensores e câmera.
- **Fachadas mínimas obrigatórias** para as classes com dependentes no boot (A4).

### A8 — custos por responsabilidade (19/12, parcial)

**Boot.** [custos_a8.py](evidencias/169/custos_a8.py) lê as linhas `SystemServerTiming` das seis aberturas da baseline. Mapeia cada bloco `traceBegin`/`traceEnd` do r1 às classes que ele inicia e calcula a mediana por classe ([custos-a8-boot.tsv](evidencias/169/custos-a8-boot.tsv)). Os blocos que iniciam mais de uma classe são marcados e ficam separados: `StartActivityManager` (ATMS e AMS, 287,5 ms) e `InstallSystemProviders` (SettingsProvider pelo AMS e `DeviceConfigInit`, 201,5 ms). Nos totais por domínio, o bloco compartilhado é dividido em partes iguais.

| Domínio | Boot (ms, mediana) |
|---|---:|
| Gerenciamento de aplicativos | 1438,5 (dos quais `StartPackageManagerService`: 1329,5) |
| Processos e ciclo de vida | 559,5 |
| Permissões e identidade | 230 |
| Rede | 181 |
| Janelas e displays | 121,5 |
| Áudio e multimídia | 121,5 |
| Energia | 93,5 |
| Notificações | 89,5 |
| Entrada | 66,5 |
| Conteúdo e dados | 56 |
| Localização e tempo | 42,5 |
| Estatísticas e diagnóstico | 42 |
| Armazenamento | 37,5 |
| Sensores | 15 |
| Temperatura | 2 |

As classes somam 3,1 s dentro de um `StartServices` de 4435,5 ms (mediana). O restante fica nas fases e em trabalho fora de blocos por classe: `InitBeforeStartServices` 569 ms, `PhaseActivityManagerReady` 363 ms e `OnBootPhase_*` 351 ms. O PackageManagerService sozinho custa 43% do boot por classe, quase todo na varredura de pacotes, que o catálogo assinado do Core já conhece.

**Repouso.** Vem da AET-168 (lotes `steady-b55`): de 803 a 855 ms de CPU a cada 40 s. Cerca de 45% está na `socket_writer_queue` do libstatssocket (domínio de estatísticas, omissão por contrato), cerca de 25% no poll do TetheringManager (rede) e de 50 a 60 ms no `android.bg`, que é compartilhado.

**Falta:** a contagem de transações Binder por remetente, serviço e código. Os logs só guardam o primeiro despacho de cada par (`binder-first`). O contador sob demanda entra na C3 (instrumento, desligado fora da auditoria) e é pré-requisito da comparação da etapa G. A memória por responsabilidade não tem como ser atribuída dentro de um só processo. A comparação entre regimes usa o footprint por processo.

### A7 — mapa de estado e de donos (19/12)

[estado_a7.py](evidencias/169/estado_a7.py) percorre o volume real do Counter instalado (`target/differential/installed-dev.aether.probes.counter/volume`, 7397 arquivos). Ficam de fora o código dos apps, os caches ART e o armazenamento de objetos do Aether. Os caminhos são normalizados e agrupados: 62 estados. Para cada estado, a tabela traz as classes r1 que citam o nome do arquivo e os arquivos Rust ou Python do Aether que também o citam ([estado-a7.tsv](evidencias/169/estado-a7.tsv)).

- 16 estados têm o dono entre as 146 classes, 33 têm dono em outra classe do r1 (SettingsProvider, `LockSettingsStorage`, `RecoverableKeyStoreDbHelper`, `SyncStorageEngine`, `TaskPersister`…) e 13 não têm literal no r1 (nomes montados em tempo de execução).
- Nomes genéricos (`job`, `stats`, `status`, `.lock`, `settings.xml`) geram coincidências falsas na coluna do Aether. A lista abaixo foi conferida à mão.

**Estados com dois donos em potencial.** São o ponto em que o regime Híbrido precisa declarar um dono único (ADR 085):

| Estado | Dono upstream | Onde o Aether já atua | Dono proposto no QuickCore |
|---|---|---|---|
| `packages.xml`, `packages.list`, `package-restrictions.xml` (vista da sessão em `session/data/system`) | PackageManagerService (`Settings`) | `protected.rs` dá à gravação de `packages.xml` e `package-restrictions.xml` uma vista privada da sessão sobre objetos verity, com primário, backup e reserva. O Core confere o registro exato em `packages.list` (`package_list.rs`, build 35), e o adaptador também confere (`session.py`) | Autoridade de pacotes do QuickCore. O Core escreve, e não só confere |
| `users/userlist.xml`, `users/0.xml` | UserManagerService | `protected.rs` aplica a mesma vista privada. O adaptador confere os registros (`session.py`, `USER_RECORDS`) | Autoridade de usuários do QuickCore |
| `settings_{global,secure,system}.xml` | SettingsProvider (APK do sistema) | `user_settings.rs` e `binder_grants.rs` leem e validam as invariantes | `user_settings` passa de verificador a dono |
| `locksettings.db`, `spblob/*` e `/keystore/*` | LockSettingsService e SyntheticPasswordManager | keystore e gatekeeper Rust guardam as chaves e os blobs sintéticos do Aether | Credenciais: o Aether fica com chaves e verificação, sem segunda cópia em `locksettings.db` |
| `recoverablekeystore.db` (`-wal`, `-shm`) | LockSettingsService (RecoverableKeyStoreManager) | `private_directory.rs` e `recovery.rs` concedem o índice WAL (AET-138) | A concessão continua genérica. A origem nomeada no SystemServer sai (A1, item 14) |
| `package_cache/*` | PackageManagerService | `package_cache.rs` semeia o cache do parser (A1, item 16) | Some com o PackageManager no QuickCore |
| `last-fstrim`, `job/` | StorageManagerService, JobSchedulerService | `volume.rs` e `private_directory.rs` admitem esses dois caminhos | Agendamento no QuickCore. O fstrim é omitido, porque o APFS cuida |

Os demais estados têm um só dono upstream e nenhum leitor no Aether. Uso e estatísticas (`usagestats`, `procstats`, `batterystats`, `battery-history`, `power-stats`, `dropbox`, `syncmanager-log`, `netstats`, `watchlist_*`) acompanham o destino de estatísticas da A9. Contas, `healthconnect`, `recent_tasks`, `persisted_taskIds`, `appops_accesses`, notificações, atalhos e overlays acompanham o destino do domínio de cada um. O `appops_accesses.xml` é do AppOpsService, no grupo do AMS. Ele é estado de permissões e vai com o núcleo de permissões.

### A5 — revisão dirigida (19/12)

[revisao-a5.md](evidencias/169/revisao-a5.md) cobre permissões, integridade, concessões de URI, identidade, notificações, áudio, armazenamento e tarefas em segundo plano. Para cada área registra o dono r1, o que uma abertura da baseline mostra, o que o Aether já tem e a proposta para a B.

- **Questão aberta para a B:** a decisão de permissão em tempo de execução. O PermissionController (UID 10006) é recusado seis vezes pelo zygote e não tem caminho na sessão. As alternativas são política do catálogo, consentimento do hospedeiro ou modo Developer.
- **Lacuna de contrato no regime de referência:** o plano de controle de áudio Rust recusa índices de volume (EINVAL em `setStreamVolumeIndex`, 32 vezes, e em `setVolumeIndexForAttributes`, 15 vezes). Vai para a correção em lote da etapa E, junto com a AET-153.
- **Recusas sem contrato limpo, com custo em cada sessão:**
  - fs-verity com EACCES em `runtime-permissions` e `roles`;
  - `storaged` em laço de nova tentativa, porque só sobe no modo de restauração;
  - zygote recusando processos não admitidos, com dez pilhas;
  - `NetworkStats` sem BPF;
  - HOME ausente;
  - Bluetooth nulo;
  - `dropbox` consultado 126 vezes antes de existir.

  Cada uma precisa de recusa limpa ou de um dono. No regime QuickCore, a maioria some junto com o chamador.

### A6 — contratos usados por apps fora do catálogo (19/12)

[contratos_a6.py](evidencias/169/contratos_a6.py) lê o `SystemServiceRegistry` r1 (753ccf26…) e o `Context` r1. São 141 serviços registrados: 73 públicos no SDK, 33 `@SystemApi` e 35 `@hide`. Para cada um, [contratos-a6.tsv](evidencias/169/contratos-a6.tsv) traz manager, interface AIDL, nome Binder procurado, publicador entre as 146 e domínio (A9).

Os cinco APKs de terceiros que o mantenedor escolheu (calculadora Fossify, AOSP Music, Desk Clock, Fossify Music Player e F-Droid) foram lidos só pela tabela de strings dos DEX, sem executar código. O `javac` embute as constantes de `Context`, então um nome de serviço na tabela indica **uso possível**, não chamada provada. Nomes curtos (`user`, `power`, `window`) também aparecem em outros contextos.

- **41 serviços citados por ao menos um APK.** Os mais citados:
  - `window` (5);
  - `activity`, `audio`, `font`, `input_method`, `layout_inflater`, `notification`, `power` e `permission` (4 cada);
  - `accessibility`, `clipboard`, `input`, `display`, `location`, `uimode`, `autofill` e `locale` (3 cada).

  Todos caem nos domínios da A9, com destino proposto. Quatro atribuições pedem nota:
  - `window` e `input` aparecem publicados pela classe `SystemServer`, que chama `addService` para o WMS e o IMS;
  - `storage` é publicado como `mount` pelo `StorageManagerService`;
  - `permission` e `appops` são do `PermissionManagerService` e do AppOps, fora da lista das 146 por agrupamento.
- **Contratos citados sem publicador na sessão:**
  - `print`, `wallpaper`, `download` (provedor), `keyguard`, `usb`, `fingerprint`, `telecom`, `camera`, `sensor`, `vibrator`, `credential`, `autofill` e `translation`;
  - pelo contrato do SDK, `getSystemService` devolve `null`, ou o manager informa indisponibilidade, quando a capacidade não existe. Os apps decidem por `PackageManager.hasSystemFeature`.
  - **Consequência para a B:** a lista de recursos declarados pelo produto (`FEATURE_CAMERA`, `FEATURE_FINGERPRINT`, `FEATURE_USB_HOST`, `FEATURE_TELEPHONY`…) precisa concordar com os serviços presentes em cada regime. É o contrato de recusa limpa visto pelo app.
- **Consumidores além das fixtures:**
  - os dois players (AOSP Music e Fossify Music Player) citam `audio`, `notification` e `power`, o que confirma a prioridade da AET-153;
  - o Music Player e o F-Droid citam também `alarm`, `download`, `storage` e `shortcut`;
  - `usb` aparece no Music Player e na calculadora;
  - o Desk Clock cita só 6 nomes.
- **Fora do `SystemServiceRegistry`:** serviços que os módulos Mainline registram pelos próprios inicializadores, como `media_session` (MediaFrameworkInitializer), não entram nesta tabela. Eles ficam para a B, a partir dos inicializadores de cada módulo.

## Resultados da etapa B

### B1–B4 — arquitetura, matriz, apresentação e regimes (19/12)

[docs/architecture/quickcore.md](../docs/architecture/quickcore.md), revisão 2. A direção foi aprovada pelo mantenedor depois de uma revisão externa, cujas nove correções entraram no documento:

- **B1.** O QuickCore (`core/app`) compõe, supervisiona e conduz o ciclo de vida do ambiente. A semântica fica nas autoridades dos subsistemas: atividades, pacotes, permissões, usuários, configurações, gráfica e áudio. O documento traz a justificativa do critério 6 do QGK e as operações do QGK onde o contrato as exige (Cancel, Revoke, Try, Retain, Trim, Inspect e Reset). Gate OUT não é Free, e vários apps compartilham as autoridades. A resolução de capacidades é genérica, sem perfil por APK.
- **B2.** [matriz-b2.tsv](evidencias/169/matriz-b2.tsv), gerada por [matriz_b2.py](evidencias/169/matriz_b2.py) a partir de A2, A6 e dos primeiros despachos de app das seis aberturas da baseline. São 171 linhas:
  - as 146 classes;
  - 24 nomes publicados direto pelo `SystemServer.java`;
  - o SettingsProvider.

  Distribuição: sob demanda 89, fachada de compatibilidade 17, interna dispensável 15, legitimamente indisponível 14, já exercida pelo Aether 13, hospedeiro 11, fundamental 9 e exige investigação 3.

  As três que exigem investigação são SettingsProvider, ContentService e PermissionPolicyService. Há 31 dependências do tipo 1, necessárias aos apps.
- **B3.** `host_service` no Service Manager original, com o mesmo nome, descritor e códigos r1. UID e SID são autoritativos, e oneway não traz PID. Ordem oneway, reentrada, concorrência e morte viram critérios da C1. Decisão registrada no [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).
- **B4.** `enum Regime` num único ponto da composição, com os mesmos insumos nos três regimes. Cada sessão grava um manifesto com as responsabilidades ativas, eliminadas e indisponíveis, para separar redução de trabalho de ausência de funcionalidade. Nenhum nome é retirado silenciosamente. O núcleo só muda de dono no QuickCore.
- **Fato medido novo:** o SettingsProvider roda dentro do system_server. Na baseline, o PID 32831 abre o APK, e o installd usa UID 1000. Sem SystemServer, ele fica sem processo, e o dono de `settings` e de `content` é decisão aberta (seção 7).
- **Indisponibilidade ≠ contrato não implementado.** "Não encontrado" não é resposta padrão: `ActivityManager.getService()` falharia com NPE. A resposta de cada nome vem da referência com a capacidade ausente.

### B5–B7 — plano, tarefas coordenadas e validação (19/12)

- **B5** ([seção 10](../docs/architecture/quickcore.md#10-plano-de-implementação-b5)). Branch `quickcore/aet-169`, com o regime padrão SystemServer. São 12 grupos em ordem de dependência:
  - G1 instrumentos e G2 regimes;
  - G3 transporte, G4 tabelas AIDL e G5 Parcelables;
  - G6 usuários e pacotes, G7 permissões e G8 configurações;
  - G9 atividades, G10 fachadas e ofertas, G11 Híbrido e G12 QuickCore completo.

  O plano mapeia os pontos de composição existentes (`binder_services.rs`, `managed.rs`, `host_service.rs`, `zygote.rs`, `package_list.rs` e `readiness.rs`) e registra riscos e reversão por regime, grupo e interface.
- **B6** ([seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6)). As dez tarefas coordenadas foram reavaliadas, e cada arquivo recebeu a nota "Reavaliação pela AET-169":
  - AET-148 está concluída e é a base da composição;
  - AET-168 foi absorvida pela etapa A;
  - AET-125 vira o mecanismo das ofertas;
  - AET-153 vai para a autoridade nativa;
  - AET-154 é o conjunto de aceitação;
  - AET-156 continua no processo do app.
- **B7** ([seção 12](../docs/architecture/quickcore.md#12-validação-e-desempenho-b7)). A matriz funcional tem casos positivos e controles negativos por conjunto. O desempenho é medido com os regimes intercalados, contra os valores da baseline b55, e cada resultado leva o manifesto do regime.
- **Pendente antes da C:** a decisão de `settings` e `content` depende de prova no início do G8, e o G9 espera por ela. A1 e A8 se completam com o G1.

## Critérios de saída

- Cada responsabilidade do SystemServer com destino registrado e justificado.
- Nenhum estado com duas autoridades em qualquer etapa da migração.
- Os aplicativos do catálogo executam em produção sem o SystemServer original, com a suíte diferencial comparando contra a referência no laboratório.
- A baseline M00 e as regressões dos marcos anteriores preservadas.

## Riscos

- Subestimar dependências implícitas (callbacks, broadcasts, reflexão, JNI) entre serviços. Mitigação: retirar uma operação por vez sob diferencial, como no ADR 077.
- Trocar o monólito por um coordenador Rust global. Mitigação: autoridades por subsistema e QGK, nunca um "SystemServer em Rust".
- Divergência comportamental invisível aos testes atuais. Mitigação: casos diferenciais por contrato antes de cada transferência.
