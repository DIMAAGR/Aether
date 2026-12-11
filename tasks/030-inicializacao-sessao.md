# AET-030 — Compor uma sessão Android mínima

**Estado** — Em andamento.
**Dependências** — [AET-028](028-inventario-framework.md), [AET-029](029-binder-transacao.md), [AET-121](121-installd-rust.md), [AET-122](122-lmkd-rust.md).

## Entrega

Inicializar somente os componentes observados no caminho da fixture.

## Critérios de conclusão

- [ ] Registrar a ordem de inicialização e provar encerramento e limpeza em execução normal, falha parcial e timeout.
- [ ] Demonstrar que a fixture alcança a etapa esperada sem inicialização global de uma imagem Android.
- [ ] Compor os componentes upstream e as operações do host de forma estática, com autorização e posse por sessão. Registrar os componentes necessários ao recorte, provar encerramento e revogação em falha parcial e timeouts e verificar que a mesma composição funciona sem frontend gráfico. [Host Native First](../docs/compatibility/host-native-first.md)

Subcritérios de execução

- [x] Registrar a ordem do recorte Binder headless e observar prontidão, falha de admissão e expiração do leitor em sessões próprias. [Supervisão](#supervisão-do-recorte-binder)
- [x] Observar a revogação da prontidão e o recolhimento dos processos após a parada do SystemServer em FileObserver. [Controle](evidencias/030-binder-system-server.tsv)
- [x] Comparar com Android a ordem, os nomes e o cookie de movimento nas operações de diretório privado. [Prova](#eventos-de-diretório-privado)
- [x] Verificar filas isoladas com observadores simultâneos e entrega de IN_IGNORED entre threads. [Diferencial](#eventos-de-diretório-privado)
- [x] Observar o recarregamento de XML por RuleObserver e FirewallHandler durante a execução do SystemServer. [Prova](#recarga-de-regras-em-execução)
- [ ] Verificar decisões de permitir e bloquear no caminho que consulta PackageManagerInternal.
- [x] Observar o retorno ao SystemServer após a consulta original de disponibilidade de IncFS. [Prova](#serviço-incremental-e-início-do-powermanager)
- [x] Verificar asserções de repouso com posse individual, recusa de shell e revogação após morte, timeout e falha parcial. [Prova](#bloqueios-parciais-do-powermanager)
- [x] Executar a inicialização de energia até o início do DisplayManager e revogar também o bloqueio de autosuspend. [Prova](#inicialização-de-energia-e-dependência-do-display-padrão)
- [x] Conceder a configuração lógica a um único participante e verificar negação cruzada, morte e revogação. [Prova](#display-lógico-privado)
- [x] Inicializar DisplayManagerService, observar o serviço Binder de display em processo independente e confirmar sua retirada por morte. [Prova](#display-lógico-privado)
- [x] Observar o dispositivo do compositor com FLAG_TRUSTED no repositório upstream e o layout e grupo do display 0 no mapper. [Prova](#display-lógico-privado)
- [x] Observar a remoção no repositório upstream por revogação do compositor, preservando o display de outra sessão. [Prova](#revogação-com-o-processo-vivo)
- [x] Publicar o display padrão pelo DisplayManager original e concluir WaitForDisplay. [Prova da fase 100](#fase-100-e-inicialização-do-packagemanager)
- [ ] Verificar confiança, escopo e recursos do display padrão pelo WindowManager original.
- [ ] Repetir encerramento normal, falha parcial e timeout com o APK admitido e os serviços de Activity e pacote da sessão final.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

A AET-029 localizou a primeira dependência de bootstrap. O supervisor deve possuir o namespace e o endpoint por sessão. A ordem a validar é disponibilizar as propriedades Android e sua notificação, iniciar e autorizar o gerenciador, publicar prontidão e só então liberar o cliente. A mesma posse deve permitir revogar o endpoint e recolher clientes e serviços após encerramento normal, falha parcial ou timeout. A evidência atual localiza a espera do cliente e ainda não demonstra essa composição. [Diagnóstico da AET-029](029-binder-transacao.md#fronteiras-da-implementação)

A projeção de posse, a espera somente leitura e a atualização host de uma propriedade existente já foram verificadas no Bionic com APEX 0004. A prova notifica separadamente o leitor da propriedade e o leitor do serial global. A entrega da sessão ainda precisa compor o publicador no supervisor e vincular prontidão real, endpoint e política de acesso. [Resultados da AET-029](029-binder-transacao.md#publicação-e-notificação-de-propriedade-existente)

A AET-029 completou a composição de diagnóstico com propriedade isolada, Service Manager, autoridade Binder, provedor e cliente. O Binder Probe chegou à etapa prevista com os mesmos artefatos da referência. A composição estática da sessão agora precisa verificar admissão do APK da AET-027, ordem de criação e limpeza na inicialização parcial, no timeout e na execução normal. O provedor de ping da prova não fornece o Activity Manager. [Recorte validado](029-binder-transacao.md#prontidão-e-binder-probe-gerenciado)

## Supervisão do recorte Binder

A prova headless cria primeiro os arquivos privados de propriedades e os canais dos participantes. O supervisor inicia a autoridade de política e verifica a inicialização das áreas em `false`. O leitor convidado entra antes do Service Manager. Somente após a prontidão publicada, o provedor e o Binder Probe original são liberados. O cliente finaliza com saída 0. O supervisor encerra e recolhe provedor, Service Manager, leitor e autoridade. O leitor confirma a revogação pelo serial antes de sair.

Na falha parcial, o supervisor forneceu um descritor inválido de notificação ao Service Manager. A admissão do worker falhou antes da entrada do convidado. No controle de prazo, o leitor permaneceu bloqueado enquanto o Service Manager estava indisponível. O supervisor encerrou e recolheu o leitor e a autoridade nos dois casos. A área de prontidão e o serial permaneceram idênticos ao estado inicial da sessão. O mediador aceita EOF antes de qualquer byte da apresentação do worker. Uma apresentação parcial continua sendo erro.

O teste usa os componentes reais do recorte Binder em processos próprios do Aether. A inicialização da Activity da AET-027 ainda requer o carregamento de framework e a composição dos serviços observados na AET-028. [Reprodução](../tests/differential/README.md#supervisão-da-sessão-binder) · [Manifesto de evidências](evidencias/028-029-framework.tsv)

## Capacidade dos parcels da Activity

O trace da AET-028 mede 6.332 bytes de dados e 21 offsets em `bindApplication`. O mediador experimental agora aceita até 12 KiB de dados e 24 offsets validados por parcel. O controle enviou a geometria observada, alternou duas referências Binder nos 21 offsets, conferiu o payload e recebeu a resposta calculada 74. Uma tabela com objetos sobrepostos foi recusada antes da entrega. O mesmo cliente concluiu a transação válida em seguida. Ainda é necessário identificar e implementar os tipos efetivamente usados nos parcels da Activity e suportar múltiplos buffers recebidos simultaneamente quando a execução exigir. [Reprodução](../tests/differential/README.md#supervisão-da-sessão-binder)

## Buffers Binder simultâneos

O controle reentrante agora mantém o parcel externo durante a transação aninhada. O retorno chega em outra página da arena. Depois de liberar o retorno, o servidor confere que o primeiro parcel continua íntegro e só então libera a referência externa. Um ponteiro interno de liberação foi recusado. Os bindings de referência permanecem associados a cada parcel até sua liberação. A prova conserva arena somente leitura e verifica o mapeamento da página antes de entregar bytes. [Prova reentrante](../tests/differential/README.md#transações-e-referências-binder)

## Admissão do APK e separação de classloaders

O recorte seletivo abriu o APK original da AET-027 por um `PathClassLoader` upstream. Aether e Android de referência resolveram `ProbeActivity` e `ProbeApplication` no classloader dedicado, herdando as respectivas classes do framework do boot classpath. A tentativa de resolver `ProbeActivity` pelo classloader de boot produziu `ClassNotFoundException`. O Aether confere o SHA-256 do APK e projeta o arquivo somente para leitura. O carregamento não inicializa a Activity nem a Application. Ainda falta acoplar a admissão do APK à mesma sessão que possui o domínio Binder e os serviços do ciclo de vida. [Reprodução](../tests/differential/README.md#registro-seletivo-do-framework)

## Controle do ActivityThread com Service Manager

O supervisor iniciou o Service Manager upstream no domínio isolado e verificou a publicação de prontidão antes de liberar o `ActivityThread.main`. O controle usa o principal Android `shell`, correspondente ao launcher de diagnóstico. O Service Manager aplicou a política Android à consulta por `activity` e retornou ausência, como esperado em uma sessão sem Activity Manager. O supervisor retirou a prontidão e recolheu os participantes. Para iniciar a Activity, a sessão ainda precisa admitir o processo do aplicativo com identidade própria e publicar os serviços reais de pacote e lifecycle. [AET-031](031-activity-headless.md#entrada-do-activitythread-e-descoberta-de-serviço)

## Propriedades exigidas pelo SystemServer

O controle de resolução carregou o `services.jar` original por um classloader separado. Nos dois ambientes, o ART resolveu `ActivityManagerService`, `ActivityTaskManagerService` e `PackageManagerService` e conferiu a hierarquia AIDL das duas primeiras classes. No Aether, o supervisor admitiu um segundo worker como `system_server` no domínio que já possuía o Service Manager e sua política. O `SystemServer.main` original iniciou e parou em `SystemProperties.set("sys.system_server.start_count", …)` com `ENOENT`. O endpoint de escrita atual pertence ao gerenciador e aceita apenas a publicação da prontidão. O controle confirma esse bloqueio antes da criação dos serviços de Activity e pacote. [Reprodução](../tests/differential/README.md#bootstrap-dos-serviços-android)

No perfil Android de referência, `sys.system_server.start_count`, `start_elapsed` e `start_uptime` pertencem a `system_prop`. `persist.sys.dalvik.vm.lib.2` pertence a `dalvik_runtime_prop`. As quatro propriedades têm tipo `string`. O avaliador pinado permitiu a escrita nos dois contextos por `system_server` e a negou ao principal `shell`. Isso fixa o oráculo de autorização para o futuro publicador. [Controle de política](../tests/differential/binder-policy.py)

## Property Service por sessão

O compositor fornece áreas privadas e canais de admissão distintos por participante. Um escritor compartilha o serial, a implementação de publicação e a condição de prontidão validada na AET-029. Cada conexão Bionic recebe a identidade Android do canal admitido. O serviço resolve contexto e tipo no `property_info` pinado e consulta a política SELinux real antes da publicação. O Service Manager continua publicando a prontidão somente após assumir o contexto com a política ativa. [ADR 020](../docs/decisions/decisoes.md#adr-020--property-service-bionic-por-sessão)

A mesma fixture ARM64 de 16 KiB conferiu no Android de referência e no Aether criação e atualização autorizadas como `shell`, recusa da escrita em `sys.system_server.start_count` (`0x18`), nome inválido (`0x10`) e valor longo para propriedade mutável (`0x14`). Um leitor Bionic em outro processo observou tanto o serial global na criação quanto o serial da propriedade na atualização. A autoridade descartou uma conexão com solicitação incompleta ao expirar seu prazo enquanto os demais participantes continuaram. Duas sessões executadas simultaneamente publicaram seus próprios registros e revogaram a prontidão ao morrer o Service Manager. [Reprodução](../tests/differential/README.md#property-service-por-sessão)

O `SystemServer.main` original gravou `start_count=1`, `start_elapsed` e `start_uptime` pelo Bionic com identidade de `system_server` e autorização real. Uma sessão com userdata privado gravou `persist.sys.timezone=GMT` no formato de armazenamento upstream. A prova também executou com o arquivo persistente reaberto. A sessão descartável publica essas propriedades em memória na fase anterior à carga de userdata. A cobertura de persistência inclui o recorte de arquivo moderno e a ativação explícita. A migração de arquivos legados, as ações do `init`, a projeção de leitura por domínio de aplicativos e a compatibilidade das demais propriedades seguem abertas.

O carregamento de `libstats_jni.so` original avançou no namespace StatsD com `libstatssocket.so` já presente no snapshot. Nesta rodada o worker encerrou com código 3 na syscall ARM64 101 (`nanosleep`). O PID convidado era de uma thread lançada pelo SystemServer. A admissão do endpoint StatsD, a composição de AMS/ATMS/PMS e o ciclo de vida headless ainda precisam de prova.

M00 verificada após esta entrega. O coletor local preservou a execução de `tests/verify.sh` em `run-20261207-193828.gQsla2cc`, com saída 0 e 141/141 casos de correção.

## Avanço após a espera de StatsD

A syscall 101 entrega a espera relativa ao `nanosleep` nativo do Darwin. A mediação copia e valida o `timespec` antes da espera, libera o lock do espaço convidado e revalida a saída antes da cópia do tempo restante em caso de interrupção. O mesmo ELF ARM64 verificou duração mínima, preservação da saída em sucesso, `EINVAL` e `EFAULT` no Android 16 KiB e no Aether. A entrega de sinais convidados durante a espera e a equivalência em suspensão da máquina ainda não têm prova diferencial.

O snapshot anterior também omitia `fingerprint_prop`. Foi incluída a área Android original, com SHA-256 fixo, leitura apenas e metadados Android projetados. O `SystemServer` passou da verificação de fingerprint e parou no registro ausente de `android.os.Process.setThreadPriority(int)`, requerido para preparar a thread do Looper principal. A implementação de prioridade exige verificar permissões e escopo por thread. O atual `setpriority` recusava a mudança porque o nice do Darwin teria escopo de processo inteiro.

Evidência local de 7 dez. 2026: `run-20261207-194039.quz8Em0Z` (Android e captura), `run-20261207-194106.MU67onmN` (mesmo ELF no Aether), `run-20261207-194058.JgNhWa6h` (bootstrap até prioridade) e `run-20261207-194157.CWqZO8XP` (M00 saída 0, 141/141).

## Prioridade da thread principal

O launcher de diagnóstico do SystemServer registra as funções originais de `android.os.Process` extraídas do Android 15 r1 e o `androidSetThreadPriority` de libutils na revisão fixada. O recorte mantém a configuração upstream de `GUARD_THREAD_PRIORITY=0` e as exceções JNI. A mudança de prioridade usa `THREAD_PRECEDENCE_POLICY` do Mach para a thread admitida. A concessão pertence ao principal `system_server`. A consulta usa o valor devolvido pelo Mach. Alterações em threads inexistentes no worker retornam `ESRCH`. Os demais perfis conservam o escopo de prioridade anterior.

O Android 16 KiB mostrou nice `-2` na thread principal do SystemServer. No Aether o SystemServer original fez `setpriority` com sucesso e a consulta subsequente devolveu `22` na ABI bruta Linux (`20 - nice`). Uma segunda thread no mesmo processo de controle Darwin conservou sua precedência. A prova cobre a operação de thread, sem estabelecer equivalência de escalonamento entre os kernels.

O próximo limite observado é `NoClassDefFoundError` durante a inicialização estática de `android.app.SystemServiceRegistry`. O snapshot reduzido antecede as chamadas eager de registro Java da classe original. A execução ainda está antes do carregamento de `libandroid_servers.so` e da criação dos serviços de Activity e pacote.

Evidência local de 7 dez. 2026: `run-20261207-194156.Lgo9EUUN` (controle Mach), `run-20261207-194701.n1qNAq34` (SystemServer), `run-20261207-194710.rMhi53EX` (referência Android) e `run-20261207-194815.j9RWzKfn` (M00 saída 0, 142/142 casos de correção e 30 provas da receita ART).

## Registro Java de serviços do framework

O `SystemServiceRegistry` original registra wrappers de vários módulos na inicialização estática. O classpath inicial resolvia classes da Activity, mas falhava nessa inicialização. O controle completo usou a ordem dos 40 JARs do boot classpath de referência. Sete JARs foram excluídos em grupos e no controle combinado. A inicialização real do registro passou com os 33 JARs resultantes. Essa é a composição reduzida verificada neste recorte. A prova de remoção também mostrou falha ao retirar o grupo de gráficos, localização e extensões, o grupo de permissões ou o JAR de tethering. O classpath preserva o conteúdo dos JARs e a ordem observada. As classes de wrapper não dão por si só suporte aos serviços nem ao hardware correspondente.

O SystemServer passou ao `System.loadLibrary("android_servers")`. O ELF original da referência tem 109 entradas DT_NEEDED diretas e seu `JNI_OnLoad` registra serviços de hardware e outras capacidades fora do headless. O próximo recorte precisa selecionar as funções nativas realmente chamadas e conservar a admissão restrita do classloader de plataforma. O carregamento nativo e o ciclo de vida seguem abertos.

Evidência local de 7 dez. 2026: `run-20261207-195018.u1Zro9qQ` (classpath completo), `run-20261207-195058.acKvRMKQ` (remoções por grupo), `run-20261207-195158.uBCUVqKu` (controle combinado), `run-20261207-195251.wXu2Aw19` (composição fixada). [SystemServiceRegistry upstream](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/java/android/app/SystemServiceRegistry.java)

M00 da composição Java: `run-20261207-195325.jusLw4iP`, saída 0, 142/142 casos de correção e 30 provas da receita ART.

## JNI nativo do SystemServer e entrada do contexto do sistema

As duas variantes usaram o namespace nativo de plataforma para o chamador `/system/framework/services.jar` e mantiveram `SystemServer.main` original. O ELF integral de `libandroid_servers.so` foi encontrado no caminho original e falhou na primeira dependência ausente, `android.hardware.power-V5-ndk.so`. O recorte seletivo compila `initZygoteChildHeapProfiling` upstream, chama o `android_mallopt` do Bionic e mantém a verificação de versão, o registro JNI real e a propagação de falhas. Seu carregamento passou e o SystemServer entrou em `createSystemContext`. As demais funções JNI do servidor continuam pendentes quando chamadas.

A inicialização parou em `ActivityThread.systemMain` → `ThreadedRenderer.initForSystemProcess` → `HardwareRenderer.nSetIsSystemOrPersistent(boolean)`. No Android essa operação altera a política do HWUI usada pelo renderer. A biblioteca original está fixada e o símbolo dessa operação é interno. O ELF tem dependências de aceleração e composição além do contrato headless. A prova ainda precisa determinar como reutilizar o estado upstream sem carregar toda a pilha gráfica nem separar o estado aplicado em M05 daquele observado no M06. [AET-031](031-activity-headless.md) · [HWUI upstream](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/jni/android_graphics_HardwareRenderer.cpp)

Evidência local: `run-20261207-195548.lRWcDOGw` (ELF seletivo `28a96d52bdf9cf0e1ab3ccd3357fc75282e69951c185eeb42f1ee12863ab9bc5`), `run-20261207-195643.HPQkjhvY` (controle integral e seletivo, ambos com resultados de bootstrap registrados) e `run-20261207-195723.OWOVLKHk` (M00, saída 0, 142/142 casos de correção e 30 provas da receita ART).

## Política HWUI e início dos serviços críticos

O JNI seletivo registra a operação original `nSetIsSystemOrPersistent`. O mesmo módulo contém o estado original de `Properties` e compila `MemoryPolicy.cpp` upstream. O mesmo ELF de 16 KiB demonstrou nos dois ambientes a seleção da política persistente, seus limites de retenção e o retorno à política anterior. A prova não cria superfícies nem inicializa um backend gráfico. O caminho do SystemServer também passou pelo setter e pela criação do contexto do sistema. A adição de `service-art.jar` original ao classloader do servidor resolveu a dependência de `ArtModuleServiceInitializer`, com a mesma APEX 0004.

O SystemServer registrou `system_server_dumper` sob a política Android e entrou em `startBootstrapServices`. No início do watchdog, `UiThread.run` chamou `Process.setThreadGroup(tid, THREAD_GROUP_TOP_APP)`. O JNI ausente encerrou `android.ui` antes de publicar seu Looper. `Watchdog` aguardava o handler dessa thread. O controle verificou os marcadores do bloqueio, recolheu o worker no prazo e observou a revogação da prontidão no leitor Bionic. A conclusão do bootstrap e do lifecycle continuam pendentes.

O `task_profiles.json` da referência define `SCHED_SP_TOP_APP` como ações de CPU, I/O e folga de temporizador de 50 µs. O controle Darwin verificou separadamente a precedência e a classe QoS da mesma thread. Aplicar a precedência removeu a classe QoS. A tentativa posterior de aplicar QoS devolveu `EPERM`. Uma adaptação conjunta deve preservar identidade, autorização, visibilidade da prioridade, escopo por thread, resposta a erros e o encerramento. A escolha de como compor essas dimensões no host fica aberta. [UiThread upstream](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/UiThread.java) · [Watchdog upstream](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/Watchdog.java)

Evidência local: `run-20261207-200147.X1PnfSRU` (HWUI no Android e captura do JAR), `run-20261207-200202.LoDBZBEy` (mesmo ELF no Aether), `run-20261207-200229.zmZPPs4l` (timeout original), `run-20261207-200505.rMZuttvL` (bloqueio e revogação verificados), `run-20261207-200405.8M9wyTZv` (`task_profiles.json` confirmado, acesso à coleta de `cgroups.json` recusado), `run-20261207-200345.4t7Nspkc` (precedência e QoS) e `run-20261207-200346.1nnwaj13` (M00, saída 0, 142/142 casos de correção e 30 provas da receita ART).

## Perfis de escalonamento por thread

O mediador aprovado na ADR 021 conserva nice e grupo Android no registro da thread admitida. O JNI de `Process.setThreadGroup` mantém a validação upstream e encaminha a operação de perfil à mediação Linux. Darwin aplica precedência de CPU, política de disco por thread e tier de latência pela API pública. Cada configuração nativa é relida antes da confirmação ao convidado. Um erro parcial dispara restauração. O worker é descartado se uma política irreversível impedir restaurar o estado no host.

O controle de aplicações nativas separou os efeitos das APIs. Ajustes explícitos de I/O e tier de latência removem a classe QoS de pthread, assim como a precedência Mach. O backend usa a combinação explícita de precedência, política de disco e tier de latência. A classe de serviço de pthread fica desativada na thread após a aplicação. A precedência configurada pode sofrer limites adicionais do Darwin. Um controle obteve alteração de prioridade efetiva de 31 para 39 na thread principal. Em outro, mudanças de precedência na thread filha foram aceitas com prioridade efetiva limitada a 4 pelo host. O tier é o controle de latência do Darwin e difere da janela Linux de 50 µs de `TOP_APP`.

A prova de integração exercitou duas sessões Binder sobrepostas. Em cada uma, o principal `system_server` aplicou `TOP_APP`, alternou grupo e nice, iniciou um filho herdeiro e manteve resultados independentes enquanto o filho aplicava `BACKGROUND`. O principal `shell` recebeu `EACCES` para as mesmas alterações. O controle também validou `ESRCH`, `EINVAL` e a recusa de grupo de áudio e alteração de grupo em thread remota com `EOPNOTSUPP`. A API Darwin pública de I/O tem escopo da thread chamadora. Os grupos em tempo real e áudio e o valor numérico exato de timerslack continuam fora da cobertura.

Evidência local de 7 dez. 2026: `run-20261207-201620.Y69JSA73` (controle de precedência, política de disco e latência), `run-20261207-202442.LMoEmL52` (limite de prioridade efetiva) e `run-20261207-202344.VT8CRs9V` (duas sessões).

O SystemServer original passou por `StartWatchdog` e `ReadingSystemConfig` no diagnóstico com prazo ampliado. O próximo limite observado é o JNI upstream `ServiceManager.waitForServiceNative`, chamado por `ApexManager` para consultar o serviço real `apexservice` durante a criação de `PlatformCompat`. Um caminho de diagnóstico em paralelo também encontrou `mkdirat` ausente. Saída 3, com as duas ocorrências gravadas no trace. [Evidência local: `run-20261207-203850.3QnqvHIN`](../tests/differential/README.md#mediação-de-perfis-de-thread)

M00 verificada em `run-20261207-202651.y5Th7oGv`, saída 0, 144/144 casos de correção e 30 provas da receita ART. O timeout de verificação de classes ocorrido sob carga foi preservado nos logs originais.

## Descoberta do serviço APEX

O perfil seletivo do SystemServer registra `ServiceManager.waitForServiceNative` com a implementação do Android 15 r1. A chamada JNI usa a conversão upstream do objeto Binder e o cliente C++ do Service Manager original. O perfil de Binder usado pelas demais provas permanece fixado no ELF anterior.

A execução local completa `StartWatchdog`, entra em `ApexManager.getActiveApexInfos` e aguarda `apexservice` no cliente original. A política Android autoriza a busca em `apex_service`. O serviço ainda não tem um fornecedor na sessão. O controle exige esses marcadores de espera, recolhe o worker e verifica as escritas de início e a revogação da prontidão observada pelo leitor Bionic. O resultado desse controle é distinto do exit `-9` do SystemServer.

Evidência local de 7 dez. 2026: `run-20261207-204328.D3s6gNBO` (build do ELF `4a4d7829a88fb1a034ac067c592a3d6a170f80c8609c6296132904530f8cdc02`), `run-20261207-204422.pcsy2DDT` (espera no cliente Binder) e `run-20261207-204859.UG44zxCL` (espera confirmada e limpeza verificada). [Reprodução](../tests/differential/README.md#descoberta-do-serviço-apex)

O controle da política de referência verificou que `apexd` pode registrar `apexservice`, que `system_server` pode encontrar o serviço e chamar `apexd` por Binder, e que `system_server` não pode registrá-lo. No Android de 16 KiB, o principal `shell` não encontrou o serviço, de acordo com a decisão do avaliador. A leitura de `/apex/apex-info-list.xml`, dos mounts e de `pm list packages --apex-only` preservou a referência de inventário, sem executar a consulta Binder como UID privilegiado. A referência possui 39 pacotes APEX ativos. O perfil Aether projeta arquivos selecionados e usa a compilação ART 0004. A projeção precisa de uma fonte própria de inventário antes de publicar o serviço e responder `getActivePackages`.

Evidência local: `run-20261207-205037.l3uE4ENv` (Android), `run-20261207-205117.5pIxQKjj` (política) e `run-20261207-204913.4QzxAUfe` (M00, saída 0, 144 casos de correção e 30 provas da receita ART). [Implementação Android do serviço](https://android.googlesource.com/platform/system/apex/+/refs/tags/android-15.0.0_r1/apexd/apexservice.cpp)

### Prova isolada do inventário ART

O compositor da prova publicou o contêiner real ART 0004 em `/system/apex/com.android.art.apex` após conferir o SHA-256 `d07ebc31…`. A extração fixada já fornece `/apex/com.android.art`. O `aapt2` confirmou o nome e a versão 352090000 no contêiner. O principal convidado `apexd` registrou o fornecedor experimental com AIDL gerado da tag Android 15 r1 e `libbinder_ndk`, preservando a política original e o processo host sem privilégios. O fornecedor responde consultas de inventário sobre a projeção que recebeu, com verificação do UID Binder. Operações fora do inventário deste perfil retornam o erro de transação desconhecida do AIDL.

O cliente com identidade `system_server` consultou `getActivePackages` e verificou o arquivo e o diretório de módulo no próprio namespace. O cliente `shell` recebeu ausência de serviço. O Service Manager removeu a referência após a morte do fornecedor e o leitor Bionic confirmou a revogação da prontidão no encerramento. A prova recusou o contêiner anterior `b86ebeae…` antes do registro. No Android de referência, o cliente compilado também observou a descoberta negada a `shell`. O controle com UID 1000 e contexto `u:r:su:s0` igualmente recebeu ausência de serviço. A consulta positiva da fixture na referência requer a identidade SELinux adequada e continua pendente.

A prova usa um único módulo e mantém o bootstrap original separado. Faltam a composição do inventário consumido pelo SystemServer, sua consistência com a projeção de arquivos e as provas dos contratos adicionais observados durante o bootstrap.

Evidência local de 7 dez. 2026: `run-20261207-205207.BOO7Y74X` (contêiner), `run-20261207-205827.ZG6kjIi3` (ELFs), `run-20261207-205532.Npi9uOgz` (Android), `run-20261207-205946.ednheYF4` (Aether), `run-20261207-210028.Ie1nnAZu` (contêiner divergente, recusado) e `run-20261207-210028.iMa5FQxw` (M00).

### Consulta APEX no SystemServer e invalidação de cache

O perfil diagnóstico publica a mesma projeção ART em `apex-info-list.xml`, no namespace de arquivos e no serviço Binder. O SystemServer original atravessou a consulta AIDL `getActivePackages` e iniciou `PlatformCompat`. A primeira execução identificou o arquivo ausente do contexto de cache Binder. A referência de 16 KiB confirmou `cache_key.is_compat_change_enabled` como `string` em `binder_cache_system_server_prop`, com área de 128 KiB e UID/GID 0 no convidado. O avaliador da política permite a escrita ao `system_server` e nega a `shell`.

A projeção cria a área vazia no diretório privado da sessão. O Property Service existente continua resolvendo propriedade e tipo por `property_info` e verificando SELinux antes da publicação. O SystemServer publicou o nonce de invalidação pelo Bionic original. Em seguida registrou `platform_compat`, `file_integrity` e `device_identifiers`. O controle confirmou uma falha de resolução de `DeviceConfig$OnPropertiesChangedListener` em `FeatureFlagsService`, recolheu os workers e verificou a revogação da prontidão. A thread de `Installer` também observou `EBUSY` no Binder. O transporte atual admite uma única thread por processo e o `installd` ainda não está composto neste perfil.

O recorte APEX continua limitado ao ART 0004. A composição completa dos módulos, a inicialização dos serviços e o lifecycle continuam pendentes.

Evidência local de 7 dez. 2026: `run-20261207-210226.uckm9vvP` (primeira consulta e área ausente), `run-20261207-210409.ArVINJld` (referência da propriedade), `run-20261207-210417.lZIrp7dS` (política), `run-20261207-210551.dXMK7AGC` (consulta, nonce e limpeza) e `run-20261207-210620.coLTDH9e` (M00).

### DeviceConfig e diretório inicial do sistema

A captura Android de 16 KiB confirmou `framework-configinfrastructure.jar` no boot classpath. O JAR com SHA-256 `8cba4e84…` define `DeviceConfig$OnPropertiesChangedListener` e foi adicionado aos classpaths fixados. O SystemServer registrou o serviço de flags e avançou a `UriGrantsManagerService`. A primeira execução nessa fase parou em `mkdirat`. A origem é `SystemServiceManager.ensureSystemDir`, que usa `/data/system`. No Android, `init` já cria esse diretório com posse `system:system` antes do SystemServer. O compositor da prova passou a montar um diretório privado com essa identidade lógica e acesso somente leitura. A inicialização de `UriGrantsManagerService` e seu registro Binder passaram nesse recorte. A escrita de estado dentro do diretório e as demais operações de userdata continuam abertas. [Android init](https://android.googlesource.com/platform/system/core/+/refs/heads/android15-release/rootdir/init.rc#932)

O próximo ponto observado é `PowerStatsHALWrapper.PowerStatsHAL10WrapperImpl.nativeInit`, alcançado quando a consulta do HAL AIDL de PowerStats não encontra fornecedor. A inicialização JNI original e suas dependências ainda precisam ser compostas. A ocorrência independente de `EBUSY` em threads do Installer continua aberta.

Evidência local: `run-20261207-210541.kjQhmNNA` (JAR na referência), `run-20261207-210755.C9afKAde` (registro de FeatureFlags e `mkdirat`), `run-20261207-210947.kP5rUNbn` (registro de UriGrants e dependência PowerStats) e `run-20261207-211200.2X11biUb` (M00).

### Inicialização JNI de PowerStats

O perfil `power-stats` compila a unidade JNI original do Android 15 r1 e registra suas cinco operações. Usa a biblioteca HIDL 1.0 de PowerStats coletada no Android de 16 KiB e `libhidlbase` original. Os headers gerados das interfaces HIDL 1.0 são fixados no snapshot VNDK, com os headers de apoio do Android 15. O loader conferiu SHA-256, spans executáveis, W^X e RELRO nas entradas admitidas.

A referência publicou o endpoint AIDL `android.hardware.power.stats.IPowerStats/default`. A sessão Aether atual não tem esse HAL ou `/dev/hwbinder`. O cliente HIDL original verificou a disponibilidade do transporte e retornou ausência. O JNI registrou a indisponibilidade conforme a lógica upstream. O serviço Java registrou `powerstats` e o bootstrap avançou até `SystemServer.startIStatsService()`. O controle recolheu o worker e verificou publicação e revogação Bionic. Telemetria de hardware, IStats e continuidade do bootstrap permanecem abertas.

Evidência local: `run-20261207-211409.mNEomMSp` (referência, incluindo `/data/system` com modo 0775 e UID/GID 1000), `run-20261207-211555.Qo42XagH` (build JNI), `run-20261207-211641.pTc2lYYp` (primeira execução), `run-20261207-211745.tXS0jpnt` (controle e limpeza) e `run-20261207-211758.iPM0gxTS` (M00). [Busca HIDL upstream](https://android.googlesource.com/platform/system/libhidl/+/refs/tags/android-15.0.0_r1/transport/ServiceManagement.cpp)

### Registro de IStats

O perfil `istats` usa os inicializadores JNI originais com as bibliotecas coletadas da referência e o AIDL congelado na versão 2. A primeira tentativa parou em `process_vm_readv` durante o diagnóstico de uma falha de segmento. A captura das frames revelou uma chamada à entrada `getInterfaceHash` onde o código esperava `createBinder`. O header NDK muda a tabela virtual quando o header de comandos shell de plataforma está disponível. O build do módulo passou a usar o mesmo conjunto de headers de plataforma do binário Android. Nenhuma nova operação de leitura entre processos foi publicada.

A primeira chamada AIDL após a correção retornou `EX_ILLEGAL_ARGUMENT` porque o Service Manager não encontrou a declaração VINTF. A sessão agora projeta a declaração de framework de `android.frameworks.stats.IStats/default` versão 2 e usa a implementação real. A política original autorizou o registro e o SystemServer completou `StartIStatsService`. A tentativa HIDL manteve o erro upstream por ausência de transporte. Em seguida, a execução chegou à entrada JNI de Memtrack. O controle confirmou a ausência do erro de registro AIDL, a falha seguinte de JNI, o recolhimento dos workers e a revogação da prontidão.

Evidência local: `run-20261207-211939.6wI3gZSs` e `run-20261207-212036.30DcYgRW` (Android), `run-20261207-212623.mcU5dq5F` (stack da divergência), `run-20261207-212703.UXDpOe0N` (build corrigido), `run-20261207-212721.bVT4jCba` (controle VINTF ausente), `run-20261207-212841.Prh2cnbE` (VINTF e registro AIDL) e `run-20261207-212841.2EvUMOHW` (M00). [IStats upstream](https://android.googlesource.com/platform/frameworks/native/+/refs/tags/android-15.0.0_r1/services/stats)

### Registro de Memtrack e início do Activity Manager

O perfil `memtrack` reaproveita o código original de `startMemtrackProxyService`, o proxy coletado no Android de 16 KiB e os bindings de plataforma gerados da AIDL v1. A consulta ao HAL manteve o resultado do perfil, sem fornecedor de hardware. O Service Manager autorizou o registro de `memtrack.proxy` pelo `system_server`. O bootstrap completou `AccessCheckingService`, iniciou `StartActivityManager`, registrou `activity_task` no Service Manager e entrou no construtor de `ActivityManagerService`. Os eventos de Binder e a publicação das propriedades de sessão passaram pelo caminho original.

O worker encerrou com a syscall 270 pendente após entrar no construtor. A chamada usa o PID do próprio worker e precisa ser correlacionada com a stack para distinguir operação funcional de diagnóstico de erro. O registro de `activity`, o lançamento do app e as provas de autorização, lifecycle e armazenamento continuam abertos.

Evidência local: `run-20261207-211939.6wI3gZSs` (proxy e AIDL na referência), `run-20261207-212036.30DcYgRW` (dependência HIDL), `run-20261207-213043.VykJsJJ0` (build), `run-20261207-213150.hrDfQIeY` (registro, início do Activity Manager e revogação da prontidão) e `run-20261207-213234.4WPijYRu` (M00).

### Vida útil da referência local de PlatformCompat

Uma build de diagnóstico recuperou a stack do SystemServer antes de o tratamento de falha alcançar syscalls fora do recorte. O construtor original de `ActivityManagerService` consulta `Context.PLATFORM_COMPAT_SERVICE` no Service Manager. No trace, a instância nativa `JavaBBinder` foi destruída logo após o registro. A resposta da consulta continha a referência local à mesma instância, retornada pelo mediador ao processo que a havia exportado. A leitura falhou em `Parcel::unflattenBinder`, imediatamente antes de `RefBase::incStrongRequireStrong`. O valor do objeto no registrador e o marcador de destruição identificam a mesma instância. A chamada `process_vm_readv` era parte da recuperação da stack.

Nessa build, o domínio conservava o nó e os contadores lógicos de handles, mas deixava de emitir para o exportador as transições nativas de referência da UAPI. Assim, a existência de um handle em outro processo não garante a posse do objeto pelo `libbinder` no exportador. A correção precisa acompanhar aquisição forte e fraca, confirmação, liberação, morte e cancelamento. A publicação de objetos e a entrega ao exportador precisam garantir a ordenação das transições, a validade dos ponteiros no espaço convidado e o isolamento da sessão. A fixture deve verificar que o exportador pode soltar a referência local após o registro e receber a mesma referência válida de volta, com liberação ao fim e sem retenção permanente.

Uma execução diagnóstica separada parou com `BAD_VALUE` na transação de registro de `activity_task`. A relação causal desse erro com a vida útil observada permanece aberta. Na mesma revisão, a segunda thread do mesmo processo recebia `EBUSY`.

Evidência local: `run-20261207-213332.8v4heBwv` (`BAD_VALUE`), `run-20261207-213415.aXxq5det` (criação, destruição e falha ao ler a referência devolvida) `target/differential/aet-030-activity-manager-unwind-02/diagnostic.patch` (reprodução da coleta de stack em build separada) e `run-20261207-213638.lS6UV2sl` (M00 convencional, 144 casos de correção e 30 provas da receita ART). [Transições na UAPI Binder do Android](https://android.googlesource.com/kernel/common/+/refs/heads/android15-6.6/drivers/android/binder.c)

### Transações concorrentes e retorno ao exportador

O domínio usava uma única thread do processo como dona de todas as transações. A segunda thread recebia `EBUSY` mesmo dispondo de uma página livre. Agora cada chamada síncrona e callback usa a pilha da thread que o supervisor identifica. A resposta pertence à transação que a originou. Cada leitura reserva sua página até entregar ou desistir, e a saída da thread cancela as esperas. O mesmo ELF próprio enviou duas chamadas simultâneas ao Service Manager original no Android e no Aether. Cada thread conferiu o tipo e o conteúdo de sua resposta. Os controles de contexto ocupado e de arena cheia continuam distintos.

O mediador agora entrega `BR_INCREFS` e `BR_ACQUIRE` ao exportador e confere a confirmação pelo par de objeto e cookie do dono. Handles, alvos e parcels recebidos conservam a referência até a liberação. Os testes cobrem confirmações duplicadas e indevidas, cancelamento, liberação após o último buffer e reutilização de endereço. A fixture NDK soltou a própria referência forte, consultou o registro e recuperou a mesma instância local. O SystemServer original recuperou PlatformCompat e prosseguiu no construtor do Activity Manager. O registro de `activity_task` completou nas execuções documentadas. O trace histórico de `BAD_VALUE` não identificou o comando Binder que devolveu o erro. O trace atual registra comando, thread, bytes consumidos e errno na falha de escrita. [Modelo de threads do Binder](https://source.android.com/docs/core/architecture/ipc/binder-threading)

### Memória, CPU, arquivos e IntentFirewall

No perfil `memory-pressure`, o JNI de Debug e a libmeminfo originais leram uma captura fixa de `/proc/meminfo`. O Bionic recebeu `AT_CLKTCK=100` na pilha inicial, observado também por `sysconf(_SC_CLK_TCK)` na referência. OomConnection e LowMemDetector trataram a ausência dos monitores BPF e PSI. O código de BatteryStats indicou indisponibilidade dos medidores de energia quando a busca original do HAL falhou. A consulta de ProcessStats ao `smaps` do PID recebeu ausência. A contabilidade por processo e a coleta de CPU em segundo plano continuam incompletas.

O ICU4J enumerou os recursos de fuso horário e o arquivo de dados ICU publicados na sessão e inicializou LocaleData. A enumeração considera apenas nomes admitidos cujos arquivos estão publicados. A consulta de volume em `/data/system` usa a geometria capturada na referência e o sinalizador de montagem somente leitura. Espaço livre do volume e memória global são entradas congeladas da fixture. As tentativas de criar diretórios e alterar permissões nessa projeção receberam erros do convidado.

O SystemServer alcançou o construtor de `IntentFirewall`. Na sessão atual, a leitura de `/data/system/ifw` não encontrou o diretório e o framework registrou zero regras. A referência tem um diretório `system:system`, modo 0700, contexto `system_data_file`, e recusou a enumeração pela identidade shell com SELinux enforcing. Seu conteúdo permanece desconhecido. O código original observa arquivos XML para recarregar as regras. O JNI de FileObserver chamou `inotify_init1(IN_CLOEXEC)`. A falta desse contrato interrompeu o worker com código 3. O controle verificou essa parada, recolheu os processos e observou a revogação da prontidão pelo Bionic. A publicação do serviço `activity`, a política efetiva de Intents e o lançamento sob a identidade do aplicativo continuam pendentes. [Implementação de IntentFirewall](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/firewall/IntentFirewall.java) · [JNI de FileObserver](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/core/jni/android_util_FileObserver.cpp)

Em um diretório descartável próprio, a referência confirmou a criação, o fechamento de escrita, os dois sentidos do movimento e a exclusão, com o nome correto do XML em cada evento. O M00 e a suíte diferencial passaram com 148 testes convencionais, 30 da receita ART, 75 classificações esperadas e 11 verificações de segurança. O coletor restaurou a umask original no subprocesso antes de cada comando. As evidências identificam separadamente a referência Android, o controle Binder do Aether, a inspeção de binários, a execução do SystemServer e a regressão. [Manifesto](evidencias/030-binder-system-server.tsv) · [Reprodução](../tests/differential/README.md#transações-concorrentes-e-controle-de-fileobserver)

### Primeiros contratos de inotify

O mesmo ELF ARM64 de 16 KiB abriu um observador e recebeu IN_OPEN e IN_CLOSE_NOWRITE ao abrir e fechar um arquivo regular privado. A remoção da marca produziu IN_IGNORED. O teste conferiu a ordem dos três registros, FIONREAD, recuperação de leitura curta, EAGAIN, flags e prontidão em poll e epoll. No Aether, um pipe Darwin sinaliza a fila. A admissão do arquivo é explícita e só cobre operações mediadas pelo worker. [Fixture](../tests/fixtures/file-observer/probe.c)

No controle Darwin sobre o diretório, criação, os dois movimentos e remoção produziram NOTE_WRITE com o descritor do diretório. Modificar o conteúdo do filho e fechar o escritor não produziram registro. O consumidor Android pede nomes e a máscara 0x3c8. No SystemServer o JNI criou o observador e chegou a inotify_add_watch, onde a tentativa de instalar essa máscara interrompeu a execução. O controle conferiu o encerramento do worker e a revogação da prontidão. A referência manteve o diretório system:system 0700 com rótulo system_data_file. O avaliador da política da imagem autorizou watch, open e read de diretório ao system_server e recusou os três a shell. [Evidências](evidencias/030-binder-system-server.tsv)

### Leitura de regras privadas pelo IntentFirewall

A sessão de prova cria `/data/system/ifw` com modo 0700 e o arquivo próprio `aether.xml` com modo 0600. O compositor do SystemServer verifica a fixture, o principal autenticado, UID 1000 e os vetores de acesso ao tipo `system_data_file` antes de publicar os descritores de leitura. A enumeração projeta somente os filhos concedidos. O XML contém um filtro de Activity para a ação `dev.aether.activityprobe.DENIED`. O parser e o resolvedor originais registraram uma regra de Activity e zero de broadcast e serviço. A prova de carregamento termina antes da decisão sobre um Intent. [Regra de teste](../tests/fixtures/system-server/intent-firewall.xml)

Na primeira execução que leu a regra, um participante fechou seu canal enquanto a autoridade respondia. O controle registrou EPIPE na saída da autoridade. A escrita de respostas com payload passou a tratar a desconexão do destinatário pelo mesmo caminho de revogação das respostas curtas. O controle seguinte exigiu a contagem exata de regras, a parada no watch de diretório e a revogação da prontidão. [Manifesto](evidencias/030-binder-system-server.tsv)

### Eventos de diretório privado

No Aether o descritor do diretório limita as operações nativas a um componente por chamada. O domínio e os vetores de acesso do Android autorizam a concessão. O worker usa openat sem seguir links, renameatx_np e unlinkat, serializa as mudanças em seu namespace e enfileira o evento após a operação. As marcas acompanham os inodes e os movimentos compartilham um cookie. O perfil exige que todas as escritas na árvore privada passem pelo worker. Mudanças externas do host seguem fora do contrato. Diretórios concedidos permitem até 1.024 entradas e a escrita fica limitada a 1 MiB por arquivo.

O mesmo ELF, compilado com NDK r28c para API 35, observou CREATE, MODIFY, MOVED_FROM, MOVED_TO, CLOSE_WRITE, DELETE e IGNORED na ordem esperada. O fechamento reportou o novo nome mesmo com o descritor aberto antes da renomeação. O teste também exigiu o despertar e a drenagem de epoll. A tentativa de conceder o diretório a shell falhou no Aether. No SystemServer, a construção de IntentFirewall terminou e o AMS chamou o JNI de cpuset. A execução de controle recolheu o worker e confirmou a revogação no leitor Bionic. [Fixture](../tests/fixtures/file-observer/directory.c) · [Manifesto](evidencias/030-binder-system-server.tsv)

A extensão da fixture instalou duas marcas simultâneas no mesmo caminho convidado, em diretórios do host pertencentes a sessões diferentes. Enquanto a segunda aguardava, a primeira completou todas as operações e terminou. A segunda verificou que sua fila continuava vazia antes de iniciar suas próprias operações. Nos dois ambientes, a thread leitora recebeu IN_IGNORED, com o descritor de marca correto e sem nome, após a outra thread cancelar a marca. O join e o fechamento do descritor concluíram.

### Recarga de regras em execução

A fixture moveu o próprio XML para a extensão .tmp e o restaurou somente depois que o parser registrou zero regras. O RuleObserver e o FirewallHandler originais consumiram os eventos e o parser registrou, em ordem, uma regra de Activity, zero e uma. O controle confirmou a revogação no mesmo prazo usado pelo leitor Bionic. Na primeira tentativa, a fixture observou as três contagens, mas a espera adicional do harness fez o leitor expirar com 119. A reprodução aprovada mede o prazo desde o lançamento do processo. O método checkStartActivity consulta o snapshot do PackageManagerInternal. As decisões de permitir e bloquear aguardam a composição desse serviço. [Evidência](evidencias/030-binder-system-server.tsv)

### Tratamento de cpuset pelo Activity Manager

O perfil CPUSET_SP_SYSTEM da imagem usa o cgroup system-background e um timer slack de 50.000 ns. A referência reportou CPUs 0–3 para os dois grupos consultados. A operação no worker verifica a identidade da sessão e a existência da thread. Para um TID admitido, o backend retorna EOPNOTSUPP antes de modificar qualquer política. O JNI mantém a validação e as exceções upstream. O AMS registrou a indisponibilidade, publicou AppOps e completou StartActivityManager. O SystemServer iniciou DataLoaderManagerService e alcançou startIncrementalService. O erro de readProcFile na thread CpuTracker e o contrato de contabilidade de CPU continuam abertos.

Dois domínios simultâneos exercitaram EACCES para shell, ESRCH para TID desconhecido, EINVAL para grupo inválido e EOPNOTSUPP para o próprio TID e um par admitido. O teste do escalonador conferiu também as transições existentes de prioridade. O controle do bootstrap verificou o recolhimento e a revogação da prontidão na falha seguinte. [Resultados](evidencias/030-binder-system-server.tsv)

### Serviço incremental e início do PowerManager

A imagem autorizada usa API inicial 35, reporta a ausência de android.software.incremental_delivery, não enumera incremental-fs em /proc/filesystems e não publica o serviço incremental. Na biblioteca ARM64 fixada, BinderIncrementalService::start consulta IncFs_IsEnabled e devolve handle zero quando o resultado é falso. A inspeção usou o objeto original e o LLVM do NDK. O controle hospedado usa service.incremental.so e libincfs.so originais com a BoringSSL hospedada e verificada na AET-031. O JNI apenas registra o ponto de entrada do SystemServer que delega a decisão ao serviço. O perfil mantém a verificação de integridade, SHA-256, metadados de RX e RELRO.

A primeira execução informou API inicial zero. A área de propriedades build_vendor_prop, legível na referência, passou a entrar no perfil com hash conferido e posse Android. A repetição registrou 35. A identidade shell recebeu EACCES ao ler o arquivo da área incremental_prop na referência. Seu conteúdo permanece desconhecido. No worker o libincfs usou o padrão “on” e sua consulta de disponibilidade de filesystem falhou no namespace da sessão. Após retornar ao SystemServer, o construtor do PowerManager pediu o primeiro suspend blocker. O controle verificou a revogação no prazo. A projeção da lista de filesystems e o fornecimento de IncFS não foram demonstrados. [Evidências](evidencias/030-binder-system-server.tsv)

### Bloqueios parciais do PowerManager

O construtor original adquire `PowerManagerService.Booting` e `PowerManagerService.Display` antes de chamar `nativeInit`. Ambos entram no JNI como `PARTIAL_WAKE_LOCK`. O segundo nome identifica trabalho do gerenciador de display. O tipo de asserção nativa continua limitado ao repouso ocioso do sistema. A autoridade serializa os nomes de cada participante, limita cada nome a 255 bytes e admite até 64 ativos por participante. O registro JNI tem SHA-256 conferido, RX e RELRO de 16 KiB e foi inspecionado antes de executar. [ADR 022](../docs/decisions/decisoes.md#adr-022--bloqueio-do-repouso-ocioso-durante-o-bootstrap)

No macOS 27.0 ARM64, o SystemServer passou pelas duas aquisições e chegou à inicialização do controlador do Power HAL. O controle viu uma asserção em `pmset -g assertions` e zero após o supervisor recolher o worker no prazo. Em duas sessões, o identificador da segunda permaneceu ativo durante a liberação e a falha parcial da primeira. A prova incluiu nome duplicado, liberação por outro participante, principal shell, mensagem truncada e morte da autoridade. Na referência Android 15 de 16 KiB o APK com WAKE_LOCK em primeiro plano manteve dois bloqueios parciais, soltou cada um e perdeu o último na morte do processo. A prova preliminar com o UID em segundo plano reportou DISABLED. A prova de aquisição efetiva exige a ausência dessa marca. [Manifesto](evidencias/030-binder-system-server.tsv)

### Inicialização de energia e dependência do display padrão

Na referência, o Service Manager anuncia `android.hardware.power.IPower/default`. No perfil headless do Aether, a consulta AIDL à autoridade da sessão e a consulta HIDL 1.0 à biblioteca da imagem verificaram a ausência do controlador. Nesse ramo o JNI conserva a referência global do serviço e informa `false` para os modos do Power HAL, conforme o resultado unsupported de EmptyHalWrapper. Um controlador presente exige outra implementação e produz exceção explícita neste perfil. [Controlador AOSP](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/powermanager/PowerHalController.cpp) · [Wrapper AOSP](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/powermanager/PowerHalWrapper.cpp)

O construtor pede também `nativeSetAutoSuspend(false)`. No Android isso adquire o bloqueio parcial separado `PowerManager.SuspendLockout`. A autoridade do Aether mantém uma posse reservada no conjunto daquele participante. Repetir disable é idempotente e enable remove somente essa posse. A decisão de dormir continua com Darwin. A prova de isolamento manteve o ID nativo após a liberação dos demais nomes e a tentativa de enable por um segundo participante. O bootstrap concluiu StartPowerManager e avançou por ThermalManager, RecoverySystemService e LightsService. O processo terminou no controle de timeout, com zero asserções após o recolhimento. [Manifesto](evidencias/030-binder-system-server.tsv)

A falha seguinte ocorreu no construtor de DisplayManagerService. Ao consultar os espaços de cor da composição, a inicialização estática de SurfaceControl pediu o finalizador nativo. Ele libera a referência forte do objeto que o mesmo módulo adquiriu. O JNI de composição consulta SurfaceComposerClient para obter os dataspaces e o suporte a overlays. Na fase seguinte, DisplayManagerService espera tanto o display lógico padrão quanto o adaptador de displays virtuais. O SystemServer inicia PackageManager somente depois dessa fase. A compilação de um finalizador isolado não atenderia ao critério de lançamento. [DisplayManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/display/DisplayManagerService.java) · [SurfaceControl JNI](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_view_SurfaceControl.cpp)

Na referência, o AVD executado sem janela manteve SurfaceFlinger e um dispositivo de display interno de 1080 × 2400. O display lógico 0 estava ativo, com LocalDisplayAdapter, VirtualDisplayAdapter e OverlayDisplayAdapter registrados. São observações da imagem de teste. A atribuição de um display lógico ao APK hospedado, sua posse e a revogação ainda precisam ser provadas no Aether. [Evidência](evidencias/030-binder-system-server.tsv)

### Display lógico privado

A configuração do compositor define geometria e densidade. A autoridade entrega o recurso uma vez ao participante indicado na composição e confere a política da imagem antes de atendê-lo. A sessão pode descrever o recurso ou revogá-lo. Em duas sessões, cada display tinha ID Android 0 e uma identidade distinta. Shell, um segundo SystemServer da mesma sessão e o SystemServer da sessão vizinha tiveram os pedidos recusados, inclusive quando conheciam a identidade do recurso. O controle verificou revogação, encerramento normal e SIGKILL do participante. Uma tentativa de compor o display para shell abortou a admissão. [ADR 023](../docs/decisions/decisoes.md#adr-023--display-lógico-privado-por-sessão)

Em seguida, o construtor upstream de DisplayManagerService entrou em SurfaceControl, consultou o descritor pelo JNI e chegou à criação do espaço de cor RGB do Android. A consulta não anuncia formatos de composição ou overlays e a criação de camada devolve erro de recursos indisponíveis. O perfil usa o fallback de configuração sRGB do Java. A publicação do display no DisplayManager e seu consumo pelo WindowManager permanecem pendentes. O controle independente de energia confirmou `checkService("power")` antes da morte do worker e ausência depois. Um ping Binder em um controle distinto retornou DEAD_OBJECT após a falha do construtor do display. A disponibilidade desse serviço para transações de cliente continua em aberto. [Evidências](evidencias/030-binder-system-server.tsv)

O perfil `display-color` executou a construção de referências RGB de Skia, seleção da revisão Android 15 `0fe593a9` (licença BSD). A ponte conserva a tabela JNI original e os parâmetros da função de transferência, transpõe a matriz XYZ de nove elementos após cópia limitada pelo ART e mantém a política sRGB do Java. O compositor privado informa que persistência de modo de boot está indisponível. O DisplayManager concluiu seu início e entrou na fase 100. Um segundo processo encontrou os serviços `display` e `power` e verificou a retirada de ambos após SIGKILL. A próxima dependência observada no adaptador local foi o receptor de eventos de display. [JNI de ColorSpace](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/jni/android_graphics_ColorSpace.cpp) · [Skia](https://android.googlesource.com/platform/external/skia/+/0fe593a9a878f410a1d6a09a434b29a26d3eb853/src/core/SkColorSpace.cpp) · [Execuções](evidencias/030-binder-system-server.tsv)

No perfil `display-events`, o adaptador do framework registrou o receptor na MessageQueue real. O compositor manteve o único escritor de um pipe do macOS. Dois leitores da sessão A receberam HUP e EOF na revogação, enquanto o leitor da sessão B permaneceu conectado. O teste também observou EOF após saída normal e SIGKILL. O passo seguinte observado foi a enumeração dos dispositivos Android em DisplayControl. O teste de registro no Looper e a prova do sinal no pipe são independentes. [Receptor Android](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_view_DisplayEventReceiver.cpp) · [Resultados](evidencias/030-binder-system-server.tsv)

No perfil `display-device`, o adaptador obteve o endereço do único dispositivo local do convidado após consultar a concessão. O token é um Binder do processo, com identidade conferida nas operações por token. O repositório upstream publicou 1080 × 2400, densidade 420, modo 1 e FLAG_TRUSTED. O mapper aplicou o layout padrão e o grupo 0. A taxa zero usa o valor Android de frequência indefinida. O display não tem relógio de apresentação e a classificação INTERNAL de toque é atribuída pelo adaptador original, sem fonte de eventos de entrada conectada. No AVD a taxa medida pela configuração foi 60,000004 Hz. A gravação das dimensões estáveis chegou a ArtFastDataOutput e ao JNI de CharsetUtils. O consumo pelo WindowManager continua pendente. [Display.Mode](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/android/view/Display.java) · [Evidências](evidencias/030-binder-system-server.tsv)

### Fase 100 e inicialização do PackageManager

O ART original codificou em UTF modificado as strings do XML binário de DisplayManager. O serviço concluiu a fase 100 em 18 ms. A escrita de `display-manager-state.xml.new` continuou recusada no diretório projetado somente para leitura. O controle de memória verificou duas faixas anônimas privadas, a recusa de endereço do host, sobreposição e destino parcialmente protegido e a cópia de 80 KiB. [CharsetUtils upstream](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_util_CharsetUtils.cpp)

Sem a área de configuração, o PackageManager rejeitou os filtros de compilação no método original. No AVD de 16 KiB, as 15 propriedades `pm.dexopt.*` estavam em `exported_pm_prop`. A captura de 128 KiB teve o mesmo SHA-256 em dois boots. O compositor da prova conferiu o conteúdo e o avaliador da política autorizou read, open, getattr e map para o SystemServer antes de expor o descritor somente leitura. Com a configuração, o PackageManager concluiu essa validação e entrou em `createSubComponents`. O UserManager encontrou o diretório de usuários ausente e o caminho de primeiro boot tentou remover `/data/system/users/0.xml.reservecopy`. O worker encerrou nessa operação com status 3. As verificações de integridade dos arquivos de usuários continuam sendo uma dependência do armazenamento da sessão. [UserManager](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/UserManagerService.java) · [Evidências](evidencias/030-binder-system-server.tsv)

### Revogação com o processo vivo

O compositor reteve uma referência fraca de revogação ao entregar o display ao endpoint. O controle autorizou a retirada no canal do hospedeiro após a conclusão da fase 100. O repositório original removeu `local:0` na thread de display antes do encerramento supervisionado do processo. No controle com duas sessões, os leitores da primeira receberam EOF após a retirada e a segunda manteve a sua identidade, métricas e assinatura de eventos. O controle com SIGKILL continuou observando EOF sem intervenção do compositor. [Resultados](evidencias/030-binder-system-server.tsv)

### Estado estável do display

O perfil `--display-storage` concede os três nomes da transação AtomicFile do display no diretório privado da sessão. O diretório é aberto pelo compositor, a política autoriza os acessos e somente o processo admitido recebe o recurso. O arquivo final ocupou 271 bytes em modo 0600 após fsync e rename. O Android de referência executou seu próprio `abx2xml` sobre a saída hospedada e confirmou as dimensões estáveis de 1080 × 2400. A comparação com `dumpsys display` apresentou os mesmos valores. [Evidências](evidencias/030-binder-system-server.tsv)

O controle de metadados por statx na referência constatou o atributo VERITY ativo em `0.xml`, `userlist.xml` e ambas as cópias de reserva sob `/data/system/users`. Esses arquivos têm UID e GID 1000 e modo 0771. O XML do display tem o mesmo dono, modo 0600 e o atributo desativado. A consulta usou a identidade shell e somente metadados. Um pedido de ativação por shell em uma fixture própria recebeu EACCES. A referência não concedeu a essa identidade inspeção do conteúdo dos cadastros. [ResilientAtomicFile upstream](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/ResilientAtomicFile.java)

### Integridade persistente

Na imagem autorizada, o diretório de usuários tem modo 0775, o de usuário zero tem modo 0700, e ambos pertencem a 1000:1000 com tipo `system_data_file`. O JNI do framework escolhe SHA-256 com blocos de 4096. Para conferir a representação binária, a fixture própria executa `libfsverity_compute_digest` da biblioteca da imagem sobre oito fluxos determinísticos de zero a 1 MiB. A implementação Rust reproduziu os oito digests, inclusive nas fronteiras de bloco e de nível da árvore. A execução exercita o cálculo em espaço de usuário. A medição do atributo no sistema de arquivos da referência está registrada separadamente.

Na prova do compositor, a mesma identidade reabriu o cadastro após uma substituição. A autoridade recusou acesso após adulteração, substituição do inode, restauração do manifesto antigo e troca do diretório entre ambientes. Um objeto parcial não publicado não alterou a geração visível. A validação subsequente pelo SystemServer aparece abaixo. O ciclo completo da Activity continua aberto. [ADR 024](../docs/decisions/decisoes.md#adr-024--integridade-persistente-por-ambiente-android) · [Evidências](evidencias/030-binder-system-server.tsv)

O JNI original de VerityUtils emitiu FS_IOC_ENABLE_VERITY no SystemServer hospedado. A admissão do descritor exigiu a identidade do domínio, o vetor file:ioctl e a permissão estendida 0x6685 sobre system_data_file. Na política da imagem, esse comando foi permitido ao SystemServer e a medição 0x6686 foi recusada. No primeiro boot, o UserManager escreveu 270 bytes em 0.xml e 267 em userlist.xml. Cada reserva reproduziu os bytes e a medição do respectivo principal. O modo Android dos quatro registros foi 0771. A prova de primeiro boot terminou por SIGKILL controlado após alcançar a dependência de permissões. Um novo worker reabriu a identidade persistida de uma execução anterior e o leitor original consumiu o catálogo. O teste de descritores verificou a exclusão de escritores, o compartilhamento da posição por duplicação e a recusa de leitura após adulteração. [Registros de execução](evidencias/030-binder-system-server.tsv)

A adição de service-permission.jar da imagem permitiu carregar RuntimePermissionsPersistence. SELinuxMMAC leu as políticas plat, system_ext e vendor com os tipos e hashes da imagem. O instalador permaneceu indisponível e a chamada original setFirstBoot atingiu seu prazo de dez segundos. O PackageManager iniciou a varredura do APEX do ART e encontrou a consulta JNI de assinatura IncFS ainda ausente. A publicação de package e a Activity no hospedeiro seguem pendentes. [Fixture de extração das políticas](../tests/differential/package-policy.sh)

### Varredura do pacote da plataforma

No AOSP Android 15 r1, InitAppsHelper.scanSystemDirs enumera o framework sob ANDROID_ROOT, aplica SCAN_AS_PRIVILEGED e exige o pacote android antes de percorrer os diretórios de aplicativos. InstallPackageHelper admite a coleta simplificada de certificados de uma partição que o sistema já verificou. A sequência posterior consulta o instalador, o desinstalador e o controlador de permissões. O perfil é limitado aos artefatos fixados do ambiente autorizado. A compatibilidade dos papéis posteriores exige provas próprias. [InitAppsHelper](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/InitAppsHelper.java) · [InstallPackageHelper](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/InstallPackageHelper.java)

A referência arquitetural consultada foi gVisor, revisão 352f1f5659df, um kernel de aplicação em Go com usuários de produção registrados e código Apache-2.0. NewStaticDir deriva a enumeração de filhos pré-admitidos e associa a descrição aberta à implementação de diretório. A decisão ARCHITECTURAL_REFERENCE aproveita essa relação na tabela de descritores existente do Aether. Portar kernfs acrescentaria o VFS do Sentry e o runtime Go ao worker. A adaptação Rust usa a concessão do compositor, os descritores Darwin e a consulta à política Android. O código do gVisor serviu somente à investigação. [Implementação e revisão](https://github.com/gvisor/gvisor/blob/352f1f5659dff6752856a15ff6f390b5b36083ff/pkg/sentry/fsimpl/kernfs/inode_impl_util.go#L797) · [Licença](https://github.com/gvisor/gvisor/blob/352f1f5659dff6752856a15ff6f390b5b36083ff/LICENSE) · [Adoção](https://github.com/gvisor/gvisor/blob/352f1f5659dff6752856a15ff6f390b5b36083ff/ADOPTERS.md)

A decisão SELECTIVE_REUSE para IncrementalManager preserva os dois métodos JNI do framework que consultam o caminho e a assinatura IncFS e usa libincfs.so da imagem autorizada. Na biblioteca original, a consulta de assinatura devolve EINVAL para um caminho fora de IncFS. O JNI converte esse erro em referência nula e o coletor segue para a assinatura do APK. A sonda da referência reproduziu caminho e fd convencionais e EINVAL para a fixture Activity Probe, o APEX 0004 e framework-res.apk. O apksigner do SDK 35 verificou a assinatura v3 de framework-res.apk. O AVD confirmou o contexto system_file nos dois caminhos, o diretório 0755 e o arquivo 0644, ambos 0:0. A leitura em Android e a execução no host têm registros distintos. [JNI Apache-2.0](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_os_incremental_IncrementalManager.cpp) · [Implementação IncFS](https://android.googlesource.com/platform/system/incremental_delivery/+/android-15.0.0_r1/incfs/incfs.cpp) · [Evidências](evidencias/030-binder-system-server.tsv)

O compositor fixou o digest dos bytes que publicou em um arquivo Darwin sem nome e somente leitura. O diretório apresentado ao Android enumera apenas os filhos concedidos da sessão. A abertura usou ANDROID_ROOT=/system com a lista restrita de bibliotecas públicas do perfil M05. O PackageManager analisou o manifesto e coletou certificados. NativeLibraryHelper usou a abertura, iteração por ABI, inspeção de bitcode e fechamento do código r1 vinculados à libandroidfw.so original. A varredura concluiu com dois pacotes de sistema e zero aplicativos de dados. Em seguida, getRequiredInstallerLPr rejeitou a lista vazia. [NativeLibraryHelper](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/com_android_internal_content_NativeLibraryHelper.cpp) · [Evidências](evidencias/030-binder-system-server.tsv)

Na imagem Google APIs de referência, os intents de instalação e desinstalação resolveram para InstallStart e UninstallerActivity de com.google.android.packageinstaller. A consulta de gerenciamento de permissões encontrou somente ManagePermissionsActivity de com.google.android.permissioncontroller, que reside no APEX de permissões. A análise local pelo apksigner confirmou certificados distintos para os dois componentes e para o APK da plataforma. A fonte aberta de PackageInstaller no r1 declara `privileged: true` e `certificate: "platform"`. O fingerprint do certificado público de desenvolvimento AOSP é c8a2e9bc… e o da plataforma capturada é 301aa3cb…. A posição em priv-app e a identidade para permissões de assinatura são contratos diferentes. A variante da imagem e o fonte aberto têm proveniências distintas. A escolha da autoridade da plataforma para um conjunto aberto integra a fronteira de confiança das fixtures. [Receita AOSP do instalador](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/packages/PackageInstaller/Android.bp) · [Receita do controlador](https://android.googlesource.com/platform/packages/modules/Permission/+/android-15.0.0_r1/PermissionController/Android.bp)

A primeira regressão da entrega apresentou EWOULDBLOCK ao reabrir o armazenamento das propriedades no teste concorrente. O controle de reabertura passou a rodar em subprocesso exclusivo e preservou a exigência de recusar um segundo titular. A regressão consolidada passou nos 157 testes convencionais, nas 30 verificações da receita ART e nas 75 classificações esperadas. [Baseline e evidências](evidencias/030-binder-system-server.tsv)

### Perfil experimental de pacotes AOSP

O SDK verificou as assinaturas dos dois primeiros pacotes construídos no Mac. O próprio Android verificou os arquivos temporários com ApkSignatureVerifier e rejeitou uma cópia com um byte de DEX alterado. SigningDetails reconheceu a capacidade PERMISSION entre os dois pacotes e a recusou nas duas direções com a plataforma Google. São provas do verificador e da relação entre signatários. A concessão efetiva de uma permissão pelo PackageManager hospedado ainda requer o boot com o conjunto instalado. [Receita e reprodução](../tests/fixtures/aosp-profile/README.md) · [Evidências](evidencias/030-binder-system-server.tsv)

| Papel consultado pelo PackageManager r1 | Composição em investigação |
| --- | --- |
| Instalador e desinstalador | PackageInstaller original em priv-app, certificado platform, intents INSTALL_PACKAGE e UNINSTALL_PACKAGE. O primeiro exige um único resolvedor privilegiado e o segundo exige um único resolvedor de sistema. |
| Controlador de permissões | PermissionController original, privilegiado, certificado platform e allowlist emitida para sua partição. A receita do APEX de permissões inclui o controlador e o classpath de serviço. |
| Extensão de serviços | O recurso config_servicesExtensionPackage aponta para android.ext.services no fonte base e no framework-res Google da sessão. A variante tplus inclui JNI e allowlist. Os overlays de produto não foram conferidos. |
| Biblioteca do sistema | ExtShared fornece android.ext.shared como biblioteca com pacote associado. A fixture contém a classe Version original. |
| Sandbox de SDK | Um único serviço de sistema deve resolver a interface do SDK sandbox. O módulo SdkSandbox usa certificado sdk_sandbox e pertence ao APEX AdServices. |
| Verificadores e gerenciador de armazenamento | A fonte aceita zero verificadores. A ausência de um resolvedor único de armazenamento gera aviso e resultado nulo. |

Os dois APKs de plataforma têm 13.827 nomes de recurso em comum. A tabela Google oferece também o identificador 0x01dc0005 para string/safety_protection_display_text. O build r1 conservou 0x01040041 para esse nome. config_servicesExtensionPackage conservou 0x010402b5. A igualdade da maioria dos identificadores não verifica os valores dos overlays nem as dependências binárias de todo o framework. [PackageManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/PackageManagerService.java) · [ADR 025](../docs/decisions/decisoes.md#adr-025--autoridade-experimental-das-fixtures-aosp)

O instalador original agora compila no Mac para o perfil AOSP. Dois builds produziram o APK sem assinatura de SHA-256 `03fb196ace726a5f6e3ef18bf84157a6ec3a395d64fbc0578f999602f4f35702`. A composição deriva do código Java e Kotlin upstream, com o SDK de sistema r1, flags gerados por aconfig e as dependências AndroidX declaradas na receita. A allowlist original de system contém oito entradas para com.android.packageinstaller. A prova recusou a tentativa de usar o APK Google como entrada e de reinicializar a autoridade existente. No AVD, PackageParser analisou a fixture em armazenamento temporário e o match original encontrou InstallStart e UninstallerActivity. O bootstrap hospedado continua dependendo do controlador de permissões, do serviço de extensão e do SDK sandbox com os APEX, classpaths e políticas correspondentes. [Receita](../tests/fixtures/aosp-profile/README.md#instalador-privilegiado-do-perfil) · [Evidências](evidencias/030-binder-system-server.tsv)

A inspeção do Drive identificou o checkpoint de fontes do export anterior e o out correspondente à APEX 0004. O manifesto efetivamente persistido contém 235 projetos. A receita de Colab preserva esses caminhos, acrescenta inicialmente 16 e solicita ao Ninja o plano incremental para os três novos titulares e SafetyCenterResources. A quantidade de ações reaproveitadas requer o plano no SSD restaurado. [Inventário e reprodução](../tests/fixtures/aosp-profile/colab/README.md)

O primeiro plano no Colab confirmou a restauração e a sincronização de 251 projetos. O Soong r1 falhou ao resolver o serviço de classpath automotivo ausente. A receita usa o SDK Car público 35 no classpath de compilação do PermissionController e preserva o AAR upstream. No Mac, o teste da API usada e os controles de retomada e falha de dependência passaram. O plano real das quatro saídas e seu build continuam pendentes no Colab. [Diagnóstico e retomada](../tests/fixtures/aosp-profile/colab/README.md#retomada-após-o-panic-do-fragmento-car)

As 25 análises seguintes no Colab acrescentaram 66 projetos e terminaram num panic do Virtualization, sem grafo. No r1, `module_common.mk` compila o SDK a partir do fonte quando `frameworks/base` existe. Com isso, `system_current` exigia os stubs de todos os módulos mainline, e cada fornecedor sincronizado trazia consumidores alheios aos quatro APKs. A receita passou a usar um produto local igual a `module_arm64`, exceto por esse seletor, compilando contra `prebuilts/sdk`. Consumidores que interrompem a análise recebem o marcador `.find-ignore` do Finder, registrado com o diagnóstico. Diretórios exigidos e diagnósticos não localizados interrompem a etapa. A ausência de regras de erro no fechamento Ninja de cada APK continua obrigatória. O teste da receita no Mac exercitou a poda com os diagnósticos do Colab, as recusas e a proveniência dos candidatos. O plano com o produto local ainda precisa rodar no Colab. [Diagnóstico e receita](../tests/fixtures/aosp-profile/colab/README.md#sdk-pré-compilado-e-poda-de-consumidores) · [Evidências](evidencias/030-binder-system-server.tsv)

Em 8 de dezembro, com o produto local, a análise do Soong terminou após uma poda em Virtualization. O fechamento Ninja do PermissionController ainda tinha três regras de erro. As três vinham do R8, que recebe os cabeçalhos do framework como classpath de referência. Com perfetto, gflags e libhwbinder, esse fechamento ficou sem regras de erro, e o do ExtServices-tplus mostrou outras duas, de TFLite e Room. Para evitar um plano por fornecedor, o fechamento estático dos quatro pacotes foi calculado sobre os `Android.bp` dos 1.425 projetos do r1. Ele listou 42 fornecedores fora da seleção inicial de 250 projetos, entre eles os oito encontrados nos planos, com as mesmas cadeias de módulos. O notebook sincroniza a lista antes do plano, e a verificação Ninja continua obrigatória para os quatro APKs. [Diagnóstico e fechamento](../tests/fixtures/aosp-profile/colab/README.md#fechamento-estático-dos-fornecedores) · [Evidências](evidencias/030-binder-system-server.tsv)

Com os 42 fornecedores sincronizados, o plano de 9 de dezembro terminou a análise do Soong e a seleção não encontrou regras de erro. O Ninja parou na ferramenta `manifest-merger`, que o Soong chama pelo caminho do binário e que o fechamento estático não via. O fechamento passou a incluir essas ferramentas e acrescentou só `prebuilts/manifest-merger`. A seleção agora lista de uma vez todas as entradas sem regra nem arquivo dos quatro APKs. [Diagnóstico](../tests/fixtures/aosp-profile/colab/README.md#ferramentas-de-host-chamadas-por-caminho) · [Evidências](evidencias/030-binder-system-server.tsv)

Com o `manifest-merger`, o build executou 6.133 de 6.189 passos. Parou no API lint do metalava para os stubs de `framework-connectivity-t`. O campo `Manifest.permission.THREAD_NETWORK_PRIVILEGED` é `@FlaggedApi` no r1 e falta nos três jars de `prebuilts/sdk/current`, usados desde a troca para o SDK pré-compilado. Uma execução com `ninja -k 0` não encontrou outra falha. Essa verificação não alcança os passos que dependem desses stubs. A receita passou a estender o baseline do módulo somente com as entradas MissingPermission que o próprio metalava grava para essas permissões. Ela registra o hash de origem e o de resultado e interrompe o build em qualquer outra falha. [Baselines do API lint](../tests/fixtures/aosp-profile/colab/README.md#baselines-do-api-lint-do-metalava) · [Evidências](evidencias/030-binder-system-server.tsv)

O compositor do perfil passou a admitir os quatro pacotes de papel junto com o instalador. Nos `Android.bp` e no Soong do r1, PermissionController usa `platform`, SdkSandbox usa `sdk_sandbox` e SafetyCenterResources tem certificado próprio. ExtServices-tplus não declara certificado e recebe o padrão do produto. Os dois certificados fora da política MAC ficam numa autoridade separada. A admissão exige os quatro papéis com o mesmo manifesto e só aceita bytes revisados. O JNI embutido precisa ser AArch64, sem compressão e alinhado a 16 KiB. A saída é a árvore de conteúdo de cada APEX, ainda sem projeção na sessão. Recompor o perfil existente pelo compositor alterado reproduziu a publicação `44d26dfc…`. A verificação sem toolchain passou. O build do Colab exportou os quatro APKs, e a revisão no Mac aprovou os quatro SHA-256. Nenhuma permissão privilegiada pedida fica fora das allowlists r1. Os filtros de MANAGE_PERMISSIONS, do serviço SdkSandboxService e do APK de recursos do Safety Center estão presentes. As três bibliotecas do ExtServices cumprem o contrato de 16 KiB. A composição publicou `16d41c0c…`, e o `apksigner` confirmou o signatário de cada papel. É uma prova de empacotamento e assinatura. O boot do PackageManager com esse conjunto depende da projeção dos três APEX. [Contrato e reprodução](../tests/fixtures/aosp-profile/README.md#pacotes-de-papel-do-r1) · [Evidências](evidencias/030-binder-system-server.tsv)

#### Consultas do PackageManager depois do instalador

Esta é uma leitura do fonte r1, sem execução. Depois de `initSystemApps` e `initNonSystemApps`, o construtor do PackageManagerService faz as consultas abaixo, nesta ordem. Seis delas abortam o boot quando o fornecedor falta, a começar pelo instalador. Nenhuma consulta posterior do construtor aborta.

| Ordem | Consulta no r1 | Condição | Ausência | Fornecedor no perfil |
| --- | --- | --- | --- | --- |
| 1 | Receptores de ACTION_PACKAGE_NEEDS_VERIFICATION | No máximo 2 de sistema | Aviso. Mais de 2 abortam | Nenhum |
| 2 | Activity de INSTALL_PACKAGE | Exatamente uma, de sistema e privilegiada | RuntimeException | PackageInstaller |
| 3 | Resolução de UNINSTALL_PACKAGE | Uma de sistema, diferente do ResolverActivity | RuntimeException | PackageInstaller |
| 4 | Activity de MANAGE_PERMISSIONS | Exatamente uma, privilegiada | RuntimeException | PermissionController |
| 5 | Armazenamento, assistente de configuração e pacotes nomeados na configuração | Um resolvedor ou pacote de fábrica | Aviso e valor nulo | Nenhum |
| 6 | Verificador de filtros e agente de domínios | Receptor com a permissão do papel | Aviso. O proxy fica sem componentes | Nenhum |
| 7 | config_servicesExtensionPackage | Valor não vazio e pacote de fábrica | RuntimeException | ExtServices-tplus |
| 8 | Biblioteca android.ext.shared | SharedLibraryInfo com pacote | IllegalStateException | ExtShared, já no perfil |
| 9 | Serviço com.android.sdksandbox.SdkSandboxService | Exatamente um, de sistema | RuntimeException | SdkSandbox |

O AAPT2 leu o framework-res Google que a sessão usa (`301aa36a…`). Ele traz android.ext.services em config_servicesExtensionPackage e com.android.permissioncontroller em config_incidentReportApproverPackage. Também traz com.android.launcher3 no componente de recentes. Os dois últimos passam por `ensureSystemPackageName`, que só registra aviso.

O construtor não consulta SafetyCenterResources. Em `SafetyCenterService.onStart`, o serviço procura o APK de recursos pela ação SAFETY_CENTER_RESOURCES_APK, entre os pacotes de sistema. Se não encontra, registra erro e desativa o Safety Center sem abortar.

O InitAppsHelper varre `app` e `priv-app` de cada APEX ativo informado pelo ApexManager. Isso só acontece quando o caminho pré-instalado do APEX fica numa partição de sistema. Os pacotes de `priv-app` recebem SCAN_AS_PRIVILEGED. As consultas 4, 7 e 9 dependem, portanto, de que a sessão exponha com.android.permission, com.android.extservices e com.android.adservices como APEX ativos pré-instalados. Hoje a projeção cobre somente o ART 0004.

Durante o boot, o PermissionManagerServiceImpl registra cada permissão privilegiada fora da allowlist. Com `ro.control_privapp_permissions=enforce`, `onSystemReady` lança IllegalStateException. O valor dessa propriedade na área projetada para a sessão ainda não foi conferido. É uma hipótese que o instalador, os pacotes de papel e a projeção dos três APEX bastem para concluir o construtor. A próxima execução vai testar isso. [PackageManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/PackageManagerService.java) · [InitAppsHelper](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/InitAppsHelper.java) · [PermissionManagerServiceImpl](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/permission/PermissionManagerServiceImpl.java) · [SafetyCenterService](https://android.googlesource.com/platform/packages/modules/Permission/+/android-15.0.0_r1/service/java/com/android/safetycenter/SafetyCenterService.java) · [Evidências](evidencias/030-binder-system-server.tsv)

#### Contêineres APEX dos pacotes de papel

**Decisão do usuário, 9 dez. 2026.** Os quatro pacotes de papel entram na sessão em contêineres APEX reais. Valem Upstream First, Host Native First e a autoridade da ADR 025, com os contratos de assinatura, AVB, classpath, privilégios, allowlists e identidade dos módulos. Publicar em `/system/priv-app` só é aceitável como diagnóstico isolado. Não serve como implementação nem como evidência de compatibilidade do PackageManager.

Esta investigação é uma leitura do fonte r1, sem execução.
- `InstallPackageHelper.scanApexPackages` passa o `modulePath` de cada `ApexInfo` ao PackageParser. Uma falha de análise lança IllegalStateException e aborta o boot.
- O `InitAppsHelper` só varre `app` e `priv-app` de um APEX ativo depois desse scan.

O contêiner precisa, portanto, ser um APK válido e assinado, com manifesto, `apex_manifest.pb`, chave pública e payload. Na referência, os três APEX são versões Google 352090000, pré-instaladas como `.capex`. O APEX do ART 0004 construído no Colab tem a mesma versão. [InstallPackageHelper](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/InstallPackageHelper.java) · [ApexManager](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/ApexManager.java)

| APEX r1 | Apps | Bootclasspath | Systemserverclasspath | Outros |
| --- | --- | --- | --- | --- |
| com.android.extservices (variante tplus) | ExtServices-tplus | nenhum | nenhum | `current_sdkinfo` |
| com.android.permission | PermissionController, SafetyCenterResources | framework-permission, framework-permission-s | service-permission | `current_sdkinfo`, compat config |
| com.android.adservices | AdServicesApk, SdkSandbox | framework-adservices, framework-sdksandbox | service-adservices, service-sdksandbox | JNI de TFLite e HPKE, `current_sdkinfo` |

Consequências para a reutilização:
- Só o APEX de extservices pode ser empacotado apenas com o APK já compilado.
- O de permissões precisa das três javalib do módulo.
- O de adservices precisa ainda de AdServicesApk e de duas bibliotecas JNI. Não compilamos nenhum dos dois.
- Empacotar só os APKs produziria um conteúdo diferente do upstream.

No `apexer` r1, a criação da imagem do payload é separada da assinatura AVB. A opção `--unsigned_payload_only` gera a imagem sem chave. A assinatura é o `avbtool add_hashtree_footer`, em Python, e pode rodar no Mac com a chave da autoridade local. O payload ext4 exige `mke2fs`, `sefcontext_compile`, `e2fsdroid` e `resize2fs`. O e2fsprogs do Homebrew no Mac fornece `mke2fs`, `resize2fs` e `debugfs`, mas não `e2fsdroid` nem `sefcontext_compile`. O `out/` restaurado no Colab é o mesmo que produziu o APEX do ART com essas ferramentas. Ainda não conferi se elas estão no grafo atual. [apexer.py](https://android.googlesource.com/platform/system/apex/+/refs/tags/android-15.0.0_r1/apexer/apexer.py)

**Coerência com as javalib Google.** A sessão roda o ART com `-Xint` e sem imagem de boot, então nenhum checksum de imagem amarra as javalib. O boot classpath fixado da sessão usa hoje as javalib Google de `com.android.permission` e de `com.android.adservices`, e o classpath do SystemServer usa `service-permission.jar` Google. Um APEX ativo construído do r1 projeta em `/apex/<módulo>/javalib` as próprias javalib. Manter as Google nesse caminho misturaria duas proveniências no mesmo módulo. É uma hipótese, a verificar, que javalib r1 e Google 352090000 expõem a mesma superfície ao framework Google, como prevê o modelo Mainline. A verificação compara classes e assinaturas dos DEX e executa o boot com as javalib do APEX r1.

[Fontes inspecionadas](evidencias/030-binder-system-server.tsv)

#### Fechamento de dependências antes do piloto APEX

A pedido do usuário, a [auditoria do fechamento de dependências](../docs/research/fechamento-dependencias-m05-m06.md) foi feita antes de qualquer nova compilação no Colab. São medições sobre a imagem fixada e leituras do fonte r1, sem execução Android.

Leituras do fonte:
- O `base_system.mk` r1 instala `com.android.extservices`, a variante com `ExtServices-sminus`, `android.ext.adservices` e TFLite.
- A referência Google tem a mesma composição.
- A escolha anterior de `ExtServices-tplus` diverge do produto.

Medições:
- O fechamento Soong do APEX de permissões não tem fornecedor ausente nos 316 projetos do checkout. Os de extservices e adservices exigem os mesmos sete projetos. Depois do plano no Colab, extservices passou a exigir também os 30 fornecedores do `libandroid` de plataforma, pela metadata de licença do NOTICE (ver abaixo).
- Todo membro das APIs r1 dos módulos existe nas javalib Google 352090000 com o mesmo descritor JVM completo: 539 membros em Permission e 674 em AdServices. O controle de mutação dos retornos `void` foi acusado em 105 de 105 e em 181 de 181 casos.
- As 54 referências da plataforma ao módulo Permission ficam na API r1, também por descritor.
- Das 23 referências ao AdServices, as 6 fora da API vêm do `android.ext.adservices.jar` Google.
- Os 28 flags aconfig dos dois APEX são READ_ONLY e iguais à release r1.
- As 7.825 constantes internas do `framework.jar` Google coincidem com o `framework-res` r1. Quatro são atributos em staging atribuídos no `<clinit>`. As 16 diferenças do primeiro relatório vinham de guardar um só ID por nome, quando a tabela tem dois para essas cores.

Decisões do mantenedor, em 9 dez. 2026:
- O perfil definitivo usa ExtServices-sminus. O ExtServices-tplus revisado fica como artefato experimental fora dele.
- O payload é montado no Mac com as ferramentas r1.
- installd, GPU e entrada continuam decisões dependentes das provas das respectivas tarefas.
- A substituição seletiva de componentes internos por implementações nativas fica para depois do M06, na [AET-119](119-substituicao-seletiva-componentes.md).

Com isso, o perfil passa a ter cinco pacotes de papel. AdServicesApk entra com o certificado próprio `com.android.adservices.api`. ExtServices-sminus e AdServicesApk ainda não têm bytes revisados, e o assinador recusa o perfil até a revisão.

**Medição das ferramentas do payload.** `mke2fs`, `e2fsdroid`, `resize2fs` e `sefcontext_compile` foram compilados no Mac a partir das fontes r1, nas revisões do `resolved.xml` do Colab. Dois diretórios independentes produziram binários idênticos. O sistema de arquivos do payload do APEX ART `d07ebc31…` foi refeito pelas regras do `apexer` e do Soong r1. Ele saiu idêntico byte a byte aos 41.840.640 bytes montados em Linux, com as 99 entradas, os rótulos SELinux, o superbloco e a raiz do hashtree iguais. [Ferramentas](../tests/fixtures/aosp-profile/apex-tools/run.sh) · [Resultado](../docs/research/fechamento-dependencias-m05-m06.md#ferramentas-do-payload-compiladas-no-mac)

**Plano no Colab.** O plano de 9 dez. 2026 restaurou o `out`, analisou o grafo e aprovou o fechamento Ninja de permission, de adservices e dos cinco membros. `com.android.extservices` ficou bloqueado. O NOTICE do APEX depende da metadata de licença de `libextservices_jni`. Essa metadata passa pelo stub NDK `libandroid.ndk` e chega ao `libandroid` de plataforma, que era uma regra de erro por falta de `libharfbuzz_ng`, `libminikin` e `libfmq`. A dependência é do produto r1, e por isso a receita sincroniza os fornecedores em vez de podar. O `closure.py` passou a seguir o stub NDK até a implementação quando a raiz é um APEX. Os números de permission e adservices não mudaram. Para extservices, a regra encontrou 30 projetos, que agora entram em `CLOSURE`. O teste da receita passou de novo.

O plano seguinte, já em `007130a`, passou pelo `libandroid` e parou em `inputconstants-rust`. Faltavam `libstatic_assertions` e `libasync_trait`, que o backend Rust do AIDL r1 acrescenta a todo crate gerado. O modelo passou a incluí-los, junto com as dependências declaradas pelo `cc_aconfig_library`. Abaixo do stub NDK, o modelo segue só dependências de módulo, porque o `meta_lic` deriva delas. Os dois crates entraram em `CLOSURE`, e permission e adservices continuam sem ausentes. O teste da receita e a baseline do M00 passaram.

No runtime de 10 dez. 2026, o plano com `fec24fb` passou nas três raízes e nos cinco membros. O build executou 10.170 de 10.981 passos e parou no R8 estrito de `service-permission`, sem `android.net.ProxyInfo` e `android.nfc.cardemulation.CardEmulation`. Pela leitura do Soong r1, o SDK compilado a partir do fonte entrega essas classes ao R8 pelas `libs` transitivas dos stubs: `prebuilts/sdk/current/system/android.jar`, que contém as duas, e dois jars `module-lib`. O SDK pré-compilado não tem essas dependências. Com aprovação do mantenedor, a receita acrescenta exatamente esses três jars como `-libraryjars` às regras r1 de `system-server.pro`, usadas só por `service-permission`, `service-adservices` e `service-sdksandbox`. O `ignore_warnings: false` não muda. Com o `r8.jar` r1, a prova falhou com as regras upstream e passou com as regras da receita. O teste da receita passou. Fica pendente comparar o `unused.txt` dos três módulos com os métodos ocultos do `framework.jar` Google. [Diagnóstico](../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server) [Cadeia e lista](../docs/research/fechamento-dependencias-m05-m06.md#fechamento-de-compilação)

Com a receita `e810c1b3`, o build retomado concluiu os três lotes e o índice do lote 4. O pacote baixado tem SHA-256 conferido. No Mac, o `export.py` releu as oito exportações do manifesto resolvido `9652a8ef…`. Os cinco membros passaram no `inspect` com o `aapt2` 35: PermissionController `7fe88cd9…`, SafetyCenterResources `a16e3db2…`, ExtServices-sminus `fb374320…`, AdServicesApk `db59af9b…` e SdkSandbox `d660521c…`. As três raízes passaram no `inspect-apex`: `com.android.permission` `357ded7e…`, `com.android.extservices` `8a5aba26…` e `com.android.adservices` `a7df4df8…`. Todas registram as regras do R8 `4833f55b…`, a poda de `Virtualization/microdroid` e os dois baselines de `framework-t`. Essa inspeção confere estrutura e proveniência. O `unused.txt` do R8 não faz parte da exportação. [Evidências](evidencias/030-binder-system-server.tsv)

**Revisão dos papéis novos, 10 dez. 2026.** O [review_roles.py](../tests/fixtures/aosp-profile/review_roles.py) revisou os cinco APKs da exportação `9652a8ef…`. Conferiu pacote, flags de depuração, componentes exportados e permissões privilegiadas contra as allowlists r1, pelos níveis de proteção do framework-res da sessão, além do JNI na cópia `zipalign -P 16 4` do assinador. Os cinco passaram sem violação, com os três papéis já aprovados como controle.
- ExtServices-sminus tem 4 permissões privilegiadas, todas na allowlist, e quatro ELF de 16 KiB.
- AdServicesApk tem 1 privilegiada, na allowlist, e nenhum JNI.
- Os dois pedem a permissão de OnDevicePersonalization, que o perfil não declara e não concede.

ExtServices-sminus `fb374320…` e AdServicesApk `db59af9b…` entraram em `APPROVED`. O alias `com.android.adservices.api` foi acrescentado à autoridade de apps sem rotacionar os existentes, e as impressões de `testkey` e do Safety Center não mudaram. A composição com os cinco papéis publicou `1326e6aa…`, e o `check_roles.py` passou. [Revisão](../tests/fixtures/aosp-profile/README.md#perfil-definitivo-com-extservices-sminus)

**Montagem dos três APEX no Mac, 10 dez. 2026.** O [apex.py](../tests/fixtures/aosp-profile/apex-tools/apex.py) roda o `apexer.py` r1 sem modificações. Usa as ferramentas de payload compiladas no Mac, o `avbtool.py` r1 e o `aapt2` 35, com fontes conferidas por SHA-256 nas revisões do `resolved.xml`. São medições no Mac, sem execução Android.
- Equivalência: com os insumos que o Soong passou ao `apexer` no Linux, o payload sem assinatura refeito no Mac é idêntico byte a byte ao de referência nas três raízes. São 23.519.232 bytes em permission, 24.244.224 em extservices e 22.257.664 em adservices. O salt é o SHA-256 do manifesto, e o hashtree recalculado tem os mesmos bytes e a mesma raiz.
- Autoridade: cada módulo tem uma chave RSA 4096 de payload AVB e um alias RSA 4096 de contêiner, distintos entre si, em `.git/aether-m05-fixture-apex-authority-v1`, fora da árvore versionada e com modos 0700 e 0600. Nada foi enviado ao Colab.
- Montagem: os APKs de teste da árvore exportada foram trocados pelos papéis assinados do perfil `1326e6aa…`, com a mesma lista de arquivos e as allowlists iguais. O `apexer` montou payload e contêiner com o `apex_build_info.pb` da referência, e o `apksigner` 35 assinou com v1 e v3.
- Verificação: certificado v3 do módulo; entradas do ZIP iguais às da referência, com manifesto, `resources.arsc`, `apex_manifest.pb`, `apex_build_info.pb` e NOTICE com os mesmos bytes; payload armazenado e alinhado a 4096; `apex_pubkey` igual à chave do módulo; `avbtool verify_image` com SHA256_RSA4096 e `apex.key` igual ao nome do módulo; versão `352090000`; conteúdo do payload igual à árvore montada.
- Recusas: um byte invertido no payload, a chave de payload de outro módulo e o certificado de contêiner de outro módulo.

Resultados: `com.android.permission` `65d530a5…`, `com.android.extservices` `5d5e9532…` e `com.android.adservices` `3c7ce36b…`. O [boot com o perfil](#packagemanager-com-o-perfil-aosp) mostrou que faltava alinhar as demais entradas, e os contêineres foram refeitos. [Montagem](../tests/fixtures/aosp-profile/README.md#montagem-local-dos-apex) · [Garantias](../docs/research/fechamento-dependencias-m05-m06.md#garantias-de-integridade-da-projeção-nativa-dos-apex)

**Projeção verificada e inventário de quatro módulos, 10 dez. 2026.** O [projection.py](../tests/fixtures/aosp-profile/README.md#projeção-verificada-dos-apex) verifica cada contêiner contra identidades públicas fixadas, confere assinatura AVB e hashtree pelo `avbtool` r1 e publica o payload somente leitura, endereçado pela raiz. Os 30 casos da primeira versão passaram, entre eles bytes adulterados, chaves e certificados de outro módulo, versão anterior, identidade revogada e conteúdo Google sob a identidade local.

Na prova isolada do serviço APEX, o compositor substituiu as entradas da imagem de base sob os três módulos pelas projeções. O cliente `system_server` recebeu exatamente ART, permission, extservices e adservices. `shell` não encontrou o serviço, e a morte do fornecedor o retirou. O inventário só com ART continua passando. Uma projeção adulterada e uma ordem de módulos errada foram recusadas antes de iniciar processos, e o driver recusou um arquivo fora dos SHA-256 fixados. O worker ganhou a publicação de nós de imagem com dono e modo Android, sem setuid, setgid ou escrita.

Esta prova não executa o SystemServer. A [composição com ele](#packagemanager-com-o-perfil-aosp) é uma prova separada. [Garantias cobertas e em aberto](../docs/research/fechamento-dependencias-m05-m06.md#garantias-de-integridade-da-projeção-nativa-dos-apex)

O `unused.txt` dos três módulos veio do mesmo runtime. A comparação com a hierarquia Google marcou 28 remoções: `getTransactionName(int)` e `getMaxTransactionId()` em 14 `Stub` AIDL, 1 de `service-permission` e 13 de `service-sdksandbox`. Esses métodos sobrescrevem métodos `@hide` de `android.os.Binder`, que os jars de API não declaram. `service-adservices` não teve nenhuma. No controle com os jars Google como biblioteca, nada foi marcado. As javalibs Google mantêm os dois métodos em 8 dessas classes. Pelo fonte r1 e pela varredura da dex da imagem, eles só alimentam o nome da fatia de trace AIDL quando `TRACE_TAG_AIDL` está ativo. O despacho não muda. O R8 upstream recebe os header jars de `framework` e `ext` e as bibliotecas core platform. Esta é a condição de revisão registrada na receita, e a escolha aguarda o mantenedor. [Resultado e cadeia](../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server) · [Ferramenta](../tests/fixtures/aosp-profile/audit/r8_unused.py)

**Receita.** A receita do Colab agora compila as três raízes APEX em lotes, depois de sincronizar os sete projetos. Ela exporta cada raiz com o APEX de referência, a árvore do payload e os insumos do `apexer`. O teste da receita passou com o Ninja r1. A compilação remota não foi iniciada. [Receita](../docs/research/fechamento-dependencias-m05-m06.md#receita-consolidada-do-colab) · [Garantias da projeção](../docs/research/fechamento-dependencias-m05-m06.md#garantias-de-integridade-da-projeção-nativa-dos-apex)

[Ferramenta](../tests/fixtures/aosp-profile/audit/run.sh) · [Evidências](evidencias/030-binder-system-server.tsv)

### PackageManager com o perfil AOSP

Em 10 dez. 2026, o SystemServer original iniciou com o `framework-res` r1, ExtShared, PackageInstaller, a política MAC do perfil `1326e6aa…` e os três APEX projetados. As javalib de permission e adservices vêm dos APEX r1, e o driver deixa de publicar as da imagem Google nesses módulos.

O PackageManager varreu os quatro APEX e 12 pacotes. O construtor passou pelas seis consultas que [abortam o boot](#consultas-do-packagemanager-depois-do-instalador) e chegou a `reconcileAppsData`. Para isso foram necessárias quatro mudanças:
- **Listagem de diretórios.** O `SystemConfig` e o `InitAppsHelper` listam `/system`, `/apex` e os módulos. O worker passou a listar os diretórios das imagens publicadas, mediante concessão explícita ao SystemServer autorizada pela política original. A lista só contém nós exportados para a sessão.
- **IncFS.** Ao ler as permissões, o `SystemConfig` consulta a versão do IncFS. O JNI passou a registrar os cinco métodos do `IncrementalManager` r1, sobre a `libincfs.so` original.
- **Alinhamento dos APEX.** O parser original recusou o contêiner de adservices, porque o `resources.arsc` não estava alinhado. O Soong assina com `signapk -a 4096`, e a montagem local alinhava só o payload. Os três contêineres foram refeitos: permission `9c42fc3c…`, extservices `8a67f646…` e adservices `daaae2cc…`. A projeção agora recusa entradas desalinhadas.
- **`statfs`.** Os nós de `/system` usam a captura da referência. Cada APEX usa o valor calculado do próprio superbloco. A fórmula reproduziu as capturas dos APEX `i18n`, `runtime` e `statsd` da referência.

O boot parava quando o módulo de permissões cria `/data/misc/apexdata/com.android.permission`, fora do armazenamento concedido. O Android cria esse diretório antes do SystemServer. O `PackageCacher` não grava cache. O serviço `package` ainda não é publicado, e nenhuma permissão foi conferida.

Esse limite e o do `installd` foram resolvidos na [AET-121](121-installd-rust.md#resultado). O boot passou a concluir `reconcileAppsData` e parava quando o PackageManager grava as [próprias configurações](#configurações-do-packagemanager). O SystemServer também passou a ter threads Binder, sem as quais nenhum outro processo conseguiria chamá-lo.

Observação em aberto: ExtServices-sminus e AdServicesApk declaram as mesmas quatro permissões `ACCESS_ADSERVICES_*`, e o dono variou entre dois boots. Falta saber se a referência tem a mesma variação.

O perfil anterior, com dois pacotes e sem instalador, continua passando. [Reprodução](../tests/differential/README.md#descoberta-do-serviço-apex) · [Evidências](evidencias/030-binder-system-server.tsv)

### Configurações do PackageManager

Em 10 dez. 2026, o PackageManager original gravou as próprias configurações em `/data/system` e terminou de iniciar. `StartPackageManagerService` publica `package` e conclui. Nenhum outro processo consultou o serviço ainda. Depois vêm o UserManager e o `SetSystemProcess`, em que o ActivityManager registra os seus serviços. O boot parava quando o ActivityManager abre o socket do `lmkd`. A [AET-122](#lmkd) resolveu esse limite.

Uma segunda sessão sobre o mesmo armazenamento reconheceu as configurações da primeira. Ela não se tratou como primeiro boot, só conferiu de novo os certificados dos APEX e do `framework-res`, e manteve todos os UIDs.

**Registros protegidos.** `packages.xml`, `package-restrictions.xml` e suas reservas entram no mesmo armazém de integridade dos [cadastros de usuário](#integridade-persistente), com modo 0660. O Android grava cada um em três passos: renomeia o atual para backup, escreve o novo e apaga o backup. Se a sessão morrer no meio, a seguinte recupera o backup selado. Uma cópia do armazém em outro diretório é recusada, porque os inodes são fixados.

**`packages.list`.** Na referência, o arquivo pertence a 1000:1032, com modo 0640 e rótulo `packages_list_file`. O Aether só aceita esse grupo, esse modo e esse rótulo. O grupo e o rótulo são conferidos, mas não aparecem no arquivo do Mac.

**Rótulo de criação.** O Java escolhe o rótulo pelo `file_contexts` e o grava em `/proc/thread-self/attr/fscreate`. O Aether consulta `process:setfscreate` na política da imagem e guarda o rótulo por thread. Criar um arquivo com rótulo diferente do esperado para o nome interrompe o worker. As funções nativas vêm do `android_os_SELinux.cpp` r1 sobre a `libselinux.so` original.

**Service Manager travado.** O `SetSystemProcess` não terminava. O Aether aceitava 32 avisos de morte por processo, e o Service Manager pede um para cada serviço. O pedido recusado era repetido sem fim. O limite agora é o mesmo dos objetos Binder, 1.024.

Limites em aberto:
- O estado das permissões de runtime não é preservado entre sessões. O módulo tenta selar o arquivo, e o Aether recusa porque o diretório não está no armazém de integridade.
- Faltam funções nativas em threads secundárias, como a do `batterystats`. Elas falham sem parar o boot.

[Reprodução](../tests/differential/README.md#configurações-do-packagemanager) · [Evidências](evidencias/030-binder-system-server.tsv)

### lmkd

Com o [`lmkd` em Rust](122-lmkd-rust.md#resultado), o ActivityManager conecta, registra o processo do sistema e conclui o `SetSystemProcess`. O JNI passou a incluir o `android_net_LocalSocketImpl.cpp` r1.

O limite seguinte era o `setThreadGroupAndCpuset` do DisplayManager, [resolvido abaixo](#grupo-e-cpuset-de-outras-threads).

[Reprodução](../tests/differential/README.md#lmkd-da-sessão) · [Evidências](evidencias/122-lmkd-rust.tsv)

### Grupo e cpuset de outras threads

O DisplayManager põe suas três threads no grupo `top-app` pela thread principal. A sessão agora faz isso de verdade, com a [revisão da ADR 021](../docs/decisions/decisoes.md#revisão-grupo-e-cpuset-entre-threads). A prioridade e a latência mudam na hora. A política de disco é aplicada pela própria thread antes da próxima chamada ao sistema.

O teste compara 54 casos com o `libprocessgroup` original: dois tipos de perfil, nove grupos e três alvos. A referência aceita todos. O Aether recusa 24, listados no teste: 18 são de uma thread inexistente e 6 são dos grupos -1, 6 e 7 de `setThreadGroup`.

O `ResourcesManagerService` pediu em seguida o JNI original de `ResourceTimer`, compilado do r1 sem mudança de comportamento. Com ele, o SystemServer **conclui o `startBootstrapServices`** e entra no `startCoreServices`.

O boot agora para no `BatteryService`. Ele procura o HAL de bateria (`android.hardware.health.IHealth/default`), não encontra, e cai no caminho HIDL antigo, que exige o `HwBinder`. Outras faltas observadas, sem interromper o boot:
- o serviço `idmap2d`, pedido pelo OverlayManager. O aviso entra em repetição até o `dropbox` existir;
- o JNI do `SensorService`, numa thread separada;
- `/data/misc/critical-events`, pedido pelo Watchdog cerca de 20 s depois da parada.

[Reprodução](../tests/differential/README.md#mediação-de-perfis-de-thread) · [Evidências](evidencias/030-binder-system-server.tsv)

### HAL de bateria

Com o [HAL de bateria em Rust](124-hal-bateria-rust.md#resultado), o SystemServer conclui o `startCoreServices` e entra no `startOtherServices`. Três peças acompanharam o HAL:
- o JNI original do `HwBinder`, porque o `BatteryService` cria o callback HIDL antigo mesmo sem usá-lo;
- o JNI original do `LightsService`, que apaga o LED de carga. Sem HAL de luzes, o código original desiste na primeira chamada;
- os diretórios `/data/rollback`, `/data/rollback-history`, `/data/rollback-observer` e `/data/misc/critical-events`, que o `init` do Android cria. Dono, modo e rótulo vêm da referência. São vazios a cada sessão.

No controle com o perfil de 12 pacotes, o boot para em `InstallSystemProviders`: o ActivityManager procura o `SettingsProvider`, um app do sistema que o perfil da sessão não inclui. O erro é `Failed to find provider info for settings`. O `idmap2d` e o JNI do `SensorService` continuam ausentes, sem interromper o boot.

[Evidências](evidencias/124-hal-bateria-rust.tsv)

### SettingsProvider, Shell e DeviceConfig

O perfil AOSP com SettingsProvider e Shell, compilados do Android 15 r1 e assinados pela autoridade já existente, passa de 12 para 14 pacotes. O PackageManager resolve os mesmos papéis obrigatórios e o `installd` prepara nove conjuntos de dados com os donos, modos e rótulos esperados. O SettingsProvider inicializa o usuário 0 com o SQLite original. A adaptação usa arquivos da sessão, JNI upstream de MemoryIntArray e uma região ashmem hospedada sobre memória compartilhada do macOS. A mesma fixture ELF rodou nos dois ambientes e confirmou os mapeamentos compartilhados, a vida da região após fechar o descritor e as recusas de redimensionamento e de escrita. A troca de regiões ashmem entre processos e a persistência de configurações do provedor entre sessões seguem em validação.

O controle sem o JAR de serviço chega a `DeviceConfigInit$Lifecycle` e observa a ausência da classe. O AVD API 35 ARM64 de 16 KiB tem `service-configinfrastructure.jar` no `SYSTEMSERVERCLASSPATH`, depois de `service-art.jar` e antes de `service-permission.jar`. O perfil do Aether verifica o SHA-256 `00c4f39b753c60b2b1ed7804cb4cc9461742d3e03962deb693df567235060cfd` e publica o arquivo somente para leitura no caminho original. Com esse JAR, o SystemServer inicia a classe original, conclui `InstallSystemProviders` e chega a `HintManagerService$NativeWrapper.nativeInit()`. O teste encerra o worker depois de observar essa falha e verifica a revogação de Binder.

Na revogação, o Service Manager pode devolver um handle até processar a morte do processo que o publicou. O observador libera o buffer e consulta novamente quando a chamada ao handle retorna `NotConnected`. A prova continua a exigir a resposta de ausência do Service Manager. A consulta durante a vida dos serviços e a recusa aos papéis sem autorização continuam obrigatórias.

O caso com DeviceConfig e sem o JNI seguinte para no HintManager. No r1, ele chama o `PowerHalController` durante a construção e consulta a frequência para sessões ADPF. O AVD publica `android.hardware.power.IPower/default` e anuncia suporte com período de 1.000.000 ns. O código nativo do Aether ainda precisa de uma fronteira verificada para esse contrato. Ainda faltam a prontidão completa do SystemServer e a Activity headless. [Reprodução](../tests/differential/README.md#settingsprovider-e-deviceconfig) · [Evidências](evidencias/030-binder-system-server.tsv) · [JNI do HintManager r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/jni/com_android_server_hint_HintManagerService.cpp)

### HintManager no perfil headless

A fixture `package-hint` compila o JNI original do Android 15 r1 com os contratos congelados AIDL Power v5 e HIDL Power 1.0 a 1.3. Ela liga ao `libpowermanager.so` da mesma referência e mantém as dependências dentro do namespace de plataforma. O inventário confere os hashes, os segmentos executáveis e RELRO. A única edição na unidade upstream exclui um include AIDL que o código não usa.

O controle anterior falha ao resolver `HintManagerService$NativeWrapper.nativeInit()`. Com a variante nova, o JNI chama o `PowerHalController` original. A sessão não declara o Power HAL AIDL. A busca HIDL original também observa a ausência de um fornecedor. O processo conclui `StartHintManager` e `StartRoleManagerService` e alcança a ausência de `VibratorManagerService.nativeInit()`. A prova confere essas marcas e revoga os serviços após encerrar o worker. O AVD declarou IPower e reportou sessões ADPF. O recorte hospedado exercita a inicialização sem esse HAL e ainda precisa de prova para consultas ADPF por clientes e para qualquer ajuste de desempenho. [Reprodução](../tests/differential/README.md#hintmanager-no-perfil-headless) · [Evidências](evidencias/030-binder-system-server.tsv)

### VibratorManager e chegada ao AlarmManager

A variante `package-vibrator` compila os JNI originais de VibratorManager e VibratorController. O AIDL C++ v2 vem da API congelada do r1. Os headers HIDL 1.0 a 1.3 correspondem às APIs do VNDK. O build liga `libvibratorservice.so`, `libvibrator.so` e a interface C++ da imagem de referência. A inspeção valida o alinhamento de 16 KiB, a faixa executável e RELRO das dependências admitidas.

No AVD, o Service Manager encontra `vibrator_manager`, `IVibratorManager/default` e `IVibrator/default`. Na sessão headless do Aether, o SystemServer conclui VibratorManager e DynamicSystemService com o controlador Android original e sem os provedores de vibração. A publicação do serviço passa pela política SELinux. A prova verifica a inicialização, a próxima falha e a retirada de serviços durante o encerramento. A execução headless ainda não foi comparada em chamadas de cliente para IDs ou efeitos de vibração.

O ponto seguinte é o carregamento upstream de `libalarm_jni.so` no AlarmManager. O ELF da referência usa `timerfd_create`, `timerfd_settime`, `timerfd_gettime` e epoll. O JNI cria seis timers com relógios monotônico, realtime e boottime, incluindo as variantes que acordam o dispositivo, e acompanha ajustes no relógio civil. O Aether já implementa o timerfd relativo usado pela primeira prova Binder. [Reprodução](../tests/differential/README.md#vibratormanager-no-perfil-headless) · [Evidências](evidencias/030-binder-system-server.tsv)

### AlarmManager sem permissão de despertar

A captura de referência fornece `libalarm_jni.so` no namespace de plataforma. O teste com o ELF original reproduziu a parada na primeira chamada a `timerfd_create(CLOCK_REALTIME_ALARM)`. O Linux exige `CAP_WAKE_ALARM` para esse relógio e para `CLOCK_BOOTTIME_ALARM`. O AVD abriu o dispositivo no controle privilegiado e recusou os dois relógios ao executar a fixture com UID 2000 e capacidades efetivas zeradas.

O Aether valida os flags, recusa os dois relógios com `EPERM` no perfil atual e preserva a criação do timer monotônico. O mesmo ELF confirmou os três casos e os flags inválidos no AVD sem privilégio e no worker do Mac. No boot, o JNI real de alarmes recebe `EPERM`, limpa os descritores que abriu e o Android chega a `SystemClockTime.init()`. O teste verifica tanto a recusa quanto essa próxima marca. Esse recorte exercita a política de permissão do worker. Temporizadores absolutos, cancelamento após alteração do relógio e despertar do host seguem em aberto.

O `init()` de SystemClockTime procura `/dev/rtc` e prepara o objeto JNI. A operação de escrita no Android chama `settimeofday` e `RTC_SET_TIME`. O Aether ainda precisa verificar a inicialização com o relógio de leitura já disponível e a separação de qualquer alteração de relógio do convidado. [Reprodução](../tests/differential/README.md#alarmmanager-sem-permissão-de-despertar) · [Evidências](evidencias/030-binder-system-server.tsv) · [UAPI Linux](https://github.com/torvalds/linux/blob/master/fs/timerfd.c)

### SystemClockTime e chegada ao InputManager

A variante `package-clock` registra o JNI r1 de `SystemClockTime`. O inicializador original procura o link `/dev/rtc`, aceita sua ausência e usa a leitura do relógio civil já disponível. Na execução com a hora corrente acima da data base da imagem, o AlarmManager concluiu o início sem pedir alteração do horário. As operações de ajuste do relógio ficam fora do recorte validado.

O controle com `--alarm-service` termina no JNI ausente de `SystemClockTime.init()`. Com a nova variante, o observador exige a recusa de despertar, a conclusão de AlarmManager e a entrada em `InputManagerService`. O próximo limite executado é `NativeInputManagerService$NativeImpl.init(InputManagerService, MessageQueue)`.

O JNI r1 do InputManager cria o InputManager nativo e seu leitor, que inicializa o EventHub. O EventHub cria epoll, inotify e o canal de despertar do leitor. Ele admite que `/dev/input` ainda não exista e, nesse caso, exige observar `/dev` com `IN_CREATE | IN_DELETE`. A sessão headless concede um `/dev` privado ao SystemServer autenticado e verifica a política SELinux do rótulo `device`. A fixture confirmou a mesma máscara de observação e a identidade do diretório no Aether e no Android. No Mac, também confirmou `ENOENT` para `/dev/input`, recusa de escrita, ausência de nomes da pasta de apoio e recusa da concessão ao papel `shell`. [ADR 030](../docs/decisions/decisoes.md#adr-030--raiz-de-dispositivos-privada-no-m05). O contrato para oferecer dispositivos vindos do Mac pertence à AET-033. [Reprodução](../tests/differential/README.md#systemclocktime-e-inputmanager) · [Evidências](evidencias/030-binder-system-server.tsv)

No AVD de referência, os inodes de `/dev` e `/dev/input` aparecem no mesmo descritor inotify do SystemServer com máscara `0x300`. O `/dev` é tmpfs com rótulo SELinux `device` e `/dev/input` tem rótulo `input_device`. O ELF de referência exporta o registro JNI em `libandroid_servers.so`, o construtor de InputManager em `libinputflinger.so` e o de EventHub em `libinputreader.so`. O inventário de dependências ELF e a observação no AVD estão no [registro de evidências](evidencias/030-binder-system-server.tsv).

O EventHub abre o pipe de despertar com `O_CLOEXEC`, torna cada ponta não bloqueante por `F_SETFL` e usa epoll para ler notificações. A primeira execução da fixture reproduziu a syscall pendente no Mac. Com o pipe nativo do Darwin, o mesmo ELF confirmou a troca de modo por ponta, o retorno `EAGAIN` com o pipe vazio, a entrega por `EPOLLIN`, a recusa das pontas erradas e `EPIPE` após fechar o leitor e ignorar `SIGPIPE`. A prova desse pipe cobre prontidão em uma máquina acordada. O AVD confirmou que o SystemServer possui `CAP_BLOCK_SUSPEND` e conserva `EPOLLWAKEUP` no epoll. A fixture do M05 verificou a política `block_suspend` e usou o mesmo endpoint de energia do PowerManager para proteger as notificações internas. No Mac, `pmset` confirmou zero asserções com o epoll armado e ocioso, uma asserção enquanto a notificação aguardava processamento e a liberação na próxima espera após o consumo. A fixture também confirmou revogação ao remover o registro, fechar o epoll, matar o worker, sair por erro e encerrar o supervisor. A concessão preservou a chegada ao JNI pendente do InputManager. [Decisão de energia](../docs/decisions/decisoes.md#revisão-proteger-notificações-internas-do-eventhub). [Contrato de epoll](https://man7.org/linux/man-pages/man7/epoll.7.html) · [Evidências](evidencias/030-binder-system-server.tsv)

A prova separada executou o construtor, `wake()` e o destrutor do EventHub no `libinputreader.so` do AVD. O mesmo ELF e a mesma biblioteca executaram no Mac. O `pmset` confirmou zero asserções após a construção, uma após `wake()` e zero após o destrutor, enquanto o worker ainda estava vivo. O libcap original exigiu `PR_CAPBSET_READ`. O Aether preserva o conjunto limitador vazio da sessão e a fixture confere `EINVAL` para uma capacidade inexistente nos dois ambientes.

O fechamento por `DT_NEEDED` medido no AVD reuniu 28 imagens para `libinputreader.so`, 73 para `libinputflinger.so` e 312 para o `libandroid_servers.so` completo. O teste isolado admite somente o fechamento do leitor. O controle com a BoringSSL original da imagem parou na verificação de integridade FIPS. O recorte hospedado reutilizou a BoringSSL da AET-031 com verificação ativa. A sonda também passou a executar `EventHub::getEvents(0)` até `FINISHED_DEVICE_SCAN`. O teclado virtual `Virtual` com ID textual `<virtual>` apareceu nos dois ambientes. No Mac foi o único dispositivo adicionado e a varredura não manteve a asserção ativa. O JNI e as threads do InputManager ainda precisam de execução na sessão do SystemServer. [Reprodução](../tests/differential/README.md#eventhub-original) · [Evidências](evidencias/030-binder-system-server.tsv)

O JNI r1 de InputManager compilou com AIDL, HIDL e aconfig da referência. A linkedição de diagnóstico mostrou que a composição usa `InputReaderBase` e `VibrationElement` para os símbolos que os ELF originais não exportam. A variante hospedada ligou com o PowerManager da sessão e chegou ao linker Android. A primeira execução parou em `libinputflinger.so`, e com o primeiro lote de bibliotecas o linker prosseguiu até `libprotobuf-cpp-lite.so`.

O controle com `libandroid_runtime.so`, `libhwui.so` e suas dependências observadas reproduziu o limite de 128 faixas executáveis do tratamento de sinais em `mmap` RX, antes do registro do JNI. A comparação por nome após o primeiro lote apontou pelo menos 166 bibliotecas adicionais vinculadas a `libandroid_runtime.so`, incluindo componentes de câmera e DRM. A composição provisória ficou nos artefatos de diagnóstico. A sessão verificada continua no perfil anterior. A variante seletiva seguinte compilou os componentes de entrada de `libandroid_runtime` e `libinputservice` a partir do AOSP. A linkedição eliminou as duas bibliotecas inteiras, com 14 referências ainda fornecidas pelo HWUI em bitmap, canvas, paint e matriz. A projeção de diagnóstico caiu de 187 para 166 bibliotecas adicionais e voltou a atingir o limite de 128 faixas antes do registro JNI. O `Android.bp` upstream separa as quatro unidades gráficas C++ e vincula suas implementações a HWUI e Skia. A investigação seguinte preservou o HWUI e mediu a tabela de sinais. [Evidências](evidencias/030-binder-system-server.tsv)

#### Capacidade das faixas executáveis

A tabela estática de faixas RX nasceu com 32 pares atômicos no bootstrap do Bionic (`6e598dd`). A prova de namespaces e heap do ART a aumentou para 128 (`2b1a4ee`). A implementação publica endereços estáveis para a consulta feita pelo handler de sinais Darwin. Os commits não registram dimensionamento para nenhum dos dois valores. O handler exige que o PC de retomada permaneça na mesma faixa publicada. Por isso, somente páginas adjacentes do mesmo segmento inicial são agrupadas. Os mapeamentos RX dinâmicos conservam seus próprios limites, inclusive quando são vizinhos. Unir faixas de donos diferentes ampliaria a retomada e misturaria seus ciclos de retirada. [ADR 013](../docs/decisions/decisoes.md#adr-013--x18-auditado-e-sinais-no-processo-de-prova)

Com o JNI seletivo `79985162b314d38f8fbbd9a76e53779a2576de6d477b366195dd7839582117a8` e HWUI intacto, o controle instrumentado de 1.024 entradas usou 272 posições até o primeiro bloqueador após o mapeamento das bibliotecas. O inventário no Android 15 API 35 ARM64 com páginas de 16 KiB identificou 283 caminhos na projeção do SystemServer, dos quais 269 tinham um segmento RX conferido e 14 eram arquivos do perfil sem correspondente no inventário de referência. A composição gráfica do app, incluindo `libandroid_runtime`, `libandroid`, HWUI, `libgui`, `libui`, EGL, GLESv2 e Vulkan, contém 231 segmentos RX. Sobre a projeção do SystemServer ela acrescentaria 24. As raízes opcionais de driver EGL, Vulkan e mapper do AVD acrescentariam outros 20. A união conservadora soma 327 caminhos, dos quais 313 têm um segmento RX conferido. Cada worker possui sua própria tabela. A união dimensiona um processo hipotético com todos os provedores. A composição nativa no macOS não consome entradas do guest. A estimativa não é um teto de compatibilidade nem uma execução do M06. [Inventário gráfico](../docs/research/fechamento-dependencias-m05-m06.md#janela-gráficos-e-entrada-m06) · [Evidências](evidencias/030-binder-system-server.tsv)

A tabela pré-alocada comporta 512 entradas e usa 12.296 bytes estáticos por worker ARM64, ante 2.048 bytes. A capacidade fica acima do inventário e pode ser revista com medidas do M06. Dimensionar antes da execução exigiria um fechamento confiável que incluísse `dlopen` e divisões de mapeamentos durante a sessão. Um índice ordenado com snapshots exigiria manter cada versão enquanto um handler puder observá-la. Uma palavra atômica com limites já codificados exigiria restringir a geometria representável. A tabela estática usa o limite de posições publicadas para delimitar sua varredura e valida os dois endereços pela mesma geração. Um handler que interrompa o escritor pode descartar a entrada em atualização, sem espera, locks ou alocação. O `SPACE` existente serializa quem publica. O loader continua dono das páginas iniciais e os mapeamentos dinâmicos retêm seus respectivos backings. A capacidade é conferida antes do `mmap` RX e antes de publicar qualquer faixa inicial. O `munmap` revoga somente o trecho retirado, conserva as pontas e restaura a inscrição se o host falhar. O chamador continua responsável por sincronizar as threads que executem código antes de desmapear sua região.

No MacBook M3, três séries com um milhão de operações por caso, compiladas com `rustc -O`, mediram as medianas abaixo em ns/op. A medição isola metadados e exclui as chamadas de VM do host e a entrega completa de um sinal.

| Faixas ocupadas | Versão | Primeira faixa | Última faixa | Ausência | Remover e republicar a última |
| ---: | --- | ---: | ---: | ---: | ---: |
| 32 | Anterior | 0,48 | 12,32 | 54,48 | 66,93 |
| 32 | Atual | 1,53 | 13,84 | 13,39 | 12,11 |
| 128 | Anterior | 0,49 | 56,72 | 55,08 | 97,64 |
| 128 | Atual | 1,37 | 57,65 | 57,54 | 45,23 |
| 272 | Atual | 1,40 | 115,12 | 115,01 | 92,52 |
| 512 | Atual | 1,34 | 211,58 | 211,33 | 157,78 |

Ao preencher a tabela, a publicação isolada de metadados teve mediana de 2,02 ns por faixa em 128 entradas, ante 22,07 ns. Em 272 entradas a mediana foi 1,95 ns e em 512 foi 1,98 ns. A baseline M00 passou com 235 testes convencionais, 30 da receita, cinco do armazém e todas as 75 classificações diferenciais esperadas, incluindo memória executável e contexto de sinais. [Evidências](evidencias/030-binder-system-server.tsv)

Com a tabela de 512, a segunda execução mapeou o HWUI original e voltou a parar na syscall 216. O pedido era aumentar a origem de 16 para 32 KiB com `MREMAP_MAYMOVE`. O registro do JNI e a entrega de eventos no SystemServer seguem em validação. [Evidências](evidencias/030-binder-system-server.tsv)

#### Crescimento anônimo do Bionic e entrada no JNI

O rastreio encontrou o mapeamento anônimo privado `atexit handlers` com 16 KiB RW, seguido por uma página ocupada. É o vetor que o Bionic r1 cresce em `AtexitArray::expand_capacity`. A referência Linux 6.6 prefere estender na origem quando há espaço e usa outro endereço com `MREMAP_MAYMOVE` quando a extensão está ocupada. O backend usa `mach_vm_allocate` sem sobrescrever a área seguinte. Quando ela está ocupada, reserva um destino maior, move o prefixo com a primitiva Mach que já atende a sombra CFI e deixa a extensão zerada. O caso aceito exige origem anônima integral, proteção uniforme e a posse do convidado. O nome, a proteção e os bytes existentes seguem no resultado. [Bionic r1](https://raw.githubusercontent.com/aosp-mirror/platform_bionic/android-15.0.0_r1/libc/bionic/atexit.cpp) · [Linux 6.6](https://raw.githubusercontent.com/torvalds/linux/v6.6/mm/mremap.c) · [Mach VM](https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/osfmk/mach/mach_vm.defs)

O SystemServer com o JNI seletivo passou pelo crescimento e entrou em `StartInputManagerService`. O log alcançou a criação de `InputFlingerRust` e a inicialização do `InputTracer` para `android.input.inputevent`. Em seguida, a syscall 210 (`shutdown`) barrou a execução. Uma thread paralela também relatou o carregamento malsucedido de `libfdtrack.so`. A primeira prova de crescimento foi encerrada cedo por essa linha da thread paralela. A segunda prova aguardou a falha do worker e confirmou que a thread principal chegou ao InputManager. [Evidências](evidencias/030-binder-system-server.tsv)

#### Encerramento de socket no InputTracer

O trace da sessão mostrou criação de um socket Unix, `connect` com `ENOENT` e `shutdown(SHUT_RDWR)` no mesmo descritor. O cliente Perfetto usa essa sequência para liberar seu socket quando a conexão falha. Na referência, `shutdown` do socket desconectado retorna 0 e registra as direções encerradas. A sonda confirmou `POLLIN` e `POLLRDHUP` adicionais após o fechamento de leitura. O Aether registra essas direções na descrição convidada e as usa no `ppoll`. O perfil de stream conectado usa o fechamento de escrita nativo do Darwin. O diferencial com o mesmo ELF passou no Android e no Aether, inclusive a entrega de uma resposta depois do fechamento da escrita. O resultado de `connect` preserva a ausência do endpoint. [Perfetto](https://android.googlesource.com/platform/external/perfetto/+/7f084482e29ba83d08b30ee26d765b543e3d6c53/src/base/unix_socket.cc) · [AF_UNIX no Linux 6.6](https://raw.githubusercontent.com/torvalds/linux/v6.6/net/unix/af_unix.c)

#### Espera pelo SurfaceFlingerAIDL

A execução seguinte, com o JNI original do InputManager e o encerramento Unix, chegou outra vez ao `InputTracer`. O Service Manager autorizou que o SystemServer descobrisse `surfaceflinger_service`, mas o log registrou 25 esperas por `SurfaceFlingerAIDL` antes do fim da prova. O Android de referência registrou esse serviço. O construtor original de `InputDispatcher` chama `SurfaceComposerClient::getDefault()->addWindowInfosListener`. A primeira referência ao cliente conecta-se a `ISurfaceComposer` e pede `createConnection`. A inscrição requer o identificador do listener, o canal de confirmação e o estado de janelas e displays, seguidos por atualizações e retirada do listener. A autoridade atual já publica a geometria do display lógico por sessão e controla sua vida útil. O mantenedor autorizou o contrato Binder headless no M05 como fundação do compositor definitivo do M06, sobre a autoridade do display da sessão. A apresentação de pixels pertence ao M06. [Contrato AIDL r1](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/aidl/android/gui/ISurfaceComposer.aidl) · [ADR 023](../docs/decisions/decisoes.md#adr-023--display-lógico-privado-por-sessão) · [Evidências](evidencias/030-binder-system-server.tsv)

O teste de política de threads macOS relatou prioridade base 4 antes e depois da mudança em duas execuções com o Mac a bateria. A baseline completa foi repetida com o Mac ligado à alimentação e o executor com prioridade 31. A repetição passou com os oráculos originais. [Evidências](evidencias/030-binder-system-server.tsv)

#### Compositor Binder headless

A autoridade do display privado continua sendo a fonte da configuração e da revogação. Quando o compositor da sessão hospeda o SystemServer com o Service Manager original, um participante Rust registra `SurfaceFlingerAIDL` nesse mesmo domínio. A implementação reaproveita transferência de referências, contexto autenticado e observação de morte do Binder. Uma conexão devolve seu próprio objeto `ISurfaceComposerClient`. O usuário do display recebe o objeto publicador e o identificador ao registrar o listener. O estado enviado vem do display lógico da sessão. No cenário headless da prova, a lista de janelas está vazia porque a cena ainda não possui superfícies. A revogação envia a retirada do display real. A retirada explícita e a morte encerram inscrições e confirmações pendentes. A criação de camadas, buffers, BLAST, apresentação e fonte de vsync continuam no backend do M06. [ADR 023](../docs/decisions/decisoes.md#adr-023--display-lógico-privado-por-sessão)

O mesmo ELF de prova consultou o SurfaceFlinger original do Android e o compositor Rust e obteve uma conexão com descritor `android.gui.ISurfaceComposerClient`. No Mac, o papel SystemServer recebeu a atualização inicial (display lógico 0 de 1080 × 2400), confirmou a entrega, recebeu a retirada após revogação e removeu o listener. O shell encontrou o serviço e teve a abertura da conexão recusada, como exige a concessão privada. Na sessão com os JNI originais, `StartInputManagerService` terminou, o EventHub foi construído e o SystemServer iniciou o `DeviceStateManagerService`. A próxima falha observada é `SystemSensorManager.nativeClassInit()`, com o cliente JNI ainda ausente. A entrega funcional de eventos e o ciclo da Activity continuam em validação. [Evidências](evidencias/030-binder-system-server.tsv)

#### JNI de sensores e chegada ao WindowManager

O JNI original de `SystemSensorManager` depende do `sensorservice` nativo. No Android de referência, o Service Manager publica o serviço dentro do SystemServer e o HAL AIDL de sensores em processo separado. O AVD expõe 12 sensores Goldfish emulados. A prova hospedada compilou os JNI de cliente e servidor do AOSP r1 e usou a `libsensorservice.so` exata da referência, sem projetar o HAL Goldfish nem adicionar sensores. A publicação reutilizou as bibliotecas já concedidas e fixou RX e RELRO pelos offsets de arquivo dos segmentos ELF. [Evidências](evidencias/030-binder-system-server.tsv)

Na prova hospedada, o JNI original iniciou o serviço nativo, gerou a chave HMAC no armazenamento privado da sessão e o Service Manager autorizou o registro de `sensorservice`. O `DeviceStateManagerService` terminou e a fase 200 foi alcançada. A thread de display encontrou `SurfaceControl.nativeGetNativeTransactionFinalizer()` ausente durante a criação de uma transação no WindowManager original. O controle reproduziu essa fronteira e verificou a retirada da prontidão e dos serviços admitidos. O carregamento das bibliotecas e a inicialização de sensores foram demonstrados no perfil de diagnóstico local. A integração desse perfil e as provas funcional e diferencial de sensores continuam em andamento. [Evidências](evidencias/030-binder-system-server.tsv)

A prova local preserva o binário hospedeiro e a projeção conferida em `target/differential/aet-030-sensor-upstream`. O script `validate-window-manager-frontier.py` usa o mesmo driver de diagnóstico indicado por `AETHER_INPUT_DRIVER` e exige cada ponto observado até a falha do WindowManager.

O diagnóstico seguinte registrou o construtor e o finalizador originais de `SurfaceComposerClient::Transaction` sobre a `libgui` já admitida. O WindowManager avançou até criar o `Choreographer`. A thread `android.anim` solicitou `VSYNC_SOURCE_SURFACE_FLINGER`, que o receptor de desconexão do display privado recusa. A thread `android.display` chegou de forma independente ao JNI `HardwareRenderer.nSetRtAnimationsEnabled`. A `libhwui` da referência contém o método e exporta o registrador geral de gráficos usado pelo AndroidRuntime. [Registro original do HWUI](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/libs/hwui/apex/jni_runtime.cpp) · [Evidências](evidencias/030-binder-system-server.tsv)

A prova que chama o registrador original encontrou uma dependência anterior, `AHardwareBuffer_fromHardwareBuffer`, que o HWUI obtém em tempo de execução de `libandroid.so`. A imagem do Android de referência exporta a função e depende de `libandroid_runtime.so`. O perfil atual conserva os ensaios e os insumos conferidos para resolver esse elo antes de admitir o registrador completo. [Código AOSP do elo JNI](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/native/android/hardware_buffer_jni.cpp) · [Evidências](evidencias/030-binder-system-server.tsv)

### Divergência conhecida do R8

Com o fechamento dos header jars já compilado no `out/`, o R8 r1 foi reexecutado fora do build duas vezes. O controle reproduziu dex, `unused.txt` e mapping byte a byte nos três módulos. No contexto de bibliotecas upstream, `service-adservices` saiu idêntico. Em `service-permission` e `service-sdksandbox`, mudam apenas dois pontos:
- os 24 métodos de nome de transação nos 8 `Stub` que as javalibs Google também mantêm;
- 10 chamadas `List/Set.equals` em 3 métodos.

Nenhuma classe, campo ou outra referência muda. Uma contagem anterior registrou 9 chamadas. A contagem por `dexdump` das duas variantes corrige o número para 10. [Comparação](../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server)

O mantenedor manteve o produto, os APKs e os três APEX já compilados, sem nova compilação no Colab. A divergência fica aceita sob condição de preservar os contratos funcionais e de segurança, e a equivalência binária integral desses dois módulos não é declarada. [ADR 026](../docs/decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server)

A prova diferencial `--r8-divergence` carrega as duas variantes no mesmo processo, sobre o `framework.jar` da referência. Ela cobre:
- o despacho por `transact` e `execTransactInternal` nos 8 `Stub`;
- os nomes de trace e de estatística;
- o tag AIDL;
- `equals` nas três classes alteradas e nas duas formas de chamada.

O Android de referência executou a prova e gravou o oráculo de 483 linhas `r8:` (`9932505d…`). No Aether, o harness reproduziu a mesma transcrição byte a byte, e o caso é equivalente. Os três resumos foram emitidos nos dois ambientes, e todas as linhas passaram nas verificações internas:
- O despacho coincidiu entre as variantes, com `SecurityException` para token errado e `false` para código desconhecido.
- Os nomes diferiram só pela regra do fonte, como `IAndroidFuture::#1::server` contra `::complete::server`.
- O tag AIDL ficou desligado.
- `equals` coincidiu em todas as implementações. As coleções com contagem registraram o mesmo número de chamadas.

A primeira tentativa no Android não rodou, porque o disco do Mac tinha menos de 4 GiB livres para o AVD. Com autorização, foram removidos `target/debug` e `target/differential/aet-029`. A projeção SELinux das provas do Service Manager pode ser refeita por `tests/differential/capture-binder-selinux.sh`. Os nomes emitidos com o tag AIDL ativo ficam fora do caso. [Caso](../tests/differential/README.md#variantes-r8-do-system-server) · [Evidências](evidencias/030-binder-system-server.tsv)

Depois da aprovação do ADR 026, os insumos removidos com `target/differential/aet-029` foram refeitos pelos scripts documentados:
- os quatro checkouts AOSP, nos commits fixados;
- os cinco ELF de Binder, idênticos aos digests de `worker.rs`;
- a extração do Service Manager, com os hashes do script;
- a projeção SELinux, as políticas e a projeção de propriedades, capturadas no AVD conferido.

O avaliador de política, o Service Manager com política e o Looper, os domínios compartilhados, a consulta entre workers, a transferência entre três workers, o RPC e o socket Unix passaram. Com o dex `bfc41261…`, os dez modos anteriores do Framework Probe passaram no Android e no Aether com as linhas esperadas. A toolchain Java dos dex do framework ficou fixada no JDK 25. [Evidências](evidencias/030-binder-system-server.tsv)
