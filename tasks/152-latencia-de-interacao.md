# AET-152 — Latência de interação: cliques e digitação

**Planejada · investigação em andamento** · Pós-M06 · apresentador macOS, SurfaceFlinger, entrada, Binder e ART · continua a [AET-137](137-gestos.md) e a [AET-143](143-quadros.md).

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
- O apresentador Swift usa `CACurrentMediaTime` (`mach_absolute_time`). A diferença entre os dois é constante enquanto não houver suspensão.
- Basta uma calibração por sessão para pôr todos os eventos numa só linha do tempo.

## Instrumentos (planejados)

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
- [ ] I1 e I2: instrumentos de linha do tempo e carga estatística, com linha de base no build 47 (cliques e digitação).
- [ ] I3: perfil amostrado das rajadas.
- [ ] I4: ponte de atrace no perfil de diagnóstico, com leitura do Zygote antes.
- [ ] Decomposição por componente e escolha dos candidatos, registrada aqui antes de implementar. A ordem segue a recomendação do mantenedor, ajustada pela evidência.
