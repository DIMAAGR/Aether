# AET-106 — Encapsular os contratos de supervisão e diagnóstico

**Estado** — Planejada. Execução aguarda autorização própria.

**Dependências** — [AET-105](105-pilares-fisicos.md)

## Entrega do lote 3

Depois de 2a, mover `Outcome/Termination` para `core/contracts/supervision` e `Check/State` para `core/domain/diagnosis` em dois passos. Preservar a API via reexport em `supervisor` e `doctor`. Revisar a visibilidade de cada auxiliar separadamente, inclusive os `#[doc(hidden)]` usados por outros crates.

## Critérios de conclusão e validação

A, B, `cargo check --locked --all-targets --all-features` e compilação explícita do driver. Mesmas variantes, campos, classificação e apresentação no CLI, inclusive sinal e timeout. Desfazer cada movimento de tipo com seu reexport. O grupo de serviços permanece conceitual.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit por tipo público com seu reexport.
