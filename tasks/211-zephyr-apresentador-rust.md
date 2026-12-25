# AET-211 — Zephyr Z03: apresentador nativo macOS em Rust (A/B com Swift)

**Estado:** Planejada (posição 4 na ordem revisada do [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental), após `Z02`, `Z04` e `Z06`) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md), [AET-212](212-zephyr-memoria-zero-copy.md).  
**Trilha:** Zephyr (`Z03`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Implementar o apresentador nativo do Zephyr em Rust (`src/platforms/macos/`), sobre o fluxo zero-copy da `Z04`, mantendo seleção A/B entre Swift e Rust até comprovar paridade total, estabilidade e vantagem mensurável.

## Checklist de implementação

- [ ] Avaliar e escolher crates nativas (`objc2`, `objc2-app-kit`, `objc2-foundation`, `objc2-metal`, `objc2-quartz-core`, `objc2-io-surface`) e impacto em binário/build/memória.
- [ ] Rust seguro por padrão: `unsafe` restrito às fronteiras inevitáveis de FFI, invariantes documentadas, encapsulamento seguro das APIs Objective-C e RAII para recursos.
- [ ] Respeito estrito à main thread do AppKit, autorelease pools corretos e integração com o event loop nativo.
- [ ] Seleção A/B funcional via `PresenterBackend` (`src/core/app/graphics.rs`, CLI e Settings).
- [ ] Paridade de recursos existentes:
  - [ ] Janela nativa e Dock / integração macOS.
  - [ ] Teclado, mouse, scroll, gestos e área de transferência.
  - [ ] Redimensionamento, tela cheia, mudanças de monitor, Retina/HiDPI e escala configurável.
  - [ ] Fluxos de permissões e comunicação com o Aether Settings.
  - [ ] Encerramento limpo, tratamento de falhas e apresentação Metal (`IOSurface`/zero-copy da `Z04`).

## Checklist de validação

- [ ] Decomposição de memória separando AppKit, frameworks do sistema, runtime e recursos gráficos (não atribuir automaticamente ao Swift toda a memória do processo `aether-window`, baseline Uptodown `41,64 MiB` repouso / `76,03 MiB` pico).
- [ ] Ausência de vazamentos e ciclos de retenção (`leaks` / `footprint` / encerramento repetido).
- [ ] Benchmark A/B Swift vs Rust (`Z11`) em `phys_footprint`, `T0→T8`, `frame_time p50/p95/p99` e latência de interação (preservando `AET-152` C11).
- [ ] Regressão de compatibilidade nos apps `Perfect` antes de qualquer decisão posterior de remoção do apresentador Swift.
