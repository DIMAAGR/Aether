# AET-003 — Validar diagnósticos e contenção de falhas

**Estado** — Planejada.  
**Dependências** — [AET-002](002-execucao-elf-minima.md).

## Entrega

Evidência reproduzível de que a CLI distingue entradas fora do recorte de falhas durante a execução e relata os resultados pelo terminal.

## Critérios de conclusão

- [ ] Confirmar que ELF truncado, ABI errada e ELF compatível somente com 4 KiB são rejeitados antes da execução, com diagnósticos distintos.
- [ ] Confirmar que uma falha controlada encerra somente o filho e que a CLI reporta o encerramento.
- [ ] Repetir o caso válido e registrar resultados, limitações e referência na matriz de compatibilidade.

[Plano de validação](../docs/engineering/validacao.md) · [Matriz de compatibilidade](../docs/compatibility/matriz.md)
