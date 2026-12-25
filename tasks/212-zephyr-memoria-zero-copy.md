# AET-212 — Zephyr Z04: memória gráfica compartilhada e zero-copy (`IOSurface` / fences)

**Estado:** Planejada · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md).  
**Trilha:** Zephyr (`Z04`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Eliminar os readbacks síncronos GPU→CPU (`glReadPixels` em `angle_display.c:679-740` e `image_read` em `L779-799`), o flip vertical por 3× `memcpy`/linha, o tráfego de quadros no socket `REPLY_LIMIT = 64 MiB`, o loop de opacidade alpha em CPU (`display.c:1452-1453`) e as fences síncronas (`glFinish` em `display.c:1628`), adotando buffers compartilhados (`IOSurface` / `MTLTexture` / `MTLSharedEvent` ou fences reais).

## Critérios de conclusão

- [ ] Fluxo zero-copy comprovado entre renderizador, compositor e apresentador para `RGBA`/`RGBX`/`RGB565`.
- [ ] Sincronização por fences reais sem corrupção visual nem race entre GPU e CPU.
- [ ] Controles negativos de isolamento, tamanho inválido, descritor alheio e encerramento abrupto do produtor.
- [ ] Redução medida de bytes copiados, tempo de `eglSwapBuffers` e footprint de `angle_display` (`Z11`).
