# AET-249 · Entrega de fila depois de encerrar MediaSession

## Contrato e decisão

Na revisão 08662da8, o diagnóstico AAM8 de [áudio](tdd_audio_alarm.md) já apontava uma fila aceita depois de encerrar. Os novos controles consultam também o controlador e a retenção entre chamadas. Decisão local aprovada para a fase 3, limitar o registro encerrado à semântica de fila ausente que `Session::end` estabelece. Um envio reconhecido e bem formado continua recebendo resposta vazia. Um envio inválido conserva a recusa. Nenhum pode reinstalar uma fila completa, mesmo vazia, ou manter fragmentos no registro encerrado.

### Fluxo e custos

Caminhos relativos a `src/subsystems/android/facades/`.

- `dispatch.rs:12–13,416`, `media_session/protocol.rs:13–32,64–95` e `media_session/mod.rs:68–96`. A fachada despacha para o dono do nó. O serviço admite somente o código SEND_LIST no nó QUEUE_PART, sem token de interface. O número precisa existir em known. A identidade segue o número da sessão e o deslocamento da parte. A admissão da chamada não confere o direito de reativar o estado. Manter o roteamento para o registro encerrado enquanto existir, inclusive as respostas com os nós já conhecidos em protocol.rs:99–111.
- `media_session/playback.rs:119–124` valida o fim do pedido DESTROY_SESSION antes de chamar end. `dispatch.rs:323` e `media_session/protocol.rs:199–225` tratam morte do callback por cookie, morte de controlador em separado e drenagem final. `media_session/publication.rs:53–65` marca a sessão, avisa os controladores, libera cada referência e limpa state, metadata, queue e coming. A segunda passagem por end é inerte, portanto uma gravação tardia ficava até a retirada do registro.
- `media_session/playback.rs:34–64,197–228,328`. enqueue recusa objetos, retira o fragmento em curso ou lê contagem limitada a 10.000, chama items, exige progresso e não exceder a contagem. O parser copia payloads para vetores temporários. Plano de corte entre a última validação e os dois destinos de gravação. Acesso exclusivo por &mut Session, sem callback entre validação e decisão. Preservar o parser e seus custos temporários. O ganho esperado é zero payload retido no registro terminal, sem passar por tell_queue. A leitura GET_QUEUE por controlled e write_queue distingue fila ausente (dois i32 zero incluindo status) de fila vazia presente.
- `media_session/publication.rs:5–28` continua serializando apenas com controladores e enviando na ordem. Sem observadores, o silêncio por si só não prova limpeza. Preservar a entrega fragmentada ativa e a publicação única na conclusão. O número máximo de registros encerrados, 32, limita o número de donos, sem eliminar o custo de cada fila retida.

Não guardar um contador de continuação em uma sessão encerrada. Uma vez descartado o primeiro fragmento, a próxima chamada é lida com a gramática inicial, como na interrupção por end. Um fragmento sem contagem independente pode, portanto, falhar. O ACK vale para a chamada válida sob essa gramática. Uma sequência tardia inteira não recebe garantia de sucesso. Não alterar transporte Binder, descritores, permissões ou parser do conteúdo opaco de QueueItem.

## Referência e divergência

A [API de release](https://developer.android.com/reference/android/media/session/MediaSession#release()) estabelece a responsabilidade do dono pelo encerramento. Leitura do código Android **android-15.0.0_r1** realizada para esta unidade.

- [MediaSession.java, 452 e 539–545](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/media/java/android/media/session/MediaSession.java#452) limpa o callback e chama destroySession. Para publicar fila, pede um Binder novo por lista e usa [ParcelableListBinder.java, 77–107 e 119–139](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/media/java/android/media/session/ParcelableListBinder.java#77). A primeira parte tem contagem, partes intermediárias têm terminador, o consumidor recebe a lista montada e o Binder recusa reuso depois de consumido.
- [MediaSessionRecord.java, 592–610](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/media/MediaSessionRecord.java#592) desvincula a morte, marca destruição e limpa playback. [pushQueueUpdate, 915–924](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/media/MediaSessionRecord.java#915) silencia a atualização depois disso. Ainda assim [getBinderForSetQueue, 1374–1383](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/media/MediaSessionRecord.java#1374) escreve a lista sem checar destruição e [getQueue, 2015–2018](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/media/MediaSessionRecord.java#2015) pode devolvê-la. Aether usa um nó estável por sessão. **A ausência da fila após entrega tardia é política local observável, com divergência potencial frente ao Android.** A leitura do upstream não demonstra execução.

Diferencial planejado para validação posterior em fixture própria com MediaSession e MediaController do mesmo pacote, mesmo usuário, uma fila com IDs conhecidos e callback registrado antes de publicar. Amostrar getQueue antes e depois de release e após setQueue tardio, incluir fila vazia, lista bastante extensa para fracionar e segunda sessão viva. Aguardar onSessionDestroyed com prazo, registrar ordem e cardinalidade dos callbacks, IDs, distinção null/vazia, exceção ou ausência de resposta, versão, logs e falhas fatais separadamente em referência e Aether. Não inferir qual fragmento coincidiu com release pelo tempo de retorno. Para essa intercalação manter os pilotos Binder determinísticos. Uma divergência de leitura exige julgamento explícito de compatibilidade. Nenhum boot ou caso diferencial realizado aqui.

## Provas isoladas

`tests/reconstrucao/media_end.py` reutiliza a montagem de audio_alarm.example com código de produção das folhas, Recorder sintético e Writer/Reader reais. Não executa os testes do módulo nem AAM8. Os itens têm payload sintético de oito bytes, suficiente para o parser opaco. O piloto observa o protocolo a partir de Sessions, sem IPC ou cliente Java.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest "tests.reconstrucao.media_end.MediaEnd.$metodo"
```

Um processo por seletor. Recibos locais sob run-20261229-. Python 3.11, rustc avulso.

| ID | Método | Controle | Antes do corte |
|---|---|---|---|
| R249-MEND1 | test_destroy | envio na ativa, destruição explícita, ACK, GET_QUEUE, fila tardia cheia e vazia, segundo encerramento | 053928.rj8AIJyj saída 1, o controlador leu o item 42 |
| R249-MEND2 | test_death | morte durante montagem, nova parte tardia, outra sessão em paralelo, callbacks e drenagem | 053930.U1PmxzCn saída 1, coming retido |
| R249-MEND3 | test_controls | montagem ativa em duas etapas, bytes, contagem negativa, excesso, falta de progresso, marcador inválido, objeto recusado antes de ler, código e nó ausentes | 053931.teNJ6nuV saída 0, controle preexistente |


## Implementação

Na revisão 74d13878 a fonte de playback.rs permaneceu idêntica à do Red. A verificação de `self.ended` em `Session::enqueue` segue a verificação de progresso e limite, antecede o truncamento do terminador e as duas gravações. A pilha libera a lista transitória na saída. A fachada segue produzindo o ACK vazio quando o método retorna Ok. O caminho ativo acrescenta uma consulta booleana por parte aceita e não adquire referência adicional. Para reverter esta escolha local basta remover a guarda e seu comentário, restaurando a retenção e a leitura tardia detectadas em MEND1 e MEND2.

## Green e revisão final

Os pilotos exatos executados individualmente retornaram 0 nas duas passagens. Após Green mantive uma única guarda e reforcei o controle em MEND2 para enviar a continuação isolada logo após o fragmento tardio descartado. O receptor recusa esse formato com EX_BAD_PARCELABLE e a entrega da outra sessão completa normalmente.

| ID | Green | Refactor |
|---|---|---|
| R249-MEND1 | 054415.Pm1DVbR8 | 054426.1ww4qX3Z |
| R249-MEND2 | 054419.wdVO1KFT | 054426.MlGdThw2 |
| R249-MEND3 | 054420.ZgozQGqw | 054427.4EeoE6AQ |

Comprovação restrita à montagem sintética. Nenhuma inferência de latência, memória total do processo, paridade com Android ou adequação de outros protocolos. Compilação integrada e validação em lote permanecem separadas.
