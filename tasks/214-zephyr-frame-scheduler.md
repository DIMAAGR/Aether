# AET-214 — Zephyr Z06: frame scheduler e VSync real (`CADisplayLink`)

**Estado:** Planejada (posição 3 na ordem revisada do [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental), logo após `Z02` e `Z04`) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md).  
**Trilha:** Zephyr (`Z06`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Substituir a cadência lógica fixa de `60 Hz` por um frame scheduler integrado ao Android e ao monitor físico (representação racional sem drift acumulado), preservando a decisão C11 da [AET-152](152-latencia-de-interacao.md) (`displaySyncEnabled = false` em janela, `true` em fullscreen).

## Checklist de implementação

- [ ] Auditoria completa de todas as ocorrências fixas de `60 Hz`, `16_666_667 ns` e `16.67 ms` (`display.rs:112`, `surface_flinger.rs:1815-1816,1887`, `presentation.rs:828,834-835`, `display_manager.rs:124`, `vsync.rs`).
- [ ] Modos de operação: `Adaptive`, `Fixed`, `Uncapped`, `Application requested` e `Display native`.
- [ ] Representação racional sem drift acumulado cobrindo (sem limitar a enumeração fixa): `23.976`, `24`, `25`, `29.97`, `30`, `48`, `50`, `59.94`, `60`, `72`, `75`, `90`, `100`, `119.88`, `120`, `144`, `165`, `180`, `240` Hz.
- [ ] Integração com: `Choreographer`, `SurfaceFlinger`, `FrameTimeline` (quando aplicável), refresh rate solicitado pelo app, `CADisplayLink` / mecanismo nativo apropriado, frequência variável (ProMotion), hot-plug, troca de monitor em execução, fullscreen e economia de energia.
- [ ] Preservação estrita da decisão C11 da [AET-152](152-latencia-de-interacao.md): não introduzir sincronização extra indiscriminadamente em modo janela.
- [ ] Sem busy-wait contínuo e sem redraw redundante em repouso; backpressure e controle de frames em voo preservando callbacks Android legítimos.

## Checklist de validação

- [ ] `CompositorTiming`, `DisplayManager` e `vsync.rs` refletem a taxa real do monitor hospedeiro (inclusive mudança de tela/taxa e hot-plug).
- [ ] Drift acumulado nulo em séries longas nas taxas fracionárias (`23.976`, `29.97`, `59.94`, `119.88`).
- [ ] Avaliação de latência toque→quadro (mediana, p95, p99) preservando ou melhorando os `~10 ms` em janela (`AET-152`).
- [ ] Ausência de tearing em fullscreen e estabilidade de frame pacing em vídeo (`VLC`), scroll e animações.
