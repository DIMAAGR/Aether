# AET-241 · Admissão e consulta ELF

Plano anterior ao Red, base 9d74936e. [Análise](revisao_execution_elf.md). Piloto em temporário privado com os módulos ELF de produção, unidades e inteiros reais sem os blocos de teste. Nenhum mapeamento ou execução de biblioteca. Rodar cada seletor em série, substituindo apenas o método em `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.execution_elf.ExecutionElf.test_wx'`.

1. R241-ELF1 `test_wx`. Comparar integralmente erro e êxito contra referência por página para 81 combinações de R, RW e RX, 24 permutações e 59 formas de RELRO com cortes internos, nulos, limites exatos e overflow. Exigir zero alocações na admissão W^X sem conflito de 64 MiB. Trocar o conjunto de páginas por interseção de intervalos. Guardar a ordem e disjunção antes do cursor monotônico. Para entradas fora de ordem escolher a primeira página pelo mínimo a cada trecho mutável.
2. R241-ELF2 `test_symbols`. Contar na cópia do piloto as entradas em read_symbol e gnu_lookup. Exigir uma busca e uma leitura por candidato no sucesso direto ou ABS64. Colisão exige comparação do nome completo. Verificar ainda nome ausente, importação, definição inconsistente, índice anterior a symoffset, offset de string, binding, seção reservada e fim fora do código. Carregar linha e índice no retorno privado de gnu_lookup, aceitar linha pré-lida somente quando o índice conferir e concentrar validação de chamada.

Recuo por operação. Nenhuma alteração aos testes existentes, ao protocolo do runner, a APIs públicas, ao limite de imagem ou aos regimes admitidos. Os contadores não medem tempo.

## Evidência de 29/12/2026

macOS 27.0, Python 3.11.6 e rustc 1.100.1, edição 2024. Cada sufixo completa `~/.local/share/aether-context-tools/logs/run-20261229-`. Um seletor por invocação, com saída 1 por custo no Red e 0 no Green e no Refactor.

| Caso | Red | Green | Refactor | Antes e depois |
| --- | --- | --- | --- | --- |
| R241-ELF1 | 005907.pQDn0jys | 005936.o9oZxTZY | 005952.zaGoIvrC | 114696 comparações de resultados por execução. Na imagem sem conflito, 681 alocações novas antes e zero depois. |
| R241-ELF2 | 005909.9mHujlLg | 005937.ot3jw6ry | 005954.1legru0w | Pares de leituras de linha e buscas GNU, em chamada direta e ABS64, primeiro sem e depois com colisão. De (2,1), (4,2), (3,1), (6,2) para (1,1), (1,1), (2,1), (2,1). |

O Refactor reutilizou o fim exclusivo de cada segmento gravável e documentou as pré-condições de ambas as otimizações. Os casos não medem o custo do loader em execução, a política de proteção do host ou o tempo de abertura. Nenhum teste legado ou suíte de regressão nesta etapa.
