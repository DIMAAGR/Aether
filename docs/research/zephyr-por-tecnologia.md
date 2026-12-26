# Zephyr por tecnologia: até onde dá para subir

Levantamento de 26/12/2026, a pedido do mantenedor. A pergunta é a mesma para cada tecnologia: **qual é o ponto mais alto em que o Zephyr pode assumir o desenho, com o APK intacto?** GLES e Vulkan são o caminho de compatibilidade, e não a resposta de saída. Um limite só vale depois de demonstrado para aquela tecnologia.

Marcas: **[D]** documentado, **[C]** lido no código ou no binário, **[E]** provado em experimento, **[H]** hipótese, **[P]** não lido.
Decisão: [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · Plano: [motor próprio](../architecture/zephyr-motor-proprio.md) · Tarefas: [AET-223](../../tasks/223-zephyr-flutter.md), [AET-224](../../tasks/224-zephyr-integracao-por-tecnologia.md)

## 1. Resposta curta para o Flutter

- **É possível receber o desenho antes do Impeller.** O Flutter entrega à superfície uma lista pronta, a `DisplayList`, e só então chama o Impeller [C].
- **Não dá para fazer isso com a engine que vem no APK.** Ela só exporta a entrada do Java e o Flutter GPU. O ponto de encaixe é interno [C]. Seria preciso alterar o código dela na memória, o que recusamos por W^X e integridade.
- **Dá para fazer com uma engine substituta da mesma versão,** carregada no lugar da original. O arquivo do APK não muda. Uma engine alterada por nós, da mesma versão, abriu e funcionou com o app sem recompilar nada [E].
- **Cada versão exige a sua engine.** Uma engine de outra versão não abre [E].
- **Ainda não sabemos se fica mais rápido.** Falta o benchmark da [seção 6](#6-como-provar-ou-derrubar-a-ideia).

## 2. O caminho do Flutter

```mermaid
flowchart LR
    A["Dart: widgets e Canvas"] --> B["dart:ui, SceneBuilder"]
    B --> C["LayerTree"]
    C --> D["Rasterizer junta tudo"]
    D --> E["DisplayList do quadro"]
    E -->|hoje| F["Impeller"] --> G["GLES ou Vulkan"] --> H["Driver do Aether"] --> I["ANGLE"] --> M["Metal"]
    E -->|proposta| Z["Adaptador"] --> N["Motor 2D do Zephyr"] --> M
```

| Peça | O que faz | Fonte na 3.47.9 |
| --- | --- | --- |
| `dart:ui` | Liga o Dart ao C++, por ponteiros internos à biblioteca | `lib/ui/dart_ui.cc` |
| `SceneBuilder`, `LayerTree` | Árvore de camadas do quadro, montada na thread de interface | `lib/ui/compositing`, `flow/layers` |
| `Rasterizer` | Percorre a árvore na thread de desenho e grava tudo em uma lista | `shell/common/rasterizer.cc` |
| `DisplayList` | Lista de 68 tipos de registro, com limites, profundidade e índice por área | `display_list/display_list.h` |
| `DlOpReceiver` | Interface com 52 funções que recebe cada operação | `display_list/dl_op_receiver.h` |
| `DlDispatcher` | O receptor do Impeller. É o que seria trocado | `impeller/display_list/dl_dispatcher.h` |
| `Surface` | Entrega a `DisplayList` do quadro ao desenhista | `shell/gpu/gpu_surface_gl_impeller.cc`, 180 linhas |

**Por que a `DisplayList` é o melhor corte.** Acima dela, na árvore de camadas, o Zephyr teria de refazer composição, efeitos e views do Android. Abaixo dela, já são comandos de GPU, e a intenção se perde. Na lista ainda há "sombra", "retângulo arredondado" e "texto".

**O que vem junto e não aparece na lista** [C]

| Parte | Tamanho hoje | Trabalho |
| --- | --- | --- |
| Decodificar e subir imagens | 787 linhas | Criar a imagem no Zephyr em vez de textura do Impeller |
| `toImage` e capturas | 274 e 278 linhas | Precisa de resposta do processo gráfico |
| Shaders do app | 288 linhas | O APK Android traz SkSL, GLES e Vulkan, e **não traz Metal**. Precisa de tradução |
| Texto | Letras posicionadas, com fonte do app | Mandar contornos ou imagens das letras. A fonte fica no app |
| Câmera, vídeo, mapas dentro do Flutter | Texturas externas | Compor como camada, sem cópia |
| Views do Android dentro do Flutter | Compositor próprio | Manter a ordem entre as camadas |
| Flutter GPU | Funções exportadas, usadas direto pelo app | Continua no Impeller. App que usa isso fica com a engine original |

## 3. O que prende uma engine a um app

| Cadeado | O que acontece se não combinar | Prova |
| --- | --- | --- |
| Lado Java da engine, dentro do `classes.dex` do APK | A biblioteca recusa carregar e o app fecha | [E]: engines 3.29.3 e 3.50.0 na fixture 3.47.9 |
| Versão do snapshot Dart em `libapp.so`, um hash de 32 dígitos | O Dart não inicia: `Wrong full snapshot version` | [E]: um dígito trocado na nossa fixture |
| Opções da VM (ponteiros comprimidos, modo produto) | O Dart compara o texto das opções e recusa | [C] no binário. A recusa não foi testada |
| Plugins nativos | Nenhum dos plugins do LocalSend e do Converter depende da `libflutter` | [C] |

O hash resume uma lista fixa de arquivos da VM Dart [D: [make_version.py](https://raw.githubusercontent.com/dart-lang/sdk/main/tools/make_version.py)]. Mudar o desenho do Flutter não mexe neles. É por isso que uma engine nossa, feita da mesma revisão, continua compatível.

```sh
python3 tests/differential/flutter_engine_swap.py flutter-counter.apk PASTA --serial SERIAL --other libflutter.so
```

Android de referência, 5 de 5 casos como esperado, `run-20261226-100743.wlrWanlr`. Só cópias da nossa fixture foram alteradas.

**Regra que decorre disso.** O Aether escolheria a engine pelo digest da `libflutter.so` do APK. Se houver substituta da mesma revisão, usa. Se não, segue com a original por GLES ou Vulkan. A escolha é registrada. Não existe "engine parecida".

## 4. Custo entre versões

Medido nas tags do repositório do Flutter:

| De → para | Receptor de desenho | Superfície | Impeller |
| --- | --- | --- | --- |
| 3.29.3 → 3.32.0 | +10 −11 linhas | +5 −2 | +17.348 −6.785 |
| 3.32.0 → 3.35.0 | +4 −1 | +9 −5 | +11.207 −6.830 |
| 3.35.0 → 3.38.0 | +4 −8 | +28 −27 | +2.630 −4.006 |
| 3.38.0 → 3.41.0 | sem mudança | sem mudança | +10.237 −1.342 |
| 3.41.0 → 3.44.0 | sem mudança | sem mudança | +6.208 −2.598 |
| 3.44.0 → 3.47.9 | sem mudança | sem mudança | +13.521 −3.021 |
| 3.47.9 → 3.50.0 | +4 | sem mudança | +13.875 −3.969 |

- **A boa notícia.** O ponto de encaixe quase não muda. O adaptador seria pequeno e estável. As partes da tabela "o que vem junto" ainda não foram medidas entre versões.
- **A má notícia.** Da 3.29 à 3.50 há 67 versões estáveis com 33 revisões do Dart. Nossos três apps usam três delas: 3.29.3, 3.41.9 e 3.50.0. Seriam muitas compilações, com cerca de 11 MB cada.
- **Compilar pede outra máquina.** A árvore completa traz Dart, Skia e o Clang. Este Mac tem 5,6 GiB livres. O tamanho exato não está na documentação [D].
- **Licença.** A engine é BSD de três cláusulas [C]. Distribuir a nossa exige manter os avisos.

## 5. As opções lado a lado

| Opção | O que o Zephyr recebe | APK intacto | Alcance | Manutenção | Veredito |
| --- | --- | --- | --- | --- | --- |
| **A. GLES** | Comandos de GPU | Sim | Todos os apps Flutter | Uma vez para todos | Base. Já funciona pela ANGLE |
| **B. Vulkan** | Comandos de GPU, melhor organizados | Sim | Flutter no Android 10 ou mais novo | Uma vez para todos | Forte candidato. É o caminho preferido do próprio Impeller |
| **C. Engine substituta, corte na `DisplayList`** | Intenção: formas, texto, sombras | Sim, com outra biblioteca na memória | Só versões compiladas por nós | Uma compilação por versão | **Investigar.** Precisa ganhar de B com folga |
| **D. Engine substituta, corte dentro do Impeller** | Passes e pipelines | Sim, idem | Idem | Alta: o Impeller muda milhares de linhas por versão | Descartar |
| **E. Alterar a engine original na memória** | O que se quiser | O arquivo sim, o código não | Cada binário | Impraticável | **Recusar.** Fere W^X e integridade |
| **F. API de embutir do Flutter** | Camadas já desenhadas pelo Impeller | Não atende o lado Java do APK | - | - | Descartar |

**Quanto pesa a lista.** Quadros inteiros de 1080×2400, medidos sem janela ([teste](../../tests/fixtures/flutter-scenes/test/volume_test.dart), `run-20261226-100851.a1TpMMpW`) [E]:

| Cena | Listas | Bytes |
| --- | ---: | ---: |
| Contador | 4 | 1.352 |
| Lista de contatos | 13 | 5.176 |
| 100 cartões com sombra e transparência | 110 | 29.816 |
| 1.000 retângulos | 2 | 48.392 |
| 10.000 retângulos | 2 | 480.392 |
| 10.000 caminhos com curva | 2 | 560.392 |

Os valores **não incluem** pontos de curvas, contornos de letras nem pixels de imagem, que ficam fora da lista e seriam enviados uma vez e guardados. Falta o número equivalente em GLES para comparar. O transporte da lista não parece ser um obstáculo.

**Onde a opção C pode ganhar** [H]: sem comandos GLES, sem ida e volta por pergunta, sem tradução da ANGLE, shaders prontos na abertura e área alterada conhecida.
**Onde pode não ganhar** [H]: se a maior parte do tempo estiver no Dart ou na espera pela tela, nada disso aparece. O Impeller já é um desenhista moderno. O nosso precisa igualar a imagem dele em tudo.

## 6. Como provar ou derrubar a ideia

Do mais barato ao mais caro. Cada passo pode encerrar a opção C.

1. **Onde está o tempo hoje.** Fixture de cenas no Aether, separando Dart, desenho, transporte, ANGLE, GPU e tela. Se transporte mais ANGLE for pequeno, a opção C perde o motivo. *Precisa do Mac livre.*
2. **Teto do ganho, sem escrever motor.** O Flutter publica o Impeller avulso com API em C e Metal. Repetir as mesmas cenas direto nele mostra o melhor caso sem GLES nem ANGLE. O arquivo da 3.47.9 tem 237 MB.
3. **Caminho Vulkan.** As mesmas cenas pelo KosmicKrisp. Se chegar perto do teto, B vence C por atender todas as versões.
4. **Uma engine nossa.** Só se C ainda valer: compilar a 3.47.9 com um receptor que grava a lista e a envia. Antes, medir disco e tempo fora deste Mac.
5. **Decidir.** C só entra se ganhar de B, com folga maior que a dispersão, em latência ou memória, com imagem igual.

## 7. As outras tecnologias

Nada aqui é limite demonstrado, salvo onde há marca [E]. É o ponto mais alto **a investigar** e a primeira pergunta de cada um.

| Tecnologia | Vem no APK? | Ponto alto a investigar | O que já se sabe | Primeira pergunta | Compatibilidade |
| --- | --- | --- | --- | --- | --- |
| **Interface do Android** | Não. É do sistema | Lista gravada do HWUI | 40 operações, 24 funções no pipeline [C] | A `libhwui` compila com pipeline nosso? | GLES |
| **WebView** | Não. É um componente do sistema [D], fora do APK | Provedor de WebView nosso, com o desenhista do Chromium sobre Metal | O Android liga a WebView ao HWUI por funções de GLES e Vulkan, e aceita camadas próprias (`SurfaceControl`) [C: [WebViewFunctor.h](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/private/hwui/WebViewFunctor.h)] | A camada própria tira a WebView de dentro do HWUI? | GLES |
| **Mapas: MapLibre** | Sim | Desenhista trocável. É BSD e já tem versão Metal [D: [MapLibre](https://github.com/maplibre/maplibre-native)] | O código fica ligado ao resto da biblioteca do app [H] | Há fronteira estável entre versões? | GLES, Vulkan |
| **Rive** | Sim | Interface abstrata de desenho. É MIT e já tem versão Metal [D: [Rive](https://github.com/rive-app/rive-runtime)] | Idem | Idem | GLES |
| **VLC** | Sim | Quadro decodificado, entregue como camada | A página da API de saída não abriu [P] | O vídeo passa por GLES ou vai direto para a superfície? | GLES |
| **Vídeo do Android** (`MediaCodec`) | Não | Buffer do decodificador direto no compositor | Hoje a CPU compõe [C] | O formato do vídeo entra sem conversão? | - |
| **Unity** | Sim, código fechado | Interface de plugin gráfico | Os avisos e funções são do plugin. Não há troca do desenhista na página lida [D: [Unity](https://docs.unity.com/en-us/engine/current/manual/programming-environment/plug-ins/native-plugin-interface/low-level-native-plugin-rendering-extensions)] | Existe algum contrato acima de Vulkan? | Vulkan, GLES |
| **Jogos com motor próprio** | Sim | Nenhum contrato comum conhecido [H] | - | - | Vulkan, GLES |

**Ordem sugerida.** Primeiro o que é do sistema e atende muitos apps de uma vez: vídeo, interface do Android e WebView. Depois Flutter. MapLibre e Rive por último, porque cada biblioteca embarcada repete o custo de versão do Flutter com menos apps.

## 8. Desenho comum dos adaptadores

- Um **núcleo** só: recursos, passes, sincronização e QGK, em Rust sobre Metal.
- Um **motor 2D** com formato de cena próprio. Os adaptadores traduzem para ele e não conhecem Metal.
- Cada **adaptador** é pequeno, tem versão, declara o que cobre e pode ser desligado.
- A escolha é por **digest da tecnologia**, nunca pelo nome do app.
- Se faltar algo, a sessão **inteira** usa GLES ou Vulkan, com registro. Nada de trocar no meio do quadro.
- A cena que chega do app é **entrada não confiável**, validada como os comandos de hoje.

Antes de criar uma interface comum, dois adaptadores precisam existir. É a regra do [QGK](../architecture/qgk.md#18-critérios-para-introduzir-abstrações).

## 9. macOS 26, Metal 4 e KosmicKrisp

O mantenedor definiu o macOS 26 como mínimo do projeto. Consequências:

- **Metal 4 pode ser a base do núcleo,** com caminho único. Ele deixa residência, sincronização e tempo de vida por conta do programa ([comparação](pilha-grafica.md#6-o-que-o-metal-faz)). Reduz trabalho escondido e aumenta o risco de erro nosso. A AET-221 compara os dois antes de fixar.
- **O chip não limita.** O KosmicKrisp atende do M1 em diante [D: [Mesa](https://docs.mesa3d.org/drivers/kosmickrisp.html)].
- **KosmicKrisp é o primeiro candidato para Vulkan,** por ter passado nos testes da versão 1.4 [D: [Khronos](https://khronos.org/blog/from-portability-to-conformance-a-new-chapter-for-layered-vulkan-on-apple)]. Falta medir memória e conferir a licença.
- **O código ainda declara menos.** A `build.rs` compila para macOS 14, assim como o provedor ANGLE. Ajustar isso é um item da AET-221.

## 10. O que não foi provado

- Nenhum ganho de velocidade ou memória, em nenhuma opção.
- O carregamento da engine substituta **dentro do Aether**. A prova foi no Android de referência.
- Uma engine compilada por nós. A substituta do teste é a oficial com um texto trocado.
- Apps que conferem a própria biblioteca podem recusar a troca. Nesse caso, ficam com a original. O Aether não vai disfarçar a substituição.
