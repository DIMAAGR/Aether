# AET-049 — Provar Logcat e encaminhamento com autorização

**Estado** — Condicional.  
**Dependências** — [AET-048](048-instalacao-adb.md), [AET-039](039-identidade-e-isolamento-ipc.md).

## Entrega

Expor logs e conexão local apenas para a sessão de desenvolvimento autorizada.

## Critérios de conclusão

- [ ] Verificar leitura do Logcat e encaminhamento do serviço de teste ao cliente autorizado.
- [ ] Negar o acesso a uma sessão distinta e revogar o encaminhamento ao encerrar.

[Referência de escopo](../docs/research/ferramentas-android.md)
