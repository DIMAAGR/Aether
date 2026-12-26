# AET-214 — Zephyr Z06: frame scheduler e VSync real (`CADisplayLink`)

**Estado:** Em andamento, lote 1 entregue na `0.23.34+192` sem aceite, lote 2 planejado (posição 3 na ordem revisada do [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental), logo após `Z02` e `Z04`) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md).  
**Trilha:** Zephyr (`Z06`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Substituir a cadência lógica fixa de `60 Hz` por um frame scheduler integrado ao Android e ao monitor físico (representação racional sem drift acumulado), preservando a decisão C11 da [AET-152](152-latencia-de-interacao.md) (`displaySyncEnabled = false` em janela, `true` em fullscreen).

## Lote 1 — Dois quadros em voo (25/12/2026)

**Fato medido** ([Zephyr](evidencias/214/etapas-191-zephyr.txt), [Legacy](evidencias/214/etapas-191-legacy.txt), Calculadora, menu abrindo e fechando, `0.23.33+191`, `run-20261225-213245` e `213301`):

| Mediana (ms) | Zephyr | Legacy |
| --- | ---: | ---: |
| Recepção até o fim da GPU | 1,95 | 1,29 |
| Recepção até a tela | 30,3 | 31,1 |
| Tela até o aviso na janela | 1,3 | 1,2 |
| Aviso até o próximo quadro | 1,9 | 1,1 |
| Intervalo entre quadros | 33,3 | 33,3 |

A GPU não é o limite. Nestas medidas o quadro espera cerca de 30 ms no WindowServer, e o próximo só é enviado depois disso. Com um quadro por vez isso dá 30 quadros por segundo. **Correção de 26/12:** esse teto não é fixo. Em outro momento o recibo chegou em 16,5 ms e o Legacy também passou de 30 para 60 quadros por segundo ([medição](evidencias/214/README.md#rolagem-do-notes-depende-da-fase-do-monitor)).

**Mudança (`0.23.34+192`).** É a parte C2 da [AET-152](152-latencia-de-interacao.md), refeita sobre IOSurface. O C2a refutado só devolvia o buffer antes. Este lote também envia os quadros seguintes antes.

1. A janela avisa o SurfaceFlinger quando a GPU terminou o quadro (`1 << 61 | serial`). O aviso não é recibo de apresentação. Ele só diz que o quadro anterior não tem mais leitor.
2. O SurfaceFlinger pode então enviar o seguinte. São até dois quadros no Metal e um esperando na janela. A janela desenha no máximo um por pulso.
3. Os recibos saem em ordem e continuam exigindo exibição positiva. Se a tela pular um quadro, ele só é confirmado quando o seguinte aparece (`overtaken`).

**Quando não vale.** Quadros por memória, primeira exibição, diálogo, sobreposição, camadas filhas, redimensionamento, troca de Activity, fechamento e outra janela com superfície, mesmo antes do primeiro desenho dela. Nesses casos a fila esvazia como antes, e o buffer só volta com o recibo. O Legacy não recebe o aviso e serve de controle e de rollback.

**Configuração.** Sem opção nova. O comportamento segue o motor gráfico já escolhido, então nada muda no Aether Settings.

**Aceite** ([evidências](evidencias/214/README.md)):

- [x] Testes da fila e da regra do menu, com 19 de 19 mutações reprovadas (`run-20261226-001725` a `002434`).
- [x] Imagens iguais ao Legacy, salvo o cursor.
- [x] Fechar e redimensionar durante a rolagem sem erro, três de três cada.
- [ ] Intervalo menor em ABBA. Vale quando a tela leva dois pulsos (34,7 → 22,4 ms). Quando leva um, os motores empatam em 22 ms.
- [ ] Sem piora de latência. Com um pulso a rolagem piora 4,5 ms na mediana. O primeiro quadro do menu fica 8 ms atrás.
- [ ] Sem piora de memória parada. No Notes o provedor empata, e a sessão ficou 9,9 MB acima com o Legacy variando 25 MB. Falta repetir a Calculadora.

O lote foi entregue, mas não aceito. O que falta depende do lote 2.

## Lote 2 — VSync do Android ligado ao pulso do monitor (planejado)

**Hipótese.** O VSync do Android é uma grade fixa de 60 Hz sobre o relógio monotônico (`vsync.rs`, `Cadence`), sem relação com o monitor. A fase entre os dois decide se o quadro pega o próximo pulso ou perde um inteiro.

1. **Prova antes da mudança.** Deslocar a grade por uma variável só de laboratório (build `counter-audit`), de 0 a 16 ms em passos de 2 ms, na mesma sessão e nos dois motores. A hipótese cai se envio→recibo não mudar com o deslocamento.
2. **Se confirmada.** A janela já conhece o instante de exibição de cada quadro. Ela passa fase e período ao dono do VSync, que corrige a grade aos poucos, sem salto para trás e sem mudar o índice. Sem janela ou sem amostra recente, vale a grade atual. O modo headless não muda.
3. **Fila curta.** Com a fase certa, medir de novo se adiantar quadros ainda compensa e com que profundidade.
4. **Controles negativos.** Amostra fora de ordem, período absurdo, monitor trocado, janela coberta e sessão sem janela.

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
