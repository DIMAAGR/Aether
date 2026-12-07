# AET-105 — Materializar interfaces e platforms

**Estado** — Em andamento. Autorizada.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 2

2a. `src/cli` → `src/interfaces/cli`, `main.rs` → `interfaces::cli`. 2b. `src/platform` → `src/platforms`, ajustar `lib.rs`, imports internos, consumidores de caminho e taxonomia no passo que os move. Dependem do inventário de 1.

## Critérios de conclusão e validação

A, B, compilar driver e variantes, verificar AET-094 e os dois consumidores físicos conforme a tabela seguinte. Comprovar antes/depois a igualdade de argumentos, ajuda, stdout, stderr, status e caminho `__runner`. No backend, comparar também D e a identidade dos inputs de E/F. Reverter cada rename junto com sua declaração Rust, scripts e links.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit para CLI e outro para backend. Reverter o movimento com a declaração Rust, documentação e consumidores físicos correspondentes.

## Movimento da CLI

A entrada do binário passou a `interfaces::cli::run`. O módulo de interface é privado ao executável. A visibilidade de `run` alcança `main`, e os outros cinco módulos da CLI mantêm seus bytes. A biblioteca fica fora desse movimento. Na origem e no candidato, `--help` e `--version` saíram com 0. Comando desconhecido, `call --timeout` incompleto e `__runner` sem argumentos saíram com 2. Para os cinco vetores, stdout e stderr foram comparados byte a byte entre execuções diretas, incluindo os fluxos vazios. As integrações cobriram os caminhos válidos, retorno 42/7, sinal e timeout. Os inventários com 133 e 139 testes mantiveram todos os nomes.

A reversão de 2a reúne o diretório da CLI, sua fachada, `main.rs` e links correspondentes. A reversão de 2b será independente.

**Ocorrência no perfil experimental.** Na série de 2a, as 100 execuções convencionais passaram. A repetição 87 da primeira série JIT terminou com código 101. Em `published_code_is_not_writable_outside_the_window`, o helper retornou 0 onde se esperava SIGBUS (10). `signal_from_child` retorna 0 para qualquer status que não seja `WIFSIGNALED`, sem registrar o status bruto. Essa observação limita o diagnóstico da causa. O log integral está em `run-20261206-221328.0N8UcNLq`. Na origem e em 2a, o Cargo usou o mesmo executável de testes da biblioteca, SHA-256 `6601892065b82ff3bf91008247e804c3b340b1892396172ddadd93cd9333de2e`, com o mesmo caminho de artefato e sem recompilação da biblioteca no movimento da CLI. A autorização e a conclusão de segurança do MAP_JIT continuam as da AET-093. Os resultados de uma nova série são contados separadamente.

A segunda série JIT de 2a completou 100/100, sem alteração de código ou do oráculo (`run-20261206-221752.KoSTiaEW`). O M00 de 2a terminou com status 0 (`run-20261206-221319.wiYXNZeS`).
