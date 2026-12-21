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

**Etapa C, build 89.** O recorte de preflight autenticado está implementado e verificado localmente. `aether install --preflight <apk>` apresenta o perfil visual estático e o reconhecimento pelo registro. Notes e OpenCalc receberam perfil compatível com registro pendente, inclusive OpenCalc sob nome arbitrário. `install --check` manteve a recusa de ambos. A validação Rust agrupada e os controles de CLI estão registrados na [evidência do recorte](evidencias/062/preflight-c.md). Os critérios oficiais permanecem abertos para a instalação persistente, identidade por sessão e validação integrada D/F.

**Etapa C, recorte seguinte.** A instalação autenticada persistente sem concessão de execução tem [plano técnico e matriz de controles](evidencias/062/instalacao-persistente-plano.md). A implementação reaproveita o instalador nativo, volume e estado de pacotes. [Recorte C](evidencias/062/instalacao-persistente-c.md): 810 testes agrupados de biblioteca, 25 ignorados, Clippy nos dois perfis, todos exit 0. Os quatro testes novos de perfil, recibo, rollback e recusa de certificado da imagem passaram. O [instrumento proposto](evidencias/062/installation_cases.py) prepara um APK próprio com pacote externo à tabela pinada, versões e signatários de teste. A prova de instalação via CLI aguarda build 91. A [investigação de identidade de sessão e Settings persistente](evidencias/062/identidade-sessao-investigacao.md) prepara o recorte seguinte, mantendo o confinamento integrado como condição de admissão operacional.

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)
