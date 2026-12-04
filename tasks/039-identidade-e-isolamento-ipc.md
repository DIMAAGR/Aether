# AET-039 — Validar identidade e isolamento entre duas sessões

**Estado** — Planejada.  
**Dependências** — [AET-029](029-binder-transacao.md), [AET-038](038-isolamento-arquivos-e-rede.md).

## Entrega

Exercitar identidade convidada e credenciais do transporte com duas sessões distintas.

## Critérios de conclusão

- [ ] Confirmar que a identidade usada para autorizar a operação vem da sessão verificada.
- [ ] Negar acesso a dados, recursos e IPC da outra sessão e conferir a limpeza após falha.

[Referência de escopo](../docs/engineering/validacao.md)
