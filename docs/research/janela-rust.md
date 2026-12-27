# Janela do Aether em Rust

Investigação e plano da [AET-211](../../tasks/211-zephyr-apresentador-rust.md), de 26/12/2026, sobre a `0.23.38+196` com as alterações locais do dia. Nada foi implementado, compilado ou medido aqui.

| Marca | Significado |
| --- | --- |
| **[C]** | Lido no código |
| **[M]** | Medido antes, com evidência indicada |
| **[D]** | Documentado pelo dono da API |
| **[H]** | Hipótese, ainda sem prova |

"Sem teste" quer dizer que a leitura e a busca não acharam teste. Os arquivos da janela estavam em edição, por isso o texto cita funções, e não linhas.

## 1. Resumo

- A janela é mais que um desenhista. Ela também é a ponte de consentimento, arquivos, permissões e Dock [C].
- **Recomendação:** família `objc2`, com um módulo pequeno de FFI manual para o que ela não cobre.
- Cerca de metade das regras pode virar Rust puro, testado sem janela [H].
- Swift e Rust convivem no mesmo canal. O Core escolhe um deles antes de abrir o processo.
- **Maior lacuna de hoje:** o binário testado pelas campanhas não é o que o usuário recebe ([seção 3](#3-lacunas-de-teste)).
- A troca de linguagem, sozinha, não promete ganho. O ganho possível está em sair da thread principal e em copiar menos [H].

## 2. Contrato atual

Fontes: `android_window.swift`, `frame_reader.h`, `presenter.rs`, `presentation.rs`, `window_actions.rs` e `iosurface_hub.rs`.

### 2.1 Processo e ambiente

| Item | Contrato [C] | Quem depende | Teste |
| --- | --- | --- | --- |
| Argumentos (`main`) | Descritor do canal, pid do produtor, título, `hold`. O build de roteiro acrescenta roteiro e pasta de evidência. Valor inválido sai com código 2 | `presenter.rs::command` | Só por sessão real |
| Ambiente | Limpo pelo Core. Passam só nomes `AETHER_*` conhecidos: tamanho do desktop, canal de ações, Dock, nome, ícone e IOSurface | `presenter.rs::command` | Parcial, em `presenter.rs` |
| Integridade | O binário é comparado com os bytes embutidos antes de abrir | `presenter.rs`, `activity.rs::window_asset` | Sem teste do binário trocado |
| Porta Mach | Com o Zephyr, o processo abre por `posix_spawn` com uma porta inicial | `spawn_sealed_with_port` | `iosurface_hub.rs`, lado do hub |
| Ordem de abertura | Aplicação, Dock, dispositivo e shader, janela escondida, canais, laço | `startup.rs` | Tempos nas campanhas, sem teste da ordem |

### 2.2 Pacotes que entram

Um byte de marca leva os descritores. Depois vêm 12 bytes em little-endian: pid e número do quadro. Quem lê é `aether_packet_layers`.

| Marca | Conteúdo | Regras principais [C] | Teste |
| --- | --- | --- | --- |
| 1 | Imagem base em memória | Um descritor só de leitura, 240 a 4096 por lado, tamanho exato | `frame_reader.c` |
| 1, número ≥ 2⁶² | Painel ou sobreposição, com pose de 24 bytes | Sobreposições 1 a 6. O slot 0 sem modal só vale para o app `Input`. Painel de até 16 MiB | `frame_reader.c` no painel. **Slots de sobreposição sem teste** |
| 2 | Só geometria, ou retirada com alfa 0 | Sem descritor | `frame_reader.c` |
| 3 | Modal e a base já mostrada | Dois descritores. A base tem de ser a última mostrada | `frame_reader.c` |
| 4 | Forma do vídeo | Sem imagem e sem recibo. Zero devolve o tamanho antigo | `frame_reader.c`, `window_checks.swift`, `picture.rs` |
| 5 | Quadro em IOSurface | Slot menor que 4, linha com folga de até 256 bytes | **Leitor sem teste** |
| 6 | Até 8 camadas de 80 bytes | Contagem 0 pede só a preparação | `frame_reader.c`, `remote.rs`, `window_checks.swift` |

Regras comuns:

- Fim do canal, pacote inválido e pid alheio são casos diferentes. Todo descritor recebido fecha em caso de recusa.
- Um corpo cortado tem 250 ms para chegar.
- Os números das bases só crescem. Os dos painéis avançam de um em um.
- `observe` lê um pacote por despertar. A leitura passa pela thread principal nos modos comuns do laço, então funciona durante o redimensionamento.

**Canal Mach** (`aether_ios_init_receiver`, `aether_ios_recv_slot`, `drainIosSlots`). A janela devolve ao hub uma porta própria. Recebe registros e retiradas de superfícies. Um quadro espera até 0,5 s por sua superfície, **na thread principal**. Sem ela, a sessão acaba. O hub tem teste em Rust. O lado da janela, não.

### 2.3 Mensagens que saem

Todas têm 8 bytes, em little-endian, no mesmo canal.

| Mensagem | Quando [C] | Quem lê | Teste |
| --- | --- | --- | --- |
| Recibo: número do quadro ou painel | GPU terminou **e** a tela confirmou | `Queue::receipt` | `window_checks.swift` (`DisplayReceipt`), `presentation.rs` |
| `1<<61` e número | A GPU leu a imagem. Não é recibo. Só IOSurface | `Ahead` | `presentation.rs`. O envio, sem teste |
| 0 a 3 | Toque: desce, sobe, move, cancela | `Queue::message` | `presentation.rs`, roteiros |
| 4 a 6 | Tecla: desce, sobe, repete | `Keys` | `presentation.rs`, roteiros |
| 7 | Rolagem, vertical e horizontal | `Event` | `presentation.rs`, roteiros |
| 8 | Novo tamanho. O bit 15 indica meia densidade | `resize` | `presentation.rs`, `window_checks.swift` |
| 9 | Fechar | `CLOSE` | `presentation.rs` |
| 10 | Quadro coberto por outra janela ao fechar | `covered` | `presentation.rs`. O envio, sem teste |
| 11 | A janela já sabe misturar camadas | `MIXES` | `the_window_says_when_it_can_mix_and_that_is_no_receipt`. O envio, sem teste |
| 12 | Fechar com um quadro que ninguém viu, quando nada foi mostrado antes. Leva o número dele | `accepts_unseen` | `presentation.rs`, `window/state` |

As mensagens de 0 a 12 vão com o bit 63 ligado. Qualquer valor inesperado encerra a sessão.

### 2.4 Quadros, recibos e fila

| Item | Contrato [C] | Teste |
| --- | --- | --- |
| Recibo (`DisplayReceipt`) | Junta dois avisos em qualquer ordem. Horário zero é descarte, e não recibo | `window_checks.swift` |
| Ordem | Um quadro ultrapassado é respondido antes do seguinte | Só no SurfaceFlinger |
| Adiantados (`takesNext`, `drawNext`, `promote`, `overtake`) | Até dois, do mesmo tamanho, sem painel. Só depois do aviso de leitura | Só no SurfaceFlinger. **Janela sem teste** |
| Descarte (`DropRetry`) | Oito tentativas com a janela visível. Coberta, ela espera. Tela apagada não gasta tentativa | `window_checks.swift` na regra. A ligação com o AppKit, sem teste |
| Repouso (`RestLimit`, `warm`, `presentAgain`) | A entrada após repouso mostra de novo a última imagem, sem recibo | `window_checks.swift` na regra |
| Primeiro quadro (`awaitFirstFrame`) | 60 s. O prazo recomeça com tela apagada, bloqueada ou janela não visível | Sem teste do prazo |
| Falta de drawable | `nextDrawable` pode esperar um segundo e devolver nada [D]. Hoje isso encerra a janela | Sem teste |

### 2.5 Fechar, cobrir e falhar

| Item | Contrato [C] | Teste |
| --- | --- | --- |
| Fechar (`windowShouldClose`) | Antes do primeiro recibo, espera por ele. Depois cancela a entrada, envia 9 e dá 12 s ao Core | Sessões e lado do Core. **Espera e prazo sem teste** |
| Coberta ao fechar (`withdrawCovered`) | Envia 10 e devolve a imagem | Só no SurfaceFlinger |
| Canal fechado com quadro em voo | Termina o quadro sem recibo e sai como `revoked` | Sem teste isolado |
| Encerrar o app (`applicationShouldTerminate`) | Vira um pedido normal de fechar | Sem teste |
| Saída (`finish`) | Uma vez só. Solta fontes e recursos, escreve o resumo, fecha o canal por último. Código 0 ou 1 | `diagnostics.rs` lê o resultado |
| Tela bloqueada | Uma falha sob bloqueio escreve `screen_locked=1` | `diagnostics.rs` na leitura |

### 2.6 Tamanho, tela cheia e monitor

| Item | Contrato [C] | Teste |
| --- | --- | --- |
| Geometria (`PresentationArea`) | Modo desktop ancora no topo à esquerda. Modo antigo mantém a proporção | `window_checks.swift --resize` |
| Redimensionar (`windowDidResize`, `requestLayout`) | Cancela o toque. Só o tamanho mais novo espera | Regra testada. Fluxo só em `v6-resize` e sessões |
| Tela cheia | Botão nativo ou Cmd+Ctrl+F. Liga a sincronização com a tela, e a janela comum fica sem ela (AET-152 C11) | `system_ui_campaign.py`. **Troca da sincronização sem teste** |
| Escala e monitor (`windowDidChangeBackingProperties`, `windowDidChangeScreen`) | Recalcula a área e avisa o Android | **Sem teste ao vivo** |
| Monitores mudam (`applicationDidChangeScreenParameters`) | Só chega à janela do produto, onde há delegate | **Sem teste** |
| Posição inicial | Centralizada. O modo `aside` dos roteiros usa o canto inferior esquerdo | Sem teste |

### 2.7 Entrada

| Item | Contrato [C] | Teste |
| --- | --- | --- |
| Mouse | Só o botão esquerdo e um ponteiro. Posição de 0 a 65535 | Roteiros |
| Rolagem | Guarda a fração que sobra. Mouse sem precisão multiplica por 16 | Lado Android. **Sobra sem teste** |
| Teclado (`typed`, `strokes`) | ASCII, setas, `ç`, `ß` e acentos. Usa o layout do Mac e teclas mortas | Lado Android. **Tradução sem teste** |
| Atalhos | Cmd+A, C, V e X vão ao Android. Cmd+[ é voltar | Roteiros, em parte |
| Perda de foco | Cancela toque e teclas | `window_campaign.py` |
| Clique do usuário (`UserClick`) | Autoriza uma ação, uma vez, por 1 s. Para Settings, 10 s | `window_checks.swift` |

**O que não existe hoje:** IME, emoji, outros alfabetos, botão direito, botão do meio, ponteiro sem clique, pinça e vários toques. A área de transferência do Mac também não é ligada à do Android, por regra explícita no código. A tarefa pedia paridade em "gestos e área de transferência". Isso seria capacidade nova, e não paridade.

### 2.8 Diálogos, menus e camadas

| Item | Contrato [C] | Teste |
| --- | --- | --- |
| Modal | Um painel sobre a base, com escurecimento | `window_checks.swift --composition` sem painel. Sessões com painel |
| Sobreposições | Até seis. Escala acima de 1 indica quanto escurecer abaixo | **Sem teste de pixel** |
| Camadas (`prepareLayers`, `mixes`, `mixed`) | Prepara fora da thread principal e envia 11. A partir daí o SurfaceFlinger pode mandar a marca 6 | Pixel: 8 casos. **Aviso e falha no meio, sem teste.** A AET-213 registra que nenhuma sessão real rodou |
| IOSurface (`present_iosurface`) | Vira a imagem, que chega de baixo para cima | **Sem teste de pixel** |

### 2.9 Ações, folhas e Dock

`observeActions` recebe um datagrama com tipo e texto. Responde na hora com aceito ou recusado. Algumas folhas respondem de novo depois. Quase todas exigem janela na frente, ativa, visível e sem outra folha.

| Tipo | Ação | Teste |
| --- | --- | --- |
| 1 | Abrir página na web | Regra `WebHandoff` em `window_checks.swift` |
| 2, 3, 4 | Mostrar e esconder aviso curto | `system_ui_campaign.py` |
| 5 | Escolher idioma | Protocolo em `window_actions.rs` |
| 6 | Fechar | Protocolo |
| 7, 10 | Compartilhar texto, em partes | Protocolo |
| 8, 9 | Abrir e salvar documento | Protocolo. Painel real negado na automação |
| 11 | Permissão do Android | Protocolo. Folha real, sem teste |
| 12 | Abrir Ajustes. Uma recusa vale por 60 s | Protocolo. **Prazo sem teste** |
| 13, 14, 15 | Compartilhar e ver arquivo | Protocolo. Regra `ShownFile` testada |
| 16 | Entregar APK ao instalador | Protocolo |

No Dock, `observeDock` lê a entrada padrão. O byte 1 mostra a janela. Fim ou outro valor fecha. `DockLoading` anima até o primeiro quadro. O lado do Core tem teste em `presenter.rs`. O lado da janela, não.

### 2.10 Roteiros e fotos

`app_script.swift` executa toque, arrasto, tecla, texto, rolagem, tamanho, tela cheia, minimizar, OCR, comparação e foto. Limites: 256 passos e 20 s por passo. A foto copia o drawable e grava PNG e SHA-256. Isso exige `framebufferOnly=false`. Dependem dele `window_campaign.py`, `system_ui_campaign.py` e as campanhas `visual_*`. As de `counter_*` usam `counter_clicks.swift`.

### 2.11 Linhas lidas por outros

| Linha | Quem lê |
| --- | --- |
| `presented=N time=T`, `revoked` no fim, `screen_locked=1` | `diagnostics.rs`, `startup.rs`, painel, `batch.py` |
| `startup pid=…`, `bench idle …`, `close sent` | `launch.rs`, `benchmark.rs`, `diagnostics.rs` |
| `renderer_prepare_ms`, `window_hidden_ms`, `window_prepare_ms`, `first_frame_ms` | `m06_suite.py`, `graphics_profile.py`, `counter_*` |
| `window=… RGBX=…`, `window backing scale=`, `window focus …`, `drawable dropped`, `resize requested=`, `resize presented=`, `panel receipt=`, `metal completed`, `toast …`, `displayed=` | `visual_*`, `window_campaign.py`, `system_ui_campaign.py`, `session.py` |
| `pointer id=`, `draw id=`, `frame id=`, `layer display_sync=`, `rest ms=` | Medições do Counter |

- `presented=` precisa crescer sempre. O horário precisa ser finito e maior que zero.
- Um texto fatal na saída reprova o caso positivo ([ADR 084](../decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo)). Um `panic` em Rust também precisa ser reconhecido.
- O nome do processo `aether-window` é buscado por `launch_campaign.py`, `collect.py` e `zephyr_z00.py`.
- Não achei leitor para `frames shared=`, `drawable overtaken`, `covered frame` e `layers: ready=`. São diagnóstico.

## 3. Lacunas de teste

1. **O produto não é o binário testado.** As campanhas usam `app-script`, sem `AETHER_HOSTED_PRESENTATION`. Dock, mostrar e fechar pela entrada padrão, encerrar pelo menu e mudança de monitores ficam fora.
2. **O estado da janela só é visto por fora.** Faltam testes isolados de `receive`, `takesNext`, `promote`, `overtake`, `withdrawCovered`, fechamento adiado e prazos.
3. Marca 5, canal Mach da janela e superfície que não chega.
4. Pixel de `present_iosurface` e das seis sobreposições.
5. Troca de monitor, de escala, sono, bloqueio e sincronização em tela cheia.
6. Tradução do teclado, teclas mortas e sobra da rolagem.
7. Folhas reais de permissão, arquivo, compartilhamento e Ajustes.
8. Marca 6 em sessão real, envio da mensagem 11 e erro da GPU no meio de um quadro.

Sem fechar as lacunas 2, 3, 4 e 6 antes, uma diferença do Rust pode passar sem ser notada.

## 4. Como chamar o macOS a partir do Rust

### 4.1 Opções

| | Família `objc2` | FFI manual | Ponte em C ou Objective-C |
| --- | --- | --- | --- |
| **Segurança** | Tipos, posse e thread principal conferidos na compilação. Ainda há `unsafe` em classes próprias e em várias chamadas | Tudo é `unsafe`. Um tipo errado só aparece rodando | `unsafe` na fronteira, sem conferência do outro lado |
| **Licença** | MIT, ou Zlib, Apache-2.0 e MIT à escolha | Própria | Própria |
| **Já no `Cargo.lock`** | `objc2` 0.6.5, `-foundation`, `-core-foundation`, `-io-surface` e `-metal` 0.3.2, `dispatch2` 0.3.1 | Nada a somar | Nada a somar |
| **A somar** | `objc2-app-kit`, `objc2-quartz-core`, `objc2-uniform-type-identifiers` 0.3.2, `block2` 0.6.2. Talvez `objc2-core-graphics` | Centenas de assinaturas [H] | Um arquivo por área |
| **Manutenção** | De terceiros, gerada dos cabeçalhos da Apple | Nossa, a cada SDK | Nossa, com duas linguagens |
| **Velocidade** | CPU igual à do Objective-C no teste da AET-221: 49,2 contra 49,3 µs [M] | Deve empatar [H] | 56,0 contra 55,9 µs [M] |
| **Tempo de build e tamanho** | **Não medidos.** Só entram as classes pedidas por feature | Deve ser menor [H] | Deve ser menor [H] |

- As crates novas já estão no cache local. O Aether Settings usa `objc2-app-kit` numa janela de produção, com 1.822 linhas em `window.rs`. É o melhor precedente do repositório [C].
- `objc2`, `objc2-foundation` e `block2` são só MIT. O texto da AET-221 cita as três licenças para todo o conjunto e merece correção.
- `winit` não serve bem. Ele quer ser dono do laço, não traz folhas nem Dock e não está no cache. `metal-rs` e `cocoa` também não estão.

### 4.2 Recomendação

Usar a família `objc2`, nas versões já fixadas. Escrever FFI manual só para o layout do teclado (`TISCopyCurrentKeyboardLayoutInputSource`, `UCKeyTranslate`), que não achei nessas crates. Para tela apagada e sessão bloqueada, `objc2-core-graphics` tem as funções. Comparar o peso da crate com duas declarações à mão.

**O que derrubaria a escolha:**

- Build limpo ou binário acima de um limite fixado **antes** da medição.
- Memória maior que a da janela Swift em pares alternados.
- Assinatura errada ou ausente em uma API necessária, sem contorno pequeno.
- Ciclos de retenção em blocos que referências fracas não resolvam.
- `presentedTime` que não chegue, ou chegue zerado, nos drawables usados com Metal 4.

### 4.3 O que fica em cada thread

| Só na principal | Fora dela |
| --- | --- |
| `NSApplication`, `NSWindow`, `NSView`, foco e eventos. A Apple declara janelas e views inseguras em outras threads [D] | Ler e validar o canal |
| Folhas, menus, avisos, Dock | Receber portas Mach |
| Tamanho da camada e `CATransaction` junto da janela | Criar dispositivo, shader e pipelines |
| `CADisplayLink` da view, que na crate não troca de thread | Pedir drawable, codificar e enviar, em **uma** thread de desenho [H] |
| Decisões do estado da janela | Arquivo e zip do APK |

- Os avisos do Metal devem ser tratados como vindos de outra thread. Eles só mandam mensagem ao dono do estado.
- O `Gpu` do núcleo atual usa `Rc` e não troca de thread. `Prepared` troca. A thread de desenho deve criar e guardar o `Gpu` [C].
- Tirar `nextDrawable` da principal muda a ordem com o redimensionamento. É preciso provar isso antes de adotar.
- Cada quadro tem seu autorelease pool. Um `panic` não pode atravessar uma chamada do Objective-C.

### 4.4 O que falta no núcleo Metal

`src/platforms/macos/metal/` ainda não desenha em drawable, não lê a imagem em memória comum e não avisa o fim da GPU [C]. A janela precisa dos três.

O núcleo desenha com render. A janela Swift usa computação. Misturar os dois no mesmo processo reservou mais 46 MB (`run-20261226-185910.7uVGnkm5`) [M]. A janela Rust deve usar **um só** dos caminhos. Sozinha, a computação reservou 35,5 MB e o render, 46,8 MB, no primeiro quadro ([dados](../../tasks/evidencias/213/README.md#custo-da-mistura-na-gpu)) [M]. O render permite `framebufferOnly`, mas as fotos dos roteiros precisam copiar o drawable.

## 5. Lógica pura e organização

### 5.1 Testável sem janela

| Parte | Origem no Swift ou C |
| --- | --- |
| Ler e validar pacotes, com descritores | `aether_packet_layers` |
| Codificar as mensagens de saída | `deliver` e vizinhos |
| Recibo, descarte e repouso | `DisplayReceipt`, `DropRetry`, `RestLimit` |
| Geometria, amostragem e forma do vídeo | `PresentationArea` |
| Estado: quadro, fila, painel, fechar, cobrir, canal fechado | `receive`, `takesNext`, `promote`, `overtake`, `withdrawCovered` |
| Junção de tamanhos pedidos | `requestLayout` |
| Teclas, acentos e sobra da rolagem | `strokes`, `typed` |
| Clique único, endereço web, arquivo mostrado | `UserClick`, `WebHandoff`, `ShownFile` |
| Datagramas de ação e suas condições | `performAction` |
| Linhas de saída | `finish`, `presented` |

O estado recebe um **evento** e devolve **ações**, com o relógio passado de fora. Exemplo: "recibo do quadro 7" devolve "enviar 7, promover 8". Assim os prazos de 12 e 60 s são testados sem esperar.

### 5.2 Módulos

Proposta segundo o [RULES.md](../../RULES.md). Cada arquivo nasce só com código real.

```text
src/platforms/macos/window/
  mod.rs              fachada
  packet.rs           pacotes, mensagens e descritores
  geometry.rs         área, escala e amostragem
  pacing.rs           recibo, descarte e repouso
  state.rs            evento → ações
  input.rs            teclas, toque e rolagem
  actions.rs          datagramas e condições
  present.rs          camada e drawable sobre metal/
  keyboard_layout.rs  FFI manual do teclado
  appkit/             aplicação, view, folhas e Dock
```

- `metal/` ganha o destino em drawable, a origem em memória e o aviso de fim.
- `PresenterBackend` ganha `RustAppKit` em `src/core/contracts/graphics.rs`. A escolha fica em `src/core/app/graphics.rs`.
- `platforms` não pode importar `subsystems`. As constantes que `remote.rs` e a janela dividem precisam ficar em lugar comum, provavelmente `src/core/contracts/graphics.rs`.

### 5.3 Forma do binário

Hoje `build.rs` compila o Swift, e o Core embute os bytes. Um binário Rust do mesmo pacote não pode ser embutido desse jeito.

| Opção | A favor | Contra |
| --- | --- | --- |
| **A. Modo interno do `aether`**, como `__hosted` | Um build, uma assinatura, padrão já usado | Carrega o executável inteiro. O nome do processo muda. O `aether` tem permissão de memória executável, que a janela não precisa |
| **B. Binário próprio** | Processo pequeno, sem essa permissão, com o nome atual | Dois passos de build, e a conferência dos bytes precisa mudar |

**Recomendo B** para o produto, pelo menor privilégio. A fatia F2 deve confirmar isso medindo as duas formas.

### 5.4 Chave de escolha

- Feature `rust-window`, desligada por padrão, mais uma opção explícita validada pelo Core.
- Sem opção, abre a janela Swift. Valor desconhecido é recusado. Pedir Rust em um build sem ele também é erro.
- A escolha vale para a sessão inteira. Não há troca silenciosa depois de uma falha.
- A sessão registra qual janela abriu. Sem isso, um A/B não vale.
- CLI e Aether Settings só mostram a opção depois da paridade, com a mesma regra no Core ([AET-182](../../tasks/182-configuracoes-android.md)).

## 6. Fatias

**Base do esforço.** O Swift tem 2.570 linhas e o leitor em C, 374. O núcleo Metal entrou com cerca de mil linhas em um commit e teve duas revisões. As faixas abaixo são linhas de código e teste, estimadas por área, com confiança baixa. "Lote" é uma rodada de sessões reais, com o Mac livre e desbloqueado. Um A/B de 8 sessões levou cerca de 11 minutos (`run-20261226-180531` a `-181617`). Escrever não é o gargalo: builds, sessões e correções são. Por isso não há data prevista.

| Fatia | Depende de | Linhas | Lotes reais |
| --- | --- | ---: | ---: |
| F0. Congelar o contrato | Mudanças atuais da janela commitadas | 500–900 | 0–1 |
| F1. Lógica pura | F0 | 1.500–2.500 | 0 |
| F2. Processo, build e chave | F1 | 400–800 | 1 |
| F3. Quadros e recibos | F2, núcleo Metal | 900–1.600 | 1–3 |
| F4. Entrada, tamanho e monitores | F3 | 600–1.100 | 1–3 |
| F5. Painéis, camadas e adiantados | F3 | 700–1.200 | 1–3 |
| F6. Folhas, permissões e Dock | F2, F4 | 800–1.300 | 1–2 |
| F7. Roteiros e fotos | F4, F5 | 600–1.200 | 2–4 |
| F8. Comparação A/B | F3 a F7 | 200–500 | 3–6 |
| **Total** | | **6.200–11.100** | **10–23** |

As fatias dão a ordem de escrita. Pelo [ADR 075](../decisions/decisoes.md#adr-075--implementação-integral-e-validação-por-lote), a bateria completa espera o conjunto. F2 e F3 têm perguntas que podem mudar o plano, então cada uma pede uma prova curta antes.

### F0. Congelar o contrato

- **Faz:** vetores comuns de pacote, geometria, recibo e tecla. Testes da marca 5, do canal Mach, de `present_iosurface` e das sobreposições no Swift atual.
- **Aceite:** o Swift passa em todos. Cada vetor cita sua regra.
- **Negativos:** pacote cortado, pid alheio, descritor a mais, linha curta, geração antiga, superfície que não chega.
- **Volta:** remover os testes. O produto não muda.

### F1. Lógica pura

- **Faz:** `packet`, `geometry`, `pacing`, `state`, `input` e `actions`.
- **Aceite:** mesmos resultados do Swift e do C nos vetores de F0, em `cargo test`, sem janela.
- **Negativos:** `NaN`, número repetido ou fora de ordem, recibo duplicado ou atrasado, fechar antes do primeiro quadro, coberta ao fechar, canal fechado com quadro em voo.
- **Volta:** o código não é chamado por ninguém.

### F2. Processo, build e chave

- **Faz:** janela vazia que abre, fecha e responde a um produtor falso. Mede as formas A e B, o tamanho e o tempo de build.
- **Aceite:** padrão continua Swift, com o mesmo binário de antes. A sessão registra a escolha. O pacote de instalação confere e assina o novo arquivo.
- **Negativos:** valor desconhecido, build sem a feature, binário trocado, ambiente extra, `panic` na abertura.
- **Volta:** desligar a feature.

### F3. Quadros e recibos

- **Faz:** imagem em memória e IOSurface, recibo, descarte, janela coberta, repouso e fechamento.
- **Prova curta antes:** `presentedTime` com Metal 4, e render contra computação.
- **Aceite:** pixels iguais aos do Swift, até 1,5 em 255. Recibo só após GPU e tela. A Calculadora abre, responde e fecha.
- **Negativos:** drawable ausente, erro da GPU, horário zero, tela apagada, superfície que não chega.
- **Volta:** escolher Swift.

### F4. Entrada, tamanho e monitores

- **Faz:** mouse, rolagem, teclado, foco, redimensionamento, tela cheia, escala e monitores.
- **Aceite:** mesmos roteiros e mesmas mensagens do Swift. A regra C11 da AET-152 continua.
- **Negativos:** perder o foco com tecla presa, redimensionar durante toque, fechar durante redimensionamento, tirar o monitor.
- **Precisa de:** um segundo monitor para o aceite de troca de tela.
- **Volta:** escolher Swift.

### F5. Painéis, camadas e adiantados

- **Faz:** modal, seis sobreposições, marca 6, mensagem 11 e fila adiantada.
- **Aceite:** pixels de F0. Ordem e devolução de imagens iguais às do Swift.
- **Negativos:** base de modal errada, nove camadas, imagem de camada ausente, painel no meio da fila.
- **Volta:** sem a mensagem 11, o SurfaceFlinger mistura sozinho. No limite, escolher Swift.

### F6. Folhas, permissões e Dock

- **Faz:** as 16 ações, o consentimento, o Dock e mostrar a janela.
- **Aceite:** mesmas respostas e condições. Teste do binário do produto, e não só do roteiro.
- **Negativos:** ação sem clique, janela atrás, folha já aberta, canal revogado com folha aberta, recusa repetida, atalho simbólico no lugar do APK.
- **Volta:** escolher Swift.

### F7. Roteiros e fotos

- **Faz:** o mesmo roteiro e as mesmas linhas na janela Rust. As medições do Counter entram se forem necessárias ao A/B.
- **Aceite:** as campanhas rodam com as duas janelas, sem mudar o roteiro nem a tolerância.
- **Negativos:** roteiro inválido, tempo esgotado, foto diferente, linha fatal na saída.
- **Volta:** as campanhas seguem no Swift.

### F8. Comparação A/B

- **Faz:** pares alternados de memória, abertura, latência e ritmo, com p50, p95 e p99. Inclui vazamentos com abertura e fechamento repetidos.
- **Aceite:** limites escritos antes da medição. Apps em Perfect sem regressão. M00 verificada no encerramento.
- **Depois da paridade, uma mudança por vez:** desenho fora da principal, IOSurface direto na camada e `framebufferOnly`. Juntar a mudança de linguagem com essas esconderia a causa do resultado.
- **Volta:** manter Swift como padrão.

### Fora deste plano

**Remover o Swift.** Exige ADR própria e aprovação do mantenedor ([ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental), item 9). Paridade e ganho não autorizam a remoção sozinhos.

## 7. Questões abertas

1. **Versão do macOS.** `build.rs` compila a janela para o macOS 14. O ADR 113 fala em 26. Metal 4 na janela obriga a decidir.
2. **Binário próprio ou modo do `aether`?** Recomendação dada, ainda sem medida.
3. **Render ou computação na janela?** Há memória a favor da computação e núcleo pronto em render.
4. **Recibo com Metal 4.** A documentação de `addPresentedHandler` não trata do caso.
5. **`nextDrawable` fora da principal** mantém a ordem com o redimensionamento?
6. **IME, gestos e área de transferência** entram como tarefas novas? Não são paridade.
7. **Quem mantém as variantes de laboratório** do Counter, de seleção e de par de janelas durante o A/B?
8. **Uma janela por app ou um processo para todas?** O plano mantém uma por app. Juntar economiza memória, mas não tem prova de isolamento.

## 8. Fontes externas

- [CAMetalLayer.nextDrawable](https://developer.apple.com/documentation/quartzcore/cametallayer/nextdrawable())
- [MTLDrawable.addPresentedHandler](https://developer.apple.com/documentation/metal/mtldrawable/addpresentedhandler(_:))
- [Metal 4 core API](https://developer.apple.com/documentation/metal/understanding-the-metal-4-core-api)
- [Thread Safety Summary](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Multithreading/ThreadSafetySummary/ThreadSafetySummary.html)
- [CADisplayLink em objc2-quartz-core](https://docs.rs/objc2-quartz-core/0.3.2/objc2_quartz_core/struct.CADisplayLink.html)
