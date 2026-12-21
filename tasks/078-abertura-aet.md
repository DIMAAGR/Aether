# AET-078 — Executar um .aet por duplo clique

**Estado** — Planejada.  
**Dependências** — [AET-076](076-execucao-instalada.md), [AET-077](077-tipos-e-instalador-macos.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Fazer um duplo clique ou `open App.aet` validar o container e iniciar o app, sem launcher.

## Contexto

A execução direta não pode depender do `.app` ([ADR 009](../docs/decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host)).

## Escopo

- Encaminhar o evento de abertura para a execução da [AET-076](076-execucao-instalada.md).
- Política de segunda abertura com sessão ativa: reaproveitar a sessão ou relatar, sem abrir outra.
- Container movido: localizar pela URL do evento e atualizar o índice (bookmark).
- Container copiado: o `instance_id` duplicado é tratado como importação.

## Fora de escopo

Launcher ([AET-079](079-launcher-macos.md)) e identidade no Dock.

## Critérios de aceitação

- [ ] `open App.aet` inicia a sessão da fixture, e o resultado é o mesmo de `aether run`.
- [ ] Um container inválido ou adulterado mostra o diagnóstico e não executa.
- [ ] Abrir de novo com a sessão ativa não cria uma segunda sessão.
- [ ] Mover o container no Finder e abrir funciona. Uma cópia é detectada.

## Estratégia de testes

`open` com raiz temporária. Roteiro manual para o Finder.

## Riscos

Sessão iniciada pelo Aether.app aparece como Aether no Dock (QA7).

## Limitações

Sem janela até o M06.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)
