# AET-036 — Validar buffers e sincronização entre processos

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). [Transferência, recusa e liberação de descritores](evidencias/118/README.md#foco-autorização-e-descritores).

[Counter instalado](evidencias/033-counter-host.md) · A janela interativa lê a memória compartilhada via Metal. Cliques e quadros sucessivos observados no APK. O fechamento e a validação entre consumidores têm critérios próprios.

[Prévia do Hello instalado](evidencias/069-hello-host.md) · O primeiro buffer chegou ao AppKit.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · A passagem de buffer do worker ao compositor exige esta prova no M06.

Em 15 dez. 2026, `sh tests/differential/graphics-buffer-macos.sh` passou no M3 (200712.r0qTsEn7). Controle nativo de IOSurface, Metal e memória compartilhada. Ainda falta correlacionar o buffer do APK, as fences e a apresentação com a concessão do consumidor.

**Estado** — Concluída · 2/2 critérios. Produtor autorizado, memória compartilhada, sincronização, recusa cruzada e liberação após perda. [Evidências e regressão](evidencias/118/lote-m06.md) · Aprovada.
**Dependências** — [Preparação da AET-069](069-fixture-visual-probe.md#preparação) e necessidade demonstrada pelo backend ou pela fixture.

## Entrega

Obrigatória antes de aprovar qualquer apresentação com buffers entre processos. Validar referências, stride, formato, autorização, fences de aquisição e liberação e recusa de callbacks após revogação.

## Critérios de conclusão

- [x] Medir propriedade, formato, sincronização e liberação de buffers, inclusive após falha.
- [x] Conferir um caso de acesso permitido e rejeitar um consumidor sem autorização.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## [Retomada gráfica de 16/12/2026](evidencias/118/retomada.md)

Os recibos do Metal foram correlacionados com a fila, o PID, a camada e o buffer anterior de cada apresentação principal. A validação de camadas auxiliares segue parcial.

[Painel de seleção do Input](evidencias/118/painel.md) · Dois buffers RGBA apresentados sobre a superfície principal, com retirada, conferência de pixels e foco preservado no campo Android.

[Redimensionamento contínuo](evidencias/118/resize.md) · O Layout recalculou o conteúdo no quadrado, na paisagem e no retorno ao retrato. A densidade do display permaneceu fixa.
