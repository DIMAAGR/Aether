# AET-250 · trabalho repetido por turno e por quadro

Base be2f97b1. Contagens obtidas no piloto `tests/reconstrucao/presentation_turn.py`, com fontes reais e contadores. Não há alegação de latência.

| Operação | Antes | Depois | Onde |
|---|---|---|---|
| Alocações por turno ocioso, inclusive headless | 1 | 0 | `AppLayers::finish` |
| Projeções em 101 transações que nada movem, com a cena já projetada | 101 | 0 | `Scene::apply` |
| Percursos da cena para o adiantamento, em 100 turnos sem tela lenta | 100 | 0 | `present_next` |
| Buscas da camada do app por quadro em cache | 2 | 1 | `submit_window` |
| Escritas por oferta, depois do descritor | 2 | 1 | `offer` |
| Escritas por formato de janela | 3 | 1 | `shape` |

## Decisões

- `Scene.projected` guarda a configuração para a qual as janelas foram derivadas. Só há reuso quando a configuração é a mesma e toda colocação candidata é igual à atual. Inserção, liberação, coleta, revogação e retirada do produtor invalidam. Propriedade, âncoras e valores são validados antes do reuso, como antes.
- `plain` consulta primeiro o ritmo da fila. O ritmo só passa a lento com um quadro que não tem outro à frente, portanto o atalho não esconde um adiantamento em curso.
- `submit` separa `submit_window`. A rota de `apply_transaction` já procurou a camada na entrada, e `submit_window` repete a autorização de `may_draw`.
- Os bytes e a ordem no fio são os mesmos. O descritor continua na primeira escrita da oferta.

Mantidos com razão: a segunda `Queue::check` em `app_transaction` (a transação inteira é validada antes de alterar a cena), `readonly_shm` por quadro (segurança) e `encode_update` por listener (o id difere). `AppLayers::change` marca a mistura como suja mesmo sem mudança. Evitar isso exige que a cena informe se algo se moveu e não foi feito.

## Recibos de 29/12/2026

Prefixo `run-20261229-` em `~/.local/share/aether-context-tools/logs/`. Classe `tests.reconstrucao.presentation_turn.PresentationTurn`.

| Caso | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R250-TURN1 | test_headless | 101850.IFZcv1zO | 101939.KIgo07Oi | 150609.DTJ0awcG |
| R250-TURN2 | test_projection | 101959.ZLq8IBIq | 102002.Z58Pyh75 | 150610.lJR0pCA7 |
| R250-TURN3 | test_plain | 101853.s4ixOM0A | 101942.LpWH34g6 | 150611.UApDp1WF |
| R250-TURN4 | test_target | 101855.b6SbbFym | 101943.8POICkPN | 150612.NA4PMsmr |
| R250-TURN5 | test_writes | 101856.sbUclLAK | 101945.wLYQ5H4O | 150613.N5ndWUzD |

O Red de TURN2 foi obtido depois da implementação, com o reuso desligado temporariamente. A primeira tentativa, 101852.s8oQ0jQp, falhou por um PID errado no próprio teste e não conta como Red.

TURN1 é também o contador da rota headless: sem janela, nenhuma alocação por turno. Limites: dublês de Metal e Binder, sem janela real nem medida de tempo. Cada item pode ser revertido isoladamente.
