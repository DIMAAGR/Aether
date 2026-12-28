# AET-239 · Trabalhos agendados

**Marco:** M07.5 · **Decisão:** [ADR 118](../docs/decisions/decisoes.md#adr-118--trabalhos-agendados-rodam-com-o-app-aberto) · **Origem:** [AET-238](238-papel-de-loja.md)

## Objetivo

`JobScheduler` executa os trabalhos do app aberto, para downloads e sincronização por WorkManager e por lojas.

## Critérios

- [x] `schedule`, `cancel`, consulta de pendentes e motivo, com as recusas do Android 15 r1.
- [x] Serviço ligado, `startJob`, `jobFinished`, `stopJob` e nova tentativa com espera crescente.
- [ ] Atraso, prazo, período, rede e carga respeitados.
- [ ] Limite de 150 trabalhos por app e de execuções ao mesmo tempo.
- [ ] Processo do serviço que morre não prende o trabalho.
- [x] A Play Store baixa por ele ([evidência](evidencias/238/README.md)).
- [ ] O AntennaPod baixa por ele.
- [x] Abertura e memória de cinco apps comparadas com a versão anterior, sem diferença além da variação. [Medição](evidencias/238/README.md#custo-na-abertura).
- [ ] CPU dos apps já Perfect comparada com a versão anterior.
- [ ] Casos na suíte diferencial.

## Fora

App fechado, gatilho por conteúdo, `JobWorkItem`, trabalho pedido pelo usuário e notificação ligada ao trabalho.
