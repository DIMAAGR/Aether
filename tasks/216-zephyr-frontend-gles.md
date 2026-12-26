# AET-216 — Zephyr Z08: frontend GLES próprio e substituição progressiva da ANGLE

**Estado:** Planejada (etapa 6 da [ordem aprovada](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) em 26/12/2026) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md), [AET-214](214-zephyr-frame-scheduler.md), [AET-221](221-zephyr-nucleo-metal.md).  
**Trilha:** Zephyr (`Z08`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Implementar progressivamente um frontend GLES 2/3 (e ES 1.1 se necessário) direto sobre Metal (`Android Application → Zephyr GLES → Metal Command Encoder → GPU`) — **não um wrapper que apenas encaminha para ANGLE** — visando reduzir ou remover a dependência externa da ANGLE (`libEGL.dylib` + `libGLESv2.dylib`, `15 MB`) e seu overhead residente (`angle_display` = `87,31 MiB` repouso / `178,72 MiB` pico no Uptodown `0.23.24+182`).

## Prova que vem antes

- [ ] Traduzir todos os shaders GLSL ES já vistos nos apps e no laboratório. Comparar leitor próprio que gera a forma interna da `naga` com o tradutor da ANGLE isolado. A `naga` sozinha não lê GLSL ES.

## Checklist de implementação

- [ ] Escrever em Rust sobre o [núcleo Metal](221-zephyr-nucleo-metal.md).
- [ ] Todo recuo para a ANGLE é registrado e reprova a medida.
- [ ] Preservar confinamento de processo do [ADR 096](../docs/decisions/decisoes.md#adr-096--egl-e-gles-do-aplicativo-sobre-angle) e ANGLE como backend de referência e fallback.
- [ ] Garantir que fallback ocorra **somente em fronteira segura de contexto, sessão ou share group** (nunca alternar entre ANGLE e Zephyr no meio de comandos com estado compartilhado).
- [ ] Começar por fixture gráfica isolada e cobrir progressivamente:
  - [ ] Context creation e Surface creation.
  - [ ] Clear, Viewport e Scissor.
  - [ ] Buffers e Vertex attributes.
  - [ ] Textures e Framebuffers.
  - [ ] DrawArrays e DrawElements.
  - [ ] Blending, Depth e Stencil.
  - [ ] Synchronization, Shader compilation, Pipeline state e Resource lifecycle.
- [ ] Avaliar reutilização de compiladores/tradutores de shaders maduros (evitar reimplementar compilador do zero).
- [ ] Resolver antecipadamente capacidades, extensões, tabelas de funções, formatos, pipelines, estados reutilizáveis e estratégias de alocação.

## Checklist de validação

- [ ] Suíte pública de GLES da Khronos (dEQP), com a lista exata do que passou. Sem declarar conformidade.
- [ ] Testes diferenciais contra ANGLE atual, `egl_probe`, `gles_stream`, `render-probe`, Flutter fixture, testes de conformidade aplicáveis, Android físico de referência (quando disponível) e apps da baseline.
- [ ] Vantagem mensurável em memória e latência (`Z11`) antes de qualquer decisão ou aprovação de remoção da ANGLE.
- [ ] Baseline `M00` e apps `Perfect` sem regressão.
