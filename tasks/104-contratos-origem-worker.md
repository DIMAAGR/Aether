# AET-104 — Fixar a ABI e o ciclo de vida do worker

**Estado** — Planejada. Autorizada.

**Dependências** — Inventário da árvore de origem e ADR 017.

## Entrega do lote 1

Antes de mover código, fixar API, nomes do libtest, identidades dos insumos, layout de frames e destinos `bl` do driver release. Registrar separadamente o ciclo do worker (reserva, autorização, inscrição de sinais, stubs) e as falhas que terminam o filho.

## Critérios de conclusão e validação

A–D, mais o bootstrap Bionic do conjunto C. Capturar ABI e comportamento em ambos os perfis antes de comparar candidatos. Incluir nomes de símbolos e a estratégia TLV de produção. Se um alvo omitir o caminho pelo linker, usar o driver que realmente o alcança. Os dois contratos são verificáveis independentemente.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter a verificação de ligação e o registro de ciclo de vida de forma independente.

## Contrato de ligação de origem

O driver diferencial **release** mantém vivos os cinco destinos. Cada ponte tem uma lista exata de chamadas diretas, incluindo a saída de thread no caminho SVC. A continuação comum devolve o controle à pilha Darwin. O [oráculo versionado](evidencias/104-quadros-arm64.tsv) fixa, em ordem, nome do quadro, contagem de instruções, SHA-256 da desmontagem normalizada e destinos de `bl`. O digest conserva operandos e converte endereços de ramos locais em deslocamentos relativos ao início do quadro. A inspeção é específica à toolchain certificada. Conferir uma mudança de ferramenta antes de renovar a referência.

Para reproduzir em macOS ARM64, compilar nos dois perfis, identificar o executável emitido para o alvo e executar a verificação abaixo em cada um. O relatório de símbolos complementa os testes de argumentos, retorno, registradores, x18 e TLS. [Verificador](../tests/differential/host/worker_abi.py) · [Assinaturas e quadros](../docs/research/architecture-audit.md#a-ponte-estática-arm64--linux)

```sh
cargo test --locked --release --test differential --no-run --message-format=json
cargo test --locked --release --test differential --features jit-publication --no-run --message-format=json
python3 tests/differential/host/worker_abi.py "$driver" --expect tasks/evidencias/104-quadros-arm64.tsv
```

A origem convencional e a experimental reproduziram os cinco quadros (75, 73, 69, 22 e 16 instruções). Logs privados do coletor `run-20261206-220955.qhGvDk03` e `run-20261206-221000.mSZ5pbV2`. Os endereços absolutos pertencem a cada link.
