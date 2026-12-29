# AET-249 · Retenção das referências do Intent

Plano em da17dcaa. [Posições](tdd_wire_objects.md) e [corpo](tdd_bundle.md) já validados.

- activity/authority/handoff.rs:905–923, keep_extras delega o opcional. keep_bundle recebe o vetor de PrivateExtras::handles e cria outro ao chamar hold em cada elemento. Usar o vetor inicial como recibo e reverter só o prefixo aceito na mesma ordem. Manter o predicado de senders e accounts.
- activity/authority/services.rs:182–219, hold incrementa por ocorrência no vetor de pares. A primeira chama watch antes de inserir. release decrementa e só o zero retira e chama forget. hold_connection e release_connection delegam apenas para Holder::App. Não consolidar handles repetidos. close drena na saída e uma liberação posterior da entrada ausente é inócua.
- binder/kept.rs, new compartilha um recibo, eq compara handles. Drop da última cópia acrescenta na fila da sessão. Dispensar trava para lote vazio. Transferir o vetor para fila vazia. Preservar append nos demais casos. Released::take drena com recuperação de envenenamento. activity/authority.rs:1376–1380 e 1953, event_source chama let_go entre duas operações, fora da trava. Não eliminar retenção de nós locais por ausência de handles.
- binder/node_refs.rs:17–114, needed inclui retenções e confirmações pendentes. idle também exige ausência de trabalho e retenção nativa. schedule agrega até a retirada. hold condiciona a primeira posse forte à origem e reverte na recusa de post. node_counts inclui o forte pendente e a confirmação fraca local. take_transitions prepara os ACKs. acknowledge exige bit pendente e pode reagendar. Drop de NodeHold baixa um e ignora desconexão. Manter os oito contratos. parcel.rs:280,468,669–689,749–768 retém objetos e resolve ACKs. context_transport.rs:1736 consome a transição. A baixa do Bundle não prova a [liberação nativa](tdd_binder_release.md).

KPT1 compara alocações e expansões com um único vetor mais recibo e offsets. KPT2 exige mesmo ponteiro e zero alocações na primeira liberação, ordem e repetições entre lotes. KPT3 controla recusas em cada posição e guarda anterior. Instrumentar somente os pilotos para preservar a privacidade. Reversão local por dono. Sem nova configuração.

## Evidência em 28/12

Prefixo run-20261228-. O primeiro ensaio não compilou o dublê de App::forget por usar erro unitário sem Display, 224848.tsUAUESx, 224849.RPEtIHLD e 224849.GeSRPuoM. Corrigir para io::Result como na autoridade antes de iniciar o Red.

| Caso | Red ou controle | Green | Refactor |
| --- | --- | --- | --- |
| KPT1 | 224859.AfsY706y | 224921.7yfM8aPo | 224946.1O8aaoti |
| KPT2 | 224900.AlsSu9O5 | 224923.gYnzMUG3 | 224949.IXMjra8z |
| KPT3 | 224900.rX9U91Pz | 224923.4OUuTxBe | 224949.VuBuzLU2 |

Em 64 ocorrências do mesmo handle, quatro alocações e quatro expansões passaram a três alocações sem expansão. Mantidos o hold prévio e uma única inscrição. KPT2 transferiu a primeira lista intacta sem a alocação anterior e conservou a ordem das demais. A recusa em três posições restituiu apenas as ocorrências já adquiridas, inclusive repetições. O controle usa implementações reais de hold, release, keep_bundle e let_go e uma aplicação simulada. O refactor documenta por que a última cópia transfere a lista só na primeira devolução. O recebimento de notificação nativa e a duração sob disputa de várias threads não foram medidos.

Após ACC4 e KPT, WIRE4–5 verdes 224952.Nqzz14aj e 224952.bwjvprGz. BND1–4 verdes 224953.fNWe6zPc, 224954.wbFmQgDG, 224955.eq1e96La, 224955.ollu8TDZ. BND5 continuou diagnóstico independente.
