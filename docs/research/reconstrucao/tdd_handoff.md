# AET-249 · Pilotos da transferência de Activity

Plano em 40648878, [revisão por método e dependências](revisao_handoff.md). Seletor individual `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.handoff.HandoffCosts.test_NOME`. Usar separadamente, em janela autorizada. Piloto rustc edition 2024 em pasta privada. Estado, filas e métodos da transferência extraídos da fonte. Intent, PrivateExtras, Kept, Released, Reader, Writer, ActivityResult, launch_items e laço de schedule reais. Catálogo, envio, LaunchActivity, Item e janelas são dublês sintéticos. Não mede tempo de execução de aplicativo.

| ID | Método novo | Hipótese e critério |
| --- | --- | --- |
| R249-HOF1 | test_root | Mesmo custo de alocações ao abrir com ou sem extras, sem retenção de handle pela raiz. Conferir alias, filtros, NEW_TASK, CLEAR_TASK e ordem de categorias. |
| R249-HOF2 | test_preflight | Mesma quantidade de clones do lançamento com e sem pré-verificação. Verificar UID recusado antes de schedule, aceitação em MAX_PARCEL, recusa em MAX_PARCEL+1, retenção até descarte e um offset transportado. O escritor do item de lançamento chama Intent real com um handle já mantido e Resume ajusta o comprimento sintético. Não demonstra a representação integral de ActivityInfo nem substitui uma prova de Binder integrado. |
| R249-HOF3 | test_reuse | Contar uma entrada em reuse para open imediatamente elegível e nenhuma ao enfileirar sob pausa. Preservar decisão recalculada em visit, CLEAR_TOP, SINGLE_TOP, REORDER_TO_FRONT, CLEAR_TASK, membros terminando, ordem de retirada e monotonicidade do próximo token. |
| R249-HOF4 | test_return | Comparar a mesma entrega com e sem outros destinatários. Preservar reconfiguração, resultados anteriores, retorno atual, novos Intents, Resume e TopResumedChange. Nenhuma liberação em janela ocupada. Conferir outros tokens, conteúdo e ordem de descarte. Alocador System em thread única exclui montagem. |
| R249-HOF5 | test_retirement | Diagnóstico isolado, sem alteração de produto. ACK ausente da tabela não retira, ACK válido retira o token uma vez, duplicata rejeitada. Relatar saldos de resultados, orientações, Intents e referências do token aposentado. Exigir retenção do outro destinatário e liberação correta no fim. |

Não alterar o contrato Binder, a interface do usuário, as permissões ou a configuração do Settings. Interromper e reverter o recorte afetado se ocorrer divergência de despacho, posse, ordem ou tamanho. Nenhuma bateria ou diferencial neste plano.

## Ciclo focal de 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171), diretórios privados, prefixo `run-20261228-`. Nesta janela foi usado `nice -n 15` imediatamente antes de python3 no comando acima. Memória disponível por memory_pressure -Q entre 29 e 34%, espaço observado acima de 3.140.000 KiB. Primeiro piloto `231340.ZYcbaPTw` parou antes da asserção por caminho incorreto do contador REUSE no dublê. A montagem passou a indicar o módulo handoff e a incluir o helper de fila após sua criação. Sem mudanças nas asserções.

| ID | Red, saída 1 | Green, saída 0 | Refactor, saída 0 | Resultado focal |
| --- | --- | --- | --- | --- |
| HOF1 | 231347.rdQwuz98 | 231432.lF9JtBUm | 231450.rNiq2kxm | 11 alocações com extras e 8 sem extras no Red. Após o corte igualdade dos dois custos. A projeção guarda somente campos lidos. |
| HOF2 | 231352.jnp80UNb | 231434.sZk9VHJp | 231452.21Il5qob | Dois clones de LaunchActivity contra um no Red, depois paridade. O item verificado volta à autoridade após medir o mesmo schedule. |
| HOF3 | 231353.euiSUk49 | 231434.8XQlhFaf | 231453.95pUEHvN | Duas decisões imediatas para uma. Fila aguarda para resolver. O percurso de substituição em visit_resolved para no alvo e dispensa copiar o prefixo de tokens. |
| HOF4 | 231353.XqmJVkNV | 231435.GzWJmjWb | 231454.J6fxhpa9 | Sete alocações e três realocações no caso misto contra cinco e três no controle. Após o corte custos iguais e ordem preservada. |

HOF5 permaneceu sem execução e sem alteração de produto por depender do mapeamento completo de retornos tardios. O piloto de diagnóstico não dá cobertura de produção aos emissores externos.

`deliver_queued` verifica se há destinatário e processa um giro pelo comprimento original. A [documentação de conversão do VecDeque](https://doc.rust-lang.org/std/collections/struct.VecDeque.html#impl-From%3CVec%3CT,+A%3E%3E-for-VecDeque%3CT,+A%3E) garante ausência de realocação nas duas conversões. A volta ao vetor pode mover elementos em tempo linear. Cada inserção vem após uma retirada e o tamanho não cresce. Sem correspondência a fila fica intacta, sem sobreviventes o buffer é descartado. O método evita depender da especialização de collect ou de APIs posteriores ao rust-version 1.85 do manifesto.

RTK via daily para revisão, status e tamanho do diff. Context Mode para retomada, consultas por caminhos exatos, inventário de métodos e resumo do diff. Conferência direta dos originais para edição, exatidão e leitura integral. Sem reindexação concorrente nem atribuição de economia do índice aos testes. Não houve execução de Cargo, bateria, baseline ou diferencial.
