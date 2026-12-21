# AET-076 — Executar um app instalado a partir do container

**Estado** — Planejada.  
**Dependências** — [AET-074](074-instalacao-aet.md), [AET-082](082-ambientes-de-execucao.md), [AET-083](083-politica-de-modos.md), [AET-031](031-activity-headless.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Executar `aether run <pacote | App.aet>` e `aether stop` usando o container como ambiente persistente.

## Contexto

A sessão do M05 roda em ambiente descartável ([AET-082](082-ambientes-de-execucao.md)). Esta tarefa troca a raiz de dados pela do container, sem criar outro caminho de execução. Ela segue o [ADR 007](../docs/decisions/decisoes.md#adr-007--composição-de-capacidades-por-sessão) e o [QGK](../docs/architecture/qgk.md).

## Escopo

- Validar o container antes de executar ([AET-072](072-especificacao-aet.md)).
- Aplicar a política ([AET-083](083-politica-de-modos.md)).
- Segurar a trava compartilhada durante a sessão.
- Mapear o armazenamento do app (arquivos, bancos e preferências) para `data/` e os caches para `runtime/`.
- Carregar as bibliotecas do próprio APK quando estiverem sem compressão e alinhadas, ou de `native/`.
- Reaproveitar o inventário gravado na instalação.

## Fora de escopo

Janela (M06), duplo clique ([AET-078](078-abertura-aet.md)) e isolamento entre containers, que é validado pela [AET-039](039-identidade-e-isolamento-ipc.md) e pela [AET-062](062-admissao-apks-terceiros.md).

## Critérios de aceitação

- [ ] Duas execuções seguidas da fixture: o dado gravado na primeira é lido na segunda.
- [ ] Apagar `runtime/` não muda o resultado.
- [ ] `stop`, saída normal e crash do app liberam a trava, e a próxima execução funciona.
- [ ] Um APK adulterado dentro do container é recusado antes de qualquer código do app.
- [ ] Um container de terceiro é recusado até a admissão, com diagnóstico.
- [ ] A mesma fixture também roda sem container, em ambiente descartável, com o mesmo resultado funcional.

## Estratégia de testes

Integração da CLI headless com a fixture de Activity. Adulteração do container. Crash forçado pela fixture.

## Riscos

Caminhos esperados pelo Android para dados do app. Dependência da questão QA3.

## Limitações

Headless até o M06.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [AET-030](030-inicializacao-sessao.md) · [AET-031](031-activity-headless.md)
