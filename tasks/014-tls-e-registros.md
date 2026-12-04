# AET-014 — Validar TLS e registradores do convidado

**Estado** — Planejada.  
**Dependências** — [AET-009](009-abi-arm64.md), [AET-012](012-bionic-e-linker.md).

## Entrega

Verificar o estado por thread de Bionic e as transições entre código convidado e host.

## Critérios de conclusão

- [ ] Demonstrar valores de TLS independentes em duas threads e preservação do contexto necessário nos callbacks.
- [ ] Registrar dependências de ponteiro de thread e de x18 separadamente e testar criação e encerramento das threads.

[Referência de escopo](../docs/research/art.md)
