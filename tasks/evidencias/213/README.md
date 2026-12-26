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
