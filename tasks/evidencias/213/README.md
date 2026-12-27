# Evidências da AET-213

## Camada do Flutter direto da GPU, em 26/12/2026

O Flutter desenha em uma `SurfaceView`, abaixo da janela do app. Essa camada sempre passava pela memória, mesmo no Zephyr, por dois motivos:

1. O Flutter pede uma superfície com 4 amostras por pixel. O provedor recusava a imagem compartilhada nesse caso.
2. O SurfaceFlinger copiava toda camada de app para a memória na chegada, mesmo quando ela sozinha cobria a tela.

**Mudança.** O app continua na superfície de 4 amostras da ANGLE, e a GPU junta as amostras na IOSurface na troca. O SurfaceFlinger mostra essa imagem direto quando só ela é vista. Se algo precisa ser misturado, ela é lida uma vez, como antes.

### Linha de base, antes da mudança

App animado [`flutter-scenes`](../../../tests/fixtures/flutter-scenes/lib/main.dart), 5 rodadas por motor, alternadas, pressão de memória `Warning`, sem falha fatal.

| | Legacy | Zephyr |
| --- | ---: | ---: |
| Quadros por rodada | 1182 a 1821, mediana 1293 | 784 a 1739, mediana 1485 |
| Envio até a tela, mediana de cada rodada | 14,8 a 31,1 ms | 14,8 a 46,4 ms |
| Quadros pela GPU até a janela | 0 | 0 |

A variação vem da tela do Mac, que responde em uma, duas ou três atualizações e muda sozinha. Com um quadro por vez, essa demora vira o ritmo do app. O Dart leva de 0,2 a 1 ms por quadro, e 4 ms com 10.000 retângulos, cena que custa 75 ms de GPU nos dois motores.

### Antes e depois, só o compositor

5 pares alternados no Zephyr, pressão `Normal`. Os dois binários usaram o provedor novo, então a tabela isola o SurfaceFlinger.

| | Antes | Depois |
| --- | ---: | ---: |
| Quadros pela GPU / pela memória | 0 / todos | todos / 0 |
| Preparo na janela, mediana | 0,60 ms | 0,47 ms |
| Preparo na janela, p95 | 0,81 ms | 0,65 ms |
| Envio até a tela, mediana | 29,8 ms | 29,8 ms |
| Envio até a tela, p95 | 33,0 ms | 42,7 ms |
| Intervalo entre quadros, mediana | 33,3 ms | 33,3 ms |
| Quadros por rodada, mediana | 1117 | 1102 |

**Conclusão.** As cópias acabaram, mas o app não ficou mais fluido. A tela estava no estado lento, e um quadro por vez limita a 30 por segundo. O p95 até a tela piorou e a causa não foi isolada. O próximo passo é permitir mais de um quadro a caminho com camadas de app.

Antes: `run-20261226-115451.aXT12vVl`, `-115820.Otsx8xoH`, `-115930.IQVrGPtI` e mais duas. Depois: `run-20261226-115601.Dbru0saA`, `-115711.e1v6zCUi`, `-120039.2Q3BDEC3` e mais duas.

### Defeitos encontrados no caminho

| Defeito | Desde quando | Prova |
| --- | --- | --- |
| Fechar o app durante a animação esperava até o tempo limite e saía com código 3 | Já existia | 0 de 7 saídas limpas antes, 5 de 5 depois |
| A ANGLE perdia o primeiro quadro de toda superfície de 4 amostras que não começasse limpando a tela inteira | Já existia | O contrato `shared_frames` com 4 amostras falha sem a correção |
| A devolução do buffer saía depois da conclusão do quadro seguinte, e o Android avisava `Faking releaseBufferCallback` | Criado por esta mudança e corrigido antes do commit | 630 avisos em uma rodada, 0 depois. O teste unitário fixa a ordem |

**Causa do fechamento.** A janela que fecha parava de consumir a camada do app. A thread de desenho do Flutter esperava um buffer, e a pausa do app esperava por ela.

### Conferido

- Contrato `shared_frames` com 0 e 4 amostras, em OpenGL ES 1, 2 e 3: `run-20261226-114354.XFbS3tu5`. Contrato `stream`: `run-20261226-122037.DSanVfFC`.
- `android::display`, 217 testes em série: `run-20261226-120637.QEBBgZKu`.
- Três capturas do app em cada motor, com texto, desfoque, cartões e retângulos certos. As cenas são animadas, então a comparação foi visual.

### Não verificado

- Graphics Lab nesta etapa. Foi conferido na [etapa seguinte](#vários-quadros-a-caminho-02336194).
- Menu ou diálogo sobre a camada do Flutter na tela. A mistura só tem teste unitário.
- Memória, suíte completa, M00 e aparelho físico.

## Vários quadros a caminho, `0.23.36+194`

Com uma camada de app, só um quadro seguia para a tela por vez. Agora valem as regras da [AET-214](../../214-zephyr-frame-scheduler.md): até dois quadros adiantados, só quando a tela está lenta. Cada imagem guarda os próprios avisos e devoluções, entregues quando ela aparece.

5 pares alternados no app `flutter-scenes`, Zephyr, pressão `Warning`, 0 falhas fatais e 0 devoluções fora de ordem. Mediana das rodadas, com a menor e a maior:

| | Antes | Depois |
| --- | ---: | ---: |
| Quadros por rodada | 1201 (782 a 1720) | 1486 (1310 a 1984) |
| Intervalo entre quadros, mediana | 25,4 ms (16,7 a 50,0) | 16,7 ms (16,7 em todas) |
| Intervalo entre quadros, p95 | 50,0 ms | 50,0 ms |
| Chegada até a tela, mediana | 20,2 ms (13,9 a 46,6) | 34,0 ms (14,3 a 46,7) |
| Chegada até a tela, p95 | 47,7 ms | 58,1 ms |
| Chegada até a tela, p99 | 48,3 ms | 78,9 ms |

**Leitura.** O app mantém 60 quadros por segundo na mediana mesmo com a tela lenta, onde antes caía para 20 a 30. Em troca, parte dos quadros espera na fila e chega mais tarde. É a mesma troca já aceita para janelas na AET-214. O estado da tela muda sozinho entre as rodadas, então a diferença exata em quadros não é confiável. O tempo é da chegada ao SurfaceFlinger até a tela e não inclui o toque.

Medir só do envio até a tela esconderia o atraso, porque a espera na fila aparece no preparo, que chegou a 27 ms em duas rodadas.

**Conferido.**

- 218 testes de `android::display` (`run-20261226-142905.FJmFOos3`). 10 de 10 defeitos inseridos pegos.
- Fechar o app durante a animação: 5 de 5 saídas limpas (`run-20261226-142400.ND0esWHt` a `-142538.Si16LDdg`).
- Graphics Lab: 50 certos e 1 não suportado (Vulkan) no Legacy (`run-20261226-142611.dBq3FHCB`) e no Zephyr (`run-20261226-142709.MEv0zJ3j`).
- Flutter McSweepy: a tela inicial é idêntica nos dois motores, e o tabuleiro responde a dois toques em cada um (`run-20261226-142838.i7P8Y2rr`, `run-20261226-142849.ig3DWUwA`).

**Não verificado.** Menu ou diálogo sobre a camada, memória, suíte completa, M00 e aparelho físico.

Séries: `run-20261226-141202.v9Ty1zpd` a `run-20261226-142231.WTcpGLeR`.

### Toque até a tela no Flutter

O app `flutter-scenes` troca a cor de uma marca a cada toque e informa em qual quadro ela saiu. A conta vai do evento de toque, com o horário que o app recebeu, até o quadro aparecer. 5 pares alternados, 120 toques por rodada (84 com animação e 36 com a tela parada), Zephyr, 0 falhas fatais.

Mediana das rodadas, com a menor e a maior:

| | Sem quadros adiantados | Com quadros adiantados |
| --- | ---: | ---: |
| Com animação, p50 | 58,1 ms (54,2 a 98,0) | 54,6 ms (53,7 a 72,7) |
| Com animação, p95 | 215,0 ms (192,1 a 228,5) | 191,9 ms (179,5 a 224,1) |
| Tela parada, p50 | 53,2 ms (48,4 a 57,7) | 53,8 ms (49,4 a 57,2) |
| Tela parada, p95 | 63,7 ms (61,2 a 86,1) | 74,8 ms (65,1 a 81,6) |
| Toques sem quadro associado | 6 de 600 | 0 de 600 |

**Leitura.** Adiantar quadros não piorou o toque durante a animação. As faixas das rodadas se sobrepõem, então também não há ganho provado. Com a tela parada, a mediana é a mesma e o p95 ficou 11 ms maior, com faixas que também se sobrepõem. Esse aumento não está descartado. A regra fica como está.

**Onde o tempo vai com a tela parada:** cerca de 14 ms até o Dart montar o quadro, 6 ms desenhando e 35 ms do fim do desenho até a tela. O último trecho é o maior e é o próximo a investigar.

O horário não inclui o caminho do macOS até o evento Android. A meta de latência interna abaixo de 16 ms não foi atingida.

Séries: `run-20261226-151000.EF3i8sCp` a `run-20261226-152114.F28rVlvb`.

## Camadas misturadas na GPU, `0.23.37+195`, feature `zephyr-core`

**Hipótese.** Quando há algo sobre a camada do app, como um diálogo, a CPU copia as duas imagens e mistura pixel a pixel. Misturar na GPU reduz o uso do processador sem mudar a imagem.

**Implementação.** `app_layers/mixer.rs` usa o [núcleo Metal](../221/README.md) e desenha em uma IOSurface do Aether. A janela já a conhece, e nenhum buffer Android consegue citá-la. O quadro da janela também deixou de ser copiado para a memória antes da mistura. A cópia agora acontece só quando alguém lê esses pixels. Quando a janela é escondida, a imagem é copiada antes de o buffer voltar ao app.

A build padrão continua misturando na CPU.

### Medidas

Mistura isolada, 1080×2400, janela, cor translúcida e camada, build release, 3 rodadas alternadas de 64 quadros (`run-20261226-153429.iMSbH0XH`):

| | CPU | GPU |
| --- | ---: | ---: |
| Por quadro, p50 | 7,9 a 8,1 ms | 0,58 a 0,65 ms |
| Por quadro, p95 | 8,3 a 8,5 ms | 0,99 a 1,02 ms |
| Primeiro quadro do processo | 18,1 ms | 103,9 ms |
| Primeiro quadro das rodadas seguintes | 12 ms | 7 ms |

No Aether, cena `glesunder.rects.100` do Graphics Lab, com um painel vermelho translúcido sobre a camada. Janela de 600×1334, pressão `Normal`, 6 pares alternados, 0 falhas fatais. Mediana das rodadas, com a menor e a maior:

| | CPU | GPU |
| --- | ---: | ---: |
| Processador do Core | 14,4% (14,0 a 14,5) | 5,5% (5,3 a 5,7) |
| Memória do Core | 14 MB (14 a 17) | 63 MB (63 a 64) |
| Intervalo entre quadros, p50 e p95 | 16,7 ms | 16,7 ms |
| Chegada até a tela, p50 | 14,4 ms (13,6 a 14,4) | 14,9 ms (14,3 a 15,3) |
| Chegada até a tela, p99 | 22,9 ms (14,6 a 45,0) | 31,8 ms (15,4 a 45,4) |
| Quadros vindos da GPU | 0 ou 1 | todos |

Séries: `run-20261226-155321.BrkZagXm` a `run-20261226-155814.IxQmmw7b`.

**Leitura.** O processador do Core cai 62%. Os quadros por segundo não mudam, porque nesse tamanho a CPU já dava conta. A espera até a tela subiu cerca de 0,5 ms na mediana. O p99 varia demais nos dois lados para uma conclusão.

**Por que segue desligada.** São 49 MB a mais, e 42 MB aparecem como memória gráfica reservada, sem mapa no processo. A causa não foi isolada. O primeiro quadro também custa 104 ms, que travaria a abertura do primeiro diálogo.

### Conferido

- A imagem da GPU é igual à da CPU, com diferença de até 2 por canal, em oito casos: transparência, escala, recorte, posição fora da tela, camada sobre a janela e cor.
- Uma captura da tela com o painel sobre o degradê é idêntica nos dois binários.
- 219 testes de `android::display` na build padrão (`run-20261226-160321.qKa8MX9D`) e 329 com a feature, junto de `platforms::macos` (`run-20261226-160345.AeTb1aSd`). Os testes do misturador também passam com a validação do Metal ligada.
- 13 de 14 defeitos inseridos pegos. O outro, limpar com fundo transparente, não muda o resultado, porque a imagem é entregue como opaca.
- Graphics Lab com a feature: 62 certos e 1 não suportado (Vulkan) no Zephyr (`activity-3aac5bd9b9e45c18f2b676ecf2717adf`) e no Legacy (`activity-f0cc56117ef233ff9e902bc9a533eeb4`).
- Falha da GPU e camada só na memória voltam à mistura da CPU. A falha aparece no log.

### Defeito antigo corrigido: queda ao fechar durante a animação

Fechar um app OpenGL enquanto outra thread desenhava podia derrubar o processo com `SIGSEGV`. A janela libera os buffers ao fechar, inclusive o que está em uso. O Android avisa com `freeAllBuffers: 1 buffers were freed while being dequeued!`, e no registro examinado a falha veio 1 ms depois. O driver do convidado não segurava uma referência própria.

| | Fechamentos repetidos | Quedas |
| --- | ---: | ---: |
| `0.23.36+194` | 10 | 1 |
| Esta versão, antes da correção | 16 | 2 |
| Depois da correção | 24 | 0 |

Nos 24 finais o aviso do Android apareceu em 8, então a condição aconteceu e o processo seguiu. Séries: `run-20261226-154300.zM1gE23j` a `-154608.zqUFBzYX` (antes) e `-154811.TOwAQOFd` a `-155055.LFao1dr6` (depois).

### Não verificado

- Menu ou diálogo de um app real sobre a camada. O painel do laboratório está na mesma janela, não em outra.
- Janela grande, pressão `Warning`, erro da GPU no meio de um quadro.
- Suíte completa, M00 e aparelho físico.

## Custo da mistura na GPU

Medido em 26/12/2026 em um M3 com 8 GB, macOS 27, sem abrir janela. Instrumento: [`metal_cost.m`](../../../tests/differential/host/metal_cost.m). Séries de `run-20261226-164608.xXWQ9aIz` a `-164619.egVShVop`, e as variações em `run-20261226-181751.vHHO0Dhm` (3 rodadas). Os números valem para este Mac.

### De onde vêm os 49 MB

Footprint que cada passo acrescenta, com imagens de 600×1334. A coluna "gráfica" já está dentro do footprint, então não se soma.

| Alocação | Footprint | Parte gráfica | Dono | Quando volta |
| --- | ---: | ---: | --- | --- |
| **Primeiro quadro enviado** | 51,7 MB | 46,8 MB | Driver, uma vez por processo | Sozinha, após 2 s sem desenhar |
| Segundo e terceiro quadros | 7,5 e 2,4 MB | 2,8 e 2,3 MB | Driver, por quadro simultâneo | Igual |
| Biblioteca e pipelines | 9,4 MB | 0 | Processo | No fim do processo. Soltar os objetos devolve até 1 MB |
| Dispositivo e fila | 2,6 MB | 0,1 MB | Processo | No fim do processo |
| Duas imagens de resultado | 6,4 MB | 0 | Misturador | Ao soltar |
| Alocadores, tabelas, registros e evento | 0,2 MB | 0 | Misturador | Ao soltar |

As imagens de resultado só contam quando são desenhadas, por isso parte delas aparece na linha dos quadros. Na sessão do Aether, o Core mostrou 42 MB gráficos sem mapa no processo, 6,4 MB de IOSurface e 3,4 MB do acelerador, o que bate com a tabela.

A memória virtual cresce cerca de 324 MB, quase toda na abertura do dispositivo e da biblioteca. Ela não ocupa RAM e não deve ser lida como consumo.

**O que muda a reserva**

| Variação | Parte gráfica do primeiro quadro |
| --- | ---: |
| Imagem de 256×256 | 46,7 MB |
| Imagem de 4096×4096 | 48,8 MB |
| Metal clássico em vez do Metal 4 | 46,7 MB |
| Computação em vez de desenho, como a janela faz | 35,5 MB |
| Só codificar, sem enviar | 0,8 MB |
| Quadro vazio | 0 |
| Segunda fila no mesmo processo | 0 a 0,8 MB |

- **Repete por processo.** Não repete por fila, janela, superfície ou app dentro do mesmo processo.
- **Não é nossa.** Nenhum objeto do Aether a segura, e soltar todos devolve de 7 a 23 MB na hora. O resto sai com o repouso. O funcionamento interno do driver não foi investigado.
- **Animação contínua a mantém.** Enquanto há quadros, ela fica.

### Processos gráficos com 1, 2, 4 e 8 apps

Simulação fora do Aether, com cada processo desenhando a cada 16 ms. Footprint somado de todos os processos, mediana de 3 rodadas ([`metal_topology.py`](../../../tests/differential/host/metal_topology.py), `run-20261226-165916.26wC10Qo`).

| Apps | A. Provedor, Core e janela | B. Provedor e janela que mistura | D. Um processo para todos |
| ---: | ---: | ---: | ---: |
| 1 | 218 MB | 148 MB | 73 MB |
| 2 | 426 MB | 289 MB | 95 MB |
| 4 | 847 MB | 568 MB | 138 MB |
| 8 | 1.686 MB | 1.124 MB | 225 MB |

- A memória presa do sistema confirma a repetição: com 8 apps, cerca de 1.516, 1.090 e 175 MB.
- A variante A com 8 apps levou o Mac à pressão `Critical` na primeira rodada. A rodada parou ali, por isso B e D com 8 apps têm duas amostras.
- Só a parte gráfica entra na conta. Faltam ART, driver do app e AppKit. Todos usam o mesmo desenho simples, e não a ANGLE.
- D não tem prova de isolamento. É um limite inferior de memória, e não uma recomendação.

**Leitura.** Misturar no Core é o pior lugar: cria um processo a mais com GPU. A mistura deve ir para o processo da janela, junto da apresentação. O estudo segue na [AET-221](../../221-zephyr-nucleo-metal.md#topologia-dos-processos-gráficos).

### De que são feitos os 104 ms

Tempo por passo, mediana e máximo de 10 processos novos, em ms:

| Passo | Executável novo | Repetido | Texto do shader novo |
| --- | ---: | ---: | ---: |
| Abrir o dispositivo | 30,4 (43,6) | 29,1 (36,3) | 24,6 (30,0) |
| Compilar a biblioteca | 0,5 (84,7) | 0,5 (0,8) | 72,0 (75,6) |
| Pipelines | 2,3 (3,5) | 2,1 (2,5) | 2,3 (2,9) |
| Fila | 0,4 (0,5) | 0,4 (0,5) | 0,4 (0,5) |
| Primeiro quadro | 4,3 (8,8) | 3,8 (6,5) | 4,3 (7,2) |
| **Total de um processo** | **40,2 (138,6)** | **37,0 (44,5)** | **106,4 (109,9)** |

Script [`metal_first_frame.py`](../../../tests/differential/host/metal_first_frame.py), `run-20261226-181806.1r9PnPbo`. Uma série anterior de 6 processos, com o Mac mais ocupado, deu totais de 51, 42 e 116 ms, e um processo isolado levou 329 ms só na biblioteca.

O dispositivo e o shader fazem quase todo o tempo. Os 104 ms de antes combinam com um shader ainda fora do cache do macOS. Isso é uma dedução pelos tempos: a sessão antiga não registrou cada passo.

### Abertura sob demanda, repouso e volta, `0.23.38+196`

O misturador agora segue os estados do QGK. A regra fica em `src/subsystems/zephyr/compositor.rs`.

| Momento | O que acontece |
| --- | --- |
| Surge a segunda camada | A CPU mistura. Nada da GPU existe ainda |
| A CPU já gastou o que custa abrir | Outra thread abre o dispositivo e os pipelines. Nenhum quadro espera, e a CPU continua |
| Pronto | O próximo quadro usa a GPU |
| Sem quadros por 2,5 s, ou 1,5 s com pressão `Warning` | Fila e imagens são soltas. Dispositivo e pipelines ficam |
| Pressão `Critical` | A CPU assume no próximo quadro. Se não vier nenhum, vale o repouso |
| A GPU está mais lenta que a CPU | A CPU assume. Cada nova tentativa exige o dobro |

A abertura do app não muda, porque nada é preparado antes da necessidade. Um diálogo que aparece e fica parado não chega a abrir a GPU.

**Nada disso é constante do M3.** O custo de abrir, o de voltar e o tempo por quadro de cada caminho são medidos na sessão. Os valores iniciais, 45 e 10 ms, só valem até a primeira medida. O tempo de repouso vem da política que o QGK já tinha.

**Memória no Aether.** Core em `Warning`, uma sessão (`run-20261226-180446.2tr0YjXF`): 14 MB antes da mistura, 69 MB durante a animação e 16 MB depois que ela parou, com o app ainda aberto. 20 quadros saíram pela CPU durante a abertura.

**Sessão inteira.** Cena `glesunder.rects.100`, 600×1334, 6 pares alternados, 11 rodadas em `Warning` e 1 em `Normal`, sem falha fatal (`run-20261226-175912.XDE1OAX7` a `-180412.yro5xhPe`). Soma de todos os processos do Aether, mediana e extremos ([dados](sessao-196.jsonl)):

| | CPU mistura | GPU mistura |
| --- | ---: | ---: |
| Processador, um núcleo = 100% | 52,0% (30,4 a 55,9) | 40,5% (29,0 a 50,2) |
| Memória | 275 MB (271 a 281) | 327 MB (325 a 333) |
| Uso da GPU do Mac inteiro | 12% (12 a 15) | 17% (15 a 23) |
| Chegada até a tela, p50 | 14,1 ms (13,7 a 44,8) | 15,3 ms (14,7 a 46,7) |
| Intervalo entre quadros, p50 | 16,7 ms | 16,7 ms |

Por processo, o Core cai de 13,1% para 5,0% de processador e sobe de 14 para 69 MB. Janela, provedor e app ficam iguais. O Mac estava em uso, e nas duas variantes a tela caiu para 20 quadros por segundo na última rodada.

**Decisão: segue desligada.** O processador cai, mas 52 MB a mais em cada app com animação sobreposta não compensam em um Mac de 8 GB. A própria medição mostra a saída: misturar no processo da janela, que já paga a reserva.

### Política adaptativa

| Sinal | Uso | Situação |
| --- | --- | --- |
| Tempo real da mistura na CPU e na GPU | Escolhe o caminho | Implementado |
| Custo de abrir e de voltar neste Mac | Decide quando vale abrir | Implementado |
| Pressão de memória | Encurta o repouso, ou proíbe a GPU | Implementado |
| Falha da GPU | Volta à CPU até o fim da sessão, com aviso no log | Já existia |
| Imagem só na memória | Fica na CPU, sem cópia para a GPU | Já existia |
| Número e tamanho das camadas | Entra pelo tempo medido, e não por um limite | Implementado |
| Uso da GPU por outros apps | Não há medida confiável por processo sem privilégio | Aberto |

### Conferido

- Testes da regra: abre só depois de gastar o equivalente, poucos quadros de vez em quando não abrem, repouso, volta, pressão `Warning` e `Critical`, e GPU mais lenta.
- Teste de imagem: uma camada parada passa de CPU para GPU, para repouso e de volta, sempre com os mesmos pixels. Antes ela ficaria presa na CPU, porque a mistura descartava a versão da GPU.
- Uma imagem que a janela ainda pode estar por receber não é solta na suspensão imediata.
- 345 testes com `zephyr-core` (`run-20261226-181810.phrU9uBT`) e 234 na build padrão (`-181938.nuaLVpKv`), nos filtros de display, Zephyr e Metal. 8 de 8 defeitos postos de propósito foram reprovados (`-182030.5zuipxPK`).

### Não verificado

- Erro da GPU no meio de um quadro e pressão `Critical` em uma sessão real. A regra tem teste, a sessão não.
- Suíte completa, M00, janela grande e outro modelo de Mac.

## Mistura no processo da janela, `0.23.39+197`

O Core manda a cena, com até 8 camadas, e a janela mistura no passe que ela já fazia. Só com a feature `zephyr-core`, desligada por padrão.

### Imagem

| Cena | Tamanhos | Diferença entre CPU, Core e janela |
| --- | --- | --- |
| `gradient.5` sob painel translúcido | 600×1200, 600×1000, 600×800 | nenhum byte (`run-20261226-204350.3GQAotJG`, `-204400.MzljfugY`, `-204409.hoEjbhgu`) |
| `alpha.3` sob painel translúcido | os mesmos | nenhum byte (`-204420.AhAESLb9`, `-204430.WdgOKSQn`, `-204439.RDApNRD5`) |

A cena `rects` não serve para comparar fotos: a borda dos quadrados muda com o quadro.

### Consumo da sessão inteira

Graphics Lab, `glesunder.rects.100`, mesma build, seis rodadas de cada caminho em ordem alternada, pressão `Warning`. Mediana, com a menor e a maior. De `run-20261226-211726.WGIS2tKD` a `-212725.wa6ZUlCM`.

| Caminho | Memória | Processador | Intervalo p50 |
| --- | ---: | ---: | ---: |
| CPU | 275 MB (269 a 280) | 26,0% (16,9 a 37,2) | 41,7 ms |
| Core | 332 MB (326 a 336) | 24,0% (13,5 a 41,6) | 50,0 ms |
| Janela | 269 MB (266 a 278) | 25,4% (15,9 a 34,8) | 50,0 ms |

**Leitura.** A janela evita os cerca de 57 MB a mais da mistura no Core. A primeira série deu o mesmo: 272, 331 e 271 MB. **Não há ganho provado de processador ou ritmo.** As faixas se sobrepõem, e nos três caminhos a tela ficou bem abaixo dos 60 quadros por segundo de medições anteriores. A causa não foi achada. Havia outros programas abertos e uma busca em disco de um subagente durante parte da série.

### Defeito encontrado no caminho

Compilar o shader levou 338 ms na primeira vez, dentro da thread da janela. Agora o Core pede o preparo e continua misturando até a janela responder que está pronta.

### Conferido

- Encolher três vezes e fechar três vezes durante a animação, sem processo sobrando (`-203127.9HxnYSqH`, `-203033.Sb4uVyE4`, `-203041.UDdvCqjR`, `-203049.3G2FtZEn`).
- Shader contra uma conta independente, com a validação do Metal ligada: até 0,72 em 255 (`-190241.AXMkLk5J`).
- Pacotes cortados ou fora dos limites recusados pelo leitor, sem vazar descritor (`-190237.Kee7HLba`).
- Defeitos de propósito: 22 de 22 no leitor e no shader, 3 de 3 no Rust.

### Não verificado

- Diálogo de um app sobre a cena, vários apps ao mesmo tempo, erro da GPU no meio do quadro.
- Processador e ritmo a 60 quadros por segundo.
