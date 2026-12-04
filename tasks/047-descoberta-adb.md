# AET-047 — Provar descoberta ADB e autorização

**Estado** — Condicional.  
**Dependências** — [AET-039](039-identidade-e-isolamento-ipc.md), [AET-046](046-logs-reset-e-estados.md), [AET-083](083-politica-de-modos.md), [AET-084](084-inventario-adb-flutter.md).  
**Marco** — [M10 · Developer Workflow](../docs/roadmap/roadmap.md#provas-incrementais)

## Entrega

Investigar o subconjunto do ADB que identifica uma sessão de desenvolvimento autorizada.

## Critérios de conclusão

- [ ] Uma versão registrada do SDK descobre a sessão e consulta as propriedades necessárias.
- [ ] Uma sessão não autorizada e uma operação fora do perfil recebem negação ou diagnóstico.
- [ ] A escolha entre reaproveitar o `adbd` upstream e um endpoint próprio (questão QA10 de [Aplicativos](../docs/architecture/aplicativos.md#9-questões-abertas)) fica registrada com a evidência do inventário da [AET-084](084-inventario-adb-flutter.md).
- [ ] A autorização por chave segue a política do modo Developer ([AET-083](083-politica-de-modos.md)) e não habilita nada no modo Consumer.

[Referência de escopo](../docs/research/ferramentas-android.md)
