# G9.8 · Encerramento da atividade

[AET-169](../../169-quickcore-autoridade.md) · macOS ARM64, Android 15 r1. A captura do Counter registra activityDestroyed (7) e nenhuma scheduleExit no [inventário](binder-count-capture-g9.tsv). O protocolo Rust de visual_request.rs 270–313 confere geração, dono e PID nas etapas A, F, D e distingue L. A saída é responsabilidade de app_worker.rs 152–187 com terminate_and_wait, prazo e status. Esse contrato ainda precisa de ligação ao QuickCore.

**Leitura de referência.** ActivityThread.java (SHA-256 3a6995ab5f30c750, cópias de home-ab-119 e m05-audio), 1385, 2419–2424 e 8705–8707. scheduleExit solicita o fim do Looper e a saída do laço em main leva a uma exceção. AMS 4634–4650 e 17804–17821 distingue o processo externo. Não usar scheduleExit para simular o encerramento bem-sucedido do worker. Preservar prazo, status e inspeção de falhas fatais do ADR 084.

## Drenagem da atividade (G9.8a)

O modelo distingue activityDestroyed da perda de IApplicationThread, da falha no envio e do fim prematuro do transporte. Envio interrompido deixa de avançar o ciclo. O controle da conversa r1 confirma liberação única após a destruição. Os negativos verificam cookie alheio, morte repetida, falha em bind e EOF. Nenhum desses testes observa a saída de um worker.

19/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (605 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 235503.yuacbCzy, 235503.Xe0iO7Sr, 235543.fSwLmm6i e 235553.IYVnezeZ. Saídas zero. Sem boot ou aceite.

## Pedido de encerramento do proprietário (G9.8b)

Um pipe privado por lançamento leva um único pedido de encerramento ao laço Binder existente. O descritor de escrita fica com o supervisor. HostEvent usa o prazo da composição após o pedido de pausa. A conversa capturada agora passa pelo pipe. PID errado, segundo pedido, EOF, cancelamento durante pausa, pedido prematuro e prazo vencido não confirmam drenagem. O método run_until_destroyed verifica o resultado do laço e da drenagem. Falta o vínculo ao worker da sessão QuickCore.

19/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (606 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 235703.wGesgvUS, 235703.ImC5jLF7, 235741.nQyfPlhB e 235751.Ko1T84Zv. Saídas zero. Sem boot ou aceite.

## Confirmação consumida pelo worker (G9.8c)

O modelo de encerramento entrega uma confirmação de destruição vinculada ao PID e à sequência de início. A autoridade é consumida. Um filho local /bin/sleep resistiu às recusas por PID e sequência errados, teve SIGTERM verificado na operação correta e não foi aceito novamente. Reutiliza terminate_and_wait, com prazo de 12 s. A prova combina o aviso final capturado com um filho de laboratório. A operação ainda aguarda o supervisor QuickCore em G12 e não substitui o controle da referência. Os quatro comandos iniciaram em 19/12.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (607 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 235908.Kw8xi3z4, 235908.7pOD9TSG, 235946.Tzze3gJU e 235955.vbW1GE7x. Saídas zero. Sem boot ou aceite.

## Posse do processo até a drenagem (G9.8d)

A abertura direta entrega processo, app e atividade juntos e só admite saída ordenada com a confirmação da mesma geração. A autoridade confere o filho antes do registro e ao entregar a capacidade de encerramento. O teste usa /bin/sleep, NOTE_EXIT e um par privado para distinguir PID e sequência divergentes, morte anterior e EOF na resposta ao registro. Nenhum deles anuncia prontidão. O guarda coleta o filho em falhas. Falta ligar ao domínio em produção.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (646 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 081039.YzOlY8FX, 081039.Zf1ymxsE, 081102.9fOhUGLe e 081109.Vomh6tEW. Saídas zero. Sem boot ou aceite.

## Saída antes da associação Binder (G9.8e)

A saída do único cliente visual do domínio hospedado revoga o display mesmo antes do primeiro pedido Binder. A autoridade observa o mesmo leitor de desconexão do compositor e a capacidade de encerramento no poll existente, com o prazo de drenagem. A vista fraca recusa a publicação perdida e o atendimento após revogação. Sem monitor adicional ou ação no produto gerenciado. Controles de HUP concomitante, revogação explícita, queda do dono e prazo. Primeira compilação do teste recusou unwrap de PipeError sem Debug (081301.e88ox9pt, 081306.ulivJuss e 081310.ArpMekj1), corrigida pela conversão local para io::Error.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (647 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 081314.TxhlbjFl, 081314.8eB3GKY3, 081336.UwTwGtTx e 081340.9y1Dr0w7. Saídas zero. Sem boot ou aceite.

## Supervisão da janela AppKit (G9.8f)

O supervisor associa o PID ao recibo inicial, encaminha apresentação e resize pelo canal privado do worker e pede finish após o último quadro. Mantém a ponta de controle durante a retirada da atividade. A perda da janela interrompe a sessão. Controles com pipes e processo local, sem executar Swift.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (673 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 092146.30xJd08p, 092146.vqCmlyHS, 092225.I8I9M39s e 092234.TkKWMCpq. Saídas zero. Sem boot ou aceite.

## G9.8g · Identidade na retirada

20/12 · push_binder exporta o controlador com contexto de segurança. context_transport.rs 1560 zera o PID de oneway. Assim como nos demais nós visuais, a autoridade confere sessão ativa, UID, contexto visual e vigência do display antes dos callbacks. Pausa síncrona continua com PID, exige apenas o objeto correspondente ao token. Retirada anterior e corrente usam a mesma fronteira. Sem PID de processo em argumentos ou tolerância a contexto ausente. As fixtures de transporte agora representam PID zero apenas em notificações e SID visual inclusive no comprovante de retirada.

Mac ARM64 release em ~/.local/share/aether-context-tools/logs/run-20261220-194052.b93V8PYb, activity::authority 28 aprovados, um ignorado. 194116.OmFwfCRe falhou por omissão de AETHER_HANDOFF_REFERENCE no comando. Repetição com os dois insumos de G12.4ah em 194153.izyO5tPD passou (Calculator, captura 160123), transporte de notificações em 194154.wtU3u1R7 passou. Clippy com e sem keystore 194116.jijBjTtm e 194154.3OrBKgCh passaram. Testes locais, não demonstram a retirada real de D.

## G9.8h · PID direto da admissão à coleta

20/12 · Mac ARM64. Com registro completo, direct_domain cria o fluxo exclusivo antes da composição. RunningActivity emite activity.spawn do filho após admissão com execução ainda retida. activity.reaped só sucede à confirmação da autoridade e à coleta pelo supervisor. session.core.collected continua posterior à junção da janela e do domínio, inclusive nos erros. Sem escrita adicional quando o registro está desativado. donos_g11 exige PID idêntico ao de attach e ao da amostra, ordem e tempos. S/H já usam o PID de activity.spawn para atribuir o attach. Séries G devem usar build posterior a 82. Logs locais run-20261220-201252.gSspGgHG (104 testes de composição passaram, 9 ignorados), 201311.CiMHbaiV e 201312.CJBAnrr0 (6 de séries e 10 de donos), 201352.sowDDTsd e 201403.qOKcaWxg (Clippy com keystore e padrão). Exercício real continua em D.
