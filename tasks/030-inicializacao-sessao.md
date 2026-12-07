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

A AET-029 localizou a primeira dependência de bootstrap. O supervisor deve possuir o namespace e o endpoint por sessão. A ordem a validar é disponibilizar as propriedades Android e sua notificação, iniciar e autorizar o gerenciador, publicar prontidão e só então liberar o cliente. A mesma posse deve permitir revogar o endpoint e recolher clientes e serviços após encerramento normal, falha parcial ou timeout. A evidência atual localiza a espera do cliente e ainda não demonstra essa composição. [Diagnóstico da AET-029](029-binder-transacao.md#fronteiras-da-implementação)

A projeção de posse e a espera somente leitura já foram verificadas no Bionic com APEX 0004. A entrega da sessão ainda precisa de um publicador que possua os contextos graváveis e notifique os clientes, e do vínculo entre prontidão real, endpoint e política de acesso. [Resultados da AET-029](029-binder-transacao.md#espera-no-serial-e-transporte)
