# Marcos do Aether

<!-- Gerado por tasks/marcos.sh a partir do roadmap e do quadro de tarefas. Não edite à mão. -->

O percentual de um marco é a fração das tarefas listadas para ele no [roadmap](docs/roadmap/roadmap.md#provas-incrementais) que estão concluídas no [quadro](tasks/README.md). Tarefas condicionais contam como as demais. O marco atual é o primeiro que ainda tem tarefas abertas.

**Marco atual: M00 · Native Execution** — 75% (3 de 4 tarefas)

| Marco | Progresso | Concluídas |
| --- | --- | --- |
| **M00 · Native Execution** ← atual | `███████████████░░░░░` 75% | 3 de 4 |
| M01 · Native Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 6 |
| M02 · System Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 5 |
| M03 · Managed Runtime | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 3 |
| M04 · JNI Integration | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 1 |
| M05 · Android Application Lifecycle | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 4 |
| M06 · Graphical Application | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 3 |
| M07 · Flutter Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 1 |
| M08 · Real Application Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 3 |

## M00 · Native Execution · 75%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-002](tasks/002-execucao-elf-minima.md) · Carregar e chamar uma função ARM64 pela CLI | Concluída | — |
| [AET-003](tasks/003-validacao-cli.md) · Validar diagnósticos e contenção de falhas | Concluída | — |
| [AET-065](tasks/065-native-probe-42.md) · Executar o Native Probe com retorno 42 | Concluída | — |
| [AET-066](tasks/066-native-probe-apk.md) · Extrair e executar o Native Probe a partir de um APK | Planejada | [AET-020](tasks/020-inventario-apk.md) |

## M01 · Native Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-006](tasks/006-segmentos-e-protecoes.md) · Validar dados, BSS e proteção de segmentos | Planejada | — |
| [AET-007](tasks/007-relocacao-e-relro.md) · Validar relocações relativas e RELRO | Planejada | [AET-006](tasks/006-segmentos-e-protecoes.md) |
| [AET-008](tasks/008-importacao-elf.md) · Resolver a primeira importação ELF | Planejada | [AET-005](tasks/005-suite-diferencial.md), [AET-007](tasks/007-relocacao-e-relro.md) |
| [AET-009](tasks/009-abi-arm64.md) · Exercitar a fronteira ABI Android e Darwin | Planejada | [AET-008](tasks/008-importacao-elf.md) |
| [AET-014](tasks/014-tls-e-registros.md) · Validar TLS e registradores do convidado | Planejada | [AET-009](tasks/009-abi-arm64.md), [AET-012](tasks/012-bionic-e-linker.md) |
| [AET-068](tasks/068-ciclo-de-bibliotecas-elf.md) · Validar inicialização e finalização de bibliotecas ELF | Condicional | [AET-008](tasks/008-importacao-elf.md) |

## M02 · System Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-012](tasks/012-bionic-e-linker.md) · Validar Bionic e linker na primeira fixture dinâmica | Planejada | [AET-011](tasks/011-entrada-processo-elf.md) |
| [AET-015](tasks/015-contratos-linux-memoria.md) · Comparar contratos Linux de memória | Planejada | [AET-005](tasks/005-suite-diferencial.md), [AET-006](tasks/006-segmentos-e-protecoes.md), [AET-012](tasks/012-bionic-e-linker.md) |
| [AET-016](tasks/016-sincronizacao-e-identidade.md) · Comparar identidade de thread e sincronização | Planejada | [AET-014](tasks/014-tls-e-registros.md) |
| [AET-017](tasks/017-sinais-e-contexto.md) · Validar sinais e retomada de contexto | Planejada | [AET-014](tasks/014-tls-e-registros.md) |
| [AET-067](tasks/067-system-probe-recursos.md) · Comparar recursos e ambiente com o System Probe | Planejada | [AET-012](tasks/012-bionic-e-linker.md), [AET-015](tasks/015-contratos-linux-memoria.md), [AET-016](tasks/016-sincronizacao-e-identidade.md), [AET-017](tasks/017-sinais-e-contexto.md) |

## M03 · Managed Runtime · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-022](tasks/022-artefatos-art.md) · Fixar os artefatos coerentes de ART e libcore | Planejada | [AET-004](tasks/004-referencia-android-16k.md), [AET-012](tasks/012-bionic-e-linker.md) |
| [AET-023](tasks/023-dex-interpretado.md) · Executar uma classe DEX com ART interpretado | Planejada | [AET-014](tasks/014-tls-e-registros.md), [AET-015](tasks/015-contratos-linux-memoria.md), [AET-016](tasks/016-sincronizacao-e-identidade.md), [AET-017](tasks/017-sinais-e-contexto.md), [AET-018](tasks/018-dependencias-de-syscall.md), [AET-022](tasks/022-artefatos-art.md) |
| [AET-024](tasks/024-alternativas-art.md) · Comparar uma rota alternativa para ART ou DEX | Condicional | [AET-022](tasks/022-artefatos-art.md) |

## M04 · JNI Integration · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-025](tasks/025-jni-minimo.md) · Provar a primeira chamada JNI | Planejada | [AET-023](tasks/023-dex-interpretado.md), [AET-009](tasks/009-abi-arm64.md) |

## M05 · Android Application Lifecycle · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-020](tasks/020-inventario-apk.md) · Inspecionar manifesto, DEX e ABIs de um APK | Planejada | — |
| [AET-027](tasks/027-fixture-activity.md) · Preparar o primeiro APK de Activity | Planejada | [AET-020](tasks/020-inventario-apk.md) |
| [AET-029](tasks/029-binder-transacao.md) · Validar a primeira transação de serviço | Planejada | [AET-023](tasks/023-dex-interpretado.md), [AET-028](tasks/028-inventario-framework.md) |
| [AET-031](tasks/031-activity-headless.md) · Conferir o ciclo de vida da Activity sem janela | Planejada | [AET-030](tasks/030-inicializacao-sessao.md) |

## M06 · Graphical Application · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-032](tasks/032-superficie-2d-macos.md) · Apresentar uma superfície 2D em janela no Mac | Planejada | [AET-031](tasks/031-activity-headless.md), [AET-069](tasks/069-fixture-visual-probe.md) |
| [AET-033](tasks/033-entrada-e-foco.md) · Entregar clique, foco e fechamento à Activity | Planejada | [AET-032](tasks/032-superficie-2d-macos.md) |
| [AET-069](tasks/069-fixture-visual-probe.md) · Preparar o Visual Probe em Kotlin | Planejada | [AET-031](tasks/031-activity-headless.md) |

## M07 · Flutter Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-050](tasks/050-flutter-apk-release.md) · Executar o primeiro APK Flutter próprio em release | Condicional | [AET-025](tasks/025-jni-minimo.md), [AET-033](tasks/033-entrada-e-foco.md) |

## M08 · Real Application Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-045](tasks/045-expansao-apks-proprios.md) · Ampliar o conjunto de APKs de referência | Condicional | [AET-033](tasks/033-entrada-e-foco.md), [AET-041](tasks/041-conformance-upstream.md) |
| [AET-062](tasks/062-admissao-apks-terceiros.md) · Validar a admissão de APKs de terceiros | Condicional | [AET-020](tasks/020-inventario-apk.md), [AET-021](tasks/021-diagnostico-doctor.md), [AET-040](tasks/040-perfis-e-limites.md), [AET-045](tasks/045-expansao-apks-proprios.md) |
| [AET-070](tasks/070-compatibilidade-apps-reais.md) · Validar fluxos de aplicativos Android reais | Condicional | [AET-045](tasks/045-expansao-apks-proprios.md), [AET-050](tasks/050-flutter-apk-release.md), [AET-062](tasks/062-admissao-apks-terceiros.md) |
