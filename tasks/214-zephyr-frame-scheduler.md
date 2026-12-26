# AET-214 — Zephyr Z06: frame scheduler e VSync real (`CADisplayLink`)

**Estado:** Em andamento, lote 1 entregue na `0.23.34+192` sem aceite, lote 2 entregue na `0.23.35+193` sem aceite (etapa 4 da [ordem aprovada](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) em 26/12/2026. O que falta espera a [janela em Rust](211-zephyr-apresentador-rust.md), salvo a taxa única, já escrita) · **Depende de:** [AET-212](212-zephyr-memoria-zero-copy.md).  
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

O lote foi entregue, mas não aceito. O lote 2 trata a piora com um pulso.

## Lote 2 — Quadros adiantados só com a tela lenta (26/12/2026)

**Hipótese inicial, refutada.** A fase entre a grade de 60 Hz do Android (`vsync.rs`, `Cadence`) e o monitor decidiria se o quadro perde um pulso. A prova combinada era deslocar a grade de 0 a 14 ms. O tempo de envio até recibo do Legacy ficou em 16,5 ms em todos os passos ([varredura](evidencias/214/README.md#varredura-da-grade-do-vsync)). A grade não será ligada ao monitor por este motivo. A causa da espera de dois pulsos segue desconhecida.

**Mudança (`0.23.35+193`).** O SurfaceFlinger mede quanto a tela leva para mostrar os quadros enviados sozinhos (`Pace`, em `presentation.rs`).

1. Se 26 dos últimos 32 passaram de 25 ms, vale a fila curta do lote 1. Senão, um quadro por vez, como no Legacy, inclusive na devolução do buffer.
2. Quadros adiantados esperam uns pelos outros, não servem de medida e prolongam a lentidão. Depois de 120 deles a medida recomeça do zero.
3. Tempos de 100 ms ou mais não contam. São de janela coberta ou Mac ocupado.

**Alternativas medidas e descartadas.** 6 de 8 quadros, e religar depois de 2 ([motivo](evidencias/214/README.md#quadros-adiantados-só-com-a-tela-lenta-02335193)).

**Configuração.** Automático, sem opção nova. Nada muda no Aether Settings. **Rollback:** Legacy.

**Aceite:**

- [x] 215 testes do display e 9 de 9 mutações da regra reprovadas (`run-20261226-080127`, `080157` a `080513`).
- [x] Memória parada da Calculadora sem piora (239,2 MB contra 240,8 MB), medida com a primeira versão da regra.
- [x] Fechar e redimensionar durante a rolagem, três de três cada.
- [ ] Rolagem sem piora. A mediana melhorou de 59,1 para 44,3 ms, mas o p95 ficou em 88,0 contra 79,2 ms.
- [ ] Menu sem piora. Com a tela normal o primeiro quadro empata. Com ela lenta sai 23 ms depois, e o ritmo ficou em 32,0 contra 28,6 ms.
- [ ] Ganho no estado lento em série própria. Há três trechos medidos, com cerca do dobro do ritmo.

**Profundidade.** Um quadro adiantado em vez de dois foi medido e descartado ([dados](evidencias/214/README.md#um-ou-dois-quadros-adiantados)).

## Lote 3 — Do fim do desenho à tela (26/12/2026)

No Flutter parado, 35 ms passam entre o fim do desenho e a tela ([medição](evidencias/213/README.md#toque-até-a-tela-no-flutter)).

- **Pergunta.** Quanto é do Aether e quanto é do macOS, e se a forma de apresentar muda isso sem perder 60 FPS.
- **Instrumento.** `tests/differential/host/present_latency.swift`. Uma janela mínima, sem Aether, com toque depois de repouso e uma sequência contínua. Compara `displaySyncEnabled`, dois ou três drawables e os quadros de aquecimento. Rodada com a janela coberta é descartada e repetida.
- **Cuidado.** O horário do `presentedTime` é conferido contra o relógio do monitor. Um ganho com horários fora do pulso não conta como quadro visto mais cedo.
- **Sem constante deste Mac.** O repouso que exige aquecimento muda com o monitor, a versão do macOS e o estado da máquina. A janela aprende com os quadros que o sistema descarta ou aceita, em vez de um tempo fixo.
- **Histórico.** A [AET-152](152-latencia-de-interacao.md) não viu efeito de dois drawables com a sincronização ligada.
- [x] Separar o que é do Aether e o que é do macOS ([medição](evidencias/214/README.md#do-fim-do-desenho-à-tela-02338196)). A fila do macOS leva dois pulsos mesmo fora do Aether.
- [x] Limite de repouso aprendido na janela, sem constante deste Mac.
- [x] Configuração: a janela aprende sozinha, sem opção nova. Nada muda no Aether Settings.
- [ ] Ganho no toque próximo com mais sessões. Em quatro, a mediana foi de 57,2 para 46,5 ms, com sobreposição.
- [ ] Toque após 2 s, ainda perto de 90 ms.

## Checklist de implementação

- [x] Auditoria das ocorrências fixas de `60 Hz` ([resultado](#auditoria-da-taxa-fixa-26122026)).
- [ ] Modos de operação: `Adaptive`, `Fixed`, `Uncapped`, `Application requested` e `Display native`.
- [ ] Representação racional sem drift acumulado cobrindo (sem limitar a enumeração fixa): `23.976`, `24`, `25`, `29.97`, `30`, `48`, `50`, `59.94`, `60`, `72`, `75`, `90`, `100`, `119.88`, `120`, `144`, `165`, `180`, `240` Hz.
- [ ] Integração com: `Choreographer`, `SurfaceFlinger`, `FrameTimeline` (quando aplicável), refresh rate solicitado pelo app, `CADisplayLink` / mecanismo nativo apropriado, frequência variável (ProMotion), hot-plug, troca de monitor em execução, fullscreen e economia de energia.
- [ ] Preservação estrita da decisão C11 da [AET-152](152-latencia-de-interacao.md): não introduzir sincronização extra indiscriminadamente em modo janela.
- [ ] Sem busy-wait contínuo e sem redraw redundante em repouso; backpressure e controle de frames em voo preservando callbacks Android legítimos.

## Auditoria da taxa fixa (26/12/2026)

Leitura do código na `0.23.35+193`. Nada foi alterado.

**Fonte única que já existe.** `refresh_hz: 60` em `src/subsystems/android/display.rs:117`. Dela saem o VSync, o `DisplayManager`, os modos do SurfaceFlinger e a consulta de `linux/display.rs`. O tipo é `u32`, que não representa 59,94 nem 23,976 Hz.

**Cópias fora dela.**

| Local | Valor |
| --- | --- |
| `surface_flinger.rs:1847-1848` | `CompositorTiming` de `16_666_667` |
| `surface_flinger/presentation.rs:1059-1060` | `CompositorTiming` de `16_666_667` |
| `surface_flinger/presentation.rs:914,1053` | `max_acquired_buffers(60)` |
| `surface_flinger/presentation.rs`, `Pace::SLOW` | 25 ms, um período e meio de 60 Hz |

**Taxa do monitor.** Só a janela a lê (`android_window.swift:1918`, taxa máxima da tela), para não desenhar duas vezes no mesmo pulso. Ela não chega ao Android.

**Pedidos do app.** `preferred_refresh_rate` e os limites da janela são lidos do Parcel (`window_parcels.rs:173-176`), e a busca não achou uso deles fora dali. Também não achou tratamento de `setFrameRate`.

**Ordem proposta.** Primeiro uma taxa racional na configuração e as cópias derivadas dela, sem mudar comportamento em 60 Hz. Depois a taxa do monitor vinda da janela. Por último, os pedidos do app. O Mac de laboratório tem tela interna de 60 Hz, então taxas maiores e troca de monitor precisam de outro monitor para aceite.

## Checklist de validação

- [ ] `CompositorTiming`, `DisplayManager` e `vsync.rs` refletem a taxa real do monitor hospedeiro (inclusive mudança de tela/taxa e hot-plug).
- [ ] Drift acumulado nulo em séries longas nas taxas fracionárias (`23.976`, `29.97`, `59.94`, `119.88`).
- [ ] Avaliação de latência toque→quadro (mediana, p95, p99) preservando ou melhorando os `~10 ms` em janela (`AET-152`).
- [ ] Ausência de tearing em fullscreen e estabilidade de frame pacing em vídeo (`VLC`), scroll e animações.
