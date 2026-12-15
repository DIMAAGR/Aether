# AET-039 — Validar identidade e isolamento entre duas sessões

**Estado** — Planejada.  
**Dependências** — [AET-029](029-binder-transacao.md), [AET-038](038-isolamento-arquivos-e-rede.md), [AET-119](119-substituicao-seletiva-componentes.md).

## Entrega

Exercitar identidade convidada e credenciais do transporte com duas sessões distintas.

## Critérios de conclusão

- [ ] Provar isolamento da autoridade nativa da AET-119 com tentativas cruzadas de foco, alteração de camada e reutilização de token após revogação.
- [ ] Confirmar que a identidade usada para autorizar a operação vem da sessão verificada.
- [ ] Negar acesso a dados, recursos e IPC da outra sessão e conferir a limpeza após falha.
- [ ] No M06, correlacionar identidade do app e da sessão ao entregar entrada, possuir memória e superfícies, revogar acessos e encerrar ou falhar uma sessão sem alterar a outra. Repetir com duas instâncias do mesmo APK e dois APKs diferentes.

[Referência de escopo](../docs/engineering/validacao.md)
