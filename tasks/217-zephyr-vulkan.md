# AET-217 — Zephyr Z09: frontend Vulkan independente e WSI sobre Metal

**Estado:** Planejada (condicional, posição 8 no [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental); integra [AET-035](035-graficos-vulkan.md)) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-212](212-zephyr-memoria-zero-copy.md).  
**Trilha:** Zephyr (`Z09`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Projetar o frontend Vulkan de forma **independente do GLES** (sem caminho obrigatório GLES→Vulkan→Metal): no macOS `Android Vulkan → Zephyr Vulkan → Metal → GPU`, com separação limpa para futuro backend `Native Vulkan`.

## Checklist de implementação e investigação

- [ ] Avaliar MoltenVK como referência e alternativa funcional inicial (licença, ABI, extensões, manutenção).
- [ ] Mapear e implementar progressivamente: Android Vulkan Loader, Vulkan WSI, `ANativeWindow`, Swapchain, SPIR-V → MSL, descriptor sets, command buffers, memory heaps, primitivas de sincronização, pipeline cache e external memory (`AHardwareBuffer` ↔ `IOSurface`/`MTLTexture`).
- [ ] Não anunciar versões ou extensões Vulkan que ainda não sejam implementadas corretamente.

## Checklist de validação

- [ ] Fixture Vulkan própria compilada e executada no Android de referência e no Aether (hoje `UNAVAILABLE` na `Z00`).
- [ ] Criação e apresentação de superfície validadas com controles negativos (extensões ausentes, WSI inválido, handles inválidos).
- [ ] Feature flags do sistema só anunciam Vulkan quando a capacidade real estiver comprovada.
