# AET-215 — Zephyr Z07: HWUI/Skia diretamente sobre Metal e cache incremental de shaders

**Estado:** Planejada (posição 6 na ordem revisada do [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental)) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md), [AET-213](213-zephyr-compositor.md).  
**Trilha:** Zephyr (`Z07`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Substituir a evicção tudo-ou-nada do cache `graphics-programs` (`angle_display.c:96-147`: `32 MiB`, apaga tudo acima de `24 MiB`) por política LRU/incremental segura **e investigar o caminho HWUI/Skia diretamente sobre Metal** (`Android UI → HWUI/Skia → Zephyr Metal → GPU`), preservando o HWUI original e o comportamento Android.

## Checklist de implementação e investigação

- [ ] Evicção LRU/incremental por tamanho e idade em `graphics-programs/`, preservando isolamento por instalação, `O_NOFOLLOW` e verificação de integridade.
- [ ] Investigação técnica: **Skia Ganesh Metal vs Skia Graphite Metal** na versão do Skia utilizada pelo Android 15 do projeto.
- [ ] Avaliar fronteira Android ↔ Darwin: ABI, transporte de comandos, compartilhamento de superfícies, `RenderNode`, `DisplayList`, `RenderThread`, fontes, texto, gradientes, sombras, animações e efeitos gráficos.
- [ ] Não substituir o HWUI por widgets incompletos ou UIs recriadas no macOS.
- [ ] Se a integração direta Skia Metal exigir alterações excessivas, documentar impedimentos objetivos e alternativas antes de prosseguir.
- [ ] Se viável, produzir prova de conceito com `Counter` e `Fossify Calculator`.

## Checklist de validação

- [ ] Benchmark frio vs quente (`Z11`) do cache LRU em apps Flutter (`0→59` shaders, `-68,7%` na `Z00`) e HWUI pesados (`VLC`, `Uptodown`, `F-Droid`).
- [ ] Controles negativos de cache corrompido, symlink e estouro de quota.
- [ ] Comparativo PoC Skia Metal vs ANGLE em desempenho, memória, precisão visual, estabilidade e complexidade de manutenção.
