# AET-009 — Exercitar a fronteira ABI Android e Darwin

**Estado** — Planejada.  
**Dependências** — [AET-008](008-importacao-elf.md).

## Entrega

Medir o comportamento de chamadas ARM64 que atravessam a fronteira do host.

## Critérios de conclusão

- [ ] Comparar argumentos em registradores e na pilha, tipos estreitos e retorno com uma fixture controlada.
- [ ] Testar callback e preservação de estado quando exigidos pelo caminho e listar assinaturas fora do recorte.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
