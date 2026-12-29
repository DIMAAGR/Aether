# AET-247 · Chamadas no catálogo e na configuração

Plano anterior ao corte, base 6a5059db. Executar um seletor por processo com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.catalog_calls.CatalogCalls.test_libraries`, substituindo apenas o nome. Rust isolado em diretório privado, sem Cargo, serviços ou distribuição externa.

| ID | Seletor | Oráculo e proteção |
| --- | --- | --- |
| R247-CATX1 | test_libraries | Um acesso ao mapa por pedido, distinguir biblioteca ausente, imagem, staged, obrigatória, exceção opcional, inventário incompleto e prova do Manifest. |
| R247-CATX2 | test_attributes | Limitar a busca linear de duplicatas em 256 atributos e não procurar name de tags ignoradas. Conferir prioridade de erro, entidades, filtros de partição, splits e CompatChanges. |
| R247-CATX3 | test_scan | Contar push no scanner em dois fragmentos, overlay, APK e cinco classes restantes. Dublês de digest e offset registram bytes e dão posição fixa. Preservar Interrupted, erro final e APK sem bloco. |
| R247-CATX4 | test_merge | No máximo três alocações novas para 256 arquivos distintos, conservar primeiro registro, ordem e erro do primeiro conflito. |
| R247-CATX5 | test_json | Comparar bytes com serialização independente, listas vazias, escapes e versões alternativas. Orçamento de 256 quoted mais oito alocações fixas para 256 nomes externos, sem contar realocações. |
| R247-CATX6 | test_text | Uma classificação por item, saída literal, quatro grupos, ordem de razões e empate estável, lista vazia e versões. Conferir o custo adicional de manter referências simultaneamente antes da decisão. |

O contador de alocações reaproveita FRESH_COUNTER e ignora realocações. Os predicados da configuração e o scanner de inventário são os das fontes. Não há prova de SHA-256, verificação de assinatura de APK ou montagem do classloader.

## Execuções em 29/12/2026

macOS 27.0, rustc 1.100.1, Python 3.11.6, prefixo dos logs locais `run-20261229-`. A montagem inicial de CATX1 e CATX2 falhou antes de rustc em 020407.TWspAwEb e 020407.bSGgItTE. O marcador da comparação de chave ocorria em dois métodos. Restrita a injeção ao predicado tipado de tag, sem mudar o oráculo.

| Caso | Red (1) | Green (0) | Refactor (0) | Observação Red → Refactor |
| --- | --- | --- | --- | --- |
| CATX1 | 020421.O9EcfLQP | 020528.cJZn1xoO | 020619.Oj5zV9OW | 4 → 3 consultas a libraries em 3 pedidos. |
| CATX2 | 020422.5qUoS0V1 | 020530.Qv4HwJiW | 020619.h8oMuuVj | 32.640 → 2.012 comparações explícitas do prefixo linear. 2 → 0 procuras por name de tags ignoradas. |
| CATX3 | 020408.swolx1lU | 020531.fmPBLM7L | 020620.2r7AabbG | 2 → 0 envios do overlay ao scanner, APK preservou 2, demais mantiveram zero. |
| CATX4 | 020411.cZCrJLS0 | 020532.HX2O9Eer | 020620.KuJStuHH | 770 → 2 alocações novas em merge com 256 itens. |
| CATX5 | 020411.A9QUrNTQ | 020532.kdhxxL7r | 020621.QtaMSvpx | 269 → 263 alocações novas para 256 nomes em outside. |
| CATX6 | 020412.391eniQw | 020533.V4FYJUOy | 020621.zsq11csK | 20 → 5 chamadas group, 11 → 7 reason em 5 itens. |

Os seis Red atingiram o último controle de custo com as asserções semânticas anteriores satisfeitas. Os resultados de Green e Refactor coincidem. CATX2 mede as comparações lineares da fatia. A árvore ordenada adicional também compara chaves e aloca nós depois do oitavo atributo. A prova não mede esse custo nem latência de análise de XML. CATX5 exclui crescimento do String e realocações por definição.

A instrumentação auxiliar do mesmo caso CATX6 comparou Vec::capacity em 020557.NAqJxGll (render de 6a5059db, expectativa histórica de 20 classificações) e 020559.Bo0vXYIE (render novo). Para os quatro grupos não vazios o pico da capacidade conjunta dos vetores passa de 4 para 16 referências, acréscimo de 96 bytes em arm64. O caso vazio mantém zero, o de um grupo com dois itens mantém 4. Essa medida isola armazenamento dos ponteiros, sem cabeçalhos, scratch do sort ou alocador. Aceita-se o custo transitório para computar as classes uma vez. Cada balde cai ao ser escrito, todos antes de calcular alternativas. Reavaliar com inventários grandes e distribuição de classes se o pico do comando for limitante.

Os controles foram executados em série, sem Cargo ou bateria. Comparação exata do módulo de testes congelados em system_config com a base não encontrou diferença. Diff dos três arquivos de produto sem erros de espaços. [Revisão por método](revisao_catalog_calls.md).
