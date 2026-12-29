# AET-250 · entrada e decisões da janela

Base 93520ed5. Recorte puro de [AET-211](../../../tasks/211-zephyr-apresentador-rust.md), linhas 33–49. A janela Swift continua dona da implementação preexistente de AppKit. A fachada Rust em platforms/macos/mod.rs 51–54 habilita window em zephyr-core e exporta o shell com rust-window. Em window/shell.rs 76–82, 318–331 e 480–493 há consumidores reais de parte da geometria e do Dock. Em window/tests.rs 33–144 ficam os oráculos de valores. Não há uso encontrado de Desk::ask ou Input::key_down na rota do shell. As economias propostas dizem respeito a chamadas diretas da camada pura e não medem ganho na sessão ou na janela Swift.

## [input.rs](../../../src/platforms/macos/window/input.rs)

| Método e linha | Decisão |
|---|---|
| accented 43 | O escalar pré-composto pode materializar cinco vetores de char antes de uma recusa. Examinar os pares da tabela em ordem dispensa a alocação. Preservar o caso de base ASCII com um diacrítico e a rejeição de mais de dois escalares. |
| strokes 64 | Manter a interface de sequência, ordem da tecla morta e da letra, modificadores, teclas especiais e rejeição. Um Vec de saída é distinto dos vetores auxiliares de busca. |
| shortcut 91, message 100, letter 105 | Manter array de dois eventos, máscara, normalização ASCII restrita a A–Z e codificação de atalhos. |
| Input::key_down 125 | Distinguir o Vec final da coleta intermediária presses. Somente o último golpe válido, mesmo seguido de entradas rejeitadas, permanece em held. O mapa ordena liberações. Manter descarte de keyDown repetido para o mesmo código e soltura de outra tecla com a mesma letra antes do novo down. |
| key_repeat 154, key_up 158 | Manter consulta de tecla ativa e retirada única, sem recompor a partir de texto. |
| touch_down 163, touch_move 170, touch_up 175, touched 182 | Admitir apenas um toque iniciado na imagem. Manter continuidade fora da área e armazenamento da última posição para cancelar. |
| wheel 191, cancel 224 | Manter escala, fração pendente, limite de 1023 por eixo e bloqueio sob toque ativo. Cancel deve limpar frações, emitir UP na ordem do mapa e só então CANCEL do toque. O vetor aqui é entrega dos eventos, não uma lista transitória de busca. |

Em android_window.swift 189,201,254–329 a origem dos eventos, foco, atalhos, layout e repetição são avaliados pelo adaptador. Em 347–388 e 2637–2638 a perda de foco pode terminar uma sequência. O estado Rust puro não autentica eventos de AppKit. A leitura de layout e a sincronização com a janela dependem de integração própria.

## [actions.rs](../../../src/platforms/macos/window/actions.rs)

| Método e linha | Decisão |
|---|---|
| Desk::click 99, take_click 103 | Manter consumo único até um segundo inclusive, dez para Settings. O relógio é fornecido pelo dono da cena. A regra pressupõe tempo monotônico, sem validação de retrocesso. |
| opened_settings 109, declined_settings 114, back 119, settings 247 | Manter estado de ausência, retorno único, reset de recusa, período de 60 segundos e validação do pacote antes do consumo. O clique é consultado só em primeiro plano no pedido de Settings. |
| ask 123 | Tipos 11 e 15 materializam vetores apenas para separar quatro campos exatos ou três campos com sufixo indiviso. Usar iteradores emprestados preservando a validação de kept antes do clique e a sintaxe antes de claimed. Manter exceções de prontidão e foco para tipos 4, 6, 11, 12 e 17. Para 5, 8, 9 e 17 a entrega contém strings próprias. |
| claimed 240, keeps_files 267 | Manter promessa de quantidade consumida uma vez, recusa sob sheet, limpeza em tipos alheios após a guarda geral, continuidade de texto nos tipos 7 e 10. Um pedido válido do tipo 15 com quantidade maior que um consome a promessa mesmo sendo recusado. |
| web 273 | Verificar rótulos como fatias sem vetor auxiliar. Preservar comprimento total, bytes, esquema, host, rótulos, recusa de nomes internos, internacionais e de sufixos numéricos. O resultado é só admissibilidade sintática. |
| place 311, document 315, permission 324, dock 340 | Manter códigos de cancelamento, endian, limiar de 1024 bytes e respostas de três estados. Dock aceita apenas sequência não vazia de bytes 1 para restaurar. O shell trata EINTR separadamente e fecha ao receber EOF ou outro comando. |

Em android_window.swift 943–1013,1164,1260,1331,1370,1416 ficam aplicação, seleção, arquivos, permissão e recibos. A decisão Rust não equivale à execução do efeito. Em especial o Swift admite consulta interativa de instalação para a mensagem 16 sem promessa única, pela via askInstaller. O Rust exige claimed igual a um. Preservar essa diferença até decisão própria de autoridade. Não há concessão ao inspecionar o pedido. Fragmentos de texto acumulados em sharing não têm teto agregado explícito na classe pura. O limite de cada mensagem não define limite da sequência. A definição de política para sequência incompleta depende de revisão do protocolo inteiro.

## [geometry.rs](../../../src/platforms/macos/window/geometry.rs)

| Métodos e linhas | Decisão |
|---|---|
| Size::is_real 15, Rect::middle 30, contains 38, top 42, fit 47, position 66 | Manter escala uniforme e limites semiabertos, origem vertical invertida e saturação por eixo. Operações escalares sem coleta no heap. Reordenar arredondamentos pode mudar bits do protocolo. |
| parse_desktop 75, parse_opening 84 | Manter aridade, parsing inteiro, intervalo de 240 a 4096 e validação da escala antes do módulo. São formatos diferentes, consultados ao abrir. |
| sampling 94, desktop_canvas 106, desktop_rect 119, video_shape 134 | Manter teto de densidade, validação de área, arredondamento, centralização e espaço reservado ao topo. Escala e dimensões de vídeo válidas devem vir do chamador. Não inventar saneamento de entradas que altere os vetores congelados. |

[Plano focal](tdd_window_inputs.md). Sem mudança de shell, de permissões, de Swift ou dos vetores.
