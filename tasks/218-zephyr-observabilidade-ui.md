# AET-218 — Zephyr Z10: CLI, Natural CLI, Settings e Dashboard/Studio

**Estado:** Em andamento (seletor `Legacy` vs `Zephyr` concluído em `0.23.27+185`; demais controles e painéis de telemetria planejados acompanhando `Z03–Z09`) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-211](211-zephyr-apresentador-rust.md).  
**Trilha:** Zephyr (`Z10`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Expor controles e observabilidade reais do Zephyr sobre o mesmo Core da CLI, na Natural CLI ([ADR 112](../docs/decisions/decisoes.md#adr-112--aether-natural-cli-determinística-sobre-a-cli-tradicional-e-o-core-compartilhado)), no [Aether Settings](182-configuracoes-android.md) e no Dashboard/Studio, sem duplicar regras de negócio e com overhead próximo de zero quando desativada.

## Checklist de implementação

- [x] Seletor `Legacy | Zephyr` (`GraphicsEngine`) em Core (`display.rs`, `graphics.rs`), CLI (`aether display graphics [legacy|zephyr]`), Natural CLI (`show/set display graphics` / `graphics engine`) e **Aether Settings → Display** redesenhado no estilo macOS System Settings (`NSSegmentedControl` + prévia de monitor + escala horizontal).
- [ ] Avaliar e mapear na sintaxe real da Natural CLI (ADR 112) as capacidades à medida que existirem no runtime: `with adaptive vsync`, `at 60 fps`, `with graphics profiling`, `on diagnosis profile in full mode and output html` (e aliases tradicionais equivalentes).
- [ ] Expor progressivamente no Aether Settings (somente quando suportado pelo runtime): backend gráfico, seleção automática, limite de FPS, VSync, escala da interface (já entregue), economia de energia, qualidade gráfica, diagnóstico gráfico e overrides por aplicativo.
- [ ] Painel no Dashboard e Studio (com proveniência explícita `EXACT`/`SAMPLED`/`ESTIMATED`/`UNAVAILABLE`): FPS solicitado/efetivo, frequência física, frame time, CPU/GPU time, frames perdidos, latência de apresentação, memória gráfica, texturas, buffers, cache de shaders, backend ativo, subsistemas QGK ativos, cópias por frame, espera em fences, damage/pixels processados e estado de cada componente Zephyr.

## Checklist de validação

- [x] Roundtrip CLI e controles negativos `0.23.27+185` (`run-20261225-180942.NbAI2eOx`), `6/6` Natural CLI e `15/0` `aether-settings` (`run-20261225-180745.y5Fmpv5k`).
- [ ] Paridade completa entre flags tradicionais, Natural CLI e Aether Settings para cada nova configuração exposta.
- [ ] Overhead da telemetria detalhada medido (desligada vs ligada).
