# AET-214 · Evidências da Z06, lotes 1 a 3 (`0.23.34+192`, `0.23.35+193` e `0.23.38+196`)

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

**Hipótese, refutada em 26/12.** A fase entre os dois decidiria se o quadro pega o próximo pulso. A [varredura](#varredura-da-grade-do-vsync) mostra que não.

## Varredura da grade do VSync

Rolagem do Notes na `192`, com a grade do Android deslocada de 0 a 14 ms em passos de 2 ms, ida e volta, 16 rodadas por motor, todas completas ([dados](varredura-192.jsonl), `run-20261226-033222` a `034201`). O deslocamento só existe numa build de laboratório e não entrou no código ([patch](deslocamento-do-vsync.patch)).

| Mediana das rodadas (mínimo a máximo) | Legacy | Zephyr |
| --- | ---: | ---: |
| Envio→recibo (ms) | 16,5 (16,5 a 16,5) | 49,8 (43,4 a 55,7) |
| Intervalo médio (ms) | 21,9 (21,1 a 23,2) | 21,9 (20,0 a 22,6) |
| Fila→tela p50 (ms) | 59,1 (58,9 a 59,3) | 70,0 (58,2 a 72,4) |
| Fila→tela p95 (ms) | 80,0 (71,3 a 104,4) | 89,9 (88,9 a 93,8) |

1. **A hipótese caiu.** Em nenhum deslocamento a mediana do Legacy saiu de um pulso. Ligar a grade ao monitor não resolveria a espera de dois pulsos. A causa dela continua desconhecida. O estado de dois pulsos não apareceu durante a varredura.
2. **Com a tela em um pulso, a fila curta só custa.** O ritmo é o mesmo, cada quadro chega 11 ms depois, e 678 dos 6.532 recibos (10%) saem no mesmo pulso de outro, contra 4 de 6.457 no Legacy.

**Consequência.** A `0.23.35+193` só adianta quadros enquanto a tela está lenta ([medições](#quadros-adiantados-só-com-a-tela-lenta-02335193)).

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

## Quadros adiantados só com a tela lenta (`0.23.35+193`)

26/12, das 7h25 às 8h16, tela interna, bateria, pressão `Normal`, ordem ABBA. A medida é o tempo entre envio e recibo dos quadros enviados sozinhos. Acima de 25 ms o quadro conta como lento.

**A regra mudou três vezes por causa das medições.**

| Regra | Resultado |
| --- | --- |
| 6 de 8 lentos, reavalia a cada 120 quadros ([dados](rolagem-193-primeira-regra.jsonl) com 40) | Liga em sequências lentas curtas |
| 6 de 8, volta depois de 2 lentos ([dados](rolagem-193-regra-descartada.jsonl)) | Descartada. Duas de quatro rolagens passaram quase todas com a fila ligada, em 80 e 87 ms da fila à tela, contra 59 ms do Legacy |
| **26 de 32, reavalia do zero a cada 120** | Entregue |

No Legacy, com a tela normal, os trechos lentos quase sempre acabam em cerca de 20 quadros. Com a fila ligada duraram de 120 a 230. A fila prolonga a lentidão, por isso só entra quando ela não passa sozinha. Aplicada às rodadas gravadas do Legacy, a regra entregue liga em 2 de 44 rodadas normais e em 4 de 4 das 22h32. A primeira ligava em 35 de 44. Isso é simulação.

**Regra entregue** ([rolagem](rolagem-193.jsonl), [menu](menu-193.jsonl), `run-20261226-080720` a `081457`):

| | Legacy | Zephyr |
| --- | ---: | ---: |
| Rolagem do Notes, 3 rodadas, fila→tela p50 / p95 / p99 (ms) | 59,1 / 79,2 / 135,5 | 44,3 / 88,0 / 95,1 |
| Rolagem, intervalo médio (ms) | 21,8 | 22,7 |
| Menu da Calculadora, 4 rodadas, fila→tela p50 / p95 / p99 (ms) | 59,9 / 178,0 / 189,0 | 62,4 / 145,7 / 192,0 |
| Menu, intervalo médio (ms) | 28,6 | 32,0 |

O menu pegou trechos lentos de tamanho diferente em cada motor, e a comparação direta fica fraca. O ritmo do Zephyr ficou pior ali.

**Primeiro quadro do menu**, nas três séries da `193` juntas, com regras diferentes:

| Tela | Legacy p50 | Zephyr p50 |
| --- | ---: | ---: |
| Normal (n=71 e 67) | 33,0 ms | 34,2 ms |
| Lenta (n=25 e 29) | 58,9 ms | 82,2 ms |

Com a tela lenta há quase sempre dois quadros do fundo à frente do menu no Zephyr, e um no Legacy.

**O que a fila faz no estado lento.** Na `run-20261226-073720` os quadros sozinhos saíam a cada 46 ms e os adiantados a cada 24 ms. No menu da `073838`, 51 e 21 ms. O Legacy em trecho parecido (`073853`) ficou em 44 ms. São três trechos, não uma série.

**Memória parada da Calculadora** ([dados](repouso-193.jsonl), 6 por motor, build com a primeira regra, 6 de 8 e 40 quadros):

| Mediana | Legacy | Zephyr |
| --- | ---: | ---: |
| Sessão (MB) | 240,8 | 239,2 |
| Provedor (MB) | 35,9 | 32,7 |
| Janela (MB) | 35,2 | 36,7 |
| CPU do provedor (ms) | 33,0 | 17,5 |

**Fechar e redimensionar** durante a rolagem, 3 de 3 cada no Zephyr. **Imagens** não foram comparadas de novo. O desenho não mudou desde a `192`.

**Rodadas fora da conta.** Na `080912` (Zephyr, saída 3) a tela apagou no meio, às 08:09:17, e a sessão foi encerrada. A `080944` (Legacy) rodou com a tela apagada. As duas estão no arquivo de dados.

**Em aberto.** O que faz a tela entrar no estado lento.

## Um ou dois quadros adiantados

Build de laboratório da `193` com a fila sempre ligada e a profundidade fixa ([patch](profundidade-da-fila.patch), [rodadas](profundidade-193.txt)), 26/12, das 8h19 às 8h27, quatro rodadas por valor, só Zephyr.

| | Um | Dois |
| --- | ---: | ---: |
| Rolagem do Notes, intervalo médio (ms) | 24,7 | 21,5 |
| Rolagem, fila→tela p50 / p95 (ms) | 87,7 / 92,1 | 64,6 / 89,5 |
| Menu da Calculadora, primeiro quadro p50 / p95 (ms, n=32) | 57,4 / 89,7 | 57,4 / 78,6 |

Um só não solta o menu antes e piora a rolagem. Continuam dois. Em duas rodadas havia um navegador em primeiro plano, uma de cada valor.

## Do fim do desenho à tela (`0.23.38+196`)

Medido em 26/12/2026, das 16h20 às 18h17, M3 com 8 GB, tela interna a 60 Hz, com o Mac em uso.

### Fora do Aether

Janela mínima, sem Android ([`present_latency.swift`](../../../tests/differential/host/present_latency.swift)). Do envio à tela, em ms.

| Situação | Resultado (`run-20261226-163024.AlS74cxk`, 3 rodadas) |
| --- | --- |
| Quadros contínuos, 3 drawables | 32,8 em todas as formas de apresentar, ou dois pulsos |
| Quadros contínuos, 2 drawables | 5,8 a 7,2, com horários uns 7 ms fora do pulso e intervalo p95 de 19 a 35 |
| Toque com `displaySyncEnabled` | 20,5 a 28,3 |
| Toque com `CAMetalDisplayLink` | Até 57,9 |

- **Quase todo o tempo é da fila do macOS.** A janela mínima mostra os mesmos dois pulsos sem nada do Aether.
- **Dois drawables não foram adotados.** Os horários fora do pulso não provam que a imagem apareceu antes, e o ritmo ficou pior.

**Aquecer a janela no toque só ajuda depois de repouso longo.** Aquecer é mostrar de novo a imagem atual, para o macOS não descartar a próxima. Mediana do toque, duas rodadas:

| Repouso | Sem aquecer | Aquecendo | Série |
| ---: | ---: | ---: | --- |
| 150 ms | 20,5 e 37,7 | 36,7 e 36,0 | `-164309.7ETZd4Er` |
| 430 ms | 19,2 e 27,1 | 29,3 e 28,4 | `-163540.71k0XcKO` |
| 1 s | 39,6 e 57,7 | 35,8 e 52,2 | `-163828.No6Ewosg` |
| 2 s | 79,0 e 70,4 | 52,5 e 50,8 | `-163638.h9LMgLcC` |
| 3 s | 95,6 e 74,8 | 45,6 e 52,1 | `-164026.FvdqrEG3` |

O Aether aquecia sempre que a janela parava por 0,1 s, então pagava um pulso à toa em toques próximos.

### O que mudou

A janela aprende o repouso a partir do qual o macOS descarta. Começa em 0,7 s, um palpite. Um descarte aproxima o limite pela metade, e um quadro aceito, por um oitavo, porque um descarte custa mais que um aquecimento sobrando. Pausas de até seis pulsos não ensinam nada.

### No Flutter

Tela parada, toques após 0,4 s e após 2 s, janela antiga contra a nova, ordem alternada, 4 sessões de cada. Mediana das sessões em ms ([dados](toque-196.jsonl), `run-20261226-180531.f1vYWuG0` a `-181617.gRHCTk2E`). Uma sessão de cada quatro da janela nova rodou em `Normal`, as outras em `Warning`.

| | Antiga | Nova |
| --- | ---: | ---: |
| Toque próximo até a tela | 57,2 (52,4 a 62,5) | 46,5 (36,0 a 56,9) |
| Do fim do desenho à tela, toque próximo | 40,0 (28,8 a 45,1) | 32,5 (14,2 a 45,3) |
| Toque próximo, p95 dos toques juntos | 69,8 | 66,6 |
| Toque após 2 s até a tela | 92,7 (87,1 a 99,1) | 90,0 (76,9 a 90,3) |

**Leitura.** O toque próximo tende a melhorar cerca de 10 ms, mas as sessões se sobrepõem e são só quatro. Depois de 2 s não há diferença demonstrada. A regra anterior desta entrega, com o limite subindo pela metade, apontou na mesma direção em toque próximo ([dados](toque-196-regra-anterior.jsonl), 57,5 contra 47,3) e ficou 4 ms acima após 2 s.

### Falhas no caminho

- **Primeira versão da regra, reprovada.** Descartes no meio de animações derrubaram o limite de 700 para 19 ms (`run-20261226-171549.26HtL7kq`). Daí o piso de seis pulsos.
- **Segunda versão, trocada.** Um único quadro aceito após 2 s levava o limite a 1,8 s. Daí a subida lenta.
- **Duas séries sem valor para esta pergunta.** O roteiro tocava durante as cenas animadas, e não na tela parada (`-172844.G713kdDB` a `-173731.leP26ntG`).
- **Uma sessão encerrada com código 137**, sem saída nenhuma (`-174249.yvln2czb`, janela antiga). A causa não foi achada, e ela fica fora da conta.

### Não verificado

- Tela externa, ProMotion, outro Mac e outra versão do macOS.
- Toque após 2 s: o tempo até a tela segue perto de 90 ms, com cerca de 50 depois do desenho.
- `window_checks` passa nos três modos (`-175900.kw1TgBrK`, `-175901.QN6fSHb6` e `-175901.7nppwIwk`). Não houve defeitos de propósito na regra da janela, nem suíte completa ou M00.
