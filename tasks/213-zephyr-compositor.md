# AET-213 — Zephyr Z05: compositor dinâmico e gerenciamento de superfícies

**Estado:** Planejada · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md).  
**Trilha:** Zephyr (`Z05`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Substituir a varredura `cover()` e composição/escala em CPU (`surface_flinger/app_layers.rs:160-200`) e o kernel compute `present_rgbx` com `framebufferOnly = false` (`android_window.swift:1209-1250,1292`) por composição orientada a camadas/damage regions diretamente na GPU.

## Critérios de conclusão

- [ ] Composição preservando janelas, diálogos/painéis (`AET-199`), overlays (`6+`), crops, alpha e escala sem artefatos.
- [ ] Avaliação de `framebufferOnly = true` (render pass) vs compute shader com medições reais (`Z11`).
- [ ] Redução de CPU de composição e eliminação de leituras CPU de quadros opacos.
