# AET-076 — Executar um app instalado a partir do container

**Estado** — Em andamento.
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

### Caminho da pasta no M07

A CLI deve reconhecer uma pasta instalada pelo nome do pacote e confirmar sua identidade contra a entrada privada em Application Support. Rejeitar cópias externas, links finais, manifesto divergente, APK alterado e terceiros sem admissão antes de abrir uma sessão. Usar o mesmo caminho de lançamento nos três regimes, preservando a resolução por nome e o volume anterior. Validar com Counter instalado, controle de cópia e alteração em HOME temporário. A separação de dados e caches continua aberta. Não remover runtime de instalações atuais.

### Evidência dirigida de 21/12/2026

Build 102, macOS ARM64, Rust 1.100.1 e Android 15. [Controle de caminho](evidencias/076/managed_path.py) 130420.TKIlr75W. Resolver Counter por pacote e caminho devolveu a mesma Activity, inclusive com barra final. A pasta copiada, o link com e sem barra, o manifesto divergente e o APK adulterado foram recusados em HOME temporário. O pacote voltou a resolver após restaurar os bytes. [Controle de admissão](evidencias/076/pending.py) 130421.NZk1McIq. Notes permaneceu instalado e sem execução nos três regimes, por nome e por pasta, mesmo com outra pasta incompleta. A ausência do SDK agora identifica o pré-requisito antes de publicar arquivos.

`run "<caminho registrado>.aet" --regime quickcore --hold 1 -l` abriu duas vezes o Counter com volume legado. 130422.Wvk3LQVS e 130425.7F4YlWBK apresentaram cinco e oito quadros, respectivamente, com filas drenadas e sem marcador fatal. Isso demonstra reabertura e liberação normal, sem demonstrar a persistência de um valor alterado. Continuam pendentes o stop, a separação entre dados e caches, o crash forçado e o diferencial.

## Estratégia de testes

Integração da CLI headless com a fixture de Activity. Adulteração do container. Crash forçado pela fixture.

## Riscos

Caminhos esperados pelo Android para dados do app. Dependência da questão QA3.

## Limitações

Headless até o M06.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [AET-030](030-inicializacao-sessao.md) · [AET-031](031-activity-headless.md)

### Build 103 · consistência da recusa

Em 21/12/2026, [Notes 13](evidencias/076/pending.py) em HOME temporário, CLI release 132307.MmVm1MHn. Pasta e pacote passam pela mesma verificação de manifesto para aplicativos sem admissão. Recibo íntegro manteve a recusa de admissão nos três regimes. Com o recibo substituído por `{}`, os quatro pares de comando e seletor indicaram manifesto inválido. Nenhum runtime criado. [Inventário](074-instalacao-aet.md) permaneceu consultável. A recusa antecede o lançamento e não demonstra execução do Notes.
