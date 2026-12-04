# AET-044 — Avaliar ativação sob demanda e cache

**Estado** — Condicional.  
**Dependências** — [AET-030](030-inicializacao-sessao.md), [AET-039](039-identidade-e-isolamento-ipc.md), [AET-043](043-bench-sessao.md).

## Entrega

Medir se um serviço ocioso ou artefato repetido justifica ativação tardia ou cache.

## Critérios de conclusão

- [ ] Comparar startup, memória retida e custo do primeiro uso em duas sessões.
- [ ] Avaliar sessões aquecidas reutilizáveis para o ciclo de desenvolvimento ([AET-082](082-ambientes-de-execucao.md), [AET-088](088-bench-ciclo-dev.md)), sem compartilhar dados entre ambientes.
- [ ] Validar invalidação, concorrência, limpeza e separação dos dados antes de decidir a adoção.

[Referência de escopo](../docs/engineering/validacao.md)
