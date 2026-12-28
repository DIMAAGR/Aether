# AET-238 · Papel de loja

**Marco:** M07.5 · **Decisão:** [ADR 117](../docs/decisions/decisoes.md#adr-117--papel-de-loja-dado-pelo-usuário) · **Origem:** [AET-234](evidencias/234/README.md), [AET-205](205-instalacao-por-terceiros.md)

## Objetivo

Uma loja que declara `INSTALL_PACKAGES` pede a instalação de um app, e o usuário confirma. Vale na build pública desde 28/12/2026, por decisão do mantenedor.

## Hoje

Desde a 0.23.63+221 a Play Store original baixa um app gratuito, o usuário confirma e a loja mostra o app como instalado. [Evidência](evidencias/238/README.md).

## Build pública · 28/12/2026, 0.23.71+229

Feito com a build comum, sem ferramentas de laboratório, em uma pasta de usuário descartável.

| Passo | Resultado |
| --- | --- |
| `install --preflight` da loja original | Autenticada, perfil compatível |
| Mesma loja com um byte trocado | Recusada: `V3_SIG_APK_DIGEST_DID_NOT_VERIFY` |
| Instalar | Instalada em `.aet`, com launcher. O ícone não pôde ser lido e ficou o padrão do macOS |
| `permission allow` do papel | Gravado |
| Desinstalar | Removida |

Não aberta nesta build: abrir a loja nela tiraria o foco do Mac em uso. O fluxo inteiro só foi visto na build de laboratório, com o mesmo código. Nada do Google entra no DMG, no repositório ou nas releases.

## Critérios

- [x] Papel desligado por padrão, dado e retirado pela CLI, recusado a quem não declara `INSTALL_PACKAGES`.
- [x] Build pública com a mesma regra do laboratório: loja do Google só pelo certificado verdadeiro, cópia adulterada recusada, papel desligado até o usuário escolher.
- [x] `checkPermission` continua a negar as permissões de sistema com o papel dado.
- [x] `MATCH_ANY_USER` atendido só com o papel. Sem ele, a recusa do Android.
- [x] Sessão de instalação aceita com o papel, sempre com confirmação do usuário.
- [x] A Play Store baixa um app gratuito e entrega a sessão completa.
- [x] O app baixado instala no laboratório e abre.
- [ ] Clique real no Aether Installer: confirmar e cancelar.
- [ ] Botão "Open", atualização e desinstalação pela loja.
- [ ] A atualização automática do Play Services não troca o microG.
- [x] Settings: o papel tem lugar próprio, "App Stores", e a CLI aceita o nome "app store". Provado por teste da lista, sem abrir a janela.
- [ ] Papel dado por um clique no Settings e percurso completo da loja na build pública.

## Fora

Instalação silenciosa, compras, certificação e Play Integrity.
