# G9.8 · Encerramento da atividade

[AET-169](../../169-quickcore-autoridade.md) · macOS ARM64, Android 15 r1. A captura do Counter registra activityDestroyed (7) e nenhuma scheduleExit no [inventário](binder-count-capture-g9.tsv). O protocolo Rust de visual_request.rs 270–313 confere geração, dono e PID nas etapas A, F, D e distingue L. A saída é responsabilidade de app_worker.rs 152–187 com terminate_and_wait, prazo e status. Esse contrato ainda precisa de ligação ao QuickCore.

**Leitura de referência.** ActivityThread.java (SHA-256 3a6995ab5f30c750, cópias de home-ab-119 e m05-audio), 1385, 2419–2424 e 8705–8707. scheduleExit solicita o fim do Looper e a saída do laço em main leva a uma exceção. AMS 4634–4650 e 17804–17821 distingue o processo externo. Não usar scheduleExit para simular o encerramento bem-sucedido do worker. Preservar prazo, status e inspeção de falhas fatais do ADR 084.

## Drenagem da atividade (G9.8a)

O modelo distingue activityDestroyed da perda de IApplicationThread, da falha no envio e do fim prematuro do transporte. Envio interrompido deixa de avançar o ciclo. O controle da conversa r1 confirma liberação única após a destruição. Os negativos verificam cookie alheio, morte repetida, falha em bind e EOF. Nenhum desses testes observa a saída de um worker.

19/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (605 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 235503.yuacbCzy, 235503.Xe0iO7Sr, 235543.fSwLmm6i e 235553.IYVnezeZ. Saídas zero. Sem boot ou aceite.
