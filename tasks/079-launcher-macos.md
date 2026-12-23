# AET-079 — Gerar um launcher .app para um app instalado

Build 105 · Usar o rótulo padrão do application (literal ou recurso) no Finder e no Dock. Identidade pelo pacote, publicação exclusiva, nome alternativo em colisão e pacote quando faltar texto seguro. Verificados reinstalação, homônimos, travessia, assinatura e os nomes Calculator e Notes no Spotlight. Os rótulos coincidem com aapt. Conferência visual do Dock pendente.

Build 104 · Aether Crash sob demanda no launcher. [Prova local](evidencias/079/crash.swift) com falha de abertura e pilha simulada, limites e fechamento. Cópia, reabertura e relato conferidos com [falha real](#aether-crash--falha-real-em-21122026). Nenhum envio automático.

[Build 101 · pasta, ícone e lançamento pelo bundle](evidencias/062/cli-isolada-e-launcher.md) · [ADR 093](../docs/decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos). Implementação parcial.

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).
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

- [x] O duplo clique no launcher abre a janela do app, e o Dock mostra o nome e o ícone do app, não os do Aether. O caso `launcher` de [launch_campaign.py](../tests/differential/launch_campaign.py) abre o bundle pelo Launch Services, o mesmo pedido do duplo clique. O macOS informa uma única entrada no Dock, com o nome do app e o ícone do bundle, diferente do ícone do Aether (`20261222-145843-1b52b0fb26`). O clique físico no Dock não foi automatizado.
- [x] Apagar o launcher não afeta o container nem a execução por `.aet`.
- [x] Um launcher com container ausente mostra o erro e a ação de reinstalar.
- [x] O launcher continua funcionando depois que o Aether.app é movido de pasta (localização por identificador).
- [x] `codesign --verify` passa no launcher gerado, e `mdfind` o encontra depois da indexação.

## Estratégia de testes

Geração em diretório temporário, `codesign` e `plutil` automatizados. Dock e Spotlight por roteiro manual com evidência.

### Regressões do Dock relatadas no build 101

Em 21/12/2026 o mantenedor abriu a Calculator pelo launcher instalado. O bundle tinha assinatura válida, ícone e caminho da CLI de release. A execução em laboratório fechou pelo apresentador. Essa prova não cobriu os dois comandos abaixo.

- **Reabrir.** Minimizar a janela e clicar novamente no ícone não a restaura. Verificar que o launcher encaminha a reabertura à própria sessão e que o apresentador restaura e focaliza a mesma janela, preservando o cálculo. Repetir com outro pacote aberto e conferir que não há nova sessão nem mudança de foco indevida.
- **Encerrar.** O launcher exibe um aviso pedindo para fechar a janela. Trocar pelo pedido de fechamento ordenado no apresentador, aguardando retirada e revogação antes de encerrar o launcher. Cobrir janela minimizada, lançamento ainda sem quadro, comando repetido e sessão já encerrada. Não matar workers nem conceder controle por nome de processo ou pacote.

**Build 102 · implementação e controles dirigidos.** Cada launcher mantém um único escritor de pipe para o apresentador da sessão, via stdin herdada da CLI. Um byte pede restauração e EOF solicita a retirada normal, inclusive durante a inicialização. O launcher aguarda a saída do supervisor. A CLI direta usa o mesmo método de restauração no próprio AppKit. Nenhuma busca por processo ou concessão ao convidado.

Em 21/12/2026, macOS ARM64, release 125600.WxdaGTRe. O [controle de encerramento](evidencias/079/launcher_close.swift) 125803.YmOfmPVE retirou o Counter de laboratório, apresentador e supervisor, enquanto a Calculator pessoal continuou aberta. O [teste AppKit](evidencias/079/dock_window.sh) 125914.SOaYK2Y1 confirmou restauração da mesma janela minimizada, conteúdo sintético preservado, foco e fechamento adiado sem quadro. O teste de assinatura 125920.4Laqh2q0 e Clippy 125946.snfHLNue passaram. Falta a prova visual do clique no Dock com um cálculo real. A automação de acessibilidade não respondeu. Não alterar permissões para esse controle.

## Riscos

Identidade de processo e Dock. Selo de assinatura. Ícones adaptativos e vetoriais (QA8).

## Limitações

Ícone com fallback quando o recurso não for convertível.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [AET-032](032-superficie-2d-macos.md)

### Integração do launcher e da janela · 21/12/2026

No macOS ARM64 com sessão gráfica, executar `python3 tasks/evidencias/079/reopen.py` e repetir com `--window`. O [controle](evidencias/079/reopen.py) compila o launcher Swift, assina um bundle temporário com identidade única e usa duas aberturas pelo LaunchServices. A primeira modalidade contou um receptor, um byte de reabertura e EOF (132524.lFxG1SFq). A segunda usou o apresentador AppKit de teste, minimizou, restaurou a mesma janela com foco e texto sintético 7 + 8 = 15, minimizou novamente e confirmou a chegada do pedido de encerramento antes do quadro (132526.4u4BLlc0). O controle direto com dois bytes também passou (132534.W6Yt1Fcu).

O receptor substitui a CLI no teste e não apresenta um quadro Android. A prova de retirada real do Counter continua separada. Resta confirmar a interação física no Dock e a expressão real da Calculator. Nenhum incremento de build por instrumentação.

### Aether Crash · falha real em 21/12/2026

[Prova](evidencias/079/crash_session.py) 204516.c7rvzMKO com o launcher de produção e o OpenCalculator, que cai no onCreate. Copiar entregou pacote, build e pilha sem a mensagem privada da exceção. Relatar pediu somente a página de novo relato, sem dados na URL. Reabrir iniciou outra sessão, o que demonstra a liberação da instalação depois da queda. Fechar encerrou com saída 0 e sem processo restante. A área de transferência e a abertura de URL foram desviadas no teste. Falta o clique físico.

### Aether Crash · plano M07

Em 21/12 o alerta genérico confundia recusa, crash Java e perda do apresentador. Mostrar detalhes no próprio processo AppKit do launcher depois da retirada da sessão. O supervisor examina apenas o stderr do worker daquela sessão quando a abertura falha, antes de liberar o scratch, mantendo o erro original e as verificações ADR 084. Restringir a projeção local à primeira falha, classe, thread, causas e frames limitados, sem sair do Mac, sem persistir um segundo log. Compartilhamento só por ação explícita. Distinguir falha de lançamento, encerramento inesperado e fechamento limpo. Copiar detalhes, abrir página de relato sem dados e tentar de novo sob nova sessão. Cobrir exceção antes e depois do primeiro quadro, erro sem log, encerramento normal e cancelamento. Reversão restrita ao diagnóstico e à apresentação.

### Recuperação do launcher · 22/12/2026

- **Aether movido.** O caminho da CLI é só uma dica. Quando ela não existe, o launcher acha o Aether Installer.app pelo identificador e usa a CLI indicada por ele.
- **Container ausente.** A janela explica que o app não está instalado e troca Reabrir por Reinstalar…, que pede o APK e o entrega ao instalador, com a confirmação normal.
- **Já aberto.** O launcher usa `aether open`. Uma sessão aberta pelo `.aet` vem para a frente.
- **Launcher antigo.** Reinstalar substitui o launcher do mesmo pacote. Antes, uma mudança no launcher ou no caminho da CLI criava um segundo, com nome alternativo.

Prova no caso `launcher` da campanha da [AET-078](078-abertura-aet.md), lote 20261222-090003-c81e4ca6d8. O processo no Dock é o launcher, com o nome do app, e a janela do app não ocupa outro lugar. Com a CLI ausente e o instalador em outra pasta, abriu. Com o container no Lixo, mostrou o motivo e não abriu. Sem launcher, o `.aet` abriu. `codesign --verify --strict` passou. A presença no Spotlight foi verificada no build 105.

**Conferido pelo mantenedor em 23/12/2026.** Duplo clique no Clock, com nome e ícone dele no Dock e no aviso do macOS. O botão Reinstalar… compila e não foi clicado.

**Nome no Dock ao abrir pelo `.aet` (22/12/2026).** Pelo launcher, o Dock mostra o nome do app. Ao abrir pela pasta `.aet` ou pela CLI, a janela já usa o nome e o ícone do app, mas o item do Dock ainda se chama `aether-window`, porque o macOS tira esse nome do executável e não do processo (lote `20261222-103023-8e0753ff83`). Corrigir exige abrir pelo launcher ou dar um bundle ao apresentador.

**Painel de erro, 23/12/2026.** A pedido do mantenedor, o painel mostra o ícone do app, com uma marca pequena de erro no canto. A [prova local](evidencias/079/crash.swift) passou.
