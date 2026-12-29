# AET-245 · resultados de abertura no Studio

Plano em 6ffb8fe2 antes de alterar a implementação. [Grafo do Studio](migracao_studio.md), [origem 261](indices/migracao.tsv) e [revisão anterior](revisao_studio_calls.md). As estatísticas continuam pertencendo a interfaces/admin/src/bench.rs. A vista só pede projeções por desenho. Nenhum cache entre sessões, habilitação de medição ou alteração de prova legada.

## Contratos e contraprovas

1. R245-LVIEW1 tests.reconstrucao.launches_split.LaunchesSplit.test_projection. Extrair o fluxo da comparação no topo antes e depois da divisão com as implementações reais de Group::values, Group::phase, summary e ordenação do Admin. Contar entradas nos métodos, sem inferir temporização. Grupos em ordem diferente da apresentação, recusados, duplicados por regime, sem regime e válidos de 1, 99 e 100 amostras. Comparar a projeção, escala, condições, amostras individuais e as nove medianas com o cálculo direto. Esperado por grupo admissível do topo, uma extração de abertura e nove de fase, dez resumos no total. O histórico, lista e métricas complementares têm outros denominadores.
2. R245-LVIEW2 mesmo módulo e classe, test_reference. Extrair a decisão de group_compare, manter a guarda de seleção, conferir ausência, índice inválido, referência igual ao grupo e mudança de direção. Nenhuma extração sem referência. Duas com referência. Comparar veredito, escassez e empates com bench::compare sem alterar os quartis.
3. R245-LVIEW3 test_routes. Prova estrutural de migração sem nova rota para medir, mantendo seleção, guarda de grupos vazios, confirmação explícita e layouts. Conferir destinos e visibilidade. Não iniciar janela ou laboratório.

## Divisão e recuperação

Em interfaces/studio/src/pages, launches/mod.rs mantém measured, named_app, launches e launch_plan. launches/comparison.rs recebe ms, mib, strip, phases, launch_results, phase_table, launch_history, group_list e group_compare. O pai precisa apenas de launch_results como pub(super). Extrair uma projeção Latest por grupo escolhido, por empréstimo da lista local. O quadro e a tabela usam a mesma mediana. Não substituir ausência por zero na tabela. Conservar recusa visível, p99 apenas com população suficiente, índice de cada grupo, eleição por regime, escolha de arquivo e direção de referência existentes. O primeiro retorno à origem única reverte o conjunto por completo. Preservar a declaração mod launches em pages/mod.rs e o chamador benchmarks.rs:16–33. Sem novo comando ou opção de Settings.

## Resultado por destino

* [launches/mod.rs](../../../interfaces/studio/src/pages/launches/mod.rs), mantidos measured (21), named_app (30), launches (41) e launch_plan (150). Os grupos ainda vêm de bench::groups, com os filtros de app e regime anteriores. A escolha de plano não inicia uma medição. A guarda de atividade e a confirmação vêm antes de measure, e o comparador não recebe caminho para iniciá-la. A revisão de integração no Refactor recolocou o import explícito de div usado pelo pai.
* [comparison.rs](../../../interfaces/studio/src/pages/launches/comparison.rs), mantidos ms (15), mib (18), strip (22), launch_history (331) e group_list (403). Novo latest (120) percorre os regimes na ordem do Admin, escolhe o primeiro grupo não vazio de cada regime e preserva o índice no vetor original. Toda abertura medida em u64 passa para f64 finito. Com população não vazia há resumo. O vetor de pontos não é reordenado para desenhar. Group::phase delega o cálculo da mediana ao Admin uma vez por posição. Nenhuma cópia do Group ou retenção entre desenhos.
* Alterados phases (82), launch_results (143), phase_table (248) e group_compare (472). A escala e os pontos compartilham o mesmo resumo da abertura. A barra converte as opções em um array local, sem o Vec anterior, e mantém a largura mínima. A tabela conserva o marcador de ausência e o cálculo independente das demais métricas. O detalhe só solicita os dois conjuntos a Group::values dentro da comparação com referência elegível. O histórico e a lista permanecem com outros resumos. Seleção por posição, colisões de horário no vínculo ao arquivo e reagrupamento completo continuam dívidas separadas.

## Execução

macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6, [piloto](../../../tests/reconstrucao/launches_split.py) SHA-256 `60152441c17d22f42cc19c6ac2e6693b298b43052a7f06d1d05d8ffd7f602ea4`. Uma prova por invocação em série. Antes de cada uma conferi memory_pressure -Q e df -k . com mínimos observados de 32% e 3553596 KiB. Trocar o método no exemplo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.launches_split.LaunchesSplit.test_projection
```

Prefixo run-20261229-. Red com saída 1. Green e Refactor com saída 0.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| LVIEW1 | 031732.b0BgQgYA | 031804.8Dd00SLj | 031818.4f7m7bSL |
| LVIEW2 | 031734.SiKHzOYQ | 031805.gjyAVqrX | 031820.B7ElwZzu |
| LVIEW3 | 031735.3kU0DA9C | 031806.DrQGLHAd | 031820.iblKjiB0 |

Em Red as duas extrações antigas emitiram alertas de variável não utilizada (r e b, presentes na parte visual excluída). Os controles de equivalência passaram antes das contraprovas. Para os três grupos do topo, a instrumentação contou 63 → 30 chamadas de Group::values, incluindo as de fase, 54 → 27 de Group::phase e 60 → 30 de summary. O cálculo considera a parte comum à barra e à tabela. A referência ausente, igual, inválida e igual após ajustar o índice passou de uma para zero extrações em cada caso. As quatro comparações válidas preservaram duas extrações e um compare cada, incluindo TooFew. A terceira prova falhou pela presença da origem antiga e após a divisão confirmou o limite estrutural e os controles de rota.

Refactor local da apresentação e dos imports, com formatação e repetição das três provas. Busca por caminho e análise de dependências via Context Mode, estado Git via daily/RTK, conferência direta das expressões para montagem e divisão. Não se mediram latência, uso de GPU ou bytes da janela. Rustc isolado validou só o modelo e os trechos extraídos, sem compilar os widgets GPUI. A integração do binário permanece com a coordenação. Sem Cargo, benchmark ou execução de medição pelo Studio nesta unidade.
