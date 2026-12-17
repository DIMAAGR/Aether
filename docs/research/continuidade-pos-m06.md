# Continuidade do Pós-M06

Ao retomar, consultar [quadro](../../tasks/README.md), [dependências e saída](consolidacao-pos-m06.md), AGENTS.md e o estado local do Git. Última revisão em 17/12/2026, Mac ARM64, Android 15, 8 GB. Campanha aberta. M07 bloqueado.

## Ponto de retomada

**17/12 · [AET-138](../../tasks/138-wal.md#recuperação-do-counter-descartável)** · Controle instalado preservado. WAL aprovado no Counter temporário e recuperação de metadados em laboratório. Continuar com queda do escritor Android e autorização da AET-139. AET-140 deve medir a abertura do Health Connect antes de qualquer retirada.

**17/12 · 09bf01f, validação seletiva concluída.** [Preparação visual](../../tasks/125-qgk-servicos-sob-demanda.md#resultado-do-perfil-de-preparação) sem processo autorizado nem endpoint de app. Persistem três passagens ABX com 9, 3 e 0 mudanças, mediana das três durações de 7,31 s. AET-125 continua aberta. M00 3c8cb4ccab e CLI 49b8b17b0f passaram. AET-138 e AET-139 em investigação conjunta. Em v6-public de 49b8b17b0f, managed.stderr:5660 mantém EBADF em mmap do índice, antes de CleanupManager.verifyKnownUsers. Estudar concessão por volume, inode, duração dos mapas e truncamento. Não liberar mmap genérico. Validar o caso reproduzido e seus controles antes das regressões integrais.

### Etapa anterior

**17/12 · Consolidação seletiva e próxima investigação.** [AET-140](../../tasks/140-servicos.md#instalação-visual-e-áudio-lógico) em 43c6bbc e 107d35e. Instalação visual sem busca do coletor ausente e encerramento com retorno da fila de escrita. CLI 1a7ed01bf7 aprovada 3/3, M00 3558b89399 aprovada. Recompilar o DEX visual com sh tests/fixtures/framework-probe/build-direct.sh visual antes de reproduzir em outro checkout. A regressão integral M05/M06 ainda é necessária no próximo ponto transversal.

Investigar agora as três passagens de provision em src/core/app/activity.rs. Somaram 29,15 s de 52,42 s no temporário. Comparar as chaves ABX modificadas, seus escritores e o momento do primeiro desbloqueio com a evidência da AET-125. Uma passagem só pode sair com identidade, autorização, IME, confiança e persistência equivalentes em reabertura. A rota instalada continua dependendo do SystemServer. Uma amostra de 8,56 s não estabelece ganho nessa rota.

## Levantamento anterior

**Fase 1, investigação transversal.** O último lote já estava em validação seletiva ao chegar a instrução permanente. Não iniciar novas implementações até concluir o levantamento e planejar o conjunto. A próxima passagem deve cobrir abertura e autorização, recursos compartilháveis, memória e transporte gráfico em conjunto. Conservar a CLI e o caminho headless. Não pressupor daemon, UID comum ou confiança entre ambientes.

- Concluído com evidência histórica, AET-133. Manter [auditoria](counter_execution_audit.html) e o painel original. AET-030/031 e M06 não foram reabertos.
- Em andamento, AET-043/116/119/125/130/132 e os recortes de 134–143 descritos no quadro. Ainda falta fechar o grafo das dependências obrigatórias, retirar o ART auxiliar, separar a disponibilidade legítima de CE da prontidão global, comprovar WAL e Keystore e comparar as alternativas de apresentação e compartilhamento.
- A [série do Counter](../../tasks/137-gestos.md) separa janelas estabilizadas dos primeiros cliques. 89–114 ms com espera anterior não demonstram redução do custo do listener. A [reanálise e validação ao vivo](../../tasks/142-janelas.md) preserva a primeira recusa de resize, confirmação por geração e correção de foco.
- Controles completos anteriores à última alteração de descritores e JNI, M05 com M00 [42/42](../../tasks/evidencias/142/m05-c2a4d72a18.jsonl), M06 [44/44](../../tasks/evidencias/142/m06-fee3d7114d.jsonl). A bateria [2d86c3908b](../../tasks/evidencias/135/slice-2d86c3908b.jsonl) é seletiva, 361 Rust aprovados e 2 ignorados, foco, buffers, build e Counter público aprovados. Não extrapolar aos demais APKs.
- O histórico de mudanças inclui 46b78e8 (ANGLE), 5743342 (classificação de texto), 70dcfd4 (APEX), b7f888a (oráculo de recuperação), fce59c5 e 242072b (resize), 54b682c (foco da automação), 76f4b8b (replay). Preservar edições locais do autor no README, AET-132, materiais de pesquisa e site.

## Descobertas que determinam os próximos passos

1. Rastrear o chamador dos dois [pedidos ao Gatekeeper](../../tasks/evidencias/135/interest-2d86c3908b.log) pelo SystemServer. Há procura com códigos 2 e 1. Uma oferta sem despacho não permite retirar descoberta, morte nem autorização. Verificar a diferença entre transação enfileirada, resposta e uso. Cruzar com LockSettings, IVold e Keystore.
2. Seguir prepare_installer e complete_installer até onIdle e o despacho real em InstallActivityProbe. O shell conserva UID 2000, verifica PM e AMS novamente e exige autorização do Core. O cliente visual deixou de carregar a fila JNI. ART e a transição checkFinishBootingLocked permanecem. Separar os efeitos da fase 600 de diagnóstico, identidade e disponibilidade. Não pular controles de firewall para ganhar tempo.
3. Cruzar os PIDs dos pares v6-same e v6-distinct com o inventário público. Atribuir páginas por objeto e geração, incluindo compressão e swap. Não tratar RSS somado como memória exclusiva. Diferenciar workers do laboratório e da CLI.
4. Seguir o RGBX desde a fila Rust até Metal. A fila e o cache compartilham uma única referência de arquivo por alocação. O envio de direito, novo mapa no apresentador e shader ainda existem. A alternativa IOSurface e o compartilhamento entre aplicativos continuam hipóteses.
5. Registrar fontes, lacunas e matriz no quadro antes de passar à fase 3. Reproduzir primeiro com dados arquivados. Não iniciar regressões para cada frente.

## Reprodução

Executar da raiz conforme as fases e o roteamento de evidências. Os diretórios locais das suítes estão sujeitos à retenção. Usar os resumos versionados quando os traços brutos expirarem.

```sh
python3 tests/differential/visual_replay.py --only layout
python3 tests/differential/visual_replay.py --jobs 2
sh tests/fixtures/framework-probe/build-direct.sh visual
./target/release/aether test m06 --only v6-buffer --only v6-focus --only v6-public
./target/release/aether test m06
./target/release/aether test
```

Os dois últimos comandos são de consolidação, em sequência. O último inclui M00. Para reconstituir o lote 2d86c3908b usar target/differential/suites/m06/20261217-003100-2d86c3908b e o registro local de evidence-run 20261216-213059.7HzLfFhG. Nenhum trabalho em segundo plano é necessário à retomada.

## Última passagem de investigação

A revisão 0828d3f contém o recorte seletivo iniciado antes da instrução permanente. O [inventário de pares](../../tasks/144-compartilhamento.md) identifica 368 vidas supervisionadas em nove sessões. Os dois PIDs com 133 e 135 threads em Counter + Layout pertencem a managed. A captura não mede o custo marginal das páginas. AET-144 a 147 ampliam o quadro de 15 para 19 entregas. AET-133 permanece a única entrega integralmente encerrada desse conjunto.

**Sequência da leitura pendente.** Completar os arquivos e respectivos chamadores antes de declarar a investigação encerrada. Manter os apontamentos de versão das [auditorias de serviços](auditoria-servicos.md), [workers](auditoria-workers.md) e [entrada](auditoria-entrada.md).

| Frente | Ponto de partida no código | Prova ainda ausente |
|---|---|---|
| 134, 139, 140 | session.py:2514 complete_installer, HeadlessServer.java:93 onIdle, Android 15 UserController.java:721–854 | Isolar o efeito de cada transição e diferenciar retirada CE de simples demora de broadcast |
| 135, 132 | session.py:2481 prepare_installer, InstallActivityProbe.java launch e start, visual_request.rs:115 check_dispatch | Comparar todas as chamadas e erros do cliente UID 2000 com AIDL e Parcelable da revisão, inclusive troca de assinatura durante espera |
| 136, 144 | session.py:2581 exercise_readiness, binder/domain.rs, worker_inventory.py:20 group | Obter composição pública do segundo app e custo por página. Rastrear áudio lógico, Gatekeeper, saúde, netd, lmkd e linguagem de cada callback |
| 138, 139 | descriptors/volume.rs, descriptors/mod.rs mapping_source, memory/syscalls.rs map, IVold e Keystore | Identidade do inode, concorrência dos locks, truncamento, checkpoint e revogação sem liberar MAP_SHARED genericamente |
| 141 | session.py:692 stage_role_apex, m03.rs, PackageManagerService, libcore ClassPathURLStreamHandler | Diferenciar falta de recurso e erro estrutural de arquivo. Medir delta semântico de settings com e sem mudança de pacote |
| 119, 137, 142, 143, 145 | presentation.rs present_next, frame_reader.h aether_packet, android_window.swift receive e draw, HeadlessServer.visualInput | Correlacionar gesto, listener, invalidação, desenho, quadros, mapa, GPU, escala e encerramento. Comparar variantes A–D |
| 146, 147, 130 | visual_cohort.py pair, graphics_profile.py, tests/support/dashboard/src, counter_board.py | Escala sob pressão, fontes e relógios comparáveis, representação de indisponibilidade, atualização dos diagramas gerados sem perder os 14 anteriores |

No Android 15 de referência, UserController.finishUserUnlocked exige CE já disponível e estado corrente do usuário antes de mudar para RUNNING_UNLOCKED. Atualiza UserManagerInternal, termina o progresso, inicia persistentes e instala provedores antes do broadcast. Observar USER_UNLOCKED é distinto de conceder CE. A substituição do gatilho precisa preservar esses efeitos para consumidores que os exijam. O preflight de InstallActivityProbe exige o componente bloqueado no primeiro acesso. Isso também precisa de um caso legítimo para ambiente já autorizado antes de compartilhar infraestrutura. Não eliminar a segunda verificação de identidade.

### Próxima leitura após 988a761

[Dois chamadores da autorização](../../tasks/139-chaves.md#separar-descoberta-credencial-e-disponibilidade-de-ce) e [WAL](../../tasks/138-wal.md) reproduzidos nos logs de 2d86c3908b. Fontes Android 15 r1 lidas nos trechos relevantes em target/bench/post-m06/identity, links na AET-139. Continuar a revisão completa de armazenamento, política, flags Binder e ciclo de vida de credenciais. Prosseguir independentemente com a composição dos workers por domínio, rastreio de subgates e variantes gráficas. Fase 1 permanece aberta. Nenhuma bateria nova foi iniciada para o levantamento.

### Apresentação e clique

[Comparação visual e dados](../../tasks/137-gestos.md#onde-estão-os-190-ms) extraídos de quatro gravações. Cinco apresentações intermediárias por clique imediato e uma por clique estabilizado. [Cadência](../../tasks/145-transporte.md#cadência-nas-gravações-existentes) de 33,33 ms em 90/94 intervalos do Counter de laboratório e 7/7 de cada controle público curto. Hipótese a investigar com os relógios separados de produção, in_flight, submissão e apresentação. Verificar por que o primeiro drawable cai em dez das onze sessões, preservando o controle de teclado. Não há prova de ganho da remoção de um estágio da GPU.

### Workers e serviços lógicos

[Mapa por PID](../../tasks/136-workers.md#atribuição-pública-na-revisão-0828d3f) atualizado. [Áudio](../../tasks/140-servicos.md#áudio-e-conectividade-no-counter-público) ainda acionado pelo sistema. Correlacionar duração efetivamente amostrada e duração até coleta antes de estimar qualquer economia. Priorizar o caminho de managed, a transição do usuário, os 5 quadros intermediários e a composição repetida no segundo APK. No levantamento restante, identificar no código o acionador de cada uma das 146 entradas do inventário, completar leitura dos componentes e classificar os vínculos ainda inferidos. Não fechar por contagem de testes.

### Demanda observada em 2d86c3908b

[Fronteira estática e Binder](../../tasks/140-servicos.md#ativação-e-demanda-do-counter-instalado-em-2d86c3908b) cruzada com 146 locais ou classes de composição e 37 chaves do APK. O grafo omite inclusive NetworkManagementService. Revisar os objetos Binder retornados, chamadas locais e JNI antes de reduzir o conjunto. [Recuperação de instalações](../../tasks/141-reuso.md#instalador-em-reabertura) e [identidade do produtor](../../tasks/144-compartilhamento.md#limite-de-confiança-do-alocador) limitam reuso. A fase 1 continua aberta. A seguir rastrear controle de propriedade entre domínio, autoridade de janelas, compositor e apresentação, e dependências da autorização do lançamento. Não promover mudanças com base em ausência de eventos.

[183 intervalos do Counter](../../tasks/143-quadros.md#intervalos-consecutivos-do-counter) reconstruídos com as gravações da AET-137. A janela mantém uma submissão pendente até conclusão e apresentação. Investigar idade antes do envio e relógios de cada tentativa. O tempo após commit ainda inclui espera por apresentação. Sem evidência para antecipar recibos ou trocar o backend.

### Abertura pública e serviços sem consumidor

Após 0948494, [proxies do shell](../../tasks/135-cliente.md#fronteira-de-substituição-do-shell), [efeitos do despacho](../../tasks/134-prontidao.md#três-provas-distintas-na-abertura), [controles da CLI](../../tasks/132-caminho-run.md#controles-de-laboratório-ainda-presentes-na-cli) e [falhas anteriores ao processo](../../tasks/140-servicos.md#trabalho-disparado-pelo-modelo-de-dispositivo) investigados por leitura de fontes, dexdump e quatro logs existentes. As 40 falhas de criação Android não representam 40 processos adicionais. Rastrear origens de binding e broadcasts, consumidores de storaged e fronteira da política efetiva de IntentFirewall. A fase 1 continua aberta. Não há novo resultado de execução nem promoção. Comandos locais de derivação em target/bench/stage2/launch135, formatos, fontes e critérios de reprodução nas tarefas respectivas.

### Após a97593b

A [sequência privada e externa](../../tasks/139-chaves.md#prontidão-privada-e-falha-do-armazenamento-externo) revela uma exceção antes das notificações de usuário de IVold e storaged, inclusive no controle antes do segundo reset. Não remover proteção ou simular MediaStore. [Autoridade e logs](../../tasks/132-caminho-run.md#autoridade-e-mensagens-diagnósticas) e [leituras do APK](../../tasks/141-reuso.md#leituras-de-apk-com-donos-distintos) delimitam onde a integridade deve ser preservada. Próximo levantamento de fase 1 inclui a entrega de identidade a partir de installd, invalidação de concessões e autorização sensível de Keystore. Os resultados continuam derivados das execuções arquivadas.

### WAL após 9f4855a

[Trinta logs distintos](../../tasks/138-wal.md#verificação-de-usuários-interrompida) com falha de reconciliação de seriais no construtor do gerenciador de chaves recuperáveis. AET-138 em investigação, requisito de aceite integrado da prontidão, independente do desenvolvimento da AET-139. Verificar o ciclo de locks na plataforma e o limite de redução do arquivo com páginas vivas. A duração do construtor não indica ganho de segundos. O principal custo continua na composição do servidor antes de package e activity.

### Servidor e VM auxiliar após e4860b1

[CPU do servidor](../../tasks/136-workers.md#trabalho-do-servidor-até-o-retorno-do-cliente) e [sobreposição do shell](../../tasks/135-cliente.md#quanto-custa-a-espera-da-vm-auxiliar). Em af42 o shell permaneceu com cerca de 101 MiB de footprint e quase sem CPU durante parte do boot enquanto managed acumulou 5.398 ms de CPU. Não equiparar duração de espera a economia. As amostras atuais do servidor já somam mais de um milhão de chamadas Mach por abertura. Investigar a distribuição por etapa antes de atribuir a uma primitiva. O levantamento não mudou os perfis nem disparou uma bateria.

### Lote de prontidão privada · AET-132, 134, 139 e 141

Levantamento fechado para a entrega de estado de installd. [Acionadores de serviços](../../tasks/140-servicos.md#origem-das-tentativas) permanecem fora da migração até provar equivalência. A prova anterior dependia de stdout, stderr e leitura integral de CreateArgs. Planejamento do lote sob ADR 077, sem alterar AIDL ou fabricar CE.

1. Producer Rust installd/mod.rs serve após registro e layout real, create individual e em lote após status Ok. Um canal exclusivo por geração, sem novo worker, log, arquivo persistente ou singleton. Vincular dispositivo e inode do volume, pacote do catálogo, usuário, flags, SDK, UID e inodes CE/DE. Não aceitar campos de intenção do APK.
2. m03::installd transfere apenas no reopen público. Rejeitar alias de fd. session.py start_installd substitui espera por texto e leitura de layout. supervise_ui consome uma vez antes da admissão, preserva flock, contexto, assinatura, hash, IVold e Core. Sem fallback em erro. Controle LAB permanece no contrato anterior.
3. Matriz antes da bateria: produtor individual/batch, erro e flags parciais, canal alheio, morte, silêncio, duplicação, truncamento, troca de diretório, replay e log forjado. Exigir zero admissão indevida e zero leitura dos dois logs para as decisões migradas em qualquer filtro. Executar em paralelo casos offline independentes, depois Counter público isolado com registro de custo até processo e apresentação, comparar com 2d86c3908b. Repetir apenas falhas antes da consolidação M05/M06/M00. Não inferir ganho de startup por eliminação de leituras. Reverter produtor e consumidor juntos se houver divergência. WAL, Keystore, ART auxiliar, HOME e WMS continuam abertos.

### Confirmação privada entregue · próxima investigação

[Produtor, supervisor e resultados](../../tasks/139-chaves.md#confirmação-privada-de-installd). 18 testes Python, 27 Rust, Clippy, Counter público 2/2 e M00 aprovados. Sem ganho demonstrado. Investigar no mesmo relógio os 598 ms adicionais entre spawn e Metal em ebf7e99a99, comparando 2d86c3908b e demais amostras. Separar VM, buffers e apresentação. Não atribuir a uma mudança por uma única abertura. A aprovação transversal de M05/M06 permanece pendente. As obrigações de 134–147 continuam no Pós-M06.

[Cinco sessões após spawn](../../tasks/145-transporte.md#do-processo-à-primeira-apresentação) localizam a variação antes da recepção do primeiro buffer. A marca core.visual.attached é de posse do PID. Investigar o intervalo até o attach Android, sem misturar instantes de relógios diferentes. Detalhes de reprodução na AET-145. A hipótese de gargalo de GPU para a variação entre essas duas sessões perdeu força.

### Após 0b8535a · AET-135 e abertura temporária

[Provas do cliente e provisionamento](../../tasks/135-cliente.md#verificação-da-rota-pública). Seis chamadas Java Binder do shell na abertura pelo catálogo, antes oito. As amostras até Metal de 9,088 e 8,605 s não isolam desempenho do navegador nem da mudança. Corrigida a chamada órfã de um experimento retirado. 2f49410cd9 validou CLI por nome e caminho. M00 8cb588d1a5 passou. O novo v6-temporary é sequencial, usa as mesmas fixtures e soma uma cobertura ao plano M06. Preservar o lote anterior de 44 casos como histórico. Próximo levantamento inclui o corte de 3 sessões de preparação, o ART auxiliar e a prontidão protegida. Não dispensar as regressões integrais M05/M06 no ponto de consolidação transversal.
