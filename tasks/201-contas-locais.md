# AET-201 — Contas do Android com autenticador instalado

**Marco:** M07.5 · **Estado:** Em andamento · **Versão:** 0.23.41+199 · **Depende de:** AET-200, AET-182

**Origem.** [Levantamento do ecossistema Google](../docs/research/ecossistema-google.md).

## Problema

O `AccountManager` responde sempre que não há contas nem autenticadores. Um app que registra o próprio tipo de conta não consegue criá-la.

## Critérios de aceite

Com autenticador próprio de teste e dados sintéticos, sem conta pessoal:

- [x] Criar, listar, atualizar e remover uma conta, com os dados preservados ao reabrir (`facades/accounts.rs`, `0.22.0+139`).
- [x] Outro app só vê a conta conforme a visibilidade (`VISIBILITY_VISIBLE` / `VISIBILITY_NOT_VISIBLE`) e nunca lê senha/token de outro dono (`EX_SECURITY`).
- [x] Senha e token ficam cifrados em repouso (CryptoKit AES-GCM-256 via `key_wrapping::seal_message` / Secure Enclave P-256 HPKE) e não aparecem em texto puro no disco, log, evidência nem saída da CLI.
- [x] Remover o autenticador remove as contas dele (`container::uninstall` → `accounts::remove_by_owner`).
- [x] Settings e CLI listam e removem contas pelo mesmo Core (`aether accounts list [--json] | remove <tipo> <nome>` na `0.22.0+139`; aba `Accounts` do `Aether Settings` com folha de confirmação destrutiva na `0.22.1+140`).
- [x] Sem autenticador instalado, a resposta e o custo atuais não mudam (verificado em teste unitário: zero escrita/criptografia quando vazio).
- [x] Casos na suíte diferencial: [104 de 105 iguais ao Android 15](evidencias/201/README.md).
- [ ] M00 no encerramento do lote.

## Prova contra o Android de referência — planejamento em 26/12/2026

A [fixture de contas](../tests/fixtures/accounts-probe/build.sh) tem dois APKs próprios, com dados sintéticos. O primeiro declara um autenticador. O segundo só observa. Os mesmos APKs rodam na referência e no Aether, e cada chamada grava `nome=resultado`.

| Fase | Casos | Controles negativos |
| --- | --- | --- |
| 1, app dono | tipos de autenticador, criar, repetir, senha, dados, token, invalidar, visibilidade, autenticador chamado pelo sistema | criar conta de tipo sem dono, ler senha de tipo alheio, conta nula |
| 2, app observador | contas liberadas e escondidas | ler senha e criar conta do tipo do outro app |
| 3, app dono reaberto | dados preservados, remover, remover de novo | conta que não existe |

**Hipóteses, por leitura do código do Aether.** `getAuthenticatorTypes` volta sempre vazio, e `addAccountExplicitly` aceita qualquer tipo de qualquer app. As chamadas que passam pelo autenticador (`addAccount`, `getAuthToken`, `hasFeatures`) não são atendidas. A referência decide o resultado esperado.

## Resultado da prova e implementação, `0.23.40+198`

A referência reprovou itens já marcados acima: 39 de 62 respostas iguais. O grave era de segurança. Um app criava conta no tipo de outro app, e os valores 3 e 4 de visibilidade estavam trocados. [Medidas](evidencias/201/README.md).

- **Posse.** Quem manda em um tipo é o app instalado que declara o autenticador, ou outro com a mesma assinatura. Sem isso, senha, dados, token, criação e remoção dão `SecurityException`. Se dois apps declaram o mesmo tipo, fica com quem já tem contas dele, depois com o instalado primeiro. [Leitor](../src/subsystems/android/package/authenticator.rs)
- **Cofre.** Cada app aberto tem o próprio processo sobre os mesmos arquivos. A mudança agora trava, relê e grava. Antes, uma sessão desfazia a outra. Segredo que não abre vira erro. Antes, era ignorado, e a gravação seguinte apagava as senhas. [Cofre](../src/subsystems/android/facades/accounts/vault.rs)
- **Autenticador.** `addAccount`, `getAuthToken`, `hasFeatures`, `confirmCredentials`, `updateCredentials` e `removeAccount` chegam ao serviço do app dono, dentro da sessão dele. O app que pediu recebe só o resultado conferido. [Sessões](../src/subsystems/android/activity/authority/accounts.rs)

**Settings.** Já lista e remove contas pelo mesmo Core. Nada novo a configurar.

**Falta**, nesta ordem:

1. Provar a tela de outro app aberta a partir do resultado do autenticador, que o login do microG precisa. Está escrita e testada entre duas sessões na `0.23.44+202`. Falta ver com a tela desbloqueada. [Plano](200-servicos-entre-apps.md#parte-7-tela-de-outro-app-plano-de-27122026).
2. Consentimento do usuário para o token de um autenticador sem `customTokens`.
3. Tela de escolha, quando um app pede uma conta e há mais de uma.
4. Repetir com a tela desbloqueada.

**`0.23.41+199`.** Entraram a busca por recurso, criar já com visibilidade, os mapas de visibilidade, `renameAccount`, `editProperties` e o aviso de mudança. O app ouve o que outra sessão mudou quando volta a falar com o serviço de contas, e não na hora. `getPreviousName` responde só a quem vê a conta. O Android responde a qualquer app.
