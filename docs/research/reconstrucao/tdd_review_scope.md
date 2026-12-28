# AET-242 · R242-Q4 · escopo da fila de revisão

Base `19d73da1`. [review.py](../../../tools/architecture/review.py) recebe opcionalmente um único `--scope admin` ou `--scope studio`. Sem a opção, continua usando `src` e `indices/revisoes.tsv`. O escopo escolhe um par fixo de raiz e índice. Admin usa `interfaces/admin/src` e `indices/revisoes_admin.tsv`. Studio usa `interfaces/studio/src` e `indices/revisoes_studio.tsv`. Todos os índices ficam em `docs/research/reconstrucao`. Não há parâmetro para informar outra raiz ou índice.

## Origem e consumidores

- `tools/architecture/main.rs:114–123` entrega a pasta src do diretório corrente a `inventory_calls::run`. O scanner ordena os caminhos e registra nomes relativos. O mesmo executável pode ser chamado dentro de cada interface, sem alteração de Rust. A [receita de uso](../../../tools/architecture/README.md#reviewing-admin-and-studio) mantém um arquivo original por escopo.
- `review.py::main` 120 seleciona o par antes da leitura e percorre apenas a raiz correspondente. Mantém o corte temporal, os tamanhos e o SHA-256 dos arquivos com revisão. `read_ledger` 104 mantém o formato de seis colunas e a exigência de evidência. Um índice ausente falha sem consulta a outro escopo.
- `inventory` 27 continua conferindo arquivos e corpos completos. `queue` 77 continua associando caminho relativo, posição, nome e digest e produzindo as mesmas colunas. Não há passagem adicional sobre outra árvore. A chave relativa pode coincidir entre crates. O formato de recibo não identifica a crate e tampouco prova sua procedência quando caminhos e tamanhos coincidem. O operador precisa preservar a associação entre diretório de coleta e recibo.

## TDD focal

[Review.test_scope_pairs_source_and_ledger](../../../tools/architecture/test_review.py#L56) usa Python 3.11.6 em macOS 27.0 arm64. Em diretório temporário privado, copia apenas o script, cria três raízes, recibos TSV sintéticos, índices e evidências locais. Cada raiz contém um método com os mesmos bytes, nome e posição e um arquivo marcador diferente. Invoca o script a partir de outro diretório. A execução confirma a decisão e a evidência de cada escopo, recusa recibos trocados sem emitir linhas e rejeita caminho, opção abreviada e escopos repetidos. A última passagem também verifica ausência do índice de Admin.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest tools.architecture.test_review.Review.test_scope_pairs_source_and_ledger
```

| Passagem | Evidência | Resultado |
|---|---|---|
| Red | `run-20261228-185229.qPrlbfF3` | 1, o comando padrão funcionou e o pedido Admin saiu com 2 por opção desconhecida |
| Green | `run-20261228-185240.HCf7yOjb` | 0, um teste com seleção fixa e recusa de mistura |
| Refactor | `run-20261228-185255.C0XgisLv` | 0, um teste com par padrão explícito e controles de abreviação e índice ausente |

O arquivo de testes não consta do inventário congelado. Os métodos anteriores ficaram intactos. A prova não executa o scanner, Cargo ou os inventários reais de Admin e Studio. Não valida tempo de execução do produto. A reversão da opção conserva o comando padrão e os registros separados para auditoria.
