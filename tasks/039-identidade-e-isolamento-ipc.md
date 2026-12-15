# AET-039 — Validar identidade e isolamento entre duas sessões

**Estado** — Planejada.  
**Dependências** — [AET-029](029-binder-transacao.md), [AET-038](038-isolamento-arquivos-e-rede.md), [AET-119](119-substituicao-seletiva-componentes.md).

- [ ] [Identidade por ambiente no M05](../docs/research/identidade-ambiente.md) · Repetir appId em dois ambientes do mesmo usuário do host e recusar cruzamento de autorização, chaves, descritores e callbacks após reativação.

## Entrega

Exercitar identidade convidada e credenciais do transporte com duas sessões distintas.

## Critérios de conclusão

- [ ] Provar isolamento da autoridade nativa da AET-119 com tentativas cruzadas de foco, alteração de camada e reutilização de token após revogação.
- [ ] Confirmar que a identidade usada para autorizar a operação vem da sessão verificada.
- [ ] Negar acesso a dados, recursos e IPC da outra sessão e conferir a limpeza após falha.
- [ ] No M06, correlacionar identidade do app e da sessão ao entregar entrada, possuir memória e superfícies, revogar acessos e encerrar ou falhar uma sessão sem alterar a outra. Repetir com duas instâncias do mesmo APK e dois APKs diferentes.

[Referência de escopo](../docs/engineering/validacao.md)

## Evidência parcial da consolidação

A sessão do [compositor](130-consolidacao-qgk.md#compositor--espera-por-revogação) retirou duas camadas enquanto outra concluiu a liberação normal. O [teste de VSync](../src/subsystems/android/display/vsync.rs) exercita dois consumidores, saída independente e outra sessão ativa. As [três tentativas em cópias do volume](evidencias/130-wallpaper.md) não constituem dois ambientes provisionados. Para a prova integral ainda faltam duas autoridades de armazenamento independentes, repetição do mesmo appId e os testes cruzados de tokens, dados e IPC.
