# Autoridade de janelas e remoção de órfãos

Plano de [revisão](revisao_display_authority.md) em edec7810, paridade dos arquivos confirmada em 3cd33622. Cada prova extrai o método de produção para rustc avulso, com estado, destinatários e falhas sintéticos. Rodar em série com `evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_authority.DisplayAuthority.test_size'`, trocando apenas o sufixo conforme a linha.

| ID | Sufixo | Exigência |
|---|---|---|
| DA1 | size | Uma alocação de payload por forma, mesmos bytes de tamanho inteiro e meio, sem objetos |
| DA2 | focus | Duas e três serializações com quatro e cinco destinatários, sem reenvio quando estável, registros independentes e continuação após erro |
| DA3 | sweep | Cinco consultas em cinco IDs, respeitar observador compartilhado, substituto órfão e ordem de descarte |
| DA4 | sessions | Seis consultas em seis sessões após revogação, mesma ordem de descarte e repetição sem nova retirada |

## Resultados de 29/12/2026

macOS 27.0 em Apple Silicon, Python 3.11.6 e rustc 1.100.1, edição 2024. Cada célula indica o sufixo do diretório local `~/.local/share/aether-context-tools/logs/run-20261229-`, com saída integral e código. Cada Red falhou na última asserção de custo com código 1. Green e Refactor passaram com um caso por execução e código 0.

| ID | Red | Green | Refactor | Observado antes → depois |
|---|---|---|---|---|
| DA1 | 011713.Uslbzeo7 | 011736.EkKXtLr3 | 011804.NN5lqNuX | 2 → 1 alocação em cada forma |
| DA2 | 011715.JbUksGiD | 011738.uxMGXGFn | 011807.9cMxY50n | 4 e 5 → 2 e 3 serializações |
| DA3 | 011715.iHXPsh9m | 011738.UPnXLjOa | 011807.ee9Bz1jA | 9 → 5 consultas a process |
| DA4 | 011716.zs9JIIFD | 011739.6n0GIdNi | 011808.uhvdN9Zq | 13 → 6 consultas a process |

Green escreveu diretamente o aviso de tamanho no vetor entregue a Parcel. O foco só monta uma mensagem por identidade observada e transição. A entrega final consome os vetores originais e cada destino anterior recebe cópias independentes. Ambas as varreduras avançam no item vivo e mantêm o índice na remoção. O Refactor explicitou o formato opcional e os motivos pelos quais o prefixo continua válido em cada método. Se released ou forget passarem a revogar processos ou permitir reentrada, reavaliar as duas varreduras antes de mudar o contrato.

O piloto extrai Writer, Reader e os auxiliares de escrita de Binder, mede os registros de offset e usa um transporte sintético. BrokenPipe no envio a 22 e NotFound ao esquecer 22 são falhas intencionais. Os efeitos seguintes permanecem ordenados. A contagem de alocações cobre chamadas novas ao alocador com fila de envio pré-reservada. Não mede o custo do transporte ou o tempo de uma sessão Android. Continuam as buscas de última referência compartilhada.

Verificação local com RTK, buscas por fonte e processamento por Context Mode. O sufixo de testes de window_manager.rs permaneceu idêntico a edec7810, window_id.rs não contém bloco de teste e window_authority.rs permaneceu integralmente idêntico. Diferença sem erro de espaços. Sem Cargo, regressão ou execução diferencial nesta etapa.
