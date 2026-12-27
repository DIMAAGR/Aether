# Motor 2D próprio: o que desenhar, como desenhar e o que provar primeiro

Estudo da [AET-222](../../tasks/222-zephyr-motor-2d.md), em 26/12/2026. Decisão de base: [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental). Método: [engenharia gráfica](../engineering/metodo-grafico.md). Contexto: [plano do motor](../architecture/zephyr-motor-proprio.md) e [mapa da pilha](pilha-grafica.md).

**Nada aqui foi executado.** Não houve build, GPU nem emulador. Nenhum critério da tarefa foi cumprido por este texto.

Marcas: **[D]** documentado, **[C]** lido no código, **[E]** medido antes neste projeto, **[conta]** aritmética, **[H]** hipótese, **[P]** não lido.

## 1. Em uma página

- **Recomendação.** Formas simples calculadas no pixel. Caminhos com a cobertura calculada na CPU, em faixas esparsas. Texto por atlas. Tudo no mesmo passe, sem MSAA.
- **Por que combina com o Android.** O HWUI em GLES pede superfície sem MSAA e usa cobertura calculada [C]. Os caminhos grandes e complicados dele já são rasterizados na CPU [C].
- **O que ainda não se sabe.** Se a pintura final deve ser um passe de desenho ou computação. A memória pode decidir. As faixas servem aos dois, então a prova compara os dois com os mesmos dados.
- **Primeira prova.** Seis cenas, três caminhos, sem janela e sem app. Ela pode derrubar a recomendação.
- **Tamanho.** Nove fatias, de 31 a 71 horas de trabalho de agente, mais as janelas de medição. A base é fraca e está na seção 6.

## 2. O que precisa ser desenhado

Fonte: `android-15.0.0_r1`, Skia *milestone* 128 [C: [DisplayListOps.in](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/DisplayListOps.in), [SkMilestone.h](https://android.googlesource.com/platform/external/skia/+/refs/tags/android-15.0.0_r1/include/core/SkMilestone.h)].

### 2.1 As 40 operações da lista do HWUI

| Grupo | Operações |
| --- | --- |
| Estado (4) | `Save`, `Restore`, `SaveLayer`, `SaveBehind` |
| Transformação (4) | `Concat`, `SetMatrix`, `Scale`, `Translate` |
| Recorte (6) | `ClipPath`, `ClipRect`, `ClipRRect`, `ClipRegion`, `ClipShader`, `ResetClip` |
| Formas (10) | `DrawPaint`, `DrawBehind`, `DrawPath`, `DrawRect`, `DrawRegion`, `DrawOval`, `DrawArc`, `DrawRRect`, `DrawDRRect`, `DrawPoints` |
| Imagens (5) | `DrawImage`, `DrawImageRect`, `DrawImageLattice`, `DrawPatch`, `DrawAtlas` |
| Texto (1) | `DrawTextBlob` |
| Malhas (3) | `DrawVertices`, `DrawSkMesh`, `DrawMesh` |
| Compostas (6) | `DrawDrawable`, `DrawPicture`, `DrawShadowRec`, `DrawVectorDrawable`, `DrawRippleDrawable`, `DrawWebView` |
| Sem pixels (1) | `DrawAnnotation` |

Três coisas não aparecem na lista:

- **Sombra de elevação.** Nasce das propriedades do nó, ao ordenar os filhos por Z. `EndReorderBarrierDrawable::drawShadow` chama `SkShadowUtils::DrawShadow` [C: [ReorderBarrierDrawables.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/pipeline/skia/ReorderBarrierDrawables.cpp)].
- **Camadas do nó.** O HWUI cria uma imagem separada quando há filtro de imagem, esticamento ou alfa com conteúdo sobreposto [C: `RenderProperties::promotedToLayer`]. Sem sobreposição, ele só multiplica o alfa de cada desenho.
- **Nine patch.** `drawNinePatch` vira `DrawImageLattice` [C: [SkiaCanvas.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/SkiaCanvas.cpp)]. `DrawPatch` é outra coisa: um retalho de curvas.

### 2.2 Como o Skia do Android escolhe a técnica

| Fato | Fonte |
| --- | --- |
| A superfície GLES é criada com 0 amostras e 8 bits de estêncil. Não há MSAA na tela | [C: `SkiaOpenGLPipeline.cpp`] |
| A geometria de pixel é desconhecida. Não há texto LCD a imitar [H, a conferir em captura] | [C: `SkiaOpenGLPipeline.cpp`] |
| O HWUI desliga caminhos por campo de distância. Isso remove o `SmallPathRenderer` | [C: `RenderThread.cpp`, `GrRecordingContext.cpp`] |
| Preenchimento convexo usa borda calculada no shader | [C: `AAConvexPathRenderer.cpp`] |
| Preenchimento com até 256×256 px de área e 1.024 de largura vai a um atlas. O atlas usa MSAA interno, 4 amostras por padrão | [C: `AtlasPathRenderer.cpp`, `GrContextOptions.h`] |
| Fora do atlas, côncavo com até 10 verbos vira triângulos com rampa de um pixel | [C: `TriangulatingPathRenderer.cpp`] |
| Os renderizadores por tesselação e padrão recusam cobertura. O resto vira **máscara feita na CPU** e enviada como textura | [C: `TessellationPathRenderer.cpp`, `DefaultPathRenderer.cpp`, `SoftwarePathRenderer.cpp`] |
| Recorte: até 4 formas por desenho calculadas no shader. Depois, atlas, estêncil ou máscara da CPU. Nas cenas do próprio Skia, só 0,2% dos desenhos usaram máscara | [C: `ClipStack.cpp`] |
| Letra com lado de até 256 px vai ao atlas. Entre 162 e 384 px, pode usar campo de distância. Acima disso, vira caminho. Os valores são do código, sem captura que confirme qual caso ocorre no Aether | [C: `SkGlyph.h`, `SDFTControl.cpp`, `GrContextOptions.h`] |
| Desenhos vizinhos se juntam olhando no máximo 10 operações para trás | [C: `OpsTask.cpp`] |
| Desfoque linear direto só até sigma 4. Acima disso, reduz a imagem antes | [C: `SkBlurEngine.h`, `GrBlurUtils.cpp`] |

**O Graphite, no mesmo código.** Poucos renderizadores fixos: retângulo e canto analíticos, letras, malhas, desfoque analítico e caminhos. Para caminhos, prefere computação do Vello se existir, depois máscara da CPU quando não há MSAA, e por fim tesselação com estêncil [C: `Device::chooseRenderer`, `RendererProvider.cpp`]. Ele não é usado pelo HWUI desta versão.

**Consequência.** O próprio Android tem erro de borda. No atlas com 4 amostras existem só 5 níveis de cobertura [conta]. O erro de um arredondamento em 5 níveis chega a 1/8, ou 32 em 255 [conta]. Por isso a prova usa dois juízes: a área exata e a captura do Android.

### 2.3 O que os apps do projeto citam

Li a tabela de métodos dos DEX de sete pacotes em `essentials/apps`: OpenCalculator, Fossify Notes, Fossify Math, Fossify Music, Uptodown, o porte do AOSP Music e o AOSP Music da imagem. O último é um *stub* sem desenho e fica fora da conta. Restam seis.

| Citado por | Chamadas |
| --- | --- |
| 6 de 6 | `drawText`, `drawBitmap`, `clipRect`, `save` |
| 5 de 6 | `drawRect`, `drawRoundRect`, `drawCircle`, `drawArc`, `drawLine`, `drawPath`, `clipPath`, `saveLayerAlpha`, gradientes linear, radial e de varredura, `BitmapShader`, `ColorMatrixColorFilter`, `PorterDuffXfermode`, `setShadowLayer`, `setElevation`, `setClipToOutline`, `setLayerType` |
| 4 de 6 | `saveLayer`, `drawPatch`, `drawVertices`, `drawBitmapMesh`, `drawPicture`, `drawDoubleRoundRect`, `drawTextRun`, `drawTextOnPath`, `ComposeShader`, `setBlendMode`, `setPathEffect` |
| 2 de 6 | `BlurMaskFilter`, `DashPathEffect`, `RenderEffect.createBlurEffect` |
| 1 de 6 (Uptodown) | `RuntimeShader`, `drawMesh`, `CornerPathEffect`, `PathDashPathEffect` |

**Limite.** Citar não é usar. O Compose e o AndroidX trazem quase tudo, mesmo sem uso. Widgets do próprio Android também desenham e não estão nesta conta. **Não existe hoje uma contagem de operações por quadro.** A fatia F0 a cria.

### 2.4 Inventário

Frequência é julgamento a partir de 2.3 e do papel no HWUI, até a F0 medir. Dificuldade vai de 1 a 5. A imagem é conferida contra a **área exata** (A), a **conta da fórmula** (F) ou a **captura do Android** (R).

| Operação | Frequência | Dificuldade | Depende de | Como conferir |
| --- | --- | ---: | --- | --- |
| Retângulo, cor cheia, região | Todo quadro | 1 | Cena, instâncias | A em posições fracionárias e rotação. R |
| Canto arredondado, duplo canto, círculo, oval | Todo quadro | 2 | Cobertura no pixel | A, inclusive raios diferentes por canto e raio zero. R |
| Linha, ponto, arco | Comum | 2 | Forma ou contorno | A. Linha de largura zero só por R |
| Caminho preenchido | Comum: ícones e formas | 4 | Achatar curvas, faixas | A nas duas regras de preenchimento e nas inversas. R |
| Contorno, tracejado, cantos | Comum em ícones | 4 | Caminhos | A sobre o contorno expandido. R para pontas e junções |
| Imagem, com escala e corte | Todo quadro | 2 | Texturas, amostragem | F para vizinho e bilinear. R para mipmap e cúbico |
| Nine patch | Comum em tema antigo | 2 | Imagem | F: células fixas idênticas à fonte, meio esticado. R |
| Malha de imagem, vértices, `DrawAtlas`, `DrawPatch` | Raro | 3 | Imagem, mistura | F em triângulos inteiros. R |
| Texto, tamanhos comuns | Todo quadro | 4 | Atlas, origem das letras | Letra por letra, bytes da máscara iguais. R na linha inteira |
| Emoji e letra colorida | Comum | 3 | Atlas BGRA | R |
| Texto grande ou girando | Raro | 3 | Caminhos | A sobre o contorno. R |
| Recorte retangular | Todo quadro | 1 | Tesoura | F |
| Recorte arredondado | Comum | 2 | Cobertura no pixel | A. Vários recortes juntos |
| Recorte por caminho, região, shader | Ocasional | 4 | Faixas ou máscara | A na interseção e na diferença. R |
| Camada com alfa | Comum em animação | 3 | Alvos, orçamento | F: grupo translúcido difere de alfa por desenho |
| `SaveBehind`, furo da `SurfaceView` | Raro, mas quebra vídeo e bordas | 3 | Camadas, mistura | R, com vídeo por baixo |
| Mistura: 15 modos por coeficiente | `SrcOver` sempre, outros ocasionais | 2 | Mistura fixa | F nos 15, com alfa 0, meio e 1 |
| Mistura: os outros 14 | Raro | 4 | Ler o destino | F nos 14. R |
| Filtro de cor: matriz, luz, modo | Comum em ícones | 2 | Shader | F. R |
| Gradiente linear, radial, cônico, varredura | Comum | 3 | Tabela de cores, mistura em ponto flutuante | F com paradas repetidas e 3 modos de borda. R para *dither* |
| Shader de imagem, shader composto | Comum e raro | 3 | Imagem, gradiente | F. R |
| Sombra de elevação | Comum em Material | 4 | Malha ou fórmula, luz do Android | R. Não há conta simples a imitar |
| Sombra de texto e `BlurMaskFilter` | Ocasional | 3 | Desfoque de máscara | F contra gaussiana em precisão dupla. R |
| Desfoque de `RenderEffect` e de fundo | Ocasional | 4 | Camadas, redução | F com sigma 1, 4, 5 e 50. R |
| Esticamento no fim da rolagem | Comum em listas | 3 | Camada, shader fixo do HWUI | R em quatro intensidades |
| Ondulação do toque | Comum | 3 | Shader fixo do HWUI | R em instantes fixos |
| Vetor (`VectorDrawable`) | Comum | 1 | O HWUI entrega um bitmap pronto da CPU | Igual a imagem |
| AGSL e `Mesh` do app | Raro | 5 | Tradutor de shader | Fora desta tarefa. Fica na AET-215 |
| WebView | App específico | 5 | Camada separada | Fora desta tarefa. Fica na AET-215 |

São 29 modos de mistura no `SkBlendMode`. Os 15 primeiros usam só coeficientes [C: `kLastCoeffMode`]. Quem forma e posiciona o texto continua sendo o Android.

## 3. Comparação das técnicas

### 3.1 Fatos

| Fato | Fonte |
| --- | --- |
| A GPU da Apple divide a tela em blocos e só sombreia o que é visível. A memória do bloco é muito mais rápida que a RAM | [D: [Apple, TBDR](https://developer.apple.com/documentation/metal/tailor-your-apps-for-apple-gpus-and-tile-based-deferred-rendering)] |
| Anexo de MSAA pode existir só no bloco (*memoryless*), sem gastar RAM. Não pode ser carregado nem gravado | [D: [Apple](https://developer.apple.com/documentation/metal/mtlstoragemode/memoryless)] |
| Existe um erro próprio para quando faltam recursos internos com anexos *memoryless* | [D: [Apple](https://developer.apple.com/documentation/metal/mtlcommandbuffererror-swift.struct/memoryless)] |
| 4 amostras em 1080×2400 seriam 39,6 MiB de cor e 9,9 MiB de estêncil **se** fossem gravadas na RAM | [conta] |
| O Impeller usa MSAA 4× em tudo. No desktop liga também campos de distância, por qualidade | [D: [Flutter](https://docs.flutter.dev/perf/antialiasing)] |
| O Vello mudou de forma. O motor todo em computação virou pesquisa. O principal para GPU, `vello_gpu`, prepara os caminhos na CPU e pinta com vértice e fragmento | [D: [Vello](https://github.com/linebender/vello), [arquitetura](https://github.com/linebender/vello/blob/main/ARCHITECTURE.md)] |
| O `vello_gpu` ainda não faz máscaras, aborta em alguns modos de mistura e em filtros complexos, e declara o cache de letras experimental | [D: [README](https://github.com/linebender/vello/tree/main/vello_gpu)] |
| Os autores citam uso de memória alto e imprevisível no motor por computação | [D: [apresentação de 2025](https://docs.google.com/presentation/d/1f_vKBJMaD68ifBO2j83lBly9Zdk-2bsvj_DIHXxvcuk/htmlpresent)] |
| Slug: patente em domínio público, código MIT ou Apache 2.0. O README exige crédito e avisa que ignora o ajuste fino das letras | [D: [Slug](https://github.com/EricLengyel/Slug)] |
| Em processo novo, o primeiro desenho reserva 46,7 MB. A primeira computação, 35,5 MB | [E: [AET-213](../../tasks/evidencias/213/README.md#de-onde-vêm-os-49-mb)] |
| Em processo que já usa computação, o primeiro desenho comum reserva mais 46 MB. O caminho inverso não foi medido | [E: [AET-213](../../tasks/213-zephyr-compositor.md), `run-20261226-185910.7uVGnkm5`] |
| Ler a textura no registro, em vez de ligá-la ao desenho, quase dobrou o tempo de GPU com 64 camadas | [E: [AET-221](../../tasks/evidencias/221/README.md#a-textura-vai-ligada-ao-desenho)] |

### 3.2 As alternativas

| Técnica | A favor | Contra | Papel |
| --- | --- | --- | --- |
| **Tesselação com MSAA 4×** | Um caminho só para tudo. Bem conhecida. Sem máscara | 5 níveis de cobertura: não segue a borda do Android em todo lugar [conta]. Cada camada precisa do seu alvo. Muitos triângulos finos [H] | Adversária na prova |
| **Fórmula ou campo de distância no pixel** | Exata o bastante para retângulo, canto e círculo. Nenhuma memória extra. O Skia faz parecido | Não serve a caminho qualquer. Mais mistura nas bordas | **Escolhida** para formas simples |
| **Atlas de cobertura** | Ótimo para o que se repete, como letras e ícones parados | Memória cresce com a área. Escala e rotação refazem tudo. Desenhar no atlas exige outro passe | **Escolhida** só para letras |
| **Faixas esparsas na CPU** | 256 níveis. Memória perto da borda, não da área. Mesmo passe. Poucos shaders | Custa CPU em cena que muda sempre. Precisa enviar dados por quadro | **Escolhida** para caminhos |
| **Rasterização em computação** | Muito boa em cena vetorial dinâmica [D: Vello]. Num processo só de computação evitaria a reserva do desenho [H] | Ordem, mistura e recorte viram código nosso. Não usa a remoção de cobertos. Memória difícil de prever | Adversária na prova, só na pintura final |
| **Recursos do bloco** | Mistura avançada sem copiar o destino. Agrupar sem alvo extra, dentro de limites [H] | Só GPU Apple. Limite de memória por pixel | Ferramenta para os 14 modos raros, não uma técnica à parte |
| **Curva direta (Slug)** | Letra nítida em qualquer escala, sem atlas | Não reproduz as letras pequenas do Android | Adiada. Só entra se texto grande animado for lento |

### 3.3 Recomendação

1. **Um passe por alvo, sem MSAA.** Instâncias com registro de tamanho fixo. Quatro famílias de shader: forma, faixa, imagem e letra. Gradiente e filtro de cor entram como variação compilada na abertura.
2. **Formas simples:** cobertura calculada no fragmento.
3. **Caminhos:** curvas viram segmentos na CPU. Células de 4×4 na borda guardam 16 bytes de cobertura. O interior vira retângulo cheio. O resultado fica guardado enquanto só muda a posição inteira.
4. **Texto:** máscara pronta em atlas de 8 bits, atlas de cor para emoji, e caminho acima de 256 px.
5. **Recorte:** tesoura, depois até 4 formas no shader, depois interseção de faixas na CPU.
6. **Camada:** só quando a semântica pede. Alvos reaproveitados e contados no orçamento.

**Memória das faixas [conta].** Uma borda de `L` pixels cruza perto de `0,375 × L` células, o que dá uns 6 bytes por pixel de borda. Mil ícones com 300 px de borda usam perto de 1,8 MB por quadro. Três quadros a caminho, 5,4 MB. O envelope real será medido.

**Reaproveitar ou escrever.** O `vello_gpu` não serve: depende de `wgpu` e aborta em casos que o Android usa. A `vello_common` interessa: achata, divide e gera as faixas, com licença Apache 2.0 ou MIT. Minha recomendação é usá-la no protótipo para os caminhos, com versão fixa, e escrever só a parte Metal. Ela puxa ao menos `peniko`, `fearless_simd`, `smallvec`, `etagere` e `guillotiere` [C: [`Cargo.toml`](https://github.com/linebender/vello/blob/main/vello_common/Cargo.toml), 0.5.0]. Baixar exige autorização. Sem ela, um rasterizador próprio mínimo fica entre 400 e 700 linhas [H].

### 3.4 O que derruba a recomendação

| Resultado | Decisão |
| --- | --- |
| A pintura por computação economiza 30 MB ou mais na sessão, com até 1,5× do tempo | Manter as faixas e trocar a pintura final |
| O MSAA fica dentro da tolerância e é mais rápido em CPU e GPU nas cenas de lista e de caminhos | Trocar faixas por tesselação |
| Preparar as faixas passa de 4 ms (p95) na cena de lista em movimento | Preparar em várias threads. Se continuar, tesselação para o que muda sempre |
| As faixas crescem mais que 16 MB por quadro na cena mais pesada | Rever o tamanho da célula ou a técnica |
| O processo que recebe o motor já paga a reserva do desenho | A vantagem de memória da computação cai |

A última linha depende da [topologia dos processos](../../tasks/221-zephyr-nucleo-metal.md#topologia-dos-processos-gráficos). Enquanto a ANGLE desenhar no mesmo processo, a reserva já existe ali. Se um dia janela, mistura e desenho forem só computação, ela some [H].

## 4. Primeira prova

Sem janela, sem app e sem Android em execução. Fica fora da build do Aether.

**Três caminhos, mesma entrada**

| Nome | Cobertura | Pintura |
| --- | --- | --- |
| `faixas-passe` | CPU | Passe de desenho |
| `faixas-computação` | A mesma da CPU | *Kernel* de computação |
| `msaa` | Estêncil e cobertura, 4 amostras *memoryless* | Passe de desenho |

**Seis cenas, em 1080×2400**

| Cena | Conteúdo | Pergunta |
| --- | --- | --- |
| `formas` | 1, 10, 100, 1.000 e 10.000 retângulos e cantos, com alfa e meia posição | Custo por instância |
| `icones` | Ícones de 48 px, de 1 a 10.000 curvas no total | Custo comum de caminhos |
| `gigante` | Um caminho de tela cheia com 10.000 curvas | Pior caso da CPU |
| `dificil` | Estrela nas duas regras, contornos opostos, auto-interseção, linha de 0,3 px | Imagem correta |
| `lista` | 60 cartões, 60 ícones, 2.000 letras de um atlas sintético, 4 recortes | Tela típica |
| `lista-movel` | A mesma, com rolagem fracionária e escala | Sem reaproveitar faixas |

**Imagens de referência**

1. **Área exata.** Programa independente, em precisão dupla: 256 sublinhas por pixel e cobertura horizontal exata em cada uma. Não usa código do motor.
2. **Android.** As mesmas cenas no [Graphics Lab](../../tasks/220-graphics-lab.md), capturadas inteiras no emulador de referência. Registrar qual pipeline o HWUI usou. Rodar duas vezes para conhecer a variação dele.

**Medidas**

- Tempo de CPU para preparar e codificar, e tempo até a GPU acabar. p50, p95, p99 e máximo.
- `phys_footprint` no pico e após 5 s parado. Bytes enviados por quadro.
- Reserva do driver em seis processos novos por variante: só desenho, só computação, computação e depois desenho, desenho e depois computação.
- Diferença por canal: máximo, p99 e mapa dos pixels fora da borda.
- Oito rodadas alternadas de 300 quadros. Pressão, carga e relógio registrados.

**Aceite proposto**

| Item | Limite |
| --- | --- |
| Contra a área exata, sem auto-interseção | Até 2 em 255 por canal, em `faixas` |
| Contra a área exata, com auto-interseção | Medido e descrito. Nenhum pixel errado longe da borda |
| Contra o Android | Interior com diferença de até 1. Borda com p99 de até 32 |
| `lista-movel` | CPU mais GPU em até 8 ms no p95 |
| `icones` com 10.000 curvas | Preparo em até 4 ms no p95 |
| Memória na `lista` | Até 8 MB além da reserva do driver, dos pipelines e do alvo |
| Controles | Todo defeito posto de propósito reprova |

Os 8 ms são a meta ideal de latência do projeto. Os 32 vêm da conta de 5 níveis. Os dois podem mudar **antes** da primeira medição, nunca depois dela.

**Quando parar**

- Pressão `Critical`, erro da GPU ou menos de 2 GiB livres em disco: parar e guardar o que há.
- Imagem errada em `dificil`: não medir desempenho até corrigir.
- Diferença entre caminhos menor que a dispersão entre rodadas: declarar empate. Escolher pela memória e pela imagem.
- Duas rodadas de correção sem entrar no aceite: registrar a queda e voltar à seção 3.
- O motor não ganha cena nova para melhorar o resultado.

## 5. Fatias de entrega

Nomes de arquivo são propostas. Cada um só nasce com código. Donos conforme o [RULES.md](../../RULES.md): formato e regras em `src/subsystems/zephyr/`, Metal em `src/platforms/macos/metal/`. O tipo do registro que atravessa os dois fica em `src/core/contracts/graphics`, porque a plataforma não importa o subsistema.

| Fatia | Entrega | Depende de | Arquivos principais |
| --- | --- | --- | --- |
| **F0** Juízes | Cenas novas do laboratório, comparação da imagem inteira, área exata, contagem de operações por quadro | AET-220, emulador livre | `tests/fixtures/graphics-lab/`, `tests/differential/` |
| **F1** Prova | Seção 4, com decisão escrita | F0, Mac livre | `tests/differential/host/scene2d_bench.*` |
| **F2** Cena e formas | Formato, validação, ordem, transformação, instâncias, formas simples, gradiente linear | F1 | `zephyr/scene.rs`, `metal/draw2d.rs`, `metal/draw2d.metal` |
| **F3** Caminhos | Preenchimento, contorno, tracejado, reaproveitamento | F2 | `zephyr/coverage/` |
| **F4** Imagens | Escala, corte, nine patch, malhas, shader de imagem | F2 | `zephyr/scene.rs`, `metal/draw2d.*` |
| **F5** Texto | Atlas, emoji, texto grande por F3 | F3, F4, origem das letras decidida | `zephyr/glyphs.rs` |
| **F6** Recorte e camadas | Recortes, alvos separados, 29 modos, filtros de cor, demais gradientes | F3, F4 | `zephyr/plan.rs`, `metal/draw2d.*` |
| **F7** Efeitos | Sombra de elevação, desfoque, esticamento, ondulação | F6 | `zephyr/effects.rs`, `metal/draw2d.*` |
| **F8** Escala | Agrupar, pular cobertos, áreas alteradas, orçamento e repouso do QGK, 10.000 elementos | F5, F7 | `zephyr/plan.rs`, `zephyr/runtime.rs` |

F4 pode andar junto com F3. O resto segue a ordem.

| Fatia | Risco maior | Volta atrás | Testes negativos |
| --- | --- | --- | --- |
| F0 | O emulador escolhe outra técnica que o aparelho | Remover as cenas | Imagem trocada, deslocada 1 px, cor errada em 3 níveis |
| F1 | Medir ruído do Mac | Apagar a bancada | Regra de preenchimento trocada, faixa sem interior, barreira ausente |
| F2 | Formato que não cabe no HWUI. Conferir com as 40 operações antes | Feature desligada | `NaN`, infinito, matriz sem inversa, contagem acima do limite, cena cortada no meio |
| F3 | Ponta e junção diferentes do Android | Família de shader desligada | Caminho vazio, sem fechar, curva degenerada, coordenada enorme, tracejado de soma zero |
| F4 | Vazamento de cor na borda do corte | Idem | Corte fora da imagem, textura solta em uso, malha com índice inválido, 16.384 px de lado |
| F5 | Letras diferentes do Android por ajuste fino | Idem | Atlas cheio no meio do quadro, letra maior que o atlas, letra vazia, despejo de letra em uso |
| F6 | Alvos demais no pico | Idem | Recorte vazio, 100 camadas aninhadas, `Restore` sem `Save`, alvo acima do orçamento |
| F7 | A sombra do Android é uma malha própria, difícil de igualar | Efeito recusado de forma visível | Sigma zero, sigma 500, elevação negativa, luz fora da tela |
| F8 | Reordenar e trocar a imagem | Desligar o agrupamento | Opaco falso, área alterada pequena demais, pressão `Critical` com quadro a caminho |

**Regras de todas.** Feature nova, `zephyr-2d`, desligada. Nenhum shader compilado durante o quadro. Operação sem suporte devolve erro, sem trocar de caminho em silêncio. Quem interpreta a cena trata tudo como dado hostil: limite por contagem, bytes, alvos e profundidade.

**Mudança no núcleo atual.** Hoje ele aceita 256 retângulos por quadro e faz um desenho por retângulo [C: `metal/mod.rs`]. O motor precisa de instâncias e de buffers por quadro com tamanho variável. A `mod.rs` pertence à AET-221, então a mudança é combinada com ela.

## 6. Esforço

Horas de trabalho de agente, com escrita, testes sem janela e registro. **Não inclui** esperar o Mac livre, revisão do mantenedor nem o emulador ocupado.

| Fatia | Linhas estimadas, com testes | Horas |
| --- | ---: | ---: |
| F0 | 500 a 1.000 | 2 a 5 |
| F1 | 1.200 a 2.200 | 4 a 9 |
| F2 | 900 a 1.600 | 3 a 6 |
| F3 | 1.000 a 2.500 | 4 a 10 |
| F4 | 700 a 1.400 | 3 a 6 |
| F5 | 900 a 2.000 | 4 a 10 |
| F6 | 1.000 a 2.200 | 4 a 9 |
| F7 | 900 a 2.000 | 4 a 9 |
| F8 | 700 a 1.500 | 3 a 7 |
| **Soma** | **7.800 a 16.400** | **31 a 71** |

**Base.** O núcleo Metal entrou com 1.023 linhas no commit `6b594c95`, 51 minutos após o commit anterior. A abertura sob demanda da mistura, com medição pesada, entrou 2 h 25 depois da anterior. Os intervalos não são cronômetro: havia trabalho em paralelo e o começo de cada um é desconhecido. As linhas por fatia são julgamento.

**Onde pode estourar.** F3 depende de usar ou não a `vello_common`. F5 depende da origem das letras. F7 depende de aceitar uma sombra próxima ou exigir a malha igual. Depois da F1, refazer a tabela com o tempo real.

## 7. Questões abertas

1. **Quem rasteriza as letras?** O Skia do convidado pode entregar a máscara, igual à do Android. Um rasterizador nosso evitaria esse envio, mas mudaria as letras. Recomendo a máscara do convidado.
2. **Em qual processo o motor vive?** Isso define se a reserva de 46 MB é nova. Depende da AET-221.
3. **A dependência `vello_common` é aceita?** Exige baixar, registrar a licença e fixar a versão.
4. **Qual pipeline o emulador de referência usa?** GLES ou Vulkan muda a técnica de borda. Não conferi.
5. **Qual Android manda em caso de diferença?** O emulador e um aparelho podem divergir. O Galaxy ainda não foi conectado.
6. **Largura de cor.** O HWUI também cria superfícies RGBA16F, RGB10_A2 e R8 [C]. Este plano cobre só 8 bits por canal.

**Não lido [P].** Condições do `AAHairLinePathRenderer` e do `AALinearizingConvexPathRenderer`, tabela de luz das sombras, shader da ondulação, *functor* do WebView e os resultados da tese do Vello na ETH.

**Remover o Skia não está em discussão aqui.** Exige ADR própria e aprovação do mantenedor.
