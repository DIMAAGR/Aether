# AET-241 e AET-250 — da leitura do marcador à rodada do shell

Base 40648878, revisão nominal de [packet.rs](../../../src/platforms/macos/window/packet.rs) e [shell.rs](../../../src/platforms/macos/window/shell.rs), em continuidade com a [máquina de estados](revisao_window_state.md). A decisão anterior de Body::fill em [poll](tdd_native_poll.md) continua em vigor. Sem medições de latência, apresentação ou integração neste levantamento.

## Fronteira do protocolo

* Em src/subsystems/android/display/surface_flinger/presentation.rs 1243–1286 show encaminha a imagem ou oferece os dados da IOSurface em 37 bytes, e shape transmite o tamanho do vídeo. O leitor do host em src/platforms/macos/unix_rights.rs 111–138 faz recvmsg só para o marcador. received assume os descritores e a recusa de truncamento ocorre ainda com donos locais. O fechamento entre pacotes vira ausência. Não antecipar leitura do próximo marcador por buffering de stream, pois ele também pode transferir direitos.
* packet.rs 193–242 exige a contagem exata de descritores (1 para marcador 1, 2 para 3, zero para 2 e 4 a 6). A validação de produtor antecede o número. A seleção de formato depende do marcador e do intervalo de número. File é movido para o pacote aceito ou encerrado na saída de erro. O token sintaticamente válido de Picture não estabelece propriedade de uma imagem no hub.
* Um erro encerra a sessão. Não pular bytes tentando recuperar sincronização. O comparador já existente em window/tests.rs 366–396 usa os vetores do leitor C e as substituições individuais de campo. L397–427 trata corte, timeout e a recusa Rust de quadros sem tamanho ainda tolerados pelo C. Não executar nem modificar esse legado. frame_reader.h 156–174,224–324 serve de referência para o formato. O C pode ler várias camadas antes da primeira validação. Imitar isso aqui mudaria a prioridade da falha e a quantidade de dados consumidos.
* Em shell.rs 445–468 o consumidor Rust atualmente aceita Memory, ignora Video e Prepare, e encerra com Broken em Surface, Layers e Panel. A autorização sintática de leitura é distinta da capacidade gráfica. Perdas de entrada, cartões de permissão e canais de aviso tratados em [window_actions](revisao_window_actions.md) não atravessam esta máquina.

## Leitura por método

| Nome e linha na base | Decisão |
|---|---|
| refused 117, admit 121 | Manter InvalidData para quebra do protocolo, sem ler dados privados em mensagens de erro. Erros de sistema seguem por Result. |
| Body::fill 132 | Manter decisão anterior. O canal tem um leitor, espera por poll_one sem alocar vetores em fd_events.rs 173–177. O prazo é absoluto de 250 ms após o marcador. A cada parte o saldo satura em zero, ainda permitindo leitura já pronta. A leitura interrompida tenta de novo. Erro do poll sai imediatamente. Sem read retorna TimedOut, leitura zero retorna UnexpectedEof. Não trocar por read_exact sem prazo ou mudar o modo do descritor compartilhado. |
| Body::word 154, long 160, integer 166, float 170, integers 174, floats 182 | Manter conversões explícitas little endian e preservação de bits. Os arrays hoje chamam fill por elemento. O custo não é um vetor de heap, é consultar relógio e kernel para cada campo. |
| read 193, frame 245, memory 255 | Manter limites de eixo 240–4096, número não nulo, alinhamento de quatro pixels e arredondamento a 16 KiB. Em Memory só duas chamadas a fill quando tudo está pronto. Agrupar o cabeçalho consumiria mais oito bytes antes de rejeitar produtor incorreto. |
| picture 261, Picture::exists 270, surface 275 | Manter token e geração não nulos, slot abaixo de quatro, opacidade binária e linha entre 4w e 4w+256. Sem lookup de porta por este parser. |
| layers 287, inside 302, layer 306 | Manter máximo oito, zero como Prepare, recusa na primeira camada inválida e validação distinta de cor e imagem. Verificar quadro, recorte não vazio, alpha, limites e campo reservado antes de considerar o próximo registro. Não ampliar suporte do shell com o parser. |
| panel 337 | Manter a ordem. Validar tamanho e SHM da imagem antes da extensão modal, impedir base em painel comum e conferir identificador, alpha, dim e reservado de modal. A base usa comprimento observado localmente e readonly_shm volta a obter metadata em memory/file.rs 275–300. As observações podem diferir e a segunda inclui tipo e modo de acesso. Não suprimir sem contrato. A pose não recebe aqui todas as restrições de uma Layer. Não inventar equivalência. |

### Candidato W6 fora deste corte

Por inspeção e com corpo já disponível, os marcadores 5 e 6 ocupam respectivamente 7 chamadas a fill (produtor, número, cinco leituras de metadados) e 3+19×N (produtor, número, contagem e 19 leituras por camada). Para oito camadas são 155 chamadas. O painel sem modal usa 8 e o modal 11. Cada chamada pode exigir mais de uma espera por fragmentação. Nenhum desses totais inclui o recvmsg do marcador ou a checagem de arquivos. Não são medidas de produção.

Uma prova futura pode agrupar apenas trechos contíguos entre validações, por exemplo as 20 palavras de 4 bytes de uma única camada, com armazenamento de pilha e conversão segura por campo. Preservar a leitura de produtor separada, validar contagem antes de qualquer camada, imagem antes do complemento modal e o primeiro registro antes do seguinte. Pilotar bytes e chamadas quando prontos, fragmentação byte a byte, corte em cada fronteira, recusa seguida por marcador com direitos, prazo expirado e ausência do bloco seguinte. Comparar errno e bytes consumidos incluindo a posição da primeira falha. A leitura agrupada também altera em que ponto uma interrupção pode aparecer. Não implementar W6 agora. As fontes beneficiadas não são desenhos aceitos pela versão atual.

## Shell e custo após a leitura

| Nome e linha na base | Decisão |
|---|---|
| Orders::read 66, aside 122 | Manter quatro argumentos, produtor positivo, descritor maior que 2, abertura e desktop validados. O Vec e conversões ocorrem no início. O afastamento pertence a counter-audit. |
| uptime 127, post 133, turn livre 137, with 141 | Manter relógio UptimeRaw e fila principal. A função livre toma o empréstimo de SHELL na thread. Callbacks que chamassem diretamente a máquina durante uma ação poderiam reentrar no RefCell. |
| Shell::now 146, Shell::turn 165 | Manter uma amostra completa por evento real, incluindo cada resposta síncrona. Eliminar a amostra posterior ao último evento, da qual só o tempo pode ser usado se o prazo mudou. user_display.rs 16–25 verifica suspensão e pode copiar o dicionário da sessão. now também consulta tela, frequência, visibilidade, oclusão e foco. A fila de um item já aloca no início. Manter a ordem FIFO para as consequências antes de devolver o controle à fila principal. Ver [W4/W5](tdd_window_packet.md). |
| follow 183, wake_at 203, wake 213 | Manter conexão condicional do display link, descarte de timer obsoleto por comparação de tick e espera limitada a 0–3600 s. Não reiniciar o prazo para cada evento nem reutilizar a hora anterior ao custo das ações. |
| act 222 | Manter escrita dos oito bytes, Broken no erro de canal e Shown após o envio. A árvore separa imagens posteriores e conserva a exibida. split_off pode ter custo, mas não trocar sem piloto de vida de texturas e chaves. StopInput ainda não faz liberação física nessa camada. |
| draw 246, draw_again 259, present 269 | Manter Texture clonada como Rc de Resource em metal/mod.rs 77. A primeira resposta Drawn é síncrona, os callbacks de GPU e tela são postados separadamente. O redraw de repouso não gera recibo do Core. WouldBlock significa falta de drawable, erro diferente gera Broken. Preservar collect anterior ao envio. |
| place 300, arrive 333 | Manter tamanho da camada e transformação de desktop. A closure possui File até a importação. metal/screen.rs 19–68 revalida espaço antes do mmap somente leitura. A validação anterior não substitui essa checagem tardia. O bloco de desalocação do Metal libera o mapa, ou o criador o desfaz se o buffer falhar. |
| open 354, end 366, restore 383 | Manter apresentação, motivo antes da saída e restauração somente se possível. Duas consultas de aside na abertura dependem de feature e não estão no caminho repetido de quadros. |
| Delegate::should_terminate 407, should_close 417, changed_sight 423, refresh 430, new 437 | Manter publicação assíncrona e cancelamento do encerramento automático. O Shell retém o delegate fraco da janela. |
| read_frames 445, read_dock 470 | Manter EOF de quadro distinto de pacote malformado. O dock retenta EINTR e solicita Close se não for restauração. Não fundir os dois leitores ou assumir ordem global dos produtores. |
| window 485, run 529 | Manter AppKit na thread principal, validação de canal, close-on-exec, clone do leitor e propriedade do escritor. A cota de GPU não limita a quantidade de closures já aguardando na fila. Investigar backpressure somente com contagem de pacotes vivos e créditos do produtor. |

O piloto da rodada não abre janela nem altera a política de relógio, protocolo, encerramento, autorização, configuração ou disponibilidade de recursos no Settings. A sincronização real com AppKit e Metal continua fora da prova unitária.
