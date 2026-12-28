# AET-165 · Último relato dos SuspendBlockers no Studio

Plano antes do corte em ed262133. [Reconstrução do broker](revisao_broker_suspend.md), [tela](../../../interfaces/studio/src/pages/qgk.rs), [pilotos](../../../tests/reconstrucao/broker_studio.py). Usar a projeção de Admin vinculada à mesma sessão. Evitar refazer a leitura do journal ou chamar o provedor. O estado da sessão, os totais confiáveis e a validade de cada instância pertencem a Admin.

- R165-BVIEW1. Reaproveitar a consulta compilada de [inspector_cost.py](../../../tests/reconstrucao/inspector_cost.py) com extensão apenas no dublê de gates. Conferir a guarda de Services, um percurso por renderização, troca de sessão, mesmo ID com nova publicação, filtro que oculta a seleção e retorno a Health. Sem clonagem de eventos, sessões ou gates. Não alterar asserções dos pilotos existentes.
- R165-BVIEW2. Antes da projeção de Health e das marcas comuns, exibir detalhe específico do resumo já retornado com a árvore. Incluir identidade composta, série incompleta, fechamento confirmado, total parcial e último relato sem deduzir posse por PID ou estado vivo. Não mostrar ausência como zero nem deduzir duração de um timestamp.
- R165-BVIEW3. Identidade estática em Timeline e retorno para logs. Manter a seleção da sessão, Health, descarte de leituras adicionais, explicação da coluna de usuários, Trim indisponível e ausência de novas chamadas de serviço.

Não há configuração pública nova. A interpretação das evidências, sua rejeição e a soma por endpoint são testadas no proprietário da projeção. Os pilotos do Studio examinam seleção e apresentação.


## Fronteiras revistas

- `Studio::qgk` mantém o Arc da lista publicada e usa `collect::default`. A ordem da seleção e o retorno antecipado de service_map em Services permanecem. Em Gates, Timeline e Graph a árvore já precisa avaliar o estado de cada gate. Quando o gate selecionado é SUSPEND_ID, usar a tupla de `gates::tree_with_suspend` para receber o resumo da mesma sessão sem nova agregação. O ramo normal usa tree. O dublê de BVIEW1 distingue requisições de detalhe, sem modelar o trabalho interno do Admin. Portanto o número de consultas explícitas do Studio não mede o custo real da agregação.
- `gate_row` guarda o ID de catálogo. Filtrar uma linha não remove a seleção. `gate_tree` mantém a coluna Users baseada em snapshot singular de Health. Um traço em SuspendBlockers encaminha ao detalhe por instância. A árvore não escolhe um PID para preencher a coluna. `gate_graph`, holding e step_color usam a topologia e os estados já publicados. `gate_timeline` não pode desenhar um intervalo ou criar etapa a partir do relógio monotônico.
- `gate_detail` separa as instâncias antes de chamar explain. A explicação de Health continua no Admin. Preservar o ramo sem evidência e a leitura de métricas de ciclo nos outros provedores. A distinção de Closed e Released importa porque uma série pode alcançar zero recursos e continuar disponível, ou ser fechada. Exibir último relato mesmo quando a sessão é inconclusiva. `gate_side` vincula logs ao ID do dono na sessão e mantém Trim desabilitado.
- Sem cache por nome, PID, tamanho do journal ou sessão. O mesmo ID de sessão pode voltar com novas linhas ou correções. O detalhe deve sair de escopo com a renderização. Construir as linhas apenas no intervalo solicitado pela lista GPUI, mantendo a ordem de Admin. A tela não refaz ordenação, soma ou detecção de sequência. Publicações incompletas não entram nos totais. Ausência de série completa não merece um zero agregado.


## Corte e verificações

Novo suspend_detail (37). Alterados qgk (120), gate_tree (268), gate_timeline (339), gate_detail (525) e gate_side (740). Mantidos step_color (20), holding (28), gate_row (254) e gate_graph (428). A tupla de Admin só é solicitada explicitamente pela seleção do ID de catálogo. Hoje o próprio `tree` do Admin também chama `tree_with_suspend` para formar o estado da linha. Evitamos agregar uma segunda vez no detalhe. Não houve eliminação do custo interior da árvore nem medição de FPS.

A lista usa o ID da sessão para o estado de rolagem. O vetor de endpoints da renderização atual é movido para a closure de uniform_list. Cada item exibe lançamento, endpoint, qualidade da série, indicação de fechamento, estado, motivo, consumidores, assertions, PID do broker, sequência, geração e nanossegundos. Até três linhas de detalhe de 204 px ficam na área rolável. O layout não impõe um limite no número de endpoints. Em lista parcial, exibir aviso e usar os totais de Admin somente se houver ao menos uma série completa. A varredura any para essa decisão pode visitar todas as séries se nenhuma for completa. O limite de entrada é MAX_EVENTS da sessão. Não há ligação ao host, descoberta por processo ou recomposição de uma série a partir de texto.

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1, edição 2024 em BVIEW1. Um caso por nome qualificado com `~/.local/share/aether-context-tools/bin/evidence-run nice -n 12 python3 -B -m unittest NOME`, onde NOME usa o prefixo `tests.reconstrucao.broker_studio.BrokerStudio.` e o método abaixo. Evidências locais run-20261228-. Red com código 1, Green e Refactor com código 0.

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R165-BVIEW1 | test_one_projection | 204329.T9746GKn | 204341.AXerqYyO | 204405.YSCISHP5 |
| R165-BVIEW2 | test_last_report | 203900.SAlpM7rO | 204346.LKXZaHgH | 204411.s9oaHSkc |
| R165-BVIEW3 | test_navigation | 203953.Vd1rhfIs | 204348.HRTVpXsO | 204413.kksZIQe4 |

- Em BVIEW1 o dublê inclui a entrada de broker na rota que entrega o resumo. No Red a consulta antiga caiu na raiz do dublê. Isso demonstra a ausência da nova seleção no piloto. No produto o catálogo de Admin também oferece o Gate na árvore sem detalhe. O corte exige a rota de resumo quando solicitado. No Refactor, Services fez zero consultas e os outros quatro renders fizeram uma por vez, sem clonar sessões, eventos ou gates. A sessão ativa dá lugar à anterior e a terceira seleção recebe uma nova publicação do mesmo ID. O filtro esconde a linha mas mantém o detalhe. O último render seleciona Health sem pedir o detalhe do broker.
- BVIEW2 e BVIEW3 são controles estruturais Python. Faltavam detalhe dedicado e marcador na Timeline. O Red preliminar 203904.cEKXPiOn de BVIEW3 foi repetido após especificar passagem do resumo por valor nos dois layouts para a lista virtual, em lugar de um empréstimo que exigiria nova cópia para o callback. Os testes também conferem origem em Provider log, campos, ausência de inferências e de operações de Trim.
- O ajuste em inspector_cost.py limita-se ao dublê e ao ponto onde o piloto exclui a construção do detalhe GPUI. Em Green a variável suspend ficava sem uso no programa extraído. O descarte explícito no dublê removeu o aviso. As asserções anteriores permanecem intactas. Os controles `tests.reconstrucao.inspector_cost.InspectorCost.test_services` e `test_gate_views` passaram em 204416.NRyhhpjA e 204424.WPLVWV7t, com zero e nove árvores respectivamente e nenhuma cópia monitorada.

Esses casos não compilam GPUI nem exercitam a janela. Verificar separadamente o binário Studio, rolagem, quebra de linhas em largura pequena, navegação em sessão real e atualização de histórico parcial. A reversão local retira o detalhe e sua seleção em conjunto, preservando a projeção de Health. Sem nova ação do usuário no runtime e sem mudança no Settings.
