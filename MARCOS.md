# Marcos do Aether

<!-- Gerado por tasks/marcos.sh a partir do roadmap e do quadro de tarefas. Não edite à mão. -->

O percentual de um marco é a fração das tarefas listadas para ele no [roadmap](docs/roadmap/roadmap.md#provas-incrementais) que estão concluídas no [quadro](tasks/README.md). Tarefas condicionais contam como as demais. O marco atual é o primeiro que ainda tem tarefas abertas.

**Marco atual: M06 · Graphical Application** — 0% (0 de 5 tarefas)

| Marco | Progresso | Concluídas |
| --- | --- | --- |
| M00 · Native Execution | `████████████████████` 100% | 4 de 4 |
| M01 · Native Compatibility | `████████████████████` 100% | 6 de 6 |
| M02 · System Compatibility | `████████████████████` 100% | 6 de 6 |
| M03 · Managed Runtime | `████████████████████` 100% | 3 de 3 |
| M04 · JNI Integration | `████████████████████` 100% | 1 de 1 |
| M05 · Android Application Lifecycle | `████████████████████` 100% | 12 de 12 |
| **M06 · Graphical Application** ← atual | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 5 |
| Pós-M06 · Segunda campanha | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 3 |
| M07 · Flutter Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 1 |
| M08 · Real Application Compatibility | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 3 |
| M09 · Application Management | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 11 |
| M10 · Developer Workflow | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 12 |

## M00 · Native Execution · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-002](tasks/002-execucao-elf-minima.md) · Carregar e chamar uma função ARM64 pela CLI | Concluída | — |
| [AET-003](tasks/003-validacao-cli.md) · Validar diagnósticos e contenção de falhas | Concluída | — |
| [AET-065](tasks/065-native-probe-42.md) · Executar o Native Probe com retorno 42 | Concluída | — |
| [AET-066](tasks/066-native-probe-apk.md) · Extrair e executar o Native Probe a partir de um APK | Concluída | — |

## M01 · Native Compatibility · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-006](tasks/006-segmentos-e-protecoes.md) · Validar dados, BSS e proteção de segmentos | Concluída | — |
| [AET-007](tasks/007-relocacao-e-relro.md) · Validar relocações relativas e RELRO | Concluída | — |
| [AET-008](tasks/008-importacao-elf.md) · Resolver a primeira importação ELF | Concluída | — |
| [AET-009](tasks/009-abi-arm64.md) · Exercitar a fronteira ABI Android e Darwin | Concluída | — |
| [AET-014](tasks/014-tls-e-registros.md) · Validar TLS e registradores do convidado | Concluída | — |
| [AET-068](tasks/068-ciclo-de-bibliotecas-elf.md) · Validar inicialização e finalização de bibliotecas ELF | Concluída | — |

## M02 · System Compatibility · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-012](tasks/012-bionic-e-linker.md) · Validar Bionic e linker na primeira fixture dinâmica | Concluída | — |
| [AET-015](tasks/015-contratos-linux-memoria.md) · Comparar contratos Linux de memória | Concluída | — |
| [AET-016](tasks/016-sincronizacao-e-identidade.md) · Comparar identidade de thread e sincronização | Concluída | — |
| [AET-017](tasks/017-sinais-e-contexto.md) · Validar sinais e retomada de contexto | Concluída | — |
| [AET-091](tasks/091-x18-e-shadow-call-stack.md) · Preservar x18 e ShadowCallStack do convidado | Concluída | — |
| [AET-067](tasks/067-system-probe-recursos.md) · Comparar recursos e ambiente com o System Probe | Concluída | — |

## M03 · Managed Runtime · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-022](tasks/022-artefatos-art.md) · Fixar os artefatos coerentes de ART e libcore | Concluída | — |
| [AET-023](tasks/023-dex-interpretado.md) · Executar uma classe DEX com ART interpretado | Concluída | — |
| [AET-024](tasks/024-alternativas-art.md) · Comparar uma rota alternativa para ART ou DEX | Concluída | — |

## M04 · JNI Integration · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-025](tasks/025-jni-minimo.md) · Provar a primeira chamada JNI | Concluída | — |

## M05 · Android Application Lifecycle · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-020](tasks/020-inventario-apk.md) · Inspecionar manifesto, DEX e ABIs de um APK | Concluída | — |
| [AET-027](tasks/027-fixture-activity.md) · Preparar o primeiro APK de Activity | Concluída | — |
| [AET-028](tasks/028-inventario-framework.md) · Rastrear os contratos do primeiro APK | Concluída | — |
| [AET-029](tasks/029-binder-transacao.md) · Validar a primeira transação de serviço | Concluída | — |
| [AET-030](tasks/030-inicializacao-sessao.md) · Compor uma sessão Android mínima | Concluída | — |
| [AET-121](tasks/121-installd-rust.md) · Oferecer o `installd` da sessão em Rust | Concluída | — |
| [AET-122](tasks/122-lmkd-rust.md) · Oferecer o `lmkd` da sessão em Rust | Concluída | — |
| [AET-124](tasks/124-hal-bateria-rust.md) · Oferecer o HAL de bateria da sessão em Rust | Concluída | — |
| [AET-126](tasks/126-vold-rust.md) · IVold do ambiente em Rust | Concluída | — |
| [AET-127](tasks/127-netd-rust.md) · Registro INetd do ambiente em Rust | Concluída | — |
| [AET-128](tasks/128-keystore-locksettings.md) · Custódia de LockSettings | Concluída | — |
| [AET-031](tasks/031-activity-headless.md) · Conferir o ciclo de vida da Activity sem janela | Concluída | — |

## M06 · Graphical Application · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-032](tasks/032-superficie-2d-macos.md) · Apresentar uma superfície 2D em janela no Mac | Em andamento | [AET-069.1](tasks/069-fixture-visual-probe.md#preparação), [AET-036](tasks/036-buffers-compartilhados.md) |
| [AET-036](tasks/036-buffers-compartilhados.md) · Validar buffers e sincronização entre processos | Em andamento | [AET-069.1](tasks/069-fixture-visual-probe.md#preparação) |
| [AET-033](tasks/033-entrada-e-foco.md) · Entregar clique, foco e fechamento à Activity | Planejada | [AET-032](tasks/032-superficie-2d-macos.md) |
| [AET-069](tasks/069-fixture-visual-probe.md) · Preparar os APKs Android nativos do Visual Probe | Em andamento. Preparação em verificação. Hospedagem pendente | [AET-032](tasks/032-superficie-2d-macos.md), [AET-033](tasks/033-entrada-e-foco.md) |
| [AET-039](tasks/039-identidade-e-isolamento-ipc.md) · Validar identidade e isolamento entre duas sessões | Em andamento | [AET-032](tasks/032-superficie-2d-macos.md), [AET-033](tasks/033-entrada-e-foco.md) |

## Pós-M06 · Segunda campanha · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-043](tasks/043-bench-sessao.md) · Medir startup, memória, CPU, IPC e frames | Segunda campanha pendente | M06 gráfico validado e controles M05 da AET-031. A medição headless existente permanece disponível. |
| [AET-116](tasks/116-coordenacao-otimizacoes.md) · Coordenar otimizações medidas nas trilhas existentes | Segunda campanha pendente | AET-043 gráfica e casos iniciais da AET-118. AET-071 e AET-095 a 102 conforme causa. |
| [AET-118](tasks/118-android-native-stabilization.md) · Validar e estabilizar aplicações Android nativas antes do Flutter | Segunda campanha pendente | M06 aprovado com AET-033, 039 e 069 para abrir os cenários. AET-130 integrada para o aceite final. Terceiros somente após AET-062. |
| [AET-119](tasks/119-substituicao-seletiva-componentes.md) · Estabelecer a autoridade nativa de janelas em Rust | Segunda campanha pendente | M06 integrado, controles da AET-031, AET-043 gráfica, mapa inicial da AET-116 e cenários da AET-118. |
| [AET-125](tasks/125-qgk-servicos-sob-demanda.md) · Aplicar o ciclo do QGK aos serviços da sessão | Segunda campanha pendente | M06 integrado, AET-043 gráfica, mapa inicial da AET-116 e casos da AET-118. |
| [AET-044](tasks/044-ativacao-e-cache.md) · Avaliar ativação sob demanda e cache | Condicional | AET-039, AET-043 gráfica e capacidades isoladas e validadas na AET-125. |
| [AET-129](tasks/129-substituicoes-apos-m06.md) · Avaliar outras substituições seletivas após M06 | Condicional | M06, AET-043, recortes da AET-125 e casos iniciais da AET-118. Exclui janelas da AET-119. |
| [AET-130](tasks/130-consolidacao-qgk.md) · Consolidação operacional do Core ao M06 | Segunda campanha pendente | M06, AET-043, 116, 119 e 125. Incluir decisões e resultados aplicáveis das AET-044 e 129. Usar os cenários iniciais da AET-118. |

[Plano de consolidação](docs/research/consolidacao-pos-m06.md) · AET-118 fornece os cenários iniciais e encerra a validação depois da integração.

## M07 · Flutter Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-050](tasks/050-flutter-apk-release.md) · Executar o primeiro APK Flutter próprio em release | Condicional | [AET-033](tasks/033-entrada-e-foco.md), [AET-130](tasks/130-consolidacao-qgk.md), [AET-118](tasks/118-android-native-stabilization.md) |

## M08 · Real Application Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-045](tasks/045-expansao-apks-proprios.md) · Ampliar o conjunto de APKs de referência | Condicional | [AET-033](tasks/033-entrada-e-foco.md), [AET-041](tasks/041-conformance-upstream.md) |
| [AET-062](tasks/062-admissao-apks-terceiros.md) · Validar a admissão de APKs de terceiros | Condicional | [AET-040](tasks/040-perfis-e-limites.md), [AET-045](tasks/045-expansao-apks-proprios.md), [AET-073](tasks/073-assinatura-apk.md), [AET-083](tasks/083-politica-de-modos.md) |
| [AET-070](tasks/070-compatibilidade-apps-reais.md) · Validar fluxos de aplicativos Android reais | Condicional | [AET-045](tasks/045-expansao-apks-proprios.md), [AET-050](tasks/050-flutter-apk-release.md), [AET-062](tasks/062-admissao-apks-terceiros.md) |

## M09 · Application Management · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-072](tasks/072-especificacao-aet.md) · Especificar o container AET v1 | Planejada | — |
| [AET-073](tasks/073-assinatura-apk.md) · Verificar a assinatura de um APK e extrair a identidade do signatário | Planejada | — |
| [AET-074](tasks/074-instalacao-aet.md) · Instalar, listar e remover um APK próprio em container AET | Planejada | [AET-072](tasks/072-especificacao-aet.md), [AET-073](tasks/073-assinatura-apk.md) |
| [AET-075](tasks/075-atualizacao-aet.md) · Atualizar um app instalado de forma atômica | Planejada | [AET-074](tasks/074-instalacao-aet.md) |
| [AET-082](tasks/082-ambientes-de-execucao.md) · Compor ambientes descartáveis, reutilizáveis e persistentes | Planejada | — |
| [AET-083](tasks/083-politica-de-modos.md) · Definir a política de autorização por modo de uso | Planejada | [AET-073](tasks/073-assinatura-apk.md) |
| [AET-076](tasks/076-execucao-instalada.md) · Executar um app instalado a partir do container | Planejada | [AET-074](tasks/074-instalacao-aet.md), [AET-082](tasks/082-ambientes-de-execucao.md), [AET-083](tasks/083-politica-de-modos.md) |
| [AET-077](tasks/077-tipos-e-instalador-macos.md) · Associar .apk e .aet ao Aether no macOS e confirmar instalações | Planejada | [AET-072](tasks/072-especificacao-aet.md), [AET-073](tasks/073-assinatura-apk.md), [AET-074](tasks/074-instalacao-aet.md) |
| [AET-078](tasks/078-abertura-aet.md) · Executar um .aet por duplo clique | Planejada | [AET-076](tasks/076-execucao-instalada.md), [AET-077](tasks/077-tipos-e-instalador-macos.md) |
| [AET-079](tasks/079-launcher-macos.md) · Gerar um launcher .app opcional para um app instalado | Planejada | [AET-078](tasks/078-abertura-aet.md), [AET-033](tasks/033-entrada-e-foco.md) |
| [AET-080](tasks/080-exportacao-importacao-aet.md) · Exportar e importar um container AET | Planejada | [AET-074](tasks/074-instalacao-aet.md) |

## M10 · Developer Workflow · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-084](tasks/084-inventario-adb-flutter.md) · Inventariar o protocolo ADB e os comandos usados pelo flutter run | Planejada | — |
| [AET-046](tasks/046-logs-reset-e-estados.md) · Expor logs, reset e estado da sessão pela CLI | Planejada | — |
| [AET-047](tasks/047-descoberta-adb.md) · Provar descoberta ADB e autorização | Condicional | [AET-039](tasks/039-identidade-e-isolamento-ipc.md), [AET-046](tasks/046-logs-reset-e-estados.md), [AET-083](tasks/083-politica-de-modos.md), [AET-084](tasks/084-inventario-adb-flutter.md) |
| [AET-085](tasks/085-comandos-de-shell.md) · Atender aos comandos de shell exigidos pelas ferramentas | Condicional | [AET-084](tasks/084-inventario-adb-flutter.md), [AET-047](tasks/047-descoberta-adb.md) |
| [AET-048](tasks/048-instalacao-adb.md) · Instalar e iniciar a fixture por ADB | Condicional | [AET-033](tasks/033-entrada-e-foco.md), [AET-047](tasks/047-descoberta-adb.md), [AET-082](tasks/082-ambientes-de-execucao.md), [AET-085](tasks/085-comandos-de-shell.md) |
| [AET-049](tasks/049-logcat-e-portas.md) · Provar Logcat e encaminhamento com autorização | Condicional | [AET-048](tasks/048-instalacao-adb.md), [AET-039](tasks/039-identidade-e-isolamento-ipc.md) |
| [AET-086](tasks/086-deploy-incremental.md) · Reaproveitar validação e extração em implantações repetidas | Condicional | [AET-048](tasks/048-instalacao-adb.md), [AET-075](tasks/075-atualizacao-aet.md), [AET-071](tasks/071-reuso-analise-apk.md) |
| [AET-051](tasks/051-flutter-debug.md) · Provar Flutter Tools, hot reload e DevTools | Condicional | [AET-049](tasks/049-logcat-e-portas.md), [AET-050](tasks/050-flutter-apk-release.md), [AET-026](tasks/026-jit-memoria-executavel.md) |
| [AET-087](tasks/087-ides.md) · Validar o fluxo Flutter no VS Code e no Android Studio | Condicional | [AET-051](tasks/051-flutter-debug.md) |
| [AET-054](tasks/054-perfis-e-automacao.md) · Provar perfis de dispositivo e automação headless | Condicional | [AET-046](tasks/046-logs-reset-e-estados.md) |
| [AET-089](tasks/089-testes-flutter-e-ci.md) · Executar testes Flutter e o Aether em CI | Condicional | [AET-051](tasks/051-flutter-debug.md), [AET-054](tasks/054-perfis-e-automacao.md) |
| [AET-088](tasks/088-bench-ciclo-dev.md) · Medir o ciclo de desenvolvimento contra o Android Emulator | Condicional | [AET-051](tasks/051-flutter-debug.md), [AET-043](tasks/043-bench-sessao.md) |
