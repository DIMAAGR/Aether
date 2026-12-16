# AET-139 — Validar autorização e prontidão protegida

**Planejada** · Pós-M06 · Identidade, IVold e Keystore · depende de AET-133.

## Implementação

Rastrear IKeystoreAuthorization e o chamador de onDeviceUnlocked. Vincular disponibilidade de CE à prova real do ambiente e à política de chave. Preservar DE e Direct Boot. Invalidar por morte, reset ou troca de ambiente antes de reutilizar o volume.

## Matriz e aceite

Comparar chave autorizada e chave que exige autenticação ausente, recusa cruzada, morte no desbloqueio e reabertura. Exigir zero operação protegida sem prova e zero autorização antiga após revogação. Não sintetizar token.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.
