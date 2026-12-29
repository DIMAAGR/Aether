# AET-250 · dois ciclos do mesmo slot e fim de gesto recusado

Base be2f97b1. Cobre a lacuna F3 da AET-250. O piloto `tests/reconstrucao/presentation_cycles.py` monta os fontes reais de `surface_flinger/presentation` e `input_dispatcher` sobre dublês de Binder, Metal e IOSurface (`display_mount.py`). Cada caso compila com rustc 2024, sem cargo.

## Contrato demonstrado

O mesmo slot aparece em duas gerações. A confirmação do primeiro ciclo é atrasada enquanto ocorrem resize, Close, keyUp e perda de foco, e um recibo antigo é injetado depois. As duas identidades `(token, slot, generation)` são conferidas. A imagem mantida em `Queue::shown` conserva o slot até a oferta seguinte ou a retirada. O processo da janela tem retenção própria, fora deste piloto. Cada evento terminal admitido chega uma vez, ao receptor certo.

## Defeitos encontrados

1. **Fim sem começo.** Com dois diálogos empilhados, o canal B recebia MOVE e UP de um gesto cujo DOWN foi entregue a A. `Connection::publish_local` descarta agora MOVE, UP e CANCEL quando o canal não tem gesto ativo, como `InputState::trackMotion` do r1.
2. **Fim recusado que fica preso.** Quando a composição recusava um UP ou keyUp, `gesture`, `captured` ou a tecla continuavam marcados. O primeiro toque no diálogo seguinte se perdia (só o UP chegava), e `can_resize` e `can_switch` ficavam falsos. `Queue::forget_end` limpa esse estado nas três recusas de `present_next`. Só vale para teclas locais: a ordem do fio do despachante remoto não muda.

Alternativas rejeitadas: entregar o fim mesmo sem foco (quebra a autorização) e limpar o gesto na troca de diálogo (perde o fim ainda admissível).

## Recibos de 29/12/2026

Prefixo `run-20261229-` em `~/.local/share/aether-context-tools/logs/`. Classe `tests.reconstrucao.presentation_cycles.PresentationCycles`.

| Caso | Método | Antes | Green | Refactor |
|---|---|---|---|---|
| R250-CYC1 | test_generations | caracterização, sem Red | 102111.xh9BobMu | 150603.iv05yj2k |
| R250-CYC2 | test_close | caracterização, sem Red | 102117.Ch2FDgpb | 150604.t1AOcfYr |
| R250-CYC3 | test_terminal | controle, 0 desde o início em 101453.vru394Xg | 102121.nlJd910A | 150606.MBgQqyDn |
| R250-CYC4 | test_stacked | 101652.d7Q1pwse, 1 | 101705.QAsUhNm4 | 150607.hbrpqNdP |
| R250-CYC5 | test_refused | 101654.QAaCeLov, 1 | 101710.unmOypos | 150608.G4LWpQtV |

## Limites e reversão

Não cobre IOSurface nem Metal reais, janela do macOS ou convidado Android. `focus(false)` cancela só o movimento: o AOSP também sintetiza keyUp cancelado, e isso seria comportamento novo. No despachante remoto, um fim de tecla recusado ainda deixa a tecla marcada. Reverter `forget_end` ou a condição `continues` restaura cada defeito de forma independente.
