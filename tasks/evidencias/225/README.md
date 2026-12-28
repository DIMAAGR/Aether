# Evidências da AET-225 · Zephyr 0.1

## Primeira passada, em 26/12/2026

Laboratório, build com `zephyr-core` e `counter-audit` sobre a `0.23.39+197` ainda sem número. Roteiro: abrir, esperar 4 s, encolher para 600×1000, crescer para 600×1200, fotografar e fechar. As duas fotos de cada app são comparadas entre Legacy e Zephyr. Nenhuma falha fatal nos logs das 18 sessões.

| App | Fotos | Tamanho | Legacy | Zephyr |
| --- | --- | --- | --- | --- |
| Calculadora | iguais | ok | `run-20261226-213425.kyXheqlY` | `-213436.Oq64Ls5i` |
| Notes | iguais | ok | `-213447.ifHTiiA6` | `-213459.pBUIAWhU` |
| Clock | só a hora muda | ok | `-213512.i4DjIcqu` | `-213529.iGeUrt5K` |
| VLC, boas-vindas | iguais | ok | `-213801.ucwYmqOo` | `-213815.IPBt52Qe` |
| Flutter McSweepy | iguais | ok | `-213828.9A2CsET0` | `-213839.iNNvqnRn` |
| Render Probe | iguais | ok | `-213852.YtlESNFo` | `-213903.EeDUFkT1` |
| Gallery, com diálogo | iguais | não testado | `-213540.5eIfU1qS` | `-213610.u4PvjuQP` |
| Material Files, com diálogo | iguais | não testado | `-213638.W2jfNVX0` | `-213707.9E2OGYpP` |
| Uptodown, até os termos | iguais | ok, na tela de abertura | `-214527.q9ZF8BvA` | `-214556.yfkX1cfu` |

- Com um diálogo aberto o Core não troca o tamanho, de propósito. Falta repetir depois de responder ao diálogo.
- O Uptodown só passa da abertura com o acesso a todos os arquivos, liberado no laboratório pela CLI. Sem ele fica no fundo azul nos dois motores e também na versão anterior (`-214421.3Uc4vpKs`). Os termos não foram aceitos, então as telas seguintes não foram vistas.
- O Render Probe passou pela memória da CPU também no Zephyr (8 quadros). Falta explicar.

## Segunda passada, em 28/12/2026

Build `0.23.70+228` com `counter-audit`, laboratório, zoom 100, ordem alternada entre os motores. Roteiro: abrir, esperar 7 s, foto, janela 900×1200, foto, rolar, foto e voltar a 600×1334. 30 sessões de 15 apps, nenhuma falha fatal nos logs. Todos os quadros do Zephyr foram compartilhados, menos 2 em cada app Flutter.

| Apps | As três fotos |
| --- | --- |
| Fossify Calculator, Calculator++, McSweepy, Saber, VLC, Wikipedia, AnkiDroid, Thunderbird, Material Files, Markor | iguais, byte a byte |
| Fossify Notes | 34 pixels: o cursor piscando |
| Fossify Clock | só a hora |
| AntennaPod | episódio sorteado pelo app |
| NewPipe | número de espectadores |
| F-Droid | iguais paradas. Depois de rolar, a lista parou em outra posição |

- Markor e Calculator++ esgotaram o tempo de um redimensionamento, uma vez cada, no **Legacy**. Duas repetições de cada passaram. A causa não foi provada, porque a rotação apagou as sessões. As fotos do Markor e do Calculator++ usadas na comparação são as da repetição.
- Os 15 apps também abriram em 16:9, zoom 150 e Zephyr, com duas mudanças de tamanho, sem falha fatal. Na Gallery havia um diálogo, e o tamanho só entrou depois de fechá-lo.

**Consumo**, 5 sessões por motor em ordem alternada, 14 s depois do pedido de abertura. Memória é o `footprint` dos 8 processos da sessão. Processador é o tempo acumulado deles.

| App | Medida | Legacy, mediana (faixa) | Zephyr, mediana (faixa) |
| --- | --- | --- | --- |
| Notes | Memória, MB | 259 (256 a 261) | 262 (191 a 266) |
| Notes | Processador, s | 3,02 (2,46 a 3,24) | 2,76 (2,51 a 2,91) |
| Wikipedia | Memória, MB | 242 (235 a 301) | 325 (237 a 370) |
| Wikipedia | Processador, s | 5,18 (5,11 a 5,22) | 5,17 (5,04 a 5,44) |

A memória da Wikipedia varia muito nos dois motores, e uma leitura por sessão não separa o motor da coleta de lixo e das imagens. O critério de memória continua aberto. Uma primeira série foi descartada: somava também a linha de total.

## Não verificado

Toque, digitação, menus, tela cheia, atraso do toque, memória da Wikipedia em repouso e os outros apps do M07.

## Memória por processo em 28/12/2026

A mediana maior da Wikipedia no Zephyr, na tabela acima, não era do motor. Medida nova, por processo e por categoria do `footprint`, em pares alternados, build de laboratório 0.23.70+228.

| Prova | Legacy, MB | Zephyr, MB |
| --- | --- | --- |
| App parado, 4 sessões por motor | 212 a 227 | 217 a 229 |
| Com rolagem, 4 sessões por motor, aos 27 s | 230, 311, 230, 229 | 228, 232, 232, 233 |

Picos de 70 a 120 MB por amostra aparecem nos **dois** motores, em momentos variados. Nos picos decompostos, no app e na janela, quase tudo está em `Owned physical footprint (unmapped) (graphics)`: 34 MB no app e 40 a 76 MB no processo da janela. É memória gráfica que o sistema atribui ao processo sem estar mapeada nele, e some na amostra seguinte. Uma amostra de 381 MB teve outra causa: uma segunda sessão completa, por alguns segundos.

Não provado: qual operação cria essa memória, e o que abriu a segunda sessão.
