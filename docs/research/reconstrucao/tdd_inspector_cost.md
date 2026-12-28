# R165-VIEW · Consulta do QGK Inspector por referência

Em 28/12/2026 sobre 96e3a26f, após a [revisão de custos e do dono](revisao_inspection_cost.md), a unidade de trabalho é uma composição da página. O caso exige a mesma sessão, filtro, ordem e seleção com zero cópias de Session, Event e Gate. Em Services não deve ocorrer derivação de Gates. Em Gates, Timeline e Graph a consulta deve usar uma única árvore por composição. As contagens pertencem ao piloto e não são duração ou custo total do Studio.

## Piloto e reprodução

[inspector_cost.py](../../../tests/reconstrucao/inspector_cost.py) usa `selecao.pilot` com rustc 1.100.1, edição 2024, Python 3.11.6, macOS 27.0 arm64, em diretório temporário. Extrai a escolha de sessão de `collect::default`, o início de `qgk`, o ramo de Services e a consulta que precede a construção das linhas. Mantém a ordem relativa das consultas e a chamada mutável de service_map. Substitui o desenho por valores comparáveis e o Admin por três definições estáticas com contadores em Clone e tree. O próprio carregamento da fixture antecede a leitura dos contadores e constrói os elementos sem cloná-los.

Executar individualmente com metodo igual a test_services ou test_gate_views na raiz. Cada execução usa um processo isolado.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.inspector_cost.InspectorCost.$metodo"
```

IDs locais com prefixo `run-20261228-`. Tuplas na ordem chamadas de tree, cópias de Session, Event e Gate. Cada Red falhou na contagem após conferir os resultados da consulta, saída do piloto 101 e unittest 1. Green e Refactor tiveram um caso por execução com saída 0 e o mesmo resultado.

| Caso | Red | Antes | Green | Refactor | Depois |
| --- | --- | --- | --- | --- | --- |
| R165-VIEW1 test_services | 191502.HjZ5YkwM | 2, 2, 8192, 2 | 191536.4kr9coG7 | 191554.KWOVlMSZ | 0, 0, 0, 0 |
| R165-VIEW2 test_gate_views | 191507.c14DuCs5 | 9, 9, 36864, 21 | 191537.wR1hRMDZ | 191555.aPLbQNrf | 9, 0, 0, 0 |

Ambos começam sem sessão. Em seguida há duas sessões de 4.096 eventos cada, uma encerrada e outra viva. VIEW1 transmite a consulta em minúsculas Unicode ao mapa na sessão viva e na escolha explícita da outra. O filtro não encontrou Gates e o Red ainda clonou o selecionado em cada chamada. VIEW2 exercita os três modos com filtro neutro, busca que cruza o espaço entre ID e provedor acentuado, detalhe oculto pelo filtro, escolha inexistente, nenhuma correspondência e troca de sessão. Confere o padrão display.buffers e o primeiro elemento quando o ID não existe.

## Alteração e revisão

Em [pages/qgk.rs](../../../interfaces/studio/src/pages/qgk.rs), `Studio::qgk` 36 mantém viva a lista publicada por um clone de Arc. Seleciona com o mesmo resolvedor chamado por default_session. Isso permite o empréstimo mutável do Studio em service_map sem copiar o diário nem alterar a assinatura pública. O modo Services retorna antes de criar árvore, filtro de Gates, seleção e aviso. Nos demais o filtro vazio dispensa a formatação por linha. A lista ainda aloca um vetor curto de referências, limitado pelo catálogo. O detalhe consulta a árvore inteira mesmo quando a busca oculta a linha.

`gate_tree` 177 e `gate_timeline` 248 recebem uma fatia de referências e mantêm contagem, estados, etapas e consumidores. `gate_graph` 332 preserva geometria e identificação dos nós. A closure do canvas conserva apenas arestas e flags. No Refactor ficou explícita a propriedade do Arc, a consulta do primeiro elemento passou a ocorrer somente se a busca falha e o iterador do gráfico desempacota a referência. Removido ramo sem uso do extrator do aviso. `step_color` 20, `holding` 28, `gate_row` 163, `gate_detail` 429 e `gate_side` 636 permanecem como revisados. Nenhuma mudança em Admin, seleção de permissões, Settings, Trim ou nos pilotos anteriores de inspector.py.

O piloto não exercita a biblioteca GPUI, o parser de um diário real, o custo interno de tree nem a aparência do gráfico. A compilação de Studio e a validação integrada pertencem à coordenação do lote. Permanecem os controles de R165-09. Para reverter, restaurar em conjunto a consulta e os três consumidores de linhas de qgk.rs, preservando os casos para registrar qualquer regressão.
