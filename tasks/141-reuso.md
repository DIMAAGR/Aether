# AET-141 — Eliminar consultas e cargas repetidas

**Planejada** · Pós-M06 · QuickCore, PackageManager e ART · depende de AET-133.

## Implementação

Separar scanner, escrita de settings, projeção de JARs, hashes e DSO por instalação, build, sessão e app. Vincular reuso ao artefato imutável, versão, assinatura e geração. Invalidar atomicamente em update e remoção. Preservar W^X.

## Matriz e aceite

Comparar bytes lidos, chamadas, faltas e custo exclusivo com cache frio e quente. Exigir redução verificável das leituras repetidas e recusa integral de mutação concorrente, manifesto trocado e cache de outro ambiente.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.
