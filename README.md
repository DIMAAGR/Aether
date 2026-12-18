<!-- Aether Project -->
<div align="center">

<img src="assets/aether-mark.png" alt="Aether" width="116">

# Aether

**Between worlds. Beyond platforms.**

A native Android compatibility layer for desktop operating systems.

![Status](https://img.shields.io/badge/status-experimental-orange?style=flat-square)
![Platform](https://img.shields.io/badge/platform-macOS-black?style=flat-square&logo=apple)
![Architecture](https://img.shields.io/badge/architecture-ARM64-blue?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-orange?style=flat-square&logo=rust)
![Assembly](https://img.shields.io/badge/Assembly-ARM64-6366f1?style=flat-square)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue?style=flat-square)](LICENSE)

[Overview](#overview) • [Compatibility](#compatibility) • [Getting Started](#getting-started) • [Architecture](#architecture) • [Desktop Integration](#desktop-integration-vision) • [Roadmap](#roadmap) • [Kanban](https://github.com/users/DIMAAGR/projects/1/views/2) • [Contributing](#contributing)

</div>

---

## Overview

**What if Android applications could run directly on your desktop?**

Aether is an open-source compatibility layer designed to execute original Android applications on desktop operating systems without booting a guest Android kernel or running a full virtual machine.

Inspired by Wine, Aether aims to provide the operating system contracts that Android applications expect while executing compatible machine instructions directly on the host processor.

The project starts with **macOS on Apple Silicon**, with Windows as a long-term target.

> [!IMPORTANT]
> Aether is experimental. Four signed Android APKs (Hello, Counter, Input and Layout) have run in native macOS windows. The [M06 acceptance report](tasks/evidencias/118/lote-m06.md) records all **5 tasks, 25 criteria and 43 graphical checks**, plus 32 M05 checks and the M00 regression. Third-party execution remains gated by [APK admission](tasks/062-admissao-apks-terceiros.md).

### Current milestone · Post-M06

[1 of 19 tasks complete](MARCOS.md) · [Kanban](https://github.com/users/DIMAAGR/projects/1/views/2) · [Roadmap](https://github.com/users/DIMAAGR/projects/1/views/3) · [Exit criteria](docs/research/consolidacao-pos-m06.md#saída-do-pós-m06)

QuickCore resolves the installed launcher and controls admission. The current launch path still uses SystemServer, Android user readiness, an auxiliary ART process and parts of WindowManagerService. The next work targets those dependencies while preserving protected storage, authorization and native window ownership. M07 remains blocked until this campaign and native app stabilization pass.

| Counter on Apple Silicon | Observed time | Measurement boundary |
| --- | ---: | --- |
| Installed package | **8.56 s** | CLI request to first Metal presentation |
| Temporary APK | **52.42 s** | Installation through shutdown, including three preparation sessions and a one-second window hold |

Run `1a7ed01bf7` covers two different operations. [Installation audio startup](tasks/140-servicos.md#instalação-visual-e-áudio-lógico) fell from about 11.1 s to 64–85 ms. Complete temporary runs varied from 52.42 to 59.19 s. The [CLI checks](tasks/135-cliente.md#abertura-temporária-e-instalada) and M00 passed. Full M05 and M06 regression on the latest changes remains pending.

[Visual provisioning](tasks/125-qgk-servicos-sob-demanda.md#resultado-do-perfil-de-preparação) in a later Counter trial took 22.01 s across three sessions, down from 29.15 s. The full temporary run took 48.27 s. The installed launch took 9.20 s. Both are individual observations under uncontrolled host load.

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
| JNI integration | ✅ [Java to native JNI probe](tasks/025-jni-minimo.md) |
| Android Framework | Activity lifecycle verified on the [hosted profile](tasks/031-activity-headless.md) |
| Graphics and input | AppKit, Metal, pointer, keyboard, resize and independent window shutdown verified on controlled APKs |
| Flutter compatibility | 📋 Planned |
| Application installation | Signed probes on a provisioned environment |
| Developer tools | [Rust test dashboard](tasks/131-dashboard.md) in development. ADB integration remains planned. |

Implemented capabilities are currently limited to controlled, audited artifacts and the documented compatibility profile.

### Application compatibility

| Application | Technology | Compatibility |
| :--- | :--- | :--- |
| Aether Native Probe | C / ARM64 | ✅ Working |
| Aether Probe APK | Android / Native C | ✅ Native ELF only |
| ShadowCallStack Probe | ARM64 / SCS | ❌ Known failure |
| Hello, Counter, Input and Layout | Java / Android SDK 35 | [Controlled graphical flows on macOS](tasks/evidencias/118/lote-m06.md) |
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

[ADR 031](docs/decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor) defines how apps in the same environment will share Android services while keeping separate processes and private data. Multi-app operation, idle resource targets and optional launchd activation await [AET-125](tasks/125-qgk-servicos-sob-demanda.md) after M06.

AET-104 through AET-114 completed the QuickCore migration defined by ADR 017. The diagram shows the five source areas, with Services as a conceptual group within QuickCore. AET-112 verified the five direct calls from the ARM64 worker bridges to Linux. [Migration results](docs/engineering/quickcore-migration-results.md) · [ARM64 bridge evidence](tasks/112-integracao-estatica-arm64.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/diagrams/architecture-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/diagrams/architecture-light.svg">
  <img alt="Aether source architecture. The CLI enters through Interfaces. QuickCore composes guest Subsystems and uses Shared and macOS Platforms. Services is a conceptual QuickCore group. ARM64 worker bridges call Linux directly." src="assets/diagrams/architecture-light.svg" width="920">
</picture>

### Core principles

#### Native execution first

Compatible guest instructions should execute directly on the host processor. Adaptation is introduced only where operating system or ABI differences require it.

#### Host Native First

For each Android contract, Aether evaluates native host capabilities first and uses them where testing establishes equivalent behavior and security. Guest semantics stay in the subsystems, so a future Windows backend can use its own native APIs. The ADR covers runtime infrastructure as well as desktop integration. [ADR 018](docs/decisions/decisoes.md#adr-018--host-native-first--native-capability-reuse) · [Capability matrix](docs/compatibility/host-native-first.md)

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

The [post-M06 campaign](docs/roadmap/roadmap.md#prioridade-atual) measures startup, input latency, presentation and idle resources. Cold launch below 500 ms and warm launch below 100 ms remain targets. [Counter traces](tasks/evidencias/135/catalog.jsonl) show the launch client now makes six Java Binder calls instead of eight. Host load varied across runs, so the timing data cannot isolate the effect of that change.

[Build 41](tasks/149-confinamento-hospedado.md#build-41--calculadora) opens the first third-party APK, the maintainer's Fossify Calculator 1.4.0, through the same confined app worker as the SDK fixtures. Its window shows the display and the full keypad ([first frame](tasks/evidencias/118/calculator-b41-first.png)). It closes cleanly. The reviewed admission row now pins the app's targetSdkVersion (36), and the Core, installd receipt and zygote all require that exact value. Two missing Android behaviours surfaced and were fixed for every app. SystemServer now receives the rest of Android 15's `init.environ.rc` exports, read from the reference image. `EXTERNAL_STORAGE` was missing, and StorageManagerService crashed the app. Creating a directory on the absent external volume now fails with Linux's ENOENT instead of stopping the process, so `getExternalFilesDir` reports the volume as unavailable, as on a device. The functional battery (keys, calculation, persistence, reopen) is planned as a generic scripted-input instrument in build 42.

[Build 42](tasks/149-confinamento-hospedado.md#build-42--roteiro-funcional-genérico) runs a functional battery on the Fossify Calculator through a generic scripted-input instrument. `AETHER_APP_SCRIPT` takes a text script for any admitted app, with these steps: `tap`, `expect` (on-drawable OCR), `match` (a pixel digest of a region), `snapshot`, `wait` and `close`. It works only in the `counter-audit` presenter build, which never captures the desktop or posts global events. In the confined app worker, the calculator types 7 + 8, shows "7+8", computes 15 and saves the history. A second session computes 9 × 8 = 72. A read-only check of a copy of the database finds both rows with `integrity_check=ok`. A malformed script, an expectation the app never shows and a wrong digest each fail the session for their own reason. Three missing behaviours were fixed for every app:
- uncontended `fcntl(F_SETLKW)`, used by androidx's `ProcessLock`;
- the SQLite JNI registration in the visual worker's app process;
- shared read-write mappings of the app's own SQLite WAL index (`*-shm`). This reuses the SystemServer recovery-index grant: one 32 KiB region at a time, private files only, the volume writer lease and no shrinking under a live view.

Results are checked by pixel digest because this host's text recognition failed in accurate mode, and fast mode does not read short numbers. The history dialog opens in the app, but the presenter composes one window per frame, so secondary windows are recorded as a new gap.

[Build 43](tasks/149-confinamento-hospedado.md#build-43--lista-de-aplicativos) adds `aether list apps [--json]`. It lists every admitted app (SDK fixtures and reviewed third-party rows) with its version, origin and installation state. An install counts as committed only when its launcher record, published last, exists. The command takes no lock, so an open app stays open. Interfaces such as the engineering Studio and future `.app` launchers can read this list instead of parsing the admission files.

**Build 50 · fixture `media` ([AET-153](tasks/153-mediaplayer-system-server.md)).**

- Sexto probe SDK, `dev.aether.probes.media`, assinado pela autoridade local da fixture de isolamento. Uma sonda JNI informa qual biblioteca atende cada auxiliar de Binder que o `libmedia_jni` importa. Depois, num thread próprio, cria um `MediaPlayer` com um arquivo silencioso do app, sem nunca tocar.
- **Resultado no app:** o perfil não tem o `libmedia_jni.so`, e o `MediaPlayer` falha na inicialização da classe.
- **Queda esporádica do SystemServer:** o gatilho foi ligar o carregador do Mac, que faz o Android tocar o som de carga. A causa vem de o processo ter duas implementações de Binder e Parcel. A consolidação numa única, a original, segue pela [AET-156](tasks/156-binder-jni-canonico.md) ([ADR 080](docs/decisions/decisoes.md#adr-080--uma-implementação-canônica-de-jni-do-framework-por-processo)).
- **Auditoria arquitetural da AET-156 (só documentação):**
  - a composição de produção dos workers ainda vive num arquivo de laboratório (`tests/differential/m03.rs`);
  - o JNI de Binder existe em seis variantes compiladas;
  - as regras permanentes de dono único e de separação do laboratório estão no [ADR 081](docs/decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único).
- As cinco fixtures anteriores continuam com os mesmos digests.

**Build 49 · apresentador sem vsync na janela ([AET-152](tasks/152-latencia-de-interacao.md#build-49--lote-1-apresentação)).**

- Em janela, o `CAMetalLayer` deixa de esperar o próprio vsync, porque o WindowServer compõe a superfície inteira. Em tela cheia o vsync volta, para não haver tearing.
- O trecho do macOS, do `commit` até a tela, cai de 32–49 ms para cerca de 7,6 ms na mediana.
- O toque até a tela cai de cerca de 91 para 44,5 ms na mediana: 180 cliques intercalados.
- O segundo clique padrão leva de 39 a 49 ms (no build 47, de 84 a 98).
- A devolução do buffer na conclusão da cópia da GPU (C2a) foi medida sem ganho e revertida.
- O perfil amostrado mostra o app quase sempre à espera. O clique do Android é postado para depois do quadro do estado pressionado: são dois quadros, como no Android de referência. Já o ART não domina.
- Matriz 49a 52/52 (o `calc-input` foi repetido depois de uma perda de foco do host), auditorias 11/11.
- A AET-152 fica pausada com este resultado, por decisão do mantenedor. Digitação, atrace e coordenação de vsync seguem para a [AET-155](tasks/155-latencia-continua.md), futura.

**Build 48 · instrumentos de latência ([AET-152](tasks/152-latencia-de-interacao.md#decomposição-medida-build-48-cliques)).** Sem mudança de comportamento: só a auditoria `counter-audit` ganha N cliques com intervalos aleatórios, uma linha do tempo única (relógio do convidado, calibração interpolada) e marcas do SurfaceFlinger Rust.

- Em 160 cliques, a mediana total é de 106 ms. A parte do Aether é de 57 ms, dos quais 46 ms ficam no app entre a injeção e o enfileiramento.
- O macOS leva 32 ou 49 ms do `commit` à apresentação, conforme o estado do sistema.
- O SystemServer leva de 3 a 4 ms. Relay, Binder e socket, menos de 0,5 ms.
- No A/B, a layer sem vsync leva o trecho do macOS a cerca de 10 ms.

**Build 47 · liberar o exibido na trava ([AET-143](tasks/143-quadros.md#resultado-do-build-47)).**

- O buffer exibido volta ao produtor quando o sucessor é travado, como no `releasePendingBuffer` do Android 15. Não espera mais a apresentação.
- A fila do BBQ deixou de se formar. O clique no Counter vai do toque à tela em **84–98 ms** nas oito medidas (era 182–198 ms no build 45), com a parte do Aether em 52–65 ms. Isso cumpre a [meta de 30 fps](tasks/143-quadros.md#metas-de-latência-por-taxa-de-quadros-pedido-do-mantenedor-18122026). As metas de 60 e 120 fps têm frentes planejadas.
- Matriz 47a 52/52, auditorias 11/11.

**Build 46 · travar o mais recente ([AET-143](tasks/143-quadros.md#resultado-do-build-46)).**

- Um quadro ainda não oferecido ao Metal e substituído por outro mais novo volta ao produtor com `onReleaseBuffer`, como no `Layer::setBuffer` do Android 15. Seus callbacks completam com o quadro travado.
- A auditoria `visual_frames.py` confere cada descarte.
- O clique feito sem quadros em fluxo caiu de 182–198 ms para **102–107 ms**. Com quadros em fluxo continua em 188–202 ms, porque a fila do BBQ fica cheia enquanto a liberação do quadro exibido só chega na apresentação. A correção está planejada para o build 47.
- Matriz 46a 52/52, auditorias 11/11.

[Build 45](tasks/150-camada-linux.md#build-45--outside-por-janela) applies the same windowed lookup to the check for host memory outside the guest's mappings. It also records two investigations:

- **Click latency** ([AET-137](tasks/137-gestos.md#clique-até-a-tela-no-build-45--18122026)). A click on the Counter reaches the screen in 182–198 ms. About 150 ms of that is frames waiting in a first-in, first-out queue that the presenter drains at only 30 frames per second, because it keeps one frame in flight until macOS reports it presented (about 32 ms later). The Android interpreter is not the bottleneck there. The fix belongs to [AET-143](tasks/143-quadros.md).
- **Classpath read-ahead** ([AET-151](tasks/151-leitura-antecipada-classpath.md)). Asking macOS to prefetch the classpath jars brought no measurable gain, so it was removed.

Matrix 45a passed 52/52 and the audits 11/11. The affected cases were rerun after the read-ahead was removed and passed 11/11.

[Build 44](tasks/150-camada-linux.md#resultado-do-build-44) reduces the cost of the Linux layer when the ART calls into it. Every syscall pointer is validated against the guest's mappings. That lookup was a linear scan under the global memory lock and is now a binary search. Unmapping now touches only the mappings it meets. A randomized equivalence test against the linear scan and the existing refusals (gaps, partial ranges, futex words in file mappings, the tail) keep the contract unchanged. The comparison ran 10 interleaved Counter sessions per regime, with two binaries that differ only in this code:

- StartServices: median from 4926 to 4127 ms, p95 from 5252 to 4564 ms.
- Preparation to first frame: median from 9299 to 8216 ms, p95 from 11 056 to 9315 ms.
- Pointer validation in the SystemServer CPU profile: from 7.3% to 0.1%.

Matrix 44a passed 52/52 and the audits 11/11.

[Build 40](tasks/149-confinamento-hospedado.md#build-40--admissão-genérica) replaces the five-fixture enum on the visual path with one admission registry. It holds the signed SDK fixtures plus reviewed third-party rows in `admitted-apps.lock`. Admitting an app is a reviewed row, never code. The Core checks digest, package, versionCode, the first enabled launcher (aliases included), sharedUserId, extra processes and native ABI, and names the item it refuses.

[Build 39](tasks/149-confinamento-hospedado.md#build-39--artd-e-dex2oat) confines artd with a Core-composed profile limited to its own artifacts. A locked macOS session is now reported as blocked, not as a guest failure.

[Build 38](tasks/149-confinamento-hospedado.md#resultado-do-build-38) runs an APK's own native code inside the confined app worker. The fifth fixture, an isolation probe, makes raw Linux system calls from its library. Host files stay out of reach, the network and the parent process are refused, and its own private data works, all with the answers of a reference Android app without INTERNET. A library that tries a Darwin system call is refused when it loads, and the app keeps running. Each app now gets its own private data directories under its own uid and SELinux level, and nothing else of /data. Matrix 44/44, audits 11/11, also with two apps in two sessions at once. Admitting the native code costs about 0.1 ms per launch.

[Build 37](tasks/149-confinamento-hospedado.md#resultado-do-build-37) removes the four-fixture tables from the visual launch path. The Core now sends the package and launcher from its pinned catalog record to the SystemServer probe, which checks them in PackageManager. Matrix 41/42, with one intermittent window revocation that passed three times on its own. Launch time and confinement cost stayed within build 36's range. This clears the way for a fifth, native isolation probe.

[Build 36](tasks/149-confinamento-hospedado.md#resultado-do-build-36) confines the hosted app worker on the host. The Core composes a deny-by-default profile per session and app. The worker applies it with `sandbox_init` before loading the Android linker and refuses to continue if it does not take effect. Reads are limited to verified artifacts and the session's own logs. Writes are limited to the app's private data. Network, `fork` and `exec` are denied. Applying the profile took 11.8 to 14.8 ms, and launch time stayed within build 35's range. Guest-originated negative controls come next.

[Build 35](tasks/148-sessao-rust.md#resultado-do-build-35) makes the Rust Core check the app's exact `packages.list` record after every successful hosted session. The presenter now waits for a covered window to become visible again instead of failing the session on dropped frames. A refused user-settings check now names the setting, never its value. The final matrix passed after a formatting fix, and the [calculator battery](tasks/evidencias/118/external/calculator-b35.jsonl) matched build 34. Third-party execution now waits for [hosted worker confinement](tasks/149-confinamento-hospedado.md) ([ADR 079](docs/decisions/decisoes.md#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros)).

[Build 34](tasks/148-sessao-rust.md#resultado-do-build-34) sends the Rust catalog record during hosted installation too. The Python adapter no longer starts the SDK `apksigner` JVM there, which took 0.7 to 1.8 s in isolation. Android's own PackageInstaller still verifies the signature. The full matrix passed 42/42.

[Build 33](tasks/148-sessao-rust.md#resultado-do-build-33) makes the Python adapter take the app package name from the Rust Core catalog record during preparation and launch, instead of deriving it from fixture tables. The full matrix passed 42/42.

[Build 32](tasks/148-sessao-rust.md#resultado-do-build-32) has the Rust Core read the installd data receipt directly, without the Python adapter relaying it. Package checks no longer trust file status-change times alone. They require identical content. The full matrix passed 42/42 on repetition.

[Build 31](tasks/148-sessao-rust.md#resultado-do-build-31) keeps the hosted Android volume locked from resolution through teardown. Both a legacy volume client and a second CLI were blocked during the concurrency checks. The Python adapter still manages Android startup and shutdown.

[Build 30](tasks/141-reuso.md#resultado-do-build-30) excludes four laboratory DEX files from hosted Binder exports. All 17 audited publications kept the differential fixtures out of the guest while preserving the private source tree.

[Build 29](tasks/141-reuso.md#resultado-do-build-29) indexes the visual library catalog once per worker. Counter mapped all 195 HWUI libraries and all 34 exported JARs in three launches. Catalog selection was faster in isolation. End-to-end launch times were higher in this sample.

[Build 28](tasks/141-reuso.md#resultado-do-build-28) verifies worker artifacts in chunks of up to 64 KiB and hands off the same open file. Both the provider and SystemServer verified all five APEX files in each of seven sessions.

[Build 27](tasks/141-reuso.md#resultado-do-build-27) narrows the file set for the hosted Service Manager and APEX provider. Each worker skipped 19 JARs and 20 shared libraries in the Counter trials. The Android runtime and differential harness keep their full snapshots.

On setup and visual launch, [build 26](tasks/141-reuso.md#resultado-do-build-26) publishes four verified APKs in one manifest update after the user volume is locked. This removes 13,014,500 bytes of duplicate SHA-256 input on a cache hit. Earlier workers receive the initial manifest. Installation keeps the original sequence.

[Build 17 artifact verification](tasks/141-reuso.md#verificação-de-artefatos-em-blocos) streams SHA-256 checks in up to 64 KiB per read. The four locked APEX containers averaged 53.49 ms per set, down from 66.60 ms on the same host.

[Build 16 producer timing](tasks/135-cliente.md#notificação-do-produtor) placed over 99% of the wait for the notification before the first service offer in all five measured sessions.

[Temporary startup breakdown](tasks/134-prontidao.md#decomposição-do-preparo) covers 12 setup sessions. In the four final checks, the interval from SystemServer launch to storage confirmation accounted for 69–78% of setup time.

[Build 15 startup measurements](tasks/135-cliente.md#resultado-do-build-15) separate audio and storage waits from checks in the supervisor. [Rust byte search](tasks/141-reuso.md#resultado-do-build-15) saved 1.12 ms per pair of searches in a replay of four logs. End-to-end launch improvements remain unverified.

[Counter startup analysis](tasks/134-prontidao.md#resultado-dos-sete-lotes) found that installation and user setup accounted for 76–84% of elapsed time from session preparation to app attachment in three successful temporary launches. [SQLite concurrency checks](tasks/138-wal.md#concorrência-e-custo-de-abertura) verified reader isolation, checkpoint contention and release of the mapped WAL index using two macOS SQLite processes and a disposable database.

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

### Run Counter on a provisioned Mac

Use the [pinned Android artifacts and signed fixtures](tests/differential/README.md) on Apple Silicon. A fresh source checkout alone cannot run these commands.

```sh
cargo build --release --locked --features keystore
# Open a previously installed fixture
./target/release/aether run dev.aether.probes.counter
# Run the signed APK in a disposable environment
./target/release/aether run target/differential/visual-probes/ref-m05-close4/counter.apk
```

<details>
<summary>Launch checks, logs and engineering evidence</summary>

[First-frame checks](tasks/evidencias/118/primeiro-quadro.md) · The macOS presenter defers close and resize until the first Metal receipt. The lab can repeat early closure with `aether test visual --early-close <installed-hello-volume>`.

[QuickCore ownership](tasks/evidencias/125/README.md) covers offline launcher resolution for the four pinned fixtures, supervised finish and explicit loss of an admitted Activity. Android still provides package policy, unlock, task management and window placement.

The [Rust session migration](tasks/148-sessao-rust.md) covers Binder, artd, installer clients, SystemServer, the app process, property snapshots, Android binary XML, package validation and log readiness. [Both Counter launch paths](tasks/evidencias/148/2712b125ce.jsonl) passed with native system packages and verification of four role APEX modules in build 12. Build 13 adds per-boot properties, hardware service declarations and the artd mount list. Build 14 registers for process exit before stopping services on macOS. [Installed Counter](tasks/evidencias/148/2bd48e055d.jsonl) passed. [Temporary Counter](tasks/evidencias/148/1bb8f1fc4f.jsonl) passed on retry after an unexpected lmkd reconnect. Launch orchestration and development test campaigns still require Python.

The [Counter recovery test](tasks/138-wal.md#resultado-da-interrupção-no-android) preserved the previous SQLite commit after interrupting an Android WAL write. [Three CLI checks](tasks/evidencias/138/cli-d7dbdc0b51.jsonl) passed for the build, installed Counter and temporary Counter. Keystore authorization remains open.

[Post-M06 campaign](docs/research/continuidade-pos-m06.md) · [Worker ownership](tasks/144-compartilhamento.md) · [Graphics transport](tasks/145-transporte.md) · [Measurement matrix](tasks/146-escala.md). The [44-case graphical run](tasks/evidencias/142/m06-fee3d7114d.jsonl) predates the [focused Counter validation](tasks/evidencias/135/slice-2d86c3908b.jsonl). Replay recorded frames, OCR and pixels without opening windows with `python3 tests/differential/visual_replay.py`.

[Live resize checks](tasks/142-janelas.md) use `./target/release/aether test m06 --only v6-resize` for offscreen coverage and `--only v6-layout` for the Android fixture. During a geometry change the previous frame temporarily fills the window and its edges can be cropped until the new frame arrives.

The [Counter CLI checks](tasks/135-cliente.md#abertura-temporária-e-instalada) passed for both an installed package and a temporary APK. The catalog path used six Java Binder calls in the launch client, down from eight. Temporary setup still required three preparation sessions.

The installed visual launch now verifies [private storage receipts](tasks/139-chaves.md#confirmação-privada-de-installd) from installd for volume readiness and app identity. The Counter check passed. Startup improvement remains unproven.

[Post-M06 exit criteria](docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) keep M07 gated on structural and interactive performance. The installed [Counter](tasks/136-workers.md) used 16 supervised child processes, down from 17, with ANGLE acquired on demand. The [text classifier](tasks/140-servicos.md) was omitted for reviewed label-only profiles. [Gesture measurements](tasks/137-gestos.md) distinguish immediate and spaced clicks. SystemServer, user readiness and the launch VM remain on the path.

[Counter execution audit](docs/research/counter_execution_audit.html) · [AET-133](tasks/133-correlacao-counter.md) verified gesture correlation and loss recovery. All [43 M06 cases](tasks/evidencias/043/133/m06-c9fe61fcb2.jsonl) and [42 M05 cases](tasks/evidencias/043/133/m05-62835fb34e.jsonl) passed, including the M00 baseline. Two installed runs reached the first Metal frame in 8.767 s and 11.021 s after command entry. Preparing AppKit offscreen reduced the median first-packet-to-display interval from 365 ms to 116 ms in a four-run experiment. Separate gesture checks verified 0 → 1 → 2 on the APK's drawable. These samples do not establish a general startup or latency guarantee.

[Counter execution map](docs/research/counter_execution_board.html) · Source-linked launch and input path, measured historical spans and outstanding instrumentation (AET-132/043).

[Visual launch and logs](tasks/132-caminho-run.md) · In a provisioned checkout, use `./target/release/aether run counter` for the installed fixture. Add `-l` for full diagnostics, `-l -e` for errors or `-l --only err,warn,policy` for selected messages at shutdown.

[Engineering dashboard](tasks/131-dashboard.md) · Build the separate Rust terminal client to follow test runs, browse evidence and publish task updates. The CLI and dashboard now report **0.6.4 (build 49)**. The Tests tab follows new batches automatically. The left column counts top-level cases. Select a case and press Enter to browse individual results in Details. Use PgUp, PgDn, Home and End to navigate, `i` for case history and Esc to return. [Counter sessions](tasks/131-dashboard.md#lista-de-testes-internos-em-detalhes) show recorded steps separately from test verdicts. Press `a` to resume live updates after browsing history. Check either executable with `--version`. [Release numbering](docs/decisions/decisoes.md#adr-078--versão-e-número-de-build-do-aether).

[Verified parser cache](tasks/141-reuso.md#resultado-do-build-25) · The Rust supervisor checks the installed code and volume before reusing Android package metadata during user preparation. The [selective Counter run](tasks/evidencias/141/c004765ed8.jsonl) passed installation, all three preparation passes and launch. An earlier run missed a display audio callback. The check for both calls remains in place.

[Counter performance](tasks/147-painel.md#resultado-do-build-18) · Use `aether dashboard --run <id> --tab Performance` to inspect the selected batch offline. The installed and temporary routes show separate times to visual attachment and first Metal presentation, alongside sampled CPU, memory, worker cleanup and dropped drawables.

[Worker attribution](tasks/146-escala.md#resultado-do-build-19) reports each process separately. CPU, wakeups and disk deltas require paired samples from the same process lifetime. A dash indicates missing evidence.

[Rust supervision](tasks/148-sessao-rust.md#resultado-do-build-23) now checks the PackageManager resolution and sends the final dispatch signal directly. Installed and temporary Counter launches passed the selective CLI checks. The [server supervisor](tasks/134-prontidao.md#resultado-do-build-24) observes storage, main idle and user unlock in order and wakes the client. Session coordination still uses Python.

[Visual dispatch](tasks/135-cliente.md#resultado-do-build-22) requires a live Core decision and a second check of the installed file and volume owner. The Rust launch_cost reader matched seven Counter recordings and rejected seven incomplete copies.

[Immediate service lookup](tasks/135-cliente.md#consulta-imediata-verificada) matched both Android service requests in a follow-up run. Missing services stop this experimental client.

[Experimental Rust launch client](tasks/135-cliente.md#resultado-do-build-21) completed two installed Counter launches alongside two ART controls. The Rust client used less CPU before dispatch. Studio ran during both controls, so end-to-end timings remain inconclusive. The default build retains the Android client.

[Shutdown sampling](tasks/146-escala.md#resultado-do-build-20) recorded paired observations for all 16 workers in one installed Counter run. Sampled intervals may cover only part of a process lifetime.

</details>

### Requirements

- Mac with Apple Silicon.
- Rust toolchain.
- Python 3.11 for the current Android session adapter and differential tools. [Rust migration](tasks/148-sessao-rust.md).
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

<!-- aether-roadmap:start -->
### Task progress

Percentages show the share of tracked roadmap tasks completed. They measure the planned work in this catalogue and do not measure product completion or Android compatibility coverage.

| Total | Completed | In progress | Investigating | Planned | Conditional | Blocked | Deferred |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 148 | 69 | 20 | 2 | 18 | 34 | 0 | 5 |

Overall `█████████░░░░░░░░░░░` 47% (69/148)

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
| Pós-M06 · Segunda campanha | `█░░░░░░░░░░░░░░░░░░░` 5% (1/20) |
| M07 · Flutter Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% (0/1) |
| M08 · Real Application Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% (0/3) |
| M09 · Application Management | `░░░░░░░░░░░░░░░░░░░░` 0% (0/11) |
| M10 · Developer Workflow | `░░░░░░░░░░░░░░░░░░░░` 0% (0/12) |
| Android Runtime | `██████████████░░░░░░` 69% (20/29) |
| Architecture | `███████████████░░░░░` 73% (11/15) |
| Compatibility | `███████████████████░` 93% (25/27) |
| Desktop Integration | `█░░░░░░░░░░░░░░░░░░░` 5% (1/20) |
| Developer Tools | `░░░░░░░░░░░░░░░░░░░░` 0% (0/16) |
| Performance | `████░░░░░░░░░░░░░░░░` 18% (5/28) |
| Security | `████████████░░░░░░░░` 58% (7/12) |

<details>
<summary>Android Runtime · 29 tasks</summary>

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

</details>

<details>
<summary>Architecture · 15 tasks</summary>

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
| [AET-135](tasks/135-cliente.md) · [#140](https://github.com/DIMAAGR/Aether/issues/140) | Remove the auxiliary ART instance from application launch | In progress |
| [AET-140](tasks/140-servicos.md) · [#145](https://github.com/DIMAAGR/Aether/issues/145) | Extract services and capabilities from SystemServer | In progress |
| [AET-144](tasks/144-compartilhamento.md) · [#149](https://github.com/DIMAAGR/Aether/issues/149) | Separate shared infrastructure from private app state | Investigating |

</details>

<details>
<summary>Compatibility · 27 tasks</summary>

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
| [AET-070](tasks/070-compatibilidade-apps-reais.md) · [#73](https://github.com/DIMAAGR/Aether/issues/73) | Verify real Android application flows | Conditional |
| [AET-091](tasks/091-x18-e-shadow-call-stack.md) · [#94](https://github.com/DIMAAGR/Aether/issues/94) | Preserve guest x18 and ShadowCallStack behavior | Completed |
| [AET-118](tasks/118-android-native-stabilization.md) · [#121](https://github.com/DIMAAGR/Aether/issues/121) | Stabilize native Android application compatibility before Flutter | In progress |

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
| [AET-062](tasks/062-admissao-apks-terceiros.md) · [#65](https://github.com/DIMAAGR/Aether/issues/65) | Verify third-party APK admission | Conditional |
| [AET-063](tasks/063-proveniencia-upstream.md) · [#66](https://github.com/DIMAAGR/Aether/issues/66) | Record provenance of integrated components | Completed |
| [AET-072](tasks/072-especificacao-aet.md) · [#75](https://github.com/DIMAAGR/Aether/issues/75) | Specify the AET v1 container | Planned |
| [AET-073](tasks/073-assinatura-apk.md) · [#76](https://github.com/DIMAAGR/Aether/issues/76) | Verify APK signatures and extract signer identity | In progress |
| [AET-074](tasks/074-instalacao-aet.md) · [#77](https://github.com/DIMAAGR/Aether/issues/77) | Install, list and remove an owned APK in an AET container | Planned |
| [AET-075](tasks/075-atualizacao-aet.md) · [#78](https://github.com/DIMAAGR/Aether/issues/78) | Update an installed application atomically | Planned |
| [AET-076](tasks/076-execucao-instalada.md) · [#79](https://github.com/DIMAAGR/Aether/issues/79) | Run an installed application from its container | Planned |
| [AET-077](tasks/077-tipos-e-instalador-macos.md) · [#80](https://github.com/DIMAAGR/Aether/issues/80) | Associate APK and AET files on macOS and confirm installs | Planned |
| [AET-078](tasks/078-abertura-aet.md) · [#81](https://github.com/DIMAAGR/Aether/issues/81) | Run an AET container by double-clicking | Planned |
| [AET-079](tasks/079-launcher-macos.md) · [#82](https://github.com/DIMAAGR/Aether/issues/82) | Generate an optional macOS app launcher | Planned |
| [AET-080](tasks/080-exportacao-importacao-aet.md) · [#83](https://github.com/DIMAAGR/Aether/issues/83) | Export and import AET containers | Planned |
| [AET-081](tasks/081-migracao-aet.md) · [#84](https://github.com/DIMAAGR/Aether/issues/84) | Migrate containers between schema versions | Conditional |
| [AET-082](tasks/082-ambientes-de-execucao.md) · [#85](https://github.com/DIMAAGR/Aether/issues/85) | Compose disposable, reusable and persistent environments | Planned |
| [AET-083](tasks/083-politica-de-modos.md) · [#86](https://github.com/DIMAAGR/Aether/issues/86) | Define authorization by usage mode | Planned |

</details>

<details>
<summary>Developer Tools · 16 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-046](tasks/046-logs-reset-e-estados.md) · [#49](https://github.com/DIMAAGR/Aether/issues/49) | Expose session logs, reset and state in the CLI | Planned |
| [AET-047](tasks/047-descoberta-adb.md) · [#50](https://github.com/DIMAAGR/Aether/issues/50) | Verify ADB discovery and authorization | Conditional |
| [AET-048](tasks/048-instalacao-adb.md) · [#51](https://github.com/DIMAAGR/Aether/issues/51) | Install and launch the fixture via ADB | Conditional |
| [AET-049](tasks/049-logcat-e-portas.md) · [#52](https://github.com/DIMAAGR/Aether/issues/52) | Verify Logcat and authorized forwarding | Conditional |
| [AET-050](tasks/050-flutter-apk-release.md) · [#53](https://github.com/DIMAAGR/Aether/issues/53) | Run the first owned Flutter APK in release mode | Conditional |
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
| [AET-147](tasks/147-painel.md) · [#152](https://github.com/DIMAAGR/Aether/issues/152) | Connect post-M06 evidence to the dashboard and CLI | Planned |
| [AET-148](tasks/148-sessao-rust.md) | Migrate Android session supervision to Rust | In progress |

</details>

<details>
<summary>Performance · 28 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-042](tasks/042-bench-arm64.md) · [#45](https://github.com/DIMAAGR/Aether/issues/45) | Measure direct ARM64 execution on macOS | Completed |
| [AET-043](tasks/043-bench-sessao.md) · [#46](https://github.com/DIMAAGR/Aether/issues/46) | Measure startup, memory, CPU, IPC and frames | In progress |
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
| [AET-137](tasks/137-gestos.md) · [#142](https://github.com/DIMAAGR/Aether/issues/142) | Attribute Counter input latency across the presentation path | In progress |
| [AET-141](tasks/141-reuso.md) · [#146](https://github.com/DIMAAGR/Aether/issues/146) | Eliminate redundant lookups and loading | In progress |
| [AET-142](tasks/142-janelas.md) · [#147](https://github.com/DIMAAGR/Aether/issues/147) | Reduce input and window resize latency | In progress |
| [AET-143](tasks/143-quadros.md) · [#148](https://github.com/DIMAAGR/Aether/issues/148) | Control frame queues, synchronization and idle work | In progress |
| [AET-145](tasks/145-transporte.md) · [#150](https://github.com/DIMAAGR/Aether/issues/150) | Compare graphics buffer transport and presentation paths | Investigating |
| [AET-146](tasks/146-escala.md) · [#151](https://github.com/DIMAAGR/Aether/issues/151) | Measure scaling, responsiveness and memory pressure | Planned |

</details>

<details>
<summary>Security · 12 tasks</summary>

| AET | Scope | Status |
| --- | --- | --- |
| [AET-037](tasks/037-perfil-runner-macos.md) · [#40](https://github.com/DIMAAGR/Aether/issues/40) | Define and test the runner isolation profile | Completed |
| [AET-038](tasks/038-isolamento-arquivos-e-rede.md) · [#41](https://github.com/DIMAAGR/Aether/issues/41) | Verify file and network isolation | Completed |
| [AET-039](tasks/039-identidade-e-isolamento-ipc.md) · [#42](https://github.com/DIMAAGR/Aether/issues/42) | Verify identity and isolation between sessions | Completed |
| [AET-040](tasks/040-perfis-e-limites.md) · [#43](https://github.com/DIMAAGR/Aether/issues/43) | Verify resource limits and session revocation | Planned |
| [AET-041](tasks/041-conformance-upstream.md) · [#44](https://github.com/DIMAAGR/Aether/issues/44) | Select differential cases from ART, Bionic and CTS | Planned |
| [AET-045](tasks/045-expansao-apks-proprios.md) · [#48](https://github.com/DIMAAGR/Aether/issues/48) | Expand the reference APK set | Conditional |
| [AET-092](tasks/092-publicacao-codigo-hardened-runtime.md) · [#95](https://github.com/DIMAAGR/Aether/issues/95) | Investigate code publication under Hardened Runtime | Completed |
| [AET-093](tasks/093-publicacao-jit-experimental.md) · [#96](https://github.com/DIMAAGR/Aether/issues/96) | Publish code through experimental MAP_JIT | Completed |
| [AET-094](tasks/094-testes-instaveis-intervalo.md) · [#97](https://github.com/DIMAAGR/Aether/issues/97) | Stabilize unit tests that depend on address ranges | Completed |
| [AET-117](tasks/117-diagnostico-teste-map-jit.md) · [#120](https://github.com/DIMAAGR/Aether/issues/120) | Clarify child exit status in the MAP_JIT protection test | Completed |
| [AET-138](tasks/138-wal.md) · [#143](https://github.com/DIMAAGR/Aether/issues/143) | Grant and revoke private SQLite WAL mappings | In progress |
| [AET-139](tasks/139-chaves.md) · [#144](https://github.com/DIMAAGR/Aether/issues/144) | Verify protected storage readiness and Keystore authorization | In progress |

</details>

<!-- aether-roadmap:end -->

M02 is complete for the System Probe profile. The pinned Android linker and Bionic libraries loaded the same ARM64 executable on an Apple M3 and the Android reference, and both exited with status 40. The differential suite also verifies descriptor ownership, file-backed RX mappings, live linker protections, signal context and resumption, and thread identity and futex behavior. Aether preserves W^X and rejects the audited ShadowCallStack sequence before loading. [M02 evidence](tests/differential/resultados/m02-bootstrap-android15-16k.json) · [Bootstrap and TLS measurements](tasks/012-bionic-e-linker.md#resultado-do-m02)

M03 has verified original Bionic namespaces, the APK compatibility diagnostic, and the first interpreted DEX on macOS ARM64. With the standard loader and original Bionic, the audited high-heap ART APEX runs DexProbe and matches the Android reference for return, exceptions and exit codes. Guest ProcFS and Bionic thread creation passed a separate differential fixture. Guest `status` and `smaps_rollup` now report scoped memory measurements. Every garbage-collector consumer of the large-object bitmap was audited. The fix passed an isolated test with the same ELF on the Android reference and on macOS. The incremental Colab build changed only the two `libart.so` files in the APEX. On macOS, the rebuilt APEX matches Android for roots, write barriers across five moving collections, heap verification before and after each collection, and recovery of a 64 MiB large object. Collection counts and the Java heap match the same binary running on the emulator. GC pauses are 1.7–1.9× longer. Host-process time also includes the runner, its syscall trace and mediated `clock_gettime`. AET-024 is complete. ADR 015 consolidates the high-heap variant as the route for the conventional runner. The Wine-inspired provisioned low-heap layout remains an independent, optional route. M03 is complete. The same DEX produced matching class and method resolution failures, return values and exit statuses on Aether and Android. [AET-024 limits](tasks/024-alternativas-art.md#limites-atuais) · [Rebuilt APEX results](tasks/evidencias/023-apex-0004.txt) · [Bitmap audit](tasks/evidencias/023-bitmap-consumidores.txt) [M03 results](tasks/023-dex-interpretado.md) · [DEX resolution evidence](tasks/evidencias/023-025-managed.tsv) · [CPU and memory baseline](docs/engineering/baseline-heap-art.md) · [Colab build recipe](tests/fixtures/dex-probe/art_high_heap/COLAB.md)

The native regression suite passed 133 conventional tests, 30 Colab recipe tests, and all 72 expected differential classifications, including 61 equivalent outcomes and 11 of 11 security checks. The unit and integration tests that check freed memory intervals were stabilized for parallel execution: 100/100 consecutive `cargo test --all-targets` runs passed, with and without `jit-publication`. [AET-094](tasks/094-testes-instaveis-intervalo.md) · [Conventional results](tasks/evidencias/023-apex-0004.txt) · [Differential results](tests/differential/resultados/m03-native-android15-16k.json)


The JNI Probe loaded the same ARM64 library through the class loader on Aether and Android. Both matched native symbol lookup, local and global object references, a callback into Java and the exception for an absent native method. [AET-025](tasks/025-jni-minimo.md)

Aether follows an incremental roadmap, where each milestone establishes new compatibility contracts before expanding application support.

| Milestone | Goal | Status |
| :--- | :--- | :--- |
| M00 | Native Execution | ✅ Complete |
| M01 | Native Compatibility | ✅ Complete |
| M02 | System Compatibility | ✅ Complete |
| M03 | Managed Runtime | ✅ Complete |
| M04 | JNI Integration | ✅ Complete |
| M05 | Android Application Lifecycle | ✅ Activity Probe verified on Android and headless macOS |
| M06 | Graphical Application | ✅ [Graphical validation](tasks/evidencias/118/lote-m06.md) |
| Post-M06 | [Architecture and performance](docs/research/consolidacao-pos-m06.md) | In progress on the M06 fixtures |
| M07 | Flutter Compatibility | Blocked pending Post-M06 and native app stabilization |
| M08 | Real Application Compatibility | 📋 Planned |
| M09 | Application Management | 📋 Planned |
| M10 | Developer Workflow | 📋 Planned |

The Android PackageManager scanned the ART APEX and the reference platform APK with its original certificate collector and native ABI inspection. Startup reached the requirement for one privileged installer. [Package scan evidence](tasks/030-inicializacao-sessao.md#varredura-do-pacote-da-plataforma)

The experimental AOSP fixture builds the platform resources and ExtShared from source. The Android reference verified their shared signing identity, rejected a modified DEX and denied signature capability across the Google and fixture authorities. The upstream installer also builds locally. The reference parser matched its install and uninstall intents. Colab restored the ART 0004 output and synchronized 251 projects. The first Soong plan stopped at the automotive classpath fragment. The incremental recipe supplies the public Car SDK to PermissionController. In the following 25 plans, the checkout grew to 301 projects without reaching a graph. The cause was the r1 module product, which builds the SDK from source once frameworks/base is present and then requires the stubs of every mainline module. The recipe now uses a local product that compiles against prebuilts/sdk, prunes failing consumers outside the four packages with recorded Finder markers, and still rejects any Soong error rule in their Ninja closure. With that product, Soong analysis finished after pruning one Virtualization directory. The Ninja closures still had error rules from absent providers, three for PermissionController and two for ExtServices-tplus. A static closure over the Blueprint files of all 1,425 r1 projects now lists the 42 providers outside the initial 250 projects at once. It includes the eight providers found by those plans, and the notebook syncs the list before planning. The next plan finished Soong analysis without error rules and stopped at `manifest-merger`, a host tool Soong invokes by path. The static closure now includes those tools and added only `prebuilts/manifest-merger`. The selection lists every rule-less missing input of the four APKs at once. The build then ran 6,133 of 6,189 steps and stopped at metalava API lint for the `framework-connectivity-t` stubs. The r1 `@FlaggedApi` permission field it checks is absent from the prebuilt SDK. The recipe now appends to that module's lint baseline only metalava's own MissingPermission entries for such permissions, records the hashes and stops on any other failure. The profile signer now admits the four role packages from the Colab export. It assigns the r1 certificate of each package, keeps the two certificates outside the MAC policy in a separate authority, and lays out each APEX content tree with its allowlist. It refuses an incomplete set, mixed source manifests, unreviewed bytes and embedded JNI outside the 16 KiB AArch64 contract. The Colab build exported the four packages; after review on the Mac, the signer composed profile `16d41c0c…` and `apksigner` confirmed each r1 signer role. Booting PackageManager with them still requires projecting the three APEXes. A reading of the r1 PackageManagerService constructor found five more lookups after the installer that abort boot: uninstaller, permission controller, `android.ext.services`, the `android.ext.shared` library and the SDK sandbox service. The Google framework-res used by the session names `android.ext.services`. Missing Safety Center resources only disable Safety Center. Packages inside an APEX are scanned only from active, preinstalled APEXes, so the permission, extservices and adservices APEXes must be projected. This is source inspection, not execution. [PackageManager boot lookups](tasks/030-inicializacao-sessao.md#consultas-do-packagemanager-depois-do-instalador) [Colab diagnosis and resume](tests/fixtures/aosp-profile/colab/README.md#sdk-pré-compilado-e-poda-de-consumidores) [Static closure](tests/fixtures/aosp-profile/colab/README.md#fechamento-estático-dos-fornecedores) [Host tools](tests/fixtures/aosp-profile/colab/README.md#ferramentas-de-host-chamadas-por-caminho) [Lint baselines](tests/fixtures/aosp-profile/colab/README.md#baselines-do-api-lint-do-metalava) [Fixture recipe and test](tests/fixtures/aosp-profile/README.md) [Role packages](tests/fixtures/aosp-profile/README.md#pacotes-de-papel-do-r1)

Before any new Colab build, a dependency audit over the pinned reference image, the r1 sources and the Colab checkpoint mapped the path from PackageManager to a graphical Activity with native input. The r1 base product installs the `com.android.extservices` variant with `ExtServices-sminus`, `android.ext.adservices` and TFLite, which is also what the Google reference ships. The static Soong closure of the permission APEX needs no project outside the 316 already checked out; the extservices and adservices APEXes need the same seven. Every r1 module API member exists in the Google 352090000 javalibs with the same full JVM descriptor (539 in Permission, 674 in AdServices; a return-type mutation control was caught in every case), and the platform references into the permission module stay inside its r1 API. The 28 module aconfig flags are read-only and match the r1 release. All 7,825 internal resource constants of the Google `framework.jar` match the r1 `framework-res`, including four staged attributes assigned in `<clinit>`; the 16 differences in the first report came from keeping one ID per name. Only the UBSan runtime among the 185 graphics libraries not yet admitted uses x18. The audit separates structural admission of those libraries from validation of their execution contracts in the M06 tasks, and lists the integrity guarantees the native APEX projection must demonstrate. The maintainer chose `ExtServices-sminus` for the definitive profile, keeping the reviewed `ExtServices-tplus` as an experimental artifact, so the profile now has five role packages, including `AdServicesApk` with its own certificate; the two new members have no reviewed bytes yet and the signer refuses the profile until they do. The r1 `mke2fs`, `e2fsdroid`, `resize2fs` and `sefcontext_compile` now build natively on macOS from sources pinned to the Colab manifest, reproducibly across two work directories. Rebuilding the filesystem of the Linux-built ART APEX `d07ebc31…` with them gave a byte-identical image, including all 99 entries, SELinux labels, superblock and AVB hashtree root. The Colab recipe now builds the three APEX roots in batches after syncing the seven projects, exporting each root with its test-key reference APEX, image tree and apexer inputs; its self-test passed against the r1 Ninja. The first Colab plan with this recipe cleared the permission and adservices roots and all five members, but blocked `com.android.extservices`: the APEX NOTICE reads the license metadata behind the NDK stub `libandroid.ndk`, which resolves to the platform `libandroid`, an error rule in that checkout. The static closure now follows NDK stubs under APEX roots, leaves the other two roots unchanged and adds the 30 providers of `libandroid` to the pre-synced list, without pruning or disabling the NOTICE. The next plan passed `libandroid` and stopped at the AIDL-generated `inputconstants-rust`; the model now includes the `libstatic_assertions` and `libasync_trait` dependencies that the r1 AIDL Rust backend adds, and the two crates joined the list. With that list the plan cleared all three roots, and the build stopped at the strict R8 step of `service-permission`, missing `android.net.ProxyInfo` and `android.nfc.cardemulation.CardEmulation`. With the SDK built from source, r1 R8 receives those classes through the transitive libs of the stubs (`prebuilts/sdk/current/system/android.jar` and two module-lib jars); the prebuilt SDK jar has none. With the maintainer's approval, the recipe appends exactly those three jars as `-libraryjars` to the pinned r1 system server rules, keeping `ignore_warnings: false`; the r1 R8 rejected a probe with the upstream rules and accepted it with the patched ones. The resumed build then completed all three batches. On the Mac, the downloaded bundle matched its SHA-256, and the export checker reread all eight exports of manifest `9652a8ef…`. The five members passed with `aapt2` package checks, and the three APEX roots passed their structure and provenance checks. Each export records the R8 rules, the Virtualization prune and the two lint baselines. The two new members passed the byte review against the r1 allowlists and joined the approved set. On the Mac, the unmodified r1 `apexer` rebuilt the unsigned payload of all three roots byte-identical to the Linux reference, with the same hashtree and root. It then assembled the three APEX with the signed role packages of the profile, a per-module RSA 4096 AVB payload key and a separate container key, both kept outside the repository. Each container has the reference entries and the reference manifest, build info and NOTICE bytes, passes `avbtool verify_image` with its module key, and rejects a flipped payload byte and the other modules' keys; a second assembly reproduced all three. A verifying projection now stands in for apexd, loop devices and dm-verity: it checks each container against pinned public identities, has r1 `avbtool` verify the signature and the full hashtree, and publishes a read-only tree addressed by the hashtree root. All 34 checks passed. In an isolated session proof, an authorized `system_server` client saw exactly ART and the three role modules, while `shell` was denied. With them and the AOSP profile, the original PackageManager now scans 12 packages, resolves all six roles its constructor requires and reaches app data preparation. A Rust `installd`, ported from the r1 sources, now runs as a host process registered through the original Service Manager. It creates the data directories of five packages with the owners, modes and SELinux labels listed on the reference, and the original `Installer` noticed when it was killed. PackageManager then stores its own settings in the environment's integrity store and finishes starting, and a second session recognized those settings. The ActivityManager then connects to a Rust `lmkd`, the low-memory daemon, registers the system process and reconnects after the daemon dies. The daemon matched the original one on the Android reference in protocol, choice of process, notifications and recovery. It reads memory pressure from macOS, so when it ends a process is not equivalent to Linux, and it has not ended a real app yet. One thread can now give another its Android scheduling group, as DisplayManager does, and SystemServer starts all of its bootstrap services. Of 54 scheduling requests that the Android reference accepts, Aether refuses 24, which the test lists. A Rust battery HAL gives BatteryService the Mac battery and charger, and SystemServer starts all of its core services. At that checkpoint, startup stopped at the settings provider. [AET-121](tasks/121-installd-rust.md) [AET-122](tasks/122-lmkd-rust.md) [AET-124](tasks/124-hal-bateria-rust.md) [Package settings](tasks/030-inicializacao-sessao.md#configurações-do-packagemanager) [Boot evidence](tasks/030-inicializacao-sessao.md#packagemanager-com-o-perfil-aosp) [APEX projection](tests/fixtures/aosp-profile/README.md#projeção-verificada-dos-apex) [APEX assembly](tests/fixtures/aosp-profile/README.md#montagem-local-dos-apex) The R8 removal lists of the three strict system server jars were checked against the Google framework hierarchy. They show 28 removed AIDL `Stub` overrides of the hidden `Binder.getTransactionName` and `getMaxTransactionId`, in `service-permission` and `service-sdksandbox`. A control with the Google jars as library flags none. By the r1 source and a bytecode scan of the reference image, those methods only name AIDL trace slices. Rerunning r1 R8 outside the build reproduced the shipped bytes exactly in a control run. With the upstream library context, `service-adservices` came out identical. The other two jars differ only in 24 transaction-name methods across 8 `Stub` classes and in the form of 10 `List/Set.equals` calls. The maintainer kept the compiled product and accepted this divergence on condition that functional and security contracts hold. The two jars are not declared binary-equivalent to upstream ([ADR 026](docs/decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server)). A new differential case loads both variants side by side. Binder dispatch and `equals` matched between the variants, and transaction names differed only as the r1 `Binder` source predicts. The Aether transcript is byte-identical to the Android reference oracle, so the case is classified equivalent. Trace names emitted with the AIDL tag enabled stay outside the case. [R8 check](tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server) [Differential case](tests/differential/README.md#variantes-r8-do-system-server) [Export evidence](tasks/evidencias/030-binder-system-server.tsv) [R8 library jars](tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server) [Chain and providers](docs/research/fechamento-dependencias-m05-m06.md#fechamento-de-compilação) The GPU route and the input contract remain decisions tied to their tasks' proofs. Rust window authority is a pre-M06 requirement. [Other selective replacements](tasks/129-substituicoes-apos-m06.md) remain conditional after M06. This audit records measurements and source readings. [Dependency closure audit](docs/research/fechamento-dependencias-m05-m06.md) [Payload tools](tests/fixtures/aosp-profile/apex-tools/run.sh) [AET-119](tasks/119-substituicao-seletiva-componentes.md)

The hosted upstream UserManager committed its two binary XML files and their reserve copies through the Android verity ioctl. A fresh worker reopened the same environment and read the catalog after supervised termination. The host-side integrity store detects modified data and stale manifests. Its measurements matched the Android reference library for eight inputs from zero bytes to 1 MiB. [AET-030 integrity evidence](tasks/030-inicializacao-sessao.md#integridade-persistente)

PackageManager settings survive a session restart. The Rust services for app data, low-memory handling, and battery information are verified for their M05 boot contracts. [PackageManager settings](tasks/030-inicializacao-sessao.md#configurações-do-packagemanager) · [installd](tasks/121-installd-rust.md) · [lmkd](tasks/122-lmkd-rust.md) · [Battery HAL](tasks/124-hal-bateria-rust.md)

The original SystemServer on macOS now completes `InstallSystemProviders` with the AOSP SettingsProvider and Shell packages. The profile uses the original SQLite and MemoryIntArray JNI with session-private storage and ashmem. The verified DeviceConfig JAR and the original HintManager JNI advance boot through RoleManager. With the original vibrator, alarm, and system clock JNI, AlarmManager finishes starting and boot reaches the missing InputManager JNI. The tested session denies wake alarms and reaches this point without adjusting the clock. A standalone probe ran the original EventHub constructor, device scan, wake method, and destructor on Android and macOS. The scan found the Android virtual keyboard in both environments. On macOS its wake notification acquired an idle-sleep assertion that the destructor released. The diagnostic SystemServer mapped the full HWUI library. Its 272 executable ranges fit in the new 512-entry signal table. Bionic grew its exit-handler mapping, and the upstream InputManager JNI reached InputFlinger and InputTracer initialization. The Unix stream differential verified socket shutdown and its effects on polling. A Rust SurfaceFlingerAIDL service now publishes the private display’s window and display updates over Binder. The original InputManager completes its constructor. A local diagnostic with the original sensor JNI starts the native sensor service and completes DeviceStateManagerService. The headless compositor supplies on-demand 60 Hz events and revokes its subscriptions with the private display. With the original HWUI and its native dependencies, the WindowManager creates Android’s Choreographer receivers and stores the global shadow settings through the original JNI. The diagnostic completes StartWindowManagerService and reaches a local SOCK_SEQPACKET socket pair while attaching the display. Input event delivery and the Activity lifecycle on macOS remain in progress. [M05 boot results](tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager) · [Executable range evidence](tasks/030-inicializacao-sessao.md#capacidade-das-faixas-executáveis)

The original WindowManager started and entered display attachment. The Linux profile now provides private Unix packet pairs using the LMKD framing and native Darwin sockets. The same Android ELF verified packet boundaries, blocking behavior, readiness, closure, and descriptor transfer. The verified WindowManager profile relinked its JNI byte for byte and let the original SystemServer create the upstream input receiver. The Rust compositor now creates and updates the logical display hierarchy through the original `SurfaceControl` client. SystemServer completed `SetWindowManagerService`, initialized WindowManager and InputManager, and reached first-boot dexopt. SQLite now synchronizes both private directories backing `/data/system`. The [Watchlist database](tasks/030-inicializacao-sessao.md#sincronização-do-diretório-do-watchlist) passed the integrity check. The [persistent session test](tasks/030-inicializacao-sessao.md#provisionamento-e-reabertura-do-ambiente-art) reopened PackageManager state without starting `artd` at boot. The original ART daemon reused a provisioned ExtShared VDEX on demand. The original SystemServer recorded the [maintenance start time](tasks/030-inicializacao-sessao.md#registro-da-tentativa-de-manutenção) and completed LockSettingsService startup. The [Rust IVold service](tasks/126-vold-rust.md) handled the original storage listener, checkpoint query and maintenance with no block targets. On reopening, the framework reused the maintenance timestamp. NetworkManagementService registered its listener with the [private Rust INetd service](tasks/127-netd-rust.md). The [standalone connectivity loader](tasks/030-inicializacao-sessao.md#pré-carga-seletiva-do-systemserver) matched the Android namespace configuration and loaded the original JNI library. The full ELF requires CLAT. The [selective NetworkStats profile](tasks/030-inicializacao-sessao.md#networkstats-e-contabilização-no-darwin) initialized the [private netd configuration](tasks/030-inicializacao-sessao.md#controle-privado-do-inetd) and opened the UID rules and app permissions. The original JNI opened the [socket tag view](tasks/030-inicializacao-sessao.md#identidade-dos-sockets-e-networkstats). Android and Darwin probes checked socket identity across descriptor duplication and reuse. SystemServer completed NetworkStats and NetworkPolicy startup. [ConnectivityService](tasks/030-inicializacao-sessao.md#apex-seletivo-de-conectividade-e-descoberta-hospedada) finds IDnsResolver in the netd process and reads the original AOSP resources through PackageManager. The signed diagnostic APEX uses the existing reference JARs and a selective JNI closure. The original AudioService now reads [11 audio strategies](tasks/030-inicializacao-sessao.md#política-de-áudio-do-ambiente) from the environment's Rust policy service. The Binder reply matches Android byte for byte. The hosted SystemServer configured ISoundDose, discovered GateKeeper, started the modular services and completed phases 480 (LockSettingsReady) and 500 (SystemServicesReady) on the main thread. PackageManager returned from systemReady. SystemServer completed phases 520, 550 and [600](tasks/030-inicializacao-sessao.md#saída-da-fase-600) on the main thread through ActivityManagerService.systemReady after PackageManager loaded the AOSP module catalog. The original LockSettings client initialized user 0 with [Keystore2](tasks/128-keystore-locksettings.md) in a disposable environment. SystemServer finished StartServices and dispatched a message on the main Looper. Two further boots reused the stored key records. Secure settings changed in two runs and the audio policy check still fails. The application process has yet to launch. The [first Activity checklist](docs/engineering/primeira-activity.md) tracks what remains. Playback and capture remain unavailable. The network check still fails on missing CLAT and blocked port maps. Only Binder discovery and liveness are verified for the resolver. IP access remains unavailable. The recoverable keystore database still fails to map its SQLite shared memory. Seven packages still need writable compilation storage. The same ELF compared layer identity, hierarchy, position, inherited visibility and reference release on Android and Aether. [Packet socket evidence](tasks/030-inicializacao-sessao.md#par-de-sockets-unix-por-pacote) · [Verified WindowManager profile](tests/differential/README.md#perfil-verificado-do-windowmanager)

The [M05 identity review](docs/research/identidade-ambiente.md) traces 49 hosted sessions. The host owns the user account. Environment custody, Android user state and per-app authorization remain separate. Independent access to credential-protected data without HOME remains unproven.

The [headless product experiment](tasks/evidencias/130-wallpaper.md) removed the 30-second WMS boot timeout in hosted launches by disabling the wallpaper service whose provider is absent. The original signed profile remains the control. The reference APK still needs legitimate user readiness. Without HOME it remained locked.

[Hosted headless timelines and sampled stacks](tasks/evidencias/130-headless.html) cover both HOME variants. [Audio accounting](tasks/130-consolidacao-qgk.md#tela-e-política-de-áudio-sem-hal) keeps logical screen state separate from device availability. [Interleaved audio trials](tasks/130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento) removed a one-second AudioSystem wait by changing the test supervisor’s registration order. Storage reset can still race user unlock.

The [classpath trial](tasks/130-consolidacao-qgk.md#verificação-do-classpath-no-worker) verifies JARs in bounded chunks and publishes the same open file. [Process measurements](tasks/evidencias/130-application.tsv) isolate the remaining cost up to Application.

The [property reader](tasks/130-consolidacao-qgk.md#espera-concorrente-pelo-resultado-de-propriedades) now verifies the deadline independently of startup work. The no-HOME control still leaves the user locked. The minimal window can complete all callbacks and still fail storage restoration.

The [hosted Aether Home comparison](tasks/evidencias/119-ab.md) covered 40 cold sessions on one Mac. The platform HOME completed the seven events and supervised withdrawal in 8/10 attempts, the minimal window in 9/10. With the absent media collector disabled, median command-to-application latency was 63.27 s and 53.47 s respectively. The NoDisplay and no-HOME controls stayed locked. Audio rejections, graphics errors and the 30 s WMS timeout still block promotion. See the [timelines and sampled stacks](tasks/evidencias/119-ab.html) and [Android control](tasks/evidencias/119-home.md). The first [Rust focus check](tasks/evidencias/119-foco.md) preserved all seven events with the upstream WMS. After M06, [AET-119](tasks/119-substituicao-seletiva-componentes.md) validates the remaining transfer of authority to Rust. The [upstream WMS](docs/research/home-window-manager.md) remains a reference and rollback option. The target launch path has no visible Android HOME or launcher and avoids a resident android:ui process.

The [compositor trial](tasks/130-consolidacao-qgk.md#compositor--espera-por-revogação) verified display revocation during a shared Binder wait and reproduced the reference layer lifecycle. The [session controls](tasks/evidencias/130-controls.tsv) passed with both windowed HOME variants, partial shutdown and a repeated timeout. The first timeout attempt failed before injection. The [app launch control](tasks/evidencias/030-qgk.md) reproduced all seven events of the signed APK against both Android 15 reference captures. The test supervisor now activates the allocator on an authorized HOME request and runs synthetic DEX maintenance separately. Without HOME the user remained locked for 45 seconds. A Zygote notification cut unlock queries from 41 to three, while the wait still took about 40 seconds. The graphical display contract remains open. [AET-043](tasks/043-bench-sessao.md) measures existing capabilities as [AET-125](tasks/125-qgk-servicos-sob-demanda.md) changes their lifetimes before M06. The [Binder and battery trials](tasks/130-consolidacao-qgk.md#checkpoint-2--espera-compartilhada-do-binder) reduced idle work while the hosted launch still hit the 30-second boot timeout.

The [first Activity report](docs/engineering/primeira-activity.md) tracks the hosted installation. The original PackageInstaller staged the signed Activity Probe byte for byte on macOS. The original integrity check passed, the package moved into place and installd created the Android DE directory for Android UID 10009. The original installer confirmed success and the package identity survived reopening. The first client timed out after the callback. A subsequent clean installation returned success to the shell and the client exited normally. The supervisor then started the Android HOME process on demand. The original ActivityThread reached the ActivityManager over Binder. The platform HOME entered onCreate on macOS. After registering the vector drawable reference JNI, the HOME reached handleResumeActivity. The compositor verified the original display projection. InputDispatcher acknowledged the input sink and ViewRootImpl received the window input channel. The original Gralloc5 client loaded the CPU mapper and obtained a 1200 × 2667 RGBA buffer from the session allocator. WindowManager reported the platform HOME as displayed. The session compositor queued its first buffer and forwarded focus after bootFinished. After the WindowManager boot timeout, SystemServer completed [phase 1000](tasks/030-inicializacao-sessao.md#fase-1000-e-usuário-0). The framework unlocked user 0 and created a [dedicated process](docs/engineering/primeira-activity.md) for UID 10009. The [signed APK ran through all seven events](tasks/evidencias/031-4dce97d4.log) in its own process on macOS. The [normalized output](tasks/evidencias/031-4dce97d4.txt) matched the fixture and both Android 15 reference launches byte for byte, including the Intent, resource, application context and `destroy finishing=true`. The test used Android’s headless drawing API. All [ten recorded launches](tasks/031-activity-headless.md#sete-eventos-no-macos) matched. [Supervised shutdown](tasks/030-inicializacao-sessao.md#encerramento-supervisionado-do-apk) reaped all 49 child processes without SIGKILL after destruction, partial failure and timeout. StorageManagerService loaded the original media JNI and IVold passed. The [original control](tasks/evidencias/030-services-54c71b8c.log) failed with 34 rejected audio calls. [Follow-up trials](tasks/evidencias/130-audio.tsv) with both windowed HOME profiles completed all seven events and supervised shutdown on macOS. Both passed the [negative audio differential](tasks/130-consolidacao-qgk.md#diferencial-sem-saída-de-áudio), which requires all 47 refusals for a missing output. The reference rejected the same 27 distinct inputs. This does not establish audio playback support. Pixel presentation remains open. The [M00 regression suite](tasks/evidencias/030-primeiro-processo.md#regressão-da-entrega) passed. [Startup measurements](tasks/125-qgk-servicos-sob-demanda.md#caminho-crítico-de-abertura-do-apk) exclude failed launches from latency targets.

The [temporary Counter test](tasks/138-wal.md#recuperação-do-counter-descartável) now opens the recovery database across five Android sessions. The isolated test verifies serial changes and WAL recovery. Keystore authorization and rollout to installed apps remain open.

The Activity Probe runs on the Android 15 reference and records Application setup, resources, Intent delivery and the callback sequence through destruction. The launch and teardown inventory attributes 80 of 113 Binder requests to 60 methods. The same two FileObserver probes matched file and directory events on Android and Aether, including paired rename events, close after rename and watch cancellation across threads. Two concurrent Aether sessions kept independent queues at the same guest path. The original IntentFirewall reloaded one, zero, then one Activity rule while the worker ran. The Activity Manager finished startup, AppOps published its service, and the original incremental-delivery service took its IncFS-unavailable path. PowerManager acquired its Booting and Display partial suspend blockers using one macOS idle-sleep assertion. The headless profile also acquired the separate autosuspend lockout, completed PowerManager startup and reached DisplayManager. The session compositor now grants the original DisplayManager access to private logical display metrics. Its constructor now initializes RGB color spaces with Skia. An independent Binder client found the published display service before SystemServer teardown and observed its removal afterward. With SystemServer still alive, the compositor revoked the grant and the original DisplayDeviceRepository observed removal through its MessageQueue. LogicalDisplayMapper assigned the private device to display 0 and group 0. The original local adapter classified it as trusted. DisplayManager committed its private binary XML through AtomicFile. Android decoded the hosted file and confirmed stable dimensions of 1080 × 2400. SystemServer completed phase 100. PackageManager checked the compiler filters from the reference image and entered UserManager. Its first-boot user files still require private storage. Separate probes checked two-session isolation, owner death and revocation. [Private display](tasks/030-inicializacao-sessao.md#display-lógico-privado) [Power proof](tasks/030-inicializacao-sessao.md#bloqueios-parciais-do-powermanager) [FileObserver results](tasks/030-inicializacao-sessao.md#primeiros-contratos-de-inotify) Aether's Activity launch is still open. [Contract inventory](tasks/028-inventario-framework.md#janela-de-lançamento-e-encerramento) [Activity Probe](tasks/027-fixture-activity.md) · [Framework contract inventory](tasks/028-inventario-framework.md)

The Activity Probe trace identifies the Binder transactions used during launch and teardown. The Binder Probe finds the service and receives a ping reply on the Android reference. Aether's Properties Probe matches Bionic property lookup, timed waits and host publication in a private session copy. The Unix Stream Probe matches data exchange, cancellation and read-only file descriptor transfer through a host-admitted socket. Two Aether workers completed a transaction, a reentrant callback, and a service-death notification using upstream Binder RPC over a private Unix socket. The upstream Binder `ProcessState` also initializes through the experimental UAPI, with differential checks for looper commands and read-only receive memory. A separate native `libsepol` probe evaluates the Android reference policy for service lookup and registration. The original Service Manager initializes SELinux through that evaluator, acquires the Binder context from a shared authority, and dispatches a native timer. Three workers observed one domain context and its revocation. A second domain had its own context concurrently. Two Aether clients used the original Service Manager to look up its registered Binder object and ping it by handle, matching the Android reference. A separate three-worker probe forwarded and invoked the same Binder object, and the mediator reported authenticated caller identity and death of the context owner. The experimental UAPI also delivered ordered one-way calls and a reentrant callback between workers. The original Service Manager accepted an independently hosted fixture service under Android policy, rejected unauthorized registration, and removed the service after both orderly and abrupt death. The UAPI transferred a host-granted read-only descriptor with Android policy and recipient opt-in enforced. The original Service Manager now publishes readiness in a private Bionic property area and revocation clears it. The managed Binder Probe matched the Android reference using its existing DEX and JNI library. Aether used a separate fixture provider with upstream Binder ping, while the Android reference used the real Activity Manager. The headless Binder session also passed startup-failure and timeout cleanup checks. The selected headless bootstrap resolves the original framework classes and runs upstream MessageQueue JNI on Aether and Android. Upstream ApkAssets and StringBlock read the Activity Probe's compiled resource strings and matched the missing-file error on Android. The selective JNI bootstrap also passed the Binder object and identity round-trip and dispatched immediate and scheduled callbacks through the upstream Looper. Upstream XmlBlock also decoded the Activity Probe's binary manifest on Aether and Android. The hosted BoringSSL build passed its integrity check and matched Android's SHA-256 result through Conscrypt. Android's Resources resolved the application and system tables in both environments. The upstream ActivityThread reached service discovery in an isolated Aether Binder domain. The original SystemServer published its three startup properties through Bionic in an isolated Aether session. The session property service matched the Android reference for allowed and denied writes, validation errors and serial notifications. The SystemServer advanced through its native wait, build fingerprint check and main-thread priority setup the framework’s Java service registry and the first native service registration. It created the system context, registered its Binder dumper service and started the watchdog with the experimental thread policy. The upstream Service Manager JNI now reaches the authorized APEX service lookup. A separate Binder proof serves the verified ART 0004 archive to an authorized client and verifies denial and cleanup. With the experimental ART inventory, the original SystemServer passes PlatformCompat and publishes its cache invalidation nonce through Bionic. The reference DeviceConfig JAR and private system directory let startup register FeatureFlagsService and UriGrantsManagerService. The original PowerStats initialization detects the absent HAL and the framework completes PowerStatsService startup. The original IStats AIDL service registers against the session VINTF declaration. The original Memtrack proxy also registers, and the SystemServer starts AccessCheckingService and ActivityTaskManagerService. ActivityManagerService now recovers its own PlatformCompat Binder node. The same native probe received distinct replies to concurrent calls on Android and Aether. The upstream constructor passed ProcessStatsService and reached IntentFirewall, where FileObserver requests inotify. [Bootstrap evidence](tasks/030-inicializacao-sessao.md#transações-concorrentes-e-retorno-ao-exportador) · [Session property service](tasks/030-inicializacao-sessao.md#property-service-por-sessão) The Hello, Counter, Input and Layout APKs passed the initial Android UI checks. Their Aether runtime coverage remains open. [Property and Binder results](tasks/029-binder-transacao.md) · [Visual Probe results](tasks/069-fixture-visual-probe.md)

The team is running the [second optimization campaign](docs/research/consolidacao-pos-m06.md) with the four signed probes before expanding to other apps. Android Native Compatibility & Stabilization then validates native Java/Kotlin apps and concurrent sessions before Flutter integration starts. [Acceptance criteria](tasks/118-android-native-stabilization.md)


[QuickCore and service ownership](tasks/evidencias/125/README.md) · The Core selects the signed visual workload before workers start and checks storage and session identity again before launch. The hosted visual profile skips the Android camera proxy. SystemServer, package resolution, task placement and Android unlock still participate in launch.

[Application-first architecture](docs/decisions/decisoes.md#adr-073--execução-por-aplicativo) · The [post-M06 review](docs/research/consolidacao-pos-m06.md) separates app contracts, upstream code, Aether authority, host resources and temporary device dependencies.

[Batch validation](docs/engineering/engenharia.md#validação-em-lote) · Run the VS Code test task **Aether · Contratos locais** or use `python3 -u tests/differential/m05_suite.py local`. Use `target/release/aether test --watch sandbox` for selective retries and **Aether · Testes ao vivo** for the terminal tree. The full M05 plan requires a provisioned lab.

[Public Activity Probe command](tasks/evidencias/030-cli.md) · In a provisioned development checkout, build with `cargo build --release --locked --features keystore`. Run `target/release/aether activity install NAME PATH/TO/activity-probe.apk` once, then `target/release/aether activity open NAME PATH/TO/activity-probe.apk`. The Core checks the pinned APK and admits each environment. The differential Python backend still runs Android workers. Two volumes passed individually and concurrently at normal inherited priority. Three earlier background pairs failed the stricter exception check. [M05 passed for this signed fixture](tasks/evidencias/030-lote.md). M06 reuses the existing Rust window authority and upstream WMS.

[Audio policy](tasks/056-audio-dispositivos.md) · M05 tests device-free Android policy and legitimate errors. Physical playback and capture require separate evidence.

[Protected headless session](tasks/evidencias/030-sessao-protegida.md) · All ten supervised launches passed on an initialized volume without HOME. Median time to Application was 16.75 s. A second storage reset revoked the process and failed the session. Reopening succeeded in a new generation. The later integrated run verified same-boot restoration and LockSettings custody.

[Roadmap decision](docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha) · The first optimization campaign is closed. Full window authority migration joins the second campaign. The next performance campaign covers Core and graphical apps after M06 and before M07.

The [final direct comparison](tasks/evidencias/130-lab/README.md#comparação-final-sem-home) passed 20 supervised launches on a provisioned volume without HOME. Local codec discovery reduced median time to Application from 16.88 to 14.23 seconds.

The [direct launch experiment](tasks/evidencias/130-lab/README.md#perfil-direto) runs the signed Activity Probe on a provisioned volume without either HOME, android:ui or a graphics allocator worker. Global boot and Java WMS remain required.

The [M05 startup lab](tasks/evidencias/130-lab/README.md) compares the same signed APK on Android and Aether. All six hosted launches produced seven callbacks. One session failed storage restoration. The Rust display authority now owns input scene, focus and channel lifetime. Window placement still depends on WMS.

**Run a visual APK in the provisioned development checkout** ([setup and limits](tests/differential/README.md#janela-interativa-das-fixtures-assinadas)). Build with `cargo build --release --locked --features keystore`. Only the pinned Hello, Counter, Input and Layout fixtures are admitted.

```sh
apk=target/differential/visual-probes/ref-m05-close4/counter.apk
./target/release/aether run "$apk"                       # disposable session
./target/release/aether install "$apk"                   # once per package
./target/release/aether resolve counter                  # local installed launcher, no Android startup
./target/release/aether run counter                      # installed app
./target/release/aether run dev.aether.probes.counter    # same installation
```

Close the window before reopening the same installation. An optional `--hold 20` closes the window after 20 seconds. The path form provisions a private Android package volume on every invocation and removes it after supervised exit. Diagnostic logs remain. The development installations live under `target/differential` and are lost on `cargo clean`.

**[M06 completed](tasks/evidencias/118/lote-m06.md) with 43/43 graphical cases, 32/32 M05 cases and the M00 baseline.** The [hosted visual cohort](tasks/evidencias/118/README.md) exercised four signed probes. The [latest regression](tasks/evidencias/118/README.md#regressão-falha-de-apresentação-e-limpeza) passed local, sandbox and M00 controls. The [input supervisor](tasks/evidencias/118/README.md#revogação-durante-saturação-da-entrada) observes revocation while the Android input pipe is full. The [visible-window runs](tasks/evidencias/118/retomada.md) exercised focus recovery after a second APK exited or was killed. The [Input selection panel](tasks/evidencias/118/painel.md) now composites over the live APK surface. The [resizable Layout probe](tasks/evidencias/118/resize.md) redraws its Android Canvas in square, landscape and portrait windows. The [region comparisons](tasks/evidencias/118/m06-f5779874ca.json) preserve measured pixel differences and validate bounds, contrast and scroll position. The [external inventory](tasks/evidencias/118/matrix.md) records 27 verified APKs and two unavailable modules. External execution remains blocked. Use `aether test m06 --failed --list` to inspect the retry plan, `aether test m06 --failed` to run it and `aether test m06` for full validation. [Dashboard](tasks/131-dashboard.md) follows new batches. Open Tasks for acceptance checks. The [development campaigns](tasks/evidencias/118/README.md#retomada) are available through `aether test visual`, `aether test corpus --resume <batch>` and `aether test signatures`. A resumed inspection never grants execution. Use [`aether inspect --signature <path.apk>`](tasks/evidencias/073-assinatura.md) for the API 35 signer and verified lineage with the pinned SDK. Use `aether install --check <path.apk>` to check the visual profile without writing an installation. In the provisioned lab, `target/release/aether test graphics` checks a native window using a recorded Android reference and runs the host buffer controls. The standalone interactive test stays open for 15 seconds by default. Run `./target/release/aether test graphics --hold 10` to keep the window open for ten seconds or close it earlier. The separate [installed Hello preview](tasks/evidencias/069-hello-host.md) displays one Android-produced frame from the signed APK in AppKit. For [live Counter presentation](tasks/evidencias/033-counter-host.md), run `target/release/aether activity run m06-counter-ba0a56b8ac target/differential/visual-probes/ref-m05-close4/counter.apk --hold 20` in the provisioned lab. The signed APK handles clicks. Metal reads shared RGBX buffers directly. The Input probe accepts basic ASCII keyboard events, including punctuation. The Input control selected and copied a word between fields using Android clipboard services. The same and distinct APK pairs ran in separate environments and recovered from independent close and process loss. [Hello presentation](tasks/032-superficie-2d-macos.md) starts with the existing compositor under [ADR 072](docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta). The Core supervisor now monitors child exit and both output streams on one native queue. [Ten paired trials](tasks/evidencias/130-pipes.tsv) measured lower parent CPU usage. [QGK consolidation](tasks/130-consolidacao-qgk.md) covers the existing Core through M05, including application startup, service ownership and regression evidence. Functional milestone percentages do not measure this review.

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
| QGK | [Architectural principles](docs/architecture/qgk.md) · [Async acquisition, per-consumer ownership and release](tasks/125-qgk-servicos-sob-demanda.md#auditoria-por-nível) |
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
| M05/M06 dependency closure | [AOSP dependency audit, classification and Colab batch plan](docs/research/fechamento-dependencias-m05-m06.md) · [Audit tool](tests/fixtures/aosp-profile/audit/run.sh) · [APEX payload tools on macOS](tests/fixtures/aosp-profile/apex-tools/run.sh) |
| Executable code on macOS | [Code publication under Hardened Runtime](docs/research/codigo-executavel-macos.md), [experimental MAP_JIT](tasks/093-publicacao-jit-experimental.md) and [Android/Mac performance comparison](tasks/103-publicacao-codigo-arm64.md) |
| Risks | [Research and risk register](docs/research/registro.md) |
| Development | [Task board](tasks/README.md) |
| Public collaboration | [Inventory and rollout preview](docs/engineering/public-collaboration.md) · [Roadmap synchronization](.github/roadmap/README.md) |
| Engineering | [Repository rules](RULES.md) |

---

## Contributing

Start with a documentation or fixture contribution. The initial proposals cover a 16 KiB ELF preflight and one upstream Bionic test inventory entry. For deeper work, browse the roadmap and the help wanted list.

[Contributor guide](CONTRIBUTING.md) · [GitHub Issues](https://github.com/DIMAAGR/Aether/issues) · [Help wanted](https://github.com/DIMAAGR/Aether/labels/help%20wanted) · [Engineering rules](AGENTS.md)

---

## License

Aether's original code is licensed under the [Apache License, Version 2.0](LICENSE). Third-party components retain their respective licenses and notices. See [NOTICE](NOTICE), [third-party notices](THIRD_PARTY_NOTICES.md), and the [upstream provenance register](docs/compatibility/proveniencia-upstream.md).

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
