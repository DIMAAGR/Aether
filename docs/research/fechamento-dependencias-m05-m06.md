# Fechamento de dependências AOSP do M05 e do M06

Auditoria feita em 9 dez. 2026, antes de qualquer nova compilação no Colab. O objetivo é saber o que ainda falta para o caminho entre o estado atual da [AET-030](../../tasks/030-inicializacao-sessao.md) e uma Activity Android original com interface gráfica e entrada nativa no macOS. O caminho passa pela [AET-031](../../tasks/031-activity-headless.md) e pelas tarefas do M06 ([032](../../tasks/032-superficie-2d-macos.md), [033](../../tasks/033-entrada-e-foco.md), [069](../../tasks/069-fixture-visual-probe.md) e [039](../../tasks/039-identidade-e-isolamento-ipc.md)). O recorte continua sendo o APK como aplicativo do macOS. A auditoria não propõe portar o userspace Android, não altera verificações de segurança e não compila componentes só por serem AOSP.

Os tipos de afirmação seguem as [orientações do projeto](../../AGENTS.md):
- **Medição** e **Fato** vêm de artefatos lidos ou de ferramentas executadas no Mac.
- **Leitura do fonte** é a leitura do r1, sem execução.
- **Inferência** e **Hipótese** dependem de prova.
- **Decisão pendente** depende do usuário.

Nada aqui é teste diferencial, e nenhum resultado conta como execução no Android.

## Método e reprodução

A [ferramenta da auditoria](../../tests/fixtures/aosp-profile/audit/run.sh) confere os digests de `system.img` e `vendor.img` em [reference.lock](../../tests/differential/reference.lock) e extrai system, vendor e os 34 payloads APEX com o `debugfs` do Homebrew. Depois roda cinco análises:

| Análise | O que mede |
| --- | --- |
| [elf_closure.py](../../tests/fixtures/aosp-profile/audit/elf_closure.py) | Fechamento DT_NEEDED de cada binário do caminho sobre system e APEX da referência, cruzado com as 122 imagens já admitidas em [art-images.tsv](../../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv) |
| [system_server.py](../../tests/fixtures/aosp-profile/audit/system_server.py) | Cada seção `traceBegin` do SystemServer r1, com as condições e os `try/catch` que a envolvem |
| [javalib_coherence.py](../../tests/fixtures/aosp-profile/audit/javalib_coherence.py) | Tabelas DEX das javalib Google contra os arquivos de API r1 de cada módulo |
| [aconfig_values.py](../../tests/fixtures/aosp-profile/audit/aconfig_values.py) | `aconfig_flags.pb` dos APEX Google contra os valores da release `ap3a` do r1 |
| [resource_ids.py](../../tests/fixtures/aosp-profile/audit/resource_ids.py) | Constantes `com.android.internal.R` do `framework.jar` Google contra as tabelas do `framework-res` AOSP r1 e Google |

O fechamento Soong usa [closure.py](../../tests/fixtures/aosp-profile/colab/closure.py), agora com as propriedades de `apex`, `bootclasspath_fragment`, `systemserverclasspath_fragment` e `apex_key`. Ele inclui também as ferramentas de host que as regras r1 chamam pelo caminho. São as de `apex/builder.go`, `java/hiddenapi_modular.go`, `java/classpath_fragment.go` e `java/platform_compat_config.go`. O caso sintético de [check_recipe.py](../../tests/fixtures/aosp-profile/colab/check_recipe.py) verifica essas arestas.

As duas execuções independentes produziram os mesmos números. A saída está em `target/differential/aet-030-closure-audit/`, com `SHA256SUMS`. [Registros](../../tasks/evidencias/030-binder-system-server.tsv)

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
| Contêiner `com.android.extservices` | C | Ver a correção da variante abaixo. Requer 7 projetos novos |
| Contêiner `com.android.adservices`, com AdServicesApk, javalib e JNI de TFLite e HPKE | C | Mesmos 7 projetos novos |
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

A seleção anterior de `ExtServices-tplus` diverge do produto r1. `ExtServices-sminus` depende de `AdServices-core`, e por isso o fechamento dessa variante alcança os mesmos sete projetos de AdServices.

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

## Incompatibilidades AOSP × Google

| Eixo | Resultado | Tipo |
| --- | --- | --- |
| API dos módulos | Todo membro das APIs r1 (public, system, module-lib, system-server) existe nas javalib Google 352090000, por nome e aridade. Os tipos não foram comparados | Medição |
| Referências da plataforma ao módulo Permission | 54 referências de `framework.jar`, `services.jar`, demais jars do BCP e javalib de outros APEX. Todas dentro da API r1 | Medição |
| Referências da plataforma ao módulo AdServices | 23 referências. 6 estão fora da API r1, todas de `android.ext.adservices.jar` do ExtServices Google para membros ocultos de `SandboxedSdkContext`, `SdkSandboxManager` e `SdkSandboxSystemServiceRegistry`. Com AdServices e ExtServices montados juntos das mesmas fontes r1, o par é coerente. Misturar ExtServices Google e AdServices r1 cria esse risco | Medição e inferência |
| Membros com flag `sdk` fora da API r1 | Permission 307 e AdServices 746. Depois de excluir sobrecargas comuns, sobram 122 e 72, quase todos lambdas sintéticos, classes jarjar e constantes. Não indicam superfície nova, mas não foram resolvidos um a um | Medição e inferência |
| Flags aconfig | 28 flags nos dois APEX, todos READ_ONLY. Nenhuma divergência de estado contra a release `ap3a` do r1 | Medição |
| IDs de recursos | Das 7.825 constantes internas não nulas do `framework.jar` Google, 7.805 coincidem com o `framework-res` r1. As 16 restantes são aliases de cores públicas em staging e aparecem também no controle Google × Google, que teve 17 | Medição |
| Valores de recursos | Mesmos 13.827 nomes e mesmos 1.557 valores `config_*` padrão. Diferença: pseudolocales `en-rXA` e `ar-rXB`, só no build Google `userdebug` | Medição |
| Assinaturas | Contêineres, payloads e APKs internos Google têm chaves Google. O perfil usa autoridades locais por identidade. Nenhuma assinatura Google é reaproveitável nos APEX r1 | Fato |
| Proveniência | Base Google AE3A.240806.043, perfil r1 AP3A.240905.015.A2. A coerência medida acima vale para a superfície examinada, não para o comportamento | Fato |
| Classpath | `default_art_config.mk` r1 declara para Permission e AdServices as mesmas entradas de BCP e de classpath do SystemServer que os `classpaths/*.pb` Google. Ao ativar um APEX r1, as javalib Google nesse caminho saem, sem mistura | Leitura do fonte e medição |
| Hidden API | Os jars do BCP trazem flags embutidas pelo `hiddenapi` do build. As javalib r1 saem do `bootclasspath_fragment` com as flags r1 | Leitura do fonte |

## Fechamento de compilação

| Raiz | Módulos | Projetos | Ausentes no checkout de 316 projetos |
| --- | --- | --- | --- |
| `com.android.permission` | 976 | 146 | 0 |
| `com.android.extservices_tplus` | 844 | 154 | 0 |
| `com.android.extservices` (`sminus`) | 1.022 | 167 | 7 |
| `com.android.adservices` | 1.051 | 168 | 7 |

Os sete projetos são os mesmos nas duas raízes com ausência:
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

Os 13 ou 14 nomes não resolvidos são os mesmos da análise anterior:
- nomes que o próprio Soong cria;
- referências de visibilidade;
- `wear-sdk`, opcional.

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
| `mke2fs`, `e2fsdroid` e `sefcontext_compile` de Linux | Proposta: compilar no Mac as mesmas fontes r1 e usar o `apexer.py` r1 | Imagem ext4 com rótulos e `canned_fs_config` |

Nenhuma substituição altera o que o app observa. Cada uma é **hipótese dependente de prova** e precisa de um diferencial com a referência antes de virar suporte.

## Receita consolidada do Colab

É uma proposta de uma única sessão, com retomada por checkpoint. Reaproveita `build.sh`, `workspace.py` e `export.py`:
- marcadores por lote;
- três tentativas;
- baselines de lint;
- `candidate.json` com SHA-256;
- `resolved.xml` com as revisões.

| Lote | Conteúdo | Checkpoint |
| --- | --- | --- |
| 0 | Restaurar fontes e out, conferir as revisões. Sincronizar os 7 projetos da revisão r1 do manifesto e rodar a análise do Soong. Fazer o plano Ninja das três raízes APEX e de seus membros, com a recusa de regras de erro e de entradas sem regra. Exportar o número de ações por raiz | `plan/` com o plano e o inventário de ferramentas |
| 1 | `com.android.permission` | out incremental e `state/` |
| 2 | `com.android.extservices` (`sminus`) | Idem |
| 3 | `com.android.adservices` | Idem |
| 4 | Exportar, por APEX: APKs sem assinatura, javalib codificadas, JNI, protos, manifesto, `file_contexts`, `canned_fs_config`, `apex_build_info.pb` e o rsp `copy_commands`. Incluir o APEX com as chaves de teste do r1 só como referência estrutural, e ainda a proveniência das ferramentas | zip com SHA-256 e `inspect.json` |

O APEX com as chaves de teste do r1 nunca entra na sessão. As chaves de teste do r1 são públicas, e nenhuma chave local vai ao Colab. No Mac, a ordem é:
1. revisar e aprovar os SHA-256;
2. assinar os APKs internos com as autoridades existentes;
3. montar o payload;
4. aplicar o footer AVB com a chave de payload do módulo;
5. assinar o contêiner com a chave de contêiner do módulo.

**Decisão pendente — montagem do payload.**

| Opção | Como funciona | Custo |
| --- | --- | --- |
| (a), recomendada | `e2fsdroid` e `sefcontext_compile` compilados no Mac a partir das fontes r1, com o `apexer.py` r1 | Uma ida ao Colab |
| (b) | Payload sem assinatura gerado no Colab a partir dos APKs já assinados, enviados no meio da sessão | Uma pausa de sincronização na sessão. Se o runtime cair, é preciso voltar ao Colab |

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

- Variante do ExtServices. Recomendação: `sminus`, que é a do produto r1 e a da referência. Isso substitui o `ExtServices-tplus` aprovado.
- Montagem do payload: opção (a) ou (b).
- installd: binário original com capacidades da sessão ou IInstalld do Aether.
- Rota de GPU: A ou B.
- Forma do contrato de entrada.
- Valor de `ro.control_privapp_permissions` e conjunto de features declaradas pelo produto da sessão.
