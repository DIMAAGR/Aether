# O que cada peça da pilha gráfica faz

Levantamento de 26/12/2026, pedido pelo mantenedor, para orientar as otimizações do Zephyr. Lista o trabalho da GPU, do driver, da ANGLE, do Vulkan e do Metal, e termina com o [inventário das APIs](#8-inventário-das-apis).

**Alcance.** As APIs estão completas nas versões de cabeçalho indicadas no inventário. O interior da GPU, do firmware e do driver da Apple não é documentado por ela. Nessa parte a lista reúne o que é público, e "tudo" não é possível de provar.

**Origem de cada parte.**

| Marca | Significado |
| --- | --- |
| **[M]** | Consultado neste Mac: Apple M3, 8 núcleos de GPU, macOS 27.0, ANGLE do SDK (`fbf66f49c7cc`) |
| **[F]** | Lido na fonte indicada |
| **[C]** | Conhecimento geral de gráficos, sem fonte aberta nesta pesquisa. Conferir antes de decidir código com base nele |

## 1. Quem fica em cima de quem

```mermaid
flowchart TD
    APP["App Android<br/>decide o que desenhar"] --> SKIA["HWUI, Skia ou Impeller<br/>transforma telas em comandos"]
    SKIA --> GLES["Driver GLES do Aether<br/>empacota os comandos"]
    GLES --> ANGLE["ANGLE<br/>traduz GLES para Metal"]
    ANGLE --> METAL["Metal<br/>valida e monta comandos"]
    METAL --> UMD["Driver em modo usuário<br/>compila shaders e escreve comandos da GPU"]
    UMD --> KMD["Driver no kernel<br/>memória, filas e isolamento"]
    KMD --> FW["Firmware da GPU<br/>agenda, energia e falhas"]
    FW --> GPU["GPU<br/>executa"]
    GPU --> TELA["Window Server e controlador de tela<br/>compõem e mostram"]
    VK["Vulkan (futuro, Z09)"] -.-> METAL
```

Vulkan e Metal são **contratos**: definem o que o app pede. Quem executa é o driver e a GPU. A ANGLE é um **tradutor** entre contratos. No macOS não há driver Vulkan nativo, então Vulkan também passa por uma tradução para Metal, como a do MoltenVK [C].

## 2. O que a GPU faz

### 2.1 Receber e organizar trabalho

- Ler comandos da memória e reagir a eles, sem a CPU acompanhar cada desenho [C].
- Manter filas separadas para vértices, fragmentos e computação [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Despachar vértices (VDM), fragmentos (PDM) e computação (CDM) para os mesmos núcleos de shader [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].
- Rodar vértices de um quadro junto com fragmentos de outro, quando não há dependência [C].
- Avisar que terminou, gravando números de 32 bits na memória. Cada trabalho tem um evento [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Executar desenhos cujos parâmetros a própria GPU escreveu (indiretos) [C].
- Trocar de contexto e atender trabalho mais urgente [C].

### 2.2 Geometria

- Buscar índices e vértices, reaproveitar vértice já calculado [C].
- Executar o shader de vértice, ou os de objeto e malha [C].
- Tesselar e repetir geometria por instância [C].
- Montar pontos, linhas e triângulos (PPP) [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].
- Recortar no volume visível, dividir pela perspectiva, aplicar viewport e scissor [C].
- Descartar faces viradas, triângulos vazios e fora da tela [C].
- Guardar as saídas dos vértices (UVS) e remapeá-las para o fragmento [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].

### 2.3 Dividir a tela em blocos

A GPU da Apple é TBDR: separa a tela em blocos e resolve um por vez dentro do chip.

- Distribuir os triângulos nas listas de cada bloco, em um buffer na memória com heap próprio [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Se esse buffer enche, desenhar o que já há, guardar e recarregar (*partial render*). O firmware cuida disso [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)]. É caro [C].
- Para cada bloco: carregar ou limpar, achar o que é visível, sombrear só isso e guardar [F: [Apple](https://developer.apple.com/videos/play/wwdc2020/10632)].
- Manter cor, profundidade e estêncil na memória do bloco, o que evita ir à RAM [F: [Apple](https://developer.apple.com/videos/play/wwdc2020/10632)].
- Permitir imagens que só existem no bloco (*memoryless*) e shaders de bloco sobre *imageblocks* [F: [Apple](https://developer.apple.com/documentation/metal/tailor-your-apps-for-apple-gpus-and-tile-based-deferred-rendering.md)].

### 2.4 Pixels

- Rasterizar: descobrir quais pixels cada triângulo cobre (ISP) [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].
- Testar profundidade e estêncil, em geral antes do shader [C].
- Remover superfícies escondidas. Mistura e `discard` reduzem o ganho [C].
- Interpolar valores entre vértices, em hardware, sem ler memória [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].
- Executar o shader de fragmento em grupos 2×2, para ter derivadas [C].
- Misturar com a cor que já está lá, aplicar máscara e operações lógicas [C]. Na Apple a mistura acontece na memória do bloco [C].
- Ordenar fragmentos que se sobrepõem, quando pedido (*raster order groups*) [M: suportado].
- Antialiasing com várias amostras, e sua resolução [C].
- Variar a taxa de sombreamento por região [C].
- Contar amostras visíveis (*occlusion query*) [C].
- Escrever o resultado final na imagem (PBE) [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].

### 2.5 Texturas

- Calcular endereço, repetição e borda. Escolher o mipmap [C].
- Buscar, descomprimir (ASTC, ETC2, BC) e filtrar (vizinho, bilinear, trilinear, anisotrópico) [C]. BC: [M: suportado].
- Converter formatos, inclusive sRGB e YCbCr [C].
- Comparar com a profundidade, para sombras [C].
- Ler e escrever textura no mesmo shader [M: nível 2].
- Texturas esparsas, com blocos de 16 KiB [M].
- Guardar imagens em blocos com ordem de Morton, do tamanho de uma página de 16 KiB, ou em linhas [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].
- Comprimir imagens sem perda para gastar menos banda [C]. **Leitura pela CPU, e alguns usos, impedem isso [C].**

### 2.6 Executar shaders

- Rodar muitas *threads* em grupos que avançam juntos (SIMD) [C].
- Usar os mesmos núcleos e a mesma ISA para vértice, fragmento e computação [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html)].
- Trocar de grupo enquanto outro espera memória [C].
- Alocar a memória dos registradores durante a execução, a partir da família 9 (M3) [F: [Apple](https://developer.apple.com/videos/play/tech-talks/111375/)].
- Aritmética de 16 e 32 bits, inteiros, matrizes, derivadas e funções especiais [C].
- Desvios e laços com máscara por *thread* [C].
- Atômicos, barreiras e memória de grupo, 32 KiB no M3 [M].
- Operações entre *threads* do grupo: soma, votação, embaralhamento [C].
- Chamar funções por ponteiro [M: suportado].
- Interseção de raios em hardware, a partir da família 9 [F: [Apple](https://developer.apple.com/videos/play/tech-talks/111375/)].
- *Mesh shading* em hardware, a partir da família 9 [F: [Apple](https://developer.apple.com/videos/play/tech-talks/111375/)].

### 2.7 Memória

- Traduzir endereços com MMU própria (UAT): tabelas como as do ARM64, páginas de 16 KiB, endereços de 40 bits [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Compartilhar a mesma RAM com a CPU [M: `hasUnifiedMemory`].
- Manter caches por núcleo e compartilhados, e esvaziá-los quando a sincronização pede [C].
- Copiar, preencher e converter buffers e imagens [C].
- Avisar falha de endereço. Na Apple uma falha para tudo [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].

### 2.8 Medir, poupar e proteger

- Contadores de tempo e de trabalho. O Metal só expõe tempo neste Mac [M].
- Mudar frequência e tensão conforme a carga, e desligar partes ociosas [F: [Asahi](https://asahilinux.org/2022/11/tales-of-the-m1-gpu/), feito pelo firmware].
- Separar os endereços de cada processo [C].

### 2.9 Perto da GPU, mas outro hardware

- **Tela:** ler o quadro pronto, juntar camadas, escalar, corrigir cor e gerar o VSync [C].
- **Vídeo:** decodificar e codificar H.264, HEVC, ProRes e AV1 (só decodificação no M3) [C].
- **Neural Engine:** redes neurais [C].

## 3. O que o driver faz

### 3.1 Parte em modo usuário

- Implementar a API e guardar o estado que o app definiu [C].
- Traduzir chamadas em listas de comandos da GPU [F: [Asahi](https://asahilinux.org/2022/11/tales-of-the-m1-gpu/)].
- Compilar shaders: ler a forma intermediária, otimizar, alocar registradores, ordenar instruções e gerar código da GPU [F: [Mesa RADV](https://docs.mesa3d.org/drivers/radv.html), como exemplo público].
- Criar variantes do mesmo shader conforme formato, mistura e amostras [C].
- Guardar programas compilados em disco [C].
- Subdividir blocos grandes de memória em alocações pequenas [C].
- Escolher o arranjo das imagens: linhas, blocos ou comprimido [F: [Mesa](https://docs.mesa3d.org/drivers/asahi.html), biblioteca `ail`].
- Montar descritores de texturas, amostradores e buffers [C].
- Descobrir dependências e inserir esperas, nas APIs que prometem isso [C].
- Copiar dados que o app vai mudar enquanto a GPU ainda usa [C].
- Emular em shader o que o hardware não tem [C].
- Agrupar comandos antes de chamar o kernel, que custa caro [C].

### 3.2 Parte no kernel

- Descobrir e iniciar o dispositivo, entregar os dados iniciais ao firmware [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Criar contextos, filas e itens de trabalho por app [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Gerenciar a MMU e a memória de cada app [F: [Asahi](https://asahilinux.org/2022/11/tales-of-the-m1-gpu/)].
- Decidir quando enviar cada trabalho e dividir a GPU entre processos [F: [Collabora](https://collabora.com/news-and-blog/blog/2025/08/06/writing-a-rust-gpu-kernel-driver-a-brief-introduction-on-how-gpu-drivers-work/)].
- Fixar memória em uso e tirar da GPU a que ninguém usa [C].
- Compartilhar buffers entre processos. No macOS, com IOSurface [C].
- Sinalizar conclusão para quem espera [C].
- Detectar travamento, recuperar e avisar o app [C].
- Falar com a GPU **só pelo firmware**, no caso da Apple [F: [Asahi](https://asahilinux.org/2022/11/tales-of-the-m1-gpu/)].

### 3.3 Firmware da GPU Apple

Um processador ARM64 dentro da GPU roda firmware da Apple.

- Receber trabalho por memória compartilhada e avisos [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Agendar e interromper trabalho, recuperar de falhas, medir temperatura, controlar energia e juntar estatísticas [F: [Asahi](https://asahilinux.org/2022/11/tales-of-the-m1-gpu/)].
- Rodar pequenas sequências: iniciar, marcar tempo, esperar, terminar [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].
- Tratar o estouro do buffer de geometria [F: [AGX](https://asahilinux.org/docs/hw/soc/agx/)].

## 4. O que a ANGLE faz

### 4.1 Frente comum

- Implementar EGL 1.5 e OpenGL ES 2.0 a 3.1, com ES 1.1 emulado sobre 3.0 [F: [README](https://chromium.googlesource.com/angle/angle/+/HEAD/README.md)]. **No Metal deste SDK oferece ES 3.0** [M].
- Traduzir para Vulkan, Metal, Direct3D 9 e 11, OpenGL e OpenGL ES [F: [README](https://chromium.googlesource.com/angle/angle/+/HEAD/README.md)].
- Validar cada chamada e produzir o erro de GL correto [C].
- Guardar todo o estado de GL e marcar só o que mudou (*dirty bits*) [C].
- Gerenciar nomes, contagem de referências e grupos de compartilhamento [C].
- Controlar framebuffers, completude de texturas e *feedback loops* [C].
- Validar e traduzir shaders, com correções para defeitos de drivers [F: [README](https://chromium.googlesource.com/angle/angle/+/HEAD/README.md)].
- Ligar programas, atribuir posições e responder perguntas sobre uniforms [C].
- Guardar programas prontos em um cache que o hospedeiro fornece [C].
- Oferecer proteção contra acesso fora do limite e memória não iniciada [C]. Aqui essa inicialização está desligada: `forceRobustResourceInit` [M].
- Rodar OpenCL, em estágio experimental [F: [README](https://chromium.googlesource.com/angle/angle/+/HEAD/README.md)].
- Capturar e repetir quadros para depuração [C].

### 4.2 Parte Metal

- Gerar MSL direto da árvore do shader: `directMetalGeneration` ligado [M].
- Transformar estado de GL em objetos de pipeline, profundidade e amostragem, com cache [F: [mudança no WebKit](https://webkit.googlesource.com/WebKit/+/2ebeb4ab6b63c2adebf2939ad2788585ba7b7aa2)].
- Abrir, manter e fechar passes de render. Trocar de alvo no meio obriga a guardar e recarregar [C].
- Escolher carregar, limpar, guardar ou descartar cada anexo [C].
- Reescrever índices para o vértice que define a cor plana, porque o Metal só usa o primeiro [F: [WebKit 225842](https://bugs.webkit.org/show_bug.cgi?id=225842)]. Isso já custou desempenho em vários desenhos seguidos [F: [ANGLE 8566](https://groups.google.com/g/angleproject-review/c/9vgdh_Vv5Kg)].
- Converter leques de triângulos e laços de linha, que o Metal não tem. O binário traz `genTriFanIndices` e `genLineLoopIndices` [M].
- Converter índices de 8 bits e formatos de vértice sem equivalente: `convertIndexU8ToU16`, `convertToFloatVertexFormat` [M].
- Emular *transform feedback*: `emulate_transform_feedback` ligado [M].
- Gerar mipmaps por computação, vários por passada: `gen_multiple_mips_per_pass` ligado [M].
- Copiar entre formatos com shaders próprios: `blitFloatFS`, `blitDepthFS`, `blitStencilFS` [M].
- Emular formatos ausentes. O M3 não tem `D24S8` [M].
- Corrigir a ordem de matrizes: `rewrite_row_major_matrices` ligado [M].
- Traduzir coordenadas e profundidade entre GL e Metal [C].
- Reaproveitar buffers em rodízio para dados que mudam a cada quadro [C].
- Criar superfícies sobre `CAMetalLayer`, IOSurface e texturas Metal [C].
- Sincronizar com eventos do Metal: `has_mtl_events` ligado [M]. Ela **não** oferece ao cliente o evento compartilhado ([evidência](../../tasks/evidencias/212/README.md#espera-assíncrona-pela-gpu)).

### 4.3 Parte Vulkan

- Representar o display com dispositivo, filas, tabelas de formatos e shaders internos [F: [README Vulkan](https://chromium.googlesource.com/angle/angle/+/HEAD/src/libANGLE/renderer/vulkan/README.md)].
- Gravar comandos em buffers secundários, dentro e fora do passe [F: a mesma].
- Acumular barreiras e gravá-las juntas [F: a mesma].
- Enviar na troca de quadro, no *flush* ou ao esperar [F: a mesma].
- Tratar à parte: mudanças rápidas de estado, módulos de shader, cache de pipelines, emulação de formatos, limpezas adiadas, consultas e semáforos de apresentação [F: a mesma, documentos ligados].

### 4.4 Opções internas ligadas neste Mac

| Opção | Tipo |
| --- | --- |
| `allow_compressed_formats` | Frontend workarounds |
| `lose_context_on_out_of_memory` | Frontend workarounds |
| `allow_msaa_store_and_resolve` | Metal features |
| `allow_runtime_sampler_compare_mode` | Metal features |
| `allow_sampler_compare_gradient` | Metal features |
| `allow_sampler_compare_lod` | Metal features |
| `directMetalGeneration` | Metal features |
| `emulate_transform_feedback` | Metal features |
| `gen_multiple_mips_per_pass` | Metal features |
| `has_base_vertex_instanced_draw` | Metal features |
| `has_msaa_depth_auto_resolve` | Metal features |
| `has_msaa_stencil_auto_resolve` | Metal features |
| `has_mtl_events` | Metal features |
| `has_non_uniform_dispatch` | Metal features |
| `has_shader_stencil_output` | Metal features |
| `has_texture_swizzle` | Metal features |
| `rewrite_row_major_matrices` | Metal features |

Desligadas: `disable_anisotropic_filtering`, `disable_program_binary`, `disable_program_caching_for_transform_feedback`, `enableCompressingPipelineCacheInThreadPool`, `enableProgramBinaryForCapture`, `enable_capture_limits`, `forceInitShaderVariables`, `forceRobustResourceInit`, `scalarize_vec_and_mat_constructor_args`, `allow_buffer_read_write`, `allow_inline_const_vertex_data`, `allow_separate_depth_stencil_buffers`, `force_buffer_gpu_storage`, `force_d24s8_as_unsupported`, `force_non_cs_mipmap_gen`, `has_cheap_render_pass_mtl`, `has_explicit_mem_barrier_mtl`, `intel_disable_fast_math`, `intel_explicit_bool_cast_workaround`. [M]

## 5. O que o Vulkan faz

Vulkan é explícito: o app decide quase tudo, e o driver confia nele.

### 5.1 Trabalho de cada lado

| Assunto | O app | A implementação |
| --- | --- | --- |
| Memória | Escolhe o tipo, aloca e associa | Informa tipos, tamanhos e alinhamento |
| Tempo de vida | Não destrói o que está em uso | Não confere |
| Sincronização | Barreiras, semáforos, *fences*, eventos | Garante a ordem de envio na fila e a visibilidade após o sinal |
| *Threads* | Não usa o mesmo objeto em duas ao mesmo tempo | Não protege |
| Uso inválido | Segue as regras de uso | Pode se comportar de qualquer jeito |
| Shaders | Entrega SPIR-V e o estado completo | Compila para a GPU |

[F: [especificação, fundamentos](https://docs.vulkan.org/spec/latest/chapters/fundamentals.html); memória e shaders: C]

### 5.2 Capacidades

- Instância, dispositivos físicos, recursos, limites, formatos e extensões [C].
- Filas de gráficos, computação, transferência, memória esparsa, protegida e vídeo [F: [especificação](https://registry.khronos.org/vulkan/specs/1.3-extensions/html/); vídeo: inventário].
- Buffers de comando primários e secundários, reutilizáveis e gravados em paralelo [F: [comandos](https://docs.vulkan.org/spec/latest/chapters/cmdbuffers.html)].
- Buffers, imagens, visões, amostradores e conversão YCbCr [C].
- Descritores: conjuntos, atualização em lote, *push*, indexação dinâmica e buffers de descritores [C].
- Passes com subpasses, ou *dynamic rendering* [C].
- Pipelines gráficos, de computação e de raios, com cache, bibliotecas e estado dinâmico [C].
- Objetos de shader, sem pipeline [C].
- Vértice, tesselação, geometria, tarefa, malha, fragmento, computação e raios [C].
- Desenho direto, indireto, com contagem na GPU e multivista [C].
- Cópia, preenchimento, *blit*, resolução e limpeza [C].
- Barreiras de memória, buffer e imagem, com mudança de layout [C].
- Semáforos binários e de linha do tempo, *fences* e eventos [C].
- Consultas de oclusão, estatística, tempo e desempenho [C].
- Compartilhamento de memória e sincronização entre processos e APIs [C]. No Android, com `AHardwareBuffer` [inventário].
- Superfícies, *swapchain*, modos de apresentação e tempo de exibição [C].
- Estruturas de aceleração, *micromaps* e consulta de raios [C].
- Decodificação e codificação de vídeo [C].
- Depuração: nomes, rótulos, mensagens e falha do dispositivo [C].
- Vulkan 1.4 tornou parte do núcleo *push descriptors*, leitura local em *dynamic rendering* e as manutenções até a 6. Cópia pelo hospedeiro entrou como opcional [F: [proposta](https://docs.vulkan.org/features/latest/features/proposals/VK_VERSION_1_4.html), [resumo](https://glslhacker.geeks3d.com/20241203/vulkan-1-4-specifications-released)].

### 5.3 Carregador e camadas

- Achar drivers e camadas por manifestos JSON, listar as GPUs e juntar respostas [F: [carregador](https://github.com/KhronosGroup/Vulkan-Loader/blob/main/docs/LoaderInterfaceArchitecture.md)].
- Montar as tabelas de chamadas. As de dispositivo podem ir direto ao driver, mais rápidas [F: a mesma].
- Camadas interceptam chamadas para validar, rastrear, medir e sobrepor informação [F: a mesma].

## 6. O que o Metal faz

### 6.1 Automático ou por conta do app

| Assunto | Metal clássico | Metal 4 |
| --- | --- | --- |
| Conflitos de acesso | Resolve sozinho para recurso rastreado e ligado direto ao codificador | Não rastreia nada. O app sincroniza |
| Recurso vindo de heap | Sem rastreio, por padrão | Sem rastreio |
| Tempo de vida | O buffer de comandos segura os recursos [C] | Não segura. O app mantém vivos |
| Residência | `useResource` ou conjuntos de residência [C] | Só conjuntos de residência |
| Memória dos comandos | Interna [C] | Alocadores que o app reinicia |
| Ligação de recursos | Um por um no codificador [C] | Tabelas de argumentos |
| Compilação | Pelo dispositivo [C] | Por `MTL4Compiler` |

[F: [Metal 4](https://developer.apple.com/documentation/metal/understanding-the-metal-4-core-api.md), [sincronização](https://developer.apple.com/documentation/metal/resource-synchronization.md), [resumo do Metal 4](https://metalbyexample.com/metal-4/)]

### 6.2 Capacidades

- Descobrir GPUs, famílias, limites e memória recomendada [M].
- Filas, buffers de comandos e avisos de envio, conclusão e erro [C].
- Codificadores de render, render paralelo, computação, cópia, estruturas de aceleração, estado de recursos e, no Metal 4, aprendizado de máquina [inventário].
- Buffers, texturas, visões, heaps, memória compartilhada, privada e *memoryless* [C].
- Texturas sobre IOSurface, para trocar imagens entre processos [C]. É o que o Zephyr usa.
- Bibliotecas, funções, constantes de especialização, bibliotecas dinâmicas e ponteiros de função [inventário].
- Pipelines de render, computação, bloco e malha, com arquivos binários para não recompilar [inventário].
- Shaders de bloco, *imageblocks*, mistura programável e grupos de ordem [F: [Apple](https://developer.apple.com/documentation/metal/tailor-your-apps-for-apple-gpus-and-tile-based-deferred-rendering.md)].
- Comandos indiretos, montados pela CPU ou pela GPU [inventário].
- *Fences*, eventos, eventos compartilhados e barreiras [F: [sincronização](https://developer.apple.com/documentation/metal/resource-synchronization.md)].
- Raios, com tabelas de interseção e movimento [inventário].
- Mapa de taxa de rasterização, amplificação de vértices e amostras programáveis [inventário].
- Texturas esparsas e carregamento rápido de arquivos, com compressão [inventário].
- Tensores [inventário].
- Contadores, captura de quadros, registros de shader e validação [inventário].
- Apresentação com `CAMetalLayer`, `CAMetalDrawable` e `CAMetalDisplayLink` [inventário].
- Bibliotecas ao redor: MetalFX (ampliação e quadros intermediários), MetalKit (texturas, malhas e janela) e MPS (imagem, matrizes, redes e raios) [inventário].

### 6.3 O que este Mac declara

| Item | Valor |
| --- | --- |
| GPU | Apple M3 |
| Famílias | Apple7, Apple8, Apple9, Mac2, Common3, Metal3, Metal4 |
| `hasUnifiedMemory` | sim |
| `recommendedMaxWorkingSetSize` | 5726633984 |
| `maxBufferLength` | 4294967296 |
| `maxThreadgroupMemoryLength` | 32768 |
| `maxArgumentBufferSamplerCount` | 500000 |
| `supportsRaytracing` | sim |
| `supportsRaytracingFromRender` | sim |
| `supportsFunctionPointers` | sim |
| `supportsDynamicLibraries` | sim |
| `supportsRenderDynamicLibraries` | sim |
| `supports32BitMSAA` | sim |
| `supports32BitFloatFiltering` | sim |
| `supportsBCTextureCompression` | sim |
| `supportsQueryTextureLOD` | sim |
| `supportsPullModelInterpolation` | sim |
| `supportsShaderBarycentricCoordinates` | sim |
| `supportsPrimitiveMotionBlur` | sim |
| `areRasterOrderGroupsSupported` | sim |
| `areProgrammableSamplePositionsSupported` | sim |
| `isDepth24Stencil8PixelFormatSupported` | não |
| `argumentBuffersSupport` | sim |
| `readWriteTextureSupport` | 2 |
| `sparseTileSizeInBytes` | 16384 |
| `maxThreadsPerThreadgroup` | 1024 x 1024 x 1024 |

`argumentBuffersSupport` 1 é o nível 2. O único conjunto de contadores é `timestamp`. [M]

## 7. Quem faz o quê, e o que interessa ao Zephyr

| Trabalho | GLES | ANGLE | Vulkan | Metal | Driver | GPU |
| --- | --- | --- | --- | --- | --- | --- |
| Conferir erros | Obrigatório | Faz | Só com camada | Só com validação ligada | Pouco | Só endereços |
| Compilar shader | Pede em tempo de uso | Traduz para MSL | Pede antes | Pede antes | Compila | Executa |
| Sincronizar | Implícito | Traduz | App | Automático ou app | Executa | Espera |
| Guardar estado | Global | Guarda e compara | Em pipelines | Em pipelines | Converte | Lê |
| Memória | Implícita | Aloca | App | App, com ajuda | Mapeia | Acessa |
| Mostrar na tela | EGL | Entrega a superfície | Swapchain | Camada e drawable | Entrega | Não faz |

[C, salvo o que as seções anteriores já ligam a uma fonte]

**Hipóteses para o Aether.** Nenhuma está medida com o Mac livre. A [bancada sem janela](../../tasks/219-zephyr-benchmarks.md#bancada-sem-janela-26122026) testa as quatro primeiras.

| Onde se perde tempo | Por quê | O que testar | Tarefa |
| --- | --- | --- | --- |
| Criar shader no meio da animação | GLES compila quando o app pede. ANGLE traduz e o driver compila de novo | Guardar programas prontos, compilar antes | [AET-215](../../tasks/215-zephyr-hwui-shaders.md) |
| Perguntar algo à GPU | Vira ida e volta ao provedor | Responder constantes no driver do convidado, como faz o [Chromium](https://codereview.chromium.org/1067733003) | [AET-219](../../tasks/219-zephyr-benchmarks.md) |
| Subir imagens grandes | Os pixels passam por um socket | Memória compartilhada também na subida | [AET-212](../../tasks/212-zephyr-memoria-zero-copy.md) |
| Muitos comandos pequenos | Cada um é empacotado, validado e traduzido | Juntar comandos e descartar estado repetido | [AET-219](../../tasks/219-zephyr-benchmarks.md) |
| Trocar de alvo no meio do quadro | O bloco vai à RAM e volta | Contar passes por quadro na ANGLE | [AET-215](../../tasks/215-zephyr-hwui-shaders.md) |
| Copiar a imagem inteira na janela | Pode impedir compressão e gastar banda | Comparar computação com passe de render | [AET-211](../../tasks/211-zephyr-presenter-rust.md) |
| Esperar a GPU antes de entregar | A ANGLE do SDK não oferece evento compartilhado | ANGLE própria com `EGL_ANGLE_metal_shared_event_sync` | [AET-212](../../tasks/212-zephyr-memoria-zero-copy.md) |

## 8. Inventário das APIs

Gerado dos cabeçalhos instalados e de consultas à ANGLE e ao Metal, sem edição à mão. Abra cada grupo para ver os nomes.

- O cabeçalho Vulkan do NDK é o 1.3.275. O núcleo 1.4 e as extensões mais novas não estão aqui ([lista oficial](https://docs.vulkan.org/refpages/latest/refpages/source/VK_VERSION_1_4.html)).
- MPS e MPSGraph trazem os nomes das classes, sem os membros. Os membros de `MPSGraph` estão no grupo de operações.
- As funções da linguagem de shaders do Metal ficaram fora, porque esse cabeçalho não está instalado neste Mac. A referência é a [especificação da MSL](https://developer.apple.com/metal/Metal-Shading-Language-Specification.pdf).
- A lista do Vulkan mostra o que a API define. O Aether ainda não oferece Vulkan ([AET-217](../../tasks/217-zephyr-vulkan.md)).

| Grupo | Itens | Fonte |
| --- | ---: | --- |
| Vulkan: funções por versão e extensão | 677 | NDK 29, cabeçalho 1.3.275 |
| Vulkan: extensões sem função nova | 221 | NDK 29, cabeçalho 1.3.275 |
| SPIR-V: instruções que um shader Vulkan pode usar | 659 | NDK 29, SPIR-V 1.6 |
| SPIR-V: funções matemáticas GLSL.std.450 | 81 | NDK 29 |
| OpenGL ES 1.1 | 145 | NDK 29 |
| OpenGL ES 2.0 | 142 | NDK 29 |
| OpenGL ES 3.0, funções novas | 104 | NDK 29 |
| OpenGL ES 3.1, funções novas | 68 | NDK 29 |
| OpenGL ES 3.2, funções novas | 44 | NDK 29 |
| OpenGL ES 2 e 3: extensões | 274 | NDK 29 |
| OpenGL ES 1: extensões | 66 | NDK 29 |
| EGL 1.5 | 44 | NDK 29 |
| EGL: extensões | 187 | NDK 29 |
| ANGLE Metal: extensões GLES oferecidas neste Mac | 93 | consulta em execução |
| ANGLE Metal: extensões EGL oferecidas neste Mac | 41 | consulta em execução |
| ANGLE: extensões que o binário conhece e não oferece no Metal daqui | 437 | nomes dentro do binário, sem prova de suporte |
| Metal: classes e protocolos | 233 | SDK do macOS 27.0 |
| Metal: funções C | 8 | SDK do macOS 27.0 |
| Metal: enumerações | 129 | SDK do macOS 27.0 |
| MetalFX: classes e protocolos | 17 | SDK do macOS 27.0 |
| MetalFX: enumerações | 1 | SDK do macOS 27.0 |
| MetalKit: classes e protocolos | 7 | SDK do macOS 27.0 |
| MetalKit: funções C | 6 | SDK do macOS 27.0 |
| Metal Performance Shaders: classes e protocolos | 414 | SDK do macOS 27.0 |
| Metal Performance Shaders: funções C | 1 | SDK do macOS 27.0 |
| MPSGraph: operações e controle do grafo | 392 | SDK do macOS 27.0 |
| MPSGraph: classes e protocolos | 28 | SDK do macOS 27.0 |
| QuartzCore: apresentação do Metal | 6 | SDK do macOS 27.0 |

<details>
<summary><b>Vulkan: funções por versão e extensão</b> (677)</summary>

- **VK_VERSION_1_0**: `vkCreateInstance`, `vkDestroyInstance`, `vkEnumeratePhysicalDevices`, `vkGetPhysicalDeviceFeatures`, `vkGetPhysicalDeviceFormatProperties`, `vkGetPhysicalDeviceImageFormatProperties`, `vkGetPhysicalDeviceProperties`, `vkGetPhysicalDeviceQueueFamilyProperties`, `vkGetPhysicalDeviceMemoryProperties`, `vkGetInstanceProcAddr`, `vkGetDeviceProcAddr`, `vkCreateDevice`, `vkDestroyDevice`, `vkEnumerateInstanceExtensionProperties`, `vkEnumerateDeviceExtensionProperties`, `vkEnumerateInstanceLayerProperties`, `vkEnumerateDeviceLayerProperties`, `vkGetDeviceQueue`, `vkQueueSubmit`, `vkQueueWaitIdle`, `vkDeviceWaitIdle`, `vkAllocateMemory`, `vkFreeMemory`, `vkMapMemory`, `vkUnmapMemory`, `vkFlushMappedMemoryRanges`, `vkInvalidateMappedMemoryRanges`, `vkGetDeviceMemoryCommitment`, `vkBindBufferMemory`, `vkBindImageMemory`, `vkGetBufferMemoryRequirements`, `vkGetImageMemoryRequirements`, `vkGetImageSparseMemoryRequirements`, `vkGetPhysicalDeviceSparseImageFormatProperties`, `vkQueueBindSparse`, `vkCreateFence`, `vkDestroyFence`, `vkResetFences`, `vkGetFenceStatus`, `vkWaitForFences`, `vkCreateSemaphore`, `vkDestroySemaphore`, `vkCreateEvent`, `vkDestroyEvent`, `vkGetEventStatus`, `vkSetEvent`, `vkResetEvent`, `vkCreateQueryPool`, `vkDestroyQueryPool`, `vkGetQueryPoolResults`, `vkCreateBuffer`, `vkDestroyBuffer`, `vkCreateBufferView`, `vkDestroyBufferView`, `vkCreateImage`, `vkDestroyImage`, `vkGetImageSubresourceLayout`, `vkCreateImageView`, `vkDestroyImageView`, `vkCreateShaderModule`, `vkDestroyShaderModule`, `vkCreatePipelineCache`, `vkDestroyPipelineCache`, `vkGetPipelineCacheData`, `vkMergePipelineCaches`, `vkCreateGraphicsPipelines`, `vkCreateComputePipelines`, `vkDestroyPipeline`, `vkCreatePipelineLayout`, `vkDestroyPipelineLayout`, `vkCreateSampler`, `vkDestroySampler`, `vkCreateDescriptorSetLayout`, `vkDestroyDescriptorSetLayout`, `vkCreateDescriptorPool`, `vkDestroyDescriptorPool`, `vkResetDescriptorPool`, `vkAllocateDescriptorSets`, `vkFreeDescriptorSets`, `vkUpdateDescriptorSets`, `vkCreateFramebuffer`, `vkDestroyFramebuffer`, `vkCreateRenderPass`, `vkDestroyRenderPass`, `vkGetRenderAreaGranularity`, `vkCreateCommandPool`, `vkDestroyCommandPool`, `vkResetCommandPool`, `vkAllocateCommandBuffers`, `vkFreeCommandBuffers`, `vkBeginCommandBuffer`, `vkEndCommandBuffer`, `vkResetCommandBuffer`, `vkCmdBindPipeline`, `vkCmdSetViewport`, `vkCmdSetScissor`, `vkCmdSetLineWidth`, `vkCmdSetDepthBias`, `vkCmdSetBlendConstants`, `vkCmdSetDepthBounds`, `vkCmdSetStencilCompareMask`, `vkCmdSetStencilWriteMask`, `vkCmdSetStencilReference`, `vkCmdBindDescriptorSets`, `vkCmdBindIndexBuffer`, `vkCmdBindVertexBuffers`, `vkCmdDraw`, `vkCmdDrawIndexed`, `vkCmdDrawIndirect`, `vkCmdDrawIndexedIndirect`, `vkCmdDispatch`, `vkCmdDispatchIndirect`, `vkCmdCopyBuffer`, `vkCmdCopyImage`, `vkCmdBlitImage`, `vkCmdCopyBufferToImage`, `vkCmdCopyImageToBuffer`, `vkCmdUpdateBuffer`, `vkCmdFillBuffer`, `vkCmdClearColorImage`, `vkCmdClearDepthStencilImage`, `vkCmdClearAttachments`, `vkCmdResolveImage`, `vkCmdSetEvent`, `vkCmdResetEvent`, `vkCmdWaitEvents`, `vkCmdPipelineBarrier`, `vkCmdBeginQuery`, `vkCmdEndQuery`, `vkCmdResetQueryPool`, `vkCmdWriteTimestamp`, `vkCmdCopyQueryPoolResults`, `vkCmdPushConstants`, `vkCmdBeginRenderPass`, `vkCmdNextSubpass`, `vkCmdEndRenderPass`, `vkCmdExecuteCommands`
- **VK_VERSION_1_1**: `vkEnumerateInstanceVersion`, `vkBindBufferMemory2`, `vkBindImageMemory2`, `vkGetDeviceGroupPeerMemoryFeatures`, `vkCmdSetDeviceMask`, `vkCmdDispatchBase`, `vkEnumeratePhysicalDeviceGroups`, `vkGetImageMemoryRequirements2`, `vkGetBufferMemoryRequirements2`, `vkGetImageSparseMemoryRequirements2`, `vkGetPhysicalDeviceFeatures2`, `vkGetPhysicalDeviceProperties2`, `vkGetPhysicalDeviceFormatProperties2`, `vkGetPhysicalDeviceImageFormatProperties2`, `vkGetPhysicalDeviceQueueFamilyProperties2`, `vkGetPhysicalDeviceMemoryProperties2`, `vkGetPhysicalDeviceSparseImageFormatProperties2`, `vkTrimCommandPool`, `vkGetDeviceQueue2`, `vkCreateSamplerYcbcrConversion`, `vkDestroySamplerYcbcrConversion`, `vkCreateDescriptorUpdateTemplate`, `vkDestroyDescriptorUpdateTemplate`, `vkUpdateDescriptorSetWithTemplate`, `vkGetPhysicalDeviceExternalBufferProperties`, `vkGetPhysicalDeviceExternalFenceProperties`, `vkGetPhysicalDeviceExternalSemaphoreProperties`, `vkGetDescriptorSetLayoutSupport`
- **VK_VERSION_1_2**: `vkCmdDrawIndirectCount`, `vkCmdDrawIndexedIndirectCount`, `vkCreateRenderPass2`, `vkCmdBeginRenderPass2`, `vkCmdNextSubpass2`, `vkCmdEndRenderPass2`, `vkResetQueryPool`, `vkGetSemaphoreCounterValue`, `vkWaitSemaphores`, `vkSignalSemaphore`, `vkGetBufferDeviceAddress`, `vkGetBufferOpaqueCaptureAddress`, `vkGetDeviceMemoryOpaqueCaptureAddress`
- **VK_VERSION_1_3**: `vkGetPhysicalDeviceToolProperties`, `vkCreatePrivateDataSlot`, `vkDestroyPrivateDataSlot`, `vkSetPrivateData`, `vkGetPrivateData`, `vkCmdSetEvent2`, `vkCmdResetEvent2`, `vkCmdWaitEvents2`, `vkCmdPipelineBarrier2`, `vkCmdWriteTimestamp2`, `vkQueueSubmit2`, `vkCmdCopyBuffer2`, `vkCmdCopyImage2`, `vkCmdCopyBufferToImage2`, `vkCmdCopyImageToBuffer2`, `vkCmdBlitImage2`, `vkCmdResolveImage2`, `vkCmdBeginRendering`, `vkCmdEndRendering`, `vkCmdSetCullMode`, `vkCmdSetFrontFace`, `vkCmdSetPrimitiveTopology`, `vkCmdSetViewportWithCount`, `vkCmdSetScissorWithCount`, `vkCmdBindVertexBuffers2`, `vkCmdSetDepthTestEnable`, `vkCmdSetDepthWriteEnable`, `vkCmdSetDepthCompareOp`, `vkCmdSetDepthBoundsTestEnable`, `vkCmdSetStencilTestEnable`, `vkCmdSetStencilOp`, `vkCmdSetRasterizerDiscardEnable`, `vkCmdSetDepthBiasEnable`, `vkCmdSetPrimitiveRestartEnable`, `vkGetDeviceBufferMemoryRequirements`, `vkGetDeviceImageMemoryRequirements`, `vkGetDeviceImageSparseMemoryRequirements`
- **VK_KHR_surface**: `vkDestroySurfaceKHR`, `vkGetPhysicalDeviceSurfaceSupportKHR`, `vkGetPhysicalDeviceSurfaceCapabilitiesKHR`, `vkGetPhysicalDeviceSurfaceFormatsKHR`, `vkGetPhysicalDeviceSurfacePresentModesKHR`
- **VK_KHR_swapchain**: `vkCreateSwapchainKHR`, `vkDestroySwapchainKHR`, `vkGetSwapchainImagesKHR`, `vkAcquireNextImageKHR`, `vkQueuePresentKHR`, `vkGetDeviceGroupPresentCapabilitiesKHR`, `vkGetDeviceGroupSurfacePresentModesKHR`, `vkGetPhysicalDevicePresentRectanglesKHR`, `vkAcquireNextImage2KHR`
- **VK_KHR_display**: `vkGetPhysicalDeviceDisplayPropertiesKHR`, `vkGetPhysicalDeviceDisplayPlanePropertiesKHR`, `vkGetDisplayPlaneSupportedDisplaysKHR`, `vkGetDisplayModePropertiesKHR`, `vkCreateDisplayModeKHR`, `vkGetDisplayPlaneCapabilitiesKHR`, `vkCreateDisplayPlaneSurfaceKHR`
- **VK_KHR_display_swapchain**: `vkCreateSharedSwapchainsKHR`
- **VK_KHR_video_queue**: `vkGetPhysicalDeviceVideoCapabilitiesKHR`, `vkGetPhysicalDeviceVideoFormatPropertiesKHR`, `vkCreateVideoSessionKHR`, `vkDestroyVideoSessionKHR`, `vkGetVideoSessionMemoryRequirementsKHR`, `vkBindVideoSessionMemoryKHR`, `vkCreateVideoSessionParametersKHR`, `vkUpdateVideoSessionParametersKHR`, `vkDestroyVideoSessionParametersKHR`, `vkCmdBeginVideoCodingKHR`, `vkCmdEndVideoCodingKHR`, `vkCmdControlVideoCodingKHR`
- **VK_KHR_video_decode_queue**: `vkCmdDecodeVideoKHR`
- **VK_KHR_dynamic_rendering**: `vkCmdBeginRenderingKHR`, `vkCmdEndRenderingKHR`
- **VK_KHR_get_physical_device_properties2**: `vkGetPhysicalDeviceFeatures2KHR`, `vkGetPhysicalDeviceProperties2KHR`, `vkGetPhysicalDeviceFormatProperties2KHR`, `vkGetPhysicalDeviceImageFormatProperties2KHR`, `vkGetPhysicalDeviceQueueFamilyProperties2KHR`, `vkGetPhysicalDeviceMemoryProperties2KHR`, `vkGetPhysicalDeviceSparseImageFormatProperties2KHR`
- **VK_KHR_device_group**: `vkGetDeviceGroupPeerMemoryFeaturesKHR`, `vkCmdSetDeviceMaskKHR`, `vkCmdDispatchBaseKHR`
- **VK_KHR_maintenance1**: `vkTrimCommandPoolKHR`
- **VK_KHR_device_group_creation**: `vkEnumeratePhysicalDeviceGroupsKHR`
- **VK_KHR_external_memory_capabilities**: `vkGetPhysicalDeviceExternalBufferPropertiesKHR`
- **VK_KHR_external_memory_fd**: `vkGetMemoryFdKHR`, `vkGetMemoryFdPropertiesKHR`
- **VK_KHR_external_semaphore_capabilities**: `vkGetPhysicalDeviceExternalSemaphorePropertiesKHR`
- **VK_KHR_external_semaphore_fd**: `vkImportSemaphoreFdKHR`, `vkGetSemaphoreFdKHR`
- **VK_KHR_push_descriptor**: `vkCmdPushDescriptorSetKHR`, `vkCmdPushDescriptorSetWithTemplateKHR`
- **VK_KHR_DESCRIPTOR_UPDATE_TEMPLATE_SPEC_VERSION**: `vkCreateDescriptorUpdateTemplateKHR`, `vkDestroyDescriptorUpdateTemplateKHR`, `vkUpdateDescriptorSetWithTemplateKHR`
- **VK_KHR_create_renderpass2**: `vkCreateRenderPass2KHR`, `vkCmdBeginRenderPass2KHR`, `vkCmdNextSubpass2KHR`, `vkCmdEndRenderPass2KHR`
- **VK_KHR_shared_presentable_image**: `vkGetSwapchainStatusKHR`
- **VK_KHR_external_fence_capabilities**: `vkGetPhysicalDeviceExternalFencePropertiesKHR`
- **VK_KHR_external_fence_fd**: `vkImportFenceFdKHR`, `vkGetFenceFdKHR`
- **VK_KHR_performance_query**: `vkEnumeratePhysicalDeviceQueueFamilyPerformanceQueryCountersKHR`, `vkGetPhysicalDeviceQueueFamilyPerformanceQueryPassesKHR`, `vkAcquireProfilingLockKHR`, `vkReleaseProfilingLockKHR`
- **VK_KHR_get_surface_capabilities2**: `vkGetPhysicalDeviceSurfaceCapabilities2KHR`, `vkGetPhysicalDeviceSurfaceFormats2KHR`
- **VK_KHR_get_display_properties2**: `vkGetPhysicalDeviceDisplayProperties2KHR`, `vkGetPhysicalDeviceDisplayPlaneProperties2KHR`, `vkGetDisplayModeProperties2KHR`, `vkGetDisplayPlaneCapabilities2KHR`
- **VK_KHR_get_memory_requirements2**: `vkGetImageMemoryRequirements2KHR`, `vkGetBufferMemoryRequirements2KHR`, `vkGetImageSparseMemoryRequirements2KHR`
- **VK_KHR_sampler_ycbcr_conversion**: `vkCreateSamplerYcbcrConversionKHR`, `vkDestroySamplerYcbcrConversionKHR`
- **VK_KHR_bind_memory2**: `vkBindBufferMemory2KHR`, `vkBindImageMemory2KHR`
- **VK_KHR_maintenance3**: `vkGetDescriptorSetLayoutSupportKHR`
- **VK_KHR_draw_indirect_count**: `vkCmdDrawIndirectCountKHR`, `vkCmdDrawIndexedIndirectCountKHR`
- **VK_KHR_timeline_semaphore**: `vkGetSemaphoreCounterValueKHR`, `vkWaitSemaphoresKHR`, `vkSignalSemaphoreKHR`
- **VK_KHR_fragment_shading_rate**: `vkGetPhysicalDeviceFragmentShadingRatesKHR`, `vkCmdSetFragmentShadingRateKHR`
- **VK_KHR_present_wait**: `vkWaitForPresentKHR`
- **VK_KHR_buffer_device_address**: `vkGetBufferDeviceAddressKHR`, `vkGetBufferOpaqueCaptureAddressKHR`, `vkGetDeviceMemoryOpaqueCaptureAddressKHR`
- **VK_KHR_deferred_host_operations**: `vkCreateDeferredOperationKHR`, `vkDestroyDeferredOperationKHR`, `vkGetDeferredOperationMaxConcurrencyKHR`, `vkGetDeferredOperationResultKHR`, `vkDeferredOperationJoinKHR`
- **VK_KHR_pipeline_executable_properties**: `vkGetPipelineExecutablePropertiesKHR`, `vkGetPipelineExecutableStatisticsKHR`, `vkGetPipelineExecutableInternalRepresentationsKHR`
- **VK_KHR_map_memory2**: `vkMapMemory2KHR`, `vkUnmapMemory2KHR`
- **VK_KHR_video_encode_queue**: `vkGetPhysicalDeviceVideoEncodeQualityLevelPropertiesKHR`, `vkGetEncodedVideoSessionParametersKHR`, `vkCmdEncodeVideoKHR`
- **VK_KHR_synchronization2**: `vkCmdSetEvent2KHR`, `vkCmdResetEvent2KHR`, `vkCmdWaitEvents2KHR`, `vkCmdPipelineBarrier2KHR`, `vkCmdWriteTimestamp2KHR`, `vkQueueSubmit2KHR`, `vkCmdWriteBufferMarker2AMD`, `vkGetQueueCheckpointData2NV`
- **VK_KHR_copy_commands2**: `vkCmdCopyBuffer2KHR`, `vkCmdCopyImage2KHR`, `vkCmdCopyBufferToImage2KHR`, `vkCmdCopyImageToBuffer2KHR`, `vkCmdBlitImage2KHR`, `vkCmdResolveImage2KHR`
- **VK_KHR_ray_tracing_maintenance1**: `vkCmdTraceRaysIndirect2KHR`
- **VK_KHR_maintenance4**: `vkGetDeviceBufferMemoryRequirementsKHR`, `vkGetDeviceImageMemoryRequirementsKHR`, `vkGetDeviceImageSparseMemoryRequirementsKHR`
- **VK_KHR_maintenance5**: `vkCmdBindIndexBuffer2KHR`, `vkGetRenderingAreaGranularityKHR`, `vkGetDeviceImageSubresourceLayoutKHR`, `vkGetImageSubresourceLayout2KHR`
- **VK_KHR_cooperative_matrix**: `vkGetPhysicalDeviceCooperativeMatrixPropertiesKHR`
- **VK_KHR_calibrated_timestamps**: `vkGetPhysicalDeviceCalibrateableTimeDomainsKHR`, `vkGetCalibratedTimestampsKHR`
- **VK_KHR_maintenance6**: `vkCmdBindDescriptorSets2KHR`, `vkCmdPushConstants2KHR`, `vkCmdPushDescriptorSet2KHR`, `vkCmdPushDescriptorSetWithTemplate2KHR`, `vkCmdSetDescriptorBufferOffsets2EXT`, `vkCmdBindDescriptorBufferEmbeddedSamplers2EXT`
- **VK_EXT_debug_report**: `vkCreateDebugReportCallbackEXT`, `vkDestroyDebugReportCallbackEXT`, `vkDebugReportMessageEXT`
- **VK_EXT_debug_marker**: `vkDebugMarkerSetObjectTagEXT`, `vkDebugMarkerSetObjectNameEXT`, `vkCmdDebugMarkerBeginEXT`, `vkCmdDebugMarkerEndEXT`, `vkCmdDebugMarkerInsertEXT`
- **VK_EXT_transform_feedback**: `vkCmdBindTransformFeedbackBuffersEXT`, `vkCmdBeginTransformFeedbackEXT`, `vkCmdEndTransformFeedbackEXT`, `vkCmdBeginQueryIndexedEXT`, `vkCmdEndQueryIndexedEXT`, `vkCmdDrawIndirectByteCountEXT`
- **VK_NVX_BINARY_IMPORT_SPEC_VERSION**: `vkCreateCuModuleNVX`, `vkCreateCuFunctionNVX`, `vkDestroyCuModuleNVX`, `vkDestroyCuFunctionNVX`, `vkCmdCuLaunchKernelNVX`
- **VK_NVX_image_view_handle**: `vkGetImageViewHandleNVX`, `vkGetImageViewAddressNVX`
- **VK_AMD_draw_indirect_count**: `vkCmdDrawIndirectCountAMD`, `vkCmdDrawIndexedIndirectCountAMD`
- **VK_AMD_shader_info**: `vkGetShaderInfoAMD`
- **VK_NV_external_memory_capabilities**: `vkGetPhysicalDeviceExternalImageFormatPropertiesNV`
- **VK_EXT_conditional_rendering**: `vkCmdBeginConditionalRenderingEXT`, `vkCmdEndConditionalRenderingEXT`
- **VK_NV_clip_space_w_scaling**: `vkCmdSetViewportWScalingNV`
- **VK_EXT_direct_mode_display**: `vkReleaseDisplayEXT`
- **VK_EXT_display_surface_counter**: `vkGetPhysicalDeviceSurfaceCapabilities2EXT`
- **VK_EXT_display_control**: `vkDisplayPowerControlEXT`, `vkRegisterDeviceEventEXT`, `vkRegisterDisplayEventEXT`, `vkGetSwapchainCounterEXT`
- **VK_GOOGLE_display_timing**: `vkGetRefreshCycleDurationGOOGLE`, `vkGetPastPresentationTimingGOOGLE`
- **VK_EXT_discard_rectangles**: `vkCmdSetDiscardRectangleEXT`, `vkCmdSetDiscardRectangleEnableEXT`, `vkCmdSetDiscardRectangleModeEXT`
- **VK_EXT_hdr_metadata**: `vkSetHdrMetadataEXT`
- **VK_EXT_debug_utils**: `vkSetDebugUtilsObjectNameEXT`, `vkSetDebugUtilsObjectTagEXT`, `vkQueueBeginDebugUtilsLabelEXT`, `vkQueueEndDebugUtilsLabelEXT`, `vkQueueInsertDebugUtilsLabelEXT`, `vkCmdBeginDebugUtilsLabelEXT`, `vkCmdEndDebugUtilsLabelEXT`, `vkCmdInsertDebugUtilsLabelEXT`, `vkCreateDebugUtilsMessengerEXT`, `vkDestroyDebugUtilsMessengerEXT`, `vkSubmitDebugUtilsMessageEXT`
- **VK_EXT_sample_locations**: `vkCmdSetSampleLocationsEXT`, `vkGetPhysicalDeviceMultisamplePropertiesEXT`
- **VK_EXT_image_drm_format_modifier**: `vkGetImageDrmFormatModifierPropertiesEXT`
- **VK_EXT_VALIDATION_CACHE_SPEC_VERSION**: `vkCreateValidationCacheEXT`, `vkDestroyValidationCacheEXT`, `vkMergeValidationCachesEXT`, `vkGetValidationCacheDataEXT`
- **VK_NV_shading_rate_image**: `vkCmdBindShadingRateImageNV`, `vkCmdSetViewportShadingRatePaletteNV`, `vkCmdSetCoarseSampleOrderNV`
- **VK_NV_ray_tracing**: `vkCreateAccelerationStructureNV`, `vkDestroyAccelerationStructureNV`, `vkGetAccelerationStructureMemoryRequirementsNV`, `vkBindAccelerationStructureMemoryNV`, `vkCmdBuildAccelerationStructureNV`, `vkCmdCopyAccelerationStructureNV`, `vkCmdTraceRaysNV`, `vkCreateRayTracingPipelinesNV`, `vkGetRayTracingShaderGroupHandlesKHR`, `vkGetRayTracingShaderGroupHandlesNV`, `vkGetAccelerationStructureHandleNV`, `vkCmdWriteAccelerationStructuresPropertiesNV`, `vkCompileDeferredNV`
- **VK_EXT_external_memory_host**: `vkGetMemoryHostPointerPropertiesEXT`
- **VK_AMD_buffer_marker**: `vkCmdWriteBufferMarkerAMD`
- **VK_EXT_calibrated_timestamps**: `vkGetPhysicalDeviceCalibrateableTimeDomainsEXT`, `vkGetCalibratedTimestampsEXT`
- **VK_NV_mesh_shader**: `vkCmdDrawMeshTasksNV`, `vkCmdDrawMeshTasksIndirectNV`, `vkCmdDrawMeshTasksIndirectCountNV`
- **VK_NV_scissor_exclusive**: `vkCmdSetExclusiveScissorEnableNV`, `vkCmdSetExclusiveScissorNV`
- **VK_NV_device_diagnostic_checkpoints**: `vkCmdSetCheckpointNV`, `vkGetQueueCheckpointDataNV`
- **VK_INTEL_performance_query**: `vkInitializePerformanceApiINTEL`, `vkUninitializePerformanceApiINTEL`, `vkCmdSetPerformanceMarkerINTEL`, `vkCmdSetPerformanceStreamMarkerINTEL`, `vkCmdSetPerformanceOverrideINTEL`, `vkAcquirePerformanceConfigurationINTEL`, `vkReleasePerformanceConfigurationINTEL`, `vkQueueSetPerformanceConfigurationINTEL`, `vkGetPerformanceParameterINTEL`
- **VK_AMD_display_native_hdr**: `vkSetLocalDimmingAMD`
- **VK_EXT_buffer_device_address**: `vkGetBufferDeviceAddressEXT`
- **VK_EXT_tooling_info**: `vkGetPhysicalDeviceToolPropertiesEXT`
- **VK_NV_cooperative_matrix**: `vkGetPhysicalDeviceCooperativeMatrixPropertiesNV`
- **VK_NV_coverage_reduction_mode**: `vkGetPhysicalDeviceSupportedFramebufferMixedSamplesCombinationsNV`
- **VK_EXT_headless_surface**: `vkCreateHeadlessSurfaceEXT`
- **VK_EXT_line_rasterization**: `vkCmdSetLineStippleEXT`
- **VK_EXT_host_query_reset**: `vkResetQueryPoolEXT`
- **VK_EXT_extended_dynamic_state**: `vkCmdSetCullModeEXT`, `vkCmdSetFrontFaceEXT`, `vkCmdSetPrimitiveTopologyEXT`, `vkCmdSetViewportWithCountEXT`, `vkCmdSetScissorWithCountEXT`, `vkCmdBindVertexBuffers2EXT`, `vkCmdSetDepthTestEnableEXT`, `vkCmdSetDepthWriteEnableEXT`, `vkCmdSetDepthCompareOpEXT`, `vkCmdSetDepthBoundsTestEnableEXT`, `vkCmdSetStencilTestEnableEXT`, `vkCmdSetStencilOpEXT`
- **VK_EXT_host_image_copy**: `vkCopyMemoryToImageEXT`, `vkCopyImageToMemoryEXT`, `vkCopyImageToImageEXT`, `vkTransitionImageLayoutEXT`, `vkGetImageSubresourceLayout2EXT`
- **VK_EXT_swapchain_maintenance1**: `vkReleaseSwapchainImagesEXT`
- **VK_NV_device_generated_commands**: `vkGetGeneratedCommandsMemoryRequirementsNV`, `vkCmdPreprocessGeneratedCommandsNV`, `vkCmdExecuteGeneratedCommandsNV`, `vkCmdBindPipelineShaderGroupNV`, `vkCreateIndirectCommandsLayoutNV`, `vkDestroyIndirectCommandsLayoutNV`
- **VK_EXT_depth_bias_control**: `vkCmdSetDepthBias2EXT`
- **VK_EXT_acquire_drm_display**: `vkAcquireDrmDisplayEXT`, `vkGetDrmDisplayEXT`
- **VK_EXT_private_data**: `vkCreatePrivateDataSlotEXT`, `vkDestroyPrivateDataSlotEXT`, `vkSetPrivateDataEXT`, `vkGetPrivateDataEXT`
- **VK_NV_cuda_kernel_launch**: `vkCreateCudaModuleNV`, `vkGetCudaModuleCacheNV`, `vkCreateCudaFunctionNV`, `vkDestroyCudaModuleNV`, `vkDestroyCudaFunctionNV`, `vkCmdCudaLaunchKernelNV`
- **VK_EXT_DESCRIPTOR_BUFFER_SPEC_VERSION**: `vkGetDescriptorSetLayoutSizeEXT`, `vkGetDescriptorSetLayoutBindingOffsetEXT`, `vkGetDescriptorEXT`, `vkCmdBindDescriptorBuffersEXT`, `vkCmdSetDescriptorBufferOffsetsEXT`, `vkCmdBindDescriptorBufferEmbeddedSamplersEXT`, `vkGetBufferOpaqueCaptureDescriptorDataEXT`, `vkGetImageOpaqueCaptureDescriptorDataEXT`, `vkGetImageViewOpaqueCaptureDescriptorDataEXT`, `vkGetSamplerOpaqueCaptureDescriptorDataEXT`, `vkGetAccelerationStructureOpaqueCaptureDescriptorDataEXT`
- **VK_NV_fragment_shading_rate_enums**: `vkCmdSetFragmentShadingRateEnumNV`
- **VK_EXT_device_fault**: `vkGetDeviceFaultInfoEXT`
- **VK_EXT_vertex_input_dynamic_state**: `vkCmdSetVertexInputEXT`
- **VK_HUAWEI_subpass_shading**: `vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI`, `vkCmdSubpassShadingHUAWEI`
- **VK_HUAWEI_invocation_mask**: `vkCmdBindInvocationMaskHUAWEI`
- **VK_NV_EXTERNAL_MEMORY_RDMA_SPEC_VERSION**: `vkGetMemoryRemoteAddressNV`
- **VK_EXT_pipeline_properties**: `vkGetPipelinePropertiesEXT`
- **VK_EXT_extended_dynamic_state2**: `vkCmdSetPatchControlPointsEXT`, `vkCmdSetRasterizerDiscardEnableEXT`, `vkCmdSetDepthBiasEnableEXT`, `vkCmdSetLogicOpEXT`, `vkCmdSetPrimitiveRestartEnableEXT`
- **VK_EXT_color_write_enable**: `vkCmdSetColorWriteEnableEXT`
- **VK_EXT_multi_draw**: `vkCmdDrawMultiEXT`, `vkCmdDrawMultiIndexedEXT`
- **VK_EXT_opacity_micromap**: `vkCreateMicromapEXT`, `vkDestroyMicromapEXT`, `vkCmdBuildMicromapsEXT`, `vkBuildMicromapsEXT`, `vkCopyMicromapEXT`, `vkCopyMicromapToMemoryEXT`, `vkCopyMemoryToMicromapEXT`, `vkWriteMicromapsPropertiesEXT`, `vkCmdCopyMicromapEXT`, `vkCmdCopyMicromapToMemoryEXT`, `vkCmdCopyMemoryToMicromapEXT`, `vkCmdWriteMicromapsPropertiesEXT`, `vkGetDeviceMicromapCompatibilityEXT`, `vkGetMicromapBuildSizesEXT`
- **VK_HUAWEI_cluster_culling_shader**: `vkCmdDrawClusterHUAWEI`, `vkCmdDrawClusterIndirectHUAWEI`
- **VK_EXT_pageable_device_local_memory**: `vkSetDeviceMemoryPriorityEXT`
- **VK_VALVE_descriptor_set_host_mapping**: `vkGetDescriptorSetLayoutHostMappingInfoVALVE`, `vkGetDescriptorSetHostMappingVALVE`
- **VK_NV_copy_memory_indirect**: `vkCmdCopyMemoryIndirectNV`, `vkCmdCopyMemoryToImageIndirectNV`
- **VK_NV_memory_decompression**: `vkCmdDecompressMemoryNV`, `vkCmdDecompressMemoryIndirectCountNV`
- **VK_NV_device_generated_commands_compute**: `vkGetPipelineIndirectMemoryRequirementsNV`, `vkCmdUpdatePipelineIndirectBufferNV`, `vkGetPipelineIndirectDeviceAddressNV`
- **VK_EXT_extended_dynamic_state3**: `vkCmdSetTessellationDomainOriginEXT`, `vkCmdSetDepthClampEnableEXT`, `vkCmdSetPolygonModeEXT`, `vkCmdSetRasterizationSamplesEXT`, `vkCmdSetSampleMaskEXT`, `vkCmdSetAlphaToCoverageEnableEXT`, `vkCmdSetAlphaToOneEnableEXT`, `vkCmdSetLogicOpEnableEXT`, `vkCmdSetColorBlendEnableEXT`, `vkCmdSetColorBlendEquationEXT`, `vkCmdSetColorWriteMaskEXT`, `vkCmdSetRasterizationStreamEXT`, `vkCmdSetConservativeRasterizationModeEXT`, `vkCmdSetExtraPrimitiveOverestimationSizeEXT`, `vkCmdSetDepthClipEnableEXT`, `vkCmdSetSampleLocationsEnableEXT`, `vkCmdSetColorBlendAdvancedEXT`, `vkCmdSetProvokingVertexModeEXT`, `vkCmdSetLineRasterizationModeEXT`, `vkCmdSetLineStippleEnableEXT`, `vkCmdSetDepthClipNegativeOneToOneEXT`, `vkCmdSetViewportWScalingEnableNV`, `vkCmdSetViewportSwizzleNV`, `vkCmdSetCoverageToColorEnableNV`, `vkCmdSetCoverageToColorLocationNV`, `vkCmdSetCoverageModulationModeNV`, `vkCmdSetCoverageModulationTableEnableNV`, `vkCmdSetCoverageModulationTableNV`, `vkCmdSetShadingRateImageEnableNV`, `vkCmdSetRepresentativeFragmentTestEnableNV`, `vkCmdSetCoverageReductionModeNV`
- **VK_EXT_SHADER_MODULE_IDENTIFIER_SPEC_VERSION**: `vkGetShaderModuleIdentifierEXT`, `vkGetShaderModuleCreateInfoIdentifierEXT`
- **VK_NV_optical_flow**: `vkGetPhysicalDeviceOpticalFlowImageFormatsNV`, `vkCreateOpticalFlowSessionNV`, `vkDestroyOpticalFlowSessionNV`, `vkBindOpticalFlowSessionImageNV`, `vkCmdOpticalFlowExecuteNV`
- **VK_EXT_SHADER_OBJECT_SPEC_VERSION**: `vkCreateShadersEXT`, `vkDestroyShaderEXT`, `vkGetShaderBinaryDataEXT`, `vkCmdBindShadersEXT`
- **VK_QCOM_tile_properties**: `vkGetFramebufferTilePropertiesQCOM`, `vkGetDynamicRenderingTilePropertiesQCOM`
- **VK_NV_low_latency2**: `vkSetLatencySleepModeNV`, `vkLatencySleepNV`, `vkSetLatencyMarkerNV`, `vkGetLatencyTimingsNV`, `vkQueueNotifyOutOfBandNV`
- **VK_EXT_attachment_feedback_loop_dynamic_state**: `vkCmdSetAttachmentFeedbackLoopEnableEXT`
- **VK_KHR_acceleration_structure**: `vkCreateAccelerationStructureKHR`, `vkDestroyAccelerationStructureKHR`, `vkCmdBuildAccelerationStructuresKHR`, `vkCmdBuildAccelerationStructuresIndirectKHR`, `vkBuildAccelerationStructuresKHR`, `vkCopyAccelerationStructureKHR`, `vkCopyAccelerationStructureToMemoryKHR`, `vkCopyMemoryToAccelerationStructureKHR`, `vkWriteAccelerationStructuresPropertiesKHR`, `vkCmdCopyAccelerationStructureKHR`, `vkCmdCopyAccelerationStructureToMemoryKHR`, `vkCmdCopyMemoryToAccelerationStructureKHR`, `vkGetAccelerationStructureDeviceAddressKHR`, `vkCmdWriteAccelerationStructuresPropertiesKHR`, `vkGetDeviceAccelerationStructureCompatibilityKHR`, `vkGetAccelerationStructureBuildSizesKHR`
- **VK_KHR_ray_tracing_pipeline**: `vkCmdTraceRaysKHR`, `vkCreateRayTracingPipelinesKHR`, `vkGetRayTracingCaptureReplayShaderGroupHandlesKHR`, `vkCmdTraceRaysIndirectKHR`, `vkGetRayTracingShaderGroupStackSizeKHR`, `vkCmdSetRayTracingPipelineStackSizeKHR`
- **VK_EXT_mesh_shader**: `vkCmdDrawMeshTasksEXT`, `vkCmdDrawMeshTasksIndirectEXT`, `vkCmdDrawMeshTasksIndirectCountEXT`
- **VK_KHR_android_surface**: `vkCreateAndroidSurfaceKHR`
- **VK_ANDROID_external_memory_android_hardware_buffer**: `vkGetAndroidHardwareBufferPropertiesANDROID`, `vkGetMemoryAndroidHardwareBufferANDROID`
- **VK_AMDX_shader_enqueue**: `vkCreateExecutionGraphPipelinesAMDX`, `vkGetExecutionGraphPipelineScratchSizeAMDX`, `vkGetExecutionGraphPipelineNodeIndexAMDX`, `vkCmdInitializeGraphScratchMemoryAMDX`, `vkCmdDispatchGraphAMDX`, `vkCmdDispatchGraphIndirectAMDX`, `vkCmdDispatchGraphIndirectCountAMDX`
- **VK_EXT_directfb_surface**: `vkCreateDirectFBSurfaceEXT`, `vkGetPhysicalDeviceDirectFBPresentationSupportEXT`
- **VK_FUCHSIA_imagepipe_surface**: `vkCreateImagePipeSurfaceFUCHSIA`
- **VK_FUCHSIA_external_memory**: `vkGetMemoryZirconHandleFUCHSIA`, `vkGetMemoryZirconHandlePropertiesFUCHSIA`
- **VK_FUCHSIA_external_semaphore**: `vkImportSemaphoreZirconHandleFUCHSIA`, `vkGetSemaphoreZirconHandleFUCHSIA`
- **VK_FUCHSIA_buffer_collection**: `vkCreateBufferCollectionFUCHSIA`, `vkSetBufferCollectionImageConstraintsFUCHSIA`, `vkSetBufferCollectionBufferConstraintsFUCHSIA`, `vkDestroyBufferCollectionFUCHSIA`, `vkGetBufferCollectionPropertiesFUCHSIA`
- **VK_GGP_stream_descriptor_surface**: `vkCreateStreamDescriptorSurfaceGGP`
- **VK_MVK_ios_surface**: `vkCreateIOSSurfaceMVK`
- **VK_MVK_macos_surface**: `vkCreateMacOSSurfaceMVK`
- **VK_EXT_METAL_SURFACE_SPEC_VERSION**: `vkCreateMetalSurfaceEXT`
- **VK_EXT_METAL_OBJECTS_SPEC_VERSION**: `vkExportMetalObjectsEXT`
- **VK_QNX_screen_surface**: `vkCreateScreenSurfaceQNX`, `vkGetPhysicalDeviceScreenPresentationSupportQNX`
- **VK_QNX_external_memory_screen_buffer**: `vkGetScreenBufferPropertiesQNX`
- **VK_NN_vi_surface**: `vkCreateViSurfaceNN`
- **VK_KHR_wayland_surface**: `vkCreateWaylandSurfaceKHR`, `vkGetPhysicalDeviceWaylandPresentationSupportKHR`
- **VK_KHR_win32_surface**: `vkCreateWin32SurfaceKHR`, `vkGetPhysicalDeviceWin32PresentationSupportKHR`
- **VK_KHR_external_memory_win32**: `vkGetMemoryWin32HandleKHR`, `vkGetMemoryWin32HandlePropertiesKHR`
- **VK_KHR_external_semaphore_win32**: `vkImportSemaphoreWin32HandleKHR`, `vkGetSemaphoreWin32HandleKHR`
- **VK_KHR_external_fence_win32**: `vkImportFenceWin32HandleKHR`, `vkGetFenceWin32HandleKHR`
- **VK_NV_external_memory_win32**: `vkGetMemoryWin32HandleNV`
- **VK_EXT_full_screen_exclusive**: `vkGetPhysicalDeviceSurfacePresentModes2EXT`, `vkAcquireFullScreenExclusiveModeEXT`, `vkReleaseFullScreenExclusiveModeEXT`, `vkGetDeviceGroupSurfacePresentModes2EXT`
- **VK_NV_acquire_winrt_display**: `vkAcquireWinrtDisplayNV`, `vkGetWinrtDisplayNV`
- **VK_KHR_xcb_surface**: `vkCreateXcbSurfaceKHR`, `vkGetPhysicalDeviceXcbPresentationSupportKHR`
- **VK_KHR_xlib_surface**: `vkCreateXlibSurfaceKHR`, `vkGetPhysicalDeviceXlibPresentationSupportKHR`
- **VK_EXT_acquire_xlib_display**: `vkAcquireXlibDisplayEXT`, `vkGetRandROutputDisplayEXT`

</details>

<details>
<summary><b>Vulkan: extensões sem função nova</b> (221)</summary>

`VK_KHR_sampler_mirror_clamp_to_edge`, `VK_KHR_video_encode_h264`, `VK_KHR_video_encode_h265`, `VK_KHR_video_decode_h264`, `VK_KHR_multiview`, `VK_KHR_shader_draw_parameters`, `VK_KHR_external_memory`, `VK_KHR_external_semaphore`, `VK_KHR_shader_float16_int8`, `VK_KHR_16bit_storage`, `VK_KHR_incremental_present`, `VK_KHR_descriptor_update_template`, `VK_KHR_imageless_framebuffer`, `VK_KHR_external_fence`, `VK_KHR_maintenance2`, `VK_KHR_variable_pointers`, `VK_KHR_dedicated_allocation`, `VK_KHR_storage_buffer_storage_class`, `VK_KHR_relaxed_block_layout`, `VK_KHR_image_format_list`, `VK_KHR_shader_subgroup_extended_types`, `VK_KHR_8bit_storage`, `VK_KHR_shader_atomic_int64`, `VK_KHR_shader_clock`, `VK_KHR_video_decode_h265`, `VK_KHR_global_priority`, `VK_KHR_GLOBAL_PRIORITY_SPEC_VERSION`, `VK_KHR_driver_properties`, `VK_KHR_shader_float_controls`, `VK_KHR_depth_stencil_resolve`, `VK_KHR_swapchain_mutable_format`, `VK_KHR_vulkan_memory_model`, `VK_KHR_shader_terminate_invocation`, `VK_KHR_spirv_1_4`, `VK_KHR_surface_protected_capabilities`, `VK_KHR_separate_depth_stencil_layouts`, `VK_KHR_uniform_buffer_standard_layout`, `VK_KHR_shader_integer_dot_product`, `VK_KHR_pipeline_library`, `VK_KHR_shader_non_semantic_info`, `VK_KHR_present_id`, `VK_KHR_fragment_shader_barycentric`, `VK_KHR_shader_subgroup_uniform_control_flow`, `VK_KHR_zero_initialize_workgroup_memory`, `VK_KHR_workgroup_memory_explicit_layout`, `VK_KHR_format_feature_flags2`, `VK_KHR_portability_enumeration`, `VK_KHR_ray_tracing_position_fetch`, `VK_KHR_video_maintenance1`, `VK_KHR_vertex_attribute_divisor`, `VK_NV_glsl_shader`, `VK_EXT_depth_range_unrestricted`, `VK_IMG_filter_cubic`, `VK_AMD_rasterization_order`, `VK_AMD_shader_trinary_minmax`, `VK_AMD_shader_explicit_vertex_parameter`, `VK_AMD_gcn_shader`, `VK_NV_dedicated_allocation`, `VK_NVX_binary_import`, `VK_AMD_negative_viewport_height`, `VK_AMD_gpu_shader_half_float`, `VK_AMD_shader_ballot`, `VK_AMD_texture_gather_bias_lod`, `VK_AMD_shader_image_load_store_lod`, `VK_NV_corner_sampled_image`, `VK_IMG_format_pvrtc`, `VK_NV_external_memory`, `VK_EXT_validation_flags`, `VK_EXT_shader_subgroup_ballot`, `VK_EXT_shader_subgroup_vote`, `VK_EXT_texture_compression_astc_hdr`, `VK_EXT_astc_decode_mode`, `VK_EXT_pipeline_robustness`, `VK_NV_sample_mask_override_coverage`, `VK_NV_geometry_shader_passthrough`, `VK_NV_viewport_array2`, `VK_NVX_multiview_per_view_attributes`, `VK_NV_viewport_swizzle`, `VK_EXT_conservative_rasterization`, `VK_EXT_depth_clip_enable`, `VK_EXT_swapchain_colorspace`, `VK_IMG_relaxed_line_rasterization`, `VK_EXT_external_memory_dma_buf`, `VK_EXT_queue_family_foreign`, `VK_EXT_sampler_filter_minmax`, `VK_AMD_gpu_shader_int16`, `VK_AMD_mixed_attachment_samples`, `VK_AMD_shader_fragment_mask`, `VK_EXT_inline_uniform_block`, `VK_EXT_shader_stencil_export`, `VK_EXT_blend_operation_advanced`, `VK_NV_fragment_coverage_to_color`, `VK_NV_framebuffer_mixed_samples`, `VK_NV_fill_rectangle`, `VK_NV_shader_sm_builtins`, `VK_EXT_post_depth_coverage`, `VK_EXT_validation_cache`, `VK_EXT_descriptor_indexing`, `VK_EXT_shader_viewport_index_layer`, `VK_NV_representative_fragment_test`, `VK_EXT_filter_cubic`, `VK_QCOM_render_pass_shader_resolve`, `VK_EXT_global_priority`, `VK_AMD_pipeline_compiler_control`, `VK_AMD_shader_core_properties`, `VK_AMD_memory_overallocation_behavior`, `VK_EXT_vertex_attribute_divisor`, `VK_EXT_pipeline_creation_feedback`, `VK_NV_shader_subgroup_partitioned`, `VK_NV_compute_shader_derivatives`, `VK_NV_fragment_shader_barycentric`, `VK_NV_shader_image_footprint`, `VK_INTEL_shader_integer_functions2`, `VK_EXT_pci_bus_info`, `VK_EXT_fragment_density_map`, `VK_EXT_scalar_block_layout`, `VK_GOOGLE_hlsl_functionality1`, `VK_GOOGLE_decorate_string`, `VK_EXT_subgroup_size_control`, `VK_AMD_shader_core_properties2`, `VK_AMD_device_coherent_memory`, `VK_EXT_shader_image_atomic_int64`, `VK_EXT_memory_budget`, `VK_EXT_memory_priority`, `VK_NV_dedicated_allocation_image_aliasing`, `VK_EXT_separate_stencil_usage`, `VK_EXT_validation_features`, `VK_EXT_fragment_shader_interlock`, `VK_EXT_ycbcr_image_arrays`, `VK_EXT_provoking_vertex`, `VK_EXT_shader_atomic_float`, `VK_EXT_index_type_uint8`, `VK_EXT_shader_atomic_float2`, `VK_EXT_surface_maintenance1`, `VK_EXT_shader_demote_to_helper_invocation`, `VK_NV_inherited_viewport_scissor`, `VK_EXT_texel_buffer_alignment`, `VK_QCOM_render_pass_transform`, `VK_EXT_device_memory_report`, `VK_EXT_robustness2`, `VK_EXT_custom_border_color`, `VK_GOOGLE_user_type`, `VK_NV_present_barrier`, `VK_EXT_pipeline_creation_cache_control`, `VK_NV_device_diagnostics_config`, `VK_QCOM_render_pass_store_ops`, `VK_NV_low_latency`, `VK_EXT_descriptor_buffer`, `VK_EXT_graphics_pipeline_library`, `VK_AMD_shader_early_and_late_fragment_tests`, `VK_NV_ray_tracing_motion_blur`, `VK_EXT_ycbcr_2plane_444_formats`, `VK_EXT_fragment_density_map2`, `VK_QCOM_rotated_copy_commands`, `VK_EXT_image_robustness`, `VK_EXT_image_compression_control`, `VK_EXT_attachment_feedback_loop_layout`, `VK_EXT_4444_formats`, `VK_ARM_rasterization_order_attachment_access`, `VK_EXT_rgba10x6_formats`, `VK_VALVE_mutable_descriptor_type`, `VK_EXT_physical_device_drm`, `VK_EXT_device_address_binding_report`, `VK_EXT_depth_clip_control`, `VK_EXT_primitive_topology_list_restart`, `VK_NV_external_memory_rdma`, `VK_EXT_frame_boundary`, `VK_EXT_multisampled_render_to_single_sampled`, `VK_EXT_primitives_generated_query`, `VK_EXT_global_priority_query`, `VK_EXT_image_view_min_lod`, `VK_EXT_image_2d_view_of_3d`, `VK_EXT_shader_tile_image`, `VK_EXT_load_store_op_none`, `VK_EXT_border_color_swizzle`, `VK_ARM_shader_core_properties`, `VK_ARM_scheduling_controls`, `VK_EXT_image_sliced_view_of_3d`, `VK_EXT_depth_clamp_zero_one`, `VK_EXT_non_seamless_cube_map`, `VK_ARM_render_pass_striped`, `VK_QCOM_fragment_density_map_offset`, `VK_NV_linear_color_attachment`, `VK_GOOGLE_surfaceless_query`, `VK_EXT_image_compression_control_swapchain`, `VK_QCOM_image_processing`, `VK_EXT_nested_command_buffer`, `VK_EXT_external_memory_acquire_unmodified`, `VK_EXT_subpass_merge_feedback`, `VK_LUNARG_direct_driver_loading`, `VK_EXT_shader_module_identifier`, `VK_EXT_rasterization_order_attachment_access`, `VK_EXT_legacy_dithering`, `VK_EXT_pipeline_protected_access`, `VK_EXT_shader_object`, `VK_SEC_amigo_profiling`, `VK_QCOM_multiview_per_view_viewports`, `VK_NV_ray_tracing_invocation_reorder`, `VK_NV_extended_sparse_address_space`, `VK_EXT_mutable_descriptor_type`, `VK_EXT_layer_settings`, `VK_ARM_shader_core_builtins`, `VK_EXT_pipeline_library_group_handles`, `VK_EXT_dynamic_rendering_unused_attachments`, `VK_QCOM_multiview_per_view_render_areas`, `VK_NV_per_stage_descriptor_set`, `VK_QCOM_image_processing2`, `VK_QCOM_filter_cubic_weights`, `VK_QCOM_ycbcr_degamma`, `VK_QCOM_filter_cubic_clamp`, `VK_MSFT_layered_driver`, `VK_NV_descriptor_pool_overallocation`, `VK_KHR_ray_query`, `VK_ANDROID_external_format_resolve`, `VK_KHR_portability_subset`, `VK_NV_displacement_micromap`, `VK_GGP_frame_token`, `VK_EXT_metal_surface`, `VK_EXT_metal_objects`, `VK_KHR_win32_keyed_mutex`, `VK_NV_win32_keyed_mutex`

</details>

<details>
<summary><b>SPIR-V: instruções que um shader Vulkan pode usar</b> (659)</summary>

`Nop`, `Undef`, `SourceContinued`, `Source`, `SourceExtension`, `Name`, `MemberName`, `String`, `Line`, `Extension`, `ExtInstImport`, `ExtInst`, `MemoryModel`, `EntryPoint`, `ExecutionMode`, `Capability`, `TypeVoid`, `TypeBool`, `TypeInt`, `TypeFloat`, `TypeVector`, `TypeMatrix`, `TypeImage`, `TypeSampler`, `TypeSampledImage`, `TypeArray`, `TypeRuntimeArray`, `TypeStruct`, `TypeOpaque`, `TypePointer`, `TypeFunction`, `TypeEvent`, `TypeDeviceEvent`, `TypeReserveId`, `TypeQueue`, `TypePipe`, `TypeForwardPointer`, `ConstantTrue`, `ConstantFalse`, `Constant`, `ConstantComposite`, `ConstantSampler`, `ConstantNull`, `SpecConstantTrue`, `SpecConstantFalse`, `SpecConstant`, `SpecConstantComposite`, `SpecConstantOp`, `Function`, `FunctionParameter`, `FunctionEnd`, `FunctionCall`, `Variable`, `ImageTexelPointer`, `Load`, `Store`, `CopyMemory`, `CopyMemorySized`, `AccessChain`, `InBoundsAccessChain`, `PtrAccessChain`, `ArrayLength`, `GenericPtrMemSemantics`, `InBoundsPtrAccessChain`, `Decorate`, `MemberDecorate`, `DecorationGroup`, `GroupDecorate`, `GroupMemberDecorate`, `VectorExtractDynamic`, `VectorInsertDynamic`, `VectorShuffle`, `CompositeConstruct`, `CompositeExtract`, `CompositeInsert`, `CopyObject`, `Transpose`, `SampledImage`, `ImageSampleImplicitLod`, `ImageSampleExplicitLod`, `ImageSampleDrefImplicitLod`, `ImageSampleDrefExplicitLod`, `ImageSampleProjImplicitLod`, `ImageSampleProjExplicitLod`, `ImageSampleProjDrefImplicitLod`, `ImageSampleProjDrefExplicitLod`, `ImageFetch`, `ImageGather`, `ImageDrefGather`, `ImageRead`, `ImageWrite`, `Image`, `ImageQueryFormat`, `ImageQueryOrder`, `ImageQuerySizeLod`, `ImageQuerySize`, `ImageQueryLod`, `ImageQueryLevels`, `ImageQuerySamples`, `ConvertFToU`, `ConvertFToS`, `ConvertSToF`, `ConvertUToF`, `UConvert`, `SConvert`, `FConvert`, `QuantizeToF16`, `ConvertPtrToU`, `SatConvertSToU`, `SatConvertUToS`, `ConvertUToPtr`, `PtrCastToGeneric`, `GenericCastToPtr`, `GenericCastToPtrExplicit`, `Bitcast`, `SNegate`, `FNegate`, `IAdd`, `FAdd`, `ISub`, `FSub`, `IMul`, `FMul`, `UDiv`, `SDiv`, `FDiv`, `UMod`, `SRem`, `SMod`, `FRem`, `FMod`, `VectorTimesScalar`, `MatrixTimesScalar`, `VectorTimesMatrix`, `MatrixTimesVector`, `MatrixTimesMatrix`, `OuterProduct`, `Dot`, `IAddCarry`, `ISubBorrow`, `UMulExtended`, `SMulExtended`, `Any`, `All`, `IsNan`, `IsInf`, `IsFinite`, `IsNormal`, `SignBitSet`, `LessOrGreater`, `Ordered`, `Unordered`, `LogicalEqual`, `LogicalNotEqual`, `LogicalOr`, `LogicalAnd`, `LogicalNot`, `Select`, `IEqual`, `INotEqual`, `UGreaterThan`, `SGreaterThan`, `UGreaterThanEqual`, `SGreaterThanEqual`, `ULessThan`, `SLessThan`, `ULessThanEqual`, `SLessThanEqual`, `FOrdEqual`, `FUnordEqual`, `FOrdNotEqual`, `FUnordNotEqual`, `FOrdLessThan`, `FUnordLessThan`, `FOrdGreaterThan`, `FUnordGreaterThan`, `FOrdLessThanEqual`, `FUnordLessThanEqual`, `FOrdGreaterThanEqual`, `FUnordGreaterThanEqual`, `ShiftRightLogical`, `ShiftRightArithmetic`, `ShiftLeftLogical`, `BitwiseOr`, `BitwiseXor`, `BitwiseAnd`, `Not`, `BitFieldInsert`, `BitFieldSExtract`, `BitFieldUExtract`, `BitReverse`, `BitCount`, `DPdx`, `DPdy`, `Fwidth`, `DPdxFine`, `DPdyFine`, `FwidthFine`, `DPdxCoarse`, `DPdyCoarse`, `FwidthCoarse`, `EmitVertex`, `EndPrimitive`, `EmitStreamVertex`, `EndStreamPrimitive`, `ControlBarrier`, `MemoryBarrier`, `AtomicLoad`, `AtomicStore`, `AtomicExchange`, `AtomicCompareExchange`, `AtomicCompareExchangeWeak`, `AtomicIIncrement`, `AtomicIDecrement`, `AtomicIAdd`, `AtomicISub`, `AtomicSMin`, `AtomicUMin`, `AtomicSMax`, `AtomicUMax`, `AtomicAnd`, `AtomicOr`, `AtomicXor`, `Phi`, `LoopMerge`, `SelectionMerge`, `Label`, `Branch`, `BranchConditional`, `Switch`, `Kill`, `Return`, `ReturnValue`, `Unreachable`, `LifetimeStart`, `LifetimeStop`, `GroupAsyncCopy`, `GroupWaitEvents`, `GroupAll`, `GroupAny`, `GroupBroadcast`, `GroupIAdd`, `GroupFAdd`, `GroupFMin`, `GroupUMin`, `GroupSMin`, `GroupFMax`, `GroupUMax`, `GroupSMax`, `ReadPipe`, `WritePipe`, `ReservedReadPipe`, `ReservedWritePipe`, `ReserveReadPipePackets`, `ReserveWritePipePackets`, `CommitReadPipe`, `CommitWritePipe`, `IsValidReserveId`, `GetNumPipePackets`, `GetMaxPipePackets`, `GroupReserveReadPipePackets`, `GroupReserveWritePipePackets`, `GroupCommitReadPipe`, `GroupCommitWritePipe`, `EnqueueMarker`, `EnqueueKernel`, `GetKernelNDrangeSubGroupCount`, `GetKernelNDrangeMaxSubGroupSize`, `GetKernelWorkGroupSize`, `GetKernelPreferredWorkGroupSizeMultiple`, `RetainEvent`, `ReleaseEvent`, `CreateUserEvent`, `IsValidEvent`, `SetUserEventStatus`, `CaptureEventProfilingInfo`, `GetDefaultQueue`, `BuildNDRange`, `ImageSparseSampleImplicitLod`, `ImageSparseSampleExplicitLod`, `ImageSparseSampleDrefImplicitLod`, `ImageSparseSampleDrefExplicitLod`, `ImageSparseSampleProjImplicitLod`, `ImageSparseSampleProjExplicitLod`, `ImageSparseSampleProjDrefImplicitLod`, `ImageSparseSampleProjDrefExplicitLod`, `ImageSparseFetch`, `ImageSparseGather`, `ImageSparseDrefGather`, `ImageSparseTexelsResident`, `NoLine`, `AtomicFlagTestAndSet`, `AtomicFlagClear`, `ImageSparseRead`, `SizeOf`, `TypePipeStorage`, `ConstantPipeStorage`, `CreatePipeFromPipeStorage`, `GetKernelLocalSizeForSubgroupCount`, `GetKernelMaxNumSubgroups`, `TypeNamedBarrier`, `NamedBarrierInitialize`, `MemoryNamedBarrier`, `ModuleProcessed`, `ExecutionModeId`, `DecorateId`, `GroupNonUniformElect`, `GroupNonUniformAll`, `GroupNonUniformAny`, `GroupNonUniformAllEqual`, `GroupNonUniformBroadcast`, `GroupNonUniformBroadcastFirst`, `GroupNonUniformBallot`, `GroupNonUniformInverseBallot`, `GroupNonUniformBallotBitExtract`, `GroupNonUniformBallotBitCount`, `GroupNonUniformBallotFindLSB`, `GroupNonUniformBallotFindMSB`, `GroupNonUniformShuffle`, `GroupNonUniformShuffleXor`, `GroupNonUniformShuffleUp`, `GroupNonUniformShuffleDown`, `GroupNonUniformIAdd`, `GroupNonUniformFAdd`, `GroupNonUniformIMul`, `GroupNonUniformFMul`, `GroupNonUniformSMin`, `GroupNonUniformUMin`, `GroupNonUniformFMin`, `GroupNonUniformSMax`, `GroupNonUniformUMax`, `GroupNonUniformFMax`, `GroupNonUniformBitwiseAnd`, `GroupNonUniformBitwiseOr`, `GroupNonUniformBitwiseXor`, `GroupNonUniformLogicalAnd`, `GroupNonUniformLogicalOr`, `GroupNonUniformLogicalXor`, `GroupNonUniformQuadBroadcast`, `GroupNonUniformQuadSwap`, `CopyLogical`, `PtrEqual`, `PtrNotEqual`, `PtrDiff`, `TerminateInvocation`, `SubgroupBallotKHR`, `SubgroupFirstInvocationKHR`, `SubgroupAllKHR`, `SubgroupAnyKHR`, `SubgroupAllEqualKHR`, `GroupNonUniformRotateKHR`, `SubgroupReadInvocationKHR`, `TraceRayKHR`, `ExecuteCallableKHR`, `ConvertUToAccelerationStructureKHR`, `IgnoreIntersectionKHR`, `TerminateRayKHR`, `SDot`, `UDot`, `SUDot`, `SDotAccSat`, `UDotAccSat`, `SUDotAccSat`, `TypeRayQueryKHR`, `RayQueryInitializeKHR`, `RayQueryTerminateKHR`, `RayQueryGenerateIntersectionKHR`, `RayQueryConfirmIntersectionKHR`, `RayQueryProceedKHR`, `RayQueryGetIntersectionTypeKHR`, `GroupIAddNonUniformAMD`, `GroupFAddNonUniformAMD`, `GroupFMinNonUniformAMD`, `GroupUMinNonUniformAMD`, `GroupSMinNonUniformAMD`, `GroupFMaxNonUniformAMD`, `GroupUMaxNonUniformAMD`, `GroupSMaxNonUniformAMD`, `FragmentMaskFetchAMD`, `FragmentFetchAMD`, `ReadClockKHR`, `ImageSampleFootprintNV`, `EmitMeshTasksEXT`, `SetMeshOutputsEXT`, `GroupNonUniformPartitionNV`, `WritePackedPrimitiveIndices4x8NV`, `ReportIntersectionKHR`, `IgnoreIntersectionNV`, `TerminateRayNV`, `TraceNV`, `TraceMotionNV`, `TraceRayMotionNV`, `TypeAccelerationStructureKHR`, `ExecuteCallableNV`, `TypeCooperativeMatrixNV`, `CooperativeMatrixLoadNV`, `CooperativeMatrixStoreNV`, `CooperativeMatrixMulAddNV`, `CooperativeMatrixLengthNV`, `BeginInvocationInterlockEXT`, `EndInvocationInterlockEXT`, `DemoteToHelperInvocation`, `IsHelperInvocationEXT`, `ConvertUToImageNV`, `ConvertUToSamplerNV`, `ConvertImageToUNV`, `ConvertSamplerToUNV`, `ConvertUToSampledImageNV`, `ConvertSampledImageToUNV`, `SamplerImageAddressingModeNV`, `SubgroupShuffleINTEL`, `SubgroupShuffleDownINTEL`, `SubgroupShuffleUpINTEL`, `SubgroupShuffleXorINTEL`, `SubgroupBlockReadINTEL`, `SubgroupBlockWriteINTEL`, `SubgroupImageBlockReadINTEL`, `SubgroupImageBlockWriteINTEL`, `SubgroupImageMediaBlockReadINTEL`, `SubgroupImageMediaBlockWriteINTEL`, `UCountLeadingZerosINTEL`, `UCountTrailingZerosINTEL`, `AbsISubINTEL`, `AbsUSubINTEL`, `IAddSatINTEL`, `UAddSatINTEL`, `IAverageINTEL`, `UAverageINTEL`, `IAverageRoundedINTEL`, `UAverageRoundedINTEL`, `ISubSatINTEL`, `USubSatINTEL`, `IMul32x16INTEL`, `UMul32x16INTEL`, `ConstantFunctionPointerINTEL`, `FunctionPointerCallINTEL`, `AsmTargetINTEL`, `AsmINTEL`, `AsmCallINTEL`, `AtomicFMinEXT`, `AtomicFMaxEXT`, `AssumeTrueKHR`, `ExpectKHR`, `DecorateString`, `MemberDecorateString`, `VmeImageINTEL`, `TypeVmeImageINTEL`, `TypeAvcImePayloadINTEL`, `TypeAvcRefPayloadINTEL`, `TypeAvcSicPayloadINTEL`, `TypeAvcMcePayloadINTEL`, `TypeAvcMceResultINTEL`, `TypeAvcImeResultINTEL`, `TypeAvcImeResultSingleReferenceStreamoutINTEL`, `TypeAvcImeResultDualReferenceStreamoutINTEL`, `TypeAvcImeSingleReferenceStreaminINTEL`, `TypeAvcImeDualReferenceStreaminINTEL`, `TypeAvcRefResultINTEL`, `TypeAvcSicResultINTEL`, `SubgroupAvcMceGetDefaultInterBaseMultiReferencePenaltyINTEL`, `SubgroupAvcMceSetInterBaseMultiReferencePenaltyINTEL`, `SubgroupAvcMceGetDefaultInterShapePenaltyINTEL`, `SubgroupAvcMceSetInterShapePenaltyINTEL`, `SubgroupAvcMceGetDefaultInterDirectionPenaltyINTEL`, `SubgroupAvcMceSetInterDirectionPenaltyINTEL`, `SubgroupAvcMceGetDefaultIntraLumaShapePenaltyINTEL`, `SubgroupAvcMceGetDefaultInterMotionVectorCostTableINTEL`, `SubgroupAvcMceGetDefaultHighPenaltyCostTableINTEL`, `SubgroupAvcMceGetDefaultMediumPenaltyCostTableINTEL`, `SubgroupAvcMceGetDefaultLowPenaltyCostTableINTEL`, `SubgroupAvcMceSetMotionVectorCostFunctionINTEL`, `SubgroupAvcMceGetDefaultIntraLumaModePenaltyINTEL`, `SubgroupAvcMceGetDefaultNonDcLumaIntraPenaltyINTEL`, `SubgroupAvcMceGetDefaultIntraChromaModeBasePenaltyINTEL`, `SubgroupAvcMceSetAcOnlyHaarINTEL`, `SubgroupAvcMceSetSourceInterlacedFieldPolarityINTEL`, `SubgroupAvcMceSetSingleReferenceInterlacedFieldPolarityINTEL`, `SubgroupAvcMceSetDualReferenceInterlacedFieldPolaritiesINTEL`, `SubgroupAvcMceConvertToImePayloadINTEL`, `SubgroupAvcMceConvertToImeResultINTEL`, `SubgroupAvcMceConvertToRefPayloadINTEL`, `SubgroupAvcMceConvertToRefResultINTEL`, `SubgroupAvcMceConvertToSicPayloadINTEL`, `SubgroupAvcMceConvertToSicResultINTEL`, `SubgroupAvcMceGetMotionVectorsINTEL`, `SubgroupAvcMceGetInterDistortionsINTEL`, `SubgroupAvcMceGetBestInterDistortionsINTEL`, `SubgroupAvcMceGetInterMajorShapeINTEL`, `SubgroupAvcMceGetInterMinorShapeINTEL`, `SubgroupAvcMceGetInterDirectionsINTEL`, `SubgroupAvcMceGetInterMotionVectorCountINTEL`, `SubgroupAvcMceGetInterReferenceIdsINTEL`, `SubgroupAvcMceGetInterReferenceInterlacedFieldPolaritiesINTEL`, `SubgroupAvcImeInitializeINTEL`, `SubgroupAvcImeSetSingleReferenceINTEL`, `SubgroupAvcImeSetDualReferenceINTEL`, `SubgroupAvcImeRefWindowSizeINTEL`, `SubgroupAvcImeAdjustRefOffsetINTEL`, `SubgroupAvcImeConvertToMcePayloadINTEL`, `SubgroupAvcImeSetMaxMotionVectorCountINTEL`, `SubgroupAvcImeSetUnidirectionalMixDisableINTEL`, `SubgroupAvcImeSetEarlySearchTerminationThresholdINTEL`, `SubgroupAvcImeSetWeightedSadINTEL`, `SubgroupAvcImeEvaluateWithSingleReferenceINTEL`, `SubgroupAvcImeEvaluateWithDualReferenceINTEL`, `SubgroupAvcImeEvaluateWithSingleReferenceStreaminINTEL`, `SubgroupAvcImeEvaluateWithDualReferenceStreaminINTEL`, `SubgroupAvcImeEvaluateWithSingleReferenceStreamoutINTEL`, `SubgroupAvcImeEvaluateWithDualReferenceStreamoutINTEL`, `SubgroupAvcImeEvaluateWithSingleReferenceStreaminoutINTEL`, `SubgroupAvcImeEvaluateWithDualReferenceStreaminoutINTEL`, `SubgroupAvcImeConvertToMceResultINTEL`, `SubgroupAvcImeGetSingleReferenceStreaminINTEL`, `SubgroupAvcImeGetDualReferenceStreaminINTEL`, `SubgroupAvcImeStripSingleReferenceStreamoutINTEL`, `SubgroupAvcImeStripDualReferenceStreamoutINTEL`, `SubgroupAvcImeGetStreamoutSingleReferenceMajorShapeMotionVectorsINTEL`, `SubgroupAvcImeGetStreamoutSingleReferenceMajorShapeDistortionsINTEL`, `SubgroupAvcImeGetStreamoutSingleReferenceMajorShapeReferenceIdsINTEL`, `SubgroupAvcImeGetStreamoutDualReferenceMajorShapeMotionVectorsINTEL`, `SubgroupAvcImeGetStreamoutDualReferenceMajorShapeDistortionsINTEL`, `SubgroupAvcImeGetStreamoutDualReferenceMajorShapeReferenceIdsINTEL`, `SubgroupAvcImeGetBorderReachedINTEL`, `SubgroupAvcImeGetTruncatedSearchIndicationINTEL`, `SubgroupAvcImeGetUnidirectionalEarlySearchTerminationINTEL`, `SubgroupAvcImeGetWeightingPatternMinimumMotionVectorINTEL`, `SubgroupAvcImeGetWeightingPatternMinimumDistortionINTEL`, `SubgroupAvcFmeInitializeINTEL`, `SubgroupAvcBmeInitializeINTEL`, `SubgroupAvcRefConvertToMcePayloadINTEL`, `SubgroupAvcRefSetBidirectionalMixDisableINTEL`, `SubgroupAvcRefSetBilinearFilterEnableINTEL`, `SubgroupAvcRefEvaluateWithSingleReferenceINTEL`, `SubgroupAvcRefEvaluateWithDualReferenceINTEL`, `SubgroupAvcRefEvaluateWithMultiReferenceINTEL`, `SubgroupAvcRefEvaluateWithMultiReferenceInterlacedINTEL`, `SubgroupAvcRefConvertToMceResultINTEL`, `SubgroupAvcSicInitializeINTEL`, `SubgroupAvcSicConfigureSkcINTEL`, `SubgroupAvcSicConfigureIpeLumaINTEL`, `SubgroupAvcSicConfigureIpeLumaChromaINTEL`, `SubgroupAvcSicGetMotionVectorMaskINTEL`, `SubgroupAvcSicConvertToMcePayloadINTEL`, `SubgroupAvcSicSetIntraLumaShapePenaltyINTEL`, `SubgroupAvcSicSetIntraLumaModeCostFunctionINTEL`, `SubgroupAvcSicSetIntraChromaModeCostFunctionINTEL`, `SubgroupAvcSicSetBilinearFilterEnableINTEL`, `SubgroupAvcSicSetSkcForwardTransformEnableINTEL`, `SubgroupAvcSicSetBlockBasedRawSkipSadINTEL`, `SubgroupAvcSicEvaluateIpeINTEL`, `SubgroupAvcSicEvaluateWithSingleReferenceINTEL`, `SubgroupAvcSicEvaluateWithDualReferenceINTEL`, `SubgroupAvcSicEvaluateWithMultiReferenceINTEL`, `SubgroupAvcSicEvaluateWithMultiReferenceInterlacedINTEL`, `SubgroupAvcSicConvertToMceResultINTEL`, `SubgroupAvcSicGetIpeLumaShapeINTEL`, `SubgroupAvcSicGetBestIpeLumaDistortionINTEL`, `SubgroupAvcSicGetBestIpeChromaDistortionINTEL`, `SubgroupAvcSicGetPackedIpeLumaModesINTEL`, `SubgroupAvcSicGetIpeChromaModeINTEL`, `SubgroupAvcSicGetPackedSkcLumaCountThresholdINTEL`, `SubgroupAvcSicGetPackedSkcLumaSumThresholdINTEL`, `SubgroupAvcSicGetInterRawSadsINTEL`, `VariableLengthArrayINTEL`, `SaveMemoryINTEL`, `RestoreMemoryINTEL`, `ArbitraryFloatSinCosPiINTEL`, `ArbitraryFloatCastINTEL`, `ArbitraryFloatCastFromIntINTEL`, `ArbitraryFloatCastToIntINTEL`, `ArbitraryFloatAddINTEL`, `ArbitraryFloatSubINTEL`, `ArbitraryFloatMulINTEL`, `ArbitraryFloatDivINTEL`, `ArbitraryFloatGTINTEL`, `ArbitraryFloatGEINTEL`, `ArbitraryFloatLTINTEL`, `ArbitraryFloatLEINTEL`, `ArbitraryFloatEQINTEL`, `ArbitraryFloatRecipINTEL`, `ArbitraryFloatRSqrtINTEL`, `ArbitraryFloatCbrtINTEL`, `ArbitraryFloatHypotINTEL`, `ArbitraryFloatSqrtINTEL`, `ArbitraryFloatLogINTEL`, `ArbitraryFloatLog2INTEL`, `ArbitraryFloatLog10INTEL`, `ArbitraryFloatLog1pINTEL`, `ArbitraryFloatExpINTEL`, `ArbitraryFloatExp2INTEL`, `ArbitraryFloatExp10INTEL`, `ArbitraryFloatExpm1INTEL`, `ArbitraryFloatSinINTEL`, `ArbitraryFloatCosINTEL`, `ArbitraryFloatSinCosINTEL`, `ArbitraryFloatSinPiINTEL`, `ArbitraryFloatCosPiINTEL`, `ArbitraryFloatASinINTEL`, `ArbitraryFloatASinPiINTEL`, `ArbitraryFloatACosINTEL`, `ArbitraryFloatACosPiINTEL`, `ArbitraryFloatATanINTEL`, `ArbitraryFloatATanPiINTEL`, `ArbitraryFloatATan2INTEL`, `ArbitraryFloatPowINTEL`, `ArbitraryFloatPowRINTEL`, `ArbitraryFloatPowNINTEL`, `LoopControlINTEL`, `AliasDomainDeclINTEL`, `AliasScopeDeclINTEL`, `AliasScopeListDeclINTEL`, `FixedSqrtINTEL`, `FixedRecipINTEL`, `FixedRsqrtINTEL`, `FixedSinINTEL`, `FixedCosINTEL`, `FixedSinCosINTEL`, `FixedSinPiINTEL`, `FixedCosPiINTEL`, `FixedSinCosPiINTEL`, `FixedLogINTEL`, `FixedExpINTEL`, `PtrCastToCrossWorkgroupINTEL`, `CrossWorkgroupCastToPtrINTEL`, `ReadPipeBlockingINTEL`, `WritePipeBlockingINTEL`, `FPGARegINTEL`, `RayQueryGetRayTMinKHR`, `RayQueryGetRayFlagsKHR`, `RayQueryGetIntersectionTKHR`, `RayQueryGetIntersectionInstanceCustomIndexKHR`, `RayQueryGetIntersectionInstanceIdKHR`, `RayQueryGetIntersectionInstanceShaderBindingTableRecordOffsetKHR`, `RayQueryGetIntersectionGeometryIndexKHR`, `RayQueryGetIntersectionPrimitiveIndexKHR`, `RayQueryGetIntersectionBarycentricsKHR`, `RayQueryGetIntersectionFrontFaceKHR`, `RayQueryGetIntersectionCandidateAABBOpaqueKHR`, `RayQueryGetIntersectionObjectRayDirectionKHR`, `RayQueryGetIntersectionObjectRayOriginKHR`, `RayQueryGetWorldRayDirectionKHR`, `RayQueryGetWorldRayOriginKHR`, `RayQueryGetIntersectionObjectToWorldKHR`, `RayQueryGetIntersectionWorldToObjectKHR`, `AtomicFAddEXT`, `TypeBufferSurfaceINTEL`, `TypeStructContinuedINTEL`, `ConstantCompositeContinuedINTEL`, `SpecConstantCompositeContinuedINTEL`, `ControlBarrierArriveINTEL`, `ControlBarrierWaitINTEL`, `GroupIMulKHR`, `GroupFMulKHR`, `GroupBitwiseAndKHR`, `GroupBitwiseOrKHR`, `GroupBitwiseXorKHR`, `GroupLogicalAndKHR`, `GroupLogicalOrKHR`, `GroupLogicalXorKHR`

</details>

<details>
<summary><b>SPIR-V: funções matemáticas GLSL.std.450</b> (81)</summary>

`Round`, `RoundEven`, `Trunc`, `FAbs`, `SAbs`, `FSign`, `SSign`, `Floor`, `Ceil`, `Fract`, `Radians`, `Degrees`, `Sin`, `Cos`, `Tan`, `Asin`, `Acos`, `Atan`, `Sinh`, `Cosh`, `Tanh`, `Asinh`, `Acosh`, `Atanh`, `Atan2`, `Pow`, `Exp`, `Log`, `Exp2`, `Log2`, `Sqrt`, `InverseSqrt`, `Determinant`, `MatrixInverse`, `Modf`, `ModfStruct`, `FMin`, `UMin`, `SMin`, `FMax`, `UMax`, `SMax`, `FClamp`, `UClamp`, `SClamp`, `FMix`, `IMix`, `Step`, `SmoothStep`, `Fma`, `Frexp`, `FrexpStruct`, `Ldexp`, `PackSnorm4x8`, `PackUnorm4x8`, `PackSnorm2x16`, `PackUnorm2x16`, `PackHalf2x16`, `PackDouble2x32`, `UnpackSnorm2x16`, `UnpackUnorm2x16`, `UnpackHalf2x16`, `UnpackSnorm4x8`, `UnpackUnorm4x8`, `UnpackDouble2x32`, `Length`, `Distance`, `Cross`, `Normalize`, `FaceForward`, `Reflect`, `Refract`, `FindILsb`, `FindSMsb`, `FindUMsb`, `InterpolateAtCentroid`, `InterpolateAtSample`, `InterpolateAtOffset`, `NMin`, `NMax`, `NClamp`

</details>

<details>
<summary><b>OpenGL ES 1.1</b> (145)</summary>

`glAlphaFunc`, `glClearColor`, `glClearDepthf`, `glClipPlanef`, `glColor4f`, `glDepthRangef`, `glFogf`, `glFogfv`, `glFrustumf`, `glGetClipPlanef`, `glGetFloatv`, `glGetLightfv`, `glGetMaterialfv`, `glGetTexEnvfv`, `glGetTexParameterfv`, `glLightModelf`, `glLightModelfv`, `glLightf`, `glLightfv`, `glLineWidth`, `glLoadMatrixf`, `glMaterialf`, `glMaterialfv`, `glMultMatrixf`, `glMultiTexCoord4f`, `glNormal3f`, `glOrthof`, `glPointParameterf`, `glPointParameterfv`, `glPointSize`, `glPolygonOffset`, `glRotatef`, `glScalef`, `glTexEnvf`, `glTexEnvfv`, `glTexParameterf`, `glTexParameterfv`, `glTranslatef`, `glActiveTexture`, `glAlphaFuncx`, `glBindBuffer`, `glBindTexture`, `glBlendFunc`, `glBufferData`, `glBufferSubData`, `glClear`, `glClearColorx`, `glClearDepthx`, `glClearStencil`, `glClientActiveTexture`, `glClipPlanex`, `glColor4ub`, `glColor4x`, `glColorMask`, `glColorPointer`, `glCompressedTexImage2D`, `glCompressedTexSubImage2D`, `glCopyTexImage2D`, `glCopyTexSubImage2D`, `glCullFace`, `glDeleteBuffers`, `glDeleteTextures`, `glDepthFunc`, `glDepthMask`, `glDepthRangex`, `glDisable`, `glDisableClientState`, `glDrawArrays`, `glDrawElements`, `glEnable`, `glEnableClientState`, `glFinish`, `glFlush`, `glFogx`, `glFogxv`, `glFrontFace`, `glFrustumx`, `glGetBooleanv`, `glGetBufferParameteriv`, `glGetClipPlanex`, `glGenBuffers`, `glGenTextures`, `glGetError`, `glGetFixedv`, `glGetIntegerv`, `glGetLightxv`, `glGetMaterialxv`, `glGetPointerv`, `glGetString`, `glGetTexEnviv`, `glGetTexEnvxv`, `glGetTexParameteriv`, `glGetTexParameterxv`, `glHint`, `glIsBuffer`, `glIsEnabled`, `glIsTexture`, `glLightModelx`, `glLightModelxv`, `glLightx`, `glLightxv`, `glLineWidthx`, `glLoadIdentity`, `glLoadMatrixx`, `glLogicOp`, `glMaterialx`, `glMaterialxv`, `glMatrixMode`, `glMultMatrixx`, `glMultiTexCoord4x`, `glNormal3x`, `glNormalPointer`, `glOrthox`, `glPixelStorei`, `glPointParameterx`, `glPointParameterxv`, `glPointSizex`, `glPolygonOffsetx`, `glPopMatrix`, `glPushMatrix`, `glReadPixels`, `glRotatex`, `glSampleCoverage`, `glSampleCoveragex`, `glScalex`, `glScissor`, `glShadeModel`, `glStencilFunc`, `glStencilMask`, `glStencilOp`, `glTexCoordPointer`, `glTexEnvi`, `glTexEnvx`, `glTexEnviv`, `glTexEnvxv`, `glTexImage2D`, `glTexParameteri`, `glTexParameterx`, `glTexParameteriv`, `glTexParameterxv`, `glTexSubImage2D`, `glTranslatex`, `glVertexPointer`, `glViewport`, `glPointSizePointerOES`

</details>

<details>
<summary><b>OpenGL ES 2.0</b> (142)</summary>

`glActiveTexture`, `glAttachShader`, `glBindAttribLocation`, `glBindBuffer`, `glBindFramebuffer`, `glBindRenderbuffer`, `glBindTexture`, `glBlendColor`, `glBlendEquation`, `glBlendEquationSeparate`, `glBlendFunc`, `glBlendFuncSeparate`, `glBufferData`, `glBufferSubData`, `glCheckFramebufferStatus`, `glClear`, `glClearColor`, `glClearDepthf`, `glClearStencil`, `glColorMask`, `glCompileShader`, `glCompressedTexImage2D`, `glCompressedTexSubImage2D`, `glCopyTexImage2D`, `glCopyTexSubImage2D`, `glCreateProgram`, `glCreateShader`, `glCullFace`, `glDeleteBuffers`, `glDeleteFramebuffers`, `glDeleteProgram`, `glDeleteRenderbuffers`, `glDeleteShader`, `glDeleteTextures`, `glDepthFunc`, `glDepthMask`, `glDepthRangef`, `glDetachShader`, `glDisable`, `glDisableVertexAttribArray`, `glDrawArrays`, `glDrawElements`, `glEnable`, `glEnableVertexAttribArray`, `glFinish`, `glFlush`, `glFramebufferRenderbuffer`, `glFramebufferTexture2D`, `glFrontFace`, `glGenBuffers`, `glGenerateMipmap`, `glGenFramebuffers`, `glGenRenderbuffers`, `glGenTextures`, `glGetActiveAttrib`, `glGetActiveUniform`, `glGetAttachedShaders`, `glGetAttribLocation`, `glGetBooleanv`, `glGetBufferParameteriv`, `glGetError`, `glGetFloatv`, `glGetFramebufferAttachmentParameteriv`, `glGetIntegerv`, `glGetProgramiv`, `glGetProgramInfoLog`, `glGetRenderbufferParameteriv`, `glGetShaderiv`, `glGetShaderInfoLog`, `glGetShaderPrecisionFormat`, `glGetShaderSource`, `glGetString`, `glGetTexParameterfv`, `glGetTexParameteriv`, `glGetUniformfv`, `glGetUniformiv`, `glGetUniformLocation`, `glGetVertexAttribfv`, `glGetVertexAttribiv`, `glGetVertexAttribPointerv`, `glHint`, `glIsBuffer`, `glIsEnabled`, `glIsFramebuffer`, `glIsProgram`, `glIsRenderbuffer`, `glIsShader`, `glIsTexture`, `glLineWidth`, `glLinkProgram`, `glPixelStorei`, `glPolygonOffset`, `glReadPixels`, `glReleaseShaderCompiler`, `glRenderbufferStorage`, `glSampleCoverage`, `glScissor`, `glShaderBinary`, `glShaderSource`, `glStencilFunc`, `glStencilFuncSeparate`, `glStencilMask`, `glStencilMaskSeparate`, `glStencilOp`, `glStencilOpSeparate`, `glTexImage2D`, `glTexParameterf`, `glTexParameterfv`, `glTexParameteri`, `glTexParameteriv`, `glTexSubImage2D`, `glUniform1f`, `glUniform1fv`, `glUniform1i`, `glUniform1iv`, `glUniform2f`, `glUniform2fv`, `glUniform2i`, `glUniform2iv`, `glUniform3f`, `glUniform3fv`, `glUniform3i`, `glUniform3iv`, `glUniform4f`, `glUniform4fv`, `glUniform4i`, `glUniform4iv`, `glUniformMatrix2fv`, `glUniformMatrix3fv`, `glUniformMatrix4fv`, `glUseProgram`, `glValidateProgram`, `glVertexAttrib1f`, `glVertexAttrib1fv`, `glVertexAttrib2f`, `glVertexAttrib2fv`, `glVertexAttrib3f`, `glVertexAttrib3fv`, `glVertexAttrib4f`, `glVertexAttrib4fv`, `glVertexAttribPointer`, `glViewport`

</details>

<details>
<summary><b>OpenGL ES 3.0, funções novas</b> (104)</summary>

`glReadBuffer`, `glDrawRangeElements`, `glTexImage3D`, `glTexSubImage3D`, `glCopyTexSubImage3D`, `glCompressedTexImage3D`, `glCompressedTexSubImage3D`, `glGenQueries`, `glDeleteQueries`, `glIsQuery`, `glBeginQuery`, `glEndQuery`, `glGetQueryiv`, `glGetQueryObjectuiv`, `glUnmapBuffer`, `glGetBufferPointerv`, `glDrawBuffers`, `glUniformMatrix2x3fv`, `glUniformMatrix3x2fv`, `glUniformMatrix2x4fv`, `glUniformMatrix4x2fv`, `glUniformMatrix3x4fv`, `glUniformMatrix4x3fv`, `glBlitFramebuffer`, `glRenderbufferStorageMultisample`, `glFramebufferTextureLayer`, `glMapBufferRange`, `glFlushMappedBufferRange`, `glBindVertexArray`, `glDeleteVertexArrays`, `glGenVertexArrays`, `glIsVertexArray`, `glGetIntegeri_v`, `glBeginTransformFeedback`, `glEndTransformFeedback`, `glBindBufferRange`, `glBindBufferBase`, `glTransformFeedbackVaryings`, `glGetTransformFeedbackVarying`, `glVertexAttribIPointer`, `glGetVertexAttribIiv`, `glGetVertexAttribIuiv`, `glVertexAttribI4i`, `glVertexAttribI4ui`, `glVertexAttribI4iv`, `glVertexAttribI4uiv`, `glGetUniformuiv`, `glGetFragDataLocation`, `glUniform1ui`, `glUniform2ui`, `glUniform3ui`, `glUniform4ui`, `glUniform1uiv`, `glUniform2uiv`, `glUniform3uiv`, `glUniform4uiv`, `glClearBufferiv`, `glClearBufferuiv`, `glClearBufferfv`, `glClearBufferfi`, `glGetStringi`, `glCopyBufferSubData`, `glGetUniformIndices`, `glGetActiveUniformsiv`, `glGetUniformBlockIndex`, `glGetActiveUniformBlockiv`, `glGetActiveUniformBlockName`, `glUniformBlockBinding`, `glDrawArraysInstanced`, `glDrawElementsInstanced`, `glFenceSync`, `glIsSync`, `glDeleteSync`, `glClientWaitSync`, `glWaitSync`, `glGetInteger64v`, `glGetSynciv`, `glGetInteger64i_v`, `glGetBufferParameteri64v`, `glGenSamplers`, `glDeleteSamplers`, `glIsSampler`, `glBindSampler`, `glSamplerParameteri`, `glSamplerParameteriv`, `glSamplerParameterf`, `glSamplerParameterfv`, `glGetSamplerParameteriv`, `glGetSamplerParameterfv`, `glVertexAttribDivisor`, `glBindTransformFeedback`, `glDeleteTransformFeedbacks`, `glGenTransformFeedbacks`, `glIsTransformFeedback`, `glPauseTransformFeedback`, `glResumeTransformFeedback`, `glGetProgramBinary`, `glProgramBinary`, `glProgramParameteri`, `glInvalidateFramebuffer`, `glInvalidateSubFramebuffer`, `glTexStorage2D`, `glTexStorage3D`, `glGetInternalformativ`

</details>

<details>
<summary><b>OpenGL ES 3.1, funções novas</b> (68)</summary>

`glDispatchCompute`, `glDispatchComputeIndirect`, `glDrawArraysIndirect`, `glDrawElementsIndirect`, `glFramebufferParameteri`, `glGetFramebufferParameteriv`, `glGetProgramInterfaceiv`, `glGetProgramResourceIndex`, `glGetProgramResourceName`, `glGetProgramResourceiv`, `glGetProgramResourceLocation`, `glUseProgramStages`, `glActiveShaderProgram`, `glCreateShaderProgramv`, `glBindProgramPipeline`, `glDeleteProgramPipelines`, `glGenProgramPipelines`, `glIsProgramPipeline`, `glGetProgramPipelineiv`, `glProgramUniform1i`, `glProgramUniform2i`, `glProgramUniform3i`, `glProgramUniform4i`, `glProgramUniform1ui`, `glProgramUniform2ui`, `glProgramUniform3ui`, `glProgramUniform4ui`, `glProgramUniform1f`, `glProgramUniform2f`, `glProgramUniform3f`, `glProgramUniform4f`, `glProgramUniform1iv`, `glProgramUniform2iv`, `glProgramUniform3iv`, `glProgramUniform4iv`, `glProgramUniform1uiv`, `glProgramUniform2uiv`, `glProgramUniform3uiv`, `glProgramUniform4uiv`, `glProgramUniform1fv`, `glProgramUniform2fv`, `glProgramUniform3fv`, `glProgramUniform4fv`, `glProgramUniformMatrix2fv`, `glProgramUniformMatrix3fv`, `glProgramUniformMatrix4fv`, `glProgramUniformMatrix2x3fv`, `glProgramUniformMatrix3x2fv`, `glProgramUniformMatrix2x4fv`, `glProgramUniformMatrix4x2fv`, `glProgramUniformMatrix3x4fv`, `glProgramUniformMatrix4x3fv`, `glValidateProgramPipeline`, `glGetProgramPipelineInfoLog`, `glBindImageTexture`, `glGetBooleani_v`, `glMemoryBarrier`, `glMemoryBarrierByRegion`, `glTexStorage2DMultisample`, `glGetMultisamplefv`, `glSampleMaski`, `glGetTexLevelParameteriv`, `glGetTexLevelParameterfv`, `glBindVertexBuffer`, `glVertexAttribFormat`, `glVertexAttribIFormat`, `glVertexAttribBinding`, `glVertexBindingDivisor`

</details>

<details>
<summary><b>OpenGL ES 3.2, funções novas</b> (44)</summary>

`glBlendBarrier`, `glCopyImageSubData`, `glDebugMessageControl`, `glDebugMessageInsert`, `glDebugMessageCallback`, `glGetDebugMessageLog`, `glPushDebugGroup`, `glPopDebugGroup`, `glObjectLabel`, `glGetObjectLabel`, `glObjectPtrLabel`, `glGetObjectPtrLabel`, `glGetPointerv`, `glEnablei`, `glDisablei`, `glBlendEquationi`, `glBlendEquationSeparatei`, `glBlendFunci`, `glBlendFuncSeparatei`, `glColorMaski`, `glIsEnabledi`, `glDrawElementsBaseVertex`, `glDrawRangeElementsBaseVertex`, `glDrawElementsInstancedBaseVertex`, `glFramebufferTexture`, `glPrimitiveBoundingBox`, `glGetGraphicsResetStatus`, `glReadnPixels`, `glGetnUniformfv`, `glGetnUniformiv`, `glGetnUniformuiv`, `glMinSampleShading`, `glPatchParameteri`, `glTexParameterIiv`, `glTexParameterIuiv`, `glGetTexParameterIiv`, `glGetTexParameterIuiv`, `glSamplerParameterIiv`, `glSamplerParameterIuiv`, `glGetSamplerParameterIiv`, `glGetSamplerParameterIuiv`, `glTexBuffer`, `glTexBufferRange`, `glTexStorage3DMultisample`

</details>

<details>
<summary><b>OpenGL ES 2 e 3: extensões</b> (274)</summary>

- **GL_KHR_blend_equation_advanced**: `glBlendBarrierKHR`
- **GL_KHR_blend_equation_advanced_coherent**
- **GL_KHR_context_flush_control**
- **GL_KHR_debug**: `glDebugMessageControlKHR`, `glDebugMessageInsertKHR`, `glDebugMessageCallbackKHR`, `glGetDebugMessageLogKHR`, `glPushDebugGroupKHR`, `glPopDebugGroupKHR`, `glObjectLabelKHR`, `glGetObjectLabelKHR`, `glObjectPtrLabelKHR`, `glGetObjectPtrLabelKHR`, `glGetPointervKHR`
- **GL_KHR_no_error**
- **GL_KHR_parallel_shader_compile**: `glMaxShaderCompilerThreadsKHR`
- **GL_KHR_robust_buffer_access_behavior**
- **GL_KHR_robustness**: `glGetGraphicsResetStatusKHR`, `glReadnPixelsKHR`, `glGetnUniformfvKHR`, `glGetnUniformivKHR`, `glGetnUniformuivKHR`
- **GL_KHR_texture_compression_astc_hdr**
- **GL_KHR_texture_compression_astc_ldr**
- **GL_KHR_texture_compression_astc_sliced_3d**
- **GL_OES_EGL_image**: `glEGLImageTargetTexture2DOES`, `glEGLImageTargetRenderbufferStorageOES`
- **GL_OES_EGL_image_external**
- **GL_OES_EGL_image_external_essl3**
- **GL_OES_compressed_ETC1_RGB8_sub_texture**
- **GL_OES_compressed_ETC1_RGB8_texture**
- **GL_OES_compressed_paletted_texture**
- **GL_OES_copy_image**: `glCopyImageSubDataOES`
- **GL_OES_depth24**
- **GL_OES_depth32**
- **GL_OES_depth_texture**
- **GL_OES_draw_buffers_indexed**: `glEnableiOES`, `glDisableiOES`, `glBlendEquationiOES`, `glBlendEquationSeparateiOES`, `glBlendFunciOES`, `glBlendFuncSeparateiOES`, `glColorMaskiOES`, `glIsEnablediOES`
- **GL_OES_draw_elements_base_vertex**: `glDrawElementsBaseVertexOES`, `glDrawRangeElementsBaseVertexOES`, `glDrawElementsInstancedBaseVertexOES`, `glMultiDrawElementsBaseVertexEXT`
- **GL_OES_element_index_uint**
- **GL_OES_fbo_render_mipmap**
- **GL_OES_fragment_precision_high**
- **GL_OES_geometry_point_size**
- **GL_OES_geometry_shader**: `glFramebufferTextureOES`
- **GL_OES_get_program_binary**: `glGetProgramBinaryOES`, `glProgramBinaryOES`
- **GL_OES_gpu_shader5**
- **GL_OES_mapbuffer**: `glMapBufferOES`, `glUnmapBufferOES`, `glGetBufferPointervOES`
- **GL_OES_packed_depth_stencil**
- **GL_OES_primitive_bounding_box**: `glPrimitiveBoundingBoxOES`
- **GL_OES_required_internalformat**
- **GL_OES_rgb8_rgba8**
- **GL_OES_sample_shading**: `glMinSampleShadingOES`
- **GL_OES_sample_variables**
- **GL_OES_shader_image_atomic**
- **GL_OES_shader_io_blocks**
- **GL_OES_shader_multisample_interpolation**
- **GL_OES_standard_derivatives**
- **GL_OES_stencil1**
- **GL_OES_stencil4**
- **GL_OES_surfaceless_context**
- **GL_OES_tessellation_point_size**
- **GL_OES_tessellation_shader**: `glPatchParameteriOES`
- **GL_OES_texture_3D**: `glTexImage3DOES`, `glTexSubImage3DOES`, `glCopyTexSubImage3DOES`, `glCompressedTexImage3DOES`, `glCompressedTexSubImage3DOES`, `glFramebufferTexture3DOES`
- **GL_OES_texture_border_clamp**: `glTexParameterIivOES`, `glTexParameterIuivOES`, `glGetTexParameterIivOES`, `glGetTexParameterIuivOES`, `glSamplerParameterIivOES`, `glSamplerParameterIuivOES`, `glGetSamplerParameterIivOES`, `glGetSamplerParameterIuivOES`
- **GL_OES_texture_buffer**: `glTexBufferOES`, `glTexBufferRangeOES`
- **GL_OES_texture_compression_astc**
- **GL_OES_texture_cube_map_array**
- **GL_OES_texture_float**
- **GL_OES_texture_float_linear**
- **GL_OES_texture_half_float**
- **GL_OES_texture_half_float_linear**
- **GL_OES_texture_npot**
- **GL_OES_texture_stencil8**
- **GL_OES_texture_storage_multisample_2d_array**: `glTexStorage3DMultisampleOES`
- **GL_OES_texture_view**: `glTextureViewOES`
- **GL_OES_vertex_array_object**: `glBindVertexArrayOES`, `glDeleteVertexArraysOES`, `glGenVertexArraysOES`, `glIsVertexArrayOES`
- **GL_OES_vertex_half_float**
- **GL_OES_vertex_type_10_10_10_2**
- **GL_OES_viewport_array**: `glViewportArrayvOES`, `glViewportIndexedfOES`, `glViewportIndexedfvOES`, `glScissorArrayvOES`, `glScissorIndexedOES`, `glScissorIndexedvOES`, `glDepthRangeArrayfvOES`, `glDepthRangeIndexedfOES`, `glGetFloati_vOES`
- **GL_AMD_compressed_3DC_texture**
- **GL_AMD_compressed_ATC_texture**
- **GL_AMD_performance_monitor**: `glGetPerfMonitorGroupsAMD`, `glGetPerfMonitorCountersAMD`, `glGetPerfMonitorGroupStringAMD`, `glGetPerfMonitorCounterStringAMD`, `glGetPerfMonitorCounterInfoAMD`, `glGenPerfMonitorsAMD`, `glDeletePerfMonitorsAMD`, `glSelectPerfMonitorCountersAMD`, `glBeginPerfMonitorAMD`, `glEndPerfMonitorAMD`, `glGetPerfMonitorCounterDataAMD`
- **GL_AMD_program_binary_Z400**
- **GL_ANDROID_extension_pack_es31a**
- **GL_ANGLE_depth_texture**
- **GL_ANGLE_framebuffer_blit**: `glBlitFramebufferANGLE`
- **GL_ANGLE_framebuffer_multisample**: `glRenderbufferStorageMultisampleANGLE`
- **GL_ANGLE_instanced_arrays**: `glDrawArraysInstancedANGLE`, `glDrawElementsInstancedANGLE`, `glVertexAttribDivisorANGLE`
- **GL_ANGLE_pack_reverse_row_order**
- **GL_ANGLE_program_binary**
- **GL_ANGLE_texture_compression_dxt3**
- **GL_ANGLE_texture_compression_dxt5**
- **GL_ANGLE_texture_usage**
- **GL_ANGLE_translated_shader_source**: `glGetTranslatedShaderSourceANGLE`
- **GL_APPLE_clip_distance**
- **GL_APPLE_color_buffer_packed_float**
- **GL_APPLE_copy_texture_levels**: `glCopyTextureLevelsAPPLE`
- **GL_APPLE_framebuffer_multisample**: `glRenderbufferStorageMultisampleAPPLE`, `glResolveMultisampleFramebufferAPPLE`
- **GL_APPLE_rgb_422**
- **GL_APPLE_sync**: `glFenceSyncAPPLE`, `glIsSyncAPPLE`, `glDeleteSyncAPPLE`, `glClientWaitSyncAPPLE`, `glWaitSyncAPPLE`, `glGetInteger64vAPPLE`, `glGetSyncivAPPLE`
- **GL_APPLE_texture_format_BGRA8888**
- **GL_APPLE_texture_max_level**
- **GL_APPLE_texture_packed_float**
- **GL_ARM_mali_program_binary**
- **GL_ARM_mali_shader_binary**
- **GL_ARM_rgba8**
- **GL_ARM_shader_framebuffer_fetch**
- **GL_ARM_shader_framebuffer_fetch_depth_stencil**
- **GL_DMP_program_binary**
- **GL_DMP_shader_binary**
- **GL_EXT_EGL_image_array**
- **GL_EXT_EGL_image_storage**: `glEGLImageTargetTexStorageEXT`, `glEGLImageTargetTextureStorageEXT`
- **GL_EXT_YUV_target**
- **GL_EXT_base_instance**: `glDrawArraysInstancedBaseInstanceEXT`, `glDrawElementsInstancedBaseInstanceEXT`, `glDrawElementsInstancedBaseVertexBaseInstanceEXT`
- **GL_EXT_blend_func_extended**: `glBindFragDataLocationIndexedEXT`, `glBindFragDataLocationEXT`, `glGetProgramResourceLocationIndexEXT`, `glGetFragDataIndexEXT`
- **GL_EXT_blend_minmax**
- **GL_EXT_buffer_storage**: `glBufferStorageEXT`
- **GL_EXT_clear_texture**: `glClearTexImageEXT`, `glClearTexSubImageEXT`
- **GL_EXT_clip_control**: `glClipControlEXT`
- **GL_EXT_clip_cull_distance**
- **GL_EXT_color_buffer_float**
- **GL_EXT_color_buffer_half_float**
- **GL_EXT_conservative_depth**
- **GL_EXT_copy_image**: `glCopyImageSubDataEXT`
- **GL_EXT_debug_label**: `glLabelObjectEXT`, `glGetObjectLabelEXT`
- **GL_EXT_debug_marker**: `glInsertEventMarkerEXT`, `glPushGroupMarkerEXT`, `glPopGroupMarkerEXT`
- **GL_EXT_discard_framebuffer**: `glDiscardFramebufferEXT`
- **GL_EXT_disjoint_timer_query**: `glGenQueriesEXT`, `glDeleteQueriesEXT`, `glIsQueryEXT`, `glBeginQueryEXT`, `glEndQueryEXT`, `glQueryCounterEXT`, `glGetQueryivEXT`, `glGetQueryObjectivEXT`, `glGetQueryObjectuivEXT`, `glGetQueryObjecti64vEXT`, `glGetQueryObjectui64vEXT`
- **GL_EXT_draw_buffers**: `glDrawBuffersEXT`
- **GL_EXT_draw_buffers_indexed**: `glEnableiEXT`, `glDisableiEXT`, `glBlendEquationiEXT`, `glBlendEquationSeparateiEXT`, `glBlendFunciEXT`, `glBlendFuncSeparateiEXT`, `glColorMaskiEXT`, `glIsEnablediEXT`
- **GL_EXT_draw_elements_base_vertex**: `glDrawElementsBaseVertexEXT`, `glDrawRangeElementsBaseVertexEXT`, `glDrawElementsInstancedBaseVertexEXT`
- **GL_EXT_draw_instanced**: `glDrawArraysInstancedEXT`, `glDrawElementsInstancedEXT`
- **GL_EXT_draw_transform_feedback**: `glDrawTransformFeedbackEXT`, `glDrawTransformFeedbackInstancedEXT`
- **GL_EXT_external_buffer**: `glBufferStorageExternalEXT`, `glNamedBufferStorageExternalEXT`
- **GL_EXT_float_blend**
- **GL_EXT_geometry_point_size**
- **GL_EXT_geometry_shader**: `glFramebufferTextureEXT`
- **GL_EXT_gpu_shader5**
- **GL_EXT_instanced_arrays**: `glVertexAttribDivisorEXT`
- **GL_EXT_map_buffer_range**: `glMapBufferRangeEXT`, `glFlushMappedBufferRangeEXT`
- **GL_EXT_memory_object**: `glGetUnsignedBytevEXT`, `glGetUnsignedBytei_vEXT`, `glDeleteMemoryObjectsEXT`, `glIsMemoryObjectEXT`, `glCreateMemoryObjectsEXT`, `glMemoryObjectParameterivEXT`, `glGetMemoryObjectParameterivEXT`, `glTexStorageMem2DEXT`, `glTexStorageMem2DMultisampleEXT`, `glTexStorageMem3DEXT`, `glTexStorageMem3DMultisampleEXT`, `glBufferStorageMemEXT`, `glTextureStorageMem2DEXT`, `glTextureStorageMem2DMultisampleEXT`, `glTextureStorageMem3DEXT`, `glTextureStorageMem3DMultisampleEXT`, `glNamedBufferStorageMemEXT`
- **GL_EXT_memory_object_fd**: `glImportMemoryFdEXT`
- **GL_EXT_memory_object_win32**: `glImportMemoryWin32HandleEXT`, `glImportMemoryWin32NameEXT`
- **GL_EXT_multi_draw_arrays**: `glMultiDrawArraysEXT`, `glMultiDrawElementsEXT`
- **GL_EXT_multi_draw_indirect**: `glMultiDrawArraysIndirectEXT`, `glMultiDrawElementsIndirectEXT`
- **GL_EXT_multisampled_compatibility**
- **GL_EXT_multisampled_render_to_texture**: `glRenderbufferStorageMultisampleEXT`, `glFramebufferTexture2DMultisampleEXT`
- **GL_EXT_multiview_draw_buffers**: `glReadBufferIndexedEXT`, `glDrawBuffersIndexedEXT`, `glGetIntegeri_vEXT`
- **GL_EXT_occlusion_query_boolean**
- **GL_EXT_polygon_offset_clamp**: `glPolygonOffsetClampEXT`
- **GL_EXT_post_depth_coverage**
- **GL_EXT_primitive_bounding_box**: `glPrimitiveBoundingBoxEXT`
- **GL_EXT_protected_textures**
- **GL_EXT_pvrtc_sRGB**
- **GL_EXT_raster_multisample**: `glRasterSamplesEXT`
- **GL_EXT_read_format_bgra**
- **GL_EXT_render_snorm**
- **GL_EXT_robustness**: `glGetGraphicsResetStatusEXT`, `glReadnPixelsEXT`, `glGetnUniformfvEXT`, `glGetnUniformivEXT`
- **GL_EXT_sRGB**
- **GL_EXT_sRGB_write_control**
- **GL_EXT_semaphore**: `glGenSemaphoresEXT`, `glDeleteSemaphoresEXT`, `glIsSemaphoreEXT`, `glSemaphoreParameterui64vEXT`, `glGetSemaphoreParameterui64vEXT`, `glWaitSemaphoreEXT`, `glSignalSemaphoreEXT`
- **GL_EXT_semaphore_fd**: `glImportSemaphoreFdEXT`
- **GL_EXT_semaphore_win32**: `glImportSemaphoreWin32HandleEXT`, `glImportSemaphoreWin32NameEXT`
- **GL_EXT_separate_shader_objects**: `glActiveShaderProgramEXT`, `glBindProgramPipelineEXT`, `glCreateShaderProgramvEXT`, `glDeleteProgramPipelinesEXT`, `glGenProgramPipelinesEXT`, `glGetProgramPipelineInfoLogEXT`, `glGetProgramPipelineivEXT`, `glIsProgramPipelineEXT`, `glProgramParameteriEXT`, `glProgramUniform1fEXT`, `glProgramUniform1fvEXT`, `glProgramUniform1iEXT`, `glProgramUniform1ivEXT`, `glProgramUniform2fEXT`, `glProgramUniform2fvEXT`, `glProgramUniform2iEXT`, `glProgramUniform2ivEXT`, `glProgramUniform3fEXT`, `glProgramUniform3fvEXT`, `glProgramUniform3iEXT`, `glProgramUniform3ivEXT`, `glProgramUniform4fEXT`, `glProgramUniform4fvEXT`, `glProgramUniform4iEXT`, `glProgramUniform4ivEXT`, `glProgramUniformMatrix2fvEXT`, `glProgramUniformMatrix3fvEXT`, `glProgramUniformMatrix4fvEXT`, `glUseProgramStagesEXT`, `glValidateProgramPipelineEXT`, `glProgramUniform1uiEXT`, `glProgramUniform2uiEXT`, `glProgramUniform3uiEXT`, `glProgramUniform4uiEXT`, `glProgramUniform1uivEXT`, `glProgramUniform2uivEXT`, `glProgramUniform3uivEXT`, `glProgramUniform4uivEXT`, `glProgramUniformMatrix2x3fvEXT`, `glProgramUniformMatrix3x2fvEXT`, `glProgramUniformMatrix2x4fvEXT`, `glProgramUniformMatrix4x2fvEXT`, `glProgramUniformMatrix3x4fvEXT`, `glProgramUniformMatrix4x3fvEXT`
- **GL_EXT_shader_framebuffer_fetch**
- **GL_EXT_shader_framebuffer_fetch_non_coherent**: `glFramebufferFetchBarrierEXT`
- **GL_EXT_shader_group_vote**
- **GL_EXT_shader_implicit_conversions**
- **GL_EXT_shader_integer_mix**
- **GL_EXT_shader_io_blocks**
- **GL_EXT_shader_non_constant_global_initializers**
- **GL_EXT_shader_pixel_local_storage**
- **GL_EXT_shader_pixel_local_storage2**: `glFramebufferPixelLocalStorageSizeEXT`, `glGetFramebufferPixelLocalStorageSizeEXT`, `glClearPixelLocalStorageuiEXT`
- **GL_EXT_shader_texture_lod**
- **GL_EXT_shadow_samplers**
- **GL_EXT_sparse_texture**: `glTexPageCommitmentEXT`
- **GL_EXT_sparse_texture2**
- **GL_EXT_tessellation_point_size**
- **GL_EXT_tessellation_shader**: `glPatchParameteriEXT`
- **GL_EXT_texture_border_clamp**: `glTexParameterIivEXT`, `glTexParameterIuivEXT`, `glGetTexParameterIivEXT`, `glGetTexParameterIuivEXT`, `glSamplerParameterIivEXT`, `glSamplerParameterIuivEXT`, `glGetSamplerParameterIivEXT`, `glGetSamplerParameterIuivEXT`
- **GL_EXT_texture_buffer**: `glTexBufferEXT`, `glTexBufferRangeEXT`
- **GL_EXT_texture_compression_astc_decode_mode**
- **GL_EXT_texture_compression_bptc**
- **GL_EXT_texture_compression_dxt1**
- **GL_EXT_texture_compression_rgtc**
- **GL_EXT_texture_compression_s3tc**
- **GL_EXT_texture_compression_s3tc_srgb**
- **GL_EXT_texture_cube_map_array**
- **GL_EXT_texture_filter_anisotropic**
- **GL_EXT_texture_filter_minmax**
- **GL_EXT_texture_format_BGRA8888**
- **GL_EXT_texture_format_sRGB_override**
- **GL_EXT_texture_mirror_clamp_to_edge**
- **GL_EXT_texture_norm16**
- **GL_EXT_texture_rg**
- **GL_EXT_texture_sRGB_R8**
- **GL_EXT_texture_sRGB_RG8**
- **GL_EXT_texture_sRGB_decode**
- **GL_EXT_texture_storage**: `glTexStorage1DEXT`, `glTexStorage2DEXT`, `glTexStorage3DEXT`, `glTextureStorage1DEXT`, `glTextureStorage2DEXT`, `glTextureStorage3DEXT`
- **GL_EXT_texture_type_2_10_10_10_REV**
- **GL_EXT_texture_view**: `glTextureViewEXT`
- **GL_EXT_unpack_subimage**
- **GL_EXT_win32_keyed_mutex**: `glAcquireKeyedMutexWin32EXT`, `glReleaseKeyedMutexWin32EXT`
- **GL_EXT_window_rectangles**: `glWindowRectanglesEXT`
- **GL_FJ_shader_binary_GCCSO**
- **GL_IMG_bindless_texture**: `glGetTextureHandleIMG`, `glGetTextureSamplerHandleIMG`, `glUniformHandleui64IMG`, `glUniformHandleui64vIMG`, `glProgramUniformHandleui64IMG`, `glProgramUniformHandleui64vIMG`
- **GL_IMG_framebuffer_downsample**: `glFramebufferTexture2DDownsampleIMG`, `glFramebufferTextureLayerDownsampleIMG`
- **GL_IMG_multisampled_render_to_texture**: `glRenderbufferStorageMultisampleIMG`, `glFramebufferTexture2DMultisampleIMG`
- **GL_IMG_program_binary**
- **GL_IMG_read_format**
- **GL_IMG_shader_binary**
- **GL_IMG_texture_compression_pvrtc**
- **GL_IMG_texture_compression_pvrtc2**
- **GL_IMG_texture_filter_cubic**
- **GL_INTEL_blackhole_render**
- **GL_INTEL_conservative_rasterization**
- **GL_INTEL_framebuffer_CMAA**: `glApplyFramebufferAttachmentCMAAINTEL`
- **GL_INTEL_performance_query**: `glBeginPerfQueryINTEL`, `glCreatePerfQueryINTEL`, `glDeletePerfQueryINTEL`, `glEndPerfQueryINTEL`, `glGetFirstPerfQueryIdINTEL`, `glGetNextPerfQueryIdINTEL`, `glGetPerfCounterInfoINTEL`, `glGetPerfQueryDataINTEL`, `glGetPerfQueryIdByNameINTEL`, `glGetPerfQueryInfoINTEL`
- **GL_MESA_program_binary_formats**
- **GL_MESA_shader_integer_functions**
- **GL_NVX_blend_equation_advanced_multi_draw_buffers**
- **GL_NV_bindless_texture**: `glGetTextureHandleNV`, `glGetTextureSamplerHandleNV`, `glMakeTextureHandleResidentNV`, `glMakeTextureHandleNonResidentNV`, `glGetImageHandleNV`, `glMakeImageHandleResidentNV`, `glMakeImageHandleNonResidentNV`, `glUniformHandleui64NV`, `glUniformHandleui64vNV`, `glProgramUniformHandleui64NV`, `glProgramUniformHandleui64vNV`, `glIsTextureHandleResidentNV`, `glIsImageHandleResidentNV`
- **GL_NV_blend_equation_advanced**: `glBlendParameteriNV`, `glBlendBarrierNV`
- **GL_NV_blend_equation_advanced_coherent**
- **GL_NV_blend_minmax_factor**
- **GL_NV_clip_space_w_scaling**: `glViewportPositionWScaleNV`
- **GL_NV_conditional_render**: `glBeginConditionalRenderNV`, `glEndConditionalRenderNV`
- **GL_NV_conservative_raster**: `glSubpixelPrecisionBiasNV`
- **GL_NV_conservative_raster_pre_snap**
- **GL_NV_conservative_raster_pre_snap_triangles**: `glConservativeRasterParameteriNV`
- **GL_NV_copy_buffer**: `glCopyBufferSubDataNV`
- **GL_NV_coverage_sample**: `glCoverageMaskNV`, `glCoverageOperationNV`
- **GL_NV_depth_nonlinear**
- **GL_NV_draw_buffers**: `glDrawBuffersNV`
- **GL_NV_draw_instanced**: `glDrawArraysInstancedNV`, `glDrawElementsInstancedNV`
- **GL_NV_draw_vulkan_image**: `glDrawVkImageNV`, `glGetVkProcAddrNV`, `glWaitVkSemaphoreNV`, `glSignalVkSemaphoreNV`, `glSignalVkFenceNV`
- **GL_NV_explicit_attrib_location**
- **GL_NV_fbo_color_attachments**
- **GL_NV_fence**: `glDeleteFencesNV`, `glGenFencesNV`, `glIsFenceNV`, `glTestFenceNV`, `glGetFenceivNV`, `glFinishFenceNV`, `glSetFenceNV`
- **GL_NV_fill_rectangle**
- **GL_NV_fragment_coverage_to_color**: `glFragmentCoverageColorNV`
- **GL_NV_fragment_shader_interlock**
- **GL_NV_framebuffer_blit**: `glBlitFramebufferNV`
- **GL_NV_framebuffer_mixed_samples**: `glCoverageModulationTableNV`, `glGetCoverageModulationTableNV`, `glCoverageModulationNV`
- **GL_NV_framebuffer_multisample**: `glRenderbufferStorageMultisampleNV`
- **GL_NV_generate_mipmap_sRGB**
- **GL_NV_geometry_shader_passthrough**
- **GL_NV_gpu_shader5**: `glUniform1i64NV`, `glUniform2i64NV`, `glUniform3i64NV`, `glUniform4i64NV`, `glUniform1i64vNV`, `glUniform2i64vNV`, `glUniform3i64vNV`, `glUniform4i64vNV`, `glUniform1ui64NV`, `glUniform2ui64NV`, `glUniform3ui64NV`, `glUniform4ui64NV`, `glUniform1ui64vNV`, `glUniform2ui64vNV`, `glUniform3ui64vNV`, `glUniform4ui64vNV`, `glGetUniformi64vNV`, `glProgramUniform1i64NV`, `glProgramUniform2i64NV`, `glProgramUniform3i64NV`, `glProgramUniform4i64NV`, `glProgramUniform1i64vNV`, `glProgramUniform2i64vNV`, `glProgramUniform3i64vNV`, `glProgramUniform4i64vNV`, `glProgramUniform1ui64NV`, `glProgramUniform2ui64NV`, `glProgramUniform3ui64NV`, `glProgramUniform4ui64NV`, `glProgramUniform1ui64vNV`, `glProgramUniform2ui64vNV`, `glProgramUniform3ui64vNV`, `glProgramUniform4ui64vNV`
- **GL_NV_image_formats**
- **GL_NV_instanced_arrays**: `glVertexAttribDivisorNV`
- **GL_NV_internalformat_sample_query**: `glGetInternalformatSampleivNV`
- **GL_NV_non_square_matrices**: `glUniformMatrix2x3fvNV`, `glUniformMatrix3x2fvNV`, `glUniformMatrix2x4fvNV`, `glUniformMatrix4x2fvNV`, `glUniformMatrix3x4fvNV`, `glUniformMatrix4x3fvNV`
- **GL_NV_path_rendering**: `glGenPathsNV`, `glDeletePathsNV`, `glIsPathNV`, `glPathCommandsNV`, `glPathCoordsNV`, `glPathSubCommandsNV`, `glPathSubCoordsNV`, `glPathStringNV`, `glPathGlyphsNV`, `glPathGlyphRangeNV`, `glWeightPathsNV`, `glCopyPathNV`, `glInterpolatePathsNV`, `glTransformPathNV`, `glPathParameterivNV`, `glPathParameteriNV`, `glPathParameterfvNV`, `glPathParameterfNV`, `glPathDashArrayNV`, `glPathStencilFuncNV`, `glPathStencilDepthOffsetNV`, `glStencilFillPathNV`, `glStencilStrokePathNV`, `glStencilFillPathInstancedNV`, `glStencilStrokePathInstancedNV`, `glPathCoverDepthFuncNV`, `glCoverFillPathNV`, `glCoverStrokePathNV`, `glCoverFillPathInstancedNV`, `glCoverStrokePathInstancedNV`, `glGetPathParameterivNV`, `glGetPathParameterfvNV`, `glGetPathCommandsNV`, `glGetPathCoordsNV`, `glGetPathDashArrayNV`, `glGetPathMetricsNV`, `glGetPathMetricRangeNV`, `glGetPathSpacingNV`, `glIsPointInFillPathNV`, `glIsPointInStrokePathNV`, `glGetPathLengthNV`, `glPointAlongPathNV`, `glMatrixLoad3x2fNV`, `glMatrixLoad3x3fNV`, `glMatrixLoadTranspose3x3fNV`, `glMatrixMult3x2fNV`, `glMatrixMult3x3fNV`, `glMatrixMultTranspose3x3fNV`, `glStencilThenCoverFillPathNV`, `glStencilThenCoverStrokePathNV`, `glStencilThenCoverFillPathInstancedNV`, `glStencilThenCoverStrokePathInstancedNV`, `glPathGlyphIndexRangeNV`, `glPathGlyphIndexArrayNV`, `glPathMemoryGlyphIndexArrayNV`, `glProgramPathFragmentInputGenNV`, `glGetProgramResourcefvNV`, `glMatrixFrustumEXT`, `glMatrixLoadIdentityEXT`, `glMatrixLoadTransposefEXT`, `glMatrixLoadTransposedEXT`, `glMatrixLoadfEXT`, `glMatrixLoaddEXT`, `glMatrixMultTransposefEXT`, `glMatrixMultTransposedEXT`, `glMatrixMultfEXT`, `glMatrixMultdEXT`, `glMatrixOrthoEXT`, `glMatrixPopEXT`, `glMatrixPushEXT`, `glMatrixRotatefEXT`, `glMatrixRotatedEXT`, `glMatrixScalefEXT`, `glMatrixScaledEXT`, `glMatrixTranslatefEXT`, `glMatrixTranslatedEXT`
- **GL_NV_path_rendering_shared_edge**
- **GL_NV_pixel_buffer_object**
- **GL_NV_polygon_mode**: `glPolygonModeNV`
- **GL_NV_read_buffer**: `glReadBufferNV`
- **GL_NV_read_buffer_front**
- **GL_NV_read_depth**
- **GL_NV_read_depth_stencil**
- **GL_NV_read_stencil**
- **GL_NV_sRGB_formats**
- **GL_NV_sample_locations**: `glFramebufferSampleLocationsfvNV`, `glNamedFramebufferSampleLocationsfvNV`, `glResolveDepthValuesNV`
- **GL_NV_sample_mask_override_coverage**
- **GL_NV_shader_atomic_fp16_vector**
- **GL_NV_shader_noperspective_interpolation**
- **GL_NV_shadow_samplers_array**
- **GL_NV_shadow_samplers_cube**
- **GL_NV_stereo_view_rendering**
- **GL_NV_texture_border_clamp**
- **GL_NV_texture_compression_s3tc_update**
- **GL_NV_texture_npot_2D_mipmap**
- **GL_NV_viewport_array**: `glViewportArrayvNV`, `glViewportIndexedfNV`, `glViewportIndexedfvNV`, `glScissorArrayvNV`, `glScissorIndexedNV`, `glScissorIndexedvNV`, `glDepthRangeArrayfvNV`, `glDepthRangeIndexedfNV`, `glGetFloati_vNV`, `glEnableiNV`, `glDisableiNV`, `glIsEnablediNV`
- **GL_NV_viewport_array2**
- **GL_NV_viewport_swizzle**: `glViewportSwizzleNV`
- **GL_OVR_multiview**: `glFramebufferTextureMultiviewOVR`
- **GL_OVR_multiview2**
- **GL_OVR_multiview_multisampled_render_to_texture**: `glFramebufferTextureMultisampleMultiviewOVR`
- **GL_QCOM_alpha_test**: `glAlphaFuncQCOM`
- **GL_QCOM_binning_control**
- **GL_QCOM_driver_control**: `glGetDriverControlsQCOM`, `glGetDriverControlStringQCOM`, `glEnableDriverControlQCOM`, `glDisableDriverControlQCOM`
- **GL_QCOM_extended_get**: `glExtGetTexturesQCOM`, `glExtGetBuffersQCOM`, `glExtGetRenderbuffersQCOM`, `glExtGetFramebuffersQCOM`, `glExtGetTexLevelParameterivQCOM`, `glExtTexObjectStateOverrideiQCOM`, `glExtGetTexSubImageQCOM`, `glExtGetBufferPointervQCOM`
- **GL_QCOM_extended_get2**: `glExtGetShadersQCOM`, `glExtGetProgramsQCOM`, `glExtIsProgramBinaryQCOM`, `glExtGetProgramBinarySourceQCOM`
- **GL_QCOM_framebuffer_foveated**: `glFramebufferFoveationConfigQCOM`, `glFramebufferFoveationParametersQCOM`
- **GL_QCOM_perfmon_global_mode**
- **GL_QCOM_shader_framebuffer_fetch_noncoherent**: `glFramebufferFetchBarrierQCOM`
- **GL_QCOM_texture_foveated**: `glTextureFoveationParametersQCOM`
- **GL_QCOM_tiled_rendering**: `glStartTilingQCOM`, `glEndTilingQCOM`
- **GL_QCOM_writeonly_rendering**
- **GL_VIV_shader_binary**

</details>

<details>
<summary><b>OpenGL ES 1: extensões</b> (66)</summary>

- **GL_OES_EGL_image**: `glEGLImageTargetTexture2DOES`, `glEGLImageTargetRenderbufferStorageOES`
- **GL_OES_EGL_image_external**
- **GL_OES_blend_equation_separate**: `glBlendEquationSeparateOES`
- **GL_OES_blend_func_separate**: `glBlendFuncSeparateOES`
- **GL_OES_blend_subtract**: `glBlendEquationOES`
- **GL_OES_byte_coordinates**
- **GL_OES_compressed_ETC1_RGB8_sub_texture**
- **GL_OES_compressed_ETC1_RGB8_texture**
- **GL_OES_depth24**
- **GL_OES_depth32**
- **GL_OES_draw_texture**: `glDrawTexsOES`, `glDrawTexiOES`, `glDrawTexxOES`, `glDrawTexsvOES`, `glDrawTexivOES`, `glDrawTexxvOES`, `glDrawTexfOES`, `glDrawTexfvOES`
- **GL_OES_element_index_uint**
- **GL_OES_extended_matrix_palette**
- **GL_OES_fbo_render_mipmap**
- **GL_OES_fixed_point**: `glAlphaFuncxOES`, `glClearColorxOES`, `glClearDepthxOES`, `glClipPlanexOES`, `glColor4xOES`, `glDepthRangexOES`, `glFogxOES`, `glFogxvOES`, `glFrustumxOES`, `glGetClipPlanexOES`, `glGetFixedvOES`, `glGetTexEnvxvOES`, `glGetTexParameterxvOES`, `glLightModelxOES`, `glLightModelxvOES`, `glLightxOES`, `glLightxvOES`, `glLineWidthxOES`, `glLoadMatrixxOES`, `glMaterialxOES`, `glMaterialxvOES`, `glMultMatrixxOES`, `glMultiTexCoord4xOES`, `glNormal3xOES`, `glOrthoxOES`, `glPointParameterxvOES`, `glPointSizexOES`, `glPolygonOffsetxOES`, `glRotatexOES`, `glScalexOES`, `glTexEnvxOES`, `glTexEnvxvOES`, `glTexParameterxOES`, `glTexParameterxvOES`, `glTranslatexOES`, `glGetLightxvOES`, `glGetMaterialxvOES`, `glPointParameterxOES`, `glSampleCoveragexOES`, `glGetTexGenxvOES`, `glTexGenxOES`, `glTexGenxvOES`
- **GL_OES_framebuffer_object**: `glIsRenderbufferOES`, `glBindRenderbufferOES`, `glDeleteRenderbuffersOES`, `glGenRenderbuffersOES`, `glRenderbufferStorageOES`, `glGetRenderbufferParameterivOES`, `glIsFramebufferOES`, `glBindFramebufferOES`, `glDeleteFramebuffersOES`, `glGenFramebuffersOES`, `glCheckFramebufferStatusOES`, `glFramebufferRenderbufferOES`, `glFramebufferTexture2DOES`, `glGetFramebufferAttachmentParameterivOES`, `glGenerateMipmapOES`
- **GL_OES_mapbuffer**: `glMapBufferOES`, `glUnmapBufferOES`, `glGetBufferPointervOES`
- **GL_OES_matrix_get**
- **GL_OES_matrix_palette**: `glCurrentPaletteMatrixOES`, `glLoadPaletteFromModelViewMatrixOES`, `glMatrixIndexPointerOES`, `glWeightPointerOES`
- **GL_OES_packed_depth_stencil**
- **GL_OES_query_matrix**: `glQueryMatrixxOES`
- **GL_OES_required_internalformat**
- **GL_OES_rgb8_rgba8**
- **GL_OES_single_precision**: `glClearDepthfOES`, `glClipPlanefOES`, `glDepthRangefOES`, `glFrustumfOES`, `glGetClipPlanefOES`, `glOrthofOES`
- **GL_OES_stencil1**
- **GL_OES_stencil4**
- **GL_OES_stencil8**
- **GL_OES_stencil_wrap**
- **GL_OES_texture_cube_map**: `glTexGenfOES`, `glTexGenfvOES`, `glTexGeniOES`, `glTexGenivOES`, `glGetTexGenfvOES`, `glGetTexGenivOES`
- **GL_OES_texture_env_crossbar**
- **GL_OES_texture_mirrored_repeat**
- **GL_OES_vertex_array_object**: `glBindVertexArrayOES`, `glDeleteVertexArraysOES`, `glGenVertexArraysOES`, `glIsVertexArrayOES`
- **GL_AMD_compressed_3DC_texture**
- **GL_AMD_compressed_ATC_texture**
- **GL_APPLE_copy_texture_levels**: `glCopyTextureLevelsAPPLE`
- **GL_APPLE_framebuffer_multisample**: `glRenderbufferStorageMultisampleAPPLE`, `glResolveMultisampleFramebufferAPPLE`
- **GL_APPLE_sync**: `glFenceSyncAPPLE`, `glIsSyncAPPLE`, `glDeleteSyncAPPLE`, `glClientWaitSyncAPPLE`, `glWaitSyncAPPLE`, `glGetInteger64vAPPLE`, `glGetSyncivAPPLE`
- **GL_APPLE_texture_2D_limited_npot**
- **GL_APPLE_texture_format_BGRA8888**
- **GL_APPLE_texture_max_level**
- **GL_ARM_rgba8**
- **GL_EXT_blend_minmax**
- **GL_EXT_discard_framebuffer**: `glDiscardFramebufferEXT`
- **GL_EXT_map_buffer_range**: `glMapBufferRangeEXT`, `glFlushMappedBufferRangeEXT`
- **GL_EXT_multi_draw_arrays**: `glMultiDrawArraysEXT`, `glMultiDrawElementsEXT`
- **GL_EXT_multisampled_render_to_texture**: `glRenderbufferStorageMultisampleEXT`, `glFramebufferTexture2DMultisampleEXT`
- **GL_EXT_read_format_bgra**
- **GL_EXT_robustness**: `glGetGraphicsResetStatusEXT`, `glReadnPixelsEXT`, `glGetnUniformfvEXT`, `glGetnUniformivEXT`
- **GL_EXT_sRGB**
- **GL_EXT_texture_compression_dxt1**
- **GL_EXT_texture_filter_anisotropic**
- **GL_EXT_texture_format_BGRA8888**
- **GL_EXT_texture_lod_bias**
- **GL_EXT_texture_storage**: `glTexStorage1DEXT`, `glTexStorage2DEXT`, `glTexStorage3DEXT`, `glTextureStorage1DEXT`, `glTextureStorage2DEXT`, `glTextureStorage3DEXT`
- **GL_IMG_multisampled_render_to_texture**: `glRenderbufferStorageMultisampleIMG`, `glFramebufferTexture2DMultisampleIMG`
- **GL_IMG_read_format**
- **GL_IMG_texture_compression_pvrtc**
- **GL_IMG_texture_env_enhanced_fixed_function**
- **GL_IMG_user_clip_plane**: `glClipPlanefIMG`, `glClipPlanexIMG`
- **GL_NV_fence**: `glDeleteFencesNV`, `glGenFencesNV`, `glIsFenceNV`, `glTestFenceNV`, `glGetFenceivNV`, `glFinishFenceNV`, `glSetFenceNV`
- **GL_QCOM_driver_control**: `glGetDriverControlsQCOM`, `glGetDriverControlStringQCOM`, `glEnableDriverControlQCOM`, `glDisableDriverControlQCOM`
- **GL_QCOM_extended_get**: `glExtGetTexturesQCOM`, `glExtGetBuffersQCOM`, `glExtGetRenderbuffersQCOM`, `glExtGetFramebuffersQCOM`, `glExtGetTexLevelParameterivQCOM`, `glExtTexObjectStateOverrideiQCOM`, `glExtGetTexSubImageQCOM`, `glExtGetBufferPointervQCOM`
- **GL_QCOM_extended_get2**: `glExtGetShadersQCOM`, `glExtGetProgramsQCOM`, `glExtIsProgramBinaryQCOM`, `glExtGetProgramBinarySourceQCOM`
- **GL_QCOM_perfmon_global_mode**
- **GL_QCOM_tiled_rendering**: `glStartTilingQCOM`, `glEndTilingQCOM`
- **GL_QCOM_writeonly_rendering**

</details>

<details>
<summary><b>EGL 1.5</b> (44)</summary>

`eglChooseConfig`, `eglCopyBuffers`, `eglCreateContext`, `eglCreatePbufferSurface`, `eglCreatePixmapSurface`, `eglCreateWindowSurface`, `eglDestroyContext`, `eglDestroySurface`, `eglGetConfigAttrib`, `eglGetConfigs`, `eglGetCurrentDisplay`, `eglGetCurrentSurface`, `eglGetDisplay`, `eglGetError`, `eglGetProcAddress`, `eglInitialize`, `eglMakeCurrent`, `eglQueryContext`, `eglQueryString`, `eglQuerySurface`, `eglSwapBuffers`, `eglTerminate`, `eglWaitGL`, `eglWaitNative`, `eglBindTexImage`, `eglReleaseTexImage`, `eglSurfaceAttrib`, `eglSwapInterval`, `eglBindAPI`, `eglQueryAPI`, `eglCreatePbufferFromClientBuffer`, `eglReleaseThread`, `eglWaitClient`, `eglGetCurrentContext`, `eglCreateSync`, `eglDestroySync`, `eglClientWaitSync`, `eglGetSyncAttrib`, `eglCreateImage`, `eglDestroyImage`, `eglGetPlatformDisplay`, `eglCreatePlatformWindowSurface`, `eglCreatePlatformPixmapSurface`, `eglWaitSync`

</details>

<details>
<summary><b>EGL: extensões</b> (187)</summary>

- **EGL_KHR_cl_event**
- **EGL_KHR_cl_event2**: `eglCreateSync64KHR`
- **EGL_KHR_client_get_all_proc_addresses**
- **EGL_KHR_config_attribs**
- **EGL_KHR_context_flush_control**
- **EGL_KHR_create_context**
- **EGL_KHR_create_context_no_error**
- **EGL_KHR_debug**: `eglDebugMessageControlKHR`, `eglQueryDebugKHR`, `eglLabelObjectKHR`
- **EGL_KHR_display_reference**: `eglQueryDisplayAttribKHR`
- **EGL_KHR_fence_sync**: `eglCreateSyncKHR`, `eglDestroySyncKHR`, `eglClientWaitSyncKHR`, `eglGetSyncAttribKHR`
- **EGL_KHR_get_all_proc_addresses**
- **EGL_KHR_gl_colorspace**
- **EGL_KHR_gl_renderbuffer_image**
- **EGL_KHR_gl_texture_2D_image**
- **EGL_KHR_gl_texture_3D_image**
- **EGL_KHR_gl_texture_cubemap_image**
- **EGL_KHR_image**: `eglCreateImageKHR`, `eglDestroyImageKHR`
- **EGL_KHR_image_base**
- **EGL_KHR_image_pixmap**
- **EGL_KHR_lock_surface**: `eglLockSurfaceKHR`, `eglUnlockSurfaceKHR`
- **EGL_KHR_lock_surface2**
- **EGL_KHR_lock_surface3**: `eglQuerySurface64KHR`
- **EGL_KHR_mutable_render_buffer**
- **EGL_KHR_no_config_context**
- **EGL_KHR_partial_update**: `eglSetDamageRegionKHR`
- **EGL_KHR_platform_android**
- **EGL_KHR_platform_gbm**
- **EGL_KHR_platform_wayland**
- **EGL_KHR_platform_x11**
- **EGL_KHR_reusable_sync**: `eglSignalSyncKHR`
- **EGL_KHR_stream**: `eglCreateStreamKHR`, `eglDestroyStreamKHR`, `eglStreamAttribKHR`, `eglQueryStreamKHR`, `eglQueryStreamu64KHR`
- **EGL_KHR_stream_attrib**: `eglCreateStreamAttribKHR`, `eglSetStreamAttribKHR`, `eglQueryStreamAttribKHR`, `eglStreamConsumerAcquireAttribKHR`, `eglStreamConsumerReleaseAttribKHR`
- **EGL_KHR_stream_consumer_gltexture**: `eglStreamConsumerGLTextureExternalKHR`, `eglStreamConsumerAcquireKHR`, `eglStreamConsumerReleaseKHR`
- **EGL_KHR_stream_cross_process_fd**: `eglGetStreamFileDescriptorKHR`, `eglCreateStreamFromFileDescriptorKHR`
- **EGL_KHR_stream_fifo**: `eglQueryStreamTimeKHR`
- **EGL_KHR_stream_producer_aldatalocator**
- **EGL_KHR_stream_producer_eglsurface**: `eglCreateStreamProducerSurfaceKHR`
- **EGL_KHR_surfaceless_context**
- **EGL_KHR_swap_buffers_with_damage**: `eglSwapBuffersWithDamageKHR`
- **EGL_KHR_vg_parent_image**
- **EGL_KHR_wait_sync**: `eglWaitSyncKHR`
- **EGL_ANDROID_GLES_layers**
- **EGL_ANDROID_blob_cache**: `eglSetBlobCacheFuncsANDROID`
- **EGL_ANDROID_create_native_client_buffer**: `eglCreateNativeClientBufferANDROID`
- **EGL_ANDROID_framebuffer_target**
- **EGL_ANDROID_front_buffer_auto_refresh**
- **EGL_ANDROID_get_frame_timestamps**: `eglGetCompositorTimingSupportedANDROID`, `eglGetCompositorTimingANDROID`, `eglGetNextFrameIdANDROID`, `eglGetFrameTimestampSupportedANDROID`, `eglGetFrameTimestampsANDROID`
- **EGL_ANDROID_get_native_client_buffer**: `eglGetNativeClientBufferANDROID`
- **EGL_ANDROID_image_native_buffer**
- **EGL_ANDROID_native_fence_sync**: `eglDupNativeFenceFDANDROID`
- **EGL_ANDROID_presentation_time**: `eglPresentationTimeANDROID`
- **EGL_ANDROID_recordable**
- **EGL_ANDROID_telemetry_hint**
- **EGL_ANGLE_d3d_share_handle_client_buffer**
- **EGL_ANGLE_device_d3d**
- **EGL_ANGLE_query_surface_pointer**: `eglQuerySurfacePointerANGLE`
- **EGL_ANGLE_surface_d3d_texture_2d_share_handle**
- **EGL_ANGLE_sync_control_rate**: `eglGetMscRateANGLE`
- **EGL_ANGLE_window_fixed_size**
- **EGL_ARM_image_format**
- **EGL_ARM_implicit_external_sync**
- **EGL_ARM_pixmap_multisample_discard**
- **EGL_EXT_bind_to_front**
- **EGL_EXT_buffer_age**
- **EGL_EXT_client_extensions**
- **EGL_EXT_client_sync**: `eglClientSignalSyncEXT`
- **EGL_EXT_compositor**: `eglCompositorSetContextListEXT`, `eglCompositorSetContextAttributesEXT`, `eglCompositorSetWindowListEXT`, `eglCompositorSetWindowAttributesEXT`, `eglCompositorBindTexWindowEXT`, `eglCompositorSetSizeEXT`, `eglCompositorSwapPolicyEXT`
- **EGL_EXT_config_select_group**
- **EGL_EXT_create_context_robustness**
- **EGL_EXT_device_base**: `eglQueryDeviceAttribEXT`, `eglQueryDeviceStringEXT`, `eglQueryDevicesEXT`, `eglQueryDisplayAttribEXT`
- **EGL_EXT_device_drm**
- **EGL_EXT_device_drm_render_node**
- **EGL_EXT_device_enumeration**
- **EGL_EXT_device_openwf**
- **EGL_EXT_device_persistent_id**: `eglQueryDeviceBinaryEXT`
- **EGL_EXT_device_query**
- **EGL_EXT_device_query_name**
- **EGL_EXT_explicit_device**
- **EGL_EXT_gl_colorspace_bt2020_hlg**
- **EGL_EXT_gl_colorspace_bt2020_linear**
- **EGL_EXT_gl_colorspace_bt2020_pq**
- **EGL_EXT_gl_colorspace_display_p3**
- **EGL_EXT_gl_colorspace_display_p3_linear**
- **EGL_EXT_gl_colorspace_display_p3_passthrough**
- **EGL_EXT_gl_colorspace_scrgb**
- **EGL_EXT_gl_colorspace_scrgb_linear**
- **EGL_EXT_image_dma_buf_import**
- **EGL_EXT_image_dma_buf_import_modifiers**: `eglQueryDmaBufFormatsEXT`, `eglQueryDmaBufModifiersEXT`
- **EGL_EXT_image_gl_colorspace**
- **EGL_EXT_image_implicit_sync_control**
- **EGL_EXT_multiview_window**
- **EGL_EXT_output_base**: `eglGetOutputLayersEXT`, `eglGetOutputPortsEXT`, `eglOutputLayerAttribEXT`, `eglQueryOutputLayerAttribEXT`, `eglQueryOutputLayerStringEXT`, `eglOutputPortAttribEXT`, `eglQueryOutputPortAttribEXT`, `eglQueryOutputPortStringEXT`
- **EGL_EXT_output_drm**
- **EGL_EXT_output_openwf**
- **EGL_EXT_pixel_format_float**
- **EGL_EXT_platform_base**: `eglGetPlatformDisplayEXT`, `eglCreatePlatformWindowSurfaceEXT`, `eglCreatePlatformPixmapSurfaceEXT`
- **EGL_EXT_platform_device**
- **EGL_EXT_platform_wayland**
- **EGL_EXT_platform_x11**
- **EGL_EXT_platform_xcb**
- **EGL_EXT_present_opaque**
- **EGL_EXT_protected_content**
- **EGL_EXT_protected_surface**
- **EGL_EXT_query_reset_notification_strategy**
- **EGL_EXT_stream_consumer_egloutput**: `eglStreamConsumerOutputEXT`
- **EGL_EXT_surface_CTA861_3_metadata**
- **EGL_EXT_surface_SMPTE2086_metadata**
- **EGL_EXT_surface_compression**: `eglQuerySupportedCompressionRatesEXT`
- **EGL_EXT_swap_buffers_with_damage**: `eglSwapBuffersWithDamageEXT`
- **EGL_EXT_sync_reuse**: `eglUnsignalSyncEXT`
- **EGL_EXT_yuv_surface**
- **EGL_HI_clientpixmap**: `eglCreatePixmapSurfaceHI`
- **EGL_HI_colorformats**
- **EGL_IMG_context_priority**
- **EGL_IMG_image_plane_attribs**
- **EGL_MESA_drm_image**: `eglCreateDRMImageMESA`, `eglExportDRMImageMESA`
- **EGL_MESA_image_dma_buf_export**: `eglExportDMABUFImageQueryMESA`, `eglExportDMABUFImageMESA`
- **EGL_MESA_platform_gbm**
- **EGL_MESA_platform_surfaceless**
- **EGL_MESA_query_driver**: `eglGetDisplayDriverConfig`, `eglGetDisplayDriverName`
- **EGL_NOK_swap_region**: `eglSwapBuffersRegionNOK`
- **EGL_NOK_swap_region2**: `eglSwapBuffersRegion2NOK`
- **EGL_NOK_texture_from_pixmap**
- **EGL_NV_3dvision_surface**
- **EGL_NV_context_priority_realtime**
- **EGL_NV_coverage_sample**
- **EGL_NV_coverage_sample_resolve**
- **EGL_NV_cuda_event**
- **EGL_NV_depth_nonlinear**
- **EGL_NV_device_cuda**
- **EGL_NV_native_query**: `eglQueryNativeDisplayNV`, `eglQueryNativeWindowNV`, `eglQueryNativePixmapNV`
- **EGL_NV_post_convert_rounding**
- **EGL_NV_post_sub_buffer**: `eglPostSubBufferNV`
- **EGL_NV_quadruple_buffer**
- **EGL_NV_robustness_video_memory_purge**
- **EGL_NV_stream_consumer_eglimage**: `eglStreamImageConsumerConnectNV`, `eglQueryStreamConsumerEventNV`, `eglStreamAcquireImageNV`, `eglStreamReleaseImageNV`
- **EGL_NV_stream_consumer_eglimage_use_scanout_attrib**
- **EGL_NV_stream_consumer_gltexture_yuv**: `eglStreamConsumerGLTextureExternalAttribsNV`
- **EGL_NV_stream_cross_display**
- **EGL_NV_stream_cross_object**
- **EGL_NV_stream_cross_partition**
- **EGL_NV_stream_cross_process**
- **EGL_NV_stream_cross_system**
- **EGL_NV_stream_dma**
- **EGL_NV_stream_fifo_next**
- **EGL_NV_stream_fifo_synchronous**
- **EGL_NV_stream_flush**: `eglStreamFlushNV`
- **EGL_NV_stream_frame_limits**
- **EGL_NV_stream_metadata**: `eglQueryDisplayAttribNV`, `eglSetStreamMetadataNV`, `eglQueryStreamMetadataNV`
- **EGL_NV_stream_origin**
- **EGL_NV_stream_remote**
- **EGL_NV_stream_reset**: `eglResetStreamNV`
- **EGL_NV_stream_socket**
- **EGL_NV_stream_socket_inet**
- **EGL_NV_stream_socket_unix**
- **EGL_NV_stream_sync**: `eglCreateStreamSyncNV`
- **EGL_NV_sync**: `eglCreateFenceSyncNV`, `eglDestroySyncNV`, `eglFenceNV`, `eglClientWaitSyncNV`, `eglSignalSyncNV`, `eglGetSyncAttribNV`
- **EGL_NV_system_time**: `eglGetSystemTimeFrequencyNV`, `eglGetSystemTimeNV`
- **EGL_NV_triple_buffer**
- **EGL_QNX_image_native_buffer**
- **EGL_QNX_platform_screen**
- **EGL_TIZEN_image_native_buffer**
- **EGL_TIZEN_image_native_surface**
- **EGL_WL_bind_wayland_display**: `eglBindWaylandDisplayWL`, `eglUnbindWaylandDisplayWL`, `eglQueryWaylandBufferWL`
- **EGL_WL_create_wayland_buffer_from_image**: `eglCreateWaylandBufferFromImageWL`
- **EGL_ANGLE_robust_resource_initialization**
- **EGL_ANGLE_keyed_mutex**
- **EGL_ANGLE_d3d_texture_client_buffer**
- **EGL_ANGLE_software_display**
- **EGL_ANGLE_direct3d_display**
- **EGL_ANGLE_direct_composition**
- **EGL_ANGLE_platform_angle**
- **EGL_ANGLE_platform_angle_d3d**
- **EGL_ANGLE_platform_angle_opengl**
- **EGL_ANGLE_platform_angle_null**
- **EGL_ANGLE_platform_angle_vulkan**
- **EGL_ANGLE_platform_angle_context_virtualization**
- **EGL_ANGLE_flexible_surface_compatibility**: `eglCreateStreamProducerD3DTextureANGLE`, `eglStreamPostD3DTextureANGLE`
- **EGL_ANGLE_create_context_webgl_compatibility**
- **EGL_ANGLE_display_texture_share_group**
- **EGL_CHROMIUM_create_context_bind_generates_resource**
- **EGL_ANGLE_create_context_client_arrays**
- **EGL_ANGLE_device_creation**: `eglCreateDeviceANGLE`, `eglReleaseDeviceANGLE`
- **EGL_ANGLE_program_cache_control**: `eglProgramCacheGetAttribANGLE`, `eglProgramCacheQueryANGLE`, `eglProgramCachePopulateANGLE`, `eglProgramCacheResizeANGLE`
- **EGL_ANGLE_iosurface_client_buffer**
- **EGL_ANGLE_create_context_extensions_enabled**
- **EGL_ANGLE_feature_control**: `eglQueryStringiANGLE`, `eglQueryDisplayAttribANGLE`

</details>

<details>
<summary><b>ANGLE Metal: extensões GLES oferecidas neste Mac</b> (93)</summary>

`GL_ANGLE_client_arrays`, `GL_ANGLE_compressed_texture_etc`, `GL_ANGLE_depth_texture`, `GL_ANGLE_framebuffer_blit`, `GL_ANGLE_framebuffer_multisample`, `GL_ANGLE_get_serialized_context_string`, `GL_ANGLE_get_tex_level_parameter`, `GL_ANGLE_instanced_arrays`, `GL_ANGLE_memory_size`, `GL_ANGLE_multi_draw`, `GL_ANGLE_program_cache_control`, `GL_ANGLE_request_extension`, `GL_ANGLE_robust_client_memory`, `GL_ANGLE_texture_compression_dxt3`, `GL_ANGLE_texture_compression_dxt5`, `GL_ANGLE_translated_shader_source`, `GL_ARB_sync`, `GL_CHROMIUM_bind_generates_resource`, `GL_CHROMIUM_bind_uniform_location`, `GL_CHROMIUM_copy_texture`, `GL_CHROMIUM_lose_context`, `GL_EXT_blend_minmax`, `GL_EXT_color_buffer_float`, `GL_EXT_color_buffer_half_float`, `GL_EXT_debug_label`, `GL_EXT_debug_marker`, `GL_EXT_discard_framebuffer`, `GL_EXT_draw_buffers`, `GL_EXT_draw_buffers_indexed`, `GL_EXT_float_blend`, `GL_EXT_frag_depth`, `GL_EXT_instanced_arrays`, `GL_EXT_map_buffer_range`, `GL_EXT_multi_draw_indirect`, `GL_EXT_occlusion_query_boolean`, `GL_EXT_pvrtc_sRGB`, `GL_EXT_read_format_bgra`, `GL_EXT_robustness`, `GL_EXT_sRGB`, `GL_EXT_shader_texture_lod`, `GL_EXT_texture_compression_bptc`, `GL_EXT_texture_compression_dxt1`, `GL_EXT_texture_compression_rgtc`, `GL_EXT_texture_compression_s3tc_srgb`, `GL_EXT_texture_filter_anisotropic`, `GL_EXT_texture_format_BGRA8888`, `GL_EXT_texture_norm16`, `GL_EXT_texture_rg`, `GL_EXT_texture_sRGB_R8`, `GL_EXT_texture_sRGB_RG8`, `GL_EXT_texture_storage`, `GL_IMG_texture_compression_pvrtc`, `GL_KHR_debug`, `GL_KHR_parallel_shader_compile`, `GL_KHR_texture_compression_astc_hdr`, `GL_KHR_texture_compression_astc_ldr`, `GL_KHR_texture_compression_astc_sliced_3d`, `GL_NV_fence`, `GL_NV_framebuffer_blit`, `GL_NV_pixel_buffer_object`, `GL_OES_EGL_image`, `GL_OES_EGL_sync`, `GL_OES_compressed_EAC_R11_signed_texture`, `GL_OES_compressed_EAC_R11_unsigned_texture`, `GL_OES_compressed_EAC_RG11_signed_texture`, `GL_OES_compressed_EAC_RG11_unsigned_texture`, `GL_OES_compressed_ETC1_RGB8_texture`, `GL_OES_compressed_ETC2_RGB8_texture`, `GL_OES_compressed_ETC2_RGBA8_texture`, `GL_OES_compressed_ETC2_punchthroughA_RGBA8_texture`, `GL_OES_compressed_ETC2_punchthroughA_sRGB8_alpha_texture`, `GL_OES_compressed_ETC2_sRGB8_alpha8_texture`, `GL_OES_compressed_ETC2_sRGB8_texture`, `GL_OES_depth24`, `GL_OES_depth32`, `GL_OES_depth_texture`, `GL_OES_draw_buffers_indexed`, `GL_OES_element_index_uint`, `GL_OES_fbo_render_mipmap`, `GL_OES_get_program_binary`, `GL_OES_mapbuffer`, `GL_OES_packed_depth_stencil`, `GL_OES_rgb8_rgba8`, `GL_OES_standard_derivatives`, `GL_OES_surfaceless_context`, `GL_OES_texture_3D`, `GL_OES_texture_float`, `GL_OES_texture_float_linear`, `GL_OES_texture_half_float`, `GL_OES_texture_half_float_linear`, `GL_OES_texture_npot`, `GL_OES_texture_stencil8`, `GL_OES_vertex_array_object`

</details>

<details>
<summary><b>ANGLE Metal: extensões EGL oferecidas neste Mac</b> (41)</summary>

Do display: `EGL_KHR_create_context`, `EGL_KHR_image`, `EGL_KHR_image_base`, `EGL_KHR_get_all_proc_addresses`, `EGL_KHR_fence_sync`, `EGL_KHR_wait_sync`, `EGL_ANGLE_create_context_webgl_compatibility`, `EGL_CHROMIUM_create_context_bind_generates_resource`, `EGL_EXT_pixel_format_float`, `EGL_KHR_surfaceless_context`, `EGL_ANGLE_display_texture_share_group`, `EGL_ANGLE_display_semaphore_share_group`, `EGL_ANGLE_create_context_client_arrays`, `EGL_ANGLE_program_cache_control`, `EGL_ANGLE_robust_resource_initialization`, `EGL_ANGLE_iosurface_client_buffer`, `EGL_ANGLE_metal_texture_client_buffer`, `EGL_ANGLE_create_context_extensions_enabled`, `EGL_ANDROID_blob_cache`, `EGL_ANDROID_recordable`, `EGL_ANGLE_create_context_backwards_compatible`, `EGL_KHR_no_config_context`, `EGL_KHR_create_context_no_error`, `EGL_KHR_reusable_sync`, `EGL_KHR_mutable_render_buffer`, `EGL_ANGLE_metal_create_context_ownership_identity`

Do cliente: `EGL_EXT_client_extensions`, `EGL_EXT_device_query`, `EGL_EXT_platform_base`, `EGL_ANGLE_platform_angle`, `EGL_ANGLE_platform_angle_device_type_swiftshader`, `EGL_ANGLE_platform_angle_opengl`, `EGL_ANGLE_platform_angle_null`, `EGL_ANGLE_platform_angle_vulkan`, `EGL_ANGLE_platform_angle_metal`, `EGL_ANGLE_platform_device_context_volatile_cgl`, `EGL_ANGLE_platform_angle_device_id`, `EGL_KHR_client_get_all_proc_addresses`, `EGL_KHR_debug`, `EGL_ANGLE_feature_control`, `EGL_ANGLE_display_power_preference`

</details>

<details>
<summary><b>ANGLE: extensões que o binário conhece e não oferece no Metal daqui</b> (437)</summary>

`EGL_ANDROID_create_native_client_buffer`, `EGL_ANDROID_framebuffer_target`, `EGL_ANDROID_get_frame_timestamps`, `EGL_ANDROID_get_native_client_buffer`, `EGL_ANDROID_image_native_buffer`, `EGL_ANDROID_native_fence_sync`, `EGL_ANDROID_presentation_time`, `EGL_ANGLE_context_virtualization`, `EGL_ANGLE_create_surface_swap_interval`, `EGL_ANGLE_d3d_share_handle_client_buffer`, `EGL_ANGLE_d3d_texture_client_buffer`, `EGL_ANGLE_device_cgl`, `EGL_ANGLE_device_creation`, `EGL_ANGLE_device_creation_d3d11`, `EGL_ANGLE_device_d3d`, `EGL_ANGLE_device_eagl`, `EGL_ANGLE_device_metal`, `EGL_ANGLE_device_vulkan`, `EGL_ANGLE_direct_composition`, `EGL_ANGLE_experimental_present_path`, `EGL_ANGLE_external_context_and_surface`, `EGL_ANGLE_image_d3d11_texture`, `EGL_ANGLE_keyed_mutex`, `EGL_ANGLE_platform_angle_d3d`, `EGL_ANGLE_platform_angle_d3d11on12`, `EGL_ANGLE_platform_angle_device_type_egl_angle`, `EGL_ANGLE_platform_device_context_volatile_eagl`, `EGL_ANGLE_power_preference`, `EGL_ANGLE_query_surface_pointer`, `EGL_ANGLE_stream_producer_d3d_texture`, `EGL_ANGLE_surface_d3d_texture_2d_share_handle`, `EGL_ANGLE_surface_orientation`, `EGL_ANGLE_sync_control_rate`, `EGL_ANGLE_vulkan_image`, `EGL_ANGLE_window_fixed_size`, `EGL_ANGLE_windows_ui_composition`, `EGL_ANGLE_x11_visual`, `EGL_CHROMIUM_sync_control`, `EGL_EXT_buffer_age`, `EGL_EXT_create_context_robustness`, `EGL_EXT_gl_colorspace_display_p3`, `EGL_EXT_gl_colorspace_display_p3_linear`, `EGL_EXT_gl_colorspace_display_p3_passthrough`, `EGL_EXT_gl_colorspace_scrgb`, `EGL_EXT_gl_colorspace_scrgb_linear`, `EGL_EXT_image_dma_buf_import`, `EGL_EXT_image_dma_buf_import_modifiers`, `EGL_EXT_image_gl_colorspace`, `EGL_EXT_platform_device`, `EGL_EXT_protected_content`, `EGL_IMG_context_priority`, `EGL_KHR_gl_colorspace`, `EGL_KHR_gl_renderbuffer_image`, `EGL_KHR_gl_texture_2D_image`, `EGL_KHR_gl_texture_3D_image`, `EGL_KHR_gl_texture_cubemap_image`, `EGL_KHR_image_pixmap`, `EGL_KHR_lock_surface3`, `EGL_KHR_stream`, `EGL_KHR_stream_consumer_gltexture`, `EGL_KHR_swap_buffers_with_damage`, `EGL_NOK_texture_from_pixmap`, `EGL_NV_post_sub_buffer`, `EGL_NV_robustness_video_memory_purge`, `EGL_NV_stream_consumer_gltexture_yuv`, `GL_3DL_array_objects`, `GL_AMD_gcn_shader`, `GL_AMD_gpu_shader_half_float`, `GL_AMD_gpu_shader_half_float_fetch`, `GL_AMD_gpu_shader_int16`, `GL_AMD_gpu_shader_int64`, `GL_AMD_shader_ballot`, `GL_AMD_shader_explicit_vertex_parameter`, `GL_AMD_shader_fragment_mask`, `GL_AMD_shader_image_load_store_lod`, `GL_AMD_shader_trinary_minmax`, `GL_AMD_texture_gather_bias_lod`, `GL_ANDROID_extension_pack_es31a`, `GL_ANGLE_base_vertex_base_instance`, `GL_ANGLE_base_vertex_base_instance_shader_builtin`, `GL_ANGLE_copy_texture_3d`, `GL_ANGLE_get_image`, `GL_ANGLE_lossy_etc_decode`, `GL_ANGLE_memory_object_flags`, `GL_ANGLE_memory_object_fuchsia`, `GL_ANGLE_multiview_multisample`, `GL_ANGLE_pack_reverse_row_order`, `GL_ANGLE_program_binary`, `GL_ANGLE_provoking_vertex`, `GL_ANGLE_relaxed_vertex_attribute_type`, `GL_ANGLE_rgbx_internal_format`, `GL_ANGLE_robust_fragment_shader_output`, `GL_ANGLE_robust_resource_initialization`, `GL_ANGLE_semaphore_fuchsia`, `GL_ANGLE_texture_external_update`, `GL_ANGLE_texture_multisample`, `GL_ANGLE_texture_rectangle`, `GL_ANGLE_texture_usage`, `GL_ANGLE_vulkan_image`, `GL_ANGLE_webgl_compatibility`, `GL_ANGLE_yuv_internal_format`, `GL_APPLE_clip_distance`, `GL_ARB_arrays_of_arrays`, `GL_ARB_base_instance`, `GL_ARB_blend_func_extended`, `GL_ARB_buffer_storage`, `GL_ARB_clear_buffer_object`, `GL_ARB_clear_texture`, `GL_ARB_clip_control`, `GL_ARB_color_buffer_float`, `GL_ARB_compute_shader`, `GL_ARB_copy_buffer`, `GL_ARB_copy_image`, `GL_ARB_debug_output`, `GL_ARB_depth_buffer_float`, `GL_ARB_depth_texture`, `GL_ARB_derivative_control`, `GL_ARB_direct_state_access`, `GL_ARB_draw_buffers`, `GL_ARB_draw_buffers_blend`, `GL_ARB_draw_elements_base_vertex`, `GL_ARB_draw_indirect`, `GL_ARB_draw_instanced`, `GL_ARB_enhanced_layouts`, `GL_ARB_explicit_attrib_location`, `GL_ARB_explicit_uniform_location`, `GL_ARB_fragment_coord_conventions`, `GL_ARB_fragment_program`, `GL_ARB_fragment_shader`, `GL_ARB_fragment_shader_interlock`, `GL_ARB_framebuffer_no_attachments`, `GL_ARB_framebuffer_object`, `GL_ARB_framebuffer_sRGB`, `GL_ARB_geometry_shader4`, `GL_ARB_get_program_binary`, `GL_ARB_get_texture_sub_image`, `GL_ARB_gpu_shader5`, `GL_ARB_gpu_shader_fp64`, `GL_ARB_gpu_shader_int64`, `GL_ARB_imaging`, `GL_ARB_instanced_arrays`, `GL_ARB_internalformat_query`, `GL_ARB_internalformat_query2`, `GL_ARB_invalidate_subdata`, `GL_ARB_map_buffer_range`, `GL_ARB_multi_bind`, `GL_ARB_multi_draw_indirect`, `GL_ARB_multisample`, `GL_ARB_multitexture`, `GL_ARB_occlusion_query`, `GL_ARB_occlusion_query2`, `GL_ARB_parallel_shader_compile`, `GL_ARB_pixel_buffer_object`, `GL_ARB_point_parameters`, `GL_ARB_post_depth_coverage`, `GL_ARB_program_interface_query`, `GL_ARB_provoking_vertex`, `GL_ARB_robust_buffer_access_behavior`, `GL_ARB_robustness`, `GL_ARB_sample_shading`, `GL_ARB_sampler_objects`, `GL_ARB_separate_shader_objects`, `GL_ARB_shader_atomic_counter_ops`, `GL_ARB_shader_atomic_counters`, `GL_ARB_shader_ballot`, `GL_ARB_shader_bit_encoding`, `GL_ARB_shader_clock`, `GL_ARB_shader_draw_parameters`, `GL_ARB_shader_group_vote`, `GL_ARB_shader_image_load_store`, `GL_ARB_shader_image_size`, `GL_ARB_shader_int64`, `GL_ARB_shader_objects`, `GL_ARB_shader_stencil_export`, `GL_ARB_shader_storage_buffer_object`, `GL_ARB_shader_subroutine`, `GL_ARB_shader_texture_image_samples`, `GL_ARB_shader_texture_lod`, `GL_ARB_shader_viewport_layer_array`, `GL_ARB_shading_language_420pack`, `GL_ARB_shading_language_packing`, `GL_ARB_sparse_texture2`, `GL_ARB_sparse_texture_clamp`, `GL_ARB_tessellation_shader`, `GL_ARB_texture_barrier`, `GL_ARB_texture_buffer_object`, `GL_ARB_texture_buffer_range`, `GL_ARB_texture_compression`, `GL_ARB_texture_compression_bptc`, `GL_ARB_texture_compression_rgtc`, `GL_ARB_texture_cube_map_array`, `GL_ARB_texture_float`, `GL_ARB_texture_gather`, `GL_ARB_texture_multisample`, `GL_ARB_texture_query_levels`, `GL_ARB_texture_query_lod`, `GL_ARB_texture_rectangle`, `GL_ARB_texture_rg`, `GL_ARB_texture_rgb10_a2ui`, `GL_ARB_texture_storage`, `GL_ARB_texture_storage_multisample`, `GL_ARB_texture_swizzle`, `GL_ARB_texture_view`, `GL_ARB_timer_query`, `GL_ARB_transform_feedback2`, `GL_ARB_transform_feedback3`, `GL_ARB_transform_feedback_instanced`, `GL_ARB_uniform_buffer_object`, `GL_ARB_vertex_array_object`, `GL_ARB_vertex_attrib_64bit`, `GL_ARB_vertex_attrib_binding`, `GL_ARB_vertex_buffer_object`, `GL_ARB_vertex_program`, `GL_ARB_vertex_shader`, `GL_ARB_vertex_type_2_10_10_10_rev`, `GL_ARB_viewport_array`, `GL_ARM_shader_framebuffer_fetch`, `GL_CHROMIUM_color_buffer_float_rgb`, `GL_CHROMIUM_color_buffer_float_rgba`, `GL_CHROMIUM_copy_compressed_texture`, `GL_CHROMIUM_framebuffer_mixed_samples`, `GL_CHROMIUM_sync_query`, `GL_CHROMIUM_texture_filtering_hint`, `GL_EXT_base_instance`, `GL_EXT_bgra`, `GL_EXT_blend_color`, `GL_EXT_blend_equation_separate`, `GL_EXT_blend_func_extended`, `GL_EXT_blend_func_separate`, `GL_EXT_buffer_reference`, `GL_EXT_buffer_reference2`, `GL_EXT_buffer_reference_uvec2`, `GL_EXT_buffer_storage`, `GL_EXT_clear_texture`, `GL_EXT_clip_control`, `GL_EXT_clip_cull_distance`, `GL_EXT_compressed_ETC1_RGB8_sub_texture`, `GL_EXT_control_flow_attributes`, `GL_EXT_copy_image`, `GL_EXT_copy_texture`, `GL_EXT_debug_printf`, `GL_EXT_demote_to_helper_invocation`, `GL_EXT_device_group`, `GL_EXT_direct_state_access`, `GL_EXT_disjoint_timer_query`, `GL_EXT_draw_buffers2`, `GL_EXT_draw_elements_base_vertex`, `GL_EXT_draw_instanced`, `GL_EXT_draw_range_elements`, `GL_EXT_draw_transform_feedback`, `GL_EXT_external_buffer`, `GL_EXT_fragment_invocation_density`, `GL_EXT_fragment_shading_rate`, `GL_EXT_framebuffer_blit`, `GL_EXT_framebuffer_multisample`, `GL_EXT_framebuffer_object`, `GL_EXT_framebuffer_sRGB`, `GL_EXT_geometry_point_size`, `GL_EXT_geometry_shader`, `GL_EXT_gpu_shader4`, `GL_EXT_gpu_shader5`, `GL_EXT_memory_object`, `GL_EXT_memory_object_fd`, `GL_EXT_memory_object_win32`, `GL_EXT_multi_draw_arrays`, `GL_EXT_multisample_compatibility`, `GL_EXT_multisampled_render_to_texture`, `GL_EXT_multisampled_render_to_texture2`, `GL_EXT_multiview`, `GL_EXT_multiview_draw_buffers`, `GL_EXT_nonuniform_qualifier`, `GL_EXT_null_initializer`, `GL_EXT_packed_depth_stencil`, `GL_EXT_packed_float`, `GL_EXT_pixel_buffer_object`, `GL_EXT_point_parameters`, `GL_EXT_polygon_offset`, `GL_EXT_post_depth_coverage`, `GL_EXT_primitive_bounding_box`, `GL_EXT_protected_textures`, `GL_EXT_provoking_vertex`, `GL_EXT_ray_flags_primitive_culling`, `GL_EXT_ray_query`, `GL_EXT_ray_tracing`, `GL_EXT_sRGB_write_control`, `GL_EXT_samplerless_texture_functions`, `GL_EXT_scalar_block_layout`, `GL_EXT_semaphore`, `GL_EXT_semaphore_fd`, `GL_EXT_semaphore_win32`, `GL_EXT_separate_shader_objects`, `GL_EXT_shader_16bit_storage`, `GL_EXT_shader_8bit_storage`, `GL_EXT_shader_atomic_float`, `GL_EXT_shader_atomic_float2`, `GL_EXT_shader_atomic_int64`, `GL_EXT_shader_explicit_arithmetic_types`, `GL_EXT_shader_explicit_arithmetic_types_float16`, `GL_EXT_shader_explicit_arithmetic_types_float32`, `GL_EXT_shader_explicit_arithmetic_types_float64`, `GL_EXT_shader_explicit_arithmetic_types_int16`, `GL_EXT_shader_explicit_arithmetic_types_int32`, `GL_EXT_shader_explicit_arithmetic_types_int64`, `GL_EXT_shader_explicit_arithmetic_types_int8`, `GL_EXT_shader_framebuffer_fetch`, `GL_EXT_shader_framebuffer_fetch_non_coherent`, `GL_EXT_shader_image_int64`, `GL_EXT_shader_image_load_formatted`, `GL_EXT_shader_image_load_store`, `GL_EXT_shader_implicit_conversions`, `GL_EXT_shader_integer_mix`, `GL_EXT_shader_io_blocks`, `GL_EXT_shader_non_constant_global_initializers`, `GL_EXT_shader_pixel_local_storage`, `GL_EXT_shader_realtime_clock`, `GL_EXT_shader_subgroup_extended_types_float16`, `GL_EXT_shader_subgroup_extended_types_int16`, `GL_EXT_shader_subgroup_extended_types_int64`, `GL_EXT_shader_subgroup_extended_types_int8`, `GL_EXT_shadow_samplers`, `GL_EXT_shared_memory_block`, `GL_EXT_spirv_intrinsics`, `GL_EXT_subgroup_uniform_control_flow`, `GL_EXT_subtexture`, `GL_EXT_terminate_invocation`, `GL_EXT_tessellation_point_size`, `GL_EXT_tessellation_shader`, `GL_EXT_texture3D`, `GL_EXT_texture_array`, `GL_EXT_texture_border_clamp`, `GL_EXT_texture_buffer`, `GL_EXT_texture_buffer_object`, `GL_EXT_texture_compression_s3tc`, `GL_EXT_texture_cube_map_array`, `GL_EXT_texture_format_sRGB_override`, `GL_EXT_texture_integer`, `GL_EXT_texture_lod_bias`, `GL_EXT_texture_object`, `GL_EXT_texture_sRGB`, `GL_EXT_texture_sRGB_decode`, `GL_EXT_texture_shared_exponent`, `GL_EXT_texture_swizzle`, `GL_EXT_texture_type_2_10_10_10_REV`, `GL_EXT_texture_view`, `GL_EXT_timer_query`, `GL_EXT_transform_feedback`, `GL_EXT_unpack_subimage`, `GL_EXT_vertex_array`, `GL_EXT_vertex_attrib_64bit`, `GL_GOOGLE_cpp_style_line_directive`, `GL_GOOGLE_include_directive`, `GL_IMG_multisampled_render_to_texture`, `GL_IMG_texture_compression_pvrtc2`, `GL_INTEL_shader_integer_functions2`, `GL_KHR_blend_equation_advanced`, `GL_KHR_memory_scope_semantics`, `GL_KHR_no_error`, `GL_KHR_robust_buffer_access_behavior`, `GL_KHR_robustness`, `GL_KHR_shader_subgroup_arithmetic`, `GL_KHR_shader_subgroup_ballot`, `GL_KHR_shader_subgroup_basic`, `GL_KHR_shader_subgroup_clustered`, `GL_KHR_shader_subgroup_quad`, `GL_KHR_shader_subgroup_shuffle`, `GL_KHR_shader_subgroup_shuffle_relative`, `GL_KHR_shader_subgroup_vote`, `GL_MESA_framebuffer_flip_y`, `GL_NVX_multiview_per_view_attributes`, `GL_NV_compute_shader_derivatives`, `GL_NV_conservative_raster_underestimation`, `GL_NV_cooperative_matrix`, `GL_NV_depth_buffer_float2`, `GL_NV_fragment_shader_barycentric`, `GL_NV_fragment_shader_interlock`, `GL_NV_framebuffer_mixed_samples`, `GL_NV_geometry_program4`, `GL_NV_geometry_shader_passthrough`, `GL_NV_gpu_shader5`, `GL_NV_gpu_shader_5`, `GL_NV_integer_cooperative_matrix`, `GL_NV_internalformat_sample_query`, `GL_NV_mesh_shader`, `GL_NV_pack_subimage`, `GL_NV_ray_tracing`, `GL_NV_ray_tracing_motion_blur`, `GL_NV_read_depth`, `GL_NV_read_stencil`, `GL_NV_robustness_video_memory_purge`, `GL_NV_sample_mask_override_coverage`, `GL_NV_shader_atomic_int64`, `GL_NV_shader_framebuffer_fetch`, `GL_NV_shader_noperspective_interpolation`, `GL_NV_shader_sm_builtins`, `GL_NV_shader_subgroup_partitioned`, `GL_NV_shader_texture_footprint`, `GL_NV_shader_thread_group`, `GL_NV_shader_thread_shuffle`, `GL_NV_shading_rate_image`, `GL_NV_stereo_view_rendering`, `GL_NV_texture_border_clamp`, `GL_NV_vertex_program4`, `GL_NV_viewport_array2`, `GL_OES_copy_image`, `GL_OES_depth_texture_cube_map`, `GL_OES_draw_elements_base_vertex`, `GL_OES_draw_texture`, `GL_OES_framebuffer_object`, `GL_OES_geometry_point_size`, `GL_OES_geometry_shader`, `GL_OES_gpu_shader5`, `GL_OES_matrix_palette`, `GL_OES_point_size_array`, `GL_OES_point_sprite`, `GL_OES_primitive_bounding_box`, `GL_OES_query_matrix`, `GL_OES_sample_shading`, `GL_OES_sample_variables`, `GL_OES_shader_image_atomic`, `GL_OES_shader_io_blocks`, `GL_OES_shader_multisample_interpolation`, `GL_OES_single_precision`, `GL_OES_tessellation_point_size`, `GL_OES_tessellation_shader`, `GL_OES_texture_border_clamp`, `GL_OES_texture_buffer`, `GL_OES_texture_compression_astc`, `GL_OES_texture_cube_map`, `GL_OES_texture_cube_map_array`, `GL_OES_texture_storage_multisample_2d_array`, `GL_OES_texture_view`, `GL_OES_vertex_half_float`, `GL_OES_vertex_type_10_10_10_2`, `GL_OES_viewport_array`, `GL_OVR_multiview`, `GL_OVR_multiview2`, `GL_WEBGL_video_texture`

</details>

<details>
<summary><b>Metal: classes e protocolos</b> (233)</summary>

- **MTL4AccelerationStructureDescriptor**
- **MTL4AccelerationStructureGeometryDescriptor**. Propriedades: `intersectionFunctionTableOffset`, `opaque`, `allowDuplicateIntersectionFunctionInvocation`, `label`, `primitiveDataBuffer`, `primitiveDataStride`, `primitiveDataElementSize`
- **MTL4PrimitiveAccelerationStructureDescriptor**. Propriedades: `geometryDescriptors`, `motionStartBorderMode`, `motionEndBorderMode`, `motionStartTime`, `motionEndTime`, `motionKeyframeCount`
- **MTL4AccelerationStructureTriangleGeometryDescriptor**. Propriedades: `vertexBuffer`, `vertexFormat`, `vertexStride`, `indexBuffer`, `indexType`, `triangleCount`, `transformationMatrixBuffer`, `transformationMatrixLayout`
- **MTL4AccelerationStructureBoundingBoxGeometryDescriptor**. Propriedades: `boundingBoxBuffer`, `boundingBoxStride`, `boundingBoxCount`
- **MTL4AccelerationStructureMotionTriangleGeometryDescriptor**. Propriedades: `vertexBuffers`, `vertexFormat`, `vertexStride`, `indexBuffer`, `indexType`, `triangleCount`, `transformationMatrixBuffer`, `transformationMatrixLayout`
- **MTL4AccelerationStructureMotionBoundingBoxGeometryDescriptor**. Propriedades: `boundingBoxBuffers`, `boundingBoxStride`, `boundingBoxCount`
- **MTL4AccelerationStructureCurveGeometryDescriptor**. Propriedades: `controlPointBuffer`, `controlPointCount`, `controlPointStride`, `controlPointFormat`, `radiusBuffer`, `radiusFormat`, `radiusStride`, `indexBuffer`, `indexType`, `segmentCount`, `segmentControlPointCount`, `curveType`, `curveBasis`, `curveEndCaps`
- **MTL4AccelerationStructureMotionCurveGeometryDescriptor**. Propriedades: `controlPointBuffers`, `controlPointCount`, `controlPointStride`, `controlPointFormat`, `radiusBuffers`, `radiusFormat`, `radiusStride`, `indexBuffer`, `indexType`, `segmentCount`, `segmentControlPointCount`, `curveType`, `curveBasis`, `curveEndCaps`
- **MTL4InstanceAccelerationStructureDescriptor**. Propriedades: `instanceDescriptorBuffer`, `instanceDescriptorStride`, `instanceCount`, `instanceDescriptorType`, `motionTransformBuffer`, `motionTransformCount`, `instanceTransformationMatrixLayout`, `motionTransformType`, `motionTransformStride`
- **MTL4IndirectInstanceAccelerationStructureDescriptor**. Propriedades: `instanceDescriptorBuffer`, `instanceDescriptorStride`, `maxInstanceCount`, `instanceCountBuffer`, `instanceDescriptorType`, `motionTransformBuffer`, `maxMotionTransformCount`, `motionTransformCountBuffer`, `instanceTransformationMatrixLayout`, `motionTransformType`, `motionTransformStride`
- **MTL4Archive**. Métodos: `newComputePipelineStateWithDescriptor:error:`, `newComputePipelineStateWithDescriptor:dynamicLinkingDescriptor:error:`, `newRenderPipelineStateWithDescriptor:error:`, `newRenderPipelineStateWithDescriptor:dynamicLinkingDescriptor:error:`, `newBinaryFunctionWithDescriptor:error:`. Propriedades: `label`
- **MTL4ArgumentTableDescriptor**. Propriedades: `maxBufferBindCount`, `maxTextureBindCount`, `maxSamplerStateBindCount`, `initializeBindings`, `supportAttributeStrides`, `label`
- **MTL4ArgumentTable**. Métodos: `setAddress:atIndex:`, `setAddress:attributeStride:atIndex:`, `setResource:atBufferIndex:`, `setTexture:atIndex:`, `setSamplerState:atIndex:`. Propriedades: `device`, `label`
- **MTL4BinaryFunction**. Propriedades: `name`, `functionType`
- **MTL4BinaryFunctionDescriptor**. Propriedades: `name`, `functionDescriptor`, `options`
- **MTL4CommandAllocatorDescriptor**. Propriedades: `label`
- **MTL4CommandAllocator**. Métodos: `allocatedSize`, `reset`. Propriedades: `device`, `label`
- **MTL4CommandBufferOptions**. Propriedades: `logState`
- **MTL4CommandBuffer**. Métodos: `beginCommandBufferWithAllocator:`, `beginCommandBufferWithAllocator:options:`, `endCommandBuffer`, `renderCommandEncoderWithDescriptor:`, `renderCommandEncoderWithDescriptor:options:`, `computeCommandEncoder`, `machineLearningCommandEncoder`, `useResidencySet:`, `useResidencySets:count:`, `pushDebugGroup:`, `popDebugGroup`, `writeTimestampIntoHeap:atIndex:`, `resolveCounterHeap:withRange:intoBuffer:waitFence:updateFence:`. Propriedades: `device`, `label`
- **MTL4CommandEncoder**. Métodos: `barrierAfterQueueStages:beforeStages:visibilityOptions:`, `barrierAfterStages:beforeQueueStages:visibilityOptions:`, `barrierAfterEncoderStages:beforeEncoderStages:visibilityOptions:`, `updateFence:afterEncoderStages:`, `waitForFence:beforeEncoderStages:`, `insertDebugSignpost:`, `pushDebugGroup:`, `popDebugGroup`, `endEncoding`. Propriedades: `label`, `commandBuffer`
- **MTL4CommitOptions**. Métodos: `addFeedbackHandler:`
- **MTL4CommandQueueDescriptor**. Propriedades: `label`, `feedbackQueue`
- **MTL4CommandQueue**. Métodos: `commit:count:`, `commit:count:options:`, `signalEvent:value:`, `waitForEvent:value:`, `signalDrawable:`, `waitForDrawable:`, `addResidencySet:`, `addResidencySets:count:`, `removeResidencySet:`, `removeResidencySets:count:`, `updateTextureMappings:heap:operations:count:`, `copyTextureMappingsFromTexture:toTexture:operations:count:`, `updateBufferMappings:heap:operations:count:`, `copyBufferMappingsFromBuffer:toBuffer:operations:count:`. Propriedades: `device`, `label`
- **MTL4CommitFeedback**. Propriedades: `error`, `GPUStartTime`, `GPUEndTime`
- **MTL4CompilerDescriptor**. Propriedades: `label`, `pipelineDataSetSerializer`
- **MTL4CompilerTaskOptions**. Propriedades: `lookupArchives`
- **MTL4Compiler**. Métodos: `newLibraryWithDescriptor:error:`, `newDynamicLibrary:error:`, `newDynamicLibraryWithURL:error:`, `newComputePipelineStateWithDescriptor:compilerTaskOptions:error:`, `newComputePipelineStateWithDescriptor:dynamicLinkingDescriptor:compilerTaskOptions:error:`, `newRenderPipelineStateWithDescriptor:compilerTaskOptions:error:`, `newRenderPipelineStateWithDescriptor:dynamicLinkingDescriptor:compilerTaskOptions:error:`, `newRenderPipelineStateBySpecializationWithDescriptor:pipeline:error:`, `newBinaryFunctionWithDescriptor:compilerTaskOptions:error:`, `newLibraryWithDescriptor:completionHandler:`, `newDynamicLibrary:completionHandler:`, `newDynamicLibraryWithURL:completionHandler:`, `newComputePipelineStateWithDescriptor:compilerTaskOptions:completionHandler:`, `newComputePipelineStateWithDescriptor:dynamicLinkingDescriptor:compilerTaskOptions:completionHandler:`, `newRenderPipelineStateWithDescriptor:compilerTaskOptions:completionHandler:`, `newRenderPipelineStateWithDescriptor:dynamicLinkingDescriptor:compilerTaskOptions:completionHandler:`, `newRenderPipelineStateBySpecializationWithDescriptor:pipeline:completionHandler:`, `newBinaryFunctionWithDescriptor:compilerTaskOptions:completionHandler:`, `newMachineLearningPipelineStateWithDescriptor:error:`, `newMachineLearningPipelineStateWithDescriptor:completionHandler:`. Propriedades: `device`, `label`, `pipelineDataSetSerializer`
- **MTL4CompilerTask**. Métodos: `waitUntilCompleted`. Propriedades: `compiler`, `status`
- **MTL4ComputeCommandEncoder**. Métodos: `stages`, `setComputePipelineState:`, `setThreadgroupMemoryLength:atIndex:`, `setImageblockWidth:height:`, `dispatchThreads:threadsPerThreadgroup:`, `dispatchThreadgroups:threadsPerThreadgroup:`, `dispatchThreadgroupsWithIndirectBuffer:threadsPerThreadgroup:`, `dispatchThreadsWithIndirectBuffer:`, `executeCommandsInBuffer:withRange:`, `executeCommandsInBuffer:indirectBuffer:`, `copyFromTexture:toTexture:`, `copyFromTexture:sourceSlice:sourceLevel:toTexture:destinationSlice:destinationLevel:sliceCount:levelCount:`, `copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:`, `copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:`, `copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:options:`, `copyFromBuffer:sourceOffset:toBuffer:destinationOffset:size:`, `copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:`, `copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:options:`, `copyFromTensor:sourceOrigin:sourceDimensions:toTensor:destinationOrigin:destinationDimensions:`, `copyFromTensor:sourceOrigin:sourceDimensions:sourcePlane:toTensor:destinationOrigin:destinationDimensions:destinationPlane:`, `generateMipmapsForTexture:`, `fillBuffer:range:value:`, `optimizeContentsForGPUAccess:`, `optimizeContentsForGPUAccess:slice:level:`, `optimizeContentsForCPUAccess:`, `optimizeContentsForCPUAccess:slice:level:`, `resetCommandsInBuffer:withRange:`, `copyIndirectCommandBuffer:sourceRange:destination:destinationIndex:`, `optimizeIndirectCommandBuffer:withRange:`, `setArgumentTable:`, `buildAccelerationStructure:descriptor:scratchBuffer:`, `refitAccelerationStructure:descriptor:destination:scratchBuffer:`, `refitAccelerationStructure:descriptor:destination:scratchBuffer:options:`, `copyAccelerationStructure:toAccelerationStructure:`, `writeCompactedAccelerationStructureSize:toBuffer:`, `copyAndCompactAccelerationStructure:toAccelerationStructure:`, `writeTimestampWithGranularity:intoHeap:atIndex:`
- **MTL4ComputePipelineDescriptor**. Métodos: `reset`. Propriedades: `computeFunctionDescriptor`, `threadGroupSizeIsMultipleOfThreadExecutionWidth`, `maxTotalThreadsPerThreadgroup`, `requiredThreadsPerThreadgroup`, `supportBinaryLinking`, `staticLinkingDescriptor`, `supportIndirectCommandBuffers`, `forwardProgressUsage`, `contentionRelief`, `optimizeForPersistentKernel`
- **MTL4CounterHeapDescriptor**. Propriedades: `type`, `count`
- **MTL4CounterHeap**. Métodos: `resolveCounterRange:`, `invalidateCounterRange:`. Propriedades: `label`, `count`, `type`
- **MTL4FunctionDescriptor**
- **MTL4LibraryDescriptor**. Propriedades: `source`, `options`, `name`
- **MTL4LibraryFunctionDescriptor**. Propriedades: `name`, `library`
- **MTL4StaticLinkingDescriptor**. Propriedades: `functionDescriptors`, `privateFunctionDescriptors`, `groups`
- **MTL4PipelineStageDynamicLinkingDescriptor**. Propriedades: `maxCallStackDepth`, `binaryLinkedFunctions`, `preloadedLibraries`
- **MTL4RenderPipelineDynamicLinkingDescriptor**. Propriedades: `vertexLinkingDescriptor`, `fragmentLinkingDescriptor`, `tileLinkingDescriptor`, `objectLinkingDescriptor`, `meshLinkingDescriptor`
- **MTL4MachineLearningCommandEncoder**. Métodos: `setPipelineState:`, `setArgumentTable:`, `dispatchNetworkWithIntermediatesHeap:`
- **MTL4MachineLearningPipelineDescriptor**. Métodos: `setInputDimensions:atBufferIndex:`, `setInputDimensions:withRange:`, `inputDimensionsAtBufferIndex:`, `reset`. Propriedades: `label`, `machineLearningFunctionDescriptor`
- **MTL4MachineLearningPipelineReflection**. Propriedades: `bindings`
- **MTL4MachineLearningPipelineState**. Propriedades: `label`, `device`, `reflection`, `intermediatesHeapSize`
- **MTL4MeshRenderPipelineDescriptor**. Métodos: `reset`. Propriedades: `objectFunctionDescriptor`, `meshFunctionDescriptor`, `fragmentFunctionDescriptor`, `maxTotalThreadsPerObjectThreadgroup`, `maxTotalThreadsPerMeshThreadgroup`, `requiredThreadsPerObjectThreadgroup`, `requiredThreadsPerMeshThreadgroup`, `objectThreadgroupSizeIsMultipleOfThreadExecutionWidth`, `meshThreadgroupSizeIsMultipleOfThreadExecutionWidth`, `payloadMemoryLength`, `maxTotalThreadgroupsPerMeshGrid`, `rasterSampleCount`, `alphaToCoverageState`, `alphaToOneState`, `rasterizationEnabled`, `maxVertexAmplificationCount`, `colorAttachments`, `objectStaticLinkingDescriptor`, `meshStaticLinkingDescriptor`, `fragmentStaticLinkingDescriptor`, `supportObjectBinaryLinking`, `supportMeshBinaryLinking`, `supportFragmentBinaryLinking`, `colorAttachmentMappingState`, `supportIndirectCommandBuffers`
- **MTL4PipelineDataSetSerializerDescriptor**. Propriedades: `configuration`
- **MTL4PipelineDataSetSerializer**. Métodos: `serializeAsArchiveAndFlushToURL:error:`, `serializeAsPipelinesScriptWithError:`
- **MTL4PipelineOptions**. Propriedades: `shaderValidation`, `shaderReflection`
- **MTL4PipelineDescriptor**. Propriedades: `label`, `options`
- **MTL4RenderCommandEncoder**. Métodos: `setColorAttachmentMap:`, `setRenderPipelineState:`, `setViewport:`, `setViewports:count:`, `setVertexAmplificationCount:viewMappings:`, `setCullMode:`, `setDepthClipMode:`, `setDepthBias:slopeScale:clamp:`, `setDepthTestMinBound:maxBound:`, `setScissorRect:`, `setScissorRects:count:`, `setTriangleFillMode:`, `setBlendColorRed:green:blue:alpha:`, `setDepthStencilState:`, `setStencilReferenceValue:`, `setStencilFrontReferenceValue:backReferenceValue:`, `setVisibilityResultMode:offset:`, `setColorStoreAction:atIndex:`, `setDepthStoreAction:`, `setStencilStoreAction:`, `drawPrimitives:vertexStart:vertexCount:`, `drawPrimitives:vertexStart:vertexCount:instanceCount:`, `drawPrimitives:vertexStart:vertexCount:instanceCount:baseInstance:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferLength:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferLength:instanceCount:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferLength:instanceCount:baseVertex:baseInstance:`, `drawPrimitives:indirectBuffer:`, `drawIndexedPrimitives:indexType:indexBuffer:indexBufferLength:indirectBuffer:`, `executeCommandsInBuffer:withRange:`, `executeCommandsInBuffer:indirectBuffer:`, `setObjectThreadgroupMemoryLength:atIndex:`, `drawMeshThreadgroups:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `drawMeshThreads:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `drawMeshThreadgroupsWithIndirectBuffer:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `dispatchThreadsPerTile:`, `setThreadgroupMemoryLength:offset:atIndex:`, `setArgumentTable:atStages:`, `setFrontFacingWinding:`, `writeTimestampWithGranularity:afterStage:intoHeap:atIndex:`. Propriedades: `tileWidth`, `tileHeight`
- **MTL4RenderPassDescriptor**. Métodos: `setSamplePositions:count:`, `getSamplePositions:count:`. Propriedades: `colorAttachments`, `depthAttachment`, `stencilAttachment`, `renderTargetArrayLength`, `imageblockSampleLength`, `threadgroupMemoryLength`, `tileWidth`, `tileHeight`, `defaultRasterSampleCount`, `renderTargetWidth`, `renderTargetHeight`, `rasterizationRateMap`, `visibilityResultBuffer`, `visibilityResultType`, `supportColorAttachmentMapping`
- **MTL4RenderPipelineColorAttachmentDescriptor**. Métodos: `reset`. Propriedades: `pixelFormat`, `blendingState`, `sourceRGBBlendFactor`, `destinationRGBBlendFactor`, `rgbBlendOperation`, `sourceAlphaBlendFactor`, `destinationAlphaBlendFactor`, `alphaBlendOperation`, `writeMask`
- **MTL4RenderPipelineColorAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`, `reset`
- **MTL4RenderPipelineBinaryFunctionsDescriptor**. Métodos: `reset`. Propriedades: `vertexAdditionalBinaryFunctions`, `fragmentAdditionalBinaryFunctions`, `tileAdditionalBinaryFunctions`, `objectAdditionalBinaryFunctions`, `meshAdditionalBinaryFunctions`
- **MTL4RenderPipelineDescriptor**. Métodos: `reset`. Propriedades: `vertexFunctionDescriptor`, `fragmentFunctionDescriptor`, `vertexDescriptor`, `rasterSampleCount`, `alphaToCoverageState`, `alphaToOneState`, `rasterizationEnabled`, `maxVertexAmplificationCount`, `colorAttachments`, `inputPrimitiveTopology`, `vertexStaticLinkingDescriptor`, `fragmentStaticLinkingDescriptor`, `supportVertexBinaryLinking`, `supportFragmentBinaryLinking`, `colorAttachmentMappingState`, `supportIndirectCommandBuffers`
- **MTL4SpecializedFunctionDescriptor**. Propriedades: `functionDescriptor`, `specializedName`, `constantValues`
- **MTL4StitchedFunctionDescriptor**. Propriedades: `functionGraph`, `functionDescriptors`
- **MTL4TileRenderPipelineDescriptor**. Métodos: `reset`. Propriedades: `tileFunctionDescriptor`, `rasterSampleCount`, `colorAttachments`, `threadgroupSizeMatchesTileSize`, `maxTotalThreadsPerThreadgroup`, `requiredThreadsPerThreadgroup`, `staticLinkingDescriptor`, `supportBinaryLinking`
- **MTLAccelerationStructureDescriptor**. Propriedades: `usage`
- **MTLAccelerationStructureGeometryDescriptor**. Propriedades: `intersectionFunctionTableOffset`, `opaque`, `allowDuplicateIntersectionFunctionInvocation`, `label`, `primitiveDataBuffer`, `primitiveDataBufferOffset`, `primitiveDataStride`, `primitiveDataElementSize`
- **MTLPrimitiveAccelerationStructureDescriptor**. Métodos: `descriptor`. Propriedades: `geometryDescriptors`, `motionStartBorderMode`, `motionEndBorderMode`, `motionStartTime`, `motionEndTime`, `motionKeyframeCount`
- **MTLAccelerationStructureTriangleGeometryDescriptor**. Métodos: `descriptor`. Propriedades: `vertexBuffer`, `vertexBufferOffset`, `vertexFormat`, `vertexStride`, `indexBuffer`, `indexBufferOffset`, `indexType`, `triangleCount`, `transformationMatrixBuffer`, `transformationMatrixBufferOffset`, `transformationMatrixLayout`
- **MTLAccelerationStructureBoundingBoxGeometryDescriptor**. Métodos: `descriptor`. Propriedades: `boundingBoxBuffer`, `boundingBoxBufferOffset`, `boundingBoxStride`, `boundingBoxCount`
- **MTLMotionKeyframeData**. Métodos: `data`. Propriedades: `buffer`, `offset`
- **MTLAccelerationStructureMotionTriangleGeometryDescriptor**. Métodos: `descriptor`. Propriedades: `vertexBuffers`, `vertexFormat`, `vertexStride`, `indexBuffer`, `indexBufferOffset`, `indexType`, `triangleCount`, `transformationMatrixBuffer`, `transformationMatrixBufferOffset`, `transformationMatrixLayout`
- **MTLAccelerationStructureMotionBoundingBoxGeometryDescriptor**. Métodos: `descriptor`. Propriedades: `boundingBoxBuffers`, `boundingBoxStride`, `boundingBoxCount`
- **MTLAccelerationStructureCurveGeometryDescriptor**. Métodos: `descriptor`. Propriedades: `controlPointBuffer`, `controlPointBufferOffset`, `controlPointCount`, `controlPointStride`, `controlPointFormat`, `radiusBuffer`, `radiusBufferOffset`, `radiusFormat`, `radiusStride`, `indexBuffer`, `indexBufferOffset`, `indexType`, `segmentCount`, `segmentControlPointCount`, `curveType`, `curveBasis`, `curveEndCaps`
- **MTLAccelerationStructureMotionCurveGeometryDescriptor**. Métodos: `descriptor`. Propriedades: `controlPointBuffers`, `controlPointCount`, `controlPointStride`, `controlPointFormat`, `radiusBuffers`, `radiusFormat`, `radiusStride`, `indexBuffer`, `indexBufferOffset`, `indexType`, `segmentCount`, `segmentControlPointCount`, `curveType`, `curveBasis`, `curveEndCaps`
- **MTLInstanceAccelerationStructureDescriptor**. Métodos: `descriptor`. Propriedades: `instanceDescriptorBuffer`, `instanceDescriptorBufferOffset`, `instanceDescriptorStride`, `instanceCount`, `instancedAccelerationStructures`, `instanceDescriptorType`, `motionTransformBuffer`, `motionTransformBufferOffset`, `motionTransformCount`, `instanceTransformationMatrixLayout`, `motionTransformType`, `motionTransformStride`
- **MTLIndirectInstanceAccelerationStructureDescriptor**. Métodos: `descriptor`. Propriedades: `instanceDescriptorBuffer`, `instanceDescriptorBufferOffset`, `instanceDescriptorStride`, `maxInstanceCount`, `instanceCountBuffer`, `instanceCountBufferOffset`, `instanceDescriptorType`, `motionTransformBuffer`, `motionTransformBufferOffset`, `maxMotionTransformCount`, `motionTransformCountBuffer`, `motionTransformCountBufferOffset`, `instanceTransformationMatrixLayout`, `motionTransformType`, `motionTransformStride`
- **MTLAccelerationStructure**. Propriedades: `size`, `gpuResourceID`
- **MTLAccelerationStructureCommandEncoder**. Métodos: `buildAccelerationStructure:descriptor:scratchBuffer:scratchBufferOffset:`, `refitAccelerationStructure:descriptor:destination:scratchBuffer:scratchBufferOffset:`, `refitAccelerationStructure:descriptor:destination:scratchBuffer:scratchBufferOffset:options:`, `copyAccelerationStructure:toAccelerationStructure:`, `writeCompactedAccelerationStructureSize:toBuffer:offset:`, `writeCompactedAccelerationStructureSize:toBuffer:offset:sizeDataType:`, `copyAndCompactAccelerationStructure:toAccelerationStructure:`, `updateFence:`, `waitForFence:`, `useResource:usage:`, `useResources:count:usage:`, `useHeap:`, `useHeaps:count:`, `sampleCountersInBuffer:atSampleIndex:withBarrier:`
- **MTLAccelerationStructurePassSampleBufferAttachmentDescriptor**. Propriedades: `sampleBuffer`, `startOfEncoderSampleIndex`, `endOfEncoderSampleIndex`
- **MTLAccelerationStructurePassSampleBufferAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLAccelerationStructurePassDescriptor**. Métodos: `accelerationStructurePassDescriptor`. Propriedades: `sampleBufferAttachments`
- **MTLAllocation**. Propriedades: `allocatedSize`
- **MTLType**. Propriedades: `dataType`
- **MTLStructMember**. Métodos: `structType`, `arrayType`, `textureReferenceType`, `pointerType`, `tensorReferenceType`. Propriedades: `name`, `offset`, `dataType`, `argumentIndex`
- **MTLStructType**. Métodos: `memberByName:`. Propriedades: `members`
- **MTLArrayType**. Métodos: `elementStructType`, `elementArrayType`, `elementTextureReferenceType`, `elementPointerType`, `elementTensorReferenceType`. Propriedades: `elementType`, `arrayLength`, `stride`, `argumentIndexStride`
- **MTLPointerType**. Métodos: `elementStructType`, `elementArrayType`. Propriedades: `elementType`, `access`, `alignment`, `dataSize`, `elementIsArgumentBuffer`
- **MTLTextureReferenceType**. Propriedades: `textureDataType`, `textureType`, `access`, `isDepthTexture`
- **MTLTensorAuxiliaryPlaneType**. Propriedades: `dataType`, `blockFactors`, `planeType`
- **MTLTensorReferenceType**. Propriedades: `tensorDataType`, `indexType`, `dimensions`, `auxiliaryPlanes`, `access`
- **MTLArgument**. Propriedades: `name`, `type`, `access`, `index`, `active`, `bufferAlignment`, `bufferDataSize`, `bufferDataType`, `bufferStructType`, `bufferPointerType`, `threadgroupMemoryAlignment`, `threadgroupMemoryDataSize`, `textureType`, `textureDataType`, `isDepthTexture`, `arrayLength`
- **MTLBinding**. Propriedades: `name`, `type`, `access`, `index`, `used`, `argument`
- **MTLBufferBinding**. Propriedades: `bufferAlignment`, `bufferDataSize`, `bufferDataType`, `bufferStructType`, `bufferPointerType`
- **MTLThreadgroupBinding**. Propriedades: `threadgroupMemoryAlignment`, `threadgroupMemoryDataSize`
- **MTLTextureBinding**. Propriedades: `textureType`, `textureDataType`, `depthTexture`, `arrayLength`
- **MTLObjectPayloadBinding**. Propriedades: `objectPayloadAlignment`, `objectPayloadDataSize`
- **MTLTensorBinding**. Propriedades: `tensorDataType`, `indexType`, `dimensions`, `auxiliaryPlanes`
- **MTLArgumentEncoder**. Métodos: `setArgumentBuffer:offset:`, `setArgumentBuffer:startOffset:arrayElement:`, `setBuffer:offset:atIndex:`, `setBuffers:offsets:withRange:`, `setTexture:atIndex:`, `setTextures:withRange:`, `setSamplerState:atIndex:`, `setSamplerStates:withRange:`, `constantDataAtIndex:`, `setRenderPipelineState:atIndex:`, `setRenderPipelineStates:withRange:`, `setComputePipelineState:atIndex:`, `setComputePipelineStates:withRange:`, `setIndirectCommandBuffer:atIndex:`, `setIndirectCommandBuffers:withRange:`, `setAccelerationStructure:atIndex:`, `newArgumentEncoderForBufferAtIndex:`, `setVisibleFunctionTable:atIndex:`, `setVisibleFunctionTables:withRange:`, `setIntersectionFunctionTable:atIndex:`, `setIntersectionFunctionTables:withRange:`, `setDepthStencilState:atIndex:`, `setDepthStencilStates:withRange:`. Propriedades: `device`, `label`, `encodedLength`, `alignment`
- **MTLBinaryArchiveDescriptor**. Propriedades: `url`
- **MTLBinaryArchive**. Métodos: `addComputePipelineFunctionsWithDescriptor:error:`, `addRenderPipelineFunctionsWithDescriptor:error:`, `addTileRenderPipelineFunctionsWithDescriptor:error:`, `addMeshRenderPipelineFunctionsWithDescriptor:error:`, `addLibraryWithDescriptor:error:`, `serializeToURL:error:`, `addFunctionWithDescriptor:library:error:`. Propriedades: `label`, `device`
- **MTLBlitCommandEncoder**. Métodos: `synchronizeResource:`, `synchronizeTexture:slice:level:`, `copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:`, `copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:`, `copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:options:`, `copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:`, `copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:options:`, `generateMipmapsForTexture:`, `fillBuffer:range:value:`, `copyFromTexture:sourceSlice:sourceLevel:toTexture:destinationSlice:destinationLevel:sliceCount:levelCount:`, `copyFromTexture:toTexture:`, `copyFromBuffer:sourceOffset:toBuffer:destinationOffset:size:`, `updateFence:`, `waitForFence:`, `getTextureAccessCounters:region:mipLevel:slice:resetCounters:countersBuffer:countersBufferOffset:`, `resetTextureAccessCounters:region:mipLevel:slice:`, `optimizeContentsForGPUAccess:`, `optimizeContentsForGPUAccess:slice:level:`, `optimizeContentsForCPUAccess:`, `optimizeContentsForCPUAccess:slice:level:`, `resetCommandsInBuffer:withRange:`, `copyIndirectCommandBuffer:sourceRange:destination:destinationIndex:`, `optimizeIndirectCommandBuffer:withRange:`, `sampleCountersInBuffer:atSampleIndex:withBarrier:`, `resolveCounters:inRange:destinationBuffer:destinationOffset:`, `copyFromTensor:sourceOrigin:sourceDimensions:toTensor:destinationOrigin:destinationDimensions:`, `copyFromTensor:sourceOrigin:sourceDimensions:sourcePlane:toTensor:destinationOrigin:destinationDimensions:destinationPlane:`
- **MTLBlitPassSampleBufferAttachmentDescriptor**. Propriedades: `sampleBuffer`, `startOfEncoderSampleIndex`, `endOfEncoderSampleIndex`
- **MTLBlitPassSampleBufferAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLBlitPassDescriptor**. Métodos: `blitPassDescriptor`. Propriedades: `sampleBufferAttachments`
- **MTLBuffer**. Métodos: `contents`, `didModifyRange:`, `newTextureWithDescriptor:offset:bytesPerRow:`, `newTensorWithDescriptor:offset:error:`, `addDebugMarker:range:`, `removeAllDebugMarkers`, `newRemoteBufferViewForDevice:`. Propriedades: `length`, `remoteStorageBuffer`, `gpuAddress`, `sparseBufferTier`
- **MTLCaptureDescriptor**. Propriedades: `captureObject`, `destination`, `outputURL`
- **MTLCaptureManager**. Métodos: `sharedCaptureManager`, `init`, `newCaptureScopeWithDevice:`, `newCaptureScopeWithCommandQueue:`, `newCaptureScopeWithMTL4CommandQueue:`, `supportsDestination:`, `startCaptureWithDescriptor:error:`, `startCaptureWithDevice:`, `startCaptureWithCommandQueue:`, `startCaptureWithScope:`, `stopCapture`. Propriedades: `defaultCaptureScope`, `isCapturing`
- **MTLCaptureScope**. Métodos: `beginScope`, `endScope`. Propriedades: `label`, `device`, `commandQueue`, `mtl4CommandQueue`
- **MTLCommandBufferDescriptor**. Propriedades: `retainedReferences`, `errorOptions`, `logState`
- **MTLCommandBufferEncoderInfo**. Propriedades: `label`, `debugSignposts`, `errorState`
- **MTLCommandBuffer**. Métodos: `enqueue`, `commit`, `addScheduledHandler:`, `presentDrawable:`, `presentDrawable:atTime:`, `presentDrawable:afterMinimumDuration:`, `waitUntilScheduled`, `addCompletedHandler:`, `waitUntilCompleted`, `blitCommandEncoder`, `renderCommandEncoderWithDescriptor:`, `computeCommandEncoderWithDescriptor:`, `blitCommandEncoderWithDescriptor:`, `computeCommandEncoder`, `computeCommandEncoderWithDispatchType:`, `encodeWaitForEvent:value:`, `encodeSignalEvent:value:`, `parallelRenderCommandEncoderWithDescriptor:`, `resourceStateCommandEncoder`, `resourceStateCommandEncoderWithDescriptor:`, `accelerationStructureCommandEncoder`, `accelerationStructureCommandEncoderWithDescriptor:`, `pushDebugGroup:`, `popDebugGroup`, `useResidencySet:`, `useResidencySets:count:`. Propriedades: `device`, `commandQueue`, `retainedReferences`, `errorOptions`, `label`, `kernelStartTime`, `kernelEndTime`, `logs`, `GPUStartTime`, `GPUEndTime`, `status`, `error`
- **MTLCommandEncoder**. Métodos: `endEncoding`, `barrierAfterQueueStages:beforeStages:`, `insertDebugSignpost:`, `pushDebugGroup:`, `popDebugGroup`. Propriedades: `device`, `label`
- **MTLCommandQueue**. Métodos: `commandBuffer`, `commandBufferWithDescriptor:`, `commandBufferWithUnretainedReferences`, `insertDebugCaptureBoundary`, `addResidencySet:`, `addResidencySets:count:`, `removeResidencySet:`, `removeResidencySets:count:`. Propriedades: `label`, `device`
- **MTLCommandQueueDescriptor**. Propriedades: `maxCommandBufferCount`, `logState`
- **MTLComputeCommandEncoder**. Métodos: `setComputePipelineState:`, `setBytes:length:atIndex:`, `setBuffer:offset:atIndex:`, `setBufferOffset:atIndex:`, `setBuffers:offsets:withRange:`, `setBuffer:offset:attributeStride:atIndex:`, `setBuffers:offsets:attributeStrides:withRange:`, `setBufferOffset:attributeStride:atIndex:`, `setBytes:length:attributeStride:atIndex:`, `setVisibleFunctionTable:atBufferIndex:`, `setVisibleFunctionTables:withBufferRange:`, `setIntersectionFunctionTable:atBufferIndex:`, `setIntersectionFunctionTables:withBufferRange:`, `setAccelerationStructure:atBufferIndex:`, `setTexture:atIndex:`, `setTextures:withRange:`, `setSamplerState:atIndex:`, `setSamplerStates:withRange:`, `setSamplerState:lodMinClamp:lodMaxClamp:atIndex:`, `setSamplerStates:lodMinClamps:lodMaxClamps:withRange:`, `setThreadgroupMemoryLength:atIndex:`, `setImageblockWidth:height:`, `setStageInRegion:`, `setStageInRegionWithIndirectBuffer:indirectBufferOffset:`, `dispatchThreadgroups:threadsPerThreadgroup:`, `dispatchThreadgroupsWithIndirectBuffer:indirectBufferOffset:threadsPerThreadgroup:`, `dispatchThreads:threadsPerThreadgroup:`, `updateFence:`, `waitForFence:`, `useResource:usage:`, `useResources:count:usage:`, `useHeap:`, `useHeaps:count:`, `executeCommandsInBuffer:withRange:`, `executeCommandsInBuffer:indirectBuffer:indirectBufferOffset:`, `memoryBarrierWithScope:`, `memoryBarrierWithResources:count:`, `sampleCountersInBuffer:atSampleIndex:withBarrier:`. Propriedades: `dispatchType`
- **MTLComputePassSampleBufferAttachmentDescriptor**. Propriedades: `sampleBuffer`, `startOfEncoderSampleIndex`, `endOfEncoderSampleIndex`
- **MTLComputePassSampleBufferAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLComputePassDescriptor**. Métodos: `computePassDescriptor`. Propriedades: `dispatchType`, `sampleBufferAttachments`
- **MTLComputePipelineReflection**. Propriedades: `bindings`, `arguments`
- **MTLComputePipelineDescriptor**. Métodos: `reset`. Propriedades: `label`, `computeFunction`, `threadGroupSizeIsMultipleOfThreadExecutionWidth`, `maxTotalThreadsPerThreadgroup`, `stageInputDescriptor`, `buffers`, `supportIndirectCommandBuffers`, `insertLibraries`, `preloadedLibraries`, `binaryArchives`, `linkedFunctions`, `supportAddingBinaryFunctions`, `maxCallStackDepth`, `shaderValidation`, `requiredThreadsPerThreadgroup`, `forwardProgressUsage`, `contentionRelief`, `optimizeForPersistentKernel`
- **MTLComputePipelineState**. Métodos: `functionHandleWithName:`, `functionHandleWithBinaryFunction:`, `newComputePipelineStateWithBinaryFunctions:error:`, `imageblockMemoryLengthForDimensions:`, `functionHandleWithFunction:`, `newComputePipelineStateWithAdditionalBinaryFunctions:error:`, `newVisibleFunctionTableWithDescriptor:`, `newIntersectionFunctionTableWithDescriptor:`, `recommendedPersistentThreadgroupsPerGridForThreadsPerThreadgroup:`. Propriedades: `label`, `reflection`, `device`, `maxTotalThreadsPerThreadgroup`, `threadExecutionWidth`, `staticThreadgroupMemoryLength`, `supportIndirectCommandBuffers`, `gpuResourceID`, `shaderValidation`, `requiredThreadsPerThreadgroup`, `forwardProgressUsage`
- **MTLCounter**. Propriedades: `name`
- **MTLCounterSet**. Propriedades: `name`, `counters`
- **MTLCounterSampleBufferDescriptor**. Propriedades: `counterSet`, `label`, `storageMode`, `sampleCount`
- **MTLCounterSampleBuffer**. Métodos: `resolveCounterRange:`. Propriedades: `device`, `label`, `sampleCount`
- **MTLStencilDescriptor**. Propriedades: `stencilCompareFunction`, `stencilFailureOperation`, `depthFailureOperation`, `depthStencilPassOperation`, `readMask`, `writeMask`
- **MTLDepthStencilDescriptor**. Propriedades: `depthCompareFunction`, `depthWriteEnabled`, `frontFaceStencil`, `backFaceStencil`, `label`
- **MTLDepthStencilState**. Propriedades: `label`, `device`, `gpuResourceID`
- **MTLArgumentDescriptor**. Métodos: `argumentDescriptor`. Propriedades: `dataType`, `index`, `arrayLength`, `access`, `textureType`, `constantBlockAlignment`
- **MTLArchitecture**. Propriedades: `name`
- **MTLDevice**. Métodos: `newLogStateWithDescriptor:error:`, `newCommandQueue`, `newCommandQueueWithMaxCommandBufferCount:`, `newCommandQueueWithDescriptor:`, `heapTextureSizeAndAlignWithDescriptor:`, `heapBufferSizeAndAlignWithLength:options:`, `newHeapWithDescriptor:`, `newBufferWithLength:options:`, `newBufferWithBytes:length:options:`, `newBufferWithBytesNoCopy:length:options:deallocator:`, `newDepthStencilStateWithDescriptor:`, `newTextureWithDescriptor:`, `newTextureWithDescriptor:iosurface:plane:`, `newSharedTextureWithDescriptor:`, `newSharedTextureWithHandle:`, `newSamplerStateWithDescriptor:`, `newDefaultLibrary`, `newDefaultLibraryWithBundle:error:`, `newLibraryWithFile:error:`, `newLibraryWithURL:error:`, `newLibraryWithData:error:`, `newLibraryWithSource:options:error:`, `newLibraryWithSource:options:completionHandler:`, `newLibraryWithStitchedDescriptor:error:`, `newLibraryWithStitchedDescriptor:completionHandler:`, `newRenderPipelineStateWithDescriptor:error:`, `newRenderPipelineStateWithDescriptor:options:reflection:error:`, `newRenderPipelineStateWithDescriptor:completionHandler:`, `newRenderPipelineStateWithDescriptor:options:completionHandler:`, `newComputePipelineStateWithFunction:error:`, `newComputePipelineStateWithFunction:options:reflection:error:`, `newComputePipelineStateWithFunction:completionHandler:`, `newComputePipelineStateWithFunction:options:completionHandler:`, `newComputePipelineStateWithDescriptor:options:reflection:error:`, `newComputePipelineStateWithDescriptor:options:completionHandler:`, `newFence`, `supportsFeatureSet:`, `supportsFamily:`, `supportsTextureSampleCount:`, `minimumLinearTextureAlignmentForPixelFormat:`, `minimumTextureBufferAlignmentForPixelFormat:`, `newRenderPipelineStateWithTileDescriptor:options:reflection:error:`, `newRenderPipelineStateWithTileDescriptor:options:completionHandler:`, `newRenderPipelineStateWithMeshDescriptor:options:reflection:error:`, `newRenderPipelineStateWithMeshDescriptor:options:completionHandler:`, `getDefaultSamplePositions:count:`, `newArgumentEncoderWithArguments:`, `supportsRasterizationRateMapWithLayerCount:`, `newRasterizationRateMapWithDescriptor:`, `newIndirectCommandBufferWithDescriptor:maxCommandCount:options:`, `newEvent`, `newSharedEvent`, `newSharedEventWithHandle:`, `newIOHandleWithURL:error:`, `newIOCommandQueueWithDescriptor:error:`, `newIOHandleWithURL:compressionMethod:error:`, `newIOFileHandleWithURL:error:`, `newIOFileHandleWithURL:compressionMethod:error:`, `sparseTileSizeWithTextureType:pixelFormat:sampleCount:`, `convertSparsePixelRegions:toTileRegions:withTileSize:alignmentMode:numRegions:`, `convertSparseTileRegions:toPixelRegions:withTileSize:numRegions:`, `sparseTileSizeInBytesForSparsePageSize:`, `sparseTileSizeWithTextureType:pixelFormat:sampleCount:sparsePageSize:`, `newCounterSampleBufferWithDescriptor:error:`, `sampleTimestamps:gpuTimestamp:`, `newArgumentEncoderWithBufferBinding:`, `supportsCounterSampling:`, `supportsVertexAmplificationCount:`, `newDynamicLibrary:error:`, `newDynamicLibraryWithURL:error:`, `newBinaryArchiveWithDescriptor:error:`, `accelerationStructureSizesWithDescriptor:`, `newAccelerationStructureWithSize:`, `newAccelerationStructureWithDescriptor:`, `heapAccelerationStructureSizeAndAlignWithSize:`, `heapAccelerationStructureSizeAndAlignWithDescriptor:`, `newResidencySetWithDescriptor:error:`, `tensorSizeAndAlignWithDescriptor:`, `newTensorWithDescriptor:error:`, `newTensorWithDescriptor:attachments:error:`, `functionHandleWithFunction:`, `newCommandAllocator`, `newCommandAllocatorWithDescriptor:error:`, `newMTL4CommandQueue`, `newMTL4CommandQueueWithDescriptor:error:`, `newCommandBuffer`, `newArgumentTableWithDescriptor:error:`, `newTextureViewPoolWithDescriptor:error:`, `newCompilerWithDescriptor:error:`, `newArchiveWithURL:error:`, `newPipelineDataSetSerializerWithDescriptor:`, `newBufferWithLength:options:placementSparsePageSize:`, `newCounterHeapWithDescriptor:error:`, `sizeOfCounterHeapEntry:`, `queryTimestampFrequency`, `functionHandleWithBinaryFunction:`. Propriedades: `name`, `registryID`, `architecture`, `maxThreadsPerThreadgroup`, `lowPower`, `headless`, `removable`, `hasUnifiedMemory`, `recommendedMaxWorkingSetSize`, `location`, `locationNumber`, `maxTransferRate`, `depth24Stencil8PixelFormatSupported`, `readWriteTextureSupport`, `argumentBuffersSupport`, `rasterOrderGroupsSupported`, `supports32BitFloatFiltering`, `supports32BitMSAA`, `supportsQueryTextureLOD`, `supportsBCTextureCompression`, `supportsPullModelInterpolation`, `barycentricCoordsSupported`, `supportsShaderBarycentricCoordinates`, `currentAllocatedSize`, `maxThreadgroupMemoryLength`, `maxArgumentBufferSamplerCount`, `programmableSamplePositionsSupported`, `peerGroupID`, `peerIndex`, `peerCount`, `sparseTileSizeInBytes`, `maxBufferLength`, `counterSets`, `supportsDynamicLibraries`, `supportsRenderDynamicLibraries`, `supportsPlacementSparse`, `supportsRaytracing`, `supportsFunctionPointers`, `supportsFunctionPointersFromRender`, `supportsRaytracingFromRender`, `supportsPrimitiveMotionBlur`, `shouldMaximizeConcurrentCompilation`, `maximumConcurrentCompilationTaskCount`
- **NSProcessInfo**. Métodos: `isDeviceCertifiedFor:`, `hasPerformanceProfile:`
- **MTLDrawable**. Métodos: `present`, `presentAtTime:`, `presentAfterMinimumDuration:`, `addPresentedHandler:`. Propriedades: `presentedTime`, `drawableID`
- **MTLDynamicLibrary**. Métodos: `serializeToURL:error:`. Propriedades: `label`, `device`, `installName`
- **MTLEvent**. Propriedades: `device`, `label`
- **MTLSharedEventListener**. Métodos: `init`, `initWithDispatchQueue:`, `sharedListener`. Propriedades: `dispatchQueue`
- **MTLSharedEvent**. Métodos: `notifyListener:atValue:block:`, `newSharedEventHandle`, `waitUntilSignaledValue:timeoutMS:`. Propriedades: `signaledValue`
- **MTLSharedEventHandle**. Propriedades: `label`
- **MTLFence**. Propriedades: `device`, `label`
- **MTLFunctionConstantValues**. Métodos: `setConstantValue:type:atIndex:`, `setConstantValues:type:withRange:`, `setConstantValue:type:withName:`, `reset`
- **MTLFunctionDescriptor**. Métodos: `functionDescriptor`. Propriedades: `name`, `specializedName`, `constantValues`, `options`, `binaryArchives`
- **MTLIntersectionFunctionDescriptor**
- **MTLFunctionHandle**. Propriedades: `functionType`, `name`, `device`, `gpuResourceID`
- **MTLLogContainer**
- **MTLFunctionLogDebugLocation**. Propriedades: `functionName`, `URL`, `line`, `column`
- **MTLFunctionLog**. Propriedades: `type`, `encoderLabel`, `function`, `debugLocation`
- **MTLFunctionStitchingAttribute**
- **MTLFunctionStitchingAttributeAlwaysInline**
- **MTLFunctionStitchingNode**
- **MTLFunctionStitchingInputNode**. Métodos: `initWithArgumentIndex:`. Propriedades: `argumentIndex`
- **MTLFunctionStitchingFunctionNode**. Métodos: `initWithName:arguments:controlDependencies:`. Propriedades: `name`, `arguments`, `controlDependencies`
- **MTLFunctionStitchingGraph**. Métodos: `initWithFunctionName:nodes:outputNode:attributes:`. Propriedades: `functionName`, `nodes`, `outputNode`, `attributes`
- **MTLStitchedLibraryDescriptor**. Propriedades: `functionGraphs`, `functions`, `binaryArchives`, `options`
- **MTLHeapDescriptor**. Propriedades: `size`, `storageMode`, `cpuCacheMode`, `sparsePageSize`, `hazardTrackingMode`, `resourceOptions`, `type`, `maxCompatiblePlacementSparsePageSize`
- **MTLHeap**. Métodos: `maxAvailableSizeWithAlignment:`, `newBufferWithLength:options:`, `newTextureWithDescriptor:`, `setPurgeableState:`, `newBufferWithLength:options:offset:`, `newTextureWithDescriptor:offset:`, `newAccelerationStructureWithSize:`, `newAccelerationStructureWithDescriptor:`, `newAccelerationStructureWithSize:offset:`, `newAccelerationStructureWithDescriptor:offset:`. Propriedades: `label`, `device`, `storageMode`, `cpuCacheMode`, `hazardTrackingMode`, `resourceOptions`, `size`, `usedSize`, `currentAllocatedSize`, `type`
- **MTLIOCommandBuffer**. Métodos: `addCompletedHandler:`, `loadBytes:size:sourceHandle:sourceHandleOffset:`, `loadBuffer:offset:size:sourceHandle:sourceHandleOffset:`, `loadTexture:slice:level:size:sourceBytesPerRow:sourceBytesPerImage:destinationOrigin:sourceHandle:sourceHandleOffset:`, `copyStatusToBuffer:offset:`, `commit`, `waitUntilCompleted`, `tryCancel`, `addBarrier`, `pushDebugGroup:`, `popDebugGroup`, `enqueue`, `waitForEvent:value:`, `signalEvent:value:`. Propriedades: `label`, `status`, `error`
- **MTLIOCommandQueue**. Métodos: `enqueueBarrier`, `commandBuffer`, `commandBufferWithUnretainedReferences`. Propriedades: `label`
- **MTLIOScratchBuffer**. Propriedades: `buffer`
- **MTLIOScratchBufferAllocator**. Métodos: `newScratchBufferWithMinimumSize:`
- **MTLIOCommandQueueDescriptor**. Propriedades: `maxCommandBufferCount`, `priority`, `type`, `maxCommandsInFlight`, `scratchBufferAllocator`
- **MTLIOFileHandle**. Propriedades: `label`
- **MTLIndirectCommandBufferDescriptor**. Propriedades: `commandTypes`, `inheritPipelineState`, `inheritBuffers`, `inheritDepthStencilState`, `inheritDepthBias`, `inheritDepthClipMode`, `inheritCullMode`, `inheritFrontFacingWinding`, `inheritTriangleFillMode`, `maxVertexBufferBindCount`, `maxFragmentBufferBindCount`, `maxKernelBufferBindCount`, `maxKernelThreadgroupMemoryBindCount`, `maxObjectBufferBindCount`, `maxMeshBufferBindCount`, `maxObjectThreadgroupMemoryBindCount`, `supportRayTracing`, `supportDynamicAttributeStride`, `supportColorAttachmentMapping`
- **MTLIndirectCommandBuffer**. Métodos: `resetWithRange:`, `indirectRenderCommandAtIndex:`, `indirectComputeCommandAtIndex:`. Propriedades: `size`, `gpuResourceID`
- **MTLIndirectRenderCommand**. Métodos: `setRenderPipelineState:`, `setVertexBuffer:offset:atIndex:`, `setFragmentBuffer:offset:atIndex:`, `setVertexBuffer:offset:attributeStride:atIndex:`, `drawPatches:patchStart:patchCount:patchIndexBuffer:patchIndexBufferOffset:instanceCount:baseInstance:tessellationFactorBuffer:tessellationFactorBufferOffset:tessellationFactorBufferInstanceStride:`, `drawIndexedPatches:patchStart:patchCount:patchIndexBuffer:patchIndexBufferOffset:controlPointIndexBuffer:controlPointIndexBufferOffset:instanceCount:baseInstance:tessellationFactorBuffer:tessellationFactorBufferOffset:tessellationFactorBufferInstanceStride:`, `drawPrimitives:vertexStart:vertexCount:instanceCount:baseInstance:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferOffset:instanceCount:baseVertex:baseInstance:`, `setObjectThreadgroupMemoryLength:atIndex:`, `setObjectBuffer:offset:atIndex:`, `setMeshBuffer:offset:atIndex:`, `drawMeshThreadgroups:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `drawMeshThreads:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `setBarrier`, `clearBarrier`, `setDepthStencilState:`, `setDepthBias:slopeScale:clamp:`, `setDepthClipMode:`, `setCullMode:`, `setFrontFacingWinding:`, `setTriangleFillMode:`, `reset`
- **MTLIndirectComputeCommand**. Métodos: `setComputePipelineState:`, `setKernelBuffer:offset:atIndex:`, `setKernelBuffer:offset:attributeStride:atIndex:`, `concurrentDispatchThreadgroups:threadsPerThreadgroup:`, `concurrentDispatchThreads:threadsPerThreadgroup:`, `setBarrier`, `clearBarrier`, `setImageblockWidth:height:`, `reset`, `setThreadgroupMemoryLength:atIndex:`, `setStageInRegion:`
- **MTLIntersectionFunctionTableDescriptor**. Métodos: `intersectionFunctionTableDescriptor`. Propriedades: `functionCount`
- **MTLIntersectionFunctionTable**. Métodos: `setBuffer:offset:atIndex:`, `setBuffers:offsets:withRange:`, `setFunction:atIndex:`, `setFunctions:withRange:`, `setOpaqueTriangleIntersectionFunctionWithSignature:atIndex:`, `setOpaqueTriangleIntersectionFunctionWithSignature:withRange:`, `setOpaqueCurveIntersectionFunctionWithSignature:atIndex:`, `setOpaqueCurveIntersectionFunctionWithSignature:withRange:`, `setVisibleFunctionTable:atBufferIndex:`, `setVisibleFunctionTables:withBufferRange:`. Propriedades: `gpuResourceID`
- **MTLVertexAttribute**. Propriedades: `name`, `attributeIndex`, `attributeType`, `active`, `patchData`, `patchControlPointData`
- **MTLAttribute**. Propriedades: `name`, `attributeIndex`, `attributeType`, `active`, `patchData`, `patchControlPointData`
- **MTLFunctionConstant**. Propriedades: `name`, `type`, `index`, `required`
- **MTLFunction**. Métodos: `newArgumentEncoderWithBufferIndex:`, `newArgumentEncoderWithBufferIndex:reflection:`. Propriedades: `label`, `device`, `functionType`, `patchType`, `patchControlPointCount`, `vertexAttributes`, `stageInputAttributes`, `name`, `functionConstantsDictionary`, `options`
- **MTLCompileOptions**. Propriedades: `preprocessorMacros`, `fastMathEnabled`, `mathMode`, `mathFloatingPointFunctions`, `languageVersion`, `libraryType`, `installName`, `libraries`, `preserveInvariance`, `optimizationLevel`, `compileSymbolVisibility`, `allowReferencingUndefinedSymbols`, `maxTotalThreadsPerThreadgroup`, `requiredThreadsPerThreadgroup`, `enableLogging`, `floatingPointConversionRoundingMode`
- **MTLFunctionReflection**. Propriedades: `bindings`, `userAnnotation`
- **MTLLibrary**. Métodos: `newFunctionWithName:`, `newFunctionWithName:constantValues:error:`, `newFunctionWithName:constantValues:completionHandler:`, `reflectionForFunctionWithName:`, `newFunctionWithDescriptor:completionHandler:`, `newFunctionWithDescriptor:error:`, `newIntersectionFunctionWithDescriptor:completionHandler:`, `newIntersectionFunctionWithDescriptor:error:`. Propriedades: `label`, `device`, `functionNames`, `type`, `installName`
- **MTLLinkedFunctions**. Métodos: `linkedFunctions`. Propriedades: `functions`, `binaryFunctions`, `groups`, `privateFunctions`
- **MTLLogState**. Métodos: `addLogHandler:`
- **MTLLogStateDescriptor**. Propriedades: `level`, `bufferSize`
- **MTLParallelRenderCommandEncoder**. Métodos: `renderCommandEncoder`, `setColorStoreAction:atIndex:`, `setDepthStoreAction:`, `setStencilStoreAction:`, `setColorStoreActionOptions:atIndex:`, `setDepthStoreActionOptions:`, `setStencilStoreActionOptions:`
- **MTLPipelineBufferDescriptor**. Propriedades: `mutability`
- **MTLPipelineBufferDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLRasterizationRateSampleArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLRasterizationRateLayerDescriptor**. Métodos: `init`, `initWithSampleCount:`, `initWithSampleCount:horizontal:vertical:`. Propriedades: `sampleCount`, `maxSampleCount`, `horizontalSampleStorage`, `verticalSampleStorage`, `horizontal`, `vertical`
- **MTLRasterizationRateLayerArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLRasterizationRateMapDescriptor**. Métodos: `rasterizationRateMapDescriptorWithScreenSize:`, `rasterizationRateMapDescriptorWithScreenSize:layer:`, `rasterizationRateMapDescriptorWithScreenSize:layerCount:layers:`, `layerAtIndex:`, `setLayer:atIndex:`. Propriedades: `layers`, `screenSize`, `label`, `layerCount`
- **MTLRasterizationRateMap**. Métodos: `copyParameterDataToBuffer:offset:`, `physicalSizeForLayer:`, `mapScreenToPhysicalCoordinates:forLayer:`, `mapPhysicalToScreenCoordinates:forLayer:`. Propriedades: `device`, `label`, `screenSize`, `physicalGranularity`, `layerCount`, `parameterBufferSizeAndAlign`
- **MTLRenderCommandEncoder**. Métodos: `setRenderPipelineState:`, `setVertexBytes:length:atIndex:`, `setVertexBuffer:offset:atIndex:`, `setVertexBufferOffset:atIndex:`, `setVertexBuffers:offsets:withRange:`, `setVertexBuffer:offset:attributeStride:atIndex:`, `setVertexBuffers:offsets:attributeStrides:withRange:`, `setVertexBufferOffset:attributeStride:atIndex:`, `setVertexBytes:length:attributeStride:atIndex:`, `setVertexTexture:atIndex:`, `setVertexTextures:withRange:`, `setVertexSamplerState:atIndex:`, `setVertexSamplerStates:withRange:`, `setVertexSamplerState:lodMinClamp:lodMaxClamp:atIndex:`, `setVertexSamplerStates:lodMinClamps:lodMaxClamps:withRange:`, `setVertexVisibleFunctionTable:atBufferIndex:`, `setVertexVisibleFunctionTables:withBufferRange:`, `setVertexIntersectionFunctionTable:atBufferIndex:`, `setVertexIntersectionFunctionTables:withBufferRange:`, `setVertexAccelerationStructure:atBufferIndex:`, `setViewport:`, `setViewports:count:`, `setFrontFacingWinding:`, `setVertexAmplificationCount:viewMappings:`, `setCullMode:`, `setDepthClipMode:`, `setDepthBias:slopeScale:clamp:`, `setDepthTestMinBound:maxBound:`, `setScissorRect:`, `setScissorRects:count:`, `setTriangleFillMode:`, `setFragmentBytes:length:atIndex:`, `setFragmentBuffer:offset:atIndex:`, `setFragmentBufferOffset:atIndex:`, `setFragmentBuffers:offsets:withRange:`, `setFragmentTexture:atIndex:`, `setFragmentTextures:withRange:`, `setFragmentSamplerState:atIndex:`, `setFragmentSamplerStates:withRange:`, `setFragmentSamplerState:lodMinClamp:lodMaxClamp:atIndex:`, `setFragmentSamplerStates:lodMinClamps:lodMaxClamps:withRange:`, `setFragmentVisibleFunctionTable:atBufferIndex:`, `setFragmentVisibleFunctionTables:withBufferRange:`, `setFragmentIntersectionFunctionTable:atBufferIndex:`, `setFragmentIntersectionFunctionTables:withBufferRange:`, `setFragmentAccelerationStructure:atBufferIndex:`, `setBlendColorRed:green:blue:alpha:`, `setDepthStencilState:`, `setStencilReferenceValue:`, `setStencilFrontReferenceValue:backReferenceValue:`, `setVisibilityResultMode:offset:`, `setColorStoreAction:atIndex:`, `setDepthStoreAction:`, `setStencilStoreAction:`, `setColorStoreActionOptions:atIndex:`, `setDepthStoreActionOptions:`, `setStencilStoreActionOptions:`, `setObjectBytes:length:atIndex:`, `setObjectBuffer:offset:atIndex:`, `setObjectBufferOffset:atIndex:`, `setObjectBuffers:offsets:withRange:`, `setObjectTexture:atIndex:`, `setObjectTextures:withRange:`, `setObjectSamplerState:atIndex:`, `setObjectSamplerStates:withRange:`, `setObjectSamplerState:lodMinClamp:lodMaxClamp:atIndex:`, `setObjectSamplerStates:lodMinClamps:lodMaxClamps:withRange:`, `setObjectThreadgroupMemoryLength:atIndex:`, `setMeshBytes:length:atIndex:`, `setMeshBuffer:offset:atIndex:`, `setMeshBufferOffset:atIndex:`, `setMeshBuffers:offsets:withRange:`, `setMeshTexture:atIndex:`, `setMeshTextures:withRange:`, `setMeshSamplerState:atIndex:`, `setMeshSamplerStates:withRange:`, `setMeshSamplerState:lodMinClamp:lodMaxClamp:atIndex:`, `setMeshSamplerStates:lodMinClamps:lodMaxClamps:withRange:`, `drawMeshThreadgroups:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `drawMeshThreads:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `drawMeshThreadgroupsWithIndirectBuffer:indirectBufferOffset:threadsPerObjectThreadgroup:threadsPerMeshThreadgroup:`, `drawPrimitives:vertexStart:vertexCount:instanceCount:`, `drawPrimitives:vertexStart:vertexCount:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferOffset:instanceCount:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferOffset:`, `drawPrimitives:vertexStart:vertexCount:instanceCount:baseInstance:`, `drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferOffset:instanceCount:baseVertex:baseInstance:`, `drawPrimitives:indirectBuffer:indirectBufferOffset:`, `drawIndexedPrimitives:indexType:indexBuffer:indexBufferOffset:indirectBuffer:indirectBufferOffset:`, `textureBarrier`, `updateFence:afterStages:`, `waitForFence:beforeStages:`, `setTessellationFactorBuffer:offset:instanceStride:`, `setTessellationFactorScale:`, `drawPatches:patchStart:patchCount:patchIndexBuffer:patchIndexBufferOffset:instanceCount:baseInstance:`, `drawPatches:patchIndexBuffer:patchIndexBufferOffset:indirectBuffer:indirectBufferOffset:`, `drawIndexedPatches:patchStart:patchCount:patchIndexBuffer:patchIndexBufferOffset:controlPointIndexBuffer:controlPointIndexBufferOffset:instanceCount:baseInstance:`, `drawIndexedPatches:patchIndexBuffer:patchIndexBufferOffset:controlPointIndexBuffer:controlPointIndexBufferOffset:indirectBuffer:indirectBufferOffset:`, `setTileBytes:length:atIndex:`, `setTileBuffer:offset:atIndex:`, `setTileBufferOffset:atIndex:`, `setTileBuffers:offsets:withRange:`, `setTileTexture:atIndex:`, `setTileTextures:withRange:`, `setTileSamplerState:atIndex:`, `setTileSamplerStates:withRange:`, `setTileSamplerState:lodMinClamp:lodMaxClamp:atIndex:`, `setTileSamplerStates:lodMinClamps:lodMaxClamps:withRange:`, `setTileVisibleFunctionTable:atBufferIndex:`, `setTileVisibleFunctionTables:withBufferRange:`, `setTileIntersectionFunctionTable:atBufferIndex:`, `setTileIntersectionFunctionTables:withBufferRange:`, `setTileAccelerationStructure:atBufferIndex:`, `dispatchThreadsPerTile:`, `setThreadgroupMemoryLength:offset:atIndex:`, `useResource:usage:`, `useResources:count:usage:`, `useResource:usage:stages:`, `useResources:count:usage:stages:`, `useHeap:`, `useHeaps:count:`, `useHeap:stages:`, `useHeaps:count:stages:`, `executeCommandsInBuffer:withRange:`, `executeCommandsInBuffer:indirectBuffer:indirectBufferOffset:`, `memoryBarrierWithScope:afterStages:beforeStages:`, `memoryBarrierWithResources:count:afterStages:beforeStages:`, `sampleCountersInBuffer:atSampleIndex:withBarrier:`, `setColorAttachmentMap:`. Propriedades: `tileWidth`, `tileHeight`
- **MTLRenderPassAttachmentDescriptor**. Propriedades: `texture`, `level`, `slice`, `depthPlane`, `resolveTexture`, `resolveLevel`, `resolveSlice`, `resolveDepthPlane`, `loadAction`, `storeAction`, `storeActionOptions`
- **MTLRenderPassColorAttachmentDescriptor**. Propriedades: `clearColor`
- **MTLRenderPassDepthAttachmentDescriptor**. Propriedades: `clearDepth`, `depthResolveFilter`
- **MTLRenderPassStencilAttachmentDescriptor**. Propriedades: `clearStencil`, `stencilResolveFilter`
- **MTLRenderPassColorAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLRenderPassSampleBufferAttachmentDescriptor**. Propriedades: `sampleBuffer`, `startOfVertexSampleIndex`, `endOfVertexSampleIndex`, `startOfFragmentSampleIndex`, `endOfFragmentSampleIndex`
- **MTLRenderPassSampleBufferAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLRenderPassDescriptor**. Métodos: `renderPassDescriptor`, `setSamplePositions:count:`, `getSamplePositions:count:`. Propriedades: `colorAttachments`, `depthAttachment`, `stencilAttachment`, `visibilityResultBuffer`, `renderTargetArrayLength`, `imageblockSampleLength`, `threadgroupMemoryLength`, `tileWidth`, `tileHeight`, `defaultRasterSampleCount`, `renderTargetWidth`, `renderTargetHeight`, `rasterizationRateMap`, `sampleBufferAttachments`, `visibilityResultType`, `supportColorAttachmentMapping`
- **MTLRenderPipelineColorAttachmentDescriptor**. Propriedades: `pixelFormat`, `blendingEnabled`, `sourceRGBBlendFactor`, `destinationRGBBlendFactor`, `rgbBlendOperation`, `sourceAlphaBlendFactor`, `destinationAlphaBlendFactor`, `alphaBlendOperation`, `writeMask`
- **MTLLogicalToPhysicalColorAttachmentMap**. Métodos: `setPhysicalIndex:forLogicalIndex:`, `getPhysicalIndexForLogicalIndex:`, `reset`
- **MTLRenderPipelineReflection**. Propriedades: `vertexBindings`, `fragmentBindings`, `tileBindings`, `objectBindings`, `meshBindings`, `vertexArguments`, `fragmentArguments`, `tileArguments`
- **MTLRenderPipelineDescriptor**. Métodos: `reset`. Propriedades: `label`, `vertexFunction`, `fragmentFunction`, `vertexDescriptor`, `sampleCount`, `rasterSampleCount`, `alphaToCoverageEnabled`, `alphaToOneEnabled`, `rasterizationEnabled`, `maxVertexAmplificationCount`, `colorAttachments`, `depthAttachmentPixelFormat`, `stencilAttachmentPixelFormat`, `inputPrimitiveTopology`, `tessellationPartitionMode`, `maxTessellationFactor`, `tessellationFactorScaleEnabled`, `tessellationFactorFormat`, `tessellationControlPointIndexType`, `tessellationFactorStepFunction`, `tessellationOutputWindingOrder`, `vertexBuffers`, `fragmentBuffers`, `supportIndirectCommandBuffers`, `binaryArchives`, `vertexPreloadedLibraries`, `fragmentPreloadedLibraries`, `vertexLinkedFunctions`, `fragmentLinkedFunctions`, `supportAddingVertexBinaryFunctions`, `supportAddingFragmentBinaryFunctions`, `maxVertexCallStackDepth`, `maxFragmentCallStackDepth`, `shaderValidation`
- **MTLRenderPipelineFunctionsDescriptor**. Propriedades: `vertexAdditionalBinaryFunctions`, `fragmentAdditionalBinaryFunctions`, `tileAdditionalBinaryFunctions`
- **MTLRenderPipelineState**. Métodos: `functionHandleWithName:stage:`, `functionHandleWithBinaryFunction:stage:`, `newRenderPipelineStateWithBinaryFunctions:error:`, `newRenderPipelineDescriptorForSpecialization`, `imageblockMemoryLengthForDimensions:`, `functionHandleWithFunction:stage:`, `newVisibleFunctionTableWithDescriptor:stage:`, `newIntersectionFunctionTableWithDescriptor:stage:`, `newRenderPipelineStateWithAdditionalBinaryFunctions:error:`. Propriedades: `label`, `device`, `reflection`, `maxTotalThreadsPerThreadgroup`, `threadgroupSizeMatchesTileSize`, `imageblockSampleLength`, `supportIndirectCommandBuffers`, `maxTotalThreadsPerObjectThreadgroup`, `maxTotalThreadsPerMeshThreadgroup`, `objectThreadExecutionWidth`, `meshThreadExecutionWidth`, `maxTotalThreadgroupsPerMeshGrid`, `gpuResourceID`, `shaderValidation`, `requiredThreadsPerTileThreadgroup`, `requiredThreadsPerObjectThreadgroup`, `requiredThreadsPerMeshThreadgroup`
- **MTLRenderPipelineColorAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLTileRenderPipelineColorAttachmentDescriptor**. Propriedades: `pixelFormat`
- **MTLTileRenderPipelineColorAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLTileRenderPipelineDescriptor**. Métodos: `reset`. Propriedades: `label`, `tileFunction`, `rasterSampleCount`, `colorAttachments`, `threadgroupSizeMatchesTileSize`, `tileBuffers`, `maxTotalThreadsPerThreadgroup`, `binaryArchives`, `preloadedLibraries`, `linkedFunctions`, `supportAddingBinaryFunctions`, `maxCallStackDepth`, `shaderValidation`, `requiredThreadsPerThreadgroup`
- **MTLMeshRenderPipelineDescriptor**. Métodos: `reset`. Propriedades: `label`, `objectFunction`, `meshFunction`, `fragmentFunction`, `maxTotalThreadsPerObjectThreadgroup`, `maxTotalThreadsPerMeshThreadgroup`, `objectThreadgroupSizeIsMultipleOfThreadExecutionWidth`, `meshThreadgroupSizeIsMultipleOfThreadExecutionWidth`, `payloadMemoryLength`, `maxTotalThreadgroupsPerMeshGrid`, `objectBuffers`, `meshBuffers`, `fragmentBuffers`, `rasterSampleCount`, `alphaToCoverageEnabled`, `alphaToOneEnabled`, `rasterizationEnabled`, `maxVertexAmplificationCount`, `colorAttachments`, `depthAttachmentPixelFormat`, `stencilAttachmentPixelFormat`, `supportIndirectCommandBuffers`, `binaryArchives`, `objectLinkedFunctions`, `meshLinkedFunctions`, `fragmentLinkedFunctions`, `shaderValidation`, `requiredThreadsPerObjectThreadgroup`, `requiredThreadsPerMeshThreadgroup`
- **MTLResidencySetDescriptor**. Propriedades: `label`, `initialCapacity`
- **MTLResidencySet**. Métodos: `requestResidency`, `endResidency`, `addAllocation:`, `addAllocations:count:`, `removeAllocation:`, `removeAllocations:count:`, `removeAllAllocations`, `containsAllocation:`, `commit`. Propriedades: `device`, `label`, `allocatedSize`, `allAllocations`, `allocationCount`
- **MTLResource**. Métodos: `setPurgeableState:`, `makeAliasable`, `isAliasable`, `setOwnerWithIdentity:`. Propriedades: `label`, `device`, `cpuCacheMode`, `storageMode`, `hazardTrackingMode`, `resourceOptions`, `heap`, `heapOffset`, `allocatedSize`
- **MTLResourceStateCommandEncoder**. Métodos: `updateTextureMappings:mode:regions:mipLevels:slices:numRegions:`, `updateTextureMapping:mode:region:mipLevel:slice:`, `updateTextureMapping:mode:indirectBuffer:indirectBufferOffset:`, `updateFence:`, `waitForFence:`, `moveTextureMappingsFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:`
- **MTLResourceStatePassSampleBufferAttachmentDescriptor**. Propriedades: `sampleBuffer`, `startOfEncoderSampleIndex`, `endOfEncoderSampleIndex`
- **MTLResourceStatePassSampleBufferAttachmentDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLResourceStatePassDescriptor**. Métodos: `resourceStatePassDescriptor`. Propriedades: `sampleBufferAttachments`
- **MTLResourceViewPoolDescriptor**. Propriedades: `resourceViewCount`, `label`
- **MTLResourceViewPool**. Métodos: `copyResourceViewsFromPool:sourceRange:destinationIndex:`. Propriedades: `baseResourceID`, `resourceViewCount`, `device`, `label`
- **MTLSamplerDescriptor**. Propriedades: `minFilter`, `magFilter`, `mipFilter`, `maxAnisotropy`, `sAddressMode`, `tAddressMode`, `rAddressMode`, `borderColor`, `reductionMode`, `normalizedCoordinates`, `lodMinClamp`, `lodMaxClamp`, `lodAverage`, `lodBias`, `compareFunction`, `supportArgumentBuffers`, `label`
- **MTLSamplerState**. Propriedades: `label`, `device`, `gpuResourceID`
- **MTLBufferLayoutDescriptor**. Propriedades: `stride`, `stepFunction`, `stepRate`
- **MTLBufferLayoutDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLAttributeDescriptor**. Propriedades: `format`, `offset`, `bufferIndex`
- **MTLAttributeDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLStageInputOutputDescriptor**. Métodos: `stageInputOutputDescriptor`, `reset`. Propriedades: `layouts`, `attributes`, `indexType`, `indexBufferIndex`
- **MTLTensorExtents**. Métodos: `initWithRank:values:`, `extentAtDimensionIndex:`. Propriedades: `rank`
- **MTLTensorAuxiliaryPlaneDescriptor**. Propriedades: `dataType`, `blockFactors`
- **MTLTensorAuxiliaryPlaneDescriptorMap**. Métodos: `setDescriptor:forPlane:`, `descriptorForPlane:`, `reset`
- **MTLTensorDescriptor**. Propriedades: `dimensions`, `strides`, `dataType`, `usage`, `auxiliaryPlanes`, `resourceOptions`, `cpuCacheMode`, `storageMode`, `hazardTrackingMode`
- **MTLTensorBufferAttachments**. Métodos: `setBuffer:offset:forPlane:`, `bufferForPlane:`, `offsetForPlane:`, `reset`
- **MTLTensorAuxiliaryPlane**. Propriedades: `dataType`, `blockFactors`, `buffer`, `bufferOffset`, `planeType`
- **MTLTensor**. Métodos: `replaceSliceOrigin:sliceDimensions:withBytes:strides:`, `getBytes:strides:fromSliceOrigin:sliceDimensions:`, `getBytes:strides:fromSliceOrigin:sliceDimensions:plane:`, `replaceSliceOrigin:sliceDimensions:plane:withBytes:strides:`. Propriedades: `gpuResourceID`, `buffer`, `bufferOffset`, `strides`, `dimensions`, `dataType`, `usage`, `auxiliaryPlanes`
- **MTLSharedTextureHandle**. Propriedades: `device`, `label`
- **MTLTextureDescriptor**. Métodos: `texture2DDescriptorWithPixelFormat:width:height:mipmapped:`, `textureCubeDescriptorWithPixelFormat:size:mipmapped:`, `textureBufferDescriptorWithPixelFormat:width:resourceOptions:usage:`. Propriedades: `textureType`, `pixelFormat`, `width`, `height`, `depth`, `mipmapLevelCount`, `sampleCount`, `arrayLength`, `resourceOptions`, `cpuCacheMode`, `storageMode`, `hazardTrackingMode`, `usage`, `allowGPUOptimizedContents`, `compressionType`, `swizzle`, `placementSparsePageSize`
- **MTLTextureViewDescriptor**. Propriedades: `pixelFormat`, `textureType`, `levelRange`, `sliceRange`, `swizzle`, `minLOD`
- **MTLTexture**. Métodos: `getBytes:bytesPerRow:bytesPerImage:fromRegion:mipmapLevel:slice:`, `replaceRegion:mipmapLevel:slice:withBytes:bytesPerRow:bytesPerImage:`, `getBytes:bytesPerRow:fromRegion:mipmapLevel:`, `replaceRegion:mipmapLevel:withBytes:bytesPerRow:`, `newTextureViewWithPixelFormat:`, `newTextureViewWithPixelFormat:textureType:levels:slices:`, `newSharedTextureHandle`, `newTextureViewWithDescriptor:`, `newRemoteTextureViewForDevice:`, `newTextureViewWithPixelFormat:textureType:levels:slices:swizzle:`. Propriedades: `rootResource`, `parentTexture`, `parentRelativeLevel`, `parentRelativeSlice`, `buffer`, `bufferOffset`, `bufferBytesPerRow`, `iosurface`, `iosurfacePlane`, `textureType`, `pixelFormat`, `width`, `height`, `depth`, `mipmapLevelCount`, `sampleCount`, `arrayLength`, `usage`, `shareable`, `framebufferOnly`, `firstMipmapInTail`, `tailSizeInBytes`, `isSparse`, `allowGPUOptimizedContents`, `compressionType`, `gpuResourceID`, `remoteStorageTexture`, `swizzle`, `sparseTextureTier`, `minLOD`
- **MTLTextureViewPool**. Métodos: `setTextureView:atIndex:`, `setTextureView:descriptor:atIndex:`, `setTextureViewFromBuffer:descriptor:offset:bytesPerRow:atIndex:`
- **MTLVertexBufferLayoutDescriptor**. Propriedades: `stride`, `stepFunction`, `stepRate`
- **MTLVertexBufferLayoutDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLVertexAttributeDescriptor**. Propriedades: `format`, `offset`, `bufferIndex`
- **MTLVertexAttributeDescriptorArray**. Métodos: `objectAtIndexedSubscript:`, `setObject:atIndexedSubscript:`
- **MTLVertexDescriptor**. Métodos: `vertexDescriptor`, `reset`. Propriedades: `layouts`, `attributes`
- **MTLVisibleFunctionTableDescriptor**. Métodos: `visibleFunctionTableDescriptor`. Propriedades: `functionCount`
- **MTLVisibleFunctionTable**. Métodos: `setFunction:atIndex:`, `setFunctions:withRange:`. Propriedades: `gpuResourceID`

</details>

<details>
<summary><b>Metal: funções C</b> (8)</summary>

`MTLCreateSystemDefaultDevice`, `MTLCopyAllDevices`, `MTLCopyAllDevicesWithObserver`, `MTLRemoveDeviceObserver`, `MTLIOCompressionContextDefaultChunkSize`, `MTLIOCreateCompressionContext`, `MTLIOCompressionContextAppendData`, `MTLIOFlushAndDestroyCompressionContext`

</details>

<details>
<summary><b>Metal: enumerações</b> (129)</summary>

`MTL4BinaryFunctionOptions`, `MTL4VisibilityOptions`, `MTL4CommandQueueError`, `MTL4CompilerTaskStatus`, `MTL4CounterHeapType`, `MTL4TimestampGranularity`, `MTL4PipelineDataSetSerializerConfiguration`, `MTL4ShaderReflection`, `MTL4AlphaToOneState`, `MTL4AlphaToCoverageState`, `MTL4BlendState`, `MTL4IndirectCommandBufferSupportState`, `MTL4RenderEncoderOptions`, `MTL4LogicalToPhysicalColorAttachmentMappingState`, `MTLAccelerationStructureRefitOptions`, `MTLAccelerationStructureUsage`, `MTLAccelerationStructureInstanceOptions`, `MTLMatrixLayout`, `MTLMotionBorderMode`, `MTLCurveType`, `MTLCurveBasis`, `MTLCurveEndCaps`, `MTLAccelerationStructureInstanceDescriptorType`, `MTLTransformType`, `MTLIndexType`, `MTLBindingType`, `MTLArgumentType`, `MTLBindingAccess`, `MTLBinaryArchiveError`, `MTLBlitOption`, `MTLCaptureError`, `MTLCaptureDestination`, `MTLCommandBufferStatus`, `MTLCommandBufferError`, `MTLCommandBufferErrorOption`, `MTLCommandEncoderErrorState`, `MTLDispatchType`, `MTLResourceUsage`, `MTLBarrierScope`, `MTLStages`, `MTLCounterSampleBufferError`, `MTLDataType`, `MTLCompareFunction`, `MTLStencilOperation`, `MTLIOCompressionMethod`, `MTLFeatureSet`, `MTLGPUFamily`, `MTLDeviceLocation`, `MTLPipelineOption`, `MTLReadWriteTextureTier`, `MTLArgumentBuffersTier`, `MTLSparseTextureRegionAlignmentMode`, `MTLCounterSamplingPoint`, `MTLDeviceError`, `MTLDynamicLibraryError`, `MTLFunctionOptions`, `MTLFunctionLogType`, `MTLStitchedLibraryOptions`, `MTLHeapType`, `MTLIOStatus`, `MTLIOPriority`, `MTLIOCommandQueueType`, `MTLIOCompressionStatus`, `MTLIndirectCommandType`, `MTLIntersectionFunctionSignature`, `MTLPatchType`, `MTLFunctionType`, `MTLLanguageVersion`, `MTLLibraryType`, `MTLLibraryOptimizationLevel`, `MTLCompileSymbolVisibility`, `MTLMathMode`, `MTLMathFloatingPointFunctions`, `MTLFloatingPointConversionRoundingMode`, `MTLLibraryError`, `MTLLogLevel`, `MTLLogStateError`, `MTLMutability`, `MTLShaderValidation`, `MTLForwardProgressUsage`, `MTLPixelFormat`, `MTLPrimitiveType`, `MTLVisibilityResultMode`, `MTLCullMode`, `MTLWinding`, `MTLDepthClipMode`, `MTLTriangleFillMode`, `MTLRenderStages`, `MTLLoadAction`, `MTLStoreAction`, `MTLStoreActionOptions`, `MTLVisibilityResultType`, `MTLMultisampleDepthResolveFilter`, `MTLMultisampleStencilResolveFilter`, `MTLBlendFactor`, `MTLBlendOperation`, `MTLColorWriteMask`, `MTLPrimitiveTopologyClass`, `MTLTessellationPartitionMode`, `MTLTessellationFactorStepFunction`, `MTLTessellationFactorFormat`, `MTLTessellationControlPointIndexType`, `MTLPurgeableState`, `MTLCPUCacheMode`, `MTLStorageMode`, `MTLHazardTrackingMode`, `MTLResourceOptions`, `MTLSparsePageSize`, `MTLBufferSparseTier`, `MTLTextureSparseTier`, `MTLSparseTextureMappingMode`, `MTLSamplerMinMagFilter`, `MTLSamplerMipFilter`, `MTLSamplerAddressMode`, `MTLSamplerBorderColor`, `MTLSamplerReductionMode`, `MTLAttributeFormat`, `MTLStepFunction`, `MTLTensorDataType`, `MTLTensorError`, `MTLTensorUsage`, `MTLTensorPlaneType`, `MTLTextureType`, `MTLTextureSwizzle`, `MTLTextureUsage`, `MTLTextureCompressionType`, `MTLContentionRelief`, `MTLVertexFormat`, `MTLVertexStepFunction`

</details>

<details>
<summary><b>MetalFX: classes e protocolos</b> (17)</summary>

- **MTL4FXFrameInterpolator**. Métodos: `encodeToCommandBuffer:`
- **MTL4FXSpatialScaler**. Métodos: `encodeToCommandBuffer:`
- **MTL4FXTemporalDenoisedScaler**. Métodos: `encodeToCommandBuffer:`
- **MTL4FXTemporalScaler**. Métodos: `encodeToCommandBuffer:`
- **MTLFXFrameInterpolatorDescriptor**. Métodos: `newFrameInterpolatorWithDevice:`, `newFrameInterpolatorWithDevice:compiler:`, `supportsMetal4FX:`, `supportsDevice:`. Propriedades: `colorTextureFormat`, `outputTextureFormat`, `depthTextureFormat`, `motionTextureFormat`, `uiTextureFormat`, `scaler`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `distortionTextureEnabled`, `requiresPrevColorTexture`
- **MTLFXFrameInterpolatorBase**. Propriedades: `colorTextureUsage`, `outputTextureUsage`, `depthTextureUsage`, `motionTextureUsage`, `uiTextureUsage`, `colorTextureFormat`, `depthTextureFormat`, `motionTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `uiTextureFormat`, `contentWidth`, `contentHeight`, `depthContentOffsetX`, `depthContentOffsetY`, `motionContentOffsetX`, `motionContentOffsetY`, `outputOffsetX`, `outputOffsetY`, `distortionOffsetX`, `distortionOffsetY`, `distortionWidth`, `distortionHeight`, `colorTexture`, `prevColorTexture`, `depthTexture`, `motionTexture`, `motionVectorScaleX`, `motionVectorScaleY`, `deltaTime`, `nearPlane`, `farPlane`, `fieldOfView`, `aspectRatio`, `worldToViewMatrix`, `viewToClipMatrix`, `uiTexture`, `jitterOffsetX`, `jitterOffsetY`, `uiTextureComposited`, `shouldResetHistory`, `outputTexture`, `distortionTexture`, `fence`, `depthReversed`
- **MTLFXFrameInterpolator**. Métodos: `encodeToCommandBuffer:`
- **MTLFXSpatialScalerDescriptor**. Métodos: `newSpatialScalerWithDevice:`, `newSpatialScalerWithDevice:compiler:`, `supportsMetal4FX:`, `supportsDevice:`. Propriedades: `colorTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `colorProcessingMode`
- **MTLFXSpatialScalerBase**. Propriedades: `colorTextureUsage`, `outputTextureUsage`, `inputContentWidth`, `inputContentHeight`, `colorTexture`, `outputTexture`, `colorTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `colorProcessingMode`, `fence`
- **MTLFXSpatialScaler**. Métodos: `encodeToCommandBuffer:`
- **MTLFXTemporalDenoisedScalerDescriptor**. Métodos: `newTemporalDenoisedScalerWithDevice:`, `newTemporalDenoisedScalerWithDevice:compiler:`, `supportedInputContentMinScaleForDevice:`, `supportedInputContentMaxScaleForDevice:`, `supportsMetal4FX:`, `supportsDevice:`. Propriedades: `colorTextureFormat`, `depthTextureFormat`, `motionTextureFormat`, `diffuseAlbedoTextureFormat`, `specularAlbedoTextureFormat`, `normalTextureFormat`, `roughnessTextureFormat`, `specularHitDistanceTextureFormat`, `denoiseStrengthMaskTextureFormat`, `transparencyOverlayTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `requiresSynchronousInitialization`, `autoExposureEnabled`, `reactiveMaskTextureEnabled`, `reactiveMaskTextureFormat`, `specularHitDistanceTextureEnabled`, `denoiseStrengthMaskTextureEnabled`, `transparencyOverlayTextureEnabled`
- **MTLFXTemporalDenoisedScalerBase**. Propriedades: `colorTextureUsage`, `depthTextureUsage`, `motionTextureUsage`, `reactiveMaskTextureUsage`, `reactiveTextureUsage`, `diffuseAlbedoTextureUsage`, `specularAlbedoTextureUsage`, `normalTextureUsage`, `roughnessTextureUsage`, `specularHitDistanceTextureUsage`, `denoiseStrengthMaskTextureUsage`, `transparencyOverlayTextureUsage`, `outputTextureUsage`, `colorTexture`, `depthTexture`, `motionTexture`, `diffuseAlbedoTexture`, `specularAlbedoTexture`, `normalTexture`, `roughnessTexture`, `specularHitDistanceTexture`, `denoiseStrengthMaskTexture`, `transparencyOverlayTexture`, `outputTexture`, `exposureTexture`, `preExposure`, `reactiveMaskTexture`, `jitterOffsetX`, `jitterOffsetY`, `motionVectorScaleX`, `motionVectorScaleY`, `shouldResetHistory`, `depthReversed`, `colorTextureFormat`, `depthTextureFormat`, `motionTextureFormat`, `diffuseAlbedoTextureFormat`, `specularAlbedoTextureFormat`, `normalTextureFormat`, `roughnessTextureFormat`, `specularHitDistanceTextureFormat`, `denoiseStrengthMaskTextureFormat`, `transparencyOverlayTextureFormat`, `reactiveMaskTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `inputContentMinScale`, `inputContentMaxScale`, `worldToViewMatrix`, `viewToClipMatrix`, `fence`
- **MTLFXTemporalDenoisedScaler**. Métodos: `encodeToCommandBuffer:`
- **MTLFXTemporalScalerDescriptor**. Métodos: `newTemporalScalerWithDevice:`, `newTemporalScalerWithDevice:compiler:`, `supportedInputContentMinScaleForDevice:`, `supportedInputContentMaxScaleForDevice:`, `supportsDevice:`, `supportsMetal4FX:`. Propriedades: `colorTextureFormat`, `depthTextureFormat`, `motionTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `autoExposureEnabled`, `requiresSynchronousInitialization`, `inputContentPropertiesEnabled`, `inputContentMinScale`, `inputContentMaxScale`, `outputResolutionMotionVectorsEnabled`, `jitteredMotionVectorsEnabled`, `reactiveMaskTextureEnabled`, `reactiveMaskTextureFormat`
- **MTLFXFrameInterpolatableScaler**
- **MTLFXTemporalScalerBase**. Propriedades: `colorTextureUsage`, `depthTextureUsage`, `motionTextureUsage`, `reactiveMaskTextureUsage`, `reactiveTextureUsage`, `outputTextureUsage`, `inputContentWidth`, `inputContentHeight`, `colorContentOffsetX`, `colorContentOffsetY`, `depthContentOffsetX`, `depthContentOffsetY`, `motionContentOffsetX`, `motionContentOffsetY`, `reactiveMaskContentOffsetX`, `reactiveMaskContentOffsetY`, `outputOffsetX`, `outputOffsetY`, `colorTexture`, `depthTexture`, `motionTexture`, `outputTexture`, `exposureTexture`, `reactiveMaskTexture`, `preExposure`, `jitterOffsetX`, `jitterOffsetY`, `motionVectorScaleX`, `motionVectorScaleY`, `reset`, `depthReversed`, `colorTextureFormat`, `depthTextureFormat`, `motionTextureFormat`, `reactiveMaskTextureFormat`, `outputTextureFormat`, `inputWidth`, `inputHeight`, `outputWidth`, `outputHeight`, `inputContentMinScale`, `inputContentMaxScale`, `fence`
- **MTLFXTemporalScaler**. Métodos: `encodeToCommandBuffer:`

</details>

<details>
<summary><b>MetalFX: enumerações</b> (1)</summary>

`MTLFXSpatialScalerColorProcessingMode`

</details>

<details>
<summary><b>MetalKit: classes e protocolos</b> (7)</summary>

- **MTKMeshBufferAllocator**. Métodos: `init`, `initWithDevice:`. Propriedades: `device`
- **MTKMeshBuffer**. Métodos: `init`. Propriedades: `length`, `allocator`, `zone`, `buffer`, `offset`, `type`
- **MTKSubmesh**. Métodos: `init`. Propriedades: `primitiveType`, `indexType`, `indexBuffer`, `indexCount`, `mesh`, `name`
- **MTKMesh**. Métodos: `init`, `initWithMesh:device:error:`, `newMeshesFromAsset:device:sourceMeshes:error:`. Propriedades: `vertexBuffers`, `vertexDescriptor`, `submeshes`, `vertexCount`, `name`
- **MTKTextureLoader**. Métodos: `init`, `initWithDevice:`, `newTextureWithContentsOfURL:options:completionHandler:`, `newTextureWithName:scaleFactor:bundle:options:completionHandler:`, `newTextureWithName:scaleFactor:displayGamut:bundle:options:completionHandler:`, `newTexturesWithContentsOfURLs:options:completionHandler:`, `newTexturesWithNames:scaleFactor:bundle:options:completionHandler:`, `newTexturesWithNames:scaleFactor:displayGamut:bundle:options:completionHandler:`, `newTextureWithData:options:completionHandler:`, `newTextureWithCGImage:options:completionHandler:`, `newTextureWithMDLTexture:options:completionHandler:`, `newTextureWithContentsOfURL:options:error:`, `newTexturesWithContentsOfURLs:options:error:`, `newTextureWithData:options:error:`, `newTextureWithCGImage:options:error:`, `newTextureWithMDLTexture:options:error:`, `newTextureWithName:scaleFactor:bundle:options:error:`, `newTextureWithName:scaleFactor:displayGamut:bundle:options:error:`. Propriedades: `device`
- **MTKView**. Métodos: `initWithFrame:device:`, `initWithCoder:`, `releaseDrawables`, `draw`. Propriedades: `delegate`, `device`, `currentDrawable`, `framebufferOnly`, `depthStencilAttachmentTextureUsage`, `multisampleColorAttachmentTextureUsage`, `presentsWithTransaction`, `colorPixelFormat`, `depthStencilPixelFormat`, `depthStencilStorageMode`, `sampleCount`, `clearColor`, `clearDepth`, `clearStencil`, `depthStencilTexture`, `multisampleColorTexture`, `currentRenderPassDescriptor`, `currentMTL4RenderPassDescriptor`, `preferredFramesPerSecond`, `enableSetNeedsDisplay`, `autoResizeDrawable`, `drawableSize`, `preferredDrawableSize`, `preferredDevice`, `paused`, `colorspace`, `residencySet`
- **MTKViewDelegate**. Métodos: `mtkView:drawableSizeWillChange:`, `drawInMTKView:`

</details>

<details>
<summary><b>MetalKit: funções C</b> (6)</summary>

`MTKModelIOVertexDescriptorFromMetal`, `MTKModelIOVertexDescriptorFromMetalWithError`, `MTKMetalVertexDescriptorFromModelIO`, `MTKMetalVertexDescriptorFromModelIOWithError`, `MTKModelIOVertexFormatFromMetal`, `MTKMetalVertexFormatFromModelIO`

</details>

<details>
<summary><b>Metal Performance Shaders: classes e protocolos</b> (414)</summary>

`MPSPredicate`, `MPSHeapProvider`, `MPSCommandBuffer`, `MPSDeviceProvider`, `MPSImageDescriptor`, `MPSImageAllocator`, `MPSImage`, `MPSTemporaryImage`, `MPSKernel`, `MPSKeyedUnarchiver`, `MPSMatrixDescriptor`, `MPSVectorDescriptor`, `MPSMatrix`, `MPSVector`, `MPSTemporaryMatrix`, `MPSTemporaryVector`, `MPSNDArrayDescriptor`, `MPSNDArrayAllocator`, `MPSNDArray`, `MPSTemporaryNDArray`, `MPSStateResourceList`, `MPSState`, `MPSFColorConversion`, `MPSFunction`, `MPSImageConversion`, `MPSImageConvolution`, `MPSImageLaplacian`, `MPSImageBox`, `MPSImageTent`, `MPSImageGaussianBlur`, `MPSImageSobel`, `MPSImageCanny`, `MPSImagePyramid`, `MPSImageGaussianPyramid`, `MPSImageLaplacianPyramid`, `MPSImageLaplacianPyramidSubtract`, `MPSImageLaplacianPyramidAdd`, `MPSImageCopyToMatrix`, `MPSMatrixCopyToImage`, `MPSImageEuclideanDistanceTransform`, `MPSImageEDLines`, `MPSImageGuidedFilter`, `MPSImageHistogram`, `MPSImageNormalizedHistogram`, `MPSImageHistogramEqualization`, `MPSImageHistogramSpecification`, `MPSImageIntegral`, `MPSImageIntegralOfSquares`, `MPSUnaryImageKernel`, `MPSBinaryImageKernel`, `MPSImageFindKeypoints`, `MPSImageArithmetic`, `MPSImageAdd`, `MPSImageSubtract`, `MPSImageMultiply`, `MPSImageDivide`, `MPSImageMedian`, `MPSImageAreaMax`, `MPSImageAreaMin`, `MPSImageDilate`, `MPSImageErode`, `MPSImageReduceUnary`, `MPSImageReduceRowMin`, `MPSImageReduceColumnMin`, `MPSImageReduceRowMax`, `MPSImageReduceColumnMax`, `MPSImageReduceRowMean`, `MPSImageReduceColumnMean`, `MPSImageReduceRowSum`, `MPSImageReduceColumnSum`, `MPSImageScale`, `MPSImageLanczosScale`, `MPSImageBilinearScale`, `MPSImageStatisticsMinAndMax`, `MPSImageStatisticsMeanAndVariance`, `MPSImageStatisticsMean`, `MPSImageThresholdBinary`, `MPSImageThresholdBinaryInverse`, `MPSImageThresholdTruncate`, `MPSImageThresholdToZero`, `MPSImageThresholdToZeroInverse`, `MPSImageTranspose`, `MPSMatrixCopyDescriptor`, `MPSMatrixCopy`, `MPSMatrixDecompositionLU`, `MPSMatrixDecompositionCholesky`, `MPSMatrixFindTopK`, `MPSMatrixMultiplication`, `MPSMatrixVectorMultiplication`, `MPSMatrixRandomDistributionDescriptor`, `MPSMatrixRandom`, `MPSMatrixRandomMTGP32`, `MPSMatrixRandomPhilox`, `MPSMatrixSoftMax`, `MPSMatrixLogSoftMax`, `MPSMatrixSoftMaxGradient`, `MPSMatrixLogSoftMaxGradient`, `MPSMatrixSolveTriangular`, `MPSMatrixSolveLU`, `MPSMatrixSolveCholesky`, `MPSMatrixUnaryKernel`, `MPSMatrixBinaryKernel`, `MPSNDArrayGatherGradientState`, `MPSNDArrayGather`, `MPSNDArrayGatherGradient`, `MPSNDArrayGradientState`, `MPSNDArrayIdentity`, `MPSNDArrayMultiaryBase`, `MPSNDArrayMultiaryKernel`, `MPSNDArrayMultiaryGradientKernel`, `MPSNDArrayUnaryKernel`, `MPSNDArrayUnaryGradientKernel`, `MPSNDArrayBinaryKernel`, `MPSNDArrayBinaryPrimaryGradientKernel`, `MPSNDArrayBinarySecondaryGradientKernel`, `MPSNDArrayMatrixMultiplication`, `MPSNDArrayQuantizationDescriptor`, `MPSNDArrayAffineQuantizationDescriptor`, `MPSNDArrayLUTQuantizationDescriptor`, `MPSNDArrayQuantizedMatrixMultiplication`, `MPSNDArrayLUTDequantize`, `MPSNDArrayVectorLUTDequantize`, `MPSNDArrayAffineInt4Dequantize`, `MPSNDArrayStridedSlice`, `MPSNDArrayStridedSliceGradient`, `MPSCNNBatchNormalizationState`, `MPSCNNNormalizationMeanAndVarianceState`, `MPSCNNBatchNormalizationDataSource`, `MPSCNNBatchNormalization`, `MPSCNNBatchNormalizationStatistics`, `MPSCNNBatchNormalizationGradient`, `MPSCNNBatchNormalizationStatisticsGradient`, `MPSCNNConvolutionDescriptor`, `MPSCNNSubPixelConvolutionDescriptor`, `MPSCNNDepthWiseConvolutionDescriptor`, `MPSCNNConvolutionGradientState`, `MPSCNNConvolutionTransposeGradientState`, `MPSCNNConvolutionWeightsAndBiasesState`, `MPSCNNConvolutionDataSource`, `MPSCNNConvolution`, `MPSCNNConvolutionGradient`, `MPSCNNFullyConnected`, `MPSCNNFullyConnectedGradient`, `MPSCNNConvolutionTranspose`, `MPSCNNConvolutionTransposeGradient`, `MPSCNNBinaryConvolution`, `MPSCNNBinaryFullyConnected`, `MPSNNGramMatrixCalculation`, `MPSNNGramMatrixCalculationGradient`, `MPSCNNDropoutGradientState`, `MPSCNNDropout`, `MPSCNNDropoutGradient`, `MPSCNNGroupNormalizationGradientState`, `MPSCNNGroupNormalizationDataSource`, `MPSCNNGroupNormalization`, `MPSCNNGroupNormalizationGradient`, `MPSCNNInstanceNormalizationGradientState`, `MPSCNNInstanceNormalizationDataSource`, `MPSCNNInstanceNormalization`, `MPSCNNInstanceNormalizationGradient`, `MPSCNNKernel`, `MPSCNNBinaryKernel`, `MPSCNNGradientKernel`, `MPSCNNMultiaryKernel`, `MPSCNNLossDataDescriptor`, `MPSCNNLossLabels`, `MPSCNNLossDescriptor`, `MPSCNNLoss`, `MPSCNNYOLOLossDescriptor`, `MPSCNNYOLOLoss`, `MPSNNForwardLoss`, `MPSNNLossGradient`, `MPSNNInitialGradient`, `MPSCNNArithmeticGradientState`, `MPSCNNArithmetic`, `MPSCNNAdd`, `MPSCNNSubtract`, `MPSCNNMultiply`, `MPSCNNDivide`, `MPSNNCompare`, `MPSCNNArithmeticGradient`, `MPSCNNAddGradient`, `MPSCNNSubtractGradient`, `MPSCNNMultiplyGradient`, `MPSNNNeuronDescriptor`, `MPSCNNNeuron`, `MPSCNNNeuronGradient`, `MPSCNNNeuronLinear`, `MPSCNNNeuronReLU`, `MPSCNNNeuronPReLU`, `MPSCNNNeuronSigmoid`, `MPSCNNNeuronHardSigmoid`, `MPSCNNNeuronTanH`, `MPSCNNNeuronAbsolute`, `MPSCNNNeuronSoftPlus`, `MPSCNNNeuronSoftSign`, `MPSCNNNeuronELU`, `MPSCNNNeuronReLUN`, `MPSCNNNeuronPower`, `MPSCNNNeuronExponential`, `MPSCNNNeuronLogarithm`, `MPSCNNSpatialNormalization`, `MPSCNNSpatialNormalizationGradient`, `MPSCNNLocalContrastNormalization`, `MPSCNNLocalContrastNormalizationGradient`, `MPSCNNCrossChannelNormalization`, `MPSCNNCrossChannelNormalizationGradient`, `MPSCNNNormalizationGammaAndBetaState`, `MPSCNNPooling`, `MPSCNNPoolingMax`, `MPSCNNPoolingAverage`, `MPSCNNPoolingL2Norm`, `MPSCNNDilatedPoolingMax`, `MPSCNNPoolingGradient`, `MPSCNNPoolingAverageGradient`, `MPSCNNPoolingMaxGradient`, `MPSCNNPoolingL2NormGradient`, `MPSCNNDilatedPoolingMaxGradient`, `MPSCNNSoftMax`, `MPSCNNSoftMaxGradient`, `MPSCNNLogSoftMax`, `MPSCNNLogSoftMaxGradient`, `MPSCNNUpsampling`, `MPSCNNUpsamplingNearest`, `MPSCNNUpsamplingBilinear`, `MPSCNNUpsamplingGradient`, `MPSCNNUpsamplingNearestGradient`, `MPSCNNUpsamplingBilinearGradient`, `MPSMatrixBatchNormalization`, `MPSMatrixBatchNormalizationGradient`, `MPSMatrixFullyConnected`, `MPSMatrixFullyConnectedGradient`, `MPSMatrixNeuron`, `MPSMatrixNeuronGradient`, `MPSMatrixSum`, `MPSNNGradientState`, `MPSNNBinaryGradientState`, `MPSNNMultiaryGradientState`, `MPSNNGraph`, `MPSHandle`, `MPSNNTrainableNode`, `MPSNNImageNode`, `MPSNNStateNode`, `MPSNNGradientStateNode`, `MPSCNNConvolutionGradientStateNode`, `MPSCNNConvolutionTransposeGradientStateNode`, `MPSNNBinaryGradientStateNode`, `MPSNNMultiaryGradientStateNode`, `MPSNNArithmeticGradientStateNode`, `MPSNNFilterNode`, `MPSNNGradientFilterNode`, `MPSCNNConvolutionNode`, `MPSCNNFullyConnectedNode`, `MPSCNNBinaryConvolutionNode`, `MPSCNNBinaryFullyConnectedNode`, `MPSCNNConvolutionTransposeNode`, `MPSCNNConvolutionGradientNode`, `MPSCNNFullyConnectedGradientNode`, `MPSCNNConvolutionTransposeGradientNode`, `MPSCNNNeuronNode`, `MPSCNNNeuronAbsoluteNode`, `MPSCNNNeuronELUNode`, `MPSCNNNeuronReLUNNode`, `MPSCNNNeuronLinearNode`, `MPSCNNNeuronReLUNode`, `MPSCNNNeuronSigmoidNode`, `MPSCNNNeuronHardSigmoidNode`, `MPSCNNNeuronSoftPlusNode`, `MPSCNNNeuronSoftSignNode`, `MPSCNNNeuronTanHNode`, `MPSCNNNeuronPReLUNode`, `MPSCNNNeuronPowerNode`, `MPSCNNNeuronExponentialNode`, `MPSCNNNeuronLogarithmNode`, `MPSCNNNeuronGeLUNode`, `MPSCNNNeuronGradientNode`, `MPSNNUnaryReductionNode`, `MPSNNReductionRowMinNode`, `MPSNNReductionColumnMinNode`, `MPSNNReductionFeatureChannelsMinNode`, `MPSNNReductionFeatureChannelsArgumentMinNode`, `MPSNNReductionRowMaxNode`, `MPSNNReductionColumnMaxNode`, `MPSNNReductionFeatureChannelsMaxNode`, `MPSNNReductionFeatureChannelsArgumentMaxNode`, `MPSNNReductionRowMeanNode`, `MPSNNReductionColumnMeanNode`, `MPSNNReductionFeatureChannelsMeanNode`, `MPSNNReductionSpatialMeanNode`, `MPSNNReductionRowSumNode`, `MPSNNReductionColumnSumNode`, `MPSNNReductionFeatureChannelsSumNode`, `MPSCNNPoolingNode`, `MPSCNNPoolingAverageNode`, `MPSCNNPoolingL2NormNode`, `MPSCNNPoolingMaxNode`, `MPSCNNDilatedPoolingMaxNode`, `MPSCNNPoolingGradientNode`, `MPSCNNPoolingMaxGradientNode`, `MPSCNNPoolingAverageGradientNode`, `MPSCNNPoolingL2NormGradientNode`, `MPSCNNDilatedPoolingMaxGradientNode`, `MPSCNNNormalizationNode`, `MPSCNNSpatialNormalizationNode`, `MPSCNNSpatialNormalizationGradientNode`, `MPSCNNLocalContrastNormalizationNode`, `MPSCNNLocalContrastNormalizationGradientNode`, `MPSCNNCrossChannelNormalizationNode`, `MPSCNNCrossChannelNormalizationGradientNode`, `MPSCNNInstanceNormalizationNode`, `MPSCNNInstanceNormalizationGradientNode`, `MPSCNNGroupNormalizationNode`, `MPSCNNGroupNormalizationGradientNode`, `MPSCNNBatchNormalizationNode`, `MPSCNNBatchNormalizationGradientNode`, `MPSImageTransformProvider`, `MPSNNScaleNode`, `MPSNNBilinearScaleNode`, `MPSNNLanczosScaleNode`, `MPSNNBinaryArithmeticNode`, `MPSNNAdditionNode`, `MPSNNSubtractionNode`, `MPSNNMultiplicationNode`, `MPSNNDivisionNode`, `MPSNNComparisonNode`, `MPSNNArithmeticGradientNode`, `MPSNNAdditionGradientNode`, `MPSNNSubtractionGradientNode`, `MPSNNMultiplicationGradientNode`, `MPSCNNDropoutNode`, `MPSCNNDropoutGradientNode`, `MPSNNLabelsNode`, `MPSCNNLossNode`, `MPSCNNYOLOLossNode`, `MPSNNConcatenationNode`, `MPSNNConcatenationGradientNode`, `MPSNNReshapeNode`, `MPSNNReshapeGradientNode`, `MPSNNReductionSpatialMeanGradientNode`, `MPSNNPadNode`, `MPSNNPadGradientNode`, `MPSCNNSoftMaxNode`, `MPSCNNSoftMaxGradientNode`, `MPSCNNLogSoftMaxNode`, `MPSCNNLogSoftMaxGradientNode`, `MPSCNNUpsamplingNearestNode`, `MPSCNNUpsamplingBilinearNode`, `MPSCNNUpsamplingNearestGradientNode`, `MPSCNNUpsamplingBilinearGradientNode`, `MPSNNGramMatrixCallback`, `MPSNNGramMatrixCalculationNode`, `MPSNNGramMatrixCalculationGradientNode`, `MPSNNLossCallback`, `MPSNNForwardLossNode`, `MPSNNLossGradientNode`, `MPSNNInitialGradientNode`, `MPSNNGridSample`, `MPSNNOptimizerDescriptor`, `MPSNNOptimizer`, `MPSNNOptimizerStochasticGradientDescent`, `MPSNNOptimizerRMSProp`, `MPSNNOptimizerAdam`, `MPSNNReduceUnary`, `MPSNNReduceRowMin`, `MPSNNReduceColumnMin`, `MPSNNReduceFeatureChannelsMin`, `MPSNNReduceFeatureChannelsArgumentMin`, `MPSNNReduceRowMax`, `MPSNNReduceColumnMax`, `MPSNNReduceFeatureChannelsMax`, `MPSNNReduceFeatureChannelsArgumentMax`, `MPSNNReduceRowMean`, `MPSNNReduceColumnMean`, `MPSNNReduceFeatureChannelsMean`, `MPSNNReduceRowSum`, `MPSNNReduceColumnSum`, `MPSNNReduceFeatureChannelsSum`, `MPSNNReduceBinary`, `MPSNNReduceFeatureChannelsAndWeightsMean`, `MPSNNReduceFeatureChannelsAndWeightsSum`, `MPSNNLocalCorrelation`, `MPSNNReshape`, `MPSNNReshapeGradient`, `MPSNNPad`, `MPSNNPadGradient`, `MPSNNResizeBilinear`, `MPSNNCropAndResizeBilinear`, `MPSNNSlice`, `MPSNNPadding`, `MPSNNDefaultPadding`, `MPSImageSizeEncodingState`, `MPSRNNDescriptor`, `MPSRNNSingleGateDescriptor`, `MPSGRUDescriptor`, `MPSLSTMDescriptor`, `MPSRNNRecurrentImageState`, `MPSRNNImageInferenceLayer`, `MPSRNNRecurrentMatrixState`, `MPSRNNMatrixInferenceLayer`, `MPSRNNMatrixTrainingState`, `MPSRNNMatrixTrainingLayer`, `MPSAccelerationStructure`, `MPSAccelerationStructureGroup`, `MPSInstanceAccelerationStructure`, `MPSPolygonAccelerationStructure`, `MPSPolygonBuffer`, `MPSQuadrilateralAccelerationStructure`, `MPSRayIntersector`, `MPSSVGF`, `MPSSVGFTextureAllocator`, `MPSSVGFDefaultTextureAllocator`, `MPSSVGFDenoiser`, `MPSTemporalAA`, `MPSTriangleAccelerationStructure`

</details>

<details>
<summary><b>Metal Performance Shaders: funções C</b> (1)</summary>

`MPS_AVAILABLE_STARTING`

</details>

<details>
<summary><b>MPSGraph: operações e controle do grafo</b> (392)</summary>

`new`, `init`, `compileWithDevice:feeds:targetTensors:targetOperations:compilationDescriptor:`, `runWithFeeds:targetTensors:targetOperations:`, `runWithMTLCommandQueue:feeds:targetTensors:targetOperations:`, `runWithMTLCommandQueue:feeds:targetOperations:resultsDictionary:`, `runAsyncWithFeeds:targetTensors:targetOperations:executionDescriptor:`, `runAsyncWithMTLCommandQueue:feeds:targetTensors:targetOperations:executionDescriptor:`, `runAsyncWithMTLCommandQueue:feeds:targetOperations:resultsDictionary:executionDescriptor:`, `runAsyncWithMTL4CommandQueue:feeds:targetTensors:targetOperations:executionDescriptor:`, `runAsyncWithMTL4CommandQueue:feeds:targetOperations:resultsDictionary:executionDescriptor:`, `encodeToCommandBuffer:feeds:targetTensors:targetOperations:executionDescriptor:`, `encodeToCommandBuffer:feeds:targetOperations:resultsDictionary:executionDescriptor:`, `reLUWithTensor:name:`, `reLUGradientWithIncomingGradient:sourceTensor:name:`, `sigmoidWithTensor:name:`, `sigmoidGradientWithIncomingGradient:sourceTensor:name:`, `softMaxWithTensor:axis:name:`, `softMaxGradientWithIncomingGradient:sourceTensor:axis:name:`, `leakyReLUWithTensor:alpha:name:`, `leakyReLUWithTensor:alphaTensor:name:`, `leakyReLUGradientWithIncomingGradient:sourceTensor:alphaTensor:name:`, `identityWithTensor:name:`, `exponentWithTensor:name:`, `exponentBase2WithTensor:name:`, `exponentBase10WithTensor:name:`, `logarithmWithTensor:name:`, `logarithmBase2WithTensor:name:`, `logarithmBase10WithTensor:name:`, `squareWithTensor:name:`, `squareRootWithTensor:name:`, `reciprocalSquareRootWithTensor:name:`, `reverseSquareRootWithTensor:name:`, `reciprocalWithTensor:name:`, `absoluteWithTensor:name:`, `absoluteSquareWithTensor:name:`, `negativeWithTensor:name:`, `signWithTensor:name:`, `signbitWithTensor:name:`, `ceilWithTensor:name:`, `floorWithTensor:name:`, `roundWithTensor:name:`, `rintWithTensor:name:`, `sinWithTensor:name:`, `cosWithTensor:name:`, `tanWithTensor:name:`, `sinhWithTensor:name:`, `coshWithTensor:name:`, `tanhWithTensor:name:`, `asinWithTensor:name:`, `acosWithTensor:name:`, `atanWithTensor:name:`, `asinhWithTensor:name:`, `acoshWithTensor:name:`, `atanhWithTensor:name:`, `notWithTensor:name:`, `isInfiniteWithTensor:name:`, `isFiniteWithTensor:name:`, `isNaNWithTensor:name:`, `erfWithTensor:name:`, `truncateWithTensor:name:`, `bitwiseNOTWithTensor:name:`, `bitwisePopulationCountWithTensor:name:`, `conjugateWithTensor:name:`, `additionWithPrimaryTensor:secondaryTensor:name:`, `subtractionWithPrimaryTensor:secondaryTensor:name:`, `multiplicationWithPrimaryTensor:secondaryTensor:name:`, `divisionWithPrimaryTensor:secondaryTensor:name:`, `moduloWithPrimaryTensor:secondaryTensor:name:`, `powerWithPrimaryTensor:secondaryTensor:name:`, `minimumWithPrimaryTensor:secondaryTensor:name:`, `maximumWithPrimaryTensor:secondaryTensor:name:`, `minimumWithNaNPropagationWithPrimaryTensor:secondaryTensor:name:`, `maximumWithNaNPropagationWithPrimaryTensor:secondaryTensor:name:`, `equalWithPrimaryTensor:secondaryTensor:name:`, `notEqualWithPrimaryTensor:secondaryTensor:name:`, `lessThanWithPrimaryTensor:secondaryTensor:name:`, `lessThanOrEqualToWithPrimaryTensor:secondaryTensor:name:`, `greaterThanWithPrimaryTensor:secondaryTensor:name:`, `greaterThanOrEqualToWithPrimaryTensor:secondaryTensor:name:`, `logicalANDWithPrimaryTensor:secondaryTensor:name:`, `logicalORWithPrimaryTensor:secondaryTensor:name:`, `logicalNANDWithPrimaryTensor:secondaryTensor:name:`, `logicalNORWithPrimaryTensor:secondaryTensor:name:`, `logicalXORWithPrimaryTensor:secondaryTensor:name:`, `logicalXNORWithPrimaryTensor:secondaryTensor:name:`, `atan2WithPrimaryTensor:secondaryTensor:name:`, `bitwiseANDWithPrimaryTensor:secondaryTensor:name:`, `bitwiseORWithPrimaryTensor:secondaryTensor:name:`, `bitwiseXORWithPrimaryTensor:secondaryTensor:name:`, `bitwiseLeftShiftWithPrimaryTensor:secondaryTensor:name:`, `bitwiseRightShiftWithPrimaryTensor:secondaryTensor:name:`, `selectWithPredicateTensor:truePredicateTensor:falsePredicateTensor:name:`, `clampWithTensor:minValueTensor:maxValueTensor:name:`, `divisionNoNaNWithPrimaryTensor:secondaryTensor:name:`, `floorModuloWithPrimaryTensor:secondaryTensor:name:`, `realPartOfTensor:name:`, `imaginaryPartOfTensor:name:`, `complexTensorWithRealTensor:imaginaryTensor:name:`, `planarTensorWithComplexTensor:name:`, `gradientForPrimaryTensor:withTensors:name:`, `callSymbolName:inputTensors:outputTypes:name:`, `controlDependencyWithOperations:dependentBlock:name:`, `ifWithPredicateTensor:thenBlock:elseBlock:name:`, `whileWithInitialInputs:before:after:name:`, `forLoopWithLowerBound:upperBound:step:initialBodyArguments:body:name:`, `forLoopWithNumberOfIterations:initialBodyArguments:body:name:`, `convolution2DWithSourceTensor:weightsTensor:descriptor:name:`, `convolution2DDataGradientWithIncomingGradientTensor:weightsTensor:outputShape:forwardConvolutionDescriptor:name:`, `convolution2DDataGradientWithIncomingGradientTensor:weightsTensor:outputShapeTensor:forwardConvolutionDescriptor:name:`, `convolution2DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShape:forwardConvolutionDescriptor:name:`, `convolution2DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShapeTensor:forwardConvolutionDescriptor:name:`, `convolution3DWithSourceTensor:weightsTensor:descriptor:name:`, `convolution3DDataGradientWithIncomingGradientTensor:weightsTensor:outputShape:forwardConvolutionDescriptor:name:`, `convolution3DDataGradientWithIncomingGradientTensor:weightsTensor:outputShapeTensor:forwardConvolutionDescriptor:name:`, `convolution3DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShape:forwardConvolutionDescriptor:name:`, `convolution3DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShapeTensor:forwardConvolutionDescriptor:name:`, `convolutionTranspose2DWithSourceTensor:weightsTensor:outputShape:descriptor:name:`, `convolutionTranspose2DWithSourceTensor:weightsTensor:outputShapeTensor:descriptor:name:`, `convolutionTranspose2DDataGradientWithIncomingGradientTensor:weightsTensor:outputShape:forwardConvolutionDescriptor:name:`, `convolutionTranspose2DDataGradientWithIncomingGradientTensor:weightsTensor:outputShapeTensor:forwardConvolutionDescriptor:name:`, `convolutionTranspose2DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShape:forwardConvolutionDescriptor:name:`, `convolutionTranspose2DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShapeTensor:forwardConvolutionDescriptor:name:`, `cumulativeSumWithTensor:axis:exclusive:reverse:name:`, `cumulativeSumWithTensor:axisTensor:exclusive:reverse:name:`, `cumulativeSumWithTensor:axis:name:`, `cumulativeSumWithTensor:axisTensor:name:`, `cumulativeProductWithTensor:axis:exclusive:reverse:name:`, `cumulativeProductWithTensor:axisTensor:exclusive:reverse:name:`, `cumulativeProductWithTensor:axis:name:`, `cumulativeProductWithTensor:axisTensor:name:`, `cumulativeMinimumWithTensor:axis:exclusive:reverse:name:`, `cumulativeMinimumWithTensor:axisTensor:exclusive:reverse:name:`, `cumulativeMinimumWithTensor:axis:name:`, `cumulativeMinimumWithTensor:axisTensor:name:`, `cumulativeMaximumWithTensor:axis:exclusive:reverse:name:`, `cumulativeMaximumWithTensor:axisTensor:exclusive:reverse:name:`, `cumulativeMaximumWithTensor:axis:name:`, `cumulativeMaximumWithTensor:axisTensor:name:`, `depthwiseConvolution2DWithSourceTensor:weightsTensor:descriptor:name:`, `depthwiseConvolution2DDataGradientWithIncomingGradientTensor:weightsTensor:outputShape:descriptor:name:`, `depthwiseConvolution2DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShape:descriptor:name:`, `depthwiseConvolution3DWithSourceTensor:weightsTensor:descriptor:name:`, `depthwiseConvolution3DDataGradientWithIncomingGradientTensor:weightsTensor:outputShape:descriptor:name:`, `depthwiseConvolution3DWeightsGradientWithIncomingGradientTensor:sourceTensor:outputShape:descriptor:name:`, `fastFourierTransformWithTensor:axes:descriptor:name:`, `fastFourierTransformWithTensor:axesTensor:descriptor:name:`, `realToHermiteanFFTWithTensor:axes:descriptor:name:`, `realToHermiteanFFTWithTensor:axesTensor:descriptor:name:`, `HermiteanToRealFFTWithTensor:axes:descriptor:name:`, `HermiteanToRealFFTWithTensor:axesTensor:descriptor:name:`, `gatherNDWithUpdatesTensor:indicesTensor:batchDimensions:name:`, `gatherWithUpdatesTensor:indicesTensor:axis:batchDimensions:name:`, `gatherAlongAxis:withUpdatesTensor:indicesTensor:name:`, `gatherAlongAxisTensor:withUpdatesTensor:indicesTensor:name:`, `imToColWithSourceTensor:descriptor:name:`, `colToImWithSourceTensor:outputShape:descriptor:name:`, `bandPartWithTensor:numLower:numUpper:name:`, `bandPartWithTensor:numLowerTensor:numUpperTensor:name:`, `softMaxCrossEntropyWithSourceTensor:labelsTensor:axis:reductionType:name:`, `softMaxCrossEntropyGradientWithIncomingGradientTensor:sourceTensor:labelsTensor:axis:reductionType:name:`, `inverseOfTensor:name:`, `matrixMultiplicationWithPrimaryTensor:secondaryTensor:name:`, `HammingDistanceWithPrimaryTensor:secondaryTensor:resultDataType:name:`, `scaledDotProductAttentionWithQueryTensor:keyTensor:valueTensor:maskTensor:scale:name:`, `scaledDotProductAttentionWithQueryTensor:keyTensor:valueTensor:scale:name:`, `scaledDotProductAttentionWithQueryTensor:keyTensor:valueTensor:descriptor:name:`, `placeholderWithShape:dataType:name:`, `placeholderWithShape:name:`, `constantWithData:shape:dataType:`, `constantWithScalar:dataType:`, `constantWithScalar:shape:dataType:`, `constantWithRealPart:imaginaryPart:`, `constantWithRealPart:imaginaryPart:dataType:`, `constantWithRealPart:imaginaryPart:shape:dataType:`, `variableWithData:shape:dataType:name:`, `variableFromTensorWithTensor:name:`, `readVariable:name:`, `assignVariable:withValueOfTensor:name:`, `nonMaximumSuppressionWithBoxesTensor:scoresTensor:IOUThreshold:scoreThreshold:perClassSuppression:coordinateMode:name:`, `nonMaximumSuppressionWithBoxesTensor:scoresTensor:classIndicesTensor:IOUThreshold:scoreThreshold:perClassSuppression:coordinateMode:name:`, `nonZeroIndicesOfTensor:name:`, `meanOfTensor:axes:name:`, `varianceOfTensor:meanTensor:axes:name:`, `varianceOfTensor:axes:name:`, `normalizationWithTensor:meanTensor:varianceTensor:gammaTensor:betaTensor:epsilon:name:`, `normalizationGammaGradientWithIncomingGradientTensor:sourceTensor:meanTensor:varianceTensor:reductionAxes:epsilon:name:`, `normalizationBetaGradientWithIncomingGradientTensor:sourceTensor:reductionAxes:name:`, `normalizationGradientWithIncomingGradientTensor:sourceTensor:meanTensor:varianceTensor:gammaTensor:gammaGradientTensor:betaGradientTensor:reductionAxes:epsilon:name:`, `oneHotWithIndicesTensor:depth:axis:dataType:onValue:offValue:name:`, `oneHotWithIndicesTensor:depth:dataType:onValue:offValue:name:`, `oneHotWithIndicesTensor:depth:axis:dataType:name:`, `oneHotWithIndicesTensor:depth:axis:name:`, `oneHotWithIndicesTensor:depth:dataType:name:`, `oneHotWithIndicesTensor:depth:name:`, `stochasticGradientDescentWithLearningRateTensor:valuesTensor:gradientTensor:name:`, `applyStochasticGradientDescentWithLearningRateTensor:variable:gradientTensor:name:`, `adamWithLearningRateTensor:beta1Tensor:beta2Tensor:epsilonTensor:beta1PowerTensor:beta2PowerTensor:valuesTensor:momentumTensor:velocityTensor:maximumVelocityTensor:gradientTensor:name:`, `adamWithCurrentLearningRateTensor:beta1Tensor:beta2Tensor:epsilonTensor:valuesTensor:momentumTensor:velocityTensor:maximumVelocityTensor:gradientTensor:name:`, `maxPooling2DWithSourceTensor:descriptor:name:`, `maxPooling2DReturnIndicesWithSourceTensor:descriptor:name:`, `maxPooling2DGradientWithGradientTensor:sourceTensor:descriptor:name:`, `maxPooling2DGradientWithGradientTensor:indicesTensor:outputShape:descriptor:name:`, `maxPooling2DGradientWithGradientTensor:indicesTensor:outputShapeTensor:descriptor:name:`, `avgPooling2DWithSourceTensor:descriptor:name:`, `avgPooling2DGradientWithGradientTensor:sourceTensor:descriptor:name:`, `maxPooling4DWithSourceTensor:descriptor:name:`, `maxPooling4DReturnIndicesWithSourceTensor:descriptor:name:`, `maxPooling4DGradientWithGradientTensor:sourceTensor:descriptor:name:`, `maxPooling4DGradientWithGradientTensor:indicesTensor:outputShape:descriptor:name:`, `maxPooling4DGradientWithGradientTensor:indicesTensor:outputShapeTensor:descriptor:name:`, `avgPooling4DWithSourceTensor:descriptor:name:`, `avgPooling4DGradientWithGradientTensor:sourceTensor:descriptor:name:`, `L2NormPooling4DWithSourceTensor:descriptor:name:`, `L2NormPooling4DGradientWithGradientTensor:sourceTensor:descriptor:name:`, `quantizeTensor:scale:zeroPoint:dataType:name:`, `dequantizeTensor:scale:zeroPoint:dataType:name:`, `quantizeTensor:scaleTensor:zeroPoint:dataType:axis:name:`, `dequantizeTensor:scaleTensor:zeroPoint:dataType:axis:name:`, `quantizeTensor:scaleTensor:zeroPointTensor:dataType:axis:name:`, `dequantizeTensor:scaleTensor:zeroPointTensor:dataType:axis:name:`, `dequantizeTensor:scaleTensor:zeroPointTensor:dataType:name:`, `dequantizeTensor:scaleTensor:dataType:name:`, `dequantizeTensor:LUTTensor:name:`, `dequantizeTensor:LUTTensor:axis:name:`, `singleGateRNNWithSourceTensor:recurrentWeight:inputWeight:bias:initState:mask:descriptor:name:`, `singleGateRNNWithSourceTensor:recurrentWeight:inputWeight:bias:initState:descriptor:name:`, `singleGateRNNWithSourceTensor:recurrentWeight:initState:descriptor:name:`, `singleGateRNNGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:stateGradient:inputWeight:bias:initState:mask:descriptor:name:`, `singleGateRNNGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:inputWeight:bias:initState:mask:descriptor:name:`, `singleGateRNNGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:inputWeight:bias:initState:descriptor:name:`, `singleGateRNNGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:initState:descriptor:name:`, `LSTMWithSourceTensor:recurrentWeight:inputWeight:bias:initState:initCell:mask:peephole:descriptor:name:`, `LSTMWithSourceTensor:recurrentWeight:inputWeight:bias:initState:initCell:descriptor:name:`, `LSTMWithSourceTensor:recurrentWeight:initState:initCell:descriptor:name:`, `LSTMGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:cellOutputFwd:stateGradient:cellGradient:inputWeight:bias:initState:initCell:mask:peephole:descriptor:name:`, `LSTMGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:cellOutputFwd:inputWeight:bias:initState:initCell:mask:descriptor:name:`, `LSTMGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:cellOutputFwd:inputWeight:bias:initState:initCell:descriptor:name:`, `LSTMGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:cellOutputFwd:descriptor:name:`, `GRUWithSourceTensor:recurrentWeight:inputWeight:bias:initState:mask:secondaryBias:descriptor:name:`, `GRUWithSourceTensor:recurrentWeight:inputWeight:bias:initState:descriptor:name:`, `GRUWithSourceTensor:recurrentWeight:inputWeight:bias:descriptor:name:`, `GRUGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:outputFwd:stateGradient:inputWeight:bias:initState:mask:secondaryBias:descriptor:name:`, `GRUGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:outputFwd:inputWeight:bias:initState:descriptor:name:`, `GRUGradientsWithSourceTensor:recurrentWeight:sourceGradient:zState:outputFwd:inputWeight:bias:descriptor:name:`, `randomPhiloxStateTensorWithSeed:name:`, `randomPhiloxStateTensorWithCounterLow:counterHigh:key:name:`, `randomTensorWithShape:descriptor:name:`, `randomTensorWithShapeTensor:descriptor:name:`, `randomTensorWithShape:descriptor:seed:name:`, `randomTensorWithShapeTensor:descriptor:seed:name:`, `randomTensorWithShape:descriptor:stateTensor:name:`, `randomTensorWithShapeTensor:descriptor:stateTensor:name:`, `randomUniformTensorWithShape:name:`, `randomUniformTensorWithShapeTensor:name:`, `randomUniformTensorWithShape:seed:name:`, `randomUniformTensorWithShapeTensor:seed:name:`, `randomUniformTensorWithShape:stateTensor:name:`, `randomUniformTensorWithShapeTensor:stateTensor:name:`, `dropoutTensor:rate:name:`, `dropoutTensor:rateTensor:name:`, `reductionSumWithTensor:axis:name:`, `reductionSumWithTensor:axes:name:`, `reductionMaximumWithTensor:axis:name:`, `reductionMaximumWithTensor:axes:name:`, `reductionMinimumWithTensor:axis:name:`, `reductionMinimumWithTensor:axes:name:`, `reductionMaximumPropagateNaNWithTensor:axis:name:`, `reductionMaximumPropagateNaNWithTensor:axes:name:`, `reductionMinimumPropagateNaNWithTensor:axis:name:`, `reductionMinimumPropagateNaNWithTensor:axes:name:`, `reductionProductWithTensor:axis:name:`, `reductionProductWithTensor:axes:name:`, `reductionArgMaximumWithTensor:axis:name:`, `reductionArgMinimumWithTensor:axis:name:`, `reductionAndWithTensor:axis:name:`, `reductionAndWithTensor:axes:name:`, `reductionOrWithTensor:axis:name:`, `reductionOrWithTensor:axes:name:`, `resizeTensor:size:mode:centerResult:alignCorners:layout:name:`, `resizeTensor:sizeTensor:mode:centerResult:alignCorners:layout:name:`, `resizeTensor:sizeTensor:mode:centerResult:alignCorners:name:`, `resizeNearestWithTensor:sizeTensor:nearestRoundingMode:centerResult:alignCorners:layout:name:`, `resizeNearestWithTensor:sizeTensor:nearestRoundingMode:centerResult:alignCorners:name:`, `resizeBilinearWithTensor:sizeTensor:centerResult:alignCorners:layout:name:`, `resizeBilinearWithTensor:sizeTensor:centerResult:alignCorners:name:`, `resizeTensor:sizeTensor:scaleOffsetTensor:mode:layout:name:`, `resizeTensor:sizeTensor:scaleTensor:offsetTensor:mode:name:`, `resizeNearestWithTensor:sizeTensor:scaleOffsetTensor:nearestRoundingMode:layout:name:`, `resizeNearestWithTensor:sizeTensor:scaleTensor:offsetTensor:nearestRoundingMode:name:`, `resizeBilinearWithTensor:sizeTensor:scaleOffsetTensor:layout:name:`, `resizeBilinearWithTensor:sizeTensor:scaleTensor:offsetTensor:name:`, `resizeWithGradientTensor:input:mode:centerResult:alignCorners:layout:name:`, `resizeNearestWithGradientTensor:input:nearestRoundingMode:centerResult:alignCorners:layout:name:`, `resizeBilinearWithGradientTensor:input:centerResult:alignCorners:layout:name:`, `resizeWithGradientTensor:input:scaleOffsetTensor:mode:layout:name:`, `resizeWithGradientTensor:input:scaleTensor:offsetTensor:mode:name:`, `resizeNearestWithGradientTensor:input:scaleOffsetTensor:nearestRoundingMode:layout:name:`, `resizeNearestWithGradientTensor:input:scaleTensor:offsetTensor:nearestRoundingMode:name:`, `resizeBilinearWithGradientTensor:input:scaleOffsetTensor:layout:name:`, `resizeBilinearWithGradientTensor:input:scaleTensor:offsetTensor:name:`, `sampleGridWithSourceTensor:coordinateTensor:layout:normalizeCoordinates:relativeCoordinates:alignCorners:paddingMode:samplingMode:constantValue:name:`, `sampleGridWithSourceTensor:coordinateTensor:layout:normalizeCoordinates:relativeCoordinates:alignCorners:paddingMode:nearestRoundingMode:constantValue:name:`, `scatterNDWithUpdatesTensor:indicesTensor:shape:batchDimensions:mode:name:`, `scatterNDWithUpdatesTensor:indicesTensor:shape:batchDimensions:name:`, `scatterNDWithDataTensor:updatesTensor:indicesTensor:batchDimensions:mode:name:`, `scatterWithUpdatesTensor:indicesTensor:shape:axis:mode:name:`, `scatterWithDataTensor:updatesTensor:indicesTensor:axis:mode:name:`, `scatterAlongAxis:withUpdatesTensor:indicesTensor:shape:mode:name:`, `scatterAlongAxisTensor:withUpdatesTensor:indicesTensor:shape:mode:name:`, `scatterAlongAxis:withDataTensor:updatesTensor:indicesTensor:mode:name:`, `scatterAlongAxisTensor:withDataTensor:updatesTensor:indicesTensor:mode:name:`, `sortWithTensor:axis:descending:name:`, `sortWithTensor:axisTensor:descending:name:`, `sortWithTensor:axis:name:`, `sortWithTensor:axisTensor:name:`, `argSortWithTensor:axis:descending:name:`, `argSortWithTensor:axisTensor:descending:name:`, `argSortWithTensor:axis:name:`, `argSortWithTensor:axisTensor:name:`, `sparseTensorWithType:tensors:shape:dataType:name:`, `sparseTensorWithDescriptor:tensors:shape:name:`, `stencilWithSourceTensor:weightsTensor:descriptor:name:`, `reshapeTensor:withShape:name:`, `reshapeTensor:withShapeTensor:name:`, `transposeTensor:dimension:withDimension:name:`, `transposeTensor:permutation:name:`, `sliceTensor:dimension:start:length:name:`, `sliceTensor:starts:ends:strides:name:`, `sliceTensor:starts:ends:strides:startMask:endMask:squeezeMask:name:`, `sliceTensor:startTensor:endTensor:strideTensor:startMask:endMask:squeezeMask:name:`, `sliceTensor:startTensor:sizeTensor:squeezeMask:name:`, `sliceGradientTensor:fwdInShapeTensor:starts:ends:strides:name:`, `sliceGradientTensor:fwdInShapeTensor:startTensor:endTensor:strideTensor:startMask:endMask:squeezeMask:name:`, `sliceGradientTensor:fwdInShapeTensor:startTensor:sizeTensor:squeezeMask:name:`, `sliceGradientTensor:fwdInShapeTensor:starts:ends:strides:startMask:endMask:squeezeMask:name:`, `sliceUpdateDataTensor:updateTensor:startsTensor:endsTensor:stridesTensor:startMask:endMask:squeezeMask:name:`, `sliceUpdateDataTensor:updateTensor:starts:ends:strides:startMask:endMask:squeezeMask:name:`, `sliceUpdateDataTensor:updateTensor:startsTensor:endsTensor:stridesTensor:name:`, `sliceUpdateDataTensor:updateTensor:starts:ends:strides:name:`, `concatTensor:withTensor:dimension:name:`, `concatTensors:dimension:name:`, `concatTensors:dimension:interleave:name:`, `tileTensor:withMultiplier:name:`, `tileGradientWithIncomingGradientTensor:sourceTensor:withMultiplier:name:`, `padTensor:withPaddingMode:leftPadding:rightPadding:constantValue:name:`, `padGradientWithIncomingGradientTensor:sourceTensor:paddingMode:leftPadding:rightPadding:name:`, `spaceToDepth2DTensor:widthAxis:heightAxis:depthAxis:blockSize:usePixelShuffleOrder:name:`, `spaceToDepth2DTensor:widthAxisTensor:heightAxisTensor:depthAxisTensor:blockSize:usePixelShuffleOrder:name:`, `depthToSpace2DTensor:widthAxis:heightAxis:depthAxis:blockSize:usePixelShuffleOrder:name:`, `depthToSpace2DTensor:widthAxisTensor:heightAxisTensor:depthAxisTensor:blockSize:usePixelShuffleOrder:name:`, `spaceToBatchTensor:spatialAxes:batchAxis:blockDimensions:usePixelShuffleOrder:name:`, `spaceToBatchTensor:spatialAxesTensor:batchAxisTensor:blockDimensionsTensor:usePixelShuffleOrder:name:`, `batchToSpaceTensor:spatialAxes:batchAxis:blockDimensions:usePixelShuffleOrder:name:`, `batchToSpaceTensor:spatialAxesTensor:batchAxisTensor:blockDimensionsTensor:usePixelShuffleOrder:name:`, `reverseTensor:axesTensor:name:`, `reverseTensor:axes:name:`, `reverseTensor:name:`, `flatten2DTensor:axis:name:`, `flatten2DTensor:axisTensor:name:`, `broadcastTensor:toShape:name:`, `broadcastTensor:toShapeTensor:name:`, `shapeOfTensor:name:`, `castTensor:toType:name:`, `reinterpretCastTensor:toType:name:`, `stackTensors:axis:name:`, `splitTensor:splitSizes:axis:name:`, `splitTensor:splitSizesTensor:axis:name:`, `splitTensor:numSplits:axis:name:`, `squeezeTensor:name:`, `squeezeTensor:axis:name:`, `squeezeTensor:axes:name:`, `squeezeTensor:axesTensor:name:`, `expandDimsOfTensor:axis:name:`, `expandDimsOfTensor:axes:name:`, `expandDimsOfTensor:axesTensor:name:`, `coordinateAlongAxis:withShape:name:`, `coordinateAlongAxisTensor:withShape:name:`, `coordinateAlongAxis:withShapeTensor:name:`, `coordinateAlongAxisTensor:withShapeTensor:name:`, `topKWithSourceTensor:k:name:`, `topKWithSourceTensor:kTensor:name:`, `topKWithSourceTensor:axis:k:name:`, `bottomKWithSourceTensor:axis:k:name:`, `topKWithSourceTensor:axisTensor:kTensor:name:`, `bottomKWithSourceTensor:axisTensor:kTensor:name:`, `topKWithGradientTensor:source:k:name:`, `topKWithGradientTensor:source:axis:k:name:`, `bottomKWithGradientTensor:source:axis:k:name:`, `topKWithGradientTensor:source:kTensor:name:`, `topKWithGradientTensor:source:axisTensor:kTensor:name:`, `bottomKWithGradientTensor:source:axisTensor:kTensor:name:`

</details>

<details>
<summary><b>MPSGraph: classes e protocolos</b> (28)</summary>

`MPSGraphCompilationDescriptor`, `MPSGraphExecutionDescriptor`, `MPSGraphConvolution2DOpDescriptor`, `MPSGraphConvolution3DOpDescriptor`, `MPSGraphObject`, `MPSGraphType`, `MPSGraphShapedType`, `MPSGraphDepthwiseConvolution2DOpDescriptor`, `MPSGraphDepthwiseConvolution3DOpDescriptor`, `MPSGraphDevice`, `MPSGraphExecutableExecutionDescriptor`, `MPSGraphExecutableSerializationDescriptor`, `MPSGraphExecutable`, `MPSGraphFFTDescriptor`, `MPSGraphImToColOpDescriptor`, `MPSGraphSDPADescriptor`, `MPSGraphVariableOp`, `MPSGraphOperation`, `MPSGraphPooling2DOpDescriptor`, `MPSGraphPooling4DOpDescriptor`, `MPSGraphSingleGateRNNDescriptor`, `MPSGraphLSTMDescriptor`, `MPSGraphGRUDescriptor`, `MPSGraphRandomOpDescriptor`, `MPSGraphCreateSparseOpDescriptor`, `MPSGraphStencilOpDescriptor`, `MPSGraphTensor`, `MPSGraphTensorData`

</details>

<details>
<summary><b>QuartzCore: apresentação do Metal</b> (6)</summary>

- **CADisplayLink**. Métodos: `displayLinkWithTarget:selector:`, `addToRunLoop:forMode:`, `removeFromRunLoop:forMode:`, `invalidate`. Propriedades: `timestamp`, `duration`, `targetTimestamp`, `paused`, `frameInterval`, `preferredFramesPerSecond`, `preferredFrameRateRange`
- **CAMetalDisplayLinkUpdate**. Propriedades: `drawable`, `targetTimestamp`, `targetPresentationTimestamp`
- **CAMetalDisplayLinkDelegate**. Métodos: `metalDisplayLink:needsUpdate:`
- **CAMetalDisplayLink**. Métodos: `initWithMetalLayer:`, `addToRunLoop:forMode:`, `removeFromRunLoop:forMode:`, `invalidate`. Propriedades: `delegate`, `preferredFrameLatency`, `preferredFrameRateRange`, `paused`
- **CAMetalDrawable**. Propriedades: `texture`, `layer`
- **CAMetalLayer**. Métodos: `nextDrawable`. Propriedades: `device`, `preferredDevice`, `pixelFormat`, `framebufferOnly`, `drawableSize`, `maximumDrawableCount`, `presentsWithTransaction`, `colorspace`, `wantsExtendedDynamicRangeContent`, `EDRMetadata`, `displaySyncEnabled`, `allowsNextDrawableTimeout`, `developerHUDProperties`, `residencySet`

</details>
