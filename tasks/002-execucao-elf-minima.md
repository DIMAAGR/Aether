# AET-002 — Carregar e chamar uma função ARM64 pela CLI

**Estado** — Planejada.  
**Dependências** — [AET-001](001-fixture-elf-arm64.md).

## Entrega

A CLI em Rust carrega a fixture controlada no macOS ARM64, resolve seu símbolo exportado e chama a função em um processo filho.

## Critérios de conclusão

- [ ] Validar formato, segmentos e alinhamento antes de criar mapeamentos.
- [ ] Confirmar as proteções finais de memória e W^X durante a prova.
- [ ] Executar a função no processo filho e obter pela CLI os dois retornos definidos na fixture.
- [ ] Registrar o comando, a configuração do host e os resultados observados.

[Fronteira de memória](../docs/architecture/arquitetura.md#fronteira-de-memória) · [Decisões arquiteturais](../docs/decisions/decisoes.md)
