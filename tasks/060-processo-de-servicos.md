# AET-060 — Avaliar um daemon para consumidores reais

**Estado** — Condicional.  
**Dependências** — [AET-030](030-inicializacao-sessao.md), [AET-055](055-integracao-externa.md).

## Entrega

Medir a necessidade de um serviço persistente quando houver integração que exija estado além da CLI.

## Critérios de conclusão

- [ ] Documentar o consumidor e demonstrar o caso que precisa de persistência, autenticação e limpeza.
- [ ] Comparar o custo e a superfície de segurança com uma composição por sessão antes de decidir.

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)
