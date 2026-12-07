# AET-031 — Conferir o ciclo de vida da Activity sem janela

**Estado** — Planejada.  
**Dependências** — [AET-030](030-inicializacao-sessao.md).

## Entrega

Provar lançamento e callbacks da Activity antes da integração gráfica.

## Critérios de conclusão

- [ ] Comparar callbacks relevantes e retorno da fixture com o Android de referência.
- [ ] Registrar divergências de framework, recursos ou serviços e identificar sua origem.
- [ ] Usar o APK e os eventos da AET-027 para comparar contexto, recursos, entrega de Intent, callbacks, finish e encerramento. A prova headless deve exercitar os contratos de sessão e registrar a resposta das dependências visuais e de serviço requeridas pelo framework. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
