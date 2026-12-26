# Do pedido de desenho até a tela

Levantamento de 26/12/2026 sobre a `0.23.35+193`. Explica o caminho de um quadro no Aether, o que cada etapa custa e onde a arquitetura atual perde tempo. Complementa o [mapa da pilha gráfica](pilha-grafica.md). O modo de trabalho está em [método gráfico](../engineering/metodo-grafico.md).

| Marca | Grau de certeza |
| --- | --- |
| **[D]** | Documentado pelo dono da API |
| **[C]** | Lido no código, com arquivo indicado |
| **[E]** | Visto em experimento registrado |
| **[H]** | Hipótese sem prova |
| **[P]** | Interno e não publicado, ou ainda não lido |

## 1. Resumo do que foi encontrado

| Nº | Achado | Grau | Efeito provável |
| --- | --- | --- | --- |
| 1 | O app redesenha a janela inteira mesmo quando só um cursor pisca | [C] + [E] | GPU e energia em toda tela com pouca mudança |
| 2 | A troca de quadro segura a thread de desenho do app até a GPU terminar | [C] | CPU e GPU não trabalham ao mesmo tempo |
| 3 | A GPU só começa quando 64 KiB de comandos se juntam ou alguém pergunta algo | [C] | O começo do quadro espera à toa |
| 4 | Um único canal e uma única trava atendem todas as threads gráficas do app | [C] | Uma thread que espera segura as outras |
| 5 | A janela copia a imagem inteira a cada quadro, por computação | [C] | Banda, e a imagem da tela perde a compressão da Apple [D] |
| 6 | Vídeo e `SurfaceView` são compostos pela CPU, pixel por pixel | [C] | Muito caro em tela grande |
| 7 | O relógio de quadros do Android não segue o monitor | [C] | Só importa fora de 60 Hz, por enquanto |
| 8 | Toda a apresentação roda na thread principal da janela | [C] | Uma espera ali atrasa também o teclado e o mouse |

**É camada de integração ou transmissão de imagens?** Hoje são três casos.

- **App com HWUI ou GLES no Zephyr:** integração. A imagem fica na GPU, e só um nome atravessa os processos [C].
- **Legacy:** transmissão local. Os pixels saem da GPU, viram linhas invertidas e passam por um socket [C].
- **Vídeo, `SurfaceView` e imagens que o app sobe:** ainda há cópias pela CPU nos dois motores [C].

O Zephyr corrigiu o transporte do quadro. Não corrigiu quanto o app desenha, quando a GPU começa, nem a cópia final.

## 2. O caminho completo de um quadro

```mermaid
sequenceDiagram
    participant UI as App, thread de tela
    participant RT as App, RenderThread
    participant P as Provedor ANGLE
    participant SF as SurfaceFlinger do Aether
    participant J as Janela do Mac
    participant WS as WindowServer
    UI->>UI: invalidate, espera o VSync, onDraw grava comandos
    UI->>RT: entrega a árvore e espera a sincronização
    RT-->>UI: libera a tela
    RT->>P: comandos GLES em lotes de 64 KiB
    RT->>P: troca de quadro
    P->>P: espera a GPU terminar
    P-->>RT: nome da imagem
    RT->>SF: queueBuffer, com o nome dentro do buffer
    SF->>J: nome e número do quadro
    J->>J: computação copia a imagem para o drawable
    J->>WS: present
    WS-->>J: hora em que apareceu
    J-->>SF: recibo
    SF-->>RT: buffer anterior livre
```

| Etapa | Processo e thread | O que faz | Espera alguém? | Necessária? |
| --- | --- | --- | --- | --- |
| 1. Pedido | App, tela | `invalidate` marca a área. Nada é desenhado ainda | Não | Sim |
| 2. Ritmo | App, tela | `Choreographer` acorda no próximo VSync | Até um intervalo | Sim |
| 3. Gravação | App, tela | `onDraw` grava comandos em uma lista. Não toca a GPU | Não | Sim |
| 4. Sincronização | RenderThread | Copia as mudanças da árvore. A tela fica presa até o fim dela [C: `DrawFrameTask.cpp`] | A tela espera | Sim |
| 5. Área alterada | RenderThread | Decide o que redesenhar [C: `CanvasContext.cpp`] | Não | Sim. **Hoje dá sempre a janela inteira** |
| 6. Tradução para GLES | RenderThread, Skia | Agrupa desenhos e gera chamadas GLES | [P: fonte do Skia não lida] | Sim |
| 7. Empacotamento | RenderThread, `display.c` | Copia cada chamada para um lote | Trava única do canal | Custo do isolamento |
| 8. Transporte | Kernel | Socket Unix, duas cópias | Se o socket encher | Só para comandos. Para pixels, é evitável |
| 9. Execução | Provedor, uma thread | Lê, valida, chama a ANGLE | Uma por vez | Custo do isolamento |
| 10. Tradução para Metal | ANGLE | Estado, shaders e passes | Compilação, quando nova | Sim, enquanto houver ANGLE |
| 11. GPU | GPU | Desenha em blocos | - | Sim |
| 12. Fim do quadro | Provedor | Espera a GPU antes de entregar o nome [C: `angle_display.c`, `gpu_done`] | **RenderThread presa** | Sim, até existir sincronização entre processos |
| 13. Fila | SurfaceFlinger | Valida, escolhe o quadro e avisa a janela | Recibo do quadro anterior | Sim |
| 14. Cópia final | Janela, GPU | Computação lê a imagem e grava no drawable | `nextDrawable`, até 1 s [D] | **Só quando há algo por cima** |
| 15. Composição | WindowServer | Junta as janelas do Mac | VSync do monitor | Sim [P] |
| 16. Recibo | Janela | Recebe a hora de exibição e libera o buffer | - | Sim |

## 3. Por que o app redesenha tudo

É o achado de maior alcance, e a cadeia foi conferida ponta a ponta.

1. O HWUI só limita o desenho à área alterada se souber o que já está no buffer. Ele pergunta a *idade do buffer*, e zero significa "não sei, desenhe tudo" [C: `CanvasContext::computeDirtyRect`].
2. Para isso, procura `EGL_EXT_buffer_age` ou `EGL_KHR_partial_update`. Sem elas, tenta uma superfície que preserva o conteúdo. Se também não há, assume idade zero [C: `EglManager.cpp`].
3. O driver do Aether não anuncia as duas extensões [C: [display.c](../../tests/fixtures/egl_probe/display.c), `EGL_EXTENSIONS`].
4. O pedido de superfície que preserva o conteúdo devolve **zero** configurações [E: consulta sem janela contra o provedor entregue, 26/12/2026].
5. Logo, a idade é sempre zero e a área alterada é a janela inteira. Uma sessão do Notes já tinha registrado isso: 46 quadros, todos de 600×1334, enquanto o cursor ocupa 4×48 [E: [AET-213](../../tasks/213-zephyr-compositor.md#achado-prévio-verificado-02328186)].

**O que falta provar.** O ganho em milissegundos e energia. A cena `damage` do [Graphics Lab](../../tasks/220-graphics-lab.md) existe para isso: só um quadrado pequeno se move.

**Por que dá para corrigir com segurança.** No Zephyr, cada imagem guarda o número do quadro que recebeu, então a idade é uma conta. No Legacy, a superfície é uma só e nunca é trocada, então a idade seria 1 [H]. A resposta da troca pode levar a idade da próxima imagem, sem pergunta extra. A idade precisa ser zero após mudança de tamanho, imagem nova, reciclagem ou perda de contexto. Um valor errado deixa rastros na tela, e por isso os negativos vêm antes.

**Contrapartida.** Numa GPU de blocos, manter o conteúdo anterior obriga a carregá-lo, e a Apple descreve essa carga como bem mais lenta do que limpar [D: [ações de carga](https://developer.apple.com/documentation/metal/setting-load-and-store-actions.md)]. Ganha quando a área é pequena. Pode perder quando é grande. Só a medida decide.

## 4. Operações simples, uma por uma

Nenhuma destas chamadas vai direto para a GPU. Todas são gravadas na etapa 3 e só viram trabalho na etapa 6. A forma como o Skia agrupa cada uma ainda precisa ser lida no código dele [P].

| Operação | Chamada | O que atravessa para o provedor | Custo que o Aether acrescenta |
| --- | --- | --- | --- |
| Preencher com cor | `drawColor` | Uma limpeza ou um retângulo | Empacotar |
| Linha | `drawLine` | Vértices e um desenho | Copiar vértices |
| Retângulo | `drawRect` | Vértices. Vários podem se juntar | Copiar vértices |
| Texto | `drawText` | Vértices, mais o atlas quando a letra é nova | Copiar vértices e o pedaço do atlas |
| Imagem | `drawBitmap` | A imagem inteira na primeira vez, depois só vértices | **Copiar os pixels pelo socket** |
| Transparência | alfa na cor | Igual ao opaco. A mistura é na GPU | Nada além do desenho |
| Transformação | `rotate`, `scale` | Uma matriz ou vértices já transformados | Nada além do desenho |

| Operação composta | O que muda no caminho | Ponto a investigar |
| --- | --- | --- |
| Várias camadas do app | Desenho fora da tela e depois a junção | Quantas vezes o alvo troca por quadro |
| Recorte | Tesoura, estêncil ou cobertura | Estêncil exige outro anexo |
| Gradiente e sombra | Shader próprio | Compilação no primeiro uso |
| Animação | Repete as etapas 2 a 16 | Regularidade, mais do que a média |
| 3D | O app fala GLES direto, sem HWUI | Muitas chamadas pequenas |
| Vídeo | Decodificador entrega buffers ao SurfaceFlinger | Composição na CPU ([app_layers.rs](../../src/subsystems/android/display/surface_flinger/app_layers.rs), `blend` e `sample`) |
| `TextureView` | O quadro vira textura e é desenhado de novo na janela. Todo pixel é composto duas vezes [D: [TextureView](https://source.android.com/docs/core/graphics/arch-tv)] | Cópia extra pelo socket no Aether |
| `SurfaceView` | Camada própria, composta pelo SurfaceFlinger [D: [SurfaceView](https://source.android.com/docs/core/graphics/arch-sv-glsv)] | Obriga a imagem do Zephyr a voltar para a memória ([presentation.rs](../../src/subsystems/android/display/surface_flinger/presentation.rs), `readable`) |

## 5. Inventário dos métodos do caminho

Só os que estão no caminho de um quadro. O [inventário das APIs](pilha-grafica.md#8-inventário-das-apis) lista os demais.

### 5.1 Driver do convidado, [display.c](../../tests/fixtures/egl_probe/display.c)

| Método | Por que existe | Thread | Estado, dados ou trabalho | Espera | Cópias | O que precisa preservar | Como validar sozinho |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `put` | Juntar chamadas e atravessar o processo uma vez só | Quem chama GLES | Grava no lote do contexto | Não, até encher | Uma | Ordem das chamadas no contexto | `calls*` da bancada |
| `flush_locked` | Entregar o lote | Quem chama | Envia ao socket | Trava, e o socket cheio | Duas, no kernel | Lote inteiro ou canal perdido | `gles_stream` |
| `sync_begin` / `sync_end` | Perguntas que precisam de resposta | Quem chama | Envia o lote e lê a resposta | **Sim, com a trava presa** | Resposta | Resposta vê todo comando anterior | `gets*`, `errors*` |
| `glGetError` | Erros de GLES | Quem chama | Pergunta | Sim, salvo erro já conhecido | - | Um erro por vez, na ordem | `errors*` |
| `glGetIntegerv` | Ler estado e limites | Quem chama | Pergunta | Sim, salvo cinco nomes | - | Valor atual | `gets*` |
| `upload` | Mandar imagem ou buffer | Quem chama | Dados dentro do lote | Se passar do lote | Três até a ANGLE | O app pode reutilizar a memória ao voltar | `upload*` |
| `create_sync` | Marcar um ponto na GPU | Quem chama | Chama `glFinish` | **Sim, a GPU inteira** | - | Depois do sinal, o trabalho acabou | Falta caso próprio |
| `present` | Trocar de quadro | RenderThread | Pega o buffer, pede a troca, escreve o nome e enfileira | GPU e buffer livre | Legacy: a imagem. Zephyr: 32 bytes | Quadro completo antes da fila | `clear*` |

### 5.2 Provedor, [angle_display.c](../../tests/differential/host/angle_display.c)

| Método | Por que existe | Estado, dados ou trabalho | Espera | O que precisa preservar | Como validar sozinho |
| --- | --- | --- | --- | --- | --- |
| `serve` | Executar lotes de um app isolado | Lê e despacha, um por vez | Socket | Ordem global e entrada recusada sem efeito | `gles_stream` |
| `select_objects` | Trocar contexto e superfície só quando muda | `eglMakeCurrent` | Não | Estado de cada contexto | `gles_stream` |
| `swap` | Legacy: tirar a imagem da GPU | `glReadPixels` e inversão das linhas | GPU, e a cópia | Imagem de cima para baixo | `clear*` Legacy |
| `swap_iosurface` | Zephyr: entregar o nome da imagem | Marca a imagem ocupada e escolhe a próxima | GPU | Nome só depois da imagem pronta. Imagem em uso nunca é reescrita | `shared_frames` |
| `gpu_done` | Esperar a GPU sem `glFinish` | Fence e espera | GPU | Idem | `shared_frames` |
| `ios_reclaim` | Reaproveitar imagem que já saiu da tela | Lê a marca da janela | Não | Só depois de um quadro mais novo aparecer | `shared_frames` |
| `image_texture` | Buffer do Android como textura | Sobe a imagem inteira a cada quadro | Não | Conteúdo do buffer naquele momento | Falta medida isolada |

### 5.3 SurfaceFlinger do Aether

| Método | Por que existe | Espera | O que precisa preservar | Como validar sozinho |
| --- | --- | --- | --- | --- |
| `enqueue_charged` | Guardar quadros do app até a hora deles | Não | Ordem, limite de fila e dono do buffer | Testes de unidade |
| `present_next` | Escolher e oferecer o próximo quadro | Recibo anterior, salvo com a tela lenta | Um buffer volta uma única vez, e só sem leitores | Testes de unidade |
| `compose`, `blend`, `sample`, `cover` | Juntar as camadas do próprio app | **CPU por pixel** | Mistura e escala iguais às do Android | Falta medida isolada |
| `settle_app_layers` | Soltar camadas fora da tela | Não | Produtor escondido continua | Testes de unidade |
| `release_id` | Devolver o buffer | Não | Papel da *release fence* do Android [D: [sincronização](https://source.android.com/docs/core/graphics/sync)] | Testes de unidade |

### 5.4 Janela, [android_window.swift](../../src/platforms/macos/android_window.swift)

Tudo na thread principal, a mesma do teclado, do mouse e do redimensionamento [C].

| Método | Por que existe | Espera | Observação |
| --- | --- | --- | --- |
| `prepareRenderer` | Criar fila e programas do Metal | Compila o texto do shader a cada abertura | Um arquivo pronto evitaria a compilação [H: ganho não medido] |
| `receive` | Receber o próximo quadro | Não | Valida número, tamanho e imagem |
| `drainIosSlots` | Receber imagens novas | **Até 0,5 s, na thread principal** | Só quando o nome chega antes da imagem |
| `nextDrawable` | Pegar onde desenhar | Até 1 s, e depois devolve vazio [D: [nextDrawable](https://developer.apple.com/documentation/quartzcore/cametallayer/nextdrawable().md)] | Vazio encerra a janela [C: `drawIos`] |
| `encodeIos` | Inverter a imagem e juntar painel e seis camadas | Não | Percorre as seis camadas por pixel, mesmo vazias |
| `addPresentedHandler` | Saber quando apareceu | Não | Única prova de que o quadro chegou à tela |
| `untilRefresh` | Não mostrar dois quadros no mesmo intervalo | Até um intervalo | Só com a fila ligada |
| `windowDidResize` | Pedir novo tamanho ao app | Não | Estica a última imagem enquanto espera |

## 6. Avaliação da arquitetura atual

| Pergunta | Resposta | Grau |
| --- | --- | --- |
| Cópias desnecessárias? | No Zephyr, o quadro não tem mais. Restam a cópia final na GPU, a subida de imagens e as camadas do app | [C] |
| Leituras da GPU para a CPU? | Legacy sempre. Zephyr só com `SurfaceView`, ou se o app lê o próprio buffer | [C] |
| Conversões redundantes? | Pixel para decimal e de volta, na cópia final | [C] |
| Sincronização demais? | Sim: `glFinish` em cada fence do app, e a troca que espera a GPU | [C] |
| Esperas artificiais? | Não achei `sleep` para esconder corrida neste caminho. Há limites de tempo na chegada da imagem (0,5 s) e nas novas tentativas | [C] |
| Serialização desnecessária? | Um canal só para todos os contextos | [C] |
| Recriação frequente? | O shader da janela compila a cada abertura | [C] |
| Fila demais? | Duas à frente, só com a tela lenta. [Medido](../../tasks/evidencias/214/README.md#um-ou-dois-quadros-adiantados) | [E] |
| Desenho redundante? | Sim, ver a [seção 3](#3-por-que-o-app-redesenha-tudo) | [C] |
| Dependências circulares? | Não avaliado nesta rodada | - |
| Disputa entre threads? | Trava única no driver e thread única na janela | [C], custo [H] |
| Estado interno exposto ao app? | O nome da imagem fica na memória do buffer, que o app pode ler e estragar. O dano se limita à imagem dele [C: `swap_iosurface`] | [C] |

**Decisões que se sustentam.** ANGLE em processo separado e isolado, imagens entregues só a quem é dono, recibo real da tela como prova de quadro mostrado, um quadro por vez com a tela normal.

**Decisões a revisar com medida.** As da seção seguinte. Nenhuma pede reescrita geral.

## 7. Arquitetura proposta, em ordem de prova

Na direção de [motor próprio](../architecture/zephyr-motor-proprio.md#6-as-otimizações-da-lista-atual-reavaliadas), a proposta 8 espera e a 5 sobe. Cada linha é uma hipótese. Só vira código depois de passar pelas dez etapas do [método](../engineering/metodo-grafico.md).

| Ordem | Proposta | Hipótese | Medida que decide | Risco a testar | Tarefa |
| --- | --- | --- | --- | --- | --- |
| 1 | Informar a idade do buffer | Mudança pequena custa pouco | Cenas `damage` e `rects`, GPU por quadro | Rastros após mudar tamanho ou reciclar | [AET-213](../../tasks/213-zephyr-compositor.md) |
| 2 | Entregar comandos cedo, antes de 64 KiB | CPU e GPU se sobrepõem | `calls1000` e `layers16`, do início à troca | Mais chamadas ao kernel | [AET-216](../../tasks/216-zephyr-frontend-gles.md) |
| 3 | Mostrar a imagem sem cópia quando nada está por cima | Menos GPU e menos espera por drawable | Custo da janela por quadro | Perder o recibo da tela, origem invertida, cor | [AET-211](../../tasks/211-zephyr-apresentador-rust.md) |
| 4 | Copiar com passe de render em vez de computação | O drawable volta a ser comprimido | Microteste Metal fora da tela | Mistura diferente | [AET-211](../../tasks/211-zephyr-apresentador-rust.md) |
| 5 | Compor as camadas do app na GPU | Vídeo e `SurfaceView` sem CPU | `gles.*` do laboratório no Aether | Ordem, recorte e escala | [AET-213](../../tasks/213-zephyr-compositor.md) |
| 6 | Responder limites fixos no driver | Menos idas e voltas | `gets*` | Valor que muda tratado como fixo | [AET-216](../../tasks/216-zephyr-frontend-gles.md) |
| 7 | Subir imagens por memória compartilhada | Três cópias viram uma | `upload*` | O app muda a memória durante a leitura | [AET-212](../../tasks/212-zephyr-memoria-zero-copy.md) |
| 8 | Fence que não espera a GPU | RenderThread livre | Caso próprio de fence | Avisar antes da hora | [AET-216](../../tasks/216-zephyr-frontend-gles.md) |

**Sobre a proposta 3.** O cabeçalho `CALayer.h` do macOS diz que o conteúdo de uma camada é tipicamente um `CGImageRef` ou um `IOSurfaceRef` [D: SDK 27.0]. A página pública só cita imagens. Falta saber como obter a hora de exibição por esse caminho, e sem ela o Aether perde a prova de quadro mostrado.

**O que vale em qualquer GPU Apple e o que não vale.** Desenhar menos, evitar cópia e não carregar conteúdo inútil valem para todas [D]. Memória dinâmica de shader e raios em hardware são da família 9 em diante. Nada na lista depende disso. O que for específico precisa consultar `supportsFamily`.

## 8. Ritmo e desenho sob demanda

- **Produzir, enviar, compor e apresentar** são quatro momentos. O Aether mede os três primeiros por quadro e recebe do sistema a hora do último.
- No Android, o SurfaceFlinger só compõe quando algo mudou, e o VSync é desligado sem uso [D: [composição](https://source.android.com/docs/core/graphics/implement-hwc), [buffers](https://source.android.com/docs/core/graphics/arch-bq-gralloc)].
- O HWUI pula o quadro sem área alterada, desde que não haja superfície nova [C: `CanvasContext::draw`].
- No modo síncrono da fila, produtor rápido demais espera um buffer livre [D: [gráficos do Android](https://source.android.com/docs/core/graphics)]. É a contrapressão natural, e dispensa limitador de quadros.
- A cena `still` do laboratório desenha uma vez e reprova qualquer quadro que ninguém pediu.
- Para taxa variável, a Apple pede perguntar a taxa em execução e usar o instante previsto da exibição [D: [WWDC21](https://developer.apple.com/videos/play/wwdc2021/10147/)]. O VSync do Aether é uma conta fixa de 60 Hz [C: [vsync.rs](../../src/subsystems/android/display/vsync.rs)].

## 9. Redimensionamento

Hoje a janela muda na hora, a última imagem válida é **esticada** até o app entregar o tamanho novo, e só o pedido mais recente segue [C: `windowDidResize`, `requestLayout`]. Não há tela preta por projeto, mas há distorção temporária.

A Apple oferece apresentar dentro da transação da janela, com espera pelo agendamento [D: [presentsWithTransaction](https://developer.apple.com/documentation/quartzcore/cametallayer/presentswithtransaction.md)]. A página não fala de redimensionamento, então o ganho é hipótese. Falta decidir com teste: esticar, manter sem esticar com fundo da cor do app, ou segurar a borda por um quadro. Mudança de monitor, escala e desconexão ainda não têm caso automatizado.

## 10. O que ainda não se sabe

- Como o Skia agrupa cada operação e quantas trocas de alvo gera por quadro. Fonte a ler: Ganesh, na versão do Android 15.
- Quanto custa cada achado. A [bancada](../../tasks/219-zephyr-benchmarks.md#bancada-sem-janela-26122026) está pronta, e a matriz não rodou.
- O que faz a tela entrar no estado lento registrado na [AET-214](../../tasks/214-zephyr-frame-scheduler.md).
- O que o WindowServer faz com cada janela, e o agendamento interno da GPU da Apple [P].
- Se há compressão nas imagens compartilhadas. A Apple documenta que o uso de escrita por shader a desliga [D: [otimização de texturas](https://developer.apple.com/documentation/metal/optimizing-texture-data.md)], mas não cita IOSurface.

## 11. Fontes de código lidas

Android 15, etiqueta `android-15.0.0_r1`: [CanvasContext.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/renderthread/CanvasContext.cpp), [EglManager.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/renderthread/EglManager.cpp), [SkiaOpenGLPipeline.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/pipeline/skia/SkiaOpenGLPipeline.cpp), [DrawFrameTask.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/renderthread/DrawFrameTask.cpp). Leitura de fonte não é teste diferencial.
