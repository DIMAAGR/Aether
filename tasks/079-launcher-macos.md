# AET-079 — Gerar um launcher .app para um app instalado

[Build 101 · pasta, ícone e lançamento pelo bundle](evidencias/062/cli-isolada-e-launcher.md) · [ADR 093](../docs/decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos). Implementação parcial.

**Estado** — Em andamento.
**Dependências** — [AET-078](078-abertura-aet.md), [AET-033](033-entrada-e-foco.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Gerar por padrão um `.app` que inicia o app instalado com nome, ícone e identidade próprios no Finder, Dock, Spotlight e Launchpad.

## Contexto

O launcher é integração, não execução ([ADR 009](../docs/decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host)). As hipóteses de identificador, assinatura e Dock estão em [Aplicativos §5](../docs/architecture/aplicativos.md#5-integração-com-o-macos).

## Escopo

- **Info.plist:** identificador derivado do pacote, nome, versão e `instance_id`.
- **Stub:** localiza o Aether pelo identificador de bundle e o container pelo índice, com o caminho só como dica.
- **Ícone:** convertido do app.
- **Assinatura ad-hoc local.**
- **Ciclo de vida:** regenerado na atualização e removido na desinstalação.
- **Publicação padrão no instalador.**
- **Decisão do processo dono da janela (QA7).**

## Fora de escopo

Distribuição do launcher, notarização e catálogo.

## Critérios de aceitação

- [ ] O duplo clique no launcher abre a janela do app, e o Dock mostra o nome e o ícone do app, não os do Aether.
- [ ] Apagar o launcher não afeta o container nem a execução por `.aet`.
- [ ] Um launcher com container ausente mostra o erro e a ação de reinstalar.
- [ ] O launcher continua funcionando depois que o Aether.app é movido de pasta (localização por identificador).
- [ ] `codesign --verify` passa no launcher gerado, e `mdfind` o encontra depois da indexação.

## Estratégia de testes

Geração em diretório temporário, `codesign` e `plutil` automatizados. Dock e Spotlight por roteiro manual com evidência.

### Regressões do Dock relatadas no build 101

Em 21/12/2026 o mantenedor abriu a Calculator pelo launcher instalado. O bundle tinha assinatura válida, ícone e caminho da CLI de release. A execução em laboratório fechou pelo apresentador. Essa prova não cobriu os dois comandos abaixo.

- **Reabrir.** Minimizar a janela e clicar novamente no ícone não a restaura. Verificar que o launcher encaminha a reabertura à própria sessão e que o apresentador restaura e focaliza a mesma janela, preservando o cálculo. Repetir com outro pacote aberto e conferir que não há nova sessão nem mudança de foco indevida.
- **Encerrar.** O launcher exibe um aviso pedindo para fechar a janela. Trocar pelo pedido de fechamento ordenado no apresentador, aguardando retirada e revogação antes de encerrar o launcher. Cobrir janela minimizada, lançamento ainda sem quadro, comando repetido e sessão já encerrada. Não matar workers nem conceder controle por nome de processo ou pacote.

Os relatos continuam abertos. A identidade do launcher e a propriedade da janela pertencem a processos diferentes no recorte atual.

## Riscos

Identidade de processo e Dock. Selo de assinatura. Ícones adaptativos e vetoriais (QA8).

## Limitações

Ícone com fallback quando o recurso não for convertível.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [AET-032](032-superficie-2d-macos.md)
