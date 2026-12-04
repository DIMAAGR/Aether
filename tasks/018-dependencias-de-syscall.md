# AET-018 — Inventariar syscalls exigidas pela primeira carga real

**Estado** — Planejada.  
**Dependências** — [AET-012](012-bionic-e-linker.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md).

## Entrega

Identificar os pontos em que o runtime exige semântica Linux além das importações resolvidas.

## Critérios de conclusão

- [ ] Classificar chamadas por símbolo e instruções diretas observadas na fixture, com efeito e origem.
- [ ] Registrar quais casos são necessários, quais são representáveis no host e o critério para uma prova adicional.

[Referência de escopo](../docs/research/art.md)
