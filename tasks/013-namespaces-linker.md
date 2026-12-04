# AET-013 — Testar namespaces e visibilidade do linker

**Estado** — Condicional.  
**Dependências** — [AET-012](012-bionic-e-linker.md).

## Entrega

Exercitar o primeiro caso que exigir isolamento de símbolos ou bibliotecas por namespace.

## Critérios de conclusão

- [ ] Resolver dois arquivos de mesmo SONAME no escopo esperado e rejeitar um símbolo ou caminho fora do namespace permitido.
- [ ] Registrar a dependência Android que motivou a prova e o comportamento de referência.

[Referência de escopo](../docs/research/art.md)
