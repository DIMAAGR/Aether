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

**Não verificado.** Atraso do toque até a tela em um app Flutter, menu ou diálogo sobre a camada, memória, suíte completa, M00 e aparelho físico.

Séries: `run-20261226-141202.v9Ty1zpd` a `run-20261226-142231.WTcpGLeR`.
