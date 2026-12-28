# AET-242 e AET-253 · Inventário de chamadas por corpo Rust

Implementação sobre 1ea33c51 em 28/12/2026, macOS 27 arm64, Rust e Cargo 1.100.1. `tools/architecture/calls.rs` recebe por report o caminho e o syn::File já analisado pelo driver. Não lê arquivos nem executa o produto. O driver define alvos e perfis. A varredura do produto é uma etapa separada da prova da ferramenta.

## Leitura das linhas TSV

| Tipo | Campos depois do tipo |
|---|---|
| call-function | caminho, origem, nome, chamadas, grupos repetidos, ocorrências nos grupos, macros opacas |
| call-edge | caminho, origem, posição, nome invocado, expressão normalizada, contexto |
| call-repeat | caminho, origem, tamanho do grupo, posições separadas por vírgula, expressão normalizada, classes |
| call-opaque | caminho, origem ou hífen fora de um corpo, posição, nome da macro |

Origem identifica o corpo pela linha e coluna do nome, ambas a partir de 1. A posição marca a identificação do método ou último segmento do caminho. Uma chamada indireta usa o parêntese e o marcador `<indirect>`. Os nomes simples não resolvem sobrecarga ou trait. A combinação caminho e origem distingue métodos homônimos no arquivo. Funções locais recebem linhas próprias. Entram métodos com implementação e corpos padrão de trait. Declarações sem corpo não têm chamadas próprias. Funções sem repetições e sem chamadas continuam com linha. O número de ocorrências inclui a primeira de cada grupo. Para calcular ocorrências adicionais subtrair o número de grupos, sem inferir remoções seguras.

Comparam-se os tokens completos da chamada, inclusive receptor, argumentos e literais. A saída substitui literais por identificadores locais numerados. Não comparar essas etiquetas entre corpos. O agrupamento interno usa os tokens antes da ocultação. Identificadores de código permanecem visíveis. Macros sintáticas aparecem separadas, sem expansão ou contagem especulativa do conteúdo. Uma chamada externa a uma macro pode conter seus tokens mascarados.

O contexto de uma ocorrência indica bloco, condição, laço, fechamento ou espera reconhecida. Em grupos, same-block e different-blocks se referem a blocos léxicos. branch inclui braços de match, if e curto-circuito. loop inclui o corpo de for e avaliações de while. closure inclui async. effect sinaliza possíveis efeitos intermediários, inclusive outra chamada, macro, atribuição e retorno antecipado. wait sinaliza await ou nomes usuais como lock, join, poll e recv. Classes são cumulativas. A ordem de visita sintática pode cruzar alternativas mutuamente exclusivas. Uma condição não prova exclusão. Um bloco comum não prova pureza.

Usar a linha para localizar, ler chamadores e verificar mutação, versões, troca de titular, sincronização, erro, finalidade da segunda verificação e custo antes de propor compartilhamento. Alias, sombreamento, despacho dinâmico, expansão de macro, atributos que geram código, efeitos indiretos e contagem dinâmica exigem revisão. O filtro reutiliza a regra de teste de metrics e não equivale ao compilador para todas as expressões ou combinações cfg. Este inventário não declara cobertura de alvos que o driver não forneceu.

## TDD focal

Executar um único nome por vez substituindo NOME. Fixture em memória com Rust sintético. O comando compila apenas a ferramenta de arquitetura e seleciona um teste novo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec cargo test --locked --manifest-path tools/architecture/Cargo.toml -- calls::tests::NOME --exact --nocapture'
```

Logs locais com prefixo `run-20261228-`. O vermelho saiu com 101 e as outras passagens com zero. O perfil Cargo levou entre 0,24 e 3,73 s por passagem. Corpos de libtest em 0,00 s. Estes tempos não medem a varredura de uma árvore.

| Nome | Red | Green | Refactor |
|---|---|---|---|
| separates_receivers_arguments_and_nested_bodies | 170619.u7Ig9kT6 e 170628.z6nz6hv6 | 170659.YZA1DnOc | 170708.d3Tx0wZh |
| marks_control_flow_and_intervening_operations | 170720.7Jz8dJ2h | 170755.2DW7Qo8O | 170809.hYyXG2ql |
| exposes_opaque_macros_without_counting_tokens_as_calls | 170811.i21ykZhM | 170829.kYBrnvS6 | 170850.0d9oVLF7 |

1. O primeiro controle falhou na ausência de linha para corpo vazio. Antes da implementação, conferiu-se a coluna do segundo método e corrigiu-se a expectativa de 30 para 31. A repetição ficou vermelha pela mesma ausência. O controle exige oito chamadas, quatro corpos e um grupo, com receptores e argumentos diferentes separados.
2. Todos os grupos recebiam a mesma classe block. A matriz passou a distinguir chamadas contíguas, ramos, laço, closure, operação intermediária, espera e atribuição.
3. O primeiro relatório ignorou macros, contou uma chamada local de teste e expôs um booleano literal. Passou a identificar três macros internas e duas externas sem publicar literais nem inferir chamadas a partir dos argumentos não expandidos.

RTK resumiu Git. Context Mode consultou o driver, os dados de módulos e os filtros compartilhados. As saídas originais e os códigos ficaram sob evidence-run. Não houve bateria nem execução de casos legados.

## Cobertura do driver

R242-CALL4 incluiu três arquivos de entrada sintéticos e um link. Red 170753.rUWcp3HW, código 101, zero arquivos encontrados. Green 170858.a0DF8gn2 e Refactor 170859.suqAnIAF passaram, assim como o ID via focused.py em 171306.Sf7MLBX7. R242-CALL5 verificou se os dois namespaces novos admitem apenas nomes exatos no executor. Red 171250.vqGUJ8xC, código 1, Green 171256.6PeTBxmA, Refactor 171306.58nxpAqA. Reproduzir o último com `python3 -B -m unittest tools.architecture.test_focused.FocusedTests.test_call_scanner_namespaces`.

Primeira coleta em 1ea33c51 com alterações em andamento, antes das correções de metadados. Executar `cargo run --offline --locked --manifest-path tools/architecture/Cargo.toml --bin architecture -- --calls` via evidence-run. Em 170948.518CDr3t, código 0, 90.612 linhas e 10.660.880 bytes. Cada arquivo físico Rust em src produz uma linha call-file, inclusive alvos não selecionados e binários. O percurso não segue links. Contagem por Context Mode sobre as linhas locais sem literais.

| Camada | Corpos |
|---|---:|
| subsystems | 4.596 |
| core | 854 |
| platforms | 835 |
| interfaces | 156 |
| shared | 106 |
| outras | 12 |

São 561 arquivos, 6.559 corpos, 75.338 pontos de chamada e 3.531 macros opacas. Há 438 corpos sem chamadas reconhecidas, 43 arquivos sem corpo reconhecido e 1.562 corpos com pelo menos um grupo repetido. Nos 4.623 grupos há 12.853 ocorrências. Apenas 70 grupos têm exclusivamente a marca same-block. Em 489 aparece wait. Mesmo helpers de um arquivo de testes podem aparecer se o cfg estiver no módulo pai. É um levantamento físico. O total de execuções depende de entradas, callers, iterações, branches e configuração.

A revisão humana segue por chamador e contrato, inclusive em corpos com um único ponto de chamada dentro de laço. Cada registro deve identificar se o valor é estável, qual efeito pode invalidá-lo, frequência antes e depois, controle negativo e limites da prova. Não considerar um corpo revisado só por estar no inventário. A repetição léxica em Binder inclui descritores distintos. A observação de metadados de um mesmo descritor em predicados consecutivos permite uma leitura por decisão. As decisões detalhadas ficam nos registros de custo de cada tarefa.

## Fila de revisão e integridade

[Registro por corpo](indices/revisoes.tsv) e [comando de reprodução](../../../tools/architecture/README.md). Em 172843.5dHt8hKs, 563 arquivos Rust, 6.567 corpos e 75.265 pontos de chamada, 4.604 grupos com 12.808 ocorrências, 3.526 macros opacas, das quais 3.444 em corpos. A coleta anterior 172638.3U5QhIwZ ficou desatualizada durante as edições da CLI. Em 173023.nA0hKLG5, 78 decisões registradas, 54 métodos alterados e 24 preservados, nos quais há 1.348 pontos de chamada. Isso não atesta avaliação individual de todas as arestas. Dos 6.489 corpos ainda sem registro, 444 têm chamadas em laços sem grupo repetido. Chamadas a cada iteração podem ter efeito maior que duas expressões adjacentes.

A fila lê apenas o stdout original de uma varredura bem-sucedida. Verifica arquivos presentes, tamanho, data e totalizadores, sem garantir um snapshot atômico. A análise não substitui a conferência de consumidores, mudanças nas dependências ou macros. Duas versões de container.rs foram conferidas. A diferença em install_with_options, fora dos métodos assinalados, pertence ao mantenedor e permanece separada. As duas assinaturas completas aparecem no registro, sem aceitar prefixos. Novos hashes e movimentações exigem inspeção.

| Caso | Red | Green | Refactor | Contrato |
|---|---|---|---|---|
| R242-ROOT | 172559.Ua7pmmGe | 172614.GwoNJv1m | 172615.3Pu7Equd e 172636.7164469h | Uma resolução da raiz por scan, antes quatro. Quatro verificações dos filhos continuam, inclusive link externo. Recusa de raiz ausente |
| R242-Q1 | 172721.VrOgHArX | 172744.B6AW6qIR | 172806.eyL3QUEb | Conferência dos corpos, grupos e eventos opacos, inclusive laços e saída parcial |
| R242-Q2 | 172744.cYwPqsvU | 172806.SCmwgK0Q | 172806.WxdYH7OZ | Métodos homônimos separados e expiração por arquivo |
| R242-Q3 | 173009.E9vYUiOG | 173023.93CYKVXF | 173023.tvr7ise3 | Só aceitar versões completas explicitamente revisadas |
| R242-HOST | 173050.g1bV3UQg | 173059.yHBViZnu | 173118.QXDdjSef | O executor isolado recusa o recibo Rust de zero testes mesmo quando o processo termina normalmente |

Novos controles por nome exato em cases.tsv. No executor comum de [provas do host](../../../tests/reconstrucao/host.py), R248-S1 em 173119.up8u0VfS, S2 em 173120.gSlBOIVX, S3 em 173121.dBPYU0hG, R250-W1 em 173121.t0ToB42G e R251-E60 em 173121.JNc4bvxE passaram individualmente. Os eixos restantes estão nas respectivas tarefas.

Compilação rápida com Cargo 1.100.1 em macOS arm64. `cargo check --locked --bin aether --features keystore,telemetry` passou em 172822.bwx9K8BR com 40 avisos na biblioteca. `cargo check --locked --lib --no-default-features` passou em 172835.zI7kyvX0 com 110 avisos. `cargo check --offline --locked --lib --features keystore,telemetry,rust-window` passou em 172857.f0vHun9U com 39 avisos. Nenhuma janela real ou execução de aplicativo.
