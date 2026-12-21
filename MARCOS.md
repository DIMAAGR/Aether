# Marcos do Aether

<!-- Gerado por tasks/marcos.sh a partir do roadmap e do quadro de tarefas. Não edite à mão. -->

O percentual de um marco é a fração das tarefas listadas para ele no [roadmap](docs/roadmap/roadmap.md#provas-incrementais) que estão concluídas ou encerradas no [quadro](tasks/README.md). Tarefas condicionais contam como as demais. O marco atual é o primeiro que ainda tem tarefas abertas.

**Marco atual: Pós-M06 · Segunda campanha** — 7% (2 de 29 tarefas)

Desenvolvimento do marco atual: 222 de 407 subtarefas marcadas (55%). Uma tarefa só conta como concluída depois da validação em lote e do aceite dos critérios, por isso os dois números diferem.

| Marco | Progresso | Concluídas |
| --- | --- | --- |
| M00 · Native Execution | `████████████████████` 100% | 4 de 4 |
| M01 · Native Compatibility | `████████████████████` 100% | 6 de 6 |
| M02 · System Compatibility | `████████████████████` 100% | 6 de 6 |
| M03 · Managed Runtime | `████████████████████` 100% | 3 de 3 |
| M04 · JNI Integration | `████████████████████` 100% | 1 de 1 |
| M05 · Android Application Lifecycle | `████████████████████` 100% | 12 de 12 |
| M06 · Graphical Application | `████████████████████` 100% | 5 de 5 |
| **Pós-M06 · Segunda campanha** ← atual | `█░░░░░░░░░░░░░░░░░░░` 7% | 2 de 29 |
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

## M06 · Graphical Application · 100%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-032](tasks/032-superficie-2d-macos.md) · Apresentar uma superfície 2D em janela no Mac | Concluída · 6/6 critérios | — |
| [AET-036](tasks/036-buffers-compartilhados.md) · Validar buffers e sincronização entre processos | Concluída · 2/2 critérios | — |
| [AET-033](tasks/033-entrada-e-foco.md) · Entregar clique, foco e fechamento à Activity | Concluída · 5/5 critérios | — |
| [AET-069](tasks/069-fixture-visual-probe.md) · Preparar os APKs Android nativos do Visual Probe | Concluída · 6/6 critérios | — |
| [AET-039](tasks/039-identidade-e-isolamento-ipc.md) · Validar identidade e isolamento entre duas sessões | Concluída · 6/6 critérios | — |

## Pós-M06 · Segunda campanha · 7%

Subtarefas marcadas: 222 de 407 (55%).

[Plano de consolidação](docs/research/consolidacao-pos-m06.md) · [Medição](tasks/043-bench-sessao.md), [coordenação](tasks/116-coordenacao-otimizacoes.md) e [auditoria de abertura](tasks/132-caminho-run.md) orientam a campanha. AET-133 fixa a referência. AET-134 a AET-147 são obrigatórias aqui. [Cache](tasks/044-ativacao-e-cache.md) e [substituições](tasks/129-substituicoes-apos-m06.md) dependem de evidência. Ampliar os apps da [AET-118](tasks/118-android-native-stabilization.md) após a otimização.

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-119](tasks/119-substituicao-seletiva-componentes.md) · Estabelecer a autoridade nativa de janelas em Rust | Em andamento. Autoridade parcial. Consolidação após M06 · 6/16 subtarefas | [AET-043](tasks/043-bench-sessao.md), [AET-116](tasks/116-coordenacao-otimizacoes.md), [AET-118](tasks/118-android-native-stabilization.md), [AET-142](tasks/142-janelas.md), [AET-143](tasks/143-quadros.md), [AET-145](tasks/145-transporte.md) |
| [AET-125](tasks/125-qgk-servicos-sob-demanda.md) · Aplicar o QGK ao ambiente, serviços e recursos | Em andamento. [Revisão por dono e consumidor](tasks/125-qgk-servicos-sob-demanda.md#auditoria-por-nível) · 3/35 subtarefas | [AET-043](tasks/043-bench-sessao.md), [AET-116](tasks/116-coordenacao-otimizacoes.md), [AET-118](tasks/118-android-native-stabilization.md), [AET-134](tasks/134-prontidao.md), [AET-136](tasks/136-workers.md), [AET-138](tasks/138-wal.md), [AET-144](tasks/144-compartilhamento.md) |
| [AET-130](tasks/130-consolidacao-qgk.md) · Consolidar Core e M00–M06 conforme QGK | Em andamento. Primeira campanha encerrada. Segunda em andamento antes de M07 · 2/15 subtarefas | [AET-043](tasks/043-bench-sessao.md), [AET-116](tasks/116-coordenacao-otimizacoes.md), [AET-044](tasks/044-ativacao-e-cache.md), [AET-129](tasks/129-substituicoes-apos-m06.md), [AET-118](tasks/118-android-native-stabilization.md), [AET-119](tasks/119-substituicao-seletiva-componentes.md), [AET-125](tasks/125-qgk-servicos-sob-demanda.md), [AET-132](tasks/132-caminho-run.md), [AET-146](tasks/146-escala.md), [AET-147](tasks/147-painel.md) |
| [AET-132](tasks/132-caminho-run.md) · Separar a abertura pública do laboratório e medir o custo por etapa | Em andamento · 3/9 subtarefas | [AET-135](tasks/135-cliente.md), [AET-141](tasks/141-reuso.md) |
| [AET-133](tasks/133-correlacao-counter.md) · Correlacionar o Counter instalado, dois gestos e apresentação | Concluída · 5/5 subtarefas | — |
| [AET-134](tasks/134-prontidao.md) · Separar lançamento e boot global | Em andamento · 3/9 subtarefas | [AET-138](tasks/138-wal.md), [AET-139](tasks/139-chaves.md), [AET-140](tasks/140-servicos.md) |
| [AET-135](tasks/135-cliente.md) · Retirar o ART auxiliar do lançamento | Em andamento · 4/9 subtarefas | — |
| [AET-136](tasks/136-workers.md) · Reduzir workers por consumidor | Em andamento · 2/8 subtarefas | — |
| [AET-137](tasks/137-gestos.md) · Localizar a latência do Counter | Em andamento · 5/8 subtarefas | — |
| [AET-138](tasks/138-wal.md) · Conceder WAL privado com revogação | Em andamento · 3/7 subtarefas | — |
| [AET-139](tasks/139-chaves.md) · Validar autorização e prontidão protegida | Em andamento · 2/8 subtarefas | — |
| [AET-140](tasks/140-servicos.md) · Extrair serviços e subgates do SystemServer | Em andamento · 3/8 subtarefas | — |
| [AET-141](tasks/141-reuso.md) · Eliminar consultas e cargas repetidas | Em andamento · 4/8 subtarefas | — |
| [AET-142](tasks/142-janelas.md) · Reduzir latência de entrada e geometria | Em andamento · 2/6 subtarefas | [AET-137](tasks/137-gestos.md) |
| [AET-143](tasks/143-quadros.md) · Controlar filas, sincronização e repouso | Em andamento · 11/11 subtarefas | [AET-137](tasks/137-gestos.md) |
| [AET-144](tasks/144-compartilhamento.md) · Separar infraestrutura comum de estado privado | Em investigação · 2/6 subtarefas | [AET-136](tasks/136-workers.md) |
| [AET-145](tasks/145-transporte.md) · Comparar transporte e apresentação de buffers | Em investigação · 3/7 subtarefas | [AET-137](tasks/137-gestos.md), [AET-143](tasks/143-quadros.md) |
| [AET-146](tasks/146-escala.md) · Medir escala, responsividade e pressão de memória | Em investigação · 1/7 subtarefas | [AET-144](tasks/144-compartilhamento.md), [AET-145](tasks/145-transporte.md) |
| [AET-147](tasks/147-painel.md) · Integrar evidências do Pós-M06 ao painel e à CLI | Em andamento · 2/4 subtarefas | [AET-146](tasks/146-escala.md) |
| [AET-148](tasks/148-sessao-rust.md) · Migrar a sessão para Rust | Em andamento · 36/36 subtarefas | [AET-135](tasks/135-cliente.md) |
| [AET-150](tasks/150-camada-linux.md) · Reduzir o custo da camada Linux no caminho do ART | Em andamento. Build 44 concluído · 7/7 subtarefas | [AET-134](tasks/134-prontidao.md), [AET-144](tasks/144-compartilhamento.md) |
| [AET-151](tasks/151-leitura-antecipada-classpath.md) · Ler antecipadamente o classpath do ART | Encerrada sem ganho (hipótese refutada) · 5/7 subtarefas | — |
| [AET-152](tasks/152-latencia-de-interacao.md) · Latência de interação: cliques e digitação | Pausada pelo mantenedor depois do build 49 (C11 adotado). Restante na AET-155 · 7/9 subtarefas | [AET-137](tasks/137-gestos.md), [AET-143](tasks/143-quadros.md) |
| [AET-156](tasks/156-binder-jni-canonico.md) · Uma implementação canônica de JNI do framework por processo | Build 52: SystemServer canônico (`startReg` original e `libandroid_servers` religado sem as 48 cópias). Oráculo de dono único com saída 0 em todos os papéis. `host` 8/8 em 3 baterias e M06 com janela 16/16, sob a varredura fatal do ADR 084. A/B contra o build 50: −252 ms em `InitBeforeStartServices` e −15 MiB no app, mas uma regressão aberta de cerca de +380 ms depois do desbloqueio. Pendentes: I4–I6 · 10/20 subtarefas | [AET-153](tasks/153-mediaplayer-system-server.md), [AET-148](tasks/148-sessao-rust.md) |
| [AET-157](tasks/157-qualidade-arquitetural.md) · Qualidade arquitetural idiomática em Rust sobre o QGK | Fase 1: linha de base, oportunidades Q1–Q6, matriz de integração ao QGK. Build 54: encerramento ordenado (E1, E3, E5; E2, E4, E6 parciais), Gate OUT → drenagem em 223–435 ms. `host` 3/8 pela categoria `exceção não capturada` do ADR 084, tratada na AET-168. Precedência do QGK no ADR 083 e princípios subordinados no ADR 082 · 9/25 subtarefas | [AET-156](tasks/156-binder-jni-canonico.md), [AET-148](tasks/148-sessao-rust.md), [AET-125](tasks/125-qgk-servicos-sob-demanda.md) |
| [AET-168](tasks/168-auditoria-servicos-system-server.md) · Auditoria arquitetural dos serviços do SystemServer | Fase 1 aberta em 19/12. A varredura do ADR 084 no build 54 mostrou sete threads do SystemServer mortas por exceção não capturada em todo caso com SystemServer, presentes desde antes do build 52. Classificação por serviço, custos e ativação sob demanda pelo QGK. Build 55: SystemServer ocioso a cerca de 2% de um núcleo e 160 wakeups/s. 45% vem do `libstatssocket` repetindo atoms a cada 5 ms sem `statsd`, e 25% da sondagem do tethering · 0/7 subtarefas | [AET-157](tasks/157-qualidade-arquitetural.md), [AET-156](tasks/156-binder-jni-canonico.md), [AET-153](tasks/153-mediaplayer-system-server.md) |
| [AET-169](tasks/169-quickcore-autoridade.md) · QuickCore como autoridade fundamental do ambiente hospedado | Etapa C (implementação integral em lote) no branch `quickcore/aet-169`, depois das etapas A e B (ADR 085 e complemento). Tarefa coordenadora, com três regimes (Híbrido, SystemServer, QuickCore) e execução em lote nas etapas A–G. 66/86 subtarefas de [implementação e validação](tasks/evidencias/169/cobertura-c.md). CLI dos três regimes no [build 94](tasks/evidencias/043/cli.md), com --bench, --no-evidence e leitura pública de DeviceConfig. [Calculator 5/5 controles dirigidos](tasks/evidencias/169/vinculo-g12.md), incluindo resize, menu, Settings, About e conversor; [benchmark dirigido válido](tasks/evidencias/169/prioridade-thread.md) no build92. [Causa do encerramento no clique](tasks/evidencias/169/janelas-g12.md) identificada e consulta de áudio implementada sem reprodução. [Estratégia de velocidade](tasks/evidencias/169/operacoes-g10.md) e [transporte local](tasks/evidencias/169/transporte-g3.md) no build 74. [Observadores e consulta de IME](tasks/evidencias/169/operacoes-g10.md) no 75. Toque, resize e medição integrada em D. Na etapa C, já entraram os codecs e as autoridades de atividades, das fachadas, de display, de janelas, do despachante de entrada e da sessão de janelas (G9.9, G10.1), validados só com testes unitários. G10.3 com 92 nomes, 43 relações revisadas por operação e vínculo sem consulta ao serial do host. [G12.1](tasks/evidencias/169/settings-g12.md) implementada no broker, com política simulada nos testes. G12.3 deriva ProviderInfo da imagem. [G12.5](tasks/evidencias/169/janelas-g12.md) tem roteamento no compositor, publicação remota e aviso de desenho no modelo. Supervisor conectado à CLI. [G6.7 e G12.2](tasks/evidencias/169/pacotes-g6.md) compostos para o APK temporário admitido. Exercício em D. Faltam G9.8, G10.2–G11, composição G12 e etapas D–G. A0 e A8 aguardam a bateria D. Destino de cada responsabilidade do SystemServer: Aether, hospedeiro, sob demanda pelo QGK ou omissão por contrato. Dono único por estado e SystemServer original como referência diferencial. Insumos: `closure.tsv` da AET-116/125 e medições da AET-168 · 66/86 subtarefas | [AET-168](tasks/168-auditoria-servicos-system-server.md), [AET-119](tasks/119-substituicao-seletiva-componentes.md), [AET-125](tasks/125-qgk-servicos-sob-demanda.md), [AET-130](tasks/130-consolidacao-qgk.md) |
| [AET-170](tasks/170-configuracao-de-compatibilidade.md) · Configuração de compatibilidade da plataforma na imagem da sessão | Em andamento. XML do sistema e do ART publicados. Passo 3 implementado, com controles locais de preview, Layout, Input e Counter. Passo 4a observado a 1080×2400. Primeiro recorte do passo 6 com sessão interrompida por tela bloqueada. Faltam tethering, confirmação dos IDs, demais workers, controle de API bloqueada, validação nas duas escalas e nova captura do Counter · 13/19 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-171](tasks/171-volume-apos-reinicio.md) · Instalações que sobrevivem à renumeração do volume do host | Em andamento desde 19/12, encontrada pela AET-169. Depois de uma reinicialização, o APFS deu outro `st_dev` ao volume, e o registro do lançador e o cabeçalho do armazém de integridade, que gravam esse número, passaram a recusar todo app instalado. Os dois passam a vincular pelo inode, com a exigência de mesmo sistema de arquivos do diretório pai. O formato não muda, e as instalações voltam a abrir sem migração. Em 19/12, Counter e calculadora voltaram a abrir (exit 0). O passo 3 foi reaberto em 21/12, porque as sessões têm exceções não capturadas (ADR 084). Faltam uma sessão aprovada e a M00 no encerramento do lote. · 3/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |

## M07 · Flutter Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-050](tasks/050-flutter-apk-release.md) · Executar o primeiro APK Flutter próprio em release | Condicional | [AET-130](tasks/130-consolidacao-qgk.md), [AET-118](tasks/118-android-native-stabilization.md) |

## M08 · Real Application Compatibility · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-045](tasks/045-expansao-apks-proprios.md) · Ampliar o conjunto de APKs de referência | Condicional | [AET-041](tasks/041-conformance-upstream.md) |
| [AET-062](tasks/062-admissao-apks-terceiros.md) · Validar a admissão de APKs de terceiros | Condicional. [Instalação inativa 7/7](tasks/evidencias/062/instalacao-persistente-c.md); [identidade AETP2/verify](tasks/evidencias/062/identidade-instalacao-c.md) em C | [AET-040](tasks/040-perfis-e-limites.md), [AET-045](tasks/045-expansao-apks-proprios.md), [AET-073](tasks/073-assinatura-apk.md), [AET-083](tasks/083-politica-de-modos.md) |
| [AET-070](tasks/070-compatibilidade-apps-reais.md) · Validar fluxos de aplicativos Android reais | Condicional | [AET-045](tasks/045-expansao-apks-proprios.md), [AET-050](tasks/050-flutter-apk-release.md), [AET-062](tasks/062-admissao-apks-terceiros.md) |

## M09 · Application Management · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-072](tasks/072-especificacao-aet.md) · Especificar o container AET v1 | Planejada | — |
| [AET-073](tasks/073-assinatura-apk.md) · Verificar a assinatura de um APK e extrair a identidade do signatário | Em andamento | — |
| [AET-074](tasks/074-instalacao-aet.md) · Instalar, listar e remover um APK próprio em container AET | Planejada | [AET-072](tasks/072-especificacao-aet.md), [AET-073](tasks/073-assinatura-apk.md) |
| [AET-075](tasks/075-atualizacao-aet.md) · Atualizar um app instalado de forma atômica | Planejada | [AET-074](tasks/074-instalacao-aet.md) |
| [AET-082](tasks/082-ambientes-de-execucao.md) · Compor ambientes descartáveis, reutilizáveis e persistentes | Planejada | — |
| [AET-083](tasks/083-politica-de-modos.md) · Definir a política de autorização por modo de uso | Planejada | [AET-073](tasks/073-assinatura-apk.md) |
| [AET-076](tasks/076-execucao-instalada.md) · Executar um app instalado a partir do container | Planejada | [AET-074](tasks/074-instalacao-aet.md), [AET-082](tasks/082-ambientes-de-execucao.md), [AET-083](tasks/083-politica-de-modos.md) |
| [AET-077](tasks/077-tipos-e-instalador-macos.md) · Associar .apk e .aet ao Aether no macOS e confirmar instalações | Planejada | [AET-072](tasks/072-especificacao-aet.md), [AET-073](tasks/073-assinatura-apk.md), [AET-074](tasks/074-instalacao-aet.md) |
| [AET-078](tasks/078-abertura-aet.md) · Executar um .aet por duplo clique | Planejada | [AET-076](tasks/076-execucao-instalada.md), [AET-077](tasks/077-tipos-e-instalador-macos.md) |
| [AET-079](tasks/079-launcher-macos.md) · Gerar um launcher .app opcional para um app instalado | Planejada | [AET-078](tasks/078-abertura-aet.md) |
| [AET-080](tasks/080-exportacao-importacao-aet.md) · Exportar e importar um container AET | Planejada | [AET-074](tasks/074-instalacao-aet.md) |

## M10 · Developer Workflow · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-084](tasks/084-inventario-adb-flutter.md) · Inventariar o protocolo ADB e os comandos usados pelo flutter run | Planejada | — |
| [AET-046](tasks/046-logs-reset-e-estados.md) · Expor logs, reset e estado da sessão pela CLI | Planejada | — |
| [AET-047](tasks/047-descoberta-adb.md) · Provar descoberta ADB e autorização | Condicional | [AET-046](tasks/046-logs-reset-e-estados.md), [AET-083](tasks/083-politica-de-modos.md), [AET-084](tasks/084-inventario-adb-flutter.md) |
| [AET-085](tasks/085-comandos-de-shell.md) · Atender aos comandos de shell exigidos pelas ferramentas | Condicional | [AET-084](tasks/084-inventario-adb-flutter.md), [AET-047](tasks/047-descoberta-adb.md) |
| [AET-048](tasks/048-instalacao-adb.md) · Instalar e iniciar a fixture por ADB | Condicional | [AET-047](tasks/047-descoberta-adb.md), [AET-082](tasks/082-ambientes-de-execucao.md), [AET-085](tasks/085-comandos-de-shell.md) |
| [AET-049](tasks/049-logcat-e-portas.md) · Provar Logcat e encaminhamento com autorização | Condicional | [AET-048](tasks/048-instalacao-adb.md) |
| [AET-086](tasks/086-deploy-incremental.md) · Reaproveitar validação e extração em implantações repetidas | Condicional | [AET-048](tasks/048-instalacao-adb.md), [AET-075](tasks/075-atualizacao-aet.md), [AET-071](tasks/071-reuso-analise-apk.md) |
| [AET-051](tasks/051-flutter-debug.md) · Provar Flutter Tools, hot reload e DevTools | Condicional | [AET-049](tasks/049-logcat-e-portas.md), [AET-050](tasks/050-flutter-apk-release.md), [AET-026](tasks/026-jit-memoria-executavel.md) |
| [AET-087](tasks/087-ides.md) · Validar o fluxo Flutter no VS Code e no Android Studio | Condicional | [AET-051](tasks/051-flutter-debug.md) |
| [AET-054](tasks/054-perfis-e-automacao.md) · Provar perfis de dispositivo e automação headless | Condicional | [AET-046](tasks/046-logs-reset-e-estados.md) |
| [AET-089](tasks/089-testes-flutter-e-ci.md) · Executar testes Flutter e o Aether em CI | Condicional | [AET-051](tasks/051-flutter-debug.md), [AET-054](tasks/054-perfis-e-automacao.md) |
| [AET-088](tasks/088-bench-ciclo-dev.md) · Medir o ciclo de desenvolvimento contra o Android Emulator | Condicional | [AET-051](tasks/051-flutter-debug.md), [AET-043](tasks/043-bench-sessao.md) |
