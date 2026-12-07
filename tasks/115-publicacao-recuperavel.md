# AET-115 — Avaliar publicação recuperável e reúso do worker

**Estado** — Condicional. Fora da refatoração autorizada.

**Dependências** — [AET-109](109-ownership-memoria-observacao.md), [AET-111](111-contexto-sinais-vm.md), [AET-113](113-composicao-worker.md)

## Entrega do lote 12

Após 6/8/10, se aprovada a necessidade de persistência. Um supervisor pode iniciar outro filho com o contrato atual. Reutilizar o mesmo worker ou retirar código em execução exigiria ADR, posse por sessão/geração, parada de threads e protocolo de revogação.

## Critérios de conclusão e validação

A–F e negativos. Induzir falha após cada fase de instalação, confirmar retirada de sinais, pins, FDs, TLS, stubs e VM antes de admitir outra sessão. Provar duas sessões seguidas no mesmo processo. Para publicação dinâmica, testar troca com executores concorrentes e I-cache. Manter filho descartável como rota operacional de retorno.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Retirar a capacidade aprovada como unidade e usar o filho descartável.
