# AET-247 · custo da seleção e pintura do ícone

Em `29688f39`, o inventário de `src/subsystems/android/package/icon.rs` lista 15 funções de produto. A leitura incluiu chamadas indiretas por closures e argumentos dentro de macros. O contador observa as entradas em `resolve` e `attr` nas fixtures, sem extrapolar tempo, memória ou quantidade de leituras do APK.

| Símbolo | Revisão | Decisão por chamada |
|---|---|---|
| launcher_metadata | changed | O teste de cor da camada passava por `color → resolve` e voltava a `resource → resolve` se o resultado fosse XML, PNG ou erro. Cor literal segue direta, referência resolve uma vez e caminho literal continua recusado. Preservados a autonomia do label e os limites distintos do PNG principal e das camadas. A validação XML na closure protege também chamadas de gradiente. |
| resolve | kept | Cada salto pode mudar o ID. Manter seleção por configuração e teto de oito saltos. |
| check_png | kept | O cabeçalho e cada dimensão têm critérios distintos. Cada camada tem seus próprios bytes. |
| attr | kept | Primeira correspondência na lista, nomes distintos. Reuso local no chamador. |
| reference | kept | Valida o tipo antes de aceitar um ID. |
| color | kept | Gradientes exigem cor. Continuar rejeitando caminho nesse ponto. |
| number | kept | Tipos e limites específicos por atributo, incluindo alpha ausente ou inválido. |
| path_data | kept | Prefixo, tamanho e alfabeto são controles independentes. |
| viewport | kept | Abertura, fechamento e duas dimensões necessárias ao quadrado. |
| vector | kept | Cada camada tem desenho e fechamento de grupo próprios. Ordem fundo e frente é observável. |
| draw | kept | Ramos de cor, vetor e bitmap mutuamente exclusivos. Conferir viewport antes de gerar caminhos. |
| base64 | kept | O tamanho do slice é um campo constante por grupo usado para copiar e preencher. Sem percurso extra ou nova alocação nessa consulta. |
| paint | changed | Recebe cor já encontrada e alpha numérico. Os quatro nomes dinâmicos por caminho passaram a literais. Preservados ordem de validação, transparência, IDs e emissão de gradientes. |
| gradient | kept | A segunda consulta de lista vazia ocorre após possível inserção de stops de fallback. |
| paths | changed | Reaproveita as duas buscas do orçamento na pintura. Conferir os dois custos antes de resolver qualquer um. Comprimento do SVG antes e depois das escritas mede crescimento. |

## TDD isolado

macOS 27.0 26A428 arm64, rustc 1.100.1, Python 3.11.6. Cada ID abaixo é sufixo de `run-20261228-` no diretório local de evidências. Cada execução compila somente o recorte de produção e executa um teste Rust novo por nome exato, em processo próprio.

| Caso | Red (Python 1) | Green (0) | Refactor (0) | Resultado |
|---|---|---|---|---|
| R247-ICO1 · test_adaptive_layer | 175707.Tt9fwVuO | 175728.xg4Qykps | 175740.IOArF1Fi | 9 → 5 resoluções para cinco referências incluindo cor, XML, PNG, PNG truncado e ID inválido. Nenhuma para cor direta ou caminho literal. |
| R247-ICO2 · test_path_paints | 175713.ZfUmHjfG | 175729.0TptgCwJ | 175741.0vZxZw6Z | 4 → 2 buscas de atributos de cor por caminho. SVG exato, 32 referências aceitas, a 33ª recusada antes de resolver, marcação inválida rejeitada. |

No Red as asserções de preservação passaram antes da divergência de contagem. No Green houve reuso dos resultados. Na refatoração a classificação de camada passou a um único match sobre o valor e os nomes de alpha passaram a literais. `rustfmt --edition 2024 --check src/subsystems/android/package/icon.rs` retornou 0 em `175741.bQWTqYZr`.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B -m unittest -v tests.reconstrucao.icon_cost.IconCost.test_adaptive_layer
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B -m unittest -v tests.reconstrucao.icon_cost.IconCost.test_path_paints
```

`tests/reconstrucao/icon_cost.py` extrai a closure e a pintura reais. Substitui os tipos de entrada, acesso a ZIP, leitura de XML e resolução de tabela por fixtures locais. O PNG mínimo cobre somente os 24 bytes de cabeçalho verificados. A prova não cobre APK integrado, seleção real de densidade, decodificação visual ou lançamento. Não há alteração de configuração, contrato Android ou API pública.
