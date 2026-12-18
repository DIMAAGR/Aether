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

## Próximo lote · vazão do apresentador e latência do clique (18/12/2026)

Medida do build 45 na [AET-137](137-gestos.md#clique-até-a-tela-no-build-45--18122026): o clique leva de 182 a 198 ms até a tela, dos quais cerca de 150 ms são espera na fila FIFO. Com um único quadro em voo liberado só pelo recibo de apresentação (cerca de 32 ms depois do commit, dois períodos de 60 Hz numa janela macOS), a vazão fica em 30 quadros por segundo, contra o vsync de 60 Hz do app.

Plano, a detalhar antes de implementar:

1. **Duas remessas em voo.**
   - O apresentador envia uma mensagem nova de conclusão de GPU, a partir da qual o SHM do quadro não é mais lido.
   - O Rust passa a manter até dois `in_flight` e libera a remessa seguinte nessa conclusão. O crédito do buffer continua retido até o recibo de apresentação, então o reenvio de drawable descartado continua possível sem reutilização precoce.
   - Os recibos chegam em ordem.
   - No Swift, `pending`, `retained` e `DisplayReceipt` passam a valer por quadro.
2. **Travar o mais recente, como o BLAST** (`Layer::setBuffer` → `releasePreviousBuffer` no AOSP 15 r1, local em `target/differential/aet-029/upstream/frameworks-native`).
   - Um quadro substituído antes de ser enviado volta ao produtor com `onReleaseBuffer`, que o Aether ainda não emite.
   - Só entra depois do item 1, se a fila ainda se formar.
3. **Os 32 ms de submissão a apresentação** (`CAMetalLayer` e WindowServer). Só investigar.

Controles da AET-137: 0 → 1 → 2, digitação, conservação de créditos, nenhuma leitura de buffer devolvido, zero apresentação redundante em 30 s estáticos, matriz integral e o instrumento de cliques do protocolo da AET-133 antes e depois.
