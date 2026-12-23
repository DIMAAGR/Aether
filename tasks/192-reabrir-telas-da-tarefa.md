# AET-192 — Reabrir uma tela que já está na tarefa

**Marco:** M07 · **Estado:** Critérios demonstrados, espera a M00 do marco · **Depende de:** AET-172, AET-186 · **Destrava:** AET-154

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
- [x] A mesma prova no Android de referência e no Aether, com a ordem dos callbacks igual.
- [x] Tocar numa notificação abre a tela do `PendingIntent` em um app do marco, com a janela na tela. Fossify Clock em 23/12/2026, depois da correção [abaixo](#tela-que-termina-sem-desenhar--23122026).
- [x] Clippy e suíte limpos.

## Resultado parcial · 22/12/2026

**Os 17 casos dão os mesmos callbacks, na mesma ordem, no Android 15 e no Aether**, com janela e sem erro fatal. O toque na notificação funciona na System UI Probe e falta em um app do marco.

- **Referência.** A [Task Probe](../tests/fixtures/task-probe/src/org/example/task/Steps.java) abre as próprias telas de 17 maneiras e registra a ordem dos callbacks. No Android ela confirma a tabela acima ([callbacks-android.txt](evidencias/192/callbacks-android.txt)).
- **Aether.** Os testes unitários conferem qual tela recebe o pedido, quais terminam e a ordem dos itens enviados ao app. Os callbacks do app estão em [callbacks-aether.txt](evidencias/192/callbacks-aether.txt), igual ao arquivo do Android.
- **Tela inicial.** Um app agora pode abrir a própria tela inicial, inclusive pelo alias. Antes era recusado.
- **Raiz da tarefa.** Muda só com `NEW_TASK` e `CLEAR_TASK` juntos.
- **Suíte.** 1202 aprovados, 0 falhas, 19 ignorados (`run-20261222-211617.ynbBznOe`).
- **Tentativas anteriores.** Encerraram no primeiro quadro por dois motivos: a tela do Mac estava bloqueada e o roteiro de entrada era inválido, sem `close` no fim. O roteiro inválido também foi usado nas aberturas sem janela da AET-172, da AET-188, da AET-190 e da AET-191. O que elas registram vem de antes do primeiro quadro e continua valendo.
- **Toque na notificação.** Pelo launcher, com clique do mantenedor na notificação do macOS: `sent=3`, `onNewIntent` com o extra e a tela da sonda passa a mostrar [`BODY`](evidencias/192/toque-na-notificacao.png). A sessão terminou depois porque o roteiro de toques exige a janela em foco.
- **Os 14 apps do marco** abriram por 8 s com janela, desenharam e fecharam com código 0, sem erro fatal nem pedido recusado. Não substitui a bateria de cada um.

## Tela que termina sem desenhar · 23/12/2026

**Tocar no aviso do Fossify Clock travava a janela. Corrigido para qualquer app.** O mantenedor encontrou o defeito no launcher instalado.

- **Causa.** O aviso abre a `SplashActivity`, que chama a `MainActivity` e termina no `onCreate`. Ela nunca desenha, e o Aether esperava o primeiro quadro dela para seguir. A tela anterior já estava escondida, então nada mais aparecia nem recebia clique.
- **Referência.** No Android 15 a tela que está embaixo recebe `onNewIntent` e volta, sem ser recriada.
- **Correção.** Quem pede para sair antes de desenhar sai na hora. A tela de baixo é parada, recebe o Intent e volta com uma superfície nova. Se o pedido é de outra tela, ela entra no lugar. O gerente de janelas aceita a troca só quando a tela nunca teve janela e há outra coberta embaixo.
- **Também mudou.** `finish()` seguido de `startActivity()` para a tela logo abaixo agora a reaproveita. Antes criava uma segunda.
- **Prova.** A Task Probe ganhou seis passos, e os 23 dão os mesmos callbacks nos dois sistemas. No Fossify Clock, dois toques seguidos voltaram ao app, que continuou aceitando clique ([roteiro](evidencias/185/notice.py), activity-99785e1c16c1009c83f00be4f90a4778).
- **Diferença conhecida.** A tela de baixo também recebe `onStop`, `onRestart` e `onStart`, porque o Aether a esconde assim que a outra abre. No Android ela pode só pausar. A sonda não registra esses três.
- **Suíte.** 1237 aprovados, 0 falhas, 20 ignorados (`run-20261223-082525.deTawZ6M`).
- **Regressão.** 69 roteiros de 11 apps do marco, sem erro fatal. Dez foram repetidos com avisos liberados e mais tempo, e todos completaram. As diferenças de imagem que restam vêm de hora, minas sorteadas, rolagem e referências antigas.
