# AET-078 — Executar um .aet por duplo clique

**Estado** — Concluída em 22/12/2026.  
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

- [x] `open App.aet` inicia a sessão da fixture, e o resultado é o mesmo de `aether run`.
- [x] Um container inválido ou adulterado mostra o diagnóstico e não executa.
- [x] Abrir de novo com a sessão ativa não cria uma segunda sessão.
- [x] Mover o container no Finder e abrir funciona. Uma cópia é detectada.

## Estratégia de testes

`open` com raiz temporária. Roteiro manual para o Finder.

## Riscos

Sessão iniciada pelo Aether.app aparece como Aether no Dock (QA7).

## Limitações

Sem janela até o M06.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)

## Entrega · 22/12/2026

**Decisões**

- **Quem recebe.** O Aether Installer.app declara o tipo `dev.aether.container` (extensão `aet`, `com.apple.package`) e chama `aether open <pasta>`. A associação estava prevista para o M09 na [AET-077](077-tipos-e-instalador-macos.md) e foi antecipada porque esta tarefa depende dela.
- **Dock.** A janela pertence ao processo do app. O receptor fica sem ícone nem janela, espera a sessão acabar e só aparece para explicar uma falha.
- **`aether open <app|pasta.aet>`.** Abre o app ou traz para a frente a janela que ele já tem. `aether run` continua recusando a segunda sessão com código 3.
- **Mover.** O registro `<pacote>.place`, ao lado dos containers, guarda o número da pasta no APFS, que não é reutilizado. O Aether acha a pasta por ele onde quer que o Finder a coloque, no mesmo volume e fora do Lixo, por nome, pelo launcher ou pelo `.aet`. Manifest, hash e assinatura são conferidos como antes.
- **Copiar.** Uma cópia tem outro número. É recusada, com o comando para importar o APK dela. Os dados da cópia não são importados.
- **Instalações anteriores.** O registro é criado na primeira abertura. Um container movido antes disso precisa voltar ao lugar.

**Provas.** `python3 tests/differential/launch_campaign.py [caso...]`, lote 20261222-090003-c81e4ca6d8, 4/4, macOS ARM64. Os bundles usam identificadores próprios e são retirados do Launch Services no fim. Nenhum app padrão foi alterado.

| Caso | Observado |
|---|---|
| `open App.aet` | Tipo exportado e apresentado como pacote. Abre a State Probe com os dados de `aether run` |
| Abrir mais duas vezes com o app aberto, e por nome | Mesma janela, uma sessão |
| Mover e renomear | Abre, continua a contagem e aparece em `list`. Reinstalar não cria outro container |
| Cópia | Recusada com o motivo na janela |
| APK alterado | Motivo na janela, app não abre |
| Pasta sem manifesto | Recusada pela CLI com o motivo |

Não verificado: duplo clique físico no Finder. O Aether Installer.app já instalado precisa ser gerado de novo para receber `.aet`.
