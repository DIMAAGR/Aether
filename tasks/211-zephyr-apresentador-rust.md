# AET-211 — Zephyr Z03: apresentador nativo macOS em Rust (A/B com Swift)

**Estado:** Planejada · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md).  
**Trilha:** Zephyr (`Z03`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Implementar o apresentador nativo em Rust (`src/platforms/macos/`, avaliando `objc2`, `objc2-app-kit`, `objc2-foundation`, `objc2-metal`, `objc2-quartz-core`, `objc2-io-surface`) com `unsafe` restrito às fronteiras FFI, RAII, respeito à main thread do AppKit e autorelease pools corretos. Manter seleção A/B entre Swift e Rust até comprovar paridade total.

## Critérios de conclusão

- [ ] Paridade de janela, Dock, teclado, mouse, scroll, gestos, clipboard, resize, fullscreen, troca de monitor, HiDPI, escala, permissões, Aether Settings, encerramento e apresentação Metal.
- [ ] Sem vazamentos nem ciclos de retenção; benchmark A/B Swift vs Rust (`Z11`) em `phys_footprint` (baseline `aether-window` = `41,64 MiB` repouso / `76,03 MiB` pico no Uptodown), `T0→T8` e latência de interação.
- [ ] Apresentador Swift só é removido em decisão posterior após paridade e vantagem comprovadas.
