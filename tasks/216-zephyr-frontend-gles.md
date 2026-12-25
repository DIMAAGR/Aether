# AET-216 — Zephyr Z08: frontend GLES próprio e redução/substituição da ANGLE

**Estado:** Planejada · **Depende de:** [AET-208](208-zephyr-auditoria-baseline.md) .. [AET-215](215-zephyr-hwui-shaders.md).  
**Trilha:** Zephyr (`Z08`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Somente após os ganhos de `Z00–Z06`, avaliar e implementar progressivamente um frontend GLES 2/3 (e ES 1.1 se necessário) direto sobre Metal sob seleção A/B com `angle_display`, visando reduzir ou eliminar a dependência externa da ANGLE (`libEGL.dylib` + `libGLESv2.dylib`, `15 MB`) e o overhead residual de processo/memória (`angle_display` = `87,31 MiB` repouso / `178,72 MiB` pico na `0.23.24+182`).

## Critérios de conclusão

- [ ] Coexistência A/B entre ANGLE e frontend Zephyr GLES preservando o confinamento de processo do [ADR 096](../docs/decisions/decisoes.md#adr-096--egl-e-gles-do-aplicativo-sobre-angle).
- [ ] Equivalência visual em `egl_probe`, `gles_stream`, `render-probe`, Flutter fixture e apps da baseline.
- [ ] Vantagem mensurável em memória e latência (`Z11`) antes de qualquer decisão de remoção da ANGLE.
