# AET-244 · Triagem de operações após CAT7–10

Inspeção de 29/12/2026 em fe76cecc e arquivos da campanha. Recibos run-20261229-060930.WnI2mQ9b e 060934.mnIt37Jg, lidos por ctx_execute e confrontados com [CAT7–8](tdd_site_catalog.md) e [CAT9–10](tdd_catalogo_sites.md). Apenas análise, sem novo scanner, execução, compilação, decisão de exclusão ou alteração de prova. O conjunto pertence às duas raízes com keystore e telemetry declarados. O hash das fontes na releitura não prova a revisão no instante da coleta anterior. Renovar os recibos sobre uma árvore estável antes de vincular decisões.

## Fila comprovada

A [AET-244](../../../tasks/244-perfil-hierarquico.md) exige catalogar cada função e exclusão e medir tempo próprio com união de filhos locais, perdas e custo desligado. A primeira contagem possível é por identidade lexical (alvo, arquivo, posição inicial do corpo), dentro de uma variante. Cruzamento de site-body, site-call e site-gap nos brutos, preservando multiplicidade de chamadas e eliminando a dupla contagem de corpos.

| Raiz | Sem chamada nem lacuna no corpo | Apenas lacuna | Apenas chamada | Com ambos | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| lib | 6010 | 46 | 20 | 0 | 6076 |
| bin | 223 | 13 | 2 | 1 | 239 |
| Somadas | 6233 | 59 | 22 | 1 | 6315 |

Há 6292 corpos sem chamada reconhecida, 23 com chamada e 60 com alguma lacuna local. Dos 203 registros de lacuna, 129 estão nos 60 corpos, 65 estão fora de um corpo (45 macros opacas e 20 de item) e nove são globs. A ausência de uma lacuna no corpo não elimina incerteza por dependência. O caso misto é hosted::m03::launch, tests/differential/m03.rs:1874, com nove locais e 23 macros opacas (19 include_str!, um include_bytes! e três cfg!). Não alterar esse arquivo congelado. A classificação física de uma constante não decide a visibilidade da operação que a utiliza.

São 6300 registros fn, 15 ffi e, como dimensão transversal, 18 corpos locais com pai lexical. Os 50 locais distribuem-se em 14 corpos com um, dois com dois, quatro com três e um de cada com cinco, seis e nove. As cinco chamadas mark ocupam três corpos. Em quickcore::quickcore e hosted::run só existem marcadores, e em m03::launch há também durações. Restam 21 corpos com pelo menos uma duração candidata. As 45 regiões são 37 timed e oito timed_bytes. Bytes informados pelo chamador precisam de prova de unidade e origem. Nenhuma dessas contagens mede cobertura dinâmica ou habilita aceite do corpo.

Separação de responsabilidade para dividir revisão, sem exclusões por pasta. Em lib, 939 corpos do Core, 4410 de subsystems (3285 Android, 921 Linux e 204 nos demais), 616 de platforms, 110 de shared e um da raiz. Em bin, 162 da CLI, nove de hosted.rs, dois de release.rs, um da raiz e 65 em origens montadas sob tests. As interfaces administrativas têm raízes próprias ainda fora do recorte. A medição dos 45 intervalos candidatos está concentrada em Core (34), Linux (3) e m03 (8). Ver um pai de abertura não contabiliza automaticamente as chamadas internas Android.

## Primeira unidade útil de revisão

Começar pelo evento launch.admitted e pelas fronteiras que podem mudar sua interpretação. É uma operação de despacho autorizado da sessão local. Não definir seu tempo como a abertura inteira.

1. Em src/core/app/activity/visual/launch.rs:277–330 e reservation.rs:93–119, os três locais de launch_installed e launch.resolve antecedem a distribuição de request em reservation.rs:182–195. Não antecipar a captura para cobri-los. A eventual observação externa anterior exige outra autoridade e outra operação.
2. Em visual/profiling.rs:18–30 o Ticket valida sessão e abre captura. Em :45–50 measure instala observe na thread, executa timed e finaliza a coleta uma vez mesmo com resultado de aplicação falho. No pedido direto prevalece o resultado da aplicação e só depois o relatório. O consumidor de reserva automática tem contrato próprio. Verificar ausência de nova tentativa e manutenção da admissão com exportação indisponível.
3. Em platforms/macos/stages.rs:242–269, timed delega a timed_bytes com zero. routing escolhe Sink se houver destino, mantém FnOnce em Option e executa o trabalho mesmo quando o sink declina. Em core/app/profile.rs:76–99, Observer repassa arquivo e linha e fixa módulo stages. São fronteiras da mesma observação. Os quatro receptores de encaminhamento e o encaminhador explícito não representam cinco intervalos adicionais. Provar quantidade de execuções, preservação de empréstimo e restauração de destino inclusive em unwind.
4. Distinguir launch.admitted de bind.*, quickcore.*, session.*, open.*, companion.spawn e worker.*. Provar por ramo, processo e thread quais locais são filhos síncronos observáveis. Conservar o evento selecionado e a ausência esperada em ramos mutuamente exclusivos. Não inferir herança do TLS em nova thread ou worker. Separar trabalho real fora da janela, recurso não ativado, filtro, perda, retorno ordinário com Err, cancelamento e tarefa nunca exercitada.
5. Controle focal proposto com relógio controlado, produtor simulado e operação que conta invocações. Variar destino ausente, habilitado, que recusa callback, fila cheia, trabalho que devolve erro e restauração aninhada. Exigir uma execução do trabalho e distinguir fechamento de captura de êxito da operação. Para pai [0,20) com filhos locais [2,10) e [7,14), a união ocupa 12 e o próprio vale 8 se a prova for íntegra. Um filho em outra thread não deve reduzir esse próprio. Coleta incompleta deve reter o estado de perda. Verificar a cobertura dos focais R244 existentes antes de acrescentar outro. Desligado, isolar o custo adicional de telemetria das leituras exigidas por uma via histórica habilitada.

## Registro revisável dos 6315 corpos

Manter o relatório manual como fonte da fila. Emitir cada variante sob o diretório privado de evidências da coleta, sem criar um TSV de aceitações. O registro mínimo já existe em sites-*.json por corpo, com status pending, posições, pai e locais. O pareamento completo usa alvo, fechamento ordenado de features, hash do recibo, hash do manifesto de fontes, arquivo, origem e dono. Uma linha pode mudar de posição mesmo sem mudar o nome. Nunca herdar estado só pelo nome, tamanho ou revisão kept/changed do ledger de custos.

Separar a fila de operações da decisão sobre cada corpo. A revisão humana deve apontar operação, fronteira, papel do corpo, gatilho, consumidor, frequência, unidade de volume, dependências, risco e prova. Começar pelos 23 com chamadas, pelos produtores e consumidores da mesma operação e pelas 59 entradas apenas com lacuna. Marcar separadamente os elos entre eles. Nos demais, partir das entradas CLI e dos serviços de thread, callbacks, falha e descarte, e cruzar o grafo de chamadas por variante. Um elo de nome sem binding comprovado continua pendente. Destacar os remanescentes sem chamador conhecido para revisão de FFI, dispatch por trait, callbacks registrados e geração de código. Jamais considerar uma função morta só porque não figura numa chamada sintática.

A revisão pode agrupar para leitura uma única responsabilidade com vários caminhos explicitamente enumerados. Cada posição continua com decisão independente e revisável. Um mesmo arquivo de prova só serve a mais de uma posição se especificar a correspondência e o controle negativo de cada uma. Manter o JSON de decisões externo como subconjunto esparso, sem inventar pendências ou decisões para completar o documento. Revisão antiga, mudança no conjunto de arquivos da variante ou prova alterada invalidam o vínculo. A primeira versão tem granularidade grossa de hash de variante. Uma edição distante pode exigir revisão nova. Um futuro mecanismo de comparação pode sugerir vínculos inalterados por hash de corpo e dependências, mas a confirmação permanece explícita.

Limite atual relevante. site_catalog._decide admite direct com chamada, partial com chamada, ou excluded sem chamada com justificativa, alternativa, condição de revisão e prova. Não representa ainda uma operação que mede internamente várias regiões diferentes, nem observação indireta demonstrada de um corpo sem chamada. Manter esses casos pendentes ou parciais. Não usar excluded como substituto de observação indireta, nem direct para aceitar todo método que contém um ponto. Uma revisão futura deve poder ligar uma posição a várias operações e exigir escopo e sites por operação. Vincular a prova do observador ao chamador, limites cobertos e entradas alternativas. A soma de intervalos de trabalho do mesmo corpo pode duplicar tempo. Confrontar união, perda e cobertura por operação antes de promover a decisão. O modo --require-sites é um controle de consistência do parecer estático, insuficiente para atestar o mérito da prova e o exercício real.

## Origem dos nove globs

Os sete locais de enum da árvore convergem para uma única declaração de 23 variantes, src/subsystems/android/binder/policy/principal.rs:6–34. Três construtores carregam dados (HostedActivity, VisualProbe, OtherApp). O reexport de policy/mod.rs:15 chega a binder/mod.rs:32 e a src/lib.rs:41 por subsystems::android. Não é necessário implementar um resolvedor externo de tipos para investigar esse primeiro recorte.

| Uso de variantes no perfil lib | Caminho até a declaração | Trabalho a preservar |
| --- | --- | --- |
| core/app/activity/broker_layout.rs:39, roles | #[path] no módulo binder_domain, alias Principal em binder_domain/mod.rs:19 e super no arquivo físico | Atribuir lista de participantes à montagem lógica correta |
| android/binder/context_transport/admission.rs:19, classify | super::FixturePrincipal em :2 e context_transport/mod.rs:4 | Distinguir construtor de chamada de observador |
| android/binder/domain/authorization.rs:251,331,349, window_peers, activity_peers e activity_region_peers | super::* em :2 e importação de policy em domain/mod.rs:24 | Não transformar padrões de autorização em eventos |
| linux/supervision.rs:114,128, visual_product e provisioning_roles | super::* em :2 e BinderFixturePrincipal em linux/mod.rs:155 | Não incorporar os testes inline de linux/mod.rs:205–235 |

Os dois restantes correspondem a io::ErrorKind em android/binder/context_transport/client.rs:77 e android/netd/control.rs:206. Conservar como externos sem resolução até prova da biblioteca de destino. Nenhuma regra global por sufixo ErrorKind ou Principal. A contagem de nove representa importações, não nove operações de duração faltantes.

## Macros por risco de interpretação

| Grupo sintático | lib | bin | Próxima pergunta |
| --- | ---: | ---: | --- |
| include_str! e include_bytes! | 43 | 38 | O caminho é argumento literal e a macro é realmente a de inclusão de dados? |
| env!, cfg! e concat! | 16 | 13 | Há expansão encadeada, máscara local ou seleção de ramo em tempo de execução? |
| unreachable! | 15 | 1 | Há argumentos executados no caminho de erro? |
| line! da CLI | 0 | 14 | Quais expressões de saída realmente executam em inspect.rs:35? |
| transaction_class!, setting!, asset! | 19 | 0 | O contrato local abrange lookup, fallback ou inicialização tardia? |
| addr_of!, offset_of! e asm! | 7 | 0 | Há expressão de endereço, operando ou código nativo fora do visitante? |
| thread_local!, macro_rules! e global_asm! de item | 21 | 1 | Há inicializador, corpo gerado ou fronteira não Rust? |

Amostragem lexical das posições em até oito linhas, sem emitir literais. Das 81 inclusões de dados, 58 include_str! e 18 include_bytes! exibiram a forma simples de um único literal, admitindo whitespace e vírgula final. As cinco restantes não passaram nessa triagem. Os nove env! também apresentaram a forma simples. Isso não prova a identidade da macro, o conteúdo, a elegibilidade do insumo ou a ausência de custo posterior. As 14 line! do binário são o controle negativo obrigatório contra dispensar builtins pela grafia. Preservar a inspeção independente de consumidores de insumos congelados.

## Ordem proposta de TDD após autorização

* **CAT11, vínculo da operação.** Fixture pequena com dois intervalos e um ponto no mesmo corpo, filho em outro corpo, ramos de operação distintos e duas variantes. Exigir atribuição por chamada física (arquivo, posição, espécie, nome e contexto) e ID de operação, sem contar o mesmo intervalo duas vezes. O ponto isolado comprova ocorrência, nunca duração. A revisão de apenas um intervalo mantém o outro pendente. Para cobertura indireta exigir escopo do observador, dono da dependência, prova de entrada alternativa e ressalva explícita se houver entrada descoberta. Recusar circularidade de cobertura, par entre alvos diferentes, nome de família sem posição, prova órfã, mudança de frequência e troca de operação não revalidada. Preservar a fila anterior em leitura e exigir versão nova para as declarações mais fortes. Não gerar decisões. Acrescentar contraprova de desligado e perdas no piloto de operação se o levantamento de focais revelar falta.
* **CAT12, globs locais.** Provar antes da mudança um enum local no mesmo arranjo de alias e reexport, filho com super::*, cfg falso e desconhecido em variantes, valor explicitamente importado, conflito entre dois globs e enum externo. Guardar em estrutura apenas do passe de sites os membros ativos do enum comprovado. Considerar visibilidade e resolução no ponto de declaração, incluindo módulos mapeados. Não fingir que todo enum é módulo. Permitir resolução positiva somente se a cadeia e o membro forem únicos. Não alterar arestas de governança. Comparar recibos em ambas as raízes na mesma árvore, com diferenças justificadas por posição e preservação do conjunto de controles negativos. A eventual redução de sete não concede uma única decisão sobre corpo.
* **CAT13, fronteira das macros.** Começar pelas inclusões de dados com argumento LitStr, delimitadores variados, raw string, multilinha, macro homônima local e importada, cfg desconhecido, uso anterior à declaração, concat aninhado e include! gerador. Exigir registro explícito de insumo estático por posição e origem identificada, sem exportar valor nem reabrir o insumo. Se a precedência lexical e a procedência não puderem ser demonstradas, conservar a lacuna. Nas macros locais com efeitos, separar análise dos argumentos da prova da expansão. Em especial thread_local! não executa seu inicializador toda vez que o nome é referenciado.

Nenhuma dessas três propostas muda contratos de autorização, ativa captura ou exige opção administrativa nova. Os pilotos são trabalho futuro. Até a decisão do mantenedor, o saldo de revisão continua em 6315 corpos e 203 registros de incerteza nos dois recibos. O exercício do artefato, a confirmação de correspondência de caminho/linha, o custo real desligado, a granularidade útil sob carga e a apresentação coerente ao usuário continuam provas separadas da fase 4.
