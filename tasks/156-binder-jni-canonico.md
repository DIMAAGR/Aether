# AET-156 — Uma implementação canônica de JNI do framework por processo

**Estado:** fase 1 (investigação) em andamento, plano preliminar abaixo. Nenhuma implementação iniciada. Pós-M06, frente estrutural. Origem: [AET-153](153-mediaplayer-system-server.md). Decisão do mantenedor: [ADR 080](../docs/decisions/decisoes.md#adr-080--uma-implementação-canônica-de-jni-do-framework-por-processo).

## Pedido do mantenedor (18/12/2026)

- Nenhum processo mantém duas implementações de Binder e Parcel, nem quando as duas poderiam ser inicializadas ou os símbolos redirecionados.
- Consolidar numa única biblioteca canônica, de preferência com a identidade e a ABI que o Android espera.
- Separar o que do `libandroid_runtime` original se reutiliza inteiro, quais adaptações do Aether continuam necessárias e quais duplicações somem.
- Resultado: uma implementação, um único dono do estado JNI por processo e um único caminho de integração com o Binder do Aether.
- Não se limitar ao `MediaPlayer`: procurar duplicações iguais entre bibliotecas adaptadas e originais.
- Preservar contratos, isolamento, compatibilidade binária, QGK e Host Native First.
- Avançar em incrementos, com testes diferenciais e medidas de inicialização, memória e desempenho. Eliminar a origem arquitetural, não esconder o sintoma.

## Origem do problema (fatos e leitura de código)

- O `tests/fixtures/framework-probe/build-queue.sh` compila cópias de fontes do `libandroid_runtime` r1 em bibliotecas próprias. As adaptações são mecânicas:
  - retira `#include <android_runtime/AndroidRuntime.h>`;
  - troca `AndroidRuntime::getJNIEnv()` por `android::binderFrameworkEnv()` ou `android::frameworkEnv()`;
  - inclui os shims `jni_wrappers.h`, `register_binder.h` e `register_assets.h`.
- O `binderFrameworkEnv()` (`register_binder.cpp`) é `vm->GetEnv(..., JNI_VERSION_1_4)`. É o mesmo que o `AndroidRuntime::getJNIEnv()` original faz com `AndroidRuntime::mJavaVM`.
- **Causa histórica:** a VM hospedada não nasce de `AndroidRuntime::startVm`, e o `mJavaVM` ficava nulo. Desde o [ADR 039](../docs/decisions/decisoes.md#adr-039--controle-local-de-exposição-sonora-e-registro-jni-na-vm-da-sessão), o bootstrap associa a mesma VM ao símbolo exportado `_ZN7android14AndroidRuntime7mJavaVME` (`runtimeVm` em `register_audio_policy.cpp` e `register_thread_pool.cpp`). A razão da cópia deixou de existir.
- O `libandroid_runtime.so` fixado (92d438da…) exporta `AndroidRuntime::startReg`, `AndroidRuntime::javaCreateThreadEtc` e `AndroidRuntime::mJavaVM`. Os `register_android_*` estão ali também.
- **Sintoma demonstrado:** o `libmedia_jni` liga `parcelForJavaObject` à cópia original, de offsets nulos, e o SystemServer aborta (AET-153). O inverso também existe: código do Aether liga às próprias cópias e o JNI original às originais. São dois estados de `BinderProxy`, `JavaBBinder`, `DeathRecipientList` e `Parcel` no mesmo processo.

## Inventário (18/12, `llvm-nm -D --defined-only` contra o `libandroid_runtime` fixado)

### Cópias exportadas que coexistem com o original no mesmo processo

| Biblioteca do Aether | Processos | Símbolos sobrepostos | Conteúdo duplicado |
|---|---|---:|---|
| `libaether_system_server_binder_pool.so` · `_binder.so` · `libaether_activity_binder_pool.so` · `libaether_visual_worker.so` · `libaether_visual_server.so` · `libaether_framework_binder.so` | SystemServer, instalador, app, provas | 39–40 | `android_util_Binder`, `android_os_Parcel`, `android_os_SystemClock`, `android_os_SystemProperties`, `android_util_Log`, `android_util_EventLog`, `android_os_ServiceManager`. Inclui `JavaBBinder`, `DeathRecipientList`, `javaObjectForIBinder`, `ibinderForJavaObject`, `parcelForJavaObject`, `createJavaParcelObject` e as contagens do `Debug` |
| `libaether_framework_queue.so` | SystemServer e provas (o app já registra o `MessageQueue` original) | 41 | `android_os_MessageQueue` (`NativeMessageQueue`) |
| `libaether_framework_asset_manager.so` · `libaether_framework_assets.so` | SystemServer, app, provas | 13 · 4 | `android_util_AssetManager`, `ApkAssets`, `StringBlock`, `XmlBlock`, `OverlayConfig`, `android_os_Trace`, `gAssetManagerOffsets` |
| `libaether_classloader.so` | provas | 1 | `ClassLoaderFactory` |

### Cópias de ligação interna (`.inc`) cujo original também está carregado

O `nm` não as vê. Levantadas pela leitura de `tests/fixtures/system-server/build-native.sh`:

| Fonte copiada | Original carregado | Risco |
|---|---|---|
| `android_os_Debug.cpp` (meminfo e process) | `libandroid_runtime` | Dois registros de natives de `android.os.Debug` |
| `android_util_FileObserver.cpp` | `libandroid_runtime` | Estado do observador |
| `hwui` `Properties.cpp`, `MemoryPolicy.cpp` e `android_graphics_HardwareRenderer.cpp` (`hwui-policy-*.inc`) | `libhwui` | Estado estático de propriedades do HWUI em duas cópias |

### Substitutos cujo original não é carregado (sem dono duplo, mas fork do upstream)

- `libandroid_servers`: `com_android_server_SystemServer.cpp`, `PowerManagerService`, `PowerStatsService`, `BatteryStatsService` (rails), `OomConnection` e `LowMemDetector`.
- `libalarm_jni`: `AlarmManagerService`, com a adaptação comportamental do `timerfd` para `CAP_WAKE_ALARM`.

Ficam para um incremento posterior, depois dos duplicados reais.

### Ainda por levantar (fase 1)

- [ ] Registros de natives Java por classe e por biblioteca, em execução: nenhum método pode ter dois donos.
- [ ] Dependências e custo de carga do `libandroid_runtime` nas provas que hoje não o carregam (`binder`, `dispatch`, `queue`, `asset-manager`). São casos da M03 e da baseline M00: não podem ser enfraquecidos sem ADR.
- [ ] Natives do `startReg` que o perfil não pode registrar (classes ausentes, efeitos na carga) e o custo dele, comparado ao registro seletivo atual.
- [ ] Outras bibliotecas adaptadas com original carregado, fora do `framework-probe` e do `system-server`.

## Plano preliminar (fase 2, a completar antes de implementar)

**Alvo:** o `libandroid_runtime` original é o único dono dos natives e do estado JNI do framework em cada processo hospedado. A biblioteca do Aether vira uma integração sem fontes copiadas, com três papéis:

1. Associar a única VM ao `AndroidRuntime::mJavaVM`, recusando outra VM (já é o ADR 039).
2. Chamar os `register_android_*` originais na ordem do `gRegJNI` r1, ou o próprio `startReg`, conforme a medida.
3. `androidSetCreateThreadFunc(AndroidRuntime::javaCreateThreadEtc)` e `ProcessState::self()->startThreadPool()`, como o Zygote faz.

O caminho do Binder do Aether continua um só: `libbinder` original sobre a UAPI mediada.

| Incremento | Conteúdo | Medidas e controles |
|---|---|---|
| I0 | Instrumento: verificador de dono único, estático (símbolos e natives por biblioteca) e dinâmico (registro por classe). Linha de base. | Abertura do SystemServer (StartServices), abertura do Counter, `phys_footprint` dos workers, microbenchmark de transação Binder, cliques |
| I1 | Binder, Parcel, Log, SystemClock, SystemProperties, EventLog e ServiceManager pelo original. As fontes copiadas saem do build. | Suítes M03–M06 de Binder, matriz da AET-148, auditorias, fixture `media` e sessão com o gatilho de carregador (AET-153) |
| I2 | MessageQueue pelo original também no SystemServer | Idem |
| I3 | AssetManager, ApkAssets, StringBlock, XmlBlock, OverlayConfig e Trace pelo original | Recursos e temas nas suítes M05/M06 |
| I4 | ClassLoaderFactory, Debug e FileObserver; política do HWUI pelo `libhwui` | Idem, e memória do HWUI |
| I5 | Provas M03 sem cópia: carregar o original ou retirar a prova por ADR | Baseline M00 |
| I6 | Substitutos de `libandroid_servers` e `libalarm_jni`: avaliar o original com `JNI_OnLoad`. Adaptações de comportamento viram contrato da camada Linux, não patch de fonte | Diferenciais de alarme e energia |

**Reversão:** cada incremento troca uma lista de registro e remove fontes do build. A reversão é o commit anterior, em nova sessão.

**Fora de escopo:** reprodução de mídia (ADR 071) e JNI de mídia no perfil do app (AET-153 P6, depois desta tarefa).

## Subtarefas

- [x] Inventário inicial de cópias exportadas e de ligação interna (18/12).
- [ ] Concluir a fase 1 (itens "ainda por levantar").
- [ ] Plano final com matriz de validação e medidas.
- [ ] I0 a I6.
