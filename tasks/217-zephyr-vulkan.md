# AET-217 — Zephyr Z09: caminho Vulkan e WSI sobre Metal

**Estado:** Planejada (condicional; integra a investigação da [AET-035](035-graficos-vulkan.md)) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-212](212-zephyr-memoria-zero-copy.md).  
**Trilha:** Zephyr (`Z09`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Avaliar e provar um primeiro caminho Vulkan WSI sobre Metal (ex.: MoltenVK ou tradução dedicada) com fixture própria, documentando extensões suportadas, memória externa (`AHardwareBuffer` ↔ `IOSurface`/`MTLTexture`), sincronização e divergências frente ao Android 15 de referência.

## Critérios de conclusão

- [ ] Fixture Vulkan própria compilada e executada no Android de referência e no Aether (hoje `UNAVAILABLE` na `Z00`).
- [ ] Criação e apresentação de superfície validadas com controles negativos de extensões ausentes e validação de WSI.
- [ ] Feature flags do sistema só anunciam Vulkan quando a capacidade real estiver demonstrada.
