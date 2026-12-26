# AET-214 · Evidências da Z06, lote 1 (`0.23.34+192`)

Mac em bateria, tela interna, pressão `Normal`. Mesma build nos dois motores, ordem ABBA, `HOME` de laboratório. `fila→tela` vai da entrada do quadro no SurfaceFlinger até o recibo da janela.

## Menu da Calculadora

Oito menus por rodada, quatro rodadas por motor ([dados](menu-192.jsonl), `run-20261226-000110` a `000259`).

| | Legacy | Zephyr |
| --- | ---: | ---: |
| Primeiro quadro do menu, p50 / p95 (ms, n=32) | 57,9 / 81,8 | 65,5 / 82,0 |
| Todos os quadros, fila→tela p50 / p95 / p99 (ms) | 92,0 / 132,2 / 172,8 | 62,0 / 125,3 / 142,0 |
| Intervalo médio (ms) | 37,5 | 31,9 |

A primeira versão do lote levava 81,1 ms no primeiro quadro do menu, contra 52,5 ms do Legacy ([dados](menu-192-antes.jsonl)). O menu esperava até três quadros do fundo saírem. Agora o SurfaceFlinger para de adiantar quadros quando outra janela já tem superfície, mesmo antes do primeiro desenho dela. Ainda sobram um ou dois quadros à frente do menu, e cerca de 8 ms na mediana.

## Rolagem do Notes depende da fase do monitor

Mesmo roteiro, em dois horários da mesma noite, quatro rodadas por motor em cada um. Entre os dois só mudou a regra do menu, que não alcança o Legacy.

| | Legacy 22h32 | Zephyr 22h32 | Legacy 0h06 | Zephyr 0h07 |
| --- | ---: | ---: | ---: | ---: |
| Intervalo médio (ms) | 34,7 | 22,4 | 22,1 | 22,2 |
| Fila→tela p50 (ms) | 91,1 | 62,0 | 59,0 | 63,5 |
| Fila→tela p95 (ms) | 125,0 | 92,6 | 81,3 | 89,5 |
| Fila→tela p99 (ms) | 156,9 | 97,3 | 109,2 | 93,4 |
| Envio→recibo p50 (ms) | 33,0 | 48 | 16,5 | 46 |

[Dados das 22h32](rolagem-192-fase-ruim.jsonl) · [dados da 0h06](rolagem-192-fase-boa.jsonl)

No primeiro horário o quadro único espera dois pulsos, e a fila curta ganha com folga. No segundo ele pega o primeiro pulso, o Legacy chega à mesma cadência e o Zephyr fica 4,5 ms pior na mediana e 8 ms no p95.

**Medido.** O recibo, módulo 1/60 s, ficou perto de 0 das 20h16 às 22h35. Às 23h54, depois de um intervalo com um jogo em tela, estava em 13 ms, e até 0h10 variou entre 11,6 e 14,4 ms ([fases](fase-do-monitor.tsv)). O Legacy passou de dois pulsos para um às 0h04, com o recibo por volta de 12 ms. Não se sabe o que mudou a fase entre 22h35 e 23h54.

**Leitura do código.** O VSync do Android é uma grade fixa de 60 Hz sobre o relógio monotônico (`vsync.rs`, `Cadence`). Nada a liga ao pulso real do monitor.

**Hipótese.** A fase entre os dois decide se o quadro pega o próximo pulso. Falta a prova direta, que é deslocar a grade de propósito e varrer a fase. Este é o lote 2.

## Imagem

Calculadora 7 de 7 capturas idênticas. Notes 6 de 8 idênticas. As duas do diálogo diferem em 67 e 100 pixels, em colunas de um pixel nos campos de texto, onde ficam os cursores que piscam. A janela que não volta a crescer falha igual nos dois motores ([AET-197](../../197-janela-que-cresce.md)).

## Memória parada

Notes, seis rodadas por motor ([dados](repouso-192.jsonl)).

| Mediana | Legacy | Zephyr |
| --- | ---: | ---: |
| Sessão (MB) | 312,9 | 322,8 |
| Provedor (MB) | 83,6 | 83,6 |
| Janela (MB) | 71,3 | 72,9 |
| CPU do provedor (ms) | 368,5 | 95,5 |
| Recibo (ms) | 15,7 | 31,7 |

A sessão do Legacy variou de 297,3 a 322,2 MB nesta série. O recibo do Zephyr perde um pulso nesta fase. Na `191`, em outro horário, os dois estavam em 23 a 25 ms.

A série da Calculadora parou na quarta rodada, porque a tela do Mac bloqueou e a janela nunca apareceu. Sobraram uma rodada Legacy e duas Zephyr, insuficientes para comparar.

## Rodadas descartadas

`run-20261225-235359` a `235701`, com um jogo em primeiro plano. O Legacy caiu para 133 ms, e as três rodadas do Zephyr com dados fecharam antes do fim: em duas o log mostra o toque perdido durante a saída do menu anterior, e o "voltar" seguinte fechou o app. Com a máquina livre, oito de oito terminaram.
