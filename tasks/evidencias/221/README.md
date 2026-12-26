# Evidências da AET-221

26/12/2026 · MacBook M3 de 8 GB, macOS 27.0, `rustc` 1.100.1, na tomada, pressão `Normal`, tela bloqueada. Nada aqui abre janela.

## Ligação do Rust com o Metal

1.000 retângulos em 1080×2400, um desenho por retângulo, 380 quadros por caminho em cada uma de seis execuções. A tabela é da quinta. A quarta rodou com o relógio do Mac baixo, com tudo cerca de sete vezes mais lento na CPU, e as outras repetem a ordem.

| | Montar o quadro, mediana | Até a GPU acabar, mediana |
| --- | ---: | ---: |
| Objective-C puro, Metal clássico | 49,3 µs | 361,1 µs |
| `objc2-metal`, Metal clássico | 49,2 µs | 363,9 µs |
| `objc2-metal`, clássico, espera por evento | 49,5 µs | 299,2 µs |
| Objective-C puro, Metal 4 | 53,5 µs | 299,4 µs |
| `objc2-metal`, Metal 4 | 53,2 µs | 299,7 µs |

Uma ponte C por chamada, medida nas três primeiras execuções, ficou em 56,0 µs contra 55,9 µs do `objc2`. A imagem foi a mesma em todos.

**Decisões.**

- **`objc2-metal` 0.3.2.** Não custa nada a mais por chamada, tem os tipos do Metal 4 e a licença é Zlib, Apache 2.0 ou MIT. Uma ponte C traria código próprio sem ganho.
- **Metal 4.** No tempo, empata com o clássico quando os dois esperam do mesmo jeito. A escolha vem do controle: memória de comandos reaproveitada, conjunto de residência e barreiras explícitas. É também o caminho aprovado para o macOS 26.
- **Espera por evento.** `waitUntilCompleted` devolve o controle cerca de 65 µs depois do evento.

## A textura vai ligada ao desenho

O primeiro desenho do núcleo mandava todos os retângulos em uma chamada, e o shader lia a textura no registro de cada um. Ficou mais lento que a ANGLE em 64 camadas. As variantes isolaram a causa, com cinco rodadas de 200 quadros:

| Mediana até a GPU acabar | 3 camadas de tela cheia | 64 camadas |
| --- | ---: | ---: |
| Textura lida no registro | 568 µs | 974 µs |
| Textura ligada a cada desenho, Metal 4 | 484 µs | 505 µs |
| Textura ligada a cada desenho, Metal clássico | 476 µs | 500 µs |
| ANGLE | 590 µs | 548 µs |

Separar os retângulos em vários desenhos sem ligar a textura não ajudou (988 µs). Passar os dados pelo vértice piorou (1.160 µs). Trocar BGRA por RGBA não mudou nada. O núcleo passou a ligar a textura a cada desenho. O motivo interno da GPU não é documentado, então fica só o efeito medido.

Textura privada da GPU, em vez de compartilhada, baixou as 3 camadas de 484 para 384 µs. As imagens dos apps são IOSurface, então isso ainda não vale para elas. É hipótese para a [AET-213](../../213-zephyr-compositor.md).

## Mesma cena em Metal puro, ANGLE e núcleo

[`layers_bench.sh`](../../../tests/differential/host/layers_bench.sh), oito rodadas alternadas de 300 quadros. A imagem do núcleo e a da ANGLE são iguais à do Metal puro em todos os bytes.

| Mediana das rodadas (menor a maior) | Montar o quadro | Até a GPU acabar |
| --- | ---: | ---: |
| 3 camadas · Metal puro | 10 µs (6 a 23) | 653 µs (487 a 723) |
| 3 camadas · núcleo | 7 µs (6 a 22) | 537 µs (486 a 676) |
| 3 camadas · ANGLE | 45 µs (42 a 69) | 598 µs (584 a 667) |
| 64 camadas · Metal puro | 52 µs (12 a 55) | 1.068 µs (533 a 1.702) |
| 64 camadas · núcleo | 41 µs (13 a 61) | 970 µs (535 a 1.068) |
| 64 camadas · ANGLE | 119 µs (60 a 238) | 962 µs (518 a 1.193) |

**Leitura.** O núcleo não mostra custo próprio sobre o Metal puro. Na CPU, monta o quadro com cerca de um terço a um sexto do tempo da ANGLE. Na GPU, a rodada alterna entre dois estados, um com quase o dobro do tempo do outro, e a diferença entre os caminhos fica dentro disso. **Não há ganho de GPU provado.** A ANGLE foi medida direto, sem o provedor nem o driver convidado, que custam mais.

Execuções: `run-20261226-131028.QSyPAgPr` (tabela) e `run-20261226-130753.9AwYXjTM`. A `run-20261226-125519.1IzzS2Gg` é do desenho antigo.

Dois erros da própria bancada foram corrigidos antes: a cor de limpeza padrão do Metal 4 é opaca, e o `glFinish` da ANGLE volta sem esperar quando vem logo depois de um `glFlush`. A espera agora usa uma cerca.

## Memória

Pico de memória do processo na mesma bancada, com as mesmas texturas, cinco execuções por caminho, pressão `Normal`:

| Metal puro | Núcleo | ANGLE |
| ---: | ---: | ---: |
| 104,8 MiB | 105,1 MiB | 203,3 MiB |

O valor inclui as texturas da cena, cerca de 32 MiB, e as cópias que a bancada faz para preencher e conferir imagens. A diferença entre os caminhos é o que interessa. Não prevê o ganho em um app, que ainda usa HWUI e o provedor.

## Testes

- 8 testes de imagem e de erro, também com `MTL_DEBUG_LAYER=1` e `MTL_SHADER_VALIDATION=1`: limpar, manter, recorte, mistura, textura virada, texturas diferentes no mesmo quadro, IOSurface sem cópia, ordem entre quadros, textura solta durante o uso, orçamento e pedidos inválidos.
- 13 de 13 defeitos inseridos fizeram os testes falhar. O primeiro teste de ordem entre quadros não pegava a falta da barreira e foi refeito.

## Não verificado

- Erro ou reinício da GPU durante um quadro, e perda do dispositivo.
- Memória do núcleo em repouso, e tudo acima em pressão `Warning`.
- Outros chips. Os limites vêm de `supportsFamily`, mas só o M3 foi usado.
