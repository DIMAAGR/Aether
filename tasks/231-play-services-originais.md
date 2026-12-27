# AET-231 — Play Services original como provedor sem privilégio

**Marco:** M07.5 · **Estado:** Planejada, aguarda o [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps) · **Depende de:** AET-228, AET-229, AET-230, AET-201, AET-234, AET-235

**Objetivo.** Provar se os componentes originais funcionam como apps comuns.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md).

**Hoje.** O provedor é o microG, padrão provisório. O Play Services original é recusado por `sharedUserId` e por rotação de assinatura. [Evidências](evidencias/231/README.md).

## Trabalho

- Admitir rotação válida no laboratório.
- Abrir Services Framework e Play Services com UID e dados separados.
- Registrar cada recusa de permissão e decidir por contrato, sem tratamento por nome de pacote.
- Provar módulos Dynamite com W^X preservado.
- Uma escolha de provedor por ambiente, com troca avisada.
- Preencher a [matriz entre Vanilla, microG e original](../docs/research/comparativo-provedores-google.md).
- Começar pelos três componentes do MindTheGapps para Android 15, quando o download for autorizado.

## Critérios

- [ ] Etapas separadas: inicia, fica estável, responde a um app próprio, conta e token.
- [ ] Log sem falha fatal, conforme o ADR 084.
- [ ] Recusa por certificação é registrada como resultado, sem contorno.
- [ ] Matriz completa com compatibilidade, memória, processador, início, autenticação e segundo plano, com 1, 2 e 4 apps.
- [ ] App sem Google sem piora mensurável com o provedor instalado.
- [ ] Nenhum processo do provedor sem pedido em curso.
- [ ] Conta só com autorização do mantenedor. Nenhum e-mail ou token nos registros.
- [ ] Negativos: outro signatário, linhagem inválida, dois provedores e app sem relação lendo dados do provedor.
- [ ] Exposição no Aether Settings avaliada. A tela é da AET-232.

## Risco e reversão

Maior incerteza do conjunto. Pode terminar como incompatível. Reversão: manter o microG.
