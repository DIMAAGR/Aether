# AET-036 — Validar buffers e sincronização entre processos

**Estado** — Condicional.  
**Dependências** — [AET-032](032-superficie-2d-macos.md).

## Entrega

Provar compartilhamento somente se o caminho gráfico observado exigir atravessar processos.

## Critérios de conclusão

- [ ] Medir propriedade, formato, sincronização e liberação de buffers, inclusive após falha.
- [ ] Conferir um caso de acesso permitido e rejeitar um consumidor sem autorização.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
