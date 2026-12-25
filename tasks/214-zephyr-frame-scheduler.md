# AET-214 — Zephyr Z06: frame scheduler e VSync real (`CADisplayLink`)

**Estado:** Planejada · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md), [AET-213](213-zephyr-compositor.md).  
**Trilha:** Zephyr (`Z06`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Substituir a cadência lógica fixa de `60 Hz` (`display.rs:112`, `surface_flinger.rs:1815-1816,1887`, `presentation.rs:828,834-835`: `16_666_667 ns`, `max_acquired_buffers(60)`) por scheduling orientado à taxa real do monitor (`CADisplayLink` / ProMotion) e offsets calibrados, preservando a decisão C11 da [AET-152](152-latencia-de-interacao.md) (`displaySyncEnabled = false` em janela, `true` em fullscreen).

## Critérios de conclusão

- [ ] `CompositorTiming`, `DisplayManager` e `vsync.rs` refletem a taxa real do monitor hospedeiro (inclusive mudança de tela/taxa).
- [ ] Avaliação de latência toque→quadro (mediana, p95, p99) preservando ou melhorando os `~10 ms` em janela (`AET-152`).
- [ ] Ausência de tearing em fullscreen e drift acumulado nulo.
