# AET-187 — Compatibilidade com o ecossistema Google

**Estado** · Em andamento · marco M07.5, definido pelo mantenedor em 23/12/2026. Pedido do mantenedor em 22/12/2026.

**Relacionadas** · [AET-182](182-configuracoes-android.md), [ADR 092](../docs/decisions/decisoes.md), [quadro](README.md).

## Prova ao vivo do `DynamiteModule` com opt-in ADR 104 em lab isolado (0.23.13+171)

**25/12/2026 · `run-20261225-135539.lmu9dGCa` · `activity-a4ea3e741a7ba83b34c69234fec62abb` · `HOME` descartável (`target/launchers.noindex/lab-microg-171`, removido; pessoal confirmado em `desativado (padrão)`).**

- Com `com.google.android.gms` (`252432038`), `com.android.vending` (`85222538`), `GsfProxy.apk` e `com.uptodown` (`7.50`, `MANAGE_EXTERNAL_STORAGE` permitido só no lab) e ADR 104 ativado exclusivamente no lab:
  - `IDynamiteLoader` carregou de `com.google.android.gms/base.apk` (`IDynamite loader version = 2`), resolvendo `measurement.dynamite:186` e `providerinstaller.dynamite:1`.
  - `GmsDynamiteLoaderImpl: createModuleContext for com.google.android.gms.providerinstaller.dynamite at version 1`.
  - `DynamiteContextFactory: Created and cached a new DynamiteContext` e `ClassLoader: 33052283` para `com.google.android.gms.providerinstaller.dynamite-com.uptodown`.
  - `first_frame_ms=185.21 ms`, `147` quadros Metal, `rc=0`, zero `Failed to open APK`, zero `failed to add asset path`, zero `Invalid GmsCore APK`, zero `neighbors:`, zero `unknown node=`, zero `FATAL`/`SIGABRT`.
- Observações residuais registradas: `GoogleApiManager: gi4 ... SERVICE_VERSION_UPDATE_REQUIRED` (versão do microG vs expectativa do cliente), `ur4 ... requires feature (get_storage_info_api, 1)`, `Failed to find provider info for com.google.android.gms.chimera` (esperado sem Chimera), `ServerSocket.bind ENOTSUP` (sem listen). `node=4294967306` foi identificado como `NOTIFICATION_NODE` (`INotificationManager` `143/144/145`, fora do `package`).

## Emenda ao ADR 104, Binder entre apps, QGK, Self-Check visual e auditoria 4/16 KiB (0.22.15+154)

**24/12/2026 · 0.22.15+154 · macOS 27.0 ARM64 (M3 8 GB) · keystore.**

### Implementações em 0.22.15+154

- **Emenda ao ADR 104 aprovada (24/12/2026):** `may_report_google_signature` ([microg.rs](../src/subsystems/android/package/microg.rs)) passou a incluir exclusivamente o **microG Companion** oficial (`com.android.vending`, signatário fixado `9bd06727e62796c0130eb6dab39b73157451582cbd138e86c468acc395d14165`). Mantidos todos os limites: desligado por padrão, aviso explícito no CLI e no Aether Settings, certificado real em instalação/atualização/`CHECK_SIGNATURES`/permissões de assinatura, sem falsificar certificação/Play Integrity. Controle negativo em [others.rs](../src/subsystems/android/package/authority/others.rs) garante que `com.android.vending` falso nunca recebe assinatura Google.
- **Visibilidade genérica de pacotes sem launcher e `<uses-library>` em vizinhos ([visual/neighbors.rs](../src/core/app/activity/visual/neighbors.rs)):** `.aet` cuja única incompatibilidade é `"launcher MAIN/LAUNCHER habilitado ausente"` (ex.: `com.android.vending`) passa a ser exposto apenas como metadado somente-leitura (`has_runtime=false`; `reach()` continua recusando ativação). Substituídas `foreign`/`offered`/`offered_provider` (`libraries = None`) por variantes `*_with_libraries`, eliminando a queda fatal `GoogleApiHandler: UnsupportedOperationException: another app: Java shared-library resolution missing` em `com.uptodown` e `me.zhanghai.android.files`.
- **Ciclo de vida QGK por pressão de memória ([authority/neighbors.rs](../src/subsystems/android/activity/authority/neighbors.rs)):** `leave_when_unused` consulta `PressureLevel::current()` via `leave_when_unused_at(now, pressure)`. Sob `Warning`/`Critical`, sessões background já atendidas e ociosas encerram imediatamente (`State::Destroyed`) em vez de aguardar `LINGER` (5 s); serviços vinculados ou leases de provedores ativos mantêm a sessão viva mesmo sob `Critical`.
- **Higiene de `stderr` em vizinho detached ([visual/neighbors.rs](../src/core/app/activity/visual/neighbors.rs)):** `open_without_window` passou a sempre redirecionar `stderr` para `Stdio::null()` (mantendo `--trace` para os arquivos estruturados em `target/differential/activity-*/`). Antes, com `-l`, o pipe de `stderr` do chamador ficava preso até o encerramento do vizinho (até ~63 s).

### Validação visual do Self-Check (lab isolado, ADR 104 ON só no lab)

Evidências: [selfcheck-top-0.22.15.png](evidencias/187/selfcheck-top-0.22.15.png) e [selfcheck-bottom-0.22.15.png](evidencias/187/selfcheck-bottom-0.22.15.png) (`activity-a6624bc2e039abc64a105254384670d3`, zero `unknown node`/`unanswered`/`NameNotFoundException`, `permissionmgr code=3` e `deviceidle code=17` respondidos). `HOME` pessoal mantido em `desativado (padrão)`.

| Item do Self-Check | Resultado visual em `0.22.15+154` (lab) |
| --- | --- |
| `System spoofs signature` | `[x]` (ADR 104 opt-in ativo somente no lab) |
| `microG Services installed` | `[x]` (`com.google.android.gms` v0.3.19.252432) |
| `microG Services has correct signature` | `[x]` |
| `microG Companion / Play Store installed` | `[x]` (`com.android.vending` v0.3.19.52225, metadado `.aet`) |
| `microG Companion / Play Store has correct signature` | `[x]` (emenda ao ADR 104 aprovada) |
| `microG Services Framework installed` | `[ ]` (honestamente desmarcado — `GsfProxy.apk` é v1-only, recusado pelo ADR 029) |
| Permissões de runtime (`LOCATION`, `STORAGE`, `GET_ACCOUNTS`, `POST_NOTIFICATIONS`, `READ_PHONE_STATE`, `RECEIVE_SMS`, `SYSTEM_ALERT_WINDOW`) | `[ ]` (nenhuma concedida automaticamente) |
| `Battery optimizations ignored` | `[x]` (`REQUEST_IGNORE_BATTERY_OPTIMIZATIONS allow` via CLI) |

Observações reais dos logs: `SelfCheckPerms` registrou `NullPointerException` não fatal capturada em `CrossProfileApps.canInteractAcrossProfiles()` (serviço `crossprofileapps` ausente); apps consumidores (`activity-9f3959cf177c04d9904103b01cffb153`) ainda registram `ResourcesManager: failed to add asset path` para o `base.apk` remoto do `gms`.

### Comunicação real entre apps via Binder e QGK

- Em `activity-6a60702551adaa8c4c853f4aa0f8a89d` (`background-session com.google.android.gms`, sem janela), `com.uptodown` enviou `_ANH` (`VISIT`, `1598115400`) e `_ANB` (`BIND`, `1598115394`) pelo Binder diretamente ao `gms`, disparando os processos auxiliares `15304` e `15305`.
- `44,5 ms` após o encerramento de `com.uptodown` (`33052371 ms` → `33052416 ms`), sob `PressureLevel::Warning`, o QGK encerrou automaticamente a sessão ociosa do `gms`.

### Microbenchmarks (`bench_microg_02215.py` · [bench-0.22.15.json](evidencias/187/bench-0.22.15.json))

Execução `run-20261224-225624.CBkEWXum` (`0.22.15+154`, `Normal -> Normal`, `Warning` durante `background-session`; **antes** da correção de `stderr` em `open_without_window`). Todos os 5 installs e todas as execuções terminaram com `rc=0` nos apps de medição e zero quedas `GoogleApiHandler`.

| Métrica | `n` | Mediana | p95 | Amostras individuais |
| --- | ---: | ---: | ---: | --- |
| Abertura sem microG (`me.zhanghai.android.files`) | 3 | **8162,79 ms** | 8955,35 ms | `[8955.35, 8162.79, 8029.56]` |
| 1º Binder sem microG | 3 | **160,692 ms** | 162,299 ms | `[160.692, 162.299, 160.166]` |
| Abertura com microG parado (*cold*) | 3 | **76758,19 ms** | 76773,19 ms | `[75972.31, 76773.19, 76758.19]` |
| 1º Binder com microG parado | 3 | **160,991 ms** | 165,590 ms | `[160.991, 160.21, 165.59]` |
| Abertura com microG quente (*warm*) | 3 | **75407,06 ms** | 76697,53 ms | `[11738.66 (True→False), 75407.06 (False→False), 76697.53 (False→False)]` |
| 1º Binder com microG quente | 3 | **160,659 ms** | 162,185 ms | `[162.185, 158.471, 160.659]` |
| Inicialização sequencial (2 apps) | 2 | **154127,369 ms** | 155875,588 ms | `[155875.588, 152379.149]` (`rcs=0,3`) |
| Inicialização paralela (2 apps) | 2 | **78478,081 ms** | 78653,441 ms | `[78302.722, 78653.441]` (`rcs=0,3`) |

- **Diagnóstico da cauda de ~76 s no *cold*:** `com.google.android.gms` (`activity-1f65abc581927679368cf5ceafaafefa`, `activity-4fcf2f3a41fe75ccded9d8475aae2d04`) concluiu `finishAttachApplication` (`activity code=26`) em ~3,8 s, mas como `me.zhanghai.android.files` (`--hold 3`) fechou antes de enviar `_ANB`, `attended` permaneceu `false` e o `gms` aguardou `ARRIVAL = 60 s` (62,7–63,3 s totais). Como `open_without_window` herdava `stderr` com `-l` (corrigido após a medição), `subprocess.run(capture_output=True)` esperava o `gms` fechar. No `warm[0]`, com `gms` já vivo, a abertura caiu para **11,74 s** (`6,5×` menor que *cold*); depois o QGK encerrou o `gms` sob `Warning`, tornando `warm[1..2]` *cold*.
- **Reutilização entre 2 consumidores (`gms_bg_pid=15266`):** `com.uptodown` reutilizou o `gms` existente (`18536,78 ms`, `frames=20`, `fb=243,523 ms`, `alive_after_uptodown=15266`, `activity-9f3959cf177c04d9904103b01cffb153`). Sob `Warning`, o `gms` encerrou após o Uptodown, então `me.zhanghai.android.files` abriu uma nova sessão (`80916,28 ms`, `rc=0`, `fb=190,729 ms`, `alive_after_files=None`, `activity-667c1ec6e60bd98eda923215028f0ade`).
- **RAM e CPU em repouso do `background-session com.google.android.gms` (`pid=14323`, `Warning`):** CPU ociosa **34,67%** (8–11 s, finalizando inicialização) → **0,0%** (15–18 s, ocioso).

| Processo | PID | RSS | `phys_footprint` | Peak | Dirty | Swapped |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `aether` (autoridade) | 14323 | 158 096 KB | 111,2 M | 506,1 M | 108,9 M | 2 384 K |
| `aether` (ART worker) | 14333 | 291 808 KB | 342,7 M | 342,7 M | 178,0 M | 164,7 M |
| `servicemanager` | 14329 | 12 624 KB | 11,5 M | 15,7 M | 3 489 K | 8 256 K |
| `check-policy` | 14328 | 3 792 KB | 4,5 M | 5,2 M | 3 520 K | 1 152 K |
| `installd` | 14332 | 6 496 KB | 1,8 M | 1,9 M | 480 K | 1 424 K |
| `vold` | 14331 | 5 424 KB | 1,8 M | 1,8 M | 464 K | 1 408 K |

### Investigação do relato do Uptodown ("já dei permissão mas ele acha que tá sem")

- **Causa confirmada:** `~/Library/Application Support/Aether/Applications/com.uptodown.aet/permissions-v1` (gravado às `23:11:20.688`) já possui `MANAGE_EXTERNAL_STORAGE allow` e `WRITE_EXTERNAL_STORAGE allow`. A execução `activity-a57457e34a050249220ead10b0cfbbc8` (`23:10:31–23:11:48`, `seq[1]` de `bench_microg_02215.py`) rodou em `LAB_HOME` sem essa permissão; ao clicar em **"Abrir Ajustes"**, o `Aether Settings.app` gravou no `HOME` pessoal, não no `LAB_HOME`, e o retorno à janela do lab repetiu o diálogo.
- **Prova no `HOME` pessoal (`run-20261224-231855.p2j4HRIT`, `activity-f803e0f3a9059216a4f84743a3525369`):** `4 de runtime permitidas pelo usuário`, **73 quadros apresentados**, `RC=0`, **zero** prompts de ajustes ou `startActivity` para `MANAGE_APP_ALL_FILES_ACCESS_PERMISSION`.

### Auditoria histórica de memória de páginas 4 KiB / 16 KiB (`ba975b80^..41815c0d`, sem alterar implementação)

- Diff inspecionado (9 arquivos, `+309/-58` linhas): `WriterLease::Inode` (`F_OFD_SETLK` 1 B, zero mapeamento fora de WAL), `Reservation::make_executable` (`RW -> RX` + `sys_icache_invalidate`, W^X preservado, inativo em ELFs 16 KiB), `package_non_executable_image` (scan linear só em miss de `executable_segment`), `Receiver` (`RECEIVER_BYTES = 992 KiB` = 62 páginas de 16 KiB, `BROKER_SLOTS = 32`, alinhado a `BINDER_VM_SIZE` do AOSP; `publish` varre até 62 páginas chamando `mincore` no máximo 1× por página), `MAX_PARCEL = 256 KiB` com prefixo `u32` (+2 B/msg).
- Comparação direta com [024-native-probe-memory.txt](evidencias/024-native-probe-memory.txt) (mesmo `probe.apk`, SHA-256 `f919a1b7...`, M3 macOS 27.0 26A428):
  - M00 debug histórico: RSS `2 736 128 B` (`2,61 MiB`), peak footprint `1 294 744 B` (`1,23 MiB`).
  - `0.22.15+154` debug (`run-20261224-232050.KTj0TjmC`): RSS `11 878 400 B` (`11,33 MiB`), peak footprint `2 343 416 B` (`2,23 MiB`).
  - `0.22.15+154` release (`run-20261224-232050.AZPw7PI7`): RSS `7 766 016 B` (`7,41 MiB`), peak footprint `1 950 176 B` (`1,86 MiB`), `49 152 B` mapeados (3 × 16 KiB, W^X íntegro, 0 regiões residuais, `real 0.02 s`).
- **Conclusão:** nenhuma regressão do carregador de páginas 4/16 KiB foi encontrada. O aumento de RSS/footprint no `probe.apk` vem do crescimento do binário monolítico `aether` (`42,3 MB` debug / `11,4 MB` release), não dos caminhos de `mmap`, WAL ou Binder (nenhum alocado por `aether probe`).

### Suíte completa `0.22.15+154`

- `run-20261224-232449.RdtFiVOu`: `cargo build --release --features keystore` (`aether 0.22.15 (build 154)`) + `cargo test --features keystore --all-targets --no-fail-fast -- --test-threads=2` (**1364 aprovados, 0 falhas, 20 ignorados**: `1255` lib + `107` bins/int + `2` isolados) + dashboard (**55 aprovados, 0 falhas, 3 ignorados**) + Settings (**15 aprovados, 0 falhas**) = **1434 aprovados, 0 falhas, 23 ignorados**.
- Limpeza autorizada: 71 pastas antigas de `target/differential/activity-*` removidas (fora da retenção), mantendo 24 pastas recentes/referenciadas.

## Contratos Android 15, otimização de bateria e Companion (0.22.14+153)

**24/12/2026 · 0.22.14+153 · macOS ARM64 · keystore.**

### Fase 1 — Auditoria (evidência `/tmp/aether-microg-152.log` e `activity-cf71264dd529e9f8b6c5aaadbdfb8860`)

- `permissionmgr` (`node=4294967320`) `code=3`: `IPermissionManager.getPermissionInfo(String, String, int)` (AIDL Android 15). Sem ele, todas as 10 verificações de `SelfCheckPerms` lançavam `PackageManager$NameNotFoundException`.
- `IActivityManager` (`node=1`) `code=228`: `getHistoricalProcessExitReasons(String, int, int, int) -> ParceledListSlice`.
- `IActivityManager` (`node=1`) `code=258` (oneway): `frozenBinderTransactionDetected(int, int, int, int) -> void`.
- `deviceidle` `code=16/17`: `IDeviceIdleController.isPowerSaveWhitelistApp*` (antes fixado em `0`).
- `device_profile` (`Cursor ... was null` em `companion-2.stderr`): `ProfileProvider` (`java_hash` soma `-405827239`) executa antes de `SettingsProvider` (`-1442221245`), ambos com `initOrder=0` no processo padrão, reproduzindo a ordem de `ComponentResolverBase.queryProviders` do AOSP. A exceção é capturada como aviso não fatal em `ProfileManager.ensureInitialized`.
- `SelfCheck` (`com.google.android.gms-252432038.apk`, `classes5.dex`): `System spoofs signature` retorna `v1` (SHA-1 de `com.google.android.gms` == `38918a453d07199354f8b19af05ec6562ced5788`, igual ao SHA-1 de `GOOGLE_SIGNER_DER`), sem exigir `FAKE_PACKAGE_SIGNATURE` real. `microG Companion / Play Store installed` verifica `com.android.vending` + mesmo SHA-1. `microG Services Framework installed` verifica apenas `getPackageInfo("com.google.android.gsf", 0)`.

### Implementações em 0.22.14+153

- `IPermissionManager.getPermissionInfo` (`code=3`) em `grants.rs` + `PermissionInfo::write_to` em `parcel_info.rs` (layout exato de `PackageItemInfo` + `PermissionInfo` do Android 15 `framework.jar`) + `Permissions::definition`. Permissões desconhecidas (ex.: `FAKE_PACKAGE_SIGNATURE`) retornam `null` para gerar `NameNotFoundException` real.
- `IActivityManager` `code=228` (retorna `ParceledListSlice` vazio `[1, 0]` somente para o próprio pacote e `userId=0`) e `code=258` (oneway, valida 4 inteiros e registra diagnóstico compacto).
- Acesso especial por app `android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`: permissão `normal` (`0x0` em `framework-res.apk`) permanece concedida em `checkPermission`, enquanto a isenção em `deviceidle` (`code=16/17`) começa `false` e é persistida por app em `permissions-v1`, integrada ao `handoff.rs`, CLI (`aether permission`) e Aether Settings (**Otimização de bateria** → **Sem restrições** / **Otimizado**).
- Admissão restrita do microG Companion oficial (`com.android.vending`, `v0.3.19.52225`, SHA-256 `8d4cd000...fc82e`, signatário oficial `9bd06727...14165`): `is_official_microg_companion`, `reserved_install_package_for` e `PendingApp::from_inventory_for`. Outros `com.android.*` e qualquer outro signatário continuam recusados. O reporte de assinatura do ADR 104 continua estritamente limitado a `com.google.android.gms` até aprovação da proposta de emenda.
- `GsfProxy.apk` (`v0.1.0`, `targetSdk=23`, somente v1) permanece recusado (`somente v1, fora do perfil v2/v3`, `RC=3`). O GmsCore moderno já declara `com.google.android.gsf.gservices` e `com.google.settings`.
- Correções de testes pré-existentes da árvore `152`: `calculator_plan()` agora atualiza `bind.process_name`, e `private_leaf_after_launcher_never_inherits_launcher_overrides` confere que `android:process` em `<activity>` projeta `:other` (validado em `direct_activity`).

### Validação e evidências

- Testes unitários direcionados (`run-20261224-221344.qqyliH8C`): `permission_info_and_exit_reasons_follow_android_15_contracts` aprovado.
- Aether Settings (`run-20261224-221419.EuCgx7Qy`): `15 passed; 0 failed`.
- Build release `0.22.14+153` (`run-20261224-221420.Y0wRYo43`): `aether 0.22.14 (build 153)`, `aether-dashboard 0.22.14 (build 153)` e `Aether Settings.app`.
- Suíte completa `--features keystore` + dashboard (`run-20261224-221858.RWsbsECk`): `1254 passed; 0 failed; 20 ignored` na lib + `105 passed; 0 failed` nos binários/integrações (`2` execuções isoladas `1 passed`), dashboard `55 passed; 0 failed; 3 ignored`.
- `HOME` de laboratório isolado (removido após captura; `HOME` pessoal mantido em `desativado (padrão)`):
  - `run-20261224-221535.OEo3oVxg`: controle negativo `aether microg enable` sem `--accept-warning` saiu `2` e manteve `desativado (padrão)`.
  - `run-20261224-221554.x6jwhy77`: `GsfProxy.apk` recusado (`RC=3`, v1); `com.google.android.gms` instalado (`RC=0`); `com.android.vending` admitido em `.aet` (`RC=0`, `launcher: None` fiel a `WorkAppsActivity enabled=false`).
  - `run-20261224-221625.BSyIytiL`: `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` alternado `allow` → `deny` → `reset` (`null`); execução `com.google.android.gms` ADR 104 **OFF** (`activity-2ad16cbe9f5012d92e2f32e4c6d44757`, 20 quadros, `RC=0`, zero `unknown node`/`unanswered`/`NameNotFoundException`/`frozen binder`).
  - `run-20261224-221950.cvcxdX67`: `com.google.android.gms` ADR 104 **ON** + bateria `allow` somente no lab (`activity-2461759bffb5e34507f921850b38a5fb`, 16 quadros, `RC=0`, `authority.stderr` sem ocorrências); regressões `org.videolan.vlc` (`activity-864e002e0eca140624a7505d99d16e70`), `org.fossify.notes` (`activity-69e082a5424db7513a5f651f1aed3755`) e `com.uptodown` (`activity-e97085bae82f122f6147fdc2f8ecc6b4`) apresentaram quadros sem `FATAL`/`SIGABRT`. F-Droid não está instalado neste ambiente.

### Matriz atual do Self-Check e serviços

| Item do Self-Check | Estado real em `0.22.14+153` |
| --- | --- |
| `System spoofs signature` | Desligado por padrão (`[ ]`); com ADR 104 opt-in em lab, `GET_PACKAGE_INFO`/`HAS_SIGNING_CERTIFICATE` retornam `GOOGLE_SIGNER_DER` (SHA-1 `38918a45...`). Clique visual na tela Self-Check pendente. |
| `microG Services installed` | Verificado (`com.google.android.gms` instalado). |
| `microG Services has correct signature` | Mesmo contrato acima (ADR 104 opt-in). |
| `microG Companion / Play Store installed` | APK oficial `com.android.vending` admitido em `.aet`; reporte de assinatura Google para ele depende da proposta de emenda ao ADR 104. |
| `microG Services Framework installed` | Ausente (`GsfProxy.apk` é v1-only e recusado pelo perfil v2/v3). |
| `Battery optimizations ignored` | Contrato real implementado (padrão `false`, CLI + Settings + `deviceidle 16/17` + `handoff`). Clique visual pendente. |

**Serviços Android (Fase 4):** `AccountManager` local (`facades/accounts.rs`, AET-201) implementado com criptografia AES-GCM/Secure Enclave; `AlarmManager` de sessão e `Notifications` (macOS Notification Center) implementados; `ConnectivityManager` ativo (Ethernet/IPv4/TLS); `PowerManager`/`deviceidle` com wake locks lógicos e isenção real por app. `JobScheduler` retorna honestamente `RESULT_FAILURE` (jobs não persistem); `Google device registration` e `Cloud Messaging` (GCM/FCM) não verificados/ausentes sem login ou registro externo autorizado; `CrossProfileApps` e `legacy_permission` seguem ausentes.

## Navegação no processo da interface

**0.22.13+152.** macOS ARM64, keystore. O processo vem de BindApplication.
A fixture private_activity_uses_bound_process_without_changing_package_default
passou com o manifesto da calculadora em memória. 215436.WsirOVks teve 24
aprovados e 65 falhas ao preparar font_map (shm_open EPERM em tests.rs:201).
Dashboard 215506.Do7NP3K5, 55 aprovados e 3 ignorados. CLI e dashboard
215454.pYzQ9UvK e 215558.jisV6xJi compilados. 215609.Rwa8ta3q parou
no confinamento do servicemanager. Repetir o clique em Self-Check no Mac.
Sem confirmação real ou diferencial da transição.

24/12, 21h52 · 151, activity-8f67237234738b163f30764411d956ed.
Preference.performClick → startActivity → node 2 code 1, -7 permission
denied. O manifesto (aapt2 36.1.0, 215251.hS3Hh6aJ) declara SettingsActivity
e SelfCheckFragment$AsActivity em :ui. O parcel não identifica no log a classe
clicada. A autoridade atualiza bind.process_name no lançamento, mas direct_activity
compara o componente com o processo padrão de ApplicationInfo. Passar o nome
do processo vinculado na resolução explícita e implícita. Preservar o padrão
do pacote para componentes sem processo explícito. Validar a Activity privada
no processo correto e recusar outro UID, processo padrão e processo irmão.
Sem nova preferência ou alteração da política de acesso entre processos.

## Exclusão por inode do WAL

**Prova real, 24/12 às 21h47 · 0.22.12+151.** QuickCore efêmero, microG
252432038, `activity-9aeb918b62aec0b352e65316f35639c1`. Em
`activity-probe.stderr` e `companion-2.stderr`, uma admissão WAL de 32768
bytes por processo, sem recusa nem SQLITE_IOERR_SHMMAP. SurfaceFlinger
apresentou 19 quadros e retirou a camada com died=false. A captura do
mantenedor confirma microG Settings. O companion ainda registrou cursor
nulo para device_profile. Sem código de saída capturado. Self-Check,
contas, registro, mensagens e persistência não foram validados.

24/12, 20h40 · Execução 150, `activity-77db449ff6c58e76f4c50954fb827a8d`.
Companion admitido (32768), UI recusada quatro vezes em writer (-16).
No volume privado do app, separar escritores por inode, manter um escritor
por índice até a última região e serializar truncamentos inclusive por alias.
Usar um arquivo local sem identidade Android para locks OFD, evitando fechar
uma segunda descrição do banco e liberar locks POSIX. Preservar SystemServer,
W^X, limites e autorização. Testar bancos distintos simultâneos, mesmo inode,
truncamento por descritor e por abertura, liberação e novo mapeamento.
Não habilitar escrita simultânea no mesmo índice. Sem ajuste no Settings.
Reverter o lote inteiro se houver perda de exclusão. Comparação com aparelho
e execução real do APK ficam separadas da fixture local.

**Build 151, prova local.** macOS 27.0 ARM64, Rust 1.100.1, keystore.
O diretório CE contém um arquivo privado de coordenação sem identidade
Android, oculto da listagem. Uma descrição independente mantém o lock OFD
de um byte por inode até a última região. Uma colisão de bytes recusa a
concorrência. As rotas de set_len obtêm a mesma exclusão, inclusive após
rename. A aquisição adiciona trabalho às mudanças de tamanho no volume do
app. Custo ainda não medido. A política do SystemServer não mudou.
Fixture app_wal_index com dois conjuntos de descritores independentes,
bancos simultâneos, mesmo inode recusado, tentativa de abrir o arquivo
interno, rename, O_TRUNC, ftruncate e retomada após unmap. 53 testes
aprovados em 204322.OoIFbNp3 e novamente com controles adicionais em
204410.tNcLEuhf. Dashboard 204429.JY3yXjTH, 55 aprovados, 3 ignorados.
O controle é interno ao host. Não equivale a uma prova diferencial.

## SQLite WAL entre processos do mesmo aplicativo

24/12, 20h35 · Build 149, QuickCore efêmero, microG 252432038,
`activity-c73006d80bb7e220fc35181d9156b621`. A UI chegou a
ExposureDatabase.isEmpty. SQLite registrou 5386 com errno 9 em mmap do
índice. O aviso de cursor de perfil nulo no companion continua em aberto.
Instrumentar somente o modo de diagnóstico completo, sem expor caminhos
ou dados. Distinguir flags, escopo, arquivo, política e exclusão do escritor.
Reproduzir com duas tabelas do mesmo UID, arquivos distintos e liberação
da última região. Preservar a recusa de truncamento e os locks POSIX.
Não duplicar um descritor do banco para manter a exclusão após o unmap.
Sem alteração do contrato Android ou opção nova no Settings.

**0.22.11+150 · diagnóstico.** macOS 27.0 ARM64, Rust 1.100.1.
Na fixture app_wal_index, duas tabelas independentes abrem o mesmo
diretório CE. Com a primeira viva, o mapeamento de outro banco pela
segunda retorna -9. Com a primeira descartada, a segunda obtém a fonte.
O sinal `app-wal: rejected stage=writer errno=-16` identifica a recusa
na aquisição do escritor (que converte qualquer erro do host em EBUSY).
É uma reprodução local, não a causa confirmada no APK. A política não mudou.
Provas evidence-run de 24/12 em /private/tmp/aether-binder.3QbmYW/logs:
203725.cYwMbFic (19 aprovados), 203814.xKFgLOj8 (mesma fixture com trace),
203823.I8viTl53 (dashboard 55 aprovados, 3 ignorados).
Repetir com `run --ephemeral -l --regime quickcore` sem descarte
e consultar app-wal em activity-probe.stderr e companion-2.stderr.

## Provedor do mesmo APK em outro processo

24/12, 20h19 · No build 148, a tela de configurações do microG em
`:ui` não achou a autoridade `com.google.android.gms.microg.settings`.
O manifesto (aapt2, linha 2157) atribui SettingsProvider ao processo padrão.
O cursor nulo para exposureNotification interrompe MainSettingsActivity.
Resolver a autoridade pelo manifesto, UID e pacote da sessão, iniciar o
processo por Companions e notificar o solicitante quando o Binder real
for publicado. Conferir espera, reutilização, chamada alheia, morte e
ausência. Manter provedores externos e perfis de usuário separados.
Sem configuração nova. Referência: ActivityThread.acquireProvider e
notifyContentProviderPublishStatus, ContentProviderHelper e AET-200.

**0.22.10+149, correção do encaminhamento entre processos.** Em macOS 27.0,
Rust 1.100.1, a fixture `sibling_provider_waits_for_publication_and_forgets_dead_handles`
resolve um alias privado do pacote, rejeita outro UID e outro usuário, observa
o pedido pendente, a publicação, a reutilização e a morte antes e depois da
publicação. A conexão dura a sessão, sem concessão entre pacotes. Não há
nova opção no Settings. O processo da Activity recebe os provedores que
lhe pertencem. O teste usa a captura sem mapa de fontes, sem modificar a
exigência de memória compartilhada dos casos anteriores.

Provas de 24/12 na pasta de evidências abaixo: Rto1VnMj (12/12 dirigidos),
2lEeogn4 (2/2 dashboard), Ph6XeRfa e 1WbdnBSp (release CLI e dashboard).
O APK efêmero em dX32g5Eu parou com saída 3 na sandbox do servicemanager
antes de iniciar a Activity. Pendente repetir no Mac fora do executor e
observar o cursor real e a renderização. Sem prova diferencial nesta rodada.

## Transporte de Parcel no microG

**Publicação no receptor (24/12, 20h00).** O teste do mantenedor chegou
ao ioctl 29, BINDER_WRITE_READ (0xc0306201). A falha de publicação antecede a
desconexão. A mensagem não distingue falta de extensão contígua, mapeamento
ou erro de escrita. Reproduzir a fragmentação com um vizinho ativo, separar
os 32 identificadores do broker das páginas mapeadas em Receiver e conferir
liberação fora de ordem, reservas simultâneas, mapeamento e falta de espaço.
Manter os limites de payload e do broker. Confirmar a hipótese no APK em
execução separada.

Build 148 (0.22.9, correção de alocação). A fixture de fragmentação falhou
com WouldBlock antes da correção (200354.8YaFsch0). Depois, 11/11 testes
dirigidos passaram (200543.9PChXAjy), incluindo 62 páginas e 32 slots.
Binder: 121 passaram, 8 falhas já observadas no controle, 2 ignorados.
Dashboard: 2/2 dirigidos. O teste do mantenedor avançou até a Activity.
O primeiro log não prova que havia fragmentação naquele processo.

Em 24/12/2026, a troca de comprimento de Parcel de u16 para u32 deixou
quatro testes de transporte lendo consultas de política como Parcel
(`run-20261224-194437.gT7OEor6`). Preservar o protocolo u16 de política,
conferir comprimento, conteúdo e fim de fluxo e validar a fronteira de 64 KiB,
o teto local de 256 KiB e o descarte de entradas truncadas. Validar Binder,
build release e execução do microG separadamente.

**Resultado parcial (24/12).** A consulta de política de `policy.rs` continua
com comprimento u16. A fixture lê esse cabeçalho, confere o tamanho esperado,
os bytes exatos e o fim do canal. O transporte de Parcel usa u32 little-endian
e recusa payloads acima de 256 KiB antes de escrever o prefixo ou alocar na
leitura. O teto é local. A prova de fronteira inclui 65.535, 65.536 e 65.537
bytes consecutivos, prefixo e corpo truncados, vazio e excesso.

Evidência local em `/private/tmp/aether-binder.3QbmYW/logs`, via evidence-run
com umask restaurada. IDs de 24/12/2026:

- `194814.XrVXZpbE` · oito testes dirigidos passaram, incluindo os quatro
  que retornavam InvalidData. Reproduzir com `cargo test --locked --features keystore --lib -- binder::context_transport::tests:: payload_framing_preserves_boundaries two_page_transport_checks_both_limits one_way_calls_are_bounded_by_space --test-threads=2`.
- `194707.c031LlhJ` · `cargo test --locked --features keystore --lib binder -- --test-threads=2` deu 120 aprovados, 8 falhas, 2 ignorados. Controle
  `194805.CXR4ZKgN` em `64ce4e87` com o Binder anterior: 119 aprovados,
  mesmas 8 falhas e 2 ignorados. Sete recusas de memória compartilhada e uma
  resposta sem região Settings. Repetir em host com suporte a essas operações.
- `194753.msPN1fts` · release com keystore compilada sobre a árvore local
  (inclui trabalho paralelo, versão 0.22.8+147). `194851.PO5pgZG2` · preflight
  0 para o APK 9538d04e…f32390, registro pendente. `194854.cUvrCqmX` ·
  QuickCore efêmero reconheceu SettingsActivity e preparou o UID. O host
  negou a sandbox de servicemanager antes da prontidão, saída 3. Repetir
  `aether run <apk> --ephemeral -l --no-evidence --hold 5 --regime quickcore`
  sem desativar a sandbox. A abertura do microG continua sem comprovação.

## Diagnóstico de syscall no VLC

Build 147, QuickCore, ao abrir a pasta de filmes. O worker registrou `openat`
(56), flags `0x80800`, recusadas em `open_inner`. O relatório reduziu o erro
a "syscall pendente". Mostrar o número e, para a recusa observada, a operação,
as flags e o motivo. Testar o texto copiado, a forma curta de clone, chamadas
desconhecidas e linhas malformadas sem publicar ponteiros, caminhos ou mensagens
livres. Preservar o primeiro erro e a reprovação fatal. A compatibilidade de
`O_NONBLOCK` e a reprodução com MKV são investigações separadas.

Em 24/12/2026, a mesma linha do VLC gerou `syscall pendente · openat (56) · flags fora do perfil (0x80800)` em `stack_trace` e no erro de supervisão. O teste cobre também `clone`, número desconhecido e número inválido. Na cópia isolada de `e0ab9f6e` com essa alteração, `cargo test --locked --offline --features keystore --lib activity::diagnostics::` passou 14/14 (`run-20261224-192718.12EzB27T`). Janela e cópia via macOS ainda sem prova integrada. Nenhum build distribuído.

## Versão de desenvolvimento 0.16.0+129

Em 24/12/2026, o mantenedor pediu a recomposição da sequência desde a tag
`v0.15.0-beta+119`. Pelo [ADR 078](../docs/decisions/decisoes.md#adr-078--versão-e-número-de-build-do-aether),
o MINOR avança pelas novas capacidades de comunicação entre apps, reprodução
de vídeo e rede. O marco continua aberto. O build 129 identifica a candidata
atual. Os números intermediários são uma reconstrução pelos dez resultados
do [diário](../docs/progress/engineering-log.md#performance-and-build-results),
sem reescrever os binários anteriores, que ainda informavam 119.

| Sequência | Commit | Resultado |
| --- | --- | --- |
| 120 | `2f99605c` | Segundo processo do mesmo app |
| 121 | `23cea9b2` | Ponte entre domínios Binder |
| 122 | `da3fbc36` | Serviço de outro app |
| 123 | `f68e4fb4` | Provedor de conteúdo entre apps |
| 124 | `bdc0c1a5` | Abertura do VLC e Material Files |
| 125 | `4a6b3578` | Consulta de pacotes e visibilidade de sessões |
| 126 | `099472bc` | Vídeo local no VLC |
| 127 | `4438a17b` | Janela na proporção do vídeo |
| 128 | `4d069a09` | Operações de arquivo no Material Files |
| 129 | `2f5fed03` | Rede, vídeo por HTTPS e tela de termos do Uptodown |

Os commits de documentação `1f84abee` e `1e1e661e` ficaram fora da conta.
Os ajustes `8e2b0d3b`, `0253461f` e `54a74e51` entraram no resultado
seguinte de cada um, sem evidência de candidata separada.

## Início

**23/12/2026.** Primeira parte do [levantamento](../docs/research/ecossistema-google.md) pronta, adiantada enquanto as provas do M07 esperavam a tela do Mac. Escolha do provedor proposta no [ADR 104](../docs/decisions/decisoes.md#adr-104--provedor-dos-serviços-google), sem decisão. Tarefas que não dependem dela: [AET-200](200-servicos-entre-apps.md) e [AET-201](201-contas-locais.md). A implementação não começou.

Nada desta campanha entra no M07 nem reduz os critérios dele. O marco próprio é o M07.5. O que couber melhor nos marcos M08 a M16 se decide na fase 2.

Ordem ao iniciar:

1. Levantamento técnico da seção 1, com fonte por afirmação.
2. Comparação dos três caminhos da seção 2 e ADR com a escolha.
3. Tarefas, dependências, riscos e critérios mensuráveis, conforme a seção 9.
4. Linha de base da seção 7 antes de qualquer serviço Google.
5. Implementação.

Limites já dados pelo mantenedor: sem falsificar certificação, identidade, assinatura ou integridade, com a única exceção da assinatura para o microG no [ADR 104](../docs/decisions/decisoes.md#adr-104--provedor-dos-serviços-google). Sem distribuir componente proprietário sem autorização. Sem contas pessoais em teste sem autorização explícita. Sem credencial, token ou dado privado nas evidências.

## Meta de aplicativos

**23/12/2026.** O mantenedor confirmou a meta: todos os apps do Google em Perfect, menos os que não fazem sentido no Mac. O [levantamento](../docs/research/ecossistema-google.md) tem 52 pacotes, 49 publicados. Ainda não há lista final. Um app que exija dispositivo certificado fica registrado com esse motivo, sem contorno.

| Fora da meta | Motivo | Decisão |
| --- | --- | --- |
| Carteira do Google (`com.google.android.apps.walletnfcrel`) | Pagamento por aproximação não faz sentido no Mac | Mantenedor, 23/12/2026 |

**Confirmada em 27/12/2026.** O mantenedor reafirmou: os apps do Google e os dez de fora do Google, mais de 50 ao todo, chegam a Perfect no M07.5, em paralelo com as tarefas do marco. O marco só fecha com as duas partes. Depois deles, os 15 que já têm o selo passam de novo pela bateria, para ver se continuam em Perfect. A janela inicial 16:9 da [AET-197](197-janela-que-cresce.md) muda o layout deles.

- [ ] Lista final dos apps do Google, com os que ficam fora e o motivo.
- [ ] Apps do Google e os dez de fora em Perfect.
- [ ] Os 15 anteriores reconferidos na build de encerramento: Fossify Calculator, CalcYou, Unitto, OpenCalculator, Converter NOW, McSweepy, Calculator++, Clock You, Fossify Clock, Fossify Calendar, Markor, Fossify Gallery, Fossify Notes, Fossify File Manager e VLC.

Outro app só entra nesta tabela com o motivo escrito e a concordância do mantenedor.

**Dez apps de fora do Google, 23/12/2026.** Escolhidos a pedido do mantenedor. A versão é a sugerida pela fonte nesse dia. Nenhum deles está em Perfect. Os estados anteriores estão no [catálogo](154-catalogo-de-compatibilidade.md).

| App | Pacote | Fonte e versão | Por que ajuda |
| --- | --- | --- | --- |
| VLC | org.videolan.vlc | F-Droid 3.7.2 | Segundo processo e provedor exportado |
| Material Files | me.zhanghai.android.files | F-Droid 1.7.5 | Provedor exportado com permissão |
| AntennaPod | de.danoeh.antennapod | F-Droid 3.13.0 | Verificação de links e mídia em segundo plano |
| NewPipe | org.schabi.newpipe | F-Droid 0.29.3 | Rede e vídeo sem serviços do Google |
| AnkiDroid | com.ichi2.anki | F-Droid, laboratório | Em 28/12: criar cartão e baralho, prévia, estudar, navegador, estatísticas, configurações e reabrir com os dados. Falta importar, exportar, cópia de segurança, tema, mídia e o provedor usado por outros apps |
| Thunderbird | net.thunderbird.android | F-Droid 26.1, laboratório | Em 28/12: abre, boas-vindas, tela de conta e importação. O resto depende de uma conta de e-mail |
| Saber | com.adilhanney.saber | F-Droid 1.37.1, laboratório | Flutter. Em 28/12: criar, desenhar, salvar e reabrir uma nota. Falta exportar, importar, tema e idioma |
| Wikipedia | org.wikipedia | Play Store, laboratório | WebView e links. Em 28/12: artigo, busca, abas, menus, idiomas, configurações e tamanho da janela funcionam, e o artigo salvo abre sem rede. Falta compartilhar, que pede a janela na frente |
| F-Droid | org.fdroid.fdroid | F-Droid, código 2000053 | Instala e consulta outros apps |
| Signal | org.thoughtcrime.securesms | site oficial 8.39.5 | Funciona com e sem o Play Services |

### Primeiros apps de fora do Google · 23/12/2026

VLC 3.7.2 e Material Files 1.7.5 abrem e montam a primeira tela. Nenhum dos dois está em Perfect: o Mac estava bloqueado, então ninguém viu as janelas nem tocou nelas.

| O que parava | Contrato do Android | Correção |
| --- | --- | --- |
| VLC: `libmediandk.so` ausente | Biblioteca pública do NDK | Entra na lista, sem carga antecipada |
| VLC: `dup3` da saída padrão e `writev` em pipe | Descritores 1 e 2 são comuns | O app pode trocar e copiar os dois |
| VLC: escrevia no próprio log sem parar | liblog fala com o logd, não com a saída de erro | `/dev/socket/logdw` recebe os registros e o Aether os escreve na saída original |
| VLC: `pselect6` | Mesma espera do `ppoll` | Implementado sobre ela, sem máscara de sinais |
| Material Files: programa entre as bibliotecas | O linker ignora `PT_INTERP` em `dlopen` | Aceito. Nenhum programa do app é executado |
| Material Files: `android.ext.adservices` opcional | Biblioteca opcional pode faltar | Tratada como ausente, pois não há AdServices |
| Material Files: `com.google.android.gms.version` | Metadado resolve o recurso | Lido do `resources.arsc` quando há um valor só |
| Material Files: consulta à Play Store e a provedor do Google | Pacote ausente devolve nulo com qualquer flag | Respondido como ausente. Provedor da plataforma continua recusado |
| Os dois: `getMyMemoryState` e `setRenderThread` | Estado do processo que pergunta | Respondidos. A prioridade da thread fica com o macOS |
| Os dois: Mac bloqueado | O macOS não apresenta quadro algum | A janela e a sessão esperam o usuário em vez de fechar em 60 s |

- Contratos lidos no código do AOSP android-15.0.0_r1. Não houve comparação com o Android de referência.
- `resolveContentProvider` ainda responde ausente quando o provedor é de outro app instalado. Fica para a consulta de outros pacotes, na AET-200.
- Material Files registra `Permission denied` em `/storage/emulated/0`. É o esperado sem a permissão concedida.
- Ícones: o leitor agora desenha degradê linear e radial, contorno, rotação e camada em PNG. Os launchers dos dois apps mostram o ícone certo. Degradê em varredura e camada em WebP continuam no ícone padrão.
- Suíte: 1276 aprovados, 0 falhas, 20 ignorados. Clippy sem avisos.
- Falta: ver as janelas, usar os apps e passar a bateria de cada um.

**VLC toca vídeo, 23/12/2026.** Com `teste.mp4`, de 20 s, na pasta de vídeos: a lista mostra a miniatura, o toque abre o tocador e a imagem aparece com as cores certas. Pausar mantém o mesmo quadro, tocar na barra leva ao ponto escolhido, retomar continua e o fim volta à lista com a marca de visto. Conferido por fotos da janela, sem falha fatal nos logs. Ainda não está em Perfect.

| O que parava | Correção |
| --- | --- |
| Volume, foco de áudio e rotas | Respondidos por `facades/audio.rs`, com pilha de foco e volume por fluxo |
| Sessão de mídia e `media_router` | Sessão atendida. O roteador responde como serviço ausente |
| Pacote `android` e assinatura da plataforma | Consulta respondida com os dados do framework instalado |
| Janela base translúcida | Aceita quando o app declara a opacidade |
| `getWindowId`, barras do sistema, orientação, transição | Respondidos. O pedido de orientação é guardado e ainda não gira a janela |
| `fadvise64`, `readv`, `preadv`, `poll` de arquivo e `isatty` | Implementados. O caso `resource_file_parts` é equivalente ao Android de referência nos 35 passos |

- **Sem som.** A saída de áudio é do [M08](173-reproducao-audio.md): o AudioTrack nativo não inicia.
- 24/12/2026: voltar, travar a orientação, redimensionar com o vídeo tocando, legenda, faixas, velocidade e informações do vídeo conferidos por fotos. A posição e a legenda voltam ao reabrir.
- Queda corrigida: ao sair do vídeo, a tela que já fechou ainda mandava a descrição da tarefa e recebia uma exceção. O r1 ignora o pedido. `getDisplayId`, `overridePendingTransition`, `willActivityBeVisible` e `getCallingActivity` seguem agora a mesma regra.
- Biblioteca: com a pasta marcada nas configurações, a varredura encontra vídeos, artista, álbum e faixas com os nomes certos.
- Música abre o tocador e fica em 0:00. Sem saída de áudio o relógio dela não anda. Depende do M08.
- Falta: listas e a apresentação inicial com escolha de pastas.

**Tela cheia e formato da janela, pedido do mantenedor em 24/12/2026.** A tela cheia do app vira a tela cheia do Mac, e a janela toma o formato do vídeo que está tocando. Um app que só tem um vídeo no meio da página não mexe na janela.

- **Formato, implementado em 24/12/2026.** Condição: o app escondeu as barras e tem uma imagem no centro da janela, em superfície própria. O compositor mede o que não é preto e só aceita proporção de vídeo, repetida em cinco leituras. Nenhum nome de pacote entra na regra.
- A janela guarda a área que tinha, volta ao tamanho dela quando o vídeo sai e respeita o tamanho que o usuário escolher no meio. Conferido com o VLC por fotos nos três casos.
- Controles em teste unitário: página, jogo que ocupa a janela, cartela de título e filme com faixas pretas dentro do vídeo. Falta conferir com apps reais que têm vídeo em página.
- A sessão de mídia ficou fora da regra: o formato da imagem já separa os casos.
- **Tela cheia.** O VLC não pede tela cheia: no Android o vídeo já abre assim, e o botão de girar só trava a orientação (pede 7, retrato). A janela aceita o botão verde e, agora, ⌃⌘F. O atalho ainda não foi exercitado em sessão real.
- Pendente: app que pede paisagem com a janela já aberta e esconde as barras entra na tela cheia do Mac. Validar com o NewPipe, que tem esse botão.
- Suíte: 1293 aprovados, 0 falhas, 20 ignorados. A prova `frame_reader.c` falhava desde o build 111, por um controle abaixo do limite novo. O controle usa agora o primeiro tamanho que não cabe.
- Suíte: 1290 aprovados, 0 falhas, 20 ignorados. Clippy sem avisos.
- A comparação com o Android corrigiu dois erros antes do commit: `readv` em descritor fechado devolve `EBADF`, e `TIOCGWINSZ` em arquivo devolve `EACCES`, não `ENOTTY`.

**Régua, 23/12/2026.** Pedido do mantenedor: o que funciona na imagem de emulador com Google Play deve funcionar no Aether. Cada app do Google é comparado com essa imagem. O que falhar também nela não conta como defeito do Aether. A imagem é feita e assinada pelo Google. O que o Google aceita fora dela é questão aberta, a investigar sem falsificar certificação.

**Provedor, 23/12/2026.** O mantenedor escolheu o microG, na versão mais recente, dentro do pacote completo. A Play Store entra só se a distribuição for permitida. A variação do GrapheneOS fica para o futuro. A assinatura do Google para o microG é uma opção desligada por padrão, com aviso grande no Aether Settings. Limites no [ADR 104](../docs/decisions/decisoes.md#adr-104--provedor-dos-serviços-google).

**Nome, 23/12/2026.** O núcleo de segurança do Aether se chamará **Aether Zephyr**. O escopo dele ainda não está definido.

### Material Files · 24/12/2026

Usado por fotos, com o acesso a todos os arquivos concedido pela CLI. Funcionam: lista, menus, criar pasta e arquivo com digitação, renomear, compactar em zip, entrar no zip, apagar, gaveta e configurações. Os arquivos foram conferidos no disco do Mac. Um texto vai para o aplicativo padrão do Mac.

| Achado | Contrato r1 | O que mudou |
| --- | --- | --- |
| Sessão às vezes morria ao abrir, com `Message too long` | Nenhum: era do hospedeiro | O macOS desconta do limite de envio o que o outro lado ainda não leu. Um descritor enviado nessa hora parecia grande demais. O envio agora espera, como o dos bytes. Valia para qualquer app |
| `Process.getThreadPriority` sem implementação encerrava threads | JNI de `android.os.Process` | Biblioteca do runtime registra as chamadas públicas de prioridade, de UID e GID por nome e de tempo de CPU |
| Serviço de operações caía ao pedir `WifiManager` | O gerenciador só existe com `android.hardware.wifi` | O perfil declara o rádio e o serviço `wifi` responde desligado: sem rede, sem busca e sem banda. As travas pedem `WAKE_LOCK` |
| `queryIntentServices` com `MATCH_DEFAULT_ONLY` recusado | A opção compara filtros, e um serviço nomeado não tem o que comparar | Aceita só para o serviço nomeado |
| `onRectangleOnScreenRequested` desconhecido a cada letra | Só avisa a ampliação de acessibilidade | Aceito sem efeito |

- Limite: `WifiManager` não reflete o Wi-Fi do Mac. A rede do app vem de `connectivity`. `ACCESS_WIFI_STATE` não é conferida nas consultas.
- Conferidos depois: copiar uma pasta com subpasta, extrair, busca, menu de ordenação, propriedades e redimensionamento.
- O app consultava como pacote um nome de pasta e recebia uma exceção. Pacote ausente agora devolve nulo também em `getApplicationInfo` e nos componentes, como no `ComputerEngine`.
- A tela do servidor FTP encerrava o processo: `getifaddrs` abre um netlink `SOCK_RAW`, que o kernel deixava pendente. Agora recebe a mesma recusa do `SOCK_DGRAM`. O servidor não inicia, porque a sessão não tem rede.
- Conferidos em 27/12/2026, na `0.23.56+214`: mover (arquivo no destino com o mesmo tamanho e a mesma data), ordenar por tamanho e inverter, modo escuro, e as duas escolhas guardadas ao reabrir.
- "Night mode" derrubava o app: `PopupWindow` com foco usa o tipo 1000, e só o 1002 era aceito. Os três tipos de painel do `PopupWindow` agora seguem a mesma regra, com gravidade central. A ordem entre dois painéis abertos é a de abertura, e não a do r1.
- "Share" não fazia nada: o app junta as próprias telas ao pedido, em `EXTRA_INITIAL_INTENTS`, e a leitura inteira era recusada. O pedido agora é aceito. A folha do Mac não mostra essas telas extras.
- Falta para Perfect: ver a folha de compartilhar e a escolha de idioma com a janela em foco, o servidor FTP, que depende de [escutar conexões](204-rede-dos-apps.md), e uma bateria completa em uma só versão.

### AntennaPod · 27/12/2026

Não abria: a tela de abertura dele não desenha nada, e a seguinte ficava esperando. [Correção](199-menu-em-tela-cheia.md#tela-sem-desenho-e-fechamento-com-pergunta-aberta-02355213) na `0.23.57+215`, três aberturas em três. Só a primeira tela foi vista. Falta tudo o que importa no app: assinar, listar, baixar, tocar e tocar em segundo plano.

**Varredura de 28/12/2026, `0.23.66+224`, laboratório.** Busca, assinatura, episódios, notas, downloads de 70 e 91 MB, fila, caixa de entrada, estatísticas, configurações, tema guardado, exclusão e reprodutor com o tempo andando. Entraram 13 bibliotecas originais do Android, entre elas `libaudioeffect_jni.so`, sem a qual o app fechava ao tocar. Falta para Perfect: som ([AET-173](173-reproducao-audio.md), M08), tela translúcida sobre a anterior e segundo plano.

### F-Droid e NewPipe · 28/12/2026

`0.23.66+224`, laboratório.

- **F-Droid 2.0.3.** Índice, busca, página, instalação, "My apps", repositórios e configurações. [Evidência](evidencias/205/README.md#f-droid-de-ponta-a-ponta-28122026). Falta: "Open", atualizar, desinstalar, tema, idioma e clique real no Aether Installer.
- **NewPipe 0.29.3.** Abas, busca, página do vídeo com comentários, menu, downloads, configurações e "sobre". O app fechava ao abrir um vídeo porque `getPackageInfo("android", GET_PERMISSIONS)` era recusado. Agora rótulo, descrição, grupo, permissão de segundo plano e restrições vão como no r1. `knownCerts`, campo oculto, não vai. Falta: vídeo e som (M08), baixar um vídeo, tela cheia, popup.
- A conferir no Android de referência: "voltar" com o menu lateral do NewPipe aberto fecha o app aqui.

**Dependência descoberta, 24/12/2026: a sessão não tem rede IP.** Um app com `INTERNET` recebe `EAFNOSUPPORT` ao abrir um soquete. A rede está no M11, na [AET-176](176-catalogos-rede.md). Sem ela não chegam a Perfect o NewPipe, o AntennaPod, o Thunderbird, a Wikipedia, o F-Droid, o Signal, o login e os apps do Google, nem o microG registra o aparelho. AnkiDroid e Saber têm uso local e podem avançar antes. Antecipar a rede para o M07.5 depende do mantenedor.
- Suíte: 1295 aprovados, 0 falhas, 20 ignorados.

## Critérios da fase de planejamento

Os critérios da implementação entram com as tarefas criadas nesta fase.

- [ ] Levantamento da seção 1, com fonte por afirmação.
- [ ] ADR com a comparação dos três caminhos e a escolha.
- [ ] Tarefas oficiais com dependências, riscos e critérios mensuráveis.
- [ ] Linha de base medida antes de qualquer serviço Google.

## Pedido do mantenedor, na íntegra

Após a conclusão integral do M07, quero iniciar uma campanha estratégica de compatibilidade com o ecossistema Google no Aether.

O objetivo de longo prazo é executar os aplicativos Android oficiais do Google e oferecer compatibilidade com os contratos do Google Play Services utilizados por aplicativos de terceiros, preservando a arquitetura QGK, o QuickCore e a execução nativa sobre o macOS.

Não interrompa nem reduza os critérios de conclusão do M07 para antecipar essa campanha.

### 1. Investigação e planejamento

Antes de implementar qualquer coisa, investigue profundamente:

- Google Mobile Services (GMS).
- Google Play Services (GmsCore).
- Google Services Framework (GSF).
- Google Play Store.
- Google Account Manager e AccountManager.
- microG e seus componentes.
- Firebase Cloud Messaging.
- Google Identity Services.
- Google Maps SDK.
- Fused Location Provider.
- Google Play Billing.
- Google Play Games Services.
- Google Cast.
- ML Kit.
- Google Play Integrity.
- Atualização e carregamento de módulos Dynamite.
- Dependências de WebView, Cronet e Chromium.
- Dependências de Binder, ContentProviders, permissões, processos, serviços e armazenamento.
- Dependências de hardware, certificação e serviços remotos.

Consulte documentação oficial, código AOSP, projetos open source relevantes e evidências técnicas verificáveis.

Separe claramente o que pode ser implementado localmente, o que exige infraestrutura externa, o que depende de licenciamento e o que exige certificação oficial.

### 2. Estratégias de implementação

Avalie tecnicamente três caminhos:

1. Execução dos componentes originais do Google quando legalmente autorizada.
2. Compatibilidade através do microG como provedor opcional.
3. Implementação de contratos compatíveis diretamente em Rust, quando tecnicamente viável e justificável.

Considere uma composição híbrida quando apresentar benefícios mensuráveis.

Não assuma antecipadamente que uma dessas alternativas é a melhor. Compare cobertura, manutenção, desempenho, memória, segurança, privacidade e compatibilidade.

Não implemente falsificação de certificação, identidade, assinaturas, resultados de integridade ou mecanismos para contornar verificações de segurança.

Não distribua componentes proprietários sem autorização.

### 3. Integração com o QGK

Essa campanha deve servir também como uma prova real da arquitetura QGK em larga escala.

Investigue e implemente, quando aplicável:

- Ativação de capacidades sob demanda.
- Compartilhamento de serviços entre aplicativos.
- Uma única instância por ambiente quando o contrato permitir.
- Concessões independentes por consumidor.
- Inicialização concorrente sem duplicação de trabalho.
- Cancelamento individual de solicitações.
- Recuperação após falhas.
- Revogação de capacidades.
- Controle de gerações.
- Liberação de recursos ociosos.
- Execução direta após o acoplamento.
- Isolamento de dados, contas, permissões e sessões.
- Ausência de processos adicionais desnecessários.

Um aplicativo que não utiliza serviços Google não deve pagar o custo de inicialização dessa infraestrutura.

Um aplicativo que utiliza apenas uma capacidade Google não deve provocar automaticamente a inicialização de todos os demais serviços, salvo dependência real demonstrada.

Não crie um segundo SystemServer monolítico dentro do Aether.

Preserve o QuickCore como autoridade de composição, admissão e supervisão.

### 4. Aplicativos oficiais Google

Crie uma matriz de compatibilidade específica para o ecossistema Google.

Comece pela seguinte lista, investigando também outros aplicativos oficiais disponíveis no Android.

#### Grupo A — Aplicativos básicos

- Google Calculator
- Google Clock
- Google Calendar
- Google Contacts
- Google Keep
- Files by Google
- Google Tasks
- Google Translate
- Google Authenticator
- Gboard

#### Grupo B — Produtividade e armazenamento

- Gmail
- Google Drive
- Google Docs
- Google Sheets
- Google Slides
- Google Photos
- Google One
- Google Classroom
- Google Chat
- Google News

#### Grupo C — Multimídia

- YouTube
- YouTube Music
- YouTube Studio
- YouTube Kids
- Google TV
- Google Play Books
- Google Arts & Culture

#### Grupo D — Navegação e localização

- Google Maps
- Google Maps Go
- Google Earth
- Waze
- Google Street View, quando aplicável

#### Grupo E — Navegação web e inteligência artificial

- Google Chrome
- Google Search
- Gemini
- Google Lens
- Google Assistant, quando disponível
- NotebookLM

#### Grupo F — Comunicação e dispositivos

- Google Meet
- Google Messages
- Google Phone
- Google Home
- Google Find Hub
- Google Fit
- Fitbit
- Android Auto

#### Grupo G — Infraestrutura e serviços

- Google Play Services
- Google Services Framework
- Google Play Store
- Google Play Games
- Google Wallet
- Android System WebView

Verifique disponibilidade, manutenção e existência atual de cada aplicativo antes de incluí-lo definitivamente.

Classifique separadamente funcionalidades que dependem de hardware ausente, telefonia, NFC, certificação, DRM ou infraestrutura proprietária.

A lista não é um limite. O objetivo é construir um inventário abrangente dos aplicativos Android oficiais do Google.

### 5. Compatibilidade por contrato

Não desenvolva soluções específicas para fazer um único APK funcionar.

Cada aplicativo deve ser utilizado como instrumento para descobrir contratos Android ausentes ou incompletos.

Para cada incompatibilidade:

1. Identifique a causa raiz.
2. Identifique o contrato Android ou Google envolvido.
3. Determine o proprietário correto da implementação.
4. Investigue o comportamento de referência.
5. Implemente uma solução reutilizável.
6. Crie fixtures independentes.
7. Valide controles positivos e negativos.
8. Verifique quais outros aplicativos foram beneficiados.
9. Atualize a matriz de compatibilidade.

Não utilize condições por nome de pacote para mascarar incompatibilidades.

Não considere um aplicativo compatível apenas porque abriu sua primeira Activity.

### 6. Aether Settings

Integre as capacidades administrativas aplicáveis ao Aether Settings.

Investigue a necessidade de uma seção Google Services contendo:

- Provedor de serviços.
- Ativação e desativação.
- Gerenciamento de contas.
- Aplicativos autorizados.
- Sincronização.
- Notificações push.
- Localização.
- Armazenamento e cache.
- Serviços em execução.
- Consumo de recursos.
- Diagnóstico de compatibilidade.
- Capacidades disponíveis e indisponíveis.
- Remoção de contas e dados.

Toda configuração deve possuir equivalência na CLI e utilizar o mesmo Core.

Não duplique regras de negócio na interface.

### 7. Desempenho e compartilhamento

Estabeleça uma linha de base antes de introduzir os serviços Google.

Meça:

- Inicialização fria e quente.
- Tempo até o primeiro quadro.
- Latência de entrada p50, p95 e p99.
- Memória privada e compartilhada.
- Consumo incremental por aplicativo.
- CPU em repouso.
- Quantidade de processos e threads.
- Tráfego IPC.
- Tempo de ativação de cada serviço.
- Tempo de recuperação após falhas.
- Recursos mantidos após o encerramento.

Execute cenários com 1, 2, 5 e 10 aplicativos simultâneos, conforme a capacidade do equipamento.

Compare cenários com serviços Google ausentes, disponíveis, ativados e compartilhados.

Demonstre com evidências que o compartilhamento realmente ocorre.

Não aceite regressões silenciosas nos aplicativos que independem do ecossistema Google.

Considere permanentemente as limitações do MacBook M3 com 8 GB de RAM.

### 8. Segurança e privacidade

Preserve:

- Isolamento entre aplicativos.
- Autorização explícita.
- Proteção de credenciais.
- Integridade dos componentes.
- Separação entre contas.
- Permissões por consumidor.
- Revogação de acesso.
- Proteção dos dados persistentes.
- W^X e restrições do hospedeiro.

Não utilize minhas contas pessoais para testes sem autorização explícita.

Não registre credenciais, tokens ou informações privadas nas evidências.

### 9. Roadmap e organização

Investigue a criação de uma campanha transversal iniciada após o M07, provisoriamente chamada Google Ecosystem Compatibility.

Avalie se deve existir um marco intermediário M07.5 ou se as entregas devem ser distribuídas entre M08 e M16, respeitando o ADR 092 e evitando duplicação de responsabilidades.

Antes da implementação:

- Revise todo o roadmap existente.
- Identifique tarefas já planejadas que atendem ao ecossistema Google.
- Crie as tarefas oficiais ausentes.
- Defina dependências e ordem de implementação.
- Atualize ADRs quando necessário.
- Atualize o grafo de dependências.
- Atualize a matriz de riscos.
- Defina critérios de aceite mensuráveis.
- Organize aplicativos por complexidade e dependências compartilhadas.

Priorize contratos que desbloqueiem o maior número de aplicativos, incluindo aplicativos de terceiros.

Não transforme a compatibilidade integral com todos os aplicativos Google em um bloqueio artificial para os demais marcos.

### 10. Execução obrigatória

Siga integralmente o AGENTS.md, RULES.md e os ADRs vigentes.

É OBRIGATÓRIO utilizar RTK e Context Mode MCP durante toda a campanha, inclusive em subagentes e após compactações.

- ctx_resume ao iniciar ou retomar.
- ctx_search antes de investigações por leitura direta.
- ctx_execute e ctx_batch para processamento de grandes volumes.
- RTK em todos os comandos compatíveis.
- evidence-run para builds, testes, auditorias e benchmarks.
- Auditoria de utilização das ferramentas ao concluir cada lote.

Se alguma dessas ferramentas falhar, investigue e restabeleça seu funcionamento antes de prosseguir com as operações dependentes.

Respeite as cinco fases da campanha:

1. Investigação profunda.
2. Planejamento integral.
3. Implementação integral.
4. Validação em lote.
5. Consolidação e continuidade.

Não execute uma bateria completa a cada pequena alteração.

Não enfraqueça testes existentes.

Preserve a rastreabilidade das evidências, o versionamento por build e a continuidade entre sessões.

### Objetivo final

Quero que o Aether seja capaz de executar aplicativos Android que dependem do ecossistema Google mantendo sua própria arquitetura, independência do Android tradicional, baixo consumo de recursos e integração nativa com o macOS.

A compatibilidade com aplicativos Google deve ampliar a compatibilidade geral do Aether.

O Google Services deve ser uma infraestrutura opcional, modular, compartilhável, mensurável e orientada à demanda, respeitando os contratos reais e os limites de segurança de cada serviço.

Comece pelo levantamento técnico e pelo planejamento completo. Não presuma compatibilidade sem evidências e não abandone os objetivos arquiteturais do Aether para fazer um aplicativo específico funcionar.

## Progresso de 24/12/2026 (0.21.0+136 a 0.22.7+146)

- **Política ADR 104 concluída em código (`0.21.0+136`, `0.21.1+137`, `0.22.1+140`, `0.22.7+146`):**
  - `src/subsystems/android/package/microg.rs` fixa o certificado oficial do microG GmsCore (`com.google.android.gms`, SHA-256 `9bd06727e62796c0130eb6dab39b73157451582cbd138e86c468acc395d14165`) e o certificado público X.509 DER do Google Play Services (`GOOGLE_SIGNER_DER`, 1095 bytes, `sha256_hex == f0fd6c5b410f25cb25c3b53346c8972fae30f8ee7411df910480ad6b2d60db83`, validado por teste unitário).
  - Desligada por padrão (`fail-closed`); ativável apenas mediante aviso obrigatório do ADR 104 via `aether microg enable --accept-warning` ou cartão **Privacidade e Segurança** no Aether Settings (`keyEquivalent = ""`).
  - Conectada em `PackageAuthority` (`authority.rs` e `authority/others.rs`) exclusivamente para consultas somente-leitura (`GET_PACKAGE_INFO` com `GET_SIGNATURES`/`GET_SIGNING_CERTIFICATES`, `GET_INSTALLED_PACKAGES`, e `HAS_SIGNING_CERTIFICATE` / `HAS_UID_SIGNING_CERTIFICATE` para `kind == 0` DER e `kind == 1` SHA-256) quando o alvo é o microG oficial verificado. `CHECK_SIGNATURES`, `CHECK_UID_SIGNATURES`, instalação, atualização e permissões por assinatura usam sempre o certificado real.
  - Evidências `0.22.7+146`: `package` sem `keystore` (`run-20261224-171508.aPEgZucb`, 119 passed), `package` com `keystore` (`run-20261224-171534.bYBzwoWF`), suíte completa `keystore` (`run-20261224-171035.02LeNIZn`, 1343 passed, 0 failed, 20 ignored), release `aether 0.22.7 (build 146)` (`run-20261224-171616.GY8cOh9e`) e dashboard (`run-20261224-171734.v2uHUk75`, 55 passed).
- **Diagnóstico medido no APK oficial do microG GmsCore (`v0.3.19.252432`, SHA-256 `9538d04e...fe2390`):**
  - `aether doctor` e `aether install --preflight` identificaram exatamente **2 bloqueios estruturais** antes da admissão do APK oficial:
    1. **Cinco `.so` de 4 KiB em `lib/arm64-v8a/`** (`libc++_shared.so`, `libconscrypt_gmscore_jni.so`, `libcronet.102.0.5005.125.so`, `libimage_processing_util_jni.so`, `libmapbox-gl.so` — sendo que `libconscrypt_gmscore_jni.so`, `libcronet`, e `libmapbox-gl.so` têm segmentos `R-X` e `RW-` dividindo a mesma página física de 16 KiB, inviável sob W^X no Apple Silicon; apenas `libopencv_java4.so` está alinhada a 16 KiB). Nenhuma das 5 é necessária para `SettingsActivity`, `AccountAuthenticator` ou login Google (são bibliotecas opcionais de Mapbox/Cronet/Conscrypt/CameraX).
    2. **Processo nomeado `com.google.android.gms.unstable`** (além de `:persistent` e `:ui`), recusado hoje como `"processo global"` por `catalog.rs:76`, `admission_check.rs:301` e `domain.rs:1562`.
  - **Próxima decisão arquitetural necessária (ADR):** definir (a) admissão de APKs com `.so` opcionais de 4 KiB mantendo recusa estrita W^X no `dlopen` em runtime (como Android 15 em kernels 16 KiB, sem enfraquecer `aether doctor`/`probe`/M00), ou build oficial do microG compilada com NDK r28c 16 KiB; e (b) isolamento de sub-processos `<package>.<subname>` sem `sharedUserId` (sem enfraquecer o bloqueio a processos de outros namespaces).

## Google Drive e Play Store (27/12/2026)

**Pedido do mantenedor.** Validar token e acesso autenticado com um app real do Google, e depois testar a Play Store original, só no laboratório.

**Google Drive da imagem do SDK** (`com.google.android.apps.docs` 2.24.187.0, extraído de `google_apis_ps16k`, fora do Git). Abre no QuickCore, no laboratório, sem conta. Para isso entraram:

- [x] `android:process=""` usa o processo padrão, como em `ComponentParseUtils.buildProcessName` do r1. Antes, o app era recusado.
- [x] `<property>` da aplicação, `getPropertyAsUser` e `queryProperty` ([properties.rs](../src/subsystems/android/package/authority/properties.rs)). Feitos pelo código do r1, sem comparação com o Android de referência. Limites: propriedade de componente continua sem resposta, e `queryProperty` não procura em outros apps.
- [x] Visibilidade do microG oficial para todos os apps, com a opção do [ADR 104](../docs/decisions/decisoes.md#adr-104--provedor-dos-serviços-google) ligada.

**Token não provado.** O Drive e o Gmail dessa imagem são assinados por uma chave de teste do Android (`1975b2f1…`), e não pela dos apps publicados. O microG não a reconhece e recusa a conta: `missing google package permission for ACCOUNT`. Essa recusa está certa e não foi contornada. A prova precisa do APK publicado.

**Play Store original.** A admissão no laboratório está pronta e testada sem o APK. Não há Play Store na imagem local.

**Open GApps não serve.** O pacote `arm64-11.0-super-20220215`, baixado pelo mantenedor, traz Play Store 29.2.15, Drive e Gmail. Os três foram remontados: o próprio arquivo de assinatura diz que havia assinaturas v2 e v3, e elas não estão mais lá. O `apksigner` recusa os três. Nada foi instalado e a exigência não foi afrouxada. É preciso o APK como o Google publicou.

**Correção, no mesmo dia.** O pacote não é todo inútil. 38 dos 106 APKs continuam íntegros, inclusive o Play Services, e os originais de Play Store, Drive e Gmail existem no repositório do projeto. [Levantamento](../docs/research/distribuicoes-gapps.md) · [AET-227](227-gapps-leitura.md) a [AET-233](233-gapps-outras-distribuicoes.md).

**Falta**

- [ ] Drive ou Gmail publicado: conta escolhida, token entregue e uma leitura autenticada, sem mudar nada na conta.
- [ ] Play Store original: instalar no lugar do Companion, abrir e registrar o que ela exige.
- [ ] Com o microG visível, o Drive passou dos 12 s para fechar e a janela encerrou por conta própria (`rc=3`), nas duas execuções. Causa não investigada.
- [ ] `ProviderInstaller` do microG não acha `libconscrypt_gmscore_jni.so` dentro do Drive.
