# Evidências da AET-212

25/12/2026 · M3, macOS 27.0, ANGLE 2.1.1 `fbf66f49c7cc`, implementação `0.23.29+187`. As pastas `run-*` ficam no diretório local de `evidence-run`.

## Contrato do anel

`sh tests/differential/host/angle_display.sh shared` fala com o provedor real e recebe as superfícies por Mach. Última execução em `run-20261225-192404`, saída 0.

| Provedor | Aprovadas |
| --- | ---: |
| Sem mudança | 60 de 60 |
| `glFlush` no lugar da fence | 0 de 20 |
| `glFinish` no lugar da fence | 0 de 20 |
| Slot nunca marcado como ocupado | 0 de 20 |
| Troca de contexto ignorada | 0 de 20 |
| Geração não conferida na devolução | 0 de 20 |
| Token não conferido na devolução | 0 de 20 |
| Superfície não retirada | 0 de 20 |

Tempo até o kernel liberar a superfície depois que o nome chega, em 40 execuções: com fence, mediana de 0 a 23 µs e uma ocorrência de 1,07 ms em 360. Com `glFinish` ou `glFlush`, de 3 a 5 ms na maioria das trocas. O teste reprova com três ou mais atrasos por execução.

## Imagem

| Caso | Legacy | Zephyr | Resultado |
| --- | --- | --- | --- |
| Calculadora, tela inicial | `2e948e9c` | `2e948e9c` | Idêntica |
| Calculadora, 7 + 8 = 15 | `4a89e3c8` | `4a89e3c8` | Idêntica |
| Calculadora, menu | `e4d8be8d` | `e4d8be8d` | Idêntica (uma rodada Legacy pegou outro instante da animação) |
| Calculadora, segunda tela | `99c38eec` | `99c38eec` | Idêntica |
| Notes, menu | `a6e207d8` | `a6e207d8` | Idêntica |
| Notes, janela em 600×1000 | `caeb5423` | `caeb5423` | Idêntica |
| Notes, diálogo de nova nota | `d58842b5` | `764b20ec` | 100 pixels, só os cursores que piscam |
| `render-probe`, janela com camadas | `0555cdc2` | `0555cdc2` | Idêntica, 19 de 19 linhas iguais |

O `render-probe` cobre `PixelCopy` de janela e de `SurfaceView`, `TextureView`, blur, sombra, shader e bitmaps de hardware. A primeira versão falhou em `Bitmap.createBitmap(Picture)`, que voltava preto.

### Mais apps (`0.23.32+190`)

Tela inicial, uma rodada por motor, sem interação. Nenhuma falha fatal nem quadro recusado.

| App | Quadros no Zephyr | Resultado |
| --- | --- | --- |
| Material Files | 15 por IOSurface | Idêntica (`run-20261225-203621`, `203635`) |
| VLC | 7 por IOSurface | Idêntica (`203649`, `203704`) |
| Fossify Clock | 19 por IOSurface | Só mudam os dígitos da hora (`204045`, `204058`) |
| Flutter McSweepy | 3 por memória | Idêntica (`204128`, `204148`). Usa `SurfaceView`, que ainda não tem caminho sem cópia |
| Counter (`0.23.33+191`) | 7 por IOSurface | Idêntica (`211313`, `211328`) |
| Fossify Gallery (`0.23.33+191`) | 9 por IOSurface | Idêntica, com o diálogo do app (`211915`, `211933`). Os acessos foram negados pela CLI no laboratório |
| Uptodown (`0.23.33+191`) | 29 por IOSurface | Idêntica até o pedido de acesso a todos os arquivos (`211951`, `212114`). O acesso não foi concedido, então as telas seguintes não foram testadas. Saída 3 nos dois motores, porque a janela espera a resposta |

## Medição

[abba-187.jsonl](abba-187.jsonl) · `run-20261225-194547*` · mesma build, ordem Legacy, Zephyr, Zephyr, Legacy, três vezes por app. Aberturas quentes. Medianas. 24 de 24 com saída 0, sem falha fatal e com o caminho esperado. Uma amostra Zephyr de Notes (`activity-b7048bd1…`) começou em pressão Warning e fica fora da tabela.

| | Calculadora Legacy | Calculadora Zephyr | Notes Legacy | Notes Zephyr |
| --- | ---: | ---: | ---: | ---: |
| Amostras | 6 | 6 | 6 | 5 |
| Quadros por IOSurface | 0 | todos | 0 | todos |
| CPU do provedor (ms) | 35,5 | 19,0 | 261,5 | 64 |
| Primeiro quadro (ms) | 1591 | 1645 | 1578 | 1519 |
| Recibo até a tela (ms) | 26,5 | 22,9 | 25,3 | 25,7 |
| Memória da sessão (MB) | 238,5 | 248,3 | 317,9 | 324,6 |

A CPU cai e a memória sobe. As diferenças de primeiro quadro e de recibo ficam dentro da dispersão.

## Onde está a memória

Hipótese testada: o pbuffer do provedor, que só serve ao caminho de pixels, seria o excesso. Uma variante o reduziu a 1×1 enquanto o anel atendia. **Refutada.** O provedor ficou nos mesmos 42,5 MB na Calculadora e 90,2 MB em Notes ([24 amostras em pressão Normal](abba-189-pbuffer.jsonl), `run-20261225-195923`). A variante foi retirada.

`footprint` do provedor na Calculadora em repouso, uma rodada por linha (`run-20261225-200506`, `200518`, `200529`):

| | IOSurface | GPU | Buffer de resposta |
| --- | ---: | ---: | ---: |
| Legacy | 0 | 7440 KB | 3136 KB |
| Zephyr, pbuffer 1×1 | 12 MB | 4528 KB | 0 |
| Zephyr, pbuffer inteiro | 12 MB | 4528 KB | 0 |

O excesso são as quatro superfícies do anel, de 3184 KB cada. Elas continuam residentes com o app parado.

**Não medido.** No Zephyr, cada buffer Android compartilhado tem só uma página tocada. No Legacy ele guarda o quadro, mas o `footprint` não cobra essas páginas de nenhum processo. A diferença real para a máquina pode ser menor que a da tabela.

## Repouso (`0.23.32+190`)

Sem comandos pelo tempo de repouso da Z02 (2,5 s em pressão Normal), o provedor retira as superfícies do anel que não estão na tela. Fica a última apresentada e, se o app já começou outro quadro, também essa. O hub guarda as retiradas por mais 5 s, para um quadro que ainda esteja a caminho.

Medianas em pressão Normal, 13,5 s após abrir, ordem ABBA ([amostras](abba-190-repouso.jsonl), `run-20261225-202729` e `203100`). Um par de Notes caiu em pressão Warning e fica fora.

| | Calculadora Legacy | Calculadora Zephyr | Notes Legacy | Notes Zephyr |
| --- | ---: | ---: | ---: | ---: |
| Amostras | 6 | 6 | 5 | 5 |
| Provedor (MB) | 35,6 | 32,4 | 83,6 | 90,2 |
| Sessão (MB) | 238,0 | 235,6 | 316,7 | 325,2 |

Antes desta mudança, o provedor da Calculadora ficava em 42,5 MB. A diferença da sessão inteira está dentro da dispersão. **Notes não ganha nada:** o cursor pisca e o app nunca fica 2,5 s sem desenhar.

**Custo.** O primeiro quadro depois do repouso leva 6,6 ms no provedor (mediana de 11, máximo de 14,3), contra 1,9 ms depois de 1 s parado (`run-20261225-202640`, superfície de 896×896). Parte das amostras de 1 s foi pelo caminho de pixels, então a diferença é aproximada.

**Controles.** Cinco defeitos inseridos reprovam o teste: não retirar, retirar a que está na tela, retirar a já começada, não recriar e não religar o framebuffer. O provedor passa em 20 de 20 rodadas e em `run-20261225-201141`. Nos apps, com pausas de 3 a 9 s, as quatro capturas da Calculadora e as três de Notes são idênticas às do Legacy, sem quadro recusado (`run-20261225-201625`, `201658`, `201731`, `201759`).

## Apps que desenham devagar (`0.23.33+191`)

Um slot só voltava ao anel quando o buffer Android que o nomeia era reutilizado. Com três buffers, um cursor piscando girava pelas quatro superfícies. Agora o provedor numera cada quadro na própria IOSurface, e a janela copia o número quando a tela confirma o quadro. O provedor então reaproveita os quadros anteriores. O app não participa e nenhum canal novo foi aberto. Sem a confirmação, vale a regra antiga.

O próximo slot é escolhido quando o app começa a desenhar, sempre o primeiro livre. Os que sobram vencem pelo tempo de repouso. Esse tempo nunca fica abaixo de 1,5 s para o anel, para que pressão Critical não recrie superfícies a cada piscada.

Medianas em pressão Normal, 13,5 s após abrir, ordem ABBA, seis amostras por célula ([dados](abba-191.jsonl), `run-20261225-210455` e `210824`).

| | Calculadora Legacy | Calculadora Zephyr | Notes Legacy | Notes Zephyr |
| --- | ---: | ---: | ---: | ---: |
| Provedor (MB) | 35,7 | 32,6 | 83,6 | 83,7 |
| Janela (MB) | 37,0 | 35,4 | 69,9 | 69,9 |
| Sessão (MB) | 241,3 | 237,2 | 318,2 | 318,4 |
| CPU do provedor (ms) | 36,0 | 19,5 | 381,5 | 96,0 |
| Primeiro quadro (ms) | 1511 | 1502 | 1495 | 1514 |
| Recibo até a tela (ms) | 19,4 | 20,0 | 23,3 | 24,9 |

Notes gastava 90,2 MB no provedor antes disto. Primeiro quadro, recibo e sessão ficam dentro da dispersão. A CPU de Notes no provedor subiu de 86 para 96 ms em relação à `0.23.32+190`, medida em outra bateria.

**Controles.** Oito defeitos inseridos reprovam o teste do anel, entre eles: liberar sem confirmação, aceitar confirmação de quadro antigo, liberar o que está na tela e ignorar buffers com nome antigo. O provedor passa em `run-20261225-211220`.

**Imagem.** Roteiros com toques, menus, diálogo, redimensionamento e pausas nos dois motores (`run-20261225-210129` a `210414`): 7 de 7 capturas da Calculadora idênticas. Em Notes só mudam os cursores que piscam, até 100 pixels. O roteiro de Notes para no passo de crescer a janela, defeito dos dois motores que está na AET-197.

## Ritmo das animações (`0.23.33+191`)

Abrir e fechar um menu oito vezes, quatro rodadas por célula, ABBA ([intervalos](animacao-191.jsonl)). Intervalos acima de 100 ms são pausas do roteiro e ficam fora.

| | Calculadora Legacy | Calculadora Zephyr | Notes Legacy | Notes Zephyr |
| --- | ---: | ---: | ---: | ---: |
| Intervalos | 936 | 877 | 912 | 887 |
| p50 (ms) | 33,3 | 33,3 | 33,3 | 33,3 |
| p95 (ms) | 66,7 | 66,7 | 66,7 | 66,7 |
| p99 (ms) | 66,7 | 66,7 | 83,3 | 66,7 |

Eliminar a cópia não acelerou as animações. Nesta medição os dois motores ficam em 30 quadros por segundo, limitados pelo ritmo de apresentação. Esse limite [não é fixo](../214/README.md#rolagem-do-notes-depende-da-fase-do-monitor). O alvo passa a ser a [AET-214](../../214-zephyr-frame-scheduler.md).

## Queda do provedor

`kill -9` no provedor com o app aberto, nos dois motores (`run-20261225-212317`, `212325`). O app perde o contexto e aborta, a sessão termina em 1 s com saída 3 e nenhum processo sobra. É um controle negativo: a falha fatal nos logs é esperada.

## Espera assíncrona pela GPU

**Decisão: manter a espera no provedor.** A ANGLE do SDK declara `EGL_KHR_fence_sync` e `EGL_KHR_wait_sync`, mas `eglCopyMetalSharedEventANGLE` e `eglWaitUntilWorkScheduledANGLE` não existem nela. Sem isso, outro processo não consegue esperar pela GPU na própria GPU.

A alternativa era esperar em outra thread e fazer a janela e o SurfaceFlinger aguardarem um aviso. Ela tiraria de 0,6 a 1,4 ms por quadro da thread do app sem reduzir a latência total, e criaria duas corridas novas. Rever quando a ANGLE mudar ou na [AET-215](../../215-zephyr-hwui-shaders.md), em que o evento Metal será nosso.

## Viewport inicial

A EGL manda um contexto começar com viewport e scissor do tamanho da primeira superfície. A ANGLE Metal devolve 0×0, nos dois motores. Um app que nunca chamasse `glViewport` não desenharia nada. Corrigido no provedor em `0.23.31+189`. O teste novo reprova o provedor da `0.23.30+188` e passa em 40 de 40 rodadas (`run-20261225-200608`). `stream` passa (`200609`) e o `render-probe` continua idêntico (`200626`, `200638`).
