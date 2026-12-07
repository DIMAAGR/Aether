# AET-030 — Compor uma sessão Android mínima

**Estado** — Planejada.  
**Dependências** — [AET-028](028-inventario-framework.md), [AET-029](029-binder-transacao.md).

## Entrega

Inicializar somente os componentes observados no caminho da fixture.

## Critérios de conclusão

- [ ] Registrar a ordem de inicialização e provar encerramento e limpeza em execução normal, falha parcial e timeout.
- [ ] Demonstrar que a fixture alcança a etapa esperada sem inicialização global de uma imagem Android.
- [ ] Compor os componentes upstream e as operações do host de forma estática, com autorização e posse por sessão. Registrar os componentes necessários ao recorte, provar encerramento e revogação em falha parcial e timeouts e verificar que a mesma composição funciona sem frontend gráfico. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
