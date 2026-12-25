# AET-218 — Zephyr Z10: CLI, Natural CLI, Settings e Dashboard/Studio

**Estado:** Planejada · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-211](211-zephyr-apresentador-rust.md).  
**Trilha:** Zephyr (`Z10`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Expor controles e observabilidade reais do Zephyr (ex.: seleção A/B de apresentador Swift/Rust, backend gráfico, orçamento/cache de shaders e telemetria) sobre o mesmo Core da CLI, na Natural CLI ([ADR 112](../docs/decisions/decisoes.md#adr-112--aether-natural-cli-determinística-sobre-a-cli-tradicional-e-o-core-compartilhado)), no [Aether Settings](182-configuracoes-android.md) e no Dashboard/Studio, sem duplicar regras de negócio.

## Critérios de conclusão

- [ ] Paridade entre flags tradicionais, Natural CLI e Aether Settings para toda configuração exposta.
- [ ] Painel de telemetria gráfica com proveniência explícita (`EXACT`/`SAMPLED`/`ESTIMATED`/`UNAVAILABLE`).
- [ ] Custo de observabilidade próximo de zero quando desativada.
