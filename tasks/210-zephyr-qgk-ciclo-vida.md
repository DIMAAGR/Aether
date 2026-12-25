# AET-210 — Zephyr Z02: ciclo de vida gráfico integrado ao QGK

**Estado:** Planejada · **Depende de:** [AET-209](209-zephyr-fundacao-core.md).  
**Trilha:** Zephyr (`Z02`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Modelar cada capacidade gráfica (dispositivo Metal, contextos, ANGLE, EGL/GLES, Vulkan, compilador de shaders, compositor, decodificação de vídeo, diagnóstico, texturas/buffers e apresentação) com estados independentes: `Dormant` → `Initializing` → `Active` → `Idle` → `Suspended` → `Released`.

## Critérios de conclusão

- [ ] Serviços sem interface não inicializam recursos gráficos desnecessários.
- [ ] Orçamento de recursos e liberação sob `Warning`/`Critical` do QGK sem destruir recursos ainda em uso pela GPU.
- [ ] Prevenção de inicialização duplicada sob concorrência e avaliação de múltiplos apps simultâneos.
- [ ] Custo de ativação tardia medido no primeiro frame e na primeira interação (`Z11`).
