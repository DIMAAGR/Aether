# AET-111 — Isolar a projeção Darwin e o dono da reserva

**Estado** — Autorizada na sequência AET-109 a AET-114, após aceite de AET-108 em `de3b2a4`.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-105](105-pilares-fisicos.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 8

Após 1, 2b e 6a. 8a. `platforms/macos/memory/{reservation,protection}`, com `release/Drop` juntos. 8b. Separar `alt_stack/actions/code_ranges/frame` do Linux em passos próprios. 8c. Projetar os campos de `ucontext_t` em `platforms/macos/signals/context`.

## Critérios de conclusão e validação

A–F no perfil atingido. Nas falhas de load/unmap, confirmar dono e liberação única. No sinal, conferir máscaras, altstack, GPR, FP/SIMD, x18 e retomada. Preservar sincronização/atomics da inscrição e ausência de heap ou lock adicional no handler. Reverter VM, grupos de sinal e projeção nativa separadamente.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Separar reserva, proteção, pilha alternativa, ações e projeção de contexto.
