# AET-064 — Comparar cenários equivalentes entre runtimes

**Estado** — Condicional.  
**Dependências** — [AET-042](042-bench-arm64.md), [AET-043](043-bench-sessao.md).

## Entrega

Realizar uma comparação apenas para cenários e configurações equivalentes em runtimes que executem a mesma fixture.

## Critérios de conclusão

- [ ] Reportar saída, tempos, dispersão e memória observável, com plataforma, versão e dependências explícitas.
- [ ] Incluir o Android Emulator oficial entre os runtimes comparados, com imagem, aceleração e versão registradas. O ciclo de desenvolvimento é medido na [AET-088](088-bench-ciclo-dev.md).
- [ ] Identificar diferenças de host ou modo de execução que impeçam comparação direta.

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)
