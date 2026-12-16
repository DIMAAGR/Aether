# AET-033 — Entregar clique, foco e fechamento à Activity

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md).

[Counter instalado](evidencias/033-counter-host.md) · A janela interativa lê a memória compartilhada via Metal. Cliques e quadros sucessivos observados no APK. O [controle de seleção no Input](evidencias/033-counter-host.md#edição-no-input) copiou uma palavra entre campos. O fechamento e a validação entre consumidores têm critérios próprios.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Usar o foco Rust existente e comprovar entrega e retirada por geração.

**Estado** — Concluída · 5/5 critérios. Clique real, símbolos, seleção, foco, resize, fechamento e continuidade em pares. [Evidências e regressão](evidencias/118/lote-m06.md) · Aprovada.
**Dependências** — [AET-032](032-superficie-2d-macos.md) com concessão de superfície verificada.

[Retirada com canal de entrada saturado](evidencias/118/README.md#revogação-durante-saturação-da-entrada) · Controle isolado do supervisor aprovado. Naquela etapa faltava provar a retirada independente com dois APKs gráficos. Ver [pares e recuperação](evidencias/118/lote-m06.md).

[Fechamento e redimensionamento antes do primeiro quadro](evidencias/118/primeiro-quadro.md) · AET-032, AET-033 e AET-132.

## Entrega

Conectar eventos de janela e entrada do host ao app da fixture.

## Critérios de conclusão

- [x] Validar continuidade de identidade e geração da janela entre clique, foco, confirmação do evento, fechamento e retirada do canal.
- [x] Um clique físico atualiza o Counter pelo APK. Verificar teclado, seleção, redimensionamento e mudança de escala, preservando coordenadas, foco e cancelamento.
- [x] Fechar a janela retira seu consumidor. Só o último consumidor pode liberar a infraestrutura comum. Validar a semântica de finish da Activity e a retirada após falha.
- [x] Traduzir entrada real do host para eventos Android dentro da janela e da sessão autorizadas. Conferir ordem dos eventos, coordenadas em duas escalas, perda e recuperação de foco, cancelamento e fechamento, incluindo um caso negativo de entrega para sessão sem foco ou já encerrada. [Host Native First](../docs/compatibility/host-native-first.md)
- [x] Executar duas instâncias do mesmo APK Counter com contadores distintos, encerrar uma e confirmar continuidade e foco na outra. Repetir com APKs distintos e falha de uma sessão. Correlacionar entrada e foco com identidade de sessão, buffers e memória, e conferir revogação de recursos. [AET-039](039-identidade-e-isolamento-ipc.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## [Retomada gráfica de 16/12/2026](evidencias/118/retomada.md)

O Counter A voltou a receber entrada após a retirada de B. A janela auxiliar do Input passou na prova de composição.

[Painel de seleção do Input](evidencias/118/painel.md) · Dois buffers RGBA apresentados sobre a superfície principal, com retirada, conferência de pixels e foco preservado no campo Android.

[Redimensionamento contínuo](evidencias/118/resize.md) · O Layout recalculou o conteúdo no quadrado, na paisagem e no retorno ao retrato. A densidade do display permaneceu fixa.
