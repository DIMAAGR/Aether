# Aether engineering log

Detailed results that used to live in the README, kept in their original wording. New build results are recorded here, newest first, under **Performance and build results**. The [README](../../README.md) keeps only the headline status, the key numbers and links back to this file.

## Status snapshot at build 50

#### Current milestone · Post-M06

[1 of 19 tasks complete](../../MARCOS.md) · [Kanban](https://github.com/users/DIMAAGR/projects/1/views/2) · [Roadmap](https://github.com/users/DIMAAGR/projects/1/views/3) · [Exit criteria](../../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06)

QuickCore resolves the installed launcher and controls admission. The current launch path still uses SystemServer, Android user readiness, an auxiliary ART process and parts of WindowManagerService. The next work targets those dependencies while preserving protected storage, authorization and native window ownership. M07 remains blocked until this campaign and native app stabilization pass.

| Counter on Apple Silicon | Observed time | Measurement boundary |
| --- | ---: | --- |
| Installed package | **8.56 s** | CLI request to first Metal presentation |
| Temporary APK | **52.42 s** | Installation through shutdown, including three preparation sessions and a one-second window hold |

Run `1a7ed01bf7` covers two different operations. [Installation audio startup](../../tasks/140-servicos.md#instalação-visual-e-áudio-lógico) fell from about 11.1 s to 64–85 ms. Complete temporary runs varied from 52.42 to 59.19 s. The [CLI checks](../../tasks/135-cliente.md#abertura-temporária-e-instalada) and M00 passed. Full M05 and M06 regression on the latest changes remains pending.

[Visual provisioning](../../tasks/125-qgk-servicos-sob-demanda.md#resultado-do-perfil-de-preparação) in a later Counter trial took 22.01 s across three sessions, down from 29.15 s. The full temporary run took 48.27 s. The installed launch took 9.20 s. Both are individual observations under uncontrolled host load.

## Capability and application tables

### Compatibility

#### What works today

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
| Process CPU clock | ✅ The ART probe's Android vDSO call matched the original Bionic fallback in Aether for success, `EFAULT`, and resumption between reads. [AET-019](../../tasks/019-syscall-direta.md) |
| ShadowCallStack compatibility | ❌ Known limitation |
| Original ART startup | 🟡 Reached heap creation on Apple Silicon |
| High-address heap arena | ✅ Verified in an isolated ARM64 fixture with SIP enabled and ad hoc signing |
| ART high-address references | ✅ ADR 015 adopts the pinned-source high-heap variant for the conventional macOS runner. The same component ELF passed on macOS and on the Android reference, and the rebuilt APEX passes moving GC. Scope: C++ interpreter and SemiSpace only, with no JIT, AOT or boot image. Java-to-C JNI is still unproven. [AET-024](../../tasks/024-alternativas-art.md#limites-atuais) · [AET-023](../../tasks/023-dex-interpretado.md#apex-com-o-0004) |
| DEX execution | ✅ With the rebuilt high-heap ART APEX on macOS ARM64, interpreted DEX return values, exceptions, roots, write barriers, moving SemiSpace GC with a verified heap, and large-object recovery match the Android reference. CPU, memory and GC time are measured against the same binary on the emulator. Scope: interpreter only, no boot image, no JIT. [AET-023](../../tasks/023-dex-interpretado.md) |
| JNI integration | ✅ [Java to native JNI probe](../../tasks/025-jni-minimo.md) |
| Android Framework | Activity lifecycle verified on the [hosted profile](../../tasks/031-activity-headless.md) |
| Graphics and input | AppKit, Metal, pointer, keyboard, resize and independent window shutdown verified on controlled APKs |
| Flutter compatibility | 📋 Planned |
| Application installation | Signed probes on a provisioned environment |
| Developer tools | [Rust test dashboard](../../tasks/131-dashboard.md) in development. ADB integration remains planned. |

Implemented capabilities are currently limited to controlled, audited artifacts and the documented compatibility profile.

#### Application compatibility

| Application | Technology | Compatibility |
| :--- | :--- | :--- |
| Aether Native Probe | C / ARM64 | ✅ Working |
| Aether Probe APK | Android / Native C | ✅ Native ELF only |
| ShadowCallStack Probe | ARM64 / SCS | ❌ Known failure |
| Hello, Counter, Input and Layout | Java / Android SDK 35 | [Controlled graphical flows on macOS](../../tasks/evidencias/118/lote-m06.md) |
| Flutter Counter App | Flutter / Dart AOT | [✅ Working in QuickCore](../../tasks/050-flutter-apk-release.md) |
| Minecraft | Android game | ⚪ Untested |
| Genshin Impact | Android game | ⚪ Untested |
| WhatsApp | Android application | ⚪ Untested |
| Instagram | Android application | ⚪ Untested |
| YouTube | Android application | ⚪ Untested |

> [!NOTE]
> No complete third-party Android application has been validated yet. Executing a native library extracted from an APK is not equivalent to launching the complete application.

#### Compatibility ratings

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

[View the technical compatibility matrix →](../../docs/compatibility/matriz.md)

---

## Performance and build results

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Audio focus and AppOps](../research/reconstrucao/revisao_facades.md#aet-241--identidade-de-appops-e-foco-em-a55ca366).** a55ca366 consolidated two AudioAttributes markers in the Core Parcel catalog and removed a duplicate client lookup branch. Y0yOiJuG and WwnygAeG recorded the initial failures. Fg6T10aY passed 25 tests. Three controlled mutations failed in the Rust pilots. 6Cuo32Ey passed formatting. 9Wn5DHzQ passed 12 overlapping checks. jzz3eCrK accepted 139 references and rejected none. The incremental check exited 1 with 37 requirements unproven.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Index recovery.** hdoOTXTQ failed during disk pressure. 509C7ugb removed its unused staging pair. egQtCRqy removed 2,304 inactive Rust object paths from an isolated test checkout and verified the executable and dependency file by digest. pqFobvMo verified the release CLI, embedded paths and helper signatures. p9OQH8d5 rebuilt GitNexus.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Parcel arrays and network requests](../research/reconstrucao/revisao_notifications.md#aet-241--blocos-de-parcel-e-conectividade-em-02617a7f).** 02617a7f moved fixed-width array consumption to Binder and reused bounded list reading for three network fields. D9fDSvCh passed 16 tests and HhNzKKdG passed 13 overlapping checks. MmpCdzuh passed formatting. Mutation controls BHw1hX08 and PJj8T0aY failed at runtime as expected. YV9j64Q0 accepted 127 references with zero rejections. Exit 1 remains due to 37 unproven requirements.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Optional Parcel lists](../research/reconstrucao/revisao_binder_wire.md#aet-241--listas-opcionais-em-8dea14bd).** 8dea14bd merged two readers into Binder. gJFT937d pinned the two cursor positions before migration. Qz1SNbR0 failed before the common API existed. kYrv1AjG passed ten focused tests, including missing data, bounded permissions and nullable items. k3G2Y1hY passed ten overlapping consumer checks. G6AYkD6W passed rustfmt for the three Rust files. mQ0kK35Q verified the graph and unchanged wire sections used by eight consumers. 6f5g6Fwr accepted 107 references and rejected none. The incremental check exited 1 with 37 unproven requirements. No memory or timing claims.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Local indexing.** mK2c5I63 removed an idle Rust incremental cache from a historical test checkout. A sync at 2f8f4af0 covered 5,330 eligible sources. Space remains limited.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Seven optional Binder fields.** In a8323191, six methods reuse the existing writer. [Byte and offset checks](../research/reconstrucao/tdd_activity_owners.md#aet-241--texto-opcional-em-a8323191) failed on missing delegation in cEegqrHO and XJw5Ip1E, then passed in 1AxkNNHV (7 tests) and ZjQV065H (4 tests). Seven isolated mutations failed on the intended byte comparisons. AfmzEqf0 passed. QobD7Hao reported pre-existing formatting changes in cursor.rs, confirmed identical to c46f6427 in 31OjsM6R. Z2GUpRiJ accepted 83 references with no rejections. Exit 1 remains due to unproven requirements.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Android Binder.** In 8210a200 five optional installer fields now use the Binder writer. SWUwwxn8 failed on the missing delegation. DCSxU7Pl passed four tests and WiGAaB1A passed three Job tests. After correcting the method extractor in hsIa8VT7, e75eTreq passed two account tests. In-memory mutations L6fvnPRL, agir3IW5 and MthPkwNk failed on the signature marker, null namespace and empty token type respectively. KQORymmk still reports pre-existing formatting differences. E525IdnD found the diff changed and 7cOPpBFg confirmed no new formatting edits. The final bJva9H5j incremental run exited 1, with 53 references accepted and 37 requirements unproven. No application launch, performance measurement or integration suite ran.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Local storage.** BAhOIQqE removed only an idle Rust incremental cache in the isolated projection checkout. BWRmyQwH verified the release CLI against its external copy, the embedded presenter and web helper paths, and all three signatures.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · External origins.** rUzzLG5l accepted 42 references with zero rejections after 11 answers on receipt and packet. The two static attribute origins share a constructor outside this incremental method set. Exit 1 remains expected with 37 unproven requirements.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Structural review.** On 6d561eb2, 8LhVzm9m left 445 entries pending after 352 reviews. The final 445 Activity reviews cleared the phase ledger in gZHrUFln. Both incremental runs exited 1. The final report accepted 31 references with no rejections and left 37 requirements unproven. Migration and consumer checks passed in cZcjazPb and KDWj56G4. No runtime measurements or regression suite ran in this step.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Transfer evidence.** Red `HyMWfrSp`, green `aRkWK3eZ` (27 tests). The phase audit on the dca28074 ledgers (`Ea5EUL9f`) identified 49 move or merge declarations to 39 destinations. Five destinations had multiple origins. The 797 outstanding entries comprised 793 original methods and four creations. The index reports declarations only. The first cross-area probe (`KnAshtH3`) exposed duplicate UID imports in the installd fixture. Using the imports from the actual production slice restored the probe. All 12 checks for installd, manifest attributes and presentation passed (`bLgrMrvj`). No runtime identity or permission checks changed.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Core reconciliation.** The facade, byte units, observer and binding checks passed 4/4 (`5qefVXRi`). Incremental report `XyvCpi0i` remains open with 797 pending entries, down from 1,177. All 31 submitted references passed the source and context checks. Earlier stale graph references were rejected. After disk pressure interrupted indexing, removed only the failed staging pair (`ekNsFSO6`), collected unused npm cache entries (`C9ZTvu2z`) and removed 292 unreferenced Rust intermediates (`ptLXdYpm`). Build 235 signatures and resource checks passed again (`dBpi0CmP`). GitNexus completed in `Pw6wZYs8`.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Android markers and SessionInfo.** Ten callers now use the strict Binder flag reader (c739ac42). Nonzero flags, extended discriminants and different refusal contracts remain separate. The URI fixture checks invalid markers leave the next word untouched. Its route assertion failed before migration (`yf6UTTuD`), then 14 focused tests passed (`eSP6G08t`). SessionInfo moved five optional fields to Writer and kept the original encoder for nine test calls (9d1142ba). The normalized field order and null host path are pinned. Binding failed before the change (`asmB4Nhm`), then four controls passed (`qk4WKpL6`). Offline library and test compilation passed with warnings (`M9XwDzV0`). Inventory comparison against 7fc43530 still reports the same 22 discrepancies (`yqGcq889`).

**2027-01-02 · local build storage.** Removed an unused 234 test executable (`7BkU6PBF`) and 320 Rust library intermediates outside referenced helper directories (`ocSBuy8F`, 492,688,188 bytes). Verified ten retained binary signatures and hashes, then rechecked both 235 version paths, helper references and resources (`OPwqXtYS`). No new executable delivered.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Binder optional text.** In 93622a4d, AccountManager and broadcast replies delegate nullable UTF-16 to Writer. The probe matched a separate byte sequence but observed zero of four expected writer calls before the migration (`LP6dhVax`). Three account probes needed their existing Core constant imports restored. All 15 focused checks then passed (`tggijIaU`). In e6426d82, job parameters and grouped replies use the same writer. The request generator now emits its own UTF-16 units and padding. The binding check failed before migration (`dNg86lPs`) and all nine Jobs/Broadcasts checks passed afterwards (`WMb1rsf5`). Two checks overlap the two runs. The offline library check with keystore and telemetry passed with 19 warnings (`Jc21f5RR`). These commits are newer than local build 235.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · local 0.24.1+235.** Corrected the remaining two-step target/store lookup in the APK visitor (000c870d). R247-AP3 reproduced the old path without a target directory (`CnPOUa9G`). All 12 APEX and worker probes passed (`00bpH33h`). Offline release builds `4loJsF3y` and `70IiaQ08`, two native profile tests `zsRUDjVI`, seven planning tests `2DNhv4Dp` and five layout tests `hxHXpzW1` passed. Checked the candidate (`aEaxm5x3`), replaced each local executable after comparing the previous copy (`oEVbod5g`), verified version, signatures, resources and helper paths (`wgTW1H7h`). CLI SHA-256 `523e0d0948e5bd3e85cbda28795a847f84cbca22f0b17e4985a984534291985d`. Removed the superseded intermediate 0.23.76 test executable after checking it was unused (`TDVgUiiG`). The graphical launch, offline repack and historical release fixture are still open.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Activity transactions, fa3a266c.** Replaced two rectangle writes with the configuration encoder and reused the Binder null writer. After restoring the fixture imports, the binding test failed on the old helper while byte and delivery probes passed (`km8DlUDK`). All eight focused probes passed after migration (`WvUhlS0f`). Cargo check identified the remaining transaction type alias as test-only (`xjUzT7ke`). With that scope applied, the three transaction controls passed again (`2mkpxdqO`) and the offline library check with keystore and telemetry passed with 19 warnings (`BJXTXHEk`). No change to the local release.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · Android ParcelInfo, 4c45a360.** Seven calls across four writers retain the package adapter. Binder Writer now owns the optional UTF-16 encoding. The instrumented probe initially matched bytes but observed zero of six expected delegations (`AdIYhCwn`). All six ParcelInfo probes passed (`5alxPX0O`), including null, empty, embedded NUL, supplementary characters and padding. The local capture comparator passed (`EJMKQVga`). No Android session, performance measurement, Core move or QGK migration is claimed.

**2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · 0.24.0+234, local Apple Silicon.** The checkout can now keep its QuickCore inputs and the build's presenter and web helper outside its Cargo output directory. The local release uses the keystore and telemetry features. CLI and dashboard builds `3TWp63w7` and `AtrvmgOH`, backup `R39jPDu7`, installation `Nh4xnOnQ`, signature, version, path and input checks `HH2LWvBr`. CLI SHA-256 `68b992b6eb2f5a6b2a3d56a53a2f67dca4c8cd0576a77e89641863423d688dcc`. Only the final 0.24.0 candidate was made available. The earlier 0.23.76 compilation stayed private. This build does not establish a successful Fossify launch.

Recovered SYSTEM and PRODUCT from the retained baseline, checked the pinned archive and extracted the NDK from the locked reference image. Evidence `6p6RBcXz`, `pL4IYWtl`, `yjMDtZqr`, `qY41NPCT` covers 14 NDK libraries, six native libraries, one extension, six APEX directories and 6,793 content-addressed objects. Native profile tests passed 2/2 (`nOQqHCce`). Focused reconstruction tests passed 32/32 (`XOglhL1o`) and architecture tests 15/15 (`GfwHSLCR`). The original 22 inventory discrepancies reproduced against 7fc43530 (`3EQ6yc4X`). The release suite passed 13/14 (`hqlsQlHm`). Its historical fixture lacks the web helper, reproduced on the unmodified revision (`JIlxAUFW`). All five separate layout tests passed (`M54zI4MT`). The [offline archive](../../tools/release/README.md) still needs a coherent repack.

Cleanup preserved launcher backups, release helpers and remaining session artifacts. Removed stale Homebrew downloads and empty temporary directories (`vYhRq5T9`), verified duplicate store entries from a test copy (`feN5BCbB`) and 2,048 unused Rust object files (`fkDgJahg`). Logical sizes include shared storage. No blanket deletion or benchmark.

- 2027-01-02 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Release local 0.23.75+233](../research/reconstrucao/core_onda2.md#build-233). CLI k8IjV0WR aprovada em 70 s com 19 avisos. Dashboard qX7nzTen. Plano UXw3Z9Hz 7/7. Verificação 2SsnjSNN e repetição 5kcr7GmY após limpeza vYhRq5T9. Assinaturas, caminhos de auxiliares, identidade dos manifestos e versões conferidos. Sem lançamento de APK ou bateria.

- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · b501a114 PRCT1 aCU52nKL → Xid8cLMb, reforço GdKmLxgW com variante, dimensões e resize real. l8U3wtVI cargo check offline locked keystore,telemetry lib sem incremental passou com 19 avisos. Formatação jNAJIPIi corrigida em t5Gv0jQR. Zl9rpz41 e cseWwVsZ, mesmos três pilotos. woatjPmG cargo test lib sem incremental e sem símbolos de debug, 32 nativos aprovados, zero ignorados, 1.572 filtrados. Inclui controle de produtor, entrega parcial, limites de resize, Bridge e Parcel. TsAqyAke e iUiRweKY verificaram migração e consumidores. Sem teste de aplicativo, comparação de tempo ou nova release.

- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · 2986ac6a R165-HREL2 wDodftwC → rCIrCOQ0 (montagem da ponte afetada pela posição de cfg(test)) → XzwMKBbc, 11 pilotos. 8Tv3DXe7 confirmou ainda pin/unpin, limite, excesso, cookies largos e ordem de erros. Formatação tNqg7viL. a1a50d36 RET1 Gq5roI3O → rrPyQQOy (3 pilotos). ed868489 publicou o inventário parcial com 2.160 pareceres independentes de Subsystems.
- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · 30722d0e BB3 vsGCbwcN → hIMzIXy3 (6 pilotos), tyVK3xCg formatação. 4bc72566 BB1/2 e BDC2 HZow3JR6 e gKGLiGMm corrigiram a montagem de Shared e o atributo interno. enYxWKzx → NxsiXItH (3 pilotos), zhY6HvZ8 (9) e de0YxAgf (12 após formatação Na87w91Y, primeira verificação QadfHNs2). Tratar repetições como o mesmo conjunto.
- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · 8d8d6565 PKR1/2 e SCHK1 HCeqmisL (3 pilotos). 24d942f8 INB1 vuVUk7SG (atributo de caminho corrigido), 8xEzGcN9 → gw6DDWZd. Fila real, corpos de objetos e descritores simulados. Sem bateria completa.

- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · 0210c5af CHAR1 HDbwhRmG → e9YNX7UP (7 pilotos), jD6BYGcX (6 nativos). 0d878ce5 LAY1 pfdQbjkJ → oj6g2m7I (5 pilotos, 162 combinações no caso de presença, corpo LayoutParams simulado). Controles de migração e consumidores irMCVLtW e wY9s9nlc. Incidente de retenção em sessões avulsas registrado na [continuidade](../research/continuidade-pos-m06.md). Recibos focais em armazenamento externo.
- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · a8fd24e1 OBSL1 8e7XejCs → qZlRncsk (10 pilotos sintéticos), kMP01iv8 (10 nativos). 59d98639 MRK1 corrigiu importação de TYPE_FD após yaUG0CQB, o4bUkO4Q → W3kSUfyp (5 pilotos), z3Fm3ECq (8 nativos). Grafo IczUNHj9, relatório VXrS7h9V ainda parcial com 2/39 requisitos provados.
- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · 33a80e9a EXHDR1 corrigiu importações após dzMi5rj4, uKfih3FU → HwdZKIjB (11 pilotos) e 8aOToV93 (7). 0E5j7RMY registrou 55 nativos aprovados e interrupt_locksettings_import ignorado por exigir diferencial. 6f466ee8 IHDR1 corrigiu importação após zL0nMHUm, kQK6g619 → mE4ZsDij (9 pilotos), Edx8fNn3 (9 nativos).
- 2026-12-31 · [AET-241](../../tasks/241-reconstrucao-core.md) · 0286f6c6 PRV3/APX7/PINS1/WCM4 GHRa9OjD, GSDB02na e 7gI8zoEg até 5QIvZJ8P (4 pilotos). Normalização restrita à renomeação anterior de clock_millis em dois usos e à composição de caminho e importação deslocadas, preservando a referência histórica. i5GqnHGm cargo check offline locked keystore,telemetry lib aprovado.

- AET-241 · [recortes Rust](../research/reconstrucao/core_onda2.md), RNGUgy7H com 62 referências aceitas e nenhuma rejeição em 30 métodos. As respostas permanecem separadas da aprovação global.

- [AET-241](../research/reconstrucao/core_onda2.md) · f9e76f06. Limites de métodos uGWlpWlm, QzXT2IGQ e GVp5aNzC vermelhos, FC8JjukW 1 Rust e FxzPyXm2 19 Python. Binário desatualizado zwLunjuS, recompilado fXUBWVLC e relatório preliminar UUw2e8oA. Limiar Ug86MQTZ → WZD7zJ9x, contexto Rd2ThTd5 → itlKTyTj 29 Python e c7k6Idrj 7 Rust. Formatação xdcaklJS usou edição errada, PEr89qkZ em 2024 detectou três diferenças anteriores em main.rs e uma nova em calls.rs, corrigida em ThFRpQHG. Build LMoLOFbY e grafo KfijWSuF (40.783 nós, 110.148 arestas). UPqBIiWU 2/39 requisitos completos sem respostas.
- 0afdbe65 · BOOL1/2 ddNkV2ZV → yOUY0olm 7/7, tidX9OzX 20 nativos. 43980391 · HRES1 b23v97IG → TddIBHTx. NSTR1/2 rM331Fp7 → RydRoZBx 5/7 com HRES2 e JBR10/11, qra5WevE 2/2 após corrigir dependências dos extratores, CrWNCK8Z 20 nativos. Repetições 9Kwd0GfZ 3/3, sNQVxCbY 3/3 e XuHys4R4 12/12. Grafo ZBuVEs38 e relatório VJAdNDTY, wiQyELTR com 63 referências locais em 30 métodos antes de corrigir os recortes. Migração aIG4pnyc e eP2xSov3 falhou durante cadastro de pilotos, fRcVLDEg e b6XZSAWU passaram depois do stage.

- [AET-241](../research/reconstrucao/core_onda2.md) · 686c4970. GitNexus KpYY3NiZ, 40.757 nós, 110.095 arestas, 2.030 arquivos e 3.835 pares CALLS distintos entre arquivos. W9wNHCd6 com grafo alinhado e 2/39 demonstrados antes das respostas. TIME1 e AP3 EMqLyVgb → gIlPF1xe → 7b8DraPr 2/2. CBASE1 tOsKjkic → pMksMxSV → E44I2vhf 4/4. cargo check --offline --locked --features keystore,telemetry --lib -j 2 ePnhRzYO → FecDob0w com 19 avisos. EXT1–3 uTwqW3e2 3/3, ATT RjT8I2Ux 31/31 e ACNT1 FncRfY2f 1/1. Migração e consumidores tG7sSQZ5, 505haEbi, fbJvZXnu e c32LuFRo com saída zero.

- AET-241 · [segunda onda](../research/reconstrucao/core_onda2.md) até bc78d287. Recibos locais em `~/.local/share/aether-context-tools/logs/run-*.<id>`. ATT1/2 e LA3 GnDRsGx6 → AJQeLkia 3/3. Migração e consumidores vczwYS0T e 6SFPG5pO com saída zero. VRES1/2 YjKnwVgX 2/2. Relatório jqNhfpQi parcial (2/39).
- 26c1596c · OPTREC1 ImIQplG5 → f69Gtocd (import KIB) → 9purm1ts 3/3 e Khv4Sq9X 68 nativos. CBASE1 YZtCsrsR → IJKsdiGi 4/4. EXP1/2 bmIlBu4S → LoyrFsO7, KE9QwX81 6/7 e END1 duLfpCSt. Controles WYA1o2Lf e OYgE1FJ4.
- 8942f071 · same_version FhvHr5a1 → vYZDTu0f → 9iGVAvlU 6/6 após restringir a normalização à expressão movida. EUy0WBH4 20 aprovados e um ignorado antes da guarda de direct_roots, xjGJ1Rza → W8xc45Bf 6/6 depois. Telemetry oBOvj7qW → wSJwTJl2 3/3 e SLW8kKhe 18 nativos.
- a8232dc5 · perfil FTCMHFZT → Gu2if1x9 2/2 e FFJIVXRu 2/2. SP1 zrj8sp3S → 6wEo5qCS 5/5 após normalizar a qualificação de PINS. Import de system_fonts AyxJ8UsX → QCFc9Spq 21 aprovados e oito ignorados. Suplemento DVIl2L1Z e piloto concorrente Zwefz8hM reconciliados em juIPaZXn e lsqeuXMr.
- Binder Bundle qle3G0UI → 1wivdxhg 5/5 e VpPRehHc 2/2. Installd 8k1IoY9m → vHbndCVY 7/7. Graphics GFX1/2 KQWy7jOh com pressão controlada sem GUI. ATTR1/2 zF5V18V1 com 81+6 pares históricos.

- 30/12 · [AET-241](../../tasks/241-reconstrucao-core.md), e9453f1b a fb718e96. BH kXAnz2XT → shQYBMhH, CUR B9AztTxk → zTc8lLGY, ACX1 eXZiDWqX → J0F8LoES, JBR bJwN1kfV. Diretórios wlbpTnSM, o7N24Vyl e vjkCQSFT → RmXwQDio e OdH9PPhV. Após corrigir import de teste APQJS2eL, lZvlnn3Z executou 21 nativos e ignorou um. APX7 falhou em 8zjc89AL após PC1. Mantidos os hashes originais dos 41 corpos e dos 36 visuais após cruzar 104a819c e ajustar as rotas de abertura (sEPqM2Iu, 7kbMFkVW → 8uvBdfa5, 6/6). REC4/6 FJsNcLx2, WCM4 f37qYxdE → vxJmfOfz. [Montagens](../research/reconstrucao/auditoria_shared.md) wk7nmOLq, emLAS13g e 9f3BsZMG. QD Yn15pQNQ, UNIT fGPQJMSV. BACK VSdOcEqA → gPRfdBty (5), wdbFFtp0 (12 nativos). DS ERrhyHuT → q2cCRc71 (4). O relatório YZgzAFI9 foi invalidado por edição concorrente. IsBOWPcS com árvore estável saiu 1 por pendências. Context Mode via stdio e fontes originais, sem saídas RTK. GitNexus UCveIeJd atualizado em 76d5b4c2 e RTK via daily para estado. Sem bateria ou medição de desempenho.

- 30/12 · [AET-241](../../tasks/241-reconstrucao-core.md), provas focais até 86f32533. APK_DATA NxrQtHcH → lOwJFqJ0 (3), WaSGmsbJ (48, um ignorado). APX7 já falhava em bktsj4vm com 43 corpos em vez de 41. Conservado o resumo dos 41 e verificados separadamente blob_parts e stored_blob. Diretórios privados 8end63PC e buJsB8y1 → caNWBjZo (16), uCKmwGvo (8 após corrigir dublês de OCL). Cache zFj8izok → 5SW7541p (3), xavwNTg1 (11, um ignorado). Binder DJuCfNuh → kKThpztQ e 2ltZGiv2 (2 incluindo PATHOPEN1). Display WtuXBRMn → LD0VpUOA (3). O filtro m4gU6KCT selecionou zero casos. Após consultar CMTlfD1K, O8lHWkqc executou 18 testes relacionados, todos aprovados. EXT Eq7luzLy → wYbJAvGZ (3 com fronteiras simuladas), SHLINK 0PCG83l6 (4 parciais). Migração e consumidores h6MQQ4Sk e Q6Bqvk3V. Governança zZWQFlXd saiu 1 por cobertura pendente. Sem bateria, M00 ou prova diferencial.

### AET-241 · propriedade de formatos e contratos de entrada

[Revisão individual](../research/reconstrucao/core_onda2.md) e [acompanhamento da fase](../research/continuidade-pos-m06.md).

- 9a784f71. FRT5 hquOi3Yi e PuvROmB6 mostraram divergências históricas de importações, expressões e auxiliares de teste. Conferidos 16 corpos desde 67ed4478 e exigidas três expressões atuais e nove imports exatos. SEARCH1 rK6OK7d4 vermelho e ABPCx8FL 2/2 com a faixa do Core. O8bMHKTY 27/27 incluindo identidade de busca. MJNwMOhq e SjxEqq81 passaram.
- 8858e994. zKEuBzIk expôs ausência de APPLICATION_SUPPORT no modelo de decisão. KCEFamdT 9/9 após ligar a constante de produção e verificar também invalid e random. R247-CO1 e CO3 são evidência estrutural. R247-WIRE1 e pilotos de boot oNkPjWpf 4/4.
- 9496d373. 3ejs7Nob confirmou a cópia em boot_files. st7u66rI 55/55 incluindo zero_area e o lote completo de installd. wZTkoMSE passou a área e falhou em seis montagens de Properties por imports ausentes. yAFuyTjs 7/7 com os módulos reais. Mantidos controles independentes do cabeçalho, SHA e preenchimento. woKQ4pFE e 3cVzNlm6 passaram.
- 0171bc1b. y9p031CT detectou dois literais ICD1. 4PRuw9yA 2/2 após consolidar o marcador no produtor e leitor. 1bbKMAFQ e zd9hB17W passaram. eGWvK1wr 23 aprovados e um ignorado em projeção e supervisão.
- b589056a. 0tsmroNS e FIBq5pYf vermelhos. G95LaC9s detectou escopo incorreto do piloto. qkMc01NE 2/2 após restaurar o módulo. KBfCYRbp 12/12 com locale C privada e decisão de aceitação no Android. xIGYArAx e HfOH7ptd passaram.
- 4c521b4f e a9da372a. ik1jXOng vermelho, G8nKgXs5 2/2 após retirada exclusiva de verify_for_storage sem consumidor. DEOnwqjR 41/41. OO86DATu detectou a montagem de caminho antiga. eGRlG3Gz 12/12 após correção, mantendo os três consumidores que fornecem digest. OOgqPjCk e w2OUj0wg passaram. S9U3tdWd 20/20 em admissão e containers.

### AET-241 · transações e propriedades

- fa04705c. [Resultado](../research/reconstrucao/subsystems_arquitetura.md) de JGptjqdu sobre os mesmos filtros de uvn8wZCJ. 666 aprovações, zero falhas e seis ignorados. Confirmados o teste das quatro transações e o controle nativo de abertura. wire_class mantém a grafia qualificada da ABI. O nome curto derivado de PACKAGE pertence ao teste. Não houve alteração em capturas, máscaras ou asserções. lUhMGPuq e KeUM1YWW passaram.
- 698ed5b4. CQRaPYau falhou antes de existir read_info. jCS9NDKD 2/2 após a consolidação, T5Ihugpo 46/46 com propriedades, regime, política, preferências, configuração, telemetria e supervisor. fmTByhGM e PCWXuTVU passaram. PV963eWV ainda reprovado por cobertura e evidência incompletas. VnKo8npc conferido com identidade do símbolo, busca e impacto. [Continuidade](../research/continuidade-pos-m06.md).

### AET-241 · Core 371–415, captura de testes e abertura nativa

[Registro individual](../research/reconstrucao/core_onda2.md). 3EN8oAzx 13 aprovações para preferências, entrada APK e política. k0SWUoJt 15 para perfil, supervisão e artefatos. Esses filtros não demonstram execução dos 45 métodos.

- cee7b064. Piloto de captura 8hrFuUtJ e jwFaK4hM vermelhos, RSLPtV0G aprovado sobre 234 mensagens. Preservados os 47 corpos de teste verificados e os três arquivos protegidos. u4PlV1Ux e q5H2oSIv passaram.
- 65c845ba. CiJdqiBS e 3rzBv2fW detectaram as 12 fontes e 4IXZmNMM a ausência da primitiva nativa. u4rYHY0X revelou cinco erros de compilação por importação herdada em retention. Restaurado o import de OpenOptionsExt em diagnostics. Em moxCkwO9 falharam quatro montagens e uma impressão antiga. CyQ3e16h indicou a dependência da feature keystore nos logs. 8JDhaVNk 3/3, tlLcqlQg 12/12, 1R5AVDvD conjunto 15/15. REC4 preservou as impressões dos 24 corpos que não mudaram e dos testes. As duas únicas mudanças no verificador foram a abertura do JAR e do APK. HckN0Lvw e HSVVE8wJ passaram.
- uvn8wZCJ aprovou 665, ignorou seis e reprovou uma transação de Activity. O caso de abertura de Platforms passou. O teste da transação comparou bytes e offsets das quatro mensagens com sucesso e recusou a lista de classes com nomes qualificados. A mudança de 1100ef62 passou a fornecer o nome completo para o encoder. Preservar a comparação com o nome curto e o wire qualificado. Sem aprovação global.

### AET-241 · fronteira de identidade d8a802d0

[Core 356–370](../research/reconstrucao/core_onda2.md). UWlefVzh 17 testes nativos aprovados. GitNexus EOeH4iw9 completo em e13ff5cc, 40.591 nós e 109.684 relações. Contexto de receive_once e uuid_text conferido. O grafo não cobre todas as chamadas por referência. NkeunmQx falhou nas duas extrações de uuid_text antes da mudança de proprietário. KEHKpo5v 2/2 e f2IaT5a9 8/8 com aviso de importação ociosa. OJ4Op0VN confirmou reexportação residual. Removida em Foundation, 4X6ubcAx 5/5 e yOGNxioO 8/8 sem o aviso de hex_text. Migração Iyos57u9 e consumidores ZoCRfpcR passaram.

### AET-241 · APK, conclusão e LMKD

[Recorte de Core](../research/reconstrucao/core_onda2.md) e [auditoria independente](../research/reconstrucao/auditoria_shared.md). Recibos em aether-context-tools/logs. Cargo offline, locked, keystore e telemetry, dois jobs, sem incremental, um thread de teste.

- e13ff5cc removeu o adaptador de processo sem instância em LMKD. J1lAVJFg falhou com E0432 ao retirar o corte textual do piloto. IpVVwSFl 4/4 com Registry intacto, Admitted e Fake. ToQA6AFk 24/24 nativos incluindo assinatura. Migração cyxI6WHL e consumidores TZzZJyi1 passaram.
- b694217c moveu a única fonte de VerifyApk.java da CLI para Android Package. oJsuQGTu vermelho, NOQ04nCR 2/2. Cou4xsho confirmou as duas divergências de caminho e impressão do corpo. A comparação exata encontrou somente uma substituição em include_bytes! e 3.338 bytes Java idênticos. h1e2KTcL 8/8 com impressão integral nova e SHA-256 do Java preservado. ghW1CSd3 e zXP97gOO passaram. A mudança em compat_campaign.py invalida reuso pelo digest do script. Recibos históricos preservados.
- 7fbee14a. OFXm86M9 vermelho, XPSLnL1z 2/2 e uOqISBBa 13/15. OBS4 e DIR1 carregavam Foundation sem necessidade. Após remover esse import dos pilotos, 4F29n9Cz 2/2. PNHqLdXL 172 nativos aprovados e a_large_folder_is_queried_quickly ignorado. Migração jD1Ai0uU, consumidores mCLy47tC e inspeção u5b7kPNQ passaram. Y03j60hE manteve as 16 divergências legadas.
- c8cb1933. DvUws5IV vermelho. H7EzcCfc e NifqywuH expuseram impressões antigas REC1–4. Comparação com 847f913d confirmou corpos inalterados em 16/19, 28/33, 24/25 e 25/27. Fixadas impressões individuais das mudanças de constantes, nomes, bloco de assinatura e leitura, preservados testes de origem. PW5uNREN 8/8. eBJRiKvW 33 nativos aprovados, três ignorados. UQQNVsbk, GnV3RDGh, sIvdgDQ4 e uXGQsfoI passaram. gHFGpT3Z manteve as 16 diferenças de PiWTQpg1. gKgJafPD 80 nativos, 0vnVAKTf cinco pilotos e cxIz9haW dois pilotos aprovados nos recortes de provisionamento e recuperação. Sem bateria integrada.

**AET-241 · [Opening and provisioning](../research/reconstrucao/core_onda2.md#abertura-e-provisionamento).** Four pending-state tests passed using the earlier MEKb9Edu binary (bUJTllS1). DC3 and DIR3 passed (cxIz9haW). Additional focused results include two netd cases (5BHblTII), one Admin median case (rdaz0gvn), 13 Binder cases (1JPuMz4U) and one Darwin process accounting case (QrmgATLS). Inspector, migration and consumer checks passed (zsM5aNa0, uR9UBn6F, 0CUDL9e3). The incremental graph (auNfBXS1) missed known edges. Source-level consumers remain in the inventory.

**AET-241 · [System roots](../../tasks/241-reconstrucao-core.md).** 03e08705 preserved the fixed macOS source and Android parsing. Host and delivery tests failed before migration (UgbsMJYQ, 6UmR3ye1), then passed (UfVeWW1W, 4G67QicN). The negative control stopped before opening the destination. Inspector, migration and consumer checks passed (Df4Vp0Kt, LOm0aaJU, SHInYCGY). No integrated network run.

**AET-241 · [Shared readers and canonical text](../research/reconstrucao/core_onda2.md#texto-hexadecimal-e-consumidores).** Web and Settings entry tests passed (ZsKdi9Dl, X0BKkE2i). FIONREAD passed on pipes, sockets and an error control (SnPHCKJt). Binder passed two cases in nbroWkvd and four corrected harness cases in Bh76Hm2W. The shared text pilot, 18 Core tests and 11 Android cases passed (mDpLgoUn, 5gpXy0wP, In4jAbbA and 4Dj5vRXb). Case registration, migration and consumer checks passed (HLTXzM4d, 263v5Lil, IfRnbqLX). No full Cargo rerun after these migrations.

**AET-241 · [Installation identity](../research/reconstrucao/core_onda2.md#identidade-de-instalação).** Three tests passed (llMMuqNw) using the existing MEKb9Edu binary. No rebuild, measurement or full suite. Incremental report 3f4aae7a counted 2,500 decisions, 20 creations and 4,428 missing origins before the next reconciliation.

**AET-241 · [Host load and Linux layout](../../tasks/241-reconstrucao-core.md).** 677e7656 moved host sampling into Darwin process support. HLOAD1 and SYSINFO1 failed before migration (JtGfI2kB, rMxLkoXx), then passed (xDOP9mWr, HfqukF97). The main native run passed eight tests (MEKb9Edu), with child runs reported separately. Both descriptor placement pilots passed (LnefiCDT). Case inspection passed (YudtyrO1). No benchmark or integrated validation.

**AET-241 · [Unix packet capacity](../research/reconstrucao/interfaces_continuo.md#capacidade-unix).** 27 native socket and packet tests passed (kJhYrJLi). Eight Linux pilots passed (51LwTwHa) and one Darwin capacity pilot passed (tg3SNb2o). Consumer and inspector checks passed (x8MJoTvG, 56g8fpFs). The legacy inventory still differs by the same 16 entries (skV8ySy5).

**AET-241 · [Shared Linux field reads](../../tasks/241-reconstrucao-core.md).** LW3 failed before migration (50E6VfSG). Ten pilots passed (gp5DUmqV) and 15 filtered native tests passed across LW2 and LW3 (1mLkbr9v). The inspector passed (NtcqXoS6). Five supplementary Core tests passed (j9jbjcdW). These checks do not cover every syscall.

**AET-241 · [Guest vector fields](../../tasks/241-reconstrucao-core.md).** R241-LW2 failed before delegation (glgiWEzl). Eleven of twelve pilots passed (BIjkHzE3). LCX5 initially failed to compile because the isolated harness lacked the Core byte contract. Including the production module fixed the rerun (N4xjymRg). The case inspector passed (Nr6DPC6w).

**AET-241 · [Application support paths](../research/reconstrucao/core_onda2.md#ambientes-e-raiz-de-suporte).** 649fecb6 passed 27 native tests (YB3RtLoS), ten additional account tests (zK3RIMY8) and the independent Android path pilot (ILepkx6v). The inspector accepted the corrected case name (xkVubuKA). Migration and consumer checks passed (3qUtYwYM, ywJ6YC4F). The legacy inventory still reports the same 16 differences (DJjq8bGL vs PiWTQpg1). Formatting passed for the constants modules (PqF9TNHM). The wider check reported differences in existing files (6Y1sTd4w).

**AET-241 · [Container reservations and procfs](../research/reconstrucao/core_onda2.md#reservas-e-recuperação).** Shared reviewed 29 Core decisions. Linux now uses the shared CRC32 while retaining gzip framing. R241-GZ1 failed on the missing delegation (VovltBlu), then passed (Rjab6GTj), including the one-block boundary and oversized input rejection. Six native tests passed (XIQcMHAP) and the isolated inspector check passed (gaPzz8px). No integrated run.

- [AET-241 · Container names and Linux words](../research/reconstrucao/core_onda2.md#publicação-e-armazenamento) · 53 native cases passed. The container group passed 43 focused tests and the Linux group passed ten. No integrated run.

- [AET-241 · Container preview](../research/reconstrucao/core_onda2.md#prévia-e-inventário-de-containers) · 12 focused pilots passed across APK sets, admission, preview and ownership. No integrated Android run.

- [AET-241 · Binder capture](../research/reconstrucao/fases.md#conversão-no-binder) · Three native tests and 11 pilots passed, including distribution defaults with explicit overrides. The governance suite passed 36 tests. No timing claim.

- [AET-241 · GraphicBuffer marker](../research/reconstrucao/fases.md#marcador-de-graphicbuffer) · 13 native tests and three pilots passed. The Linux export and Android reader use one marker definition and retain independent checks.

- [AET-241 · Exact method locations](../research/reconstrucao/fases.md#inventário-arquitetural) · 35 governance tests passed. The inspector returned 7,054 methods under src. Unmatched methods still require reconciliation against the frozen original IDs.

- [AET-241 · Phase ledgers](../research/reconstrucao/fases.md#inventário-arquitetural) · 33 governance tests passed. The incremental report kept the optimization gate closed. The initial 404 decisions are submissions awaiting reconciliation and review.

- [AET-241 · ZIP6](../research/reconstrucao/fases.md#zip-e-apk) · 19 native tests passed, one ignored. Seven focused pilots and seven inventory tests passed. The 16 earlier inventory differences remain open.

- [AET-241 · Core 231–239](../research/reconstrucao/core_onda2.md#reset-e-vínculo-visual) · Nine pilots and five native tests passed. Matching request lists now yield three name reads instead of six in the fixture. Both registries still check each distinct name.

- [AET-241 · Storage accounting](../research/reconstrucao/core_onda2.md#medição-de-armazenamento) · Five pilots and three native tests passed. Building the nine paths with simulated I/O now takes zero fresh allocations, down from seven.

- [AET-241 · Store paths](../research/reconstrucao/core_onda2.md#partição-da-store) · 16 pilots and 16 native tests passed, eight ignored. The path test covers three shard prefixes and distinguishes host paths from Store keys.

- [AET-241 · Startup receipts](../research/reconstrucao/core_onda2.md#startup-e-identidade-decimal) · 15 pilots and 7 native tests passed. Fresh allocations fell from two to zero for one valid receipt. No end-to-end timing claim.

- [AET-241 · Session helpers](../research/reconstrucao/core_onda2.md#adaptador-e-auxiliares-da-sessão) · 13 native tests passed, one ignored and 11 pilots passed. Private fixtures covered removal, repair and replacement in both build layouts.

- [AET-241 · APEX projection](../research/reconstrucao/core_onda2.md#medição-e-projeção-apex) · The TSV/XML pilot counted two fresh allocations, down from seven. Ten pilots and seven native tests passed, seven native cases ignored.

- [AET-241 · Regime manifest](../research/reconstrucao/core_onda2.md#manifesto-do-regime) · QuickCore without offers went from 10 allocations and 15 reallocations to one allocation and no reallocations. 20 native tests and 21 pilots passed, one native case ignored.

- [AET-241 · User settings](../research/reconstrucao/core_onda2.md#diretório-de-configurações) · 45 native tests passed, two ignored, nine pilots passed. The original stability test is unchanged.

- [AET-241 · Embedded activity paths](../research/reconstrucao/core_onda2.md#perfil-embutido-da-activity) · Five consumers share a single parse. 61 native tests passed, three ignored, 22 pilots passed. The offline no-default-features check passed.

- [AET-241 · QuickCore local build 232](../research/reconstrucao/core_onda2.md#build-232-e-supervisão) · Restored both Swift helpers byte-for-byte. Fossify Notes presented 99 frames by the observation point. Worker and display selection passed 18 native tests and 12 pilots.

[AET-241 activity start identity](../research/reconstrucao/core_onda2.md#sequência-de-início-da-activity) · 163 native tests passed, one ignored, 32 pilots and one separate managed worker test passed. No-default-features check passed.

[AET-241 direct launch review](../research/reconstrucao/core_onda2.md#abertura-direta-e-supervisão) · Nine jobs pilots and one exact native scheduled job test passed. The initial filter matched no tests.

[AET-241 private channels](../research/reconstrucao/core_onda2.md#canais-privados-e-produtores) · 221 native tests passed, one ignored, 40 pilots passed. Settings and Studio passed offline cargo check.

[AET-241 single receive](../research/reconstrucao/core_onda2.md#espera-por-sinal-único) · 221 native tests passed, one ignored, 36 pilots passed and one separate admin selector passed. No integrated run.

2026-12-30 · [AET-241](../research/reconstrucao/core_onda2.md#agrupamento-no-admin-e-declarações-android). Admin grouped 128 rejected samples with four copies of the tracked fields. Two exact selectors each ran one test. Twelve native permission and visibility tests passed.

2026-12-30 · [AET-247](../research/reconstrucao/core_onda2.md#core-116-a-121-e-packages-list). The package-list pilot used one allocation for a single row and eight for 257 rows, down from four and eleven. 32 native tests and 25 pilots passed.

2026-12-30 · [AET-247](../research/reconstrucao/core_onda2.md#core-106-a-115-e-estado-instalado). Package-state tests and 31 pilots passed. Two original ELF images were compared against the new page selection. The 97-library ABI fixture used 5 allocations instead of 98, the single-library fixture used 3 instead of 2.

2026-12-30 · [AET-247](../research/reconstrucao/core_onda2.md#recibos-de-instalação-em-contracts). 88 focused native tests passed, one pinned-image fixture ignored. 41 pilots passed. The library also built without default features. Development build 232 predates this change.

2026-12-30 · [Development build 232](../research/reconstrucao/core_onda2.md#release-de-desenvolvimento-02374-build-232). CLI and dashboard 0.23.74 verified, including compact output. QuickCore presented frames for org.fossify.math. No full application or lifecycle test.

2026-12-30 · [AET-241](../research/reconstrucao/core_onda2.md#android-shared-e-platforms-em-paralelo). 62 native tests passed after the Android change, including 40 installd, 15 ZIP and 7 IOSurface hub tests. Seven focused pilots passed. The ZIP capacity comparison covered 1,470 admitted combinations.

2026-12-30 · [AET-247](../research/reconstrucao/core_onda2.md#core-98-a-105-e-leitura-dos-pins). Four temporary allocations dropped to zero across four pin rows. 33 pilots and 15 native tests passed, one archived fixture ignored. The separate shared baseline passed 48 tests.

2026-12-30 · [AET-247](../research/reconstrucao/core_onda2.md#core-85-a-97-e-réplicas-de-pacotes). The library check without default features passed after restoring the public APK size limit. 15 native tests passed, one archived case ignored. All 32 focused pilots passed.

2026-12-30 · [AET-247](../research/reconstrucao/core_onda2.md#core-69-a-84-e-digest-de-apk). Seven focused Rust tests and 34 pilot tests passed. The eight-name fixture went from eight allocations to zero. No launch time or peak RSS measurement.

2026-12-30 · [AET-241/248 QGK and folder reviews](../research/reconstrucao/core_onda2.md#contrato-de-snapshots-do-qgk-e-revisão-paralela). 39 runtime tests, six admin library tests and eight admin integration tests passed. Observation and folder pilot suites passed separately. No integrated baseline claim.

2026-12-30 · [Linux](../research/reconstrucao/rodada_linux.md), [guest ABI](../research/reconstrucao/rodada_guest_abi.md) and [environment](../research/reconstrucao/rodada_environment.md). 30 pilots passed after resolving the two historical checks. 21 native tests and two additional controls passed. No end-to-end memory or latency claims.

2026-12-30 · [AET-248 health observations](../research/reconstrucao/core_onda2.md#core-65-a-68--observação-de-saúde). Three native gate tests and 13 pilots passed after restoring focused selection. No new runtime metrics.

2026-12-30 · [AET-247 installd stage checks](../research/reconstrucao/rodada_installd.md). The synthetic batch removed eight allocations and two reallocations. Fourteen pilots and the named stage removal test passed. No disk or latency measurement.

2026-12-30 · [AET-245 Traces filters](../research/reconstrucao/rodada_traces.md). The Swift probe observed three to zero repeated filter publications and two to one reset publications. Optimized build passed. No installation.

2026-12-30 · [AET-241 folder assignments](../research/reconstrucao/frentes_onda2.md). Checked all 5,471 original positions and 679 original source files across 40 disjoint blocks. Assignment counts do not measure reviewed methods.

2026-12-30 · [AET-242 focused selector](../research/reconstrucao/core_onda2.md#seletor-da-segunda-onda-após-1f1dd986). Both lists contain 1,588 tests. All 17 renamed cases passed, as did 13 observation pilots and five selector tests.

2026-12-30 · [AET-242 migration map](../research/reconstrucao/core_onda2.md#mapa-de-destinos-após-2f965ade). 3,828 present rows and 1,257 existing exclusions. Five checker tests passed. The separate legacy inventory still reports 17 paths.

2026-12-30 · [AET-241/247 launch frames](../research/reconstrucao/core_onda2.md#core-47-a-64--mensagens-de-lançamento). 16 Rust tests passed, one signed fixture ignored, 28 pilot tests passed. A full writer accepts the catalog frame in one call instead of two.

2026-12-30 · [AET-241/247 bootstrap and broker](../research/reconstrucao/core_onda2.md#core-39-a-46--bootstrap-e-broker). Six Rust tests and 17 pilot tests passed, including intentional trace delivery errors.

2026-12-30 · [AET-241 session property list](../research/reconstrucao/core_onda2.md#core-25-a-38--propriedades-de-sessão). With stubbed I/O, allocation and resize calls fell from 18 to 2 for install and 26 to 2 for launch. 4 native tests and 16 pilot tests passed.

2026-12-30 · [AET-241/248 supervised waits](../research/reconstrucao/core_onda2.md#core-12-a-24--espera-supervisionada). 46 native tests passed, 3 ignored. 49 pilot tests passed. No startup or memory claim.

[App snapshot](../research/reconstrucao/core_onda2.md#revisita-core-2-a-11). Two fresh allocations became zero in the frozen-row comparison pilot. Five pilots and ten native tests passed. Pending-app checks after eb151384 passed four native tests and three administration pilots.

[Typed APK findings](../research/reconstrucao/core_onda2.md#core-427-a-455). The final focused runs passed 22 native tests, 32 admission pilots and 23 profiling pilots. Diagnostic wording no longer determines admission.

- 30 Dec 2026 · [AET-246 graphics and gate constants](../../tasks/246-bases-core.md#décima-segunda-rodada) · 331 graphics and Binder tests, 23 event tests and 81 admin tests passed. Reconstruction passed 18 graphics and 19 event cases. The Inspector selector rejected the catalog at R248-VOL1. M00 stopped at workspace formatting.

[Child supervision](../research/reconstrucao/core_onda2.md#core-418-a-426). Fifteen call sites now share the nonblocking poll. 37 native tests passed, three ignored. Two pilot groups passed 30 and 45 cases.

- 30 Dec 2026 · [AET-246 installation receipts](../../tasks/246-bases-core.md#décima-primeira-rodada) · Cargo check, 126 Rust tests and 49 reconstruction checks passed. M00 stopped at formatting. On a formatted copy, fixture generation passed and Clippy stopped the run. The remaining diagnostics with source locations also occurred on the control revision.

[Service stop and domain decisions](../research/reconstrucao/core_onda2.md#core-410-a-417). One typed event per traced service. Eighteen native tests and twelve pilots passed, including collection after log failure.

- 30 Dec 2026 · [AET-246 guest files, units and Binder](../../tasks/246-bases-core.md#décima-rodada) · Cargo check passed. No forbidden dependencies on Core constants remain. 494 Rust tests and 162 reconstruction checks passed, six Rust tests were ignored and two failures reproduced on the original revision. M00 stopped at the existing formatting check.

[QuickCore binding](../research/reconstrucao/paralelismo_quickcore.md). Ten focused tests passed. The private-volume candidate presented four frames with 170.22 ms of actual overlap. The serial control stalled after one frame. No end-to-end speedup established.

- 30 Dec 2026 · [AET-246 telemetry and launch keys](../../tasks/246-bases-core.md#nona-rodada) · The exporter and Traces reader share the 64 MiB ceiling. All 43 focused runtime tests, 81 admin tests and 72 reconstruction cases passed.

[QuickCore overlap](../research/reconstrucao/paralelismo_quickcore.md). Across 12 release samples per mode the median for two image reads fell from 64.96 to 35.31 ms. Median peak process RSS rose from 10.80 to 10.91 MiB. Five worker artifact tests passed (kQeZEpGi).

- 30 Dec 2026 · [AET-246 binary units and read limits](../../tasks/246-bases-core.md#oitava-rodada) · All 81 admin tests, 46 focused runtime tests, 37 reconstruction cases and two standalone ELF header tests passed. Admin formatting still reports the same five files as the baseline.

[Aether Traces](../../tasks/245-perfil-controles.md) now uses the suite icon compiler (20cc5844). The light ICNS matched the installed bundle and strict signature verification passed (rJq1uGSZ). The installed reader passed N8rIxAUT. Dark and glass variants remain untested.

[Core 387–393](../research/reconstrucao/core_onda2.md#core-387-a-393). A full valid 1 MiB capture kept its allocation. All 24 focused tests passed serially and in parallel after an initial transient profiling failure.

- 2026-12-30 · [Aether Traces local viewer](../research/reconstrucao/core_onda2.md#aether-traces-local). Rust reader passed 3/3. Installed app 0.23.73 (231) passed strict signature and capture checks in `1sLk9FBY` and `vRklLyUT`. Viewer showed 22 stages in one real session. No live collection or overhead claim.

- 2026-12-30 · [Core 367–386](../research/reconstrucao/core_onda2.md#volumes-e-entrada-única-do-apk). Settings pilot allocation count fell from 28 to zero for 16 probes. `tHL9df8i` passed six volume tests. `6fsX97dx` passed 12 native tests and `HUbRC1ML` passed eight pilots. The incremental governance report still lists 32 unproven requirements.

- 30 Dec 2026 · [AET-246 property protocol and inode metadata](../../tasks/246-bases-core.md#sétima-rodada) · Offline counter-audit compilation and formatting passed. All 84 focused Rust tests and 40 reconstruction cases passed.

- 2026-12-30 · [Core 356–366](../research/reconstrucao/core_onda2.md#transferência-única-por-geração). `qKQv6BKX` passed 15 native checks including two generations of four competing participants. `VsMqgIsO` passed 12 pilots. A second package binding during preparation was reproduced before the fix and rejected afterwards.

- 2026-12-30 · [Local release candidate 0.23.73, build 231](../research/reconstrucao/core_onda2.md#candidata-local-231). CLI `boKv7iC4` and dashboard `WBo9uePm` built and passed strict signature checks. Seven release plan tests passed. With private homes under target, Fossify Math displayed six and seven frames on QuickCore. Both runs logged a ZIP exception. Separate temporary homes under /tmp failed.

- 30 Dec 2026 · [AET-246 Binder identities](../../tasks/246-bases-core.md#sexta-rodada) · Offline library and counter-audit checks passed. All 187 focused Rust tests and 79 reconstruction tests passed, including the Rust check for a single trailing NUL in three Binder contexts.

- 2026-12-30 · [Core 346–355](../research/reconstrucao/core_onda2.md#partes-do-apk-e-recuperação-de-código). Optional split type reads fell from two to zero with two signatures still checked. Two recovery scans copied zero unrelated names instead of 130. `tCfTQWlx` passed 26 pilots, `h6k5ms6H` passed 40 visual tests with one ignored, `jmeTi5CK` passed three directory tests.

- 30 Dec 2026 · [AET-246 Android constants](../../tasks/246-bases-core.md#quinta-rodada) · Verified 175 distinct manifest attribute names and IDs. The offline counter-audit check passed. Rust passed 346 focused cases with 4 ignored. All 135 selected reconstruction tests passed. The separate inspector selector still rejected catalog line 1592.

- 2026-12-30 · [Core 339–345](../research/reconstrucao/core_onda2.md#recuperação-e-publicação-do-runtime). `R8Qc5360` passed 22 focused checks. `45bBNLTY` passed 40 visual tests with one ignored. The temporary path reused its existing workspace across both provisioning modes. No latency measurement.

- 2026-12-30 · [AET-247 admission](../research/reconstrucao/core_onda2.md#controles-de-admissão). All 22 focused checks passed in `3jV9AZGi`, including 18 admission and opening checks. Two native installd tests passed in `1878uEMl`. Ten in-memory changes were rejected.

- 2026-12-30 · [Core 333–338](../research/reconstrucao/core_onda2.md#abertura-da-sessão-do-sistema) at `f9064a17`. System snapshot opening is shared across five more callers. `jIhcxoct` passed 15 tests with one archived recovery check ignored. No new rustfmt differences. The local build 230 predates this refactor.

- 2026-12-30 · [AET-247 catalog ownership](../research/reconstrucao/core_onda2.md#catálogo-e-identidade). The original 38-body digest passed across two owners. Four simulated regressions were rejected. Broader checks passed 14/18.

- 2026-12-30 · [Core 329–332 and local candidate 230](../research/reconstrucao/core_onda2.md#candidata-230-e-instalação-pendente). CLI `kldZYHAt` and dashboard `1vpNTyk2` built. Both report 0.23.72 (build 230). Strict signature verification passed. QuickCore displayed the first Fossify Math frame in `Ai499BPL` with a boot classpath ZIP warning. Focused tests passed 7/7, broader admission checks passed 13/18.

- 30 Dec 2026 · [AET-246 shared constants](../../tasks/246-bases-core.md#quarta-rodada) · Offline library and counter-audit test checks passed. Rust passed 248 focused cases, with 10 ignored. Both vold checkpoint replies met the one-allocation limit. Reconstruction passed 131 of 132 cases. The selector also rejected catalog line 1592 on the isolated baseline `a4c758de`. Full regression and M00 remain pending.

30 Dec · [Visual launch and entry checks](../research/reconstrucao/core_onda2.md#abertura-visual-e-presença-de-registros). Eight native tests and eight opening and approval pilots passed in isolation. Five pre-existing package admission checks remained open. The rebuilt local arm64 release displayed org.fossify.math in QuickCore for a bounded smoke test. The older detached build depends on a removed runtime root.

30 Dec · [Installation receipt allocations and test build](../research/reconstrucao/core_onda2.md#recibos-de-instalação-e-alocações). Isolated arm64 release cf1171a4 with keystore, version 0.23.71 build 229. CLI smoke checks and ZIP integrity passed. Separate 8446c5cf codec change passed seven isolated pilot tests, with three native tests on the working tree.

30 Dec · [APK and environment constants](../../tasks/246-bases-core.md#terceira-rodada). All three offline checks passed with warnings. 87 Rust tests and 19 isolated Python cases passed. Ten Rust cases were ignored. Previous permission and graphics findings remain open.

30 Dec · [Shared Android constants](../../tasks/246-bases-core.md#constantes-compartilhadas--30122026). Both offline library checks passed with warnings. Each focused run had 157 passes, one failure and one ignored case. Concurrent permission writes failed with ENOENT in three paired trials on both e4b0de10 and the changed tree. Graphics credit failed once in the wider selection and passed all six paired trials. No full regression.

30 Dec · [Settings volume origin](../research/reconstrucao/core_onda2.md#origem-do-volume-de-settings). Six focused cases passed. The unchanged record skipped both prefix scans. Offline library check passed with 24 warnings, targeted rustfmt passed.

30 Dec · [Canonical identity text](../research/reconstrucao/core_onda2.md#forma-textual-da-identidade). Three copies reduced to one. Sixteen targeted tests passed twice. Two offline library checks passed with warnings. Low disk space prevented refreshing both indexes for this change.

30 Dec · [Shared constants](../../tasks/246-bases-core.md#constantes-compartilhadas--30122026). Both offline checks passed with warnings. All 39 focused tests passed with incremental compilation disabled after a missing object file. No full regression or performance measurement.

30 Dec · [APK snapshot](../research/reconstrucao/core_onda2.md#leitura-de-apk-por-descritor). One reader for worker and languages. Three Rust and nine Python tests passed. Both offline checks passed with warnings. No runtime performance estimate.

30 Dec · [Incremental requirements](../research/reconstrucao/requisitos.md#piloto-de-governança). AET-242 under AET-241. Offline architecture build, 19 Python tests, 3 Rust layer tests and focused formatting passed. Three excess policy permissions reproduced and removed. Two of 34 checks proven in this slice. Exit 1 preserves 32 unresolved criteria. No runtime performance claim or full regression.

2026-12-30 · [AET-247 / R247-RCV1–3](../research/reconstrucao/core_onda2.md#recuperação-de-diretórios-temporários). Shared staging traversal now filters entries before copying names and closes the directory stream before acquiring locks. A concurrent fixture reproduced AlreadyExists with PID and time based paths. Using the existing random name source fixed the collision. All 28 focused Python cases and two runs of the same nine native tests with eight threads passed. Both locked offline checks passed with 24 and 14 warnings.

2026-12-30 · [AET-247 / R247-ENV1–2](../research/reconstrucao/core_onda2.md#raiz-de-ambientes). Reused the checked parent descriptor for named environments. Filtering 64 synthetic staging names went from 192 fresh allocations to zero. All 27 focused tests passed. Locked offline checks passed with 24 warnings for keystore with telemetry and 14 for keystore alone. No new formatting differences.

2026-12-30 · [AET-247 / R247-DIR3–4](../research/reconstrucao/core_onda2.md#criação-na-recuperação-e-no-cache). All 30 focused Python cases and two exact macOS library tests passed after migrating recovery and signature cache directory creation. The two stale ownership checks were reconciled against their historical source groups. Both offline checks passed with 24 and 14 warnings respectively. No full regression or Android differential run.

2026-12-30 · [AET-247 / R247-DIR1–2](../research/reconstrucao/core_onda2.md#criação-de-diretórios-privados). Five user-directory opens instead of ten and one default-directory initialization instead of two in an isolated concurrent pilot. All 24 focused Python cases and one exact macOS library test passed. Locked offline checks passed with 24 and 14 warnings. Two additional baseline checks APX9 and REC4 failed before modifying their target methods.

2026-12-30 · [AET-247 / R247-PW7](../research/reconstrucao/core_onda2.md#memória-da-seleção-de-candidatos). Peak live bytes above the input snapshot during candidate selection fell from 31,968 to zero on this toolchain for 512 packages, with and without relocation indices. Both listing orders still required three directory probes. All 23 focused tests, inventory.rs formatting and both locked offline checks passed. The checks emitted 24 and 14 warnings.

2026-12-30 · [AET-247 / R247-PW5–6](../research/reconstrucao/core_onda2.md#inventário-de-containers). Listing and package observation now share canonical selection and metadata error handling. Directory probes fell from seven to three in the synthetic listing. Both entry orders passed. All 22 focused tests and rustfmt on inventory.rs passed. Locked offline checks passed with 24 warnings for keystore with telemetry and 14 for keystore alone.

2026-12-30 · [AET-247 / R247-MAN3](../research/reconstrucao/core_onda2.md#pico-na-releitura). Releasing writer inputs before mandatory readback reduced peak live requested bytes from 38,570 to 30,730 in the isolated 64-split fixture. All 17 focused tests passed. The two locked offline checks passed with 24 and 14 warnings respectively. No RSS or startup measurement.

2026-12-30 · [AET-247 / R247-PUB1](../research/reconstrucao/core_onda2.md#publicação-do-recibo). First installs and updates now share receipt construction. The real reader rejected the unordered split fixture, retained as a negative control. All 16 focused tests passed with the added ordered case. Both locked offline checks passed with 24 warnings for keystore with telemetry and 14 for keystore alone. Existing formatting differences remain.

2026-12-30 · [AET-247 / R247-PID1](../research/reconstrucao/core_onda2.md#identidade-da-prévia). The preview pilot counted five signature copies before and zero after across five signed scenarios. All 16 focused tests passed, including a precomputed digest mismatch. Locked offline checks passed with 24 warnings for keystore with telemetry and 14 for keystore alone. Existing formatting deltas remain unchanged. Synthetic inspections only.

2026-12-30 · [AET-247 / fixture paths](../research/reconstrucao/core_onda2.md#leitores-da-fachada). Three tests failed after a fixture computed the former path. All 15 focused checks passed after switching to a shared fixture path. All three original hash assertions remain in force.

2026-12-30 · [AET-247 / Core 431–439](../research/reconstrucao/core_onda2.md#fachada-e-leituras-do-container). Ten focused tests passed after moving descriptor metadata readers and switching the installation package name to a borrow. Both locked offline checks passed with 24 warnings for keystore with telemetry and 14 for keystore alone. The two touched Rust files still fail formatting with the same removed and added lines as the previous revision. No Android or host installation was performed.

2026-12-30 · [AET-241 / R248-LPR1](../research/reconstrucao/core_onda2.md#reserva-e-processo-de-lançamento). Process selection with a stub provider counted 0/1/2/2 fresh allocations before and 0/0/0/0 after for absent, equal, changed and denied names fitting the buffer. Two focused tests and rustfmt passed. Locked offline checks with keystore plus telemetry and keystore alone passed with 24 and 14 warnings respectively. No end-to-end timing.

30 Dec 2026 · [AET-248 companion handoff](../research/reconstrucao/core_onda2.md#confirmação-do-processo-adicional). The initial pilot released an unserved client. Eight focused controls passed after the rendezvous and trace span. Formatting and both compile checks passed with 24 and 14 warnings.

30 Dec 2026 · [AET-248 artd activation](../research/reconstrucao/core_onda2.md#ativação-de-artd). Six controls passed with local sockets and a simulated listener refusal. Formatting passed and cargo check emitted 24 warnings. No Android service was launched.

30 Dec 2026 · [AET-249 Binder completion](../research/reconstrucao/core_onda2.md#resultado-compartilhado-entre-binder-e-core). The failing pilot recorded one of six explicit joins. Eleven targeted cases passed after consolidation. Formatting passed. Keystore checks with and without telemetry passed with 24 and 14 warnings.

30 Dec 2026 · [AET-248 direct Binder](../research/reconstrucao/core_onda2.md#binder-direto). Nine controls verified rejected startup, cleanup, trace links and worker confinement. Formatting passed. Cargo check with keystore and telemetry passed with 24 warnings.

30 Dec 2026 · [AET-248 scoped supervisors](../research/reconstrucao/core_onda2.md#coordenação-de-monitores-por-operação). Six broker and stop controls passed, as did 14 adapter controls and the additional native scoped thread test. Formatting and both keystore checks passed with 24 and 14 compiler warnings.

30 Dec 2026 · [AET-248 adapter supervision](../research/reconstrucao/core_onda2.md). Thirteen focused cases passed and a native child test confirmed EOF on cleanup and preservation of exit status 17. Formatting passed. Offline checks with keystore and with added telemetry passed with 14 and 24 warnings respectively.

30 Dec 2026 · [AET-241 wave 2](../research/continuidade-pos-m06.md). Of 42 previously uncatalogued focused cases, 39 passed on the first run. The three failures and five service controls passed after the fixes. Cargo check passed with 24 warnings. Hook replay in a disposable copy verified seven denials and 16 exceptions.

30 Dec 2026 · [AET-247 storage migration](../research/reconstrucao/tdd_installd_paths.md#migração-entre-ce-e-de). Nine native tests and 13 focused controls passed, the latter in both trees. Cargo check passed with 22 warnings. An already selected CE home now needs one mark read instead of two. Transfer requires extra identity checks. Rustfmt still flags the unchanged fixup_app_data signature.

30 Dec 2026 · [AET-247 directory identity](../research/reconstrucao/tdd_installd_paths.md#identidade-e-remoção). Eleven native tests and 22 focused controls passed, the latter in both trees. Formatting passed and Cargo check emitted 22 warnings. Median CE/DE preparation rose from 405.65 to 426.27 µs and empty directory deletion from 214.87 to 227.53 µs in a local test build. Startup impact remains unmeasured.

30 Dec 2026 · [AET-247](../tasks/247-admissao-identidade.md) · Isolated keystore and telemetry checks AqAwTu49 and HFSrnPMY passed with 22 warnings. Rustfmt Jf1hSIpR flagged dispatch and the unchanged delete signature in creation.rs from cb439cd7. Formatted dispatch, six service checks passed in JfmI9Lpv. Storage and dispatch passed abYrQcuS. The pre-existing frozen signature remains a formatting difference.

30 Dec 2026 · [Core traces and APEX](../research/reconstrucao/concorrencia_abertura.md) · Keystore and telemetry check passed with 22 warnings. Seventeen focused checks passed. One helper reduced median verification time on warmed APEX copies from 75.435 to 42.754 ms in the lab. [Cache replacement](../research/reconstrucao/tdd_installd_paths.md) reproduced and rejected. One Darwin test and 21 adjacent checks passed in isolation. No runtime parallelism added.

30 Dec 2026 · [AET-241 and AET-249](../research/reconstrucao/concorrencia_abertura.md) · Isolated keystore check passed with 12 warnings. The projection passed 21 package, 6 service and 12 observer and timeline checks. The synthetic service name transfer dropped from 36.81 to 19.92 ns median. A separate Notes run on build 229 recorded more CPU time than elapsed time in 55 of 103 intervals. No startup gain attributed to the service change.

30 Dec 2026 · [AET-241 and AET-247](../research/reconstrucao/concorrencia_abertura.md) · Notes QuickCore build 229 on the working tree. CLI to Metal took 2,612.614 ms and 3,033.334 ms with the external sampler. Both runs started under memory pressure. The difference does not isolate observer cost. Five recovered package pilots, 16 adjacent checks and ten timeline and observer checks passed. Full validation pending.

- 2026-12-29 · [AET-249 package choices](../research/reconstrucao/tdd_package_choices.md). Seven focused controls passed in both trees. The counted pilot avoided 28 unrelated record reads while five codes retained fresh decisions. Release build and QuickCore Notes smoke passed on the working tree, 21 frames displayed.

- 2026-12-29 · [AET-241 QuickCore](../research/reconstrucao/quickcore_auxiliares.md). Missing window helper reproduced exit 3 and worker SIGKILL in the control. Fixed the keystore-only build and helper diagnostics. Restored matching artifacts, Fossify Notes displayed 25 frames, exit 0. Five asset controls and nine opening controls passed on the working tree. Staged projection passed cargo check and 11 controls. Active review ledger still reports 801 rechecks and 579 pending bodies.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Second pass per method, wave 1](../research/reconstrucao/metodos_be2f97b1.md).** 130 new focused cases passed. 475 affected cases were repeated and 465 passed at first. The other ten had stale mounts and pass after the mounts were updated. An external app is now authenticated once per opening, and two presentation defects are fixed. No timing was measured. Phase 3 continues.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Channel retirement review](../research/reconstrucao/metodos_4dd06fba.md).** 13 new focused cases passed and 22 affected cases passed again. Four cargo checks passed on the active tree and on a clean copy of the index, with compiler warnings. The staged snapshot has 7,800 reviewed bodies and the catalog has 1,440 IDs. Phase 3 continues.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Reservation and channel review](../research/reconstrucao/metodos_d914a80a.md).** 20 new focused cases and two cargo checks passed with compiler warnings. The staged snapshot has 7,801 reviewed bodies and the catalog has 1,427 IDs. Eleven local-only bodies remain separate. Phase 3 continues.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Explicit capture veto](../research/reconstrucao/tdd_profile_veto.md).** VET1–4 and six controls passed. Run and open skip discovery on explicit refusal. The next eligible opening consumes the preserved request once.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Detached Binder diagnostics](../research/reconstrucao/tdd_first_use_log.md).** FUL1–4 passed. First use and transaction totals survive broken stderr. Synchronous backpressure remains open.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder response boundaries](../research/reconstrucao/tdd_channel_reuse.md).** CHN1–5 passed on local sockets. Three decoders reject impossible status bytes. A separate write shutdown prevents another send after a truncated reply on Darwin.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Python attempt receipts](../research/reconstrucao/tdd_python_receipt.md).** PYR1–4 passed on synthetic input, including partial output and source drift. No campaign suite was started.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Supervised VSync balance](../research/reconstrucao/tdd_vsync_balance.md).** VSB1–3 passed with a local worker fixture. The receipt now rejects injected residual reservations after joining. Event delivery and integrated cost remain open.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Property reads and capture controls](../research/reconstrucao/metodos_edb8dc45.md).** 7,799 method entries and 1,407 selectors. The offline checks passed with warnings after stale object cleanup.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Trace reference artifact](../research/reconstrucao/tdd_traces_reference.md).** BEN29–31 confirmed the optimized control contains a routing load only in D. No benchmark ran.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Loop and macro provenance](../research/reconstrucao/metodos_edb8dc45.md).** Four new scanner controls passed. Fourteen formatter sites now reference their definitions. The reports still identify 196 gaps.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [LMKD permission checks](../research/reconstrucao/tdd_lmkd_context.md).** Seven permissions required seven context resolutions instead of fourteen. Eight unstable reads reused one allocation. Integer parsing no longer overflows on a second sign.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Binder capture boundaries](../research/reconstrucao/metodos_edb8dc45.md).** Private requests and replies bypass reference capture. A broken sink no longer unwinds delivery. The launch selector stays out of descendant environments.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Staging and evidence](../research/reconstrucao/metodos_f8e8c0ad.md).** Local and staged library and test compilation checks passed with warnings. The method ledger covers 7,797 entries and the static catalog contains 1,388 selectors.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Health replay checks](../research/reconstrucao/tdd_health_audit.md).** BEN25–28 passed on synthetic receipts. The verifier rejects repeated process identities and compares raw data with sealed series.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Creation evidence coverage](../research/reconstrucao/tdd_create_proof.md).** Six controlled cases passed. Seven missing or partial records across two pilots now fail even with a complete directory inventory.

**2026-12-29 · [AET-251](../../tasks/251-recursos-host.md) · [Ownership validator reads](../research/reconstrucao/tdd_host_reads.md).** HR1–2 and all six directly affected pilots passed. The checker reads each facade once per invocation.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Installer and creation evidence](../research/reconstrucao/metodos_f8e8c0ad.md).** Package, reason and temporary paths no longer appear in installer commit logs. Missing creation records now fail boot validation. Real session execution remains pending.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Package installer commitments](../research/reconstrucao/tdd_installer_result.md).** Six pilots passed. Failed commits share delivery and keep the original status message. Exclusive rename preserved both files in the collision control.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Zygote and refusal paths](../research/reconstrucao/metodos_4dcc1f15.md).** The index accounts for 7,793 methods. The offline library and test check passed with warnings. Frozen legacy hashes were checked without execution.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Observation controls](../research/reconstrucao/plano_coleta_health.md).** Prepared isolated Health collection for three observation modes. R165-09 remains unmeasured.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Health observation harness](../research/reconstrucao/plano_coleta_health.md).** BEN20–24 passed, including two offline builds and synthetic validation of observation modes. No benchmark ran.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Case plan and individual adapters](../research/reconstrucao/metodos_4dcc1f15.md).** Twelve synthetic controls passed for planning and exact Python and Rust selection. The static catalog accounted for 1,370 IDs.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Compiled launch identity](../research/reconstrucao/tdd_zygote_dispatch.md).** Admission now resolves the first compiled launch pair without admitting bound sessions. ZR3 and ADM2–3 passed.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Zygote command ownership](../research/reconstrucao/tdd_zygote_dispatch.md).** Four local controls passed. Last-row lookup went from 13 catalog accesses to one. Owned normalization used zero allocations with zero, one and 512 IDs.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Closed refusal diagnostics](../research/reconstrucao/triagem_logs_ea1c.md).** Zygote and LMKD socket controls and installd failure pilots preserved replies and behavior with unwritable stderr. UID and package evidence still has dependent readers.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Binder and evidence readiness](../research/reconstrucao/metodos_ea1c5ca1.md).** The four method ledgers contain 7,790 reviewed bodies. Both the instrumented Core and minimal CLI compiled. Runtime cost is pending.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Measurement plan preflight](../research/reconstrucao/prontidao_bench_ea1c.md).** Plan generation accepts all three Gate observation modes. Producer and verifier now reject inconsistent measurement configurations before the first slot.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Shared Binder exception writer](../research/reconstrucao/tdd_binder_writer.md).** Five more services use the common writer. Synthetic payloads verified exception bytes and closed diagnostics under broken pipes.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Macro guards and attribution](../research/reconstrucao/tdd_site_macros.md).** The scanner visits matches guards and rejects unsupported cost claims in macro arguments. The two sampled variants still report 50 positions and 196 gaps.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Selector and diagnostic catalog](../research/reconstrucao/prontidao_suite_ea1c.md).** The static check found 1,218 registered Python methods, 123 Rust selectors and five separate diagnostics. A missing scanner namespace in the exact selector was repaired.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Health late death acknowledgement](../research/reconstrucao/triagem_forget.md).** The endpoint replay reproduced a lingering death subscription. Acknowledgement cleared it without releasing the new callback. Health reactivation, trace and closed stderr checks each passed.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Activity dispatch and ownership checks](../research/reconstrucao/metodos_b3f0ac01.md).** Checked 7,785 method records, 1,323 unique selectors and frozen input integrity. The active Core compiled with warnings.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Health cycle receipt](../research/reconstrucao/triagem_ben17.md).** The offline validator rejected a late cleanup error even with a complete local sequence. No runtime measurement was performed.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Activity exception diagnostics](../research/reconstrucao/tdd_transport_reason.md).** The Binder response preserved exception bytes. The stderr record excluded free text. Grant rollback and refusal paths passed the closed-pipe control.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Operation evidence and enum imports](../research/reconstrucao/tdd_site_globs.md).** Seven local enum imports resolved and all 50 candidate calls remained in the two scanned variants. There are 196 unresolved entries.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Health subscription ownership](../research/reconstrucao/tdd_health_cleanup.md).** All four native cancellation probes returned zero and descriptor counts returned to baseline. Five injected Binder failures retained a simulated reference despite zero local consumers.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Method and instrumentation inventories](../research/reconstrucao/metodos_fe76cecc.md).** Reviewed 7,780 methods across four scopes. The staged scan found 19 textual and 30 structural groups. Legacy integrity passed after restoring formatting in the manifest tests.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Measurement receipts](../research/reconstrucao/tdd_bench_capture.md).** Eight synthetic controls checked measurement sources, replica binding and preservation of the original logs. No timing campaign ran.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Array output and allocation tracking](../research/reconstrucao/tdd_residual_groups.md).** Ten array writes now share a delimiter loop. Two allocator entry points share post-allocation tracking. The two focal checks passed, including a null result and balanced releases.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Instrumentation discovery](../research/reconstrucao/tdd_site_catalog.md).** The two Rust scans located 50 positions in 23 bodies. All 6,315 bodies await instrumentation decisions. Ten focal controls cover resolution and receipts.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Bounded Gate history](../research/reconstrucao/inspecao_33b7.md).** Three focal checks cover a crowded journal and validated policy labels. Admin and Studio compiled. The last slot may represent the other owner when at least two rows fit.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Projection owners and content audit](../research/reconstrucao/metodos_33b766c6.md).** 7,778 methods reviewed and 1,282 selectors registered. Both feature checks passed. The revised plan retains two existing owners.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Residual groups by origin](../research/reconstrucao/metodos_33b766c6.md).** Seven new structural groups require contract review. Allocation tracking and list formatting are the next candidates.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Activity and package projection costs](../research/reconstrucao/metodos_33b766c6.md).** Synthetic queries reduced DER copies from 19 to zero and identity reads from 44 to 22. No change to authorization or installation.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Content comparison across revisions](../research/reconstrucao/tdd_common_adapters.md).** The parser matched 7,381 bodies across 1,232 unchanged files. No original unification candidate remains grouped by its previous signature.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Authority and common operations](../research/reconstrucao/metodos_157a0b7f.md).** Reconciled 7,777 methods and 1,274 selectors. Both compilation views and the four public pilots passed.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Shared operations and repeated work](../research/reconstrucao/metodos_157a0b7f.md).** Six groups addressed. The revocable choice fixture needed 72 reads instead of 90 and the reply fixture 12 allocations instead of 14.

**2026-12-29 · [AET-251](../../tasks/251-recursos-host.md) · [Supervisor signal dispositions](../research/reconstrucao/tdd_signal_restore.md).** Five signal pilots and one rollback control passed on synthetic Darwin calls.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Observer identity and host result ownership](../research/reconstrucao/revisao_grants_74d1.md).** Six observer and host-result controls passed. Cross-process connector lifetime still requires a separate proof.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Session ownership and registry separation](../research/reconstrucao/tdd_owner_access.md).** One lookup for authorized abandonment and no package clone in the listing pilot. Ten local installer hunks preserved.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Instrumentation catalog plan](../research/reconstrucao/plano_catalogo_sites.md).** Found 50 static candidates for 48 labels in the sample. A source site alone cannot confirm active measurement.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Thread exit, late media and consumer identities](../research/reconstrucao/metodos_74d13878.md).** Staged source passed the combined feature check. Registered 19 more selectors for a total of 1,256.

**2026-12-29 · [AET-251](../../tasks/251-recursos-host.md) · [Thread exit lock order](../research/reconstrucao/tdd_procfs_locks.md).** Five barrier and cleanup pilots passed for thread exit, rollback and wake-up.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Late media deliveries](../research/reconstrucao/tdd_media_end.md).** Three focused cases passed. Queue fragments no longer survive terminal release.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Settings refusal output](../research/reconstrucao/tdd_settings_output.md).** Three synthetic disclosures removed from host diagnostics with exact reply checks.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Candidate groups by content](../research/reconstrucao/tdd_copy_audit.md).** Eleven of 17 selected groups delegate shared work. Six require further changes.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Frozen compile-time inputs](../research/reconstrucao/tdd_consumer_links.md).** Verified 102 frozen bindings across 258 input operations in the staged snapshot.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Independent consumer verification](../research/reconstrucao/tdd_consumer_links.md).** A synthetic binding failure now fails the report even when legacy files are intact.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Method inventory and two independent build views](../research/reconstrucao/metodos_08662da8.md).** Reconciled 7,766 methods and registered 1,237 selectors. Both feature checks and four public pilots passed. Three of 130 redistributions remain partial.

**2026-12-29 · [AET-251](../../tasks/251-recursos-host.md) · [Descriptor operations](../research/reconstrucao/tdd_descriptor_owners.md).** Preserved both variants of descriptor opening. The public contract pilot passed.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Frame presentation and resource selection](../research/reconstrucao/tdd_presentation_owners.md).** Preserved presentation tests and local changes. Four resource selectors passed with the moved direct presenter.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Android service costs and neighbor identity](../research/reconstrucao/metodos_08662da8.md).** Checked audio misses, Zygote allocation counts and neighbor exhaustion. The 64-entry fixture dropped from 2,087 inspections to 64.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Supervisor and session controls](../research/reconstrucao/tdd_service_owners.md).** Supervision pilots preserve termination. CS2 and CS4 now exercise the moved Activity facade.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Installed container and Android package owners](../research/reconstrucao/tdd_container_owners.md).** Checked both variants without absorbing local changes. Rechecked the 41 affected selectors after moving container operations.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Integrated ownership review](../research/reconstrucao/metodos_e8b1e115.md).** 114 of 130 source transfers complete. Preserved 1,521 compiled test names and 22 ignored names. Feature check and four public controls passed.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [WebView response isolation](../research/reconstrucao/tdd_web_page.md).** A cross-page reply no longer consumes the caller’s callback. Evidence uses controlled peers.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Direct presenter test routes](../research/reconstrucao/tdd_presenter_routes.md).** Four focused controls and sixteen affected selectors passed. Preserved the ten original test names and bodies.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Android ownership and WebView lifecycle](../research/reconstrucao/metodos_e8b1e115.md).** Activity, facade and WebView controls passed. Two independent provider builds reproduced the pinned DEX. No APK was installed.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Source ownership and compiled test catalog](../research/reconstrucao/metodos_d2642f2a.md).** 19 origins, 7,763 method records across four inventories. Integrated compilation and four public probes passed. All 1,521 listed tests and 22 ignored names preserved without running the legacy suite.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Manual comparison and measurement controls](../research/reconstrucao/tdd_manual_evidence.md).** Ten focused controls on synthetic inputs. No Android run or production cost measurement.

**2026-12-29 · [AET-251](../../tasks/251-recursos-host.md) · [Shared directory entries and file I/O](../research/reconstrucao/tdd_host_owners.md).** Six source splits and sixteen controls including a real private file after an isolated double missed an integration failure.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Frame preparation and recovery](../research/reconstrucao/tdd_display_owners.md).** Seven source splits and nine controls. The recovery fixture prepares one frame and preserves CPU fallback.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder responsibilities](../research/reconstrucao/tdd_binder_owners.md).** Six ownership boundaries and twelve new focused controls. Corrected the service reference exposed by the integrated build.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Public contracts and session integration](../research/reconstrucao/metodos_2da69784.md).** The staged review covers 7,760 methods. All 1,521 keystore entries and 22 ignored names were preserved. Cargo check passed with warnings.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Display and window protocol](../research/reconstrucao/tdd_display_windows.md).** The response buffer dropped from 2,472 to 32 bytes. Ten broken relative fixture paths were fixed by retaining the original scene_wire facade.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Hosted session transfer](../research/reconstrucao/tdd_session_transfer.md).** Seven focused controls passed. The 200-delay schedule took one fresh allocation instead of 203. The keystore list was unchanged.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Admission and installed state](../research/reconstrucao/tdd_package_admission.md).** Ten focused cases and 27 related controls passed across admission, installd and two session consumers.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Manual integration catalog](../research/reconstrucao/tdd_target_catalog.md).** The opt-in target matched all 12 registered integration names with no ignored tests. Each control passed in isolation.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Activity, Package, Display and hosted sessions](../research/reconstrucao/metodos_08e473cb.md).** Four serial Cargo checks passed with warnings. The staged source ledger covers 7,753 methods. 57 of 130 migration plans have all target paths.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Session peer ownership](../research/reconstrucao/tdd_android_session.md).** Eight focused checks passed. Three hosted roles closed the parent endpoint on refusal. The signed fixture table was read once per startup.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Display ownership](../research/reconstrucao/tdd_display_split.md).** Seven focused checks passed. Anchor and producer lookup used at most one comparison in the pilot, down from two.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Package records](../research/reconstrucao/tdd_package_records.md).** Six new checks and six affected controls passed. Frozen test tails stayed intact across 17 files.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Activity module identity](../research/reconstrucao/tdd_activity_identity.md).** Six focused checks passed. Matching keystore catalogs preserved 1,521 names and 22 ignored tests without running them.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Session and CLI integration](../research/reconstrucao/metodos_400d877a.md).** 7,750 method decisions and 1,037 distinct registered cases. 48 of 130 redistributions have every destination. Migration still returns 1.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Startup, worker and binding](../research/reconstrucao/metodos_400d877a.md).** 127 splits used one fresh allocation instead of 129, excluding reallocations. The worker owns the launch receipt.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [GApps and package authority](../research/reconstrucao/metodos_400d877a.md).** The package projection is shared with its original test module after a visibility correction. Cargo checks passed.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Settings profile actions](../research/reconstrucao/tdd_settings_split.md).** The controller fixture reduced large package allocations from three to one for three actions. No AppKit click.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [CLI boundaries and protection labels](../research/reconstrucao/metodos_400d877a.md).** The typed Core preview omits user arguments. Both permission renderers used one sink call per label in the fixture.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Binder, Package and observation](../research/reconstrucao/metodos_d2043649.md).** 7,746 method decisions and 1,010 registered selectors. Migration reports 37 of 130 with all destinations and 16 partial.

**2026-12-29 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Bounded Admin reads](../research/reconstrucao/tdd_limited_file.md).** Descriptor validation and stream completeness passed six focused checks. The initial missing MetadataExt import was restored and checked.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Binder composition](../research/reconstrucao/tdd_binder_migration.md).** Five new controls passed. Compiled library listings preserved 1,521 names including 22 ignored. Listing only.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Icon and parcel owners](../research/reconstrucao/tdd_icon_parcel.md).** Five new selectors and eight dependent controls passed. No differential run.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Studio collection](../research/reconstrucao/tdd_studio_collect.md).** Stale turns and per-wake planning covered in isolated controls. GPUI compiled.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Evidence at the read limit](../research/reconstrucao/tdd_limited_file.md).** The reader rejected release confirmation with data beyond the 32 MiB boundary. Earlier scene and service observations remained visible.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Package, Studio and source checks](../research/reconstrucao/metodos_3d393b00.md).** 7,744 decisions in four scopes and 990 registered cases. 24 of 130 redistributions have every destination. The migration check still exits 1.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Package boundaries](../research/reconstrucao/tdd_package_split.md).** Six focused cases plus two archive and two admission controls passed. The isolated ZIP fixture uses Stored.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Performance page](../research/reconstrucao/tdd_performance_split.md).** Deferred serialization and borrowed sessions passed focused controls and GPUI compilation.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Binder module identity](../research/reconstrucao/tdd_module_identity.md).** Four synthetic selectors passed. Compiler identity and transfer remain separate.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Manual architecture report](../research/reconstrucao/tdd_governance.md).** Five synthetic controls and six schema consumer checks passed. No CI dispatch.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Review and integration over 6ffb8fe2](../research/reconstrucao/metodos_6ffb8fe2.md).** The ledger now covers 7,744 bodies. Frozen fingerprints passed. An initial test compilation caught a private method in the netd split. The corrected check passed. Migration still reports missing destinations.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [Studio and allocation reports](../research/reconstrucao/metodos_6ffb8fe2.md).** The Studio check passed with Admin and GPUI. Three groups needed 30 summaries instead of 60. The legacy reader requested 120 symbol addresses instead of 125.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Installed visual code](../research/reconstrucao/tdd_visual_code.md).** VC1–3, VR1–2 and VD1–3 passed. The parent still owns the private installation proofs.

**2026-12-29 · [AET-246](../../tasks/246-bases-core.md) · [System profile staging](../research/reconstrucao/tdd_system_split.md).** The five system profile modules compile together. SP1–4 and six focused controls passed.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder ioctl scope](../research/reconstrucao/tdd_ioctl_scope.md).** Four ioctl probes and four related controls passed. Thread exit and write_read no longer take an extra guest memory lock.

**2026-12-29 · [AET-243](../../tasks/243-abi-convidada.md) · [Guest ABI and Binder receiver](../research/reconstrucao/tdd_binder_buffers.md).** A successful reservation in the fixture visited 24 entries instead of 40 and used no per-slot key searches. LMKD and netd focused checks passed.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Review and integration over 6c97e75c](../research/reconstrucao/metodos_6c97e75c.md).** Four Rust scopes account for 7,740 reviewed methods and 945 new selectors are registered. Four serial checks and frozen test fingerprints passed. The migration check still reports missing destinations.

**2026-12-29 · [AET-245](../../tasks/245-perfil-controles.md) · [One-shot opening capture](../research/reconstrucao/tdd_profile_next.md).** Nine new probes and seven focused service and opening tests passed. The CLI and Settings compile. Native clicks, launcher acknowledgement and integrated costs remain open.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Settings review scope](../research/reconstrucao/tdd_settings_scope.md).** The Settings ledger matched all 146 scanned methods. Nested callbacks were reviewed separately.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Darwin allocation records](../research/reconstrucao/tdd_alloc_split.md).** AS1–3 and DAR1–3 passed. The largest decimal value used one buffer append, down from twenty in the probe.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder submission](../research/reconstrucao/tdd_binder_submission.md).** Three focused submission probes passed with the extracted module. No Binder boot.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Visual dispatch ownership](../research/reconstrucao/migracao_sessao.md).** Three focused probes preserved receipt order, revocation and final ownership. No Android launch.

**2026-12-29 · [AET-253](../../tasks/253-preservacao-isolamento.md) · [Physical migration coverage](../research/reconstrucao/tdd_migration.md).** Five local controls passed. The report returned 1 with 118 incomplete original mappings and 19 missing proposed additions. Migration is still in progress.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Silent update receipt and destination](../research/reconstrucao/tdd_update_identity.md).** Five targeted tests passed after integration. Reuse the received APK set and revalidate destination identity before publication.

**2026-12-29 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Close delivery on saturated FIFOs](../research/reconstrucao/tdd_session_close.md).** Three focused tests passed. A full queue no longer acknowledges an undelivered Close.

**2026-12-29 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Dormant instrumentation](../research/reconstrucao/tdd_stages_off.md).** 384 idle events made zero thread-local lookups instead of 384. The atomic load remains. Timings are pending.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Call review across three Rust trees](../research/reconstrucao/metodos_50dad60e.md).** Decisions cover 7562 indexed methods. CLI in both configurations, test targets, Admin and Studio checked successfully. Full validation remains open.

**2026-12-29 · [AET-243](../../tasks/243-abi-convidada.md) · [Guest iovec and CPU masks](../research/reconstrucao/tdd_iovec.md).** Eight targeted probes passed. Same-process copy allocations fell from five to three and the 64 single-word masks required no allocation. Synthetic memory only.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Review ledger and CLI compilation](../research/reconstrucao/tdd_delivery_frame.md).** Offline CLI checks with and without default features and the library and test targets passed with warnings. Final receipts 022332.nGqc1HOT, 022337.QAIjadtE and 022339.bIuH9JVJ. Both inventories matched 6575 decisions and 72806 call sites under src. No legacy tests ran.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Linux I/O and Core boundaries](../research/reconstrucao/tdd_linux_calls.md).** LCX1–6 and CEX1–5 passed in isolated fixtures. The scalar stream case required one fresh allocation instead of three. Tests included empty futex phases, persistence errors and four entry-point configurations.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Admission and package projections](../research/reconstrucao/tdd_admission_neighbors.md).** ANX1–5 retained authorization order and removed twelve unused light-manifest operations. PCX1–8 kept state publication after persistence, reducing allocations in that fixture from 279 to two.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder delivery preflight](../research/reconstrucao/tdd_delivery_frame.md).** DF1–5 checked local rejection before transmission, byte ordering, partial writes and channel closure. The 64-offset fixture needed one or two writes instead of 70 or 72. Six failed response continuations now close the socket. No claim of kernel call counts or supervisor cleanup.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Dual snapshot review](../research/reconstrucao/tdd_installed_lists.md).** Both CLI configurations and the library and test targets passed offline single-job cargo check with warnings. Receipts 020824.aO2nomKb, 020836.tZq5HD8O and 020840.nrFNazGY. Both inventories agree on 6090 decisions under src. Frozen test hash check 020726.n6DLK42j passed without running the suite.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Package and session lists](../research/reconstrucao/tdd_installed_lists.md).** PV8–9 reduced unrequested projections from 12 to zero and simultaneous projected records from four to one in the fixture. The same Binder framing now serves installer sessions. INS1–5, ACX1–4 and VOLX1–3 passed in isolated probes.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Package snapshots and catalog](../research/reconstrucao/tdd_catalog_calls.md).** CATX1–6 passed. Merging 256 records required two fresh allocations down from 770. Five items needed five classifications down from 20, with 96 additional bytes of temporary vector capacity. SNP1–5 characterized the two snapshots separately.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Queue admission and transaction callbacks](../research/reconstrucao/tdd_presentation_queue.md).** PQ1–3 passed. Rejected hits and misses preserve the three cached geometries. All 48 callback combinations matched including offsets. Credits and file references were modeled.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Guest mapping windows](../research/reconstrucao/tdd_mapping_calls.md).** MC1–4 passed. The last-window query on 4096 sorted mappings used 14 comparisons and visits. The split and disjoint name models preserved owners and offsets. No guest code ran.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Runner admission, ABI text and loader](../research/reconstrucao/tdd_runner_entry.md).** ER1–4 verified one preflight per entry and one metadata query per provider. [EL1–4](../research/reconstrucao/tdd_elf_loader.md) used inert images. Sequential offline locked CLI checks 015325.ZUoyO9Ug and 015334.Behbmw73 and library/test compilation 015338.L5LrSou5 passed with warnings. Frozen hashes matched 015237.RvsOJAC6.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Descriptor admission and allocation](../research/reconstrucao/tdd_descriptor_grants.md).** DG1–6 rejected guest path-only handles as private readers, preserved native offsets, and reduced visits from 2725 to 97 for a batch of 25 synthetic transfers. [FE1–4](../research/reconstrucao/tdd_file_entry.md) preserved page-bounded path reads. No real Binder exchange.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Activity, package and Web lifetimes](../research/reconstrucao/tdd_android_inputs.md).** AIN1–8 verified that Web backlog returned to zero after disconnect. [PV1–7](../research/reconstrucao/tdd_package_visibility.md) exercised package projections and [ASE1–6](../research/reconstrucao/tdd_activity_session.md) covered cleanup and partial failure. No end-to-end Web watch lifetime claim.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [CLI and test target compilation](../research/reconstrucao/tdd_native_admission.md).** Active checkout including ASE and PV. Offline locked checks with and without default features and library/test targets compiled with warnings. Receipts 014219.70sQXBXl, 014227.Kgwe9WXC, 014232.nRDc1Xco. No test suite executed.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [One whole-file hash per admitted APK](../research/reconstrucao/tdd_native_admission.md).** NA1–2 eliminated the second 32907-byte hash without losing per-library checks or changing split rejection. [LR5](../research/reconstrucao/revisao_linux_entry.md) separated the first lock from the per-call allocation, which fell from two to one.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Audio, netd, signals and sockets](../research/reconstrucao/tdd_audio_netd.md).** AN1–4 covered volume groups, client identity and bounded queries. [TS1–2](../research/reconstrucao/tdd_thread_signals.md) and [SV1–4](../research/reconstrucao/tdd_socket_views.md) covered PID and mask costs, rights and dump composition. No live signals or network.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Display timing and panel writes](../research/reconstrucao/tdd_display_timing.md).** DT1–5 checked geometry, callback ownership and parsing. Panel payloads took one logical write instead of 8 or 11. A local socket pair transferred descriptors, readiness and metadata were simulated.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Background provider lifetimes](../research/reconstrucao/tdd_neighbor_authority.md).** NBR1–6 preserved eligibility and avoided an overflowing sum of two live reference counters. NBR7 observed a retained lease after failed delivery. No lifetime change based solely on the simulated transport.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Worker compilation](../research/reconstrucao/tdd_review_positions.md).** Two sequential offline locked CLI checks on the active checkout, including pending display timing work, passed with warnings. Feature build 013056.H8O0pHHm and no defaults 013106.l3r1LJM9. Frozen inventory 012800.sfnhOpHe matched before DT.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Linux runtime and thread mappings](../research/reconstrucao/tdd_linux_runtime.md).** LR1–4 eliminated the NOFILE and thread name allocations. [PIN1–3](../research/reconstrucao/tdd_thread_pins.md) cut synthetic mapping probes from 4096 to 13. [LI5–7](../research/reconstrucao/tdd_netlink_compare.md) exercised the comparator and built a signed 16 KiB APK. Guest differential pending.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Windows and composition](../research/reconstrucao/tdd_display_inputs.md).** DI1–5 kept both shared reads and reduced fresh allocations from 17 to at most 3 for scaled rows. [DA1–4](../research/reconstrucao/tdd_display_authority.md) preserved focus notifications under partial failure.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Accounts and media](../research/reconstrucao/tdd_facade_accounts.md).** FACCT1–6 dropped stale account data on confirmed removal. [AMED1–6](../research/reconstrucao/tdd_activity_media.md) retained both filesystem checks. The first provider watch remained until close on partial failure in a controlled fixture.

**2026-12-29 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Versioned method positions](../research/reconstrucao/tdd_review_positions.md).** Q1–6 accepted both reviewed positions and rejected ambiguous or stale evidence. Staged sources and the active checkout independently resolved the same 4694 src decisions.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Volume ownership, package projections and window lifetimes](../research/reconstrucao/tdd_installd_root.md).** A real macOS xattr changed on rejection of an occupied data root. Both bootstrap paths now preserve it and use one fewer descriptor on the installer path. [Linux volumes](../research/reconstrucao/tdd_linux_volume.md) defer socket retention until descriptor publication. [Package settings](../research/reconstrucao/tdd_package_settings.md) share immutable records within one generation. [Scenes](../research/reconstrucao/tdd_display_scene.md) and [window sessions](../research/reconstrucao/tdd_window_session.md) preserve order and reject coordinate overflow. Both CLI configurations and compilation of test targets passed offline with warnings. No legacy test execution.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Binder transport, ELF and guest resources](../research/reconstrucao/tdd_binder_bridge.md).** The bridge read a ready 64-offset frame in three Read calls instead of 66. Four frame writes avoided four temporary allocations. Local tests covered partial worker startup, shutdown and failed diagnostics. [Shell](../research/reconstrucao/tdd_launch_wire.md) kept all six checks and removed 30 reallocations in the short fixture. [ELF](../research/reconstrucao/tdd_execution_elf.md) compared 114,696 page separation cases. [Netlink](../research/reconstrucao/tdd_linux_inet.md) separated datagram length from copied bytes. Forty new selectors include two [installd diagnostics](../research/reconstrucao/tdd_installd.md), both open. Offline locked CLI checks passed with warnings with counter-audit, telemetry, keystore, rust-window and alloc-profile and without defaults. Legacy hashes matched. No integrated battery.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Binder receiver and policy frames](../research/reconstrucao/tdd_binder_arena.md).** BA1–4 and COST4 passed. Range map visits fell from 324 to 24 for reservation and 400 to 25 for publication. Policy requests retain independent decisions. Both offline locked CLI checks passed with warnings.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Property publication](../research/reconstrucao/tdd_properties_area.md).** PRP1–6 passed. Serial prefix reads fell from 131072 to 240 bytes. No transient mappings for offline edits.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Startup inputs and memory snapshots](../research/reconstrucao/tdd_core_inputs.md).** CI1–5 passed. Bounded helper reads, FIFO refusal and no process vector clone below the physical peak.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Conditional site inventories](../research/reconstrucao/tdd_host_context.md).** HC1–2 passed on inert data. Skipped unused inventory buffers without changing required checks.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Fixed image catalog](../research/reconstrucao/tdd_thread_pointer.md).** TP1–2 passed. One ART catalog lookup and 3 page size calls instead of 45 in a synthetic inspection.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [PermissionInfo differential fixture](../research/reconstrucao/tdd_parcel_info.md).** Unsigned Android 35 fixture built and alignment verified. PIF6 passed with synthetic captures only. Device comparison pending.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Settings reads and generation slots](../research/reconstrucao/tdd_settings_table.md).** STB1–5 passed. Slot accesses fell from 527873 to 2049, tracked reads use a single lookup. No Android run.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [CLI translation and shell profiles](../research/reconstrucao/tdd_cli_language.md).** CL1–6 passed on synthetic arguments and private profiles. Preserved post-timeout arguments and rejected replaced startup files. Both offline locked CLI checks passed with warnings.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Host change observers](../research/reconstrucao/tdd_host_events.md).** HE1–2 passed in isolation. 256 markers drained in two reads. Successful library references are shared and released after the final stream.

**2026-12-29 · [AET-165](../../tasks/165-contrato-gates.md) · [Health replies and trace exhaustion](../research/reconstrucao/tdd_health_reply.md).** COST5–6 and four controls passed. Six replies avoid a second buffer. Generation exhaustion stops reports while callbacks still run and release normally.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [ZIP directory and preview](../research/reconstrucao/tdd_zip.md).** ZIP1–4 passed. A follow-up control ZIP5 rejects a changed file length before mapping. In-memory allocations fell from 259 to 130 for 128 ordered entries. Offline locked CLI checks passed with warnings in both configurations.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [CLI lookups and child output](../research/reconstrucao/tdd_cli_workflows.md).** CW1–4 passed. One UTF-8 decode per successful child, one package lookup per admitted row and no answer read on prompt failure.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Package parcel projections](../research/reconstrucao/tdd_parcel_info.md).** PIF1–5 passed in isolation. Permission fields now survive package serialization. Reference-device validation remains pending.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Metal address reuse](../research/reconstrucao/tdd_metal_host.md).** MT1–2 passed with test doubles. Invalid dimensions stop before mapping. One address per side for 256 visible rectangles. No GPU measurements.

**2026-12-29 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Graphics demand and recovery](../research/reconstrucao/tdd_zephyr_session.md).** ZS1–6 passed. No pressure or presenter query on EOF. Failed spawn, join and preparation allow retry after new work. Offline locked CLI checks with and without defaults passed with warnings. No GPU run.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [QuickCore observers](../research/reconstrucao/tdd_facades.md).** FAC1–7 and FAC9 passed in isolation. FAC8 and FAC10 reproduced identity and late delivery questions pending Binder validation.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Worker input costs](../research/reconstrucao/tdd_proof_inputs.md).** PI1–4 passed. Calibrated receipt allocations fell from 3 and 5 to 0 and 1. The time zone manifest takes one pass.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Host launcher discovery](../research/reconstrucao/tdd_launcher_host.md).** LH1–2 passed in isolation. One digest per scan and a reused buffer for metadata rules. No personal installation was opened.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Mach region boundaries](../research/reconstrucao/revisao_memory_details.md).** MAP3–4 passed with controlled responses. One-page queries use no result vector and reject overflow and stalled walks.

**2026-12-29 · [AET-241](../../tasks/241-reconstrucao-core.md) · [SQLite authorization and result limits](../research/reconstrucao/tdd_host_queries.md).** HQ1–2 passed against an in-memory database. Denied authorizer setup stopped preparation. Rejected results stopped after 0, 1, 4 and 2 cells instead of 5, 3, 6 and 3. Serial offline CLI checks with profiling and without defaults passed with warnings. Frozen hashes match.

**2026-12-29 · [AET-247](../../tasks/247-admissao-identidade.md) · [Direct session shutdown](../research/reconstrucao/tdd_worker_domains.md).** WD1–4 passed. Closed both audio channels on launch failure and unwind. Kept the original launch result on a broken diagnostic pipe. Stream tests used local private peers.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Focus, alarms and media queues](../research/reconstrucao/tdd_audio_alarm.md).** AAM1–7 passed. Failed dispatcher acquisition releases only the new focus handle. Alarm replacement dropped from 507 to 7 comparisons for the seventh of 500 listeners. Late queue writes after session end remain open.

**2026-12-29 · [AET-249](../../tasks/249-autoridades-android.md) · [Session ownership and LMKD](../research/reconstrucao/tdd_lmkd_state.md).** LMK1–10 passed with synthetic process records. Two startup loads became one per service. Fully overridden settings made seven property lookups instead of thirteen. The idle watchdog releases its session on shutdown.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Darwin mappings and interface enumeration](../research/reconstrucao/tdd_memory_maps.md).** NET1 and MAP1–2 passed with controlled adapters. Single RW transition on RW load and one page-size lookup per placement. Offline serial CLI checks passed with profiling and without defaults. Frozen test hashes match.

**2026-12-28 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Keyboard and action parsing](../research/reconstrucao/tdd_window_inputs.md).** W7–8 passed in isolated Rust code. Key-down allocations fell from 16 to 3. AppKit was outside the measurement.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Installation inputs and display policy](../research/reconstrucao/tdd_visual_inputs.md).** AD1–3, VIN1–4 and DC1–4 passed. Pinned the recorded code before cleanup. Reused normal-profile permission projection and launcher lookup. No live display test.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Notification input and channel replies](../research/reconstrucao/tdd_notifications.md).** NTF1–6 passed. Four malformed requests no longer mutate state. Group list allocations fell from 21 to 1 in the fixture.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Job wakeups and network callbacks](../research/reconstrucao/tdd_network_follow.md).** JBR1–11 passed in focused pilots. One watch before waiting and zero after the last job. Eight recipients now need one shared link encoding per change, none on loss. Simulated route changes, no Android boot.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Natural CLI costs and Darwin launch ownership](../research/reconstrucao/tdd_natural.md).** CLI1–4 passed across 7,225 distance pairs. Long unmatched input took zero allocations in the probe. [PR1–2](../research/reconstrucao/tdd_process_policy.md) preserved spawn ownership. Both CLI checks passed with warnings. Legacy hashes matched.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Hosted session cleanup and input lifetime](../research/reconstrucao/tdd_activity_root.md).** AR1–2 passed. A failed manifest write still reaches wait and monitor joins when status is available. [VI1–2](../research/reconstrucao/tdd_visual.md) dropped the source APK before the session.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Document grant rollback and complete mode checks](../research/reconstrucao/tdd_document_grants.md).** DGR1–4, DGR6 and DGR7 passed. TAKE now rejects a partial match without mutation. The unsigned probe compiled and the comparator rejected nine synthetic failure cases. No device run.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Read queues and signal rollback](../research/reconstrucao/tdd_fd_events.md).** KQ1 and SIG1 passed. Small waits saved one scratch allocation and six injected setup failures restored signal handlers. Both CLI checks passed with warnings. Legacy hashes matched.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Activity handoff](../research/reconstrucao/tdd_handoff.md).** HOF1–4 passed with one immediate reuse decision and no extra Launch clone during size validation. HOF5 remains an open diagnostic.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Worker input ownership](../research/reconstrucao/tdd_app_worker.md).** AW1–2 passed. Companions no longer duplicate a discarded writer. The foreground and background presenter still receive an independent writer.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Suspend blocker storage and idle trim](../research/reconstrucao/tdd_suspend_trim.md).** ST1–3 passed. A live idle endpoint retained zero requested bytes after release, down from 280 on this toolchain. SUSP, INS and WIRE5 passed again.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Startup logs, sheet ownership and archive costs](../research/reconstrucao/tdd_startup_reader.md).** SR1–3 passed on a single preview pass. [WA1–2](../research/reconstrucao/tdd_window_actions.md) preserved pending replies in all 36 pairs. [TAR1–4](../research/reconstrucao/tdd_tar.md) passed. Both CLI checks passed with warnings. Legacy hashes matched. 1,961 of 7,488 active methods reviewed.

**2026-12-28 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Window event costs](../research/reconstrucao/tdd_window_packet.md).** Twelve state samples replaced 22 for twelve events. [Receipt ordering](../research/reconstrucao/tdd_window_state.md) survived revocation. No live AppKit measurement.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Service lifetime and account replies](../research/reconstrucao/tdd_authority_services.md).** Five service controls passed, including a refused watch and final passive disconnect. [Account replies](../research/reconstrucao/tdd_account_authority.md) stopped copying request options. ACC5 passed again.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Split ownership and boot records](../research/reconstrucao/tdd_visual_request.md).** Temporary checks now hold one split at a time. Launch retains all verified splits. [Boot projections](../research/reconstrucao/tdd_boot_files.md) took nine allocations instead of 18,004 on the repeated fixture.

**2026-12-28 · [AET-246](../../tasks/246-bases-core.md) · [Bounded policy and JSON decoding](../research/reconstrucao/tdd_json_reader.md).** On 512 keys, comparisons fell from 130,816 to 5,224. At 17 keys they rose from 136 to 197. A bad first digest stops after one item. Eleven exact standalone selections also passed.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [IOSurface relay work](../research/reconstrucao/tdd_iosurface_hub.md).** IOS1–2 passed in a controlled relay. Four messages without pending retirement required no retirement mutex acquisitions or clock samples, down from eight and four. Mach transport remains unmeasured.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Borrowed projection parents](../research/reconstrucao/tdd_app_snapshot.md).** AS1–3 passed. Temporary root duplications dropped from one, one and three to zero. Replacing the directory still caused rejection.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Bounded reference capture](../research/reconstrucao/tdd_binder_capture.md).** CAP1–3 passed. Four threads reserved 512 unique IDs. Another 64 requests skipped decoding. Both CLI checks passed with warnings.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder reference lifetime](../research/reconstrucao/tdd_binder_kept.md).** KPT1–3 passed. Holding 64 occurrences went from four allocations and four growths to three allocations without growth. The first batch reused its buffer. WIRE4–5 and BND1–4 passed again.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Account choice and consent](../research/reconstrucao/tdd_escolha_conta.md).** ACC1–6 passed. ACC2D reproduced a false inference after a failed initial read. Missing evidence now prevents deriving an account by difference. Valid empty and explicit results remain distinct.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Readiness and producer lifetime](../research/reconstrucao/tdd_readiness.md).** RDY1–3 passed. Complete lines were borrowed and a split input copied five bytes instead of 32,775. The Darwin queue returned to the initial descriptor set. Both CLI checks and the Studio check passed.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Process accounting](../research/reconstrucao/tdd_session_usage.md).** VM1–2 passed. A failed child enumeration no longer produces an empty leaf. The ordered reduction of shared views made no extra allocations on four controlled inputs.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Allocation accounting](../research/reconstrucao/tdd_darwin_alloc.md).** DAR1–3 passed with controlled allocation failures, address reuse and shutdown. The CLI check included alloc-profile. Real concurrent peaks remain unmeasured.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Package cache ownership](../research/reconstrucao/tdd_package_cache.md).** PC1–3 passed. The two root descriptor clones and one manifest clone were removed. Named entries and copies remain checked across publication.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Bundle reconstruction](../research/reconstrucao/tdd_bundle.md).** BND1–4 passed. Account choice parsed the body once. BND5 kept the existing duplicate check after observing quadratic movement of sorted positions.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Service attribution](../research/reconstrucao/tdd_titular.md).** OWN1–3 passed. A 1,024-service projection ran 1,024 usage classifications, down from 9,374. The first offer PID no longer borrows another client's role. Studio check passed.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Gate profiling boundaries](../research/reconstrucao/tdd_profile_gate.md).** GATE1–2 passed with controlled clocks and grants. Points alone could not attribute child time. No native latency measurement.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder object traversal](../research/reconstrucao/tdd_wire_objects.md).** WIRE4–5 passed. One traversal visited 13 positions instead of 26. The 64-FD fixture used one allocation and no reallocations.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Verified Binder offer reports](../research/reconstrucao/tdd_offer_report.md).** END5–6 and OR1–7 passed. Admin read the actual controlled broker output, rejected a missing terminal record and preserved legacy usage. CLI and Studio checks passed. No graphical run.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Borrowed UTF-16 interface tokens](../research/reconstrucao/tdd_wire_text.md).** Three new pilots passed. No transient allocation in the reserved writer or interface comparison. Ten observation, lifetime and mediation controls passed.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [Timing chart in Node](../research/reconstrucao/tdd_lab_timeline.md).** Three Node pilots passed for nine phases, missing observations and microsecond precision. No browser test.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [Independent journal samples](../research/reconstrucao/tdd_lab_binder.md).** Four synthetic cases passed. Separate budgets preserve activation samples under Binder traffic. No live profiling.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Private scratch sessions on exit](../research/reconstrucao/tdd_scratch_privacy.md).** Three ownership pilots and four controls passed. The direct loader rejects scratch directories.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Versioned preview collection](../research/reconstrucao/tdd_frame_source.md).** Four pilots passed. The Studio check exposed a stale window_story access. An extended control reproduced it and the corrected Studio compiled.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Presentation interval provenance](../research/reconstrucao/tdd_frame_timing.md).** Three pilots passed. The receipt interval stays separate from startup. A timeline axis has at most seven ticks.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Service inventory input and index](../research/reconstrucao/tdd_service_lines.md).** Five isolated pilots passed. Comparisons fell from 8,912,384 to 100,342 on a synthetic stream. Unknown event types no longer create missing services.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Binder lifetime confirmation at observation close](../research/reconstrucao/tdd_binder_release.md).** Four isolated pilots and three observation controls passed. The same PID and node number did not merge allocation lifetimes. The timestamp is an upper bound.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Studio logs by scope](../research/reconstrucao/tdd_studio_scope.md).** Three new pilots and two filter controls passed. The Studio check succeeded. No graphical run.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Late session metadata](../research/reconstrucao/tdd_session_metadata.md).** Six new pilots and four session controls passed. Ancillary changes reused the retained 4096-event vector. Abbreviations stop at UTF-8 boundaries.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [Run extension parsing](../research/reconstrucao/tdd_profile_parse.md).** Two new pilots and four controls passed. Original run arguments skip one repeated scan. Translated arguments keep canonical validation.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder request observation](../research/reconstrucao/tdd_binder_observation.md).** Three new pilots and three dispatch controls passed. With both observers, service lookups decoded two strings instead of five. A first dispatch required one offer probe instead of two.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Focus file identity](../research/reconstrucao/tdd_focus_version.md).** Five new pilots and 18 targeted controls passed. Binder and compositor analysis now share one pass over each broker log. Studio and both CLI checks passed.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [Profile evidence validation](../research/reconstrucao/tdd_lab_evidence.md).** Seven synthetic pilots passed. The collector rejected 18 invalid pairs, kept missing memory separate from zero, and classified four processes four times instead of eight. Raw files are isolated per attempt. No benchmark ran.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Bounded Studio subscriptions](../research/reconstrucao/tdd_collector_paths.md).** Six pilots passed. Two overlapping sets of 96 subscriptions reached 197 descriptors including three baseline handles and returned to three. The Studio check and navigation pilots also passed.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Gate accounting controls](../research/reconstrucao/tdd_observation_controls.md).** Reactivation released callback capacity in both cycles. Eight suspension commands produced twelve policy queries and eight writes in the fixture. Both negative probes caught the added work. Timing remains open.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Installer handoff and verified identity](../research/reconstrucao/tdd_installer_completion.md).** Four handoff and five neighbor pilots passed. A native queue retained the publication event for the next turn. A preliminary provider hint no longer supplies the signed manifest. The staged CLI also compiled without local developer edits.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Package change observation](../research/reconstrucao/tdd_package_watch.md).** Four focused pilots passed. One root open replaced two and four receipt reads replaced six. Watching two incomplete containers added two descriptors until unsubscribe. The catalogue signal source was simulated.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Trace windows and watch recovery](../research/reconstrucao/tdd_studio_watch.md).** Five watcher pilots passed, including real descriptor exhaustion and macOS kqueue teardown. Four window and four cache pilots passed after sharing the file version check. Continuous writes can temporarily hide a changing log.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Idle Health storage](../research/reconstrucao/tdd_trim.md).** The last unregister or death now releases callback capacity. Three focused pilots and the live refusal, last release and descriptor controls passed. Reactivation cost remains open.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Session identity and reuse](../research/reconstrucao/tdd_session_selection.md).** Four selection and four cache pilots passed. Cached sessions now detect equal-length journal replacement. Reusing a finished session avoided four event-vector allocations in four updates. The CLI, headless library and Studio checks passed.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Inspector endpoint totals](../research/reconstrucao/tdd_gate_projection.md).** Only detailed views materialize endpoint lists. Partial series no longer present an unknown total as zero. Two projection tests and both tree controls passed.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Split APK verification](../research/reconstrucao/tdd_apk_set.md).** Ordered comparisons dropped from 129 to zero fresh allocations for 64 splits. Gathering three ABI names went from 259 to five. Verification held one split mapping at a time and kept error order. These are fixture counts.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Broker integration and cross-project inventory](../research/reconstrucao/tdd_broker_wire.md).** CLI, minimal library and Studio checks succeeded offline with one Cargo job. Frozen test hashes matched. 1,110 of 7,398 methods reviewed and 306 selectors registered. Full suites remain deferred.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Packet and file boundaries](../research/reconstrucao/tdd_packet_cost.md).** Small frame sends no longer allocate a frame on the heap. A zero-length suffix or interrupted wait after partial delivery shuts down the stream. Name lookup used two fresh allocations instead of four. Oversized notes were rejected.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Versioned container reads](../research/reconstrucao/tdd_admitted_read.md).** Each admitted reader parsed one receipt instead of two and rejected byte-identical replacements. Streaming now enforces the same file owner rule as mapped and copied data. Six focused cases passed.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [Profile installation identity](../research/reconstrucao/tdd_open_reservation.md).** An empty installation identity cannot claim a direct or next-opening capture. Rejection precedes entropy for direct claims and record access for Next. Old reservations remain readable and cancellable.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [SuspendBlockers in Inspector and Traces](../research/reconstrucao/tdd_broker_wire.md).** Nine native owner reports from two endpoints in one process reached Admin. One endpoint stayed dormant. The other activated twice, shared and released its assertion. Repeated inspection left the journal unchanged. Missing and corrupted records yielded Unknown. Studio compiled. Full hosted launch, GUI and timing remain open.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Core review and focused checks](../research/reconstrucao/tdd_native_poll.md).** 957 of 7,364 methods reviewed. Offline CLI and minimal library checks passed with 38 and 110 warnings. Health released all tracked descriptors. Frozen test inventory matched. No full suite or M00 run.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Darwin and guest poll](../research/reconstrucao/tdd_native_poll.md).** One native wait now preserves all masks for up to 1,024 tested aliases. The 128 single waits took zero fresh allocations, down from 256. Guest doubles recorded no vector growth. Android comparison pending.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [LMKD wait](../research/reconstrucao/tdd_lmkd_poll.md).** The focused loop checked four terminations instead of seven and reduced fresh allocations between waits from three to one. Real pressure remains unmeasured.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Managed shutdown](../research/reconstrucao/tdd_managed_drain.md).** The server acknowledged a successful drain with closed stderr. The residue test built one file path for 130 entries, retaining the count and later failures.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Owner, grants and trace selection](../research/reconstrucao/tdd_trace_decision.md).** Removed repeated selection from the domain, artd and five service preparations. The worker needs both the session grant and final command flag. Health sampled zero or eight times in the controlled pilot. A separate IOKit process released its own assertions. Remote inspection of that second owner remains open.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · [Method review and focused controls](../research/reconstrucao/indices/revisoes.tsv).** The CLI with keystore, telemetry and rust-window and the library without default features checked offline. Nine exact Rust and three Python controls passed after 18 new probes. The frozen inventory check passed. No legacy tests ran. [Reproduction and limitations](../research/continuidade-pos-m06.md).

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Diagnostic retention](../research/reconstrucao/tdd_retention.md).** Ten isolated scenarios passed across two probes with closed stderr, links, non-regular sources and normal files. Directory replacement during the read remains unproven.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Finite turns for a growing log](../research/reconstrucao/tdd_guest_budget.md).** A continuously appended log returned control after the initial prefix and a finite snapshot. A failure after 64 KiB was retained. Short turns did not query position or metadata.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder call shape](../research/reconstrucao/tdd_binder_domain.md).** Nine isolated call shapes performed two window peer comparisons instead of 18. Region peer checks fell from three to one. All three focused cases passed. Broker integration remains open.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Admission lookups](../research/reconstrucao/tdd_admission_cost.md).** The six-row fixture needed six prefix constructions instead of 36. Each catalogue lookup entered the getter once. Session identity and rejection controls passed.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [One quota decision per attempt](../research/reconstrucao/tdd_stages_limit.md).** The v1 writer checked 4,098 times for 4,098 attempts, down from 8,194 in the instrumented fixture. No formatting after saturation in either probe, including eight threads competing for one slot.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Child coverage index](../research/reconstrucao/tdd_telemetry_aggregate.md).** A 64-deep chain used one fresh index allocation instead of 73. A forest of 512 pairs went from 596 to one. The overlap and loss controls passed. No throughput claim.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [One open per lock](../research/reconstrucao/tdd_profile_lock.md).** Both persistent lock paths used one openat on a warm file instead of two. The six fixed records required no new codec allocations. For 256 permissions, reads dropped from 811 fresh allocations to the 298 needed by the map, writes from 257 to one. Growth and elapsed time excluded.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Collector progress counters](../research/reconstrucao/tdd_capture_cost.md).** The detailed pilot removed 128 production progress stores and the quota pilot removed seven. The test build kept the synchronization and emitted identical JSON.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Inbox lookup and lock lifetime](../research/reconstrucao/tdd_parcel_queue.md).** Three controls failed before the change and all four passed after it. Last-position lookup used 256 predicate calls instead of 512. Marker failures unlocked the queue before releasing references.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Joined supervisor diagnostics](../research/reconstrucao/tdd_supervision_text.md).** All eleven injected cases retained their error policy. A pair of errors was formatted once each, down from four and two calls.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Native child ownership](../research/reconstrucao/tdd_posix_watch.md).** The mock recorded one exit event instead of five periodic probes. Four live macOS child cases covered success, failure, delayed exit and timeout. Two alternative wait owners now share a queue implementation.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Session redaction](../research/reconstrucao/tdd_session_redaction.md).** Five isolated controls checked repeated fields and split headers. Three previous reader tests and the Studio check passed.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Trace loss and callback cleanup](../research/reconstrucao/tdd_health_delivery.md).** The trace detached after one failure even with a broken error stream. Health recovered after a read error and released both consumers. A 32-recipient update encoded HealthInfo once.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Shared access paths](../research/reconstrucao/tdd_shared_access.md).** Two focused pilots retained policy decisions. A canonical path used one allocation instead of seven. Thirteen classifications required no allocations.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Parcel writer ownership](../research/reconstrucao/tdd_parcel_plan.md).** Three focused tests and four previous buffer controls passed. Validation precedes allocation and failed encoding uses the same wipe path.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Shared gate history traversal](../research/reconstrucao/tdd_admin_tree.md).** Two focused pilots measured two journal traversals instead of 52. Five owner controls and a Studio check passed. Rendering and latency remain unmeasured.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Inspector service path](../research/reconstrucao/tdd_inspector_cost.md).** Two service lookups avoided two trees and 8192 event copies. Gate modes retained selection and history. Two focused tests and two previous controls passed.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder request buffers](../research/reconstrucao/tdd_transport_buffer.md).** Four focused tests passed. Thirty submission fixtures eliminated three to nine reallocations each. No real descriptor transfer measured.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [First worker failure](../research/reconstrucao/tdd_diagnostic.md).** All byte splits retained the same first Java exception. Three focused tests passed. CLI, library and test targets checked with warnings. Independent hashes matched. No legacy execution.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Log views by snapshot](../research/reconstrucao/tdd_record_filter.md).** Two focused pilots kept the snapshot alive through paused export. The neutral view used one allocation for 6000 records. The previous collector and key controls passed. Studio checked offline.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Volume roots by ownership](../research/reconstrucao/tdd_volume_scope.md).** Private and shared fixtures retained four descriptors in total instead of seven. Two ownership and two traversal controls passed. WAL locks were simulated.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Battery dictionary reads](../research/reconstrucao/tdd_power_source.md).** Conditional lookups skipped missing inputs. Fifteen cases retained the expected 120-byte parcelable.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Child cancellation](../research/reconstrucao/tdd_cancel.md).** Three injected cases and two finite-child controls passed. Signal refusal now returns before waiting with active pipe readers. A permanent refusal can still delay final collection.

**2026-12-28 · [AET-165](../../tasks/165-contrato-gates.md) · [Owner snapshots for QGK Inspector and Aether Traces](../research/reconstrucao/tdd_gate_trace.md).** The Health callback owner emitted seven records, including a second generation. Admin validated each prefix. Eight focused checks passed with real macOS notifications and test Binder clients. All four descriptor balance controls returned to baseline. CLI and headless checks passed with warnings. Studio checked successfully after the navigation changes. A focused pilot counted one collector start per log request, down from two when entering the page.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Borrowed volume directories](../research/reconstrucao/tdd_volume_roots.md).** Both isolated checks passed. Sixteen simultaneously held parents went from sixteen extra file descriptors to zero. APK directory checks still ran six times.

**2026-12-28 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Window stack switching](../research/reconstrucao/tdd_switch_cost.md).** Three isolated Rust pilots passed. Returning needs no base vector or floating lookup. Dialog checks fell from five to three with the same commit and focus controls.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Method review by crate](../research/reconstrucao/tdd_review_scope.md).** The scope test passed. Separate Admin and Studio manifests prevent a review in one crate from certifying an unrelated method in another.

**2026-12-28 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Permission text](../research/reconstrucao/tdd_permissions_text.md).** Three exact pilots passed. Four and 64 rows now cost one fresh string allocation each. Listing and individual decisions dispatch borrowed arguments.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Manifest serialization](../research/reconstrucao/tdd_manifest_cost.md).** Two exact pilots passed. A 64-split receipt went from 225 to 139 fresh writer allocations with identical bytes and unchanged parser checks.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Filtered permission inspection](../research/reconstrucao/tdd_permission_query.md).** Four focused checks passed, including the pinned Activity Probe and a rejected invalid DEX. Five simulated queries went from four descriptions each to 1, 2, 1, 1 and 0. Both feature checks passed with warnings.

**2026-12-28 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Permission JSON and CLI dispatch](../research/reconstrucao/tdd_permissions_json.md).** A 64 KiB icon took 5 fresh allocations instead of 65,544 for the complete JSON line. With 64 permissions the new reservation avoided a large buffer growth. Five focused pilots, two binary checks and frozen inventory passed.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Calls inside macro arguments](../research/reconstrucao/tdd_macro_arguments.md).** Two new focused cases passed. The supplemental scan flagged 1,577 possible sites in 507 bodies. The plain report remained byte-identical and the queue rejected the supplemental format as expected.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Child transition sampling](../research/reconstrucao/tdd_child_sample.md).** Two live probes instead of three. Four fresh allocations became one for a full sample after separating the test sink. Six controlled records were byte-identical. Two focused pilots and two cargo checks passed.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Stop request and exit status](../research/reconstrucao/tdd_stop.md).** One live-child probe instead of two before registration. The post-registration check remains. Both real channels delivered -15 exactly once and rejected a previously collected SIGTERM as acknowledgment. Four isolated pilots, two product cases and two cargo checks passed.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Darwin descriptor transport](../research/reconstrucao/tdd_rights_cost.md).** Under descriptor pressure both inspection paths recovered from EMFILE. Fresh send and receive allocations went from 2 and 2 to 0 and 1 for a single FD. A 64-FD header no longer grows the result four times. Six new isolated cases passed. GUI-enabled and headless cargo checks passed after restoring an accidentally removed section. Historical test inventory intact.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Adaptive icons and vector paths](../research/reconstrucao/tdd_icon_cost.md).** The five-reference probe needed 5 resolutions instead of 9. A vector path needed 2 color lookups instead of 4. Both isolated tests passed. No APK launch.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [APEX records and inventory](../research/reconstrucao/tdd_apex_cost.md).** Five fields shared after validating module identity. Fresh allocations dropped from 197 to 3 for 64 simulated files, excluding growth. The two-directory probe no longer duplicates the tree descriptor. AP4 through AP6 passed individually.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Named volumes and private objects](../research/reconstrucao/tdd_volumes.md).** The adjacent volume now opens once instead of twice with no parent duplication. Both layouts still reject contention and data replacement. Private preflight streamed a 128 KiB fixture. Six focused cases and three cargo checks passed after corrections. No launch or timing result.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Platform permissions and package checks](../research/reconstrucao/tdd_custo_imagem.md).** Four targeted checks passed for direct key lookup, sharing split rules, manifest invalidation and independent permission registries. CLI and library checks passed. Legacy inventory verified without test execution.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Image traversal and volume ownership](../research/reconstrucao/tdd_custo_imagem.md).** Four targeted probes passed. Full volume traversal eliminated eight descriptor duplicates. Concurrent library discovery completed one successful image scan after one failed attempt. Both APK readers use the same ordered traversal.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Method review queue](../research/reconstrucao/tdd_chamadas.md).** 78 explicit decisions across 6,567 bodies in the first queue. Root resolution is shared per scan. Cargo checks passed for CLI with telemetry, library without defaults and Rust window with telemetry. Warnings remain.

**2026-12-28 · [AET-252](../../tasks/252-adaptadores-comuns.md) · [Shared JSON escaping](../research/reconstrucao/tdd_quoted.md).** Three focused controls passed. Encoding 32 control characters required one fresh allocation instead of 33. CLI package fields reuse the same escaped name.

**2026-12-28 · [AET-251](../../tasks/251-recursos-host.md) · [Darwin file lock acquisition](../research/reconstrucao/tdd_locks.md).** One acquisition site serves both lock modes. Two readers excluded the writer until the last guard released. Independent descriptors in a single process.

**2026-12-28 · [AET-250](../../tasks/250-apresentacao-controle.md) · [Window event lookup](../research/reconstrucao/tdd_eventos_janela.md).** Second-position GPU and display events took two comparisons each, down from four. Receipt ordering and single close passed in the isolated state machine.

**2026-12-28 · [AET-249](../../tasks/249-autoridades-android.md) · [Binder admission and preview](../research/reconstrucao/tdd_papeis_binder.md).** Two focused product controls passed. Four participants required four visits instead of fifteen, including with a revoked grant. Reference preview selection required 12 visits instead of 24 across three lists.

**2026-12-28 · [AET-248](../../tasks/248-ciclo-sessao.md) · [Process supervision](../research/reconstrucao/tdd_supervisao.md).** Three focused checks passed including child cleanup on unwind. The observer was substituted. Live Binder and cancellation deadlines remain open.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Receipt integrity and repeated calls](../research/reconstrucao/tdd_metadados.md).** Focused probes covered file guards, staging, receipt replacement, channel revocation, shared temporary paths and bounded digest readers. A 32-byte hex conversion fell from 35 allocations to one in isolation.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [CLI opening capture](../research/reconstrucao/tdd_cli_perfil.md).** Eight focused product cases passed. Checked without default features and with keystore alone. Core capture observes the admitted launch thread only.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Detailed JSON allocation count](../research/reconstrucao/tdd_custo_perfil.md).** P244-JSON observed 385 then one fresh allocation for the same 64-event JSON fixture. Buffer reallocations excluded.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Rust call inventory](../research/reconstrucao/tdd_chamadas.md).** Five focused controls passed. Initial physical scan found 75,338 sites across 6,559 bodies. Execution counts still require path-specific evidence.

**2026-12-28 · [AET-247](../../tasks/247-admissao-identidade.md) · [Catalog and staging](../research/reconstrucao/tdd_selecao.md).** Four isolated selection controls and four [transaction cases](../research/reconstrucao/tdd_staging.md) passed. Missing launcher records now require one resolver call in the counting fixture. The library build caught and then cleared a malformed APK inventory initializer.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · [Expiry and admission](../research/reconstrucao/tdd_boot.md).** Three new cases checked a simulated boot change, live Darwin reads and reuse of stable results. The [opening control](../research/reconstrucao/tdd_ponte.md) then consumed a single reservation using host clocks and synthetic authorization.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · [Clock and stage routing](../research/reconstrucao/tdd_ponte.md).** Five exact controls verified clock conversion, producer lifetime, revocation, nested dispatch and the timed adapter. The library kept 11 warnings. No production capture enabled.

**2026-12-28 · [AET-246](../../tasks/246-bases-core.md) · [Configuration and admission](../research/reconstrucao/tdd_configuracao.md).** Four new checks and a characterization ran individually. Shape, engine and zoom share a decoder. Admission uses explicit facts and retains the original reader error. The library test build succeeded in 165600.idzepE2N.

**2026-12-28 · [AET-246](../../tasks/246-bases-core.md) · [Runtime assets](../research/reconstrucao/tdd_recursos.md).** Three focused controls covered shared selection, lazy window resolution and repeated validation. The library built in 164900.w0aNrKJG. No launcher or guest was started.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · [Rust paths](../research/reconstrucao/tdd_resolucao.md).** Four resolver cases and one allowlist check passed independently. External globs and uncertain configurations still require review.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · Capture lifetime.** Five exact [session controls](../research/reconstrucao/tdd_sessao_perfil.md) passed in the library. They covered queue drainage, expiry during production and consumption, bounded output and privacy of aggregate results. No launch benchmark.

**2026-12-28 · [AET-245](../../tasks/245-perfil-controles.md) · Single-use activation.** Four isolated [activation controls](../research/reconstrucao/tdd_ativacao_perfil.md) passed in the library with keystore and telemetry, including two competing processes. No interface has been enabled. Boot identity and authenticated launch integration remain open.

**2026-12-28 · [AET-243](../../tasks/243-abi-convidada.md) · Memory, ELF and sockets.** Two [memory controls](../research/reconstrucao/tdd_protecao.md), two [ELF controls](../research/reconstrucao/tdd_elf.md) and one [socket control](../research/reconstrucao/tdd_sockets.md) passed individually. A stale ELF include blocked one product build. After fixing the cache inputs, the library test preserved the first guest errno and completed with 11 compiler warnings. No guest code ran.

**2026-12-28 · [AET-244](../../tasks/244-perfil-hierarquico.md) · Bounded telemetry.** Six isolated cases covered disabled collection, nested returns, overlapping child spans, queue loss, export limits and prior drains. P244-05 passed in the product after refactoring, run-20261228-163050.YXVALneh. [Measurement limits](../research/reconstrucao/tdd_perfil.md). No runtime overhead measured.

**2026-12-28 · [AET-243](../../tasks/243-abi-convidada.md) · Guest ABI.** Nine new cases ran individually across network, memory, five Android consumers and two work-count controls. [Binder and LMKD](../research/reconstrucao/tdd_paginas.md) retained the post-wait mapping check and the original wakeup deadline. The one-page fixture performed two lookups instead of three. An already decisive deadline needed no pressure sample. No latency benchmark or legacy battery.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · Headless feature availability.** R242-HEADLESS reproduced seven hidden declarations in 162438.EoREhTDd. The focused check passed after correction and refactoring. The library compiled without default features in 162458.MErheed7 with 112 warnings during migration. No legacy run.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · Isolated checks.** Fifteen new cases exercised individually across dependency resolution, syntax metrics, the test inventory and the focused runner. [Freeze](../research/reconstrucao/tdd_fronteiras.md) recorded 2,856 files and 300 inline origins. Whole-product checks and CI remain pending.

**2026-12-28 · [AET-242](../../tasks/242-governanca-arquitetural.md) · Phase 3 authorized.** Two isolated architecture fixtures changed from the expected failures to one pass each. Alias and cycle runs 161715.AclSoOop and 161842.5guXYKLS. Feature and unresolved import runs 161725.miRJSZgv and 161845.kxH7nCw6. No legacy cases or full suites run.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · Plan submitted for approval.** The [migration map](../research/reconstrucao/plano.md) reconciles 3,642 sources with 4,007 projected paths. Local documentation checks in run-20261228-160121.bCkWwy7I covered 254 catalogue entries, 26 campaign dependency edges and [22 operations](../research/reconstrucao/matriz.md). No product build, test run, compatibility claim or performance result. After requested cache cleanup, run-20261228-160220.WduF6M8l verified signed copies of the two required GUI assets embedded in the existing local executable. The unbundled presenter also needs them on disk.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · Investigation recorded.** [Dependency review](../research/reconstrucao/dependencias.md) identified 12 Android to Linux references and 66 in reverse under a qualified source filter. All eleven subsystem calls to private_display in this index are test references. [Historical cost review](../research/reconstrucao/custos.md) distinguishes the 14 proposed budgets from measured results. No new builds, tests or performance claims.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 3,642 distinct baseline paths reviewed.** The [cross-language inventory](../research/reconstrucao/duplicacoes.md) matched all 10,015 Rust definitions by path, name and end line. It flagged 62 clone groups across ten grammars. Seventeen have a shared mechanism worth extracting. Parser recovery affected 50 files. No new test, performance or runtime verdict.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 3,556 files assessed.** [Artifact review](../research/reconstrucao/artefatos.md) matched 50 distinct framework sources against Android 15 r1 and 26 JARs against laboratory copies. One historical thread shows 24,322 ms of exclusive time in 20,537 ms of coverage. A 1 ms offset between parent and child accounts for 3,741 ms of overlap. [Legacy integration tests](../research/reconstrucao/integracao.md) were inspected without execution.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 3,280 files assessed.** Recomputing a [historical profile](../research/reconstrucao/perfis.md) accounted for 29,387 observations omitted at thread boundaries. Both [display series](../research/reconstrucao/apresentacoes.md) showed 33.334 ms median spacing. No new runtime measurements. Authorized cache removal reduced target disk usage by 9,430,672 KiB. Named binaries and experiment data were retained.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 2,971 files assessed.** [Log review](../research/reconstrucao/registro.md) connected 12 process starts to seven callbacks by PID despite incompatible civil timestamps. [Image review](../research/reconstrucao/capturas.md) decoded 66 files with 65 distinct pixel sequences. Differential harness inspection found conflicting ES1 expectations and JNI build paths. No runtime changes or test runs.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 2,575 files assessed.** [Service reachability](../research/reconstrucao/ativacao_servicos.md) matched all 730 historical cells. Thirteen sessions recorded six initialization tasks each. [Series review](../research/reconstrucao/historico.md) reconciled 49 session IDs and 1,345 descriptive values within published precision. AET-197 has six exclusions while the narrative says seven. No benchmarks, release runs or product changes.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 2,253 files assessed.** [Gesture review](../research/reconstrucao/roteiros.md) covered 68 scripts and 1,184 commands. The G10 collector and its synthetic log expect an older step 8 digest. The AET-070 runner clears shared device folders and excludes image differences from its pass condition. Five fixture groups added. Static analysis only.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 1,841 files assessed.** Individual assessments now cover all 588 opening files under src. [AET-130 reconciliation](../research/reconstrucao/laboratorio.md) found 65 distinct runs in 69 session records. A failed run supplied all 16 window summary metrics in reader-controls. Six earlier positive session records overlap the WindowAnimator failure replay. No new tests or product changes.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 1,451 files assessed.** [Independent reconciliation](../research/reconstrucao/medicoes.md) reproduced all 1,376 summary fields across 670 stored clicks. Of 32 negative intervals, 31 exceeded the 2 µs tolerance. [Differential history](../research/reconstrucao/diferenciais.md) contains 623 observations across 72 IDs. Twelve IDs have multiple known artifact digests. No new runtime measurements or changes.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 1,290 files assessed.** [Independent analysis of 106 stored CPU profiles](../research/reconstrucao/coleta.md) reproduced excess folded weights in all 106. Parsing the entire indentation restored root totals. Checking totals alone missed incorrect leaf attribution in 65 profiles under a partial correction. [Core and shared](../research/reconstrucao/restantes_core.md) now have full file coverage. No runtime execution or product change.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 1,244 files assessed.** The [QuickCore cross-check](../research/reconstrucao/cruzamento.md) verified all 7,362 archived b55 inputs and the audit binary. Of 33 pinned Java sources, an independent syntax pass confirmed 59 recorded lookups and identified an unlisted local URI grant dependency. [Host review](../research/reconstrucao/hospedeiro.md) flagged recursive cleanup without proof of session ownership. No product changes or new runtime tests.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 1,094 files assessed.** The [timing audit](../research/reconstrucao/tempos.md) mapped 49 instrumentation sites to 47 labels. Two retained sessions showed a 1 µs grid for wall times. Verified input sizes explain the additional 11,819 bytes in APEX processing. The [window review](../research/reconstrucao/janela.md) distinguishes acknowledgements from frames actually displayed. Static and historical evidence only.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 984 files assessed.** [Historical data review](../research/reconstrucao/series.md) covered all 23,362 records in 647 JSONL files. Another 60 source files cover QGK, service consumers, authority and native execution. [Thirteen archived inventories](../research/reconstrucao/consumidores.md) contain 2,351 offers and 299 with an operational first dispatch. These are historical observations. No new measurements or tests.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 277 files reviewed.** [Independent inspection](../research/reconstrucao/imagens.md) matched hashes and layout for 29 local ELF objects, size and hash for 216 assets and checksums for 23 Cargo archives. Default metadata omitted 11 locked packages. [Static review](../research/reconstrucao/concorrencia.md) identified a lock order cycle between the first read of thread stat and worker thread teardown. No reconstruction, guest execution or benchmark.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 179 files reviewed.** The survey added 75 files across worker lifecycle, Binder, sockets and build inputs. An independent [JDK 25 syntax tree comparison](../research/reconstrucao/insumos.md) found zero differences across 1,262 Settings rows from Android 15 r1. Earlier Cargo dependency lists include 48 paths under tests in the executable and 18 in the library. No new build or runtime validation.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · 104 files reviewed.** The second survey covered 62 more files including the eight initial priorities. [Static inspection](../research/reconstrucao/elf.md) with NDK r28c llvm-readelf on macOS 27.0 arm64 confirmed four relative relocations in each existing 4 KiB fixture. Only the RELRO fixture separates mutable data from code on the original 16 KiB page grid. No application, regression test or benchmark ran.

**2026-12-28 · [AET-241](../../tasks/241-reconstrucao-core.md) · Architecture survey in progress.** The initial snapshot covers 3,642 tracked files at 977a6640 including 18 local edits. [Static inventory](../research/reconstrucao/README.md) checked 10,015 Rust definitions and 9,961 references. Reviewers read and assessed 42 distinct files in full. No runtime changes, test runs or performance measurements.

**2026-12-28 · [AET-238](../../tasks/238-papel-de-loja.md#build-pública--28122026-0237129) · The public build admits a Play Store that the user brings · 0.23.71+229.** Only by the certificate that really signed it: a copy with one byte changed is refused. The store role of ADR 117 is there too, off until the user gives it, in its own place of Aether Settings. Installed, given the role and removed with the ordinary build in a throwaway home; not opened there yet. Aether ships nothing from Google. Memory of Wikipedia measured per process: the two engines are level (medians within a few MB), and the short peaks come from graphics memory in both. 1573 tests passed, 18 of Settings.

**2026-12-28 · [AET-199](../../tasks/199-menu-em-tela-cheia.md#menu-ancorado-além-da-borda-02370228) · The tab menu of Wikipedia opens, and saved articles read without a network · 0.23.70+228.** A menu anchored a couple of pixels past the edge of the window ended the app. Android moves such a menu inside, and Aether did that only after the first measure. Now it does it from the start. The laboratory can also run an app as if the Mac had no network. That way Wikipedia opened its saved article with pictures, while search said that it could not connect. Settings, languages, tabs and resizing work too. Sharing needs a window in front and was not tried. Fifteen laboratory apps opened in the wide layout with a zoom of 150% and Zephyr, and none crashed. While a dialog is open the app keeps its old size and takes the new one when the dialog closes, unlike Android. 1,573 tests pass.

**2026-12-28 · [AET-190](../../tasks/190-servicos-pedidos-por-apps.md#pedidos-do-saber-02369227) · Saber writes notes, and two crashes seen by the maintainer are gone · 0.23.69+227.** Every app saw a single processor, because the files that Android counts them from were missing. Saber, a Flutter app, then waited forever for workers that it never had. Apps now see all the processors of the Mac. The same app needs a page of code copied at run time. Aether still refuses new code in memory, and now accepts an exact copy of code that already runs in the process ([ADR 121](../decisions/decisoes.md#adr-121--cópia-fiel-de-código-já-admitido-pode-executar)). In the laboratory Saber draws, saves and reopens a note. Markor, already rated Perfect, crashed after its introduction with a zoom of 150% in a large window: its dialog passed a limit of 16 MB that was ours. The Play Store crashed when its window was resized, because a popup came before the new screen had drawn ([AET-199](../../tasks/199-menu-em-tela-cheia.md#diálogo-grande-e-balão-antes-do-primeiro-quadro-02369227)). Both were reproduced, fixed and repeated. 1,572 tests pass and nine laboratory apps reopen without a fatal failure. The effect of the processor count on memory and opening time is not measured yet, and nothing here was compared with the reference Android.

**2026-12-28 · [AET-226](../../tasks/226-webview-nativa.md#o-app-responde-aos-pedidos-da-página-02368226) · AnkiDroid creates, shows and reviews cards · 0.23.68+226.** Its cards are web pages made of files inside the app, served by the app itself, and they came out blank. A page can now ask the app for its files and for any address that the app wants to answer, as `shouldInterceptRequest` does on Android, and it still reaches nothing of the Mac. General faults fixed on the way ([AET-190](../../tasks/190-servicos-pedidos-por-apps.md#pedidos-do-ankidroid-02368226)): no app knew common file types such as `.css`, asking which keys the device has ended the app, and a screen declared with an empty filter would not open. In the laboratory the card preview, the review, the browser, the statistics and the settings work, and the data is there when the app opens again. Import, export and backup were not tried. The interception relies on private parts of WebKit. 1,569 tests pass and nine laboratory apps reopen without a fatal failure.

**2026-12-28 · [AET-199](../../tasks/199-menu-em-tela-cheia.md#tela-translúcida-mostra-a-de-baixo-02367225) · A see-through screen shows the one below · 0.23.67+225.** An Activity with a translucent or floating theme used to open over black. Now the one below stays on screen and is only paused, as on Android, and in AntennaPod a podcast card opens over the search results. Fixed on the way: a dialog-shaped screen that opened another one waited forever, and an app hung for 16 seconds because the last frame of a hidden window was refused and its buffer never went back. A second see-through screen over the first still has black behind it, and so does the return from a third screen, both left to the new compositor. 1,568 tests pass and nine laboratory apps reopen without a fatal failure. Not compared with the reference Android yet.

**2026-12-28 · [AET-205](../../tasks/evidencias/205/README.md#f-droid-de-ponta-a-ponta-28122026) · F-Droid installs an app from start to end, and NewPipe and AntennaPod run · 0.23.66+224.** In the laboratory F-Droid indexed 5,184 apps, searched, downloaded one and got it installed, and then offered to open it. For that, a store now gets the intent that opens the question of the installation, as on Android, instead of a status that it could not use. AntennaPod subscribes, downloads and plays, still without sound, which belongs to M08. NewPipe searches and opens a video page with its comments, and the video itself waits for the decoders of M08. General faults fixed on the way: an app could not write again a file it already had in the shared storage, a connection cancelled at the wrong moment ended the app, and the package of the system was not described to apps that ask for its permissions. 1,565 tests pass. The question was answered by a script and the command line, not yet by a click in the Aether Installer.

**2026-12-28 · [AET-226](../../tasks/226-webview-nativa.md#página-atrás-da-imagem-do-app-28122026) · Apps draw over their web pages, and an article of Wikipedia reads like on a phone · 0.23.65+223.** The page used to sit in front of the app and hid whatever the app drew there. It is now behind the picture of the app, which is clear only where the page is, and the app decides about clicks and scrolling first, as on Android. Search in the page works too. In the laboratory the Wikipedia from the Play Store scrolled, searched, saved, changed theme and opened links and pictures. Its header was far too tall at first: the `Application` measured a 4096 pixel reserve instead of the window, which affected every app that asks that way ([AET-197](../../tasks/197-janela-que-cresce.md)). A saved article does not open without a network yet, and the new page was not tried with a real keyboard and trackpad. A test that hung also showed that macOS 27 sometimes leaves a reader asleep after `shutdown`. One channel is fixed, others are listed in [AET-240](../../tasks/240-leitor-que-nao-acorda.md). 1,560 tests pass.

**2026-12-28 · [AET-205](../../tasks/evidencias/205/README.md) · Apps that come in several APKs install and open, and an updated app keeps its data · 0.23.64+222.** Stores deliver most apps as a base APK plus others with native code, screen density and languages. Aether now checks that they belong together, keeps each one intact and signed, and gives the app the same view of them that Android gives ([ADR 119](../decisions/decisoes.md#adr-119--app-entregue-em-vários-apks)). The original Play Store delivered Wikipedia this way, in three APKs, and it opened to its welcome screen, in the laboratory. The work also found that an app updated in place never opened again, because its data still pointed to the old code. Updates now follow the order of Android and survive a stop in the middle ([ADR 120](../decisions/decisoes.md#adr-120--atualização-troca-o-código-e-mantém-os-dados)). Opening times of five apps did not change with the scheduled jobs of build 221. A real click in the Aether Installer and a comparison with a reference Android are still missing. 1,558 tests pass.

**2026-12-28 · [AET-238](../../tasks/evidencias/238/README.md) · The original Play Store downloads an app and Aether installs it, laboratory only · 0.23.63+221.** With the approval of the maintainer, a user can give a store the right to ask for installations ([ADR 117](../decisions/decisoes.md#adr-117--papel-de-loja-dado-pelo-usuário)). It never installs on its own, and the build for users does not have it. Getting there took general contracts that any app may use: scheduled jobs that run while the app is open ([ADR 118](../decisions/decisoes.md#adr-118--trabalhos-agendados-rodam-com-o-app-aberto)), storage sizes, the rollback service, `FileBridge`, and `PACKAGE_ADDED` with its siblings. In one complete run the free Calculator ++ was downloaded, confirmed from the command line, shown by the store as installed, and opened. Apps with split APKs are still refused. Updates, removal and a real click in the Aether Installer were not tried. The cost of jobs on the apps already rated Perfect is not measured yet. 1,554 tests pass.

**2026-12-28 · [AET-234](../../tasks/evidencias/234/README.md#registro-do-aparelho-28122026) · The Play Store searches and shows an app, but does not install it · 0.23.62+220.** Pressing "Install" crashed the store, because a write to the global settings was answered as not implemented. It now gets the refusal that Android gives an ordinary app, and goes on. Nothing is downloaded or installed yet. The store expects to be a system app, and the powers it lacks here are listed in the evidence. 1,546 tests pass.

**2026-12-28 · [AET-234](../../tasks/evidencias/234/README.md#registro-do-aparelho-28122026) · The original Play Store opens signed in, laboratory only · 0.23.61+219.** Once the test account was made visible to it, the store went past "Sign in" and got its token through microG. It then crashed on an empty popup, which Android accepts with a 1x1 surface and Aether refused. With that fixed, its home page showed search, tabs and featured apps, in one run. Searching, app pages, installing and updating were not tried. 1,546 tests pass.

**2026-12-28 · [AET-201](../../tasks/201-contas-locais.md) · The user lets an app see an account · 0.23.60+218.** The maintainer signed in from the Play Store. The account was stored, but the store reported a cancelled login. On a phone it is a system app and sees every account. Here it is an ordinary one, and neither account is visible to it. `aether accounts show` and `hide` now decide that for one account and one app, and cannot override the authenticator. The store was not tried again yet. 1,545 tests pass.

**2026-12-28 · [AET-234](../../tasks/evidencias/234/README.md#registro-do-aparelho-28122026) · "Sign in" of the Play Store opens the login screen · 0.23.59+217.** An app that gives no Activity to `addAccount` opens the screen of the authenticator itself, and by then Android has closed the session whose object the Intent carries. Aether refused that object and cancelled the screen without a word. It now passes, and does nothing. In the laboratory the login window of microG opened in both tries. The login itself is left to the maintainer. 1,544 tests pass.

**2026-12-28 · [AET-234](../../tasks/evidencias/234/README.md#registro-do-aparelho-28122026) · Ordered broadcasts, and the laboratory device is registered · 0.23.58+216.** Turning on device registration in microG crashed it, because ordered broadcasts were refused. They now go to one receiver at a time, by priority, carry the result along, can be aborted, and time out. `getDeviceConfigurationInfo` is answered too. With both, Google answered the check-in of the laboratory profile, with the maintainer's approval. The original Play Store still stops at "Sign in", which was not tried. No comparison with a reference Android was made. 1,543 tests pass.

**2026-12-27 · [AET-199](../../tasks/199-menu-em-tela-cheia.md#tela-sem-desenho-e-fechamento-com-pergunta-aberta-02355213) · AntennaPod opens, and the fix of 0.23.55 is now complete · 0.23.57+215.** The window manager already let the next Activity cover one that drew nothing, but the Activity authority still waited for a frame before asking. The two Play Store runs that passed on 0.23.55 had drawn in time. AntennaPod, whose splash screen never draws, exposed it. The change is now requested at the pause, and a window with a frame on its way still answers busy and is asked again. AntennaPod and the original Play Store opened three times in three, in the laboratory. Only the first screen of AntennaPod was seen. 1,541 tests pass.

**2026-12-27 · [AET-187](../../tasks/187-ecossistema-google.md#material-files--24122026) · Popups that take the focus open, and an app may add its own choices when sharing · 0.23.56+214.** A `PopupWindow` with focus is a type 1000 panel, and only the menu type was accepted, so "Night mode" ended Material Files. Any app that shows such a list was exposed. The three panel types now share one placement rule, with centered gravity. A share request that carries the app's own screens is read instead of dropped. The Mac share sheet does not show them. In Material Files, moving a file, sorting and dark mode work and the last two survive a restart. Sharing and language still have to be seen with the window in front. It is not Perfect yet. 1,541 tests pass. Not compared with the reference Android.

**2026-12-27 · [AET-199](../../tasks/199-menu-em-tela-cheia.md#tela-sem-desenho-e-fechamento-com-pergunta-aberta-02355213) · The next screen no longer waits for one that drew nothing · 0.23.55+213.** An Activity paused before its first frame can now be covered, as in Android 15, and a late frame of it stays hidden. The original Play Store, in the laboratory only, reached its sign-in screen in two of two runs after failing once before. Signing in was not tried. `--hold` now closes a window that shows a permission question: 11 s, where build 211 failed after 77 s, one run each. The 15 apps rated Perfect opened once in 16:9 on the maintainer's Mac. That is an opening check, not a new Perfect rating, and Gallery failed to close there before this fix. 1,539 tests pass.

**2026-12-27 · [AET-197](../../tasks/197-janela-que-cresce.md) · Apps open in 16:9 and keep the size of their window · 0.23.54+212.** The Core computes the first size from the main screen, 16:9 by default or 9:16 by choice in Settings and in `aether display window`. An app that only takes one orientation opens in it. The size the user leaves is kept per app, wins over the preference, and can be reset. Medians in ABBA against the phone window, four or five samples each: Calculator 2770 to 2644 ms and 388 to 390 MB, Notes 2527 to 2452 ms and 396 to 395 MB, with overlapping ranges, so no difference is shown. 1,538 tests pass. Full screen, two monitors and a real app with a fixed orientation remain. [Evidence](../../tasks/evidencias/197/README.md).

**2026-12-27 · A Google apps ZIP can be inspected, and apps may hide their own windows · no build for users.** `aether gapps inspect` reads Open GApps without extracting it, with lzip and tar readers in Rust and no `unsafe`. Tested with synthetic packages only: the real ZIP has not been read yet. A window that its app hides now loses its surface and focus, as on Android, instead of crashing the app, and an Activity that never shows itself can be covered. `aether probe` again reports each step before a refusal. Full suite: 1535 passed, 0 failed, 22 ignored (`run-20261227-214851.l4sVRbEt`). [GApps](../../tasks/227-gapps-leitura.md) · [Windows](../../tasks/199-menu-em-tela-cheia.md#janela-escondida-pelo-app-27122026).

**2026-12-27 · The original Gmail opens the inbox of an account · laboratory only, no build for users.** Opening only: nothing in the account was changed. Rotated signatures now follow Android 15: every old certificate is trusted only for what the lineage grants. This closes a security gap, where an update signed by an old certificate was accepted without checking that right. An app that changes its own component without `DONT_KILL_APP` is ended, as on Android, and a document launch goes back to its existing task. Suite: 1397 passed, 0 failed, 22 ignored. First use ran in one session from the welcome screen to the inbox. Not compared with the reference Android. Shared user IDs have not started. [Evidence](../../tasks/evidencias/235/README.md).

**2026-12-27 · The original Google Drive signs in and lists the files of an account · laboratory only, no build for users.** Two runs, opening only: nothing in the account was changed. Libraries built for 4 KiB pages now load in the guest linker without a page that is both writable and executable, including those of another visible app, such as Cronet from microG. Two smaller gaps also stopped Drive: the time zone argument of `gettimeofday`, and token types over 512 bytes. Library tests: 1393 passed, 22 ignored. Not yet compared with the reference Android. [Evidence](../../tasks/evidencias/236/README.md).

**2026-12-27 · A Google token with microG closed takes 3.5 s instead of 10.8 s, and apps open no slower · laboratory only, no build for users.** Median of 5 ABBA pairs, 3.44 to 3.63 s against 10.55 to 11.53 s. Session CPU fell 72% and peak resident memory 20% (N=3). A session without a window now leaves the launcher process stopped until something needs it, at 5 MB. Five M07 apps, six openings per cell: VLC 4910 to 3395 ms, Gallery 3413 to 2788, Notes 2424 to 2190, Clock and Calculator about the same. The disk cache was not cleared. The authentic Google Drive now installs, asks for an account, opens the microG sign-in screen and, with the test account, receives a token and reaches its main Activity. **It still crashes there**: the Cronet library inside microG is a 4 KiB ELF of another app, which nothing loads yet. 1,387 unit tests pass. [Evidence](../../tasks/evidencias/234/README.md), [task](../../tasks/234-provedor-sob-demanda.md).

**2026-12-27 · The original Play Store opens to its sign-in screen, and an APK is inspected once · laboratory only, no build for users.** The authentic Play Store 29.2.15 shows its logo and the Sign in button, gets HTTP 200 from Google and stays up until it is closed. One confirmed run, without an account: no login, catalogue or download was tried. It needed providers in any process of an app, the natural display size, two package query flags, an Activity that finishes with a window, more live Binder objects and fonts of the system passed between apps. A refused reply now fails alone; before, it aborted microG. The full inspection of an APK took 5.4 s of an 11.4 s token request, four times over; now its verdict is kept per file and per rule set. First pair: 10.71 s before, 6.03 s after, still to be confirmed with five pairs. Library tests: 1383 passed with `keystore`, 1385 with `counter-audit`. [Task](../../tasks/234-provedor-sob-demanda.md) · [Evidence](../../tasks/evidencias/234/README.md).

**2026-12-27 · The wait for a Google token explained, and the original Play Store starts · laboratory only, no code changed.** With microG closed, a token request takes 10.91 s (median of 3, 10.72 to 11.91): 77% creates the session and prepares two processes, 18% is ART and app start, 4% network and 2% microG. One of the two processes belongs to a launcher screen nobody asked for, and three processes inspect the same 108 MB APK again. The authentic Play Store, Drive and Gmail match their published SHA-256 and verify. Play Store installs and starts, then stops with no screen: a content provider in a secondary process of another app is not found. Drive is refused for 4 KiB libraries that it does not let the installer extract. Gmail was not installed. ADR 115 revised, not yet approved. [Evidence](../../tasks/evidencias/231/README.md) · [AET-234](../../tasks/234-provedor-sob-demanda.md)

**2026-12-27 · GApps import surveyed · nothing implemented.** Open GApps rewrites the APKs that carry compressed libraries, which drops their v2/v3 signature. In the local package 38 of 106 APKs still verify with v3, Google Play Services among them; 62 can only be identified and 5 carry no signature. The originals of Play Store, Drive and Gmail exist upstream with a published SHA-256, not downloaded yet. The original Play Services is refused here for its `sharedUserId`. ADR 115 and AET-227 to AET-233 await approval. [Survey](../research/distribuicoes-gapps.md).

**2026-12-27 · Google Drive opens · laboratory only, without an account.** The Drive of the local SDK image starts on QuickCore. It exposed three gaps: an empty `android:process` was refused, `<property>` of an application was unknown, and microG was hidden from apps that do not name it, though Android shows a system provider to all. That last rule needs the microG option switched on and the official signature. No token was proved: the image signs Drive and Gmail with a test key, and microG rightly refuses the account to it. The laboratory build also admits the original Play Store by Google's own certificate, not tried yet for lack of the APK. [Task](../../tasks/187-ecossistema-google.md).

**2026-12-27 · Another app gets the Google account that the user chose · laboratory only.** The account survives reopening microG. A test app saw no account, received the one chosen and then saw only that one, and a feature query to Google answered. Its token request was refused by Google with `UNREGISTERED_ON_API_CONSOLE`, as the app is not registered there. No token has reached an app yet. One run. The first answer took 13 s with microG closed, and why was not measured. [Task](../../tasks/201-contas-locais.md).

**2026-12-27 · A Google account signed in through microG · laboratory only.** The maintainer completed the sign-in once, by hand, and Aether stored one Google account. Nothing about the account was read or recorded. Whether it survives reopening the app, renews its token or serves another app is not checked yet. Five earlier attempts closed the window. The three with logs failed first on graphics: the command changed `HOME` without `ANDROID_HOME`, and development builds look for ANGLE in the Android SDK under the home folder. A dialog of the app now also shows over its page. [Task](../../tasks/226-webview-nativa.md).

**2026-12-27 · Google's sign-in page opens inside microG · laboratory only.** The native WebView runs in real apps. Our probe passes 25 of 25 checks with network permission and 26 of 26 without it, plus a click and typing in the page. microG used to close at this point and now shows the Google page. Nobody signed in, so whether Google accepts the sign-in is not known. Running it exposed that a Binder service with a name of our own is refused by the Android policy, which kept every app from opening; the channel now lives in `webviewupdate`. An app without pages opens as fast with the provider as without it (2245 and 2233 ms, 6 runs each) and starts no WebKit process. 1,374 unit tests pass. [Task](../../tasks/226-webview-nativa.md).

**2026-12-27 · The native WebView is written, and not yet run in an app · laboratory only.** A provider package of our own answers the `WebView` contracts, and the page runs in WebKit inside the app window. WebKit is a separate library that the window opens on first use. Driven through its channel without a window, the library passes 71 of 71 checks. They exposed that WebKit connects to a local server of the Mac before its own block rules refuse the navigation, so addresses are now checked first. 117 unit tests of the affected modules pass. Not run yet: the provider inside an app process, input, placement and microG. [Task](../../tasks/226-webview-nativa.md).

**2026-12-27 · A native WebView looks possible.** Signing in to Google through microG stops because the session has no WebView. WebKit on macOS was served the full Google sign-in page, answered the page's JavaScript in the same statement (0.036 ms per call, one run) and let the host read its cookies. No account was used and no sign-in was completed. [Task](../../tasks/226-webview-nativa.md).

**2026-12-27 · 0.23.53+211 goes to the installed apps.** Accounts 105 of 105 and account choice 91 of 91. The screens battery passed whole in 11 of 13 runs. In one of the other two, the test window took the focus, was resized many times and lost it, which probably ran out the waits of the probe; this was read in the session, not reproduced. The other came right after an unlock, and its session was already gone, so its cause is not proved. [Evidence](../../tasks/evidencias/200/README.md).

**2026-12-27 · The Rust window draws, and answers with a real receipt · laboratory only.** The graphics core reads the image of another process on its own mapping, without a copy, and draws it on the screen with Metal 4. 60 images had 60 receipts in order, each after both the GPU and the display confirmed it, in a median of 33.1 ms. Repeated numbers, numbers that go back and an image before the last receipt end the session. Images in GPU memory, dialogs and input are not there yet. [Task](../../tasks/211-zephyr-apresentador-rust.md).

**2026-12-27 · The Rust window is a process, and draws nothing yet · laboratory only.** The feature `rust-window` adds a mode of `aether` that opens, reads its channel and closes under a false producer. `AETHER_PRESENTER=rust` chooses it for a session. An unknown name, or Rust in a build without it, is an error and never the other window. Six broken packets, refused arguments and a frame without a receipt are checked. The build takes as long as before and the executable grows by 130 KB. The mode of `aether` and a program of its own use the same 15 MB and start in the same 99 ms. That is not yet comparable with the 19 MB of the Swift window, which has Metal ready at that point. [Task](../../tasks/211-zephyr-apresentador-rust.md).

**2026-12-27 · Apps can hand an APK to the installer, and the requests of the Rust window · 0.23.53+211.** Writing the rules of the window again in Rust exposed a defect in the Swift one. The request that opens Aether Installer dropped the count of files that it needs, so by reading the code it was always refused, for an app that opens an APK and for the install session of a store. Both windows now share vectors for that rule. `actions.rs` decides every request of the Core and calls nothing of macOS. 678 vectors compare it with Swift, and 13 deliberate errors are all caught. 1,370 tests pass, and 1,415 with `zephyr-core`. The installer was not yet opened by a real click, because the Mac is locked. [Window](../../tasks/211-zephyr-apresentador-rust.md) · [Installer](../../tasks/205-instalacao-por-terceiros.md).

**2026-12-27 · A window that showed nothing can close, and the state of the Rust window · 0.23.52+210.** With the Mac locked, macOS shows no frame, and the Core took no close from a window that it never saw. A new message says both. Closing the Calculator then went from 16 s and a timeout to under a second. The session still fails, now with the reason, because nothing proved that the app shows anything. The locked screens battery went from 16 to 26 of 31. The Rust window has the same rule in `state.rs`, which decides what to do with each event and calls nothing of macOS. 20,000 random orders of events keep its contract. 1,370 tests pass, and 1,410 with `zephyr-core`. Not checked yet with the Mac unlocked, so the installed apps stay on 209. [Task](../../tasks/211-zephyr-apresentador-rust.md).

**2026-12-27 · Screens and accounts between apps, with the Mac unlocked · 0.23.51+209.** An app now opens a screen of another and gets its answer as on Android 15: 31 of 31 answers, in five runs in a row. Choosing and adding an account is 91 of 91, and accounts stay at 105 of 105. A session that is closing used to swallow a new request. It now tells the others that it ends, and what it had not begun goes to the next session. 1,369 tests pass. One line without effect left after those screen runs, and the Mac was locked by then, so the final build repeated only the tests and the accounts. [Evidence](../../tasks/evidencias/200/README.md).

**2026-12-27 · Packets of the Rust window · Zephyr.** The reader of what the Core sends exists in Rust, still not used by the product. It answers as the C reader in 5,230 cases that change every field, the marker, the descriptors and the length. Frames without a size, which nobody sends any more, are refused. The product now shares the function that receives descriptors, and the accounts battery is still 105 of 105. 1,391 tests pass with the feature. [Task](../../tasks/211-zephyr-apresentador-rust.md).

**2026-12-27 · Keys, touch and wheel of the Rust window · Zephyr.** The input logic exists in Rust, still not used by the product. It answers as the Swift window in 391 new cases, 1,092 in all, with accents, shortcuts and fractions of a scroll. One of five mutations survived at first, so it got its own case. 1,388 tests pass with the feature. [Task](../../tasks/211-zephyr-apresentador-rust.md).

**2026-12-27 · First pure logic of the Rust window · Zephyr.** Frame receipts, dropped frames, resting and geometry now exist in Rust, behind `zephyr-core` and not used by the product. The Swift window wrote 701 answers over a fixed grid, and the Rust code gives the same ones bit by bit. Three small mutations were caught. 1,384 tests pass with the feature. [Task](../../tasks/211-zephyr-apresentador-rust.md).

**2026-12-27 · A page for microG in Aether Settings · 0.23.50+208.** The signature option left Privacy & Security for its own page, with the whole warning always on screen and asked again before it is switched on. A state that cannot be read is no longer shown as off. Developer Options now names the engine in use. There is no engine choice yet, because the other two refuse every installed app. 17 Settings tests and the hidden window test pass. [Page](../../tasks/evidencias/182/microg-208.png) · [Task](../../tasks/182-configuracoes-android.md).

**2026-12-27 · Two rare failures with one origin, the fork · 0.23.49+207.** The suite failed in 3 of 40 full runs, and now in none of 60. A new process could be killed by macOS before its program started, when another thread was using libnotify for the first time at that moment. The runtime now makes that first use before it forks. A C program reproduces it: 4 deaths in 3,000 rounds without the fix, none in 15,000 with it. Truncating a file could also answer `EBUSY` with no owner, because a forked copy kept the lock. The lock is now released explicitly. Two more tests failed only for their own reasons and were corrected. [Evidence](../../tasks/evidencias/200/README.md).

**2026-12-27 · Accounts in Aether Settings · 0.23.48+206.** The Accounts page now shows which apps may sign in with each account, and takes that access back. It runs the same `aether accounts` commands as the CLI, whose `allowed` gained `--json`. A failed reading is an error on the page, no longer an empty list. A test drives the real page and the real CLI over synthetic accounts, without showing a window: a cancelled question changes nothing, and a confirmed one takes back only that app and that account. 16 Settings tests and 1,365 runtime tests pass. [Page](../../tasks/evidencias/182/accounts-206.png) · [Task](../../tasks/182-configuracoes-android.md).

**2026-12-27 · Adding an account from the list · 0.23.47+205.** The list of accounts now offers a new one. The app that owns the account type opens its login screen, and the account goes to the app that asked. Two real test apps did it, with a login screen that is private to its app. That screen opens only for the app that the authenticator offered it to. Android 15 was recorded first, and it changed the code: only the result of the login screen counts, not what the authenticator says beside it. 81 of 91 answers match. The other 10 are not verified, because the screen of the Mac was locked: 4 need the list, and 6 come after a login window that cannot close. 105 of 105 account answers still match, and 1,365 unit tests pass. [Evidence](../../tasks/evidencias/201/README.md#adicionar-conta-02347205).

**2026-12-27 · Choosing an account · 0.23.46+204.** `AccountManager.newChooseAccountIntent`, the first step of many Google logins, now opens a list of accounts in the window of the app. The list never has an account that its owner hides from the app, and the chosen one becomes visible to it. A new probe recorded 16 answers of Android 15, from the choice to the token. The 8 without a choice match. Of the 8 with a choice, 6 are not verified: the list opens after the first frame, and the screen of the Mac was locked. Adding an account from the list is not there yet. 1,361 unit tests pass. [Evidence](../../tasks/evidencias/201/README.md).

**2026-12-27 · The user allows a token · 0.23.45+203.** An app that asks for a token of an account of another app now gets the system screen for it, as on Android. The window asks the user, and a yes is saved for that app, that account and that kind of token only. The session of the authenticator reads the choice itself. All 105 account answers equal those of Android 15, up from 104. `aether accounts allowed` lists these choices and `aether accounts revoke` takes them back. The question in the window is covered by tests and was not yet seen in an app, because the screen was locked. 1,357 unit tests pass. [Evidence](../../tasks/evidencias/201/README.md).

**2026-12-27 · Opening the screen of another app · 0.23.44+202.** An app can now start an Activity of another installed app and wait for its result, and an authenticator can hand its login screen to the app that asked. Both sessions check the request. The session that owns the screen opens a window only when there is something to draw. In the new probe, 18 of 31 answers equal those of Android 15, up from a refusal before the first one. The other 13 come after a window that must close, and macOS closes none while the screen is locked, so they are not verified. Accounts stay at 104 of 105 and network at 116 of 117. A session that never shows a screen uses the same memory within the spread (median 96.5 MB, 102.5 MB before, five runs each). 1,354 unit tests pass. [Evidence](../../tasks/evidencias/200/README.md).

**2026-12-27 · Intents carry their objects.** An Activity that an app opens for itself, and the result it gives back, now keep the `ResultReceiver`, `Messenger` or `PendingIntent` in their extras. Before, the start was refused. 1,344 unit tests pass. Not yet seen in an app with a window. A new probe also recorded 31 answers of Android 15 about opening the screen of another app, which is the next step. [Task](../../tasks/200-servicos-entre-apps.md).

**2026-12-27 · Sockets lost between processes · 0.23.43+201.** macOS can end a socket that is on its way to another process once the sender closes its copy. An app connection could be born closed. The sender now keeps its copy until the socket arrives. The new test lost 271 of 10,000 sockets before, and none now. Each handover costs 6.0 µs instead of 1.2 µs. [Evidence](../../tasks/evidencias/204/README.md#soquetes-em-trânsito-02343201).

**2026-12-26 · App network against Android 15 · 0.23.42+200.** A socket family that Aether did not know ended the app. Now 116 of 117 answers equal those of Android. `DatagramSocket`, closing a `SocketChannel`, `NetworkInterface`, and servers on `127.0.0.1` work. A local server opens no port on the Mac. [Evidence](../../tasks/evidencias/204/README.md).

**2026-12-26 · The remaining account calls · 0.23.41+199.** Search by feature, add with visibility, visibility maps, rename, edit and change notices. 104 of 105 answers equal those of Android 15. The one left needs the system screen where the user allows a token. [Evidence](../../tasks/evidencias/201/README.md).

**2026-12-26 · Accounts answer like Android 15 · 0.23.40+198.** Two apps of our own ran the same account calls on the reference Android and on Aether. Before, 39 of 62 answers were equal, and one difference was a security hole: any app could add an account of a type that belongs to another. Now 68 of 69 are equal, with seven new cases where one app asks the authenticator of the other. The one left needs a system screen where the user allows a token. The account store no longer loses changes when two apps are open, and secrets that cannot be read are an error instead of being erased. The screen was locked, so a clean exit with a visible window is still to be repeated. [Evidence](../../tasks/evidencias/201/README.md).

**2026-12-26 · The window can mix app layers itself, and a shrunk window grows again · 0.23.39+197.** With the `zephyr-core` feature, still off by default, the Core sends up to eight layers and the window mixes them in the pass it already does. In two still scenes at three sizes the picture has the same bytes as the CPU's. In six alternated rounds of each way, all Aether processes together used 269 MB, against 275 MB with the CPU and 332 MB with the Core. No gain in processor use or pace was proven: the display ran well below 60 frames per second in all three ways, for a cause not yet found. In every build, a window that had shrunk could not grow again, because the app reused its old bounds. It now does, checked in the Graphics Lab, Calculator, Notes and Clock with both engines, and menus are measured by the window instead of the whole display. [Mixing](../../tasks/evidencias/213/README.md#mistura-no-processo-da-janela-02339197) · [Growing](../../tasks/197-janela-que-cresce.md)

**2026-12-26 · GPU mixing opens on demand and gives its memory back, and the window learns when to wake up · 0.23.38+196.** The extra 49 MB of GPU mixing were traced: about 47 MB are set aside by the driver once per process, whatever the size, queue or window, and return after about two seconds without drawing. The 104 ms of the first frame went mostly into opening the device and compiling the shader. Both now happen on another thread, while the CPU keeps mixing, and only once mixing has cost as much as opening would. With the `zephyr-core` feature, in six alternated pairs, all Aether processes together used 40.5% of a core instead of 52.0%, and 327 MB instead of 275 MB. The Core went back to 16 MB when the animation stopped. The feature stays off, because 52 MB per animated app is too much on an 8 GB Mac. In the default build, the window presents its image again on input only after a rest that macOS was seen to punish. Taps close together went from a median of 57.2 to 46.5 ms in Flutter, but the four sessions of each overlap. After two seconds of rest there is no proven gain. 345 tests pass with the feature and 234 without, and 8 of 8 inserted defects fail them. Not checked: `Critical` pressure in a session, external displays, other Macs, full suite, M00. Evidence: [mixing](../../tasks/evidencias/213/README.md#custo-da-mistura-na-gpu) · [tap to screen](../../tasks/evidencias/214/README.md#do-fim-do-desenho-à-tela-02338196)

**2026-12-26 · Layers can be mixed on the GPU, off by default, and a crash on close is fixed · 0.23.37+195.** With the `zephyr-core` feature, a translucent panel over an animated layer is mixed by the new Metal core instead of the CPU. In six alternated pairs, processor use of the Core fell from 14.4% to 5.5%, at the same 60 frames per second. Its memory rose from 14 to 63 MB, for a cause not yet isolated, and the first mixed frame takes 104 ms, so the default build still mixes on the CPU. The pictures differ by at most 2 per channel in eight cases. In the default build, closing an OpenGL app during an animation could crash it, because the window freed the buffer being drawn. It crashed in 3 of 26 closes before the fix and in 0 of 24 after. Tap to screen in Flutter was also measured: frames sent ahead do not make it worse during an animation (median 58.1 ms before, 54.6 ms after). 219 display tests pass, and Graphics Lab gives 62 passes and 1 unsupported (Vulkan) in both engines. Not checked: a dialog of a real app over the layer, `Warning` pressure, full suite, M00, S21. [Evidence](../../tasks/evidencias/213/README.md#camadas-misturadas-na-gpu-02337195-feature-zephyr-core)

**2026-12-26 · Flutter keeps 60 frames per second on a slow screen, with more delay · 0.23.36+194.** Several frames of an app layer can now be on their way to the screen, by the same rule as for windows: only while the screen stays slow. In five alternated pairs the median time between frames was 16.7 ms in every run, against 16.7 to 50.0 ms before. The price is delay. From arrival to the screen, the median went from 20.2 to 34.0 ms and the slowest 5% from 47.7 to 58.1 ms. Closing a Flutter app during an animation worked 5 of 5 times. Graphics Lab gives 50 passes and 1 unsupported (Vulkan) in both engines, and Flutter McSweepy answers taps in both. 218 display tests pass, and 10 of 10 inserted defects fail them. Not checked: tap to screen in Flutter, a menu over the layer, memory, full suite, M00, S21. [Evidence](../../tasks/evidencias/213/README.md#vários-quadros-a-caminho-02336194) · [Task](../../tasks/213-zephyr-compositor.md)

**2026-12-26 · First piece of the Zephyr engine, a Metal 4 core in Rust · no runtime change.** It draws colors and textures over each other, off screen, behind a feature that is off by default. In eight alternated rounds its pictures matched handwritten Metal and ANGLE byte for byte. Preparing a frame of three layers took 7 µs against 45 µs in ANGLE, and 41 against 119 µs with 64 layers. GPU time shows no proven gain, because the GPU keeps switching between two speeds. The first design read each texture from a record and took twice as long on the GPU, so each draw now binds its own texture. Eight tests pass, also under Metal validation, and 13 of 13 inserted defects fail them. No app uses the core yet. Not checked: a GPU error during a frame, memory use, other chips, full suite, M00. [Evidence](../../tasks/evidencias/221/README.md) · [Task](../../tasks/221-zephyr-nucleo-metal.md)

**2026-12-26 · Flutter frames stay on the GPU, but the pace did not change · no version bump.** Flutter draws in a layer of its own, with four samples per pixel, and Zephyr copied every one of those frames through memory. The GPU now joins the samples into the shared picture, and SurfaceFlinger shows it directly when nothing else is seen. In five alternated pairs, every frame went through the GPU instead of none, and preparing a frame in the window went from 0.60 to 0.47 ms. The time between frames stayed at 33.3 ms, because the Mac took two refreshes to answer and only one frame is sent at a time. The slowest 5% took 42.7 ms to reach the screen against 33.0 ms, with no known cause yet. Two older defects were fixed on the way: closing a Flutter app during an animation ended in a timeout, and ANGLE lost the first frame of a multisampled surface. Not checked: Graphics Lab after the change, menus over this layer, full suite, M00. [Evidence](../../tasks/evidencias/213/README.md)

**2026-12-26 · Lost GLES draws fixed, found by the Graphics Lab · provider only.** The lab ran inside Aether for the first time. Every scene that draws one shape per call from the app's own memory came out wrong, the same in Legacy and Zephyr: 18 of 51 cases. The provider refilled one buffer for every draw, and ANGLE on Metal kept drawing with the first contents. Each draw now has its own place in the buffer. Without a window, 800 draws in one frame went from all landing on the first band to the exact sum on every band, in ES 1.1, 2 and 3. In the lab, both engines went from 32 to 50 passes and 1 unsupported (Vulkan), as on the reference Android. Cost: about 0.2 µs per draw. Apps that use buffer objects are unchanged. Not run: full suite, M00, S21. [Task](../../tasks/220-graphics-lab.md) · `run-20261226-104131.skRkILi5`, `run-20261226-104242.jArfTwTc` (before), `run-20261226-105355.xts3IIOu`, `run-20261226-105415.QSTSAAXc`, `run-20261226-105518.BsBjegiM` (after)

**2026-12-26 · A changed Flutter engine can stand in for the original · no runtime change.** On copies of our own Flutter fixture, on the reference Android, an engine of the same version with one text changed ran the app without rebuilding it. Engines 3.29.3 and 3.50.0 were refused by the Java side, and one changed digit in the Dart snapshot hash stopped Dart from starting. All five cases ended as expected. This shows that Zephyr could receive Flutter drawings before Impeller with the APK untouched, one engine per version. It has not run inside Aether, and no speed gain has been measured. [Study](../research/zephyr-por-tecnologia.md) · [Task](../../tasks/223-zephyr-flutter.md)

**2026-12-26 · Graphics Lab, one app that tests the whole graphics path · no runtime change.** One APK draws the same scenes through Canvas, OpenGL ES in a `SurfaceView` and OpenGL ES in a `TextureView`, from 1 to 10,000 elements, and compares the picture with expected colors. On the reference Android it passed 50 of 50 checks warm and cold, including eight scenes drawn wrong on purpose that it must reject, and 132 of 132 with growing load. Thirteen heavy cases stopped at the 20-second limit. Vulkan is reported as unsupported. It has not run on Aether or on a phone yet, and emulator times say nothing about either. [Task](../../tasks/220-graphics-lab.md) · [Path of a frame](../research/caminho-grafico.md)

**2026-12-26 · Zephyr sends frames ahead only while the screen stays slow · 0.23.35+193.** Moving the Android frame clock across a whole refresh changed nothing, so it is not why the Mac sometimes takes two refreshes to show a frame. On a fast screen the queue of build 192 only added delay. SurfaceFlinger now measures the frames it sends alone and uses the queue when 26 of the last 32 took more than 25 ms. Scrolling Notes, a frame reaches the screen in 44.3 ms at the median against 59.1 ms in Legacy, but the slowest 5% take 88.0 against 79.2 ms. In three slow stretches the queue about doubled the pace. A menu opened on a slow screen shows 23 ms later than in Legacy. Calculator at rest uses 239.2 MB against 240.8 MB. Nine inserted defects fail the tests. The complete suite was not run, and the task stays open. [Evidence](../../tasks/evidencias/214/README.md#quadros-adiantados-só-com-a-tela-lenta-02335193)

**2026-12-26 · Zephyr sends the next frames before the screen answers · 0.23.34+192.** Up to two frames now wait in Metal and one in the window, and receipts still need a positive display. The gain depends on how the Mac answers. When a frame took two refreshes to appear, scrolling Notes went from 34.7 ms between frames in Legacy to 22.4 ms in Zephyr. Later the same night a frame took one refresh, both engines ran at 22 ms, and Zephyr was 4.5 ms slower from queue to screen. The first frame of a menu takes 65.5 ms against 57.9 ms in Legacy. The Android frame clock is not tied to the monitor, which is the suspected cause and the next step. The task stays open. [Evidence](../../tasks/evidencias/214/README.md)

**2026-12-25 · Zephyr reuses a picture once a later one is on screen · 0.23.33+191.** An app that redraws now and then, such as Notes with its blinking cursor, went around all four shared pictures. The window now confirms on each picture which frame reached the screen, and the provider draws again on the earlier ones. Two pictures are enough. In Notes the provider went from 90.2 to 83.7 MB, level with the 83.6 MB of Legacy, and uses 75% less CPU than Legacy. First frame and frame latency did not change beyond the spread. Menu animations run at 30 frames per second in both engines, so pacing is the next limit. Eight inserted defects fail the contract test, and scripted captures match Legacy except for the cursor. [Evidence](../../tasks/evidencias/212/README.md#apps-que-desenham-devagar-02333191)

**2026-12-25 · Zephyr gives idle pictures back, and sessions rotate by themselves · 0.23.32+190.** After 2.5 s without drawing, the graphics provider retires the shared pictures that are not on screen. In Calculator at rest it went from 42.5 to 32.4 MB, below the 35.6 MB of Legacy. Notes did not improve and still uses 7 MB more than Legacy, because its cursor keeps blinking. The first frame after a rest takes about 5 ms longer. Captures after pauses match Legacy in both apps, and so do the first screens of Material Files, VLC and a Flutter game. [Evidence](../../tasks/evidencias/212/README.md#repouso-02332190)

A run with full logs now applies the limit of ten kept sessions when it ends. Before, that depended on a manual command, and 190 sessions had filled the disk. The rotation skips a session whose files are open and waits while a batch is running. Targeted tests passed 49 of 49 serially, and the retention tests 19 of 19. The complete suite was not repeated.

**2026-12-25 · A new GL context starts with the size of its window · 0.23.31+189.** EGL gives a context the viewport of its first surface. ANGLE Metal left it at 0×0 in both engines, so an app that never calls `glViewport` would draw nothing. The provider now sets it. The new check fails on build 188 and passes 40 of 40 runs. The render probe stays identical in Legacy and Zephyr.

The same round tested where the extra memory of Zephyr is. Shrinking the provider's own surface to 1×1 saved nothing in 24 runs, so that change was dropped. The cost is the four shared pictures, 12 MB that stay resident while the app is idle. [Evidence](../../tasks/evidencias/212/README.md#onde-está-a-memória)

**2026-12-25 · Zephyr QGK session: pressure is measured from its own budget · 0.23.30+188.** `apply_pressure` started from the default budget, so a session with a custom one changed limits at the first signal, and a session created under Warning had no way back to its own. The session now keeps its base budget and derives every level from it. It lives with the ANGLE process instead of ending when the spawn returned, and an illegal transition is an error instead of being ignored. Tested with Normal, Warning, Warning, Critical and Normal on a custom budget. Pressure is still read only when the session starts. Notes opened in both engines (`run-20261225-195300`, `195310`). [AET-210](../../tasks/210-zephyr-qgk-ciclo-vida.md)

**2026-12-25 · Zephyr Z04 (`AET-212`) shared pictures from ANGLE to the window · 0.23.29+187.** With Zephyr selected, ANGLE draws into IOSurfaces that Metal samples, and no pixel crosses the CPU for a plain window. In an ABBA run on one build, the graphics provider used 46% less CPU in Calculator (35.5 to 19.0 ms) and 76% less in Notes (261.5 to 64 ms). Memory went **up** by 7 to 10 MB per session. First frame and frame latency did not change beyond the spread. Legacy stays the default.

An EGL fence proves the GPU finished before a picture is named. `glFinish` does not on ANGLE Metal: up to 5 ms of work was left when it returned. The contract test passed 60 of 60 runs and failed 20 of 20 for each of seven mutations. The captured images match Legacy byte for byte, except where a text cursor blinks. The render probe caught one regression before release: `Bitmap.createBitmap(Picture)` came back black. This also corrects the earlier candidate, which counted shared swaps while the window still read memory.

`--lib` passed 1298 of 1298 serially. In parallel it fails about 6 of 10 runs in file and socket tests, with and without the graphics tests. Growing a window after shrinking it fails in both engines and is recorded in [AET-197](../../tasks/197-janela-que-cresce.md). [Evidence](../../tasks/evidencias/212/README.md)

**2026-12-25 · Zephyr Z02 (`AET-210`, closure) single-source QGK policy, `shrink_streak` fix, reuse integrity, `SurfaceFlinger` startup marks & consolidated checklists · 0.23.28+186.** Removed duplicated QGK thresholds from `tests/differential/host/angle_display.c` by introducing `RetentionPolicy` (`src/core/contracts/graphics.rs`) and `DEFAULT_RETENTION` (`2500/1500/250 ms`, `shrink_streak=8`, `mapped_threshold=64 KiB` in `src/subsystems/zephyr/runtime.rs`), passed once at spawn via `zephyr_angle_arg()` (zero per-frame IPC; negative controls `bare --zephyr`, bad policy/streak/threshold → `rc=7`). Fixed `shrink_streak` to update only on `is_large` requests, added `out_zeroed`/`out_reserve_full` (only `swap()` and `image_read()`, plus `memset` on `!ok` in `image_read()`), raised `Warning` idle window from `500 ms` to `1500 ms` to stop colliding with Android's `500 ms` `Editor.Blink`, added `AETHER_TRACE_DAMAGE=1` (`scene_wire/drawing.rs`) and `surfaceflinger: startup_first_frame` (`total_us`/`wait_app_us`/`sf_own_us`/`wait_presenter_us`). Verified: `run-20261225-182238.Lf2HOpjV` (`1292/0/20` `--lib --features keystore`, `6/0/3` `natural::`, `check --no-default-features`, release `aether 0.23.28 (build 186)` + `aether-dashboard`); `run-20261225-182500.1725aFGr` (byte-by-byte red→blue reuse integrity, interleaved `OP_glGetError` still hits `shrink_releases=1` and `-40.7%` idle vs Legacy `39.70–39.92` vs `66.94–67.25 MiB`, `malloc` `free()` returns `0 B` of `9.89 MiB` vs `mmap` `munmap()` returning `-9.91 MiB`, `Editor.Blink` `500 ms` `reuses=5` then `-9.89 MiB` after `2.7 s` idle); `run-20261225-182629.PmQw2a9n` (`Legacy`: `sf_own_us=0.92 ms` Notes / `1.35 ms` Math; `Notes` emits `46× [0,0,600,1334]` because `display.c` lacks `EGL_KHR_partial_update`/`EGL_KHR_swap_buffers_with_damage`); `run-20261225-183038.dmln2b6o` (`Zephyr` lab `HOME`: Notes `reuses=42`, `idle_releases=0`, `alloc_us=4 µs`; Math `reuses=7`, `idle_releases=1`); `run-20261225-183130.2rEZRNM5` (concurrent multi-app `Notes` `79.97 MiB` / `Math` **`31.64 MiB`, `ml=0`, `-41.5%` vs Z00 `54.1 MiB`**; personal `HOME` unchanged `legacy`). Consolidated all supplementary Zephyr checklists (`AET-209..AET-219`) including end-to-end damage tracking (`Z05`). Next: **`Z04` (`AET-212`)** `IOSurface` zero-copy + async fences.

**2026-12-25 · Zephyr Z02 (`AET-210`, part 2) adaptive QGK buffer lifecycle (3-way proof: `-22.39 MiB` / `-42.4%` idle, `-91.6%` `minflt` vs eager), `Notes` `readPixels` trace, `Gallery`/`F-Droid` diag & `Legacy`/`Zephyr` Settings Display redesign · 0.23.27+185.** Added `GraphicsEngine::{Legacy, Zephyr}` (`src/core/contracts/graphics.rs`), persisted preference (`src/core/app/display.rs`, default `Legacy`), `configured_engine()` (`src/core/app/graphics.rs`), `--zephyr` arg forwarding (`src/core/app/activity/angle.rs`), CLI `aether display graphics [legacy|zephyr]`, Natural CLI `show/set graphics engine`, and macOS-style **Aether Settings → Display** redesign (`interfaces/settings/` + `NSSegmentedControl`). Replaced eager post-send `free()`/`munmap()` with **adaptive `poll()` idle (`2000/500/100 ms` via `kern.memorystatus_vm_pressure_level` sampled `<= 4 Hz`) + resize-down shrink (`8×` `cap > 2×need`) + `mmap`/`munmap` (`> 64 KiB`, zero redundant `memset`)** plus `--zephyr-eager` and `--stats` benchmark flags in `tests/differential/host/angle_display.c`. 3-way proof (`run-20261225-181345.7c7g1gzQ`, `pressure_level=2`, `1080×2400` burst 60 + 30fps video 30 + resize `1440×3200 → 600×1334 → 1080×2400` + `2.3s` idle + resume 10): **`Legacy`** `4/116` alloc/reuse, `4,837 minflt`, `676/144 ms` CPU, `76.1 FPS` (`p99 25.10`), `idle 52.84 MiB (ml=27.48)`; **`Zephyr-eager`** refuted (`120/0`, `1,129.6 MiB`, `15,217 µs`, `75,267 minflt`, `673/230 ms` CPU, `70.4 FPS`); **`Zephyr-adaptativo`** **`7/113` (`94.2%` reuse), `1,882 µs`, `6,328 minflt (-91.6% vs eager)`, `658/146 ms` CPU, `75.1 FPS (p99 16.76 ms)`, `VIDEO30 68.6 FPS`, `idle_releases=1`, `shrink_releases=1`, `idle 30.45 MiB (ml=0, -22.39 MiB / -42.4% vs Legacy)`**. `notes-angle.sample` confirmed `Notes` continues `swap → GL_ReadPixels → waitUntilCompleted → AGXG15GFamilyTexture getBytes → TiledMemory::convertTiles2D<true>` during idle (vs `math` parked `1609/1609` in `main`), explaining the retained `AGXMetal` pool (`45.8 + 35.7 MiB`) and 4th `CAMetalLayer` `IOSurface` (`9.9 MiB`). `Gallery`/`F-Droid` `0/5` diag (`run-20261225-181512.f6hDlMHd`): `Gallery` showed legitimate `permission prompt shown` (`first_frame_ms=235.8 ms`), `F-Droid` presented `127` frames, zero fatal errors. Suites: `run-20261225-180639.BbzuAYt7` (**1292/0/20** `--lib`), `run-20261225-180745.y5Fmpv5k` (**6/6** Natural CLI, **55/0/3** dashboard, **15/0** `aether-settings`, release binaries `0.23.27 (build 185)` + `aether-settings` `789 KiB`), `run-20261225-180942.NbAI2eOx` (CLI roundtrip + negative controls `rc=0`). Next: **`Z04` (`AET-212`)** `IOSurface` zero-copy (`EGL_ANGLE_iosurface_client_buffer`) + real fences.

**2026-12-25 · Zephyr Z02 (`AET-210`, part 1) QGK component lifecycle, pressure budget & Seatbelt tightening · 0.23.26+184.** Added `MemoryPressure`, `GraphicsComponent` (8 entries), `PressureAction`, and `LifecycleState::from_u8` (`src/core/contracts/graphics.rs`), lock-free `InitGate` (`AtomicU8`) and stack `ComponentTable::apply_pressure` (`src/subsystems/zephyr/lifecycle.rs`, never suspending `Active` GPU work or `Presenter`), `effective_budget` (`src/subsystems/zephyr/runtime.rs`, keeping `max_buffer_bytes = 64 MiB`), and `map_pressure`/`current_pressure`/`session_for_current_pressure` (`src/core/app/graphics.rs`), wired into `src/core/app/activity/angle.rs` so under `Critical` pressure `angle_display` is launched without `argv[2]` (`graphics-programs`), leaving `ShaderCache` genuinely `Dormant` and tightening Seatbelt confinement. Verified: `run-20261225-175900.dBo63Gvx` (**1291/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.26 (build 184)`). Also re-prioritized Zephyr order in `ADR 113`/`zephyr.md` (`Z02 → Z04 → Z06 → Z03 → Z05 → Z07 → Z08 → Z09`) and diagnosed `Notes` `+84.4 MiB` extra graphics memory (`angle_display` `45.8 MiB` unmapped graphics vs `3.9 MiB`, `aether-window` `35.7 MiB` vs `0 B`, `4 IOSurfaces = 31.4 MiB` vs `3 = 20.9 MiB`). Next: real physical memory release in `angle_display.c` (`out_reserve` `~9.89 MiB` trim in Zephyr mode) + `Legacy`/`Zephyr` selector in Core, CLI, Natural CLI, and redesigned macOS-native `Aether Settings → Display`.

**2026-12-25 · Zephyr Z01 (`AET-209`) minimal Core/Zephyr static-dispatch foundation · 0.23.25+183.** Added `src/core/contracts/graphics.rs` (`GraphicsBackend`, `PresenterBackend`, `LifecycleState`, `TransitionError`, `GraphicsCapabilities`, `ResourceBudget`, `GraphicsSessionDescriptor`), `src/subsystems/zephyr/{mod,lifecycle,runtime}.rs` (`SessionLifecycle`, `DEFAULT_BUDGET`, truthful Z00 capability constructors, `GraphicsSession`), and `src/core/app/graphics.rs` (`presenter_backend`, `session_for_backend`, `backend_for_angle_request`), wired into `src/core/app/activity/angle.rs` and `src/core/app/activity/presenter.rs` (zero `Box<dyn Trait>`, zero locks, zero heap allocation; `zephyr` decoupled from `android`). GitNexus `detect_changes`: flagged `critical` only via generic `tests` symbol collisions + external `MARCOS.md`. Verified: `run-20261225-174754.tMNXyOw3` (**1288/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.25 (build 183)`). `Z11` check (`run-20261225-175214.XuY5yW0n`, `target/profile/zephyr-z01/z00-bundle.json`, `6.6 GiB` free): idle footprint showed no regression vs `Z00` (`counter 192.7 → 197.4 MiB`, `math 204.6 → 201.2 MiB`, `uptodown 307.5 → 299.7 MiB`, `CLI 6.3 / 6.4 / 10.6 MiB`); best `T0→T8` matched `Z00` (`counter 2092.0 ms`, `math 2405.9 ms`), while later medians (`math 6974.6 ms`, `uptodown 12449.8 ms`, run 1/5 `interação durante o repouso`) are **not** comparable due to active external host load (`loadavg 15.33–15.69`, swap `6144 MiB`). Next: `Z02` (`AET-210`) headless QGK graphics lifecycle wiring (also resolves unused-export warnings from Z01).

**2026-12-25 · Zephyr Z00 (`AET-208`) full graphics audit, baseline & offline HTML map + VLC `0.23.24+182` `alloc-profile` (docs & profiling script only; no runtime change or version bump per ADR 078).** Added [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental), [docs/architecture/zephyr.md](../architecture/zephyr.md), tasks [AET-208](../../tasks/208-zephyr-auditoria-baseline.md)..[AET-219](../../tasks/219-zephyr-benchmarks.md), and [tools/profile/zephyr_z00.py](../../tools/profile/zephyr_z00.py) producing `target/profile/zephyr-z00-map.html` and `target/profile/zephyr-z00/z00-bundle.json`. Baseline run (`run-20261225-172308.WuvMZsq0`, `rc=0`, uninstrumented `0.23.24+182`, AC 100%, `lp=0`, `Warning`): **Counter** `2087.3 ms` (`angle+win=87.4/192.7 MiB`, `45.3%`), **Calculator** `2512.5 ms` (`94.6/204.6 MiB`, `46.2%`; pre-ANGLE b100/101 was `2134.6–2159.7 ms`), **Notes** `2481.7 ms` (**`angle=96.5 MiB + aether-window=74.8 MiB`, `60.1%` of `285.1 MiB`**; `footprint` shows `35.65 MiB` unmapped graphics + `31.36 MiB` `4 IOSurfaces`), **Material Files** `3651.8 ms` (`4/5`, 1 transient `rc=3: invalid data`, `41.6%`), **VLC 3.7.2** `5500.5 ms` (`33.9%`), **Uptodown** `4015.1 ms` (`40.5%`, `CLI=10.4 MiB`), **Flutter Mcsweepy** cold **`11010.1 ms`** (`0→59` shaders / `295.7 KiB`) → warm **`3450.8 ms`** (`-68.7%`, **`angle=172.7 MiB / peak 264.8 MiB`, `62.6%` of `340.6 MiB`**), **microG** cold `18765.3 ms` / warm `30078.4 ms` (`22.8%`, `9` procs), **Gallery** `0/5` (`unexpected end of file; timed out`), **F-Droid** `0/5` (`not connected; o app saiu com a janela aberta`), **GLES/ANGLE selftest** `94.98 ms` (`rc=0`, `Apple M3, EGL 1.5`), **Vulkan** `UNAVAILABLE`. Completed the canceled **VLC `0.23.24+182` `alloc-profile`** (`target/profile/aet206-02324-vlc/bundle.json`): **`total_alloc=36.64 MiB` (`273,128` allocs, `-97.1%` vs `0.22.17+156` `1,277.5 MiB`), `peak_live=2.59 MiB`, `0.00 MiB` in `>= 1 MiB`**. Next: `Z01` (`AET-209`).

**2026-12-25 · M07.5 / AET-206 zero-`BTreeMap` skipped ABX elements in `binary_xml::read_records` · 0.23.24+182.** Diagnosed Uptodown's `257B..1K` bucket (`39.11 MiB`, `84,294` allocs) with `AETHER_ALLOC_BT_MIN=384` (`run-20261225-165639.PcI3gJuz`, temp JSONL removed): `binary_xml::read_records` (`src/subsystems/android/binary_xml.rs`) allocated a `BTreeMap` (`~456 B`) for every discarded element in `packages.xml` (`27.48 MiB`, `63,200` allocs). Replaced with `EntryAttrs::{Kept, Skip}` so only kept elements allocate `BTreeMap`, while skipped elements validate duplicate attributes through a single reusable `seen_attrs: Vec<&[u8]>` stack (with `BTreeSet` overflow above 32 attributes to preserve `O(n log n)` worst-case), zero public API change. Added `skipped_elements_still_reject_duplicate_attributes`. GitNexus `detect_changes`: `low` (`0` affected processes). Verified: `run-20261225-165801.91aSjuIz` (**1284/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether`, `aether-dashboard`, and `profile-build` all `0.23.24 (build 182)`). `alloc-profile` **Uptodown** (`target/profile/aet206-02324/bundle.json`; VLC leg canceled after `CGSSessionScreenIsLocked=true`, zero stray processes) vs `0.23.23+181`: **`257B..1K` `39.11 → 10.40 MiB` (-28.71 MiB, -73.4%; `84,294 → 18,357` allocs)**, **`total_alloc` `96.25 → 67.35 MiB` (-28.90 MiB, -30.0%; -91.8% vs `0.22.17+156` `817.5 MiB`!)**, **`615,156 → 546,209` allocs (-68,947)**, `peak_live=3.95 MiB`, `survivors=0 B`, `startup=3809.8 ms`, `shutdown=111.1 ms` (VLC `0.23.24+182` profiling awaits screen unlock).

**2026-12-25 · M07.5 / AET-206 `Arc` `Permissions` maps & exact-size `snapshot::read_area` · 0.23.23+181.** Switched `Permissions::{registry, trees}` (`src/subsystems/android/permissions/mod.rs`) to `Arc<BTreeMap<...>>` with `Arc::make_mut` and early return on empty inputs (eliminating hundreds of `String`/`Definition` clones per neighbor lookup in `neighbors::permissions`), and replaced growing `Vec::new()` + `read_to_end` (`~440 KiB` across 6 reallocations) in `snapshot::read_area` (`src/core/app/activity/snapshot.rs:10`) with exact `vec![0u8; SIZE as usize]` + `read_exact` and before/after size checks. GitNexus `detect_changes`: `low` (`0` affected processes). Verified: `run-20261225-165113.iy9Opwnp` (**1283/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether`, `aether-dashboard`, and `profile-build` all `0.23.23 (build 181)`). `alloc-profile` (`run-20261225-165422.lLb3sSmC`, `target/profile/aet206-02323/bundle.json`) vs `0.23.22+180`: **Uptodown** (`span_s` `14.52 → 14.59 s`) dropped below `100 MiB`: **`total_alloc` `101.97 → 96.25 MiB` (-5.72 MiB, -5.6%; -88.2% vs `0.22.17+156` `817.5 MiB`!)**, **`650,806 → 615,156` allocs (-35,650)**, `<=64B` `-33,794` allocs, `peak_live=3.95 MiB`, `survivors=0 B`, `startup=4201.2 ms`, `shutdown=117.2 ms`; **VLC 3.7.2**: **`total_alloc` `42.24 → 39.15 MiB` (-3.09 MiB, -7.3%; -96.9% vs `0.22.17+156` `1,277.5 MiB`!)**, `peak_live=2.59 MiB` (-97.1% vs `0.22.18+157`), `idle_mib=292.5 MiB`, `survivors=0 B`, `startup=5334.8 ms`, `shutdown=122.7 ms`.

**2026-12-25 · M07.5 / AET-206 zero-copy `settings_provider` & fixed-buffer `directory_boot` (`0.00 MiB` `>= 1 MiB` heap!) · 0.23.22+180.** Eliminated the last two `>= 1 MiB` heap hotspots affecting every app: (1) switched `system_profile::settings_provider` (`src/core/app/activity/system_profile.rs:564`) from `Vec::with_capacity` + `read_to_end` (`2.98 MiB`, 100% of `1M..4M`) to `ReadOnlyMap` with stable-length check; (2) replaced `23` growing `Vec::new()` + `read_to_end` scans (`2.84 MiB`) in `binder_grants::directory_boot` (`src/core/app/activity/binder_grants.rs`) with streaming `file_contains` over a single `[0u8; 16384]` stack buffer carrying `needle.len() - 1` boundary bytes (plus `file_contains_detects_key_across_chunk_boundary`). GitNexus `detect_changes`: `low` (`0` affected processes). Verified: `run-20261225-164350.2noN2Qr5` (**1283/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether`, `aether-dashboard`, and `profile-build` all `0.23.22 (build 180)`). `alloc-profile` (`run-20261225-164729.76vwNJtN`, `target/profile/aet206-02322/bundle.json`): **`1M..4M` and `4M..16M` are now `0.00 MiB (0x)` on both VLC and Uptodown** (`settings_provider` and `directory_boot` completely gone, `survivors = 0 B`): **VLC 3.7.2** vs `0.23.16+174` — **`peak_live_bytes` `4.34 → 2.59 MiB` (-40.3%; -97.1% vs `0.22.18+157` `89.18 MiB`!)**, session `idle_mib` `338.9 → 294.6 MiB` (-13.1%), `startup=5473.6 ms`, `shutdown=106.9 ms` (`total_alloc` `37.07 → 42.24 MiB`, `188K → 296K` tiny allocs — check `Permissions::clone` / `neighbor` count); **Uptodown** vs `0.23.20+178` — **`total_alloc` `104.31 → 101.97 MiB` (-2.2%; -87.5% vs `0.22.17+156` `817.5 MiB`!)**, **`peak_live_bytes` `4.37 → 3.95 MiB` (-9.6%; -77.4% vs `0.23.17+175` `17.51 MiB`!)**, `startup=4855.5 ms`, `shutdown=129.8 ms`.

**2026-12-25 · M07.5 / AET-205 `IPackageInstallerSession.write(fd)` · 0.23.21+179.** Implemented incoming FD streaming for `IPackageInstallerSession.write(name, offsetBytes, lengthBytes, ParcelFileDescriptor)` without widening general `parcel.shared` admission: added default `Service::answer_with_file` (`src/subsystems/android/binder/host_service.rs`, forwarding only `call.parcel.shared.then(|| call.parcel.file.as_deref()).flatten()`), narrowed request-side `allows_shared_request` (`src/subsystems/android/binder/domain.rs`) to allow `parcel.shared` solely for synchronous `is_session_write(node, code)` targeting `FixturePrincipal::HostedActivity(_)` (negative controls for `ONE_WAY`, wrong node, wrong code, and `SystemServer`), and replaced the `unanswered` stub in `src/subsystems/android/activity/authority/package_installer.rs` with 64 KiB streaming copy enforcing `MAX_SPLIT_BYTES`, overflow checks, directory rejection, seal/commit checks, and `MAX_SPLITS`. Added `session_write_fd_copies_regular_file_and_enforces_limits_and_seal` and updated `tasks/205-instalacao-por-terceiros.md`. GitNexus `detect_changes`: `low` (`0` affected processes). Verified: `run-20261225-164025.aMNNXLR6` (**1282/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.21 (build 179)`).

**2026-12-25 · M07.5 / AET-206 immutable `OnceLock` caches for `platform_rules`, `resolve_optional_libraries_cached` & `neighbors::permissions` · 0.23.20+178.** Cached strictly immutable platform data identified by `aet206-02319`: added `#[derive(Clone)]` on `system_config::Collector` (`src/subsystems/android/package/system_config.rs`) and `permissions::{AppState, Permissions}` (`src/subsystems/android/permissions/mod.rs`), cached `RULES_NORMAL`/`RULES_LOW_RAM` in `system_profile::platform_rules` and `(provided, rules)` (including `check_library_config` and `role_apex::documents`) in `system_profile::resolve_optional_libraries_cached` (`src/core/app/activity/system_profile.rs`), and cached `BASE: Permissions` + `SPLITS` in `neighbors::permissions` (`src/core/app/activity/visual/neighbors.rs`). Mutable neighbor state (`state_of_another` / `Decisions`) stays uncached and fresh. GitNexus `detect_changes`: `critical` (`Collector`/`Permissions` foundational, `3` symbols, `643` transitive callers). Verified: `run-20261225-163141.vV5UoyWb` (**1281/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether`, `aether-dashboard`, and `profile-build` all `0.23.20 (build 178)`). `alloc-profile` **Uptodown** (`run-20261225-163732.BxroUIHe`, `target/profile/aet206-02320/bundle.json`) vs `0.23.19+177` (identical `56× + 28× = 84×` `read_versioned_object` neighbor workload): **`total_alloc` `145.30 → 104.31 MiB` (-40.99 MiB, -28.2%; -87.2% vs `0.22.17+156` `817.5 MiB`!)**, **`total_alloc_count` `1,070,021 → 621,360` (-41.9%)**, **`peak_live_bytes` `4.37 MiB`**, `survivors = 0 B`, `peak_mib` `455.1 → 441.2 MiB`, `idle_mib` `307.0 → 295.9 MiB` (`verified_xml` `4.88 MiB`, `permission_decl::definitions` `2.19 MiB`, and `check_library_config` `0.50 MiB` completely eliminated; `startup=8655.5 ms` reflects external host load — re-measure `T0→T8` on idle host).

**2026-12-25 · M07.5 / AET-206 zero-copy `STORED` `resources.arsc` & single-copy `ZipArchive::peek` · 0.23.19+177.** Eliminated the double heap copy on `STORED` entries in `src/shared/codecs/zip/directory.rs` (extracted `peek_location`, dropped `.into_owned()` clone on `Stored` while preserving CRC-32 check, and added `peek_stored_span`) and switched `unverified_manifest_for_providers` / `resolve_manifest_components` (`src/subsystems/android/package/inspection.rs`) to `with_peeked_entry` over `ReadOnlyMap` (all `38/38` `target/compat` APKs store `resources.arsc` uncompressed; deflated entries fall back to `peek`). Added `peek_stored_span_and_peek_match_for_stored_entry` (`src/shared/codecs/zip/mod.rs`). GitNexus `detect_changes`: `low` (`2` symbols, `0` affected processes). Verified: `run-20261225-162349.AgIY86pz` (**1281/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.19 (build 177)`). `alloc-profile` **Uptodown** (`run-20261225-162848.9kM0jKFS`, `target/profile/aet206-02319/bundle.json`) vs `0.23.17+175`: **`37.6 MiB` `ZipArchive::peek` (`resources.arsc`) completely eliminated** (`4M..16M` **`26.26 → 0.00 MiB`**, `1M..4M` **`14.32 → 2.98 MiB` (-79.2%)**), **`peak_live_bytes` `17.51 → 4.37 MiB` (-75.0%)**, session `peak_mib` `524.4 → 455.1 MiB` (-13.2%), `idle_mib` `394.3 → 307.0 MiB` (-22.2%), `survivors = 0 B`. Note: `total_alloc` read `145.30 MiB` (vs `113.63 MiB` in `02317`) because this longer `11.71 s` run executed `4×` more neighbor/platform lookups (`read_versioned_object` `14× → 84×`, `7.32 MiB`; `system_profile::verified_xml` `18× → 104×`, `4.88 MiB`; `permission_decl::definitions` `10× → 40×`, `2.19 MiB`), exposing repeated uncached platform/store reads in `neighbors` as the next hotspot. Pruned 4 unreferenced old `activity-*` dirs and regenerable `target/debug/incremental` (`2.5 → 7.4 GiB` free).

**2026-12-25 · M07.5 ES File Explorer close hang fix (`Queue::release_queued`), `manifest.rs` ref test & `shareable_refusal` diagnostic · 0.23.18+176.** Fixed the 12 s close timeout (`exit=3` / `presentation failed or revoked at 1932` in `activity-8b156bc6f1cc8e4b59eca1b6f8dbacfd`) caused by `ready_to_finish()` requiring `frames.is_empty()` while `present_next` continued latching queued base frames (`queued=3`, presenting `620 → 1007`) after `CLOSE`: added `Queue::release_queued` and `released_closing: Option<i64>` in `src/subsystems/android/display/surface_flinger/presentation.rs` to return queued unoffered frames (`release` + `stats`) without marking the layer withdrawn (`draws_while(false)` stays `true`, frame monotonicity preserved), and blocked new base offers once `queue.closing` is set. Also added `has_provider_references_ignores_service_and_metadata_refs` in `src/subsystems/android/package/manifest.rs` and static `Descriptors::shareable_refusal` labeling in `src/subsystems/linux/descriptors/mod.rs` + `src/subsystems/linux/binder.rs:621` (refusal log only, zero policy change) to identify `code=23 fd=146` on the next interactive `APP` tab run. GitNexus `detect_changes`: `critical` (`Queue`/`SurfaceFlinger`/`Descriptors`, `6` symbols, `643` transitive callers). Verified: `run-20261225-161110.kIgxJOXX` (**1280/0/20** `--lib --features keystore`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.18 (build 176)`), plus `target/release/aether-audit-176` (`run-20261225-161705.DdtNp3hK`). Live **ES File Explorer** (`run-20261225-162025.siS9vCwF`, `activity-1197a3ecf3ee91ddee69092c3ca90b87`, lab dir removed): hit `script failure=focus step=3` because `Desert Cleaner` was frontmost, and **immediately closed cleanly** (`close sent` → `released closing layer=4 frame=81/82/83/85/86` → `displayed=81` → **`revoked`**, `rc=0`, no 12 s timeout, no `supervision.stderr`).

**2026-12-25 · M07.5 / AET-206 zero-copy `!has_runtime` neighbor map & lazy `resources.arsc` · 0.23.17+175.** Two structural reductions targeting the remaining **Uptodown** hotspots from `aet206-02316`: (1) added `has_provider_references()` (`src/subsystems/android/package/manifest.rs`), `unverified_manifest_for_providers()`, and `resolve_manifest_components()` (`src/subsystems/android/package/inspection.rs`), updating `neighbors::Shared::owner_of` to resolve `resources.arsc` only when a `<provider>` carries resource references in `android:authorities` or `android:enabled` (deferring full component resolution to `Shared::app` on demand for the single selected neighbor); (2) added `container::stored_mapped_with_digest` (`src/core/app/activity/visual/container.rs`, reusing `base_mapped_with_digest`) and switched `neighbors.rs` `!has_runtime` lookup from `stored_with_digest` to `ReadOnlyMap`. GitNexus `detect_changes`: `critical` (`Shared`/`ServiceDeclaration` foundational, `4` symbols, `642` transitive callers). Verified: `run-20261225-155500.zhTlzpdB` (**1278/0/20** `--lib`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.17 (build 175)`). `alloc-profile` (`run-20261225-155920.BDKjZwnY`, `target/profile/aet206-02317/bundle.json`) vs `0.23.16+174`: **Uptodown** total Rust alloc **`121.10 → 113.63 MiB` (-6.2%; -86.1% vs `0.22.17+156`!)**, completely eliminating the `7.61 MiB` `private_files::read_versioned_object` stack (remaining `3.6–7.7 MiB` in `directory.rs:189` corresponds to neighbors whose `<provider>` declarations legitimately contain resource references). Note: `CLI phys_footprint` snapshot in `0.23.17+175` (`48.0 MiB`) reflects uncompressed pages under `Normal` pressure vs `Warning` compression in `0.23.16+174`; `T0→T8` remains pending idle-host re-measurement.

**2026-12-25 · M07.5 / AET-206 streaming `<= 64 KiB` central directory scan in `ZipArchive::peek` · 0.23.16+174.** Replaced the full central directory allocation (`read(start.into(), size as usize)`) in `src/shared/codecs/zip/directory.rs::ZipArchive::peek` with a fixed `<= 64 KiB` sliding window over `file.read_exact_at` (eliminating multi-megabyte heap allocations on every neighbor manifest lookup). Added `peek_streams_central_directory_across_64k_window` (`> 128 KiB` central directory) in `src/shared/codecs/zip/mod.rs`. GitNexus `detect_changes`: `low` (`3` symbols, `0` affected processes). Verified: `run-20261225-154315.JdFDxsL5` (**1278/0/20** `--lib`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.16 (build 174)`). `alloc-profile` (`run-20261225-154600.gAf1S51i`, `target/profile/aet206-02316/bundle.json`) vs `0.23.15+173` (`aet206-02315`): **VLC 3.7.2** total Rust alloc **`89.20 → 37.07 MiB` (-58.4%; -97.1% vs `0.22.17+156`!)**, `293,955 → 188,030` allocs, peak live heap **`17.37 → 4.34 MiB` (-75.0%; -95.1% vs `157`!)**, CLI `phys_footprint_peak` **`41.4 → 10.4 MiB` (-74.9%; -92.6% vs `157`!)**, CLI idle **`41.3 → 6.8 MiB` (-83.5%)**; **Uptodown** total Rust alloc **`196.52 → 121.10 MiB` (-38.4%; -60.7% vs `157`!)**, `1,082,872 → 519,356` allocs, peak live `17.34 → 16.96 MiB`, CLI idle **`38.3 → 10.5 MiB` (-72.6%)** (remaining `3.6–7.7 MiB` in `directory.rs:189` is `resources.arsc` payload read in `inspection.rs:163`). Note: wall-clock `T0→T8` in `run-20261225-155000.Vbi4Uf7V` (`VLC 7232.7 ms`, `Uptodown 5972.4 ms`) is **not** comparable to idle `0.23.15+173` due to active host load (`load avg 3.99–5.08`, Steam game/WindowServer/Firefox/Antigravity active during measurement); re-measure `T0→T8` on an idle host.

**2026-12-25 · M07.5 unlocked visual & profiling verification (`ES File Explorer`, `F-Droid 2.0.3`, `AET-199`, `AET-206`) · 0.23.15+173.** With screen unlocked (`UNLOCKED`), verified four pending visual/measurement suites on `b01e4b54` (`0.23.15+173`; doc-only update, no version bump per ADR 078): (1) **ES File Explorer 4.4.2.2.1** (`target/release/aether-audit-172`, `run-20261225-144026.X9JWh9Vf`, `activity-8b156bc6f1cc8e4b59eca1b6f8dbacfd`): **`script complete steps=26 at_ms=21311`** (`input_ms p50=93.7 ms / p95=190.7 ms`), `0-15-apps.png` shows `APP` with extracted APK icon (`35.15 MB`), `0-20-cleaner.png` scans `/storage/emulated/0/lost+found` and detects `Download: 13.00 B` (`hello.txt`), `0-25-resized.png` renders `Home` at `600×900`; zero `com.hjq.toast` crash, zero `dup` pending syscall, zero `dialog policy change`, zero `unknown`/`unanswered`, zero `FATAL EXCEPTION`/`SIGABRT` (non-fatal residuals: `binder: refused descriptor code=23 ... fd=146` caught by `ExifInterface`, and `exit=3` on close `unexpected end of file; o app saiu com a janela aberta`); (2) **F-Droid 2.0.3 visual** (`run-20261225-144141.QIlWk1qA`, `activity-75737ce45fb1baf3c5ae6691981de3b7`): **`1,304` Metal frames**, zero `unknown`/`unanswered`, zero `FATAL`/`SIGABRT`/`BadParcelable`, committing `2112/5169` entries during `--hold 25`; (3) **`AET-199` Fossify Notes** (`run-20261225-144256.cEIteo92` / `activity-85f520396515f0f16e94f79676bea5de` and `run-20261225-144408.YxoYxtUH` / `activity-e4e010a3a03ea6e2383e7edc214cf428`): overflow menu opened at `600×1334` (`0-5-menu-normal.png`), clipped cleanly at `600×400` (`0-13-menu-short.png`), entered native fullscreen (`points=2048x1286`) and exited (`points=300x240`) with menu open (`exit=0`, `complete=true`, `fatal: []`, `refused: []`, `input_ms p50=75.8 ms / p95=99.1 ms`); (4) **`AET-206` uninstrumented `--bench --json` & `alloc-profile`** (`run-20261225-144457.CaZWsx2C`, `PressureLevel::Normal`, `run-20261225-144709.ZyB2Azah`, `run-20261225-144828.xbWGu7ko`, `target/profile/aet206-02315/bundle.json`): vs `0.22.18+157` (`aet206-02218b`), `T0→T8` **Notes** `2241.2 → 2075.3 ms` (**-7.4%**), **Math** `2302.9 → 2086.0 ms` (**-9.4%**), **Counter** `2080.8 → 2214.8 ms`, **Material Files** `3962.9 → 3077.9 ms` (**-22.3%**), **Uptodown** `3680.2 → 3354.6 ms` (**-8.8%**), **VLC 3.7.2** `5231.7 → 4956.7 ms` (**-5.3%**); Rust heap total alloc / peak live: **Counter** `33.56 → 28.13 MiB` (**-16.2%**) / `4.26 → 4.26 MiB`; **VLC** `229.49 → 89.20 MiB` (**-61.1%**, `573,597 → 293,955` allocs) / peak live **`89.18 → 17.37 MiB` (-80.5%)** / CLI `phys_footprint_peak` **`139.6 → 41.4 MiB` (-70.3%)**; **Uptodown** `308.20 → 196.52 MiB` (**-36.2%**, `1.89M → 1.08M` allocs) / peak live `17.96 → 17.34 MiB` (`survivor_total_bytes=0` on VLC and Uptodown). Top remaining hotspot: `ZipArchive::apk_sig_block_from_file` (`5.6–7.7 MiB` reads in `directory.rs:154`).

**2026-12-25 · M07.5 `INotificationManager` `143/144/145` (`getAppActiveNotifications` & notification delegates) · 0.23.15+173.** Implemented Android 15 r1 `INotificationManager` codes `143` (`getAppActiveNotifications(String, int) -> ParceledListSlice`, returning an empty `ParceledListSlice` consistent with `ACTIVE` `64` and checking `callingPkg == package` and `userId == 0`), `144` (`setNotificationDelegate(String, String) -> void`, accepting `null` to clear and refusing non-null cross-package delegation with `EX_SECURITY`), and `145` (`getNotificationDelegate(String) -> String`, returning `null`) in `src/subsystems/android/facades/channels.rs` (signatures verified via `dexdump` on pinned `framework.jar`). Added positive and negative unit tests in `src/subsystems/android/facades/tests.rs` (`app_active_notifications_and_notification_delegates_match_r1_contracts`). GitNexus `detect_changes`: `low` (`2` symbols, `0` affected processes). Verified: `run-20261225-141645.2CEsbweX` (**1277/0/20** `--lib`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.15 (build 173)`). Headless **F-Droid 2.0.3** (`run-20261225-141858.oIvkqsQN`, `activity-138ecbd246f09db03a58b08e03ec76cb`, lab dir removed): **`unknown node=4294967306` eliminated** (zero `unknown`/`unanswered` across `authority.stderr`), full `5169/5169` index committed (`RepoUpdateWorker` `SUCCESS`), icon HTTPS fetches started, zero `FATAL`/`SIGABRT`/`BadParcelable` (the 100 s harness timeout occurred only because `CGSSessionScreenIsLocked=true` kept `presented=0`, so the `--hold 25` timer never armed). Also synced stale Phase 3 checkboxes in `tasks/205-instalacao-por-terceiros.md`.

**2026-12-25 · M07.5 inert `TYPE_APPLICATION` toast windows, read-only export `dup`, `session_meeting` flake fix, live `DynamiteModule` & F-Droid `5169/5169` · 0.23.14+172.** Four verified items on `marco/m07.5`: (1) **Inert `TYPE_APPLICATION` windows** (`src/subsystems/android/display/window_session/{dialog.rs,window_session.rs}`): interactive ES File Explorer battery (`run-20261225-135920.gOsNZJSb`, `activity-390271ec3fa9246fbdf30f7f16385485`) hit `UnsupportedOperationException` in `com.hjq.toast.CustomToast.show` (`type=2`, `size=-2x-2`, `gravity=0x50`, `flags=0x1000098` = `HARDWARE_ACCELERATED | KEEP_SCREEN_ON | NOT_TOUCHABLE | NOT_FOCUSABLE`, `format=-3`, `dim=1`, `surface_insets={60,60,60,60}`). Added `dialog::is_inert_app` (using `gravity_axis`, `overlay: Some(...)` so it never steals focus/touch, `leaving` guarded so `INERT` is never stripped on `Relayout`, `subwindow_overlay` separated from `is_overlay`, and `FLAG_SECURE`/`FLAG_BLUR_BEHIND`/`FLAG_NOT_TOUCH_MODAL`/`FLAG_WATCH_OUTSIDE_TOUCH` still refused), plus `inert_application_toast_window_places_with_gravity_without_stealing_focus`; (2) **Read-only regular export `dup`/`F_DUPFD_CLOEXEC`** (`src/subsystems/linux/descriptors/protected.rs`): ES File Explorer (`run-20261225-140629.e4l6YCqv`, `activity-012c497905a40e365db3e56d7eca8d96`) browsed `/storage/emulated/0` (`Android`, `Download`, `backups`, `221.18 GB / 228.27 GB`), opened a panel/menu, and hit `syscall pendente nr=25 args=[91, 406, ...]: dup fora do cadastro privado` inside `PackageManager.getPackageArchiveInfo`. Allowed `duplicate()` on immutable read-only regular exports (`private_mode.is_none() && sealed.is_none() && status_flags & (3 | O_PATH | O_DIRECTORY) == 0 && m.is_file()`), refusing `O_RDWR`, `O_PATH`, directories, and non-record `private_mode` files, plus `dup_allows_readonly_regular_export_only`; (3) **`session_meeting.rs:144` flake fix**: added `libc::shutdown(fd, SHUT_RDWR)` before `libc::close` so a sibling thread's transient `fork()` cannot keep the dead listener accepting; (4) **Live proofs**: **AET-187 `DynamiteModule`** in isolated lab `HOME` with ADR 104 opt-in (`0.23.13+171`, `run-20261225-135539.lmu9dGCa`, `activity-a4ea3e741a7ba83b34c69234fec62abb`; personal `HOME` untouched at `desativado (padrão)`): `IDynamiteLoader` loaded from `com.google.android.gms/base.apk`, resolved `measurement.dynamite:186` and `providerinstaller.dynamite:1`, cached `DynamiteContext` and `ClassLoader: 33052283` for `com.uptodown` (`first_frame_ms=185.21 ms`, `147` Metal frames, zero I/O/unknown/fatal errors, `rc=0`); **AET-205 F-Droid 2.0.3** headless (`run-20261225-141325.VBzVrOtT`, `activity-a0b4f851c7f59ef7a67c9ba741d1d670`): zero `node=12` unknowns (`code=103`/`144` answered), downloaded full `79.5 MB` `https://f-droid.org/repo/index-v2.json` in `2.6 s`, committed **`5169/5169`** apps (`RepoUpdateWorker` `SUCCESS`), began fetching app icons over HTTPS, zero `FATAL`/`SIGABRT`/`BadParcelable` (logged remaining `unknown node=4294967306 code=143` = `INotificationManager.getAppActiveNotifications`). Verified: `run-20261225-140242.xBE5fVMs`, `run-20261225-140908.ySc7SU93`, `run-20261225-141215.XxhLdc7R` (**1276/0/20** `--lib`, **55/0/3** dashboard, `cargo check --no-default-features`, clean `aether` and `aether-dashboard` both `0.23.14 (build 172)`). Re-running scripted ES File Explorer (`aether-audit-172`) waits for screen unlock (`screen_locked=1` in `activity-2a0c400186e3e0e369cb787fa0a515a3`). Pruned 9 unreferenced `activity-*` dirs (`7.9 GiB` free).

**2026-12-25 · M07.5 / AET-187 neighbor `base.apk` `code_path` fix + `IPackageManager.getPermissionControllerPackageName` (`144`) · 0.23.13+171.** Two structural fixes on `marco/m07.5`: (1) live isolated lab proof of `com.uptodown` + `com.google.android.gms` (`run-20261225-134519.snxRo2ry`, `activity-fb9caeb48f419bc63994262e2656888f`) exposed why `0.23.4+162`'s neighbor `base.apk` export failed (`open_visible_neighbor_code` in `src/core/app/activity/visual/neighbors.rs` recomputed `app_info::code_path` from SHA-256 instead of reusing `recorded(other)?.package.code_path` salted by `packages.xml`, left the FD at EOF after `sha256_stream_hex`, and swallowed `Err`). Extracted shared `neighbor_code_dir` (reused by both `open_visible_neighbor_code` and `installed()`), rewound the FD to offset `0`, and logged `CodeServer::serve` errors; (2) implemented Android 15 r1 `IPackageManager.getPermissionControllerPackageName` (`code=144`, `()Ljava/lang/String;`, verified via `dexdump` on pinned `framework.jar`) in `src/subsystems/android/package/authority.rs` (`ANSWERED` `23 → 24`) and `src/core/app/activity/system_profile.rs` (`SystemPackages.permission_controller = "com.android.permissioncontroller"`, already in `SYSTEM_PACKAGE_NAMES`, refusing with `EX_UNSUPPORTED_OPERATION` when absent). Added `get_permission_controller_package_name_follows_system_inventory`. Verified: `run-20261225-134923.ZUdvQMyn` (**1274/0/20** `--lib`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.13 (build 171)`). Live isolated **Uptodown + microG** lab (`activity-2395a0950ed67eaa6920287ef303fe5f`, ADR 104 `desativado (padrão)`, `23` Metal frames, `exit 0`): **`Failed to open APK`: `3 → 0`**, **`failed to add asset path`: `3 → 0`**, **`Failure retrieving resources for com.google.android.gms`: `1 → 0`**, zero `neighbors:` errors, zero `node=12 code=144` unknowns (`DynamiteModule: Invalid GmsCore APK` remains expected with ADR 104 off; `unknown node=4294967306 code=143/144/145` is a separate facade node, not `package`). GitNexus `detect_changes`: `critical` (`PackageAuthority` foundational, `3` symbols, `643` transitive callers).

**2026-12-25 · M07.5 / AET-206 zero-copy `ReadOnlyMap` in `probe` & `inspect` · 0.23.12+170.** Extracted `with_apk_bytes` and `inspect_file` in `src/core/app/doctor.rs` (`ReadOnlyMap` for regular files `0 < len <= MAX_APK_SIZE`, checking `metadata().len()` unchanged before/after, preserving `RULES.md` layering) and migrated both `src/core/app/probe.rs::probe_apk` and `src/interfaces/cli/inspect.rs::run` to reuse it (removing duplicate heap reads). Verified: `run-20261225-133837.hjXZztks` (**1273/0/20** `--lib`, **55/0/3** dashboard, `cargo check --no-default-features`, `aether` and `aether-dashboard` both `0.23.12 (build 170)`). `/usr/bin/time -l` `peak memory footprint` for `aether inspect` vs `0.23.11+169` baseline (`run-20261225-133756.DTd6Wqu4`): **VLC 3.7.2** (`47 MiB` APK) **`52.14 → 3.17 MiB`** (`54,673,912 → 3,326,432` B, **-93.9%**, `1.03 → 1.38 s`); **microG GmsCore** (`103.6 MiB` APK) **`109.42 → 4.42 MiB`** (`114,737,704 → 4,637,176` B, **-96.0%**, `2.29 → 2.91 s`); clean file-backed RSS remains reclaimable under pressure. GitNexus `detect_changes`: `low` (`1` symbol, `0` affected processes).

**2026-12-25 · M07.5 `OP_SWAP` `REPLY_LIMIT` + `Relayout` `window_global` (ES File Explorer home screen live!) · 0.23.11+169.** Fixed two structural bugs uncovered by live ES File Explorer (`com.estrongs.android.pop`, `targetSdk=30`): (1) `tests/fixtures/egl_probe/wire.h` raised `REPLY_LIMIT` from `64 << 20` to `(64 << 20) + 4` so a `SURFACE_LIMIT` (`4096×4096` RGBA8) frame plus its 4-byte `EGLint` status word fits (fixing `ANGLE: rejected request 9, EGL 0x3000` → `EGL_CONTEXT_LOST`), guarded `image_read` in `tests/differential/host/angle_display.c:783` with `REPLY_LIMIT - 4`, fixed `gles_stream.c:47` to `posix_spawn_file_actions_addchdir_np` for `MACOSX_DEPLOYMENT_TARGET=14.0`, added a `4096×4096` `eglSwapBuffers` test in `tests/differential/host/gles_stream.c`, rebuilt `essentials/graphics/{angle_display,libGLES.so}`, and pinned `libGLES.so` (`8a320df05c91e6d1de7ccb04e2200ba7330b76856436ec617c8b2d5443ba5412`, `f6e0 127e0 20000 24000`) in `src/subsystems/linux/arch/aarch64_darwin/art-images.tsv` (keeping prior row) and `tests/differential/m03.rs:3115`; (2) `src/subsystems/android/display/window_session.rs` now passes `window_global` (task bounds, preserving `layout.global.seq`, `activity_type`, `max_bounds = 4096×4096`, `process.layout.global`, and ADR 108) as `configurations[0]` in `Relayout`, preventing apps that copy `Application` `Configuration` into `Activity` `Resources` (e.g. `ESResources.updateConfiguration`) from hitting `ViewRootImpl.relayoutWindow`'s `diff == 0` `relayoutAsync` path and resizing `BLASTBufferQueue` to `4096×4096` (`3 × 64 MiB`, rejected by `SurfaceFlinger` with `PermissionDenied` → `dequeueBuffer -110`). Added refusal diagnostics in `presentation.rs:510` and `window_session.rs:1598` (`dialog policy change`), plus unit test `relayout_reports_task_bounds_as_merged_global_config`. Verified: `run-20261225-122448.KVmqUzTq` (`gles_stream` 4/4 incl. `4096×4096`, `11` cached programs, `aether-dashboard 0.23.11 (build 169)`), `run-20261225-133004.h5IhbOGe` (**1272/0/20** existing `--lib`), `run-20261225-133627.4yn9kgJB` (**1/0** new test → **1273/0/20** `--lib`), `run-20261225-133313.IcdC8Kzg` (**55/0/3** dashboard, `cargo check --no-default-features`, `aether 0.23.11 (build 169)`). GitNexus `detect_changes`: `low` (`3` symbols, `0` affected processes). Live **ES File Explorer**: `run-20261225-132400.22g3zWdT` (`activity-71e9d7efe66a5bc76feb8d5142d432ee`, `298` Metal frames at `600×1334`, `mean_map_ms=0.060 ms`, `ANGLE: linked 12 programs in 27 ms`, zero `4096×4096`/fatal/`SIGABRT`, `exit 0`) and visual capture `activity-53fce939f6ee764a08e69e036ddc7848` (full `Home` screen, categories, cards, tools grid). Smoke test `run-20261225-133408.vGOVBC9h`: **VLC** (`presented=4`) and **Fossify Notes** (`presented=21`), zero fatal/reject/4096 errors, `exit 0`. Disk recovered `1.1 → 11 GiB` free by removing 142 stale `>30m` dirs in `target/debug/build/aether/`. Note: one transient dialog (`FileExplorerActivity#3` → `dialog policy change` in `run-20261225-131526.neS4SzxN`) did not recur in `132400` or visual capture; keep under observation during full ES File Explorer battery.

**2026-12-25 · M07.5 `fsync`/`fdatasync` on owned app `cache/` directory · 0.23.10+168.** Extended `Descriptors::sync_private_file` (`src/subsystems/linux/descriptors/private_directory.rs`) with `owned_cache_dir(uid, resource)` so `fsync`/`fdatasync` (nr `82|83`) succeeds on an app's own pinned `cache/` directory (`uid >= 10000`, `owner == Some((uid, uid + 10000))`, `system_mode == Some(0o42771)`), preserving refusal of `/data/system`, foreign owners, missing `0o42771`, and non-app UIDs. Added `fsync_allows_owned_app_cache_directory_only`. Verified: `run-20261225-121623.0cMI6Dq4` (**1272/0/20** `--lib`, **28/0/3** + **27/0/0** = **55/0/3** dashboard, `aether` and `aether-dashboard` both `0.23.10 (build 168)`). GitNexus `detect_changes`: `low` (`1` symbol, `0` affected processes). Live **ES File Explorer** (`com.estrongs.android.pop`, `activity-518f98e6c3dfcd5a0b769c0b5f48c5a1`): `fsync count: 0` (passed `cache/` `fsync`), rendered 3 `600×1334` frames of `FileExplorerActivity`, and exposed the next structural graphics bug: `graphics-allocator` allocated `4096×4096` RGBA (`67,108,864` B) followed by `ANGLE: rejected request 9, EGL 0x3000` (`OP_SWAP` hitting `angle_display.c` reply/buffer checks) → `EGL: provider lost` → `RenderThread` `SIGABRT` (`EGL_CONTEXT_LOST`).

**2026-12-25 · M07.5 / AET-154 VLC 3.7.2 reaches `Perfect` (M08 limits) · 0.23.9+167.** Completed the final pending item of the 8-item QuickCore battery for `org.videolan.vlc` (`target/compat/org.videolan.vlc.apk`, `e748c3e0…`): `out-14b` (`run-20261225-111811.hPPZv7d6`, `--features "keystore counter-audit"`, disposable `HOME`) selected `Español` in `Set locale` (Launch 0: `activity-de14c396b74ce94aaf11225f05bdab82`, `complete: true`, `exit: 0`) and reopened directly into Spanish UI (`activity-c0f416f8fc74274cd5356d06a1de91fd`, `1-2-01-reopen-es.png`: `PREFERENCIAS`, `ACERCA DE`, `Flujos`, `Nuevo flujo`, `Vídeo`, `Audio`, `Explorar`, `Listas de re...`, `Más`; `fatal: []`, `exit: 0`, `complete: true`). Combined with `out-02-165` (`BadParcelable=0`), `out-05` (reopen, `600×900`, native fullscreen tablet rail, `blur`), `out-06b` (MP3 embedded art), `out-07` (MKV 68 frames in 2.5 s, controls, seek `0:14/1:18`), `out-08` (menu, `Browse`, accented `vídeo` + `Cmd+A/C/Delete/V` sha256 identical, scrolled `Settings`), `out-11` (dialogs), `out-12` (`Black theme` persisted), and `0.23.8+166` `--bench --json` (`startup=5432.1 ms`, `shutdown=97.8 ms`), VLC 3.7.2 is now classified **`Perfect` with documented M08 limits** (audio output `AET-173` and caught `ThumbnailUtils.createVideoThumbnail` `NumberFormatException` `AET-153`), per maintainer's 23/12/2026 decision. Also logged: `bind:5353` mDNS refused cleanly.

**2026-12-25 · M07.5 / AET-206 zero-copy `ReadOnlyMap` in `doctor::check` · 0.23.9+167.** Removed the `--features keystore` gate on `ReadOnlyMap` (`src/platforms/macos/memory/file.rs`), made `ApkError::new` `pub(crate)` (`src/subsystems/android/package/mod.rs`) to preserve `RULES.md` layering, and switched `src/core/app/doctor.rs::check` from `package::read_file` to `ReadOnlyMap` (regular files `0 < len <= MAX_APK_SIZE`, checking `metadata().len()` unchanged before/after; falling back to `read_file` for non-regular paths). Verified: `run-20261225-110812.AT9mxrbG` (`cargo check --no-default-features`, **1271/0/20** `--lib`, **55/0/3** dashboard, `aether` and `aether-dashboard` both `0.23.9 (build 167)`). `/usr/bin/time -l` `peak memory footprint` dropped **-94.1%** on **VLC 3.7.2** (`47 MiB` APK: **`52.1 → 3.08 MiB`**, `3,228,152 B`, `0.67 s`, `resultado: indeterminado`) and **-95.9%** on **microG GmsCore** (`103.6 MiB` APK: **`109.4 → 4.47 MiB`**, `4,686,400 B`, `1.97 s`, `resultado: incompatível`); clean file-backed RSS remains reclaimable under memory pressure. GitNexus `detect_changes`: `risk_level: low` (`2` symbols, `0` affected processes). Also confirmed F-Droid `--hold 10` waited solely because its `permission prompt shown` modal sheet was awaiting human consent.

**2026-12-25 · M07.5 / AET-206 `O(1)` streaming ELF compatibility + `IPackageManager.getSystemAvailableFeatures` (`103`) · 0.23.8+166.** Two structural non-GUI deliverables on `marco/m07.5`: (1) `src/subsystems/execution/elf/{headers.rs,mod.rs}` adds `ScsScanner` and `LibraryCompatStream`, `src/subsystems/android/package/{inspection.rs,mod.rs}` switches to `inspect_with_arm64_native_compat_and_digest`, and `src/core/app/doctor.rs` consumes the streamed result — validating exact SHA-256, 4/16 KiB alignment, W^X, `PT_GNU_RELRO`, and `ShadowCallStack` opcodes (including opcodes split across chunk boundaries!) in a single pass without heap-allocating entire deflated `arm64-v8a` `.so` files (removing ~50 MiB of VLC and ~40 MiB of microG heap buffers; falls back to full read only if `e_phoff + e_phnum * 56 > 64 KiB`); (2) `src/subsystems/android/package/{authority.rs,parcel_info.rs,system_config.rs}` implements Android 15 r1 `IPackageManager.getSystemAvailableFeatures` (`code=103`) returning `ParceledListSlice<FeatureInfo>` strictly from the same `SystemFeatures` inventory queried by `hasSystemFeature` (`104`), refusing with `EX_UNSUPPORTED_OPERATION` when the inventory is absent. Added `streaming_compatibility_matches_full_and_catches_cross_chunk_scs` and `get_system_available_features_returns_exact_inventory_slice`. Verified: `run-20261225-105402.w7FvnUsl` (**1271/0/20** `--lib`, **55/0/3** dashboard, `aether` and `aether-dashboard` both `0.23.8 (build 166)`); `aether doctor` VLC (`run-20261225-105554.ltffCtnF`, `0.54 s`, `peak footprint=52.1 MiB` for 47 MiB APK / 43.75 MiB `libvlc.so`, all 4 `arm64-v8a` `.so` and 6 DEX verified) and microG (`1.80 s`, `peak=109.4 MiB` for 103.6 MiB APK); VLC `--bench --json` (`run-20261225-105613.gvQwEG6v`: `startup=5432.1 ms` vs `6489.6 ms` on `0.23.6+164` under `Normal` vs `Warning` pressure, `shutdown=97.8 ms`, `0` fatal/exception errors); live **F-Droid 2.0.3** (`run-20261225-105827.hORiPsWh`, `activity-aa4e112c1b4737d4aa74ea0e5dc93cc0`, cleaned lab dir): `code=103` answered cleanly (`authority.stderr` zero `unknown`/`unanswered`), `1451` Metal frames (`mean_map_ms=0.028 ms`), `FATAL=0`, `BadParcelable=0`, live index committing (`2297/5169` at 45 s harness cap). Note: `doctor::check` still calls `package::read_file(path)` instead of `ReadOnlyMap`, accounting for almost the entire remaining `52.1`/`109.4 MiB` footprint. Also still pending: F-Droid `--hold 10` exit investigation (why it stayed alive past 10 s), `code=144` (`getPermissionControllerPackageName`), VLC `Español` reopen confirmation, `ES File Explorer`, `Uptodown` `DynamiteModule`, and `M00`.

**2026-12-25 · M07.5 / AET-154 `Item::NoResults` wire fix & VLC 3.7.2 interactive battery · 0.23.7+165.** Fixed `BadParcelableException: Parcel data not fully consumed, unread size: 28` inside `IApplicationThread$Stub.onTransact(1136)` (`scheduleTransaction`) when returning from Settings without a `requestCode` (`grants.rs:296`): verified via `dexdump` on pinned `essentials/assets/assets-clock/framework.jar` that Android 15 r1 `ActivityResultItem.<init>(Parcel)` reads only `mActivityToken` and `createTypedArrayList(ResultInfo.CREATOR)`, with no trailing 28-byte `Token::Null` when the list count is `0`. Removed the stray `Token::Null.write` from `Item::NoResults` and moved the `mCallerToken` read into the `count == 1` branch in `src/subsystems/android/activity/transaction.rs`; added `empty_activity_result_item_omits_trailing_caller_token` in `transaction/tests.rs`. Verified: `run-20261225-092926.SxuYaXBT` (**1269/0/20** `--lib`, **55/0/3** dashboard, `aether` and `aether-dashboard` both `0.23.7 (build 165)`); VLC `out-02-165` (`run-20261225-093212.uFnetqmH`, `activity-748287c33fc6080370dda7253f1c925e`): **`BadParcelable=0`, `enforceNoDataAvail=0`, `unread size=0`**, `exit: 0`, `complete: true`, `fatal: []`. GitNexus `detect_changes`: `risk_level: low` (`2` symbols, `0` affected processes). Also ran the scripted **VLC 3.7.2** (`target/compat/org.videolan.vlc.apk`, `e748c3e0…`) battery via `app_flow.py` (`--features "keystore counter-audit"`, disposable `HOME`): `--bench --json` (`run-20261225-091348.PviLlc1s`: `startup=6.49 s`, `shutdown=138.7 ms`, `peak=577.2 MiB`, `idle=295.2 MiB`, `shared=37.2 MiB`, `8 procs`, `70 idle threads`, `Warning` pressure); onboarding/reopen/resize/fullscreen/blur/Settings/About (`out-05`, `activity-57f60d4842c27676447a5f11f3b32187` / `activity-24c7a12c08830f2b5360f5157994461f`, `fatal: []` on Launch 1); Audio embedded cover art (`out-06b`, `activity-2ed45dab81389705aca7fe3914af5a09`); live MKV playback (`out-07`, `activity-cf0cb3bb73c392dc31e3d5f1e129395c`, `68` frames in `2.5 s`, controls, seek drag to `0:14 / 1:18`, `fatal: []`); overflow menu, `Browse`, accented search `vídeo` + `Cmd+A/C/Delete/V` byte-identical (`sha256=f8df6573270b562c…`), and scrolled `Settings` (`out-08`, `activity-a43c52e5b557e7dc71e074cdffd44cc7`, `input_ms p50=80.2 ms`, `fatal: []`); `DayNight` and `Set locale` dialogs (`out-11`, `activity-02cbc157d2c24f05f147b3008bdec966`); `Black theme` persisted across reopen (`out-12`, `activity-4a1e53821d125d78f52612fc2775e364`, `fatal: []`); `Español` selected (`Restart VLC` shown in `out-13b`, `activity-a6a773f24c8acbf20f2ce6553dad98d8`), reopen pending user-idle window. Known M08 limits observed: audio output absent (`libaudioeffect_jni.so`/`libOpenSLES`) and caught `ThumbnailUtils.createVideoThumbnail` `NumberFormatException: s == null` during initial scan (`media.player` / `IMediaMetadataRetriever`; VLC `ThumbnailerWorker.cpp` generated `thumbnails/1.jpg` and `2.jpg`). Freed 56 unreferenced `activity-*` dirs + `target/debug/incremental` (`1.2 → 3.0 GiB` free).

**2026-12-25 · M07.5 `PrivateExtras` preserves allowed session `TYPE_BINDER` offsets · 0.23.6+164.** Fixed `BadParcelableException: Bitmap_createFromParcel unknown colortype: 0` / invalid `TYPE_BINDER` offset (`448`) when `ActivityAuthority` relays `Intent` extras carrying `PendingIntent` tokens into `SystemForegroundService` (used by `WorkManager` / F-Droid and other foreground-service apps): `src/subsystems/android/binder/wire.rs` adds `Reader::local_binders_in` (`kind == TYPE_BINDER && binder == cookie`); `src/subsystems/android/binder/bundle.rs` updates `PrivateExtras` (`body`, `local_binders`) and `write_with_objects(writer, objects, allow_node)` so null and authority-issued local binder tokens keep their offsets while foreign nodes, mismatched binder/cookie pairs, and `TYPE_FD` objects remain dropped; `src/subsystems/android/intent.rs` adds `Intent::write_with_objects`; and `src/subsystems/android/activity/authority/services.rs` passes `|node| self.senders.issued(node)` inside `send_arguments`. Added unit test `private_extras_preserves_only_allowed_local_binder_offsets`. Verified: `run-20261225-090525.mCQ67FHx` (**1268/0/20** `--lib`, `--release` build, `aether` and `aether-dashboard` both `0.23.6 (build 164)`); live isolated **F-Droid 2.0.3** run (`run-20261225-090955.SZx5dgeU`, `activity-a08893f9c53f9253439992d38c46a851`, unlocked screen): `Bitmap_createFromParcel=0`, `offset 448=0`, `BadParcelable=0`, `FATAL=0`, `SIGABRT=0`, **1149 Metal frames presented**, `WM-SystemFgDispatcher` started `SystemForegroundService`, permission prompt answered (`1 of 1`), and F-Droid downloaded and actively committed the live `https://f-droid.org/repo` index (`3766/5169` entries) before our run cancellation closed the window (`rc=3`, `closing presentation Kind(UnexpectedEof)`). GitNexus `detect_changes`: `8` changed symbols across `9` files (`risk_level: critical` due to foundational types `Intent`/`Reader`/`Services`/`ActivityAuthority`). Note: `android.permission` / `IPackageManager` codes `144` (`getPermissionControllerPackageName`) and `103` (`getSystemAvailableFeatures`) remain unknown in `activity-authority`, and a `ZipException: zip END header not found` appeared early at `09:09:59.202`.

**2026-12-25 · M07.5 / AET-205 `getPackageInstaller()` & `IPackageInstaller` routing fix · 0.23.5+163.** Fixed two routing bugs in `src/subsystems/android/activity/authority.rs` that prevented any app from reaching the existing `IPackageInstaller` host service: (1) `reply_flags` did not allow `PACKAGE_NODE` code `137` (`GET_PACKAGE_INSTALLER`), returning `UNKNOWN_TRANSACTION` (`-74`) and causing `ApplicationPackageManager.getPackageInstaller()` to return `null`; (2) `answer()` and `oneway()` checked `call.node >= FIRST_FACADE_NODE` (`1 << 32`) before `PackageInstaller::owns(call.node)` (`1 << 36`), routing `getMySessions` (`code=8`) and all `IPackageInstaller`/`Session` calls to `facades`. Added `get_package_installer_and_my_sessions_route_through_activity_authority` in `package_installer.rs`. Verified: `run-20261225-015901.kcoGkFe3` (**113/0/1** `activity::`; `aether` and `aether-dashboard` both `0.23.5 (build 163)`); live isolated **F-Droid** probe (`run-20261225-020011.HLaeG81J`, `activity-28e0d975156d87e1e11926227ce5b085`) eliminated both `NullPointerException: installer cannot be null` and `facades: unknown node=68719476736 code=8`, rendered **3 frames** (`visible package=org.fdroid.fdroid`, screen locked so Metal unverified), and surfaced the next generic blocker: `BadParcelableException: Bitmap_createFromParcel unknown colortype: 0` inside `androidx.work.impl.foreground.SystemForegroundService` (`ACTION_START_FOREGROUND`). Also mapped Android 15 `IPackageManager` codes via `dexdump`: `144 = getPermissionControllerPackageName`, `103 = getSystemAvailableFeatures`, `27 = resolveIntent`.

**2026-12-25 · M07.5 / AET-187 lazy read-only neighbor `base.apk` export · 0.23.4+162.** Implemented on-demand read-only export of verified visible neighbor `base.apk` files so `AssetManager` / `DynamiteModule` / `createPackageContext` can open another visible package's APK without exposing private `/data/data/<pkg>` directories or eagerly hashing unused APKs (preserving QGK): `src/core/app/activity/visual/neighbors.rs` adds `CodeServer`, `parse_neighbor_code_path` (strict `/data/app/~~<outer>/<pkg>-<inner>/base.apk` validation), and `open_visible_neighbor_code` (checks `package::sees` / callers, exact `code_path` derived from `other.digest`, `nlink == 1`, `O_RDONLY`, and streaming SHA-256 verification); `src/subsystems/linux/{descriptors/mod.rs,file_syscalls.rs,mod.rs}`, `tests/differential/m03.rs`, and `src/core/app/activity/app_worker.rs` wire `AETHER_APP_PACKAGES_FD` (mirroring `AETHER_APP_NETWORK_FD`) for both main workers and `Companions`, with local positive caching and a 64-entry negative cache. Verified: `run-20261225-015002.XTnAuQm5` (**1266/0/20** `--lib`, including `parse_neighbor_code_path_rejects_traversal_and_bad_shapes`, and **55/0/3** dashboard; `aether` and `aether-dashboard` both `0.23.4 (build 162)`). Isolated lab tests: `me.zhanghai.android.files` (`run-20261225-015211.Ht1VgKSJ`, `activity-f5e7303765d68abee5001c18e77e5227`) installed cleanly alongside `gms`/`vending` and did not trigger `DynamiteModule` during initial 14 s locked launch; `org.fdroid.fdroid` (`run-20261225-015252.fack7oRi`, `activity-b20ffda5dd8734b9efa94d377d285ded`) installed cleanly (`rc=0`) and surfaced its exact blocker: `NullPointerException: installer cannot be null` at `ApplicationPackageManager.getPackageInstaller` (`package` codes `103`, `137`, `144`, `27`). Also confirmed `0.23.3+161` `ReadOnlyMap` + `crossprofileapps` + `telephony.registry` on isolated `microG` `background-session --trace` (`run-20261225-014545.JDf2WXz1`, `activity-574dabc012466d4c83c2b1f30cf4c667`: zero `unknown`/`unanswered`/`CrossProfileApps` NPE/`FATAL`).

**2026-12-25 · M07.5 / AET-206 zero-copy APK map, stack digest buffer & neighbor reuse · 0.23.3+161.** Eliminated three measured allocation hotspots identified in `target/profile/aet206-02218b/bundle.json` (end-to-end `alloc-profile` re-measurement pending screen unlock): (1) `src/platforms/macos/memory/file.rs` adds `ReadOnlyMap` (`PROT_READ | MAP_PRIVATE`, unmaps on drop, keeps descriptor open) and `src/platforms/macos/private_files.rs` adds `map_versioned_object` (preserving `is_file`, `0o600`, `nlink == 1`, `uid`, `len > 0`, `same_version` checks), wired through `container.rs`, `visual.rs` (`ApkBytes`), and `regime.rs` (`impl Deref<Target = [u8]>`) so `base.apk` is mapped rather than copied into the Rust heap (removing the `103.6 MiB` microG, `47.6 MiB` VLC, and `15.1 MiB` Uptodown `read_versioned_object` heap allocations); (2) `src/shared/algorithms/digest.rs` replaces the heap `vec![0; ...]` in `sha256_matches_any` with a `[0u8; 65536]` stack buffer (removing `56` heap allocations / `3.50 MiB` per launch); (3) `src/subsystems/android/package/inspection.rs` adds `unverified_manifest_light` (parses `AndroidManifest.xml` without `resources.arsc`) and `src/core/app/activity/visual/neighbors.rs` pre-filters `visible_packages()` with it while reusing `state.listed` manifests inside `Shared::app`. Verified: `run-20261225-014129.Nb8c2l1i` (**1265/0/20** `--lib`, including `read_only_map_reads_exact_bytes_across_page_boundary`, and **55/0/3** dashboard; `aether` and `aether-dashboard` both `0.23.3 (build 161)`); live smoke test `run-20261225-014312.Vvbdutao` on Uptodown (`activity-ea1c91c9da33edfef9e9f7ec563a71d0`), VLC (`activity-cad76fb8ed28f139b0f2787c567d7d6a`), and ES File Explorer (`activity-f0f8bef1acc01de9279cc54d2d1e2789`) — zero `FATAL`, `SIGABRT`, `SIGBUS`, `SIGSEGV`, or map errors (GUI/Metal presentation unverified while `CGSSessionScreenIsLocked=Yes`). Freed `4.4 GiB` of regenerable `target/debug/incremental` (`8.2 GiB` free).

**2026-12-25 · M07.5 `GET_CONFIGURATIONS` (`0x4000`) · 0.23.2+160.** Implemented exact Android 15 r1 `PackageManager.GET_CONFIGURATIONS` (`0x4000`): `src/subsystems/android/package/manifest.rs` parses `<uses-configuration>`, `<uses-feature>`, and `<feature-group>` under `<manifest>` using resource IDs verified against `android-35/android.jar` (`0x0101_0227`, `0x0101_0228`, `0x0101_0229`, `0x0101_022a`, `0x0101_0232`, `0x0101_0281`, `0x0101_0519`); `parcel_info.rs` serializes `ConfigurationInfo`, `FeatureInfo`, and `FeatureGroupInfo` in the exact `PackageInfo.writeToParcel` order verified via `dexdump` on pinned `framework.jar`; `app_components.rs` adds `GET_CONFIGURATIONS` to `PARTS` (covering `getPackageInfo` for own/neighbor packages and `getInstalledPackages`), enforces `FLAG_REQUIRED` inside `<feature-group>`, and refuses unmodelled attributes/children with `ErrorKind::Unsupported`. Verified: `run-20261225-013050.XxQlJ9Pi` (**132/0/4** `package::` + release build), `run-20261225-013251.SRtdTuwX` (**1264/0/20** `--lib`, **8/0/0** `cli`, **55/0/3** dashboard; `aether 0.23.2 (build 160)`, `tests/support/dashboard/target/release/aether-dashboard 0.23.2 (build 160)`). Live headless probe on **ES File Explorer** (`activity-a69275716bb72ced449f8049aeb82636`, `run-20261225-013223.e7PzjGee`, screen locked so GUI/Metal unverified): `0x4000 count=0`, `get version name error=0`, `UnsupportedOperationException=0`, `FATAL=0`. GitNexus `detect_changes`: `risk_level: low` (`6` symbols, `0` affected processes).

**2026-12-25 · M07.5 structural fixes (`PF_ROUTE`, `crossprofileapps`, `telephony.registry`, API 31 `exported`, `O_NONBLOCK`) · 0.23.1+159.** Fixed five verified runtime issues on `marco/m07.5`: (1) `src/platforms/macos/inet.rs` now filters `PF_ROUTE` messages through `is_route_change` (`RTM_ADD|DELETE|CHANGE|NEWADDR|DELADDR|IFINFO|IFINFO2`), eliminating the infinite `RTM_MISS` (`type=7`) self-triggering ~98.7% CPU loop on IPv4-only macOS hosts; (2) `src/subsystems/android/facades/absent.rs` adds Android 15 `crossprofileapps` (`ICrossProfileApps`: codes 3, 4, 5, 7, 8) and `telephony.registry` (`ITelephonyRegistry`: codes 1–4), verified via `dexdump` against pinned `essentials/assets/assets-clock/framework.jar` (`table.rs` updated `44 → 46`); (3) `src/subsystems/android/package/{manifest.rs,launcher.rs}` treats an `<activity>` with `<intent-filter>` and omitted `android:exported` as implicitly `exported = true` when `targetSdk < 31` (`ComponentParseUtils`), keeping the stricter API 31+ rule intact; (4) `src/subsystems/linux/descriptors/mod.rs` accepts `O_NONBLOCK` (`0o4000`) on read-only host exports, fixing `openat(..., 0x80800)` on `/system/etc/fonts.xml`. Verified: `run-20261225-011806.AIyFAJKC` (115/0/0 non-lib root integration/CLI) + `run-20261225-012140.Gaw9JEG7` (1263/0/20 `--lib` + 55/0/3 dashboard = **1433 passed, 0 failed, 23 ignored**; note `session_meeting::tests::only_a_live_session_is_found_and_it_leaves_nothing` hit a single parallel `--test-threads=2` failure in `AIyFAJKC` and passed solo twice plus in `Gaw9JEG7` — queued for FD/`fork()` audit); `aether 0.23.1 (build 159)` and `aether-dashboard 0.23.1 (build 159)`. Headless/log-level probes (`CGSSessionScreenIsLocked=Yes`, GUI/Metal unverified): ES File Explorer (`activity-98abf1716763e734ed83bed12ca01947`, `run-20261225-012220.Sn4JTMIy`) eliminated both the `telephony.registry` NPE and `unsupported activity children`, rendering frame 1 (`600×1334`) with 0.0–0.3% CPU and surfacing `GET_CONFIGURATIONS` (`0x4000`), `PUT_system`, and `_AWP` `activity transfer: resource busy`; VLC (`activity-165656ffa3bde08931e7df1a1308d6eb`, `run-20261225-012500.uSoF8xcr`) confirmed `0x80800=0`, `syscall pendente=0`, `FATAL=0`, `SIGABRT=0`, supervisor CPU `0.0%` at 8 s and 12 s (app `0.0%`/`0.3%`), and zero late Binder deliveries.

**2026-12-25 · [AET-207](../../tasks/207-natural-cli.md) · 0.23.0+158 ([ADR 112](../decisions/decisoes.md#adr-112--aether-natural-cli-determinística-sobre-a-cli-tradicional-e-o-core-compartilhado)).** Shipped the deterministic English **Aether Natural CLI** (`src/interfaces/cli/natural/`), profiler CLI integration (`src/interfaces/cli/profile/` wiring `--profile` / `aether profile` to `tools/profile/`), contextual shell autocomplete (`src/interfaces/cli/completion/` for `zsh`, `bash`, `fish`, explicit idempotent `install`/`uninstall`/`status`, fast `__complete`), `--package` filtering in `permissions.rs`, and `--json` export for single `--bench` runs in `bench.rs`. Zero AI/LLM/external NLP deps, zero shell `eval`, zero implicit `--yes`, strict ADR 104 guard, ambiguous permission refusal (`storage access`), typo suggestions via Damerau-Levenshtein, and side-effect-free `aether explain`. Fixed Zsh 1-based `${words[@]:1}` slice bug caught by live `_aether` testing (`zsh 5.9` and `bash 3.2.57` verified; `fish` binary not installed on host). Versions: `aether 0.23.0 (build 158)` and `aether-dashboard 0.23.0 (build 158)` (`run-20261225-010018.MZt9yOX0`, 34/34 CLI `keystore`, 9/9 `--no-default-features` `run-20261225-010227.KfAliMQL`, 0 new warnings). Smoke checks (`run-20261225-010205.Rxf9Nwuf`): 13/13 end-to-end checks passed (`version`, `explain`, `typo`, `missing-regime`, `ambiguous-perm`, `no-implicit-yes`, `bench-vs-profile`, `adr104-guard`, `show-microg`, `show-perms-uptodown`, `show-perms-missing`, `help-natural`). Latency (10 runs): `--version` `3.95 ms` med (`4.71` max), `--help` `3.94 ms` med (`4.49` max), `__complete` `3.88–4.60 ms` med (`5.22 ms` max — well under `< 50 ms` target). M00 pending milestone close per ADR 075.

**2026-12-25 · [AET-206](../../tasks/206-recuperacao-desempenho.md) · 0.22.18+157 ([ADR 111](../decisions/decisoes.md#adr-111--qgk-para-dados-buffers-streaming-zip-e-metadados-verificados)).** Applied QGK principles to data, buffers, ZIP reading, and metadata caches: incremental `Crc32`/`Adler32` ([checksum.rs](../../src/shared/algorithms/checksum.rs)), `sha256_stream_hex` ([digest.rs](../../src/shared/algorithms/digest.rs)), fixed 64 KiB `ZipArchive::read_stream` + bounded `apk_sig_block_from_file` (≤1 MiB, [directory.rs](../../src/shared/codecs/zip/directory.rs)), `DexStream` ([dex.rs](../../src/subsystems/android/package/dex.rs)), `inspect_with_arm64_native_and_digest` / `platform_manifest_from_file` / `provided_libraries_from_file` ([inspection.rs](../../src/subsystems/android/package/inspection.rs)), `verify_file_with_digest` ([signature.rs](../../src/subsystems/android/package/signature.rs)), `verified_signing_info_from_file` + `signing_info_with_digest` ([signing.rs](../../src/subsystems/android/package/settings/signing.rs)), pre-allocated `settings_provider` ([system_profile.rs](../../src/core/app/activity/system_profile.rs)), `stored_file_and_digest` / `verify_admitted`, and single-read launch propagation (`has_selection` → `selection_with_data` → `resolve_locked_with_preverified` streaming verification of `runtime/<stem>.apk` → `regime::quickcore` reusing `Inventory` and digest). Extended [build_report.py](../../tools/profile/build_report.py) with **QGK Dados & Caches** and `--compare` (`target/profile/aet206-map.html`, 9.7 MiB, zero CDN) and updated [qgk.md](../architecture/qgk.md). Profiling (`run-20261225-005031.I7X5FYH9`, 7/7 apps `rc=0/0`, `drop=0/0`, host `Warning`) vs `0.22.17+156`: exact CLI Rust heap allocated fell **-54.2% to -89.9%** (`microG`: `2358.7 → 238.4 MiB`, `T0→T8`: `13191.7 → 10933.5 ms`, idle tree `465.8 → 383.3 MiB`; `VLC`: `1277.5 → 229.5 MiB`, `6222.9 → 5231.7 ms`, `prep` `2116 → 1014 ms`; `Uptodown`: `817.5 → 308.2 MiB`, `4126.1 → 3680.2 ms`, CLI idle `11.3 MiB`, peak tree `584.3 → 480.7 MiB`; `Files`: `487.5 → 113.3 MiB`; `Notes`: `152.1 → 44.5 MiB`, `3048.3 → 2241.2 ms`; `Math`: `100.4 → 41.3 MiB`, `3068.9 → 2302.9 ms`; `Counter`: `73.2 → 33.6 MiB`, `2295.1 → 2080.8 ms`, heap peak `36.2 → 4.3 MiB`). `base_with_digest` is now `1×` on every external app; `resolve_locked`, `visit_reviewed_packages`, and `platform_apk` `34.1 MiB` spikes are eliminated. Full suite (`run-20261225-005459.EjZVwdNE`): **1424 passed, 0 failed, 23 ignored** (1369 root `--features keystore` + 55 dashboard). Settings unchanged; M00 remains pending milestone close per ADR 075.

**2026-12-25 · [AET-206](../../tasks/206-recuperacao-desempenho.md) · 0.22.17+156 (profiling phase, unverified full suite).** Freed ~11 GiB by clearing regenerable `target/debug/incremental` plus 4 unreferenced `target/differential/activity-*` dirs (13 GiB free on `/System/Volumes/Data`). Built permanent opt-in `--features alloc-profile` ([alloc_profile.rs](../../src/platforms/macos/alloc_profile.rs)), collector ([collect.py](../../tools/profile/collect.py)), and offline zero-CDN HTML explorer ([build_report.py](../../tools/profile/build_report.py) → `target/profile/aet206-map.html`, 4.89 MiB, 7 apps, `dropped=0/0`, `run-20261225-002332.HoMtzWeC`). Landed P0-A/B/C+P1-A (`0.22.16+155`, `run-20261224-235758.i8ASaLh7`, 30/30 focused tests, private `apksig-v1` cache, `neighbors::permissions` via `located`, SHA-256 reuse, parallel ANGLE check) plus `0.22.17+156` (`run-20261225-001338.jiqNA94g`, `OnceLock` `platform_manifest` + pre-allocated `platform_apk`, `OnceLock` `resolve_optional_libraries_cached` dropping ~120 MiB of `ImageApk` bytes, `drop(bytes)` in `regime::quickcore`). Uninstrumented Uptodown fell `13493 ms → 5510–6357 ms → 4126 ms`, CLI peak `1594.7 → 206.4 MiB`, CLI idle `643–831 → 10.4–44.7 MiB`, and `Malloc Large (empty)` `1.9 GiB (153 regions) → 0.0 MiB (0 regions)`. Exact `alloc-profile` overhead: `+10 to +302 ms` on external apps (`+121–246 ms` Uptodown). Next targets surfaced by `alloc-profile`: redundant `ZipArchive::read` (`microG` 2358.7 MiB total alloc, `VLC` 1277.5 MiB), single-pass `visit_reviewed_packages` (`110 MiB`) / `platform_apk` (`34.1 MiB`), and `angle_display` per-app footprint (`49–99 MiB` idle, `141–166 MiB` peak). Full suite and M00 not yet run on `0.22.17+156`.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#emenda-ao-adr-104-binder-entre-apps-qgk-self-check-visual-e-auditoria-416-kib-02215154) · 0.22.15+154.** Applied the approved ADR 104 amendment extending opt-in signature reporting strictly to official microG Companion (`com.android.vending`, pinned signer `9bd06727...14165`, default OFF, personal `HOME` unchanged), added read-only visibility for launcher-less `.aet` packages, resolved `<uses-library>` for neighbor services/providers (eliminating `GoogleApiHandler` crashes in `com.uptodown` and `me.zhanghai.android.files`), integrated QGK memory-pressure shutdown (`Warning`/`Critical` ends idle attended background sessions immediately while keeping active binds/leases alive), and detached neighbor `stderr` (`Stdio::null()`, keeping `--trace` logs under `target/differential/`). Visually verified Self-Check in isolated lab (`selfcheck-top-0.22.15.png`, `selfcheck-bottom-0.22.15.png`, `activity-a6624bc2e039abc64a105254384670d3`): spoofing, GmsCore, Companion and battery optimizations checked; `GsfProxy` (v1-only) and runtime perms unchecked. Proved live Binder IPC `com.uptodown` → headless `background-session com.google.android.gms` (`_ANH`/`_ANB`, `activity-6a60702551adaa8c4c853f4aa0f8a89d`), exiting 44.5 ms after consumer close under `Warning`. Benchmarks (`run-20261224-225624.CBkEWXum`, `bench-0.22.15.json`): no-microG median `8162.79 ms` (p95 `8955.35`), cold `76758.19 ms` (caused by `ARRIVAL=60s` + pre-fix inherited `stderr`), warm[0] `11738.66 ms` (`warm[1..2]` respawned under `Warning`), sequential `154127.37 ms` vs parallel `78478.08 ms`, idle GMS CPU `0.0%` (t=15–18s), worker `phys_footprint` `342.7M` / authority `111.2M`. Confirmed Uptodown storage permission works in personal `HOME` (`run-20261224-231855.p2j4HRIT`, `activity-f803e0f3a9059216a4f84743a3525369`, 73 frames, zero prompts); the prompt seen during the bench came from `LAB_HOME` while Settings wrote personal `HOME`. Historical 4/16 KiB audit (`ba975b80^..41815c0d`, `probe.apk` `run-20261224-232050.AZPw7PI7` release RSS `7.41 MiB` / peak `1.86 MiB`, `run-20261224-232050.KTj0TjmC` debug `11.33 MiB` / `2.23 MiB` vs M00 `2.61 MiB` / `1.23 MiB`) found no loader regression — growth tracks the larger `aether` binary. Full suite `run-20261224-232449.RdtFiVOu`: `aether 0.22.15 (build 154)`, **1434 passed, 0 failed, 23 ignored** (1364 root `--features keystore` + 55 dashboard + 15 Settings).

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#contratos-android-15-otimização-de-bateria-e-companion-02214153) · 0.22.14+153.** Implemented `IPermissionManager.getPermissionInfo` (`code=3`) with exact Android 15 `PermissionInfo` wire layout, `IActivityManager.getHistoricalProcessExitReasons` (`code=228`, empty `ParceledListSlice`), `frozenBinderTransactionDetected` (`code=258`, oneway), per-app `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` exemption (normal permission kept granted, `deviceidle` `16/17` default `false`, persisted in `permissions-v1`, exposed in CLI and Aether Settings), and pinned admission of official microG Companion (`com.android.vending`, signer `9bd06727...14165`; signature reporting stays `com.google.android.gms`-only pending ADR 104 amendment). `GsfProxy.apk` remains rejected as v1-only. Fixed two pre-existing build-152 test regressions (`calculator_plan` `bind.process_name` and `manifest.rs` `foreign_process`). Build `run-20261224-221420.Y0wRYo43` (`aether 0.22.14 (build 153)`, `aether-dashboard 0.22.14 (build 153)`, `Aether Settings.app`); Settings `run-20261224-221419.EuCgx7Qy` (15/0); full root keystore + dashboard `run-20261224-221858.RWsbsECk` (1254/0 lib, 105/0 bins/integration, 55/0 dashboard); isolated lab `HOME` runs `run-20261224-221535.OEo3oVxg` (ADR 104 negative control), `run-20261224-221554.x6jwhy77` (`GsfProxy` rejected, GMS + Companion installed), `run-20261224-221625.BSyIytiL` (battery opt toggle + `activity-2ad16cbe9f5012d92e2f32e4c6d44757` 20 frames, zero unknown/unanswered/`NameNotFoundException`), and `run-20261224-221950.cvcxdX67` (ADR 104 ON in lab `activity-2461759bffb5e34507f921850b38a5fb` 16 frames + VLC/Notes/Uptodown regressions without fatal errors). Personal `HOME` unchanged.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#navegação-no-processo-da-interface) · 0.22.13+152.** The second 151 run failed in startActivity. Private Activity resolution now checks the bound process. 24 passed including the new private process test, 65 failed at font map setup (shm_open EPERM). Dashboard 55 passed, 3 ignored. Both releases built. The executor denied sandbox initialization before the APK started. Live Self-Check remains unverified.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#exclusão-por-inode-do-wal) · 0.22.12+151.** Maintainer run activity-9aeb918b62aec0b352e65316f35639c1 reached microG Settings. Both workers mapped 32 KiB WAL indexes. SurfaceFlinger presented 19 frames. The companion still reported a null device_profile cursor. Exit status and service functionality remain unverified.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#exclusão-por-inode-do-wal) · 0.22.12+151.** Build 150 recorded four writer rejections in the UI after a companion mapping. Build 151 scopes private WAL leases to the inode and protects resize across renames. 53 focused tests passed, dashboard 55 passed and 3 ignored. CLI and dashboard releases passed (204411.HBKliqXw and 204512.bDnNo1DL). Run 204524.IfkpAz0n stopped at sandbox initialization before servicemanager readiness. APK retest and M00 remain open.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#sqlite-wal-entre-processos-do-mesmo-aplicativo) · 0.22.11+150.** Two descriptor tables reproduced EBADF for distinct private WAL files. Full logs now identify the failed check. 19 focused tests passed, dashboard 55 passed and 3 ignored. CLI and dashboard release builds passed (203745.4RcP05c2 and 203844.MmfBpIPv). Live run 203901.5g7VvTyN stopped at host sandbox initialization before servicemanager readiness. APK diagnosis and M00 remain open.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#provedor-do-mesmo-apk-em-outro-processo) · 0.22.10+149.** QuickCore starts the declared process for a provider of the same package and notifies the requester on publication. Twelve focused tests and two dashboard tests passed. Both release clients report build 149. The executor denied Service Manager sandbox initialization before the microG UI could be verified.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#transporte-de-parcel-no-microg) · 0.22.9+148.** Separating receiver pages from broker slots fixed the fragmentation fixture. Eleven targeted tests passed. Binder recorded 121 passes, the same eight failures as the control and two ignored tests. The maintainer reached MainSettingsActivity, which failed to acquire the settings provider.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#transporte-de-parcel-no-microg) · Binder framing.** All eight focused tests passed after separating 16-bit policy queries from 32-bit Parcel lengths. The Binder suite recorded 120 passes, eight failures and two ignored tests. The previous Binder failed the same eight cases. Release compilation and microG preflight passed. The host denied Service Manager sandbox initialization before the app could open.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#diagnóstico-de-syscall-no-vlc) · Crash diagnostics.** The VLC report now identifies openat (56) and the rejected flags (0x80800) without copying register dumps. All 14 diagnostic tests passed in isolation. The runtime still rejects this call. The macOS dialog was not exercised.

### AET-197 · Monitor changes and display zoom (0.22.8+147, 24/12/2026)

[Local checks](../../tasks/197-janela-que-cresce.md) · Debug and release compiled. Five desktop tests, Swift resize simulation, 14 Settings tests and CLI zoom persistence passed. The development Settings bundle passed signature verification. Live monitor changes and compositor behavior remain unverified.

**2026-12-24 · [AET-061](../../tasks/061-compatibilidade-4k.md) · Development build 147 (0.22.8+147): APK admission separated from 4 KiB `.so` loading, W^X-safe 4 KiB ELF execution engine, and declared global processes (ADR 109 & ADR 110).** Officially advanced AET-061 into M07.5 with structural support benefiting any Android app (no package-name hacks). Separated static APK admission (`admission_check.rs::Preflight::native_warnings`, `inspection.rs::native_code_images` skipping `ErrorKind::Alignment`, and `doctor.rs` preserving M00 `"p_align 0x1000 menor que 16 KiB"` text while classifying `Compat4kWxSafe` vs `Compat4kWxConflict`) so unused 4 KiB `.so` libraries no longer block opening an app. Added a real 4 KiB ELF W^X execution engine aligned with upstream AOSP `bionic/linker/linker_phdr.cpp` (`elf::headers::{parse_compat_4k, verify_16k_wx_separation}`, `elf::{LibraryCompatibility, inspect_library_compatibility, ElfImage::parse_compat_4k}`, `Reservation::make_executable`, and 3-phase `RW -> RX/RO/RW` loader in `segments.rs` + `binding.rs`). Built reproducible NDK r28c fixtures (`tests/fixtures/elf-compat-4k/{compat_4k.c,build.sh}`) proving real Apple Silicon execution (`29`, `58`), kernel-verified `mach_vm_region` W^X (`r-x` + `rw-`, zero `rwx`), strict M00 refusal, and W^X conflict refusal (`-z norelro`). Implemented signed-manifest declared global processes (`app_info::{valid_process_name, declared_processes}`, `AdmittedApp::bind_session` / `declares_process`, `PackageAuthority::declares_process`, `companions.rs`, and `domain.rs::font_binding`, never trusting package-name prefix alone). Verified root keystore suite (`run-20261224-173556.KklcJuwB`: 1349 passed, 0 failed, 20 ignored), release build (`run-20261224-173645.ABgI3gvg`, `aether 0.22.8 (build 147)`), dashboard (`run-20261224-173742.4kfSjqXI`: 55 passed), and live `aether install --preflight` passing (`compatível`) on unmodified official microG `v0.3.19.252432` and ES File Explorer `4.4.2.2.1`.

### AET-197 · Monitor sizing and graphics transport (0.22.7+146, 24/12/2026)

[Incident and checks](../../tasks/197-janela-que-cresce.md) · Material Files stopped rendering at 2256×2078 after crossing the 16 MiB IPC limit. Both local builds now reference worker v10. Four Rust tests, Swift geometry checks and 17 Java predicate cases passed. Pending live fullscreen, shared memory and display timing checks.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md) · Development build 146 (0.22.7+146): ADR 104 public Google DER certificate in `GET_PACKAGE_INFO` / `HAS_SIGNING_CERTIFICATE(kind=0)` and non-keystore split build fix.** Added the verified public X.509 DER certificate of Google Play Services (`GOOGLE_SIGNER_DER`, 1095 bytes, unit-tested against `GOOGLE_SIGNER_SHA256`) and `effective_signing()` in `src/subsystems/android/package/microg.rs`. Wired read-only ADR 104 opt-in compatibility into `GET_PACKAGE_INFO` (`GET_SIGNATURES` / `GET_SIGNING_CERTIFICATES`), `GET_INSTALLED_PACKAGES`, and `HAS_SIGNING_CERTIFICATE` / `HAS_UID_SIGNING_CERTIFICATE` (`kind == 0` raw X.509 in addition to `kind == 1` SHA-256), strictly gated on `microg_compat_enabled` (default `false`) and verified official microG (`com.google.android.gms`, `9bd06727...14165`). Confirmed `CHECK_SIGNATURES` and all install/update checks always use real certificates. Also gated `verify_for_storage` inside `package_installer.rs::validate_split_set` cleanly under `#[cfg(feature = "keystore")]` so non-keystore builds (M00 baseline) compile with zero errors/warnings. Recorded measured ELF `PT_LOAD` and `android:process` diagnostics for official microG `v0.3.19.252432` in `tasks/187-ecossistema-google.md`. Verified non-keystore `package` suite (`run-20261224-171508.aPEgZucb`: 119 passed), keystore `package` suite (`run-20261224-171534.bYBzwoWF`), full keystore suite (`run-20261224-171035.02LeNIZn`: 1343 passed, 0 failed, 20 ignored), release build (`run-20261224-171616.GY8cOh9e`, `aether 0.22.7 (build 146)`), and dashboard (`run-20261224-171734.v2uHUk75`: 55 passed).

### AET-197 · Material Files resize (0.22.6+145, 24/12/2026)

[Geometry checks](../../tasks/197-janela-que-cresce.md) · Both local keystore builds reference worker v8 and its verified digest. Fixed-scale checks cover 408×982 points without margins, plus wide windows and return. The Java predicate passed 12 cases. No live app verification.

### AET-197 · Fixed-scale QuickCore windows (24/12/2026)

[Partial evidence](../../tasks/197-janela-que-cresce.md) · Bundled check, Swift geometry and Android configuration tests passed. Widening 300 to 720 points kept 889 dp of height. Display suite 195 passed, 11 failed on shared memory permissions. The additional admission test hit the same restriction. Live rendering remains unverified.

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 144 (0.22.5+144): `PackageInstaller` silent updates, multi-split validation, provenance sidecar, and Aether Installer update UI.** Wired `silent_update_eligible()` in `package_installer.rs` through `Others::silent_update` (`neighbors.rs` → `container::silent_update_from_store`): when all eight Android 15 r1 / ADR 107 conditions hold (already installed, same installer/update owner, compatible v2/v3 signature/lineage, non-downgrade, `REQUEST_INSTALL_PACKAGES` + **"Permitir desta fonte"**, `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, `USER_ACTION_NOT_REQUIRED`, `targetSdk >= 31`), `commit` runs `container::update_in_place`, notifies `ON_SESSION_FINISHED(id, 1)`, and delivers `STATUS_SUCCESS (0)` via `statusReceiver`. First installations always return `NeedsUserAction` and open **Aether Installer** with a read-only `0400` `.aether-source.json` provenance sidecar (also written by `ACTION_INSTALL_PACKAGE`/`ACTION_VIEW` in `documents.rs` and skipped by `android_window.swift::installApk`). Added `Manifest::split` parsing and full multi-split consistency verification (`validate_split_set`: exact single base + distinct splits sharing `package`, `versionCode`, and v2/v3 signers). Extended `InstallPreview` (`existing_version`, `existing_code`, `same_signer`, `downgrade`, `existing_installer`) in `aether install --preview` and updated `Aether Installer` (`installer.swift`, `views.swift`) to show installed-version/source details, block signer mismatch or downgrade, and require explicit user confirmation on `"Atualizar"` (`--update --installer ... --package-source ...`). Verified root keystore suite (`run-20261224-165914.VWo2RJZG`: 1340 passed, 0 failed, 20 ignored), release build (`run-20261224-170042.CQ2zm4E9`, `aether 0.22.5 (build 144)`), dashboard (`run-20261224-170141.x9Sg4BAW`: 55 passed), `Aether Installer.app` Swift `-warnings-as-errors` bundle & strict `codesign` (`run-20261224-170145.bDf88x1u`), and live `aether install --preview` on installed `com.uptodown`.

**2026-12-24 · [AET-199](../../tasks/199-menu-em-tela-cheia.md) · Development build 143 (0.22.4+143): Android 15 `DISPLAY_CLIP_*` clipping for attached popups in landscape/fullscreen.** Fixed the `EX_UNSUPPORTED_OPERATION` (`dialog bounds`) crash in `IWindowSession.relayout` when an overflow menu (`TYPE_APPLICATION_SUB_PANEL`, e.g., Fossify Notes' 22-item menu) is opened or remains open while the parent Activity is maximized into a short landscape frame (`1080×675`). Extracted `anchored_axis` in `src/subsystems/android/display/window_session/dialog.rs` implementing Android 15 r1 `Gravity.apply` + `Gravity.applyDisplay`: axes with `DISPLAY_CLIP_VERTICAL` / `DISPLAY_CLIP_HORIZONTAL` clip intersecting frames into `[0, parent]` so scrollable `DropDownListView` menus shrink cleanly instead of failing `relayout`, while anchors wholly outside `parent`, invalid sizes (`0`, `> 16384`), extreme offsets, and disallowed flags (`FLAG_SECURE`, `FLAG_SCALED`, `FLAG_NOT_TOUCHABLE`, `FLAG_NOT_TOUCH_MODAL`) remain strictly rejected. Extended `TYPE_APPLICATION_SUB_PANEL` to admit clipped (`NO_LIMITS == 0`), `WRAP_CONTENT`/`MATCH_PARENT`, standard LTR corner gravities, and safe layout flags (`FLAG_LAYOUT_IN_SCREEN`, `FLAG_LAYOUT_INSET_DECOR`, `FLAG_FULLSCREEN`, `FLAG_DIM_BEHIND`), and added `DISPLAY_CLIP_*` clamping to `menu_geometry`. Verified root keystore suite (`run-20261224-164812.Z3ZFYwdb`: 1337 passed, 0 failed, 20 ignored, including `fullscreen_landscape_overflow_menu_clips_and_returns_cleanly`), release build (`run-20261224-165014.qm3gh567`, `aether 0.22.4 (build 143)`), dashboard (`run-20261224-165114.yOcXOJm8`: 55 passed), and live `org.fossify.notes` launch (`run-20261224-165130.Xc8pR1oJ`: exit 0, zero fatal/exception errors).

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 142 (0.22.3+142): `.aet` schema 1.2 `install_source` persistence and verified in-place updates.** Extended `src/subsystems/environment/manifest.rs` to schema `1.2` with an optional validated `install_source` object (`initiating`, `originating`, `installing`, `update_owner`, `package_source` in `0..=5`) while keeping manual installs on schema `1.1` (backward compatible with `1.0` and `1.1`). Wired `container::install_source()` into `regime.rs` and `neighbors.rs` so both the running app and visible neighbors report real installer provenance through `getInstallerPackageName` (`53`) and `getInstallSourceInfo` (`54`). Implemented verified in-place updates (`update_in_place` in `container.rs`) under exclusive container and volume locks, enforcing signer continuity (or v3 lineage), rejecting downgrades, advancing `generation` to `package/<n>/base.apk`, and preserving `instance_id`, `installed_at`, `data/`, and `permissions-v1`. Exposed `--update`, `--installer <pkg>`, and `--package-source <0..=5>` on `aether install` (with `--yes` or `--confirmed <sha256>`). Verified root keystore suite (`run-20261224-161726.BUY8IPQ9`: 1338 passed, 0 failed, 20 ignored), release build (`run-20261224-161745.JIgDPii7`, `aether 0.22.3 (build 142)`), and dashboard (`run-20261224-161842.W5ytWdhT`: 55 passed).

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 141 (0.22.2+141): `getInstalledPackages` / `getInstalledApplications`, `visibleToInstantApps` on services/receivers/providers, and installer node-range fix.** Implemented `IPackageManager.getInstalledPackages` (`36`) and `getInstalledApplications` (`39`) in `package/authority.rs` and `others.rs`, backed by `Others::visible_packages` / `Neighbors::visible_packages` so callers see only their own package plus installed neighbors permitted under Android package visibility (`package::sees` / `<queries>` / `QUERY_ALL_PACKAGES` / callers), deduplicating repeated admissions in `PackageAuthority::admit`. Added `android:visibleToInstantApps` (`0x0101_0531`) to `app_service.rs` (`service_info`, `receiver_info`) and `app_provider.rs` (`provider_info`), eliminating the uncaught `UnsupportedOperationException` (`unknown or duplicate launcher attribute`) hit when querying packages with Play/Firebase services. Moved `PACKAGE_INSTALLER_NODE` from `1 << 35` to `1 << 36` to avoid overlapping `neighbors::providers::FIRST_LINK_NODE`. Verified root keystore suite (`run-20261224-144207.NbPqpgZW`: 1336 passed, 0 failed, 20 ignored), release build (`run-20261224-144239.GEXW57dR`, `aether 0.22.2 (build 141)`), dashboard (`run-20261224-144324.YANPY5To`: 55 passed), and live Uptodown run (`run-20261224-144327.PaBpq7hE`: exit 0, zero `code=39` refusals, zero `unknown or duplicate launcher attribute` errors across 5 UI interactions).

**2026-12-24 · [AET-201](../../tasks/201-contas-locais.md) · [AET-187](../../tasks/187-ecossistema-google.md) · Development build 140 (0.22.1+140): Aether Settings `Accounts` tab and opt-in microG ADR 104 control.** Exposed `Section::Accounts` in `interfaces/settings` over `aether accounts list --json` and `aether accounts remove <type> <name>` (destructive confirmation sheet before removal, zero business logic duplicated from Core). Added the opt-in ADR 104 microG compatibility card under `Privacy & Security` (off by default; enabling presents the full ADR 104 security warning sheet with `keyEquivalent = ""` before invoking `aether microg enable --accept-warning`; disabling invokes `aether microg disable`). Verified `interfaces/settings` suite (`run-20261224-143420.Z8jm1LNs`: 14 passed), `Aether Settings.app` release bundle & ad-hoc sign (`run-20261224-143424.6Q2EHE5s`), release build (`run-20261224-143430.r6dXOn9h`, `aether 0.22.1 (build 140)`), and dashboard (`run-20261224-143514.WqFAgI0a`: 55 passed).

**2026-12-24 · [AET-201](../../tasks/201-contas-locais.md) · Development build 139 (0.22.0+139): encrypted local `IAccountManager` and `aether accounts` CLI.** Added `KeyWrapping.encrypt` / `aether_owner_seal_message` (Secure Enclave P-256 HPKE + AES-GCM-256) in `src/platforms/macos/key_wrapping.swift` / `key_wrapping.rs` and promoted `"account"` out of `absent.rs` into `src/subsystems/android/facades/accounts.rs` (`ACCOUNT_NODE`, exact `android-15.0.0_r1` `IAccountManager.aidl` `204f128526c9a44c` codes). Supports creating, listing, updating, removing accounts, encrypted passwords/auth tokens/`userData` in `0600` `secrets.bin` (verified never plaintext on disk, zero overhead when empty), strict owner & `VISIBILITY_*` isolation, automatic cleanup on package uninstall (`container.rs`), and CLI `aether accounts <list [--json] | remove <type> <name>>`. Release build (`run-20261224-141812.vUAThvSV`, `aether 0.22.0 (build 139)`), root keystore suite (`run-20261224-141651.pVcbSn2K`: 1334 passed, 0 failed, 20 ignored), dashboard (`run-20261224-141806.4GvjXg9h`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-204](../../tasks/204-rede-dos-apps.md) · Development build 138 (0.21.2+138): admit withheld notification bitmaps in `setServiceForeground`.** Fixed the Binder broker refusal seen when VLC puts a network video into background/music mode: `IActivityManager.setServiceForeground` (`ACTIVITY_MANAGER_NODE`, code `75`) carries a `Notification` whose ashmem `Bitmap` is safely stripped by `parcel.rs` (`parcel.withheld = true`). `domain.rs` previously admitted `parcel.withheld` only on `>= FIRST_FACADE_NODE` (`NOTIFICATION_NODE`), rejecting `SET_SERVICE_FOREGROUND` with `PermissionDenied`. Extracted `allows_withheld()` admitting `SET_SERVICE_FOREGROUND` for hosted activities while still refusing other `ACTIVITY_MANAGER_NODE` codes and non-hosted principals, with unit tests (`withheld_notification_bitmap_is_admitted_for_set_service_foreground_and_facades`). Release build (`run-20261224-141029.QajnhAoG`, `aether 0.21.2 (build 138)`), root keystore suite (`run-20261224-140917.VI9dKlO1` + transient `sockets::inet` rerun: 1332 passed, 0 failed, 20 ignored), dashboard (`run-20261224-140657.wPFinV4n`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md) · Development build 137 (0.21.1+137): wire ADR 104 microG check into `HAS_SIGNING_CERTIFICATE`.** Added `microg_compat_enabled` (default `false`, fail-closed via `package::microg::load_enabled`) to `PackageAuthority` and `regime.rs`. Only `HAS_SIGNING_CERTIFICATE` / `HAS_UID_SIGNING_CERTIFICATE` SHA-256 (`kind == 1`) queries may report `GOOGLE_SIGNER_SHA256` when explicitly opted in **and** the target is verified official microG (`com.google.android.gms`, `9bd06727...14165`). `CHECK_SIGNATURES` / `CHECK_UID_SIGNATURES` and install/update checks always use real certificates. Added negative unit test proving arbitrary packages or fake `com.google.android.gms` certs are never spoofed. Release build (`run-20261224-135651.lvZm3NWx`, `aether 0.21.1 (build 137)`), root keystore suite (`run-20261224-135822.2GQ43HCQ` + transient `sockets::inet` rerun `run-20261224-135944.MCbJ0MIp`: 1331 passed, 0 failed, 20 ignored), dashboard (`run-20261224-135643.2OAyxRRK`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md) · Development build 136 (0.21.0+136): ADR 104 opt-in microG signature policy and CLI.** Added zero-dependency `src/subsystems/android/package/microg.rs` pinning the verified official microG GmsCore certificate (`com.google.android.gms`, SHA-256 `9bd06727e62796c0130eb6dab39b73157451582cbd138e86c468acc395d14165`) and official Google Play Services digest (`f0fd6c5b410f25cb25c3b53346c8972fae30f8ee7411df910480ad6b2d60db83`). Strictly off by default, fail-closed on missing/corrupt state, never alters install/update/permission signature checks, device certification, or Play Integrity. Exposed `aether microg <status | enable --accept-warning | disable>` (`enable` without `--accept-warning` prints the full ADR 104 warning and exits `2`). Release build (`run-20261224-135344.30AxgVxB`, `aether 0.21.0 (build 136)`), root keystore suite (`run-20261224-135322.cD4Ourtg` + transient `netd::apps` rerun `run-20261224-135411.tnNp4yWS`: 1330 passed, 0 failed, 20 ignored), dashboard (`run-20261224-135219.5AOFXISO`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 135 (0.20.0+135): `IntentSender` status delivery, `InstallSource` provenance, and silent-update policy (Phase 3).** Added `statusReceiver` (`IntentSender`) capture and `Bundle` delivery (`EXTRA_SESSION_ID`, `EXTRA_STATUS`, `EXTRA_STATUS_MESSAGE`, `EXTRA_PACKAGE_NAME`) through `send_pending` in `package_installer.rs`. Added pure `silent_update_eligible()` enforcing all eight Android 15 r1 / ADR 107 conditions for `UPDATE_PACKAGES_WITHOUT_USER_ACTION` (first install is never silent; requires same installer/updateOwner, same signature, `USER_ACTION_NOT_REQUIRED`, both permissions, user consent, and `targetSdk >= 31`). Added `InstallSource` to `package::authority::Installed`, updating `getInstallerPackageName` (`53`) and `getInstallSourceInfo` (`54`) while preserving manual-install defaults (`[0, -1]`, `PACKAGE_SOURCE_UNSPECIFIED`). Also rebuilt and ad-hoc signed `target/settings.noindex/Aether Settings.app` (`run-20261224-134545.GPXtHbXS`). Release build (`run-20261224-134849.Wz7ukq5c`, `aether 0.20.0 (build 135)`), root keystore suite (`run-20261224-134804.Z4V3ANpO`: 1328 passed, 0 failed, 20 ignored), dashboard (`run-20261224-134728.5HuiYCLg`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 134 (0.19.0+134): `IPackageInstaller` and `IPackageInstallerSession` host service (Phase 2b).** Added `src/subsystems/android/activity/authority/package_installer.rs` implementing exact `android-15.0.0_r1` AIDL codes (`IPackageManager.getPackageInstaller = 137`, `IPackageInstaller.aidl` `d84b0f1583230792`, `IPackageInstallerSession.aidl` `f7fdf3ef375a1c8a`, `IPackageInstallerCallback.aidl` `115123f1c8f195ab`) and exact `SessionParams` / `SessionInfo` parcel layouts. Supports `createSession`, `updateSessionAppIcon`, `updateSessionAppLabel`, `abandonSession`, `openSession`, `getSessionInfo`, `getAllSessions`, `getMySessions`, `getStagedSessions`, `registerCallback`, `unregisterCallback`, `openWrite`, `openRead`, `getNames`, `removeSplit`, `close`, `seal`, `abandon`, `commit`, progress notifications, and session metadata queries. `write(fd)` explicitly returns `EX_UNSUPPORTED_OPERATION` until `host_service::Call` carries incoming descriptors (callers stream via `openWrite`). Enforces split-name path-traversal validation, caller/user checks, `REQUEST_INSTALL_PACKAGES` + **"Permitir desta fonte"**, ZIP magic (`PK\x03\x04`), explicit `STATUS_FAILURE_INCOMPATIBLE` for multi-split commits (never silently drops splits), read-only `0400` staging, and native **Aether Installer** handoff (never silent on first install). Release build (`run-20261224-134358.uGUurFBZ`, `aether 0.19.0 (build 134)`), root keystore suite (`run-20261224-134311.5hDicYMR`: 1325 passed, 0 failed, 20 ignored), dashboard (`run-20261224-134217.DYPneEqV`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 133 (0.18.0+133): `ACTION_INSTALL_PACKAGE` / `ACTION_VIEW` APK handoff to Aether Installer (Phase 2a).** Added structural intent routing (`Intent::install_apk_uri`) accepting only implicit `ACTION_INSTALL_PACKAGE` or `ACTION_VIEW` (`application/vnd.android.package-archive`) over `content://` with `FLAG_GRANT_READ_URI_PERMISSION`, rejecting `file://` URIs, missing grants, explicit targets, and non-DEFAULT categories. `ActivityAuthority` gates every request behind `REQUEST_INSTALL_PACKAGES`: undeclared apps are refused (`START_INTENT_NOT_RESOLVED`), declared-but-unallowed apps open Aether Settings with the `"install_packages"` consent sheet, and allowed apps stage the APK via `receive_apk` (`Folder::add_apk`, checking ZIP magic `PK\x03\x04`, saved read-only as `package.apk`) before handing off to `dev.aether.installer` via `WindowActions::open_installer` (opcode `16` / `installApk` in `android_window.swift`, denied in automation builds). Never installs silently. Release build (`run-20261224-120934.UdPLOcFl`, `aether 0.18.0 (build 133)`), root keystore suite (`run-20261224-120840.kdEShDW1`: 1324 passed, 0 failed, 20 ignored), dashboard (`run-20261224-120305.5Jvf7sF0`: 55 passed, 0 failed, 3 ignored).

**2026-12-24 · [AET-205](../../tasks/205-instalacao-por-terceiros.md) · Development build 132 (0.17.0+132): third-party install special access (Phase 1) and `fitsSystemWindows`.** Modeled `android.permission.REQUEST_INSTALL_PACKAGES` as a special access per [ADR 107](../decisions/decisoes.md#adr-107--instalação-de-aplicativos-por-terceiros-com-consentimento-no-aether-installer): never granted through `checkPermission` or `requestedPermissionsFlags`, starts `Some(false)`, flips reversibly on explicit user decision, drives `AppOpsManager` op `66` (`OP_REQUEST_INSTALL_PACKAGES`: `MODE_DEFAULT` `3` → `MODE_ALLOWED` `0`) and `IPackageManager.canRequestPackageInstalls()` (`160`, preserving same-UID and manifest-declaration checks). Mapped `android.settings.MANAGE_UNKNOWN_APP_SOURCES` to Aether Settings (`"install_packages"` consent sheet when triggered without a recent click). Added **"Instalar apps desconhecidos"** / **"Permitir desta fonte"** in `interfaces/settings`. Also added `android:fitsSystemWindows` (`0x0101_00dd`) to `ACTIVITY` in `package/launcher.rs` to fix the `UnsupportedOperationException` hit by `androidx.credentials.playservices.controllers.*` inside Uptodown. End-to-end CLI check confirmed `aether list permissions --json` exposes `REQUEST_INSTALL_PACKAGES` (`decision: None`) for `com.uptodown`, `me.zhanghai.android.files`, and `org.fossify.filemanager`. Release build (`run-20261224-115656.HzUolVt3`, `aether 0.17.0 (build 132)`), root keystore suite (`run-20261224-115800.7TymMm5Q` + fix `run-20261224-115921.8oqfhLrC`: 1320 passed, 0 failed, 20 ignored), settings suite (`run-20261224-115840.1D2Xk8Pf`: 12 passed), dashboard (`run-20261224-115651.5Hd0vvvI`: 28 lib + 27 bin passed).

**2026-12-24 · [AET-188](../../tasks/188-armazenamento-compartilhado.md) · Development build 131 (0.16.2+131): consent sheet for automatic Settings requests.** Apps such as Uptodown request `android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION` during startup while `MANAGE_EXTERNAL_STORAGE` is undecided. Previously, `android_window.swift` silently rejected the request without a recent click (`settings refused without a click`), returning `START_ABORTED` and leaving the app stuck on its splash screen. Now a recent click opens Aether Settings directly, while an automatic request presents a native `NSAlert` consent sheet (`"Abrir Ajustes"` / `"Agora não"`, `keyEquivalent = ""`, 60s decline cooldown, automation behavior unchanged). No permission is granted automatically; declining sends `settingsLeft` (`3`) so the app resumes cleanly, and consenting opens `aether-settings://app/<pkg>` and applies ADR 102 upon return. Keystore suite: 1318 passed, 0 failed, 20 ignored (`run-20261224-114653.boqIdQjM`). Dashboard: 27 passed (`run-20261224-114811.JxA8k8sj`).

**2026-12-24 · [AET-199](../../tasks/199-menu-em-tela-cheia.md) · Development build 130 (0.16.1+130): dialog-themed Activities.** A `TYPE_BASE_APPLICATION` window asking for `WRAP_CONTENT`, explicit size, gravity (`CENTER`, `NO_GRAVITY`, `TOP`, `BOTTOM`, `START`/`END`, `FILL`), offsets, margins or `FLAG_DIM_BEHIND` is now sized and positioned using Android 15 r1 `Gravity.apply` semantics instead of failing with `unsupported window bounds`. When opened over a live base Activity of the same process and package, the underlying base is restored underneath (`show_base` + scene focus without notifying the paused app, cancelling pending withdrawal via `Queue::restore`) and the dialog Activity composes above it with dim, focus and clean return on `REMOVE` + `POP_ACTIVITY`. Standalone dialog Activities stay positioned without reporting a shrunk Activity display via `sized(...)`. `dialog bounds` and `unsupported window bounds` refusals now log numeric policy inputs only. Keystore suite: 1317 passed, 0 failed, 20 ignored. Real VLC/Fossify Notes visual confirmation remains pending.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md#versão-de-desenvolvimento-0160129) · Development build 129.** The CLI, standalone dashboard and dashboard launched from the CLI report 0.16.0 (build 129) in debug and release. The release identity, manifest agreement and compact header tests passed. The build count follows ten recorded M07.5 results since build 119. The public beta tag is unchanged.

**2026-12-24 · [AET-204](../../tasks/204-rede-dos-apps.md) · Apps reach the internet.** VLC plays a video straight from an HTTPS address. The app process still has no network of its own: it asks Aether, which checks the destination, opens the connection on the Mac and hands over that one connection. Only an app that declares `INTERNET` can ask, and services of the Mac itself stay out of reach. Trusted roots come from macOS. Listening for connections is not there yet, and a comparison with the reference Android is still open. Suite: 1311 passed, 0 failed, 20 ignored.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md) · Material Files creates, renames, compresses and deletes files.** It also uncovered a failure that could end any app while it opened: macOS refuses a file descriptor when the other side has not read yet, and Aether took that for a fatal error. It now waits. Apps also find a Wi-Fi service, which reports the radio as off, and the public thread priority calls. Suite: 1295 passed, 0 failed, 20 ignored.

**2026-12-24 · [AET-187](../../tasks/187-ecossistema-google.md) · The window takes the shape of the video.** When an app hides the system bars and centers a picture with the shape of a video, the Mac window takes that shape, keeps its area and returns to its own size afterwards. A size the user picks stays. The rule names no app. Checked with VLC, along with back, subtitles, tracks, speed and resizing while playing. Leaving a video no longer ends VLC: requests of a screen that is already gone are ignored, as on Android 15. Suite: 1293 passed, 0 failed, 20 ignored.

**2026-12-23 · [AET-187](../../tasks/187-ecossistema-google.md) · VLC plays a video, without sound.** The picture appears with the right colors, and pause, seek, resume and the return to the list at the end work. On the way the runtime gained audio volume and focus, media sessions, the `android` package, translucent base windows and several Linux calls on plain files. A new differential case for those calls matches Android 15 in all 35 steps, and it corrected two wrong error codes before they landed. Sound belongs to M08. VLC is not Perfect yet: back, rotation, subtitles and playlists are untested. Suite: 1290 passed, 0 failed, 20 ignored.

**2026-12-23 · [AET-200](../../tasks/200-servicos-entre-apps.md#desenho) · An app can ask about another installed app, and the user sees who runs for whom.** The package manager answers with the real version, UID and certificate of an app that `<queries>` allows. An app that is not declared looks the same as one that is not installed. `aether list installed` and Aether Settings show an app that runs only for another one. Four rounds with two clients at once found and fixed a session that ended when a shared provider died.

**2026-12-23 · [AET-187](../../tasks/187-ecossistema-google.md) · VLC and Material Files start.** Both came from the list of ten apps for M07.5 and stopped at the first step. VLC sends its own standard output to the log, and here the log was the standard output, so it wrote to itself forever. Apps now log through `/dev/socket/logdw`, as on Android, and may move or gather writes to their standard streams. Metadata that names a resource, which every app with Google Play services has, is read. A Mac that is locked no longer closes an app that has not drawn yet. Both ran with the screen locked, so nobody has seen their windows. Suite: 1276 passed, 0 failed, 20 ignored.

**2026-12-23 · [AET-200](../../tasks/200-servicos-entre-apps.md#desenho) · An app can read the content provider of another installed app.** Queries of any size, files, inserts with an observer, permissions, URI grants that can be revoked and the death of the provider match Android 15 with the same test apps, except for one refusal that returns nothing instead of an exception. Two apps at once are served by one process of the provider. Observers of an app's own providers work now too. Three of nine timed runs ended before their time and the cause is not known yet. Suite: 1272 passed, 0 failed, 20 ignored.

**2026-12-23 · [AET-200](../../tasks/200-servicos-entre-apps.md#desenho) · An app can use a service of another installed app.** The other app opens in a session of its own without a window, and closes by itself when nobody uses it. Refusals, callbacks, a file passed through a pipe, the death of the service and the new connection match Android 15 with the same test apps. The first connection takes 2.4 to 2.8 s with the other app closed. The proof found that macOS empties a socket sent over a connection that nobody accepted yet, which dropped every first bridge. Suite: 1266 passed, 0 failed, 20 ignored.

**2026-12-23 · [AET-200](../../tasks/200-servicos-entre-apps.md#desenho) · Two Binder domains can talk through a bridge.** Each app sees the other as a participant with its own UID. Tests cover nested callbacks, objects that return home, the order of one-way calls, release on both sides, the death of a session and forged references. The bridge tests passed 150 times in a row. No session uses it yet.

**2026-12-23 · [AET-200](../../tasks/200-servicos-entre-apps.md#desenho) · An app can use a second process of its own.** The session starts the process when a service or a broadcast needs it, and restarts the service after its process dies. The same test app printed the same 20 lines on Android 15 and on Aether. Suite: 1254 passed, 0 failed, 20 ignored. VLC gets past this limit and now stops at an exported provider.

**2026-12-23 · [AET-149](../../tasks/149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026) · M07 closing battery, part two.** Every window case of the matrix passed. Three checks still described the old launch client, the software renderer and an old folder, and now follow the current decisions. Calculator, Notes, File Manager and Clock ran together on the 8 GB Mac without a fatal log line. Under that memory pressure the slowest Calculator responses reached 1.3 s. 22 tasks of M07 are complete. M07 is complete with 34 of 34 tasks. The maintainer closed AET-185 without the last check, which was seeing the macOS refusal in Settings with the updated launcher. The maintainer moved the remaining Python adapter of AET-148 to M08 as AET-203.

**2026-12-23 · [AET-149](../../tasks/149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026) · M07 closing battery, part one.** The M00 baseline passed with 1001 of 1001 conventional tests and all 78 cases compared with Android 15 as expected. It found that the build without the Core no longer compiled. The session matrix found a folder that a confined process could open, though not read, and a launch client that refused the Calculator under the original SystemServer. All are fixed, and 1249 tests pass. The cases that need a window wait for the Mac's screen to be unlocked.

**2026-12-23 · [AET-184](../../tasks/184-instalador-publico.md#abertura-provada-a-partir-do-dmg--23122026) · The installer package opens apps, and a slow app keeps its session.** The PKG taken from the DMG opened and reopened apps under a new home, without an SDK or a checkout. The base lacked 12 files. The first opening also exposed a runtime defect: an app that did not answer for 5 seconds lost its session. Android only marks the window, cancels the gesture and lets the app recover, and so does Aether now. 1249 tests pass. The package is unsigned and nothing was published.

**2026-12-23 · [AET-185](../../tasks/185-notificacoes-macos.md#recusa-do-macos-e-aviso-fixo--23122026) · Aether Settings shows when macOS blocks an app's notifications.** The launcher keeps the answer of macOS, and `aether list permissions` and the Settings show it beside the choice. A check of the launcher also found that an unanswered question of macOS held it open after the app closed. It now leaves within a second. 1247 tests pass.

**2026-12-23 · [AET-184](../../tasks/184-instalador-publico.md#distribuição-0150119--23122026) · Build 119 packaging.** Six tests passed. The 525.5 MB DMG and 527.6 MB PKG passed checksum checks. The CLI from the expanded package verified and installed Counter under a temporary home without an external SDK. Launch stopped before the first frame when macOS denied the service manager's sandbox initialization. No release published.

**2026-12-23 · [AET-188](../../tasks/188-armazenamento-compartilhado.md#permissão-pedida-pelo-app-e-pasta-sem-dono--23122026) · Access to all files reaches an open app, and a refused folder no longer ends it.** Fossify File Manager crashed when it created a folder without the access, because any change of a path without an owner ended the process. Such calls now return the errno of Android 15, compared over 27 paths. A request to the settings is answered when the user comes back to the window, and what was allowed there applies at once through a macOS sandbox extension. Studio and Settings have new icons. 1245 tests pass.

**2026-12-23 · [AET-172](../../tasks/172-navegacao-local.md#redimensionar-sem-travar-nem-piscar--23122026) · Resizing no longer freezes or flashes.** Dragging the edge of Fossify Clock without pause could stop the window for good. A frame that merged two transactions was refused, and so was a size that the previous Activity had been asked for, so the app ran out of buffers. An Activity recreated by the new size now draws its first frame at that size instead of the whole display, which took 190 to 300 ms to correct. Complete stress runs present 120 of 120 sizes. 1240 tests pass.

**2026-12-23 · [AET-192](../../tasks/192-reabrir-telas-da-tarefa.md#tela-que-termina-sem-desenhar--23122026) · Tapping a notification no longer freezes the window.** The notice of Fossify Clock opens an Activity that finishes in `onCreate`, and the session waited for a first frame that never came. Such an Activity now leaves at once and the one below gets `onNewIntent`. The Task Probe has six new steps, and all 23 give the same callbacks as Android 15. 1237 tests pass.

**2026-12-23 · [AET-149](../../tasks/149-confinamento-hospedado.md#sessão-órfã--23122026) · A killed CLI no longer leaves a session behind.** With `SIGKILL` on the CLI, SystemServer and Hybrid sessions kept 18 processes and the lock of the volume. The Binder domain now follows its parent, and all 18 leave within 0.2 s. Each of the 14 M07 apps also ran the same script on Android 15 and on Aether ([AET-070](../../tasks/070-compatibilidade-apps-reais.md#campanha-contra-o-android-de-referência--23122026)): 42 of 42 sessions passed. Session cost per process and system call times are in [AET-043](../../tasks/evidencias/043/README.md#sessão-por-etapa-e-por-processo--23122026), and event to screen times in [AET-142](../../tasks/142-janelas.md#do-evento-à-tela--23122026). A single key takes 46.8 ms at the median and 67.1 ms at p95. Full suite: 1234 passed, 0 failed, 20 ignored (`run-20261223-075652.HrfOcZow`).

**2026-12-23 · [AET-193](../../tasks/193-provedor-de-midia.md) · Apps hear when a photo appears, changes or goes away.** The session follows the shared folder with the file events of macOS and announces each difference as `MediaProvider` does, including changes made by the Finder. The Storage Probe has a new media section: with access to all files, 66 of 72 lines match Android 15, and all three observer lines do (`activity-9950460f`). Without that access an app still cannot create files in the public folders ([AET-195](../../tasks/195-gravar-em-pastas-publicas.md)). Full suite: 1233 passed, no failures (`run-20261223-051049.JYpmAx2h`).

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#perfect-com-um-limite-de-outro-marco) · All 14 M07 apps are Perfect.** Fossify Gallery, Notes and File Manager closed their batteries. Medians of five launches, and touch to image over 42 taps:

| App | First frame (ms) | Idle (MiB) | Touch p50 / p95 (ms) |
| --- | --- | --- | --- |
| Gallery | 4267 (4238 to 4494) | 268 | 12.5 / 73.6 |
| Notes 1.7.0 | 3272 (3145 to 3393) | 296 | 17.0 / 58.9 |
| File Manager | 3660 (3490 to 4244) | 235 | 17.0 / 50.4 |

Storage is shared between apps: a text edited in File Manager opens in Markor with the same content, and a photo saved by Gallery shows up in File Manager. Notes does not print (M16), and Gallery shows no video image yet (M08).

Playing a video closed Gallery. The codec service returned no list, and the Android library aborted while looking for hardware codecs by itself. The service now returns an empty list. Before: `activity-4f3de265`. After: `activity-8bd8b54d`.

**2026-12-23 · [AET-172](../../tasks/172-navegacao-local.md#abrir-um-arquivo-num-programa-do-mac--23122026) · A file opens in a Mac program.** `ACTION_VIEW` now hands a read-only copy to the default program of the Mac, and "Open with" lists the installed ones. Only images, audio, video, PDF and plain text are accepted, and only right after a click ([ADR 101](../decisions/decisoes.md#adr-101--abrir-um-arquivo-do-convidado-num-programa-do-mac)). Scripted sessions record the chosen program without opening it, so a real click is still to be checked.

Full suite: 1229 passed, no failures (`run-20261223-045952.WLHWR8Od`). M00 not run yet.

**2026-12-23 · [AET-172](../../tasks/172-navegacao-local.md) · Resizing the window reaches the app as configuration.** The Activity now gets the size of the Mac window the way a floating task does on Android 15. It is told through `onConfigurationChanged`, or recreated when it does not handle the change and the size crosses a limit its resources use. In Fossify Gallery the photo stays centered in a short window and in full screen. The [decision](../decisions/decisoes.md#adr-100--tamanho-da-janela-na-configuração-da-activity) awaits review.

Twelve window scripts from 10 apps passed again. The 428 activity and display tests pass and Clippy is clean. Full suite: 1227 passed, no failures (`run-20261223-041116.qiqq5FsY`).

**2026-12-23 · [AET-194](../../tasks/194-renderizador-original.md) · Apps draw with the original GPU renderer.** The visual worker no longer turns off hardware rendering, so HWUI runs on ANGLE and Metal as it does on a phone. Animated GIFs, `Config.HARDWARE` bitmaps, blur, elevation shadows and the text magnifier now work. The Render Probe gives the same 18 results on Android 15 and on Aether. On CalcYou, touch to image went from p50 18.5 and 19.5 ms to 12.0 and 13.7 ms, and p95 from 65.9 and 53.5 ms to 37.9 and 37.7 ms. First frame stayed in the same range (3494 ms), and idle memory grew by about 22 MiB.

Repeating 57 approved scripts from 11 apps found two regressions, both fixed: resizing a window closed the session, and a covered screen kept a focus highlight.

**2026-12-23 · [AET-172](../../tasks/172-navegacao-local.md) · An implicit intent can open a screen of the same app.** `startActivity` now compares action, categories, type and scheme with the filters of the app, as `IntentFilter.match` does. The Edit button of Fossify Gallery opens its editor, which crops, filters and saves a new photo. When several screens match, or a filter depends on a host or a path, nothing opens yet.

Full suite: 1226 passed, no failures (`run-20261223-032526.d2jri5bj`), before the focus highlight fix. The 191 display tests passed after it.

**2026-12-23 · [AET-193](../../tasks/193-provedor-de-midia.md) · Fossify Gallery lists photos.** The shared storage now answers `MediaStore`. The Gallery home screen matches Android 15 with the same photos, and opening, swiping and reading the properties of a photo work (`activity-1bedca0c`, `activity-445680d2`). Scanning and querying a folder of 10,000 photos takes about 37 ms. Raw clock 4 is also supported, because the GIF library closed the app without it. Full suite: 1220 passed, no failures (`run-20261223-021405.VNuU0MBF`). Animated GIFs showed a black screen until AET-194.

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#perfect-com-um-limite-de-outro-marco) · Eleven of fourteen M07 apps are Perfect.** Markor closed its battery: first frame in 3224 ms (2917 to 3477, five runs), 414 MiB idle, touch to image p50 38.4 ms and p95 55.0 ms. The maintainer decided that limits owned by a later milestone do not block the rating, which also promotes Clock You, Fossify Clock and Fossify Calendar. Markor still closes when its HTML preview opens, because it needs a WebView (M16).

`queryContentProviders` now lists the providers of the app itself. Without it, sharing a file from Markor did nothing. Before: `activity-38f8936ca76fcc5d738dcbb7f5391868`. After: `activity-af8c5b4efb2aa9754cbed2d849b2cee6`.

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md), [AET-172](../../tasks/172-navegacao-local.md) · Markor changes to the dark theme and keeps it.** Three contracts now follow Android 15, compared on the reference with the same steps:

| Contract | Before | Now |
| --- | --- | --- |
| `startActivity` from an Activity that already finished | `SecurityException`, the app closed | Opens as if no Activity had asked, and leads back to the same task |
| Back on the last Activity, when the launcher did not open that one | Nothing happened | The app closes |
| New window flags on a covered window | `IllegalArgumentException`, the app closed | Kept, with no focus or touch |

Before: `activity-677a0236fe78a6e2626da2735ff6d32c` and `activity-28879121aa3d03be55fbcd0e5124979c`. After: `activity-569ed374f9a590e3f950b7b45c2ea4dd` and `activity-e7ed53ae20c36059e426d6e4ceed99a4`.

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · Typing in a new Markor note reaches the editor.** Apps got the pointer as touch events and were told there is no touchscreen, so toolbars took the keyboard focus. The answer is now `true`, as on Android 15. Before: `activity-ba6b8c02e74ce7b96b337ab3a3cb0605`, with the text lost. After: `activity-b80ce48d8ffc97bc9b754465e5716cf2`. Telling every window about the touch mode did not fix it.

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · Full suite after the app fixes of the night: 1210 passed, 0 failed, 19 ignored** (`run-20261223-005611.dwLlFNem`). A window under a dialog now also learns when the app leaves touch mode, as on Android 15.

**2026-12-23 · [AET-172](../../tasks/172-navegacao-local.md) · Back works in apps that remove their own task.** Markor closed with an error when leaving a document, because Aether refused `finishAndRemoveTask`. It now follows Android 15. Markor also opens, edits and saves notes in the shared storage. Its HTML preview still closes the app: it needs a WebView, planned for M16.

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · Fossify Calendar passes its battery except for printing.** Importing a file right after allowing a permission did nothing, because the click that opens the Mac file panel had expired while the question was read. It now holds again after Allow. Calendar opens in 3244 ms (3042 to 3445). Printing is planned for M16.

**2026-12-23 · [AET-185](../../tasks/185-notificacoes-macos.md) · Calendar reminders ask for a banner.** A notification with a separate version for the locked screen was read only up to it, so its channel was missed and it came without an alert. It is now read to the end.

**2026-12-23 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · Fossify Clock finished its battery except for sound.** Alarm, timer, world clocks, export, import, language and dark theme all pass. It opens in 3283 ms (3160 to 5353). It stays Usable, like Clock You, until audio arrives in M08.

**2026-12-22 · [AET-185](../../tasks/185-notificacoes-macos.md) · Alarms of Fossify Clock now notify.** Its alarm is the notification of a foreground service, which Aether dropped, so it went off with no sign at all. The notification now goes to the launcher with an alert and leaves with the service. An app that declares `USE_FULL_SCREEN_INTENT` is no longer asked to grant it. The run imitated the launcher, so the alert on the Mac itself is still to be seen.

**2026-12-22 · [AET-172](../../tasks/172-navegacao-local.md#fechar-com-um-diálogo-animando-22122026) · Closing a window while a dialog animates.** The compositor went back to sleep with frames of the dialog still queued, and the app waited for one of those buffers instead of pausing. The session timed out in 7 of 29 closes. With the fix the same script closed cleanly 32 times out of 32.

**2026-12-22 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#bateria-fechada-à-espera-do-som) · Clock You passes everything but sound, and two crashes fixed.** An alarm opens its screen on time but stays silent, because audio playback belongs to M08, so the app remains Usable. A service can now open a screen without an Activity behind it, which ended the session when a timer reached zero. A window that opens while the Mac display is off no longer runs out of attempts to show its first frame. That fix passed its unit control and was not repeated in a real session. Touch to image 20.3 ms (p50) and 57.2 ms (p95), median of five opens 3.20 s.

**2026-12-22 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore) · Calculator++ rated Perfect, 7 of 14, and context menus.** The battery found a crash: every Android context menu opens a window that names another window instead of the Activity, and Aether refused it. It now follows Android 15, and a parent that is hidden, of another app or itself a sub-window is still refused. The app plots a curve, keeps its history, language and theme, and answers a touch in 16.4 ms (p50) and 38.0 ms (p95). Median of five opens 2.89 s.

**2026-12-22 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore) · Converter NOW and McSweepy rated Perfect, 6 of 14.** Both passed the eight items of the battery with a real window. Median of five opens 4.77 s and 4.75 s, 480 and 361 MiB at rest, touch to screen 47.8 and 56.7 ms (p50), 77.3 and 72.2 ms (p95). The share picker of the Mac opened with the exported settings file. Live currency rates stay in M11. The notification prompt no longer says that Aether does not deliver notifications.

**2026-12-22 · [AET-183](../../tasks/183-apps-flutter.md) · Sharing a file with a chooser callback.** Converter NOW could not export its settings: a chooser that asks to be told the choice carries a `PendingIntent`, and Aether refused the whole request. It is now accepted only in that field and only when it is a live one of the same app. The exported file reaches the Mac; the native picker still has to be seen by a person. Aether Settings also says what happens when a permission is not set, and its All Files choice was checked in the app ([AET-188](../../tasks/188-armazenamento-compartilhado.md)). Full suite: 1203 passed, 0 failed (`run-20261222-221654.LYHYbv2S`).

**2026-12-22 · [AET-191](../../tasks/191-informacoes-do-proprio-pacote.md#provedor-com-authority-em-recurso) · Provider authorities written as a resource.** An app was refused when its manifest took a provider authority from a string resource. Aether now reads it from the app's own resource table. Material Files gets past this point and stops at the next cause, an exported provider. AntennaPod and VLC still stop earlier for other reasons. Full suite: 1202 passed, 0 failed.

**2026-12-22 · [AET-192](../../tasks/192-reabrir-telas-da-tarefa.md) · Opening a screen that is already in the task (in progress).** `onNewIntent`, `CLEAR_TOP`, `SINGLE_TOP` and `CLEAR_TASK` used to be refused, and a tapped notification never sent its Activity intent. All of them are implemented and covered by unit tests. A probe runs 17 cases on Android 15 and on Aether, and the callbacks are the same, in the same order. The 14 apps of the milestone opened for 8 seconds in a window with no fatal error. A tap on a real notification is still to be tested. Full suite: 1202 passed, 0 failed.

**2026-12-22 · [AET-191](../../tasks/191-informacoes-do-proprio-pacote.md) · What an app asks about its own package.** `getPackageInfo` now lists components, permissions with their current state, and the signing certificate, and eight short package questions have an answer. 22 of 24 lines match Android. All 14 apps of the milestone get the full answer. Four of them had screens that Aether refused because of `singleInstance` or a task affinity that starts with a dot; both are accepted now, still without a test in a window. Full suite: 1199 passed, 0 failed.

**2026-12-22 · [AET-190](../../tasks/190-servicos-pedidos-por-apps.md) · System services that ordinary apps expect.** One APK asks 255 questions on Android and on Aether. Asking for the sensors used to block an app for up to six minutes. Fourteen missing services now answer as a device without the feature does, and apps get a stable device ID, the memory of the Mac, the display list and the battery state. 93 of 142 services and 88 of 113 calls match Android; the rest is documented. No cost was visible when opening an app. Full suite: 1197 passed, 0 failed.

**2026-12-22 · [AET-172](../../tasks/172-navegacao-local.md#serviços-que-os-apps-pedem-ao-abrir-22122026) · Two services that apps asked for and did not get.** Apps can now read the night mode through `UiModeManager` and are told that no spell checker is installed. Opening the default alarm sound says that there is no file instead of an unsupported operation. The 14 apps of the milestone were opened with the screen locked and none had a fatal error, which does not count as approval. Full suite: 1195 passed, 0 failed.

**2026-12-22 · [AET-188](../../tasks/188-armazenamento-compartilhado.md) · One storage probe, run on Android and on Aether.** The same APK prints 59 storage contracts on both. It showed that no real app could create a file in the shared storage, which the local tests had missed, and that setting a file date, copying with attributes, making a symbolic link or opening a local server socket ended the app. Creating files, setting dates and copying attributes now work. Links and local sockets are refused instead of ending the app. Apps can also map their own files. With the access to all files 54 lines match and the other 5 are documented. Full suite: 1194 passed, 0 failed.

**2026-12-22 · [AET-188](../../tasks/188-armazenamento-compartilhado.md) · Apps notice when a folder changes.** `FileObserver` works on app files and on the shared storage. Local tests expect the event sequence that the reference Android 15 printed for the same steps, and changes made in the Finder are reported too. Markor used to crash here and now runs up to the locked screen without a fatal error. Twelve public API bindings were added with no measurable cost at startup. Full suite: 1192 passed, 0 failed.

**2026-12-22 · [AET-189](../../tasks/189-descritores-herdados.md) · Children hold only what they are given.** On macOS a socket is born inheritable, so a process started by another thread could keep a channel that was not its own. Aether now closes everything that it does not hand over. This was also the main cause of the intermittent tests: 48 of 48 parallel runs of the library pass, where 3 of 8 failed before. Full suite: 1186 passed, 0 failed.

**2026-12-22 · [AET-188](../../tasks/188-armazenamento-compartilhado.md) · Storage shared by the apps.** Apps now have `/storage/emulated/0`, one folder that Aether owns and all installed apps share. Each app reaches its own directories there. The rest needs the "All Files" access in Aether Settings, and the macOS sandbox enforces the same line. Contract and sandbox tests pass. Markor, Fossify Gallery and File Manager still have to be opened with it, because the Mac screen was locked.

**2026-12-22 · [AET-183](../../tasks/183-apps-flutter.md) · Files shared from apps to the Mac.** An app can now share files of its own, not only text. The session asks the app's provider to open each file, answers that provider's permission question and nothing else, and hands private copies to the macOS share picker after a click. Contract tests and refusals pass. The run with a real app is still pending because the Mac screen was locked. The same day, McSweepy was played to a win and into its next stage.

**2026-12-22 · [AET-043](../../tasks/043-bench-sessao.md) · Shared font map and fonts on demand.** An app used to verify and open all 208 system fonts, 85 MB, before its first frame. QuickCore now hands it the font map the original FontManagerService made, and each font is verified when it is first opened. The Counter opens 2 of them and starts 110 ms sooner (2.11 to 1.98 s, 6 of 6 pairs; 57 ms, 4 of 6, in the first series). Thirteen scripts, emoji and seven families draw the same pixels. 1173 Rust tests pass.

**2026-12-22 · [AET-137](../../tasks/137-gestos.md) · Frame buffers stay mapped.** The graphics mapper mapped and unmapped the whole buffer for every frame. It now keeps the mapping until the buffer is freed: copying a 1080x2400 frame costs 1.3 ms of CPU instead of 3.2. Click latency did not change. The host proof and 1171 Rust tests pass. The Android reference run gives the same result.

**2026-12-22 · [AET-137](../../tasks/137-gestos.md), [AET-043](../../tasks/043-bench-sessao.md) · Clicks after a rest and parallel file checks.** After two idle seconds macOS dropped the first frames of a click. The window now presents its current image again on input: session medians went from 84–105 ms to 69–81 ms. The app worker checks its pinned files four at a time, and the Counter opens 71 ms sooner (2.10 to 2.04 s, better in 6 of 6 pairs). 1171 Rust tests pass.

**2026-12-22 · [AET-137](../../tasks/137-gestos.md), [AET-043](../../tasks/043-bench-sessao.md) · Clicks and opening on a quiet Mac.** In QuickCore the Counter shows a click in 37 to 42 ms (median, 240 clicks) and reopens in 2.33 s (median of 5). The first click of a session takes 59 to 97 ms, and the wait is before the new frame arrives. The 16 ms target is not met.

**2026-12-22 · [AET-149](../../tasks/149-confinamento-hospedado.md) · Closing a covered window while the app draws.** Five covered closings ended in order. The same code without the correction refused the app's frames and blocked it before its pause on the third try (run-20261222-171436.kNnZnIBJ). The admission profile for third-party APKs is now written down in [AET-062](../../tasks/062-admissao-apks-terceiros.md#perfil-admitido).

**2026-12-22 · [AET-050](../../tasks/050-flutter-apk-release.md) · Our own Flutter app runs in release.** A Dart AOT counter opens, counts taps, keeps its state in another window size and opens again. It exposed a drawing defect: large shapes came out inverted in the first frame after a resize. The graphics provider now clears the stencil of each new surface, and a host test covers it.

**2026-12-22 · [AET-135](../../tasks/135-cliente.md) · The Rust launch client also saves CPU in Hybrid.** Five pairs, median 7.55 s of CPU against 7.88 s with the original ART client, and the ranges do not cross. Opening time did not change.

**2026-12-22 · [AET-172](../../tasks/172-navegacao-local.md) · Apps can end their own process.** `Process.killProcess` and `System.exit(0)` close the window without a notice and the session ends with code 0. An uncaught exception or `SIGABRT` is still a failure. The new `leave` case passed five openings in a row. The suite passed 1170 tests with 18 ignored (run-20261222-163143.2RJYguW2). `aether list installed` now reports an app as open when it still uses a volume from before the `.aet` folder.

**2026-12-22 · [AET-186](../../tasks/186-pasta-essentials.md) · Build inputs moved to `essentials/`.** Test results no longer share a folder with the framework, the ART and the laboratory apps. Workers read the new folder and macOS denies them the installed apps inside it. The six runtime libraries rebuild byte for byte. The suite passed 1169 tests with 18 ignored (run-20261222-161315.WuLdkTnK), the System UI campaign passed 4 of 4 and an installed laboratory app reopened. Only ten batches and ten loose sessions stay, with no exceptions. Launchers installed before the move need the release CLI rebuilt.

**2026-12-22 · [AET-182](../../tasks/182-configuracoes-android.md) · Taking a permission back while the app is open.** Aether Settings asks whether to close the app. "Later" leaves it open and "Close App" ends the session with code 0. The management script passed with an installed Fossify Clock.

**2026-12-22 · Branch `quickcore/aet-169-fmt` joined main.** The suite passed 1168 tests with 18 ignored (run-20261222-160203.5aNH3Xfp), and seven tests that used to be ignored now run. The System UI campaign passed 4 of 4 before the last test fixes. The M07 audit found five code fixes of 21 December that had never been merged: Binder readers wait outside the process channel, futexes wait on writable private file pages, an install waits for the user record, and two test fixes. Their original entries follow under 21 December. The refusal of nice 1 to 19 that they mention was lifted in build 108.

### Build 119 · Settings administration and System UI fixture (22 Dec 2026)

[Aether Settings](../../tasks/182-configuracoes-android.md#resultado) now closes, clears and uninstalls apps, shows real storage and lists development environments, all through the CLI. The real window passed the management script with an installed Fossify Clock. Opening an app from its button still needs a check with the real launcher. The new [System UI Probe](../../tasks/142-janelas.md) passed native full screen, four window shapes, the toast and the notification (4 of 4 cases). In full screen the picture is magnified 1.9 times, because the Android screen stops at 1080×2400. The suite passed 1159 tests with 25 ignored (run-20261222-154943.lKJ44GyH). M00 did not run.

**2026-12-22 · [Context Mode tools](../../tools/context/README.md) · Replacing one file no longer scans the whole index.** The server deleted rows by an unindexed column while it held the write lock, so three files took 708 s and other processes failed with `database is locked`. With an index by source, one file takes 1.2 s. `status` and `stats` no longer wait for a running sync. The isolated validator passed (run-20261222-153321.LZ3l2Qwy).

**2026-12-22 · [AET-182](../../tasks/182-configuracoes-android.md#resultado) · Apps can ask for permission.** `requestPermissions` now shows a Mac sheet, records the answer and returns it to the Activity that asked, and the live session follows it. With it allowed, the Fossify Clock stopwatch starts and runs. The library suite passed 972 tests with 22 ignored. A second refusal is final and reopening asks nothing. Exact alarms are now a choice in Aether Settings, and Clock You stops asking for them once allowed. The sheet was answered by the audit, not by a person. Android notifications are accepted but not shown on the Mac. M00 and the full regression did not run.

### AET-172 batch 9, build 118 (22 Dec 2026)

Saving a file no longer ends the session. Unitto, Calendar, Fossify Clock and Clock You open the chosen file for writing alone, and macOS denies `fstat` to a sandboxed process that holds such a descriptor, so the export stayed empty and the app closed. The host now opens the document for reading too, while the app still sees write only. The Calculator++ plotter now draws, moves and zooms its axes. The Fossify Clock timer posts its notification, with its button, to the launcher at zero, and a tap, a dismissal or a button travels back to the app. No banner of an Android app has been seen on the Mac yet. Clock You and File Manager no longer close when they open a special access screen. Unitto had earned Perfect while its backup was broken, because the battery did not cover it. The suite passed 1151 tests with 2 failing and 24 ignored. Both pass 40 of 40 alone, and repeated runs fail in a different test each time, with or without the new ones, so the intermittent failures stay open. M00 and the full regression did not run. [Task and evidence](../../tasks/172-navegacao-local.md#sétima-parte--build-118)

### AET-172 batch 9, build 117 (22 Dec 2026)

Closing a Flutter app no longer times out: Converter NOW closed cleanly in 6 of 6 runs, against 3 failures in 8 before. It converts a length both ways and opens again. McSweepy flags, plays and starts a new round. The graphics bridge now answers OpenGL ES 1.1 and the Java EGL classes, and offers configurations without alpha, which the `GLSurfaceView` of Calculator++ asks for. The driver tests pass. The plotter has not been seen working in the app yet. The Fossify Clock timer counts down correctly, but shows an error instead of a notice at zero, because the Binder broker refuses a notification that carries a PendingIntent. The fix is in [AET-185](../../tasks/185-notificacoes-macos.md). M07 now needs 16 Perfect apps instead of 18: Currencies waits for the network in M11 and Music Player for audio in M08. The suite passed 1144 tests with 1 failing and 24 ignored (`run-20261222-114413.qltqurXr`). The failing window test then passed 100 of 100 alone and 4 of 4 library runs. Clippy and the build without features are clean. M00 was not repeated.

A first [installer package](../../tasks/184-instalador-publico.md) builds locally, unsigned. It cannot serve another Mac yet, because the runtime still opens its Android files by the path of the checkout.

### AET-172 batch 9, build 116 (22 Dec 2026)

Fossify Calculator, CalcYou, Unitto and OpenCalculator are the first four apps to pass the whole battery and earn Perfect on QuickCore, out of the 18 that M07 needs. Apps can now change their own language through `LocaleManager`, live, and keep it. Keeping it needed the state of components an app turns on by itself, which is now stored per package. One odd tag no longer rejects the whole language list of four Fossify apps. Opening takes a median of 3.4 to 3.9 s on an 8 GB Mac that was swapping, and idle memory is 148 to 203 MiB. The suite passed 1074 tests with none failing and 24 ignored. M00 was not repeated, and the integrated M07 validation still has to confirm the four. Evidence per item: [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore). What the other apps wait for: [AET-172](../../tasks/172-navegacao-local.md#quinta-parte--build-116).

### AET-172 batch 9, build 115 (22 Dec 2026)

Changing the theme of OpenCalculator now works live. The app closes its settings, opens them again and recreates the calculator underneath, and each of the three used to end the session. A screen opened by one that is closing takes its place, a covered screen can replace its own hidden window, and the last frame stays up while any screen recreates itself. The dynamic colors now match the reference device: 97 of 221 had differed. Calculator++ leaves its settings without crashing and Unitto can offer to create an event. No app is Perfect yet. The suite passed 1073 tests with none failing and 24 ignored. M00 was not repeated. Evidence and limits: [AET-172, batch 9](../../tasks/172-navegacao-local.md#quarta-parte--build-115).

### AET-172 batch 9, build 114 (22 Dec 2026)

A dialog under another one could no longer return its buffers, so the app ran out of them and hung until the window gave up closing. Fossify Clock failed that way and now closes cleanly in three runs out of three. An app can now send its own PendingIntents to its services and receivers, including the receivers in its manifest, and its alarms fire while it runs. Unit tests cover the delivery. No real app has fired an alarm yet: Fossify Clock first wants the notification permission and Clock You the exact alarm access, both in AET-182. Clock You counts down a timer, Calculator++ keeps its history across launches, and Unitto and CalcYou agree on temperatures. No app is Perfect yet. The suite passed 1067 tests with none failing and 24 ignored. M00 was not repeated. Evidence and limits: [AET-172, batch 9](../../tasks/172-navegacao-local.md#terceira-parte--build-114).

### AET-172 batch 9, build 113 (22 Dec 2026)

Build 113 answers the services an app runs for itself. Services of the app start, bind, publish and stop inside its own process, and a receiver it registers gets the broadcasts it sends. Clock You runs and pauses its stopwatch, the converter of Unitto opens, and the new alarm and new timer dialogs of Fossify Clock no longer hang. Escape and Command-[ go back. The clock dialogs waited forever for the audio services, which now answer without any sound output. Fossify Clock still asks for the notification permission before it starts anything, and Music Player stops at the missing `media_session` service. No app is Perfect yet. The suite passed 1064 tests with none failing and 24 ignored. An earlier run beside Clippy failed two tests that wait for system events. M00 was not repeated. Evidence and limits: [AET-172, batch 9](../../tasks/172-navegacao-local.md#lote-9--apps-que-não-abriam-e-baterias-seguintes--build-113).

Fossify Clock and OpenCalculator now open in QuickCore, and Currencies survives closing its menu and reports a missing connection instead of a missing permission. The suite passed 1056 tests with 24 ignored. Unitto's converter and the new alarm and timer screens of Fossify Clock still end the session. [Task and evidence](../../tasks/172-navegacao-local.md)

**2026-12-22 · [AET-172](../../tasks/172-navegacao-local.md#lote-8--tamanho-da-janela-e-bateria-do-notes--build-112) · Build 112, window size across screens.** The size of the Mac window now follows the app through menus, dialogs and new screens. Before, resizing with a menu open froze the window, and a resized window ended the app when it opened another screen or came back from one. A dialog may grow with its content, which a checklist with two items needs. Notes passed checklist, PIN, rename, dark theme, language, focus loss and relaunch from scripted input. Printing needs WebView and is still missing, so Notes is not Perfect. Median of three opens 3.00 s, 204 MiB at rest, input to screen 45.6 ms (p50) and 47.9 ms (p95) over 36 scripted events, with the audit binary on a Mac under swap. Counter resized in the three regimes. Suite 1055 passed, 0 failed, 24 ignored (`run-20261222-015337.novYsecn`).

**2026-12-22 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-7--build-111) · Build 111, share text and open or save files on the Mac.** An app can hand text to the Mac share menu and ask for a file through the native open and save panels. It sees an opaque URI, never a path, and reaches only the chosen file. Notes imported a file with accents, exported a note and kept a note linked to a file, which it edited again after a relaunch. Dialogs now stack over dialogs, menus and covered screens, which unblocked Markor and the Calculator++ setup. An app may copy a bitmap to shared memory without a new sandbox grant, which fixed a native crash when Notes published a shortcut. Shortcuts are never shown, as on a launcher without support. Scripts answered the panels. No one opened them by hand. Full suite 1054 passed, 0 failed, 24 ignored (011252.bDadcmhU), Clippy 011720.h2av17m3 and 011720.fTOe9dS7. Eight app flows were repeated on the audit binary. Fast typing in the Notes search sent letters to the note, not yet compared with the reference. No app is rated Perfect. Counter, Hybrid, SystemServer and M00 were not repeated.

**2026-12-22 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-6--build-110) · Build 110, text editing in Notes.** Tapping a field that already has text no longer ends the app. The cursor handle, both selection handles and the selection toolbar appear over the window without taking its focus. Copy, cut and paste work within a session and never reach the Mac clipboard. Accented letters, a held delete key and the scroll wheel work, all from scripted events. A dead key on a physical keyboard was not tested. The text stays between launches. The settings tables of a new r1 user are now read whole instead of key by key. Local suite 949/949 with 22 ignored (000614.27svCwhB), Clippy 000548.SyKSQ7f5 and 000548.sYtYWNm0. Notes, CalcYou and Unitto ran on the final audit binary. Six other apps opened on a build without the last two scroll fixes. Dragging a handle still ends the app, because the text magnifier needs surfaces owned by the app and a GLES renderer. No app is rated Perfect. Counter, Hybrid, SystemServer and M00 were not repeated.

- 2026-12-21 · [AET-169 own-thread priority on the Android 15 reference](../../tasks/evidencias/169/prioridade-thread.md#prova-na-referência-21122026). An app thread asked for nice 1, 9, 10, 13, 16 and 19. All six were accepted and returned to 0 exactly. Going from 10 to −2 also works, and Java priorities 1 to 4 give 19, 16, 13 and 10. No request moved the thread to another control group. Aether still refuses 1 to 19, which is what fails `v6-input`. Extending ADR 021 is waiting for the maintainer. Batch `20261221-134039-acc7c77d29`, 1 of 1.

- 2026-12-21 · [AET-130 artd wait and the 60 s install](../../tasks/evidencias/130/espera-artd.md). Idle `artd` threads held the Binder channel of the process while they polled, so its replies waited: 12 of 22 archived installs paused 4 to 32 s, and one hit the 60 s limit. Every Linux reader now waits outside the channel. With three idle readers, one call fell from 16.4 ms to 0.059 ms at the median. Two related defects are fixed: a futex in a writable private file page returned `EFAULT` and made Bionic spin, and a fast install could end the server in the middle of the user record write. Library suite: 726 passed, none ignored, and 895 with keystore. Five alternating real installs: the median pause fell from 3.76 s to 0.073 s, and the full install from 7.75 s to 0.81 s, with no fatal logs in the ten sessions. In one traced headless install, `artd` went from 1,775,372 futex calls and 35 s of CPU to 48 calls and 0.28 s. M00 and M06 not rerun.

- 2026-12-21 · [No ignored tests in the default profile](../research/consolidacao-pos-m06.md). The last six tests that needed the Calculator APK or Android libraries now use a synthetic manifest, versioned capture lines and an owned library. 796 of 796 passed, none ignored. The five Calculator tests also pass against the real APK. The full M00 run is still pending.

**2026-12-21 · [AET-182](../../tasks/182-configuracoes-android.md#resultado) · Permission choices take effect.** A QuickCore opening now grants the runtime permissions the APK requests and the user allowed, and nothing else. Four first openings of the real Gallery: no choice, denied and damaged record answered 0 of 3, allowed opened without asking. It then queried the media provider, which the session refuses, and stayed open without photos. An open app keeps its access, no prompt is shown, and SystemServer sessions ignore the record. Library filter 19 passed with 1 ignored, hidden GUI driver passed, Clippy clean. M00 and the full regression were not run, and the build number was not changed.

**2026-12-21 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-5--build-109) · Build 109, Gallery, Calendar, Clock You and File Manager open.** Each shows its first screen, with no flow tested. The session now publishes `alarm`, `power`, `deviceidle` and `thermalservice`, keeps PendingIntent identity and answers permission requests with the current state, granting nothing. Alarms never fire, a PendingIntent is never sent, a wake lock does not keep the Mac awake and `Runtime.exec` fails with IOException. Java apps follow the time zone of the Mac on QuickCore. A physical key in a text field no longer ends the app, nor does a worker started with a lowered host priority. Those two exceptions match the rare Notes crashes seen in the benchmark. The session also waits for a large process to finish exiting. Local suite 945/945 with 22 ignored (232004.7ztV3SPq), Clippy 232004.hCRCRUvj and 232040.GFzCjSdV. Gallery opened 3/3 and nine other apps opened once more on the final audit binary. Notes still ends when a field that already has text is tapped, because the cursor handle is a non-modal window the session refuses. Benchmark against build 108, five alternating pairs, taken before the last fixes: Currencies 3592 to 3574 ms and Markor 3763 to 3685 ms from CLI to Metal, ranges overlapping. Counter, Hybrid, SystemServer and M00 were not repeated.

**2026-12-21 · [AET-043](../../tasks/043-bench-sessao.md) · concurrent presenter disconnect.** The new control reproduced “not connected” with a complete Java exception already on disk (225946.BzP3oUYH). After reading pending worker output on disconnect, 18 presenter and diagnostics tests passed (230623.xGwJqNMn), including refusal to treat a partial line as a crash. Clippy passed (230654.MOzO6H3O). No functional acceptance claimed.

**2026-12-21 · [AET-182](../../tasks/182-configuracoes-android.md#resultado) · Aether Settings, first version.** A native macOS window in Rust and AppKit lists the runtime permissions each installed Android app requests and records the user's choice through the new `aether permission` command. No session reads the choices yet, and the window says so. Store, CLI, icon and container tests 18/18, application tests 9/9, GUI driver passed over nine real APKs, Clippy clean with warnings denied. M00 and the full regression were not run, and the build number was not changed.

**2026-12-21 · [AET-043](../../tasks/043-bench-sessao.md) · QuickCore benchmark failure reporting.** Build 109 worktree over a1d2a3e4. 13 diagnostics tests passed (225559.c43V97GS), Clippy with keystore, lib and tests passed with warnings denied (225637.RO4PGQGO). Only a matching first Java exception can supply a nested class. No new opening measured. The original Notes cause remains unknown.

**2026-12-21 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-4--build-108) · Build 108, Calculator++, Markor and Unitto open.** Activities can now ask for a result and cover their caller before the first frame. The session publishes `appops`, `jobscheduler` and notification channels for the app's own package. Jobs are never run and `schedule` reports failure. Threads may set any nice value on themselves, and the app process inherits the init environment. First screens of the three apps were checked in snapshots, with no flow tested. Gallery, Calendar, Clock You and File Manager still stop, each at a recorded point. Local suite 935/935 with 22 ignored (215736.apcNG0S7), Clippy 215626.anYQ1Ui3 and 215608.iUmQoUBP. Notes, CalcYou, Calculator, Currencies and Unit Converter Ultimate still open on the audit binary. Counter, Hybrid, SystemServer and M00 were not repeated.

**2026-12-21 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-3--build-107) · Fix on top of build 107.** Reading the system or secure settings table ended the whole session, because the broker admitted the generation region only for the global table. It now admits the three reads and still refuses writes, listings and other nodes. Binder and settings tests 167/167 (213300.68T5XqqM), Clippy 213409.qcZ8PUXm. Calculator++ and Fossify File Manager get past that point and stop later. Notes still opens.

**2026-12-21 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-3--build-107) · Build 107, live language and two more apps.** Choosing an application language now relaunches the Activity at once and survives the next launch. The Calculator used to stop on its next launch after the choice, because storage compared the volume with the app language instead of the system one. Dialogs may arrive before their base window or while their menu is still open. Typed metadata, own ServiceInfo, more Activity attributes and the system and secure settings tables follow r1. Currencies and Unit Converter Ultimate open for the first time, with flows still untested. Seven other apps now run their own code and stop at a named contract. Release 212856.IKlIx66t, serial suite 924/924 (212736.9e8APvLF), Clippy 212824.kdjiJQTv and 212824.NI11xVCl. Notes, CalcYou and Calculator still open. Counter, Hybrid, SystemServer and M00 were not run.

**2026-12-21 · [M07 acceptance](../roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local).** The milestone generator check (212817.Z4XRHm5u) and local website check (212817.dMNr9pDl) passed with the additional requirement of 18 distinct Perfect apps on QuickCore. Regeneration also picked up the existing AET-077 status change. No app ratings changed.

**2026-12-21 · [AET-154 · Approved cohorts](../roadmap/coortes-pos-m06.md).** The maintainer approved the ten replacements. Notes moved from M10 to M07. Rebuilt the original index byte-for-byte from the frozen input (205208.FEvtqdzG) and regenerated the audit (205208.a2J4SIb4). Verified 100 distinct IDs, 10 per milestone, all pinned versions, 10 separate controls, 74 positive preflights and 675 static Binder pairs including 618 in the positive subset (205221.ShhKbG9g). Dashboard harness 205221.TVn2qtcc and local portal 205138.CnHGI1LN passed. No runtime acceptance or change in compatibility ratings.

**2026-12-21 · [M07–M16 portfolio audit](../../tasks/evidencias/154/auditoria/README.md) · CLI 0.15.0+106.** Verified the exact hashes, package names and version codes of all 100 candidates and 51 alternatives. Preflight accepted 69 original APKs (203502.xuEgOBki, additional candidates 203852.aWx4VUD6). Static framework tracing mapped 608 distinct interface/method pairs. Five proposed replacements and an earlier Notes slot retained the original set and raised the count to 675. No APK execution, runtime Binder measurement or change to the roadmap. Report generation 204731.Rse8WkCb, four dashboard scenarios and 351 detail views checked in a JS harness 204743.1yaSfhMh, archive and matrix verification 204756.GNkZWZff.

**2026-12-21 · [AET-172](../../tasks/172-navegacao-local.md#abertura-de-apks-androidx--plano-de-21122026) · AndroidX APKs past our own refusals.** On top of build 106. QuickCore now carries the optional Java library proof into the session, binds several private providers in r1 order, accepts ordinary launcher filters and own exported destinations. Seven APKs that Aether used to refuse now run their own code, and each stops at a named missing contract. No new app opens yet. An uncaught exception ends the session in 3 to 4 s instead of 23 s. Crash panel copy, report, reopen and close verified with a real crash (204516.c7rvzMKO). Release 204400.TdNR08PS, unit suite 917/917 serially (204315.KEswZ1EE), Clippy 204345.SpsQSGzB and 204352.aCpxIY4c. Notes, Calculator and Counter still pass. The library proof costs about 230 ms per launch for apps that declare them (204608.ctQijBF8). SystemServer and M00 not run.

**2026-12-21 · [AET-077](../../tasks/077-tipos-e-instalador-macos.md) · Build 106.** Local evidence-run IDs. Release 202023.MykZmWMj and Clippy 202239.LgM7Fw3c passed. Native test bundle 202315.iDzN12E4, welcome panel and two independent reviews 202323.0mvxxhUO. Invalid input and changed bytes rejected, confirmed install isolated in 202355.uKqgNxqk. Signed Installer 202357.8VWdeRX6, APK association 202402.wDeYPWLI and default open 202424.3q1ud30z verified. Physical drop and full manual install remain unverified.

**2026-12-21 · [AET-172](../../tasks/172-navegacao-local.md#fechamento-com-a-janela-coberta--plano-de-21122026) · Closing a covered window.** On top of build 105. Notes in a disposable HOME, covered by another window, used to fail its close after 14.5 s with exit 3 (201007.Oce0vVY1). It now exits 0 in 8.2 to 8.9 s, 3/3, returning the undisplayed frame to its producer without a receipt (201132.8IWzKZSu, 201153.7EYPnSMy, 201924.I7cwggOP). Uncovered control 3/3. Counter closed cleanly under QuickCore and Hybrid. AppKit control 201336.sJHcLR7X, Clippy 201358.t1DNOEVF and 201412.ASsAItsc, unit suite 914/914 serially. Two unrelated unit tests are intermittent in parallel, one of them confirmed on the unmodified base. `list apps` no longer lets an old laboratory record hide an installed .aet folder (201214.dclTnBpI). M00 not run.

**2026-12-21 · [AET-079](../../tasks/079-launcher-macos.md) · Build 105.** Release 200601.zwAoenJY, Clippy 200625.s0BrtFEr, signed bundle unit test 200640.dGNNajGR. Desktop icon and launcher hint controls passed in 200759.VaKz7tPI. In 200730.EAQD2O6N two installs per APK produced two signed launchers with labels matching SDK 35 aapt. Upgraded the existing launchers after comparing build 104 copies, icons and identifiers. Spotlight returned Calculator and Notes in ~/Applications. Dock appearance not visually tested.

**2026-12-21 · [Launcher discovery](../../tasks/079-launcher-macos.md).** Spotlight matched 17 Aether bundles. Archived 13 lab launchers and one byte-identical Studio build outside application discovery. A repeat query returned only the three installed apps. All three passed strict signature verification. No Android data changed.

**2026-12-21 · Build 104 · [Session admission](../../tasks/062-admissao-apks-terceiros.md) and [Aether Crash](../../tasks/079-launcher-macos.md).** Local evidence-run IDs (20261221) on Apple Silicon. Release 195209.fqBRAEUX, Clippy 195158.pcLrJUu6, 87 passed and 5 ignored 195300.DsNz4dOa, installation controls 195440.s98gMNYw. Native panel with synthetic stack and launcher checks 195231.qxPwrZpI / 195232.FacaeWYC. Signed launcher replacements 195914.xAadk51a / 195914.9WjfUnPO. Isolated QuickCore Calculator presented six frames (195343.4JQJIygZ). Notes reached MainActivity after MIME, singleTask and SQLite settings changes. 195412.h5Fj2eWb presented 34 frames and exited cleanly. 195327.bsuYGoql, 195503.DXqBbHnS and 195610.CV6dFHHX failed on shutdown despite presentation. No differential acceptance or M00 claim.

### M07 · Initial singleTask intent (21/12/2026)

[AET-062](../../tasks/062-admissao-apks-terceiros.md). Notes stopped verification changed from exit 3 (140436.tP9iHDSQ) to 0 (140632.NbPlTS4h). Stopped controls 8/8 (140636.2rjYz5Uy), launcher 10/10 (140553.qPwBkhHl), alias and intent 1/1 each (140626.CTvn7pbt, 140617.yHt3JuMP). Debug CLI, formatting and Clippy passed (140617.4O1wvirH, 140659.qsvZ53di, 140700.yIhWqMM3). No guest launch.

### M07 · LaunchServices reopen (21/12/2026)

[Launcher integration](../../tasks/079-launcher-macos.md) passed on macOS ARM64. A second open delivered one request to the original receiver (132524.lFxG1SFq). The AppKit fixture restored its original window, focus and synthetic content and deferred closure before presentation (132526.4u4BLlc0). Direct repeated request control passed (132534.W6Yt1Fcu). Physical Dock interaction with Calculator remains unverified.

### M07 · Incomplete desktop receipts (21/12/2026)

[Build 103](../../tasks/074-instalacao-aet.md). CLI 132203.ym4t7plQ and dashboard 132218.w0IMyHlz built in release mode. Clippy 132153.7tUW1m0N and formatting 132216.88VBHozf passed. CLI listing 3/3 (132230.Tax7StJE), atomic installation 1/1 (132308.WVcFeThj). [Notes](../../tasks/076-execucao-instalada.md) 132307.MmVm1MHn preserved the prior inventory, distinguished missing admission from a malformed receipt and rejected launch. No integrated suite or M00. Website check 130707.GczLC2hd passed and the published data matched the local snapshot at gh-pages f3487f9b.

### M07 · Managed directory launch and admission diagnostics (21/12/2026)

[Build 102](../../tasks/076-execucao-instalada.md). Release CLI 130312.aOiNT9eD, dashboard 130403.Bp8gVud8, Clippy 130308.UFz7vE0W and formatting 130428.lgJeJydi passed. The managed Counter directory launched twice with clean withdrawal. The Notes package stayed installed while all three regimes correctly denied launch before binding. The original launcher matched the reference bundle and the signed Calculator launcher was replaced atomically (130146.b3yRVogF). The existing session was preserved.

### M07 · Dock session control (21/12/2026)

[Build 102](../../tasks/079-launcher-macos.md). The launcher requests reactivation and orderly close through a private pipe. Counter exited while a second application stayed alive. The AppKit fixture restored a minimized window with its focus and value and deferred withdrawal before the first frame. A physical Dock click with live Calculator state remains unverified.

### M07 · Engineering work assigned to app milestones (21/12/2026)

[Allocation and acceptance](../roadmap/decomposicao-169.md#distribuição-da-infraestrutura). All 22 former foundation tasks moved into M07–M16, preserving 20 open and two closed issues. M07 now has one closed task out of 25. Eighteen roadmap tests passed (124052.EhmsFJYo). The native tracker has 17 milestones with no assignment conflicts (124337.71ckNM7s). All 181 board items were checked before removing the unused field option (124331.pRJpwxnY). Final issue and project previews reported no pending writes (124357.gX71AmH2 and 124401.42gtbPF4). This changes planning and reporting only.

### M07 · Calculator startup comparison (21/12/2026)

[QuickCore, builds 100 and 101](../../tasks/evidencias/043/cli.md#calculator--builds-100-e-101-no-quickcore--21122026). Ten interleaved launches on the same prepared volume. Median CLI to Metal decreased from 2159.67 to 2134.58 ms. The difference is small relative to run variability. A separate five-run series on 101 measured 2543.48 ms. No first-install speedup established. The installed Calculator launcher passed signature and icon checks. [Two Dock actions](../../tasks/079-launcher-macos.md) remain open.

### M07 · Recoverable preparation and Dock ownership (21/12/2026)

[Build 101](../../tasks/evidencias/062/cli-isolada-e-launcher.md) (0.13.1). Release CLI 122039.ClV6RJwx, dashboard 122137.pR6Hmhft and formatting 122148.kXpzlpjU passed. Five APKs retained their original digests and produced signed launchers with icons. An unavailable shared profile left the Calculator installed. QuickCore prepared it on launch and reopened the same volume. The bundle executable retained one regular Dock owner and closed cleanly. 19 focused tests passed, two ignored. Both Clippy configurations passed. Finder interaction, animation appearance, cross-regime use and performance remain unverified. An earlier lab build was interrupted by a host hibernation failure and excluded.

### M07 · First QuickCore launch from a directory (21/12/2026)

[Build 100](../../tasks/evidencias/062/cli-isolada-e-launcher.md) (0.13.1). CLI 115854.6gQoQsol and dashboard 115924.96KsOhxj built. The first launch lost the native Settings origin when reopening the provisioned volume. The fix binds that origin to the owner, inode and admitted APK. Fresh and repeat Calculator runs presented six and five frames, revoked and had no fatal errors. An exchanged origin was refused. Final isolated build installed without creating a guest volume, presented five frames on first run and registered a regular Dock presenter (120001.IeoY6WX2, 120001.K87pyK7M). Keystore Clippy and 18 focused tests passed. Finder activation and cross-regime migration remain pending. The portal build 3e4a4b3b is live and its app.js matches the local artifact.

### M07 · Desktop installation, host actions and roadmap (21/12/2026)

[Build 99](../../tasks/evidencias/062/cli-isolada-e-launcher.md) (0.13.0) CLI 115007.eKgIM488 and dashboard 114728.qmi2bIHq built. Five APKs produced five verified directories and five signed launchers in isolated homes (115201.D1Y3aw6G). A storage-only v1 package still failed execution admission as expected. After a disk-full interruption, 51 Rust tests passed with five ignored, three CLI tests passed and both Clippy configurations passed in an isolated build. Finder, Dock and cold launch from a new container need functional evidence. [Calculator](../../tasks/evidencias/169/controles-calculator.md) passed five additional return paths with automatic cancellation or blocked external delivery in audit build 98.

[Roadmap](../roadmap/roadmap.md) controls passed 18/18 (115203.X9F8vBSd). Eighteen native milestones, 122 assignments and 57 cross-cutting tasks verified (114912.aPgWb7Iq). The issue and Project previews found no outstanding edits after synchronization. Portal templates, 85 issue links and 100 candidates passed offline checks (114337.4Ppld04y).

### AET-169 · Package languages and Calculator controls (21/12/2026)

[Calculator](../../tasks/evidencias/169/controles-calculator.md) GitHub and Contributors each returned to 15 (112615.emweAlup, 112713.9i6wxskz). Browser delivery remains untested. [LocaleConfig](../../tasks/evidencias/169/idiomas-calculator.md) matched all 83 AAPT2 entries (112435.0voKeB3I). Build 98 audit and release compiled (112854.3J0qEnYM, 113123.iOOmHsSz). Keystore and default Clippy passed (112954.0Vtf4fy4, 112959.4WnN40Yu) after fixing the save callback type. Directed Rust tests passed 43 with five ignored (113112.8TXHZ0yi). Three offline controls passed (113037.1A1MQQ5E). The native language sheet still needs a visual run.

### AET-169 · Calculator nested navigation and host actions (21/12/2026)

[Build 98](../../tasks/evidencias/169/vinculo-g12.md) (0.12.0) CLI and dashboard built (112218.TUxSxTRV, 112245.KY1dIrZ4). Directed Rust tests passed 144 with four ignored (112250.hMzOKHyM). Default Clippy passed (111616.00zvdPTH). Keystore Clippy still found an unwired locale parser (112303.MaugdIzN). All twelve nested round trips preserved 15. Widget reached its destination. GitHub resolved to a host browser with delivery deliberately blocked in automation. Language selection pending. No differential acceptance.

### AET-169 Calculator navigation and external VIEW (21/12/2026)

[Navigation evidence](../../tasks/evidencias/169/vinculo-g12.md#g124--calculator-navegação-e-github-2112). All three QuickCore round trips passed with the calculation intact (105806.0mItk78i). Two separate GitHub taps failed (105905.SPpHyTcM and 110030.EW58wlyh). The audit build observed VIEW with a StringUri before the private Activity slot rejection. A missing notification service then caused an uncaught exception in Toast.show. Formatting 110049.lEIvHk4A, Activity authority tests 110050.R691vdlX (30 passed, four ignored), audit Clippy 110058.jT7MOXuh. No browser handoff or Perfect acceptance.

### AET-169 Calculator startup and diagnostics (21/12/2026)

[Interleaved QuickCore comparison](../../tasks/evidencias/043/cli.md#comparação-intercalada-da-calculator-no-quickcore), 105306.BRdeqiFC, 10/10 accepted. Median startup rose from 2346.57 to 2519.73 ms under Warning memory pressure. The last build 97 launch took 5290.17 ms, with 2014.47 ms in services before app spawn. No causal attribution. Separate soft-limit comparison 104652.7E4VbtDU had 8/10 valid runs, two rejected for interaction during idle.

Subsequent diagnostics distinguish completion header fields and classify VIEW requests with a non-null URI tag without logging payloads. Formatting 105349.gc6mFmJp, 25 directed intent and scene tests 105552.6xHbHGXb and Clippy with keystore 105617.3pzEPmJm passed. Neither the GitHub click nor a browser handoff was verified.

### AET-169 G11.18 and local development index (21/12/2026)

[Build 97](../../tasks/evidencias/169/hibrido-g11.md#g1118--descritores-do-worker-art-sob-launchd-2112), macOS ARM64. Build 96 exhausted descriptors during ART startup with an inherited soft limit of 256. Raising the soft limit in ART workers alone to 1024 still failed in managed startup. A successful SystemServer sample reached 1217 open descriptors. With a target of 2048 bounded by the inherited hard limit, Counter presented in Hybrid and QuickCore, Calculator in QuickCore. Two SystemServer presentation failures remain. No differential acceptance.

Local evidence-run IDs for 21 December. Readiness 20/20 (103924.6Yi1YsfW), release CLI with keystore (104333.J92sNnWt), dashboard (103955.7BITFLPh). The parallel library run (104003.k1Zwj1e0) failed last_owner_releases_lock_across_exec, which passed alone (104243.cdojOB8g). The final serial run passed 888 with 21 ignored (104420.wwlgs9cy). CLI 13 passed (104607.ugMHqk3j), Clippy both profiles (104614.uRCaSFe3, 104322.APhIH9DQ), formatting and milestones (104823.7Uz8owZL, 104824.Nc13COd6). Serial success does not settle the parallel lock failure.

[Local Context Mode tools](../../tools/context/README.md) at 533c2963. The isolated synchronization checks passed (104846.mm2xv6bn). Verification found 2696 of 2696 eligible files current (104955.d3B6fnBk), with no pending or orphaned files in this worktree. Ten updates took 50.668 s elapsed, 4.866 s CPU, peak individual RSS 113033216 bytes, disk growth 823296 bytes. The shared database used 786804736 bytes (105005.0hKSCC3e). An early hook indexed 2694 files in a separate worktree namespace. Hooks are now scoped to registered trees. These copies await safe cleanup. Compression is not read coverage. No reviewed external AOSP directory was available.

### Core follow-up to the build 96 M06 run (21/12/2026)

The reviewed package pin was stale after the Tethering config change, so `packages()` returned nothing in production. Every product APK was read again from the pinned image (`095943.CvezZvBu`, 3/3) and the pin was renewed. Fourteen of the 20 ignored tests that fail the M00 count now run by default, from versioned capture lines. Library suite: 718 passed and 5 ignored by default, 887 and 21 with keystore. M00 stays failed until the [remaining six](../research/consolidacao-pos-m06.md#saída-do-pós-m06) are decided. The `v6-input` failure is an app asking for nice 10 on its own thread, outside the range approved in ADR 021. [Proposal](../../tasks/evidencias/169/prioridade-thread.md)

- 2026-12-21 · [AET-160/161/162 build 96](../../tasks/evidencias/043/cli.md#build-96). Aether Studio, the shared administrative model and the extended terminal dashboard join `quickcore/aet-169` as 0.11.0 build 96. No runtime behavior change. 24 Studio, 69 model and 55 dashboard tests passed, three ignored. The M00 baseline is not approved: 776 of 776 executed tests passed, but 20 of the 796 planned are ignored. The M06 regression is not approved either: 41 of 46 cases passed, three failed in the runtime and two were blocked. [Causes](../../tasks/161-aether-studio.md#m06-de-21122026).

- 2026-12-21 · [AET-146/157 explicit termination coverage](../../tasks/evidencias/146/memoria-build90.md#recorte-c-de-2112--cobertura-no-término-explícito-de-cinco-workers-planejamento). Five existing long-lived workers sampled before termination, own R6b pinned 20261221-110559-4c22d3a817 1/1, 42/fatal0/drain and all SDK/JNI/Debug/entropy controls, 9→14 paired CPU and energy observations. Previous missing values remained unavailable, strict replay rejected missing pairs. Provider observed CPU214.954 ms and max among samples footprint17.122 MB, no causal regime claim. Hosted import lock2 passed.

- 2026-12-21 · [AET-169 G11.17a storaged measurement](../../tasks/evidencias/169/hibrido-g11.md#g1117a--medida-do-storaged-existente-no-restore-planejamento-2112). Owned restore pinned 20261221-110238-47750081a5 1/1, 43 workers/fatal0, existing storaged offer and first onUserStarted from managed. Live paired sample 8.095 s, CPU3.438 ms, energy11.746 mJ, max observed footprint1.819 MB/one thread, no idle/interrupt wakeups. Prior restore has one sample only and unavailable deltas. Initial incompatible marker and replay retained as failed; corrected producer to existing before_stop convention, original lifecycle oracle preserved. No new service offer or regime performance claim.

- 2026-12-21 · [AET-169 G11.17 virtual device metadata](../../tasks/evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano). Local descriptor test and directed Linux syscall fixture passed fstat/path metadata, readlink EINVAL, closed FD EBADF, entropy reads and null EOF, existing entropy fixture preserved. Owned historical session pinned 20261221-105738-9971818b80 1/1, original EntropyMixer two seed updates, zero read errors, write denied; 42/fatal0/drain/eight SDK and JNI/Debug invariants. Android reference runner built, AVD not run. Clippy/release and dep-info 3/40 passed. Retry storaged/camera audit preserved.

- 2026-12-21 · [AET-147 launcher and Debug evidence](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--ordem-process-e-resultado-debug-próprio-no-painel-planejamento). 28 library + 15 interface tests, three ignored, Clippy/release passed after a style fix. Five real dashboard replays preserved 7 Process registrations, guest Debug total8388608 KiB, getMemoryInfo failure and unavailable PSS/private dirty, explicit matching baseline and older absent fields. Original JNI baseline and E4 retained.

- 2026-12-21 · [AET-156 original Debug memory registrars](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--debuggetmeminfo-e-getmemoryinfo-originais-planejamento). Exact r1 source excerpt and native dependency audit, owned baseline/candidate pinned 20261221-103901-20057fefd4 and 20261221-104228-54dbdb6785 each 1/1; candidate 5537 attempts/59 repeats, 2118 removed, same 5478/2644 methods, 42/fatal0/drain/eight SDK. Debug total 8388608 KiB and short array refusal unchanged, own PID getMemoryInfo false and empty output fields, no PSS measurement. Canonical servers ELF −19792 bytes and 56 weak overlaps, legacy native digest unchanged, Clippy/release and dep-info locks 3/40 passed. AET-146 detailed smaps limitation recorded; visual and M00 pending.

- 2026-12-21 · [AET-156 explicit canonical launcher order](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--i4-ordem-explícita-do-launcher-e-namespaces-planejamento). Removed manual ELF symbol lookup across namespaces; own canonical historical fixture pinned 20261221-103201-ee2bb67d63 1/1, seven original Process registrations in binder OnLoad and seven hosted registrations after its return on the same thread, observed system namespace and boot caller. 5539 attempts/61 repeats, 2116 removed, same 5478/2644 unique sets, 42 workers/fatal0/drain, eight SDK observations. Three legacy queue/Binder/resources controls 3/3, previous launcher/Process reproduced, Clippy/release/default and keystore locks 3/40 passed. Visual/negative integration/M00 pending.

- 2026-12-21 · [AET-147 JNI evidence reader](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--tentativas-de-registro-jni-no-painel-planejamento). Dashboard reads baseline and two approved canonical AET-156 inventories with explicit attempted-registration/context counts, per-VM populations and linked baseline. 27 library + 15 interface tests, three ignored, Clippy/release passed. Actual 7655→5546 attempts and unchanged 5478/2644 unique methods, previous case 5557 with original batch exit1; invalid capture shown failed without metrics, E4 preserved. No inferred ownership or timing.

- 2026-12-21 · [AET-156 residual original registrars](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--registrars-process-e-overlayproperties-restantes-planejamento). Own canonical JNI replay 1/1, pinned 20261221-102042-ad8c15c849. 5546 attempts, 68 repeated attempts, 2109 removed since baseline, exact unique sets 5478/2644, five Process and six OverlayProperties duplicates removed. Eight SDK observations, 42 workers collected, fatal0/drain and Binder1514. Earlier merged stderr line invalidated the first capture and remains preserved as failed. NDK legacy hash unchanged, Clippy default/keystore/diagnostics and release builds passed, dep-info 3/40 and hosted import2. Visual and M00 pending.

- 2026-12-21 · [AET-156 canonical registration reduction](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento). Owned historical SystemServer ART registration attempts fell from 7655 to 5557, repeated attempts 2177 to 79, same 5478 managed and 2644 app unique methods, 18 to 15 complete OnLoads. 42 workers collected/fatal0/drain and eight SDK observations, preserved overrides. Legacy queue/Binder/resource checks passed across targeted retries; corrected reproducible Binder build and exact read-only property projection, earlier failed lots preserved. Release default/keystore and Clippy passed, dep-info locks 3/40, hosted import2. Visual, integrated D–G and M00 pending.

- 2026-12-21 · [AET-156 live JNI inventory](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--inventário-observado-de-tentativas-registernatives-no-art-próprio). Own R6b historical session 1/1, pinned 20261221-094927-8e4e2faa11; app 2644 attempts and unique methods, no repeats, managed 7655 attempts/5478 unique, 1245 methods across registration contexts. 42 workers collected, fatal0, drain and complete Binder count. First missing-app-verbosity lot preserved as failed, corrected explicit own LAB forwarding. ART r1 events precede RegisterNative and identify call context, not function pointers. Duplicate original registrars identified for further C planning.

- 2026-12-21 · [AET-156 static single-owner oracle](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--oráculo-estático-entre-integrações-do-mesmo-papel). Four owned ARM64 16 KiB ELF controls passed for same-role providers, denied cross-role imports, versioned-name and internal overlaps, neutral JNI entrypoints, missing or invalid inputs. Real three-role audit exit0, 28 lines byte-identical to previous inventory, 0 strong overlaps/unresolved, 79 weak overlaps. Runtime registration inventory pending.

- 2026-12-21 · [AET-147 E4/R6c/G7.5b](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--sessões-próprias-e4-r6c-e-g75b-no-painel-planejamento). Dashboard reads three pinned historical headless lots by case and generation, complete Binder summaries 1508/1495/1489 calls, 42 workers each and drain 219.223/260.182/213.358 ms, wire absent/6/8. 25 library and 15 UI tests passed, 3 ignored, Clippy/release passed. Actual textual reads and 55×25 compact PTY passed, prior Counter Q preserved.

- 2026-12-21 · [AET-157 adapter initialization inputs](../../tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--entradas-runtime-na-inicialização-do-adaptador-planejamento-2112). Read-only Python audit of real module import observed two checkout test inputs in hosted mode and 12 in LAB, matching repeated observation. Hosted exception checks and path/write controls 2/2; runtime boot and dependency direction still open.

- 2026-12-21 · [AET-169 G7.5b](../../tasks/evidencias/169/permissoes-g7.md#g75b--consulta-appops-própria-antesdepois-das-recusas-planejamento-2112). Owned historical fixture 1/1, pinned 20261221-092946-06c426b6af, two AppOps checkOperation parcels for own UID10009, op43, mode3. Six denial pairs and eight SDK results preserved, 42 workers collected, fatal0, drain, complete 1489-call report. Parser 4/4. Catalogue and URI/QuickCore offer pending.

- 2026-12-21 · [AET-144 S4/S6](../../tasks/evidencias/144/projecao-vm.md#quinto-recorte-de-2112--objeto-ro-anônimo-de-8-mib-entre-processos-planejamento). Three owned readers of an anonymous 8 MiB read-only shared backing, two at a time, shared VM object with 512 resident/shared pages per reader and zero private. First reader retired, replacement shared the same object and content. Writer released before fork, resize/shared RW refused, all children collected. Single observation 1.158 ms initial copy and 0.892 ms two reader acquisitions, no product-scale result. Five earlier fixture cases preserved.
- 2026-12-21 · [AET-157 production inputs](../../tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--insumos-de-compilação-da-produção). Release builds default and keystore passed, dep-info locks remain 3/40 inputs, parser 2/2. Architecture direction and integrated validation pending.

- 2026-12-21 · [AET-169 R6c](../../tasks/evidencias/169/consumidores-g10.md#r6c--parcel-das-recusas-próprias-planejamento-2112). Pinned own historical R6b warm session 1/1, 20261221-092349-07dd574dd4, six argument-checked no-object Binder pairs for Location, DropBox and UsageStats, exception/exception/typed null in two rounds. Eight SDK observations, 42 workers collected, fatal0, drain, complete Binder count 1495. Parser 3/3 and replay passed. Catalogue consumer and QuickCore offers pending.

- 2026-12-21 · [AET-157 E4](../../tasks/evidencias/157/power-denial.md#e4--drenagem-com-contador-binder-e-estado-do-app-planejamento-2112). Owned warm historical session 1/1, pinned 20261221-092006-ef3c6accff, eight SDK observations, seven lifecycle events, final notice and independent file inventory, 42 workers collected, fatal0, authority exit0. Complete session Binder report: 1508 calls, 198 keys, 100 app-to-system and 7 application-thread callbacks. Counter and batch controls passed. Visual integration and M00 pending.

- 2026-12-21 · [AET-157 E6](../../tasks/evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112). Owned historical SystemServer interruption during original AppOps shutdown and reopening the same volume passed 1/1, pinned lot 20261221-091205-a70e6c9076. 42 workers collected in each case; expected managed SIGKILL, no power publication in the negative case, eight SDK observations and clean drain in the reopen. The first negative lot failed independently on LMKD reconnect and remains preserved. Shutdown parser 6/6, activity parser 5/5, both Clippy profiles passed. Integrated visual and M00 pending.

### AET-157 · Live Shell denial of session power command (21/12/2026)

[Owned property domain](../../tasks/evidencias/157/power-denial.md) `060106.2RYcga4Q` 1/1, Shell status0x24, private 128 KiB area byte-identical, original manager remained alive until planned retirement, broker exit0. Separate diagnostic ELF and unchanged original probe pin after preliminary digest rejection; both Clippy profiles and shutdown parser passed. ShutdownThread interruption/reopen pending.

### AET-125 / AET-149 · Authenticated interrupted package restrictions and cold cache recovery (21/12/2026)

[Recovery](../../tasks/evidencias/149/recuperacao-pm.md) `054643.vnz8CxRm` own historical 1/1 after verified backup-only staging; original PM read backup, SDK eight and seven lifecycle events, protected pairs committed, 42 reaped/fatal0. Original cache-only cold recovery route passes package-cache 8 plus store 6, exact archived Counter read-only `055447.B6jgUgdO` 1/1 authenticated, ABX/codePath match, framework cache cold, unchanged head; same archive rejected without original opening code. Clippy both, release `055457.73DgalBn`. Installed visual run and M00 pending.

### AET-169 · Historical permissioned-read SDK equivalence (21/12/2026)

[R6b](../../tasks/evidencias/169/consumidores-g10.md#r6b--planejamento-de-comparação-histórica-com-o-mesmo-apk-2112) own signed ActivityProbe 0c4a65d1… reference `053734.txg1xdQS` and historical `053742.ZcRMaZQ1` both 1/1, eight equal observations, seven lifecycle events, five denied permissions/app-op3, Location and DropBox denied/UsageStats empty twice. Historical 42 reaped/zero SIGKILL/fatal, custody and withdrawal verified. Unsigned reproduced, R5 pin unchanged, tests 4+3. No new QuickCore offer.

### AET-169 · SDK denial reference for permissioned services (21/12/2026)

[R6](../../tasks/evidencias/169/consumidores-g10.md#r6--fronteiras-de-consultas-sem-permissão-locationdropboxusagestats-planejamento-2112) `053343.CbBDeAQT` 1/1 Android API35. Own target35, five permissions denied, usage app-op default3 before/after, Location/DropBox SecurityException and UsageStats empty in both rounds, own PID logs fatal0, removal confirmed and AVD stopped. Parser and Java compile exit0. Historical/QuickCore and catalog consumers pending.

### AET-146 / AET-147 · Attributed process energy at transition pairs (21/12/2026)

[Darwin V6 evidence](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--contador-de-energia-por-processo-darwin) `052456.SEWyp57W` own child idle0 and busy116732298 nJ, ABI464/offset336. Optional V6 for supervised transition samples (V2 fallback); Rust3, Python5+21, dashboard22+15 (3 ignored), Clippy all three profiles, release. R5 `052847.0GRyYMLI` 1/1, SDK five and wire ten, 42 reaped/fatal0; replay `053047.IpdymBps` 65 observations, nine paired workers, 29717586267 nJ attributed in their intervals. Legacy R5 has nine pairs but zero energy pairs. G/visual pending.

### AET-169 · Network module dynamic symbol candidates (21/12/2026)

[Offline G11.8f](../../tasks/evidencias/169/hibrido-g11.md#g118f--candidatos-de-símbolos-dinâmicos-na-projeção-android-2112-planejamento) `052115.d8rQ74NO` exit0, original image/signatures, liblog matches CAS and Bionic pins. All 152 imports across four ELF members (149 strong, three weak) have a direct candidate by name/version. Parser 2/2. Effective namespace resolution, JNI initialization and identity/host isolation are pending.

### AET-169 · Historical own SDK consumer, five read contracts (21/12/2026)

[R5](../../tasks/evidencias/169/consumidores-g10.md#r5--consumidor-próprio-histórico-de-consultas-sdk-sem-janela-host-planejamento-2112) API35 reference `050025.Dd7NJU4h` and historical SystemServer `051526.imykEpjf` both 1/1, pinned same own APK, all five SDK groups and seven lifecycle events equal. Diagnostic reproduced denied generation region reply/fatal; restricted tracked DeviceConfig request classification to the two observed prefixes for ActivityProbe. Both accepted replies and 42 reaped/zero SIGKILL/fatal. Domain 1/1, settings 9/9, capture 3/3, both Clippy and release, Python 3/3, ten no-object pairs replayed. Preserved failed lots; QuickCore/catalog consumer pending.

### AET-144 · Private COW on read-only regular backing (21/12/2026)

[Owned APFS control](../../tasks/evidencias/144/projecao-vm.md#quarto-recorte-de-2112--cow-de-artefato-regular-somente-leitura-planejamento) `051111.UdTCGnNo` passed all four previous cases plus the COW control. Shared writable mmap and mprotect denied with EACCES, two private writes created two private resident pages; source bytes, identity, surviving and reopened readers unchanged. No production projection or footprint claim.

### AET-062 · Component first-use commit and handoff failure (21/12/2026)

[Owned controls](../../tasks/evidencias/062/prova-instalada-plano.md#recorte-c--fronteira-entre-commit-de-uso-e-handoff-2112) 3/3 and both Clippy profiles. Pre-commit rejection leaves the authenticated stopped state. A successful sealed commit followed by a genuine BrokenPipe leaves the expected active state, rejects a duplicate handoff and replay, and reopens verified replicas. Both owned children collected. Operational isolation/launch still pending.

### AET-146 · Host observation validation in benchmark repetition (21/12/2026)

[CLI consumer](../../tasks/evidencias/146/memoria-build90.md#recorte-c--consumo-da-nova-observação-em-repeat-2112) 7 Rust and 8 Python tests, both Clippy profiles. Repetition now rejects malformed host records, summarises observed byte endpoints and paired cumulative page deltas with independent coverage. Legacy output and missing observations remain valid; G still pending.

### AET-170 · Original Tethering compatibility XML (21/12/2026)

[APEX composition and reference](../../tasks/evidencias/170/tethering-compat.md) includes the pinned XML with unchanged signed resource APK. Container/AVB and seven negative controls passed. Model tests 1/2/1 and both Clippy profiles passed, release rebuilt. Initial LAB refused stale duplicated pins, fixed by reading the canonical lock. Directed historical session `044823.Agti93fE` 1/1, 289 to 296 registered changes and ten target35 requests with the same 69-ID digest. Target36 local model passed; visual capture pending. Other managed networking failures preserved.

### AET-153 · Android Vorbis decoder and PCM trim (21/12/2026)

[MediaCodec SDK reference](../../tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-sdk-mediacodec--planejamento-2112) 1/1 (`043758.Opa4o09q`), seven assets, 163 packets and 129326 decoded frames in each of two passes, same PCM hashes after flush and across two AVD runs. Max one LSB against FFmpeg and AudioConverter over common intervals. Five Android outputs have 128 extra frames versus FFmpeg; all match Ogg granules. Initial comparison failure and disk reserve refusal preserved, only obsolete generated incremental caches released. APK removed and AVD stopped. Parser and replay passed. Architecture M5 and integration remain pending.

### AET-170 · Historical storage restoration and new admission (21/12/2026)

[Directed existing storage controls](../../tasks/evidencias/170/api-oculta.md#recorte-de-armazenamento-autenticado-existente-2112-planejamento) 3/3 (`042949.gRuhOXjh`). Expected late reset refusal, authenticated unmounted media restoration and subsequent new direct admission, PIDs94433/94514/94618. ART specialization, custody and supervised retirement passed; 42/43/42 workers reaped, no SIGKILL or unexpected fatal log. Historical HOME window remains pending.

### AET-147 · Directed benchmark evidence in dashboard (21/12/2026)

[Historical build 92 replay](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--benchmark-dirigido-individual-do-build-92-planejamento) 1/1 (`042338.9fEL0tMX`), 35 dashboard unit tests, archived replay 1/1 and Clippy. Text view `042712.cLe50nTP` shows one approved sample with the original batch exit 1, startup 2387.091 ms, shutdown 50.302 ms and physical peak 303585208 B. Historical FD and host counters remain unavailable. No regime series; M06 replay body identical with only the reader version header changed.

### AET-169 · Own NotificationManager SDK queries (21/12/2026)

[Notification R1](../../tasks/evidencias/169/consumidores-g10.md#notification--r1-consulta-do-próprio-pacote-planejamento-2112) passed on the dedicated API35 AVD (`042021.fmCgPYET`, 1/1) with the fresh own target35 app, PID2361/UID10207. Permission remained denied, enabled=false, importance=0, missing own channel and empty channel list on two rounds. Parser controls passed, APK removed and AVD stopped. QuickCore consumer and service contract remain pending.

### AET-146 · Darwin memory ABI and benchmark endpoints (21/12/2026)

[Host fixture and directed controls](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--revisões-e-unidades-de-memória-darwin) `041310.OrkdtAaf` verified 24/38/104 words for REV0/REV1/latest, 16 KiB pages and 32-byte swap structure. Host-global compressor, swap and cumulative page counters are now sampled before and after the benchmark. 3/4/6 Rust and 8/6 Python tests passed, both Clippy profiles passed after documenting the test FFI. Non-speculative free memory in the passive sample was 78,036,992 B, below the proposed 2 GiB reserve. Scale, continuous pressure and overhead measurements remain pending.

### AET-169 · Reference connectivity ELF metadata (21/12/2026)

[G11.8e](../../tasks/evidencias/169/hibrido-g11.md#g118e--abi-original-dos-membros-nativos-2112-planejamento) NDK 29.0.14033849 read-only inventory 4/4 (`041139.W69o8nDk`, exit 0). ARM64 DYN, all LOAD alignment 16 KiB, non-executable stacks and no RWX, identical common helper digest and four base-library dependencies. Namespace, JNI and kernel contracts remain pending.

### AET-169 · Reference shared-UID image inventory (21/12/2026)

[G11.8d](../../tasks/evidencias/169/hibrido-g11.md#g118d--terceiro-membro-do-grupo-e-dependências-da-imagem-2112) verified all three APKs, signer and native member lists from the pinned image (`040816.i5YcpVFc`, exit 0). Two ARM64 ELF members each in NetworkStack and Tethering; CellBroadcastService has none. Identity, ABI dependencies and host confinement remain open.

### AET-144 · Read-only unnamed shared object lifetime (21/12/2026)

[Host control](../../tasks/evidencias/144/projecao-vm.md#terceiro-recorte-de-2112--vista-ro-de-backing-anônimo) 2/2 (`040735.DhwykoC6`) and both Clippy profiles. After the owned writer and mapping retire, read-only unnamed views reject resize and shared writable mapping; remaining view survives first retirement and permits another read-only acquisition. No projection change or footprint estimate.

### AET-169 · Reference connectivity module identity (21/12/2026)

[G11.8c](../../tasks/evidencias/169/hibrido-g11.md#g118c--fronteira-de-identidade-e-ativação-dos-módulos-de-rede-2112-investigação) read-only dedicated AVD reference 1/1 (`040316.BLRRodcw`), UID1073, stable process `com.android.networkstack.process`, correct two connector components and third shared-UID CellBroadcastService package. AVD stopped. Runtime admission, process isolation and API dependencies remain open.

### AET-169 · Actual UiMode callback registration and Parcel (21/12/2026)

[R4 reference](../../tasks/evidencias/169/uimode-g10.md#r4--objeto-binder-de-callback-e-parcel-oneway-real-planejamento-2112) passed with own Binder callback (`035828.Yw84hhTG`, 1/1). Request header 72 bytes, 28-byte Binder object span, void reply, one ONEWAY callback code 1 flags 0x11 UID 1000 carrying 0.5. Original contrast restored and own APK removed. 5 parser controls and both R3/R4 Rust wire replays passed, both Clippy profiles. Initial flags-oracle failure preserved. QuickCore callback custody and admitted consumer pending.

### AET-169 · Reference maintenance absence and SDK classifier fallback (21/12/2026)

[Maintenance](../../tasks/evidencias/169/hibrido-g11.md#g1114c--contrato-de-ausência-da-manutenção-na-imagem-fixada-2112): 1/1 API35 reference (`034922.58tTxkX7`), same missing job component and exact caught exception as LAB. Explicit managed reference component declaration, 12/4/5 controls, four hosted-log replays and five changed-reference refusals; both Clippy profiles. [TextClassifier](../../tasks/evidencias/169/consumidores-g10.md#textclassification--r1-sdk-de-fallback-local-planejamento-2112): 1/1 (`034925.RGzAha5X`) public NO_OP override and independent session destruction. AVD removed own APK and stopped. Fatal-line oracle strengthened and all retained nine AppSearch phase transcripts replayed. No new QuickCore service or integrated regime approval.

### AET-169/AET-168 · Altitude declaration in the managed LAB reference (21/12/2026)

[G11.7a](../../tasks/evidencias/169/hibrido-g11.md#g117a--paridade-da-declaração-de-altitude-na-referência-lab-2112-planejamento): XML control and direct reference passed (`034322.z3ZTpg2C`, `034347.q0cZ6fTI`). One altitude offer from SystemServer PID 88243, no corresponding boot failure; 187 total offers, 169 from that PID, 13 with own app first dispatch (`034414.tFtL6T0t`, `034436.20HFDXDk`). Other managed failures preserved.

### AET-157 · Resolved production compile inputs (21/12/2026)

[Architecture control](../../tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--insumos-de-compilação-da-produção): default 3 and keystore 40 paths under tests in actual release dependency records. Reviewed per-profile lock matches both builds and 2/2 controls (`034205.v1G11cmV`, `034205.NEJZazHQ`, `034205.uNpnzX94`). New or retired entries require a lock review. Keystore distribution build restored. Runtime path and semantic dependency direction audits remain pending.

### AET-169 · Coalesced headless retirement and URI integrity (21/12/2026)

[Directed evidence](../../tasks/evidencias/169/hibrido-g11.md#g1116i--retirada-coalescida-com-pedido-de-foco-obsoleto-2112): 147 display tests, three actual Parcel replays, both Clippy profiles, release build and new hosted result (`033735.OPtEexmc`, 1/1, 171.503 s). Three app PIDs and 42 reaped processes each. A coalesced passive window and obsolete focus request recur successfully; no focus/presentation grant. URI bucket content CRC invalid after all three setup sessions and valid after all three own app sessions. Earlier failed diagnostic preserved; maintenance and integrated regime checks pending.

### AET-168/AET-169 · AppSearch maintenance health replay (21/12/2026)

[G11.14b](../../tasks/evidencias/169/hibrido-g11.md#g1114b--falha-assíncrona-de-manutenção-no-verificador-2112) 11/11 and three real managed-log replays (`033005.MGOjJRbX`, `033005.d4F0OwC2`). Each identifies one maintenance scheduling error from its own SystemServer PID alongside three existing captured boot errors. The directed AppSearch lifecycle case remains approved; the managed service-health comparison now reports the maintenance failure.

### AET-146 · Bench descriptor gauges and sampled coverage (21/12/2026)

[Local evidence](../../tasks/evidencias/146/memoria-build90.md#recorte-c--coleta-de-fds-na-árvore-de-benchmark): 3 Darwin, 4 startup, 5 CLI, 7 regime-parser and 6 memory controls passed, plus both Clippy profiles. Descriptor totals count only complete tree samples, with separately observed maxima and explicit missing values. The four machine lines remain readable; an optional line supplies descriptor gauges and complete/total sample counts. Integrated overhead and visual series G pending.

### AET-169 · Hosted own AppSearch CRUD and reopening (21/12/2026)

[Directed evidence](../../tasks/evidencias/169/hibrido-g11.md#g1116h--retirada-do-canal-histórico-headless-2112): 18/18 index, 147 display tests, both actual window Parcel replays and Clippy in both profiles. Three fresh hosted Activity incarnations share one own installation and volume (`032003.DwhOqNAf`, 1/1, 202.587 s). Schema/search/usage then reopen/remove then absence match the API35 reference. Each PID has seven lifecycle events, 42 processes reaped, no fatal. Initial derived URI mapper regeneration and missing maintenance component remain observed. Earlier failed lots preserved.

### AET-146 · Darwin descriptor count contract (21/12/2026)

[Own-child control](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--semântica-de-descritores-darwin) passed compilation and five synchronized states (`031930.SQDex3tR`, `031930.UxbMqzta`). Open counts 5/8/7/8/5, allocated capacities 25/128/128/128/128. Duplicated descriptors count separately and a full one-record buffer returns a prefix. Runtime and benchmark collection remain pending.

### AET-144 · Independent verified read-only acquisitions (21/12/2026)

[Artifact controls](../../tasks/evidencias/144/projecao-vm.md#segundo-recorte-de-2112--aquisição-da-mesma-versão-pelo-dono): 4/4 (`030608.DXCAcvey`). Two descriptors for the same pinned inode have independent offsets and deny writes; replacement requires the new explicit digest, prior reader survives the change and first withdrawal, and a hardlink change during acquisition is refused. No production sharing or host-writer immutability claim.

### AET-147 · Linked transport replay in the dashboard (21/12/2026)

[Reader](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--replay-de-transporte-q-aet-145) passed 33 tests, explicit real replay, and Clippy (`030358.ZMIsWcTa`, `030401.jBjnbJf3`, `030401.rq9Vwu8t`). Displays source and replay generations with 558 broker confirmations and one final revoked host presentation; copy and GPU measurements remain absent.

### AET-169 · Own Activity AppSearch reference and hosted divergence (21/12/2026)

[Fixture and directed evidence](../../tasks/evidencias/169/hibrido-g11.md#g1113y--consumidor-próprio-histórico-de-appsearch-planejamento-2112). Reproducible unsigned build, exact separately signed own APK, 2/2 pin and lifecycle controls. Android reference approved three different Activity processes with schema/write/reopen/remove (`025652.o7bQtc3K`). Hosted first provision failed on optional artd maintenance; fresh second provision and preparation passed, phase0 reached AppSearch creation and setSchema, then failed put on prefix bitmap and fatal historical window transaction (`025938.ybSdL27d`). Dependent hosted phases unexecuted.

### AET-145 · Counter Q per-frame transport replay (21/12/2026)

[Transport evidence](../../tasks/evidencias/145/counter-q-transporte.md): 559 frames tied to the same Activity PID, layer, generation and three admitted buffer handles; 558 broker acknowledgements and one final host presentation after revocation, without broker ack. Five controls and pinned-batch replay passed (`025016.gTBtLdR0`, `025016.NZraUYKu`). Three allocations occupy 31,104,000 logical bytes; no copy or GPU memory estimate.

### AET-146 · Benchmark process incarnation (21/12/2026)

[Sampling identity](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--identidade-na-amostragem): 4 startup and 2 session-usage controls passed, Clippy both features passed. Idle measurement now requires the start timestamp obtained from the unreaped Activity child and rechecks the process incarnation across the Darwin sampling calls. No graphical benchmark or overhead inference.

### AET-169 · Read-only UiMode/Search Binder reference (21/12/2026)

[Five captured Parcels](../../tasks/evidencias/169/uimode-g10.md#r3--planejamento-de-captura-de-leituras-2112) matched the SDK values and exact Rust wire codec (`024301.l2ZTnVyx`, `024420.8Ibx6woC`), app UID10207, API35 default ART policy. AVD stopped. Independent historical AppSearch reopen (`023951.f7y7fIix`) kept the mmap progress but reported dirty/invalid stored state, so persistence remains pending.

### AET-144 · Read-only VM object identity and projection inventory (21/12/2026)

[Host probe](../../tasks/evidencias/144/projecao-vm.md). Four cases confirmed identical content in independent own child mappings, including survivor after first retirement. Reopening one inode yielded the same object and 512 resident/shared pages per view. The APFS clones yielded distinct object IDs despite 512 shared pages per view. 67 common declared-digest paths in the pinned Counter Q system/app projections had distinct inodes. Build and probes passed (`023813.aGOuJiwy`, `023813.EwUIiuM0`, `023813.3uhmGVX9`). No ART footprint inference or runtime change.

### AET-169 · Read-only document log and AppSearch SDK reopen (21/12/2026)

[Directed evidence](../../tasks/evidencias/169/hibrido-g11.md#g1113w--vista-somente-leitura-do-log-2112). 18 index tests and Clippy passed, direct historical case approved with a read-only private map of the 628-byte Icing document log. No subsequent mmap EBADF in that case. Recovery of dirty earlier state and maintenance remain unverified. Android API35 SDK reference approved three own-app processes with two documents written/reopened/removed and an empty third reopen (`023507.1orkSFTf`), 2/2 parser controls. AVD stopped.

### AET-169 · AppSearch persistent vectors and HOME scene (21/12/2026)

[Directed evidence](../../tasks/evidencias/169/hibrido-g11.md#g1113r--documentassociatedscoredata-2112): 17 index tests, real HOME retirement/reactivation Parcel replays, 146 display tests, 858 full library tests and Clippy in both profiles. Historical direct cases passed; event passed with system UI. Actual score, filter and usage vectors and namespace property bitmap advanced through the admitted bounded mappings. The initial stale bitmap header was reconstructed by Icing, and the subsequent EBADF remains open. No integrated or M00 acceptance.

### AET-157 · Host visual framing regression restored (21/12/2026)

[Visual protocol](../../tasks/157-qualidade-arquitetural.md#subtarefas) failed at the stale reflective signature (`022509.IDC0FQIe`). The current zero-argument entrypoint passed the original drain-boundary and EOF cases plus all 60 partial-packet lengths/actions (`022529.hOrbCDeJ`, exit 0). No server code or DEX changed.

### AET-147 · Directed Counter Q dashboard evidence (21/12/2026)

[Reader and replay](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-independente-de-2112--counter-q-dirigido): 32 tests passed, one explicit replay of the pinned AET-169 40-click batch passed, and dashboard Clippy all-targets passed (`022215.Nw5PQHoM`, `022233.ayku53B1`, `022233.D2oxz2Z3`). Generation and app PID checks preserve the absence of M06 sample coverage; no Android process launched.

### AET-170 · Historical workers and locked HOME (21/12/2026)

[Historical ART specialization](../../tasks/evidencias/170/api-oculta.md#resultado-após-projeção-dos-xml-no-lab). Direct and event approved after G11.16f (`021132.sf5oZPVM`), including android:ui with clean shutdown. Window failed on IVold onUserStarted without authenticated media. Independent locked-user HOME transient approved (`021552.RtyeDgZm`, 53.697 s), target 35 and disabled change 166236554 before ActivityThread, original shutdown oracle passed.

### AET-153 · Offline packet decoder and reset (21/12/2026)

[AudioConverter](../../tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-audioconverter--planejamento-2112). Seven of seven Ogg inputs decoded and reset deterministically (`020715.K6Mztq7g`). All 163 packets were consumed on each pass, PCM in the aligned common interval differed from FFmpeg by at most one LSB, and the remaining tail frames match the native packet table remainder. No sound device or Android decoder was acquired.

### AET-153 · Bounded FD Vorbis reference (21/12/2026)

[MediaExtractor reference](../../tasks/evidencias/153/extracao-pacotes.md#próximo-recorte--referência-sdk-por-fd-2112). Android API 35 matched 163 compressed packets, 14 CSDs and 21 seeks for the seven pinned files (`015624.fonEa3mB`). The first run established that four-byte magic opens an extractor object. A source-informed second control found zero tracks and no samples for four bytes and IOException for three bytes in all seven files. No decoder or sound output was invoked. AVD stopped.

### AET-170 · Historical ART workers (21/12/2026)

[Step 6](../../tasks/evidencias/170/api-oculta.md#resultado-após-projeção-dos-xml-no-lab). Java builds reproduced the original framework and server DEX pins plus the new entrypoint. A stale LAB compatibility profile first prevented worker creation. After projecting the pinned XMLs, the headless direct Activity Probe passed with 42 processes reaped and no SIGKILL (`014327.3TjrVHex`). The Home and android:ui cases reached specialization but failed on an uncaught window animation exception. All three original logs are retained.

### AET-169 · UiModeManager listener reference (21/12/2026)

[R2](../../tasks/evidencias/169/uimode-g10.md#r2--resultado-no-android-de-referência-2112). The dedicated Android API 35 AVD passed the listener cycle (`014250.vxc2gzto`), four offline report controls passed. The active listener received one callback and the removed listener received zero. Repeating the setting within 90 ms caused no callback, restoration to the absent setting and a different process were confirmed. The AVD was stopped. The result is reference SDK behavior. The historical worker build also exposed an audit-only call in the keystore profile (`013759.X8dwpAVT`); the corrected release differential build passed (`013816.2nbvvxu5`).

### AET-062 · Consistent installed package metadata (21/12/2026)

[3E.2](../../tasks/evidencias/062/prova-instalada-plano.md#recorte-independente-proposto-3e2--prova-da-metadata-nas-consultas-de-pacote). 82 package controls passed, four ignored (`013056.JkMUXmGe`); audit Clippy and binary build passed. The stopped-installation CLI regression passed eight of eight (`013152.M3ZAx3dn`), preserving the two catalog launcher refusals and optional library fixture. Binary and logs are pinned in `20261221-043153-2e852d6148`.

### AET-169 · Managed popup cache and AppSearch embedding metadata (21/12/2026)

[Directed references and local contracts](../../tasks/evidencias/169/hibrido-g11.md#g1113n--metadata-do-embedding-index-2112). The managed menu became visible but the second tap timed out (`010902.4xMVgg6U`). Local popup retirement, restricted buffer cache and navigation controls passed (145 display, five ignored, 16 batch and one menu test). The next reference was blocked by a locked screen (`012454.VmOCXrkq`) after materializing the qualified join mapper. The embedding metadata contract now passes the 11 local index controls (`012746.X2B6mqXT`). Combined local library test passed 850 tests with 28 ignored (`012854.MyC0YpS8`), and audit Clippy passed (`012825.2x9ss49U`). Visual navigation remains pending.

### AET-062 · Installed probe profile selection (21/12/2026)

[3E.1](../../tasks/evidencias/062/prova-instalada-plano.md#recorte-independente-3e1--seleção-de-perfil-no-driver). The binary selector passed its historical and pinned profile controls (`011755.j28TB4gS`), binary Clippy and Python compilation exited 0 (`011835.9uyFwpac`, `011835.JmuFWp2M`). This is a local driver control.

### AET-169 · Combined local stage C after modal projection (21/12/2026)

[Local controls and reference evidence](../../tasks/evidencias/169/hibrido-g11.md). 847 unit tests passed, 27 ignored (`010521.SK19uTxf`). The 144 display controls, two real Parcel replays and host graphics/frame-reader fixture passed. Managed modal geometry now carries the animated pose independently of application compatibility scale and waits for the current presenter receipt before input. A Clippy nested-condition diagnostic (`010553.7ZozkLbY`) was corrected and the audit-profile rerun passed (`010614.rXvSrPaA`). A full managed launch is still required.

Final local leash replay with the unsupported crop control (`010650.3GANm0xI`) and no-feature Clippy (`010720.DXE4juzU`) passed. Prior audit binary and presenter assets are preserved with their fixed lot.

### AET-169 · Integer index metadata and managed-leash replay (21/12/2026)

[G11.13l/G11.16b](../../tasks/evidencias/169/hibrido-g11.md). Managed build95 bitmap reference advanced to the empty integer index metadata. The 24-byte premap and inode-bound append materialization passed nine local index controls (`005656.abOnVjb0`). The actual managed leash transaction reproduced the owner rejection against the old scene model, while the static pose control passed (`005359.Hqg5eK6Y`). These are local controls; the managed modal remains failed.

### AET-169 · Main lexicon deleted bitmap (21/12/2026)

[G11.13k](../../tasks/evidencias/169/hibrido-g11.md#g1113k--bitmap-do-trie-principal-nova-referência-2112). Managed reference `004607.YYdNCpWT` confirmed the three private views and exposed a new missing shared bitmap. The reference still failed with the modal exception. The exact bitmap path and r1 value-index limit are implemented, eight local index controls passed (`004843.oLk7OTl9`). Recollection remains pending.

### AET-169 · Main trie private index views (21/12/2026)

[G11.13j](../../tasks/evidencias/169/hibrido-g11.md#g1113j--trie-principal-e-flush-explícito-investigação-e-plano-2112). Main lexicon's shared header and three private arrays follow the r1 explicit-flush contract. Seven index controls passed, including private-write persistence, discard, descriptor closure, growth and split views (`004223.w7L8LrsU`). Audit Clippy and separate release build passed (`004306.45fsaf5M`, `004324.lbsjwJYy`). Managed recollection was deferred before launch by the idle check.

### AET-169 · Directed QuickCore Counter receipt collection (21/12/2026)

[Stage C receipt evidence](../../tasks/evidencias/169/matriz-validacao-d.md#implementação-c-e-coleta-dirigida-do-counter-2112). Audit debug build 95, 40/40 gestures, 41 content strips and 559 receipts, matching fixed delays, core owner and collected app process. Exit 0, no fatal entries (`003356.ClAAwLbc`). One targeted Rust control, 26 Python controls, no-feature check, feature Clippy and audit debug build all passed. This is a directed diagnostic; integrated and comparative runs remain pending. The separately preserved [managed build 95 reference](../../tasks/evidencias/169/hibrido-g11.md#g1113ig1116a--recoleta-do-build-95-2112) failed on the popup and still has AppSearch initialization errors.

### AET-170 · Hidden-API denial matches Android (21/12/2026)

[Evidence](../../tasks/evidencias/170/api-oculta.md), batch `aet-170/20261221-031644-hidden-api`. An own DEX in the application domain reads one member of each hidden-API list. With the policy and a target SDK, `blocked` is denied on both sides. With the policy alone it stays reachable, so the worker needs both settings. Four of five option sets match. `target-36` is a known laboratory divergence with a different cause: ART creates an `oat` directory that this profile does not admit. The real app session is still to be checked.

### AET-160 to AET-162 · Administrative interfaces, second stage (21/12/2026)

[Studio result](../../tasks/161-aether-studio.md#resultado-de-21122026), [shared model](../../tasks/160-modelo-administrativo.md), [dashboard](../../tasks/162-evolucao-tui.md). Studio gains launch benchmarks per regime, Graphics, Diagnostics and a service view in the QGK Inspector. Both interfaces read the three regimes, Binder services, grouped failures, ART heaps and partial subtasks. False policy denials and the installed count were corrected. After merging build 95: Studio 24/24, model 69/69, dashboard 16 + 27, Clippy clean and the PTY rehearsal passed. At rest most Studio pages use up to 0.044% CPU and 28 to 36 MB. A Settings regression to 1.5% was found and corrected, with four repetitions between 0.14% and 0.44%. M00 did not pass on 21/12/2026 ([detail](../../tasks/161-aether-studio.md#m00-de-21122026)). Integrated regression, a real launch from the interfaces and consumption with a live session are pending.

### AET-169 · UiMode SDK reference (21/12/2026)

[Dedicated reference](../../tasks/evidencias/169/uimode-g10.md) 1/1 passed on API 35 with an own-package SDK probe: normal profile, explicit light night setting, contrast 0, two local listeners registered and removed without events during the static observation. APK removed and AVD shut down. Three report-parser controls passed. Hosted Binder capture and dynamic contrast remain pending.

- **21 Dec · Build 95 AET-062.** Selective stopped-installation proof 8/8 (`001103.iZfNlMrs`), retained AETP1/AETP2 volumes, positive and refused binding, optional-library fixture, Notes/OpenCalc pending and launcher refused, unsupported `.aet` directory preserved after refusal. No app executed or volume rewritten. [Proof](../../tasks/evidencias/062/prova-instalada-plano.md#build-95--prova-cli-seletiva-3d).

### AET-169 · Experimental build 95 (21/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.18 build 95. The actual AppSearch hit buffer header and data ranges are bounded, six local index controls passed. AET-062 retains physical identity through stopped-code verification. 842 local unit tests and both Clippy profiles passed. Managed reference is still pending.

### AET-169 · Icing lite hit buffer views (21/12/2026)

[Stage C evidence](../../tasks/evidencias/169/hibrido-g11.md) records the actual build94 null dereference and the existing AppSearch lease's bounded header/data mappings. Six local index controls passed; 842 unit tests passed, 26 ignored, both Clippy profiles passed with AET-062 3D. Managed reference collection remains pending.

- **21 Dec · AET-062 3D.** Stopped installation verification retains the verified APK descriptor together with its sealed state under the volume lease. Physical identity checks passed for replacement and independent volume controls. Combined batch 842 passed, 26 ignored, both Clippy profiles passed (`000815.KMlIdeit`, `000817.CGYLYLwA`, `000829.D44zC6pr`). CLI reauthentication proof pending build 95. [Implementation and validation plan](../../tasks/evidencias/062/prova-instalada-plano.md).

- **21 Dec · AET-062 Android reference.** Same signed own APKs on the checked AVD, 6/6 (`000429.waY1lUO0`), stopped optional-absent installation without additional library files, required refusals, and present optional JAR resolved only on Android. All fixtures removed, AVD stopped; initial separate-session AVD check failure retained. [Differential evidence](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md#referência-android--21122026).

### AET-169 · Managed build 94 reaches lite hit buffer (21/12/2026)

[Evidence](../../tasks/evidencias/169/hibrido-g11.md), 000218.zBTBTkkd, case failed. The 4 KiB deleted bitmap mapped. The next missing mmap is the actual 24-byte lite.hb header; original LiteIndex does not check Remap before Reset. SIGSEGV in the managed AppSearch thread precedes the dependent installer DeadObject. Plan preserves the original header and bounded offset data view. Managed modal remains blocked before Activity; no failure suppressed.

- **21 Dec · Build 94 AET-062.** Signed own optional Java library fixture installed stopped and verify confirmed identity and pure binding prerequisites. CLI batch 7/10, selective expected mandatory-library refusals 3/3 after correcting diagnostic classification; original records retained. OpenCalc pinned source passed preflight/install/list with execution admission pending, binding refused launcher metadata (3/4). No external app executed. [Evidence](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md#build-94--comprovação-cli-em-21122026).

### AET-169 · Experimental build 94 (21/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.17 build 94. Build 94 completes the scoped managed modal projection, bounded lite bitmap, optional-library absence proof and pure Search contract model. 840 unit tests passed, 26 ignored; actual WindowInfo replay and Clippy both profiles passed. CLI, dashboard and audit presenter built. Explicit managed reference and stopped-package CLI controls pending.

### AET-169 · Android SearchManager fixture and pure owner model (20/12/2026)

[Search contract and evidence](../../tasks/evidencias/169/search-g10.md). Initial AVD disappeared after boot; no fixture installed. Recovery start→probe→stop succeeded (233920.enicVlaT, 233938.Nzy257GD, 233950.ucG8JY8i), one case approved, own fixture withdrawn, reference stopped. Nine local controls for exact metadata, own-component retrieval and identity, positive and negative states, combined 840/26 and both Clippy profiles passed. No service publication or acquisition inferred. The manifest edits are shared with the immediately preceding optional-library commit; this commit completes that verified tree.

### AET-062 · Optional Java library absence proof (20/12/2026)

[Plan and controls](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md). Build93 CLI binding fixture 8/8 (233554.D5oyeXiI); Notes authenticated and installed stopped, launcher singleTask remains outside the binding profile. OpenCalc preflight passed and installation was refused by manifest library declarations (233606.hGCc45mK, 4/8 including dependent cases blocked). Model now distinguishes optional absent libraries through the pinned product inventory, without granting a classloader or execution. Combined 840/26 and Clippy both profiles passed; directed build94 and Android reference checks pending.

### AET-169 · Managed popup projection and actual WindowInfo replay (20/12/2026)

[Implementation and capture](../../tasks/evidencias/169/hibrido-g11.md). Same authenticated application/crop, current parent presentation, exact scoped modal geometry, original InputDispatcher listener/ack and panel receipt gating. Reused panel retains its image on bufferless updates. Scene and focus controls passed; actual captured WindowInfo replay 235722.p10lxNIa passed, combined 840/26 and Clippy both profiles passed. Next directed managed reference pending on build94.

- **20 Dec · AET-062 optional Java libraries.** Cold installation now requires an exact absence proof against the pinned product before accepting optional Java library declarations. Combined local batch 840 passed, 26 ignored, both Clippy profiles passed (`235726.ggg8edOr`, `235728.y8rBDVUz`, `235740.xgnfXTaM`). CLI and Android reference observations pending. [Contract and controls](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md).

### AET-169 · Mandatory lite lexicon deleted bitmap (20/12/2026)

[Implementation](../../tasks/evidencias/169/hibrido-g11.md), build93 real reference identified the 4 KiB bitmap after successfully mapping header/arrays. Five focused index controls passed (234231.LoGZoJBT), including exact final growth bound, pinned shrink/overflow denial and remap. Combined 840 passed with 26 ignored, both Clippy profiles succeeded. Reference proof of continued initialization is pending.

### AET-153 · Managed audio identity capture and native packet extraction controls (20/12/2026)

[Identity evidence](../../tasks/evidencias/153/identidade-logica.md), build93 capture 233930.jF4ZxJb3. Real r1 requests 35 CLIENT/SESSION and 36 acquire returned the observed IDs/refcount; no 37 dispatched, reference case still failed. [Native packet extraction](../../tasks/evidencias/153/extracao-pacotes.md), 235110.1eaeQzCC and 235126.0h707C9j exit0, 7/7 Ogg and 163/163 compressed packets, CSD0/1 match. Priming/trimming, two comments and truncated-tail divergence preserved. Bounded file reads and six negative CLI controls, no output, codec acceptance or Android publication.

### AET-169 · Explicit managed build 93 reference and actual modal transaction (20/12/2026)

[Evidence](../../tasks/evidencias/169/hibrido-g11.md), 233704.u0k2iaF0, CLI exit 3, case failed. Mapped lite header and arrays confirmed, next missing mandatory deleted bitmap. Original AudioFlinger client/session allocation and acquire observed. WindowInfo in actual transaction 45 shows the WMS modal inset and task-local region; its rejection causes the android.anim exception. NetworkStack/Tethering remain unresolved. No comparative acceptance.

### AET-062 · Build 93 static binding and external stopped installations (20/12/2026)

[Evidence](../../tasks/evidencias/062/contratos-vinculo-c.md). Eight owned-fixture checks passed, including a requested permission comparison and independent launcher/provider refusals. Fossify Notes installed in a stopped private volume and remains pending admission; its launcher projection is unsupported. OpenCalc passed static preflight and its installation was refused at the unmodeled optional shared-library declarations. No guest app was started.

### AET-169 · Five directed Calculator repairs on build 93 (20/12/2026)

[Evidence](../../tasks/evidencias/169/vinculo-g12.md), 233446.A6KOkKW0 (5/5, all exit 0), replay 233555.kbq1v6i3. A real AppKit resize presented 1080×1640, popup opened and dismissed to the identical resized PNG. The original menu, converter, Settings and About cases preserved 7+8 and evaluated 15. All matched owner, PID collection and resource revocation; no fatal under ADR 084. Directed repair controls during C, with integrated matrix and comparisons still pending.

### AET-169 · Experimental build 93 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.16 build 93. Build 93 includes the owned resized-parent popup repair, bounded lite lexicon mappings, authenticated AudioFlinger identity, and stopped-installation binding diagnostics. 827 unit tests passed with 25 ignored; the selected audio controls and both Clippy profiles passed after the correction. The CLI, dashboard and audit presenter compiled, including the lab resize step. Directed Calculator and installation verification are pending separately.

### AET-169 · Prepared SearchManager reference fixture (20/12/2026)

[Fixture and plan](../../tasks/evidencias/169/search-g10.md). Own signed APK built on host (231721.B2w4vLLO), eight offline checks 231905.flgOOeUN, authenticated manifest/XML and 16 KiB alignment verified (232123.VMx28RNj, 232123.t3Vuisq6, 232123.TaHRkm76). Exact prepared artifact can be rerun on the reference AVD. No installation, dispatch or new service offer on Aether.

### AET-062 · Stopped-package identity and binding contract controls (20/12/2026)

[Identity verification](../../tasks/evidencias/062/identidade-instalacao-c.md). Build 92 passed 9/9 directed CLI controls (231422.Tysbl36n) and installation regression 7/7 (231458.d0Hrujvk). [Binding contract diagnostic](../../tasks/evidencias/062/contratos-vinculo-c.md) prepares launcher, provider, compatibility and a comparison of the permission registries, without publishing capabilities or executing the APK. Included in the 827/25 unit test lot and both Clippy profiles; directed CLI control pending build 93.

### AET-153 · Logical AudioFlinger client and session identities (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/153/identidade-logica.md). Bounded allocation in the existing Policy, authenticated registration for session references, death/node cleanup. Six controls passed 232945.6X2NM2tn after the identity_op correction; combined 827/25 and both Clippy profiles passed. Real 35–37 parcels and codec/route chain remain pending. [MIDI catalog review](../../tasks/evidencias/153/fossify.md) found format classification but no demonstrated synthesis consumer.

### AET-169 · Popup layout uses the presented resized parent (20/12/2026)

[Resize regression](../../tasks/evidencias/169/vinculo-g12.md). The manual build 92 failure was traced to the full-display equality required for a popup's current parent. The actual owned frame now bounds admission and relayout and is checked before focus transfer. The lab regression uses 1080×1640, including exact attachedFrame and out-of-bounds/token controls. Two focused unit tests and 827 combined tests passed (232638.JAQ5Fbai, 232822.1TFGGnlu); Clippy both profiles passed after the independent audio lint correction. Lab resize script and offline validation prepared (233242.3qkRKvHv). Actual directed capture remains pending.

### AET-169 · Directed priority benchmark before/after (20/12/2026)

[Paired causal evidence](../../tasks/evidencias/169/prioridade-thread.md), 232731.tLxXMKC5. Build 91 rejected by ADR 084 (queued-work-looper, exact line 421, exit 3); build 92 granted the caller's own QoS, confirmed Metal presentation, ten-second idle observation, collected PID and revocation, owner check, exit 0. 2387.091 ms to Metal, 50.302 ms shutdown, 289.52 MiB peak physical footprint, 148.62 MiB at rest, 7 processes, 42/36 threads, 42.58 MiB estimated shared bytes kept separate. Normal initial memory pressure, low-power mode off at completion. One directed valid sample; full integrated and comparative acceptance remains pending.

### AET-169 · Bounded lite lexicon mapping on the existing AppSearch volume grant (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The observed r1 lite lexicon maps an unaligned raw extent and grows the file by element units. The existing writer lease bounds the rounded mapping separately from file growth without exposing adjacent pages, including reopen. Five focused index controls, combined 818 passed/25 ignored, both Clippy profiles passed (231723.oMSrOWYT, 231811.GBFXzTmm, 231814.fpsRnYDF, 231827.oZ4kUTg3). The managed reference remains pending a subsequent directed collection.

### AET-062 · Build 92 installed-identity verification (20/12/2026)

[CLI evidence](../../tasks/evidencias/062/identidade-instalacao-c.md#build-92--prova-cli-integrada-dos-recortes-3a-e-3b). The two owned package identities stay pending admission in separate volumes. The nine-case reauthentication and native Settings origin batch and the seven-case selective install regression passed. Legacy metadata, conflicting Settings files, altered origin and identity collisions remain refused. No guest app was started.

### AET-169 · Experimental build 92 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.15 build 92. Build 92 contains the experimental scoped QoS capability, with the existing AET-030 negative fixture and two concurrent scheduler sessions preserved. The AET-062 receipt and stopped-package verification are included. 817 unit tests passed and 25 ignored, Clippy both profiles, CLI, dashboard and counter audit succeeded. The screen remains busy for the directed before/after benchmark; no new valid performance series claimed.

### AET-169 · Scoped self-thread QoS under reviewed ADR 021 (20/12/2026)

[Implementation, review and evidence](../../tasks/evidencias/169/prioridade-thread.md). Native controls 2/2, Linux registry authorization and lifecycle controls 2/2, combined 817 unit tests with 25 ignored, Clippy both profiles passed. Existing AET-030 scheduler fixture 231126.hmK0N3D8 passed two overlapping sessions, both shell denials, 54 profiles and 24 expected divergences per session. Own thread only, reversible DEFAULT/USER_INITIATED, live record ownership, no copied grant or changes to process nice. Directed application benchmark awaits idle GUI. No physical equivalence or integrated acceptance claimed.

### AET-153 · Authenticated SoundPool inputs and independent service contracts (20/12/2026)

[SoundPool inputs](../../tasks/evidencias/153/referencia-soundpool.md), source and AudioToolbox decoding 230412.f1u4ATuF, CAS publication 230658.Ga9jnJQa, idempotence and rejection controls 230735.mldIrv9y (exit 0). Six pinned input assets, 38,850 compressed bytes and 74,140 decoded PCM16 bytes. Assets remain outside the guest projection until the extractor/codec path is verified. [UiMode](../../tasks/evidencias/169/uimode-g10.md), sources 230136.rEupDQFu and 230334.v4W6S9o0, Player manifest 230322.Wug5xws1. Candidate operations and negatives prepared; no new service offered.

### AET-062 · Reauthentication and explicit native Settings origin (20/12/2026)

[Implementation and local evidence](../../tasks/evidencias/062/identidade-instalacao-c.md). The new receipt binds the initial immutable Settings origin and preserves older pending installations. `install --verify` reauthenticates the stopped package and checks the pure Settings binding without publication or launch. All 817 grouped library tests and both Clippy profiles passed. Integrated CLI verification awaits build 92.

### AET-169 · Explicit SystemServer reference on build 91 (20/12/2026)

[Reference collection](../../tasks/evidencias/169/hibrido-g11.md), 225911.SoINXPl8, rejected (CLI exit 3). Original SoundPool loaded, six assets unavailable; AppSearch advanced through namespace and corpus mappers to the lite lexicon. NetworkStack/Tethering resolution and the independent android.anim transaction remain unresolved. Mapped and growth extents for the lite trie were reconstructed from the existing file and pinned r1 source. No comparative result.

### AET-169 · Consumer-level service inventory and catalog plan (20/12/2026)

[Service inventory](../../tasks/evidencias/169/consumidores-g10.md), 9 APKs, 15 DEX files, 101 contracts, 210 operation/APK combinations and 61 static lookups. Five extraction controls passed (225344.kiZSSRJJ); full extraction 225349.kk1TBERk and r1 sources 225404.u6wc9gpa / 225444.2DKGYVhf succeeded. No new dispatch inferred from a static invoke. [Catalog plan](../../tasks/evidencias/154/plano-catalogo.md) and [provenance](../../tasks/evidencias/154/origens-catalogo.md), F-Droid artifact recheck 225225.fvjkDatw and AOSP Music investigation 225153.URIIlvrJ / 225249.kiE4BjQh succeeded. The old launchable reference remains outside the current admission profile. Functional coverage is pending D/F.

### AET-169 · Experimental build 91 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.14 build 91. Build 91 contains the scoped animation-scale observer, the first fatal log diagnostic for invalid benchmarks, and authenticated inactive installation of ordinary APKs. 810 unit tests passed, 25 ignored; the selected APK manifest control, Clippy, CLI, dashboard and counter audit passed. The AET-062 installation fixture passed seven directed controls in 225559.3wSgVxLK. The directed navigation controls remain failed under ADR 084, recorded separately.

### AET-169 · Verify Calculator destinations and preserved calculation using presented frames (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). All four build 91 directed navigation scripts reached their destinations, preserved the expression and evaluated it, with presentation receipts, collected PID and revoked resources. Each positive run remains failed under ADR 084 because the independent queued-work-looper priority exception is still present. The lab verifier associates retained identical pixels with their own post-tap visible receipt. 56 offline instrumentation controls passed, and replay confirmed the four observations without promoting invalid samples.

### AET-062 · Build 91 stopped-package installation control (20/12/2026)

[CLI evidence](../../tasks/evidencias/062/instalacao-persistente-c.md#prova-cli-de-instalação-build-91). The seven-case owned APK fixture batch passed: authenticated installation, private code and data, pending-admission listing, resolution/check refusal, conflicts and preservation of the original volume. No app worker or graphical session was started. Session identity and admission criteria remain open.

### AET-157 · Targeted architectural review (20/12/2026)

[Evidence](../../tasks/evidencias/157/qualidade-c.md). Static review connected eleven opportunities and seven capability lifecycles to current owners, concrete sources and regression requirements. Prioritize installation identity and consistency of Binder publication and dispatch. No production refactoring or runtime validation was performed.

### AET-146 · Memory accounting and scale plan (20/12/2026)

[Evidence](../../tasks/evidencias/146/memoria-build90.md). Reviewed the existing bench sampling, shared-resource heuristic and process generation risks. Planned paired progressive scale cases and explicit missing metrics with Dashboard. Six offline controls passed in 224750.PN73AIWi. No benchmark or scale-capacity claim.

### AET-062 · Authenticated stopped-package installation (20/12/2026)

[Implementation and local evidence](../../tasks/evidencias/062/instalacao-persistente-c.md). The new install path authenticates the APK, reuses the native package and private-volume owners, and commits a distinct pending-admission record. The final directory is published exclusively after verification. All 810 grouped library tests and both Clippy profiles passed, including refusal of the system-image signing certificates. The integrated CLI installation control and session-admission criteria remain open.

### AET-169 · Identify the first fatal log in invalid benchmark samples (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The five user-supplied benchmark samples were correctly rejected. Fatal diagnostics now identify the first matching line, category and recognized Java priority refusal while preserving the original failure criteria. Local controls passed.

### AET-169 · Authorize the modeled animation scale observer in the immutable settings session (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Added the exact public animation-scale observer after the manual SettingsActivity run identified its URI. The settings owner verifies modeled read access and fresh-session default behavior. All 809 grouped unit tests and both Clippy profiles passed.

### AET-147 · Integrate offline dashboard evidence and preserve historical flows (20/12/2026)

[Evidence](../../tasks/evidencias/147/plano-dashboard-pos-m06.md). All 14 historical diagram objects were preserved byte-identically and three flow pages were added. The reader links observations to case, generation and PID with explicit missing values. 31 dashboard tests, three generator tests, debug build, archived textual replay and 55×25 terminal control passed. S2 is complete; the remaining evidence sources and integrated acceptance for S3/S4 are open.

### AET-155 · Inspect Activity transition cadence (20/12/2026)

[Offline investigation](../../tasks/evidencias/152/atividade-fluida.md). The preserved build 88 traces show gaps in modal presentation timing and wire serial to Android frame correlation. The identified Settings session had 47 base receipt intervals with median 15.794 ms and maximum 25.670 ms. Its later frame does not identify a successful destination. Transition benchmarks require complete functional sessions and explicit correlation.

### AET-169 · Prepare the integrated validation matrix (20/12/2026)

[Matrix](../../tasks/evidencias/169/matriz-validacao-d.md) and offline replay. Four local tests passed in 223710.Bpl5kwQd. The replay checks the independently recorded executable, PID, script, presentation, retirement and fatal logs. The matrix retains D–G prerequisites, identifies missing selective-replay metadata and describes acceptance for each regime. No integrated validation was run.

### AET-169 · Experimental build 90 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.13 build 90. Build 90 contains the separate fixes for the Calculator popup retirement race and the SettingsActivity clipboard consumer, plus the direct vsync collection receipt. Builds and local tests succeeded; visual verification remains pending.

### AET-169 · Record the independent CLI and binary identity in graphical collections (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Graphical collection metadata now binds the CLI PID, command, version, binary digest and script digest independently of the Binder evidence. All 46 local instrumentation tests passed.

### AET-169 · Require the Clipboard facade in build 90 benchmark profiles (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Updated the build-specific facade ownership check to include Clipboard in build 90. All 45 offline instrumentation controls passed.

### AET-169 · Require the direct display to revoke and join its vsync workers (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Joined the direct session vsync workers after revocation and required a successful collection receipt. Three shutdown controls and both Clippy profiles passed, while preserving managed behavior.

### AET-169 · Drain the retiring popup before presenting the next Activity (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Resolved the popup handoff race in the presentation owner and added independent Settings/About return-and-evaluate controls. All 804 unit tests, the real-manifest sequential visit test, both Clippy profiles and 45 instrumentation tests passed. Functional visual checks remain pending.

### AET-169 · Offer a session scoped clipboard reader and the enabled accessibility list (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Implemented bounded initial clipboard read contracts and the enabled accessibility list for the SettingsActivity consumer. All 804 release unit tests and both Clippy profiles passed after the profile inventory was updated. No host pasteboard access was granted.

### AET-062 · Static CLI admission controls on build 89 (20/12/2026)

[Results](../../tasks/evidencias/062/preflight-c.md). Counter and Calculator matched the reviewed registry. Signed Notes and OpenCalc passed static preflight with an admission pending result; their install --check was refused. The eleven-case batch initially passed ten; the chosen modification in the signing block did not invalidate the signature and was rejected by the registry/profile. A corrected control changed signed ZIP metadata on the owned fixture and demonstrated signature rejection in a selective repeat. No app was installed or executed.

### AET-169 · Experimental build 89 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.12 build 89. Build 89 includes authenticated static preflight, AppOps discovery, SoundPool provision for the canonical managed role and sequential-visit tests. The popup retirement race in the Calculator remains under repair. Full functional acceptance is pending.

### AET-169 · Identify the two original connectivity modules and their shared identity (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Recovered both signed connectivity modules from the locked reference image and verified their shared UID, process, protected service actions and digests. Managed reference binding still needs an authorized module profile.

### AET-062 · Authenticated APK preflight (20/12/2026)

[Implementation](../../tasks/evidencias/062/preflight-c.md) and [admission plan](../../tasks/evidencias/062/admissao-generica.md). The CLI preflight authenticates the same bounded bytes used by the inventory, and independently evaluates the existing visual profile and reviewed registry. The five new local tests passed in 221533.ukc8EPIx (795 tests, 25 ignored), CLI tests in 221645.0Es0ES77 and Clippy in both release profiles in 221645.d36MBfuD and 221656.6BtQlAHE. The external APK preflight battery remains pending. Generic installation and execution grants require subsequent recortes.

### AET-169 · Project the verified SoundPool closure only to the canonical managed worker (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Pinned the original SoundPool library after checking the transitive closure and native symbols. The canonical managed role selection and extraction checks passed. Android initialization remains unverified.

### AET-169 · Check sequential Settings and About visits with retired Activity tokens (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Sequential private visits passed with the real Calculator manifest. Manual build 88 runs exposed a separate popup retirement race at the Activity window transfer. The visual contract remains open.

### AET-169 · Observe AppOps discovery without admitting an operation (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Added consumer-scoped AppOps discovery after inspecting the retained transaction counters. No AppOps policy or operation was enabled. Grouped release tests and both Clippy profiles passed.

### AET-169 · Match the QuickCore facade profile to the benchmark build (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Benchmark ownership checks now use the recorded build to require the current vibrator_manager facade while retaining historical profiles. All 44 local instrumentation tests passed.

### AET-169 · Experimental build 88 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.11 build 88. Settings and About Activity contracts integrated in source. Both release binaries and the instrumented build succeeded. Nine CLI tests passed. Full graphical validation remains pending.

### AET-153 · Fossify Music Player contract inspection (20/12/2026)

[Evidence](../../tasks/evidencias/153/fossify.md). Verified the signed APK and traced its Media3, AudioTrack, MediaCodec and metadata paths statically. Playback and API-level contract tests remain pending.

### AET-169 · Carry same process Activity extras and project declared menu destinations (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Implemented bounded same-process extras relay and explicit ActivityInfo projection for Settings and About. Real-manifest controls passed. 790 unit tests passed, 24 ignored, both Clippy profiles passed. No full functional validation yet.

### AET-154 · Expand the static APK and service inventory (20/12/2026)

[Evidence](../../tasks/evidencias/154/catalogo.md). Five authenticated inputs were inspected. The nine-column APK inventory cites 54 distinct services alongside the preserved historical matrix. Three local controls passed and regeneration was byte-identical. Functional admission and execution are pending.

### AET-153 · Offline playback inputs on macOS (20/12/2026)

[Host probe](../../tasks/evidencias/153/leitura_host.md). Six native decodes of 96,000 frames each, 24 seeks and a four-note MIDI sequence passed along with four negative controls. No audio device or Android process was started. Architecture and output latency remain open.

### AET-153 · Generate reproducible media inputs (20/12/2026)

[Fixture checks](../../tasks/evidencias/153/amostras.md). Two byte-identical generations of six audio files and a MIDI track on macOS 27 with FFmpeg 9.1 and afconvert. Corruption controls passed. No AMR-NB encoder available. Android playback remains untested.

### AET-169 · Scope virtual key feedback to the admitted visual session (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). The four captured Calculator virtual key requests passed isolated replay. The reference itself failed ADR 084. No actuator is advertised. 788 unit tests passed, 23 ignored, Clippy passed both profiles.

### AET-169 · Run Calculator popup and Activity checks as independent batch cases (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Two independent QuickCore cases now check the Calculator popup and Activity round trip. 43 local controls and 14 batch tests passed. Neither shortened diagnostic qualifies as a functional pass.

### AET-169 · Back growing Icing trie arrays only after verified file extension (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Restricted managed Icing trie mappings to the two document mappers and verified file growth. Release library tests passed (787, 22 ignored). Both Clippy profiles passed after replacing calls newer than Rust 1.85. AppSearch startup remains unverified.

### AET-169 · Experimental build 87 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.10 build 87. The instrumented menu and Activity return no longer rejected layer transactions. Priority remains a fatal gate. 786 active tests, offline audio replay, both Clippy profiles and dashboard checks passed.

### AET-169 · Replay Calculator audio requests and keep the package inventory independent of keystore (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Calculator sent one audio query and four one-way click effects. Offline replay matched the captured response. The managed reference failed on the priority exception and missing libsoundpool.so. The package inventory now compiles without keystore.

### AET-169 · Release remaining panel allocations after closing the preview (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). All six allocations were released in the menu capture. No layer transaction was rejected. The menu matched its prior image and a separate return capture preserved the expression pixel for pixel. Priority still failed both sessions. 35 compositor tests passed and Clippy passed.

### AET-169 · Return an unlatched completion to the local transaction listener (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The return capture recorded three empty completions, nine cache releases and no rejected layer transactions. The expression image was identical on return. The priority exception still fails the session. 786 tests passed, 21 ignored and Clippy passed.

### AET-169 · Scope layer opacity and cache release to the owning window (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The menu capture confirmed the RGBX base and transparent RGBA overlay, matching the earlier image. 784 tests passed, 21 ignored, Clippy passed. Completion delivery and teardown calls still require separate handling.

### AET-169 · Decode absent BufferData before the next parcelable (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). A real producer omitted BufferData and its presence word. The corrected parser accepted all five initial BLAST requests across two separate captures. The Calculator menu matched the previous image and the expression matched on return. The sessions failed the priority check.

### AET-169 · Separate empty synchronous submissions from layer and callback requests (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Only an admitted window session may submit a neutral, empty synchronous transaction. Animation, callbacks and layer mutations retain separate diagnostics. 784 tests passed, 21 ignored. Clippy passed.

### AET-169 · Respect initial BLAST backpressure on local window surfaces (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The initial BLAST request now preserves frame order on authorized local layers with automatic timestamps. 783 tests passed, 21 ignored and Clippy passed. The Calculator captures predate this change.

### AET-169 · Prove absent APKs from the sealed single-app inventory (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/pacotes-g6.md). The optional package query now requires a complete single-app inventory to report absence. 780 unit tests passed, 21 ignored. The image review and two Calculator table checks passed separately, as did Clippy. Actual request flags remain to be verified.

### AET-169 · Experimental build 86 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.9 build 86. The Calculator menu and return with 7+8 were visible in separate diagnostic captures. The priority exception still fails the sessions. Dashboard PTY passed with a retained suite after the previous one expired.

### AET-169 · Capture the Calculator return with an unfinished expression (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). QuickCore showed 7+8 before and after the converter. Both the expression and full-screen PNG pairs were byte-identical. Nine collector tests passed. The session failed due to a priority exception. Evaluation to 15 is reserved for D.

### AET-169 · Complete outgoing buffer transactions without claiming presentation (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). QuickCore presented the converter after the hidden queue released frames 8–10. One activityStopped arrived. The session still failed on the independent priority exception. 45 tests and both Clippy profiles passed after cleanup.

### AET-169 · Allow a final layout on the existing paused surface (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). 48 window tests, four Calculator replays and both Clippy profiles passed. The converter reached its window add. No image yet. An outgoing cached buffer submission was rejected.

### AET-169 · Drain an outstanding Metal receipt before offering the next Activity (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The QuickCore menu image shows Settings and About. The picker reached frame 11 acknowledgement but the original window failed a final relayout. Both sessions failed. 44 unit tests and two Clippy profiles passed.

### AET-169 · Separate direct Calculator diagnostics for menu and Activity navigation (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Single-tap diagnostics failed. Menu produced 20 receipts without a confirmed image. After fixing script generation, navigation hit a busy window during pause with frame 11 in flight. The priority exception remains visible. Eight collector tests passed.

### AET-169 · Experimental build 85 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.8 build 85. 778 library tests passed along with four opt-in library checks, CLI, AppSearch, dashboard, PTY and Clippy. Live return across Activities remains unverified.

### AET-169 · Connect private Activity visits and return to the retained caller (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). 778 library tests, three separate Calculator replays and both Clippy profiles passed. The post-draw pause matches the captured request. Stop acknowledgement and return are synthetic. Live navigation is pending.

### AET-169 · Renew the stopped window surface only on the returning layout (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). 48 window tests, the separate Calculator menu replay and both Clippy profiles passed. Returning layout acquired a new surface on the original channel in the model.

### AET-169 · Keep Metal receipts monotonic across independent Android producers (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). 44 compositor and Binder domain tests passed. Both Clippy profiles passed. No Metal session run.

### AET-169 · Retain the original window and channel during local Activity navigation (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). 48 window tests passed with one opt-in case skipped. Both Clippy profiles passed. The authenticated window operations still need the compositor and Activity lifecycle.

### AET-169 · Require a presented modal drawable in the Calculator menu probe (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The earlier snapshot still showed frame 1. Six collector tests and both Swift type checks passed. The new audit step requires a changed modal drawable and matching receipt. Live coverage pending.

### AET-169 · Experimental build 84 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.7 build 84. 775 library and nine CLI tests passed. Four opt-in library checks also passed, alongside AppSearch, dashboard, terminal and Clippy checks. Popup visibility and navigation pending.

### AET-169 · Resolve a second private Activity against its live caller (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Both Activity replays passed. Supplying the missing menu reference completed the three-case replay. 28 authority tests and both Clippy profiles passed. No operational switch yet.

### AET-169 · Attach focusable application dropdowns to the live base window (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). The Calculator supplied distinct popup and Activity requests. Both managed runs failed during animation. Offline replay passed for the popup, including both draw notifications, along with 47 window tests and both Clippy profiles. No visual acceptance.

### AET-169 · Observe same-task stop and return with a two-Activity Android probe (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). An owned API 35 instrumentation APK confirmed stop, save and same-instance restart before the second Activity was destroyed. Five local reader tests passed. This is a reference, not QuickCore validation.

### AET-169 · Track managed tethering consumers without requiring them at direct startup (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Three archived sessions showed 41, 42 and 313 unanswered managed lookups. Five Rust and 16 offline tests passed along with both Clippy profiles. No network capability was added.

### AET-169 · Experimental build 83 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.6 build 83. The production presenter signals an uninterrupted timer. 773 library tests and nine CLI tests passed, plus the dashboard, PTY, AppSearch, Calculator, Counter and Clippy checks. Session comparison remains pending.

### AET-169 · Require an uninterrupted idle interval before automatic withdrawal (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/043/cli.md). The idle interval now requires a timer receipt and rejects interactive sessions while keeping normal input delivery. Production Swift compiled, three startup tests and both Clippy profiles passed.

### AET-169 · Observe native and managed priority inheritance in one Android app (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Four reader tests passed. A first AVD session ended before APK installation. A fresh supervised run confirmed different Bionic and Java child priorities under the same creator. Guest scheduling remains restricted.

### AET-169 · Tie direct activity traces to the supervised process through retirement (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/encerramento-g9.md). The direct supervisor records the worker PID before release and after drain and wait. 104 composition and 16 lab tests passed, nine ignored. Both Clippy profiles passed. Real retirement still needs stage D.

### AET-169 · Distinguish manager interest from Binder dispatch by consumer (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Five inventory tests, six offer tests, two Rust tests and both release Clippy profiles passed. Archived traces show dispatch may appear without a recorded lookup.

### AET-169 · Experimental build 82 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.5 build 82. Nine CLI, 773 library and 16 dashboard tests passed. AppSearch, Calculator, Counter, PTY and all three Clippy checks passed separately. No functional validation.

### AET-169 · Reject partial and duplicated Binder counter reports (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Three counter tests and ten capture tests passed. The mixed historical batch correctly failed. G5, G9 and G10 tables match byte for byte with their corresponding method maps.

### AET-169 · Summarize measured startup intervals across repeated launches (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/043/cli.md). Nine CLI tests and six comparator tests passed along with both Clippy profiles. Timing columns must sum to the observed launch. No performance claims.

### AET-169 · Require benchmark diagnostics before discarding transient logs (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/043/cli.md). Transient log checks now require applicable worker streams and surface failures before cleanup. Nine diagnostics tests, four startup tests and both release Clippy profiles passed. Synthetic exceptions were intentional.

### AET-169 · Require observed Binder ownership and app attach in regime comparisons (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Five interleaving and ten owner tests passed. A historical Counter trace linked activity 25 to the observed offer and app PID. The reader rejected either PID change. No performance claim.

### AET-169 · Bind interactive audio observations to their own Calculator session (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Historical Counter and Calculator interactions dispatched audio operations 182 and 51. Six Counter openings without input did not. Both Calculator pixel matches had eight uncaught exceptions each under the current fatal-log policy. Ten synthetic tests passed and three archived script outcomes were classified correctly. No audio playback verdict.

### AET-169 · Prepare interleaved production bench comparisons for stage G (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/043/cli.md). Five synthetic checks passed for the stage G comparison tool. It requires complete interleaved sessions and consistent builds, pressure, energy and regime ownership. No live performance series was started.

### AET-169 · Experimental build 81 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.4 build 81. The release library passed 772 tests with 18 skipped. Two of those passed separately. Eight CLI checks, one AppSearch fixture, 16 dashboard checks, terminal updates and Clippy passed. No live Android app run.

### AET-169 · Honor append semantics and bound writes at the effective file end (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The prior volume test failed with EFBIG. The focused replay and all 42 descriptor tests passed after correction, as did both Clippy profiles. A dedicated Android 15 probe confirmed append bytes and cursor positions. No integrated APK verdict.

### AET-169 · Replay Icing growth and reopen both URI index mappings (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Three search index tests and Clippy passed. Both mappings retained their test markers across a new volume generation. Actual AppSearch pruning remains unverified.

### AET-169 · Require a live visual session for Activity lifecycle acknowledgments (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/encerramento-g9.md). 28 authority tests passed. The separate Calculator replay initially lacked the reference environment, then passed with the original capture and APK. The transport test and both Clippy configurations passed. Live shutdown remains pending.

### AET-169 · Correlate the picker caller with its pause and asynchronous stop (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Offline capture (8) and storage (2) tests passed. Replaying 220708 confirms only one launch. The new collector requires the second caller's pause and stop, without reading saved state. No real picker sequence yet.

### AET-169 · Experimental build 80 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.3 build 80. 769 library tests passed, 18 skipped. The installed profile check passed separately, as did 8 CLI, one local AppSearch and 16 dashboard tests, the live terminal check and Clippy. This build has no integrated or differential verdict.

### AET-169 · Rotate unpinned Activity and input diagnostics through the shared suite store (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Both synthetic collector tests and all three storage tests passed. Incomplete references no longer acquire a permanent pin before their first operation. No original logs were moved.

### AET-169 · Report independent process and thread maxima across session samples (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/043/cli.md). Release unit checks passed for startup (4) and CLI (8). The peak footprint, largest process count and largest thread count can occur at different times. No application comparison yet.

### AET-169 · Distinguish Java thread inheritance from a caller-only priority request (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). The Android app-UID control distinguished Java inheritance from native caller priority. Six Darwin policy tests and the negative app authorization control passed. The new child requested its own QoS and restored it without changing its parent.

### AET-169 · Record foreground HandlerThread behavior under a dedicated Android app UID (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). A standalone Android 15 app observed foreground nice 0 to −2 to 0, a Java child at 0 and the instrumentation creator unchanged at −8. Three parser tests and three retention tests passed. No Aether scheduling permission changed.

### AET-169 · Check managed offers against secondary service failures (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The managed manifest covers 17 B2 components. The offline checker now distinguishes publication, asynchronous AppSearch pruning failure and ADR 084 log failures. Five Rust tests, eight Python tests and both Clippy profiles passed.

### AET-169 · Reuse the built-in display reply only after validating each request (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). G5 and G9 each contain 13 identical display replies. Four unit checks and both Clippy profiles passed. Requests still cross Binder and are authenticated individually. No measured speedup claimed.

### AET-169 · Defer access to the Icing header until its inode grows (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). All 11 index checks and both Clippy profiles passed. The URI metadata page stayed inaccessible until two partial writes reached the pinned length. No Android boot was inferred.

### AET-169 · Pin authorized document index views and sync their owned ranges (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Ten index checks and both Clippy profiles passed. Authenticated managed Icing views share the existing writer lease without granting SQLite access. The empty metadata file still requires a deferred view.

### AET-169 · Guard the post-draw Activity reference by the local drawable and Binder replies (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/vinculo-g12.md). Four offline collector checks passed. The locked display prevented the tap. Only MainActivity was confirmed in the captured Binder exchange.

### AET-169 · Experimental build 79 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.2 build 79. Managed startup fixes for tethering statistics and the AppSearch mount. 765 library tests passed with 18 skipped. CLI, dashboard, terminal and Clippy checks passed. No integrated validation.

### AET-169 · Publish the measured AppSearch mount for authenticated managed libraries (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The three verified native libraries now expose the same 120-byte statfs result as the checked reference. The managed collector reached frame submission but macOS was locked. Icing still failed to map the document index.

### AET-169 · Serve the empty tethering inventory to the authenticated managed domain (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The managed reference reached phase 600 after the authenticated empty INetd 14 result. All 17 netd tests and both Clippy profiles passed. The reference still failed before input on missing fstatfs metadata.

### AET-169 · Experimental build 78 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.1 build 78. This patch includes modal admission after an interactive receipt and managed changes for device events, accounting and AppSearch. CLI and dashboard checks passed. Android sessions await stage D.

### AET-169 · Provision the verified AppSearch native payload for managed sessions (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The two AppSearch worker failures share a missing native library. Provisioned three verified libraries from the same reference APEX as the service JAR. The managed policy gate and artifact checks passed offline. 764 unit tests passed, 18 ignored. Both Clippy profiles passed.

### AET-169 · Keep native network statistics readers separate from the configuration writer (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The installed native reader opens the configuration with read-only flags. The duplicated view cannot upgrade to the writer or acquire a statistics barrier. 764 library tests passed, 18 ignored. Both Clippy profiles passed.

### AET-169 · Serialize the two network accounting views in the netd lease (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The netd lease serializes A/B selection in the no-IP profile. Closing the guest synchronization descriptor checks the same generation outside the descriptor lock. 763 unit tests passed, 18 ignored. Both Clippy profiles passed.

### AET-169 · Scope guest device-event polling to the managed system domain (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Verified the installed ARM64 consumer against Android 15 r1. The managed domain can subscribe to a session with no device producers. No host device events are exposed. 761 unit tests passed, 18 ignored. Both Clippy profiles passed. Managed boot pending.

### AET-169 · Admit one centered dialog over a confirmed QuickCore activity (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). The direct window session now admits one centered modal after an interactive base receipt. Local tests covered loss of channel, focus transfer, dismissal and process death. 759 library tests passed, 18 ignored. Receipt retention passed separately. Both Clippy profiles passed.

### AET-169 · Preserve the local RGBA allocation through cached dialog submissions (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). The cached allocation carries its pixel format. Local RGBA reuse preserves in-flight rights. 757 unit tests passed, 18 ignored. Both Clippy profiles passed.

### AET-169 · Experimental build 77 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.10.0 build 77. Bench samples session physical footprint and per-process usage with a ten-second idle interval. Scoped the VM walk in the live test to children under test control after ESRCH in the parallel run. Rerun passed 756 library and eight CLI tests. Functional comparison pending.

### AET-169 · Measure session memory and ten-second idle usage across launch regimes (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/043/cli.md). Bench now separates startup, ten-second idle, memory inspection and shutdown. The session peak uses simultaneous samples, with per-process peaks and a separate shared-object estimate. Local controls passed 756 library tests with 18 ignored and eight CLI tests, both Clippy profiles and adapter syntax. Integrated measurements pending.

### AET-169 · Scope modal focus and gesture delivery to a confirmed local layer (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). Local focus, cancellation, receipt gating and translated coordinates passed isolated tests. Release tests passed 753 with 18 ignored. Both Clippy profiles passed. Dialog creation and removal remain gated.

### AET-169 · Monitor base and dialog input acknowledgements in the same host poll (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). The existing poll monitors both channels and the earliest deadline. Simultaneous Binder and second-channel readiness and the Binder-only negative control passed. Release tests passed 750 with 18 ignored and Clippy passed in both profiles.

### AET-169 · Bind modal submissions to the held base and the exact Metal receipt (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). The compositor can lend the held base only to a local modal overlay. Scene identity, buffer lifetime and receipt tests passed. Release tests passed 750 with 18 ignored and Clippy passed twice. Admission and actual delivery remain pending.

### AET-169 · Validate on-demand modal mappings and composite premultiplied pixels in Metal (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). The Metal kernel passed an isolated three-pixel test with and without dim and after removal. Swift builds, receipt checks, Clang ASan/UBSan descriptor controls and suite syntax passed. Sender, focus and app-level validation remain open.

### AET-169 · Model centered application window geometry in owner and client pixels (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). Centered application window projection now distinguishes display and producer pixels, surface padding and dim. Release tests passed 747 with 18 ignored and Clippy passed twice. Secondary admission is still gated on Metal composition and focus transfer.

### AET-169 · Connect the managed capture observer to the session audio policy (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The managed tracker now uses the authenticated audio client and a single watched listener on policy operation 95. Release tests passed 745 with 18 ignored, both Clippy configurations and ELF ownership checks passed. Runtime verification remains open, including the separate SoundPool load failure.

### AET-169 · End managed wakeup reads when the hosted profile lacks Android suspend (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Managed BatteryStats uses r1's terminal read for an absent suspend source. Canonical JNI relink, ELF and ownership checks passed. Release tests passed 744 with 18 ignored and both Clippy profiles passed. Runtime confirmation pending.

### AET-169 · Load Vision only for OCR and compare the captured virtual keyboard reply (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). A local key exposed one byte of generation difference across 6744 bytes. Both capture attempts failed overall, the second on seven uncaught managed exceptions. No acceptance. 744 tests passed, 18 ignored. The selected offline comparison, formatting and Clippy passed.

### AET-169 · Check caller identity before secondary window and Activity policy (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/janelas-g12.md). Scoped diagnostics for rejected secondary windows and additional launches preserve identity checks and allocate no new channels. 744 library tests passed, 17 ignored. Formatting and both Clippy profiles passed. Dialog support still pending.

### AET-169 · Check networking connector actions in authenticated managed APK manifests (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The authenticated image has 13 packages and 36 service actions, with no in-process or standalone candidates for either network connector. Preserved both boot errors. The selected offline test, 742 library tests, formatting and Clippy passed. 17 ignored.

### AET-169 · Experimental build 76 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.9.3 build 76. 742 library tests passed with 17 ignored. One separately selected offline check, 7 CLI and 29 dashboard tests, PTY updates, formatting and Clippy passed. Keyboard, managed JNI and VINTF changes await D.

### AET-169 · Declare the managed altitude service in the framework VINTF inventory (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Added only Android r1’s altitude v2 declaration to managed framework inventories. Confirmed upstream XML, seven owner checks, 742 passing library tests with 17 ignored, formatting and both Clippy runs. Publication awaits D.

### AET-169 · Respect missing thermal HAL in managed hardware properties (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). The managed no-HAL profile keeps Java authorization and returns typed empty readings. Four JNI signatures match Android r1. Checked ELF, symbols, 6 ownership controls, 741 library tests with 17 ignored, formatting and both Clippy profiles. Managed startup remains unverified.

### AET-169 · Declare SDR conversion capabilities in the managed display bridge (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/hibrido-g11.md). Reproduced the old managed JNI and both legacy recipes. The scoped SDR capability query preserves dynamic symbols and dependencies. ELF and single-owner checks passed, 741 release tests passed, 17 ignored, both Clippy profiles passed. Guest readiness pending.

### AET-169 · Serve the session virtual keyboard from pinned Android key definitions (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Input 3 and 2 share the dispatcher’s virtual id. Offline generation uses pinned AOSP inputs. 741 release tests passed, 17 ignored. Both Clippy profiles, formatting and regeneration passed. Binder comparison pending.

### AET-169 · Experimental build 75 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.9.2 build 75. Passed 739 library tests with 17 ignored, one separately selected offline check, 7 CLI and 29 dashboard tests, PTY updates, formatting and Clippy. Guest behavior awaits stage D.

### AET-169 · Report IME tracker absence in the QuickCore no-IME profile (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). The no-IME session explicitly reports no tracking endpoint. Android r1 handles this case but its full service supplies a tracker. 739 release library tests passed, 17 ignored. Formatting and both Clippy configurations passed.

### AET-169 · Authorize read-only DeviceConfig observer lifetimes in QuickCore (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). Fossify reached three distinct main-thread failures in manual build 74 runs. Added scoped immutable Settings observers. 738 release library tests passed, 17 ignored. Formatting and both Clippy configurations passed. Menu replay pending.

### AET-169 · Track input listener lifetime and correct explicit AIDL transaction IDs (20/12/2026)

[Implementation and evidence](../../tasks/evidencias/169/operacoes-g10.md). 736 library tests passed (17 ignored), both Clippy runs and six local Python tests passed. The instrumented presenter built. AIDL IDs match the SDK compiler. No live keyboard capture yet.

### AET-169 · Build 74 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.9.1 build 74. QuickCore now handles the velocity strategy query. Release builds, scoped formatting, Clippy, 735 library tests (17 ignored), an offline profile control, seven CLI and 29 dashboard tests and PTY checks passed. Interactive behavior remains unverified.

### AET-169 · Managed startup diagnostics (20/12/2026)

[Two archived Fossify sessions](../../tasks/evidencias/169/hibrido-g11.md) showed five managed startup failures each, including two after a Binder offer. Strict mode rejected both old manifests as expected. Five Python tests, the offline SystemConfig control, scoped formatting, 735 library tests (17 ignored) and both Clippy runs passed. No guest launch.

### AET-169 · Local Binder transport (20/12/2026)

[Four local broker tests](../../tasks/evidencias/169/transporte-g3.md) cover ordered anonymous callbacks, single-thread dispatch, nested transaction affinity and peer loss during an outstanding call in both directions. Scoped formatting, 735 release library tests (17 ignored) and both Clippy configurations passed. Guest integration pending D.

### AET-169 · First touch and input ownership (20/12/2026)

[Fossify](../../tasks/evidencias/169/operacoes-g10.md) reached input dispatch and dereferenced a missing InputManagerGlobal. Implemented the read-only strategy query in QuickCore. [Managed owners](../../tasks/evidencias/169/hibrido-g11.md) now cover twelve components. Rejected a shell-only trace and inspected two archived app sessions. Scoped formatting, four Python tests, 731 Rust library tests (17 ignored) and Clippy with and without keystore passed. Live touch and shutdown pending D.

### AET-169 · Build 73 (20/12/2026)

[CLI and dashboard](../../tasks/evidencias/043/cli.md) report 0.9.0 build 73. Experimental temporary APK path for QuickCore. Release builds, scoped formatting, Clippy, 729 library tests (17 ignored), two separately selected offline controls, seven CLI and 29 dashboard tests and PTY checks passed. APK execution pending stage D.

### AET-169 · Package state G6.7z (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The experimental APK path now composes temporary installation and uses the existing launch path. Fresh settings reproduced the reference binding and three global responses. Unmodelled global reads fail explicitly. 729 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7y (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The staged code and real data directories now share one private lease in the fixture. The published package state and installed code checks agreed. Native extraction remains out of scope for this proof. 728 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7x (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Both replica pairs were sealed in the first generation. The private volume reopened with the expected package state and refused a second publication. 728 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7w (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The private installd operation uses a leased directory and a separate policy evaluator. The local channel test reproduced Darwin EINVAL and passed after timeouts moved before the exchange. No process-level acceptance. 727 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7v (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The package scan requested 13 data pairs. The isolated installd fixture created both roots per package, verified identities and matched the installed app check. Test authorization only. 726 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7u (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · One fresh transaction produced all three settings files and matched the full package list. The unit test used synthetic inode pairs and checked missing and duplicate data, first activation and idempotence. 726 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7t (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The on-demand product reader verified each pinned APK and retained its parsed manifest in scan order. The complete document comparison and independent Counter permission check passed. 726 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7s (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The initial package document matched all 91,345 Fossify reference bytes with volatile inputs supplied by the test. A second emission verified fresh domain links and the selected ARM64 ABI. 726 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7r (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The first-use test now distinguishes live contention, wrong identity and stale state. Reused the bounded test-only reopen from AET-149 without retrying writes. The isolated test, four volume controls and retained profile checks passed. 724 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7q (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · All thirteen system entries matched for code and library paths, ABI, flags, version, target SDK and IDs. After a concurrent WouldBlock, the replica check passed separately and in the library. The first failure remains recorded. 724 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7p (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The first differing byte exposed missing build and vendor areas in the test input. Both version records matched all 426 bytes using the normal staged QuickCore properties. The permission profile passed separately. 724 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7o (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · A fresh product scan allocated all 14 IDs and reproduced both tables independently of the retained installation timestamps. Thirty retained system rosters had the same order. The Counter permission profile also passed. 723 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7n (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Fixed effective permission definitions for the current product. The retained package tables matched 993 declarations including 969 platform entries. Counter permission checks passed separately. 722 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7m (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The 14-package signing sections matched 11,158 reindexed bytes. Separate retained controls passed for restrictions, package list and application attributes. 720 passed, seventeen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7l (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Recovered public signing metadata for the four local admitted APKs and rejected truncated copies in a separate offline check. Kept the Rust 1.85 minimum. 719 passed, sixteen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7k (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · A retained Fossify package entry exposed a missing component-level direct boot bit. Rechecked the corrected manifest projection and the package attributes independently, including refusals for unresolved references. The initial synthetic fixture lacked a target SDK and now explicitly exercises API 35. 717 passed, fifteen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Stage C coverage (20/12/2026)

[Coverage review](../../tasks/evidencias/169/cobertura-c.md) at ff6bc743 reconciles six implementation items with retained unit results. 62 of 86 items checked. Integrated validation remains open.

### AET-169 · Package state G6.7j (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The direct plan checks the existing CE and DE roots against sealed user state before asking installd for an opening receipt. Four installations matched. Two more offline snapshot tests passed. 715 passed, fourteen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Follow-up on build 72 (20/12/2026)

[Manual Counter session](../../tasks/evidencias/169/janelas-g12.md) · Both audio transactions were dispatched. Two resize receipts, 580 presentations and revocation observed. The software Canvas skipped the patterned ripple. No counter value or independent exit status recorded.

### AET-169 · Package state G6.7i (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Reconstructing initial user records and applying first component use reproduced the archived restrictions exactly from supplied metadata. The isolated replay passed after fixing a Clippy lifetime issue. 715 passed, thirteen ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.5z (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The first rejected two-object parcel declared a layer. The shared decoder now distinguishes it from eviction without granting scene mutation. 714 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Build 72 (20/12/2026)

[Release 0.8.3+72](../../tasks/evidencias/043/cli.md) · CLI and dashboard built, versions and PTY checked. Library 713 passed, 12 ignored, CLI 7 and dashboard 29 passed, two offline Calculator tests passed. Scoped formatting and Clippy passed. No app launch.

### AET-169 · Direct Binder domain G12.5y (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The session exposes the navigation repeat query and validates one-way UI effects without granting playback. The broker supplies the visual SID for PID-zero notifications. Fixed a test borrow error. Audit Clippy passed. 713 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.5x (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The maintainer trace and one isolated QuickCore diagnostic both failed before the click listener. LIST_config ran twice during input. Audio lookup was absent. The diagnostic exited 1 and is retained. 711 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No acceptance.

### AET-169 · Build 71 (20/12/2026)

[Release 0.8.3+71](../../tasks/evidencias/043/cli.md) · CLI and dashboard built, versions and PTY checked. Library 711 passed, 12 ignored, CLI 7 and dashboard 29 passed, two offline Calculator tests passed. Scoped formatting and Clippy passed. No app launch.

### AET-169 · Direct Binder domain G12.5w (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Interactive frames always carry their actual dimensions. Legacy decoding stays in the reader. Local C transport passed with zero descriptor delta. Both Swift variants typechecked. 711 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.5v (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The window session accepts bounded top-left changes through either layout operation. A stale input extent is rejected. Local parcel tests only. 711 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.5u (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Panel crops follow the latched display and truncated relayout tails are rejected. A package replica test returned WouldBlock on the first run and passed in isolation and in the unchanged library rerun. 710 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G11.1 (20/12/2026)

[Local evidence](../../tasks/evidencias/169/hibrido-g11.md) · The managed visual manifest now records eleven planned responsibilities. The original count assertion missed one entry. Corrected it against B2. Three offline comparator tests passed. Two archived Calculator logs were inspected for offer attempts only. 710 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G3.1 (20/12/2026)

[Local evidence](../../tasks/evidencias/169/transporte-g3.md) · Nested synchronous callbacks now receive INVALID_OPERATION on the original thread while the client retains the outer buffer. A scripted transport peer checked two reentries before a reply and before peer death. 709 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · G10.3x and build 70 (20/12/2026)

[QoS probe](../../tasks/evidencias/169/operacoes-g10.md) · No observed propagation of the requested class to a Builder child. Both sampled priority fields stayed at 31. Scheduler restrictions unchanged. [Release 0.8.2+70](../../tasks/evidencias/043/cli.md) · CLI and dashboard built, versions and PTY checked. Library 708 passed, 12 ignored, CLI 7 and dashboard 29 passed, two separate Calculator tests passed offline. Scoped formatting and Clippy passed. No app launch.

### AET-169 · Direct Binder domain G12.4ag (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · A same-process Activity handoff uses separate tokens and the original window endpoint. Offline Calculator requests exposed a missing reset flag. The corrected isolated replay passed with a normalized embedded application. No live transition yet. 707 passed, twelve ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.4af (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Window token transfer requires the authorized publisher, the current token and no live window. Fixed a test writer compilation error before rerunning all checks. 706 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.4ae (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The package owner projects private Activity metadata with no overrides. The separate installed Calculator test passed both flag sets and refused another UID. 706 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-170 · Build 69 (20/12/2026)

[0.8.1+69](../../tasks/evidencias/043/cli.md) · Rebuilt the pinned visual worker with ART output separate from lifecycle events. Both release builds, version checks, PTY, scoped formatting and Clippy passed. Library 705 passed and 11 ignored, CLI 7, dashboard 29 and Python 36 passed. No guest rerun.

### AET-169 · G12.4ad (20/12/2026)

[SystemServer reference](../../tasks/evidencias/169/vinculo-g12.md) · Build 68 Fossify handoff failed (CLI 3, collector 1). ART diagnostics entered the strict lifecycle stream. Binder reply incomplete and worker priority denied. Recovered the second start request before the initial resume acknowledgement. No acceptance.

### AET-169 · Direct Binder domain G12.2ag (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The existing CE lease backs a process-local storage query. The removed volume and denied directory creation grant no filesystem access. 705 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.5d (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Reviewed all pinned provider actions and limited empty replies to proven absence. Both offline product and APK checks passed after correcting the inventory and test placement. 704 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.5c (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Proven service absence is answered before reading the clock or product inventories. One additional local APK test passed. 703 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2af (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · A private provider is delivered to its owner and publication gates completion of attach. The existing Counter capture is unchanged. A separate installed APK test passed. 701 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Host scheduler G10.3s (20/12/2026)

[Local pthread observations](../../tasks/evidencias/169/operacoes-g10.md) · Mach precedence reset left QoS unspecified. Self QoS restored the original requested class. Peer and process nice stayed unchanged. 699 library tests passed, eleven ignored. Scoped formatting and both Clippy configurations passed after documenting the test FFI. No production policy change.

### AET-043 · Terminal diagnostics (20/12/2026)

[Build 68](../../tasks/evidencias/043/cli.md) · CLI and dashboard 0.8.0+68. Terminal-only diagnostics share the existing private session and cleanup. Scoped formatting, 697 library tests (eleven ignored), seven CLI tests, 29 dashboard tests, PTY and Clippy passed. No Android run.

### AET-169 · Package state G6.5b (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Fixed an initial fixture lifetime error. One additional offline test matched all three manifest entries on the installed APK and rejected a foreign UID. Binding and publication remain open. 696 passed, eleven ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.5a (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The app can query its own launcher pair without requesting either product inventory. The discovery trace only establishes the count. 695 passed, ten ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-170 and AET-169 · Counter geometry G12.4ac (20/12/2026)

[Offline observations](../../tasks/evidencias/170/geometria.md) · Five layout tests passed. The post-compatibility reference and both failed QuickCore sessions used the same extent and backing scale. No resize request in the traces. No pixel verdict or guest run.

### AET-169 · Package state G6.7h (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The Rust projection matched all 14 lines of the retained Android package list. Separate pinned APK and ABX test passed, including negative controls for identity and path. No publication. 694 passed, ten ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · User storage G6.6a (20/12/2026)

[Evidence](../../tasks/evidencias/169/pacotes-g6.md) · Two manual Fossify openings failed in SharedPreferences. User transaction 77 now consults the session CE grant. The separate Hybrid run has an uncaught exception despite clean presentation withdrawal. Scoped rustfmt, 694 library tests and Clippy with and without keystore passed, nine tests ignored. No guest rerun.

### AET-043 and AET-169 · CLI to Metal (20/12/2026)

[Build 67](../../tasks/evidencias/043/cli.md) · New public measurement option, 0.7.0+67. CLI and dashboard versions agree. Scoped formatting, adapter syntax, 693 library tests (nine ignored), seven CLI tests, 29 dashboard tests, PTY and Clippy passed. No Android run or performance claim. Includes the G12.2ad provider change.

### AET-169 · Direct Binder domain G12.2ad (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Two manual Counter sessions presented frames then failed during pointer processing. Public DeviceConfig reads now use the admitted session table and lazy tracking. 691 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7g (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The list writer can reject unmodelled permission groups without affecting feature reads. The separate pinned platform check also passed. 690 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7f (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The stopped package transition now runs at authorized direct worker release. A temporary volume test covered stale and repeated writes, reopening and preservation of packages.xml. 689 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7e (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · Both replica names changed together on a temporary volume. Recovery, mismatch and oversized input controls left the generation unchanged. 688 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Package state G6.7d (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · First-use ABX rewriting preserves typed data, nested records and interned references. No installed volume was modified. 686 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct snapshot export order in build 66 (20/12/2026)

[Evidence](../../tasks/evidencias/169/regimes.md#build-66) · The maintainer’s build 65 Counter and Fossify Math launches failed before the manager handshake after 704 and 856 ms. Both manifests referenced an unpublished /data/system node. The native reader reproduced the refusal and accepted the ordered projection. Both builds, scoped formatting, private snapshot and permissions checks, CLI controls, 684 library tests (nine ignored), 29 dashboard tests, PTY and Clippy passed. App startup remains unverified.

### AET-169 · Package state G6.7c (20/12/2026)

[Local evidence](../../tasks/evidencias/169/pacotes-g6.md) · The ordinary app row passes the independent Counter check. Exercised group order, large versions, storage paths and invalid identities. No partial file was published. 684 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Preinstalled font inputs (20/12/2026)

[Inspection](../../tasks/evidencias/169/vinculo-g12.md) · All 208 assets verified and all 204 active files in each configuration were available. The negative control rejected a missing file shared with an ignored family. Rendering remains untested.

### AET-169 · Hosted compositor G12.5t (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The focused client can request a touch mode change on the existing input channel. Checked duplicate suppression, identity, channel loss and the next add. 682 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder diagnostics in build 65 (20/12/2026)

[Evidence](../../tasks/evidencias/169/regimes.md#build-65) · Both release builds, version checks, PTY, 680 library tests (nine ignored), two separate private controls, CLI regime selection, 29 dashboard tests and all three Clippy checks passed. Android integration remains pending.

### AET-169 · Direct Binder domain G12.2ab (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The direct broker now writes first-use and optional totals to the session file. Truncation cannot publish a complete count marker. The original formatting of two unrelated Linux assertions was preserved. 680 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2aa (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Differential-only parcel readers are now test-only. Production modules no longer suppress dead code with keystore. The code path generator and touch mode producer are still pending. 679 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2z (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Local facade offers follow the settings profile. Input client references drain on death or teardown. Direct Binder execution remains unverified. 679 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2y (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The pinned APK roster determines the sandbox provider and property inventory on demand. The separate image check and offline inspection agreed. 678 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2x (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The admitted package backs a local Binder node. Its feature table loads on first use. The separate pinned image check passed. 677 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2w (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Bind now carries both local and remote Binder objects. The display callback is scoped to the live reservation. 676 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct launch wiring in build 64 (20/12/2026)

[Evidence](../../tasks/evidencias/169/regimes.md#build-64) · Installed QuickCore requests now enter the direct supervisor. Scoped formatting, both locked release builds, both Clippy profiles, 675 library tests, a separate private image check, 29 dashboard tests, dashboard Clippy and PTY passed. Nine library tests ignored. No Android execution or equivalence claim.

### AET-169 · Presenter lifetime G9.8f (20/12/2026)

[Local evidence](../../tasks/evidencias/169/encerramento-g9.md) · Local controls exercise presenter notifications and ordered finish over private channels. 673 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5s (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Routed focused keyboard and pointer events to the admitted local window. Preserved the remote scene acknowledgement and key bitset. 671 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5r (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Mapped normalized touches through the current display. Preserved reference coordinates and tested cropped, odd, landscape and maximum dimensions. 669 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5q (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Integrated window responses and the oldest pending deadline into compositor wait. Kept storage revocation exclusive to activity events. 668 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5p (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Sent initial focus from the committed local window through its input connection. Covered unavailable channels, non-focusable windows, duplicate drawing and remote conflicts. 666 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2u (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Staged the installed projection without managed boot files. The separate pinned-image unit passed after using the existing scratch cleanup for read-only APEX directories. 663 passed, nine ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2t (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Composed the installed activity lifetime with optional preview and demand-driven ANGLE. Unit checks cover withdrawal, malformed requests and a non-consuming first read. 662 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2s (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Bound allocator registration to the admitted producer. Reproduced and fixed a Darwin socket timeout setup race with an early publisher close. 660 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2r (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Required manager publication and a live child before handing off the private endpoints. Tested timeout, loss, early exit and shutdown. 659 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct Binder domain G12.2q (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Bound visual participants to a single reserved display and checked cancellation before policy startup. 658 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Manager readiness G12.2p (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The hosted compositor wakes on authorized manager readiness and checks liveness. Local property requests exercised denial, early disconnect and one-shot delivery. 657 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Internal storage admission G12.2o (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · G10.3g assigns storage calls in the three existing traces by operation and caller. The direct launch releases installd before guest handoff and retains vold through drain. Local children exercise release and premature exit. 656 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Internal storage admission G12.2n (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The activity wait includes CE revocation with precedence over concurrent events. The internal vold command reuses directory inventory validation without media access. 655 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Internal storage admission G12.2m (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The private Binder endpoint and its volume lease now survive through activity drain. Negative cases distinguish missing CE or DE roots from a closed broker channel. 654 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Internal storage admission G12.2l (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The internal volume handshake now distinguishes registration from CE preparation. Status-only replies must be exact. A socket pair exercises cancellation and replay. 654 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Internal storage admission G12.2k (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Restricted hosted IVold access to canonical internal CE requests. A socket test now waits for EOF. An unrelated CPU timing assertion passed on isolated and full reruns. 652 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Installed app data G12.2j (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The reserved launch owns the producer channel and passes the pinned data directory to installd. Tests inspect command construction and cancellation without starting a service. 650 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Installed app data G12.2i (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Added an on-demand installed-data witness to the native Binder loop and rejected cross-operation receipts. Tests cover both endpoints in isolation. 650 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Installed app data G12.2h (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Installed CE and DE verification checks policy and recorded identities without running reconciliation. Local tests preserve mismatches and SDK sandbox inodes. 649 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct worker release G12.2g (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Direct workers wait after confinement for service publication and handoff. A local pipe exercised release, cancellation and malformed input. 648 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct activity shutdown G9.8e (20/12/2026)

[Local evidence](../../tasks/evidencias/169/encerramento-g9.md) · Hosted client teardown revokes the private display and wakes the activity even before attach. Unit coverage includes concurrent hangups and deadline handling. 647 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct activity shutdown G9.8d (20/12/2026)

[Local evidence](../../tasks/evidencias/169/encerramento-g9.md) · Bound direct activity serving to worker lifetime and drain identity. A local child covered early death, wrong PID or sequence and failed registration. 646 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5o (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The direct opening owns one window reservation, checked before endpoint acquisition and spawn. Revoked and missing storage paths closed the handoff without acquiring endpoints. 645 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5n (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Separated private display reservation from worker identity delivery. Window manager construction now requires an admitted offer. Tested early registration, revocation and cancellation. 645 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct launch ownership G12.2f (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Tested direct worker admission and checked descriptor cleanup after late replacement. No live broker or guest launch. 644 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Worker identity before spawn G12.2e (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Checked binding and launch identities before spawn, then the live PID at handoff. Invalid plans were rejected before command execution. 644 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Direct storage admission G12.2d (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Kept the verified APK pinned and checked direct storage admission with a local installd witness. The managed proof remains required. The old dashboard orphan was stopped separately after rechecking its revoked terminal and absence of children (075011.cpEtOnyD). 644 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Alias launch plan in build 63 (20/12/2026)

[Evidence](../../tasks/evidencias/169/regimes.md#build-63) · Both installed profiles reached the initial plan and returned 3 before guest startup. Release builds, scoped formatting, both Clippy profiles, 643 library tests, a separate pinned profile check, 29 dashboard tests, dashboard Clippy and PTY passed. Eight library tests ignored. Differential validation pending.

### AET-169 · Initial launch plan and dashboard 62 (20/12/2026)

[Evidence](../../tasks/evidencias/169/regimes.md#build-62) · Counter reached the initial plan. Math stopped at the direct launcher check. Both returned 3 before guest startup. Release builds, scoped formatting and both Clippy profiles passed after narrowing the unused code expectation. Library 642 passed, eight ignored, plus the pinned profile. Dashboard 29 passed, Clippy and PTY including hangup passed. [Old terminal observation](../../tasks/131-dashboard.md) remains distinct from the PTY control.

### AET-169 · Shell referrer visibility G12.4y (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Reused verified ABX tables to filter the shell referrer. Inspected the G9 shell identity separately. 642 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Launcher memory policy G12.4x (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Resolved low RAM lazily with the shared boolean parser. The separate pinned profile test passed. 641 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Initial visual configuration G12.4w (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Built all three configurations from session inputs. The G9 replay supplies sequence numbers and activity identity. Zero and negative sequences were rejected. 640 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Visual locale and direction G12.4v (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Projected user locales, ordered duplicates and RTL direction into the G9 configuration. Unresolved scripts remain unsupported. 640 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Visual input and UI mode G12.4u (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Rebuilt input, color and UI mode fields against the G9 fixture. Checked product resource defaults with aapt2. 638 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Device density G12.4t (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Seven saved property trees lacked both density areas. The pinned image checks passed twice (052026.oQZQfD5u and 052139.kfCFZ4ti). First Clippy without keystore failed on an unused reader after 636 tests passed. Scoped the reader to its consumer. 636 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Logical display profile G12.4s (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The broker and preview share a product display profile. The separate Python visual identity controls passed 17/17 (051553.o2w6t2eI). 634 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Visual product admission G12.2c (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Typed the display reference per test call after borrow errors E0502 and E0506 prevented the first test and Clippy builds. The hosted product now checks display ownership before opening property areas. 633 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Visual activity endpoint G12.2b (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · An initial disconnected socket control failed before registration (631 passed, one failed). A local socket probe confirmed EINVAL from peer_addr. The revised control checks the identity and EOF before readiness. 632 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Permission dispatch G12.2a (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Replaced the fixed-denial callback with direct permission checks. The initial 631-test draft forwarded internal errors. The final test also checks a generic public exception for unsupported queries. 631 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Settings composition G12.3c (20/12/2026)

[Local evidence](../../tasks/evidencias/169/settings-g12.md) · The installed visual profile prepares one provider and binding projection. One separate pinned image control passed (050435.hlgXOJlJ), including uptime bounds and structural equality. 630 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Settings composition G12.3b (20/12/2026)

[Local evidence](../../tasks/evidencias/169/settings-g12.md) · Both checks passed 629 tests. Replaced byte mutations with typed requests asserting each refusal before replaying the three settings reads. 629 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · User font preferences G12.4r (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Both drafts passed 629 tests but Clippy without keystore found a flag unused by that test variant. Added controls for both flag states. Font fields stay outside the core bundle. 629 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Per-app configuration G10.3f (20/12/2026)

[Local evidence](../../tasks/evidencias/169/operacoes-g10.md) · A synthetic grant alone cannot authorize data delivery. Bind and launch exclude the user value on denial. Local dexdump confirmed both configuration flags in the pinned image (005052.mZY3CQf3). 628 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window animation policy G10.3e (20/12/2026)

[Local evidence](../../tasks/evidencias/169/operacoes-g10.md) · Initial projection checks passed 626 tests. Added compositor plan controls for bounds, positive zero, disabled animations and invalid inputs. 627 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Worker binding G12.4q (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The prepared command binds one live child to matching application and sequence. The first draft passed 625 tests. After enforcing single use, one monitor test saw WouldBlock (624 passed, eight ignored). A fork control reproduced deferred EOF. The test now requires hangup and EOF within a bounded wait. 625 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted worker G12.4p (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The visual worker owns the child independently of the managed adapter. A local child returned its live status and actual termination signal through the managed protocol. The direct drain test now runs without an adapter control socket. 624 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Font map delivery G12.4o (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The visual launch model selects the r1 preinstalled font path and refuses imported handles, mismatched launch identities and invalid sequences. Reference FD coverage remains separate. Rendering and cost are unverified. 623 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Installed core settings, build 61 (20/12/2026)

[Evidence](../../tasks/evidencias/169/regimes.md#build-61) · Both installed profiles prepared 20 entries and exited with code 3 before guest startup. Release CLI and dashboard, scoped formatting, Clippy with and without keystore passed. Library 622 passed and eight ignored, one pinned image control passed separately, dashboard 29 passed. Delivery and differential comparison remain pending.

### AET-169 · Font map delivery G12.4m (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · Installed settings reads use the package identity and exact UID. The initial projection skips both the readability index and the generation region. 621 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Font map delivery G12.4l (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The settings reader handles the optional r1 namespace metadata section. All twelve installed tables parsed in a read-only inspection. Gated the generic entry point after a dead-code warning in the featureless build. 620 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Font map delivery G12.4k (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The initial binding resolves non-null DeviceConfig overrides per observed key before conversion, including overrides without a base value. 619 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5m (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The window publisher consumes a bounded registration notification before lookup. The compositor can post without waiting for the activity. Tested timeout and cancellation on either side. 618 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5l (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The supervisor hands the admitted plan to the existing compositor after display authorization. Preparation moved before registration to remove a startup cycle found by inspection. 617 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Hosted compositor G12.5k (20/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Both native endpoints verify the supervisor PID through the kernel after the handshake. Neither replaces a process-table entry when opening or disconnecting. 616 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Font map delivery G12.4j (20/12/2026)

[Local evidence](../../tasks/evidencias/169/vinculo-g12.md) · The reconstructed bind parcel now passes the hosted font-map routing guard. Tests reject mismatched apps, reversed roles and the wrong method or flags. 615 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Settings composition G12.1d (20/12/2026)

[Local evidence](../../tasks/evidencias/169/settings-g12.md) · The broker delivered the captured read through the hosted provider. The local policy stub checked both denial and permission for descriptor use. 614 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · First use by endpoint G10.3d (20/12/2026)

[Local evidence](../../tasks/evidencias/169/operacoes-g10.md) · Shared supervisor PID and node numbers no longer merge observations across roles. Delegated window offers refer to the compositor. Removed a redundant borrow reported by both initial Clippy runs. 613 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Settings composition G12.1c (20/12/2026)

[Local evidence](../../tasks/evidencias/169/settings-g12.md) · The hosted activity principal is scoped to the admitted app and excluded from reference sessions. The broker restricts tracked reads by operation and node. 612 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Settings composition G12.1b (20/12/2026)

[Local evidence](../../tasks/evidencias/169/settings-g12.md) · The anonymous settings provider shares the activity endpoint with a distinct owner for settings data. All three captured reads match. The default library also passed 518 with one ignored. 610 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Settings composition G12.1a (20/12/2026)

[Local evidence](../../tasks/evidencias/169/settings-g12.md) · Generation tracking now allocates shared memory only after an authorized tracked read. The tests cover deferred acquisition, retry, sharing and release. 609 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Activity shutdown G9.8c (20/12/2026)

[Local evidence](../../tasks/evidencias/169/encerramento-g9.md) · One owned sleep child survived mismatched PID and start sequence, then terminated with the expected signal after a matching activity drain. A second stop was refused. 607 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Activity shutdown G9.8b (19/12/2026)

[Local evidence](../../tasks/evidencias/169/encerramento-g9.md) · The activity loop accepts one finish request over a private native pipe. Replay and negative controls covered cancellation, wrong PID, repeat, early shutdown, timeout and transport loss. 606 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Activity shutdown G9.8a (19/12/2026)

[Local evidence](../../tasks/evidencias/169/encerramento-g9.md) · Application thread death, failed bind and EOF fail the drain. The recorded lifecycle releases the thread once on orderly destruction. 605 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5j (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The compositor receives an owned window projection without borrowing the activity launch plan. Its token is filled only by the authenticated offer. 604 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5i (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The first draw uses the retained activity binder. The r1 conversation still matches with wrong sender, malformed and repeated notifications rejected or ignored. 604 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5h (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The publisher pins the remote window handle before freeing the reply slot. In-memory Binder controls covered ownership, denied transfer, expiration, invalid start and duplicate publication. 603 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5g (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The pinned policy denies window registration to SurfaceFlinger and direct lookup to the visual app. The optional receiver now exports its node to the admitted publisher, with separate death cookies and display withdrawal. Supervisor activation remains pending. 601 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5f (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Window admission shares the launch target check with activity attachment. The captured plan and mismatched PID, display, scale and identity controls passed. 599 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5e (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The Binder domain checks the same caller and owner pair at request and reply. Hosted selection remains inactive. 598 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5d (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The translated activity token survives add and relayout and its death closes the window in the model. 597 passed, eight ignored. Scoped formatting and Clippy with and without keystore passed. No guest run.

### AET-169 · Window composition G12.5c (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · The manager and compositor model now route one session through first draw and callback death. Both Clippy profiles and 596 unit tests passed, eight ignored.

### AET-169 · Window composition G12.5b (19/12/2026)

[Local evidence](../../tasks/evidencias/169/janelas-g12.md) · Window and session callbacks now release their watches on removal or death. Both Clippy profiles and 595 unit tests passed, eight ignored.

### AET-169 · Window session identity (19/12/2026)

[Window session tests](../../tasks/evidencias/169/janelas-g12.md#identidade-da-sessão) now exercise the broker's one-way PID and reject synchronous calls from another PID with the same UID. Both Clippy profiles and 595 library tests passed, eight ignored.

### AET-169 and AET-170 · Application density (19/12/2026)

[The initial model](../../tasks/evidencias/169/vinculo-g12.md#densidade-do-dispositivo) produced 467 instead of 178. Separating device density from the logical display reproduced all compatibility fields with the default device density input. Both Clippy profiles and 594 library tests passed, eight ignored. Real session properties remain unverified.

### AET-169 · Build 60 installed permission state (19/12/2026)

[Local projection](../../tasks/evidencias/169/regimes.md#build-60) reached in-memory permissions for Counter and Calculator. The pinned platform manifest reproduced the three distinct Counter permission denials. 593 library tests passed, eight ignored. The pinned input test passed separately. No runtime grant or process start.

### AET-169 · Permission projection (19/12/2026)

[Permission installation](../../tasks/evidencias/169/regimes.md#permissões-por-operação) skips split rules without requests and leaves the registry unchanged on failure. Both Clippy profiles and 593 library tests passed, seven ignored.

### AET-169 · Build 59 installed application metadata (19/12/2026)

[QuickCore preparation](../../tasks/evidencias/169/regimes.md#build-59) derived ApplicationInfo and compatibility lists for the installed Counter and Calculator. Both stopped before process creation. Corrected the creation clock contract to uptime milliseconds. 592 library tests passed, seven ignored.

### AET-169 and AET-170 · Compatibility lists (19/12/2026)

[The pinned XML projection](../../tasks/evidencias/169/vinculo-g12.md#mudanças-de-compatibilidade) matched the historical pre-ART sequence. The updated profile produced 68 disabled IDs for both admitted targets. Both Clippy profiles and 590 library tests passed, seven ignored. The pinned input test also passed separately. Process delivery remains unverified.

### AET-169 · Initial transaction (19/12/2026)

[Activity launch](../../tasks/evidencias/169/vinculo-g12.md#transação-inicial) now uses a derived launch item in the G9 conversation replay. The captured binding remains an input. Both Clippy profiles and 588 library tests passed, six ignored.

### AET-169 · Visual intent (19/12/2026)

[Counter intent](../../tasks/evidencias/169/vinculo-g12.md#intent-visual) matched G9 request 22. Mismatched identities were rejected before watching the app thread. 587 library tests passed, six ignored.

### AET-169 · Initial activity metadata (19/12/2026)

[Launcher model](../../tasks/evidencias/169/vinculo-g12.md#atividade-inicial) matched the full G9 Counter ActivityInfo using the bound ApplicationInfo. Both Clippy profiles and 585 library tests passed, six ignored. No session launch.

### AET-169 · Build 58 package state (19/12/2026)

[Read-only admission](../../tasks/evidencias/169/regimes.md#build-58) recovered the installed Counter state for user 0 and stopped before process creation. Both release builds, both Clippy profiles, 582 library tests and 29 dashboard tests passed. Six library tests were ignored. No launch or persistence claim.

### AET-169 · Build 57 installed identity (19/12/2026)

[QuickCore admission](../../tasks/evidencias/169/regimes.md#build-57) matched the installed Counter UID and base APK before stopping at user state (expected exit 3). One nonblocking EOF assertion initially failed. After waiting for readiness in the tests, 581 library tests passed and six were ignored. Dashboard 29/29, both release builds and Clippy profiles passed. No Android launch.

### AET-169 · Build 56 experimental regimes (19/12/2026)

[CLI and dashboard](../../tasks/evidencias/169/regimes.md) built at 0.6.4+56. Local release tests passed 580 with six ignored, the CLI selector passed and 29 dashboard checks passed. Both Clippy profiles passed after fixing a conditional import. QuickCore reached platform permissions and stopped before app identity. Hybrid and SystemServer were checked with an absent path only. No functional launch or acceptance.

### AET-169 · G12.4 display geometry (19/12/2026)

[Fullscreen configuration](../../tasks/evidencias/169/vinculo-g12.md#geometria-do-display) matched the binding, launch and window captures in local tests. Release library tests passed 580 with six ignored. Both Clippy profiles and targeted rustfmt passed.

### AET-169 · G12.4 initial settings (19/12/2026)

[The initial settings projection](../../tasks/evidencias/169/vinculo-g12.md#configurações-iniciais) rebuilt the 20-entry G9 bundle with fixture inputs. Release library tests passed 577 with six ignored. Fixed a feature dependency identified by default Clippy. Both Clippy profiles and targeted rustfmt passed. Live image inputs remain open.

### AET-169 · G12.4 application binding inputs (19/12/2026)

[Common services and font transfer](../../tasks/evidencias/169/vinculo-g12.md) passed the local capture and rejection checks. Release library tests passed 574 with six ignored. Clippy passed with and without keystore, as did targeted rustfmt. No broker or session validation.

### AET-169 · G12.3 image provider model (19/12/2026)

[The pinned SettingsProvider](../../tasks/evidencias/169/settings-g12.md) matched the complete G9 provider model using the captured creation time. The image test passed separately. Release library tests passed 571 with six ignored. Both Clippy profiles and targeted rustfmt passed. Session composition remains open.

### AET-169 · G10.3 consumer operations and application binding (19/12/2026)

[Source and journal checks](../../tasks/evidencias/169/operacoes-g10.md) covered 43 edges, 59 lookups and six archived launches. The binding codec now derives the modern serial placeholder and rejects unsupported legacy binding before acquiring a death watch. Corrected Intent fixture offsets after the first failure. Release library tests passed 570 with five ignored and both Clippy configurations passed. Stage C only.

### AET-149 · Broker teardown observation (19/12/2026)

[The broker test](../../tasks/149-confinamento-hospedado.md) received just one pipe EOF during the parallel run (`221456.1l51CtkW`, 568 passed, two failed including the G10 Intent fixture, five ignored). Direct NOTE_EXIT observation passed with both registration orders. Default Clippy detected a test field unused without keystore (`221901.PVelv01g`). After matching the feature gate, release Clippy passed with default features and keystore (`221924.oWhADMwl`, `221930.dzk20UOi`). Release library tests with keystore passed 570 with five ignored (`221937.Ufzx56ez`, including G10 changes). Targeted rustfmt passed (`222018.AIRPL3hA`).

### AET-131 · Dashboard build 55 (19/12/2026)

[Dashboard checks](../../tasks/131-dashboard.md#sincronização-com-o-build-55) caught stale build metadata. After alignment, 29 tests, Clippy and PTY checks passed. Both entry points report build 55. The Tests view follows suite journals. Local stage C checks do not create suite events.

### AET-169 · Static consumers of on-demand services (19/12/2026)

[The A4 join](../../tasks/evidencias/169/ofertas-g10.md) identified 43 static edges across 21 classes. Another 45 had no identified started consumer and 23 direct publications were outside class coverage. The six local projection tests passed. These counts do not establish runtime use.

### AET-169 · G10.3a Binder inventory (19/12/2026)

[Static inspection and archived observations](../../tasks/evidencias/169/ofertas-g10.md) identified 92 names for 89 B2 responsibilities. The six preserved build 55 launches each showed 87 offers and no recorded first dispatch for this set. The extractor now preserves dotted service names. Nine Python unit checks passed. Ownership, on-demand activation and release remain open.

### AET-170 · Parametric snapshot display (19/12/2026)

[Preview unit controls](../../tasks/evidencias/170/geometria.md) passed 16/16 after restoring width and height parameters. A second display and a deliberately ambiguous segment exercise the broker independently of the default profile.

### AET-170 · Snapshot geometry and visual controls (19/12/2026)

[Stage C evidence](../../tasks/evidencias/170/geometria.md) on `quickcore/aet-169`, base `dba0317a`. The one-shot preview now uses the authorized RGBX dimensions and stride. Layout, panel bounds, Counter crops and pixel comparison account for the two target scales. Swift type checks and offscreen controls passed, including 30 resize transitions. Python unit tests passed 32/32. Rust library tests passed 567 with 5 ignored. Release Clippy passed for default, keystore and counter-audit. The format check reported existing differences in nine untouched Rust files. No Android session, differential verdict, M00 or new build number.

### AET-170 · Compat configs of the active APEXes, and the ART specialization gap (19/12/2026)

On branch `quickcore/aet-169`. [AET-170](../../tasks/170-configuracao-de-compatibilidade.md)

- **APEX compat configs (step 1b).** r1's `CompatConfig` also reads `etc/compatconfig` from each active APEX. The pinned image has 9 such XMLs across 6 APEXes. The Aether session activates 5 APEXes, and its system_server found only permission's XML. A model built from the published XMLs reproduces the 67 disabled ids observed in a zygote request. Without ART's and tethering's XMLs, `ALLOW_TEST_API_ACCESS` and, for target 35, `NETWORK_BLOCKED_WITHOUT_INTERNET_PERMISSION` stayed enabled for every app. ART's XML is now pinned from the APEX payload and published with r1's owners. In a session, system_server reads it and registers 289 changes instead of 273. Tethering's XML needs a lab rebuild of its container.
- **ART specialization (step 6, investigation only).** By r1 code reading, `RuntimeInit.applicationInit` gives ART the app's target SDK and its disabled changes. The runtime flags also select hidden-API policy 2 for user apps. The Aether worker starts `dalvikvm64` with fixed options, so ART runs with target `kUnset` and policy `kDisabled`. Google's published Android 15 flags list shows that the probe's own post-start reflection is `unsupported`, so the policy can be enabled after the probe's single `blocked` write.
- **ART specialization, first slice.** The probe turned out to be on the boot class path already, in the platform domain. An admitted user app now starts with `-Xhidden-api-policy:enabled`, and the probe sets the target SDK and ART's disabled changes before `ActivityThread.main`. The values come from the admitted row and the pinned ART config. The calculator reports `target=36 disabled=[166236554]` and runs its own code with no hidden-API access. (Corrected on 21 Dec: the scan had missed uncaught Java exceptions, 8 in this session, so it is not an approved case. [Reread](../../tasks/evidencias/169/operacoes-g10.md#verificação-da-descoberta-com-roteiro-21122026)) Windowed scripts and a positive control are pending, because the screen was locked.

### AET-149 and AET-170 · Binder domain teardown order, and the calculator battery at scale 1.0 (19/12/2026)

On branch `quickcore/aet-169`. [AET-149](../../tasks/149-confinamento-hospedado.md#recolhimento-do-domínio-binder-19122026) · [AET-170](../../tasks/170-configuracao-de-compatibilidade.md)

- **Calculator scripts at 1080×2400.** The input and reopen scripts and their three controls had coordinates and digests for the 0.9 drawable. With new measurements, input passes 10/10 (15 on the display) and reopen 9/9 (72). Each control is refused for its declared reason. The positive sessions are not approved cases. (Corrected on 21 Dec: the scan had missed uncaught Java exceptions, 8 per session. [Reread](../../tasks/evidencias/169/operacoes-g10.md#verificação-da-descoberta-com-roteiro-21122026))
- **apexd abort on teardown.** The fatal-log scan of the controls found `SIGABRT thread=apex-service` after libbinder's `getAndExecuteCommand … error -5`. It predates this batch: 13 of 233 sessions since 10/12, all on the failure path, where the Core collects the guards. `Broker` dropped the context authority, which stands in for the kernel driver, before its services. The apexd thread then read EIO and aborted. `Broker` now reaps its services first. A kqueue test sees the two hangups in kernel order and fails 10/10 without the fix. With the fixed binary, 4 failure-path sessions had no abort, against 5 of 6 before. The orderly path still needs one session with the screen unlocked.
- **Lib:** 566 passed, 5 ignored, in two full runs. One earlier run hit the known `exclusive_volume_preserves_independent_data_writer` WouldBlock flake (output preserved; still under observation). Clippy clean with and without keystore.

### AET-171 and AET-170 · Installs after a host restart, and the first sessions at scale 1.0 (19/12/2026)

On branch `quickcore/aet-169`.

- **AET-171.** After the 17:08 restart, APFS gave the data volume another `st_dev`, and every installed app was refused (`permission denied`). Two persisted records bound the device number: the launcher record and the volume's integrity-store head. Both now bind the inode and require the same file system as the parent directory. The on-disk format is unchanged, so existing installs reopen without migration.
- **AET-170, step 4a.** The first session with the published compat XMLs was refused by the Aether zygote. Its fixed profiles, the `packages.list` oracle and `session.py` had pinned what r1 asks while every disabled change applied: GWP-ASan `ALWAYS` (now `DEFAULT` for user apps, flags 23144448, and `LOTTERY` for system apps, 18941952) and seinfo `targetSdkVersion=10000` (now the package's own). r1 also passes `--disabled-compat-changes`, which the zygote now accepts only before the class, sorted. Gap recorded: ART does not receive the list yet.

| Check | Result |
| --- | --- |
| `aether resolve` Counter and calculator | answers again, no reinstall |
| Sessions, batch `20261219-215927-discover-g10` | calculator and Counter: exit 0, 10 frames, `RGBX=1080x2400`; 8 and 7 uncaught Java exceptions, found on 21 Dec, so not approved |
| `cargo test --release --features keystore --lib` | 565 passed, 5 ignored; `catalog_signed_install_reopen_and_retirement` (ignored by default) passes |
| Clippy `-D warnings`, with and without `keystore` | clean |

### AET-169 · QuickCore window session, stage C (19/12/2026)

On branch `quickcore/aet-169`. The [AET-169](../../tasks/169-quickcore-autoridade.md) window session now has an authority that does not depend on the SystemServer. It shares the host service with the compositor (decision (b) of G9.9.3b). Its routing is composed in G12.5.

| Part | Change | Evidence |
| --- | --- | --- |
| App window layer | `open_app_window`, `show_app_window` and `close_app_window`, owned by the window authority | full lifecycle, 0.9 scale and refusals |
| Input connection | one connection per window over a `PacketStream`, r1 wait queue and ANR at 5 s | sequence numbers, out-of-order answers, ANR, bound, breakage |
| Session | `addToDisplayAsUser`, `relayout`, `finishDrawing`, back callback and `remove`; codecs for the post-draw `Transaction` and `OnBackInvokedCallbackInfo` | captured Counter conversation: the add reply matches after the channel, the relayout reply after the layer name; channel delivery and close; 7 refusals; death and release |

Reading of r1 source and captures, not a differential test. `cargo test --release --features keystore --lib`: 564 passed, 5 ignored. Clippy with `-D warnings`, with and without `keystore`: clean.

### AET-170 · Platform compatibility config and scale-independent display, implementation (19/12/2026)

On branch `quickcore/aet-169`. The session had no `/system/etc/compatconfig`, and r1 `CompatConfig` enables a change it does not know, so every `@Disabled` change applied to every app, including the 0.9 downscale the Counter ran at. The eight XMLs now come from the `system.img` fixed in `reference.lock`, which is also where the session's jars come from: 272 changes, 64 of them disabled. They are published from the immutable store, and the display stack takes the app's extent from its compatibility scale instead of 1200×2667. Unit and harness checks only. Steps 4 and 5 (override controls, a new reference capture, M00) are batch validation. [Task](../../tasks/170-configuracao-de-compatibilidade.md)

| Part | Change | Evidence |
| --- | --- | --- |
| Pins | `compat_config.lock` and `tests/fixtures/aosp-profile/compat_config.sh` (read in place with `debugfs`) | 8 digests match; the image lists no XML outside the lock |
| Scene | scale 1 or the inverse of an r1 factor; extent derived from the display | scales 1, 0.9 and 0.5 latched; skewed, non-uniform and non-r1 matrices refused |
| Compositor and presenter | whole extent from the first frame, checked against the scene; panel pose in canvas pixels | Swift built with `-warnings-as-errors` |
| Harnesses | `whole_extent`, `layout_sequence`, `initial_layout`; ownership bounded by the first canvas | `visual_layout_test` 3, `visual_identity_test` 14, `visual_ownership_test` 4, replay, counter tests: OK |

`cargo test --release --features keystore --lib`: 551 passed, 5 ignored. Clippy with `-D warnings`, with and without `keystore`: clean. The same branch also gained the r1 `InputMessage` codec for AET-169 G9.9.3b (8 tests against `StructLayout_test.cpp`). Commits 4e0e11d7 to 800b9b03.

### AET-169 · QuickCore activity authority and facades, stage C (19/12/2026)

On branch `quickcore/aet-169`, a new reference capture of the Counter (session `20261219-160644-capture-g9`, exit 0, 7 uncaught Java exceptions found on 21 Dec, 82 requests and 61 replies) gave the parcels of the activity lifecycle and of the services the app calls while it starts. Checked with unit tests only, as stage C allows. Nothing is composed into a session yet (G12). [Task](../../tasks/169-quickcore-autoridade.md#etapa-c--implementação-integral-em-lote-branch-dedicado)

| Part | What it answers or writes | Unit evidence |
| --- | --- | --- |
| `bindApplication` codec | configuration, compatibility, 20 services, core settings, font map | the captured 4820-byte request is reread and rewritten byte for byte |
| `ClientTransaction` codec | launch, resume, top resumed, pause, destroy | the 4 captured transactions round-trip byte for byte |
| Activity authority | `activity` 25, 26, 30, 257; `activity_task` 17; client controller 1, 2, 4, 5, 7, 10, 21, 46 | replaying the conversation gives the 13 captured replies and the 7 calls to the app, ending in `Destroyed` |
| Facades | `accessibility`, `input_method`, `connectivity`, `network_management`, `voiceinteraction` | the 9 captured replies and `onStartInputResult` byte for byte; 4 one-way events accepted |

Only the caller's strict mode header, its work source and the object contents are masked. Binder stability words are still compared. `cargo test --release --features keystore --lib`: 530 passed, 5 ignored. Clippy with `-D warnings`, with and without `keystore`: clean. Commits d535314a, 9a8b1778, 7fb25f9c, 9a5fa618, 3863b22a and 18b5f07c.

### AET-169 · QuickCore authorities for packages, permissions and settings, stage C (19/12/2026)

On branch `quickcore/aet-169`, three host Binder authorities answer the calls the Counter made to `system_server` in the reference capture. They were checked with unit tests only, as stage C allows. Nothing is composed into a session yet (G12). [Task](../../tasks/169-quickcore-autoridade.md#etapa-c--implementação-integral-em-lote-branch-dedicado)

| Authority | Calls answered | Unit evidence |
| --- | --- | --- |
| Packages (`IPackageManager`) | codes 3, 9, 20, 104, 110, 145, 209 | 12 captured requests get the 12 captured replies, byte for byte |
| Permissions | install grants, `checkPermission` | the 4 captured checks give the captured -1 |
| Settings (`IContentProvider.call`) | `GET_global` with generation tracking | 3 captured replies match byte for byte, except the descriptor number |

What these authorities cannot answer faithfully is refused and logged as `unanswered`, for the missing-contract count of stage D. `cargo test --release --features keystore --lib`: 520 passed, 5 ignored. Clippy with `-D warnings`: clean. Commits ddec7118, 734d3d24, b927ed02, 1a04d999, e56aa0b7 and 3c90ed15.

### AET-169 · QuickCore design, stage B (19/12/2026)

[AET-169](../../tasks/169-quickcore-autoridade.md#resultados-da-etapa-b) completes stage B with a design document. Nothing in it was implemented yet: [QuickCore architecture](../architecture/quickcore.md).

- **Boundaries.** QuickCore composes, supervises and drives the environment lifecycle. Activities, packages, permissions, users and settings get their own subsystem authorities. Calls reach those authorities directly after the Service Manager resolves the name.
- **Service presentation.** Services keep their r1 names, descriptors and codes as `host_service` nodes. UID and SID are authoritative. A one-way call carries no PID. Ordering, reentrancy, death and Parcelable byte equality are proof criteria. Recorded as decided in ADR 085.
- **Responsibility matrix.** [171 rows](../../tasks/evidencias/169/matriz-b2.tsv), joined from the stage A tables and from the Counter's first app-side Binder calls in the b55 baseline. The ten named services the app calls are the same in all six openings.
- **New measured fact.** SettingsProvider runs inside system_server (PID 32831 opens its APK; installd creates its data as UID 1000). Without SystemServer it needs an owner, and that decision depends on proof.
- **Plan.** Twelve dependency-ordered groups on branch `quickcore/aet-169`, with SystemServer as the default regime. The plan also reevaluates ten coordinated tasks and sets up a validation matrix. Regimes run interleaved, and every result carries a manifest of active, removed and unavailable responsibilities.

### AET-169 · build 55 baseline for the QuickCore comparison (19/12/2026)

[AET-169](../../tasks/169-quickcore-autoridade.md#a0--baseline-imutável-do-build-55-1912) fixes the reference that the three regimes (Hybrid, SystemServer, QuickCore) will be compared against.

- **Baseline.** Tag `baseline/b55`. A read-only clone of 7362 runtime inputs (2.55 GB) with a digest manifest. `baseline.py check b55` reports drift.
- **Launch, six public Counter openings.** Medians from `session.prepare`: SystemServer offers at 4849 ms, app spawn at 8548 ms, first presented frame at 10 905 ms (10 686–12 615). Close to withdrawn: 320 ms. Host load average 3.4–4.8.
- **Clicks.** Not yet measured. Both instrumented sessions failed the strict frame check because of the known end-of-session race in the audit presenter. The check was not relaxed. Fixing the instrument is tracked as I-169-1.
- **Audit.** 30 existing optimizations classified ([A1](../../tasks/evidencias/169/otimizacoes-a1.md)). None of the reusable ones depends on SystemServer Java code. 136 of the 146 mapped classes start today ([A3](../../tasks/evidencias/169/iniciados-a3.tsv)).

### Build 55 · per-thread CPU contracts and the idle SystemServer cost (19/12/2026)

[AET-168](../../tasks/168-auditoria-servicos-system-server.md#medição-do-regime-estacionário-a2-1912-build-55-em-preparação) measures what the idle SystemServer spends before deciding which services to keep, defer or replace.

- **What changed.** Two guest-kernel contracts:
  - `tgkill` with a real-time signal Darwin cannot carry now returns `EAGAIN`, as Linux does with a full real-time queue. Before, ART's SIGQUIT thread dump left that call pending and killed SystemServer, and Android sends SIGQUIT to itself when it records an ANR.
  - `/proc/self/task/<tid>/stat` reports the thread's own user and system ticks from the host, read only when the guest opens it.
- **Checks.**
  - Unit tests: 478 passed, 5 ignored. Clippy reports no warnings.
  - `aether test host`: 3/8 (`suites/m05/20261219-105105-2ef97cda97`). Every failure comes from the same seven uncaught SystemServer thread exceptions as build 54, with no new category.
- **Findings.**
  - Idle SystemServer uses 803–855 ms of CPU per 40 s and takes 153–173 interrupt wakeups per second.
  - About 45% of that CPU is `libstatssocket`'s `socket_writer_queue`, which retries one atom every 5 ms forever because there is no `statsd`.
  - About 25% is `TetheringManager` polling for a tethering connector that never appears.

### Build 54 · orderly session shutdown and a wider fatal scan (19/12/2026)

[AET-157](../../tasks/157-qualidade-arquitetural.md#resultado-do-build-54-1912) closes the session through Gate OUT, drain and Free instead of a bare SIGTERM.

- **What changed.**
  - The private SystemServer controller runs the original `ShutdownThread` steps in order: `ACTION_SHUTDOWN`, `am.shutdown`, `PackageManagerInternal.shutdown` and `lowLevelShutdown`. The progress dialog is left out because it needs HWUI. This deviation awaits maintainer review.
  - The property service accepts `sys.powerctl` only from the durable SystemServer, as a one-shot notice to the supervisor.
  - The supervisor then checks the private inventory for interrupted writes before Free.
  - The original r1 `CpuPowerStatsCollector` JNI is linked into the canonical `libandroid_servers` (lock `8fe6e77e…`). Its library, `libtimeinstate`, was already loaded. Without it the `batterystats-handler` thread died at boot and the shutdown waited on it forever.
  - New honest Linux contracts: `fchownat` under `/data/system` (EPERM or ENOENT), and ENOENT for a relative `chmod` whose first component does not exist.
- **Checks.**
  - Unit tests: 475 passed, 5 ignored. Clippy reports no warnings. Offline shutdown controls pass 4/4, batch tests 14/14.
  - Gate OUT to verified drain: 435 ms (`reactivation`) and 223 ms (`sandbox`).
  - `aether test host`: **3/8** (`suites/m05/20261219-040828-afec1b2a69`). All five failures come from one category: SystemServer threads that died of uncaught exceptions. Each case's own flow finished with the expected exit code.
- **Correction to builds 52 and 53.** The ADR 084 scan now reports uncaught Java thread exceptions and reads the LAB session logs, which it used to miss. Their "no fatal signature" result was incomplete. Seven SystemServer threads already died in every session of those builds. Stability is not demonstrated. [AET-168](../../tasks/168-auditoria-servicos-system-server.md) audits those services before any fix.

### Build 53 · guest scheduling queries and the unlock investigation (19/12/2026)

[AET-156](../../tasks/156-binder-jni-canonico.md#investigação-causal-1912-antes-de-qualquer-otimização-pedido-do-mantenedor) follows the post-unlock regression of build 52 before any optimization.

- **What changed.** The Linux layer answers three more syscalls that ART's thread dump issues:
  - `sched_getscheduler` (120) for any thread of the process;
  - `sched_getparam` (121) for the normal class;
  - `process_vm_readv` (270) on the process's own memory only. Another pid gets `ESRCH`.
- **Checks.**
  - Unit tests: 473 passed, 5 ignored. Clippy reports no warnings.
  - `aether test host`: 7/8. The failing case, `parallel`, is the known interrupted `packages.list.tmp` write from the abrupt session stop ([AET-157](../../tasks/157-qualidade-arquitetural.md#plano-aprovado-do-encerramento-ordenado-1912)). Repeated three times alone, it passed 3/3.
  - No fatal signature in any session log.
- **Findings.**
  - The unlock → dispatch interval is bimodal in both build 50 and build 52. The slow mode shows up in 4 of 16 sessions on build 50 and 8 of 16 on build 52.
  - Measured on build 50, the slow mode is the shell's Binder call waiting for a free SystemServer pool thread. PackageManager does not compute for longer.
  - SystemServices' unlock callbacks total about 30 ms and do not explain the interval. Neither do the BatteryStats readers (ablation X1).
  - Next instrument: an on-demand Binder pool record.

### Build 52 · canonical SystemServer JNI (18/12/2026)

[AET-156 I2b](../../tasks/156-binder-jni-canonico.md#matriz-do-build-52) gives SystemServer a single owner for Binder, Parcel and framework JNI.

- **What changed.**
  - The launcher runs the original `AndroidRuntime::startReg`. Aether then registers its hosted `Process` natives and `Debug.getGpuTotalUsageKb`.
  - `libandroid_servers` is relinked without its 48 copied units.
  - The newly live natives get honest guest-kernel contracts: uevent netlink is unsupported, kills between workers return `EPERM`, and SystemServer can read a minimal `/proc/config.gz`.
- **Checks.**
  - The single-owner oracle exits 0 for every production role.
  - Unit tests: 471 passed, 5 ignored. Clippy reports no warnings.
  - `aether test host` passed 8/8 in three consecutive runs, and the windowed M06 subset passed 16/16.
- **New test rule ([ADR 084](../decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo)).** A positive case now fails when any session log shows a fatal signature. The stability runs found a SystemServer abort that the supervisor's SIGTERM had been hiding.

Interleaved A/B against build 50 (n = 10 each):

| Measure | Build 50 | Build 52 | Change |
| --- | ---: | ---: | --- |
| `InitBeforeStartServices` | 807 ms | 554.5 ms | −252 ms |
| App footprint | 103 MiB | 88 MiB | −15 MiB |
| Unlock to dispatch, median | ≈283 ms | ≈664 ms | ≈+380 ms, under investigation |

StartServices, SystemServer memory, threads and page faults are unchanged. [A/B data](../../tasks/evidencias/156/ab-b50-b52.jsonl)

### Performance

The [post-M06 campaign](../../docs/roadmap/roadmap.md#prioridade-atual) measures startup, input latency, presentation and idle resources. Cold launch below 500 ms and warm launch below 100 ms remain targets. [Counter traces](../../tasks/evidencias/135/catalog.jsonl) show the launch client now makes six Java Binder calls instead of eight. Host load varied across runs, so the timing data cannot isolate the effect of that change.

[Build 41](../../tasks/149-confinamento-hospedado.md#build-41--calculadora) opens the first third-party APK, the maintainer's Fossify Calculator 1.4.0, through the same confined app worker as the SDK fixtures. Its window shows the display and the full keypad ([first frame](../../tasks/evidencias/118/calculator-b41-first.png)). It closes cleanly. The reviewed admission row now pins the app's targetSdkVersion (36), and the Core, installd receipt and zygote all require that exact value. Two missing Android behaviours surfaced and were fixed for every app. SystemServer now receives the rest of Android 15's `init.environ.rc` exports, read from the reference image. `EXTERNAL_STORAGE` was missing, and StorageManagerService crashed the app. Creating a directory on the absent external volume now fails with Linux's ENOENT instead of stopping the process, so `getExternalFilesDir` reports the volume as unavailable, as on a device. The functional battery (keys, calculation, persistence, reopen) is planned as a generic scripted-input instrument in build 42.

[Build 42](../../tasks/149-confinamento-hospedado.md#build-42--roteiro-funcional-genérico) runs a functional battery on the Fossify Calculator through a generic scripted-input instrument. `AETHER_APP_SCRIPT` takes a text script for any admitted app, with these steps: `tap`, `expect` (on-drawable OCR), `match` (a pixel digest of a region), `snapshot`, `wait` and `close`. It works only in the `counter-audit` presenter build, which never captures the desktop or posts global events. In the confined app worker, the calculator types 7 + 8, shows "7+8", computes 15 and saves the history. A second session computes 9 × 8 = 72. A read-only check of a copy of the database finds both rows with `integrity_check=ok`. A malformed script, an expectation the app never shows and a wrong digest each fail the session for their own reason. Three missing behaviours were fixed for every app:
- uncontended `fcntl(F_SETLKW)`, used by androidx's `ProcessLock`;
- the SQLite JNI registration in the visual worker's app process;
- shared read-write mappings of the app's own SQLite WAL index (`*-shm`). This reuses the SystemServer recovery-index grant: one 32 KiB region at a time, private files only, the volume writer lease and no shrinking under a live view.

Results are checked by pixel digest because this host's text recognition failed in accurate mode, and fast mode does not read short numbers. The history dialog opens in the app, but the presenter composes one window per frame, so secondary windows are recorded as a new gap.

[Build 43](../../tasks/149-confinamento-hospedado.md#build-43--lista-de-aplicativos) adds `aether list apps [--json]`. It lists every admitted app (SDK fixtures and reviewed third-party rows) with its version, origin and installation state. An install counts as committed only when its launcher record, published last, exists. The command takes no lock, so an open app stays open. Interfaces such as the engineering Studio and future `.app` launchers can read this list instead of parsing the admission files.

**Build 51 · JNI canônico do framework nos processos de app ([AET-156](../../tasks/156-binder-jni-canonico.md#bateria-do-lote-b-falhas-causas-e-correções-1812)).**

- **O que mudou:**
  - os processos de app carregam o Binder, o Parcel, a fila, o AssetManager e o ClassLoaderFactory do `libandroid_runtime` original;
  - os registradores finos ficam em `src/subsystems/android/runtime/native/`;
  - nenhuma fonte de `frameworks/base` é compilada para esses processos.
- **Oráculo estático** [`single_owner.py`](../../tests/differential/single_owner.py): 0 símbolos duplicados e 0 imports pendentes nos papéis `app` e `visual_app`. Ele agora também fecha os imports por papel, com controle negativo.
- **SystemServer e instalador:** continuam no arranjo do build 50.
  - Carregar o original antes do substituto de `libandroid_servers` dava dois donos ao estado de `InputWindowHandle`, e o SystemServer abortava com `fid == null`.
  - Esse caminho depende agora de tirar as cópias do `libandroid_servers` (I2b).
- **Bateria sem janela:** M05 `host` 8/8 e 468 testes da biblioteca.
- **Pendentes:** casos com janela e A/B contra o build 50.

**Build 50 · fixture `media` ([AET-153](../../tasks/153-mediaplayer-system-server.md)).**

- Sexto probe SDK, `dev.aether.probes.media`, assinado pela autoridade local da fixture de isolamento. Uma sonda JNI informa qual biblioteca atende cada auxiliar de Binder que o `libmedia_jni` importa. Depois, num thread próprio, cria um `MediaPlayer` com um arquivo silencioso do app, sem nunca tocar.
- **Resultado no app:** o perfil não tem o `libmedia_jni.so`, e o `MediaPlayer` falha na inicialização da classe.
- **Queda esporádica do SystemServer:** o gatilho foi ligar o carregador do Mac, que faz o Android tocar o som de carga. A causa vem de o processo ter duas implementações de Binder e Parcel. A consolidação numa única, a original, segue pela [AET-156](../../tasks/156-binder-jni-canonico.md) ([ADR 080](../../docs/decisions/decisoes.md#adr-080--uma-implementação-canônica-de-jni-do-framework-por-processo)).
- **Auditoria arquitetural da AET-156 (só documentação):**
  - a composição de produção dos workers ainda vive num arquivo de laboratório (`tests/differential/m03.rs`);
  - o JNI de Binder existe em seis variantes compiladas;
  - as regras permanentes de dono único e de separação do laboratório estão no [ADR 081](../../docs/decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único).
- As cinco fixtures anteriores continuam com os mesmos digests.

**Build 49 · apresentador sem vsync na janela ([AET-152](../../tasks/152-latencia-de-interacao.md#build-49--lote-1-apresentação)).**

- Em janela, o `CAMetalLayer` deixa de esperar o próprio vsync, porque o WindowServer compõe a superfície inteira. Em tela cheia o vsync volta, para não haver tearing.
- O trecho do macOS, do `commit` até a tela, cai de 32–49 ms para cerca de 7,6 ms na mediana.
- O toque até a tela cai de cerca de 91 para 44,5 ms na mediana: 180 cliques intercalados.
- O segundo clique padrão leva de 39 a 49 ms (no build 47, de 84 a 98).
- A devolução do buffer na conclusão da cópia da GPU (C2a) foi medida sem ganho e revertida.
- O perfil amostrado mostra o app quase sempre à espera. O clique do Android é postado para depois do quadro do estado pressionado: são dois quadros, como no Android de referência. Já o ART não domina.
- Matriz 49a 52/52 (o `calc-input` foi repetido depois de uma perda de foco do host), auditorias 11/11.
- A AET-152 fica pausada com este resultado, por decisão do mantenedor. Digitação, atrace e coordenação de vsync seguem para a [AET-155](../../tasks/155-latencia-continua.md), futura.

**Build 48 · instrumentos de latência ([AET-152](../../tasks/152-latencia-de-interacao.md#decomposição-medida-build-48-cliques)).** Sem mudança de comportamento: só a auditoria `counter-audit` ganha N cliques com intervalos aleatórios, uma linha do tempo única (relógio do convidado, calibração interpolada) e marcas do SurfaceFlinger Rust.

- Em 160 cliques, a mediana total é de 106 ms. A parte do Aether é de 57 ms, dos quais 46 ms ficam no app entre a injeção e o enfileiramento.
- O macOS leva 32 ou 49 ms do `commit` à apresentação, conforme o estado do sistema.
- O SystemServer leva de 3 a 4 ms. Relay, Binder e socket, menos de 0,5 ms.
- No A/B, a layer sem vsync leva o trecho do macOS a cerca de 10 ms.

**Build 47 · liberar o exibido na trava ([AET-143](../../tasks/143-quadros.md#resultado-do-build-47)).**

- O buffer exibido volta ao produtor quando o sucessor é travado, como no `releasePendingBuffer` do Android 15. Não espera mais a apresentação.
- A fila do BBQ deixou de se formar. O clique no Counter vai do toque à tela em **84–98 ms** nas oito medidas (era 182–198 ms no build 45), com a parte do Aether em 52–65 ms. Isso cumpre a [meta de 30 fps](../../tasks/143-quadros.md#metas-de-latência-por-taxa-de-quadros-pedido-do-mantenedor-18122026). As metas de 60 e 120 fps têm frentes planejadas.
- Matriz 47a 52/52, auditorias 11/11.

**Build 46 · travar o mais recente ([AET-143](../../tasks/143-quadros.md#resultado-do-build-46)).**

- Um quadro ainda não oferecido ao Metal e substituído por outro mais novo volta ao produtor com `onReleaseBuffer`, como no `Layer::setBuffer` do Android 15. Seus callbacks completam com o quadro travado.
- A auditoria `visual_frames.py` confere cada descarte.
- O clique feito sem quadros em fluxo caiu de 182–198 ms para **102–107 ms**. Com quadros em fluxo continua em 188–202 ms, porque a fila do BBQ fica cheia enquanto a liberação do quadro exibido só chega na apresentação. A correção está planejada para o build 47.
- Matriz 46a 52/52, auditorias 11/11.

[Build 45](../../tasks/150-camada-linux.md#build-45--outside-por-janela) applies the same windowed lookup to the check for host memory outside the guest's mappings. It also records two investigations:

- **Click latency** ([AET-137](../../tasks/137-gestos.md#clique-até-a-tela-no-build-45--18122026)). A click on the Counter reaches the screen in 182–198 ms. About 150 ms of that is frames waiting in a first-in, first-out queue that the presenter drains at only 30 frames per second, because it keeps one frame in flight until macOS reports it presented (about 32 ms later). The Android interpreter is not the bottleneck there. The fix belongs to [AET-143](../../tasks/143-quadros.md).
- **Classpath read-ahead** ([AET-151](../../tasks/151-leitura-antecipada-classpath.md)). Asking macOS to prefetch the classpath jars brought no measurable gain, so it was removed.

Matrix 45a passed 52/52 and the audits 11/11. The affected cases were rerun after the read-ahead was removed and passed 11/11.

[Build 44](../../tasks/150-camada-linux.md#resultado-do-build-44) reduces the cost of the Linux layer when the ART calls into it. Every syscall pointer is validated against the guest's mappings. That lookup was a linear scan under the global memory lock and is now a binary search. Unmapping now touches only the mappings it meets. A randomized equivalence test against the linear scan and the existing refusals (gaps, partial ranges, futex words in file mappings, the tail) keep the contract unchanged. The comparison ran 10 interleaved Counter sessions per regime, with two binaries that differ only in this code:

- StartServices: median from 4926 to 4127 ms, p95 from 5252 to 4564 ms.
- Preparation to first frame: median from 9299 to 8216 ms, p95 from 11 056 to 9315 ms.
- Pointer validation in the SystemServer CPU profile: from 7.3% to 0.1%.

Matrix 44a passed 52/52 and the audits 11/11.

[Build 40](../../tasks/149-confinamento-hospedado.md#build-40--admissão-genérica) replaces the five-fixture enum on the visual path with one admission registry. It holds the signed SDK fixtures plus reviewed third-party rows in `admitted-apps.lock`. Admitting an app is a reviewed row, never code. The Core checks digest, package, versionCode, the first enabled launcher (aliases included), sharedUserId, extra processes and native ABI, and names the item it refuses.

[Build 39](../../tasks/149-confinamento-hospedado.md#build-39--artd-e-dex2oat) confines artd with a Core-composed profile limited to its own artifacts. A locked macOS session is now reported as blocked, not as a guest failure.

[Build 38](../../tasks/149-confinamento-hospedado.md#resultado-do-build-38) runs an APK's own native code inside the confined app worker. The fifth fixture, an isolation probe, makes raw Linux system calls from its library. Host files stay out of reach, the network and the parent process are refused, and its own private data works, all with the answers of a reference Android app without INTERNET. A library that tries a Darwin system call is refused when it loads, and the app keeps running. Each app now gets its own private data directories under its own uid and SELinux level, and nothing else of /data. Matrix 44/44, audits 11/11, also with two apps in two sessions at once. Admitting the native code costs about 0.1 ms per launch.

[Build 37](../../tasks/149-confinamento-hospedado.md#resultado-do-build-37) removes the four-fixture tables from the visual launch path. The Core now sends the package and launcher from its pinned catalog record to the SystemServer probe, which checks them in PackageManager. Matrix 41/42, with one intermittent window revocation that passed three times on its own. Launch time and confinement cost stayed within build 36's range. This clears the way for a fifth, native isolation probe.

[Build 36](../../tasks/149-confinamento-hospedado.md#resultado-do-build-36) confines the hosted app worker on the host. The Core composes a deny-by-default profile per session and app. The worker applies it with `sandbox_init` before loading the Android linker and refuses to continue if it does not take effect. Reads are limited to verified artifacts and the session's own logs. Writes are limited to the app's private data. Network, `fork` and `exec` are denied. Applying the profile took 11.8 to 14.8 ms, and launch time stayed within build 35's range. Guest-originated negative controls come next.

[Build 35](../../tasks/148-sessao-rust.md#resultado-do-build-35) makes the Rust Core check the app's exact `packages.list` record after every successful hosted session. The presenter now waits for a covered window to become visible again instead of failing the session on dropped frames. A refused user-settings check now names the setting, never its value. The final matrix passed after a formatting fix, and the [calculator battery](../../tasks/evidencias/118/external/calculator-b35.jsonl) matched build 34. Third-party execution now waits for [hosted worker confinement](../../tasks/149-confinamento-hospedado.md) ([ADR 079](../../docs/decisions/decisoes.md#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros)).

[Build 34](../../tasks/148-sessao-rust.md#resultado-do-build-34) sends the Rust catalog record during hosted installation too. The Python adapter no longer starts the SDK `apksigner` JVM there, which took 0.7 to 1.8 s in isolation. Android's own PackageInstaller still verifies the signature. The full matrix passed 42/42.

[Build 33](../../tasks/148-sessao-rust.md#resultado-do-build-33) makes the Python adapter take the app package name from the Rust Core catalog record during preparation and launch, instead of deriving it from fixture tables. The full matrix passed 42/42.

[Build 32](../../tasks/148-sessao-rust.md#resultado-do-build-32) has the Rust Core read the installd data receipt directly, without the Python adapter relaying it. Package checks no longer trust file status-change times alone. They require identical content. The full matrix passed 42/42 on repetition.

[Build 31](../../tasks/148-sessao-rust.md#resultado-do-build-31) keeps the hosted Android volume locked from resolution through teardown. Both a legacy volume client and a second CLI were blocked during the concurrency checks. The Python adapter still manages Android startup and shutdown.

[Build 30](../../tasks/141-reuso.md#resultado-do-build-30) excludes four laboratory DEX files from hosted Binder exports. All 17 audited publications kept the differential fixtures out of the guest while preserving the private source tree.

[Build 29](../../tasks/141-reuso.md#resultado-do-build-29) indexes the visual library catalog once per worker. Counter mapped all 195 HWUI libraries and all 34 exported JARs in three launches. Catalog selection was faster in isolation. End-to-end launch times were higher in this sample.

[Build 28](../../tasks/141-reuso.md#resultado-do-build-28) verifies worker artifacts in chunks of up to 64 KiB and hands off the same open file. Both the provider and SystemServer verified all five APEX files in each of seven sessions.

[Build 27](../../tasks/141-reuso.md#resultado-do-build-27) narrows the file set for the hosted Service Manager and APEX provider. Each worker skipped 19 JARs and 20 shared libraries in the Counter trials. The Android runtime and differential harness keep their full snapshots.

On setup and visual launch, [build 26](../../tasks/141-reuso.md#resultado-do-build-26) publishes four verified APKs in one manifest update after the user volume is locked. This removes 13,014,500 bytes of duplicate SHA-256 input on a cache hit. Earlier workers receive the initial manifest. Installation keeps the original sequence.

[Build 17 artifact verification](../../tasks/141-reuso.md#verificação-de-artefatos-em-blocos) streams SHA-256 checks in up to 64 KiB per read. The four locked APEX containers averaged 53.49 ms per set, down from 66.60 ms on the same host.

[Build 16 producer timing](../../tasks/135-cliente.md#notificação-do-produtor) placed over 99% of the wait for the notification before the first service offer in all five measured sessions.

[Temporary startup breakdown](../../tasks/134-prontidao.md#decomposição-do-preparo) covers 12 setup sessions. In the four final checks, the interval from SystemServer launch to storage confirmation accounted for 69–78% of setup time.

[Build 15 startup measurements](../../tasks/135-cliente.md#resultado-do-build-15) separate audio and storage waits from checks in the supervisor. [Rust byte search](../../tasks/141-reuso.md#resultado-do-build-15) saved 1.12 ms per pair of searches in a replay of four logs. End-to-end launch improvements remain unverified.

[Counter startup analysis](../../tasks/134-prontidao.md#resultado-dos-sete-lotes) found that installation and user setup accounted for 76–84% of elapsed time from session preparation to app attachment in three successful temporary launches. [SQLite concurrency checks](../../tasks/138-wal.md#concorrência-e-custo-de-abertura) verified reader isolation, checkpoint contention and release of the mapped WAL index using two macOS SQLite processes and a disposable database.

Aether aims to execute applications with as little compatibility overhead as possible.

Instead of treating every guest instruction as an operation that requires translation, Aether focuses on adapting specific incompatibilities between Android and the host.

#### Current measurements

The initial TLS adaptation was measured on Apple M3 using the audited AET-014 benchmark.

| Operation | Native control | Aether adaptation |
| :--- | ---: | ---: |
| TLS read | 0.32 ns | 14.27 ns |
| TLS read/write pair | 0.32 ns | 28.14 ns |
| Callback window | 2.90 ns | 132.60 ns |
| Linker loading | 0.21 ms | 1.45 ms |

These measurements represent synthetic benchmark workloads, not complete application performance.

[Read the benchmark methodology →](../../tasks/014-tls-e-registros.md)

#### Interpreted ART performance

The pinned APEX 0004 ran on the Mac and on the Android reference without rebuilding ART. For the references fixture, syscall tracing added a paired median of 51.65 ms. The sustained fixture ran the same bytecode with matching checksums in all three environments. Median process time was 2.48 s on Aether with tracing disabled, 2.10 s on Android with the same APEX and SemiSpace, and 2.06 s on the original Android ART with CMC. The clocks were measured separately, and the broader performance work remains conditional on measured bottlenecks. [Trace overhead](../../tasks/095-trace-configuravel.md) · [Guest clock costs](../../tasks/096-clock-gettime.md) · [Sustained throughput](../../tasks/097-throughput-art.md)

The Galaxy S21 Ultra provides a complementary physical Android 15 baseline with 4 KiB pages and its original interpreted ART. The existing 16 KiB Android Emulator remains the functional reference. The physical series records temperature, power, clock costs, native ARM64 execution and sustained ART separately. [Physical Android measurements](../../docs/engineering/referencia-fisica-s21.md)

A separate diagnostic build measures time in Linux syscall handlers and splits the Aether lifecycle into host preparation, guest initialization, Java execution, guest shutdown, and process reaping. Invalid clock identifiers now return `EINVAL` for the tested Android 15 contract. The measurements keep the existing clock route and separate blocking waits from projected service costs. [Runner and ART cost breakdown](../../docs/engineering/fronteira-mediacao-art.md)

On the M3, Mach protection queries and copies dominated the measured clock mediation cost. The localized Bionic and vDSO prototypes produced similar monotonic-clock medians with the existing guest-memory checks. Interpreted ART controls isolated aggregate workload costs for string conversion, allocation and uncontended monitors. AET-096 and AET-097 remain open. [Guest memory and ART diagnostics](../../docs/engineering/backend-memoria-convidada.md)

#### Native execution performance

On Apple M3, the same ARM64 loop reached **99.77% to 100.21%** of native Mach-O throughput at the median across four runs from an already-loaded Android ELF. Two runs with Android Emulator stopped confirmed the median result. Across all runs, paired throughput p05 ranged from 82.94% to 94.98%. The report retains every sample and documents observed macOS stalls, system load, memory and swap activity, and the limits of the thermal checks. [AET-042 measurements and raw samples](../../tasks/042-bench-arm64.md)

#### Code publication microbenchmark

AET-103 compared the real Aether reservation/load path with a controlled Android 15/16 KiB Bionic fixture and a signed static Mach-O carrier. In the final 1 MiB run, the warm p50 total publication pipeline was 187.5 µs on the Android emulator, 170.4 µs for Aether's conventional RW → RX loader (9.1% faster in this scenario; exploratory bootstrap interval), and 524.1 µs for experimental `MAP_JIT`. The Mach-O carrier's 22.8 µs is only a static-section mapping measurement, not dynamic publication. The Android reference runs under HVF on the same M3, not bare-metal; the host was on battery and recorded swap use under memory pressure. These are fixture-specific results, not general application or device-performance claims, and `MAP_JIT` remains off by default. [AET-103 report](../../tasks/103-publicacao-codigo-arm64.md) · [Raw JSON](../../tests/differential/resultados/aet-103-publication.json) · [Raw samples](../../tests/differential/resultados/aet-103-publication.tsv)

Aether's TLS adaptation has been optimized from 14.27 ns to 1.95 ns per read on Apple M3, reducing the measured cost by approximately 86%. The read/write pair went from 28.14 ns to 3.54 ns. Measured in the same session, the previous bridge costs 11.90 ns per dependent access and the optimized path 1.92 ns.

The optimized implementation uses specialized ARM64 assembly stubs and the Mach-O TLV calling convention, reducing temporary stack usage from 736 bytes to 32–48 bytes.

An isolated experimental implementation, which reads Darwin's private thread storage, achieved 0.81 ns per access. It is never used in production and serves only as a lower-bound reference for future research.

These results represent synthetic TLS microbenchmarks, not complete Android application performance. ShadowCallStack compatibility remains under investigation. With the macOS custom x18 ABI enabled, each TLS access currently costs about 12.5 ns.

[Read the optimization results →](../../tasks/090-otimizacao-tls.md#resultados)

#### Future comparative benchmarks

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

## Launch checks and engineering evidence

### Getting started

#### Run Counter on a provisioned Mac

Use the [pinned Android artifacts and signed fixtures](../../tests/differential/README.md) on Apple Silicon. A fresh source checkout alone cannot run these commands.

```sh
cargo build --release --locked --features keystore
# Open a previously installed fixture
./target/release/aether run dev.aether.probes.counter
# Run the signed APK in a disposable environment
./target/release/aether run target/differential/visual-probes/ref-m05-close4/counter.apk
```

<details>
<summary>Launch checks, logs and engineering evidence</summary>

[First-frame checks](../../tasks/evidencias/118/primeiro-quadro.md) · The macOS presenter defers close and resize until the first Metal receipt. The lab can repeat early closure with `aether test visual --early-close <installed-hello-volume>`.

[QuickCore ownership](../../tasks/evidencias/125/README.md) covers offline launcher resolution for the four pinned fixtures, supervised finish and explicit loss of an admitted Activity. Android still provides package policy, unlock, task management and window placement.

The [Rust session migration](../../tasks/148-sessao-rust.md) covers Binder, artd, installer clients, SystemServer, the app process, property snapshots, Android binary XML, package validation and log readiness. [Both Counter launch paths](../../tasks/evidencias/148/2712b125ce.jsonl) passed with native system packages and verification of four role APEX modules in build 12. Build 13 adds per-boot properties, hardware service declarations and the artd mount list. Build 14 registers for process exit before stopping services on macOS. [Installed Counter](../../tasks/evidencias/148/2bd48e055d.jsonl) passed. [Temporary Counter](../../tasks/evidencias/148/1bb8f1fc4f.jsonl) passed on retry after an unexpected lmkd reconnect. Launch orchestration and development test campaigns still require Python.

The [Counter recovery test](../../tasks/138-wal.md#resultado-da-interrupção-no-android) preserved the previous SQLite commit after interrupting an Android WAL write. [Three CLI checks](../../tasks/evidencias/138/cli-d7dbdc0b51.jsonl) passed for the build, installed Counter and temporary Counter. Keystore authorization remains open.

[Post-M06 campaign](../../docs/research/continuidade-pos-m06.md) · [Worker ownership](../../tasks/144-compartilhamento.md) · [Graphics transport](../../tasks/145-transporte.md) · [Measurement matrix](../../tasks/146-escala.md). The [44-case graphical run](../../tasks/evidencias/142/m06-fee3d7114d.jsonl) predates the [focused Counter validation](../../tasks/evidencias/135/slice-2d86c3908b.jsonl). Replay recorded frames, OCR and pixels without opening windows with `python3 tests/differential/visual_replay.py`.

[Live resize checks](../../tasks/142-janelas.md) use `./target/release/aether test m06 --only v6-resize` for offscreen coverage and `--only v6-layout` for the Android fixture. During a geometry change the previous frame temporarily fills the window and its edges can be cropped until the new frame arrives.

The [Counter CLI checks](../../tasks/135-cliente.md#abertura-temporária-e-instalada) passed for both an installed package and a temporary APK. The catalog path used six Java Binder calls in the launch client, down from eight. Temporary setup still required three preparation sessions.

The installed visual launch now verifies [private storage receipts](../../tasks/139-chaves.md#confirmação-privada-de-installd) from installd for volume readiness and app identity. The Counter check passed. Startup improvement remains unproven.

[Post-M06 exit criteria](../../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) keep M07 gated on structural and interactive performance. The installed [Counter](../../tasks/136-workers.md) used 16 supervised child processes, down from 17, with ANGLE acquired on demand. The [text classifier](../../tasks/140-servicos.md) was omitted for reviewed label-only profiles. [Gesture measurements](../../tasks/137-gestos.md) distinguish immediate and spaced clicks. SystemServer, user readiness and the launch VM remain on the path.

[Counter execution audit](../../docs/research/counter_execution_audit.html) · [AET-133](../../tasks/133-correlacao-counter.md) verified gesture correlation and loss recovery. All [43 M06 cases](../../tasks/evidencias/043/133/m06-c9fe61fcb2.jsonl) and [42 M05 cases](../../tasks/evidencias/043/133/m05-62835fb34e.jsonl) passed, including the M00 baseline. Two installed runs reached the first Metal frame in 8.767 s and 11.021 s after command entry. Preparing AppKit offscreen reduced the median first-packet-to-display interval from 365 ms to 116 ms in a four-run experiment. Separate gesture checks verified 0 → 1 → 2 on the APK's drawable. These samples do not establish a general startup or latency guarantee.

[Counter execution map](../../docs/research/counter_execution_board.html) · Source-linked launch and input path, measured historical spans and outstanding instrumentation (AET-132/043).

[Visual launch and logs](../../tasks/132-caminho-run.md) · In a provisioned checkout, use `./target/release/aether run counter` for the installed fixture. Add `-l` for full diagnostics, `-l -e` for errors or `-l --only err,warn,policy` for selected messages at shutdown.

[Engineering dashboard](../../tasks/131-dashboard.md) · Build the separate Rust terminal client to follow test runs, browse evidence and publish task updates. The CLI and dashboard now report **0.6.4 (build 49)**. The Tests tab follows new batches automatically. The left column counts top-level cases. Select a case and press Enter to browse individual results in Details. Use PgUp, PgDn, Home and End to navigate, `i` for case history and Esc to return. [Counter sessions](../../tasks/131-dashboard.md#lista-de-testes-internos-em-detalhes) show recorded steps separately from test verdicts. Press `a` to resume live updates after browsing history. Check either executable with `--version`. [Release numbering](../../docs/decisions/decisoes.md#adr-078--versão-e-número-de-build-do-aether).

[Verified parser cache](../../tasks/141-reuso.md#resultado-do-build-25) · The Rust supervisor checks the installed code and volume before reusing Android package metadata during user preparation. The [selective Counter run](../../tasks/evidencias/141/c004765ed8.jsonl) passed installation, all three preparation passes and launch. An earlier run missed a display audio callback. The check for both calls remains in place.

[Counter performance](../../tasks/147-painel.md#resultado-do-build-18) · Use `aether dashboard --run <id> --tab Performance` to inspect the selected batch offline. The installed and temporary routes show separate times to visual attachment and first Metal presentation, alongside sampled CPU, memory, worker cleanup and dropped drawables.

[Worker attribution](../../tasks/146-escala.md#resultado-do-build-19) reports each process separately. CPU, wakeups and disk deltas require paired samples from the same process lifetime. A dash indicates missing evidence.

[Rust supervision](../../tasks/148-sessao-rust.md#resultado-do-build-23) now checks the PackageManager resolution and sends the final dispatch signal directly. Installed and temporary Counter launches passed the selective CLI checks. The [server supervisor](../../tasks/134-prontidao.md#resultado-do-build-24) observes storage, main idle and user unlock in order and wakes the client. Session coordination still uses Python.

[Visual dispatch](../../tasks/135-cliente.md#resultado-do-build-22) requires a live Core decision and a second check of the installed file and volume owner. The Rust launch_cost reader matched seven Counter recordings and rejected seven incomplete copies.

[Immediate service lookup](../../tasks/135-cliente.md#consulta-imediata-verificada) matched both Android service requests in a follow-up run. Missing services stop this experimental client.

[Experimental Rust launch client](../../tasks/135-cliente.md#resultado-do-build-21) completed two installed Counter launches alongside two ART controls. The Rust client used less CPU before dispatch. Studio ran during both controls, so end-to-end timings remain inconclusive. The default build retains the Android client.

[Shutdown sampling](../../tasks/146-escala.md#resultado-do-build-20) recorded paired observations for all 16 workers in one installed Counter run. Sampled intervals may cover only part of a process lifetime.

</details>

## Milestone notes

M02 is complete for the System Probe profile. The pinned Android linker and Bionic libraries loaded the same ARM64 executable on an Apple M3 and the Android reference, and both exited with status 40. The differential suite also verifies descriptor ownership, file-backed RX mappings, live linker protections, signal context and resumption, and thread identity and futex behavior. Aether preserves W^X and rejects the audited ShadowCallStack sequence before loading. [M02 evidence](../../tests/differential/resultados/m02-bootstrap-android15-16k.json) · [Bootstrap and TLS measurements](../../tasks/012-bionic-e-linker.md#resultado-do-m02)

M03 has verified original Bionic namespaces, the APK compatibility diagnostic, and the first interpreted DEX on macOS ARM64. With the standard loader and original Bionic, the audited high-heap ART APEX runs DexProbe and matches the Android reference for return, exceptions and exit codes. Guest ProcFS and Bionic thread creation passed a separate differential fixture. Guest `status` and `smaps_rollup` now report scoped memory measurements. Every garbage-collector consumer of the large-object bitmap was audited. The fix passed an isolated test with the same ELF on the Android reference and on macOS. The incremental Colab build changed only the two `libart.so` files in the APEX. On macOS, the rebuilt APEX matches Android for roots, write barriers across five moving collections, heap verification before and after each collection, and recovery of a 64 MiB large object. Collection counts and the Java heap match the same binary running on the emulator. GC pauses are 1.7–1.9× longer. Host-process time also includes the runner, its syscall trace and mediated `clock_gettime`. AET-024 is complete. ADR 015 consolidates the high-heap variant as the route for the conventional runner. The Wine-inspired provisioned low-heap layout remains an independent, optional route. M03 is complete. The same DEX produced matching class and method resolution failures, return values and exit statuses on Aether and Android. [AET-024 limits](../../tasks/024-alternativas-art.md#limites-atuais) · [Rebuilt APEX results](../../tasks/evidencias/023-apex-0004.txt) · [Bitmap audit](../../tasks/evidencias/023-bitmap-consumidores.txt) [M03 results](../../tasks/023-dex-interpretado.md) · [DEX resolution evidence](../../tasks/evidencias/023-025-managed.tsv) · [CPU and memory baseline](../../docs/engineering/baseline-heap-art.md) · [Colab build recipe](../../tests/fixtures/dex-probe/art_high_heap/COLAB.md)

The native regression suite passed 133 conventional tests, 30 Colab recipe tests, and all 72 expected differential classifications, including 61 equivalent outcomes and 11 of 11 security checks. The unit and integration tests that check freed memory intervals were stabilized for parallel execution: 100/100 consecutive `cargo test --all-targets` runs passed, with and without `jit-publication`. [AET-094](../../tasks/094-testes-instaveis-intervalo.md) · [Conventional results](../../tasks/evidencias/023-apex-0004.txt) · [Differential results](../../tests/differential/resultados/m03-native-android15-16k.json)


The JNI Probe loaded the same ARM64 library through the class loader on Aether and Android. Both matched native symbol lookup, local and global object references, a callback into Java and the exception for an absent native method. [AET-025](../../tasks/025-jni-minimo.md)

Aether follows an incremental roadmap, where each milestone establishes new compatibility contracts before expanding application support.

| Milestone | Goal | Status |
| :--- | :--- | :--- |
| M00 | Native Execution | ✅ Complete |
| M01 | Native Compatibility | ✅ Complete |
| M02 | System Compatibility | ✅ Complete |
| M03 | Managed Runtime | ✅ Complete |
| M04 | JNI Integration | ✅ Complete |
| M05 | Android Application Lifecycle | ✅ Activity Probe verified on Android and headless macOS |
| M06 | Graphical Application | ✅ [Graphical validation](../../tasks/evidencias/118/lote-m06.md) |
| Post-M06 | [Architecture and performance](../../docs/research/consolidacao-pos-m06.md) | In progress on the M06 fixtures |
| M07 | Flutter Compatibility | Blocked pending Post-M06 and native app stabilization |
| M08 | Real Application Compatibility | 📋 Planned |
| M09 | Application Management | 📋 Planned |
| M10 | Developer Workflow | 📋 Planned |

The Android PackageManager scanned the ART APEX and the reference platform APK with its original certificate collector and native ABI inspection. Startup reached the requirement for one privileged installer. [Package scan evidence](../../tasks/030-inicializacao-sessao.md#varredura-do-pacote-da-plataforma)

The experimental AOSP fixture builds the platform resources and ExtShared from source. The Android reference verified their shared signing identity, rejected a modified DEX and denied signature capability across the Google and fixture authorities. The upstream installer also builds locally. The reference parser matched its install and uninstall intents. Colab restored the ART 0004 output and synchronized 251 projects. The first Soong plan stopped at the automotive classpath fragment. The incremental recipe supplies the public Car SDK to PermissionController. In the following 25 plans, the checkout grew to 301 projects without reaching a graph. The cause was the r1 module product, which builds the SDK from source once frameworks/base is present and then requires the stubs of every mainline module. The recipe now uses a local product that compiles against prebuilts/sdk, prunes failing consumers outside the four packages with recorded Finder markers, and still rejects any Soong error rule in their Ninja closure. With that product, Soong analysis finished after pruning one Virtualization directory. The Ninja closures still had error rules from absent providers, three for PermissionController and two for ExtServices-tplus. A static closure over the Blueprint files of all 1,425 r1 projects now lists the 42 providers outside the initial 250 projects at once. It includes the eight providers found by those plans, and the notebook syncs the list before planning. The next plan finished Soong analysis without error rules and stopped at `manifest-merger`, a host tool Soong invokes by path. The static closure now includes those tools and added only `prebuilts/manifest-merger`. The selection lists every rule-less missing input of the four APKs at once. The build then ran 6,133 of 6,189 steps and stopped at metalava API lint for the `framework-connectivity-t` stubs. The r1 `@FlaggedApi` permission field it checks is absent from the prebuilt SDK. The recipe now appends to that module's lint baseline only metalava's own MissingPermission entries for such permissions, records the hashes and stops on any other failure. The profile signer now admits the four role packages from the Colab export. It assigns the r1 certificate of each package, keeps the two certificates outside the MAC policy in a separate authority, and lays out each APEX content tree with its allowlist. It refuses an incomplete set, mixed source manifests, unreviewed bytes and embedded JNI outside the 16 KiB AArch64 contract. The Colab build exported the four packages; after review on the Mac, the signer composed profile `16d41c0c…` and `apksigner` confirmed each r1 signer role. Booting PackageManager with them still requires projecting the three APEXes. A reading of the r1 PackageManagerService constructor found five more lookups after the installer that abort boot: uninstaller, permission controller, `android.ext.services`, the `android.ext.shared` library and the SDK sandbox service. The Google framework-res used by the session names `android.ext.services`. Missing Safety Center resources only disable Safety Center. Packages inside an APEX are scanned only from active, preinstalled APEXes, so the permission, extservices and adservices APEXes must be projected. This is source inspection, not execution. [PackageManager boot lookups](../../tasks/030-inicializacao-sessao.md#consultas-do-packagemanager-depois-do-instalador) [Colab diagnosis and resume](../../tests/fixtures/aosp-profile/colab/README.md#sdk-pré-compilado-e-poda-de-consumidores) [Static closure](../../tests/fixtures/aosp-profile/colab/README.md#fechamento-estático-dos-fornecedores) [Host tools](../../tests/fixtures/aosp-profile/colab/README.md#ferramentas-de-host-chamadas-por-caminho) [Lint baselines](../../tests/fixtures/aosp-profile/colab/README.md#baselines-do-api-lint-do-metalava) [Fixture recipe and test](../../tests/fixtures/aosp-profile/README.md) [Role packages](../../tests/fixtures/aosp-profile/README.md#pacotes-de-papel-do-r1)

Before any new Colab build, a dependency audit over the pinned reference image, the r1 sources and the Colab checkpoint mapped the path from PackageManager to a graphical Activity with native input. The r1 base product installs the `com.android.extservices` variant with `ExtServices-sminus`, `android.ext.adservices` and TFLite, which is also what the Google reference ships. The static Soong closure of the permission APEX needs no project outside the 316 already checked out; the extservices and adservices APEXes need the same seven. Every r1 module API member exists in the Google 352090000 javalibs with the same full JVM descriptor (539 in Permission, 674 in AdServices; a return-type mutation control was caught in every case), and the platform references into the permission module stay inside its r1 API. The 28 module aconfig flags are read-only and match the r1 release. All 7,825 internal resource constants of the Google `framework.jar` match the r1 `framework-res`, including four staged attributes assigned in `<clinit>`; the 16 differences in the first report came from keeping one ID per name. Only the UBSan runtime among the 185 graphics libraries not yet admitted uses x18. The audit separates structural admission of those libraries from validation of their execution contracts in the M06 tasks, and lists the integrity guarantees the native APEX projection must demonstrate. The maintainer chose `ExtServices-sminus` for the definitive profile, keeping the reviewed `ExtServices-tplus` as an experimental artifact, so the profile now has five role packages, including `AdServicesApk` with its own certificate; the two new members have no reviewed bytes yet and the signer refuses the profile until they do. The r1 `mke2fs`, `e2fsdroid`, `resize2fs` and `sefcontext_compile` now build natively on macOS from sources pinned to the Colab manifest, reproducibly across two work directories. Rebuilding the filesystem of the Linux-built ART APEX `d07ebc31…` with them gave a byte-identical image, including all 99 entries, SELinux labels, superblock and AVB hashtree root. The Colab recipe now builds the three APEX roots in batches after syncing the seven projects, exporting each root with its test-key reference APEX, image tree and apexer inputs; its self-test passed against the r1 Ninja. The first Colab plan with this recipe cleared the permission and adservices roots and all five members, but blocked `com.android.extservices`: the APEX NOTICE reads the license metadata behind the NDK stub `libandroid.ndk`, which resolves to the platform `libandroid`, an error rule in that checkout. The static closure now follows NDK stubs under APEX roots, leaves the other two roots unchanged and adds the 30 providers of `libandroid` to the pre-synced list, without pruning or disabling the NOTICE. The next plan passed `libandroid` and stopped at the AIDL-generated `inputconstants-rust`; the model now includes the `libstatic_assertions` and `libasync_trait` dependencies that the r1 AIDL Rust backend adds, and the two crates joined the list. With that list the plan cleared all three roots, and the build stopped at the strict R8 step of `service-permission`, missing `android.net.ProxyInfo` and `android.nfc.cardemulation.CardEmulation`. With the SDK built from source, r1 R8 receives those classes through the transitive libs of the stubs (`prebuilts/sdk/current/system/android.jar` and two module-lib jars); the prebuilt SDK jar has none. With the maintainer's approval, the recipe appends exactly those three jars as `-libraryjars` to the pinned r1 system server rules, keeping `ignore_warnings: false`; the r1 R8 rejected a probe with the upstream rules and accepted it with the patched ones. The resumed build then completed all three batches. On the Mac, the downloaded bundle matched its SHA-256, and the export checker reread all eight exports of manifest `9652a8ef…`. The five members passed with `aapt2` package checks, and the three APEX roots passed their structure and provenance checks. Each export records the R8 rules, the Virtualization prune and the two lint baselines. The two new members passed the byte review against the r1 allowlists and joined the approved set. On the Mac, the unmodified r1 `apexer` rebuilt the unsigned payload of all three roots byte-identical to the Linux reference, with the same hashtree and root. It then assembled the three APEX with the signed role packages of the profile, a per-module RSA 4096 AVB payload key and a separate container key, both kept outside the repository. Each container has the reference entries and the reference manifest, build info and NOTICE bytes, passes `avbtool verify_image` with its module key, and rejects a flipped payload byte and the other modules' keys; a second assembly reproduced all three. A verifying projection now stands in for apexd, loop devices and dm-verity: it checks each container against pinned public identities, has r1 `avbtool` verify the signature and the full hashtree, and publishes a read-only tree addressed by the hashtree root. All 34 checks passed. In an isolated session proof, an authorized `system_server` client saw exactly ART and the three role modules, while `shell` was denied. With them and the AOSP profile, the original PackageManager now scans 12 packages, resolves all six roles its constructor requires and reaches app data preparation. A Rust `installd`, ported from the r1 sources, now runs as a host process registered through the original Service Manager. It creates the data directories of five packages with the owners, modes and SELinux labels listed on the reference, and the original `Installer` noticed when it was killed. PackageManager then stores its own settings in the environment's integrity store and finishes starting, and a second session recognized those settings. The ActivityManager then connects to a Rust `lmkd`, the low-memory daemon, registers the system process and reconnects after the daemon dies. The daemon matched the original one on the Android reference in protocol, choice of process, notifications and recovery. It reads memory pressure from macOS, so when it ends a process is not equivalent to Linux, and it has not ended a real app yet. One thread can now give another its Android scheduling group, as DisplayManager does, and SystemServer starts all of its bootstrap services. Of 54 scheduling requests that the Android reference accepts, Aether refuses 24, which the test lists. A Rust battery HAL gives BatteryService the Mac battery and charger, and SystemServer starts all of its core services. At that checkpoint, startup stopped at the settings provider. [AET-121](../../tasks/121-installd-rust.md) [AET-122](../../tasks/122-lmkd-rust.md) [AET-124](../../tasks/124-hal-bateria-rust.md) [Package settings](../../tasks/030-inicializacao-sessao.md#configurações-do-packagemanager) [Boot evidence](../../tasks/030-inicializacao-sessao.md#packagemanager-com-o-perfil-aosp) [APEX projection](../../tests/fixtures/aosp-profile/README.md#projeção-verificada-dos-apex) [APEX assembly](../../tests/fixtures/aosp-profile/README.md#montagem-local-dos-apex) The R8 removal lists of the three strict system server jars were checked against the Google framework hierarchy. They show 28 removed AIDL `Stub` overrides of the hidden `Binder.getTransactionName` and `getMaxTransactionId`, in `service-permission` and `service-sdksandbox`. A control with the Google jars as library flags none. By the r1 source and a bytecode scan of the reference image, those methods only name AIDL trace slices. Rerunning r1 R8 outside the build reproduced the shipped bytes exactly in a control run. With the upstream library context, `service-adservices` came out identical. The other two jars differ only in 24 transaction-name methods across 8 `Stub` classes and in the form of 10 `List/Set.equals` calls. The maintainer kept the compiled product and accepted this divergence on condition that functional and security contracts hold. The two jars are not declared binary-equivalent to upstream ([ADR 026](../../docs/decisions/decisoes.md#adr-026--divergência-conhecida-do-r8-do-system-server)). A new differential case loads both variants side by side. Binder dispatch and `equals` matched between the variants, and transaction names differed only as the r1 `Binder` source predicts. The Aether transcript is byte-identical to the Android reference oracle, so the case is classified equivalent. Trace names emitted with the AIDL tag enabled stay outside the case. [R8 check](../../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server) [Differential case](../../tests/differential/README.md#variantes-r8-do-system-server) [Export evidence](../../tasks/evidencias/030-binder-system-server.tsv) [R8 library jars](../../tests/fixtures/aosp-profile/colab/README.md#bibliotecas-do-r8-do-system-server) [Chain and providers](../../docs/research/fechamento-dependencias-m05-m06.md#fechamento-de-compilação) The GPU route and the input contract remain decisions tied to their tasks' proofs. Rust window authority is a pre-M06 requirement. [Other selective replacements](../../tasks/129-substituicoes-apos-m06.md) remain conditional after M06. This audit records measurements and source readings. [Dependency closure audit](../../docs/research/fechamento-dependencias-m05-m06.md) [Payload tools](../../tests/fixtures/aosp-profile/apex-tools/run.sh) [AET-119](../../tasks/119-substituicao-seletiva-componentes.md)

The hosted upstream UserManager committed its two binary XML files and their reserve copies through the Android verity ioctl. A fresh worker reopened the same environment and read the catalog after supervised termination. The host-side integrity store detects modified data and stale manifests. Its measurements matched the Android reference library for eight inputs from zero bytes to 1 MiB. [AET-030 integrity evidence](../../tasks/030-inicializacao-sessao.md#integridade-persistente)

PackageManager settings survive a session restart. The Rust services for app data, low-memory handling, and battery information are verified for their M05 boot contracts. [PackageManager settings](../../tasks/030-inicializacao-sessao.md#configurações-do-packagemanager) · [installd](../../tasks/121-installd-rust.md) · [lmkd](../../tasks/122-lmkd-rust.md) · [Battery HAL](../../tasks/124-hal-bateria-rust.md)

The original SystemServer on macOS now completes `InstallSystemProviders` with the AOSP SettingsProvider and Shell packages. The profile uses the original SQLite and MemoryIntArray JNI with session-private storage and ashmem. The verified DeviceConfig JAR and the original HintManager JNI advance boot through RoleManager. With the original vibrator, alarm, and system clock JNI, AlarmManager finishes starting and boot reaches the missing InputManager JNI. The tested session denies wake alarms and reaches this point without adjusting the clock. A standalone probe ran the original EventHub constructor, device scan, wake method, and destructor on Android and macOS. The scan found the Android virtual keyboard in both environments. On macOS its wake notification acquired an idle-sleep assertion that the destructor released. The diagnostic SystemServer mapped the full HWUI library. Its 272 executable ranges fit in the new 512-entry signal table. Bionic grew its exit-handler mapping, and the upstream InputManager JNI reached InputFlinger and InputTracer initialization. The Unix stream differential verified socket shutdown and its effects on polling. A Rust SurfaceFlingerAIDL service now publishes the private display’s window and display updates over Binder. The original InputManager completes its constructor. A local diagnostic with the original sensor JNI starts the native sensor service and completes DeviceStateManagerService. The headless compositor supplies on-demand 60 Hz events and revokes its subscriptions with the private display. With the original HWUI and its native dependencies, the WindowManager creates Android’s Choreographer receivers and stores the global shadow settings through the original JNI. The diagnostic completes StartWindowManagerService and reaches a local SOCK_SEQPACKET socket pair while attaching the display. Input event delivery and the Activity lifecycle on macOS remain in progress. [M05 boot results](../../tasks/030-inicializacao-sessao.md#systemclocktime-e-chegada-ao-inputmanager) · [Executable range evidence](../../tasks/030-inicializacao-sessao.md#capacidade-das-faixas-executáveis)

The original WindowManager started and entered display attachment. The Linux profile now provides private Unix packet pairs using the LMKD framing and native Darwin sockets. The same Android ELF verified packet boundaries, blocking behavior, readiness, closure, and descriptor transfer. The verified WindowManager profile relinked its JNI byte for byte and let the original SystemServer create the upstream input receiver. The Rust compositor now creates and updates the logical display hierarchy through the original `SurfaceControl` client. SystemServer completed `SetWindowManagerService`, initialized WindowManager and InputManager, and reached first-boot dexopt. SQLite now synchronizes both private directories backing `/data/system`. The [Watchlist database](../../tasks/030-inicializacao-sessao.md#sincronização-do-diretório-do-watchlist) passed the integrity check. The [persistent session test](../../tasks/030-inicializacao-sessao.md#provisionamento-e-reabertura-do-ambiente-art) reopened PackageManager state without starting `artd` at boot. The original ART daemon reused a provisioned ExtShared VDEX on demand. The original SystemServer recorded the [maintenance start time](../../tasks/030-inicializacao-sessao.md#registro-da-tentativa-de-manutenção) and completed LockSettingsService startup. The [Rust IVold service](../../tasks/126-vold-rust.md) handled the original storage listener, checkpoint query and maintenance with no block targets. On reopening, the framework reused the maintenance timestamp. NetworkManagementService registered its listener with the [private Rust INetd service](../../tasks/127-netd-rust.md). The [standalone connectivity loader](../../tasks/030-inicializacao-sessao.md#pré-carga-seletiva-do-systemserver) matched the Android namespace configuration and loaded the original JNI library. The full ELF requires CLAT. The [selective NetworkStats profile](../../tasks/030-inicializacao-sessao.md#networkstats-e-contabilização-no-darwin) initialized the [private netd configuration](../../tasks/030-inicializacao-sessao.md#controle-privado-do-inetd) and opened the UID rules and app permissions. The original JNI opened the [socket tag view](../../tasks/030-inicializacao-sessao.md#identidade-dos-sockets-e-networkstats). Android and Darwin probes checked socket identity across descriptor duplication and reuse. SystemServer completed NetworkStats and NetworkPolicy startup. [ConnectivityService](../../tasks/030-inicializacao-sessao.md#apex-seletivo-de-conectividade-e-descoberta-hospedada) finds IDnsResolver in the netd process and reads the original AOSP resources through PackageManager. The signed diagnostic APEX uses the existing reference JARs and a selective JNI closure. The original AudioService now reads [11 audio strategies](../../tasks/030-inicializacao-sessao.md#política-de-áudio-do-ambiente) from the environment's Rust policy service. The Binder reply matches Android byte for byte. The hosted SystemServer configured ISoundDose, discovered GateKeeper, started the modular services and completed phases 480 (LockSettingsReady) and 500 (SystemServicesReady) on the main thread. PackageManager returned from systemReady. SystemServer completed phases 520, 550 and [600](../../tasks/030-inicializacao-sessao.md#saída-da-fase-600) on the main thread through ActivityManagerService.systemReady after PackageManager loaded the AOSP module catalog. The original LockSettings client initialized user 0 with [Keystore2](../../tasks/128-keystore-locksettings.md) in a disposable environment. SystemServer finished StartServices and dispatched a message on the main Looper. Two further boots reused the stored key records. Secure settings changed in two runs and the audio policy check still fails. The application process has yet to launch. The [first Activity checklist](../../docs/engineering/primeira-activity.md) tracks what remains. Playback and capture remain unavailable. The network check still fails on missing CLAT and blocked port maps. Only Binder discovery and liveness are verified for the resolver. IP access remains unavailable. The recoverable keystore database still fails to map its SQLite shared memory. Seven packages still need writable compilation storage. The same ELF compared layer identity, hierarchy, position, inherited visibility and reference release on Android and Aether. [Packet socket evidence](../../tasks/030-inicializacao-sessao.md#par-de-sockets-unix-por-pacote) · [Verified WindowManager profile](../../tests/differential/README.md#perfil-verificado-do-windowmanager)

The [M05 identity review](../../docs/research/identidade-ambiente.md) traces 49 hosted sessions. The host owns the user account. Environment custody, Android user state and per-app authorization remain separate. Independent access to credential-protected data without HOME remains unproven.

The [headless product experiment](../../tasks/evidencias/130-wallpaper.md) removed the 30-second WMS boot timeout in hosted launches by disabling the wallpaper service whose provider is absent. The original signed profile remains the control. The reference APK still needs legitimate user readiness. Without HOME it remained locked.

[Hosted headless timelines and sampled stacks](../../tasks/evidencias/130-headless.html) cover both HOME variants. [Audio accounting](../../tasks/130-consolidacao-qgk.md#tela-e-política-de-áudio-sem-hal) keeps logical screen state separate from device availability. [Interleaved audio trials](../../tasks/130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento) removed a one-second AudioSystem wait by changing the test supervisor’s registration order. Storage reset can still race user unlock.

The [classpath trial](../../tasks/130-consolidacao-qgk.md#verificação-do-classpath-no-worker) verifies JARs in bounded chunks and publishes the same open file. [Process measurements](../../tasks/evidencias/130-application.tsv) isolate the remaining cost up to Application.

The [property reader](../../tasks/130-consolidacao-qgk.md#espera-concorrente-pelo-resultado-de-propriedades) now verifies the deadline independently of startup work. The no-HOME control still leaves the user locked. The minimal window can complete all callbacks and still fail storage restoration.

The [hosted Aether Home comparison](../../tasks/evidencias/119-ab.md) covered 40 cold sessions on one Mac. The platform HOME completed the seven events and supervised withdrawal in 8/10 attempts, the minimal window in 9/10. With the absent media collector disabled, median command-to-application latency was 63.27 s and 53.47 s respectively. The NoDisplay and no-HOME controls stayed locked. Audio rejections, graphics errors and the 30 s WMS timeout still block promotion. See the [timelines and sampled stacks](../../tasks/evidencias/119-ab.html) and [Android control](../../tasks/evidencias/119-home.md). The first [Rust focus check](../../tasks/evidencias/119-foco.md) preserved all seven events with the upstream WMS. After M06, [AET-119](../../tasks/119-substituicao-seletiva-componentes.md) validates the remaining transfer of authority to Rust. The [upstream WMS](../../docs/research/home-window-manager.md) remains a reference and rollback option. The target launch path has no visible Android HOME or launcher and avoids a resident android:ui process.

The [compositor trial](../../tasks/130-consolidacao-qgk.md#compositor--espera-por-revogação) verified display revocation during a shared Binder wait and reproduced the reference layer lifecycle. The [session controls](../../tasks/evidencias/130-controls.tsv) passed with both windowed HOME variants, partial shutdown and a repeated timeout. The first timeout attempt failed before injection. The [app launch control](../../tasks/evidencias/030-qgk.md) reproduced all seven events of the signed APK against both Android 15 reference captures. The test supervisor now activates the allocator on an authorized HOME request and runs synthetic DEX maintenance separately. Without HOME the user remained locked for 45 seconds. A Zygote notification cut unlock queries from 41 to three, while the wait still took about 40 seconds. The graphical display contract remains open. [AET-043](../../tasks/043-bench-sessao.md) measures existing capabilities as [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md) changes their lifetimes before M06. The [Binder and battery trials](../../tasks/130-consolidacao-qgk.md#checkpoint-2--espera-compartilhada-do-binder) reduced idle work while the hosted launch still hit the 30-second boot timeout.

The [first Activity report](../../docs/engineering/primeira-activity.md) tracks the hosted installation. The original PackageInstaller staged the signed Activity Probe byte for byte on macOS. The original integrity check passed, the package moved into place and installd created the Android DE directory for Android UID 10009. The original installer confirmed success and the package identity survived reopening. The first client timed out after the callback. A subsequent clean installation returned success to the shell and the client exited normally. The supervisor then started the Android HOME process on demand. The original ActivityThread reached the ActivityManager over Binder. The platform HOME entered onCreate on macOS. After registering the vector drawable reference JNI, the HOME reached handleResumeActivity. The compositor verified the original display projection. InputDispatcher acknowledged the input sink and ViewRootImpl received the window input channel. The original Gralloc5 client loaded the CPU mapper and obtained a 1200 × 2667 RGBA buffer from the session allocator. WindowManager reported the platform HOME as displayed. The session compositor queued its first buffer and forwarded focus after bootFinished. After the WindowManager boot timeout, SystemServer completed [phase 1000](../../tasks/030-inicializacao-sessao.md#fase-1000-e-usuário-0). The framework unlocked user 0 and created a [dedicated process](../../docs/engineering/primeira-activity.md) for UID 10009. The [signed APK ran through all seven events](../../tasks/evidencias/031-4dce97d4.log) in its own process on macOS. The [normalized output](../../tasks/evidencias/031-4dce97d4.txt) matched the fixture and both Android 15 reference launches byte for byte, including the Intent, resource, application context and `destroy finishing=true`. The test used Android’s headless drawing API. All [ten recorded launches](../../tasks/031-activity-headless.md#sete-eventos-no-macos) matched. [Supervised shutdown](../../tasks/030-inicializacao-sessao.md#encerramento-supervisionado-do-apk) reaped all 49 child processes without SIGKILL after destruction, partial failure and timeout. StorageManagerService loaded the original media JNI and IVold passed. The [original control](../../tasks/evidencias/030-services-54c71b8c.log) failed with 34 rejected audio calls. [Follow-up trials](../../tasks/evidencias/130-audio.tsv) with both windowed HOME profiles completed all seven events and supervised shutdown on macOS. Both passed the [negative audio differential](../../tasks/130-consolidacao-qgk.md#diferencial-sem-saída-de-áudio), which requires all 47 refusals for a missing output. The reference rejected the same 27 distinct inputs. This does not establish audio playback support. Pixel presentation remains open. The [M00 regression suite](../../tasks/evidencias/030-primeiro-processo.md#regressão-da-entrega) passed. [Startup measurements](../../tasks/125-qgk-servicos-sob-demanda.md#caminho-crítico-de-abertura-do-apk) exclude failed launches from latency targets.

The [temporary Counter test](../../tasks/138-wal.md#recuperação-do-counter-descartável) now opens the recovery database across five Android sessions. The isolated test verifies serial changes and WAL recovery. Keystore authorization and rollout to installed apps remain open.

The Activity Probe runs on the Android 15 reference and records Application setup, resources, Intent delivery and the callback sequence through destruction. The launch and teardown inventory attributes 80 of 113 Binder requests to 60 methods. The same two FileObserver probes matched file and directory events on Android and Aether, including paired rename events, close after rename and watch cancellation across threads. Two concurrent Aether sessions kept independent queues at the same guest path. The original IntentFirewall reloaded one, zero, then one Activity rule while the worker ran. The Activity Manager finished startup, AppOps published its service, and the original incremental-delivery service took its IncFS-unavailable path. PowerManager acquired its Booting and Display partial suspend blockers using one macOS idle-sleep assertion. The headless profile also acquired the separate autosuspend lockout, completed PowerManager startup and reached DisplayManager. The session compositor now grants the original DisplayManager access to private logical display metrics. Its constructor now initializes RGB color spaces with Skia. An independent Binder client found the published display service before SystemServer teardown and observed its removal afterward. With SystemServer still alive, the compositor revoked the grant and the original DisplayDeviceRepository observed removal through its MessageQueue. LogicalDisplayMapper assigned the private device to display 0 and group 0. The original local adapter classified it as trusted. DisplayManager committed its private binary XML through AtomicFile. Android decoded the hosted file and confirmed stable dimensions of 1080 × 2400. SystemServer completed phase 100. PackageManager checked the compiler filters from the reference image and entered UserManager. Its first-boot user files still require private storage. Separate probes checked two-session isolation, owner death and revocation. [Private display](../../tasks/030-inicializacao-sessao.md#display-lógico-privado) [Power proof](../../tasks/030-inicializacao-sessao.md#bloqueios-parciais-do-powermanager) [FileObserver results](../../tasks/030-inicializacao-sessao.md#primeiros-contratos-de-inotify) Aether's Activity launch is still open. [Contract inventory](../../tasks/028-inventario-framework.md#janela-de-lançamento-e-encerramento) [Activity Probe](../../tasks/027-fixture-activity.md) · [Framework contract inventory](../../tasks/028-inventario-framework.md)

The Activity Probe trace identifies the Binder transactions used during launch and teardown. The Binder Probe finds the service and receives a ping reply on the Android reference. Aether's Properties Probe matches Bionic property lookup, timed waits and host publication in a private session copy. The Unix Stream Probe matches data exchange, cancellation and read-only file descriptor transfer through a host-admitted socket. Two Aether workers completed a transaction, a reentrant callback, and a service-death notification using upstream Binder RPC over a private Unix socket. The upstream Binder `ProcessState` also initializes through the experimental UAPI, with differential checks for looper commands and read-only receive memory. A separate native `libsepol` probe evaluates the Android reference policy for service lookup and registration. The original Service Manager initializes SELinux through that evaluator, acquires the Binder context from a shared authority, and dispatches a native timer. Three workers observed one domain context and its revocation. A second domain had its own context concurrently. Two Aether clients used the original Service Manager to look up its registered Binder object and ping it by handle, matching the Android reference. A separate three-worker probe forwarded and invoked the same Binder object, and the mediator reported authenticated caller identity and death of the context owner. The experimental UAPI also delivered ordered one-way calls and a reentrant callback between workers. The original Service Manager accepted an independently hosted fixture service under Android policy, rejected unauthorized registration, and removed the service after both orderly and abrupt death. The UAPI transferred a host-granted read-only descriptor with Android policy and recipient opt-in enforced. The original Service Manager now publishes readiness in a private Bionic property area and revocation clears it. The managed Binder Probe matched the Android reference using its existing DEX and JNI library. Aether used a separate fixture provider with upstream Binder ping, while the Android reference used the real Activity Manager. The headless Binder session also passed startup-failure and timeout cleanup checks. The selected headless bootstrap resolves the original framework classes and runs upstream MessageQueue JNI on Aether and Android. Upstream ApkAssets and StringBlock read the Activity Probe's compiled resource strings and matched the missing-file error on Android. The selective JNI bootstrap also passed the Binder object and identity round-trip and dispatched immediate and scheduled callbacks through the upstream Looper. Upstream XmlBlock also decoded the Activity Probe's binary manifest on Aether and Android. The hosted BoringSSL build passed its integrity check and matched Android's SHA-256 result through Conscrypt. Android's Resources resolved the application and system tables in both environments. The upstream ActivityThread reached service discovery in an isolated Aether Binder domain. The original SystemServer published its three startup properties through Bionic in an isolated Aether session. The session property service matched the Android reference for allowed and denied writes, validation errors and serial notifications. The SystemServer advanced through its native wait, build fingerprint check and main-thread priority setup the framework’s Java service registry and the first native service registration. It created the system context, registered its Binder dumper service and started the watchdog with the experimental thread policy. The upstream Service Manager JNI now reaches the authorized APEX service lookup. A separate Binder proof serves the verified ART 0004 archive to an authorized client and verifies denial and cleanup. With the experimental ART inventory, the original SystemServer passes PlatformCompat and publishes its cache invalidation nonce through Bionic. The reference DeviceConfig JAR and private system directory let startup register FeatureFlagsService and UriGrantsManagerService. The original PowerStats initialization detects the absent HAL and the framework completes PowerStatsService startup. The original IStats AIDL service registers against the session VINTF declaration. The original Memtrack proxy also registers, and the SystemServer starts AccessCheckingService and ActivityTaskManagerService. ActivityManagerService now recovers its own PlatformCompat Binder node. The same native probe received distinct replies to concurrent calls on Android and Aether. The upstream constructor passed ProcessStatsService and reached IntentFirewall, where FileObserver requests inotify. [Bootstrap evidence](../../tasks/030-inicializacao-sessao.md#transações-concorrentes-e-retorno-ao-exportador) · [Session property service](../../tasks/030-inicializacao-sessao.md#property-service-por-sessão) The Hello, Counter, Input and Layout APKs passed the initial Android UI checks. Their Aether runtime coverage remains open. [Property and Binder results](../../tasks/029-binder-transacao.md) · [Visual Probe results](../../tasks/069-fixture-visual-probe.md)

The team is running the [second optimization campaign](../../docs/research/consolidacao-pos-m06.md) with the four signed probes before expanding to other apps. Android Native Compatibility & Stabilization then validates native Java/Kotlin apps and concurrent sessions before Flutter integration starts. [Acceptance criteria](../../tasks/118-android-native-stabilization.md)


[QuickCore and service ownership](../../tasks/evidencias/125/README.md) · The Core selects the signed visual workload before workers start and checks storage and session identity again before launch. The hosted visual profile skips the Android camera proxy. SystemServer, package resolution, task placement and Android unlock still participate in launch.

[Application-first architecture](../../docs/decisions/decisoes.md#adr-073--execução-por-aplicativo) · The [post-M06 review](../../docs/research/consolidacao-pos-m06.md) separates app contracts, upstream code, Aether authority, host resources and temporary device dependencies.

[Batch validation](../../docs/engineering/engenharia.md#validação-em-lote) · Run the VS Code test task **Aether · Contratos locais** or use `python3 -u tests/differential/m05_suite.py local`. Use `target/release/aether test --watch sandbox` for selective retries and **Aether · Testes ao vivo** for the terminal tree. The full M05 plan requires a provisioned lab.

[Public Activity Probe command](../../tasks/evidencias/030-cli.md) · In a provisioned development checkout, build with `cargo build --release --locked --features keystore`. Run `target/release/aether activity install NAME PATH/TO/activity-probe.apk` once, then `target/release/aether activity open NAME PATH/TO/activity-probe.apk`. The Core checks the pinned APK and admits each environment. The differential Python backend still runs Android workers. Two volumes passed individually and concurrently at normal inherited priority. Three earlier background pairs failed the stricter exception check. [M05 passed for this signed fixture](../../tasks/evidencias/030-lote.md). M06 reuses the existing Rust window authority and upstream WMS.

[Audio policy](../../tasks/056-audio-dispositivos.md) · M05 tests device-free Android policy and legitimate errors. Physical playback and capture require separate evidence.

[Protected headless session](../../tasks/evidencias/030-sessao-protegida.md) · All ten supervised launches passed on an initialized volume without HOME. Median time to Application was 16.75 s. A second storage reset revoked the process and failed the session. Reopening succeeded in a new generation. The later integrated run verified same-boot restoration and LockSettings custody.

[Roadmap decision](../../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha) · The first optimization campaign is closed. Full window authority migration joins the second campaign. The next performance campaign covers Core and graphical apps after M06 and before M07.

The [final direct comparison](../../tasks/evidencias/130-lab/README.md#comparação-final-sem-home) passed 20 supervised launches on a provisioned volume without HOME. Local codec discovery reduced median time to Application from 16.88 to 14.23 seconds.

The [direct launch experiment](../../tasks/evidencias/130-lab/README.md#perfil-direto) runs the signed Activity Probe on a provisioned volume without either HOME, android:ui or a graphics allocator worker. Global boot and Java WMS remain required.

The [M05 startup lab](../../tasks/evidencias/130-lab/README.md) compares the same signed APK on Android and Aether. All six hosted launches produced seven callbacks. One session failed storage restoration. The Rust display authority now owns input scene, focus and channel lifetime. Window placement still depends on WMS.

**Run a visual APK in the provisioned development checkout** ([setup and limits](../../tests/differential/README.md#janela-interativa-das-fixtures-assinadas)). Build with `cargo build --release --locked --features keystore`. Only the pinned Hello, Counter, Input and Layout fixtures are admitted.

```sh
apk=target/differential/visual-probes/ref-m05-close4/counter.apk
./target/release/aether run "$apk"                       # disposable session
./target/release/aether install "$apk"                   # once per package
./target/release/aether resolve counter                  # local installed launcher, no Android startup
./target/release/aether run counter                      # installed app
./target/release/aether run dev.aether.probes.counter    # same installation
```

Close the window before reopening the same installation. An optional `--hold 20` closes the window after 20 seconds. The path form provisions a private Android package volume on every invocation and removes it after supervised exit. Diagnostic logs remain. The development installations live under `target/differential` and are lost on `cargo clean`.

**[M06 completed](../../tasks/evidencias/118/lote-m06.md) with 43/43 graphical cases, 32/32 M05 cases and the M00 baseline.** The [hosted visual cohort](../../tasks/evidencias/118/README.md) exercised four signed probes. The [latest regression](../../tasks/evidencias/118/README.md#regressão-falha-de-apresentação-e-limpeza) passed local, sandbox and M00 controls. The [input supervisor](../../tasks/evidencias/118/README.md#revogação-durante-saturação-da-entrada) observes revocation while the Android input pipe is full. The [visible-window runs](../../tasks/evidencias/118/retomada.md) exercised focus recovery after a second APK exited or was killed. The [Input selection panel](../../tasks/evidencias/118/painel.md) now composites over the live APK surface. The [resizable Layout probe](../../tasks/evidencias/118/resize.md) redraws its Android Canvas in square, landscape and portrait windows. The [region comparisons](../../tasks/evidencias/118/m06-f5779874ca.json) preserve measured pixel differences and validate bounds, contrast and scroll position. The [external inventory](../../tasks/evidencias/118/matrix.md) records 27 verified APKs and two unavailable modules. External execution remains blocked. Use `aether test m06 --failed --list` to inspect the retry plan, `aether test m06 --failed` to run it and `aether test m06` for full validation. [Dashboard](../../tasks/131-dashboard.md) follows new batches. Open Tasks for acceptance checks. The [development campaigns](../../tasks/evidencias/118/README.md#retomada) are available through `aether test visual`, `aether test corpus --resume <batch>` and `aether test signatures`. A resumed inspection never grants execution. Use [`aether inspect --signature <path.apk>`](../../tasks/evidencias/073-assinatura.md) for the API 35 signer and verified lineage with the pinned SDK. Use `aether install --check <path.apk>` to check the visual profile without writing an installation. In the provisioned lab, `target/release/aether test graphics` checks a native window using a recorded Android reference and runs the host buffer controls. The standalone interactive test stays open for 15 seconds by default. Run `./target/release/aether test graphics --hold 10` to keep the window open for ten seconds or close it earlier. The separate [installed Hello preview](../../tasks/evidencias/069-hello-host.md) displays one Android-produced frame from the signed APK in AppKit. For [live Counter presentation](../../tasks/evidencias/033-counter-host.md), run `target/release/aether activity run m06-counter-ba0a56b8ac target/differential/visual-probes/ref-m05-close4/counter.apk --hold 20` in the provisioned lab. The signed APK handles clicks. Metal reads shared RGBX buffers directly. The Input probe accepts basic ASCII keyboard events, including punctuation. The Input control selected and copied a word between fields using Android clipboard services. The same and distinct APK pairs ran in separate environments and recovered from independent close and process loss. [Hello presentation](../../tasks/032-superficie-2d-macos.md) starts with the existing compositor under [ADR 072](../../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta). The Core supervisor now monitors child exit and both output streams on one native queue. [Ten paired trials](../../tasks/evidencias/130-pipes.tsv) measured lower parent CPU usage. [QGK consolidation](../../tasks/130-consolidacao-qgk.md) covers the existing Core through M05, including application startup, service ownership and regression evidence. Functional milestone percentages do not measure this review.

The complete milestone progress is maintained separately from this README.

[Live milestone progress](../../MARCOS.md) · [Technical roadmap](../../docs/roadmap/roadmap.md) · [Development board](../../tasks/README.md)

---

## Security investigations

### Security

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

On macOS 27.0, the experimental ad hoc App Sandbox bundle ran the Native Probe from its own resources and denied the worker access to an identical copy outside the bundle. With Hardened Runtime enabled, macOS denied execution at the ELF entry point even after the page became read-execute. [Runner signing and isolation results](../../tasks/037-perfil-runner-macos.md)

A follow-up investigation traced that denial to the code-signing requirement on executable pages. In isolated fixtures under Hardened Runtime, `MAP_JIT` with the `allow-jit` entitlement published code, ran it on another thread and invalidated it, also inside App Sandbox. A signed Mach-O mapped into the image reservation ran only when library validation was satisfied, which ad hoc signing achieved only with `disable-library-validation`. As an experimental control, `allow-unsigned-executable-memory` ran the current Native Probe and Bionic bootstrap unchanged. The production runtime keeps its current signing and entitlements. The recommended strategy is a proposal, and notarization is still untested. [Code publication results](../../tasks/092-publicacao-codigo-hardened-runtime.md) · [Strategy and comparison with Wine, QEMU, OpenJDK and others](../../docs/research/codigo-executavel-macos.md)

A follow-on step integrated `MAP_JIT` into the memory backend behind the `jit-publication` feature, off by default, with the copy loader kept as the baseline and control. The memory representation now separates the kernel-reported protection (`rwx`), the publication mechanism (the `MAP_JIT` tag), and the effective per-thread protection (`r-x`); the tag alone is not proof of W^X. The functional contracts — segments, `MAP_FIXED`, relocations, RELRO, TLS, x18 and the full Bionic bootstrap — passed in both variants, including under Hardened Runtime with App Sandbox and `allow-jit`, failing closed with a clear diagnostic without the entitlement, and the differential suite reproduced its 72 expected classifications. The security validation is incomplete and inconclusive: experiments with native code that opens its own write window changed published code in some profiles, so per-thread W^X is not a boundary against untrusted guest code; containment relies on process separation and App Sandbox. The feature stays off by default and is not promoted to production. [Experimental MAP_JIT publication](../../tasks/093-publicacao-jit-experimental.md)

Filesystem, network, IPC, application permissions and third-party APK admission require further implementation and validation.

> [!CAUTION]
> Do not use the current experimental runtime to execute untrusted third-party APKs or native libraries.

[Security and engineering guidelines →](../../docs/engineering/engenharia.md)

---
