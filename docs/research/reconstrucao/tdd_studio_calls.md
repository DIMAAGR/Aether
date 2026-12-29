# AET-241 · Controles de chamadas no Studio

Plano de pilotos em `tests.reconstrucao.studio_calls.StudioCalls` contra `fce20bf4`. Apenas rustc privado por seletor. Não carregar GPUI, arquivos de aplicações, rede, serviços nem ações reais. Primeira falha precisa corresponder ao risco descrito. Corrigir falha do piloto antes de tocar em produção. Repetir cada caso em Green e Refactor.

| ID | Método | Controle positivo, negativo e custo |
|---|---|---|
| R241-STX1 | test_inspection | Capturar preparação e entrega de inspeção e tipo da variante real. Pedido antigo do mesmo nome não substitui êxito, erro ou espera do novo. Exercitar fechamento, troca de nome e outro diálogo. Contar notificações. |
| R241-STX2 | test_runtime | Contar clones de Session ao projetar vivas, escolhida e as 14 recentes. Preservar ordem, sessão encerrada selecionada, preferência por viva com pacote e conjunto vazio. |
| R241-STX3 | test_performance | Nenhuma consulta de sessão no resumo. Demais abas devem chamar a seleção original com a mesma prioridade inclusive prefixo e nenhum dado, sem clonar Session ou reter a lista. |
| R241-STX4 | test_announce | Contar duplicações do conjunto de identificadores. Primeira amostra silenciosa, encerramentos, ausência do registro, interrupção, notificações desligadas, lote diferente e fechamento repetido. |
| R241-STX5 | test_palette | Contar avaliação de falhas e tarefas até o sexagésimo resultado. Preservar ação capturada, ordem, modo, busca vazia, correspondência tardia e minúsculas Unicode inclusive K. |
| R241-STX6 | test_index_checkout | Paleta com checkout A→B e A→B→A. Resposta do coletor anterior não preenche campos vazios nem notifica. Preservar os oito subconjuntos de campos ocupados quando chega o coletor correto. Sem raiz ou já completo, nenhuma tarefa disparada. |

Escolha de identidade para STX1. A tarefa assíncrona deve manter uma referência própria ao pedido até a entrega, mesmo que o diálogo original seja descartado. Uma nova chamada cria outra alocação mesmo com caminho igual. O consumidor `overlay.rs` recebe empréstimo de Path e `usage.rs` 347 verifica apenas a segunda posição da variante. Essa identidade evita atualização tardia do diálogo, sem certificar os bytes no disco nem autorizar instalação. A reversão precisa manter sincronizadas as duas fontes da variante. Demais cortes podem ser revertidos individualmente. Não alterar API do Admin nem o legado.

## Resultados focais de 29/12/2026

Onda adicional STX6 planejada em 50dad60e. O ponteiro fraco criado antes do spawn preserva a identidade da alocação do coletor enquanto durar a consulta, sem reter o conteúdo nem adquirir mutex. Compará-lo ao coletor ativo antes de qualquer escrita. A troca bem-sucedida de checkout instala outro Arc mesmo ao voltar ao mesmo diretório. O piloto controla a entrega e a destruição do coletor anterior, mantendo inalteradas a seleção, a precedência dos dados já recebidos e a autorização. O controle protege a publicação, sem cancelar leitura em andamento ou tornar o diretório de trabalho uma propriedade por tarefa.

macOS 27.0 (26A428), rustc 1.100.1 edição 2024 e Python 3.11.6. As fontes de Studio não divergiram entre fce20bf4 e 50dad60e. Uma chamada por etapa e por seletor, em shell efêmero com umask 077. Trocar o último componente do exemplo pelo método na tabela. Logs completos privados em `run-20261229-<ID>`.

```sh
PYTHONDONTWRITEBYTECODE=1 ~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.studio_calls.StudioCalls.test_inspection
```

| Caso | Red 1 | Green 0 | Refactor 0 | Observação |
|---|---|---|---|---|
| STX1 | 022501.yeJzakIh | 022545.U5VuxuJp | 022625.AKf0SALa | Êxito antigo sobrescrevia erro atual. Agora só a operação ativa altera o diálogo. |
| STX2 | 022502.dnl4yUkZ | 022547.DxWN8XMm | 022626.Kswn6XrF | 46 clones de sessão nas duas projeções não vazias, depois zero. |
| STX3 | 022503.m1ulY7el | 022547.hfzKNqnT | 022627.6MtooXqA | Uma seleção dispensável no resumo, depois zero e nenhum clone de sessão nas outras abas. |
| STX4 | 022503.tWIT1xzL | 022548.o30REJ3l | 022627.Mh1BG3gW | Nove cópias integrais do conjunto, depois zero. Continua a aquisição dos IDs atuais e a comparação com o conjunto anterior. |
| STX5 | 022504.CIKTSbL3 | 022548.I4sZVT4n | 022628.HacbKcxm | 201 preparações de falha ou tarefa na consulta com muitos resultados, depois 60. Busca seletiva ainda pode visitar todos os candidatos. |
| STX6 | 023032.CWzM27nF | 023041.VO89AKJR | 023047.cmEpFcqN | Na volta a A, a entrega antiga preenchia quadro e apps no novo estado. Agora ambos aguardam o coletor correto e a lista de documentos anterior à entrega é preservada. |

No Refactor de STX6 a comparação passou a usar os endereços do Weak retido e do Arc atual, sem criar uma segunda referência fraca, desreferenciar ponteiros ou bloquear o coletor. O próprio Weak impede reutilização da alocação antiga até o fim da tarefa. A queda do conteúdo anterior foi confirmada pelo piloto.

Cada Green e Refactor registrou um teste com sucesso, sem avisos nos stderr conferidos via ctx_execute. A refatoração final eliminou o unwrap de known, manteve o novo conjunto publicado antes dos avisos e anotou no código a vida das referências. O caso de inspeção monta a preparação e a guarda reais com entrega controlada no lugar do executor. Os casos de sessão extraem a projeção e o despacho, sem desenhar a página. Não demonstram compilação integral, renderização ou desempenho percebido. Nenhuma mudança no Admin ou em configuração do runtime.
