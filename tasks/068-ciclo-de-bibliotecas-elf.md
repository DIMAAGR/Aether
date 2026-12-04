# AET-068 — Validar inicialização e finalização de bibliotecas ELF

**Estado** — Condicional.

**Dependências** — [AET-008](008-importacao-elf.md).

## Entrega

Uma prova com bibliotecas próprias que declarem dependências e exercitem inicializadores ou finalizadores, quando esses contratos forem exigidos pelo caminho nativo.

## Critérios de conclusão

- [ ] Registrar as dependências declaradas em `DT_NEEDED` e comparar com Android a resolução e a ordem dos inicializadores exigidos.
- [ ] Exercitar o finalizador nos casos suportados e comparar o encerramento e a liberação de recursos com a referência.
- [ ] No caso de dependência ausente, relatar a causa sem apresentar inicialização concluída.

[Marcos do Aether Probe](../docs/roadmap/roadmap.md#provas-incrementais)
