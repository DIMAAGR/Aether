# AET-244 · Índice de cobertura do relatório

Plano anterior à edição do produto, d83a14e6, 28/12/2026. [Diagnóstico da sessão](revisao_telemetry_session.md), [contrato](../../../tasks/244-perfil-hierarquico.md), [agregador](../../../src/core/services/telemetry/aggregate.rs).

## Fluxo e hipótese

- **accumulate 17, manter.** collect em session.rs:157–183 chama o acumulador somente para o modo agregado dentro da cota. O BTreeMap de Groups ordena sites e consolida chamadas, erros, bytes, máximo e total por tupla. A escrita agregada em export.rs:77 consome os grupos. Uma soma por site pede outra estrutura de dados que uma vista de filhos. Não alterar o agregado por analogia.
- **Batch::coverage 46, medir.** Batch::encode em export.rs:105 constrói um índice por lote detalhado ou Trace, após a drenagem. Para um lote completo com P pais há um BTreeMap temporário e um vetor de referências separado por pai. Cada vetor não vazio aloca mesmo quando tem um único filho. Lote aberto, fragmentado ou com qualquer perda não pode calcular tempo próprio. Um lote de raízes não precisa de armazenamento de filhos.
- **Coverage::exclusive_ns 66, preservar cálculo.** encode em export.rs:132 consulta o mesmo índice para cada evento na ordem de entrega. O contrato subtrai somente a união dos filhos diretos da mesma thread e trace, preserva ausência quando há inversão, autorreferência ou intervalo local fora do pai e evita subtrair netos em duplicata. Não inferir validade global do grafo a partir dessas verificações locais.
- **Hipótese.** Substituir apenas o índice transitório por uma fatia de referências ordenada por pai e início. Medir uma única alocação dimensionada pela quantidade de filhos e zero crescimento, inclusive com IDs não densos. Aceitar o custo explícito de contar referências antes de reservá-las somente se os controles confirmarem a economia de alocações. Atalhos de faixa para consultas fora dos IDs presentes evitam busca binária para cada folha de um leque. Comparar também o caso sem filhos e o relatório incompleto. A ordem de eventos do Batch e o JSON permanecem contratos de saída.

## Plano focal

R244-INDEX1 percorre uma cadeia de profundidade 64, uma floresta de muitos pares e controles sem filhos. R244-INDEX2 percorre leque fora de ordem, empate, sobreposição, descendência, vínculo remoto, pontos e rejeições locais. Piloto com rustc fora do Cargo e contadores no alocador da fixture. Medir separadamente construção, consultas e emissão, mantendo a mesma carga útil e conferindo campos observáveis antes do custo. Não atribuir ganho de duração à contagem. Reverter os dois métodos privados e a representação de Coverage em conjunto se mudar o resultado ou se o custo temporal no lote invalidar a escolha.

## Execução focal e resultados

[Pilotos](../../../tests/reconstrucao/telemetry_aggregate.py) em macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024. O auxiliar selecao.pilot compila em diretório temporário os contratos, agregador e exportador reais com uma definição mínima do modo Detailed. O contador reutiliza allocations.py com duas extensões locais para contabilizar a soma de tamanhos pedidos em alloc e o número de chamadas de realloc. A fixture e o destino de saída são preparados fora da medição. A consulta, medida depois da construção, exigiu zero alocações e zero crescimentos em todos os casos. A coluna de relatório conta alocações novas em write_json inteiro, inclusive a construção do índice e o buffer de preparação de JSON. Não inclui realocações desse buffer. Não interpretar os bytes de alloc como pico residente nem como soma do tráfego de realloc.

Executar separadamente na raiz com metodo igual a test_deep_and_sparse ou test_overlaps_and_loss.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.telemetry_aggregate.AggregateIndex.$metodo"
```

| Caso | Red | Tentativa de Green | Green | Refactor |
| --- | --- | --- | --- | --- |
| R244-INDEX1 | 194736.7hG56CVE | 194756.A3YnzZsp | 194804.hEGYJUNu | 194826.bGgjcsVz |
| R244-INDEX2 | 194739.IQDsuXyN | 194757.GFwJ0KRq | 194805.KAAGjKuW | 194829.BQu1kXXD |

IDs com prefixo `run-20261228-`. Os Reds falharam no custo final depois das comparações de tempo próprio e dos campos exportados. A primeira tentativa de Green falhou em compilação com E0282 na ordenação pelo par de chaves. Especificar o tipo Vec<&Event> resolveu a inferência. Unittest retornou 1 nessas quatro execuções e 0 nas quatro de Green e Refactor, com um piloto por comando. Sem Cargo, teste legado ou bateria.

| Entrada | Índice · alocações antes → depois | Bytes em alloc | Crescimentos do índice | Alocações no relatório |
| --- | --- | --- | --- | --- |
| 64 raízes | 0 → 0 | 0 → 0 | 0 → 0 | 1 → 1 |
| Cadeia de 64 | 73 → 1 | 5.792 → 504 | 0 → 0 | 74 → 2 |
| 512 pares independentes | 596 → 1 | 48.352 → 4.096 | 0 → 0 | 597 → 2 |
| 64 raízes e 1 filho | 2 → 1 | 400 → 8 | 0 → 0 | 3 → 2 |
| Sobreposição, vínculos e ponto | 3 → 1 | 432 → 64 | 1 → 0 | 4 → 2 |
| Lote aberto, fragmentado ou com perda | 0 → 0 | 0 → 0 | 0 → 0 | 1 → 1 |
| Leque de 1.024 filhos | 2 → 1 | 400 → 8.192 | 8 → 0 | 3 → 2 |

No leque, o volume da primeira reserva cresce porque o vetor já nasce dimensionado para todas as referências. O valor antigo de 400 bytes não conta os oito crescimentos subsequentes. Não há evidência de redução de pico ou de tempo nesse caso. O piloto de sobreposição espera no pai de 100 ns a união dos intervalos [20,60], [20,50], [40,80] e [80,90], totalizando 70 ns cobertos e 30 ns próprios. O filho de 40 ns com neto de 5 ns fica com 35 ns. Outro trace ou thread não reduz a duração local. O ponto de duração zero também não. Filhos invertidos, autorreferentes ou fora do intervalo tornam a duração própria do pai indisponível. Para lote incompleto, a saída de cada duração própria é null.

## Implementação e limites finais

**Mantido** accumulate 17. **Alterados** Batch::coverage 46 e Coverage::exclusive_ns 67. O primeiro conta referências com pai e só reserva se houver alguma em lote completo. São dois percursos dos eventos quando há filhos, um em lote só de raízes e nenhum em lote incompleto. Em seguida ordena apenas as referências por pai e início. A fila recebe escopos no encerramento e pode intercalar threads. A ordem de chegada não garante a ordem de início nem a contiguidade de irmãos. Não há ordenação estável prévia reutilizável. Empates no instante inicial não alteram a união, pois a fronteira coberta retém o maior fim. A sequência de spans exportados é verificada contra o vetor original sem reordená-lo.

No Refactor, a primeira chave e os limites do índice dispensam busca binária no primeiro grupo, nos lotes sem índice e nos IDs fora da faixa. Para o leque com um único pai, toda folha possui ID diferente do único grupo, portanto todas retornam diretamente. Nas árvores mistas, partition_point procura o início em custo logarítmico no número de filhos indexados, seguido do percurso até a chave mudar. Em comparação com o mapa anterior, a ordenação global pode custar mais que várias ordenações locais e a busca em chaves internas pode comparar mais elementos. O benefício demonstrado é redução de alocações na construção, sem afirmação de ganho de latência. A validação temporal por forma de árvore permanece na fase 4.
