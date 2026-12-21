# AET-145 — Comparar transporte e apresentação de buffers

**Em investigação** · Pós-M06 · AET-137 e AET-143 · compositor Rust e host macOS.

## Caminho observado e limites

No perfil Canvas assinado, tests/fixtures/framework-probe/visual/FrameworkProbe.java usa o framework Android. A fila Rust em src/subsystems/android/display/surface_flinger/presentation.rs retém a alocação RGBX. Queue::enqueue_charged separa a vida do quadro da entrada de cache. present_next valida camada, dimensão, stride, origem e direito somente leitura. unix_rights::send_marked_file envia o direito e o protocolo envia PID e número com extensão opcional. Em src/platforms/macos/frame_reader.h, aether_packet valida o pacote e o tamanho. Em android_window.swift, receive e mapPixels criam mapa compartilhado e MTLBuffer bytesNoCopy. draw usa GPU e drawable. Confirmar a ordem da conclusão GPU, apresentação e retirada com visual_frames.py e visual_ownership.py. Há transporte de direitos, sem codec de vídeo observado. Mapas novos e passagem pela GPU permanecem. Não extrapolar para HWUI, Vulkan ou ANGLE.

## Alternativas e matriz

| Variante | Trabalho necessário | Risco que decide a elegibilidade |
|---|---|---|
| A · apresentador separado | Manter controle atual. Medir direito, mapa, alocação, conversão RGBX, painel e espera do drawable | Retenção após último recibo |
| B · superfície compartilhada | Auditar IOSurface e textura Metal por formato, alinhamento, identidade e fence. Medir cópias no produtor e no consumidor | Leitura de outra geração ou reuso antes da GPU |
| C · apresentação pelo Rust | Compor AppKit na thread principal do host com proprietário Rust e adaptador mínimo, preservando headless | Mistura de autoridade e perda de contenção |
| D · apresentador comum | Duas janelas independentes com concessões distintas de display, entrada e recursos Metal. Integrar AET-144 | Falha ou cancelamento de uma janela afetar a outra |

Rastrear View, Skia, Surface, BufferQueue, HardwareBuffer, composição, IPC, Metal e CAMetalLayer. Marcar etapas ausentes. Registrar por geração, PID, janela e frame cada alocação, cópia em bytes, mapeamento, fence e recibo. Reusar somente enquanto a autoridade confirmar identidade e vida da mesma alocação. Não usar número de FD como chave.

Aplicar a mesma matriz de Hello, Counter, Layout e Input com painel, redimensionamento, oclusão, mudança de escala, perda de foco, saída e morte durante GPU. Exigir zero divergência funcional e de posse, nenhuma cópia evitável, custo de memória e p95 documentados por variante elegível. Julgar complexidade, portabilidade, CPU, GPU, filas e isolamento. A permanece controle e reversão. Escolha definitiva requer evidência e ADR.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 3/7 concluídas.

- [x] S1. Caminho observado e matriz de alternativas A–D.
- [x] S2. Cadência nas gravações existentes.
- [x] S3. Do processo à primeira apresentação.
- [ ] S4. Rastrear por geração, PID, janela e quadro cada alocação, cópia, mapeamento, fence e recibo.
- [ ] S5. Avaliar as variantes B, C e D contra o controle A.
- [ ] S6. Matriz Hello, Counter, Layout e Input com redimensionamento, oclusão, escala, foco, saída e morte durante GPU.
- [ ] S7. Aceite: zero divergência de posse, nenhuma cópia evitável, memória e p95 documentados por variante elegível.

## Cadência nas gravações existentes

[Onze sessões](evidencias/145/cadence.jsonl) em 2d86c3908b e fee3d7114d. Reproduzir cruzando cada linha presented de preview.stdout, em ordem, com frame de surfaceflinger: presented de authority.stderr na mesma geração. Contar pares distintos camada e ID de buffer. Calcular deltas consecutivos dos timestamps apresentados, sem remover pausas. As faixas de 16,67 e 33,33 ms admitem ±1 ms. Pausas em uma interface estática não são perda de quadro.

No Counter isolado do laboratório, 95 apresentações com três IDs de buffer. Em 90 dos 94 intervalos a diferença foi próxima de 33,33 ms. Em cada execução pública sem clique, sete dos sete intervalos também ficaram nessa faixa. O marcador mean_map_ms foi de 0,083 ms no laboratório e 0,025–0,036 ms nas públicas. É tempo de parede do trecho de preparação do mapa. Não atribuir a diferença à compilação Swift nem inferir 30 FPS sustentados de uma abertura curta.

A fila permite até três admissões, mas present_next não remete o próximo enquanto in_flight estiver ocupado. O apresentador une conclusão da GPU e presentedTime positivo em DisplayReceipt.accept antes de devolver o número do quadro. Um drawable descartado pode gerar nova tentativa de apresentação sem nova produção. O laboratório drawable_evidence.swift:14 copia a textura para leitura, e counter_clicks.swift:42 usa uma faixa de 1200 × 144. Esses caminhos são condicionais. Investigar o tempo restante até o próximo pulso após cada recibo, o custo da fila do produtor e a idade do quadro no envio. Não liberar a alocação antes do término efetivo do consumo.

## Do processo à primeira apresentação

[Cinco sessões públicas, em ms](evidencias/145/after-spawn.jsonl), extração offline 223239.1z0MXkVn de suites/m06/*/v6-public/activity-*. Comparar intervalos internos de cada relógio. Não somar as linhas.

| Intervalo | 2d86c3908b | ebf7e99a99 |
|---|---:|---:|
| Criação do processo até primeiro recebimento no apresentador | 1754,048 | 2352,011 |
| Recebimento até apresentação positiva do quadro 1 | 119,370 | 119,202 |
| Carga do intérprete ELF, tempo decorrido | 2,860 | 65,004 |
| Primeiro registro do runtime até primeira transação Java de código 25 | 530 | 736 |
| Despacho attachApplication até finishAttachApplication | 390,663 | 395,840 |
| Despacho attachApplication até IAllocator 4 | 591,678 | 597,751 |

O primeiro intervalo usa public_sample.ms[metal.presented] menos activity.spawn menos first_frame_ms. Em android_window.swift:466,577,619 o relógio de recebimento é mantido durante a repetição do mesmo quadro. Houve um drawable inicial descartado nas cinco sessões. O custo da nova tentativa está incluído no intervalo de recebimento. Os 597,963 ms a mais antes do recebimento não podem ser explicados pelo custo posterior. O tempo até o alocador inclui o tempo até finishAttachApplication.

Para reproduzir, filtrar authority.stderr por binder-first do PID de activity.spawn e papel do Counter. Usar diferenças de us para activity 25, activity 26 e android.hardware.graphics.allocator.IAllocator/default 4. pid_bound_ms usa core.visual.attached menos activity.spawn no activation.jsonl. Esse evento vincula PID vivo à geração via VisualRequest.supervise_finish e não prova attachApplication. interpreter_ms vem de activity-probe.stdout, process/mod.rs:98–128, inclui adaptação TLS e mapeamentos. apk_relative_ms em activity-probe.stderr usa carimbos relativos ao primeiro runtime.cc:1587, seguidos por InitDefaultPublicLibraries, carga de libaether_framework_binder.so, erro de recurso do classpath e primeiro texto with code 25. O último é marcador Java, só o registro Binder confirma o alvo. Não subtrair o relógio de logcat do relógio do host.

Próxima comparação AET-141/143/145. Separar CPU de espera e I/O na preparação do processo, ART e carga JNI. No apresentador comparar primeira submissão imediata com alinhamento ao primeiro sinal de display após mostrar a janela. Usar o mesmo produtor, fila e dimensões. Exigir ausência de quadro em branco, perda de foco, recibo sem GPU e apresentação positiva, liberação antecipada ou trabalho recorrente em repouso. Medir primeira apresentação e descarte juntos. Um descarte a menos com latência maior não aprova a mudança. Manter controles de perda de janela e quadro durante resize.

### Recorte S4 independente de 21/12

[Counter Q dirigido](evidencias/145/counter-q-transporte.md). A coleta aprovada de 40 cliques tem compositor no processo CLI, portanto as linhas de SurfaceFlinger estão em stderr.log do caso. A contabilidade de alocação, oferecimento, confirmação, retirada e recibos requer uma associação específica dessa rota; o último quadro 559 termina no Metal após revogação, deliberadamente sem ack ao compositor. Replay offline 1/1, 5 controles negativos/positivo, 559 quadros e três handles, 558 confirmações broker e um host-only. Três alocações lógicas (31.104.000 B); cópias, contador GPU separado e VRAM ausentes. S4 continua aberto para outras variantes e medição de cópias.
