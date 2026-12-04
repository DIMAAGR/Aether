# AET-023 — Executar uma classe DEX com ART interpretado

**Estado** — Planejada.  
**Dependências** — [AET-014](014-tls-e-registros.md), [AET-015](015-contratos-linux-memoria.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md), [AET-018](018-dependencias-de-syscall.md), [AET-022](022-artefatos-art.md).

## Entrega

Rodar a fixture com dalvikvm64 em modo interpretado e sem salvamento de perfis.

## Critérios de conclusão

- [ ] Comparar no Mac e no Android de referência a saída, status e comportamento de uma exceção controlada.
- [ ] Registrar coletor e imagem de boot observados e a primeira dependência ausente. Se o caminho exigir uma syscall direta, vincular a evidência da prova AET-019.

[Referência de escopo](../docs/research/art.md#ordem-das-provas)
