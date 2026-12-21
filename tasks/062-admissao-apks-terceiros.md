# AET-062 — Validar a admissão de APKs de terceiros

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

**Estado** — Condicional.  
**Dependências** — [AET-020](020-inventario-apk.md), [AET-021](021-diagnostico-doctor.md), [AET-040](040-perfis-e-limites.md), [AET-045](045-expansao-apks-proprios.md), [AET-073](073-assinatura-apk.md), [AET-083](083-politica-de-modos.md).

## Entrega

Avaliar a abertura do recorte público depois de demonstrar isolamento efetivo no host.

## Critérios de conclusão

- [ ] Verificar integridade dos artefatos, perfil de recursos, diagnóstico de incompatibilidade e isolamento efetivo nas fixtures de segurança.
- [ ] Containers AET de terceiros instalados antes desta tarefa continuam com a execução bloqueada até a admissão ([ADR 009](../docs/decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host)).
- [ ] Documentar o perfil admitido, evidência e restrições de suporte na matriz antes de declarar a capacidade.

## Ampliação da instalação (20/12/2026)

A implementação por perfil e identidade acompanha o Pós-M06. Começar pelo preflight autenticado sobre os mesmos bytes, preservando a admissão operacional atual. Seguem instalação persistente, identidade por sessão e validação integrada do confinamento e dos contratos. [Investigação, plano, dependências e matriz](evidencias/062/admissao-generica.md).

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)
