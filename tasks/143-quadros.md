# AET-143 — Controlar filas, sincronização e repouso

**Planejada** · Pós-M06 · Compositor e Metal · depende de AET-137.

## Implementação

Correlacionar vsync, fences, animation callbacks, quadros em voo e recibos. Medir locks, cópias, mmap, alocações e uso efetivo de ANGLE. Reusar por geração com descarte após fence. Evitar desenho sem dano, respeitando animações e exposição.

## Matriz e aceite

Testar 60 e 120 Hz onde disponíveis, escalas 1× e 2×, resize e produtor perdido. Contabilizar cada quadro produzido, descartado e apresentado. Exigir zero reutilização precoce, redução de atrasos e zero apresentação redundante em 30 s estáticos. Medir CPU, GPU, wakeups e memória após fechar.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.
