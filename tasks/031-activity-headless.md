# AET-031 — Conferir o ciclo de vida da Activity sem janela

[Lote integrado do M05](evidencias/030-lote.md) · Sete eventos sem HOME e encerramento supervisionado.

**Estado** — Concluída.

**Dependências** — [AET-030](030-inicializacao-sessao.md).

Os critérios do APK foram observados. A validação integrada com a AET-030 passou. [Sessão protegida](evidencias/030-sessao-protegida.md) · [20 ciclos sem HOME](evidencias/130-lab/README.md#comparação-final-sem-home) · [Instalação e abertura pela CLI](evidencias/030-cli.md)

## Entrega

Provar lançamento e callbacks da Activity antes da integração gráfica.

Na thread principal, o SystemServer hospedado iniciou o usuário 0 e concluiu a fase 1000. A [prova de inicialização](../docs/engineering/primeira-activity.md) já demonstra os [sete eventos no macOS](#sete-eventos-no-macos) e a correspondência com o AVD. A prova no macOS depende da [sessão da AET-030](030-inicializacao-sessao.md#reconciliação-do-usuário-e-permissões-padrão). O [caminho da primeira Activity](../docs/engineering/primeira-activity.md) separa esses resultados.

## Critérios de conclusão

- [x] Comparar callbacks relevantes e retorno da fixture com o Android de referência.
- [x] Registrar divergências de framework, recursos ou serviços e identificar sua origem.
- [x] Usar o APK e os eventos da AET-027 para comparar contexto, recursos, entrega de Intent, callbacks, finish e encerramento. A prova headless deve exercitar os contratos de sessão e registrar a resposta das dependências visuais e de serviço requeridas pelo framework. [Host Native First](../docs/compatibility/host-native-first.md)

Subcritérios de comparação

- [x] Registrar o oráculo do mesmo APK na referência, incluindo recurso, Intent e callbacks até destruição com `finishing=true`. [AET-027](027-fixture-activity.md)
- [x] Identificar no bootstrap a ausência de Activity Manager e registrar a divergência anterior ao primeiro callback. [Entrada do ActivityThread](#entrada-do-activitythread-e-descoberta-de-serviço)
- [x] Observar attach, bind, Application, Context, entrega do Intent, callbacks, finish e destruição pelo framework no Aether e comparar com a referência.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

<details>
<summary>Histórico técnico e evidências anteriores à rota pública</summary>

[Sessão protegida](evidencias/030-sessao-protegida.md) · Critérios próprios verificados. O mesmo APK passou na série de dez aberturas com revogação. A fixture Direct Boot recebeu apenas DE e o controle bloqueado manteve o Probe indisponível. Fechamento integrado depende da AET-030.

[Reabertura direta](evidencias/130-lab/README.md#comparação-final-sem-home) · Vinte ciclos com sete eventos, ACK passivo, ON_COMPLETE e retirada supervisionada após o registro JNI de SyncFence. Ainda falta a rota pública e repetir a instalação integrada.

**[Abertura direta](evidencias/130-lab/README.md#perfil-direto)** · Sete callbacks no perfil sem HOME com UID 10009 e validação de componente após desbloqueio. A sessão 8080c8cc foi reprovada mesmo com os sete eventos. Repetir instalação e validar a rota pública.

**[Segundo ciclo da AET-130](evidencias/130-lab/README.md)** · Seis processos do APK entregaram os sete eventos. O cliente de reabertura dispensou FrameworkProbe e services.jar. Repetir a instalação hospedada. A sessão 232bd020 reprovou no armazenamento e impede o fechamento conjunto.



**[Campanha hospedada de 15 dez.](evidencias/119-ab.md)** O Probe produziu os sete eventos com supervisão em 8/10 controles originais e 9/10 janelas mínimas. Manter as quatro falhas da série e os controles bloqueados. A sessão global ainda falha.

- [x] [Identidade por ambiente no M05](../docs/research/identidade-ambiente.md) · Manter a mesma assinatura e os sete eventos. Comparar consulta normal de componente e execução efetiva. Exigir negativa antes de CE para o Probe e positiva separada de Direct Boot em fixture própria.

## Consolidação de serviços antes do M06

Em d19fcd5d e 82b86c3a o supervisor saiu com zero nas duas HOME com janela. Os [sete eventos](evidencias/130-window/activity-events.txt) coincidiram com as duas referências Android. A [comparação sem saída de áudio](130-consolidacao-qgk.md#diferencial-sem-saída-de-áudio) agora exige as 47 negativas válidas. A [série](evidencias/130-audio.tsv) preserva os erros anteriores. O timeout do WMS, o escopo do display, a identidade, a custódia e a independência da HOME continuam abertos.

## Controle orientado ao APK em 15 dez.

O [diferencial do pedido](evidencias/030-qgk.md) preservou os [sete eventos reais](evidencias/031-2ca288d7.log). O controle [sem HOME](evidencias/030-services-8e3d2174.log) permaneceu bloqueado na fase 600. A [espera de boot](evidencias/030-services-2ca288d7.log) persiste com três consultas de desbloqueio. Conferimos a supervisão [normal](evidencias/030-activation-2ca288d7.jsonl), [interrompida](evidencias/030-activation-3f34423f.jsonl), [expirada](evidencias/030-activation-767017ee.jsonl) e [sem abertura](evidencias/030-activation-8e3d2174.jsonl). Manter em andamento pelas lacunas de serviço e display. O M05 exige corrigir ou delimitar essas divergências com diferencial. A reorganização estrutural fica na AET-125.

A [investigação da AET-119](evidencias/119-home.md) repetiu os [sete eventos](evidencias/031-badfa1ae.log) com a HOME original e preservou uma falha de foco e attach. A variante NoDisplay só foi exercitada na referência já desbloqueada. O [ADR 066](../docs/decisions/decisoes.md#adr-066--home-e-autoridade-de-janelas) mantém a composição hospedada.

## Preparação do bootstrap do framework

O APK original da AET-027 foi inspecionado com o SHA-256 da fixture e manteve `dev.aether.activityprobe.ProbeActivity` como componente explícito. A referência de 16 KiB forneceu o `app_process64`, a configuração do linker e os primeiros artefatos do framework, com hashes conferidos na origem e no host.

O worker recebeu o `app_process64` original, com W^X verificado, e solicitou `android.app.ActivityThread` em modo interpretado. A configuração de namespaces do Android depende da existência do diretório convidado `/system/bin`. Com a projeção desse diretório e o arquivo original do linker, o carregamento avançou além de `libnativeloader.so` e parou ao buscar `libharfbuzz_ng.so`, requerida por `libandroid_runtime.so`. Depois de publicar o HarfBuzz original, o linker chegou a `libminikin.so`, outra dependência de `libandroid_runtime.so`. Com Minikin, AndroidFW e JPEG originais, a próxima dependência reportada foi `android.database.sqlite-aconfig-cc.so`. Esses erros precedem a entrada em Java e qualquer callback da Activity. [Reprodução](../tests/differential/README.md#bootstrap-do-framework-android) · [Manifesto de evidências](evidencias/028-029-framework.tsv)

### Alcance do bootstrap original

O `linker64 --list /system/bin/app_process64` do Android fixado resolveu 229 caminhos distintos, excluindo o VDSO. A baseline hospedada já cobre 33 desses caminhos. O snapshot diagnóstico acrescentou 68, todos presentes na lista da referência. O teste ainda encontrou 129 arquivos fora da projeção local. Com as dependências diretas, o linker no Aether avançou até `framework-permission-aidl-cpp.so`, requerida por `libwilhelm.so`.

O bootstrap original registra, antes da classe Java de entrada, um conjunto comum de JNI que inclui superfícies, câmera, mídia e áudio. A variante upstream para host implementa seleção de registros para Layoutlib e vincula seu ambiente de teste à ponte do Layoutlib. A disponibilidade dessa variante não demonstra o ciclo de vida de uma Activity em ART. A proposta para M05 é manter os componentes Java, ART e Binder upstream e avaliar uma adaptação localizada de bootstrap e de registros JNI. A prova deve mapear os métodos exigidos pelo APK, manter os oráculos e retornar erros explícitos para capacidades fora do recorte. O recorte localizado foi aprovado para o M05. O bootstrap original continua como comparação. [Bootstrap Android](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/AndroidRuntime.cpp) · [Variante host](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/platform/host/HostRuntime.cpp) · [Manifesto de evidências](evidencias/028-029-framework.tsv)

### Recorte upstream de JNI

O primeiro recorte executa o ART interpretado da APEX 0004 com o `framework.jar` original no boot classpath. O probe resolveu `ActivityThread`, `Activity`, `Application`, `Context`, `Intent`, `AssetManager`, `Resources`, `Looper` e `MessageQueue`. Também conferiu a hierarquia de `Context`. A resolução de classes é um controle separado do registro de métodos nativos.

O módulo JNI registra o `MessageQueue` da tag `android-15.0.0_r1` usando as verificações originais de classe, campo, método e registro. O ponto de entrada `JNI_OnLoad` exige uma `JNIEnv` válida e propaga falhas. A adaptação troca dois includes abrangentes por wrappers upstream usados pelo arquivo. A biblioteca liga `libutils`, `libnativehelper`, `liblog` e `libc++` da referência. A sincronização e sinalização percorrem o Looper de `libutils` e os descritores mediados existentes. O ELF foi auditado antes de admitir sua janela RX e seu RELRO.

O mesmo DEX, JAR e ELF passaram no Android de 16 KiB e no Aether. Ambos criaram uma fila pertencente à thread do Looper e chamaram o wake ao encerrar. Câmera, áudio e Vulkan ficam fora desse registro. A criação da Activity, os recursos compilados do APK e a entrega de callbacks continuam como critérios da tarefa. O ART hospedado emitiu avisos de classificação de localização do framework no boot classpath. A prova preservou as verificações do runtime. [Reprodução](../tests/differential/README.md#registro-seletivo-do-framework) · [MessageQueue upstream](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_os_MessageQueue.cpp)

### Recursos compilados do Activity Probe

O recorte de recursos executa o JNI upstream de `ApkAssets` e `StringBlock`. Os registros e as verificações de classe, campo, método, descriptor e estrutura de recursos foram mantidos. O adaptador do bootstrap obtém a JNI da thread a partir do `JavaVM` real. No caso positivo, o `libandroidfw` upstream abriu o APK original e leu do pool os valores `Aether Activity Probe` e `activity-probe-v1`. O controle de caminho ausente retornou `IOException`. Android 15 de 16 KiB e Aether usaram o mesmo APK, DEX, JAR e módulo JNI.

No controle com `libincfs` original, seu vínculo com a BoringSSL atingiu o teste de integridade FIPS e a execução foi interrompida. O recorte de arquivos comuns mantém esse resultado no caminho original. Para o APK admitido, o adaptador de dois símbolos usa `fstatfs` para detectar IncFS e retorna um erro explícito para a consulta de carregamento incremental. A área de mapeamento só recebe o arquivo regular completo, com SHA-256 fixado e visão somente leitura. A função de verificação do Android continua habilitada para arquivos identificados como IncFS.

As dependências obrigatórias do JNI de recursos incluem `libandroidfw`, `libnativehelper`, `libbase`, `libutils`, `libcutils`, `liblog` e `libc++`. O contrato de arquivos comuns usa o backend sob admissão da sessão. A cadeia transitiva original de IncFS fica no controle diferencial. A leitura de strings prova uma parte do contrato de recursos. O M05 ainda precisa expor os recursos por `Resources` no contexto real da Activity e comparar os callbacks. [Reprodução](../tests/differential/README.md#registro-seletivo-do-framework) · [ApkAssets upstream](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/android_content_res_ApkAssets.cpp)

### Binder Java e despacho pelo Looper

O JNI upstream de `Binder` inicializa `StrictMode` ao resolver seu callback de política. O primeiro teste parou em `Log.isLoggable`, que ainda não tinha registro. O recorte agora registra `SystemClock`, `Log`, `SystemProperties`, `Binder` e `Parcel` na ordem de `AndroidRuntime`. A adaptação mantém as verificações JNI e a ABI Android dos métodos críticos de propriedades. O módulo usa `libbinder` e seus serviços de suporte da referência. A dependência de `libhidlbase` mantém a verificação upstream de contexto de chamada. A prova admite apenas o dispositivo Binder da fixture.

O mesmo DEX e os mesmos módulos ELF conservaram os dados e a identidade de um objeto Binder em um `Parcel` e executaram `clearCallingIdentity` e `restoreCallingIdentity` nos dois ambientes. Com `MessageQueue`, o Looper despachou um callback imediato e outro agendado na thread que possui a fila. O segundo callback encerrou o Looper e a fila recusou novos envios. O recorte ainda precisa acoplar esse despacho à entrada e ao transporte reais da Activity. Câmera, áudio e Vulkan continuam reservados à integração por capacidade. [Reprodução](../tests/differential/README.md#registro-seletivo-do-framework)

### Contrato de leitura antecipada para recursos

O carregamento de `framework-res.apk` pelo AndroidFW chamou `madvise(MADV_WILLNEED)`. A mediação Linux delega o conselho ao Darwin depois de validar alinhamento, extensão e posse integral do intervalo convidado. A operação mantém a proteção e o conteúdo do mapeamento. O diferencial em arquivo somente leitura também comparou os erros para endereço desalinhado e página já liberada. A execução do AndroidFW motivou a implementação de compatibilidade. [Caso diferencial](../tests/fixtures/linux-memory/file_advice.txt)

### Manifesto compilado e recursos de sistema

O JNI upstream de `XmlBlock` leu o manifesto binário do APK no Aether e no Android de 16 KiB. A prova verificou pacote, classe da Application, classe da Activity e sinalizador `exported`. O caso usa o APK fixado da AET-027 e mantém os controles anteriores de recursos e classloaders.

O caso diagnóstico de `Resources` usa esse JNI, `AssetManager`, `Trace` e o APK original de recursos de sistema. O vínculo com Binder preserva a criação upstream de `ParcelFileDescriptor`. Perfetto e as bibliotecas de configuração são dependências transitivas do Trace de referência. Na inicialização real, `OverlayConfig` lê o fingerprint das partições por meio de `SystemProperties.digestOf`, que inicializa os provedores JCA.

No Aether, o namespace original da APEX carregou o Conscrypt e a BoringSSL da referência. O autoteste de integridade interrompeu o processo. O ELF da APEX tem 165 instruções de leitura de `TPIDR_EL0` entre `BORINGSSL_bcm_text_start` e `BORINGSSL_bcm_text_end`. A publicação RX do Aether adapta essas instruções ao TLS convidado antes de selar a imagem, alterando os bytes que o autoteste compara. O log também registra a recusa de `mprotect` sobre o segmento executável. O autoteste calcula o hash mesmo após essa recusa. As proteções de memória e a verificação de integridade continuam em vigor.

O mesmo bootstrap seletivo no Android passou dessa inicialização e chegou a `OverlayConfig.createIdmap`, cujo JNI ainda falta naquele recorte de diagnóstico. A prova de lifecycle da AET-027 mantém o bootstrap Android original e seu oráculo de sete eventos. Uma variante criptográfica construída para a ABI hospedada exige decisão explícita sobre a fronteira de confiança e validação própria antes de entrar na sessão. [Implementação do autoteste](https://android.googlesource.com/platform/external/boringssl/+/android-15.0.0_r1/src/crypto/fipsmodule/bcm.c) · [Reprodução](../tests/differential/README.md#registro-seletivo-do-framework)

### Build upstream com verificação de integridade

A investigação aprovada testou a alternativa de conservar as instruções originais. O XNU usa `TPIDR_EL0` para CPU e cluster. O controle nativo confirmou os valores desse layout em 100 leituras na thread principal e 100 em uma `pthread`. Reusar esse registrador como ponteiro Bionic para o ELF original excederia o contrato da ABI Darwin. A rota validada manteve o mediador e a célula TLS da sessão. [Layout XNU](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/arm64/machine_machdep.h)

O BoringSSL foi construído a partir da revisão que o AOSP associa a Android 15 r1. O NDK r28c manteve `-fstack-protector-strong`, usando a guarda global exportada pelo Bionic. O próprio build upstream gerou o hash de integridade do artefato ligado. A remoção posterior de símbolos de depuração preservou byte a byte `.text` e `.rodata`. Duas cópias limpas em diretórios diferentes produziram o mesmo SHA-256. A região protegida do artefato admitido ficou sem instruções de TLS que o loader precisasse reescrever. O ELF original da APEX mantém seu próprio recorte diagnóstico.

Na referência Android, o módulo original e o reconstruído passaram em `FIPS_mode`, na checagem explícita de integridade e no vetor SHA-256. O controle oficial `break-hash.go` alterou um byte da região protegida em uma cópia descartável, preservou o hash esperado e recebeu `SIGABRT` no autoteste. A prova mede o autoteste do binário e o vetor do digest. O Aether e o Android também produziram o mesmo SHA-256 em Java pelo provedor `AndroidOpenSSL`. O JAR, `libjavacrypto` e `libssl` continuam upstream.

O recorte hospedado projeta os metadados do mount da APEX do ART já capturados pela referência. A sondagem de `MADV_WIPEONFORK` recebe a indicação de indisponibilidade e o BoringSSL executa o caminho upstream que obtém entropia do kernel. O namespace privado pode reservar um descritor Unix e só conecta endpoints concedidos. A ausência do seeder do Android aciona a obtenção real de 496 bytes de entropia, atendida por chamadas Darwin de até 256 bytes. O primeiro recorte de `Resources` com a variante recompilada avançou até `Build`. [Reprodução](../tests/differential/README.md#conscrypt-e-integridade-do-boringssl)

### Recursos e propriedades do perfil

O Bionic recusava `property_info` porque a projeção apresentava o UID e o GID dos arquivos do Mac. O perfil da prova agora projeta a posse Android somente para `property_info`, `properties_serial` e `build_prop`, com conteúdo fixado pelo SHA-256 e visão somente leitura. No Android de referência, as propriedades de ABI e SDK examinadas pertencem a `build_prop`. As duas execuções relataram ABI principal `arm64-v8a` e SDK 35 para a fixture. Esse valor identifica o perfil da prova. A matriz continua declarando compatibilidade por contrato.

O JNI upstream de `OverlayConfig` permitiu executar o mesmo probe no Android, onde o processo shell recebeu `EACCES` de `idmap2` e aplicou o fallback original. Entre os caminhos admitidos pelo Aether, a varredura não encontrou overlays de sistema para mapear. O framework original conseguiu resolver, nos dois ambientes, o recurso de aplicação `string/oracle`, a ausência de um recurso inválido e a origem Android de um recurso do sistema. A prova usa o mesmo APK e preserva os testes anteriores. O acesso por `Context` da Activity e a entrega dos callbacks ainda precisam da sessão completa. [Reprodução](../tests/differential/README.md#registro-seletivo-do-framework)

### Entrada do ActivityThread e descoberta de serviço

O launcher seletivo reaproveita o `dalvikvm` fixado da APEX 0004. A adaptação captura e verifica o intervalo contíguo dos argumentos de entrada e registra o JNI de `Process.setArgV0` antes do Java. A conversão usa as rotinas Unicode upstream. A atribuição do nome mantém o sufixo de 15 bytes do nome da tarefa Linux e atualiza o bloco de argumentos e o nome de programa do Bionic. O mesmo launcher, DEX e JNI confirmaram o nome da tarefa em `/proc/self/stat` no Aether e no Android. A guarda da arena ART continua ativa.

O controle da entrada original de `ActivityThread` resolveu as classes Mainline chamadas por `initializeMainlineModules` com cinco JARs da referência em um perfil diagnóstico. O framework chegou a `ActivityThread.attach` depois de inicializar o Looper. A consulta AIDL ao Service Manager original usou a flag Java `FLAG_COLLECT_NOTED_APP_OPS`, encaminhada ao receptor sem alterar as verificações de autorização. O JNI upstream de `EventLog` executou o caminho de diagnóstico de transação lenta. O controle sem Activity Manager recebeu ausência e parou em `IActivityManager.attachApplication`. A inicialização de um serviço de lifecycle, a identidade própria do aplicativo e os callbacks permanecem pendentes. [Reprodução](../tests/differential/README.md#entrada-do-activitythread)

## Dependência gráfica no contexto headless

O SystemServer original chegou a `createSystemContext`. `ActivityThread.systemMain` chama `ThreadedRenderer.initForSystemProcess`, que aplica a política de memória do HWUI por processo antes de criar a ActivityThread. O setter upstream altera o estado usado pelo CacheManager. O recorte HWUI reutilizou a política de memória upstream e permitiu criar o contexto do sistema. O SystemServer entrou no bootstrap de serviços críticos. A aplicação do perfil de escalonamento da thread de UI e o lifecycle do APK ainda dependem de prova. [Prova e limites](030-inicializacao-sessao.md#jni-nativo-do-systemserver-e-entrada-do-contexto-do-sistema)

## Inicialização dos gerenciadores de Activity

O SystemServer registrou `activity_task`, recuperou o objeto local de PlatformCompat e passou por ProcessStatsService e chegou a FileObserver dentro de IntentFirewall. Na imagem Android de referência, o mesmo APK confirmou pacote, recurso, Intent, Context e a ordem de criação a destruição com `finishing=true`. A sessão do Aether ainda precisa publicar o Activity Manager e entregar os callbacks à aplicação sob sua identidade. [Evidência comparada](030-inicializacao-sessao.md#transações-concorrentes-e-retorno-ao-exportador)

A composição que precede o attach concluiu WaitForDisplay e entrou no construtor do UserManager a partir do PackageManager. A prova ainda requer a publicação de `package` e `activity` e o lançamento do APK pelo framework. [Execução do SystemServer](030-inicializacao-sessao.md#fase-100-e-inicialização-do-packagemanager)

A composição de pacotes da AET-030 já reproduz no Mac o APK de recursos da plataforma, ExtShared e o instalador upstream. Os dois papéis do instalador foram exercitados pelo parser da referência. Naquela etapa faltava exercitar o vínculo com o processo do aplicativo. [Prova e dependências](030-inicializacao-sessao.md#perfil-experimental-de-pacotes-aosp)

## Lançamento explícito pelo Binder

O [cliente shell](../tests/fixtures/framework-probe/InstallActivityProbe.java) conferiu assinatura e ActivityInfo no Android 15, recusou um certificado incorreto e executou o mesmo Intent de am start. Os dois caminhos produziram todos os eventos da AET-027 em `run-20261214-035230.CvSha5pW`. No Mac, o retorno de instalação chegou na sessão c661f4b3. A reabertura reconheceu o certificado e o UID 10009. O usuário ainda estava bloqueado e o componente não declara directBootAware. Nenhum callback da Activity no Mac foi contabilizado. [Diagnóstico e reprodução](../docs/engineering/primeira-activity.md).

### Processo da plataforma antes do desbloqueio

O PID 64881 da sessão 7b39ad75 recebeu a chamada unidirecional de bindApplication. O processo era android:ui, UID 1000, e falhou ao reconstruir SharedMemory. O UID 10009 pertence à instalação persistida da Activity Probe e não participou desse attach. O [relato por sessão](../docs/engineering/primeira-activity.md) mantém separados o processo da plataforma e o aplicativo.

Em 20afdba0 a HOME da plataforma entrou em onCreate e falhou dentro de setContentView. O processo do sistema (PID 23018, UID 1000) é distinto do processo exigido aqui. A prova continua aberta para o UID 10009. O [relatório](../docs/engineering/primeira-activity.md) distingue os dois.

A HOME chegou a handleResumeActivity em 8f14ae68. Em 1df275a8, com a conexão da SurfaceSession restrita ao PID, houve timeout e falha de nativeSetInputWindowInfo no servidor. A M00 passou. A execução do aplicativo de UID 10009 continua pendente.

Na execução 15f031f1 o usuário 0 permaneceu bloqueado. A Activity declarada exige desbloqueio. A morte da HOME produziu timeout=false e totalTime=-1. Nenhum callback da Activity Probe foi demonstrado no Mac.

### Separação da HOME e do processo do APK

Em `cb8aab95` e `c97bad95` o Android indicou Displayed da HOME em 2.693 e 2.596 ms. O cliente não resolveu a Activity do pacote na consulta comum. A identidade de android:ui é do sistema. Esses tempos ficam fora da medição da primeira execução do APK. O cliente de shell passou a exigir duração válida para a HOME e a observar FLAG_AND_UNLOCKED antes de refazer a consulta sem flags. A espera de diagnóstico fica dentro do prazo original do supervisor. O APK e os [sete eventos exigidos](../tests/fixtures/activity-probe/events.expected) permanecem intactos. [Sessão](030-inicializacao-sessao.md#da-janela-da-home-ao-fim-do-boot)

### Repetição da referência em 15 dez.

Com a imagem Android 15 ARM64 de 16 KiB conferida e o novo cliente de shell `19ad6df7`, a execução `run-20261215-001202.Vj9HjAda` verificou o APK `6b9df64c` por am e Binder. Nos dois caminhos o arquivo de eventos coincidiu com o oráculo, de Application e recurso até destroy com finishing=true. A assinatura incorreta foi recusada. [Execuções](evidencias/030-binder-system-server.tsv)

### Pedido aceito com falha de criação

Em `02e755e8` e `dccd5d9d`, o cliente comum confirmou usuário 0 desbloqueado, resolveu ProbeActivity com UID 10009 e recebeu START 0. A criação pelo Zygote falhou. Em `dccd5d9d` a prova identificou start failure mesmo com saída 0 do cliente. O oráculo exige o PID do processo supervisionado e a sequência integral da referência. [Sessão](030-inicializacao-sessao.md#fase-1000-e-usuário-0)

### Processo dedicado

Em e1e8bfa7, ActivityManager iniciou o PID 56278 para a Activity com UID 10009. O processo entrou em ActivityThread.main e chegou a attachApplication pelo Binder. A transferência somente para leitura do mapa de fontes ainda exigia android:ui. O bindApplication recebeu -13 e o tratamento de falha chegou ao JNI ausente de Process.getRss. [ADR 057](../docs/decisions/decisoes.md#adr-057--processo-próprio-do-activity-probe) · [Coleta](evidencias/030-activation-e1e8bfa7.jsonl)

Na sessão `8c95c805`, o envio de fontMap conferiu destinatário e nome no IApplicationThread. A pilha do processo chegou a ActivityThread.handleBindApplication, LoadedApk.getResources e ClassLoaderFactory.createClassLoader. O JNI do namespace estava ausente e o notifyDexLoad do PackageManager exigiu libartservice. A composição passou a reutilizar o registro de ClassLoaderFactory da fixture e os dois ELFs já verificados pelo artd, com RELRO. O teste local de leitura dos eventos só verifica o parser.

### Primeira execução do código do APK no Mac

Em [cdf78f74](evidencias/031-cdf78f74.log), o Android registrou a criação do PID 59409 com UID 10009. O primeiro evento de ProbeApplication.onCreate coincide com o oráculo, inclusive nome do pacote, recurso e SDK. ActivityThread.handleLaunchActivity chama HardwareRenderer.preload antes de criar a Activity quando a aceleração está habilitada. A recusa de IDisplayEventConnection impediu a inicialização do Choreographer. A sessão reprovou após 1 de 7 eventos. [Tempo observado](evidencias/030-activation-cdf78f74.jsonl)

Em 058058f9 o compositor abriu uma conexão de eventos exclusiva do PID do aplicativo. O RenderThread recebeu o canal e a libEGL abortou na procura de provedor. Em 8be7c009, com a composição experimental do [ADR 058](../docs/decisions/decisoes.md#adr-058--consulta-do-display-egl-pelo-pré-carregamento-da-activity), o processo alcançou PhoneWindow em Activity.attach. Uma resposta Binder do servidor com descritor foi recusada durante consultas concorrentes. A projeção anterior só previa o consumidor dos contadores de geração de Settings da HOME. A condição de leitura permanece limitada ao provedor, método, sentido, descritor somente para leitura e permissão de uso pelo destinatário.

### Entrega do Intent no macOS

O [PID 63042](evidencias/031-984059d1.log) registrou quatro eventos consecutivos do oráculo. A Activity recebeu a ação RUN, a URI e o valor first com contexto válido. O método onResume enfileirou finish no Looper principal. A exceção de OverlayProperties ocorreu durante a adição da janela. Em ef56436d a consulta passou e a entrega da memória de estatísticas foi recusada. Em 5a67d4fd a camada 54 do aplicativo foi criada e o HWUI abortou ao consultar o display. [Contratos](../docs/decisions/decisoes.md#adr-059--capacidades-de-display-e-memória-da-primeira-activity)

### Sete eventos no macOS

A [execução 4dce97d4](evidencias/031-4dce97d4.log) produziu no UID 10009 os sete eventos do APK assinado com SHA-256 `6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826`. O Android iniciou o PID 68281, criou a Application, leu o recurso do pacote e entregou a ação, a URI e o extra. A Activity verificou o contexto e enfileirou finish no Looper. Da primeira mensagem a destroy com finishing=true transcorreram 273 ms no log do processo.

O [arquivo normalizado](evidencias/031-4dce97d4.txt) contém apenas as mensagens da tag do APK e do PID supervisionado. Três comparações com cmp passaram contra [events.expected](../tests/fixtures/activity-probe/events.expected), events.txt de am e binder-events.txt do Android 15 ARM64 de 16 KiB. As quatro sequências têm SHA-256 `1d1dc471e0e0ed7b60ad8bccbb53ee502060b4f789ef67fcea07b411f8d6a355`. [Execução e comparação](evidencias/030-binder-system-server.tsv) · [Ambiente e medidas](evidencias/030-primeiro-processo.md)

O processo usou a API headless do Android, o contexto ES 2 no Metal e a consulta de display do [ADR 060](../docs/decisions/decisoes.md#adr-060--consultas-de-adisplay-no-processo-do-apk). A janela Android foi recusada pelo provedor fora da tela. O Android registrou falhas na thread de animação e no escalonamento da RenderThread. O teste da sessão terminou com código 1 na validação de áudio. A destruição da Activity não demonstra saída espontânea do processo, apresentação gráfica ou encerramento da sessão.

A repetição 2b3837f3 no PID 68763 também passou nas três comparações. O supervisor pediu a parada da sessão depois de destroy, verificou o término dos processos da interface e observou a saída 0 do provedor Metal. A validação do StorageManagerService reprovou na tentativa de carregar libmedia_jni.

Em [a5bf9a3d](evidencias/031-a5bf9a3d.log) e [54775d19](evidencias/031-54775d19.log) os PIDs 69220 e 71006 repetiram os sete eventos. Nas quatro execuções, o resultado observável de finish foi destroy com finishing=true. A shell recebeu a aceitação do componente. O [encerramento supervisionado](030-inicializacao-sessao.md#encerramento-supervisionado-do-apk) passou na quarta execução. As falhas de áudio, de StorageManagerService e da thread de animação continuam no diagnóstico da sessão. A comparação do APK não encerra a dependência da AET-030.

As quatro execuções com o JNI original de mídia também alcançaram destroy. Em [f9074f4b](evidencias/031-f9074f4b.log), [af9129ad](evidencias/031-af9129ad.log), [bb0dbb9e](evidencias/031-bb0dbb9e.log) e [efe5940a](evidencias/031-efe5940a.log) o APK coincidiu com os três oráculos e o supervisor recolheu os 49 processos sem SIGKILL. A evolução das [dependências da sessão](030-inicializacao-sessao.md#dependências-após-a-destruição-da-activity) mantém os erros de serviço separados dos callbacks do APK.

As execuções [4f524f48](evidencias/031-4f524f48.log) e [54c71b8c](evidencias/031-54c71b8c.log) completaram dez ciclos comparados da mesma instalação em processos distintos. As 30 comparações byte a byte passaram. Na última, a shell saiu 0 e o PID 76762 registrou 287 ms de Application até destroy. O [supervisor](evidencias/030-activation-54c71b8c.jsonl) recolheu o processo em cache na parada. A sessão saiu 1 por [34 recusas de áudio](evidencias/030-services-54c71b8c.log). A janela gráfica, a correção da thread de animação e a liberação automática do último consumidor não foram demonstradas.

Os [controles de sessão](evidencias/130-controls.tsv) incluem interrupção parcial, prazo e duas negativas por bloqueio. Uma tentativa de prazo falhou antes do ponto de injeção e a repetição passou. [Análise](130-consolidacao-qgk.md#controles-após-o-diferencial-de-áudio).

[Produto sem papel de parede](evidencias/130-wallpaper.md) · A declaração do serviço sem provedor mantinha o WMS à espera de desenho. Remover essa dependência no produto headless preservou os sete eventos nas aberturas observadas. A elegibilidade do APK ainda depende da transição legítima do usuário. Nenhuma inferência de acesso CE a partir do display.

## Ciclo e falhas de sessão na AET-130

As [quatro execuções após a mudança do classpath](evidencias/130-policy-classpath.tsv) entregaram sete eventos. A tentativa b573a2f1 falhou ao restaurar o usuário no IVold e continua fora das aprovações. AET-031 depende da saída de AET-030 e do controle sem HOME. [Intervalos até Application](130-consolidacao-qgk.md#do-processo-a-application).

</details>
