# AET-025 — Provar a primeira chamada JNI

**Estado** — Planejada.  
**Dependências** — [AET-023](023-dex-interpretado.md), [AET-009](009-abi-arm64.md).

## Entrega

Executar uma chamada JNI da fixture DEX para uma biblioteca ARM64 de teste.

## Critérios de conclusão

- [ ] Comparar retorno, erro de resolução e ciclo de vida de referências no mesmo caso.
- [ ] Verificar o caminho de class loader e callback quando exigido pela fixture.

[Referência de escopo](../docs/research/art.md#ordem-das-provas)
