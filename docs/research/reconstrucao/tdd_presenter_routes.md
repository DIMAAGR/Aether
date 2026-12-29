# AET-250 · Transferência de Angle e Presenter mantendo os dez oráculos

## Decisão prévia em d2642f2a

A [análise do resolvedor e do fluxo](presenter_fila_d264.md) cobre 285 e 309. Manter as fachadas nos arquivos antigos e conservar as duas declarações com path permitiria redistribuir internamente Presenter sem modificar o inventário. Isso deixaria Angle no endereço anterior ou criaria um nível extra para sua implementação. Também deixaria o novo grupo fora da validação de exclusividade do destino. Mover apenas os testes para cópias auxiliares ou usar include! não preserva a identidade declarada. Nenhuma das duas origens depende de includes relativos. A solução escolhida preserva o nível lógico das duas fachadas, transfere as duas fontes juntas e estreita o resolvedor para estes caminhos e tarefa.

Não alterar o manifesto histórico. Conservar caminhos históricos como chaves do inventário e comparar os dez corpos e contextos na nova árvore. Reutilizar a cadeia de declarações de Binder, exigindo que direct e o pai estejam completos antes de aceitar os destinos de AET-250. Exigir a presença simultânea dos cinco arquivos novos com caminho e visibilidade exatos, sem os dois antigos e sem formas alternativas. Conservar o controle de AET-248 e o tratamento das árvores parciais anteriores. Recusar aliases de diretório e de caixa, links quebrados e colisões entre linhas. Proteger o único caso livre em presenter sem generalizar a exceção às outras suítes.

## TDD proposto

Todas as provas são novas, de Python, em tests.reconstrucao.presenter_routes.PresenterRoutes. As três primeiras reutilizam apenas a montagem temporária inerte de ModuleIdentity. Os arquivos da montagem são dados, nenhum caso de Binder é executado. O novo manifesto sintético é escrito uma única vez com outro nome no temporário. A quarta prova lê o produto e compara os bytes e a localização das regiões históricas. A comparação posterior dos dois catálogos libtest reais e o check com o manifesto anterior permanecem necessários.

| R250 | Seletor | Invariante |
|---|---|---|
| APV1 | test_transfer | Árvores histórica, parcial, direta e final, sem mudar o manifesto, alteração em caso histórico recusada |
| APV2 | test_boundaries | Arquivo fora de hora, sobrevivente, ausente, symlink, variante concorrente e tabela forjada |
| APV3 | test_declarations | Declaração enganosa, atributo extra, mudança de visibilidade, duplicação, deslocamento do caso livre ou troca de origem |
| APV4 | test_census | Conferência do checkout, três regiões inteiras com auxiliares, dez nomes e identidade do caso livre, filhos pelos destinos corretos |

Depois de Red, somente com autorização, alterar as rotas e seus consumidores. Preservar blocos históricos literalmente. Em codegen e CLI não há nova funcionalidade. Reverter as duas origens juntamente com direct, o resolvedor e as montagens dos pilotos de campanha.

## Reds de 29/12/2026

Provas Python 3.11.6 locais por seletor em evidence-run, sem Cargo ou rustc. IDs após run-20261229-.

| ID | Evidência | Primeira divergência observada |
|---|---|---|
| APV1 | 045853.m6KZa4nC | Após mover o par, o resolvedor recusou nove origens da miniatura |
| APV2 | 045853.P5vI1hFZ | A árvore histórica com angle.rs novo prematuro foi aceita |
| APV3 | 045853.nK7zOPbi | A árvore válida final ainda não era admitida para iniciar as mutações negativas |
| APV4 | 045854.aUeZND4o | Origem histórica de Angle ainda presente |

APV3 não demonstra defeito isolado em cada mutação no Red. A precondição exige aceitar a árvore válida antes de verificar recusas. APV4 registra hashes das regiões originais completas até a última chave, sem incluir a quebra de linha seguinte. Foram conferidos na base 1700 bytes de Angle, 10105 bytes do módulo de Presenter e 820 bytes do caso livre, sem alteração do censo oficial.

## Entrega sobre e8b1e115

A conferência com git show e ctx_execute preservou o arquivo angle.rs integralmente e os mesmos nomes e multiplicidades de funções nas quatro partes de Presenter. As declarações de binder_domain/direct/mod.rs agora usam os nomes locais diretamente. A identidade externa de Angle permanece privada a direct e a de Presenter limitada a activity. O módulo de comando continua olhando visual via direct, agora com o nível adicional de command. As dimensões, canais e tipos comuns permanecem de propriedade da fachada.

| Destino relativo a binder_domain/direct | Métodos preservados e linhas |
|---|---|
| angle.rs | requested 22, programs 32, Provider::wait_success 55 e acquire 64 |
| presenter/mod.rs | show 97, attend 182, watch 279 e supervision_result 330. Caso livre 52 e módulo de testes 383 |
| presenter/command.rs | title 4, pages 15, in_rust 24, command 30, keep_size 138, chosen_size 149 e pictures 161 |
| presenter/orders.rs | control 4, Orders::{new 24, watch 45, relay 54} e answers 99 |
| presenter/window.rs | ViewProc::{try_wait 10, wait_success 16}, observe 24 e WindowSide::present 173 |

A transferência não altera o momento de decisão do backend. O candidato a eliminar a segunda consulta em command requer a prova de sessão descrita no [plano APV5](presenter_fila_d264.md). A sondagem do filho após registrar interesse, as leituras de autorização e a recepção parcial de mensagens continuam necessárias. Não inferir economia em execução desta mudança física.

Em tools/architecture/inventory.py a união de origens Binder e display participa do mesmo conjunto resolvido. binder_targets consulta as variantes concorrentes e a presença de qualquer destino antes de aceitar a forma histórica. Só admite o novo conjunto inteiro após resolver o pai e direct, com a rota aprovada AET-250 e os caminhos antigos ausentes. A regra especial de declarations consome uma vez o único nome livre autorizado e recusa wrappers e atributos adicionais nesse ponto. O comparador blocks continua exigindo a assinatura de contexto e corpo. O Refactor reutiliza a relação de filhos tanto nos caminhos físicos quanto nas declarações verificadas e evita repetir a verificação de variantes desses caminhos.

| R250 | Green | Refactor |
|---|---|---|
| APV1 | 050401.4Mu3NRN2 | 050436.LmNrKMLZ |
| APV2 | 050402.HK0NEsey | 050436.RrUniu57 |
| APV3 | 050402.ubShzv9K | 050436.AyE5nMjT |
| APV4 | 050402.5PDm9ifI | 050436.hCFt2Z1T |

## Repetições focais

macOS 27.0, Python 3.11.6 e rustc 1.100.1 para os quatro controles que precisam de compilação isolada. Para APV prefixar o nome do método com tests.reconstrucao.presenter_routes.PresenterRoutes. Em cada execução foi preservada a umask e registrado um caso por recibo. Exemplo de reprodução em sh.

```sh
seletor=tests.reconstrucao.presenter_routes.PresenterRoutes.test_transfer
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$seletor"
```

| Controle | Recibo |
|---|---|
| tests.reconstrucao.supervision_text.SupervisionText.test_supervision_formats_once | 050303.0p5FLlQb |
| tests.reconstrucao.posix_watch.Posix.test_one_event | 050313.UTxAbwyE |
| tests.reconstrucao.posix_watch.Posix.test_registration_race | 050321.ev8atyht |
| tests.reconstrucao.zephyr_session.ZephyrSession.test_demand | 050325.7LJjwxkr |
| tools.architecture.test_inventory.InventoryTests.test_freeze | 050441.XzM59fxb |
| tools.architecture.test_inventory.InventoryTests.test_check | 050441.b6hGG1Tz |
| tools.architecture.test_inventory.InventoryTests.test_inline | 050441.G89EWktY |
| tools.architecture.test_inventory.InventoryTests.test_migration | 050441.SLGSkbUc |
| tools.architecture.test_inventory.InventoryTests.test_cli | 050441.92ZF41Iv |
| tools.architecture.test_inventory.InventoryTests.test_missing_oracle | 050441.BY52ycOo |
| tools.architecture.test_module_identity.ModuleIdentity.test_routes | 050442.dtkc9BYj |
| tools.architecture.test_module_identity.ModuleIdentity.test_declarations | 050442.KDpkpJFJ |
| tools.architecture.test_module_identity.ModuleIdentity.test_boundaries | 050442.841V6gCF |
| tools.architecture.test_module_identity.ModuleIdentity.test_aliases | 050442.0Br6d1vR |
| tests.reconstrucao.binder_migration.BinderMigration.test_transfer | 050442.rGC8JKJL |
| tests.reconstrucao.binder_migration.BinderMigration.test_lists | 050442.Jl41yCNp |

No total os quatro APV finais e 16 dependências registraram um teste e OK por recibo. O temporário de test_demand avisou sobre variável mutável desnecessária. O trecho extraído deixa de usar a sessão após a consulta, enquanto o método de produção segue para a transição. A montagem de posix_watch separa a enumeração e seu impl da assinatura de observe. A montagem de supervision_text foi coordenada com outra frente e aqui só mudou a leitura da fachada. Nenhum oráculo congelado ou caso do legado foi executado. O resultado estático de APV4 não substitui comparação independente dos catálogos compilados. A compilação integrada e o controle central do manifesto ficam na coordenação.

Localização por busca exata no Context Mode da árvore e8b1e115, 4749 fontes elegíveis e indexadas na retomada. Processamento de regiões, funções e resultados via ctx_execute local, conferência direta das linhas editadas e resumos Git via daily/RTK. Nenhuma estimativa de economia temporal ou fração de leituras a partir do volume indexado.
