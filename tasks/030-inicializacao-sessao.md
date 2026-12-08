# AET-030 — Compor uma sessão Android mínima

**Estado** — Em andamento.
**Dependências** — [AET-028](028-inventario-framework.md), [AET-029](029-binder-transacao.md).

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
- [ ] Publicar o display padrão pelo DisplayManager original, verificar confiança, escopo e recursos pelo WindowManager e concluir WaitForDisplay.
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
