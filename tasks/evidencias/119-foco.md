# AET-119 — Primeira fronteira de foco no M05

15 dez. 2026, árvore sobre 3d107a2, M3 macOS 27.0, ART 0004 e APK próprio API 35 de hash 6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826. Mesmo ambiente e cliente shell de 119-home. Reproduzir com launch-app e observe-locked de session-companions.sh. Conferir os JSONL com home-report.py normal e locked.

## Referência funcional

Em 756be9db o listener confirmou a janela da camada 50, houve bootFinished e o compositor submeteu o foco ao InputFlinger. A shell observou o desbloqueio em cinco consultas. O processo 1461 produziu os sete eventos esperados, idênticos à fixture e às duas capturas anteriores no Android de referência. O supervisor verificou 44 saídas e nenhuma por SIGKILL. A sessão agregada saiu com código 1 por 34 recusas de áudio.

Em a11bbfee, após 45,008 s de consultas, o usuário continuava bloqueado e o componente indisponível. Nenhum processo de HOME, alocador ou APK. Supervisão de 40 saídas sem SIGKILL. Código 1 por 33 recusas de áudio. Nos dois cenários houve cinco recusas esperadas de intrusos e seis controles de revogação.

## Limite da prova

A alteração extraiu a decisão local sobre o destino de foco, incluindo cancelamento e consumo único. Os testes Rust exercitam ausência de ouvinte, ambiguidade, pedido concorrente, perda de camada, troca de PID ou token e confirmação. A sessão hospedada mantém WMS original e não comprova recebimento do evento de foco pelo aplicativo, operação sem WMS nem fechamento do M05. A comparação do ciclo usa as capturas já existentes do Android.
