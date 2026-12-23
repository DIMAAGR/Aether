# AET-192 — Reabrir uma tela que já está na tarefa

**Marco:** M07 · **Estado:** Em andamento · **Depende de:** AET-172, AET-186 · **Destrava:** AET-154

## Problema

- Abrir uma Activity `singleTop`, `singleTask` ou com `CLEAR_TOP` que já está na pilha é recusado com `UnsupportedOperationException`. No Android ela recebe `onNewIntent`.
- `NEW_TASK | CLEAR_TASK`, o jeito comum de reiniciar o app depois de trocar tema ou idioma, também é recusado.
- Tocar numa notificação só traz a janela para a frente. O `PendingIntent` da Activity nunca é enviado, então o app não abre o alarme, a nota ou o evento.

## Comportamento de referência

`ActivityStarter` do Android 15 r1, reduzido à única tarefa da sessão, na ordem em que ele decide:

| Pedido | Resultado |
| --- | --- |
| `NEW_TASK` e `CLEAR_TASK` | Termina todas e abre uma nova |
| Classe na pilha, com `CLEAR_TOP` ou modo `singleTask` ou `singleInstance` | Termina as de cima e entrega `onNewIntent`. No modo padrão sem `SINGLE_TOP`, termina também a existente e abre outra |
| `NEW_TASK` com o mesmo Intent que abriu a tarefa | Só traz a tarefa para a frente |
| Classe no topo, com `SINGLE_TOP`, `REORDER_TO_FRONT` ou modo `singleTop` | `onNewIntent` nela. Quem pediu resultado recebe `RESULT_CANCELED` |
| Outro caso | Nova instância por cima |

`PendingIntent` de Activity ganha `NEW_TASK`, como todo pedido sem Activity de origem.

## Plano

| Parte | Onde |
| --- | --- |
| `NewIntentItem` com um `ReferrerIntent` | `activity/transaction.rs` |
| A decisão, tomada quando a transição anterior termina | `authority/handoff.rs` |
| Entrega antes do `onResume` de quem estava coberta, depois dos resultados | `authority/handoff.rs` |
| Envio do `PendingIntent` de Activity, pelo app e pelo toque na notificação | `authority/senders.rs` |

**Riscos.** Uma transição em andamento: a decisão espera a fila que já existe. **Reversão.** Voltar à recusa.

**Fora daqui.** `REORDER_TO_FRONT` com a tela no meio da pilha, `MULTIPLE_TASK`, `NEW_DOCUMENT` e tarefas separadas.

## Critérios de conclusão

- [x] Cada linha da tabela coberta por teste, com os controles de outra Activity e outro pacote.
- [ ] A mesma prova no Android de referência e no Aether, com a ordem dos callbacks igual.
- [ ] Tocar numa notificação abre a tela do `PendingIntent` em um app do marco, com a janela na tela.
- [x] Clippy e suíte limpos.

## Resultado parcial · 22/12/2026

Implementado e coberto por testes locais. **A prova no Aether está bloqueada**: com a tela do Mac bloqueada, o apresentador encerra a sessão em cerca de 1,2 s, antes do primeiro passo.

- **Referência.** A [Task Probe](../tests/fixtures/task-probe/src/org/example/task/Steps.java) abre as próprias telas de 17 maneiras e registra a ordem dos callbacks. No Android ela confirma a tabela acima ([callbacks-android.txt](evidencias/192/callbacks-android.txt)).
- **Aether.** Os testes unitários conferem qual tela recebe o pedido, quais terminam e a ordem dos itens enviados ao app. Não conferem os callbacks do app.
- **Tela inicial.** Um app agora pode abrir a própria tela inicial, inclusive pelo alias. Antes era recusado.
- **Raiz da tarefa.** Muda só com `NEW_TASK` e `CLEAR_TASK` juntos.
- **Suíte.** 1202 aprovados, 0 falhas, 19 ignorados (`run-20261222-211617.ynbBznOe`).

Com a tela desbloqueada, instalar a sonda, deixar a janela aberta por 40 s e comparar as linhas `TaskProbe` com a referência.
