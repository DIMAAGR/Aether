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

## Cadência nas gravações existentes

[Onze sessões](evidencias/145/cadence.jsonl) em 2d86c3908b e fee3d7114d. Reproduzir cruzando cada linha presented de preview.stdout, em ordem, com frame de surfaceflinger: presented de authority.stderr na mesma geração. Contar pares distintos camada e ID de buffer. Calcular deltas consecutivos dos timestamps apresentados, sem remover pausas. As faixas de 16,67 e 33,33 ms admitem ±1 ms. Pausas em uma interface estática não são perda de quadro.

No Counter isolado do laboratório, 95 apresentações com três IDs de buffer. Em 90 dos 94 intervalos a diferença foi próxima de 33,33 ms. Em cada execução pública sem clique, sete dos sete intervalos também ficaram nessa faixa. O marcador mean_map_ms foi de 0,083 ms no laboratório e 0,025–0,036 ms nas públicas. É tempo de parede do trecho de preparação do mapa. Não atribuir a diferença à compilação Swift nem inferir 30 FPS sustentados de uma abertura curta.

A fila permite até três admissões, mas present_next não remete o próximo enquanto in_flight estiver ocupado. O apresentador une conclusão da GPU e presentedTime positivo em DisplayReceipt.accept antes de devolver o número do quadro. Um drawable descartado pode gerar nova tentativa de apresentação sem nova produção. O laboratório drawable_evidence.swift:14 copia a textura para leitura, e counter_clicks.swift:42 usa uma faixa de 1200 × 144. Esses caminhos são condicionais. Investigar o tempo restante até o próximo pulso após cada recibo, o custo da fila do produtor e a idade do quadro no envio. Não liberar a alocação antes do término efetivo do consumo.
