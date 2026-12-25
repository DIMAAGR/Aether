# AET-215 — Zephyr Z07: HWUI/Skia e cache incremental de shaders/pipelines

**Estado:** Planejada · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md), [AET-213](213-zephyr-compositor.md).  
**Trilha:** Zephyr (`Z07`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Substituir a evicção tudo-ou-nada do cache `graphics-programs` (`angle_display.c:96-147`: `32 MiB`, apaga todos os arquivos ao passar de `24 MiB`) por política LRU/incremental segura e investigar caminho acelerado direto para HWUI/Skia (avaliando backend Metal ou redução da tradução GLES→Metal).

## Critérios de conclusão

- [ ] Evicção LRU por tamanho e idade preservando isolamento por instalação e verificação de integridade.
- [ ] Benchmark frio vs quente (`Z11`) do tempo de ligação de shaders em apps Flutter e HWUI pesados (ex.: VLC, Uptodown, F-Droid).
- [ ] Avaliação técnica documentada sobre HWUI Skia Metal vs GLES/ANGLE.
