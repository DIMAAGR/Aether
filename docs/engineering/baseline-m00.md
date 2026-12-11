# Baseline de regressão do M00

**Decisão aprovada.** O comportamento demonstrado no M00 · Native Execution é uma baseline permanente de regressão. Toda tarefa, inclusive refatorações, termina com a baseline verificada. Remover ou enfraquecer um caso exige uma decisão registrada em ADR, com motivo e substituto.

A baseline vale para o recorte do M00: macOS ARM64, ELF Android ARM64 de 16 KiB, artefatos próprios, chamada em processo filho. Ela não estende a aprovação a outros recortes. [Critério para fechar um marco](../roadmap/roadmap.md#critério-para-fechar-um-marco)

## Como verificar

Execute `tests/verify.sh` no macOS ARM64. O comando reconstrói e verifica as fixtures e executa os testes convencionais. Para validar também os casos diferenciais com a imagem de referência conferida, use `tests/verify.sh --android`. A AET-010 registra o procedimento para começar com checkout, cache Cargo e saídas de build limpos. [Toolchain e reprodução](../../tasks/010-toolchain-e-regressao.md)

## Artefatos de referência

| Artefato | SHA-256 | Origem |
| --- | --- | --- |
| `elf-minimal/build/libaether_fixture.so` | `cc9e37d908297713649098d02bd8c30c5f7086dcc3e709a56f3bb0a3ab235517` | [AET-001](../../tasks/001-fixture-elf-arm64.md) |
| `elf-minimal/build/libaether_fault.so` | `72c7dca9193a5d6b8510e9b198f7582941a17ad4a5249aa505ea863e22aef149` | [AET-003](../../tasks/003-validacao-cli.md) |
| `elf-minimal/build/libaether_fixture_4k.so` | `6ff50dd400135a979f1b43f7c17279bfab2d28c52a2f100cc84a570b126b93ba` | [AET-003](../../tasks/003-validacao-cli.md) |
| `native-probe/build/libprobe.so` | `b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20` | [AET-065](../../tasks/065-native-probe-42.md) |
| `native-probe/build/libprobe_control.so` | `bb125e4c6f0e96f5b44e538abce60470a6e3a3ad405561d6292211ae54e800b8` | [AET-065](../../tasks/065-native-probe-42.md) |
| `probe-apk/build/probe.apk` | `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154` | [AET-020](../../tasks/020-inventario-apk.md) |

Os artefatos são gerados com o NDK r28c (28.2.13676358), o Android SDK build-tools 36.1.0 e a plataforma `android-35`. Uma mudança de hash indica mudança de toolchain ou de fonte e deve ser registrada antes de atualizar esta tabela.

## Comportamento de referência

| Caso | Resultado esperado | Saída | Testes |
| --- | --- | --- | --- |
| `call libaether_fixture.so aether_fixture_combine` com `2 5`, `5 2` e `-7 42` | Retornos `2005`, `5002` e `-6958` | 0 | `cli::returns_the_values_defined_by_the_fixture` |
| Proteções efetivas da imagem | `r--`, `r-x` e `rw-`, nenhuma região gravável e executável | 0 | `cli::reports_observed_protections_with_wx` |
| Liberação | `mapeamentos liberados: 49152 bytes, nenhuma região restante no intervalo` | 0 | `cli::returns_the_values_defined_by_the_fixture`, `probe::native_probe_returns_42_from_the_loaded_binary` |
| Execução isolada | Chamada em processo filho, com PID relatado | 0 | `cli::runs_the_call_in_a_child_process` |
| Entradas inválidas | Rejeitadas antes do mapeamento, inclusive o ELF de 4 KiB | 3 | `cli::rejects_invalid_inputs_before_mapping`, `cli::rejects_missing_symbol` |
| Uso incorreto | Diagnóstico de uso | 2 | `cli::rejects_bad_usage`, `probe::probe_rejects_bad_usage`, `inspect::rejects_bad_usage` |
| Falha controlada no filho | `SIGTRAP` relatado, pai preservado | 5 | `cli::reports_a_controlled_trap_in_the_child` |
| Native Probe isolado | `42`, com o SHA-256 do binário carregado | 0 | `probe::native_probe_returns_42_from_the_loaded_binary` |
| Build de controle | `7` pelo mesmo caminho | 0 | `probe::control_build_returns_its_own_value_through_the_same_path` |
| Inventário do APK | Pacote `dev.aether.probe`, Activity `.MainActivity`, `classes.dex`, `arm64-v8a`, biblioteca alinhada a 16 KiB | 0 | `inspect::reports_package_activity_dex_and_abis`, `inspect::packaged_library_is_the_native_probe_artifact` |
| Rejeições do APK | ZIP truncado, duplicado, com caminho inválido, acima dos limites ou com manifesto inválido | 3 | `inspect::rejects_*`, `inspect::enforces_extraction_limits` |
| Native Probe a partir do APK | ELF extraído com o hash de `libprobe.so` e retorno `42` | 0 | `probe::native_probe_from_the_apk_returns_42_with_the_reference_library` |
| Etapa atingida em falhas do APK | ZIP inválido, biblioteca ausente, ELF rejeitado e formato desconhecido param antes do mapeamento | 3 | `probe::invalid_zip_stops_before_extraction`, `probe::missing_library_stops_after_the_apk_is_analyzed`, `probe::rejected_elf_stops_after_extraction_and_before_mapping`, `probe::rejects_files_that_are_neither_elf_nor_apk` |

Os testes unitários da biblioteca cobrem as regras internas (ELF, ZIP, XML binário, DEX, somas de verificação e memória) e também fazem parte da baseline.

## Verificações registradas

| Data | Commit | Host | Resultado |
| --- | --- | --- | --- |
| 4 dez. 2026 | `159a00a` | macOS 27.0 (26A428), Apple Silicon, Rust 1.100.1 | Fixtures regeneradas com os seis hashes acima. `fmt` e `clippy` sem avisos. 53 testes (29 unitários, 7 `cli`, 8 `inspect`, 9 `probe`). Casos da tabela conferidos também pela CLI. |
| 4 dez. 2026 | AET-006 | macOS 27.0 (26A428), Apple Silicon, Rust 1.100.1 | Fixtures regeneradas com os mesmos seis hashes. Todos os testes da tabela passam dentro da suíte de 60. As linhas `PT_LOAD` das fixtures do M00 não mudaram com o relato do BSS. |
| 4 dez. 2026 | AET-004 e AET-005 | macOS 27.0 (26A428), Apple Silicon, Rust 1.100.1 | Fixtures regeneradas do zero com os mesmos hashes. `fmt` e `clippy` sem avisos, inclusive no alvo diferencial. Os 60 testes passam sem emulador. O teste de `Drop` roda em processo isolado. Os casos da tabela também foram comparados com o Android de referência pela [suíte diferencial](../../tests/differential/README.md), que fica fora da baseline. |
| 4 dez. 2026 | AET-007 | macOS 27.0 (26A428), Apple Silicon, Rust 1.100.1 | Fixtures regeneradas do zero: hashes do M00 e da `elf-data` inalterados depois da mudança de ordem do `-z norelro` no `ndk.sh`. `fmt` e `clippy` sem avisos. 71 testes. As saídas do M00 não mudam, porque as linhas de relocação e RELRO só aparecem quando a biblioteca as tem. |
| 4 dez. 2026 | Consolidação pré-AET-008 | macOS 27.0 ARM64, NDK r28c | Fixtures regeneradas e verificadas. 85 testes convencionais, incluindo os casos M00. [Evidências](consolidacao-pre-aet-008.md) |
| 4 dez. 2026 | `a07084f` · AET-008 | macOS 27.0 ARM64, NDK r28c | Seis hashes M00 reconferidos no build. Todos os casos históricos preservados. Native Probe do APK retornou 42 nos dois ambientes. [Consolidação da entrega](../../tasks/008-importacao-elf.md) |
| 4 dez. 2026 | `fd02c46` · AET-009 | macOS 27.0 ARM64, NDK r28c | Fixtures reconstruídas e verificadas. Os 42 casos diferenciais anteriores conservaram hashes e classificações, inclusive o Native Probe no APK. [Resultados](../../tasks/009-abi-arm64.md) |
| 4 dez. 2026 | `8074bf7` · AET-010 | macOS 27.0 (26A428) ARM64 | Build limpo, hashes M00 verificados, 95/95 convencionais e 48/48 casos diferenciais com a classificação esperada. [Evidências](../../tasks/010-toolchain-e-regressao.md) |
| 4 dez. 2026 | `ac7d458` · AET-011/012 | macOS 27.0 (26A428) ARM64, NDK r28c | 98/98 convencionais, também em checkout limpo, e 53/53 classificações diferenciais esperadas. Os 48 casos anteriores conservaram hashes, resultados, regiões e estado de liberação. [Convencionais](../../tests/differential/resultados/aet-012-correctness.json) · [Diferenciais](../../tests/differential/resultados/aet-012-android15-16k.json) |
| 4 dez. 2026 | AET-015/016 · `4d405a0` | macOS 27.0 ARM64, Android API 35 de 16 KiB | 123/123 testes convencionais, 62/62 casos diferenciais com classificação esperada e 11/11 políticas de segurança. Os 61 casos históricos preservaram hashes de entrada, resultados, proteções observadas e liberação. [Resultados](../../tests/differential/resultados/aet-016-android15-16k.json) |
| 4 dez. 2026 | Contratos M02 · `4ec817f` | macOS ARM64, Android API 35 de 16 KiB | 124/124 testes convencionais, 67/67 casos com classificação esperada e 11/11 políticas de segurança. Os 62 casos anteriores preservaram hashes, resultados, proteções e estados de liberação. [Diferencial](../../tests/differential/resultados/m02-contratos-android15-16k.json) |
| 4 dez. 2026 | M03 · fronteira do heap ART | macOS 27.0 ARM64, Android API 35 de 16 KiB | `tests/verify.sh --android` passou, com 131/131 testes convencionais, 72/72 classificações esperadas e 11/11 políticas de segurança. Os 71 casos do M02 preservaram resultados, hashes estáveis, proteções e liberação. O digest dependente de ASLR e os tempos de `entry_bionic` variam entre execuções. [Diferencial](../../tests/differential/resultados/m03-native-android15-16k.json) |
| 6 dez. 2026 | AET-023 · ProcFS de memória e bitmap do LOS | macOS 27.0 (26A428) ARM64, Android API 35 de 16 KiB | `tests/verify.sh --android` passou, com 132/132 testes convencionais, 72/72 classificações esperadas e 11/11 políticas de segurança. Os indicadores diferenciais seguiram em 61/72 equivalentes e 51/55 no recorte suportado. [Evidência](../../tasks/evidencias/023-bitmap-consumidores.txt) |
| 6 dez. 2026 | AET-023 · APEX com o 0004, `madvise` por região e fixture de barreiras | macOS 27.0 (26A428) ARM64, Android API 35 de 16 KiB | `tests/verify.sh --android` passou, com 133/133 testes convencionais, 30/30 testes da receita Colab, 72/72 classificações esperadas e 11/11 políticas de segurança. Os indicadores diferenciais seguiram em 61/72 equivalentes e 51/55 no recorte suportado. [Evidência](../../tasks/evidencias/023-apex-0004.txt) |
| 6 dez. 2026 | AET-103 · `aet-093-map-jit-experimental` | macOS 27.0 ARM64, Android 15 API 35/16 KiB em AVD | Após colocar o benchmark atrás da feature opt-in, `tests/verify.sh --android` passou: 131/131 convencionais e 72/72 classificações diferenciais coincidentes com o esperado (61 equivalentes, 10 conhecidas, 1 divergência registrada). [Relatório e amostras AET-103](../../tasks/103-publicacao-codigo-arm64.md) |
| 10 dez. 2026 | Armazém de artefatos e probe-apk | macOS 27.0 (26A428) ARM64 | 157 testes convencionais e os cinco casos novos de [check_artifacts.py](../../tests/support/check_artifacts.py). A saída ordenada difere da anterior só por esses casos. O probe-apk reproduziu `f919a1b7…` com umask 022 e 077. Evidências `run-20261210-161935.u4Vf5WUC` e `run-20261210-162012.u6X0ckCU` |
| 10 dez. 2026 | Montagem local dos três APEX de papel | macOS 27.0 (26A428) ARM64 | Mesma saída ordenada de `run-20261210-161935.u4Vf5WUC`: 157 testes convencionais e os cinco casos do armazém de artefatos. Evidência `run-20261210-163539.SkmP2e8W` |
| 10 dez. 2026 | Projeção verificada dos APEX de papel | macOS 27.0 (26A428) ARM64 | 158 testes convencionais e os cinco casos do armazém de artefatos. A saída ordenada difere da anterior só pelo teste unitário novo dos nós de imagem de sistema. Evidência `run-20261210-203509.JSF5OwVR` |
| 10 dez. 2026 | PackageManager com o perfil AOSP | macOS 27.0 (26A428) ARM64 | 159 testes convencionais e os cinco casos do armazém de artefatos. A saída ordenada difere da anterior só pelo teste unitário novo da listagem de imagens. Evidência `run-20261210-204806.gDdxgrQS` |
| 10 dez. 2026 | Configurações do PackageManager | macOS 27.0 (26A428) ARM64 | 188 testes convencionais e os cinco casos do armazém de artefatos. São quatro testes unitários a mais que na entrega do [`installd`](../../tasks/evidencias/121-installd-rust.tsv): dois dos arquivos do PackageManager, um do rótulo de criação e um dos avisos de morte do Binder. Evidência `run-20261210-215953.kKYCTq4c` |
| 11 dez. 2026 | `lmkd` da sessão em Rust | macOS 27.0 (26A428) ARM64 | 214 testes convencionais e os cinco casos do armazém de artefatos. São 26 testes unitários a mais que na entrega anterior: o [`lmkd`](../../tasks/122-lmkd-rust.md), as primitivas do macOS que ele usa, os membros da sessão e a leitura de propriedades. Um teste antigo das configurações do PackageManager passou a rodar em processo isolado, porque o `fork` de outro teste podia manter a trava do armazém. Os critérios dele não mudaram. Evidência `run-20261211-084250.63cjqsez` |
| 11 dez. 2026 | Grupo e cpuset de outras threads | macOS 27.0 (26A428) ARM64 | 216 testes convencionais e os cinco casos do armazém de artefatos. São dois testes unitários a mais que na entrega do `lmkd`: um da mudança de política de outra thread e um do pedido de política de disco. Evidência `run-20261211-090131.G0C8zTMQ` |
| 11 dez. 2026 | HAL de bateria da sessão em Rust | macOS 27.0 (26A428) ARM64 | 227 testes convencionais e os cinco casos do armazém de artefatos. São 11 testes unitários a mais que na entrega anterior: sete do [HAL](../../tasks/124-hal-bateria-rust.md), três da leitura de energia do Mac e um da leitura de objetos Binder. Evidência `run-20261211-092848.pUp3RPGE` |
| 11 dez. 2026 | SettingsProvider, Shell e DeviceConfig da AET-030 | macOS 27.0 (26A428) ARM64 | `tests/verify.sh` confirmou os seis hashes M00, a checagem de formato, Clippy, 231 testes convencionais, 30 testes da receita Colab e cinco casos do armazém de artefatos. O teste da prioridade da thread passou em subprocesso isolado mantendo a exigência de queda efetiva. Evidência `run-20261211-123850.3IvDq1en`. |
| 11 dez. 2026 | HintManager headless da AET-030 | macOS 27.0 (26A428) ARM64 e Android 15 API 35 de 16 KiB | `tests/verify.sh --android` confirmou 231 testes convencionais, 30 da receita, cinco do armazém, 75 classificações diferenciais, a sonda de ponteiros de thread e o relógio ART. Evidência `run-20261211-125312.4ggePHmX`. |
| 11 dez. 2026 | VibratorManager headless da AET-030 | macOS 27.0 (26A428) ARM64 e Android 15 API 35 de 16 KiB | `tests/verify.sh --android` confirmou 231 testes convencionais, 30 da receita, cinco do armazém, 75 classificações diferenciais, a sonda de ponteiros de thread e o relógio ART. Evidência `run-20261211-130049.vfqWlvrO`. |
| 11 dez. 2026 | Admissão do JNI de alarmes e negativa de despertar da AET-030 | macOS 27.0 (26A428) ARM64 e Android 15 API 35 de 16 KiB | `tests/verify.sh --android` confirmou 231 testes convencionais, 30 da receita, cinco do armazém, 75 classificações diferenciais, a sonda de ponteiros de thread e o relógio ART. A prova adicional confirmou a negativa de despertar nos dois ambientes. Evidências `run-20261211-130613.l0oBXJlU` e `run-20261211-130511.mhZx2l1n`. |
| 11 dez. 2026 | SystemClockTime e chegada ao InputManager da AET-030 | macOS 27.0 (26A428) ARM64 e Android 15 API 35 de 16 KiB | `tests/verify.sh --android` confirmou 231 testes convencionais, 30 da receita, cinco do armazém, 75 classificações diferenciais, a sonda de ponteiros de thread e o relógio ART. Evidência `run-20261211-131003.9oep7Qyj`. |
