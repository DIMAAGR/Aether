# AET-082 — Compor ambientes descartáveis, reutilizáveis e persistentes

**Estado** — Planejada.  
**Dependências** — [AET-030](030-inicializacao-sessao.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Separar a sessão da raiz de dados do app. A mesma composição precisa funcionar com ambiente descartável, reutilizável ou persistente, para o app rodar sem instalação quando o contexto permitir.

## Contexto

O [ADR 010](../docs/decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime) exige que o runtime não dependa do container. A automação precisa de ambientes descartáveis, e o desenvolvimento, de reutilizáveis.

## Escopo

- **Tipo de ambiente** passado explicitamente à sessão da [AET-030](030-inicializacao-sessao.md).
- **Descartável:** apagado ao fim e em qualquer encerramento, por limpeza no supervisor ou na próxima inicialização.
- **Reutilizável:** nomeado e reaproveitado entre sessões.
- **Persistente:** apenas a interface que a [AET-076](076-execucao-instalada.md) usará.
- **Comando:** `aether run app.apk [--env <nome> | --ephemeral]`.

## Fora de escopo

Container AET, reaproveitamento de sessões quentes ([AET-044](044-ativacao-e-cache.md)) e ADB.

## Critérios de aceitação

- [ ] A fixture roda em ambiente descartável, e nada resta no disco depois da saída normal, de um crash e de um timeout.
- [ ] Em ambiente reutilizável, o dado gravado persiste entre duas sessões. Um reset por ambiente o remove ([AET-046](046-logs-reset-e-estados.md)).
- [ ] Dois ambientes simultâneos do mesmo app não compartilham dados.

## Estratégia de testes

Integração headless. Verificação do disco antes e depois. Encerramentos forçados.

## Riscos

Limpeza após `SIGKILL` depende da recuperação na próxima inicialização ([QGK §15](../docs/architecture/qgk.md#15-evidências-encontradas-no-código)).

## Limitações

Isolamento real entre ambientes depende da [AET-039](039-identidade-e-isolamento-ipc.md).

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)
