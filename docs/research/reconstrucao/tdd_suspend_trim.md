# AET-165 · Memória do último bloqueador

Plano em 78652be7. O caminho `binder/context_transport.rs::Blockers::change` despacha a operação já admitida para `SuspendBlockers::change`, diretamente ou por `ObservedBlockers::change`. Contrato e riscos em [inspeção](gates.md). O limite de 64 nomes inclui o bloqueio de autosuspend identificado pela chave vazia. O dono mantém uma única assertion para todas as chaves. A última saída só pode descartá-las depois de confirmação do host, pois uma falha precisa ser repetível.

Hipótese de custo. Retirar o último elemento pode deixar um nó da árvore de nomes alocado até o Drop do endpoint. A amostra publicada só mede recursos nativos. Contar saldo de bytes alocados antes de fechar a conexão, com o tipo real da coleção, desde a primeira aquisição até a última saída. No caminho observado usar callback sem alocação. Não confundir saldo pedido ao alocador com RSS. Sem chamada a API de energia real no instrumento de custo.

R165-ST1 e ST2 em `tests/reconstrucao/suspend_trim.py`. Exigir saldo zero com uma ou 64 chaves, inclusive na segunda geração. Antes da saída, uma recusa de Trim não pode fazer I/O, alterar a geração ou remover nomes. Injetar erro nativo ao liberar a última chave e checar possibilidade de repetir. Na ausência de consumidores, um Trim local repetido deve ser idempotente. Manter o estado dormente ao consultar. Não abrir comando de controle pelo diário, CLI ou Settings. Reversão localizada no dono se uma liberação interrompida perder estado ou os recibos mudarem. Repetir SUSP e INS nos pontos afetados.
## Resultado

28/12/2026, macOS 27 arm64, rustc 1.100.1, Python 3.11.6. `python3 -B -m unittest tests.reconstrucao.suspend_trim.SuspendTrim.test_NOME` com evidence-run por seletor. Prefixo `run-20261228-`. A prova ST3 separou o contrato de decisão das duas provas de saldo planejadas.

| Caso | Red · saída 1 | Green · saída 0 | Refactor · saída 0 |
|---|---|---|---|
| ST1 capacity | 231542.9cppsupm | 231703.3rdJHp3E | 231722.REDBanuh |
| ST2 observed | 231545.Si7gwWaE | 231704.bwEUc35p | 231723.JZtUngPZ |
| ST3 decision | 231545.ZerZe7uJ | 231704.KMZj5KfG | 231723.8vg634yT |

ST1 mediu 280 bytes retidos em cada ciclo de 1, 64 e 1 nomes. ST2 mediu também 280 depois da recuperação de erro e na segunda geração. Ambos passaram a zero com o endpoint aberto. ST3 primeiro não compilou pela ausência de `trim`. A nova decisão recusa se há assertion ou chave, aceita repetidamente quando vazio e não chama o host. Após a confirmação da última saída, o dono substitui a árvore vazia pelo valor inicial. O caminho ativo com várias chaves não reconstrói o conjunto. A contrapartida é readquirir o primeiro nó na próxima geração. O observador recebe as mesmas sete linhas no piloto com falha, sem publicação de uma saída antes do sucesso.

Repetidos SUSP1–3 em 231724.CQAoCwj8, 231724.9EICWQuP e 231725.d8Xh3cI5. A montagem do contador ganhou a operação is_empty da coleção, sem alterar expectativas. INS1–3 em 231725.IvclVaNY, 231726.0hthNSBd e 231726.ziOMFTP0. WIRE5 em 231737.8hFRDnan com IOKit e nove linhas interpretadas pelo Admin, dois endpoints e controle de perda. Todos com saída zero. Não se mediu memória do processo inteiro nem se conferiu ao Inspector poder de atuar no broker.
