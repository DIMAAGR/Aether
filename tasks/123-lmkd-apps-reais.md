# AET-123 — Completar o `lmkd` com apps reais

**Estado** — Planejada.

**Dependências** — [AET-031](031-activity-headless.md), [AET-122](122-lmkd-rust.md).

**Origem** — Decisão do mantenedor em 10 dez. 2026: manter registrado o trabalho restante até completar o escopo definitivo do `lmkd`. [ADR 028](../docs/decisions/decisoes.md#adr-028--lmkd-da-sessão-em-rust-e-serviços-ligados-ao-kernel-linux)

## Entrega

A [AET-122](122-lmkd-rust.md#resultado) entregou o `lmkd` da sessão e o comparou com o original usando processos de teste. Esta tarefa conclui o que só pode ser provado com apps em execução.

## Critérios de conclusão

- [ ] Encerrar um app de fundo por pressão e conferir a reação do ActivityManager ao aviso, com o app visível preservado.
- [ ] Medir o footprint de sessões com apps e calibrar piso, limite e ganho mínimo. Hoje são provisórios: 1/8, 1/2 e 1/256 da memória do Mac.
- [ ] Permitir configurar esses limites por ambiente.
- [ ] Coordenar sessões simultâneas. Hoje cada uma decide sozinha, e o mesmo aviso do Mac pode encerrar processos em todas.
- [ ] Observar ao menos uma vez os níveis de atenção e crítico do macOS sem roteiro.
- [ ] Enviar o nome do app nas estatísticas. Hoje sai o papel do processo.
- [ ] Atender a `--reinit` e `--boot_completed`, se a sessão passar a ter os gatilhos do init.
- [ ] Gravar o evento `killinfo`, se a sessão passar a ter o `logd`.
- [ ] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md).
