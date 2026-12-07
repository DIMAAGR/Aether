# AET-030 — Compor uma sessão Android mínima

**Estado** — Em andamento.
**Dependências** — [AET-028](028-inventario-framework.md), [AET-029](029-binder-transacao.md).

## Entrega

Inicializar somente os componentes observados no caminho da fixture.

## Critérios de conclusão

- [ ] Registrar a ordem de inicialização e provar encerramento e limpeza em execução normal, falha parcial e timeout.
- [ ] Demonstrar que a fixture alcança a etapa esperada sem inicialização global de uma imagem Android.
- [ ] Compor os componentes upstream e as operações do host de forma estática, com autorização e posse por sessão. Registrar os componentes necessários ao recorte, provar encerramento e revogação em falha parcial e timeouts e verificar que a mesma composição funciona sem frontend gráfico. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

A AET-029 localizou a primeira dependência de bootstrap. O supervisor deve possuir o namespace e o endpoint por sessão. A ordem a validar é disponibilizar as propriedades Android e sua notificação, iniciar e autorizar o gerenciador, publicar prontidão e só então liberar o cliente. A mesma posse deve permitir revogar o endpoint e recolher clientes e serviços após encerramento normal, falha parcial ou timeout. A evidência atual localiza a espera do cliente e ainda não demonstra essa composição. [Diagnóstico da AET-029](029-binder-transacao.md#fronteiras-da-implementação)

A projeção de posse, a espera somente leitura e a atualização host de uma propriedade existente já foram verificadas no Bionic com APEX 0004. A prova notifica separadamente o leitor da propriedade e o leitor do serial global. A entrega da sessão ainda precisa compor o publicador no supervisor e vincular prontidão real, endpoint e política de acesso. [Resultados da AET-029](029-binder-transacao.md#publicação-e-notificação-de-propriedade-existente)

A AET-029 completou a composição de diagnóstico com propriedade isolada, Service Manager, autoridade Binder, provedor e cliente. O Binder Probe chegou à etapa prevista com os mesmos artefatos da referência. A composição estática da sessão agora precisa verificar admissão do APK da AET-027, ordem de criação e limpeza na inicialização parcial, no timeout e na execução normal. O provedor de ping da prova não fornece o Activity Manager. [Recorte validado](029-binder-transacao.md#prontidão-e-binder-probe-gerenciado)
