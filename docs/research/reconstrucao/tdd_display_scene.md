# AET-250 · Cena e Parcel

[Grafo e decisões](revisao_display_scene.md). Plano antes do Red. Cada seletor usa uma cópia de produção em diretório privado, sem os testes congelados. Dublês de display, autoridade periférica, aplicação, foco e invólucro do Parcel. O mapa de camadas e o leitor e escritor de valores Binder são os reais. As sondas de chamadas e comparações estão restritas à cópia do piloto. Trocar apenas o método de `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.display_scene.DisplayScene.test_dialog'`.

| Caso | Método | Controle e expectativa |
| --- | --- | --- |
| DS1 | test_dialog | Sem alocação de pilha para consulta do topo. Autorizar só base e primeiro candidato. Controlar ordem, invisíveis, overlay, PID divergente, retirada e consulta integral. |
| DS2 | test_windows | Nenhuma comparação de chave de camada na projeção sem sinks e sem mudanças. Controle de crop e latch, atualização de pai oculto, falha de titular, ciclo, preservação de Arc e ausência de commit parcial. |
| DS3 | test_merged | Sem alocações novas para 2048 IDs ignorados. Conferir lista vazia e grande, posição e classe de erro para contagens inválidas, 24 truncamentos e bytes extras. |
| DS4 | test_null | Uma chamada ao Writer comum. Comparar todos os bytes e conferir leitura nula, posição e fim. |

Sem medir tempo de quadro ou alocações de crescimento. Não há SurfaceFlinger em execução nem comunicação com convidado. Recuo local em cada função, sem mudança de API.

## Resultados de 29/12/2026

macOS 27.0, rustc 1.100.1 edição 2024, Python 3.11.6. Prefixo local `~/.local/share/aether-context-tools/logs/run-20261229-`. Cada execução isolou um único seletor. O Red falhou na asserção instrumental, com código 1. Green e Refactor passaram com 0.

| Caso | Red | Green | Refactor | Observado |
| --- | --- | --- | --- | --- |
| DS1 | 010522.Mbq2STd5 | 010553.iMQRmjs9 | 010611.ng3E8zna | De uma alocação e quatro consultas a may_submit para zero e duas no topo. A enumeração integral conserva ordem e interrompe no primeiro visível alheio. |
| DS2 | 010524.7NWjACin | 010555.ZCZuYkh5 | 010612.LgEjlFtL | De 1188 comparações de LayerId para zero em 128 camadas sem sink, sem mudanças. O controle com janela real da cena preservou rejeição, estado e Arc. |
| DS3 | 010525.e51w6xwO | 010555.kbTP5kOP | 010613.7MMmnMhN | De uma alocação a zero para os IDs mesclados. O consumo em erro continuou condicionado pelo orçamento de palavras e pelos i64 completos. |
| DS4 | 010526.foP3lBaZ | 010556.BHqStwXV | 010614.B1c57BVr | De zero para uma delegação ao Writer comum, com os mesmos 28 bytes. |

No Refactor, a elegibilidade da base seleciona a fatia de candidatos uma vez. Foram documentados o vínculo entre camada e estado provisório, a delegação do objeto nulo e o descarte de valores da lista. Comparação byte a byte em 9d74936e confirmou igualdade dos dois sufixos cfg(test) e do teste interno de preferência de taxa. A redução de comparações de DS2 não é uma medição do restante de apply. Os diagnósticos sintéticos de rejeição são esperados. Sem Cargo, prova gráfica real ou integração Binder neste recorte.
