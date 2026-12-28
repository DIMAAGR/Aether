# AET-242 · Executor focal de Rust

28/12/2026 · base `0ef394ce` com alterações locais preservadas · macOS 27.0 26A428 arm64, Python 3.11.6 stdlib. [Matriz](matriz.md) e [ADR 084](../../decisions/decisoes.md). Sem Cargo real, CI, legado ou bateria. Ferramenta interna sem superfície na CLI de produto ou Settings.

[Executor](../../../tools/architecture/focused.py) e [teste](../../../tools/architecture/test_focused.py). A fixture escreve em diretório temporário um TSV com os quatro campos obrigatórios `id`, `target`, `name`, `features` separados por tabulação, seguido de coluna de metadados. Simula subprocess.run e os dois canais com bytes. O teste de módulos usa os nomes reais autorizados para a ferramenta, incluindo controles de alvo e prefixo. SHA-256 finais do executor `a358e7a14c85bfe4fb11a5da9c622d71a648dc6103f77d2337c9686732d66ae0` e do teste `ce2846358708e344f46a64eb50d3994e1f4ce83f5f19dfc2d09071ff3e1f23ca`. Antes de acrescentar o segundo método o teste tinha SHA-256 `71cdbca76700eac2ea4871003acb97963b458308285a42f448f981577e3e1f82`.

Um comando por passagem, em subshell privada, máscara externa 022 preservada.

```sh
(umask 077; ~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tools.architecture.test_focused.FocusedTests.test_exact_case)
(umask 077; ~/.local/share/aether-context-tools/bin/evidence-run python3 -B -m unittest tools.architecture.test_focused.FocusedTests.test_tool_modules)
```

Cada diretório em `~/.local/share/aether-context-tools/logs/` contém stdout.log, stderr.log e exit.txt originais. O tempo reportado por unittest tem resolução de 1 ms e não constitui benchmark.

| ID | Passagem e motivo | Diretório | Um teste, status e tempo |
|---|---|---|---|
| R242-FOCAL | Red. Controle inicial retornava zero sem autorização ou confirmação. As 20 variantes detectaram aprovação indevida ou ausência de chamada exata | run-20261228-161731.HwUGJ6HX | 1, 5 ms |
| R242-FOCAL | Green. Recusa de ID inválido, duplicação, nome legado, opção injetada, zero, ignorado, nome errado, duplicação de recibo, erro e fatal. Quatro alvos positivos conferem argv e bytes | run-20261228-161844.63pUFgzt | 0, 7 ms |
| R242-FOCAL | Refactor. Separação da validação do nome e do recibo | run-20261228-161858.RAaHWLUt | 0, 4 ms |
| R242-TOOL | Red. O prefixo restrito a tests recusou o nome qualificado de módulo | run-20261228-161904.qN6GHwn9 | 1, < 1 ms |
| R242-TOOL | Green. Aceitar também layers e metrics apenas no binário da ferramenta | run-20261228-161910.YopYyax0 | 0, < 1 ms |
| R242-TOOL | Refactor. Centralização dos prefixos permitidos | run-20261228-161915.0iV4PPyP | 0, < 1 ms |
| R242-FOCAL | Repetição seletiva do contrato afetado | run-20261228-161915.EsN5poeC | 0, 4 ms |

Uso previsto sob evidence-run com `python3 tools/architecture/focused.py ID`. O cadastro é fixo em `tests/reconstrucao/cases.tsv`. Colunas adicionais têm largura constante. Usar `-` para defaults ou lista por vírgulas. Casos Python ficam apenas no inventário. Cada caso Rust precisa de módulo reconstrucao ou reconstrucao_* em lib, bin:aether e test:reconstrucao. Para tool:architecture, usar tests::, layers::tests:: ou metrics::tests:: com defaults. O executor verifica a autorização antes da criação do processo, preserva os bytes de ambos os canais e recusa recibo ambíguo. Ele mantém a saída em memória até o retorno. Restringir o uso a casos focais com saída pequena e diagnósticos nos dois canais. Só o coletor de sessões independente pode verificar fatais em logs externos. Em divergência de libtest, bloquear o ID e revisar o recibo sem ampliar o filtro.
