# AET-036 — Validar buffers e sincronização entre processos

Em 15 dez. 2026, `sh tests/differential/graphics-buffer-macos.sh` passou no M3 (200712.r0qTsEn7). Controle nativo de IOSurface, Metal e memória compartilhada. Ainda falta correlacionar o buffer do APK, as fences e a apresentação com a concessão do consumidor.

**Estado** — Condicional.  
**Dependências** — [Preparação da AET-069](069-fixture-visual-probe.md#preparação) e necessidade demonstrada pelo backend ou pela fixture.

## Entrega

Obrigatória antes de aprovar qualquer apresentação com buffers entre processos. Validar referências, stride, formato, autorização, fences de aquisição e liberação e recusa de callbacks após revogação.

## Critérios de conclusão

- [ ] Medir propriedade, formato, sincronização e liberação de buffers, inclusive após falha.
- [ ] Conferir um caso de acesso permitido e rejeitar um consumidor sem autorização.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
