# AET-033 — Entregar clique, foco e fechamento à Activity

**Estado** — Planejada.  
**Dependências** — [AET-032](032-superficie-2d-macos.md), [AET-119](119-substituicao-seletiva-componentes.md).

## Entrega

Conectar eventos de janela e entrada do host ao app da fixture.

## Critérios de conclusão

- [ ] Validar continuidade de identidade e geração da AET-119 entre clique, foco, confirmação do evento, fechamento e retirada do canal.
- [ ] Um clique físico atualiza o Counter pelo APK. Verificar teclado, seleção, redimensionamento e mudança de escala, preservando coordenadas, foco e cancelamento.
- [ ] Fechar a janela retira seu consumidor. Só o último consumidor pode liberar a infraestrutura comum. Validar a semântica de finish da Activity e a retirada após falha.
- [ ] Traduzir entrada real do host para eventos Android dentro da janela e da sessão autorizadas. Conferir ordem dos eventos, coordenadas em duas escalas, perda e recuperação de foco, cancelamento e fechamento, incluindo um caso negativo de entrega para sessão sem foco ou já encerrada. [Host Native First](../docs/compatibility/host-native-first.md)
- [ ] Executar duas instâncias do mesmo APK Counter com contadores distintos, encerrar uma e confirmar continuidade e foco na outra. Repetir com APKs distintos e falha de uma sessão. Correlacionar entrada e foco com identidade de sessão, buffers e memória, e conferir revogação de recursos. [AET-039](039-identidade-e-isolamento-ipc.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
