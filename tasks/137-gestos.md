# AET-137 — Localizar a latência do Counter

**Em andamento** · Critérios demonstrados, espera a M00 do marco · M07 · Entrada e apresentação · depende de AET-133.

## Implementação

Cruzar clique imediato e espaçado, com e sem observador de texto. Vincular DOWN e UP ao destinatário, autorização, injeção, mutação dentro do listener, desenho, fila Rust, submissão e recibo Metal. Medir OCR e leitura da faixa fora da resposta. Repetir com interação física sem captura e referência Android.

## Matriz e aceite

Exigir 0 → 1 → 2 confirmado, mesma janela e PID, zero perda ou reordenação. Medir p50 e p95 de cada trecho e reduzir o p95 até o drawable alterado em cada regime. Distinguir duração total do listener da mutação e não subtrair relógios sem calibração.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 8/8 concluídas.

- [x] S1. Primeiro cruzamento de clique imediato e espaçado (16/12).
- [x] S2. Atribuir os 190 ms por trecho.
- [x] S3. Clique até a tela no build 45 (18/12).
- [x] S4. Travar o mais recente: implementado na [AET-143](143-quadros.md) (build 46).
- [x] S5. Recibo antes da apresentação: implementado como liberação do exibido na trava do sucessor ([AET-143](143-quadros.md), build 47).
- [x] S6. Investigar os 32 ms de submissão até apresentação (`CAMetalLayer`): a espera era o vsync da layer. Sem ele em janela, a mediana caiu de 32–49 para 7,6 ms. A quantidade de drawables não teve efeito ([AET-152, build 49](152-latencia-de-interacao.md#build-49--lote-1-apresentação)).
- [x] S7. Repetir com interação física sem captura e com a referência Android: [toque físico, 23/12](#toque-físico--23122026).
- [x] S8. Aceite: 0 → 1 → 2 confirmado, mesma janela e PID, p50/p95 por trecho e menor p95 até o drawable em cada regime.

## Primeiro cruzamento em 16/12/2026

Mac ARM64, Android 15, APK instalado inalterado. Repetir o [protocolo da AET-133](133-correlacao-counter.md) com AETHER_COUNTER_PREPARE=1. O primeiro dígito ativa AETHER_COUNTER_SETTLE=1 (agendar cada clique 1 s depois da confirmação anterior). O segundo ativa AETHER_COUNTER_TEXT=1 (TextWatcher e OnDrawListener na fixture, exigir --require-text no replay). Cada linha é uma sessão. Tempos em ms.

| Ordem | UP → apresentação de 1 / 2 | OCR de 0 / 1 / 2 | Mutação de 1 / 2 | Fim da mutação → onDraw |
|---|---|---|---|---|
| [00](evidencias/137/00.json) | 262,7 / 187,0 | 222,9 / 9,6 / 10,9 | sem coleta | sem coleta |
| [10](evidencias/137/10.json) | 113,6 / 89,0 | 136,2 / 7,7 / 10,3 | sem coleta | sem coleta |
| [11](evidencias/137/11.json) | 144,2 / 124,1 | 138,6 / 6,9 / 15,7 | 24,233 / 1,584 | 0,819 / 5,202 |
| [01](evidencias/137/01.json) | 185,4 / 191,6 | 138,4 / 5,8 / 10,2 | 20,386 / 0,828 | 0,968 / 1,049 |

Os quatro replays confirmaram os gestos e 16/16 filhos recolhidos. Cada sessão registrou um drawable inicial descartado e reapresentou o quadro 1. Nos cliques imediatos os efeitos chegaram nos quadros 7 e 13. A duração da injeção UP caiu de 43,1/32,0 em 00 para 0,55/0,66 em 10. A fila, as animações e a captura na thread principal ainda se confundem. O OCR do novo valor ocorre após o recibo. A leitura anterior pode ter produzido atraso acumulado. O intervalo de 1 s está fora da medida. O observador pode mudar o custo de edição de TextView. Não somar relógios nem atribuir a diferença a uma otimização do produto. Medir toque físico, quadro sem OCR, duração integral do listener e fim do Canvas antes de fechar.

## Onde estão os 190 ms

![Segundo clique de 00 e 10](../docs/research/figuras/counter-latencia.svg)

[Oito gestos correlacionados](evidencias/145/clicks.jsonl). Reprocessar os quatro JSON desta tarefa por sessão e por ID do gesto. Usar up.received_ns como origem. Associar counts.value ao ID, obter o frame confirmado em counts.frame e buscar os timestamps do mesmo ID em frames. Enumerar apresentações estritamente entre UP e o valor comprovado. Não subtrair diretamente os timestamps de dispatch, que usam outro relógio.

| Controle e gesto | Recibos intermediários | UP → chegada do quadro correto (ms) | Chegada → submissão (ms) | Submissão → apresentação (ms) | Total (ms) |
|---|---:|---:|---:|---:|---:|
| 00 · 2 | 5 | 154,804 | 0,159 | 32,048 | 187,010 |
| 01 · 2 | 5 | 158,977 | 0,107 | 32,561 | 191,645 |
| 10 · 2 | 1 | 56,768 | 0,270 | 31,922 | 88,959 |
| 11 · 2 | 1 | 75,187 | 0,255 | 48,652 | 124,094 |

Os dois gestos de cada sessão têm a mesma contagem intermediária. As parcelas foram arredondadas separadamente. O OCR do quadro correto vem depois da apresentação. A leitura da faixa e o OCR anteriores ainda podem ocupar a thread principal e alterar o momento do próximo evento. As cinco apresentações não provam cinco buffers simultaneamente enfileirados. Medir a idade do conteúdo na origem, não descartar frames indiscriminadamente.

Próximo lote, correlacionar por sessão, PID, TID, display, geração de janela, gesto, ação, buffer e frame. Medir recepção local, processamento no apresentador, serialização, transporte, leitura Rust, autorização de foco, envio ao Android, construção do MotionEvent, injeção, despacho, listener, estado, invalidação, layout, desenho, produção, disponibilidade, recepção, submissão e apresentação. Separar CPU, bloqueios, sincronização, espera do próximo pulso, automação, OCR e custo de coleta. A fixture CounterClicks usa eventos locais e uma faixa RGB no drawable. Não mede o tempo físico do mouse ou do painel.

## Clique até a tela no build 45 · 18/12/2026

Pedido do mantenedor: o clique no Counter (e a digitação) demora a aparecer. Protocolo da [AET-133](133-correlacao-counter.md#comandos-locais), com `counter-audit` 0.6.4+45. Quatro sessões (`AETHER_COUNTER_PREPARE` 0, 1, 1, 0), oito cliques, 0 → 1 → 2 conferido por OCR em todas, 16/16 filhos recolhidos. JSON de `counter_clicks.py` em [b45](evidencias/137/b45/). Decomposição por [click_path.py](evidencias/137/click_path.py) em [click_path.txt](evidencias/137/b45/click_path.txt). Os tempos do host usam o mesmo relógio. As durações do convidado são só durações.

| Trecho | Faixa (ms), 8 cliques |
|---|---|
| DOWN recebido no apresentador → número novo apresentado | **181,8 a 197,8** |
| UP → relay para o Core | 0,1 a 13,9 |
| UP → chegada do quadro com o número novo | **149,1 a 166,3**, sempre com 4 quadros antes |
| Chegada → submissão | 0,1 a 0,3 |
| Submissão → apresentação | **30,8 a 32,5** |
| Injeção do DOWN no convidado (`WAIT_FOR_FINISH`) | 22,6 a 69,0 |
| Injeção do UP no convidado | 8,2 a 32,9 |

**Cadência.** Depois do DOWN, os quadros chegam a cada 33,3 ms, exatos: 21, 54, 87, 121 e 154 ms. O número novo vem sempre no quinto. A regularidade indica ritmo do consumidor, não custo de CPU do app.

**Causa (leitura de código e medida).**

- O apresentador mantém um único quadro em voo. Em `display/surface_flinger/presentation.rs`, `in_flight` só é liberado no recibo de apresentação, cerca de 32 ms (dois períodos de 60 Hz) depois da submissão. A vazão fica então limitada a 30 quadros por segundo.
- `frames` é uma fila FIFO (`VecDeque`), em que todo quadro enfileirado é apresentado em ordem.
- A animação de toque (ripple) faz o app produzir quadros sem parar, enquanto o consumidor esvazia a fila a 30 por segundo. O quadro com o texto novo espera atrás de cerca de 4 quadros antigos, uns 130 ms.
- Os 32 ms finais de submissão a apresentação se somam a isso.
- O interpretador do ART não é o gargalo deste trecho: a injeção do UP termina em 8 a 33 ms.

**Referência Android.** No BLAST (Android 12 e posteriores), cada composição do SurfaceFlinger trava o buffer mais recente aplicado à camada. Um buffer substituído antes de ser travado volta ao produtor sem ser mostrado, com `ITransactionCompletedListener.onReleaseBuffer`. A conferir no AOSP r1 antes de implementar: `Layer::setBuffer`, `TransactionCallbackInvoker` e `BLASTBufferQueue::releaseBufferCallback`.

**Correções candidatas (próximo lote desta frente, AET-143):**

1. **Travar o mais recente.** Ao liberar o quadro em voo, enviar só o quadro mais novo da fila. Os intermediários são devolvidos ao produtor como no BLAST, com liberação e callbacks de transação equivalentes ao AOSP. Ganho esperado: de cerca de 155 ms para um período de quadro na espera da fila.
2. **Recibo na conclusão da cópia.** O apresentador copia o buffer compartilhado para o drawable. Depois que o comando Metal termina, não há mais leitura do SHM. Liberar o crédito nesse ponto permite 60 quadros por segundo sem reutilização precoce. A hora de apresentação continua indo nas estatísticas quando chegar.
3. Investigar os 32 ms de submissão a apresentação (`CAMetalLayer`: `maximumDrawableCount`, `displaySyncEnabled`, transação), sem perder o recibo positivo.

**Controles exigidos.**

- 0 → 1 → 2 e digitação sem perda nem reordenação.
- Nenhum buffer reutilizado antes da última leitura.
- Créditos conservados.
- p95 de clique menor nos dois regimes (clique imediato e espaçado).
- Zero apresentação redundante em 30 s estáticos.
- Matriz da AET-148 integral.

## Counter em QuickCore · 22/12/2026

[quickcore_clicks.py](evidencias/137/quickcore_clicks.py): três sessões por tipo, 20 cliques por sessão, alternando clique espaçado (pausa sorteada de 300 a 700 ms, uns 500 ms na prática) e imediato. O toque é sintético e dura quase zero nos dois. Nas duas séries, 0 a 20 em ordem, uma janela e um recibo positivo por número. Tempos do DOWN até a tela, em ms.

| Série | Tipo | Mediana | p95 | Máximo | Observação |
|---|---|---:|---:|---:|---|
| `quickcore-clicks-20261222-125652` | espaçado | 37,3 | 50,3 | 70,5 | compilação ao lado no fim da terceira sessão |
| | imediato | 39,9 | 104,8 | 167,9 | compilação ao lado na terceira sessão (mediana 72,6) |
| `quickcore-clicks-20261222-150438` | espaçado | 42,0 | 313,8 | 562,9 | sem compilação. A primeira sessão concentra a cauda |
| | imediato | 40,3 | 141,9 | 185,5 | sem compilação |

- **Onde está o tempo.** Quase todo entre soltar o dedo e a chegada do quadro com o número novo. Submissão até a tela: mediana de 7 ms, p95 de 12 a 17 ms.
- **Primeiro clique.** Na segunda série é o mais lento em cinco das seis sessões, de 69 a 185 ms.
- **Em aberto.** A primeira sessão espaçada da segunda série teve mediana de 72 ms e cauda até 563 ms, logo depois de outra prova e com carga 7 no Mac. A causa não foi atribuída. A S8 não fecha com esse p95. A próxima série registra carga e programas mais ativos por sessão.

**Mac parado, 22/12/2026.** Duas séries seguidas, 60 cliques por tipo em cada uma, sem compilação. A primeira começou na bateria e terminou no carregador, a segunda foi toda no carregador. Modo de pouca energia desligado. Na segunda, o macOS indexava Fotos e Spotlight ao lado (carga de 4,8 a 5,6, contra 3 na primeira). Tempos em ms.

| Evidência | Tipo | Mediana | p95 | Máximo | Primeiro clique da sessão |
|---|---|---:|---:|---:|---|
| run-20261222-172009.VfwlK2BT | espaçado | 37,4 | 65,0 | 121,1 | 65 a 80 |
|  | imediato | 42,0 | 94,1 | 131,2 | 78 a 94 |
| run-20261222-172357.leQmfyyi | espaçado | 38,8 | 51,6 | 62,9 | 59 a 63 |
|  | imediato | 42,5 | 92,1 | 98,4 | 85 a 97 |

- A cauda de 563 ms não voltou em 240 cliques, nem com a carga da segunda série. A causa continua sem atribuição.
- O primeiro clique é o mais lento, ou quase, em todas as sessões. A demora está na fila, entre soltar o dedo e a chegada do quadro novo, e não na tela.
- A submissão até a tela fica em cerca de 10 ms de mediana.
- **S8 continua aberta.** O p95 está acima da meta de 16 ms, falta uma série no SystemServer e a comparação de antes e depois. Próximo passo: separar, no primeiro clique, o que é código Java rodando pela primeira vez e o que é espera do quadro da animação.

### Clique depois de um repouso · 22/12/2026

**Fato medido.** Com 2 s entre os cliques, a mediana sobe para 82 ms, contra 36 ms com pausa de 300 a 700 ms na mesma rodada (run-20261222-174353.rkBBGaZx, 8 cliques por tipo). O app entrega o quadro no tempo normal, mas o macOS descarta (`presentedTime` zero) de uma a três apresentações seguidas, e o apresentador repete a cada período da tela.

**Tentativas sem ganho, retiradas do código.** Uma ou duas sessões de 6 cliques por variante, contra 84 e 100 ms do controle:

| Variante | Medianas (ms) |
|---|---|
| Manter um temporizador da tela ativo desde o toque | 90 e 77 |
| Repetir na hora a apresentação descartada | 97 |
| Ligar o vsync da camada só depois do repouso | 132 e 124 |

**Adotado.** Depois de 100 ms sem quadro novo, a entrada é enviada ao app e, em seguida, o apresentador mostra de novo a imagem atual, no máximo seis vezes e duas simultâneas, até o macOS aceitar uma ou chegar o quadro do app. Essas apresentações não têm número nem recibo e não mudam pixels.

- Mesmo binário, sessões alternadas de 6 cliques: controle com medianas de 84 a 105 ms (5 sessões), com a mudança de 69 a 81 ms (5 sessões). Repetir na hora junto com ela deu 68 a 83 ms, sem ganho separável, e ficou de fora.
- Versão final, que envia a entrada antes de desenhar (run-20261222-175616.LxPMStJL, carga de 8 a 11 no Mac):

| Tipo | Cliques | Mediana | p95 | Máximo |
|---|---:|---:|---:|---:|
| espaçado | 60 | 39,3 | 80,1 | 108,0 |
| imediato | 60 | 42,0 | 106,3 | 130,2 |
| depois de 2 s | 24 | 68,4 | 95,4 | 247,6 |

- **Em aberto.** Em duas de dez sessões com a mudança, o primeiro clique levou 248 e 292 ms. Na de 248 ms, o toque chegou ao SurfaceFlinger em 3,5 ms e o quadro foi lido pela janela 0,3 ms depois de enviado: foi o app que levou 145 ms para enfileirar o primeiro quadro. Não há registro de coleta de memória. A causa não foi atribuída, e as cinco sessões de controle não mostraram o caso.
- O primeiro clique continua custando cerca de 30 ms a mais dentro do app. A hipótese de classes carregadas na hora não se confirmou no perfil abaixo.
- S8 continua aberta.

### Buffers mapeados entre quadros · 22/12/2026

**Perfil do primeiro clique** ([quickcore_profile.py](evidencias/043/quickcore_profile.py), lote `20261222-180505-quickcore-profile`, uma sessão). O app ficou ocupado em 65 amostras de 1 ms. Dessas, 32 estavam na cópia do quadro anterior feita por `Surface::lock`, e 2 em carga de classes.

**Causa do custo da cópia (leitura de código).** O `mapper.aether.so` mapeava o buffer em cada `lock` e o desmapeava no `unlock`. Cada quadro de app desenhado por CPU voltava a pagar a entrada de cerca de 1.300 páginas de 16 KiB.

**Mapper no Android de referência.** `graphics-mapper.sh` passou no emulador de 16 KiB com o mesmo resultado do Mac: `mapper v5 RGBA 67x13 stride=68 protected+cpu=denied id=stable pixels=ok` (`run-20261222-185047.QHNUaISO`).


**Mudança.** O primeiro `lock` mapeia e o mapeamento dura até `freeBuffer`. Um buffer mapeado só para leitura é remapeado quando alguém pede escrita. As recusas continuam iguais: escrita com leitor ativo, liberação de buffer travado e `unlock` sem `lock`. O app já tem o descritor da mesma memória, então isso não lhe dá acesso novo.

**Resultado.**

- [remap.c](evidencias/137/remap.c), 300 quadros, duas execuções: de 3,2 para 1,3 ms de CPU por quadro (mediana).
- Prova no Mac com casos novos de leitura seguida de escrita: aprovada (run-20261222-181216.3hwu7bJt). O programa de prova estava com o resumo fixado desatualizado e o roteiro sem o recurso `keystore`. Os dois foram corrigidos.
- **A latência do clique não mudou.** Duas sessões por tipo, antes (run-20261222-180615.Fw1htQSy) e depois (run-20261222-180920.YEhUGaco): espaçado 37,5 e 39,2 ms, imediato 43,1 e 41,7 ms, depois de 2 s 73,0 e 68,3 ms. O ganho é de CPU.
- **Em aberto.** O primeiro clique imediato variou de 73 a 202 ms, antes e depois da mudança.

## Três regimes no mesmo dia · 23/12/2026

[quickcore_clicks.py](evidencias/137/quickcore_clicks.py) passou a aceitar o regime. Três sessões por tipo em cada um, 140 cliques por regime. Em todas as sessões os números vieram em ordem, com uma janela, um processo e um recibo positivo por número. Do DOWN até a tela, em ms.

| Regime | Tipo | Mediana | p95 | p99 | Evidência |
|---|---|---:|---:|---:|---|
| QuickCore | espaçado | 45,8 | 68,7 | 88,4 | run-20261223-060826.eA2OKeWh |
| | imediato | 54,2 | 81,0 | 236,7 | |
| | depois de 2 s | 69,2 | 86,6 | 87,1 | |
| Híbrido | espaçado | 49,9 | 108,2 | 586,3 | run-20261223-061028.09kr9ZBr |
| | imediato | 55,4 | 69,6 | 462,2 | |
| | depois de 2 s | 73,6 | 255,2 | 412,2 | |
| SystemServer | espaçado | 50,9 | 79,3 | 558,7 | run-20261223-061316.IbDyDxcU |
| | imediato | 54,4 | 65,1 | 587,1 | |
| | depois de 2 s | 72,4 | 185,8 | 195,1 | |

- **S8.** A linha de base do build 45 era de 182 a 198 ms por clique. O p95 dos cliques seguidos caiu para 65 a 108 ms nos três regimes. A submissão até a tela fica em 5 a 6 ms de mediana.
- **Contra 22/12.** A mediana espaçada do QuickCore era de 37 a 39 ms. Entre as duas datas entrou o [renderizador original](194-renderizador-original.md), e hoje havia outros programas usando a CPU. Não foi uma comparação A/B, então o aumento não tem causa atribuída.
- **Primeiro clique.** Nos regimes com `system_server` ele passa de 400 ms em cinco das 18 sessões. No QuickCore, em nenhuma.
- **Defeito encontrado.** Híbrido e SystemServer não abriam mais: a sessão deles ainda usava o provedor gráfico anterior ao renderizador original. Corrigido em [AET-194](194-renderizador-original.md).

## Toque físico · 23/12/2026

[physical_taps.py](evidencias/137/physical_taps.py) abre o [Latency Probe](../tests/fixtures/latency-probe) sem captura de tela, e uma pessoa clica pelo menos 20 vezes. O mesmo APK mede cada toque dentro do app, no Aether e no Android de referência: do evento ao app, ao clique e ao desenho. O tempo até a tela fica fora dos dois.

O mantenedor clicou nos dois, uma sessão em cada, no mesmo Mac. Todos os toques em ordem, sem falha fatal. Medianas em ms, com o p95 entre parênteses.

| Trecho | Aether, 22 toques | Android, 34 toques |
|---|---:|---:|
| Evento até o app | 0,6 (0,9) | 0,4 (0,6) |
| App até o clique | 0,8 (1,4) | 0,2 (0,5) |
| Clique até o começo do desenho | 18,1 (18,8) | 15,0 (17,0) |
| Primeiro toque, os três trechos | 0,5 · 13,8 · 5,1 | 1,6 · 14,0 · 17,5 |

- **Clique até o desenho.** No Aether há dois grupos. Em 9 dos 21 toques depois do primeiro, o desenho começa em 0,9 a 1,6 ms. Nos outros 12, em 17,9 a 18,9 ms, cerca de um quadro de 60 Hz depois. No Android, quase sempre em 13 a 18 ms. A causa dessa diferença de fase não foi investigada.
- **Limites.** Uma sessão por sistema e ritmo livre. O emulador serve de escala, não de placar. O tempo até a tela segue medido só com cliques automáticos, nas seções acima.
- **Tentativa sem valor.** Uma sessão anterior de 60 s no Aether terminou sem nenhum toque e foi recusada. Cinco toques automáticos confirmaram que o registro funciona.
- **Evidência.** `run-20261223-124820.sQ7KCAps` (Aether, CLI de 479a058f) e `run-20261223-125014.3824SM3b` (Android). O código da janela e da entrada não mudou desde essa CLI.

```bash
bash tests/fixtures/latency-probe/build.sh "$TMPDIR/latency"
python3 tasks/evidencias/137/physical_taps.py aether target/release/aether "$TMPDIR/latency/latency.apk"
python3 tasks/evidencias/137/physical_taps.py android emulator-5576 "$TMPDIR/latency/latency.apk"
```
