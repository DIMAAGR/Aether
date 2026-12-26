# AET-221 — Zephyr Z12: núcleo gráfico em Rust sobre Metal

**Estado:** Planejada (etapa 1 da ordem aprovada em 26/12/2026) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md), [AET-219](219-zephyr-benchmarks.md).
**Trilha:** Zephyr (`Z12`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Plano:** [motor próprio](../docs/architecture/zephyr-motor-proprio.md#7-plano-reestruturado)

## Objetivo

A base que o compositor, a janela, o motor 2D, o GLES e o Vulkan vão usar: dispositivo, filas, recursos, passes, pipelines e sincronização. Roda no processo gráfico isolado, sem janela e sem app.

## Implementação

- [ ] Escolher a ligação com o Metal por medida: `objc2-metal` contra uma ponte C pequena. Registrar custo por chamada, tamanho e licença.
- [ ] Regras e estado em `src/subsystems/zephyr/`. Metal em `src/platforms/macos/`. Sem `Box<dyn Trait>`, trava ou alocação no caminho de cada quadro.
- [ ] Comparar Metal 4 e Metal clássico no mesmo teste e fixar um caminho só. O macOS mínimo do projeto é o 26.
- [ ] Alinhar o alvo declarado no código ao macOS 26. Hoje a `build.rs` e o provedor ANGLE usam 14.
- [ ] Capacidades lidas do dispositivo com `supportsFamily`. Nada fixo para o M3.
- [ ] Shaders próprios compilados na build e conferidos por digest. Nenhum texto de shader compilado na abertura.
- [ ] Buffers, texturas e IOSurface com dono claro e reaproveitamento por classe.
- [ ] Passes com ação de carga e gravação explícitas.
- [ ] Sincronização por evento Metal, sem espera na CPU por quadro.
- [ ] Orçamento, repouso e pressão pelos estados do QGK.

## Validação

- [ ] Testes de imagem fora da tela: limpar, retângulo, textura, mistura e recorte, contra pixels esperados.
- [ ] Mesma cena em Metal puro, ANGLE e núcleo novo. A diferença para o Metal puro é o custo do Zephyr.
- [ ] Negativos: recurso em uso liberado, tamanho inválido, textura de outro dono, dispositivo perdido, orçamento estourado.
- [ ] Memória em repouso e pico, com pressão `Normal` e `Warning`.
- [ ] Avaliar a exposição no [Aether Settings](182-configuracoes-android.md).

**Reversão.** O núcleo entra sem nenhum caminho de app ligado a ele.
