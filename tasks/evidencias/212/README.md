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

## Viewport inicial

A EGL manda um contexto começar com viewport e scissor do tamanho da primeira superfície. A ANGLE Metal devolve 0×0, nos dois motores. Um app que nunca chamasse `glViewport` não desenharia nada. Corrigido no provedor em `0.23.31+189`. O teste novo reprova o provedor da `0.23.30+188` e passa em 40 de 40 rodadas (`run-20261225-200608`). `stream` passa (`200609`) e o `render-probe` continua idêntico (`200626`, `200638`).
