# Zephyr como motor gráfico próprio · plano aprovado

> **Estado: aprovado pelo mantenedor em 26/12/2026.** O Zephyr passa a ser um motor próprio, em Rust, sobre Metal e QGK, e substitui aos poucos HWUI, Skia e ANGLE. A decisão está no [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental). As hipóteses continuam hipóteses até a prova de cada etapa.

Marcas: **[D]** documentado, **[C]** lido no código ou no binário, **[E]** provado em experimento, **[H]** hipótese, **[P]** não lido. Base: [mapa da pilha](../research/pilha-grafica.md), [caminho de um quadro](../research/caminho-grafico.md), [método](../engineering/metodo-grafico.md).

## 1. Em uma página

- **Dá para ter um motor próprio.** Ele fica no processo gráfico isolado e atende três entradas: a interface do Android, os apps que usam GLES e os que usam Vulkan.
- **Cada tecnologia tem seu ponto de encaixe.** Flutter, mapas e outros trazem o próprio desenho no APK. GLES e Vulkan os atendem sempre. Se dá para entrar mais acima, é uma pergunta por tecnologia, respondida em [Zephyr por tecnologia](../research/zephyr-por-tecnologia.md).
- **HWUI e Skia não saem juntos.** O desenho na GPU pode ser nosso antes. Os tipos de dado do Skia (tinta, caminho, texto, bitmap) ficam mais tempo, porque o Java do Android conversa com eles por 951 métodos nativos.
- **A ordem muda.** Primeiro o núcleo em Rust com o compositor e a janela, que melhora todos os apps. Depois o desenho 2D, a entrada GLES, a entrada do HWUI e por fim Vulkan.
- **Cada troca tem porta de saída.** O caminho antigo só sai com imagem equivalente, medida melhor e regressão limpa.

## 2. O que cada peça ensina

| Referência | Ideia a estudar | Cuidado |
| --- | --- | --- |
| Skia Graphite | Cada desenho recebe uma profundidade pela ordem. Opacos podem ser reordenados e o que fica coberto não é desenhado. O recorte também usa profundidade. Poucos pipelines, compilados na abertura. Gravação em várias threads [D: [Chromium](https://blog.google/chromium/introducing-skia-graphite-chromes/)] | O ganho de quase 15% é do MotionMark no Chrome, num M3. Não vale para o Aether sem medir. A GPU da Apple já descarta superfícies opacas cobertas dentro do bloco, então o ganho pode ser menor [H] |
| HWUI | Grava a tela em uma lista com 40 tipos de operação, separa o que mudou de cada nó e só redesenha a área alterada [C: `DisplayListOps.in`, `RenderNode.cpp`] | A lista guarda objetos do Skia, não um formato neutro |
| Slug | Desenha letras e curvas direto da curva, sem atlas. Patente entregue ao domínio público pelo autor em 17/03/2026 [D: [autor](https://terathon.com/blog/decade-slug.html)] | Ignora o ajuste fino de letras pequenas. O blog cita licença MIT e o README pede crédito. Ler a licença antes de usar código |
| Vello | Divide caminhos em blocos e guarda cobertura só perto das bordas. Rust, Apache-2.0 ou MIT [D: [Vello](https://github.com/linebender/vello)] | O renderizador todo em computação é declarado experimental |
| Impeller | Conjunto pequeno de shaders, preparado antes [D: [Flutter](https://docs.flutter.dev/perf/impeller)] | Roda dentro do app. É cliente do Zephyr, não peça dele |
| ANGLE | Regras completas de GLES, validação e tradução de shaders | É a referência para comparar imagem e erro |
| KosmicKrisp | Vulkan 1.4 conforme sobre Metal 4, em chips Apple [D: [Khronos](https://khronos.org/blog/from-portability-to-conformance-a-new-chapter-for-layered-vulkan-on-apple)] | Exige macOS 26, que é o mínimo do projeto. A Khronos deixou de manter o MoltenVK, que a AET-217 previa |

## 3. Onde cortar

```mermaid
flowchart TB
    subgraph APK["Processo do app (isolado)"]
        J["Java: Canvas, Paint, RenderNode"] --> H["HWUI: grava e sincroniza"]
        E["Flutter, WebView, jogos: desenho próprio"]
        H --> G["Driver GLES do Aether"]
        E --> G
        E --> V["Driver Vulkan"]
        H -. "corte B, futuro" .-> R["Gravador de cena do Zephyr"]
    end
    subgraph Z["Processo gráfico do Zephyr, em Rust"]
        FG["Entrada GLES"] --> N
        FV["Entrada Vulkan"] --> N
        FS["Entrada de cena 2D"] --> D2["Motor 2D"] --> N["Núcleo: recursos, passes, pipelines, sincronização"]
        CO["Compositor e áreas alteradas"] --> N
        Q["QGK: orçamento, pressão, repouso"] --- N
    end
    G -- "corte A" --> FG
    V -- "corte C" --> FV
    R --> FS
    N --> M["Metal"] --> W["Janela do Mac"]
```

| Corte | O que substitui | Quem ganha | Tamanho do contrato | Avaliação |
| --- | --- | --- | --- | --- |
| **0. Compositor e janela** | Composição por CPU, cópia final e apresentador Swift | Todos os apps | Interno do Aether | **Primeiro.** Não toca em contrato do Android |
| **A. GLES** | ANGLE | HWUI atual, Flutter sem Vulkan, WebView, VLC, mapas | GLES 2 e 3.0, EGL e a linguagem GLSL ES | **O de maior alcance.** Tem suíte pública de testes |
| **B. HWUI** | Tradução da interface pelo Skia na GPU | Só apps com interface Android nativa | 24 métodos de `IRenderPipeline`, mais a leitura das 40 operações | Depende de compilar a `libhwui` do Android com um pipeline nosso |
| **B2. HWUI inteiro** | Também os tipos de dado | Os mesmos do B | 951 métodos em 83 classes do framework, e as funções que WebView e `libjnigraphics` usam | Último. Pode nunca compensar |
| **C. Vulkan** | Nada hoje, porque não existe | Flutter com Impeller e jogos | Vulkan e a ligação com a janela | Capacidade nova. Decidir entre próprio e KosmicKrisp |

**Contagens.** Os 951 métodos vieram do `framework.jar` entregue, somando `android.graphics` e pacotes internos [C]. Uma parte (por exemplo `SurfaceTexture` e `BLASTBufferQueue`) não pertence à `libhwui`, que registra 54 grupos de classes [C: `jni_runtime.cpp`]. A biblioteca entregue tem 11 MB, 161 funções exportadas e o Skia dentro dela, sem símbolos para interceptar [C].

**Por que não interceptar a `libhwui` pronta.** O pipeline recebe objetos C++ do Skia, com formato interno que muda a cada versão. Ler isso de fora quebraria em silêncio. O corte B precisa ser compilado junto da mesma fonte.

## 4. Motores embarcados pelo caminho de GLES e Vulkan

Esta seção descreve o caminho de compatibilidade. A busca por um ponto mais alto está em [Zephyr por tecnologia](../research/zephyr-por-tecnologia.md).

Nos 11 APKs da coorte com biblioteca ARM64 própria, 5 trazem motor que desenha pela GPU [C, por texto dentro dos binários]:

| App | O que traz | Pede ao Android | O que GLES e Vulkan alcançam |
| --- | --- | --- | --- |
| LocalSend, Converter Pro, FlutterMcSweepy | Impeller e Skia dentro da `libflutter` | Vulkan, ou GLES sem ele | Só o driver |
| Wikipedia | MapLibre e Rive | GLES 3, com citação a Vulkan | Só o driver |
| VLC | libVLC | GLES 2 e decodificador | Driver, composição do vídeo |
| WebView do Android *(fora da coorte)* | Chromium com Skia próprio | GLES e Vulkan | Driver, e o ponto abaixo |

- **WebView por dentro do HWUI.** A interface chama o Chromium no meio do próprio desenho, com um canvas do Skia e, ao que tudo indica, o contexto GLES ou Vulkan dela [C em parte: `RecordingCanvas.cpp`, `RenderNode.cpp`]. No corte B, cada WebView precisa virar camada separada. É o maior risco de compatibilidade desse corte.
- **Shaders escritos pelo app.** GLSL ES, SPIR-V e o AGSL do Android 13+ chegam em execução. Sempre haverá um tradutor. A `naga`, em Rust, lê SPIR-V, mas aceita GLSL só de 440 para cima, então **não lê GLSL ES** [D: [naga](https://github.com/gfx-rs/wgpu/tree/trunk/naga)]. Esse é o item mais difícil do corte A.
- **Canvas em bitmap.** Apps desenham em memória pela CPU e leem os pixels. Isso continua no Skia até o B2.
- **Texto.** Quebra de linha e formato das letras são da `minikin` e da HarfBuzz, antes do desenho. O Zephyr recebe letras já posicionadas e só rasteriza. Trocar as duas mudaria o layout dos apps, sem ganho gráfico.
- **Conformidade.** As suítes da Khronos são abertas e servem para testar. Dizer "conforme" exige o programa pago deles. O Aether só declara o que passou.
- **Vulkan pela metade não serve.** O Android pede um driver com extensões de janela e versão mínima declarada com exatidão [D: [Vulkan no Android](https://source.android.com/docs/core/graphics/implement-vulkan)]. Anunciar cedo demais faria o Flutter sair do GLES, que funciona, para um caminho incompleto.

## 5. O motor por partes

| Parte | Direção proposta | Alternativa a comparar | Prova antes de escolher |
| --- | --- | --- | --- |
| Base Metal | Rust com `objc2-metal`. A `metal-rs` está descontinuada [D: [metal-rs](https://github.com/gfx-rs/metal-rs)] | Ponte C pequena | Custo por chamada e erros de tempo de vida |
| Shaders próprios | Poucos, compilados na build, com variações por constante | Compilar na abertura, como hoje | Tempo da primeira tela |
| Retângulos, cantos, linhas | Cobertura calculada no pixel | Malha com MSAA | Bordas contra o Android |
| Caminhos e curvas | Faixas esparsas calculadas na CPU, no estilo Vello | Malha com MSAA. Computação | Cenas de caminho com 1 a 10.000 curvas |
| Texto | Atlas para tamanhos comuns, curva direta para letras grandes ou animadas | Só atlas | Nitidez pequena e memória |
| Gradiente, sombra, desfoque | Sombra de retângulo por fórmula. Desfoque em passes reduzidos | MPS | Diferença de imagem e tempo de GPU |
| Transparência e camadas | Mistura no bloco da GPU. Alvo separado só quando a semântica pede | Sempre alvo separado | Número de passes por quadro |
| Áreas alteradas | Histórico por imagem, união das regiões e limite para desistir | Tudo sempre | Cena `damage` |
| Recursos | Memória por classe, reaproveitamento e estados do QGK | Alocar por uso | Pico e repouso |
| Sincronização | Evento Metal por quadro. Libera o app sem esperar a GPU | Espera atual | Corrida, app morto no meio, ordem trocada |
| GLES | Estado em Rust, traduzido para passes. Mapa de regras a partir da especificação | Manter ANGLE em contexto não coberto | Suíte pública e ANGLE lado a lado |
| Tradutor GLSL ES | Leitor próprio que gera a forma interna da `naga` | Tradutor da ANGLE isolado, com saída SPIR-V ou MSL | Todos os shaders guardados dos apps e do laboratório |

**Lugar no código.** Regras e estado em `src/subsystems/zephyr/`. Metal e janela em `src/platforms/macos/`. Orçamento no QGK. O driver no convidado continua pequeno. O isolamento entre app e processo gráfico não muda.

## 6. As otimizações da lista atual, reavaliadas

| Proposta | Serve ao motor próprio? | Decisão |
| --- | --- | --- |
| Informar a idade do buffer | Sim. É contrato EGL, e o histórico de áreas é do compositor | Manter |
| Entregar comandos cedo | Sim. É do transporte | Manter |
| Mostrar a imagem sem cópia | Sim | Manter, dentro da janela em Rust |
| Passe de render na cópia final | Sim. É o compositor | Manter, já em Rust |
| Compor camadas na GPU | Sim. Primeiro uso real do núcleo | Manter e **antecipar** |
| Responder limites no driver | Sim | Manter |
| Subir imagens por memória compartilhada | Sim | Manter |
| Fence sem espera | Em parte. Nesta ANGLE exigiria um remendo | **Esperar** o núcleo próprio |
| HWUI e Skia sobre Metal (AET-215) | Não. Aprofunda a dependência | **Trocar** pelo motor 2D e pelo corte B |
| Cache de programas da ANGLE com LRU (AET-215) | Não. O formato é da ANGLE | **Cancelar**, salvo falha real |
| MoltenVK como base (AET-217) | Não. Deixou de ser mantido pela Khronos | **Trocar** pela comparação com KosmicKrisp |

## 7. Plano reestruturado

Nada fica pronto por ter código. Cada etapa fecha com a coluna "Só fecha com".

| Ordem | Etapa | Tarefa | Entrega | Só fecha com |
| --- | --- | --- | --- | --- |
| 0 | Medir | AET-219, AET-220 | Laboratório no Aether nos dois motores, matriz da bancada, Metal puro como piso | Tempo separado por etapa, no Mac livre |
| 1 | Núcleo Metal em Rust | [AET-221](../../tasks/221-zephyr-nucleo-metal.md) | Dispositivo, recursos, passes, shaders da build e testes de imagem sem janela | Custo próximo do Metal puro e repouso no orçamento do QGK |
| 2 | Compositor na GPU | AET-213 | Camadas, vídeo e `SurfaceView` sem CPU. Áreas alteradas e idade do buffer | Cenas iguais ao Android e nenhuma leitura GPU para CPU |
| 3 | Janela em Rust | AET-211 | Apresentação com o núcleo novo, redimensionamento e recibo | Paridade com a janela Swift, lado a lado |
| 4 | Ritmo e sincronização | AET-214, AET-212 | VSync do monitor, quadros sobrepostos, espera sem bloqueio | Latência de entrada e corrida forçada |
| 5 | Motor 2D | [AET-222](../../tasks/222-zephyr-motor-2d.md) | Geometria, caminhos, texto, gradientes, sombras, desfoque e recorte | Laboratório igual ao Canvas dentro da tolerância, até 10.000 elementos |
| 6 | Entrada GLES | AET-216 | GLES 2, depois 3.0, por contexto inteiro, com ANGLE de reserva declarada | Suíte pública, Flutter, VLC e HWUI iguais à ANGLE, com menos memória |
| 7 | Entrada do HWUI | AET-215, reescrita | `libhwui` compilada com pipeline do Zephyr | Compilação reproduzível, WebView funcionando e ganho sobre a etapa 6 |
| 8 | Vulkan | AET-217 | Comparar driver próprio, KosmicKrisp e a combinação dos dois | Extensões de janela e suíte pública antes de anunciar |
| 9 | Remoções | ADR própria | Tirar Swift, ANGLE e Skia da GPU, um por vez | Apps `Perfect` sem perda, M00 e sua aprovação |

[AET-223](../../tasks/223-zephyr-flutter.md) (Flutter) e [AET-224](../../tasks/224-zephyr-integracao-por-tecnologia.md) (demais tecnologias) investigam em paralelo. AET-218 (interface e painel) acompanha todas. AET-208 a AET-210 continuam concluídas.

**Provas pequenas que decidem cedo, antes de escrever muito código**

1. Compilar a `libhwui` da mesma versão com uma linha alterada e abrir o Counter. Se não der neste Mac, a etapa 7 muda de forma. É o maior risco de ambiente: há perto de 7 GiB livres e 8 GB de memória.
2. Traduzir todos os shaders GLSL ES já vistos nos apps. O resultado escolhe entre leitor próprio e tradutor da ANGLE.
3. Desenhar a mesma cena de 1.000 retângulos em Metal puro, ANGLE e Zephyr atual. Mostra quanto há para ganhar de verdade.
4. Uma WebView como camada separada, antes do corte B.

**Riscos**

| Risco | Contenção |
| --- | --- |
| Refazer GLES leva muito mais tempo do que o previsto | Trocar por contexto inteiro, só para o que passou nos testes. ANGLE continua |
| Imagem quase igual, mas errada em um app | Cena permanente no laboratório para cada diferença |
| Dois motores vivos gastam mais memória | Só um processo gráfico por sessão. O QGK mede o pico |
| Recuo silencioso para a ANGLE esconder falhas | Todo recuo é registrado e reprova a medida |

## 8. O que mudou no ADR 113

1. **Objetivo.** De "subsistema em migração" para "motor gráfico próprio em Rust sobre Metal e QGK". A migração continua incremental e reversível.
2. **HWUI, Skia e ANGLE.** De componentes a acelerar para referências a substituir na parte da GPU.
3. **O que não se promete.** Alterar código de dentro dos APKs, trocar a formatação de texto do Android e os tipos nativos do Skia antes da etapa 7.
4. **Ordem.** A da seção 7.
5. **Sem mudança.** Processo gráfico isolado, sem regra por app, comparação lado a lado e remoção só com prova.

## 9. O que esta investigação ainda não provou

- Nenhum ganho de tempo ou memória do motor próprio. Faltam as provas 1 a 4 e a etapa 0.
- Como o Skia agrupa desenhos por dentro. A fonte do Ganesh e a do Graphite ainda não foram lidas [P].
- O contexto que o WebView recebe do HWUI, porque os arquivos do *functor* não foram lidos [P].
- A licença exata do KosmicKrisp e do código de exemplo do Slug.
- A contagem de motores nos apps usa nomes dentro dos binários. Mostra o que podem usar, não o que usam em cada tela.
