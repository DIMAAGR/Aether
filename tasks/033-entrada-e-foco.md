# AET-033 — Entregar clique, foco e fechamento à Activity

**Estado** — Planejada.  
**Dependências** — [AET-032](032-superficie-2d-macos.md).

## Entrega

Conectar eventos de janela e entrada do host ao app da fixture.

## Critérios de conclusão

- [ ] Um clique atualiza o conteúdo exibido e trocar foco ou escala preserva a interação esperada.
- [ ] Fechar a janela encerra a sessão e os recursos iniciados, com evidência na matriz.
- [ ] Traduzir entrada real do host para eventos Android dentro da janela e da sessão autorizadas. Conferir ordem dos eventos, coordenadas em duas escalas, perda e recuperação de foco, cancelamento e fechamento, incluindo um caso negativo de entrega para sessão sem foco ou já encerrada. [Host Native First](../docs/compatibility/host-native-first.md)
- [ ] Executar duas instâncias do mesmo APK Counter com contadores distintos, encerrar uma e confirmar continuidade e foco na outra. Repetir com APKs distintos e falha de uma sessão. Correlacionar entrada e foco com identidade de sessão, buffers e memória, e conferir revogação de recursos. [AET-039](039-identidade-e-isolamento-ipc.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
