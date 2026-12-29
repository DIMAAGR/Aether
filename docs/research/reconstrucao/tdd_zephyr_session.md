# AET-250 · Demanda e encerramento em Zephyr

Base 7beafa17. [Investigação inicial](zephyr.md) e [contrato da tarefa](../../../tasks/250-apresentacao-controle.md). Nenhum novo mecanismo de autorização ou configuração. A sessão é um valor Copy. Ela não é proprietária de Metal nem substitui a posse do produtor. O Gate atômico é uma unidade interna de teste sem consumidor de produção encontrado. Não usá-lo como evidência de ativação do runtime da AET-165.

| Seletor de `tests.reconstrucao.zephyr_session.ZephyrSession` | Critério |
| --- | --- |
| R250-ZS1 test_demand | Na retirada do cliente evitar consulta de pressão e de apresentador. Pedido inválido não inicializa. No byte D ler uma vez, preservar os bytes no socket e aplicar orçamento. Sem criar worker. |
| R250-ZS2 test_terminal | Intercalar a liberação entre leitura e conclusão da inicialização para êxito e falha. Released é terminal. Há uma só aquisição concorrente. Uma falha sem liberação permite nova tentativa. |
| R250-ZS3 test_release | Componente já liberado não impede soltar os restantes. Não iniciar recursos depois de encerrar a sessão. Preservar rejeição no segundo encerramento e Dormant nunca utilizado. |
| R250-ZS4 test_budget | Não anunciar tamanho de buffer maior que o teto solicitado ou que o teto verificado. Pressão e descompressão do orçamento não acumulam reduções. Exercitar os dois backends. |
| R250-ZS5 test_opened | Apenas confirmação de uma abertura em curso pode atualizar custo e estado. Uma resposta inválida antes de abrir ou após suspender não altera a próxima decisão. |
| R250-ZS6 test_prepare_error | No caminho real de Mixing::mix, falhas de spawn, join e preparo não deixam Initializing sem trabalho, não instalam Prepared e permitem nova demanda. Preservar o erro e não reabrir de imediato sem trabalho de CPU suficiente. |

Cenários com relógio de entrada e fontes de pressão controlados, pares Unix locais e dublês do provedor. Sem Metal, janela ou imagem Android real. Conservar o único produtor do socket, a verificação de ambas as bibliotecas, a validação da identidade, a escolha de mecanismo e a ordem das entradas em GPU. Reverter a transição que falhar, sem apagar provas. A hipótese de custo se limita a contagem de operações.
## Execução focal em 29/12/2026

macOS 27 arm64, rustc 1.100.1. Para reproduzir cada linha usar `python3 -B -m unittest tests.reconstrucao.zephyr_session.ZephyrSession.test_demand` trocando o método pelo seletor acima. Evidência local `run-20261229-`. Colunas com saídas 1, 0 e 0.

| Caso | Red | Green | Refactor | Observação |
| --- | --- | --- | --- | --- |
| ZS1 | 001245.Y0vIvH0s | 001334.8tjsGGLA | 001414.HNgNjzyb | EOF agora faz zero consultas de pressão e apresentador. Socket Unix real. |
| ZS2 | 001300.YAegHpeP | 001336.V0z0Dx66 | 001415.E6XTBPxA | Liberação injetada no intervalo crítico sobrevive à conclusão. Um vencedor em oito tentativas sincronizadas. |
| ZS3 | 001247.jsAr8rrJ | 001336.8Ngl7O4V | 001416.78XCkpIT | O pool antes ficava Active. Agora termina mesmo com outro componente já liberado. |
| ZS4 | 001247.sodsxoRn | 001337.DkJBjMck | 001416.GEt2FXRw | Entradas de 0 e 24 MiB antes anunciavam 64 MiB. Ambas respeitadas. |
| ZS5 | 001248.35sowDH7 | 001337.xxGHaZaR | 001416.2V3G8GFA | Confirmação indevida não barateia abertura nem reativa suspenso. |
| ZS6 | 001248.EdEDNYhl | 001338.49ppKydx | 001417.PKDkKUke | As três falhas deixavam Initializing. Dormant recuperado e nova tentativa só com trabalho novo. Panic controlado no dublê do worker para exercitar join. |

001247.1yIiNKtu foi erro de Debug no piloto de ZS2 e não conta como Red. A checagem de formato 001351.uokQnQrc incluiu divergência anterior no legado de lifecycle, preservada. Formatação de runtime e mixer 001413.n3uUaPxa. Sem boot, Metal ou AppKit reais. [Decisões por método](revisao_zephyr_session.md).
