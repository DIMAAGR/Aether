# AET-039 — Validar identidade e isolamento entre duas sessões

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · O isolamento gráfico é obrigatório também na rota upstream.

**Estado** — Em andamento.
**Dependências** — [AET-029](029-binder-transacao.md) e [AET-038](038-isolamento-arquivos-e-rede.md) para a etapa headless. Concessão de superfície da AET-032 e AET-033 para os controles gráficos.

## Isolamento headless

[Lote integrado do M05](evidencias/030-lote.md) · Aprovada a etapa headless. Permanecem as provas de dois consumidores no mesmo ambiente e de isolamento gráfico.

- [x] [Identidade por ambiente no M05](../docs/research/identidade-ambiente.md) · Repetir appId em dois ambientes do mesmo usuário do host e recusar cruzamento de autorização, chaves, descritores e callbacks após reativação.

## Entrega

Exercitar identidade convidada e credenciais do transporte com duas sessões distintas.

- [ ] No mesmo ambiente, dois consumidores compartilham apenas capacidades autorizadas. Cancelar ou encerrar um preserva o outro. Reativar exige nova admissão.

## Isolamento gráfico

- [ ] Provar isolamento da autoridade composta do M06 com tentativas cruzadas de foco, alteração de camada e reutilização de token após revogação.
- [ ] Confirmar que a identidade usada para autorizar a operação vem da sessão verificada.
- [ ] Negar acesso a dados, recursos e IPC da outra sessão e conferir a limpeza após falha.
- [ ] No M06, correlacionar identidade do app e da sessão ao entregar entrada, possuir memória e superfícies, revogar acessos e encerrar ou falhar uma sessão sem alterar a outra. Repetir com duas instâncias do mesmo APK e dois APKs diferentes.

[Referência de escopo](../docs/engineering/validacao.md)

## Histórico anterior ao lote integrado

A sessão do [compositor](130-consolidacao-qgk.md#compositor--espera-por-revogação) retirou duas camadas enquanto outra concluiu a liberação normal. O [teste de VSync](../src/subsystems/android/display/vsync.rs) exercita dois consumidores, saída independente e outra sessão ativa. As [três tentativas em cópias do volume](evidencias/130-wallpaper.md) não constituem dois ambientes provisionados. Para a prova integral ainda faltam duas autoridades de armazenamento independentes, repetição do mesmo appId e os testes cruzados de tokens, dados e IPC.

[Prova concorrente pela CLI](evidencias/030-cli.md#veredito-após-encerramento) · Reprovados três pares por exceção de prioridade. Os dois volumes com appId 10009 e prioridade herdada normal passaram juntos com sobreposição de 522 ms. Faltam as negativas cruzadas no transporte real e a prova de consumidores distintos dentro de um único ambiente.

[Counter em duas janelas](evidencias/033-counter-host.md#duas-janelas-e-configuração-tardia-de-volume) · Duas instalações do mesmo pacote exibiram valores independentes. A primeira recebeu entrada após o encerramento da segunda. Uma falha na verificação de volume invalidou o par. Faltam repetição integrada, pacotes distintos e controles negativos cruzados.

## [Retomada gráfica de 16/12/2026](evidencias/118/retomada.md)

Os pares usam volumes distintos. A retomada de A após a perda de B não cobre tentativas cruzadas com tokens revogados nem o compartilhamento no mesmo ambiente.
