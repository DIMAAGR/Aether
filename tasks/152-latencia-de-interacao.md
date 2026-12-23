# AET-152 — Latência de interação: cliques e digitação

**Pausada por decisão do mantenedor (18/12/2026)** depois do build 49. Os itens restantes passaram para a [AET-155](155-latencia-continua.md). · M08 desde 23/12/2026, por decisão do mantenedor · apresentador macOS, SurfaceFlinger, entrada, Binder e ART · continua a [AET-137](137-gestos.md) e a [AET-143](143-quadros.md).

## Pedido do mantenedor (18/12/2026)

Reduzir ao máximo a latência de interação do Aether, tanto em cliques quanto em digitação.

- **Interna** (evento no apresentador → quadro novo entregue ao Metal): abaixo de 16 ms, de preferência abaixo de 8 ms.
- **Total até a apresentação:** a menor possível dentro dos limites físicos do monitor e do macOS. Os 16,67 ms de um quadro a 60 Hz não são um piso obrigatório, porque a espera pela atualização depende da fase em que o evento chega.
- **Eliminar trabalho:** filas, sincronizações, cópias, esperas e trabalho redundante.
- **Medir por componente:** ART, InputManager, Binder, SurfaceFlinger e apresentador Metal, separadamente. Nenhum intervalo é atribuído ao ART sem evidência de profiling.
- **Estatística:** cliques e digitação medidos em separado, com mediana, p95, p99 e dispersão.
- **Ambição:** superar o Android de referência onde a arquitetura do host permitir, sem sacrificar contratos, segurança, integridade de buffers nem compatibilidade.
- **Escopo:** as taxas de 30, 60 e 120 fps são só referências. Não viram funcionalidade. O seletor de taxa feito como build 48 foi revertido antes de qualquer commit.

## Histórico (fatos com fonte)

Todas as medidas de clique até a apresentação no repositório (`counter_clicks.py`, Counter com `counter-audit`):

| Data · origem | DOWN no apresentador → número novo apresentado |
|---|---|
| 16/12 · AET-043/133 [35ab](evidencias/043/35ab/clicks.json), AET-136 [01a6](evidencias/136/counter-01a6.json) e AET-140 [f189](evidencias/140/counter-f189.json) | 189,6 a 198,2 ms |
| 16/12 · AET-137 [00, 01, 10 e 11](evidencias/137/) | 89,1 a 262,7 ms. Os valores de 89 a 144 ms vêm de cliques feitos depois de uma espera. |
| 18/12 · build 45 ([b45](evidencias/137/b45/)) | 181,8 a 197,8 ms |
| 18/12 · build 46 ([b46](evidencias/137/b46/)) | 102,1 a 201,8 ms |
| 18/12 · build 47 ([b47](evidencias/137/b47/)) | **84,2 a 97,9 ms** |

**Não há no repositório medida de clique até a tela entre 30 e 60 ms.**

- A primeira entrega de gestos com apresentação ([3409599](https://github.com/DIMAAGR/Aether/commit/3409599), 15/12) já usava o apresentador Rust (`presentation.rs`) e o Swift.
- Antes disso, a AET-033 reservou a medição de clique até a apresentação para depois.
- Números próximos de 30 a 60 ms que existem medem outra coisa:
  - submissão até a apresentação no Metal, cerca de 32 ms;
  - `mean_receipt_to_display_ms`, do quadro recebido até a apresentação;
  - a latência de pulso do VSync lógico da AET-030, de 15 a 18 ms por par.
- **Questão aberta ao mantenedor:** qual era a fonte dos 30 a 60 ms (gravação, log, outra máquina)? Com ela, dá para repetir a medida em condições equivalentes.

## Situação no build 47 (medida)

Oito cliques, de [b47/click_path.txt](evidencias/137/b47/click_path.txt).

| Trecho | Valor |
|---|---|
| Total, do DOWN à apresentação | 84,2 a 97,9 ms |
| Interno, do DOWN à submissão ao Metal | 51,5 a 65,3 ms |
| UP → relay para o Core | 0,1 a 3,8 ms |
| UP → quadro com o número novo chega ao apresentador | 51,4 a 65,1 ms (1 quadro antes) |
| Chegada → submissão | 0,1 ms |
| Submissão → apresentação (macOS) | 31,7 a 32,7 ms |
| Injeção do DOWN no convidado (`WAIT_FOR_FINISH`) | duração Java, a medir de novo no b47 |

**Sem atribuição ainda.** Os 51 a 65 ms entre o UP e o quadro passam por várias etapas, e nenhuma delas foi medida separadamente:

1. `HeadlessServer.visualInput`, com reflexão e injeção síncrona;
2. InputDispatcher nativo e canal até o app;
3. `ViewRootImpl`, `onTouchEvent`, `performClick` postado e `setText`;
4. espera do próximo vsync lógico pelo `Choreographer`;
5. medida, layout e desenho em Canvas de CPU;
6. `lockCanvas` e `unlockAndPost`, `queueBuffer` e transação do BBQ;
7. Binder até o SurfaceFlinger Rust e espera do recibo do quadro anterior.

## Relógios (leitura de código)

- `clock_gettime` do convidado (`subsystems/linux/clock.rs`): `CLOCK_MONOTONIC` e o id 6 vão para o `CLOCK_MONOTONIC` do host.
- `System.nanoTime` do convidado e `now()` do SurfaceFlinger Rust (`Clock::Monotonic`) usam portanto o mesmo relógio.
- O apresentador Swift usa `CACurrentMediaTime` (`mach_absolute_time`).
- **Medido no build 48:** os dois relógios se afastam algumas dezenas de microssegundos numa sessão de 20 s (até 46 µs em 40 cliques). Uma calibração só gerou 29 inversões falsas de ordem em 160 cliques. Por isso o apresentador grava um par na abertura (`clock`) e outro no fim (`clock_end`), e o analisador interpola entre eles. Com os dois pares, as inversões caíram para 0.

## Instrumentos

Estado no build 48: I1 e I2 implementados para cliques. A digitação, o I3 e o I4 estão pendentes.

- **Implementação do I1 e do I2 (build 48, só na auditoria):**
  - **Core** ([activity.rs](../src/core/app/activity.rs)). Repassa ao apresentador, só com valores bem formados, `AETHER_COUNTER_TARGET` (2 a 200 cliques), `AETHER_COUNTER_GAP_MS` (`mín,máx` até 2000 ms), `AETHER_COUNTER_DISPLAY_SYNC=0` e `AETHER_COUNTER_DRAWABLES=2` (variantes do A/B).
  - **Apresentador** ([counter_clicks.swift](../tests/fixtures/graphics-buffer/counter_clicks.swift)). Faz N cliques com intervalo aleatório uniforme e grava os pares `clock` e `clock_end`. Também registra a variante da layer (`layer display_sync= drawables=`).
  - **SurfaceFlinger Rust** ([presentation.rs](../src/subsystems/android/display/surface_flinger/presentation.rs)). Grava `surfaceflinger: timing gesture|queued|sent|receipt` no relógio monotônico do convidado. Fora do recurso `counter-audit` a função é vazia.
  - **Analisadores.** [counter_clicks.py](../tests/differential/counter_clicks.py) foi generalizado para N cliques, mantendo 2 como padrão nas evidências antigas. [timeline.py](evidencias/152/timeline.py) monta a tabela por etapa (mediana, p95, p99, IQR), com a borda DOWN separada.

- **I1 · Linha do tempo única.**
  - O apresentador instrumentado registra `clock_gettime_nsec_np(CLOCK_MONOTONIC)` ao lado de `CACurrentMediaTime`.
  - O analisador converte tudo para o relógio do convidado.
  - Os tempos Java do `visualInput` deixam de ser só durações.
- **I2 · Carga estatística.**
  - Cliques: N por sessão (≥ 40), com intervalos aleatórios, para distribuir a fase em relação ao vsync.
  - Digitação: tecla → quadro com o texto novo no Input Probe, detectado por mudança na região do campo, separando o piscar do cursor.
  - Estatísticas: mediana, p95, p99 e IQR, por regime (ocioso e em fluxo).
- **I3 · Perfil amostrado.** `sample` do worker do app e do SystemServer durante rajadas de cliques, simbolizados pela MiniDebugInfo ([guest_profile.py](evidencias/134/guest_profile.py)). Mostra a CPU no interpretador, no JNI, na camada Linux (syscalls, memória, futex) e no Binder.
- **I4 · Ponte de atrace (só no perfil de diagnóstico).**
  - **Mecanismo.** O `libcutils` do Android 15 abre `/sys/kernel/tracing/trace_marker` uma vez e lê `debug.atrace.tags.enableflags` (`trace-dev.cpp` e `trace-dev.inc`, AOSP local `target/differential/aet-029/upstream/system-core`). O framework já marca `deliverInputEvent`, `Choreographer#doFrame`, `traversal`, `draw`, `queueBuffer`, o InputDispatcher e o Binder.
  - **Implementação.** Um `trace_marker` sintético na camada Linux, com o mesmo modelo dos objetos de `procfs.rs`, grava cada escrita com tempo monotônico, PID e TID num log da sessão.
  - **Limites.** Não existe em sessões comuns: o `open` continua com ENOENT e a propriedade não é definida. Cada escrita é limitada a 4 KiB, como no kernel, e o total por sessão também tem teto. O conteúdo é tratado como dado.
  - **A conferir antes.** Como o `Zygote` e o worker do app religam o atrace no processo do app (`atrace_set_tracing_enabled`).

## Decomposição medida (build 48, cliques)

**Condições.**

- Contador fixado, build 48 com `counter-audit`, macOS 27.0 no Mac15,12 com painel de 60 Hz.
- Sessões de 20 a 40 cliques com intervalos de 0 a 400 ms, `AETHER_COUNTER_TEXT=1`.
- Pontos de cada etapa, todos convertidos para o relógio do convidado:
  - **apresentador:** `pointer` e `frame`;
  - **SurfaceFlinger:** linhas `timing`;
  - **relay Python:** `relay`;
  - **SystemServer:** `dispatch`, em `System.nanoTime`;
  - **app:** `mutation` do FrameworkProbe, em `System.nanoTime`.
- O comportamento é o do build 47: o build 48 só acrescenta instrumentos.

**Linha de base, 160 cliques em 4 sessões** ([tabela](evidencias/152/b48/clicks.md), [pontos](evidencias/152/b48/clicks.json)). Os lotes brutos saíram pela retenção global de dez lotes antes de serem fixados, mas os pontos foram preservados no JSON. Os lotes de A/B foram fixados com `.keep`.

| Etapa (ms) | mediana | p95 | p99 | Leitura |
|---|---:|---:|---:|---|
| Apresentador: evento AppKit → envio | 0,002 | 0,002 | 0,003 | desprezível |
| Apresentador → SurfaceFlinger Rust | 0,04 | 0,43 | 3,85 | o laço do SF às vezes está ocupado |
| SF → relay Python → socket | 0,12 | 0,40 | 0,88 | desprezível (DOWN: salto de 0,02 ms) |
| UP espera o DOWN no SystemServer | 3,26 | 9,2 | 83 | a injeção síncrona do DOWN (C4) |
| Autorização + evento + busca do serviço | 1,07 | 1,8 | 2,8 | reflexão por evento (C5) |
| Injeção do UP até o `setText` | 14,2 | 21,6 | 35,2 | o clique é postado e espera o quadro em curso na thread principal do app |
| `setText` | 0,8 | 1,0 | 32,6 | |
| Depois do `setText` até o `onDraw` | 10,9 | 11,7 | 12,3 | espera do vsync do convidado (C3) |
| `onDraw` → SF enfileirado | 20,5 | 37,8 | 38,7 | desenho e `dequeueBuffer`, inflado pela contrapressão do apresentador |
| SF enfileirado → envio ao apresentador | 4,8 | 5,7 | 6,4 | um quadro em voo (C2) |
| SF → apresentador → `commit` Metal | 0,33 | 0,6 | 0,8 | desprezível |
| `commit` → `presentedTime` (macOS) | 49,1 | 49,2 | 49,2 | 3 vsyncs nesse estado do sistema |
| **Total** | **105,6** | 129,3 | 190,9 | |
| **Aether** (evento → `commit`) | **56,6** | 81,3 | 161,0 | |

**Estado do macOS.** O trecho `commit` → apresentado alterna por rodada entre 32 ms (2 vsyncs) e 49 ms (3 vsyncs), sem mudança no Aether. Às 15h55 a sessão curta deu 32 ms; às 15h59 deu 49 ms. No A/B, a rodada 1 deu 32 ms e a rodada 2 deu 49 ms, nas variantes base e com 2 drawables. Por isso toda comparação é feita em sessões intercaladas.

**A/B do apresentador, 8 sessões intercaladas de 20 cliques.** Tabelas: [base](evidencias/152/b48/ab-base.md), [sem vsync](evidencias/152/b48/ab-nosync.md), [sem vsync e 2 drawables](evidencias/152/b48/ab-both.md).

| Variante | `commit` → apresentado, por quadro (mediana) | Quadros/s apresentados | Total do clique (mediana · p95) | Aether (mediana) |
|---|---:|---:|---:|---:|
| Base (`displaySyncEnabled`, 3 drawables) | 32,4 / 48,8 | 26 / 19 | 91,3 · 124,9 | 50,4 |
| `maximumDrawableCount = 2` | 32,3 / 48,8 | 26 / 19 | (a rodada 1 falhou na verificação estrita do analisador, ver abaixo) | — |
| `displaySyncEnabled = false` | 9,2 / 12,1 | 40 / 34 | 59,8 · 131,8 | 39,4 |
| As duas | 9,4 / 9,9 | 42 / 41 | 55,9 · 120,7 | 40,3 |

- **Quantidade de drawables:** sem efeito.
- **Sem vsync na layer:** o trecho do macOS cai de 32–49 para cerca de 10 ms na mediana. Fica uma cauda de 35 a 49 ms em 10 a 25% dos quadros.
  - O `onDraw` → SF também cai, de 20,5 para 4,7 ms na mediana: a contrapressão diminui.
  - O total mediano cai de 91 para 56–60 ms.
- **Verificação estrita na variante de 2 drawables.** Na primeira sessão, o último quadro oferecido (376) chegou depois do fechamento e nunca foi apresentado. O `counter_clicks.py` exige igualdade exata entre os quadros visíveis e os apresentados, e falhou. A suíte aprovou a sessão. A verificação não foi relaxada: essa corrida de fim de sessão fica registrada para análise.

**Leitura por componente (mediana da linha de base):**

- **macOS e apresentador:** cerca de 49 ms; ou cerca de 10 ms sem vsync na layer.
- **App, da injeção ao enfileiramento:** 46 ms. É o maior trecho do Aether. Composição:
  - clique postado atrás do quadro em curso, cerca de 14 ms;
  - espera de vsync, cerca de 11 ms;
  - desenho com contrapressão, cerca de 20 ms.
  - A parte do ART precisa do I3: não está atribuída.
- **SystemServer:** 3 a 4 ms, quase todo na injeção síncrona do DOWN e na reflexão.
- **Binder, relay e socket:** menos de 0,5 ms.
- **SurfaceFlinger Rust:** 5 ms de espera por um quadro em voo, mais picos de até 10 ms ao receber o gesto.

## I3 · perfil amostrado (build 48)

**Captura.** `sample` a 1 ms do worker do Counter e do SystemServer, por 8 s, durante uma rajada de 60 cliques. O lote `aet118/20261218-191403-1c14593682` foi aprovado e fixado. Arquivos: [app](evidencias/152/b48/i3/app.txt), [SystemServer](evidencias/152/b48/i3/system_server.txt), [thread principal](evidencias/152/b48/i3/main_thread.txt) e a [amostra bruta](evidencias/152/b48/i3/app-sample.txt.gz).

**Leitura:**

- **App, thread principal.** Fica ocupada em cerca de 14% das amostras. O resto é espera no Looper (`nativePollOnce`): 4158 amostras.
  - O maior custo de CPU é `__memmove_aarch64` chamado por `android::nativeLockCanvas`. O `Surface::lock` copia de volta o buffer anterior: cerca de 12,8 MB por quadro.
  - O interpretador ART fica com cerca de 12% do tempo ocupado.
- **SystemServer.** Quase ocioso: 559 amostras ocupadas em 138 mil.
- **Conclusão.** O ART não explica os 46 ms do app. O app passa a maior parte do intervalo esperando.
- **Contrato Android que explica a espera** (AOSP `android-15.0.0_r1`):
  - `View.onTouchEvent` posta o `PerformClick` no `ACTION_UP`. O comentário no código diz "This lets other visual state of the view update before click actions start".
  - `ViewRootImpl.scheduleTraversals` põe uma sync barrier no Looper, que só `doTraversal` remove.
  - Por isso o clique roda depois do quadro do estado pressionado, e o texto novo espera o vsync seguinte.
  - São dois quadros do Android por toque. Não serão alterados: isso é comportamento do app no Android de referência.

## Build 49 · lote 1 (apresentação)

**C11 adotado:** `displaySyncEnabled = false` em janela, com vsync de volta em tela cheia. [android_window.swift](../src/platforms/macos/android_window.swift).

- O apresentador instrumentado mantém um controle (`AETHER_COUNTER_DISPLAY_SYNC=1`, só na auditoria) para religar o vsync no mesmo binário.
- A chave `AETHER_COUNTER_DRAWABLES` foi removida, porque não teve efeito.

**C2a implementado e refutado.** A proposta:

- O apresentador copiava o SHM para memória própria, num command buffer separado.
- Ao concluir a cópia, mandava um recibo `copied`, e o SurfaceFlinger devolvia o buffer ao produtor antes da apresentação.
- Houve testes Rust e o contrato `copied` no `visual_frames.py`.

O A/B não mostrou ganho, e o código foi revertido.

**Fatorial intercalado, Counter, 30 cliques por sessão, intervalos de 0 a 400 ms** ([tabelas e pontos](evidencias/152/b49/)):

| Variante | Sessões (cliques) | Total: mediana · p95 · p99 (ms) | Aether (mediana) | macOS: mediana · p95 | `onDraw` → SF: mediana · p95 |
|---|---:|---:|---:|---:|---:|
| Base: vsync na layer, sem C2a (A/B do build 48) | 2 (40) | 91,3 · 124,9 · 137,9 | 50,4 | 37,5 · 49,2 | 20,5 · 37,8 |
| Só C2a (vsync ligado) | 3 (90) | 80,7 · 94,5 · 130,7 | 48,3 | 32,4 · 32,6 | 18,8 · 21,1 |
| **Só C11** | 6 (180) | **44,5 · 90,4 · 126,8** | **36,6** | **7,6 · 36,3** | 3,7 · 36,2 |
| C11 + C2a | 4 (120) | 44,5 · 114,4 · 119,8 | 37,2 | 7,6 · 46,0 | 3,9 · 36,7 |

- **O C11 corta cerca de 45 ms da mediana do toque à tela.** O trecho do macOS cai para cerca de 7,6 ms. Com o apresentador mais rápido, a contrapressão sobre o desenho do app também cai na mediana.
- **O C2a não muda a mediana nem a cauda.** A cauda de `onDraw` → SF, de cerca de 36 ms no p95, persiste com o buffer devolvido cedo. Ela não vem da falta de buffer livre, e a causa fica para o I4.
- **Cauda do macOS.** Continua em cerca de 10% dos quadros, de 36 a 46 ms. É candidata a `CAMetalDisplayLink` (C6).
- **Sessões falhas do dia, ambas fora do caminho medido:**
  - uma queda do SystemServer em `MediaPlayer.native_setup`, registrada na [AET-153](153-mediaplayer-system-server.md);
  - uma perda de foco da janela automática (`counter failure=focus`), que é do ambiente.

**Validação do build 49.**

- **Matriz 49a: 52/52.** Na primeira passada foram 50.
  - O `calc-input` falhou em `focus step=3`: o mantenedor estava usando o Mac, e a janela automática perdeu o foco. O `calc-history` dependia dele.
  - A subsequência da calculadora foi repetida na ordem da matriz, com `script-build`, `calc-input`, `calc-reopen`, `calc-history`, `calc-controls` e `keystore-restore`, e passou toda. O histórico terminou em `7+8 = 15` e `9×8 = 72`.
- **Auditorias: 11/11.**
- **Cliques padrão da AET-133** (4 sessões, `PREPARE` 0,1,1,0): [click_path](evidencias/137/b49/click_path.txt).
  - O segundo clique leva de 38,9 a 49,1 ms. No build 47 eram de 84 a 98 ms.
  - O primeiro clique leva de 74 a 131 ms, porque ainda há quadros de abertura.
  - O trecho do macOS fica entre 6 e 9 ms, com um caso de 29,8 ms.
- **Lotes fixados:** os 4 de cliques (`aet118/20261218-194628-4490bcc33f`, `-194643-d0020c37bf`, `-194656-1553766e96` e `-194708-08354f18a3`) e os 2 da M06 (`m06/20261218-193848-70c0ed651d` e `-193749-adfe0b64c1`).

**Leitura atual por componente** (mediana com C11):

| Componente | Mediana (ms) |
|---|---:|
| Entrada até a injeção | 4,5 |
| App: dois quadros Android, com 13,5 ms até o `setText` e 11,5 de vsync | 30 |
| SurfaceFlinger | 0,1 |
| macOS | 7,6 |

Fica abaixo de 8 ms internos só o que não é o app. Os dois quadros do app dependem do vsync do convidado (C3).

## Pesquisa do mantenedor (18/12/2026)

O mantenedor trouxe técnicas de pipelines gráficos de baixa latência, com referências diretas:

- [Perfetto · FrameTimeline](https://perfetto.dev/docs/data-sources/frametimeline): buffer stuffing e linhas do tempo separadas de app, compositor e display.
- [Apple · CAMetalDisplayLink](https://developer.apple.com/documentation/quartzcore/cametaldisplaylink) e [CAMetalLayer](https://developer.apple.com/documentation/quartzcore/cametallayer).
- [Android · High Refresh Rate Rendering](https://android-developers.googleblog.com/2020/04/high-refresh-rate-rendering-on-android.html): offsets distintos de app e SurfaceFlinger, e render ahead.
- [Apple · Improving your game's graphics performance](https://developer.apple.com/documentation/Metal/improving-your-games-graphics-performance-and-settings).

Ordem recomendada pelo mantenedor, adotada aqui:

1. Profiling exclusivo por etapa.
2. Medidas históricas.
3. Separar conclusão da GPU de apresentação.
4. 60 fps efetivos.
5. Coordenar o vsync do Android com o do macOS.
6. Injeção síncrona.
7. `CAMetalDisplayLink`.
8. Retenção de drawables.
9. Late latching.
10. IOSurface e menos cópias.
11. Regiões sujas.
12. ART, se confirmado.

O item 2 está feito: ver o histórico acima, sem medida de 30 a 60 ms no repositório.

## Candidatos de otimização (hipóteses, sem implementação)

Cada um entra só com evidência dos instrumentos e controles próprios. O que já existe está indicado.

| Id | Candidato | Estado no Aether (código ou medida) | Controles específicos |
|---|---|---|---|
| C1 | **Último quadro vence** (buffer stuffing) | Builds 46 e 47: substituição antes do Metal e liberação na trava. O app produz cerca de 60 quadros por segundo e o apresentador mostra 30. Teclas, cliques, callbacks e buffers lidos pela GPU nunca são descartados: os callbacks passam ao quadro travado, e a frente oferecida é intocável. | `visual_frames.py` (`dropped` e `released`) |
| C2 | **Separar a conclusão da GPU da apresentação** e ter duas remessas em voo | Hoje o recibo único junta GPU concluída e `presentedTime`, e o Rust só envia o próximo quadro depois dele, cerca de 32 ms. Depois do `addCompletedHandler`, o SHM do produtor não tem mais leitor (o kernel Metal já copiou para o drawable). Esse é um ponto válido de liberação. O recibo de apresentação continua para as estatísticas. | Nenhuma leitura de buffer devolvido. Drawable descartado com sucessor em voo sem redesenho velho. Ordem dos recibos. |
| C3 | **Coordenar o vsync lógico com o display do macOS** (prazos em vez de pulso único) | `vsync.rs` usa uma só fase para todos os consumidores, calculada do relógio monotônico, sem relação com a fase do painel. O SurfaceFlinger Rust não tem vsync: envia na chegada do recibo. Proposta: derivar a fase do convidado das oportunidades reais do host (`CAMetalDisplayLink` ou `CADisplayLink`). O despertar do app fica em `apresentação prevista − orçamento do app − orçamento do compositor`. A semântica temporal do convidado é preservada: pulsos monotônicos, período estável, timestamps coerentes. | Período e monotonicidade dos pulsos. Testes de vsync existentes. Nenhum pulso ocioso. |
| C4 | **Injeção síncrona** | `visualInput` injeta em modo 2 (`WAIT_FOR_FINISH`) e trata DOWN e UP em série. O UP espera o app terminar o DOWN. Medido antes: injeção de 21 a 47 ms por evento ([auditoria-entrada.md](../docs/research/auditoria-entrada.md)). Proposta: separar autorização e enfileiramento de dispatch, consumo e callback. Só muda com equivalência demonstrada de ordem, foco, cancelamento, entrega e erros. Eventos discretos nunca são coalescidos. | 0 → 1 → 2, digitação sem perda nem reordenação, recusas de foco e de geração. |
| C5 | **Reflexão por evento** em `visualInput` | De 0,5 a 1,3 ms por evento, medidos. Proposta: vínculo único invalidado na morte ou troca de geração, com foco, PID, UID e região revalidados a cada evento. | Os mesmos do C4. |
| C6 | **`CAMetalDisplayLink`** e quantidade de drawables | `maximumDrawableCount` está no padrão (3). O `nextDrawable` é chamado na chegada do quadro. Comparar 2 e 3, `preferredFrameLatency`, e obter o drawable só na oportunidade do display. | Bloqueios de `nextDrawable`. Recibo positivo mantido. |
| C7 | **Late latching** no apresentador | Com o C2 e o C6, escolher o quadro mais recente da fila no instante da oportunidade do display, sem antecipar estado do app. | O mesmo contrato do C1. |
| C8 | **Menos cópias**: IOSurface e regiões sujas | Hoje não há cópia de CPU: o Metal lê o SHM do produtor (`makeBuffer(bytesNoCopy:)`), e um passe de computação converte RGBX para o drawable (12,2 MiB por quadro). A AET-030 ([c6b19ac](https://github.com/DIMAAGR/Aether/commit/c6b19ac)) provou leitura Metal sobre IOSurface, com direito Mach entre processos. O transporte Binder atual leva só descritores Unix. Regiões sujas: o `damage` chega na transação e hoje é tratado como invalidação total (`scene_wire/drawing.rs`). | Formato, stride, sincronização, confinamento e ciclo de vida demonstrados. |
| C9 | **Caminho de desenho do app (ART)** | Canvas de CPU interpretado. Entra só se o I3 e o I4 atribuírem o custo ao ART. | — |
| C10 | **Relay Python no caminho de entrada** | **Refutado pela medida do build 48.** O salto SF → relay → SystemServer custa de 0,1 a 0,2 ms na mediana. O relay em si custa 3 µs. | — |
| C11 | **Layer sem vsync** (`displaySyncEnabled = false`) em janela | Medido no build 48: o `commit` → apresentado cai de 32–49 para cerca de 10 ms na mediana. Em janela, o WindowServer compõe a superfície inteira. O risco de tearing fica na apresentação direta em tela cheia. Proposta: sem vsync em janela, com vsync de volta ao entrar em tela cheia. Investigar a cauda de cerca de 46 ms. | Recibo positivo mantido. Quadros e liberações (`visual_frames.py`). Vsync religado em tela cheia. Nenhum quadro parcial nas capturas do apresentador instrumentado. |

## Critérios

- Antes e depois de cada candidato, com o mesmo APK, os mesmos artefatos e o mesmo perfil:
  - mediana, p95 e p99 de clique e de digitação, interno e total, nos regimes ocioso e em fluxo;
  - decomposição por componente pelo I4.
- **Controles:**
  - 0 → 1 → 2 e texto digitado sem perda nem reordenação;
  - autorização e foco por evento;
  - integridade de buffers (`visual_frames.py`);
  - matriz da AET-148 e auditorias.
- **Meta:** interna abaixo de 16 ms, de preferência abaixo de 8 ms.

## Subtarefas

- [x] Histórico e relógios (este documento).
- [x] I1 e I2 de cliques: linha do tempo única, N cliques com intervalos aleatórios, calibração de abertura e de fechamento, linhas `timing` do SF e `timeline.py`. Linha de base de 160 cliques e A/B do apresentador (build 48).
- [ ] I2 de digitação: tecla → quadro com o texto novo no Input Probe.
- [x] I3: perfil amostrado das rajadas (build 48). O ART não domina, e o app espera o contrato de dois quadros do Android.
- [ ] I4: ponte de atrace no perfil de diagnóstico, com leitura do Zygote antes.
- [x] Decomposição por componente e escolha dos candidatos do lote 1 (C11 e C2a).
- [x] Lote 1, build 49: C11 adotado e C2a refutado e revertido, com A/B intercalado.
- [x] Lote 1: matriz da AET-148, auditorias e cliques padrão no build 49 (resultado abaixo).
- [x] Pausa: o mantenedor considerou o resultado de cliques suficiente (18/12). I2 de digitação, I4, C3, C4, C5, C6 e a proposta C12 foram para a [AET-155](155-latencia-continua.md).
