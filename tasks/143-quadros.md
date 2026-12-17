# AET-143 — Controlar filas, sincronização e repouso

**Em andamento** · Pós-M06 · Compositor e Metal · depende de AET-137.

## Implementação

Correlacionar vsync, fences, animation callbacks, quadros em voo e recibos. Medir locks, cópias, mmap, alocações e uso efetivo de ANGLE. Reusar por geração com descarte após fence. Evitar desenho sem dano, respeitando animações e exposição.

## Matriz e aceite

Testar 60 e 120 Hz onde disponíveis, escalas 1× e 2×, resize e produtor perdido. Contabilizar cada quadro produzido, descartado e apresentado. Exigir zero reutilização precoce, redução de atrasos e zero apresentação redundante em 30 s estáticos. Medir CPU, GPU, wakeups e memória após fechar.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

Em 16/12, Queue::enqueue_charged passou a duplicar o empréstimo Binder somente na primeira admissão da alocação RGBX. Cache e fila retêm o mesmo arquivo por Arc, sem duplicação local no reuso. O teste allocation_owns_one_descriptor_until_last_frame_retires cobre queda do empréstimo, identidade do arquivo, retirada do cache durante uso e último descarte. [Recorte seletivo](evidencias/135/slice-2d86c3908b.jsonl). O descritor continua atravessando o socket e há novo mapeamento no apresentador. Nenhum ganho de latência foi atribuído à alteração.
