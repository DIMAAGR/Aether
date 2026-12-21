# AET-143 — Controlar filas, sincronização e repouso

**Em andamento** · Pós-M06 · Compositor e Metal · depende de AET-137.

## Implementação

Correlacionar vsync, fences, animation callbacks, quadros em voo e recibos. Medir locks, cópias, mmap, alocações e uso efetivo de ANGLE. Reusar por geração com descarte após fence. Evitar desenho sem dano, respeitando animações e exposição.

## Matriz e aceite

Testar 60 e 120 Hz onde disponíveis, escalas 1× e 2×, resize e produtor perdido. Contabilizar cada quadro produzido, descartado e apresentado. Exigir zero reutilização precoce, redução de atrasos e zero apresentação redundante em 30 s estáticos. Medir CPU, GPU, wakeups e memória após fechar.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

Em 16/12, Queue::enqueue_charged passou a duplicar o empréstimo Binder somente na primeira admissão da alocação RGBX. Cache e fila retêm o mesmo arquivo por Arc, sem duplicação local no reuso. O teste allocation_owns_one_descriptor_until_last_frame_retires cobre queda do empréstimo, identidade do arquivo, retirada do cache durante uso e último descarte. [Recorte seletivo](evidencias/135/slice-2d86c3908b.jsonl). O descritor continua atravessando o socket e há novo mapeamento no apresentador. Nenhum ganho de latência foi atribuído à alteração.

## Intervalos consecutivos do Counter

[Dados derivados](evidencias/143/chain.jsonl) das [quatro execuções instrumentadas](evidencias/137). Reproduzir em cada JSON percorrendo pares consecutivos a,b de frames. intervals_ns contém IDs a,b seguidos de quatro diferenças em ns e do total. Usar em ordem a.presented_ns, a.receipt_ns, b.received_ns, b.submit_ns e b.presented_ns. O marcador receipt é posterior à escrita e submit é imediatamente anterior a commit. Cada total confere com b.presented_ns menos a.presented_ns. Nenhuma diferença negativa. Agrupar totais a até 1 ms de um, dois ou três períodos de 60 Hz como referência aritmética. Conservar os demais como null. Os períodos não identificam a taxa física da tela.

| Amostra | Intervalos | Total típico em ms | Apresentado até recibo | Recibo até nova recepção | Recepção até submissão | Submissão até apresentação |
|---|---:|---:|---:|---:|---:|---:|
| 00 | 32 | 33,334 | 0,436 | 0,617 | 0,144 | 32,132 |
| 00 | 3 | 50,000 | 0,295 | 0,270 | 0,104 | 49,326 |
| 01 | 35 | 33,333 | 0,406 | 0,561 | 0,112 | 32,208 |
| 10 | 62 | 33,334 | 0,436 | 0,634 | 0,197 | 32,027 |
| 11 | 42 | 50,000 | 0,503 | 0,967 | 0,284 | 48,175 |

Medianas independentes em ms, sem somá-las. Nove dos 183 intervalos ficaram fora das faixas e incluem períodos sem produção contínua. Não inferir descarte pela distância entre apresentações. Os tempos curtos após o recibo são compatíveis com quadros já disponíveis. Falta medir a idade na fila. O maior trecho abrange commit, escalonamento, execução na GPU e espera pela apresentação. Não é uma medida de tempo de shader.

### Fronteira de propriedade

- Em surface_flinger.rs:434–510 a transação de desenho valida produtor, camada e origem. scene.rs:250–275 exige handle vivo, camada de buffer, UID e PID nos metadados e produtor não retirado. window_authority.rs:104–130 verifica canal, pacote e visibilidade na seleção, além de validar foco para entrada.
- Em surface_flinger/presentation.rs:456–485, o recibo consome o único latch, retira a frente, emite estatísticas, atualiza geometria e transfere crédito. Em 513–553 a remessa confere produtor, tamanho, formato, stride, destino e SHM somente leitura. A existência de três buffers não permite hoje três remessas simultâneas.
- Em android_window.swift:198–222, 503–582, o apresentador mantém um quadro pendente. Só um comando concluído e apresentação com tempo positivo autorizam recibo. Tempo zero agenda nova tentativa por CADisplayLink sobre o mesmo buffer, até oito tentativas contando a inicial. O timestamp de submissão da tentativa seguinte sobrescreve o anterior. Separar cada tentativa antes de atribuir atraso ao primeiro drawable.

Comparar primeiro uma e duas submissões autorizadas com o mesmo transporte, isolando o efeito da profundidade antes de trocar backend na [AET-145](145-transporte.md). O segundo envio depende de crédito por quadro, autoria e geração idênticas, ordenação de recibos e retenção independente. Não antecipar conclusão ao commit. Drenar na transição de geometria, painel, perda de produtor e revogação. Registrar tentativa, entrada na fila, latch, agendamento, início e fim de GPU se disponíveis, apresentação e recibo. Exigir conservação de créditos, nenhum reaproveitamento antes da última leitura e p95 de clique sem regressão, inclusive com callbacks invertidos e drawable descartado. Maior vazão com pior latência não basta.

17/12 · [Controle de retenção AET-148](148-sessao-rust.md#primeira-entrega). Counter instalado com -l --only err --hold 1 registrou revogação em android_window.swift:579 na execução 102855.zuNraQ0B. A repetição passou. Em nova ocorrência, distinguir falha de conclusão GPU de drawable descartado após a última tentativa. Manter exigência de recibo de apresentação.

AET-148 · Recorrência em 105157.fRlpW8wu, build 1, retenção err e janela de 3 s. O caso v6-public de a00a1597e5 com 3 s e logs completos passou. Não há prova de causalidade do filtro. [Controles](148-sessao-rust.md#controles-adicionais-de-retenção).

## Build 46 · travar o mais recente (18/12/2026)

Origem: medida do build 45 na [AET-137](137-gestos.md#clique-até-a-tela-no-build-45--18122026). O clique leva de 182 a 198 ms até a tela. Cerca de 150 ms são espera na fila FIFO, porque um único quadro em voo, liberado no recibo de apresentação (cerca de 32 ms), limita a vazão a 30 quadros por segundo contra o vsync de 60 Hz do app.

**Fonte AOSP (15 r1, cópia local em `target/differential/aet-029/upstream/frameworks-native`).**

- `Layer::setBuffer`: se o estado de desenho já tem um buffer ainda não travado, ele é descartado e devolvido com `callReleaseBufferCallback`. Os callbacks da transação descartada ficam na camada e completam com as estatísticas do quadro travado.
- `ITransactionCompletedListener.cpp`: `ON_RELEASE_BUFFER` é o código `FIRST_CALL_TRANSACTION + 1`. Os argumentos são `ReleaseCallbackId` (`writeParcelable`: marcador, `bufferId` e `framenumber` como u64), `Fence` achatada (comprimento 4, zero fds, `numFds` 0) e `currentMaxAcquiredBufferCount`.
- `BLASTBufferQueue::releaseBufferCallbackLocked`: decrementa `mNumAcquired` e chama `acquireNextBufferLocked`, ou seja, o produtor volta a produzir. `transactionCallback` ainda libera, como "fake release", todo quadro submetido mais antigo que o apresentado, o que serve de rede de segurança se uma liberação se perder.
- O `releaseBufferListener` do `BufferData` é o mesmo binder do listener dos callbacks, o que `scene_wire/drawing.rs` já exige.

**Decisão.** Implementar primeiro o item que segue o AOSP e fica só no Rust: travar o mais recente.

**Alternativa adiada.** Duas remessas em voo no apresentador, com mensagem de GPU concluída e recibo por quadro. Ela muda o protocolo Swift e o tratamento de drawable descartado. Entra só se a medida do build 46 mostrar que a espera pelo quadro em voo ainda domina. A investigação dos 32 ms do `CAMetalLayer` continua separada.

**Riscos e controles.**

| Risco | Controle |
|---|---|
| Reutilizar um buffer que o Metal lê | Nunca descartar o quadro da frente: ele pode já ter sido oferecido ao Metal. Só os quadros atrás dele podem ser substituídos. |
| Perder callbacks | Os callbacks do quadro descartado passam ao quadro novo sem ids duplicados. Acima de 32 callbacks, o quadro novo espera em vez de substituir, como antes (`WouldBlock` em 3). |
| Liberação malformada | O teste unitário confere byte a byte a parcela, e a fake release do BBQ cobre o pior caso. Na sessão, conferir que a cadência do produtor sobe. |
| Auditoria aceitar descarte indevido | `visual_frames.py` aceita `dropped` só para quadro enfileirado atrás da frente, ainda não oferecido nem apresentado, e substituído exatamente pelo próximo quadro enfileirado da mesma camada. |

**Reversão.** Retirar `Queue::supersede` e a chamada de liberação. A fila volta a ser FIFO, e o protocolo do apresentador não muda.

**Subtarefas (build 46):**

- [x] `Queue::supersede` em `display/surface_flinger/presentation.rs`. A frente é preservada, os callbacks são mesclados sem duplicar, o crédito é retirado e há o limite de 32.
- [x] `presentation::release`: parcela `ON_RELEASE_BUFFER`. O chamador em `surface_flinger.rs` envia a liberação no binder do listener (código 2) e registra `surfaceflinger: dropped layer= frame= buffer= superseded=`.
- [x] Unitários: `only_unoffered_frames_are_superseded_and_their_callbacks_survive`, `a_full_callback_set_waits_instead_of_superseding` e `release_parcel_matches_the_android_15_listener`.
- [x] Auditoria `tests/differential/visual_frames.py`: registro `dropped` conferido, transições de tamanho contadas na apresentação e campo `dropped`. Teste `test_superseded_frames_are_released_only_behind_the_offered_front` com negativos: frente oferecida, substituto errado, buffer errado, camada errada, quadro descartado apresentado e substituto ausente.
- [x] Versão 0.6.4+46.
- [x] Lote:
  - fmt, clippy, unitários e testes Python.
  - Matriz da AET-148 (46a) e auditorias.
  - Protocolo de cliques da AET-133: quatro sessões `counter-audit`, `AETHER_COUNTER_PREPARE` 0,1,1,0, `counter_clicks.py` e `click_path.py`, comparado ao build 45, de 182 a 198 ms.
  - Contagem de `dropped` e da cadência de chegada.
  - Digitação no Input, sem perda.

### Resultado do build 46

**Validação.**

- Matriz 46a: 52/52 (`tasks/evidencias/148/matrix.sh`).
- Auditorias 46a: 11/11 (`tasks/evidencias/148/*46a.jsonl`).
- Unitários da biblioteca: 463 passaram, 0 falharam.
- Clippy `--all-targets` limpo nas features keystore e counter-audit, depois de corrigir um lint no teste do build 45 em `linux/memory/mod.rs`, que o lint sem `--all-targets` não pegava.
- A digitação está coberta pelo passo `calc-input` da matriz.

**Descarte em sessões reais.** `visual_frames.correlate` conferiu as sessões do Counter da matriz e as quatro de cliques:

- 2 ou 3 quadros apresentados e de 5 a 8 descartados por sessão.
- Todos os descartes passam no contrato novo.
- Todos ocorrem antes da primeira apresentação.

**Cliques** (protocolo da AET-133, `counter-audit` 0.6.4+46, `AETHER_COUNTER_PREPARE` 0,1,1,0). Lotes aet118 fixados: `20261218-172240-4d5f60ae47`, `-172254-e5ab3f9da1`, `-172308-65c4ed404c` e `-172321-271f4f70ee`. JSON em [b46](evidencias/137/b46/) e decomposição em [click_path.txt](evidencias/137/b46/click_path.txt).

| Situação no clique | Build 45 | Build 46 |
|---|---|---|
| Sem quadros em fluxo | 181,8 a 197,8 ms (8/8 com 4 quadros antes) | **102,1 a 106,9 ms** (3 cliques, 1 quadro antes) |
| Com quadros em fluxo (ripple anterior ou início) | idem | 187,7 a 201,8 ms (5 cliques, 4 quadros antes) |

**Causa do resíduo (medida e fonte).**

- Os quadros chegam ao apresentador com números consecutivos, ou seja, sem descarte durante os cliques.
- No regime estável, o BBQ mantém dois buffers adquiridos: o exibido (`previous`) e o em voo. Com `max_acquired_buffers(60) = 1`, isso dá `mMaxAcquiredBuffers + 1`. O `BufferQueueConsumer` então não adquire o seguinte, e os quadros do app ficam na fila FIFO interna do BBQ, fora do alcance do descarte no Rust.
- Os descartes só aconteceram antes da primeira apresentação, quando ainda não há `previous`.
- Nossa liberação do `previous` chega só no recibo de apresentação do sucessor, cerca de 32 ms depois do envio.
- No AOSP 15 r1, `Layer::releasePendingBuffer` preenche `previousReleaseCallbackId` em `postComposition` do quadro que travou o sucessor, com uma fence de liberação. A devolução acontece, portanto, no mesmo vsync da trava, não depois da exibição.

**Próximo lote (build 47).** Liberar o `previous` na trava do sucessor, com `onReleaseBuffer` e NO_FENCE. Depois do recibo do quadro anterior não sobra leitor do SHM:

- O comando Metal terminou.
- O `retained` do Swift passa ao sucessor no recebimento.
- O redesenho do painel de entrada só ocorre com a fila ociosa, e o Rust espera o recibo do painel antes de enviar o sucessor.

As estatísticas de apresentação passam então a levar `INVALID_ID`. Com o espaço de aquisição liberado, o BBQ entrega o quadro seguinte ao Rust, e o descarte por substituição passa a valer no regime estável. Duas remessas em voo continuam adiadas até essa medida.

## Build 47 · liberar o exibido na trava do sucessor (18/12/2026)

Origem: resíduo medido no [build 46](#resultado-do-build-46). Fonte: `Layer::releasePendingBuffer` e `prepareReleaseCallbacks` (AOSP 15 r1). O `previousReleaseCallbackId` vai na composição que trava o sucessor, com fence. Aqui a liberação vai sem fence, porque o buffer já não tem leitor:

- o recibo do quadro anterior chegou depois do fim do comando Metal;
- o painel só redesenha com a fila ociosa e é esperado antes do envio (`panel.busy()`);
- o Swift troca o `retained` ao receber o sucessor.

**Comportamento.** Ao enviar o quadro N+1 da camada principal ao Metal, o Rust envia `onReleaseBuffer` do `previous` (código 2, NO_FENCE). Também marca `released`, solta o crédito `held` e registra `surfaceflinger: released layer= frame= buffer= latched=`.

- As estatísticas de apresentação de N+1 levam `INVALID_ID` como liberação anterior, e `previousFrameNumber` continua.
- `check()` aceita a volta do buffer liberado, e a ordem dos números segue o quadro exibido.
- As camadas do painel não mudam.

**Hipótese.** O espaço de aquisição do BBQ (`max_acquired + 1 = 2`) fica com o quadro em voo e mais um. O quadro seguinte chega ao Rust, e o descarte do build 46 passa a valer no regime estável. O clique com quadros em fluxo cai para a faixa do clique ocioso, cerca de 100 ms.

**Reversão.** Retirar o bloco de liberação em `present_next` e o campo `released`.

**Subtarefas:**

- [x] `Queue.released`, liberação na trava em `present_next`, `stats(.., release, ..)`, `check()` e `release_id`.
- [x] Unitários: `a_previous_released_at_latch_can_return_but_a_held_one_cannot` e `presentation_names_the_previous_release_only_when_still_held`.
- [x] `visual_frames.py`: o registro `released` só vale para o `previous` atual, depois da oferta do sucessor, uma vez por quadro exibido. Teste `test_displayed_buffer_is_released_once_at_its_successor_latch` com negativos: frame errado, sucessor errado, camada errada, liberação velha, duplicada e antes da oferta.
- [x] Versão 0.6.4+47.
- [x] Lote:
  - clippy `--all-targets`, unitários e testes Python;
  - matriz 47a e auditorias;
  - protocolo de cliques (quatro sessões) comparado aos builds 45 e 46;
  - `frames_check.py` nos lotes.

### Resultado do build 47

**Validação.**

- Matriz 47a: 52/52. Auditorias 47a: 11/11 (`tasks/evidencias/148/*47a.jsonl`).
- Unitários da biblioteca: 465 passaram, 0 falharam.
- Clippy `--all-targets` limpo em keystore e counter-audit.
- Lotes fixados: m06 `20261218-182657-c1d56e68a6` (v6) e `20261218-182609-143c972567` (nativo); aet118 `20261218-183236-72005887a4`, `-183245-4cdc30ada6`, `-183255-991ed62658` e `-183304-ccf20f9122` (cliques).

**Cliques** (mesmo protocolo, 0.6.4+47). JSON em [b47](evidencias/137/b47/) e decomposição em [click_path.txt](evidencias/137/b47/click_path.txt).

| Medida | Build 45 | Build 46 | Build 47 |
|---|---|---|---|
| Total, do DOWN no apresentador até a apresentação | 181,8 a 197,8 ms | 102,1 a 201,8 ms | **84,2 a 97,9 ms** (8/8) |
| Quadros antes do número novo | 4 | 1 ou 4 | **1** em todos |
| Parte do Aether, do DOWN até a submissão ao Metal | cerca de 150 a 166 ms | de 70 a 170 ms | **51,5 a 65,3 ms** |
| Submissão até a apresentação (macOS) | 30,8 a 32,5 ms | 31,7 a 32,5 ms | 31,7 a 32,7 ms |

**Descarte e liberação nas sessões de cliques** (`frames_check.py`, contrato conferido):

- 32 quadros apresentados por sessão, 35 ou 36 descartados por substituição e 31 liberações na trava.
- O app passou a produzir cerca de 60 quadros por segundo, e o apresentador mostra o mais novo a 30.
- A fila do BBQ não se forma mais.

## Metas de latência por taxa de quadros (pedido do mantenedor, 18/12/2026)

Referência: o pipeline do Android, sem o digitalizador de toque.

- A entrada espera o próximo vsync (`Choreographer`, entrada no início do quadro).
- O app trata e desenha dentro de um período.
- O compositor trava no vsync seguinte, e a tela mostra no outro.
- O normal é, portanto, de 2 a 3 períodos (P).

| Condição | P | Total normal (evento → tela) | Parte do Aether (evento → quadro entregue ao Metal) | Compositor e tela |
|---|---|---|---|---|
| 30 fps | 33,3 ms | 67 a 100 ms | até 67 ms | cerca de 1 P |
| 60 fps | 16,7 ms | 33 a 50 ms | até 33 ms | cerca de 1 P |
| 120 fps | 8,3 ms | 17 a 25 ms | até 17 ms | cerca de 1 P |

**Situação no build 47.** O convidado roda a 60 Hz e o apresentador mostra a 30 fps. O total de 84 a 98 ms e a parte do Aether, de 52 a 65 ms, **cumprem a meta de 30 fps**. Para 60 fps faltam três coisas:

- A etapa do macOS: 32 ms, dois períodos, contra um.
- A vazão do apresentador: um quadro em voo, ou seja, 30 fps.
- O app tratar e desenhar dentro de 17 ms. Hoje leva cerca de 50 ms, da chegada do UP ao quadro, com o ART interpretado (`-Xint`).

**Limitações.**

- O Mac de referência (Mac15,12, MacBook Air M3) tem painel de 60 Hz. A 120 fps, só a parte do Aether pode ser cumprida. O total exige um monitor de 120 Hz.
- A taxa do convidado é fixa em 60 Hz (`display.rs`, `refresh_hz: 60`, e `max_acquired_buffers(60)` nas estatísticas e liberações).

**Próximas frentes, em ordem:**

1. **Taxa configurável de 30, 60 ou 120 Hz.** Envolve `DisplayConfiguration`, vsync, modo informado ao convidado, `max_acquired_buffers(hz)` e o ritmo do apresentador. O protocolo de cliques roda em cada condição.
2. **Etapa do macOS de 2 para 1 período e vazão de 60 fps.** Investigar `CAMetalLayer` e WindowServer, e as duas remessas em voo, sem perder o recibo de apresentação.
3. **App dentro do orçamento.** Frente estrutural do ART: imagem de boot, vdex/AOT, Nterp/JIT. É indispensável para 60 e 120 fps.
