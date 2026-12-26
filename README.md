<!-- Aether Project -->
<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/aether-logo-dark.png">
  <img alt="aether" src="assets/brand/aether-logo-light.png" width="360">
</picture>

### Run Android apps on Apple Silicon Macs without a virtual machine.

*Between worlds. Beyond platforms.*

![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![Version](https://img.shields.io/badge/0.15.0-build%20119-2a1e5c?style=flat-square)
![Platform](https://img.shields.io/badge/macOS-Apple%20Silicon-black?style=flat-square&logo=apple)
![Rust](https://img.shields.io/badge/Rust-2024-orange?style=flat-square&logo=rust)
[![License](https://img.shields.io/badge/license-Apache--2.0-3321d6?style=flat-square)](LICENSE)

**[Download the Mac beta](https://github.com/DIMAAGR/Aether/releases/latest)** · [Requirements](#try-it) · [Tested apps](#app-compatibility)

[How it works](#how-it-works) · [QGK](#qgk-the-quickgate-model) · [Status](#status) · [Apps](#app-compatibility) · [Numbers](#numbers) · [Try it](#try-it) · [Roadmap](#roadmap) · [Docs](#documentation)

</div>

<br>

<img align="right" width="230" alt="Fossify Calculator, an unmodified third-party APK, open in a native macOS window titled Aether · Org.fossify.math" src="tasks/evidencias/118/calculator-b41-first.png">

Aether runs Android apps directly on macOS. It works the way Wine does for Windows programs: instead of booting Android inside a virtual machine, it gives the app the operating system it expects.

On Apple Silicon, Android apps and the Mac already share the ARM64 instruction set. The app's own machine code runs straight on the CPU, untranslated. Aether supplies everything around that code:

- the Linux system calls that Android's C library expects
- the original Android runtime (ART) and framework, hosted on macOS
- Binder, Android's IPC, and the system services apps talk to
- windows, input and Metal presentation that belong to the Mac

The screenshot shows [Fossify Calculator 1.4.0](tasks/149-confinamento-hospedado.md#build-41--calculadora), a third-party APK left unmodified, running in its own confined worker. In [build 42](tasks/149-confinamento-hospedado.md#build-42--roteiro-funcional-genérico) a scripted session typed 7 + 8 and got 15. A second session computed 9 × 8, and both results were in the app's SQLite history.

> [!IMPORTANT]
> Aether is experimental. QuickCore can attempt to open verified APKs outside the catalogue. It is not ready for arbitrary APKs or for daily use.

<br clear="right">

## How it works

```text
┌──────────────────────────────────────────────────────────┐
│  Android app · unmodified APK (DEX + native .so)         │
├──────────────────────────────────────────────────────────┤
│  Original Android · ART · framework · SystemServer       │  pinned upstream,
│                     Bionic · linker                      │  hashed and licensed
├──────────────────────────────────────────────────────────┤
│  Aether · Linux syscalls · Binder · ABI and TLS bridges  │  Rust + ARM64
│           admission · confinement · window authority     │  assembly
├──────────────────────────────────────────────────────────┤
│  macOS · Darwin · App Sandbox · AppKit · Metal           │
└──────────────────────────────────────────────────────────┘
          app instructions run directly on Apple Silicon
```

|  | Android Emulator | Aether |
| :--- | :--- | :--- |
| Guest kernel | Boots a full Android kernel | None. Aether answers Linux system calls itself |
| Machine | A virtual device | Ordinary macOS processes, one confined worker per app |
| ARM64 code | Runs inside the VM | Runs on the host CPU |
| Android runtime | Inside the guest | Hosted ART and framework from AOSP |
| Windows | One emulator window | One native window per app |

Aether does not reimplement Android. Wherever an original component can run on the host, Aether uses it, pinned to a verified hash. Aether's own code covers the gaps between Android and macOS, and every behaviour it adds is checked against a reference Android 15 device.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/architecture-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/architecture-light.svg">
  <img alt="Aether source architecture. The CLI enters through Interfaces. QuickCore composes guest Subsystems and uses Shared and macOS Platforms. Services is a conceptual QuickCore group. ARM64 worker bridges call Linux directly." src="assets/diagrams/architecture-light.svg" width="920">
</picture>

The code base has five areas. `core` (QuickCore) composes and supervises. `subsystems` hold the guest contracts: execution, Linux and Android. `platforms` hold the macOS backends. `interfaces` hold the CLI. `shared` holds what the others reuse. [Source rules](RULES.md) · [Architecture](docs/architecture/arquitetura.md) · [ADR 017](docs/decisions/decisoes.md#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore)

### Principles

- **Native execution first.** Adapt only where Android and the host actually differ.
- **Host native first.** Use the host's own capability when tests show it behaves the same. [ADR 018](docs/decisions/decisoes.md#adr-018--host-native-first--native-capability-reuse)
- **Upstream first.** Reuse original Android components over rewrites. [Provenance](docs/compatibility/proveniencia-upstream.md)
- **Resolve once, execute directly.** Validation and setup stay out of the hot path. This is QGK, described below.
- **Explicit ownership.** Every mapping, thread, grant and session has one owner and a defined end.
- **Evidence over assumptions.** A capability counts only after a reproducible test against the reference.

## QGK: the QuickGate model

QGK (QuickGate Kernel) is an architecture that Aether's author originally designed for **MagoOS**, an operating system built around a minimal core and capabilities loaded on demand. Aether is not a kernel. It is a user-space program on top of macOS. What it borrows from QGK is a discipline for handling capabilities, not kernel machinery.

The problem is concrete. Android expects dozens of services to be running: the package manager, storage, the window manager, audio and more. Starting all of them for every app is what makes an emulator heavy. QGK lets each app pay only for what it uses, and once something is ready, it makes the app call it with no middleman.

**The vocabulary.**

| Term | In Aether |
| :--- | :--- |
| **QuickCore** | The minimal core (`src/core`). It admits apps, composes sessions, grants access and supervises workers. It implements no capability itself. |
| **Gate** | One capability with an owner: the Binder domain, a storage volume, the display authority, installd, a GPU context. |
| **Consumer** | Whoever asks for a Gate, usually one app in a session. |
| **Generation** | One prepared instance of a Gate. When it is revoked, every grant from it dies with it, and the next request gets a new generation. |

**The lifecycle.** Each request moves through up to six stages. Fast paths skip the ones they don't need.

```text
 request
    │
 Gate IN ── resolve the capability, validate the request, register a cancellable demand
    │
  Await ─── wait for an observable readiness condition, with a deadline and cancellation
    │
 Couple ─── recheck identity, policy and generation, then hand this consumer a grant
    │
 Execute ── call the resolved function, descriptor or Binder proxy directly     ⟲ many times
    │
Gate OUT ── withdraw this consumer's grant; other consumers keep theirs
    │
  Free ──── the owner releases the resources once no grant or work remains
```

Everything before **Execute** runs once per grant. Execute itself adds nothing: no lookup, no router, no dynamic dispatch.

**In code, the stages are Rust types and ownership,** not a framework. The native loader is the smallest complete example (simplified from the runner):

```rust
let image  = ElfImage::parse(&bytes)?;                // Gate IN · validate the ELF
let entry  = image.find_function("probe")?;           // Gate IN · resolve once
let loaded = LoadedImage::load(&image, None)?;        // Couple  · map, protect, own
let value  = unsafe { loaded.call(&entry, args) }?;   // Execute · a direct call
loaded.release()?;                                    // Gate OUT + Free · consumes `loaded`
```

After `release(self)`, the compiler rejects any further use of `loaded`, at zero runtime cost. `Drop` covers early returns.

**With two apps, it works like this.** A and B ask for the same service in the same environment. The owner prepares it once and records two demands. If A gives up while B is still waiting, A leaves without cancelling B. If a result arrives after the generation was revoked, the owner discards it instead of publishing it. Only the last Gate OUT lets the owner choose between freeing the service and keeping it warm.

**What QGK is not.** It is not a runtime router or a global registry, and there is no trait per stage. APKs never see it. Android's own registries, such as `servicemanager`, PackageManager and linker namespaces, keep their roles. A concept becomes code only when a real consumer needs it.

| QGK concept | Aether today |
| :--- | :--- |
| QuickCore | `core/app`: session composition, admission and supervision |
| Gate | A subsystem or platform backend with its own small API and errors |
| Gate Router | Static dispatch: a `match` resolved at compile time, or once per session |
| QMAP (capability index) | Concrete per-domain indexes, such as the APK inventory and `admitted-apps.lock` |
| GatePolicy | A deny-by-default macOS sandbox profile that the Core composes per session and per app ([build 36](tasks/149-confinamento-hospedado.md#resultado-do-build-36)) |

[QGK in full](docs/architecture/qgk.md) · [ADR 008](docs/decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição) · [ADR 031: per-environment, per-consumer lifecycle](docs/decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor) · [AET-125: services on demand](tasks/125-qgk-servicos-sob-demanda.md) · [AET-130: consolidating the Core](tasks/130-consolidacao-qgk.md)

## Status

| | Milestone | |
| :---: | :--- | :--- |
| ✅ | **M00** Native execution | ARM64 code from an Android ELF runs on the host |
| ✅ | **M01** Native compatibility | Segments, relocations, TLS, W^X, symbols |
| ✅ | **M02** System compatibility | Original Bionic linker and Linux syscalls |
| ✅ | **M03** Managed runtime | Original ART interprets DEX with a moving GC |
| ✅ | **M04** JNI | Java ↔ native calls |
| ✅ | **M05** App lifecycle | Install, Activity lifecycle, SystemServer on macOS |
| ✅ | **M06** Graphical apps | [43/43 graphical checks](tasks/evidencias/118/lote-m06.md): windows, Metal, pointer, keyboard, resize |
| ✅ | **M07** Installation and navigation | [14 real apps](#app-compatibility) rated Perfect, Mac launchers, Aether Settings, notifications |
| 🔧 | **M07.5** | Google ecosystem |
| ⏳ | **M08** | Audio playback |
| ⏳ | **M09** | Files and documents |
| ⏳ | **M10** | Editing and productivity |
| ⏳ | **M11** | Networking and catalogues |
| ⏳ | **M12** | Graphics, video and Flutter |
| ⏳ | **M13** | Capture and sensors |
| ⏳ | **M14** | Maps and location |
| ⏳ | **M15** | Background work and communication |
| ⏳ | **M16** | Web and integration |

**Current focus.** M07 is complete. Its 14 apps are rated Perfect and the final regression run passed. [M07.5](https://github.com/DIMAAGR/Aether/blob/marco/m07.5/tasks/187-ecossistema-google.md) is in development. Work covers Android accounts, networking and communication between installed apps. Google app support is still experimental.

**Test plan.** The [ten app cohorts](docs/roadmap/coortes-pos-m06.md) and M07.5 cover **148 distinct apps and 4 system components**. Eight apps appear in both lists. Only the ratings below describe tested workflows.

### App compatibility

Unmodified third-party APKs, opened with `aether run <package> --regime quickcore`. **14 of 14** needed for M07 are Perfect.

| Rating | Meaning | Apps |
| :--- | :--- | :--- |
| ✅ Perfect | Passed the full battery: flows, input, saved data, language, theme, resizing, measured startup and a clean exit | Fossify Calculator, CalcYou, Unitto, OpenCalculator, Converter NOW, McSweepy, Calculator++, Clock You*, Fossify Clock*, Fossify Calendar*, Markor*, Fossify Gallery*, Fossify Notes*, Fossify File Manager |
| 🟢 Usable | The main use works, the battery is not complete | None |
| 🟡 Partial | Opens, but an important function is missing | Currencies |
| 🟠 Boots | Shows a first screen and little else | None |
| 🔴 Broken | Does not open | Fossify Music Player (needs audio, M08) |
| ⚪ Untested | No result yet | Everything else |

\* With a known limit from a later milestone: the clocks make no sound and Gallery shows no video yet (M08), Calendar and Notes do not print, and opening the HTML preview closes Markor (both M16).

Only Perfect is a final rating. The others are provisional until the battery closes. [Results per item](tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore)

## Numbers

| | Result | Evidence |
| :--- | :--- | :--- |
| ARM64 loop vs a native Mach-O | **99.8–100.2 %** of native throughput (median, M3) | [AET-042](tasks/042-bench-arm64.md) |
| Android TLS access | 14.27 → **1.95 ns** per read | [AET-090](tasks/090-otimizacao-tls.md#resultados) |
| Tap to screen, Counter | 182–198 ms (build 45) → **44.5 ms** median over 180 taps (build 49) | [AET-152](tasks/152-latencia-de-interacao.md#build-49--lote-1-apresentação) |
| Interpreted ART, sustained load | **2.48 s** on Aether, 2.10 s on Android with the same ART | [AET-097](tasks/097-throughput-art.md) |
| Installed Counter, command to first frame | **8.56 s**. Target: under 500 ms cold, 100 ms warm | [AET-135](tasks/135-cliente.md#abertura-temporária-e-instalada) |
| Installed third-party app, command to first frame | **3.4–3.9 s** median for four apps, on an 8 GB Mac under memory pressure (build 116) | [AET-154](tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore) |
| Regression | 52/52 matrix cases, 11/11 audits (build 49) | [AET-152](tasks/152-latencia-de-interacao.md#build-49--lote-1-apresentação) |

Once an app is running, its code is close to native speed. Startup is the weak spot, and it is what the current campaign works on. These are microbenchmarks and single-host measurements. Aether makes no performance claim against other solutions until a comparative benchmark backs it. [Every build result](docs/progress/engineering-log.md#performance-and-build-results)

## Try it

**Public beta · 0.15.0 (build 119).** Download the DMG from [GitHub Releases](https://github.com/DIMAAGR/Aether/releases/latest). The beta requires macOS 27 on Apple Silicon. Check the [compatibility table](#app-compatibility) before choosing an APK.

**Building from source.** You need a Mac with Apple Silicon, a Rust toolchain (1.85 or later), Xcode Command Line Tools and Python 3.11. Building the test fixtures also needs Android NDK r28c. [Reference toolchain](tasks/010-toolchain-e-regressao.md)

```sh
git clone https://github.com/DIMAAGR/Aether.git && cd Aether
cargo build
```

**Look inside an APK** without running it:

```sh
cargo run -- inspect app.apk     # manifest, entry point, DEX, native libraries
cargo run -- doctor  app.apk     # compatibility diagnosis and exit status
```

**Run native Android code** extracted from an APK:

```sh
tests/fixtures/build-all.sh
cargo run -- probe tests/fixtures/probe-apk/build/probe.apk     # prints 42
```

**Open an app in a window.** This needs the [pinned Android artifacts and signed fixtures](tests/differential/README.md). A fresh checkout alone is not enough.

```sh
cargo build --release --locked --features keystore
./target/release/aether run path/to/counter.apk    # disposable session
./target/release/aether install path/to/counter.apk
./target/release/aether run counter                # installed app
./target/release/aether run "$HOME/Library/Application Support/Aether/Applications/dev.aether.probes.counter.aet" --regime quickcore
./target/release/aether run counter --regime quickcore --bench --repeat 5
./target/release/aether list apps                  # app and pending-admission state
```

On macOS, [Aether Installer](tasks/077-tipos-e-instalador-macos.md) accepts APKs from Finder, drag and drop or a file picker. Each installation requires confirmation.

`install --preflight path/to/app.apk` checks the static APK profile and signature. By default, installation places the original APK in a private `.aet` directory under `~/Library/Application Support/Aether/Applications` and a signed launcher in `~/Applications`. The launcher uses the APK’s default application label when available. Packages with the same label keep distinct launchers. Both `resolve` and `run` accept the registered directory. Copies, symlinks and modified packages are rejected. A verified v1-only APK is storage-only. Use the launcher or `run <package> --regime quickcore` to try eligible apps outside the catalogue. Installation also tries to prepare their private runtime. On failure, the launcher can show a local Aether Crash report with available stack frames. If preparation fails, the package stays installed and launch retries missing preparation. The separate lab command `install --prepare-stopped <apk>` creates a stopped guest volume for `install --verify <package>`.

`run` accepts `--regime systemserver` (default), `--regime hybrid` (the original core with existing host services), or `--regime quickcore` (experimental direct launch). QuickCore opens installed apps and can provision an admitted APK path on a temporary volume. It never starts SystemServer. Temporary installation, startup and presentation are still under validation. Add `-l` for the session manifest and diagnostics. With full logs, set `AETHER_BINDER_COUNT=1` to record Binder counts in `authority.stderr`.

In all three regimes, `run --bench` measures CLI entry to the first app frame presented by Metal. It waits ten seconds before closing the app automatically. Leave the window untouched. Input, live resizing, fullscreen transitions or manual closing invalidate the sample. The report separates idle time, memory inspection and shutdown. It samples the CLI process tree every 100 ms and reports peak and idle physical footprint, process and thread counts at both points, independent maxima for those counts, individual usage and an estimate of shared resident memory at idle. RSS and shared pages are reported separately. `--repeat N` starts N fresh CLI processes with no warmup and reports min, mean, median, nearest-rank p95 and max for valid runs, including each of the nine startup phases. A failed run makes the series fail. Use either `--bench` or `--hold`. See [timing boundaries](tasks/evidencias/043/cli.md).

Use `run counter -l --no-evidence` for terminal diagnostics without a saved session. Add `-e` or `--only err,warn` to filter them. Child diagnostics appear after teardown. Without `-l`, sessions already discard temporary logs. The same options work with `--bench --repeat N` in all three regimes. Admission, supervision and receipt checks stay enabled.

**Run the tests.**

```sh
tests/verify.sh              # fixtures + the M00 regression baseline
tests/verify.sh --android    # differential suite against the Android reference
```

[Testing guide](tests/differential/README.md) · [Launch flags, logs and the engineering dashboard](docs/progress/engineering-log.md#launch-checks-and-engineering-evidence)

## Roadmap

The goal is Android apps as ordinary Mac apps: each in its own window and worker, installed from a `.apk` or a portable `.aet` container, with a native `.app` launcher. For developers, the goal is `flutter run`, hot reload and DevTools against Aether, with no changes to the Flutter SDK.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/multi-session-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/multi-session-light.svg">
  <img alt="Proposed independent app sessions on macOS. Three illustrative apps have separate windows, worker processes and app resources. Each worker uses shared host infrastructure within its permissions." src="assets/diagrams/multi-session-light.svg" width="920">
</picture>

[Technical roadmap](docs/roadmap/roadmap.md) · [App management and execution modes](docs/architecture/aplicativos.md) · [Kanban](https://github.com/users/DIMAAGR/projects/1/views/2)

<!-- aether-roadmap:start -->
### Task progress on the release branch

For current development, see the [M07.5 task board](https://github.com/DIMAAGR/Aether/blob/marco/m07.5/tasks/README.md) and [milestone progress](https://github.com/DIMAAGR/Aether/blob/marco/m07.5/MARCOS.md).

Percentages show the share of tracked roadmap tasks completed. They measure the planned work in this catalogue and do not measure product completion or Android compatibility coverage.

| Total | Completed | In progress | Investigating | Planned | Conditional | Blocked | Deferred |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 201 | 104 | 27 | 5 | 28 | 30 | 0 | 7 |

Overall `██████████░░░░░░░░░░` 52% (104/201)

[GitHub Issues](https://github.com/DIMAAGR/Aether/issues) · [GitHub Projects](https://github.com/users/DIMAAGR/projects/1) · [Contributing](CONTRIBUTING.md)

| Milestone or area | Planned-task progress |
| --- | --- |
| M00 · Native Execution | `████████████████████` 100% (4/4) |
| M01 · Native Compatibility | `████████████████████` 100% (6/6) |
| M02 · System Compatibility | `████████████████████` 100% (6/6) |
| M03 · Managed Runtime | `████████████████████` 100% (3/3) |
| M04 · JNI Integration | `████████████████████` 100% (1/1) |
| M05 · Android Application Lifecycle | `████████████████████` 100% (12/12) |
| M06 · Graphical Application | `████████████████████` 100% (5/5) |
| M07 · Instalação e navegação local | `████████████████████` 100% (34/34) |
| M07.5 · Ecossistema Google | `░░░░░░░░░░░░░░░░░░░░` 0% (0/5) |
| M08 · Áudio e reprodução | `░░░░░░░░░░░░░░░░░░░░` 0% (0/10) |
| M09 · Arquivos e documentos | `░░░░░░░░░░░░░░░░░░░░` 0% (0/10) |
| M10 · Edição e produtividade | `░░░░░░░░░░░░░░░░░░░░` 0% (0/10) |
| M11 · Conectividade e catálogos | `███░░░░░░░░░░░░░░░░░` 17% (1/6) |
| M12 · Gráficos, vídeo e Flutter | `░░░░░░░░░░░░░░░░░░░░` 0% (0/7) |
| M13 · Captura e sensores | `░░░░░░░░░░░░░░░░░░░░` 0% (0/7) |
| M14 · Mapas e localização | `░░░░░░░░░░░░░░░░░░░░` 0% (0/5) |
| M15 · Comunicação e segundo plano | `░░░░░░░░░░░░░░░░░░░░` 0% (0/6) |
| M16 · Web e integração final | `░░░░░░░░░░░░░░░░░░░░` 0% (0/6) |
| Android Runtime | `█████████████░░░░░░░` 67% (20/30) |
| Architecture | `█████████████░░░░░░░` 65% (13/20) |
| Compatibility | `█████████████░░░░░░░` 66% (39/59) |
| Desktop Integration | `██████████░░░░░░░░░░` 50% (10/20) |
| Developer Tools | `██░░░░░░░░░░░░░░░░░░` 8% (2/25) |
| Performance | `██████░░░░░░░░░░░░░░` 28% (9/32) |
| Security | `███████████████░░░░░` 73% (11/15) |

<details>
<summary>Android Runtime · 30 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-020](tasks/020-inventario-apk.md) · [#23](https://github.com/DIMAAGR/Aether/issues/23) | Inspect APK manifest, DEX and ABIs | Completed |
| [AET-021](tasks/021-diagnostico-doctor.md) · [#24](https://github.com/DIMAAGR/Aether/issues/24) | Distinguish static inspection from runtime diagnostics | Completed |
| [AET-022](tasks/022-artefatos-art.md) · [#25](https://github.com/DIMAAGR/Aether/issues/25) | Pin compatible ART and libcore artifacts | Completed |
| [AET-023](tasks/023-dex-interpretado.md) · [#26](https://github.com/DIMAAGR/Aether/issues/26) | Run a DEX class with interpreted ART | Completed |
| [AET-024](tasks/024-alternativas-art.md) · [#27](https://github.com/DIMAAGR/Aether/issues/27) | Compare an alternative ART or DEX route | Completed |
| [AET-025](tasks/025-jni-minimo.md) · [#28](https://github.com/DIMAAGR/Aether/issues/28) | Verify the first JNI call | Completed |
| [AET-026](tasks/026-jit-memoria-executavel.md) · [#29](https://github.com/DIMAAGR/Aether/issues/29) | Verify JIT code publication and W^X | Conditional |
| [AET-027](tasks/027-fixture-activity.md) · [#30](https://github.com/DIMAAGR/Aether/issues/30) | Prepare the first Activity APK | Completed |
| [AET-028](tasks/028-inventario-framework.md) · [#31](https://github.com/DIMAAGR/Aether/issues/31) | Trace the first APK's runtime contracts | Completed |
| [AET-029](tasks/029-binder-transacao.md) · [#32](https://github.com/DIMAAGR/Aether/issues/32) | Verify the first service transaction | Completed |
| [AET-030](tasks/030-inicializacao-sessao.md) · [#33](https://github.com/DIMAAGR/Aether/issues/33) | Compose a minimal Android session | Completed |
| [AET-031](tasks/031-activity-headless.md) · [#34](https://github.com/DIMAAGR/Aether/issues/34) | Verify the headless Activity lifecycle | Completed |
| [AET-032](tasks/032-superficie-2d-macos.md) · [#35](https://github.com/DIMAAGR/Aether/issues/35) | Display a 2D surface in a Mac window | Completed |
| [AET-033](tasks/033-entrada-e-foco.md) · [#36](https://github.com/DIMAAGR/Aether/issues/36) | Deliver clicks, focus and close events to an Activity | Completed |
| [AET-034](tasks/034-graficos-gles.md) · [#37](https://github.com/DIMAAGR/Aether/issues/37) | Evaluate an accelerated EGL and GLES path | Conditional |
| [AET-035](tasks/035-graficos-vulkan.md) · [#38](https://github.com/DIMAAGR/Aether/issues/38) | Evaluate an initial Vulkan path on macOS | Conditional |
| [AET-036](tasks/036-buffers-compartilhados.md) · [#39](https://github.com/DIMAAGR/Aether/issues/39) | Verify cross-process buffers and synchronization | Completed |
| [AET-119](tasks/119-substituicao-seletiva-componentes.md) · [#124](https://github.com/DIMAAGR/Aether/issues/124) | Establish native window authority in Rust | In progress |
| [AET-120](tasks/120-build-aosp-vm-spot.md) · [#125](https://github.com/DIMAAGR/Aether/issues/125) | Build the AOSP recipe on a Google Cloud Spot VM | Conditional |
| [AET-121](tasks/121-installd-rust.md) · [#126](https://github.com/DIMAAGR/Aether/issues/126) | Provide session installd in Rust | Completed |
| [AET-122](tasks/122-lmkd-rust.md) · [#127](https://github.com/DIMAAGR/Aether/issues/127) | Provide session lmkd in Rust | Completed |
| [AET-123](tasks/123-lmkd-apps-reais.md) · [#128](https://github.com/DIMAAGR/Aether/issues/128) | Validate lmkd with real applications | Planned |
| [AET-124](tasks/124-hal-bateria-rust.md) · [#129](https://github.com/DIMAAGR/Aether/issues/129) | Provide the session battery HAL in Rust | Completed |
| [AET-125](tasks/125-qgk-servicos-sob-demanda.md) · [#130](https://github.com/DIMAAGR/Aether/issues/130) | Apply QGK to environments, services and resources | In progress |
| [AET-126](tasks/126-vold-rust.md) · [#131](https://github.com/DIMAAGR/Aether/issues/131) | Provide per-environment IVold in Rust | Completed |
| [AET-127](tasks/127-netd-rust.md) · [#132](https://github.com/DIMAAGR/Aether/issues/132) | Register per-environment INetd in Rust | Completed |
| [AET-128](tasks/128-keystore-locksettings.md) · [#133](https://github.com/DIMAAGR/Aether/issues/133) | Protect the LockSettings key per environment | Completed |
| [AET-129](tasks/129-substituicoes-apos-m06.md) · [#134](https://github.com/DIMAAGR/Aether/issues/134) | Evaluate further selective replacements | Conditional |
| [AET-130](tasks/130-consolidacao-qgk.md) · [#135](https://github.com/DIMAAGR/Aether/issues/135) | Consolidate QGK across Core and M00–M06 | In progress |
| [AET-153](tasks/153-mediaplayer-system-server.md) · [#158](https://github.com/DIMAAGR/Aether/issues/158) | Diagnose MediaPlayer startup in SystemServer | Investigating |

</details>

<details>
<summary>Architecture · 20 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-104](tasks/104-contratos-origem-worker.md) · [#107](https://github.com/DIMAAGR/Aether/issues/107) | Pin the worker ABI and lifecycle | Completed |
| [AET-105](tasks/105-pilares-fisicos.md) · [#108](https://github.com/DIMAAGR/Aether/issues/108) | Establish the interfaces and platforms source areas | Completed |
| [AET-106](tasks/106-contratos-supervisao-diagnostico.md) · [#109](https://github.com/DIMAAGR/Aether/issues/109) | Encapsulate supervision and diagnostic contracts | Completed |
| [AET-107](tasks/107-estrutura-loader-runner.md) · [#110](https://github.com/DIMAAGR/Aether/issues/110) | Separate loader and runner responsibilities | Completed |
| [AET-108](tasks/108-entrada-processo-offset.md) · [#111](https://github.com/DIMAAGR/Aether/issues/111) | Separate process entry and type image offsets | Completed |
| [AET-109](tasks/109-ownership-memoria-observacao.md) · [#112](https://github.com/DIMAAGR/Aether/issues/112) | Organize memory ownership, authorization and observation | Completed |
| [AET-110](tasks/110-responsabilidades-linux.md) · [#113](https://github.com/DIMAAGR/Aether/issues/113) | Organize Linux handlers and resources | Completed |
| [AET-111](tasks/111-contexto-sinais-vm.md) · [#114](https://github.com/DIMAAGR/Aether/issues/114) | Isolate Darwin projection and reservation ownership | Completed |
| [AET-112](tasks/112-integracao-estatica-arm64.md) · [#115](https://github.com/DIMAAGR/Aether/issues/115) | Separate static ARM64 and Linux integration | Completed |
| [AET-113](tasks/113-composicao-worker.md) · [#116](https://github.com/DIMAAGR/Aether/issues/116) | Compose worker bootstrap in QuickCore | Completed |
| [AET-114](tasks/114-estrutura-zip-pacote.md) · [#117](https://github.com/DIMAAGR/Aether/issues/117) | Organize ZIP codecs and Android package handling | Completed |
| [AET-134](tasks/134-prontidao.md) · [#139](https://github.com/DIMAAGR/Aether/issues/139) | Decouple application readiness from global Android boot | In progress |
| [AET-135](tasks/135-cliente.md) · [#140](https://github.com/DIMAAGR/Aether/issues/140) | Remove the auxiliary ART instance from application launch | Completed |
| [AET-140](tasks/140-servicos.md) · [#145](https://github.com/DIMAAGR/Aether/issues/145) | Extract services and capabilities from SystemServer | In progress |
| [AET-144](tasks/144-compartilhamento.md) · [#149](https://github.com/DIMAAGR/Aether/issues/149) | Separate shared infrastructure from private app state | Investigating |
| [AET-148](tasks/148-sessao-rust.md) · [#153](https://github.com/DIMAAGR/Aether/issues/153) | Migrate session ownership to Rust | Completed |
| [AET-156](tasks/156-binder-jni-canonico.md) · [#161](https://github.com/DIMAAGR/Aether/issues/161) | Unify framework JNI ownership per process | In progress |
| [AET-157](tasks/157-qualidade-arquitetural.md) · [#162](https://github.com/DIMAAGR/Aether/issues/162) | Verify Rust architecture and QGK boundaries | In progress |
| [AET-168](tasks/168-auditoria-servicos-system-server.md) · [#171](https://github.com/DIMAAGR/Aether/issues/171) | Audit SystemServer responsibilities | Investigating |
| [AET-169](tasks/169-quickcore-autoridade.md) · [#172](https://github.com/DIMAAGR/Aether/issues/172) | Make QuickCore the hosted runtime authority | In progress |

</details>

<details>
<summary>Compatibility · 59 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-001](tasks/001-fixture-elf-arm64.md) · [#4](https://github.com/DIMAAGR/Aether/issues/4) | Prepare the ELF fixture and reference | Completed |
| [AET-002](tasks/002-execucao-elf-minima.md) · [#5](https://github.com/DIMAAGR/Aether/issues/5) | Load and call an ARM64 function from the CLI | Completed |
| [AET-003](tasks/003-validacao-cli.md) · [#6](https://github.com/DIMAAGR/Aether/issues/6) | Verify diagnostics and fault containment | Completed |
| [AET-004](tasks/004-referencia-android-16k.md) · [#7](https://github.com/DIMAAGR/Aether/issues/7) | Pin the 16 KiB Android reference | Completed |
| [AET-005](tasks/005-suite-diferencial.md) · [#8](https://github.com/DIMAAGR/Aether/issues/8) | Compare the ELF fixture with Android | Completed |
| [AET-006](tasks/006-segmentos-e-protecoes.md) · [#9](https://github.com/DIMAAGR/Aether/issues/9) | Verify ELF data, BSS and segment protections | Completed |
| [AET-007](tasks/007-relocacao-e-relro.md) · [#10](https://github.com/DIMAAGR/Aether/issues/10) | Verify relative relocations and RELRO | Completed |
| [AET-008](tasks/008-importacao-elf.md) · [#11](https://github.com/DIMAAGR/Aether/issues/11) | Resolve the first ELF import | Completed |
| [AET-009](tasks/009-abi-arm64.md) · [#12](https://github.com/DIMAAGR/Aether/issues/12) | Exercise the Android–Darwin ABI boundary | Completed |
| [AET-010](tasks/010-toolchain-e-regressao.md) · [#13](https://github.com/DIMAAGR/Aether/issues/13) | Make the Rust and ELF proofs reproducible | Completed |
| [AET-011](tasks/011-entrada-processo-elf.md) · [#14](https://github.com/DIMAAGR/Aether/issues/14) | Verify dynamic ELF process entry | Completed |
| [AET-012](tasks/012-bionic-e-linker.md) · [#15](https://github.com/DIMAAGR/Aether/issues/15) | Validate Bionic and the Android linker | Completed |
| [AET-013](tasks/013-namespaces-linker.md) · [#16](https://github.com/DIMAAGR/Aether/issues/16) | Test linker namespaces and symbol visibility | Completed |
| [AET-014](tasks/014-tls-e-registros.md) · [#17](https://github.com/DIMAAGR/Aether/issues/17) | Verify guest TLS and registers | Completed |
| [AET-015](tasks/015-contratos-linux-memoria.md) · [#18](https://github.com/DIMAAGR/Aether/issues/18) | Compare Linux memory contracts | Completed |
| [AET-016](tasks/016-sincronizacao-e-identidade.md) · [#19](https://github.com/DIMAAGR/Aether/issues/19) | Compare thread identity and synchronization | Completed |
| [AET-017](tasks/017-sinais-e-contexto.md) · [#20](https://github.com/DIMAAGR/Aether/issues/20) | Verify signal delivery and context resumption | Completed |
| [AET-018](tasks/018-dependencias-de-syscall.md) · [#21](https://github.com/DIMAAGR/Aether/issues/21) | Inventory syscalls required by the first real workload | Completed |
| [AET-019](tasks/019-syscall-direta.md) · [#22](https://github.com/DIMAAGR/Aether/issues/22) | Verify a required direct syscall contract | Completed |
| [AET-065](tasks/065-native-probe-42.md) · [#68](https://github.com/DIMAAGR/Aether/issues/68) | Run the Native Probe and verify return value 42 | Completed |
| [AET-066](tasks/066-native-probe-apk.md) · [#69](https://github.com/DIMAAGR/Aether/issues/69) | Extract and run the Native Probe from an APK | Completed |
| [AET-067](tasks/067-system-probe-recursos.md) · [#70](https://github.com/DIMAAGR/Aether/issues/70) | Compare resources and environment with the System Probe | Completed |
| [AET-068](tasks/068-ciclo-de-bibliotecas-elf.md) · [#71](https://github.com/DIMAAGR/Aether/issues/71) | Verify ELF library initialization and finalization | Completed |
| [AET-069](tasks/069-fixture-visual-probe.md) · [#72](https://github.com/DIMAAGR/Aether/issues/72) | Prepare the native Android APKs for Visual Probe | Completed |
| [AET-070](tasks/070-compatibilidade-apps-reais.md) · [#73](https://github.com/DIMAAGR/Aether/issues/73) | Verify real Android application flows | Completed |
| [AET-091](tasks/091-x18-e-shadow-call-stack.md) · [#94](https://github.com/DIMAAGR/Aether/issues/94) | Preserve guest x18 and ShadowCallStack behavior | Completed |
| [AET-118](tasks/118-android-native-stabilization.md) · [#121](https://github.com/DIMAAGR/Aether/issues/121) | Stabilize native Android application compatibility before Flutter | Completed |
| [AET-172](tasks/172-navegacao-local.md) · [#175](https://github.com/DIMAAGR/Aether/issues/175) | Local navigation and session lifecycle | Completed |
| [AET-173](tasks/173-reproducao-audio.md) · [#176](https://github.com/DIMAAGR/Aether/issues/176) | Audio playback and focus | Planned |
| [AET-174](tasks/174-documentos-grants.md) · [#177](https://github.com/DIMAAGR/Aether/issues/177) | Document providers and URI grants | Planned |
| [AET-175](tasks/175-edicao-local.md) · [#178](https://github.com/DIMAAGR/Aether/issues/178) | Local editing and clipboard | Planned |
| [AET-176](tasks/176-catalogos-rede.md) · [#179](https://github.com/DIMAAGR/Aether/issues/179) | Network and catalogue operations | Planned |
| [AET-177](tasks/177-graficos-video.md) · [#180](https://github.com/DIMAAGR/Aether/issues/180) | Graphics and video presentation | Planned |
| [AET-178](tasks/178-captura-sensores.md) · [#181](https://github.com/DIMAAGR/Aether/issues/181) | Capture and sensor permissions | Planned |
| [AET-179](tasks/179-localizacao-mapas.md) · [#182](https://github.com/DIMAAGR/Aether/issues/182) | Location and map sessions | Planned |
| [AET-180](tasks/180-segundo-plano.md) · [#183](https://github.com/DIMAAGR/Aether/issues/183) | Background work and notifications | Planned |
| [AET-181](tasks/181-web-integracao.md) · [#184](https://github.com/DIMAAGR/Aether/issues/184) | Web integration and cross-regime validation | Planned |
| [AET-182](tasks/182-configuracoes-android.md) · [#185](https://github.com/DIMAAGR/Aether/issues/185) | Manage Android app permissions in Aether Settings | Completed |
| [AET-183](tasks/183-apps-flutter.md) · [#186](https://github.com/DIMAAGR/Aether/issues/186) | Run release Flutter apps on QuickCore | Completed |
| [AET-184](tasks/184-instalador-publico.md) · [#187](https://github.com/DIMAAGR/Aether/issues/187) | Ship a signed macOS installer | In progress |
| [AET-185](tasks/185-notificacoes-macos.md) · [#188](https://github.com/DIMAAGR/Aether/issues/188) | Show Android app notifications on the Mac | Completed |
| [AET-186](tasks/186-pasta-essentials.md) · [#189](https://github.com/DIMAAGR/Aether/issues/189) | Separate essential inputs from test results | Completed |
| [AET-187](tasks/187-ecossistema-google.md) · [#190](https://github.com/DIMAAGR/Aether/issues/190) | Plan compatibility with the Google ecosystem | Planned |
| [AET-188](tasks/188-armazenamento-compartilhado.md) · [#191](https://github.com/DIMAAGR/Aether/issues/191) | Share one storage folder between Android apps | Completed |
| [AET-189](tasks/189-descritores-herdados.md) · [#192](https://github.com/DIMAAGR/Aether/issues/192) | Keep file descriptors out of the wrong process | Completed |
| [AET-190](tasks/190-servicos-pedidos-por-apps.md) · [#193](https://github.com/DIMAAGR/Aether/issues/193) | Answer the system services common apps ask for | Completed |
| [AET-191](tasks/191-informacoes-do-proprio-pacote.md) · [#194](https://github.com/DIMAAGR/Aether/issues/194) | Answer what an app asks about its own package | Completed |
| [AET-192](tasks/192-reabrir-telas-da-tarefa.md) · [#195](https://github.com/DIMAAGR/Aether/issues/195) | Bring back a screen that is already in the task | Completed |
| [AET-193](tasks/193-provedor-de-midia.md) · [#196](https://github.com/DIMAAGR/Aether/issues/196) | Provide shared media to Android apps | Completed |
| [AET-194](tasks/194-renderizador-original.md) · [#197](https://github.com/DIMAAGR/Aether/issues/197) | Use the original Android renderer in every window | Completed |
| [AET-195](tasks/195-gravar-em-pastas-publicas.md) · [#198](https://github.com/DIMAAGR/Aether/issues/198) | Write to public folders without all-files access | Planned |
| [AET-196](tasks/196-assinatura-em-rust.md) · [#199](https://github.com/DIMAAGR/Aether/issues/199) | Verify APK signatures in Rust | Planned |
| [AET-197](tasks/197-janela-que-cresce.md) · [#200](https://github.com/DIMAAGR/Aether/issues/200) | Give apps more room when the window grows | Planned |
| [AET-198](tasks/198-pastas-do-mac.md) · [#201](https://github.com/DIMAAGR/Aether/issues/201) | Show Mac folders inside the shared app storage | Planned |
| [AET-199](tasks/199-menu-em-tela-cheia.md) · [#202](https://github.com/DIMAAGR/Aether/issues/202) | Keep Fossify Notes open when its menu opens in full screen | Planned |
| [AET-200](tasks/200-servicos-entre-apps.md) | Let apps use services and providers of other installed apps | In progress |
| [AET-201](tasks/201-contas-locais.md) | Support Android accounts from an installed authenticator | Planned |
| [AET-202](tasks/202-bateria-rapida.md) | Run a quick battery with our own test apps | Planned |
| [AET-203](tasks/203-sessao-sem-python.md) | Run SystemServer sessions and test campaigns without Python | Planned |

</details>

<details>
<summary>Desktop Integration · 20 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-056](tasks/056-audio-dispositivos.md) · [#59](https://github.com/DIMAAGR/Aether/issues/59) | Evaluate audio and on-demand device access | Conditional |
| [AET-057](tasks/057-windows-arquitetura.md) · [#60](https://github.com/DIMAAGR/Aether/issues/60) | Scope the first Windows profile | Deferred |
| [AET-058](tasks/058-windows-primeira-prova.md) · [#61](https://github.com/DIMAAGR/Aether/issues/61) | Run the first headless Windows proof | Deferred |
| [AET-059](tasks/059-launcher-flutter-desktop.md) · [#62](https://github.com/DIMAAGR/Aether/issues/62) | Evaluate a Flutter desktop launcher | Deferred |
| [AET-060](tasks/060-processo-de-servicos.md) · [#63](https://github.com/DIMAAGR/Aether/issues/63) | Evaluate a daemon for concrete consumers | Conditional |
| [AET-061](tasks/061-compatibilidade-4k.md) · [#64](https://github.com/DIMAAGR/Aether/issues/64) | Investigate a real 4 KiB-only ELF | Conditional |
| [AET-062](tasks/062-admissao-apks-terceiros.md) · [#65](https://github.com/DIMAAGR/Aether/issues/65) | Verify third-party APK admission | Completed |
| [AET-063](tasks/063-proveniencia-upstream.md) · [#66](https://github.com/DIMAAGR/Aether/issues/66) | Record provenance of integrated components | Completed |
| [AET-072](tasks/072-especificacao-aet.md) · [#75](https://github.com/DIMAAGR/Aether/issues/75) | Specify the AET v1 container | Completed |
| [AET-073](tasks/073-assinatura-apk.md) · [#76](https://github.com/DIMAAGR/Aether/issues/76) | Verify APK signatures and extract signer identity | Completed |
| [AET-074](tasks/074-instalacao-aet.md) · [#77](https://github.com/DIMAAGR/Aether/issues/77) | Install, list and remove an owned APK in an AET container | Completed |
| [AET-075](tasks/075-atualizacao-aet.md) · [#78](https://github.com/DIMAAGR/Aether/issues/78) | Update an installed application atomically | Planned |
| [AET-076](tasks/076-execucao-instalada.md) · [#79](https://github.com/DIMAAGR/Aether/issues/79) | Run an installed application from its container | Completed |
| [AET-077](tasks/077-tipos-e-instalador-macos.md) · [#80](https://github.com/DIMAAGR/Aether/issues/80) | Associate APK and AET files on macOS and confirm installs | In progress |
| [AET-078](tasks/078-abertura-aet.md) · [#81](https://github.com/DIMAAGR/Aether/issues/81) | Run an AET container by double-clicking | Completed |
| [AET-079](tasks/079-launcher-macos.md) · [#82](https://github.com/DIMAAGR/Aether/issues/82) | Generate an optional macOS app launcher | Completed |
| [AET-080](tasks/080-exportacao-importacao-aet.md) · [#83](https://github.com/DIMAAGR/Aether/issues/83) | Export and import AET containers | Planned |
| [AET-081](tasks/081-migracao-aet.md) · [#84](https://github.com/DIMAAGR/Aether/issues/84) | Migrate containers between schema versions | Conditional |
| [AET-082](tasks/082-ambientes-de-execucao.md) · [#85](https://github.com/DIMAAGR/Aether/issues/85) | Compose disposable, reusable and persistent environments | Completed |
| [AET-083](tasks/083-politica-de-modos.md) · [#86](https://github.com/DIMAAGR/Aether/issues/86) | Define authorization by usage mode | Completed |

</details>

<details>
<summary>Developer Tools · 25 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-046](tasks/046-logs-reset-e-estados.md) · [#49](https://github.com/DIMAAGR/Aether/issues/49) | Expose session logs, reset and state in the CLI | Planned |
| [AET-047](tasks/047-descoberta-adb.md) · [#50](https://github.com/DIMAAGR/Aether/issues/50) | Verify ADB discovery and authorization | Conditional |
| [AET-048](tasks/048-instalacao-adb.md) · [#51](https://github.com/DIMAAGR/Aether/issues/51) | Install and launch the fixture via ADB | Conditional |
| [AET-049](tasks/049-logcat-e-portas.md) · [#52](https://github.com/DIMAAGR/Aether/issues/52) | Verify Logcat and authorized forwarding | Conditional |
| [AET-050](tasks/050-flutter-apk-release.md) · [#53](https://github.com/DIMAAGR/Aether/issues/53) | Run the first owned Flutter APK in release mode | Completed |
| [AET-051](tasks/051-flutter-debug.md) · [#54](https://github.com/DIMAAGR/Aether/issues/54) | Verify Flutter Tools, hot reload and DevTools | Conditional |
| [AET-052](tasks/052-jdwp-e-debug-nativo.md) · [#55](https://github.com/DIMAAGR/Aether/issues/55) | Verify JDWP and native debugging | Conditional |
| [AET-053](tasks/053-profiling-e-inspecao.md) · [#56](https://github.com/DIMAAGR/Aether/issues/56) | Evaluate profiling and Network Inspector | Conditional |
| [AET-054](tasks/054-perfis-e-automacao.md) · [#57](https://github.com/DIMAAGR/Aether/issues/57) | Verify device profiles and headless automation | Conditional |
| [AET-055](tasks/055-integracao-externa.md) · [#58](https://github.com/DIMAAGR/Aether/issues/58) | Verify integration with an external development tool | Conditional |
| [AET-084](tasks/084-inventario-adb-flutter.md) · [#87](https://github.com/DIMAAGR/Aether/issues/87) | Inventory ADB and commands used by flutter run | Planned |
| [AET-085](tasks/085-comandos-de-shell.md) · [#88](https://github.com/DIMAAGR/Aether/issues/88) | Support shell commands required by developer tools | Conditional |
| [AET-087](tasks/087-ides.md) · [#90](https://github.com/DIMAAGR/Aether/issues/90) | Verify Flutter workflows in VS Code and Android Studio | Conditional |
| [AET-089](tasks/089-testes-flutter-e-ci.md) · [#92](https://github.com/DIMAAGR/Aether/issues/92) | Run Flutter and Aether tests in CI | Conditional |
| [AET-131](tasks/131-dashboard.md) · [#136](https://github.com/DIMAAGR/Aether/issues/136) | Build the Rust engineering dashboard | In progress |
| [AET-147](tasks/147-painel.md) · [#152](https://github.com/DIMAAGR/Aether/issues/152) | Connect milestone evidence to the dashboard and CLI | In progress |
| [AET-154](tasks/154-catalogo-de-compatibilidade.md) · [#159](https://github.com/DIMAAGR/Aether/issues/159) | Maintain a progressive compatibility catalogue | In progress |
| [AET-160](tasks/160-modelo-administrativo.md) · [#163](https://github.com/DIMAAGR/Aether/issues/163) | Share the administrative model across interfaces | In progress |
| [AET-161](tasks/161-aether-studio.md) · [#164](https://github.com/DIMAAGR/Aether/issues/164) | Create Aether Studio | In progress |
| [AET-162](tasks/162-evolucao-tui.md) · [#165](https://github.com/DIMAAGR/Aether/issues/165) | Evolve the terminal dashboard | In progress |
| [AET-163](tasks/163-contrato-instalacoes.md) · [#166](https://github.com/DIMAAGR/Aether/issues/166) | Expose installed application operations | Completed |
| [AET-164](tasks/164-contrato-sessoes.md) · [#167](https://github.com/DIMAAGR/Aether/issues/167) | Expose session operations | Planned |
| [AET-165](tasks/165-contrato-gates.md) · [#168](https://github.com/DIMAAGR/Aether/issues/168) | Inspect capability gates | Planned |
| [AET-166](tasks/166-contrato-benchmarks.md) · [#169](https://github.com/DIMAAGR/Aether/issues/169) | Run benchmark series from the CLI | In progress |
| [AET-167](tasks/167-distribuicao-studio.md) · [#170](https://github.com/DIMAAGR/Aether/issues/170) | Distribute Aether Studio | Planned |

</details>

<details>
<summary>Performance · 32 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-042](tasks/042-bench-arm64.md) · [#45](https://github.com/DIMAAGR/Aether/issues/45) | Measure direct ARM64 execution on macOS | Completed |
| [AET-043](tasks/043-bench-sessao.md) · [#46](https://github.com/DIMAAGR/Aether/issues/46) | Measure startup, memory, CPU, IPC and frames | Completed |
| [AET-044](tasks/044-ativacao-e-cache.md) · [#47](https://github.com/DIMAAGR/Aether/issues/47) | Evaluate on-demand activation and caching | Conditional |
| [AET-064](tasks/064-bench-comparativo.md) · [#67](https://github.com/DIMAAGR/Aether/issues/67) | Compare equivalent scenarios across runtimes | Conditional |
| [AET-071](tasks/071-reuso-analise-apk.md) · [#74](https://github.com/DIMAAGR/Aether/issues/74) | Reuse APK analysis between inventory and extraction | Planned |
| [AET-086](tasks/086-deploy-incremental.md) · [#89](https://github.com/DIMAAGR/Aether/issues/89) | Reuse validation and extraction across deployments | Conditional |
| [AET-088](tasks/088-bench-ciclo-dev.md) · [#91](https://github.com/DIMAAGR/Aether/issues/91) | Measure the development cycle against Android Emulator | Conditional |
| [AET-090](tasks/090-otimizacao-tls.md) · [#93](https://github.com/DIMAAGR/Aether/issues/93) | Optimize the guest TLS hot path | Completed |
| [AET-095](tasks/095-trace-configuravel.md) · [#98](https://github.com/DIMAAGR/Aether/issues/98) | Make runner tracing configurable and measure its cost | Completed |
| [AET-096](tasks/096-clock-gettime.md) · [#99](https://github.com/DIMAAGR/Aether/issues/99) | Measure and improve guest clock_gettime | Deferred |
| [AET-097](tasks/097-throughput-art.md) · [#100](https://github.com/DIMAAGR/Aether/issues/100) | Measure sustained interpreted ART throughput | Deferred |
| [AET-098](tasks/098-ponte-de-syscalls.md) · [#101](https://github.com/DIMAAGR/Aether/issues/101) | Specialize the syscall bridge if measurements justify it | Conditional |
| [AET-099](tasks/099-inicializacao-runner.md) · [#102](https://github.com/DIMAAGR/Aether/issues/102) | Optimize runner initialization if measurements justify it | Conditional |
| [AET-100](tasks/100-cache-preparacao-elf.md) · [#103](https://github.com/DIMAAGR/Aether/issues/103) | Evaluate caching ELF preparation | Conditional |
| [AET-101](tasks/101-segmentos-compartilhados.md) · [#104](https://github.com/DIMAAGR/Aether/issues/104) | Share immutable segments and reduce loader copies | Conditional |
| [AET-102](tasks/102-sincronizacao-e-codec.md) · [#105](https://github.com/DIMAAGR/Aether/issues/105) | Investigate synchronization, locks and the reference codec | Conditional |
| [AET-103](tasks/103-publicacao-codigo-arm64.md) · [#106](https://github.com/DIMAAGR/Aether/issues/106) | Compare ARM64 code publication with Android 15/16 KiB | Completed |
| [AET-115](tasks/115-publicacao-recuperavel.md) · [#118](https://github.com/DIMAAGR/Aether/issues/118) | Evaluate recoverable publication and worker reuse | Conditional |
| [AET-116](tasks/116-coordenacao-otimizacoes.md) · [#119](https://github.com/DIMAAGR/Aether/issues/119) | Coordinate measured optimizations in existing work | In progress |
| [AET-132](tasks/132-caminho-run.md) · [#137](https://github.com/DIMAAGR/Aether/issues/137) | Separate public app launches from the test harness and measure each phase | In progress |
| [AET-133](tasks/133-correlacao-counter.md) · [#138](https://github.com/DIMAAGR/Aether/issues/138) | Trace installed Counter gestures through presentation and recovery | Completed |
| [AET-136](tasks/136-workers.md) · [#141](https://github.com/DIMAAGR/Aether/issues/141) | Acquire isolated workers only for active consumers | In progress |
| [AET-137](tasks/137-gestos.md) · [#142](https://github.com/DIMAAGR/Aether/issues/142) | Attribute Counter input latency across the presentation path | Completed |
| [AET-141](tasks/141-reuso.md) · [#146](https://github.com/DIMAAGR/Aether/issues/146) | Eliminate redundant lookups and loading | In progress |
| [AET-142](tasks/142-janelas.md) · [#147](https://github.com/DIMAAGR/Aether/issues/147) | Reduce input and window resize latency | Completed |
| [AET-143](tasks/143-quadros.md) · [#148](https://github.com/DIMAAGR/Aether/issues/148) | Control frame queues, synchronization and idle work | In progress |
| [AET-145](tasks/145-transporte.md) · [#150](https://github.com/DIMAAGR/Aether/issues/150) | Compare graphics buffer transport and presentation paths | Investigating |
| [AET-146](tasks/146-escala.md) · [#151](https://github.com/DIMAAGR/Aether/issues/151) | Measure scaling, responsiveness and memory pressure | Investigating |
| [AET-150](tasks/150-camada-linux.md) · [#155](https://github.com/DIMAAGR/Aether/issues/155) | Reduce Linux compatibility costs in ART | In progress |
| [AET-151](tasks/151-leitura-antecipada-classpath.md) · [#156](https://github.com/DIMAAGR/Aether/issues/156) | Evaluate classpath prefetching | Completed |
| [AET-152](tasks/152-latencia-de-interacao.md) · [#157](https://github.com/DIMAAGR/Aether/issues/157) | Measure click and typing latency | Deferred |
| [AET-155](tasks/155-latencia-continua.md) · [#160](https://github.com/DIMAAGR/Aether/issues/160) | Measure continuous interaction latency | Deferred |

</details>

<details>
<summary>Security · 15 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-037](tasks/037-perfil-runner-macos.md) · [#40](https://github.com/DIMAAGR/Aether/issues/40) | Define and test the runner isolation profile | Completed |
| [AET-038](tasks/038-isolamento-arquivos-e-rede.md) · [#41](https://github.com/DIMAAGR/Aether/issues/41) | Verify file and network isolation | Completed |
| [AET-039](tasks/039-identidade-e-isolamento-ipc.md) · [#42](https://github.com/DIMAAGR/Aether/issues/42) | Verify identity and isolation between sessions | Completed |
| [AET-040](tasks/040-perfis-e-limites.md) · [#43](https://github.com/DIMAAGR/Aether/issues/43) | Verify resource limits and session revocation | Completed |
| [AET-041](tasks/041-conformance-upstream.md) · [#44](https://github.com/DIMAAGR/Aether/issues/44) | Select differential cases from ART, Bionic and CTS | Planned |
| [AET-045](tasks/045-expansao-apks-proprios.md) · [#48](https://github.com/DIMAAGR/Aether/issues/48) | Expand the reference APK set | Completed |
| [AET-092](tasks/092-publicacao-codigo-hardened-runtime.md) · [#95](https://github.com/DIMAAGR/Aether/issues/95) | Investigate code publication under Hardened Runtime | Completed |
| [AET-093](tasks/093-publicacao-jit-experimental.md) · [#96](https://github.com/DIMAAGR/Aether/issues/96) | Publish code through experimental MAP_JIT | Completed |
| [AET-094](tasks/094-testes-instaveis-intervalo.md) · [#97](https://github.com/DIMAAGR/Aether/issues/97) | Stabilize unit tests that depend on address ranges | Completed |
| [AET-117](tasks/117-diagnostico-teste-map-jit.md) · [#120](https://github.com/DIMAAGR/Aether/issues/120) | Clarify child exit status in the MAP_JIT protection test | Completed |
| [AET-138](tasks/138-wal.md) · [#143](https://github.com/DIMAAGR/Aether/issues/143) | Grant and revoke private SQLite WAL mappings | In progress |
| [AET-139](tasks/139-chaves.md) · [#144](https://github.com/DIMAAGR/Aether/issues/144) | Verify protected storage readiness and Keystore authorization | In progress |
| [AET-149](tasks/149-confinamento-hospedado.md) · [#154](https://github.com/DIMAAGR/Aether/issues/154) | Confine the hosted Android worker | Completed |
| [AET-170](tasks/170-configuracao-de-compatibilidade.md) · [#173](https://github.com/DIMAAGR/Aether/issues/173) | Configure compatibility per session | In progress |
| [AET-171](tasks/171-volume-apos-reinicio.md) · [#174](https://github.com/DIMAAGR/Aether/issues/174) | Reopen installations across host volume renumbering | Completed |

</details>

<!-- aether-roadmap:end -->

## Security

Native execution means guest code runs on your CPU, so containment comes before compatibility. Each app runs in its own worker process. Before the Android linker loads, the worker applies a deny-by-default macOS sandbox profile that the Core composed for that session. The app can write only to its own private data. Network, `fork`, `exec` and host files outside verified artifacts are denied. A library that tries a raw Darwin system call is refused when it loads. Memory is mapped W^X, and every guest pointer passed to a system call is checked against the guest's mappings. [Hosted confinement](tasks/149-confinamento-hospedado.md) · [ADR 079](docs/decisions/decisoes.md#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros) · [Investigations](docs/progress/engineering-log.md#security-investigations)

> [!CAUTION]
> Do not use the current runtime for untrusted APKs or native libraries. Third-party admission ([AET-062](tasks/062-admissao-apks-terceiros.md)) is still open.

## Documentation

| | |
| :--- | :--- |
| [Strategy](docs/foundation/estrategia.md) · [Identity and versioning](docs/foundation/identidade.md) | What Aether is, and what it will not become |
| [Architecture](docs/architecture/arquitetura.md) · [QGK](docs/architecture/qgk.md) · [QuickCore](docs/architecture/quickcore.md) | How the pieces fit and who owns what |
| [Decisions (ADRs)](docs/decisions/decisoes.md) | Every architectural decision and the reasons behind it |
| [Compatibility matrix](docs/compatibility/matriz.md) · [Android contracts](docs/compatibility/contratos.md) | What works, scoped to the evidence behind it |
| [Engineering log](docs/progress/engineering-log.md) | Build-by-build results, measurements and milestone notes |
| [Differential tests](tests/differential/README.md) · [M00 baseline](docs/engineering/baseline-m00.md) | How behaviour is compared with a real Android device |
| [Research](docs/research/ecosystem/README.md) · [Risk register](docs/research/registro.md) | ART on macOS, code signing, the ecosystem and open risks |
| [Board](tasks/README.md) · [Milestones](MARCOS.md) · [Repository rules](RULES.md) | Day-to-day engineering |

Most engineering documents are in Brazilian Portuguese.

## Contributing

A good first contribution is a reproducible bug report, an upstream test inventory, a fixture or a documentation fix. Every task has an `AET-` number, acceptance criteria and recorded evidence. A pull request should link one and say which checks it ran.

[Contributor guide](CONTRIBUTING.md) · [Issues](https://github.com/DIMAAGR/Aether/issues) · [Help wanted](https://github.com/DIMAAGR/Aether/labels/help%20wanted) · [Engineering rules](AGENTS.md)

## License

Aether's original code is licensed under [Apache 2.0](LICENSE). Third-party components keep their own licenses. See [NOTICE](NOTICE), [third-party notices](THIRD_PARTY_NOTICES.md) and the [upstream provenance register](docs/compatibility/proveniencia-upstream.md).

## Why “Aether”

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/aether-mascot-dark.png">
  <img align="right" width="150" alt="Aether mascot: a small floating creature with a sparkle" src="assets/brand/aether-mascot-light.png">
</picture>

The name comes from *The Aether*, the Minecraft mod that opened a dimension beyond the familiar world. This project tries to open a similar passage: Android apps should not have to stay inside the system they were built for.

A different world. The same application.

<sub>Aether is an independent project, not affiliated with Google, Apple, Minecraft, Mojang, Microsoft or The Aether mod. Android is a trademark of Google LLC.</sub>

<br clear="right">

---

<div align="center">

<img src="assets/brand/aether-mark.png" alt="" width="44">

**Between worlds. Beyond platforms.**

If this is the kind of thing you like to watch being built, a ⭐ helps.

</div>
