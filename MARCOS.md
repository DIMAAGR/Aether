# Marcos do Aether

<!-- Gerado por tasks/marcos.sh a partir do roadmap e do quadro de tarefas. Não edite à mão. -->

O percentual de um marco é a fração das tarefas listadas para ele no [roadmap](docs/roadmap/roadmap.md#provas-incrementais) que estão concluídas ou encerradas no [quadro](tasks/README.md). Tarefas condicionais contam como as demais. O marco atual é o primeiro que ainda tem tarefas abertas.

**Marco atual: M07.5 · Ecossistema Google** — 0% (0 de 19 tarefas)

Desenvolvimento do marco atual: 86 de 197 subtarefas marcadas (44%). Uma tarefa só conta como concluída depois da validação em lote e do aceite dos critérios, por isso os dois números diferem.

| Marco | Progresso | Concluídas |
| --- | --- | --- |
| M00 · Native Execution | `████████████████████` 100% | 4 de 4 |
| M01 · Native Compatibility | `████████████████████` 100% | 6 de 6 |
| M02 · System Compatibility | `████████████████████` 100% | 6 de 6 |
| M03 · Managed Runtime | `████████████████████` 100% | 3 de 3 |
| M04 · JNI Integration | `████████████████████` 100% | 1 de 1 |
| M05 · Android Application Lifecycle | `████████████████████` 100% | 12 de 12 |
| M06 · Graphical Application | `████████████████████` 100% | 5 de 5 |
| M07 · Instalação e navegação local | `████████████████████` 100% | 34 de 34 |
| **M07.5 · Ecossistema Google** ← atual | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 19 |
| M08 · Áudio e reprodução | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 10 |
| M09 · Arquivos e documentos | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 10 |
| M10 · Edição e produtividade | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 10 |
| M11 · Conectividade e catálogos | `███░░░░░░░░░░░░░░░░░` 17% | 1 de 6 |
| M12 · Gráficos, vídeo e Flutter | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 6 |
| M13 · Captura e sensores | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 7 |
| M14 · Mapas e localização | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 5 |
| M15 · Comunicação e segundo plano | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 6 |
| M16 · Web e integração final | `░░░░░░░░░░░░░░░░░░░░` 0% | 0 de 6 |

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

## M07 · Instalação e navegação local · 100%

Subtarefas marcadas: 284 de 286 (99%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

O encerramento do M07 exige as tarefas e validações do marco e pelo menos [14 aplicativos distintos com Perfect no QuickCore](docs/roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-172](tasks/172-navegacao-local.md) · Navegação local e ciclo da sessão | Concluída. Em 23/12/2026 · 5/5 subtarefas | — |
| [AET-045](tasks/045-expansao-apks-proprios.md) · Ampliar o conjunto de APKs de referência | Concluída. Storage Probe comparada com o Android 15 · 2/2 subtarefas | — |
| [AET-062](tasks/062-admissao-apks-terceiros.md) · Validar a admissão de APKs de terceiros | Concluída. Em 23/12/2026 · 5/5 subtarefas | — |
| [AET-070](tasks/070-compatibilidade-apps-reais.md) · Validar fluxos de aplicativos Android reais | Concluída. Em 23/12/2026 · 3/3 subtarefas | — |
| [AET-118](tasks/118-android-native-stabilization.md) · Validar e estabilizar aplicações Android nativas antes do Flutter | Concluída. Em 23/12/2026 · 4/4 subtarefas | — |
| [AET-137](tasks/137-gestos.md) · Localizar a latência do Counter | Concluída. Em 23/12/2026 · 8/8 subtarefas | — |
| [AET-142](tasks/142-janelas.md) · Reduzir latência de entrada e geometria | Concluída. Em 23/12/2026 · 6/6 subtarefas | — |
| [AET-072](tasks/072-especificacao-aet.md) · Especificar o container AET v1 | Concluída. Em 23/12/2026 · 4/4 subtarefas | — |
| [AET-073](tasks/073-assinatura-apk.md) · Verificar a assinatura de um APK e extrair a identidade do signatário | Concluída. Em 23/12/2026 · 4/4 subtarefas | — |
| [AET-074](tasks/074-instalacao-aet.md) · Instalar, listar e remover um APK próprio em container AET | Concluída. Em 23/12/2026 · 5/5 subtarefas | — |
| [AET-082](tasks/082-ambientes-de-execucao.md) · Compor ambientes descartáveis, reutilizáveis e persistentes | Concluída. Em 22/12/2026 · 3/3 subtarefas | — |
| [AET-083](tasks/083-politica-de-modos.md) · Definir a política de autorização por modo de uso | Concluída. Em 22/12/2026 · 4/4 subtarefas | — |
| [AET-076](tasks/076-execucao-instalada.md) · Executar um app instalado a partir do container | Concluída. Em 22/12/2026 · 6/6 subtarefas | — |
| [AET-163](tasks/163-contrato-instalacoes.md) · Contrato administrativo de instalações | Concluída. Em 23/12/2026 · 4/4 subtarefas | — |
| [AET-078](tasks/078-abertura-aet.md) · Executar um .aet por duplo clique | Concluída. Em 22/12/2026 · 4/4 subtarefas | — |
| [AET-079](tasks/079-launcher-macos.md) · Gerar um launcher .app para um app instalado | Concluída. Em 23/12/2026 · 5/5 subtarefas | — |
| [AET-050](tasks/050-flutter-apk-release.md) · Executar o primeiro APK Flutter próprio em release | Concluída. Em 23/12/2026 · 2/2 subtarefas | — |
| [AET-043](tasks/043-bench-sessao.md) · Medir startup, memória, CPU, IPC e frames | Concluída. Em 23/12/2026 · 10/10 subtarefas | — |
| [AET-133](tasks/133-correlacao-counter.md) · Correlacionar o Counter instalado, dois gestos e apresentação | Concluída · 5/5 subtarefas | — |
| [AET-135](tasks/135-cliente.md) · Retirar o ART auxiliar do lançamento | Concluída. Em 23/12/2026 · 9/9 subtarefas | — |
| [AET-148](tasks/148-sessao-rust.md) · Migrar a sessão para Rust | Concluída. Em 23/12/2026. Restante na AET-203 · 36/36 subtarefas | — |
| [AET-149](tasks/149-confinamento-hospedado.md) · Confinar o worker hospedado | Concluída. Em 23/12/2026 · 71/71 subtarefas | — |
| [AET-171](tasks/171-volume-apos-reinicio.md) · Instalações que sobrevivem à renumeração do volume do host | Concluída. Em 23/12/2026 · 5/5 subtarefas | — |
| [AET-182](tasks/182-configuracoes-android.md) · Aplicativo de configurações dos apps Android no macOS | Concluída. Em 23/12/2026 · 14/16 subtarefas | — |
| [AET-183](tasks/183-apps-flutter.md) · Apps Flutter em release no QuickCore | Concluída. Em 23/12/2026 · 6/6 subtarefas | — |
| [AET-185](tasks/185-notificacoes-macos.md) · Notificações dos apps Android no macOS | Concluída. Em 23/12/2026, por decisão do mantenedor. A recusa do macOS no Settings com o launcher atualizado não foi conferida · 6/6 subtarefas | — |
| [AET-186](tasks/186-pasta-essentials.md) · Separar os insumos essenciais dos resultados de teste | Concluída. Em 23/12/2026 · 6/6 subtarefas | — |
| [AET-188](tasks/188-armazenamento-compartilhado.md) · Armazenamento compartilhado | Concluída. Em 23/12/2026 · 10/10 subtarefas | — |
| [AET-189](tasks/189-descritores-herdados.md) · Descritores que passam para o processo errado | Concluída · 5/5 subtarefas | — |
| [AET-190](tasks/190-servicos-pedidos-por-apps.md) · Serviços do sistema que apps comuns pedem | Concluída · 5/5 subtarefas | — |
| [AET-191](tasks/191-informacoes-do-proprio-pacote.md) · O que o app pergunta sobre o próprio pacote | Concluída · 4/4 subtarefas | — |
| [AET-192](tasks/192-reabrir-telas-da-tarefa.md) · Reabrir uma tela que já está na tarefa | Concluída. Em 23/12/2026 · 4/4 subtarefas | — |
| [AET-193](tasks/193-provedor-de-midia.md) · Provedor de mídia | Concluída. Em 23/12/2026 · 7/7 subtarefas | — |
| [AET-194](tasks/194-renderizador-original.md) · Renderizador original em todas as janelas | Concluída. Em 23/12/2026 · 7/7 subtarefas | — |

## M07.5 · Ecossistema Google · 0%

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-187](tasks/187-ecossistema-google.md) · Compatibilidade com o ecossistema Google | Em andamento · [ADR 104 Companion, QGK, Self-Check visual e bench, 154](tasks/187-ecossistema-google.md#emenda-ao-adr-104-binder-entre-apps-qgk-self-check-visual-e-auditoria-416-kib-02215154) · [Contratos e Companion, 153](187-ecossistema-google.md#contratos-android-15-otimização-de-bateria-e-companion-02214153) · [Navegação em :ui, 152](187-ecossistema-google.md#navegação-no-processo-da-interface) · [microG Settings abriu, build 151](187-ecossistema-google.md#exclusão-por-inode-do-wal) · [WAL, diagnóstico 150](187-ecossistema-google.md#sqlite-wal-entre-processos-do-mesmo-aplicativo) · [Provedor do próprio APK, build 149](187-ecossistema-google.md#provedor-do-mesmo-apk-em-outro-processo) · [Parcel](187-ecossistema-google.md#transporte-de-parcel-no-microg) · [VLC](187-ecossistema-google.md#diagnóstico-de-syscall-no-vlc) | — |
| [AET-200](tasks/200-servicos-entre-apps.md) · Serviços e provedores entre apps instalados | Em andamento · `0.23.51+209`: tela de outro app provada, 31 de 31 respostas iguais ao Android 15 | [AET-187](tasks/187-ecossistema-google.md) |
| [AET-204](tasks/204-rede-dos-apps.md) · Conexão de rede dos apps | Em andamento · `0.23.42+200`: 116 de 117 respostas iguais ao Android 15 | — |
| [AET-201](tasks/201-contas-locais.md) · Contas do Android com autenticador instalado | Em andamento · `0.23.51+209`: contas 105 de 105 e escolha 91 de 91, iguais ao Android 15 | [AET-200](tasks/200-servicos-entre-apps.md) |
| [AET-202](tasks/202-bateria-rapida.md) · Bateria rápida com apps próprios | Planejada | [AET-154](tasks/154-catalogo-de-compatibilidade.md) |
| [AET-199](tasks/199-menu-em-tela-cheia.md) · Menu do Fossify Notes derruba o app em tela cheia | Em andamento · 0.16.1+130 | [AET-187](tasks/187-ecossistema-google.md) |
| [AET-205](tasks/205-instalacao-por-terceiros.md) · Instalação estrutural de aplicativos por terceiros | Em andamento · 0.20.0+135 | [AET-200](tasks/200-servicos-entre-apps.md), [AET-204](tasks/204-rede-dos-apps.md) |
| [AET-061](tasks/061-compatibilidade-4k.md) · Investigar um caso real de ELF exclusivo de 4 KiB | Condicional | — |
| [AET-225](tasks/225-zephyr-0-1.md) · Zephyr 0.1: primeira versão usada junto com o M07.5 | Em andamento · falta conferir os apps em Legacy e Zephyr | [AET-210](tasks/210-zephyr-qgk-ciclo-vida.md), [AET-212](tasks/212-zephyr-memoria-zero-copy.md), [AET-213](tasks/213-zephyr-compositor.md), [AET-214](tasks/214-zephyr-frame-scheduler.md) |
| [AET-227](tasks/227-gapps-leitura.md) · GApps: ler e inventariar distribuições | Em andamento · M07.5 | [AET-187](tasks/187-ecossistema-google.md) |
| [AET-228](tasks/228-gapps-originais.md) · GApps: achar o original de um APK remontado | Planejada · M07.5 | [AET-227](tasks/227-gapps-leitura.md) |
| [AET-229](tasks/229-gapps-transacao.md) · GApps: instalar, atualizar e reverter em grupo | Planejada · M07.5 | [AET-227](tasks/227-gapps-leitura.md) |
| [AET-230](tasks/230-gapps-contratos-de-sistema.md) · GApps: componentes de sistema sem privilégio | Planejada · M07.5 | [AET-227](tasks/227-gapps-leitura.md), [AET-200](tasks/200-servicos-entre-apps.md) |
| [AET-231](tasks/231-play-services-originais.md) · Play Services original como provedor sem privilégio | Planejada · M07.5 | [AET-228](tasks/228-gapps-originais.md), [AET-229](tasks/229-gapps-transacao.md), [AET-230](tasks/230-gapps-contratos-de-sistema.md), [AET-201](tasks/201-contas-locais.md), [AET-234](tasks/234-provedor-sob-demanda.md), [AET-235](tasks/235-identidade-compartilhada.md) |
| [AET-232](tasks/232-gapps-interface.md) · GApps na CLI e no Aether Settings | Planejada · M07.5 | [AET-227](tasks/227-gapps-leitura.md), [AET-229](tasks/229-gapps-transacao.md) |
| [AET-233](tasks/233-gapps-outras-distribuicoes.md) · GApps: MindTheGapps, NikGapps e BiTGApps | Planejada · M07.5 | [AET-227](tasks/227-gapps-leitura.md), [AET-229](tasks/229-gapps-transacao.md) |
| [AET-234](tasks/234-provedor-sob-demanda.md) · Provedor sob demanda: o processo certo, uma verificação | Em andamento · M07.5 | [AET-200](tasks/200-servicos-entre-apps.md), [AET-201](tasks/201-contas-locais.md) |
| [AET-235](tasks/235-identidade-compartilhada.md) · `sharedUserId` e rotação de assinatura genéricos | Em andamento · M07.5 | [AET-187](tasks/187-ecossistema-google.md) |
| [AET-236](tasks/236-bibliotecas-4k-sem-extracao.md) · Bibliotecas de 4 KiB em app que não as extrai | Em andamento · M07.5 | [AET-061](tasks/061-compatibilidade-4k.md) |

## M08 · Áudio e reprodução · 0%

Subtarefas marcadas: 32 de 82 (39%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-173](tasks/173-reproducao-audio.md) · Reprodução e foco de áudio | Planejada · M08 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-203](tasks/203-sessao-sem-python.md) · Sessão do SystemServer e executor de testes sem Python | Planejada · 0/5 subtarefas | — |
| [AET-056](tasks/056-audio-dispositivos.md) · Avaliar áudio e acesso a dispositivos por demanda | Condicional · 0/8 subtarefas | — |
| [AET-153](tasks/153-mediaplayer-system-server.md) · Queda do SystemServer em `MediaPlayer.native_setup` | Em investigação. Gatilho: carregador do Mac. Causa: Binder e Parcel em duas cópias, e a correção vai pela AET-156. Fixture `media` no build 50 achou o JNI de mídia ausente no app. [Sete amostras M4](tasks/evidencias/153/amostras.md) reproduzidas localmente, [referência de extração Vorbis](tasks/evidencias/153/extracao-pacotes.md#próximo-recorte--referência-sdk-por-fd-2112) 163/163 pacotes; [AudioConverter offline](tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-audioconverter--planejamento-2112) 7/7 e reset, serviço, integração e reprodução Android pendentes [MediaCodec SDK](tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-sdk-mediacodec--planejamento-2112) 7/7, EOS/flush, 129326 frames e max1 LSB em prefixos, trimming Android explícito. · 4/14 subtarefas | [AET-152](tasks/152-latencia-de-interacao.md), [AET-154](tasks/154-catalogo-de-compatibilidade.md), [AET-156](tasks/156-binder-jni-canonico.md) |
| [AET-136](tasks/136-workers.md) · Reduzir workers por consumidor | Em andamento · 2/8 subtarefas | — |
| [AET-143](tasks/143-quadros.md) · Controlar filas, sincronização e repouso | Em andamento · 11/11 subtarefas | — |
| [AET-140](tasks/140-servicos.md) · Extrair serviços e subgates do SystemServer | Em andamento · 3/8 subtarefas | — |
| [AET-196](tasks/196-assinatura-em-rust.md) · Conferir a assinatura do APK em Rust | Planejada · M08 · 0/6 subtarefas | — |
| [AET-152](tasks/152-latencia-de-interacao.md) · Latência de interação: cliques e digitação | Adiada. Pausada pelo mantenedor depois do build 49 (C11 adotado). Restante na AET-155 · 7/9 subtarefas | [AET-143](tasks/143-quadros.md) |
| [AET-154](tasks/154-catalogo-de-compatibilidade.md) · Catálogo progressivo de compatibilidade | Em andamento. Aberta. [Nove APKs na A6, cinco inspecionados](tasks/evidencias/154/catalogo.md), catálogo de 21 apps. [Plano de operações e admissão D/F](tasks/evidencias/154/plano-catalogo.md). Frente paralela, fora dos critérios de saída · 5/8 subtarefas | [AET-153](tasks/153-mediaplayer-system-server.md) |

## M09 · Arquivos e documentos · 0%

Subtarefas marcadas: 9 de 59 (15%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-174](tasks/174-documentos-grants.md) · Provedores de documentos e concessões de URI | Planejada · M09 · 0/6 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-198](tasks/198-pastas-do-mac.md) · Pastas do Mac dentro do armazenamento dos apps | Planejada · 0/8 subtarefas | — |
| [AET-075](tasks/075-atualizacao-aet.md) · Atualizar um app instalado de forma atômica | Planejada · 0/5 subtarefas | — |
| [AET-077](tasks/077-tipos-e-instalador-macos.md) · Associar .apk e .aet ao Aether no macOS e confirmar instalações | Em andamento · 0/5 subtarefas | — |
| [AET-080](tasks/080-exportacao-importacao-aet.md) · Exportar e importar um container AET | Planejada · 0/4 subtarefas | — |
| [AET-141](tasks/141-reuso.md) · Eliminar consultas e cargas repetidas | Em andamento · 4/8 subtarefas | — |
| [AET-071](tasks/071-reuso-analise-apk.md) · Analisar o APK uma vez entre inventário e extração | Planejada · 0/3 subtarefas | — |
| [AET-138](tasks/138-wal.md) · Conceder WAL privado com revogação | Em andamento · 3/7 subtarefas | — |
| [AET-139](tasks/139-chaves.md) · Validar autorização e prontidão protegida | Em andamento · 2/8 subtarefas | — |
| [AET-195](tasks/195-gravar-em-pastas-publicas.md) · Gravar nas pastas públicas sem o acesso a todos os arquivos | Planejada · 0/5 subtarefas | — |

## M10 · Edição e produtividade · 0%

Subtarefas marcadas: 32 de 62 (52%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-175](tasks/175-edicao-local.md) · Edição local e área de transferência | Planejada · M10 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-044](tasks/044-ativacao-e-cache.md) · Avaliar ativação sob demanda e cache | Condicional · 0/5 subtarefas | [AET-125](tasks/125-qgk-servicos-sob-demanda.md) |
| [AET-155](tasks/155-latencia-continua.md) · Latência em interação contínua | Adiada. Futura, sem início autorizado · 0/6 subtarefas | [AET-152](tasks/152-latencia-de-interacao.md) |
| [AET-046](tasks/046-logs-reset-e-estados.md) · Expor logs, reset e estado da sessão pela CLI | Planejada · 0/2 subtarefas | — |
| [AET-160](tasks/160-modelo-administrativo.md) · Compartilhar o modelo administrativo entre TUI e Studio | Em andamento · 9/9 subtarefas | [AET-131](tasks/131-dashboard.md) |
| [AET-161](tasks/161-aether-studio.md) · Criar o Aether Studio.app | Em andamento · 11/11 subtarefas | [AET-160](tasks/160-modelo-administrativo.md) |
| [AET-162](tasks/162-evolucao-tui.md) · Evoluir a TUI sobre o modelo compartilhado | Em andamento · 6/6 subtarefas | [AET-131](tasks/131-dashboard.md), [AET-147](tasks/147-painel.md), [AET-160](tasks/160-modelo-administrativo.md) |
| [AET-164](tasks/164-contrato-sessoes.md) · Contrato administrativo de sessões | Planejada | [AET-046](tasks/046-logs-reset-e-estados.md) |
| [AET-132](tasks/132-caminho-run.md) · Separar a abertura pública do laboratório e medir o custo por etapa | Em andamento · 3/9 subtarefas | [AET-141](tasks/141-reuso.md) |
| [AET-134](tasks/134-prontidao.md) · Separar lançamento e boot global | Em andamento · 3/9 subtarefas | [AET-138](tasks/138-wal.md), [AET-139](tasks/139-chaves.md), [AET-140](tasks/140-servicos.md) |

## M11 · Conectividade e catálogos · 17%

Subtarefas marcadas: 16 de 29 (55%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-176](tasks/176-catalogos-rede.md) · Rede e operações de catálogo | Planejada · M11 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-144](tasks/144-compartilhamento.md) · Separar infraestrutura comum de estado privado | Em investigação. [Projeções e vista VM](tasks/evidencias/144/projecao-vm.md) 67 caminhos públicos em inodes distintos na Q, 4/4 fixture host (mesmo inode vs clones APFS), 4/4 Artifact de aquisição RO. Custódia imutável na concessão e medição ART pendentes. [Backing anônimo RO](tasks/evidencias/144/projecao-vm.md#terceiro-recorte-de-2112--vista-ro-de-backing-anônimo) 2/2, writer retirado e reaquisição após primeira retirada. [COW regular RO](tasks/evidencias/144/projecao-vm.md#quarto-recorte-de-2112--cow-de-artefato-regular-somente-leitura-planejamento) 5/5, conteúdo e vizinho íntegros. [Backing anônimo entre processos](tasks/evidencias/144/projecao-vm.md#quinto-recorte-de-2112--objeto-ro-anônimo-de-8-mib-entre-processos-planejamento) 8 MiB, identidade VM/sobrevivente/reacquisição preservadas. · 2/6 subtarefas | [AET-136](tasks/136-workers.md) |
| [AET-165](tasks/165-contrato-gates.md) · Contrato de inspeção de gates | Planejada | [AET-125](tasks/125-qgk-servicos-sob-demanda.md) |
| [AET-147](tasks/147-painel.md) · Integrar evidências dos marcos ao painel e à CLI | Em andamento. [Counter Q dirigido](tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-independente-de-2112--counter-q-dirigido) por lote, 32 testes e replay real 1/1, métricas ausentes explícitas. [Replay AET-145](tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--replay-de-transporte-q-aet-145) 33 testes + 1/1 replay com fonte e geração. [Benchmark dirigido](tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--benchmark-dirigido-individual-do-build-92-planejamento) 35 testes + 1/1 replay build92, 43 métricas e exit1 fonte; S3/S4 e AET-146 pendentes [E4/R6c/G7.5b](tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--sessões-próprias-e4-r6c-e-g75b-no-painel-planejamento) três lotes Binder/drenagem no painel, 25+15 testes e PTY. [JNI AET-156](tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--tentativas-de-registro-jni-no-painel-planejamento) 27+15 testes e três replays, candidato parcial exit1 preservado e FAILED sem métricas. [Ordem/Debug](tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--ordem-process-e-resultado-debug-próprio-no-painel-planejamento) 28+15 testes, cinco replays, distingue falha própria e PSS ausente. · 2/4 subtarefas | [AET-146](tasks/146-escala.md) |
| [AET-150](tasks/150-camada-linux.md) · Reduzir o custo da camada Linux no caminho do ART | Em andamento. Build 44 concluído · 7/7 subtarefas | [AET-134](tasks/134-prontidao.md), [AET-144](tasks/144-compartilhamento.md) |
| [AET-151](tasks/151-leitura-antecipada-classpath.md) · Ler antecipadamente o classpath do ART | Concluída. Encerrada sem ganho (hipótese refutada) · 5/7 subtarefas | — |

## M12 · Gráficos, vídeo e Flutter · 0%

Subtarefas marcadas: 27 de 60 (45%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-177](tasks/177-graficos-video.md) · Gráficos e apresentação de vídeo | Planejada · M12 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-145](tasks/145-transporte.md) · Comparar transporte e apresentação de buffers | Em investigação. [Counter Q S4](tasks/evidencias/145/counter-q-transporte.md) 559 quadros, 558 ack e 1 host-only revogado, 3 handles, 5 controles e replay 1/1. Cópias e variantes pendentes. · 3/7 subtarefas | [AET-143](tasks/143-quadros.md) |
| [AET-146](tasks/146-escala.md) · Medir escala, responsividade e pressão de memória | Em investigação. [Energia Darwin V6](tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--contador-de-energia-por-processo-darwin) C ABI/observação, Rust/Python/painel, R5 9/42 pares, legado ausente.  [Identidade do benchmark](tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--identidade-na-amostragem) 6/6 e Clippy, vínculo PID/start do Child e amostras; [FDs Darwin](tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--semântica-de-descritores-darwin) cinco estados, capacidade ≠ abertos; coleta --bench em C, 3/4/5 testes e 7/6 Python com cobertura e ausência; matriz G pendente. [Memória Darwin](tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--revisões-e-unidades-de-memória-darwin) 3/4/6 Rust e 8/6 Python, dois endpoints host; `--repeat` 7/8 testes e cobertura pareada; reserva G ainda indisponível. [Debug próprio](tasks/evidencias/146/memoria-build90.md#observação-do-contrato-debug-por-pid-próprio-2112) false sem smaps detalhado, PSS indisponível. [Cobertura de retirada](tasks/evidencias/146/memoria-build90.md#recorte-c-de-2112--cobertura-no-término-explícito-de-cinco-workers-planejamento) own 9→14 pares de 42, cinco before_stop e custo individual. · 1/7 subtarefas | [AET-144](tasks/144-compartilhamento.md), [AET-145](tasks/145-transporte.md) |
| [AET-166](tasks/166-contrato-benchmarks.md) · Executar uma série de benchmark pela CLI | Em andamento · 3/4 subtarefas | [AET-146](tasks/146-escala.md) |
| [AET-119](tasks/119-substituicao-seletiva-componentes.md) · Estabelecer a autoridade nativa de janelas em Rust | Em andamento. Autoridade parcial. Consolidação após M06 · 6/16 subtarefas | [AET-116](tasks/116-coordenacao-otimizacoes.md), [AET-143](tasks/143-quadros.md), [AET-145](tasks/145-transporte.md) |
| [AET-170](tasks/170-configuracao-de-compatibilidade.md) · Configuração de compatibilidade da plataforma na imagem da sessão | Em andamento. XML do sistema e do ART publicados. Passo 3 implementado, com controles locais de preview, Layout, Input e Counter. Passo 4a observado a 1080×2400. Primeiro recorte do passo 6 com controle SDK headless 4/5. [Segundo recorte](tasks/evidencias/170/api-oculta.md#resultado-após-projeção-dos-xml-no-lab) 2/3 direct/event aprovados sem fatal, Home transient 1/1; window reprovada pelo IVold onUserStarted sem media autenticado. [Controle reset/restore](tasks/evidencias/170/api-oculta.md#recorte-de-armazenamento-autenticado-existente-2112-planejamento) 3/3 com nova admissão direta e custódia preservada. [Tethering compatconfig](tasks/evidencias/170/tethering-compat.md) implementado, 7 recusas e direct target35 1/1, 289→296 mudanças; falta captura real target36 e validação das sessões nas duas escalas/Counter · 14/21 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |

## M13 · Captura e sensores · 0%

Subtarefas marcadas: 10 de 40 (25%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-178](tasks/178-captura-sensores.md) · Permissões de captura e sensores | Planejada · M13 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-084](tasks/084-inventario-adb-flutter.md) · Inventariar o protocolo ADB e os comandos usados pelo flutter run | Planejada · 0/3 subtarefas | — |
| [AET-047](tasks/047-descoberta-adb.md) · Provar descoberta ADB e autorização | Condicional · 0/4 subtarefas | [AET-046](tasks/046-logs-reset-e-estados.md), [AET-084](tasks/084-inventario-adb-flutter.md) |
| [AET-085](tasks/085-comandos-de-shell.md) · Atender aos comandos de shell exigidos pelas ferramentas | Condicional · 0/3 subtarefas | [AET-084](tasks/084-inventario-adb-flutter.md), [AET-047](tasks/047-descoberta-adb.md) |
| [AET-048](tasks/048-instalacao-adb.md) · Instalar e iniciar a fixture por ADB | Condicional · 0/3 subtarefas | [AET-047](tasks/047-descoberta-adb.md), [AET-085](tasks/085-comandos-de-shell.md) |
| [AET-049](tasks/049-logcat-e-portas.md) · Provar Logcat e encaminhamento com autorização | Condicional · 0/2 subtarefas | [AET-048](tasks/048-instalacao-adb.md) |
| [AET-156](tasks/156-binder-jni-canonico.md) · Uma implementação canônica de JNI do framework por processo | Em andamento. Build 52: SystemServer canônico (`startReg` original e `libandroid_servers` religado sem as 48 cópias). [Oráculo de dono único](tasks/156-binder-jni-canonico.md#recorte-c-de-2112--oráculo-estático-entre-integrações-do-mesmo-papel) atualizado, 4/4 controles ELF, três papéis 0 duplicados/pendentes, 28 linhas idênticas.  `host` 8/8 em 3 baterias e M06 com janela 16/16, sob a varredura fatal do ADR 084. A/B contra o build 50: −252 ms em `InitBeforeStartServices` e −15 MiB no app, mas uma regressão aberta de cerca de +380 ms depois do desbloqueio. Pendentes: I4–I6 [Registro JNI próprio](156-binder-jni-canonico.md#recorte-c-de-2112--inventário-observado-de-tentativas-registernatives-no-art-próprio) 1/1, app2644 únicos/0 repetições, managed7655 tentativas/5478 métodos, 1245 múltiplos contextos; investigação startReg, visual pendente. [Retirada canônica C](156-binder-jni-canonico.md#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento) 7655→5557 tentativas, mesmos 5478/2644 métodos únicos, 42/fatal0, queue/Binder/Resources legados aprovados. [Onze originais restantes](156-binder-jni-canonico.md#recorte-c-de-2112--registrars-process-e-overlayproperties-restantes-planejamento): 5546 tentativas/68 repetições, 2109 retiradas. [I4 launcher explícito](156-binder-jni-canonico.md#recorte-c-de-2112--i4-ordem-explícita-do-launcher-e-namespaces-planejamento): 5539/61, 2116 retiradas e sete Process após OnLoad, 1/1 próprio e 3/3 legados. [Debug original](156-binder-jni-canonico.md#recorte-c-de-2112--debuggetmeminfo-e-getmemoryinfo-originais-planejamento): 5537/59, 2118 tentativas retiradas, par Debug preservado (getMemoryInfo false/sem medir PSS), 1/1 42/fatal0/drain; visual/M00 pendentes. · 10/20 subtarefas | [AET-153](tasks/153-mediaplayer-system-server.md) |

## M14 · Mapas e localização · 0%

Subtarefas marcadas: 12 de 39 (31%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-179](tasks/179-localizacao-mapas.md) · Localização e sessões de mapas | Planejada · M14 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-086](tasks/086-deploy-incremental.md) · Reaproveitar validação e extração em implantações repetidas | Condicional · 0/3 subtarefas | [AET-048](tasks/048-instalacao-adb.md), [AET-075](tasks/075-atualizacao-aet.md), [AET-071](tasks/071-reuso-analise-apk.md) |
| [AET-051](tasks/051-flutter-debug.md) · Provar Flutter Tools, hot reload e DevTools | Condicional · 0/4 subtarefas | [AET-049](tasks/049-logcat-e-portas.md), [AET-026](tasks/026-jit-memoria-executavel.md) |
| [AET-087](tasks/087-ides.md) · Validar o fluxo Flutter no VS Code e no Android Studio | Condicional · 0/2 subtarefas | [AET-051](tasks/051-flutter-debug.md) |
| [AET-157](tasks/157-qualidade-arquitetural.md) · Qualidade arquitetural idiomática em Rust sobre o QGK | Em andamento. Protocolo visual host restaurado em 21/12, 62 controles. [Insumos de compilação](tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--insumos-de-compilação-da-produção) default 3 / keystore 40, lock verificado nos dois builds e 2 controles, revalidado 06:25; [Importação runtime](tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--entradas-runtime-na-inicialização-do-adaptador-planejamento-2112) hosted2/LAB12, controles2/2; boot/direção pendentes. Fase 1: linha de base, oportunidades Q1–Q6, matriz de integração ao QGK. Build 54: encerramento ordenado (E1, E3, E5; E2 parcial), Gate OUT → drenagem em 223–435 ms. `host` 3/8 pela categoria `exceção não capturada` do ADR 084, tratada na AET-168. Precedência do QGK no ADR 083 e princípios subordinados no ADR 082 [E6 Shell](tasks/evidencias/157/power-denial.md) 1/1 recusa sys.powerctl no domínio próprio, área idêntica; E6 interrupção AppOps e reabertura próprias 1/1, 42 recolhidos em cada subcaso, controle de prazo offline. [E4](tasks/evidencias/157/power-denial.md#e4--drenagem-com-contador-binder-e-estado-do-app-planejamento-2112) 1/1, app/42/fatal0/inventário, Binder completo 1508 chamadas. Visual integrado pendente. · 12/25 subtarefas | [AET-156](tasks/156-binder-jni-canonico.md), [AET-125](tasks/125-qgk-servicos-sob-demanda.md) |

## M15 · Comunicação e segundo plano · 0%

Subtarefas marcadas: 3 de 55 (5%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-180](tasks/180-segundo-plano.md) · Trabalho em segundo plano e notificações | Planejada · M15 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-054](tasks/054-perfis-e-automacao.md) · Provar perfis de dispositivo e automação headless | Condicional · 0/2 subtarefas | [AET-046](tasks/046-logs-reset-e-estados.md) |
| [AET-089](tasks/089-testes-flutter-e-ci.md) · Executar testes Flutter e o Aether em CI | Condicional · 0/3 subtarefas | [AET-051](tasks/051-flutter-debug.md), [AET-054](tasks/054-perfis-e-automacao.md) |
| [AET-088](tasks/088-bench-ciclo-dev.md) · Medir o ciclo de desenvolvimento contra o Android Emulator | Condicional · 0/3 subtarefas | [AET-051](tasks/051-flutter-debug.md) |
| [AET-125](tasks/125-qgk-servicos-sob-demanda.md) · Aplicar o QGK ao ambiente, serviços e recursos | Em andamento. [Revisão por dono e consumidor](tasks/125-qgk-servicos-sob-demanda.md#auditoria-por-nível) · 3/35 subtarefas | [AET-116](tasks/116-coordenacao-otimizacoes.md), [AET-134](tasks/134-prontidao.md), [AET-136](tasks/136-workers.md), [AET-138](tasks/138-wal.md), [AET-144](tasks/144-compartilhamento.md) |
| [AET-168](tasks/168-auditoria-servicos-system-server.md) · Auditoria arquitetural dos serviços do SystemServer | Em investigação. Fase 1 aberta em 19/12. A varredura do ADR 084 no build 54 mostrou sete threads do SystemServer mortas por exceção não capturada em todo caso com SystemServer, presentes desde antes do build 52. Classificação por serviço, custos e ativação sob demanda pelo QGK. Build 55: SystemServer ocioso a cerca de 2% de um núcleo e 160 wakeups/s. 45% vem do `libstatssocket` repetindo atoms a cada 5 ms sem `statsd`, e 25% da sondagem do tethering [Recorte 21/12](tasks/168-auditoria-servicos-system-server.md#recorte-2112--appsearch-no-systemserver-original): CRUD próprio 1/1 sem fatal, saúde LAB quatro falhas capturadas por fase; G11.14b 11 controles e replay. [G11.17](tasks/evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano) retry storaged/camera medido e erro leitura EntropyMixer corrigido em prova própria. · 0/7 subtarefas | [AET-157](tasks/157-qualidade-arquitetural.md), [AET-156](tasks/156-binder-jni-canonico.md), [AET-153](tasks/153-mediaplayer-system-server.md) |

## M16 · Web e integração final · 0%

Subtarefas marcadas: 70 de 118 (59%).

[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md).

| Tarefa | Estado | Dependências ainda abertas |
| --- | --- | --- |
| [AET-181](tasks/181-web-integracao.md) · Integração web e validação entre regimes | Planejada · M16 · 0/5 subtarefas | [AET-169](tasks/169-quickcore-autoridade.md) |
| [AET-167](tasks/167-distribuicao-studio.md) · Distribuir o Aether Studio.app | Planejada | [AET-161](tasks/161-aether-studio.md) |
| [AET-129](tasks/129-substituicoes-apos-m06.md) · Avaliar outras substituições seletivas | Condicional entre M06 e M07 · 0/4 subtarefas | [AET-125](tasks/125-qgk-servicos-sob-demanda.md), [AET-119](tasks/119-substituicao-seletiva-componentes.md) |
| [AET-116](tasks/116-coordenacao-otimizacoes.md) · Coordenar otimizações medidas nas trilhas existentes | Em andamento. Segunda campanha após M06. · 2/8 subtarefas | [AET-071](tasks/071-reuso-analise-apk.md) |
| [AET-130](tasks/130-consolidacao-qgk.md) · Consolidar Core e M00–M06 conforme QGK | Em andamento. Primeira campanha encerrada. Segunda em andamento antes de M07 · 2/15 subtarefas | [AET-116](tasks/116-coordenacao-otimizacoes.md), [AET-044](tasks/044-ativacao-e-cache.md), [AET-129](tasks/129-substituicoes-apos-m06.md), [AET-119](tasks/119-substituicao-seletiva-componentes.md), [AET-125](tasks/125-qgk-servicos-sob-demanda.md), [AET-132](tasks/132-caminho-run.md), [AET-146](tasks/146-escala.md), [AET-147](tasks/147-painel.md) |
| [AET-169](tasks/169-quickcore-autoridade.md) · QuickCore como autoridade fundamental do ambiente hospedado | Em andamento. [Build 98, 13 retornos duplos](tasks/evidencias/169/vinculo-g12.md). Etapa C (implementação integral em lote) no branch `quickcore/aet-169`, depois das etapas A e B (ADR 085 e complemento). Tarefa coordenadora, com três regimes (Híbrido, SystemServer, QuickCore) e execução em lote nas etapas A–G. 66/86 subtarefas de [implementação e validação](tasks/evidencias/169/cobertura-c.md). [Counter Q 40/40 cliques e 41 recibos](tasks/evidencias/169/matriz-validacao-d.md#implementação-c-e-coleta-dirigida-do-counter-2112) no build95 debug, dono e retirada confirmados; [referência gerenciada build95](tasks/evidencias/169/hibrido-g11.md#g1113ig1116a--recoleta-do-build-95-2112) reprovada por modal e AppSearch ainda incompleto; [G11.13m/n e G11.16c/d](tasks/evidencias/169/hibrido-g11.md#g1113n--metadata-do-embedding-index-2112) controles locais 11 index e 145 display, nova referência bloqueada pela tela após mapper qualificado; [G11.13o/p e G11.16e](tasks/evidencias/169/hibrido-g11.md#g1113o--schematypemapper-temporário-2112) schema materializado em headless, 13 index, 146 display e replay HOME verificado. [G11.13q–u/G11.16f](tasks/evidencias/169/hibrido-g11.md#g1113r--documentassociatedscoredata-2112) 17 index/858 lib e Clippy, score/filter/usage e bitmap de namespace na referência headless; direct/event e HOME transient aprovados, janela depende de media. [G11.13v–x](tasks/evidencias/169/hibrido-g11.md#g1113w--vista-somente-leitura-do-log-2112) 18 index, log privado RO confirmado sem EBADF e CRUD/reopen SDK 1/1; reabertura histórica ainda com dirty e persistência pendente. [G11.13y](tasks/evidencias/169/hibrido-g11.md#g1113y--consumidor-próprio-histórico-de-appsearch-planejamento-2112) ActivityProbe próprio 3 fases SDK aprovadas; LAB chega a createSearchSession/setSchema e falha put/bitmap prefix e cena. [G11.13z/G11.16g–h](tasks/evidencias/169/hibrido-g11.md#g1116h--retirada-do-canal-histórico-headless-2112) 1/1 hosted, três PIDs próprios, CRUD/reopen/remoção igual ao SDK, sem fatal; 147 display e 2 replays; manutenção e visual pendentes. [G11.13aa/G11.16i](tasks/evidencias/169/hibrido-g11.md#g1116i--retirada-coalescida-com-pedido-de-foco-obsoleto-2112) 1/1 nova coleta com transação coalescida e CRC válido nas três fases próprias, inválido no setup. [G11.7a](tasks/evidencias/169/hibrido-g11.md#g117a--paridade-da-declaração-de-altitude-na-referência-lab-2112-planejamento) direct 1/1, offer altitude do servidor comprovado; Network Stack, Tethering e manutenção pendentes. [G11.8c](tasks/evidencias/169/hibrido-g11.md#g118c--fronteira-de-identidade-e-ativação-dos-módulos-de-rede-2112-investigação) UID1073 e serviços na referência, grupo inclui CellBroadcastService; [G11.8d](tasks/evidencias/169/hibrido-g11.md#g118d--terceiro-membro-do-grupo-e-dependências-da-imagem-2112) 3/3 APKs mesma assinatura; [G11.8f](tasks/evidencias/169/hibrido-g11.md#g118f--candidatos-de-símbolos-dinâmicos-na-projeção-android-2112-planejamento) 152 imports dos quatro ELF com candidato nas bibliotecas Android fixadas, JNI/namespace pendentes. [G11.8e](tasks/evidencias/169/hibrido-g11.md#g118e--abi-original-dos-membros-nativos-2112-planejamento) 4/4 ELF ARM64 16 KiB e helper idêntico; identidade/isolamento pendentes. [G11.14c](tasks/evidencias/169/hibrido-g11.md#g1114c--contrato-de-ausência-da-manutenção-na-imagem-fixada-2112) ausência de manutenção equivalente ao Android, manifesto/checker explícitos 12/4/5 controles; [TextClassification R1](tasks/evidencias/169/consumidores-g10.md#textclassification--r1-sdk-de-fallback-local-planejamento-2112) SDK 1/1, ausência QuickCore pendente. [R6 SDK recusas](tasks/evidencias/169/consumidores-g10.md#r6--fronteiras-de-consultas-sem-permissão-locationdropboxusagestats-planejamento-2112) 1/1, Location/DropBox SecurityException, UsageStats vazio, cinco permissões negadas e app-op default3; [R6b](tasks/evidencias/169/consumidores-g10.md#r6b--planejamento-de-comparação-histórica-com-o-mesmo-apk-2112) mesmo APK AVD/histórico 1/1, oito observações, retirada42/fatal0, catálogo/QuickCore pendentes. [R5 histórico SDK](tasks/evidencias/169/consumidores-g10.md#r5--consumidor-próprio-histórico-de-consultas-sdk-sem-janela-host-planejamento-2112) AVD e histórico 1/1, cinco grupos iguais, dois pedidos LIST_config rastreados corrigidos e retirada42/fatal0; dez pares de wire próprios, QuickCore pendente. [Notification R1](tasks/evidencias/169/consumidores-g10.md#notification--r1-consulta-do-próprio-pacote-planejamento-2112) SDK 1/1, permissão negada, canal/lista vazios, oferta pendente. [UiMode/Search R3](tasks/evidencias/169/uimode-g10.md#r3--planejamento-de-captura-de-leituras-2112) 5 Parcels reais, codec 1/1. [R4](tasks/evidencias/169/uimode-g10.md#r4--objeto-binder-de-callback-e-parcel-oneway-real-planejamento-2112) 1/1 callback Binder real, span28, flags0x11 UID1000 e valor0,5; codec R3/R4 2/2, oferta QuickCore pendente. CLI dos três regimes no [build 95](tasks/evidencias/043/cli.md), com --bench, --no-evidence e leitura pública de DeviceConfig. [Calculator 5/5 controles dirigidos](tasks/evidencias/169/vinculo-g12.md), incluindo resize, menu, Settings, About e conversor; [benchmark dirigido válido](tasks/evidencias/169/prioridade-thread.md) no build92. [Causa do encerramento no clique](tasks/evidencias/169/janelas-g12.md) identificada e consulta de áudio implementada sem reprodução. [Estratégia de velocidade](tasks/evidencias/169/operacoes-g10.md) e [transporte local](tasks/evidencias/169/transporte-g3.md) no build 74. [Observadores e consulta de IME](tasks/evidencias/169/operacoes-g10.md) no 75. Toque, resize e medição integrada em D. Na etapa C, já entraram os codecs e as autoridades de atividades, das fachadas, de display, de janelas, do despachante de entrada e da sessão de janelas (G9.9, G10.1), validados só com testes unitários. G10.3 com 92 nomes, 43 relações revisadas por operação e vínculo sem consulta ao serial do host. [G12.1](tasks/evidencias/169/settings-g12.md) implementada no broker, com política simulada nos testes. G12.3 deriva ProviderInfo da imagem. [G12.5](tasks/evidencias/169/janelas-g12.md) tem roteamento no compositor, publicação remota e aviso de desenho no modelo. Supervisor conectado à CLI. [G6.7 e G12.2](tasks/evidencias/169/pacotes-g6.md) compostos para o APK temporário admitido. Exercício em D. Faltam G9.8, G10.2–G11, composição G12 e etapas D–G. A0 e A8 aguardam a bateria D. Destino de cada responsabilidade do SystemServer: Aether, hospedeiro, sob demanda pelo QGK ou omissão por contrato. Dono único por estado e SystemServer original como referência diferencial. Insumos: `closure.tsv` da AET-116/125 e medições da AET-168 [R6c](tasks/evidencias/169/consumidores-g10.md#r6c--parcel-das-recusas-próprias-planejamento-2112) seis pares históricos próprios Location/DropBox/UsageStats, 1/1, 42/fatal0. [G7.5b](tasks/evidencias/169/permissoes-g7.md#g75b--consulta-appops-própria-antesdepois-das-recusas-planejamento-2112) dois AppOps op43 próprios, MODE_DEFAULT, 1/1. [G11.17](tasks/evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano) urandom/null fstat local e EntropyMixer próprio 1/1 sem erro leitura, escrita negada; runner Android preparado. [G11.17a](tasks/evidencias/169/hibrido-g11.md#g1117a--medida-do-storaged-existente-no-restore-planejamento-2112) restore 1/1, storaged oferta/first e par vivo CPU3,438ms/footprint1,819MB. · 66/86 subtarefas | [AET-168](tasks/168-auditoria-servicos-system-server.md), [AET-119](tasks/119-substituicao-seletiva-componentes.md), [AET-125](tasks/125-qgk-servicos-sob-demanda.md), [AET-130](tasks/130-consolidacao-qgk.md) |
