# Fechamento de dependências AOSP do M05 e do M06

[Consolidação posterior](consolidacao-pos-m06.md) · Perfil gráfico aceito → cenários nativos e medição → mapa causal → decomposição e autoridades → integração → validação final. A prévia de um único quadro não fecha M06.

Auditoria feita em 9 dez. 2026, antes de qualquer nova compilação no Colab. O objetivo é saber o que ainda falta para o caminho entre o estado atual da [AET-030](../../tasks/030-inicializacao-sessao.md) e uma Activity Android original com interface gráfica e entrada nativa no macOS. O caminho passa pela [AET-031](../../tasks/031-activity-headless.md) e pelas tarefas do M06 ([032](../../tasks/032-superficie-2d-macos.md), [033](../../tasks/033-entrada-e-foco.md), [069](../../tasks/069-fixture-visual-probe.md) e [039](../../tasks/039-identidade-e-isolamento-ipc.md)). O recorte continua sendo o APK como aplicativo do macOS. A auditoria não propõe portar o userspace Android, não altera verificações de segurança e não compila componentes só por serem AOSP.

Os tipos de afirmação seguem as [orientações do projeto](../../AGENTS.md):
- **Medição** e **Fato** vêm de artefatos lidos ou de ferramentas executadas no Mac.
- **Leitura do fonte** é a leitura do r1, sem execução.
- **Inferência** e **Hipótese** dependem de prova.
- **Decisão pendente** depende do usuário.

Nada aqui é teste diferencial, e nenhum resultado conta como execução no Android.

## Método e reprodução

A [ferramenta da auditoria](../../tests/fixtures/aosp-profile/audit/run.sh) confere os digests de `system.img` e `vendor.img` em [reference.lock](../../tests/differential/reference.lock) e extrai system, vendor e os 34 payloads APEX com o `debugfs` do Homebrew. Depois roda seis análises:

| Análise | O que mede |
| --- | --- |
| [elf_closure.py](../../tests/fixtures/aosp-profile/audit/elf_closure.py) | Fechamento DT_NEEDED de cada binário do caminho sobre system e APEX da referência, cruzado com as 122 imagens já admitidas em [art-images.tsv](../../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv) |
| [system_server.py](../../tests/fixtures/aosp-profile/audit/system_server.py) | Cada seção `traceBegin` do SystemServer r1, com as condições e os `try/catch` que a envolvem |
| [javalib_coherence.py](../../tests/fixtures/aosp-profile/audit/javalib_coherence.py) | Tabelas DEX das javalib Google contra os arquivos de API r1 de cada módulo, por nome e aridade |
| [javalib_descriptors.py](../../tests/fixtures/aosp-profile/audit/javalib_descriptors.py) | A mesma comparação por descritor JVM completo, com tipos de parâmetros e de retorno, e um controle de mutação |
| [aconfig_values.py](../../tests/fixtures/aosp-profile/audit/aconfig_values.py) | `aconfig_flags.pb` dos APEX Google contra os valores da release `ap3a` do r1 |
| [resource_ids.py](../../tests/fixtures/aosp-profile/audit/resource_ids.py) | Constantes `com.android.internal.R` do `framework.jar` Google, estáticas e atribuídas no `<clinit>`, contra as tabelas do `framework-res` AOSP r1 e Google |

O fechamento Soong usa [closure.py](../../tests/fixtures/aosp-profile/colab/closure.py), agora com as propriedades de `apex`, `bootclasspath_fragment`, `systemserverclasspath_fragment` e `apex_key`. Ele inclui também as ferramentas de host que as regras r1 chamam pelo caminho. São as de `apex/builder.go`, `java/hiddenapi_modular.go`, `java/classpath_fragment.go` e `java/platform_compat_config.go`. O caso sintético de [check_recipe.py](../../tests/fixtures/aosp-profile/colab/check_recipe.py) verifica essas arestas.

As duas execuções independentes produziram os mesmos números. A terceira, depois dos complementos pedidos na revisão, acrescentou a comparação por descritor e a contabilidade completa dos IDs; os demais números não mudaram. A saída está em `target/differential/aet-030-closure-audit/`, com `SHA256SUMS`. [Registros](../../tasks/evidencias/030-binder-system-server.tsv)

## Estado de partida

**Fato.** A sessão hospedada roda o SystemServer original da imagem Google com o ART em modo interpretado:
- `services.jar`, `framework.jar` e o boot classpath são os da referência.
- O JNI nativo é uma recompilação seletiva de fontes r1 fixadas, feita no Mac com o NDK ([build-native.sh](../../tests/fixtures/system-server/build-native.sh)). Não é o `libandroid_servers.so` da imagem.
- O processo carrega 122 imagens ELF admitidas, com geometria RX e RELRO fixada.

O boot chegou a:
- DisplayManager na fase 100;
- varredura do pacote da plataforma;
- `getRequiredInstallerLPr` com a lista vazia.

O perfil AOSP experimental da [ADR 025](../decisions/decisoes.md#adr-025--autoridade-experimental-das-fixtures-aosp) tem `framework-res`, ExtShared, PackageInstaller e os quatro pacotes de papel assinados (`16d41c0c…`). Ainda não tem os contêineres APEX.

**Fato.** Hoje a sessão projeta as javalib Google dos módulos Permission e AdServices em `/apex/<módulo>/javalib`, sem o contêiner correspondente. Os digests do lock de classpath coincidem com os payloads Google, por exemplo `framework-adservices.jar` `1ff9ae08…`. O ApexManager informa só o ART como ativo.

## Grafo por capacidade

A tabela resume o grafo transitivo do que falta. A coluna Classe usa as oito classes pedidas, abreviadas na legenda.

**Legenda:**
- **V** já disponível e validada;
- **D** disponível, mas ainda não validada;
- **U** reaproveitável diretamente do upstream;
- **H** atendida por capacidade nativa do macOS;
- **A** necessita adaptação de compatibilidade;
- **C** necessita compilação AOSP;
- **O** opcional ou desnecessária para o escopo;
- **I** indeterminada.

### PackageManager e pacotes de papel

| Dependência | Classe | Base |
| --- | --- | --- |
| Pacote `android` e varredura de `/system/framework` | V | A varredura hospedada concluiu com dois pacotes de sistema |
| ExtShared e `android.ext.shared` | V | Mesma varredura |
| `framework-res` r1 com plataforma local (`1facfaf9…`) | D | IDs e valores coerentes com o `framework.jar` Google, abaixo. A sessão ainda usa o `framework-res` Google `301aa36a…` |
| PackageInstaller r1 assinado | D | Match de intents no AVD. A admissão na sessão está pendente |
| PermissionController e SafetyCenterResources r1 | D | Revisados e assinados, sem contêiner |
| SdkSandbox r1 | D | Idem |
| `framework-permission`, `framework-permission-s` e `service-permission` r1 | C | Fechamento estático sem fornecedor ausente no checkout de 316 projetos |
| Contêiner `com.android.permission` | C, H, A | Payload por ferramentas upstream, assinaturas locais. Projeção pelo provedor APEX da sessão, generalizado |
| Contêiner `com.android.extservices` (`sminus`) | C | Variante do produto r1, aprovada em 9 dez. 2026. Requer 7 projetos novos |
| Contêiner `com.android.adservices`, com AdServicesApk, SdkSandbox, javalib e JNI de TFLite e HPKE | C | Mesmos 7 projetos novos. AdServicesApk é privilegiado e tem certificado próprio (`com.android.adservices.api`), que vira um papel local a mais |
| apexd, montagem loop e dm-verity | H, A | Verificação AVB do payload pelo compositor no Mac e projeção imutável. Hoje é assim com o ART 0004, com digest fixado |
| derive_classpath | A | O lock fixa o BCP. A composição precisa conferir o lock contra os `classpaths/*.pb` do APEX ativo. O binário upstream está no APEX sdkext da referência |
| Armazenamento de flags aconfig (aconfigd) | O | Medição: os 28 flags dos APEX Permission e AdServices são READ_ONLY, compilados no código |
| installd | D, A | Binário da imagem, com 16 das 18 bibliotecas já admitidas. Precisa de capacidades de armazenamento por UID da sessão. Alternativa: IInstalld nativo do Aether. Decisão dependente de prova |
| `ro.control_privapp_permissions` | I | O valor projetado na sessão ainda não foi conferido |

**Leitura do fonte.** O `build/make/target/product/base_system.mk` r1 instala `com.android.extservices`, não `com.android.extservices_tplus`. Esse módulo é a variante com:
- `ExtServices-sminus`;
- a javalib `android.ext.adservices`;
- o JNI `libtflite_support_classifiers_native`.

**Fato.** A referência Google tem exatamente essa composição:
- `GoogleExtServices-sminus.apk`;
- `javalib/android.ext.adservices.jar`;
- `lib64/libtflite_support_classifiers_native.so`.

A seleção anterior de `ExtServices-tplus` diverge do produto r1. `ExtServices-sminus` depende de `AdServices-core`, e por isso o fechamento dessa variante alcança os mesmos sete projetos de AdServices. Ela alcança também os 30 fornecedores do `libandroid` de plataforma, pela metadata de licença do NOTICE do APEX (ver [Fechamento de compilação](#fechamento-de-compilação)).

**Decisão aprovada em 9 dez. 2026.** O perfil definitivo usa `ExtServices-sminus` em `com.android.extservices`, como o produto r1 e a referência. O `ExtServices-tplus` já compilado e revisado (`74231c99…`) continua como artefato experimental fora do perfil. [roles.py](../../tests/fixtures/aosp-profile/roles.py) registra o novo conjunto de papéis. ExtServices-sminus e AdServicesApk ainda não têm bytes revisados, e o assinador recusa o perfil até a revisão.

### Processos, Activity e serviços do SystemServer

**Leitura do fonte, aproximação sintática.**

| Função | Seções | Sem `try/catch` | Incondicionais e sem `try/catch` |
| --- | --- | --- | --- |
| Todas | 289 | 187 | 81 |
| `startBootstrapServices` | 37 | 36, todas incondicionais | — |
| `startCoreServices` | 14 | 14 | — |
| `startOtherServices` | — | — | — |

Em `startOtherServices`, as primeiras 35 seções estão num bloco que relança a exceção. Entre elas estão:
- KeyChain, Telecom, TelephonyRegistry, AccountManager, ContentService e Role;
- AlarmManager, InputManager, DeviceStateManager e WindowManager;
- PinnerService.

Uma falha nelas aborta o boot. StorageManager, LockSettings, NetworkManagement, AudioService, InputMethodManager, Accessibility, StatusBar e SystemUI ficam dentro de `try/catch` com `reportWtf`. ConnectivityService, NotificationManager, JobScheduler e DevicePolicy não têm captura. [Mapa](../../tests/fixtures/aosp-profile/audit/system_server.py)

| Dependência | Classe | Base |
| --- | --- | --- |
| ActivityManager e ActivityTaskManager Google | V | Iniciados na sessão até a fase 100 |
| Zygote e início de processo (`/dev/socket/zygote`) | H, A | O supervisor cria um processo Darwin por app, como já faz com o Activity Probe, e atende o protocolo de comandos do ZygoteProcess. Não há `fork` de imagem pré-carregada. O contrato observável é o pid devolvido e o `attachApplication` |
| Serviços Java sem daemon (Telecom, Role, Account, Content, Alarm) | D | Estão em `services.jar`. Falham fechados se faltar o contrato |
| keystore2, vold, netd e gatekeeperd | I | Binários na imagem. A captura no SystemServer varia por seção. O comportamento em ausência só vale depois de execução |
| ConnectivityService (APEX tethering) | I | Sem captura. A javalib Google já está no BCP |
| HOME e `startHomeOnAllDisplays` | I | Sem Launcher no perfil. O efeito no fim do boot e na Activity da fixture precisa de execução |
| SystemUI e InputMethod | O | Ficam dentro de `try/catch`. O IME só entra se a edição do Visual Probe exigir teclado virtual |
| WebView, Telephony real, Wi-Fi e Bluetooth | O | Guardados por feature do produto ou fora do recorte. A lista de features é um contrato observável e precisa ser declarada |

### Janela, gráficos e entrada (M06)

| Dependência | Classe | Base |
| --- | --- | --- |
| WindowManagerService Google | D | Sem captura. Depende do contrato do compositor |
| SurfaceFlinger | H, A | A [ADR 023](../decisions/decisoes.md#adr-023--display-lógico-privado-por-sessão) já põe o compositor do Aether no lugar de ISurfaceComposer para display. Faltam camadas, transações, BLAST e vsync |
| HWC (composer3 ranchu) | O | Só existe para o SurfaceFlinger. Medição: o binário da referência exige um nó DRM virtio-gpu |
| Gralloc (allocator e mapper) | A | A referência usa HIDL `allocator@3.0-service.ranchu` e `mapper@3.0-impl-ranchu`, que exigem hwservicemanager e dispositivos goldfish. Proposta: allocator AIDL e mapper estável sobre memória compartilhada do macOS |
| HWUI, libgui, libui e libandroid da imagem | D | Medição: 185 bibliotecas ainda não admitidas no fechamento do app, 56,9 MiB. Só `libclang_rt.ubsan_standalone` usa x18, com 2 sítios. O custo é admitir a geometria |
| GPU (EGL, GLES, Vulkan) | I | Duas rotas na tabela seguinte |
| InputFlinger (EventHub, InputReader, InputDispatcher) | A | Fica em `libandroid_servers`, recompilado seletivamente. A origem dos eventos é o NSEvent. A forma do contrato de EventHub é decisão da AET-033 |
| InputChannel e entrega de MotionEvent e KeyEvent ao app | D | Par de sockets Unix e Looper, sem daemon externo |

| Rota de GPU | Componentes | Origem |
| --- | --- | --- |
| A | gfxstream do convidado, já no vendor da referência: `libEGL_emulation`, `vulkan.ranchu`, `libOpenglSystemCommon`. Hospedeiro: `libgfxstream_backend.dylib` do Emulator do SDK, com ANGLE, MoltenVK e SwiftShader para macOS | Upstream nos dois lados |
| B | SwiftShader no convidado | Compilação AOSP, com JIT Reactor em conflito com W^X |

Na rota A, o transporte esperado pelo convidado é `/dev/goldfish_pipe`, `/dev/goldfish_address_space` ou virtio-gpu. Isso foi medido nas strings do binário.

### Admissão estrutural e validação de contrato das bibliotecas gráficas

As 185 bibliotecas do fechamento gráfico passam por duas verificações diferentes, que não se substituem.

**Admissão estrutural.** É o que o carregador do Aether já exige das 122 imagens de [art-images.tsv](../../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv):
- SHA-256 fixado da imagem de origem;
- ELF64 AArch64 com `PT_LOAD` alinhado a 16 KiB;
- geometria RX e RELRO aceita pelo host com W^X;
- sítios de `x18` contabilizados. No fechamento gráfico, só `libclang_rt.ubsan_standalone` tem `x18`, com 2 sítios;
- `DT_NEEDED` resolvido dentro do namespace do linker da sessão, sem fornecedor ausente.

Admitir uma biblioteca prova só que ela pode ser mapeada e ligada. Não prova que ela funciona no Aether e não declara suporte.

**Validação de contrato.** Ela exige execução com oráculo e diferencial contra a referência, na tarefa que usa o contrato:

| Família | Contrato a executar | Oráculo | Tarefa |
| --- | --- | --- | --- |
| `libEGL`, `libGLESv2` e driver | Carregamento do driver pelo namespace `sphal`, `eglInitialize`, configuração, contexto e `eglMakeCurrent` | Leitura de pixels de um desenho conhecido, comparada com a referência | [AET-034](../../tasks/034-graficos-gles.md) |
| Carregador Vulkan e ICD | `vkCreateInstance`, enumeração de dispositivos, swapchain sobre `ANativeWindow` | Mesmo desenho, mesma comparação | [AET-035](../../tasks/035-graficos-vulkan.md) |
| Gralloc, `AHardwareBuffer` e `GraphicBuffer` | Alocação, formato, stride, `lock` e `unlock`, compartilhamento de FD entre processos, coerência entre CPU e GPU | Conteúdo lido no outro processo | [AET-036](../../tasks/036-buffers-compartilhados.md) |
| Fences de sincronização | Semântica de `sync_file`: espera, merge, sinalização e timeout. O Darwin não tem `sync_file`, então esse contrato exige adaptação | Ordem de aquisição e liberação observada pelo app | [AET-036](../../tasks/036-buffers-compartilhados.md) |
| `libgui`, BufferQueue e BLAST | Produtor e consumidor, transações, fences de aquisição e liberação | Frames entregues ao compositor | [AET-032](../../tasks/032-superficie-2d-macos.md) |
| HWUI e Skia | RenderThread, pipeline `skiagl` ou `skiavk`, primeiro frame e invalidação | Pixels do Visual Probe | [AET-069](../../tasks/069-fixture-visual-probe.md) |
| `libandroid`, `ANativeWindow` e Choreographer | Callbacks de vsync e cadência | Linha do tempo de frames do Visual Probe | [AET-032](../../tasks/032-superficie-2d-macos.md) |
| `libinput` e InputChannel | Serialização de MotionEvent e KeyEvent, entrega e confirmação | Eventos recebidos pela Activity | [AET-033](../../tasks/033-entrada-e-foco.md) |

Uma biblioteca admitida e não validada fica na classe D da tabela de capacidades. A rota de GPU, a forma do contrato de entrada e o allocator continuam decisões dependentes das provas dessas tarefas.

## Incompatibilidades AOSP × Google

| Eixo | Resultado | Tipo |
| --- | --- | --- |
| API dos módulos | Todo membro das APIs r1 (public, system, module-lib, system-server) existe nas javalib Google 352090000 com o mesmo descritor JVM completo. São 539 membros em Permission (414 métodos, 125 campos, 56 classes) e 674 em AdServices (575, 99, 125). O controle troca o retorno `V` dos métodos `void` por `I`: o verificador acusou as 105 e as 181 mutações | Medição |
| Referências da plataforma ao módulo Permission | 54 referências de `framework.jar`, `services.jar`, demais jars do BCP e javalib de outros APEX. Todas dentro da API r1, também por descritor | Medição |
| Referências da plataforma ao módulo AdServices | 23 referências. 6 estão fora da API r1 por descritor, as mesmas 6 da comparação por aridade, todas de `android.ext.adservices.jar` do ExtServices Google: `getClientPackageName`, `getSdkName` e `getSdkPackageName` de `SandboxedSdkContext`, `getAdServicesManager` de `SdkSandboxManager` e `getInstance` e `registerServiceMutator` de `SdkSandboxSystemServiceRegistry`. Todas existem nas classes Google com o descritor referenciado. Com AdServices e ExtServices montados juntos das mesmas fontes r1, o par é coerente. Misturar ExtServices Google e AdServices r1 cria esse risco | Medição e inferência |
| Membros com flag `sdk` fora da API r1 | Permission 236 e AdServices 713 por descritor. Permission: 138 sintéticos ou jarjar, 72 sobrescritas e código Parcelable, 24 em classes fora dos arquivos de API (`Stub`, `Proxy` e `Default` gerados pelo AIDL de `IRoleManager`, `IRoleController`, `IEnhancedConfirmationManager` e Safety Center) e 2 outros (`onCreate` e `onDestroy` de `RoleControllerService`, sobrescritas de `Service`). AdServices: 284, 97 e 332, os 332 em interfaces AIDL e parcelables internos de `android.adservices.*` e `android.app.sdksandbox`. Nenhum é superfície pública nova | Medição e inferência |
| Flags aconfig | 28 flags nos dois APEX, todos READ_ONLY. Nenhuma divergência de estado contra a release `ap3a` do r1 | Medição |
| IDs de recursos | As 7.825 constantes `com.android.internal.R` do `framework.jar` Google coincidem com o `framework-res` r1 e com o Google. 7.821 têm valor estático. As 4 sem valor estático são atributos públicos em staging (`adServiceTypes`, `dreamCategory`, `languageSettingsActivity` e `optional`, bloco `0x01b7`), atribuídos no `<clinit>` de `R$attr` e lidos pelo `dexdump`. Correção do relatório anterior: as 16 "diferenças" não existiam. São 16 cores do sistema com dois IDs nas duas tabelas, o público final `0x0106…` e o de staging `0x01c9…`. A análise antiga guardava um só ID por nome | Medição |
| Valores de recursos | Mesmos 13.827 nomes e mesmos 1.557 valores `config_*` padrão. Diferença: pseudolocales `en-rXA` e `ar-rXB`, só no build Google `userdebug` | Medição |
| Assinaturas | Contêineres, payloads e APKs internos Google têm chaves Google. O perfil usa autoridades locais por identidade. Nenhuma assinatura Google é reaproveitável nos APEX r1 | Fato |
| Proveniência | Base Google AE3A.240806.043, perfil r1 AP3A.240905.015.A2. A coerência medida acima vale para a superfície examinada, não para o comportamento | Fato |
| Classpath | `default_art_config.mk` r1 declara para Permission e AdServices as mesmas entradas de BCP e de classpath do SystemServer que os `classpaths/*.pb` Google. Ao ativar um APEX r1, as javalib Google nesse caminho saem, sem mistura | Leitura do fonte e medição |
| Hidden API | Os jars do BCP trazem flags embutidas pelo `hiddenapi` do build. As javalib r1 saem do `bootclasspath_fragment` com as flags r1 | Leitura do fonte |

## Fechamento de compilação

| Raiz | Módulos | Projetos | Ausentes no checkout de 316 projetos |
| --- | --- | --- | --- |
| `com.android.permission` | 987 | 150 | 0 |
| `com.android.extservices_tplus` | 1.524 | 212 | 32 |
| `com.android.extservices` (`sminus`) | 1.702 | 225 | 39 |
| `com.android.adservices` | 1.062 | 172 | 7 |

Os números foram medidos de novo em 9 e 10 dez. 2026, depois de dois planos Ninja no Colab. A primeira medição dava 844 módulos e nenhum ausente para `tplus`, e 1.022 módulos com 7 ausentes para `sminus`. Ela tratava todo stub de biblioteca como terminal.

O plano mostrou uma cadeia que essa regra não via. No Soong r1, o APEX gera o `NOTICE.html.gz` a partir da metadata de licença transitiva do seu conteúdo. O `libextservices_jni` compila com `sdk_version` e liga ao stub NDK `libandroid.ndk`. A metadata desse stub aponta para o `libandroid` de plataforma. O build não aplicativo aceita dependências ausentes e transforma esse módulo numa regra de erro: `module libandroid missing dependencies: libharfbuzz_ng, libminikin, libfmq`. A cadeia completa medida pelo Ninja foi:

```
com.android.extservices.apex → .apex.unsigned → NOTICE.html.gz → meta_lic do APEX
  → meta_lic de ExtServices-sminus → meta_lic de libextservices_jni (variante sdk)
  → meta_lic de libandroid.ndk → meta_lic de libandroid   [regra de erro]
```

Agora o `closure.py` segue o stub NDK até a biblioteca que o implementa quando a raiz é um APEX. O stub de plataforma ligado por uma variante de APEX, como o de `libcrypto`, continua terminal, porque a metadata dele cobre só a variante de stub. Com essa regra, permission e adservices não ganham ausentes, como o Ninja já tinha mostrado. As duas variantes de ExtServices passam a exigir os 30 fornecedores do fechamento de `libandroid`:
- Gráficos e texto: `external/skia`, `external/harfbuzz_ng`, `frameworks/minikin`, `external/freetype` e `external/pdfium`.
- Imagens: `external/dng_sdk`, `external/giflib`, `external/image_io`, `external/libjpeg-turbo`, `external/libyuv`, `external/piex`, `external/webp`, `external/wuffs-mirror-release-c` e `external/modp_b64`.
- Mídia e áudio: `external/libogg`, `external/sonivox` e `external/speex`.
- Entrada, em Rust: `external/rust/crates/android_log-sys`, `android_logger`, `downcast-rs` e `env_logger`.
- Outros: `external/scrypt`, `hardware/libhardware`, `hardware/libhardware_legacy` e `system/libfmq`.
- Sistema e memória: `system/media`, `system/memory/libdmabufheap`, `system/memory/libion`, `system/memory/libmemtrack` e `system/memory/libmemunreachable`.

O plano seguinte passou pelo `libandroid` e parou em `inputconstants-rust`, que o `libinput` liga: `module inputconstants-rust missing dependencies: libstatic_assertions, libasync_trait`. No r1, o backend Rust do AIDL acrescenta essas duas dependências a todo crate gerado ([aidl_rust_source_provider.go](https://android.googlesource.com/platform/system/tools/aidl/+/refs/tags/android-15.0.0_r1/build/aidl_rust_source_provider.go)). O modelo não as tinha. Com a correção, entram `external/rust/crates/static_assertions` e `external/rust/crates/async-trait`, e a lista de extservices passa a 32 projetos além dos sete de AdServices.

A mesma revisão do modelo acrescentou as dependências que o `cc_aconfig_library` r1 declara: `libaconfig_storage_read_api_cc`, `libbase`, `liblog` e, fora do modo `force-read-only`, `server_configurable_flags`. Todas já estão no checkout, e só os totais de módulos mudam. O `rust_bindgen` chama o `bindgen` de host pelo caminho. Esse binário é compilado das fontes no r1 e traria 15 crates. Abaixo do stub NDK, porém, o NOTICE só lê `meta_lic`, que o Soong deriva das dependências de módulo, e um módulo só vira regra de erro quando falta uma delas. Por isso o fechamento abaixo do stub segue apenas dependências de módulo e deixa de fora as ferramentas chamadas pelo caminho. O plano Ninja confirma ou refuta essa separação.

O plano de 10 dez. 2026 passou nas três raízes. O build parou no R8 estrito de `service-permission`, sem `android.net.ProxyInfo` e `android.nfc.cardemulation.CardEmulation`. Com o SDK compilado a partir do fonte, o r1 entrega ao R8 o `prebuilts/sdk/current/system/android.jar` e dois jars `module-lib` pelas `libs` transitivas dos stubs. O SDK pré-compilado não tem essas dependências. A receita acrescenta esses mesmos três jars como `-libraryjars` ao arquivo de regras das defaults de system server, sem relaxar o R8. [Diagnóstico e prova](../../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server)

O R8 reexecutado no contexto de bibliotecas r1 mostrou a diferença completa dessa escolha. Em `service-permission` e `service-sdksandbox`, saem 24 métodos de nome de transação em 8 `Stub` AIDL, e 10 chamadas `equals` mudam de forma. `service-adservices` não muda. O mantenedor manteve o produto e aceitou a divergência sob condição de preservar os contratos, sem nova compilação. [ADR 026](../decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server)

Esses projetos entram só como fornecedores da metadata de licença e das fontes que o Soong analisa. O conteúdo do APEX continua o mesmo, e nenhum deles vai para o payload. A alternativa seria podar o `libandroid` ou desligar o NOTICE, o que muda o produto r1 e não foi adotada.

Os sete projetos de AdServices são os mesmos nas três raízes com ausência:
- `external/anonymous-counting-tokens`;
- `external/cbor-java`;
- `external/grpc-grpc-java`;
- `external/mobile-data-download`;
- `external/opencensus-java`;
- `external/perfmark`;
- `external/private-join-and-compute`.

As ferramentas de host já são alcançadas no checkout:
- `apexer`, `avbtool`, `e2fsdroid`, `mke2fs`, `resize2fs`, `sefcontext_compile`;
- `signapk`, `deapexer`, `debugfs_static`, `apex_sepolicy_tests`, `conv_apex_manifest`;
- `hiddenapi` e as outras ferramentas do fragmento;
- `process-compat-config`.

Os 13 ou 14 nomes não resolvidos de permission e adservices são os mesmos da análise anterior:
- nomes que o próprio Soong cria;
- referências de visibilidade;
- `wear-sdk`, opcional.

As duas variantes de ExtServices têm 22. Os nomes a mais vêm do fechamento de `libandroid`:
- os headers e fontes C++ que o `hidl_interface` gera;
- a referência versionada `libmediametrics#1`;
- `libopenssl_ssl` e `libopenssl_crypto`, que o CPython só pede nas variantes de host.

O fechamento Ninja do plano continua sendo a autoridade. [Fechamentos](../../tests/fixtures/aosp-profile/colab/closure.py)

**Módulos a compilar (mínimo, Upstream First):**
- No Permission:
  - o fragmento de boot com `framework-permission` e `framework-permission-s` codificados pelo hiddenapi;
  - `service-permission`;
  - `framework-permission-s-compat-config`;
  - os protos de classpath;
  - `current_sdkinfo`;
  - os insumos do payload.
- No ExtServices: `ExtServices-sminus`, `android.ext.adservices` e `libtflite_support_classifiers_native`.
- No AdServices:
  - `AdServicesApk`;
  - `framework-adservices`, `framework-sdksandbox`, `service-adservices` e `service-sdksandbox`;
  - `libhpke_jni` e `libtflite_support_classifiers_native`.

PermissionController, SafetyCenterResources e SdkSandbox já estão no out restaurado. O resto do M05 e o M06 não exigem compilação AOSP no Colab nas rotas recomendadas. Os nativos seletivos continuam no Mac com o NDK.

## Host Native First

| Eliminável | Substituto | Contrato preservado |
| --- | --- | --- |
| apexd, loop e dm-verity | Verificação do footer AVB e do digest no compositor, mais arquivo Darwin imutável e somente leitura | `ApexInfo` e o caminho `/apex/<nome>`. O PackageParser continua analisando o contêiner |
| Zygote com `fork` | Spawn pelo supervisor | Protocolo do ZygoteProcess, pid e attach |
| SurfaceFlinger e HWC | Compositor do Aether com CoreAnimation | ISurfaceComposer, transações e callbacks do lado do app |
| Allocator HIDL e hwservicemanager | Allocator AIDL e mapper sobre memória compartilhada (IOSurface) | AHardwareBuffer e GraphicBuffer |
| Driver de GPU do convidado | Backend gfxstream de macOS (rota A) | EGL e Vulkan do convidado |
| evdev de dispositivo físico | Eventos NSEvent da janela, entregues pela autoridade da sessão | MotionEvent e KeyEvent do InputDispatcher |
| aconfigd e armazenamento de flags | Nenhum, os flags do recorte são READ_ONLY | Valores compilados |
| `mke2fs`, `e2fsdroid`, `resize2fs` e `sefcontext_compile` de Linux | As mesmas fontes r1 compiladas no Mac. Medido para o ART, ver abaixo | Imagem ext4 com conteúdo, modos, donos, rótulos e metadados |

Nenhuma substituição altera o que o app observa. Cada uma é **hipótese dependente de prova** e precisa de um diferencial com a referência antes de virar suporte.

### Ferramentas do payload compiladas no Mac

**Medição.** O [builder](../../tests/fixtures/aosp-profile/apex-tools/build_host.py) lê os `Android.bp` das fontes r1 com o parser de `closure.py`. Ele compila para macOS o conjunto de fontes da variante Linux do host, que é a que produziu os payloads upstream. Usa o clang do Xcode e as flags globais do Soong r1. As 11 fontes são clonadas na tag r1 e conferidas contra as revisões do `resolved.xml` do Colab. Nenhuma diverge.

São elas: `bionic` (só os cabeçalhos UAPI), `system/core`, `system/libbase`, `system/logging`, `external/e2fsprogs`, `external/selinux`, `external/pcre`, `external/zlib`, `external/avb`, `external/fmtlib` e `external/boringssl`.

As fontes que não compilam no macOS ficam registradas em `modules.json` e fora do link: `ashmem-host`, `event_tag_map`, `format.cc` do fmtlib e nove fontes Android de `libselinux` (`procattr`, `getfilecon`, `android_seapp` e outras). O link dos quatro binários prova que nenhuma delas é alcançada. O zlib usa o caminho sem SIMD do host x86-64. Com `-ffile-prefix-map`, dois diretórios de trabalho independentes produziram os mesmos bytes nos quatro binários:

| Ferramenta | SHA-256 |
| --- | --- |
| `mke2fs` | `0194f562…` |
| `e2fsdroid` | `2d922eb5…` |
| `resize2fs` | `840e17a2…` |
| `sefcontext_compile` | `368e2b6c…` |

O [comparador](../../tests/fixtures/aosp-profile/apex-tools/payload_equivalence.py) parte do APEX ART `d07ebc31…` montado no Colab pelo `apexer` r1 em Linux. Ele extrai a árvore do payload e refaz os insumos pelas regras r1:
- `buildFileContexts`, com o `com.android.art-file_contexts` do `system/sepolicy` fixado;
- `buildCannedFsConfig`;
- `CreateImageExt4` do `apexer`, com tamanho, número de inodes, UUID e `hash_seed` determinísticos e `E2FSPROGS_FAKE_TIME=1`. O `mke2fs.conf` vem do `system/extras` fixado.

Depois roda as cinco etapas com as ferramentas do Mac. O resultado, em [run.sh](../../tests/fixtures/aosp-profile/apex-tools/run.sh):
- a imagem do Mac é **idêntica byte a byte** aos 41.840.640 bytes do sistema de arquivos de referência (`9969b851…`);
- as 99 entradas coincidem em tipo, modo, uid, gid, tamanho, conteúdo, timestamps e atributos estendidos (`security.selinux`). O superbloco também coincide;
- o hashtree AVB recalculado sem assinatura, com o salt da referência, tem os mesmos 331.776 bytes e a mesma raiz `5bac4557…`.

A assinatura do footer pertence à chave do módulo e fica fora desta comparação.

**Limites.** O payload do ART não tem arquivos com capabilities de arquivo nem aplicativos. A equivalência de cada APEX dos lotes será medida da mesma forma, contra o APEX de referência exportado pelo Colab, antes da assinatura local. O tamanho inicial do `apexer` usa o `st_size` de diretórios do ext4 de Linux (um bloco), porque o APFS informa outro valor. O `resize2fs -M` fixa o tamanho final. Para as três raízes dos lotes, a equivalência e a montagem do contêiner foram medidas em 10 dez. 2026 (ver abaixo).

### Equivalência e montagem dos lotes no Mac

Medição de 10 dez. 2026, com a exportação `9652a8ef…`, sem execução Android. O [apex.py](../../tests/fixtures/aosp-profile/apex-tools/apex.py) roda o `apexer.py` r1 sem modificações, com as ferramentas acima, o `avbtool.py` r1 e o `aapt2` 35.

**Payload.** Com os insumos que o Soong passou ao `apexer` no Linux, o payload sem assinatura saiu idêntico ao de referência nas três raízes. Os hashtrees recalculados com o salt do manifesto têm os mesmos bytes e as mesmas raízes.

| Raiz | Bytes do sistema de arquivos | Hashtree e raiz |
| --- | --- | --- |
| `com.android.permission` `357ded7e…` | 23.519.232, idênticos | iguais |
| `com.android.extservices` `8a5aba26…` | 24.244.224, idênticos | iguais |
| `com.android.adservices` `a7df4df8…` | 22.257.664, idênticos | iguais |

**Contêiner.** No r1, o `apexer` gera o manifesto binário com o `aapt2` e escreve o ZIP com o `zipfile` do Python, armazenando `apex_payload.img` sem compressão e alinhado a 4096. A montagem dispensa `soong_zip` e `merge_zips`. O Soong assina com `signapk -a 4096 --align-file-size`, v1 (`CERT`) e v3. No Mac, o `zipalign` alinha todas as entradas e o `apksigner` 35 assina no mesmo esquema, com a chave de contêiner do módulo. O tamanho total do arquivo não é arredondado a 4096, o que importa para a montagem por loop, que a projeção não usa. Uma versão anterior desta seção dizia que o `zipalign` era dispensável. O PackageManager original recusou um contêiner montado assim. Os APEX montados com os papéis do perfil `1326e6aa…` têm as mesmas entradas da referência. `AndroidManifest.xml`, `resources.arsc`, `apex_manifest.pb`, `apex_build_info.pb` e o NOTICE têm os mesmos bytes, e `apex_pubkey` traz a chave do módulo. A verificação de cada APEX e as três recusas estão no [README da fixture](../../tests/fixtures/aosp-profile/README.md#montagem-local-dos-apex). Resultados: permission `9c42fc3c…`, extservices `8a67f646…` e adservices `daaae2cc…`. Uma segunda montagem reproduziu os três.

Com isso, os seis passos da [ordem no Mac](#receita-consolidada-do-colab) estão cumpridos para as três raízes, e a garantia 11, de reprodutibilidade, está medida. As demais garantias dependem da projeção pelo provedor da sessão.

### Garantias de integridade da projeção nativa dos APEX

A projeção substitui apexd, loop e dm-verity. Ela só vira suporte se demonstrar, com casos positivos e negados executados no host, as garantias abaixo. Hoje o ART 0004 tem apenas o digest fixado do contêiner.

| # | Garantia | Demonstração exigida |
| --- | --- | --- |
| 1 | Autenticidade do contêiner | Assinatura v3 do APEX verificada contra o certificado de contêiner do módulo fixado no perfil. O PackageParser vê o mesmo certificado |
| 2 | Autenticidade do payload | Footer AVB e vbmeta verificados com a chave de payload do módulo. O `apex_pubkey` embutido é igual à chave fixada, não apenas uma chave válida qualquer. O algoritmo é o declarado. As chaves de payload e de contêiner são distintas |
| 3 | Integridade do conteúdo | Raiz do hashtree recalculada sobre todos os blocos antes da projeção, ou verificação por bloco na leitura. A extração usa os mesmos bytes verificados, de uma cópia privada, sem reabrir o caminho (sem TOCTOU) |
| 4 | Coerência de identidade | Nome e versão de `apex_manifest.pb`, pacote e `versionCode` do `AndroidManifest` do contêiner, diretório `/apex/<nome>` e entrada do perfil coincidem |
| 5 | Metadados do sistema de arquivos | Modos, donos e rótulos SELinux do payload preservados na visão da sessão. Recusa de setuid, setgid, dispositivos, links que escapam da raiz, hard links e caminhos não normalizados |
| 6 | Imutabilidade | Árvore projetada somente leitura, de posse do Aether, inacessível para escrita pelos processos da sessão. Armazenamento endereçado pela raiz do hashtree. Alteração detectada |
| 7 | Recusas | Execução negativa para: byte adulterado no payload, footer adulterado, chave de payload errada, certificado de contêiner errado, nome ou versão divergentes, versão anterior à ativa, imagem truncada, entrada extra e mistura Google e AOSP numa mesma identidade. Cada caso é recusado com diagnóstico e sem projeção parcial |
| 8 | Registro coerente | O ApexManager informa exatamente o conjunto projetado, com versões e estado ativo e de fábrica. O BCP e o classpath do SystemServer conferem com os `classpaths/*.pb` dos APEX ativos |
| 9 | Revogação e limpeza | Revogar a chave de um módulo invalida a projeção. Ativação falha não deixa resíduo. Projeções antigas são coletadas |
| 10 | Custódia das chaves | Chaves privadas só no Mac, com identidades persistentes por módulo. Nenhuma chave vai ao Colab ou ao repositório |
| 11 | Reprodutibilidade | O payload montado no Mac é equivalente ao upstream Linux para o mesmo conteúdo, como medido no ART, antes da troca dos APKs e da assinatura local |

**Estado em 10 dez. 2026.** O [projection.py](../../tests/fixtures/aosp-profile/README.md#projeção-verificada-dos-apex) e a prova isolada do serviço APEX cobrem parte da tabela.

| # | Demonstrado | Em aberto |
| --- | --- | --- |
| 1 | Certificado v3 igual ao fixado, com recusa do certificado de outro módulo. O PackageManager original analisou os três contêineres e coletou os certificados | Comparar o certificado registrado pelo PackageManager com o fixado |
| 2 | Chave fixada, algoritmo, `apex.key` e chaves distintas, com recusas | — |
| 3 | Hashtree completo conferido e extraído da mesma cópia privada | — |
| 4 | Nome, versão, pacote e diretório coincidem, com recusas | — |
| 5 | Donos e modos entregues ao worker. Todos os rótulos são `system_file`, o que o worker modela. Inodes perigosos recusados | Leitura dos metadados por um processo convidado |
| 6 | Árvore somente leitura, endereçada pela raiz. Alteração detectada na reutilização e a cada publicação | Negação de escrita a um processo da sessão. Os modos do host não isolam processos do mesmo usuário |
| 7 | Todos os casos listados, inclusive payload e contêiner Google sob a identidade local. Com os APEX r1, o driver não publica as javalib Google dos mesmos módulos | — |
| 8 | `apexservice` informa exatamente os quatro módulos a `system_server`. Os classpaths da referência listam os mesmos jars dos `classpaths/*.pb`. O SystemServer usou as javalib r1 e varreu os quatro APEX | Classes de `service-adservices` e `service-sdksandbox`, fora do classpath reduzido atual |
| 9 | Identidade revogada recusada. Recusa não deixa resíduo | Coleta de projeções antigas |
| 10 | Chaves privadas fora do repositório. Só o material público é versionado | — |
| 11 | Payloads equivalentes nas três raízes | — |

## Receita consolidada do Colab

**Decisão aprovada em 9 dez. 2026:** opção (a). As ferramentas do payload rodam no Mac, como medido acima, e a sessão do Colab não espera assinaturas.

A receita está implementada em [build.sh](../../tests/fixtures/aosp-profile/colab/build.sh), [inputs.py](../../tests/fixtures/aosp-profile/colab/inputs.py) e [export.py](../../tests/fixtures/aosp-profile/colab/export.py), com o [notebook](../../tests/fixtures/aosp-profile/colab/m05_packages.ipynb). É uma única sessão, com retomada por marcador de lote. Reaproveita:
- três tentativas por lote;
- baselines de lint;
- `candidate.json` com SHA-256;
- `resolved.xml` com as revisões.

| Lote | Conteúdo | Checkpoint |
| --- | --- | --- |
| 0 | Restaurar o workspace e conferir as revisões. Sincronizar de antemão os 7 projetos de AdServices e os 32 fornecedores de `libandroid` com os demais fornecedores do fechamento e rodar a análise do Soong. Fazer o plano Ninja das três raízes APEX e dos cinco membros. A seleção recusa regras de erro e entradas sem regra, inclusive nas validações do APEX | `edges.tsv` e `ninja-plan.log` |
| 1 | `com.android.permission`: PermissionController e SafetyCenterResources | `lot-com.android.permission.done` e exportação no Drive |
| 2 | `com.android.extservices` (`sminus`): ExtServices-sminus | Idem |
| 3 | `com.android.adservices`: AdServicesApk e SdkSandbox | Idem |
| 4 | Reler do Drive todas as exportações do manifesto e gravar `index.json` | `index.json` com SHA-256 |

Cada lote exporta os membros como APKs sem assinatura. Exporta também a raiz com:
- o APEX com as chaves de teste do r1, só como referência estrutural;
- a árvore `image.apex`, com javalib codificadas, JNI, protos de classpath e allowlists;
- `file_contexts`, `canned_fs_config`, `apex_manifest.pb`, `NOTICE.html.gz` e o rsp `copy_commands`;
- o SHA-256 das ferramentas de host.

O [check_recipe.py](../../tests/fixtures/aosp-profile/colab/check_recipe.py) exercita a seleção com o Ninja r1 original. Os casos cobrem validação com ferramenta ausente, raiz duplicada, exportação, reuso, índice e adulteração.

Os intermediários de PermissionController, SafetyCenterResources e SdkSandbox estão no `out` da cópia de retomada. O Ninja reaproveita o que o grafo não mudou. O reuso só conta como compatível quando o APK exportado tem os bytes já revisados. A comparação com `APPROVED` é feita no Mac.

O APEX com as chaves de teste do r1 nunca entra na sessão. As chaves de teste do r1 são públicas, e nenhuma chave local vai ao Colab. No Mac, a ordem é:
1. revisar e aprovar os SHA-256;
2. medir a equivalência do payload refeito no Mac com o payload de referência do lote;
3. assinar os APKs internos com as autoridades existentes;
4. montar o payload;
5. aplicar o footer AVB com a chave de payload do módulo;
6. assinar o contêiner com a chave de contêiner do módulo.

A compilação remota não foi iniciada.

## Estimativas

| Item | Valor | Tipo |
| --- | --- | --- |
| Workspace no Colab | cerca de 110 GiB | Medição da sessão anterior |
| Checkpoint de fontes | 35,45 GB comprimidos | Medição |
| Checkpoint do out | 4,67 GB comprimidos | Medição |
| SSD livre na sessão | 124 GiB | Medição |
| Ações Ninja dos quatro APKs | 6.189 | Medição |
| Extração local da referência | system 808 MB, vendor 112 MB, payloads APEX 354 MB | Medição |
| Fontes dos 7 projetos | 0,3 a 1 GB | Estimativa, dominada por `grpc-grpc-java` |
| Ações Ninja dos lotes 1 a 3 | 4 mil a 12 mil | Estimativa: AdServicesApk e AdServices-core são os maiores. O lote 0 mede |
| Crescimento do out | 3 a 10 GB, com 1 a 4 GB a mais no checkpoint comprimido | Estimativa |
| Memória | Pico em R8, metalava e análise do Soong. Cabe no runtime de alta RAM já usado | Inferência |

## Caminho até a Activity gráfica

1. Projetar os três APEX r1 pelo provedor APEX generalizado. Concluir o construtor do PackageManager com instalador, permissões, extensão e sandbox de SDK. Verificar `ro.control_privapp_permissions` e os casos negados.
2. Fornecer as capacidades de installd e a criação de dados de app, e então seguir pelos serviços fatais de `startOtherServices`. Cada ausência de daemon é registrada conforme acontece.
3. Iniciar o processo do app pelo protocolo do zygote no supervisor, executar `attachApplication` e os callbacks da Activity em modo headless. Esse é o encerramento da AET-031.
4. Fazer WindowManager e o compositor aceitarem camadas e buffers, com BLAST e vsync, e apresentá-los com CoreAnimation (AET-032).
5. Escolher a rota de GPU por prova, com o Visual Probe como oráculo de pixels (AET-069).
6. Entregar a entrada NSEvent ao InputDispatcher, com foco e redimensionamento (AET-033), e isolar as sessões (AET-039).

## Questões abertas

- ~~installd: binário original ou IInstalld do Aether.~~ Decidido em 10 dez. 2026: porta em Rust. [ADR 027](../decisions/decisoes.md#adr-027--installd-da-sessão-em-rust)
- Rota de GPU: A ou B. Decisão dependente das provas da AET-034, AET-035 e AET-069.
- Forma do contrato de entrada. Decisão da AET-033.
- Valor de `ro.control_privapp_permissions` e conjunto de features declaradas pelo produto da sessão.

## Investigação futura

Após o M06, a [AET-119](../../tasks/119-substituicao-seletiva-componentes.md) valida a transferência de autoridade com os oráculos gráficos. Depois do M06, a [AET-129](../../tasks/129-substituicoes-apos-m06.md) avalia substituir seletivamente componentes internos Android por serviços e bibliotecas nativos do Aether. O APK do usuário fica original, e as implementações upstream ficam como referência diferencial. A sessão do M05 fornece a referência funcional para os dois momentos.


## Dependências observadas após InstallSystemProviders

O SettingsProvider do perfil AOSP usa o SQLite e o MemoryIntArray do Android. O primeiro precisa do armazenamento privado já preparado por `installd` e o segundo usa a área ashmem da sessão. O ActivityManager também exige o pacote Shell. Com os dois APKs, o SystemServer chega ao JAR do serviço DeviceConfig, que o AVD fornece em `com.android.configinfrastructure`. O JAR verificado encerra essa dependência para o recorte de boot. [AET-030](../../tasks/030-inicializacao-sessao.md#settingsprovider-shell-e-deviceconfig)

O JNI seguinte é o do HintManager, integrado ao perfil headless. O código r1 usa `PowerHalController`, que está no `libpowermanager.so` da referência. O ELF depende de Binder NDK, Power AIDL v5 e dos transportes Power HIDL 1.0 a 1.3 para fallback. No AVD, a instância IPower é servida pelo binário de exemplo do AOSP. A implementação de exemplo aceita chamadas de atualização de sessão sem ajustar o escalonamento. Isso é evidência do protocolo observado no AVD. O backend do Aether ainda precisa demonstrar o efeito de qualquer capacidade ADPF que venha a anunciar. [JNI r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/jni/com_android_server_hint_HintManagerService.cpp) · [PowerHintSession de exemplo](https://android.googlesource.com/platform/hardware/interfaces/+/android-15.0.0_r1/power/aidl/default/PowerHintSession.cpp)


O controle sem Power HAL percorreu o controlador original e iniciou HintManager e RoleManager. O próximo JNI chamado é `VibratorManagerService.nativeInit()`. [Resultado de execução](../../tasks/030-inicializacao-sessao.md#hintmanager-no-perfil-headless)


O JNI de VibratorManager agora usa o controlador original em `libvibratorservice`. O vínculo resolve AIDL C++ v2 e HIDL 1.0 a 1.3. No perfil headless a sessão chega ao AlarmManager, que exige `libalarm_jni.so` e os contratos Linux de relógio e espera de eventos. [Prova](../../tasks/030-inicializacao-sessao.md#vibratormanager-e-chegada-ao-alarmmanager)


O JNI de alarmes da referência já carrega no worker do M05. Sua primeira criação de timer com despertar exige autorização Linux. A recusa `EPERM` foi reproduzida em Android sem a capacidade e no Aether. O próximo JNI é o de SystemClockTime. Qualquer alteração do relógio precisa respeitar a separação entre processos do convidado e o relógio do Mac. [Resultado e escopo](../../tasks/030-inicializacao-sessao.md#alarmmanager-sem-permissão-de-despertar)


O SystemClockTime original inicializou com leitura de hora do hospedeiro e o AlarmManager concluiu o início. O JNI do InputManager é o próximo limite de execução. O EventHub do r1 prevê um dispositivo sem `/dev/input`, mas exige observar o diretório pai `/dev`. A concessão privada foi validada para o M05. O construtor upstream exige também `CAP_BLOCK_SUSPEND` e registra o watch e o pipe de despertar em epoll com `EPOLLWAKEUP`. As fixtures verificaram essas concessões para as notificações internas da sessão. O fechamento nativo do leitor foi executado nos dois ambientes em uma fixture isolada. A integração do JNI do InputManager continua pendente. [AET-030](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager) · [EventHub r1](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/inputflinger/reader/EventHub.cpp)

### Atualização de 15 dez. 2026

O [caminho medido](../engineering/primeira-activity.md) agora liga ActivityThread da HOME, ViewRootImpl, BLAST, alocador, compositor, WindowManager e InputDispatcher. A [fase 1000](../../tasks/030-inicializacao-sessao.md#fase-1000-e-usuário-0) liga ActivityManager.finishBooting, confirmação do Zygote, IVold.commitChanges e UserController à reabertura por LockSettings. O APK exige desbloqueio, resolução comum no PackageManager e admissão de outro processo no Zygote. A HOME usa o UID 1000. Nenhuma autorização dessa janela se estende ao UID 10009.

A execução [cdf78f74](../../tasks/evidencias/031-cdf78f74.log) percorreu preparação CE, resolução, ZygoteProcess, ActivityThread, bindApplication, namespace e recurso do APK até Application.onCreate. Antes de criar a Activity, ActivityThread chamou HardwareRenderer.preload e o RenderThread solicitou o canal de eventos do display. A apresentação continua uma prova independente.

O [PID 63042](../../tasks/evidencias/031-984059d1.log) confirmou a sequência até resume. O retorno ao Looper após onResume passa por ViewRootImpl, OverlayProperties, GraphicsStatsService e IWindowSession. A RenderThread consulta EGL em paralelo. A [camada 54](../../tasks/030-inicializacao-sessao.md#janela-do-processo-do-aplicativo) pertence ao APK.

Em 4dce97d4 e 2b3837f3 a ponte de consulta EGL e o contexto ES 2 fora da tela permitiram que o Android retornasse ao Looper e processasse finish. O [ciclo completo](../../tasks/031-activity-headless.md#sete-eventos-no-macos) alcançou destroy. Seguem no grafo de encerramento os observadores de morte e retirada do áudio, sistema de armazenamento, rede, artd e prontidão Binder. A consulta de HEVC em StorageManagerService exige a inicialização de MediaCodecList mesmo sem reprodução.

Em af9129ad o caminho StorageManagerService → MediaCodecList → libmedia_jni → consulta local de codecs voltou ao framework e alcançou IVold.reset e onUserAdded. O [inventário](../../tasks/126-vold-rust.md#inventário-do-usuário) não inclui discos nem FUSE. A outra cadeia observada é AudioService → AudioProductStrategy → AudioPolicy → dispositivos → índice de volume. As leituras de limites passaram em efe5940a. A ausência de saída real ainda produz DEVICE_NONE. [Bloqueios](../../tasks/030-inicializacao-sessao.md#dependências-após-a-destruição-da-activity)

## Grafo observado do pedido no M05

[Controle do APK](../../tasks/evidencias/030-qgk.md) em volume provisionado. Serviços globais → pedido da shell → HOME autorizada → alocador → HOME exibida → conclusão do boot → desbloqueio confirmado por AMS → resolução por PM → processo da Activity → fim da Activity. A gravação diferida do usuário corre em paralelo e converge com o encerramento antes de retirar prontidão. Sem HOME o fluxo parou na fase 600. A manutenção sintética de DEX tem consumidor separado. Ainda falta distinguir quais serviços anteriores ao pedido são indispensáveis. AET-043 mede, AET-125 define posse e AET-044 e AET-129 avaliam candidatos após o M06 e antes do M07.

A [AET-119](home-window-manager.md) detalha os ciclos locais ATMS ↔ WMS, WMS ↔ DisplayManager e WMS ↔ InputManager, o retorno de foco e a publicação de cena no SurfaceFlinger. A fronteira entre serviços Binder não corresponde a uma divisão direta de processos. A HOME própria ainda depende de instalação, autorização e concessão de processo independentes.

[Campanha hospedada de 15 dez.](../../tasks/evidencias/119-ab.md) · Sessão → AMS/ATMS → HOME explícita → desenho → WMS → boot → desbloqueio → autorização → Probe. O ramo sem desenho ficou bloqueado. JobStore depende de android.io antes da HOME. Foco em Rust só cobre o pedido local. M05 → AET-119 validada → M06.

[Identidade por ambiente](../research/identidade-ambiente.md) · Controle M05 · WMS → AMS → UserController → LockSettings → StorageManager → preparação CE e reconciliação → estado de usuário. Alvo · identidade por ambiente e custódia → concessão por recurso e pacote. Manter as barreiras reais de volumes e autenticação até prova diferencial.

## Grafo vigente em 15 de dezembro

[Fechamento integrado](../../tasks/evidencias/030-lote.md) · M05 aprovado para o Activity Probe assinado, headless, com recuperação, custódia e isolamento por ambiente. ADR 072 vigente. AET-119 integral após M06.

[ADR 070](../decisions/decisoes.md#adr-070--limites-das-provas-do-m05-e-do-m06) · Cada seta indica um pré-requisito. Os sufixos identificam seções da tarefa, sem criar tarefas novas.

```mermaid
flowchart LR
  A037[037 perfil experimental] --> A038[038 arquivos e rede]
  A038 --> A039H[039.1 isolamento headless]
  A029[029 Binder] --> A039H
  A039H --> A030[030 sessão]
  A128[128 custódia] --> A030
  A030 --> A031[031 ciclo de vida]
  A031 --> M05
  A116 --> A119[119 autoridade Rust] --> A130
  M05 --> A032[032 apresentação]
  A069P[069.1 APKs e oráculos] --> A032
  A069P -. se exigido .-> API[034 EGL/GLES ou 035 Vulkan]
  API -. se exigido .-> A032
  A069P --> A036[036 buffers compartilhados] --> A032
  A032 --> A033[033 interação e consumidores]
  A033 --> A069H[069 validação hospedada]
  A033 --> A039G[039 isolamento gráfico]
  A039H --> A039G
  A069H --> M06
  A039G --> M06
  M06 --> Casos[118 cenários de controle]
  Casos --> A043[043 referência gráfica] --> A116[116 atribuição causal]
  A116 --> A125[125 aquisição granular]
  A125 -. se aplicável .-> A044[044 retenção e cache]
  A125 -. se aplicável .-> A129[129 demais substituições]
  A044 -. decisão .-> A130
  A129 -. decisão .-> A130
  A125 --> A130[130 integração]
  A130 --> A118[118 validação final] --> M07
```
