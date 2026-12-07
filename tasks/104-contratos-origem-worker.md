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
