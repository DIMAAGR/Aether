# AET-238 · Papel de loja

**Marco:** M07.5 · **Decisão:** [ADR 117](../docs/decisions/decisoes.md#adr-117--papel-de-loja-dado-pelo-usuário) · **Origem:** [AET-234](evidencias/234/README.md), [AET-205](205-instalacao-por-terceiros.md)

## Objetivo

Uma loja que declara `INSTALL_PACKAGES` pede a instalação de um app, e o usuário confirma. Só na build de laboratório.

## Hoje

Desde a 0.23.63+221 a Play Store original baixa um app gratuito, o usuário confirma e a loja mostra o app como instalado. [Evidência](evidencias/238/README.md).

## Critérios

- [x] Papel desligado por padrão, dado e retirado pela CLI, recusado a quem não declara `INSTALL_PACKAGES`.
- [x] Build dos usuários não conhece o papel, com teste nas duas builds.
- [x] `checkPermission` continua a negar as permissões de sistema com o papel dado.
- [x] `MATCH_ANY_USER` atendido só com o papel. Sem ele, a recusa do Android.
- [x] Sessão de instalação aceita com o papel, sempre com confirmação do usuário.
- [x] A Play Store baixa um app gratuito e entrega a sessão completa.
- [x] O app baixado instala no laboratório e abre.
- [ ] Clique real no Aether Installer: confirmar e cancelar.
- [ ] Botão "Open", atualização e desinstalação pela loja.
- [ ] A atualização automática do Play Services não troca o microG.
- [ ] Settings: tela do papel, antes de qualquer build de usuário.

## Fora

Instalação silenciosa, compras, certificação e Play Integrity.
