<!-- Aether Project -->

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
  <img alt="Aether" src="assets/banner-dark.svg" width="720">
</picture>

# Aether

**Between worlds. Beyond platforms.**

A native Android compatibility layer for desktop operating systems.

![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![Platform](https://img.shields.io/badge/platform-macOS-black?style=flat-square&logo=apple)
![Architecture](https://img.shields.io/badge/architecture-ARM64-blue?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-orange?style=flat-square&logo=rust)
![Assembly](https://img.shields.io/badge/Assembly-ARM64-6366f1?style=flat-square)

[Overview](#overview) • [Compatibility](#compatibility) • [Getting Started](#getting-started) • [Architecture](#architecture) • [Desktop Integration](#desktop-integration-vision) • [Roadmap](#roadmap) • [Contributing](#contributing)

</div>

---

## Overview

**What if Android applications could run directly on your desktop?**

Aether is an open-source compatibility layer designed to execute original Android applications on desktop operating systems without booting a guest Android kernel or running a full virtual machine.

Inspired by Wine, Aether aims to provide the operating system contracts that Android applications expect while executing compatible machine instructions directly on the host processor.

The project starts with **macOS on Apple Silicon**, with Windows as a long-term target.

> [!IMPORTANT]
> Aether is currently an experimental, early-stage engineering project. Native Android ARM64 code execution has been demonstrated, but complete Android applications and games are not yet supported.

## The vision

- **Native execution.** Run compatible ARM64 instructions directly on the CPU.
- **Original applications.** Execute Android APKs without requiring developers to port their applications.
- **No guest kernel.** Provide Android and Linux compatibility through host-managed infrastructure.
- **Desktop integration.** Native windows, keyboard, mouse, focus and application lifecycle.
- **Developer experience.** ADB, Flutter, Android Studio, VS Code and hot reload.
- **Application environments.** Lightweight, persistent or disposable execution sessions.
- **Upstream first.** Reuse original Android components whenever technically possible.

## What makes Aether different?

Aether is not designed to reproduce an entire Android device. Instead, it aims to provide the contracts an application needs to execute.

| Feature | Traditional Android Emulator | Aether |
| :--- | :--- | :--- |
| Guest Android kernel | Required | Not required |
| Full virtual machine | Typically required | Not required |
| ARM64 execution | Virtualized or translated | Direct where compatible |
| Android runtime | Inside the guest OS | Hosted runtime |
| Application environments | Virtual devices | Application sessions |
| Desktop integration | Emulator window | Host-integrated windows |
| Developer tooling | ADB | ADB-compatible tooling planned |

The Aether column describes the target architecture, not a claim that all these capabilities are implemented today.

### Designed for performance

Aether's execution model aims to keep compatibility overhead away from ordinary application instructions.

- Native ARM64 execution.
- Specialized assembly bridges.
- Ahead-of-execution compatibility resolution.
- Minimal recurring dispatch.
- Explicit memory and thread ownership.
- Host-enforced memory protections.
- Reproducible performance benchmarks.

Performance advantages over existing Android solutions will only be claimed when supported by comparative measurements.

---

## Compatibility

### What works today

| Capability | Status |
| :--- | :--- |
| Android ARM64 ELF execution | ✅ Working |
| Native function invocation | ✅ Working |
| Native ELF extraction from APK | ✅ Working |
| APK metadata inspection | ✅ Working |
| APK compatibility diagnostics | ✅ Verified static profile |
| ELF segment mapping and BSS | ✅ Working |
| Memory protection and W^X | ✅ Working |
| Relative relocations and RELRO | ✅ Working |
| ELF symbol resolution | 🟡 Initial support |
| Library initializers and finalizers | 🟡 Initial support |
| Android–Darwin ABI adaptation | 🟡 Initial support |
| Android thread-local storage | 🟡 Initial support |
| Original Bionic linker bootstrap | ✅ Verified for the pinned 16 KiB dynamic fixture |
| Linux syscall compatibility | ✅ Verified for the System Probe and the pinned Bionic bootstrap |
| Process CPU clock | ✅ The ART probe's Android vDSO call matched the original Bionic fallback in Aether for success, `EFAULT`, and resumption between reads. [AET-019](tasks/019-syscall-direta.md) |
| ShadowCallStack compatibility | ❌ Known limitation |
| Original ART startup | 🟡 Reached heap creation on Apple Silicon |
| High-address heap arena | ✅ Verified in an isolated ARM64 fixture with SIP enabled and ad hoc signing |
| ART high-address references | ✅ ADR 015 adopts the pinned-source high-heap variant for the conventional macOS runner. The same component ELF passed on macOS and on the Android reference, and the rebuilt APEX passes moving GC. Scope: C++ interpreter and SemiSpace only, with no JIT, AOT or boot image. Java-to-C JNI is still unproven. [AET-024](tasks/024-alternativas-art.md#limites-atuais) · [AET-023](tasks/023-dex-interpretado.md#apex-com-o-0004) |
| DEX execution | ✅ With the rebuilt high-heap ART APEX on macOS ARM64, interpreted DEX return values, exceptions, roots, write barriers, moving SemiSpace GC with a verified heap, and large-object recovery match the Android reference. CPU, memory and GC time are measured against the same binary on the emulator. Scope: interpreter only, no boot image, no JIT. [AET-023](tasks/023-dex-interpretado.md) |
| JNI integration | 📋 Planned |
| Android Framework | 📋 Planned |
| Graphics and input | 📋 Planned |
| Flutter compatibility | 📋 Planned |
| Application installation | 📋 Planned |
| ADB and developer tooling | 📋 Planned |

Implemented capabilities are currently limited to controlled, audited artifacts and the documented compatibility profile.

### Application compatibility

| Application | Technology | Compatibility |
| :--- | :--- | :--- |
| Aether Native Probe | C / ARM64 | ✅ Working |
| Aether Probe APK | Android / Native C | ✅ Native ELF only |
| ShadowCallStack Probe | ARM64 / SCS | ❌ Known failure |
| Kotlin Visual Probe | Kotlin / Android SDK | 📋 Planned |
| Flutter Counter App | Flutter / Dart | 📋 Planned |
| Minecraft | Android game | ⚪ Untested |
| Genshin Impact | Android game | ⚪ Untested |
| WhatsApp | Android application | ⚪ Untested |
| Instagram | Android application | ⚪ Untested |
| YouTube | Android application | ⚪ Untested |

> [!NOTE]
> No complete third-party Android application has been validated yet. Executing a native library extracted from an APK is not equivalent to launching the complete application.

### Compatibility ratings

As application support expands, Aether will classify applications using the following ratings:

| Rating | Description |
| :--- | :--- |
| 🟢 Perfect | All tested functionality works as expected. |
| 🔵 Usable / Playable | Main functionality works with minor limitations. |
| 🟡 Partial | Some functionality works, with significant limitations. |
| 🟠 Boots | Starts but is not usable. |
| 🔴 Broken | A reproducible incompatibility prevents execution. |
| ⚪ Untested | No compatibility assessment has been performed. |

Compatibility reports will include the Aether revision, application version, host environment, reproduction steps and known issues.

[View the technical compatibility matrix →](docs/compatibility/matriz.md)

---

### Diagnose an APK

```sh
cargo run -- doctor app.apk
```

The diagnostic checks package structure, the DEX header, and the ARM64 library layout. Exit status 7 records an indeterminate result when runtime or signature evidence is required. [Diagnostic and exit statuses](tasks/021-diagnostico-doctor.md)

## Architecture

AET-104 through AET-114 completed the QuickCore migration defined by ADR 017. The diagram shows the five source areas, with Services as a conceptual group within QuickCore. AET-112 verified the five direct calls from the ARM64 worker bridges to Linux. [Migration results](docs/engineering/quickcore-migration-results.md) · [ARM64 bridge evidence](tasks/112-integracao-estatica-arm64.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/architecture-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/architecture-light.svg">
  <img alt="Aether source architecture. The CLI enters through Interfaces. QuickCore composes guest Subsystems and uses Shared and macOS Platforms. Services is a conceptual QuickCore group. ARM64 worker bridges call Linux directly." src="assets/diagrams/architecture-light.svg" width="920">
</picture>

### Core principles

#### Native execution first

Compatible guest instructions should execute directly on the host processor. Adaptation is introduced only where operating system or ABI differences require it.

#### Upstream first

Aether prioritizes original Android components and existing upstream implementations over unnecessary reimplementations. The integrated reference packages, Rust archives, and rebuilt ART component have verified hashes and recorded license notices. [AET-063](tasks/063-proveniencia-upstream.md) · [Upstream provenance](docs/compatibility/proveniencia-upstream.md)

#### Resolve once, execute directly

Compatibility strategies should be resolved before entering performance-critical execution paths.

#### Explicit ownership

Memory, threads, sessions and host resources must have clearly defined ownership and lifecycles.

#### Evidence over assumptions

Compatibility is established through reproducible tests against a reference Android environment.

### QGK architecture

Aether applies architectural principles derived from the QuickGate Kernel (QGK) model.

```text
      Gate In
         │
         ▼
       Couple
         │
         ▼
      Execute
         │
         ▼
      Gate Out
```

| Stage | Responsibility |
| :--- | :--- |
| Gate In | Validate the request and identify required capabilities. |
| Couple | Resolve dependencies and establish execution context. |
| Execute | Perform the operation with minimal recurring overhead. |
| Gate Out | Restore context and release owned resources. |

The objective is to keep resolution, validation and setup outside performance-critical execution paths whenever possible.

QGK is an architectural model, not a guest operating system or kernel.

[Learn more about QGK →](docs/architecture/qgk.md)

### Technology stack

| Technology | Responsibility |
| :--- | :--- |
| Rust | Runtime infrastructure, ownership, composition and lifecycle |
| ARM64 Assembly | Native execution boundaries and critical adaptation paths |
| C / C++ | Native fixtures, interoperability and upstream components |
| AOSP | Original Android components and reference behavior |
| Darwin | Host operating system integration |
| Flutter | Planned desktop launcher and developer-facing interfaces |

[Explore the architecture →](docs/architecture/arquitetura.md)

---

## Performance

Aether aims to execute applications with as little compatibility overhead as possible.

Instead of treating every guest instruction as an operation that requires translation, Aether focuses on adapting specific incompatibilities between Android and the host.

### Current measurements

The initial TLS adaptation was measured on Apple M3 using the audited AET-014 benchmark.

| Operation | Native control | Aether adaptation |
| :--- | ---: | ---: |
| TLS read | 0.32 ns | 14.27 ns |
| TLS read/write pair | 0.32 ns | 28.14 ns |
| Callback window | 2.90 ns | 132.60 ns |
| Linker loading | 0.21 ms | 1.45 ms |

These measurements represent synthetic benchmark workloads, not complete application performance.

[Read the benchmark methodology →](tasks/014-tls-e-registros.md)

### Interpreted ART performance

The pinned APEX 0004 ran on the Mac and on the Android reference without rebuilding ART. For the references fixture, syscall tracing added a paired median of 51.65 ms. The sustained fixture ran the same bytecode with matching checksums in all three environments. Median process time was 2.48 s on Aether with tracing disabled, 2.10 s on Android with the same APEX and SemiSpace, and 2.06 s on the original Android ART with CMC. The clocks were measured separately, and the broader performance work remains conditional on measured bottlenecks. [Trace overhead](tasks/095-trace-configuravel.md) · [Guest clock costs](tasks/096-clock-gettime.md) · [Sustained throughput](tasks/097-throughput-art.md)

The Galaxy S21 Ultra provides a complementary physical Android 15 baseline with 4 KiB pages and its original interpreted ART. The existing 16 KiB Android Emulator remains the functional reference. The physical series records temperature, power, clock costs, native ARM64 execution and sustained ART separately. [Physical Android measurements](docs/engineering/referencia-fisica-s21.md)

A separate diagnostic build measures time in Linux syscall handlers and splits the Aether lifecycle into host preparation, guest initialization, Java execution, guest shutdown, and process reaping. Invalid clock identifiers now return `EINVAL` for the tested Android 15 contract. The measurements keep the existing clock route and separate blocking waits from projected service costs. [Runner and ART cost breakdown](docs/engineering/fronteira-mediacao-art.md)

On the M3, Mach protection queries and copies dominated the measured clock mediation cost. The localized Bionic and vDSO prototypes produced similar monotonic-clock medians with the existing guest-memory checks. Interpreted ART controls isolated aggregate workload costs for string conversion, allocation and uncontended monitors. AET-096 and AET-097 remain open. [Guest memory and ART diagnostics](docs/engineering/backend-memoria-convidada.md)

### Native execution performance

On Apple M3, the same ARM64 loop reached **99.77% to 100.21%** of native Mach-O throughput at the median across four runs from an already-loaded Android ELF. Two runs with Android Emulator stopped confirmed the median result. Across all runs, paired throughput p05 ranged from 82.94% to 94.98%. The report retains every sample and documents observed macOS stalls, system load, memory and swap activity, and the limits of the thermal checks. [AET-042 measurements and raw samples](tasks/042-bench-arm64.md)

### Code publication microbenchmark

AET-103 compared the real Aether reservation/load path with a controlled Android 15/16 KiB Bionic fixture and a signed static Mach-O carrier. In the final 1 MiB run, the warm p50 total publication pipeline was 187.5 µs on the Android emulator, 170.4 µs for Aether's conventional RW → RX loader (9.1% faster in this scenario; exploratory bootstrap interval), and 524.1 µs for experimental `MAP_JIT`. The Mach-O carrier's 22.8 µs is only a static-section mapping measurement, not dynamic publication. The Android reference runs under HVF on the same M3, not bare-metal; the host was on battery and recorded swap use under memory pressure. These are fixture-specific results, not general application or device-performance claims, and `MAP_JIT` remains off by default. [AET-103 report](tasks/103-publicacao-codigo-arm64.md) · [Raw JSON](tests/differential/resultados/aet-103-publication.json) · [Raw samples](tests/differential/resultados/aet-103-publication.tsv)

Aether's TLS adaptation has been optimized from 14.27 ns to 1.95 ns per read on Apple M3, reducing the measured cost by approximately 86%. The read/write pair went from 28.14 ns to 3.54 ns. Measured in the same session, the previous bridge costs 11.90 ns per dependent access and the optimized path 1.92 ns.

The optimized implementation uses specialized ARM64 assembly stubs and the Mach-O TLV calling convention, reducing temporary stack usage from 736 bytes to 32–48 bytes.

An isolated experimental implementation, which reads Darwin's private thread storage, achieved 0.81 ns per access. It is never used in production and serves only as a lower-bound reference for future research.

These results represent synthetic TLS microbenchmarks, not complete Android application performance. ShadowCallStack compatibility remains under investigation. With the macOS custom x18 ABI enabled, each TLS access currently costs about 12.5 ns.

[Read the optimization results →](tasks/090-otimizacao-tls.md#resultados)

### Future comparative benchmarks

Aether intends to measure:

- Application startup time.
- CPU and memory consumption.
- Native execution overhead.
- Graphics performance.
- Energy consumption.
- Flutter deployment and hot reload.
- Performance against Android Emulator and other compatibility layers.

No comparative application performance advantage has been established yet.

---

## Getting started

### Requirements

- Mac with Apple Silicon.
- Rust toolchain.
- Xcode Command Line Tools.
- Android NDK r28c for building test fixtures.

The differential test suite additionally requires the documented Android SDK and Android 15 ARM64 reference environment.

[Reference toolchain and environment](tasks/010-toolchain-e-regressao.md)

### Build Aether

```sh
git clone https://github.com/DIMAAGR/Aether.git
cd Aether

cargo build
```

### Inspect an Android APK

```sh
cargo run -- inspect path/to/application.apk
```

Inspect the application's package metadata, entry point, DEX files and native libraries without executing the application.

### Run the Native Probe

Build the controlled test fixtures:

```sh
tests/fixtures/build-all.sh
```

Execute the native ARM64 probe:

```sh
cargo run -- probe \
  tests/fixtures/native-probe/build/libprobe.so
```

The expected result is `42`, returned by native ARM64 code loaded and executed on the host.

### Execute native code from an APK

```sh
cargo run -- probe \
  tests/fixtures/probe-apk/build/probe.apk
```

This executes the controlled native probe extracted from the APK. It does not start an Android Activity.

### Run the tests

```sh
tests/verify.sh
```

Run the differential suite against the Android reference environment:

```sh
tests/verify.sh --android
```

[Testing and environment setup →](tests/differential/README.md)

---

## Roadmap

M02 is complete for the System Probe profile. The pinned Android linker and Bionic libraries loaded the same ARM64 executable on an Apple M3 and the Android reference, and both exited with status 40. The differential suite also verifies descriptor ownership, file-backed RX mappings, live linker protections, signal context and resumption, and thread identity and futex behavior. Aether preserves W^X and rejects the audited ShadowCallStack sequence before loading. [M02 evidence](tests/differential/resultados/m02-bootstrap-android15-16k.json) · [Bootstrap and TLS measurements](tasks/012-bionic-e-linker.md#resultado-do-m02)

M03 has verified original Bionic namespaces, the APK compatibility diagnostic, and the first interpreted DEX on macOS ARM64. With the standard loader and original Bionic, the audited high-heap ART APEX runs DexProbe and matches the Android reference for return, exceptions and exit codes. Guest ProcFS and Bionic thread creation passed a separate differential fixture. Guest `status` and `smaps_rollup` now report scoped memory measurements. Every garbage-collector consumer of the large-object bitmap was audited. The fix passed an isolated test with the same ELF on the Android reference and on macOS. The incremental Colab build changed only the two `libart.so` files in the APEX. On macOS, the rebuilt APEX matches Android for roots, write barriers across five moving collections, heap verification before and after each collection, and recovery of a 64 MiB large object. Collection counts and the Java heap match the same binary running on the emulator. GC pauses are 1.7–1.9× longer. Host-process time also includes the runner, its syscall trace and mediated `clock_gettime`. AET-024 is complete. ADR 015 consolidates the high-heap variant as the route for the conventional runner. The Wine-inspired provisioned low-heap layout remains an independent, optional route. All three M03 tasks are done. Closing the milestone still requires the roadmap's comparison of DEX resolution failures, which no fixture covers yet. [AET-024 limits](tasks/024-alternativas-art.md#limites-atuais) · [Rebuilt APEX results](tasks/evidencias/023-apex-0004.txt) · [Bitmap audit](tasks/evidencias/023-bitmap-consumidores.txt) [M03 results](tasks/023-dex-interpretado.md) · [CPU and memory baseline](docs/engineering/baseline-heap-art.md) · [Colab build recipe](tests/fixtures/dex-probe/art_high_heap/COLAB.md)

The native regression suite passed 133 conventional tests, 30 Colab recipe tests, and all 72 expected differential classifications, including 61 equivalent outcomes and 11 of 11 security checks. The unit and integration tests that check freed memory intervals were stabilized for parallel execution: 100/100 consecutive `cargo test --all-targets` runs passed, with and without `jit-publication`. [AET-094](tasks/094-testes-instaveis-intervalo.md) · [Conventional results](tasks/evidencias/023-apex-0004.txt) · [Differential results](tests/differential/resultados/m03-native-android15-16k.json)


Aether follows an incremental roadmap, where each milestone establishes new compatibility contracts before expanding application support.

| Milestone | Goal | Status |
| :--- | :--- | :--- |
| M00 | Native Execution | ✅ Complete |
| M01 | Native Compatibility | ✅ Complete |
| M02 | System Compatibility | ✅ Complete |
| M03 | Managed Runtime | 🟡 Tasks done, closure pending |
| M04 | JNI Integration | 📋 Planned |
| M05 | Android Application Lifecycle | 🚧 Initial work |
| M06 | Graphical Application | 📋 Planned |
| M07 | Flutter Compatibility | 📋 Planned |
| M08 | Real Application Compatibility | 📋 Planned |
| M09 | Application Management | 📋 Planned |
| M10 | Developer Workflow | 📋 Planned |

The complete milestone progress is maintained separately from this README.

[Live milestone progress](MARCOS.md) · [Technical roadmap](docs/roadmap/roadmap.md) · [Development board](tasks/README.md)

---

## Desktop integration vision

The proposed desktop experience includes installing original APKs, macOS launchers, persistent app data and portable application containers.

### Independent application sessions

Each app would have a native window and an independent worker. The proposed isolation would let other sessions keep running if one worker crashes. WhatsApp, Minecraft and Mercado Livre are illustrative examples with unverified compatibility.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/multi-session-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/multi-session-light.svg">
  <img alt="Proposed independent app sessions on macOS. Three illustrative apps have separate windows, worker processes and app resources. Each worker uses shared host infrastructure within its permissions." src="assets/diagrams/multi-session-light.svg" width="920">
</picture>

### Native host integration

In the proposed file picker flow, an Android document request opens a native macOS picker. Aether would grant access only to the selected document and return its content URI. Canceling would grant no new access.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/native-file-picker-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/native-file-picker-light.svg">
  <img alt="Proposed macOS file picker flow. An Android PDF request opens NSOpenPanel. Selecting a file returns a content URI with a scoped grant. Canceling returns RESULT_CANCELED." src="assets/diagrams/native-file-picker-light.svg" width="920">
</picture>

### For developers

The long-term goal is to integrate with existing development tools without requiring modifications to the Flutter SDK.

```text
        Android Studio / VS Code
                  │
          Android / Flutter SDK
                  │
         ADB-compatible tooling
                  │
              Aether CLI
                  │
            Aether Runtime
                  │
          Android Application
```

Planned capabilities:

- `flutter run`
- Hot reload and hot restart
- Flutter DevTools
- ADB discovery and installation
- Logcat
- Debugging and port forwarding
- Headless execution
- Automated application testing
- CI integration

### Aether application containers

The planned `.aet` format will represent an installed Android application and its associated execution environment.

```text
Application.aet/
├── Original APK and splits
├── Application metadata
├── Private application data
└── Execution configuration
```

The final container structure will be defined by its own specification.

Aether aims to support portable, persistent and disposable environments, with optional native macOS launchers.

[Application management and execution modes →](docs/architecture/aplicativos.md)

---

## Security

Native execution introduces important security responsibilities.

Aether currently uses:

- Audited test artifacts.
- Host-enforced memory protections.
- W^X enforcement.
- Explicit memory ownership.
- Supervised child processes.
- ELF and APK input validation.
- Differential security regression tests.

Process isolation alone is not a complete security sandbox.

On macOS 27.0, the experimental ad hoc App Sandbox bundle ran the Native Probe from its own resources and denied the worker access to an identical copy outside the bundle. With Hardened Runtime enabled, macOS denied execution at the ELF entry point even after the page became read-execute. [Runner signing and isolation results](tasks/037-perfil-runner-macos.md)

A follow-up investigation traced that denial to the code-signing requirement on executable pages. In isolated fixtures under Hardened Runtime, `MAP_JIT` with the `allow-jit` entitlement published code, ran it on another thread and invalidated it, also inside App Sandbox. A signed Mach-O mapped into the image reservation ran only when library validation was satisfied, which ad hoc signing achieved only with `disable-library-validation`. As an experimental control, `allow-unsigned-executable-memory` ran the current Native Probe and Bionic bootstrap unchanged. The production runtime keeps its current signing and entitlements. The recommended strategy is a proposal, and notarization is still untested. [Code publication results](tasks/092-publicacao-codigo-hardened-runtime.md) · [Strategy and comparison with Wine, QEMU, OpenJDK and others](docs/research/codigo-executavel-macos.md)

A follow-on step integrated `MAP_JIT` into the memory backend behind the `jit-publication` feature, off by default, with the copy loader kept as the baseline and control. The memory representation now separates the kernel-reported protection (`rwx`), the publication mechanism (the `MAP_JIT` tag), and the effective per-thread protection (`r-x`); the tag alone is not proof of W^X. The functional contracts — segments, `MAP_FIXED`, relocations, RELRO, TLS, x18 and the full Bionic bootstrap — passed in both variants, including under Hardened Runtime with App Sandbox and `allow-jit`, failing closed with a clear diagnostic without the entitlement, and the differential suite reproduced its 72 expected classifications. The security validation is incomplete and inconclusive: experiments with native code that opens its own write window changed published code in some profiles, so per-thread W^X is not a boundary against untrusted guest code; containment relies on process separation and App Sandbox. The feature stays off by default and is not promoted to production. [Experimental MAP_JIT publication](tasks/093-publicacao-jit-experimental.md)

Filesystem, network, IPC, application permissions and third-party APK admission require further implementation and validation.

> [!CAUTION]
> Do not use the current experimental runtime to execute untrusted third-party APKs or native libraries.

[Security and engineering guidelines →](docs/engineering/engenharia.md)

---

## Documentation

| Topic | Documentation |
| :--- | :--- |
| Project vision | [Technical strategy](docs/foundation/estrategia.md) |
| Architecture | [System architecture](docs/architecture/arquitetura.md) |
| Worker ABI | [Five direct C calls, frame fingerprints and verified worker lifetime](tasks/104-contratos-origem-worker.md) |
| Supervision and diagnosis | [Public types, API reexports and stability results](tasks/106-contratos-supervisao-diagnostico.md) |
| ELF loader and runner | [Segment mapping, binding, bounded inputs and streamed reports](tasks/107-estrutura-loader-runner.md) |
| ARM64 process entry | [Initial stack, entry ABI and checked image offsets](tasks/108-entrada-processo-offset.md) |
| Linux guest address space | [Mapping ownership, image authorization, pins and ProcFS](tasks/109-ownership-memoria-observacao.md) |
| Darwin VM and signals | [Darwin VM ownership, Linux signal frame, native context projection and direct x18 restore verified](tasks/111-contexto-sinais-vm.md#fechamento-do-lote-8) |
| Linux runtime | [Static dispatch, file descriptors, clocks, thread identity and synchronization](tasks/110-responsabilidades-linux.md) |
| ARM64 integration | [TLS window, emitter, ART catalogue and statically linked ARM64 bridges verified](tasks/112-integracao-estatica-arm64.md#retomada-e-fronteira-aceita) |
| Worker composition | [Static preparation and ownership of the disposable worker](tasks/113-composicao-worker.md) |
| ZIP and APK | [Directory parsing, bounded extraction, package inventory and inspection](tasks/114-estrutura-zip-pacote.md) |
| QuickCore migration results | [Validated source tree, commits, regression and performance evidence](docs/engineering/quickcore-migration-results.md) |
| QuickCore · ADR 017 | [Audit of 79 source files and the ARM64 worker ABI](docs/research/architecture-audit.md) · [Approved target structure and ownership](docs/research/architecture-proposal.md) · [Incremental migration and acceptance criteria](docs/research/architecture-migration.md) |
| QGK | [Architectural principles](docs/architecture/qgk.md) |
| Roadmap | [Technical roadmap](docs/roadmap/roadmap.md) |
| Progress | [Milestones](MARCOS.md) |
| Compatibility | [Compatibility matrix](docs/compatibility/matriz.md) |
| Android contracts | [Contract catalog](docs/compatibility/contratos.md) |
| Decisions | [Architecture Decision Records](docs/decisions/decisoes.md) |
| Testing | [Differential test suite](tests/differential/README.md) |
| Regression baseline | [M00 baseline](docs/engineering/baseline-m00.md) |
| Research | [Ecosystem research](docs/research/ecosystem/README.md) |
| ART on macOS | [High-address heap research](docs/research/art-high-heap.md) · [Optional low-address provisioning](docs/research/art-layout-macos.md) · [Isolated ART APEX build research](docs/research/art-mainline-build.md) · [Colab build recipe](tests/fixtures/dex-probe/art_high_heap/COLAB.md) |
| Experimental MAP_JIT diagnostics | The write check now runs on the publishing thread. All 500 suite runs observed the required SIGBUS. The cause of the earlier normal exits remains undetermined. [Test and historical limits](tasks/117-diagnostico-teste-map-jit.md#verificação-no-processo-publicador) |
| Executable code on macOS | [Code publication under Hardened Runtime](docs/research/codigo-executavel-macos.md), [experimental MAP_JIT](tasks/093-publicacao-jit-experimental.md) and [Android/Mac performance comparison](tasks/103-publicacao-codigo-arm64.md) |
| Risks | [Research and risk register](docs/research/registro.md) |
| Development | [Task board](tasks/README.md) |
| Engineering | [Repository rules](RULES.md) |

---

## Contributing

Aether welcomes contributions from developers interested in:

- ARM64 and low-level systems programming.
- Rust and Assembly.
- Android internals and AOSP.
- ELF loading and ABI compatibility.
- Bionic and ART.
- Operating system interfaces.
- Graphics and rendering.
- Flutter and Android development tooling.
- Security and performance engineering.

Before submitting architectural changes, please review the existing decisions, compatibility contracts and engineering guidelines.

Bug reports and compatibility investigations should include reproducible evidence whenever possible.

[Open an issue](https://github.com/DIMAAGR/Aether/issues) · [Development tasks](tasks/README.md) · [Contributor guidelines](AGENTS.md)

---

## Why Aether?

The name Aether was inspired by **The Aether**, the Minecraft mod that introduced a new dimension beyond the familiar world.

For this project, the name represents a similar idea: opening a gateway between two different environments.

Android applications should not have to remain confined to the operating system they were originally built for.

Aether is an attempt to create that bridge.

A different world. The same application.

This project is independent and is not affiliated with Minecraft, Mojang, Microsoft or The Aether mod.

---

<div align="center">

**AETHER**

Between worlds. Beyond platforms.

Built for the curious. Engineered for native execution.

If you find this project interesting, consider giving it a ⭐.

[GitHub](https://github.com/DIMAAGR/Aether) · [Roadmap](docs/roadmap/roadmap.md) · [Issues](https://github.com/DIMAAGR/Aether/issues)

</div>
