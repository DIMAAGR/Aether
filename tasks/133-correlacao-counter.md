# AET-133 — Correlação causal do Counter instalado

**Marco de aceite** · [M07](../docs/roadmap/roadmap.md#provas-incrementais)

**Concluída no recorte de correlação do Counter em 16/12/2026** · M07 · QuickCore e apresentação · depende de AET-032/033 e dos marcos de AET-043/132. Alimenta 119/125/130.

O mapa manual identifica o caminho provável. A contagem de quadros não distingue uma repintura do efeito do clique. Relacionar a entrada pública, a sessão, PID, gesto e drawable sem modificar o APK ou expor dados de outras janelas. AET-043 mantém o profiling geral, AET-119 mantém a autoridade de janelas. Aqui o produto é uma prova reproduzível por gesto e um quadro navegável.

## Matriz preparada antes da execução

- [x] Build release comum e variante opt-in. Revisar seleção por digest instalado, diagnóstico completo e duração limitada. Recusar escopo inválido. Sem injeção global ou captura de tela do usuário.
- [x] Unitários offline do correlacionador. Recusar eventos ausentes, duplicados, trocados, evidência adulterada e sessão incompleta.
- [x] Integração em série, Counter AET-069 instalado. Verificar autorização, primeiro quadro, foco, dois pares down/up, Count 0 → 1 → 2, fechamento, revogação e coleta completa. Manter referência Android independente.
- [x] Medir entrada até apresentação e recibo em relógio comum. Separar efeito do OCR, esperas e CPU do encaminhamento. Indicar lacunas JNI, Binder e escalonamento. Comparar coleta ligada/desligada com a mesma retenção.
- [x] Confrontar mapas navegáveis com arquivos brutos, conferir agregações, ligações e limites. Regressões M00/05/06 no ponto de consolidação.

## Execução e reversão

Compilar com keystore e, em separado, counter-audit. O build.rs isola a fixture Swift. launch_visual_with_logs inicia o relógio, supervise_preview limita e encaminha o pacote validado. CounterClicks lê somente a faixa do drawable próprio e dispara NSEvent local após recibo. Rejeitar clique externo, perda de foco ou timeout como prova. Captura global e alteração do listener mudariam o escopo. OCR pode errar e impor custo, preservar recortes e comparar com controle. Para reverter, recompilar somente com keystore. Preservar as evidências anteriores e invalidar medições se mudar APK, ambiente, relógio ou apresentador.

**Experimento gráfico H1.** Custo de preparação de janela no caminho do quadro. Em variantes diagnósticas idênticas A (tardia) e B (prévia oculta), alternar ABBA, manter autorização prévia, renderer, verificador e retenção. Comparar ms de bloqueio, primeiro quadro, total CLI, eventos, descartes, CPU parcial, wakeups e footprint. Rejeitar exposição antes do pacote, perda de foco, falha de revogação ou alteração de geometria. Amostra exploratória sem promoção automática.

## Consolidação H1

Decisão condicionada à bateria integrada. Aplicar a preparação oculta somente ao apresentador hospedado criado após attach. Abertura do headless não adquire AppKit. Validar sequência, dimensões e mapeamento antes de ordenar a janela. Reversão em build.rs removendo a definição AETHER_HOSTED_PRESENTATION e revertendo a exigência correspondente de preparação antecipada na prova v6-public, sem retirar os testes de contrato.

Matriz antes da consolidação · controles de relógio e diagrama offline, build dos dois perfis, replay dos gestos ABBA, M06 integral com identificação de foco indevido e presença de automação em v6-public, controles de tamanho, comando antes do primeiro quadro, propriedade de cena, consumidor perdido e revogação. Em seguida M05 local, host, custódia, paralelismo e baseline M00. Não somar casos bloqueados. Limitar jobs, manter apenas um laboratório ativo e reaproveitar os builds.

### Retirada sem finish · regressão de consolidação

9bf3ece27d, 41/43. v6-loss (21faa2df) e v6-loss-distinct (d8bbe50c) falharam por expiração de drain_packages. Após visual.guest.lost, observe_close não envia ação 9. HeadlessServer.visualInput lia o byte P como cabeçalho e aguardava 12 bytes. O bloqueio precede a execução do handler de gravação. Corrigir no limite de pacote do pipe exclusivo do supervisor. O compositor não pode enviar P. Consumir uma única vez e executar o mesmo handler após soltar todos os locks. Não atribuir finish ao produtor perdido, manter falha 5 e SIGKILL do controle, recusar ausência ou duplicação de marcador, exigir coleta e foco do par saudável. Pin do DEX reproduzido com a mesma toolchain e comparação do cliente e worker. Repetir somente os dois casos e depois toda a bateria. Reversão conjunta da fixture, pin e parser. Preservar a exigência de drenagem e a reprovação em caso de perda sem retirada.

## Checkpoint de reprodução em 16 dez. 2026

[Quadro interativo local](../docs/research/counter_execution_audit.html) · [Processos e memória](../docs/research/auditoria-workers.md) · [Serviços e armazenamento](../docs/research/auditoria-servicos.md) · [Entrada e apresentação](../docs/research/auditoria-entrada.md). O quadro usa arquivos versionados. A abertura em WebKit local confirmou navegação, expansão, filtro, três imagens e 223 arestas (190324.eCznscR5). Regenerar com `python3 tests/differential/counter_board.py` e testar com `python3 tests/differential/counter_board_test.py`. As linhas do mapa histórico referem-se à revisão indicada nele.

- 08fe22a14a · Counter instalado, perfil público, medição inicial pós-parsing 10.959,107 ms. 35ab · dois cliques em sessão separada. 184343.cEtCGQ61 · replay da [sequência ABBA](evidencias/043/133/window.jsonl), todos os oito cliques conferidos com a cena. Em cada sessão houve um descarte. Tempos de primeiro quadro em ms de 383,620 / 115,940 / 115,685 / 345,543. Diferença das medianas 248,769 ms. Amplitude A 38,077 ms e B 0,255 ms. Dois pontos por variante não medem cauda. A janela ainda custa 225–306 ms fora do trecho bloqueante em B.
- 9bf3ece27d · [comando público](evidencias/043/133/public-9bf3ece27d.jsonl), build keystore sem instrumentação de cliques. Primeiro quadro 130,793 ms desde o pacote, 8.766,849 ms desde a entrada no comando. O teste da janela oculta passou. A variação anterior à criação da Activity impede atribuir o delta global à janela.
- Correção independente da retirada · DEX visual 064fa05b reproduzido com Java 25 e build-tools 36.1.0 em 190521.VsdUQnTx. Cliente e worker mantiveram os hashes. Teste host `sh tests/differential/visual-protocol.sh` aprovado em 190527.M2daSn8w. Novo traço Java opt-in verifica TID, PID alvo, gesto e relógio interno com `python3 tests/differential/counter_clicks_test.py` (190552.YQyr39hw). O tempo de injeção síncrona inclui execução e espera.
- A seleção de entrada reside em [activity.rs](../src/core/app/activity.rs#L217), a validação de identidade e escopo em [visual_request.rs](../src/core/app/activity/visual_request.rs#L192) e o primeiro mapeamento em [android_window.swift](../src/platforms/macos/android_window.swift#L467). A função [visualInput](../tests/fixtures/framework-probe/HeadlessServer.java#L178) usa o mesmo contrato em atividade normal e em falha.

### Comandos locais

Requer a instalação admitida do Counter e um Mac com display ativo. Não provisionar ou atualizar o APK ao repetir a medição. Registrar saída, erros e status de cada comando. A instrumentação muda o custo e o tempo entre cliques.

```sh
cargo build --release --locked --features counter-audit
AETHER_COUNTER_CLICKS=1 AETHER_COUNTER_PREPARE=1 target/release/aether run counter -l --hold 25
python3 tests/differential/counter_clicks.py "$SESSION" --relay "$STDOUT" --require-dispatch
cargo build --release --locked --features keystore
target/release/aether test m06 --only v6-loss --only v6-loss-distinct
```

Atribuir SESSION e STDOUT ao diretório da evidência indicado pela CLI e ao stdout bruto do mesmo comando. Alternar AETHER_COUNTER_PREPARE em 0,1,1,0 e fornecer os quatro diretórios de evidence-run a tests/differential/counter_window.py. Para o modo público, não definir as duas variáveis. A recompilação keystore remove a fixture de OCR. Não usar uma sessão com perda injetada como amostra de latência.

**Segundo diagnóstico** · 1686096a70. A fila foi drenada em 66384 e a prontidão retirada. A autorização A/F/D do QuickCore ainda recebia EOF após attach em lugar de uma observação explícita de perda. Distinguir terminal L com geração e PID conferidos, após A ou F, sem transformar perda em D. Retornar falha de filho ao chamador. Recusar L antecipado, perda de outro PID, geração retirada e EOF truncado. Não aceitar perda de filho vivo no supervisor. Repetir unitários, os dois pares e a bateria de consolidação.

### Integração com o QuickCore

O terminal L do canal privado consome a concessão após A ou F. O adaptador exige que o filho tenha saído. No Rust, o mesmo PID, geração, identidade do volume e arquivo instalado continuam obrigatórios. A rotina de autorização devolve OwnerLost. A CLI devolve falha do filho, nunca sucesso. Embora a fila de pacotes seja drenada e os recursos sejam retirados, a sessão perdida não fornece uma prova positiva do ciclo. Testes de protocolo 190924.KGDnLYLm e 190925.2iAagEjN. Seleção b347749c71, 7/7 com os dois pares negativos, incluindo confirmação de foco e clique no sobrevivente.

[Segundo controle público](evidencias/043/133/public-c9fe61fcb2.jsonl) · CLI até Metal 11.020,965 ms. Entre preparação e spawn 8.414,516 ms. Preparação oculta 901,298 ms, bloqueio de exposição 23,392 ms e pacote até apresentação 113,729 ms. O primeiro controle público foi mais rápido de ponta a ponta mesmo com exposição um pouco mais lenta. A abertura segue acima das metas. Preservar a validação separada do ganho local.

[Perfil de memória af42](evidencias/043/133/memory-af42.json) · [quatro eventos no TID 6](evidencias/043/35ab/dispatch-a1b6.json). O painel agora inclui 14 diagramas. Corrigida a escala da faixa de injeção em ns após falha do teste de limites. Rerun 191455.RuvxRqmD 3/3 e WebKit 191455.EgJ5XjEo. Fontes do gerador em tests/differential/counter_board.py e counter_board.html. As capturas da segunda sessão usam os mesmos PNGs de 35ab, verificados byte a byte. A amostra af42 e A/B usam builds diferentes. Não agregar latências entre esses perfis.

## Aceite delimitado em 16/12/2026

5/5 grupos da matriz verificados. [M06 c9fe61fcb2](evidencias/043/133/m06-c9fe61fcb2.jsonl) 43/43 em 191428.AofaHCO6. [M05 62835fb34e](evidencias/043/133/m05-62835fb34e.jsonl) 42/42 em 192134.n615aoeu, incluindo a baseline M00 tests/verify.sh. Clippy aprovado após corrigir a sequência AFD, Rust com Keystore 357 aprovados e dois ignorados. A referência Android foi o oráculo já fixado, sem nova sessão Android. O painel preserva as lacunas de medição.

[Eventos e recibos de retirada](evidencias/043/133/withdrawal-c9fe61fcb2.json). As quatro sessões dos dois pares recolheram 44/44 processos do laboratório cada uma. Cada perda injetada exigiu kill de preview pelo supervisor, identificado no evento de coleta. Nos sobreviventes, nenhuma retirada forçada. A perda não recebeu F ou D. Ambas as sessões saudáveis voltaram a receber entrada. No caminho público a contagem é 17/17. Após a bateria, nenhum executável de aplicação, janela ou diferencial do Aether permanecia em execução. Dez lotes sob retenção.

**Limite do aceite**. A correlação confirma a entrega e a mudança observável. Custos exclusivos de listener, invalidação, ART, JNI, filas e escalonador continuam na AET-043/095/097. AET-119 mantém a transferência de autoridade. AET-125 mantém a remoção da barreira WMS/AMS e as provas WAL e IKeystoreAuthorization. AET-130 mantém ativação e retirada por consumidor. A aprovação desta tarefa não encerra a campanha estrutural.

Os dois casos ignorados pela execução genérica exigem insumos específicos. O catálogo foi executado separadamente com os quatro APKs assinados, 192615.KChuW3g0 1/1. O teste de interrupção de importação exige os três descritores do supervisor e foi acionado no caso interrupt do M05, com falha intencional de publicação e recuperação verificada em recover. Não registrar uma segunda aprovação unitária pela interrupção.
