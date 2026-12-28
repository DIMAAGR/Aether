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

1. Login real pelo microG. **Feito pelo mantenedor em 27/12/2026, no laboratório, pela WebView da [AET-226](226-webview-nativa.md). A conta continua depois de reabrir o microG, conferido por ele.** Com autorização dele, [outro app](../tests/fixtures/google-account-probe) a pediu, uma execução em 27/12/2026, 15h44: não via conta nenhuma, recebeu a escolhida e passou a ver só ela. `hasFeatures(service_mail)` respondeu `true`. O pedido de token recebeu `UNREGISTERED_ON_API_CONSOLE`, a recusa do Google para um app sem cadastro. Nenhum consentimento foi dado. **Falta** um token entregue a um app cadastrado no Google e a renovação. A primeira resposta levou 13 s, com o microG fechado.

   **Causa medida em 27/12/2026, noite.** Mediana de 10,91 s, N=3. Criar a sessão e preparar dois processos leva 77%, o ART e o app 18%, a rede 4% e o microG 2%. [Etapas](evidencias/231/README.md#espera-do-pedido-de-token). A correção está na [AET-234](234-provedor-sob-demanda.md). Falta o caso quente.

   **Pendência de desempenho, sem bloquear a compatibilidade.** Uma medição, 27/12/2026: `hasFeatures` pedido às 15h44m57s, resposta às 15h45m10s, com o Mac em 2,9 GB livres. O tempo soma a abertura da sessão do autenticador, a partida do microG e a ida ao Google, sem separação ainda. Investigar: tempo de cada parte, frio e quente em pares, quanto é rede, e se a sessão do autenticador pode ficar pronta para o pedido seguinte. Aceite: N, mediana e dispersão por parte, e a causa dominante com evidência. Antes disso, faltava a WebView. Os dois APKs oficiais estão no laboratório, com hash e signatário conferidos. O microG abre, chega a "Google Accounts" e fecha ao tocar em "Add Google account": `LoginActivity.createWebView` recebe `UnsupportedOperationException` de `WebViewFactory.getProvider`. Nenhuma senha foi pedida. [Evidência](evidencias/201/microg-login-sem-webview.txt). A WebView está na [AET-226](226-webview-nativa.md), trazida para o M07.5 pelo mantenedor.

Provado na `0.23.51+209`, com a tela desbloqueada: tela de outro app, consentimento, escolha e adição de conta. [Evidência](evidencias/201/README.md#a-folha-com-o-mac-desbloqueado-02351209).

**`0.23.41+199`.** Entraram a busca por recurso, criar já com visibilidade, os mapas de visibilidade, `renameAccount`, `editProperties` e o aviso de mudança. O app ouve o que outra sessão mudou quando volta a falar com o serviço de contas, e não na hora. `getPreviousName` responde só a quem vê a conta. O Android responde a qualquer app.

## Consentimento do token (plano de 27/12/2026)

**Hoje.** Um app que pede o token de uma conta de outro dono, sem `customTokens`, recebe `UNSUPPORTED_OPERATION`. É a única resposta que difere (`look.ask_token`).

**No Android 15 r1**, `getAuthToken` devolve um Intent para `GrantCredentialsPermissionActivity`. O usuário permite, a escolha fica salva por app, conta e tipo de token, e o `AccountManager` do app repete o pedido (`retry`).

**Desenho.**

1. A sessão de quem pede responde com o mesmo Intent. O pedido fica guardado nela, com um nó próprio em `response`.
2. Quando o app abre esse Intent, a autoridade acha o pedido pelo nó. Conta, tipo e app vêm do pedido guardado, nunca do Intent. A janela mostra a folha de permissão que já existe.
3. Permitir grava no cofre de contas e responde `retry`. Não permitir responde cancelado e não grava nada.
4. A sessão do autenticador lê o cofre de novo antes de atender. Ela não confia na outra sessão.

**Alternativa descartada.** Mostrar a folha sem devolver o Intent. O app que abre a tela por conta própria deixaria de funcionar.

**Riscos e reversão.** O nó recebe chamadas do app, que não podem valer como permissão. A escolha fica em uma coluna nova de `index.tsv`, que uma versão anterior ignora.

**Critérios.**

- [x] `look.ask_token` igual ao Android 15.
- [x] Permitir libera só aquele app, aquela conta e aquele tipo de token.
- [x] Recusas com teste: resposta forjada pelo app, Intent com nó de outro pedido, não permitir, janela que recusa a folha, app que morre.
- [x] Remover a conta ou desinstalar o app apaga a escolha.
- [x] Ver a folha em um app com janela, com a tela desbloqueada (`0.23.51+209`, 91 de 91).

**Resultado em `0.23.45+203`.** 105 de 105 respostas iguais. [Evidência](evidencias/201/README.md#consentimento-do-token-02345203). Na CLI, `aether accounts allowed` lista e `aether accounts revoke` retira.

**Fica fora.** O nome que o autenticador dá ao tipo de token (`getAuthTokenLabel`) e a notificação de `notifyAuthFailure`.

**Settings.** Listar e retirar essas escolhas na aba de contas, com a mesma regra no Core e na CLI. Entra como critério da [AET-182](182-configuracoes-android.md).

## Quem vê a conta (28/12/2026)

- [x] `aether accounts show` e `hide` liberam ou escondem uma conta para um app, sem mudar o que o autenticador fixou (`0.23.60+218`, teste `the_user_shows_and_hides_an_account_but_not_against_its_authenticator`).
- [ ] Listar quem vê cada conta e mudar isso na aba de contas do Settings, pelo mesmo Core.
- [ ] Oferecer essa escolha ao fim de um login pedido pelo próprio app, sem terminal.

## Escolha de conta (plano de 27/12/2026)

**Hoje.** `AccountManager.newChooseAccountIntent` não abre nada, e `getAccountByTypeAndFeatures` com mais de uma conta recebe `UNSUPPORTED_OPERATION`. Os apps do Google começam o login por essa tela.

**No Android 15 r1**, a tela é `ChooseTypeAndAccountActivity`. Ela lista as contas que o app vê e as que o usuário ainda pode mostrar a ele, filtradas por tipo e por conta aceita. A conta escolhida passa a ser visível para o app. Também oferece criar uma conta, e abre a tela do autenticador.

**Desenho.**

1. A autoridade reconhece o componente do sistema e lê só os filtros do Intent. A lista vem do cofre.
2. A janela mostra a folha de lista que já existe para idiomas, com outro título. A última linha é "Adicionar conta".
3. A escolha volta como resultado da Activity, com nome e tipo. A visibilidade muda só quando era `USER_MANAGED_NOT_VISIBLE`.
4. "Adicionar conta" faz o mesmo pedido que `addAccount`, em nome do app. A tela do autenticador abre na sessão dele.
5. `getAccountByTypeAndFeatures` usa a mesma folha para as contas achadas.

**Critérios.**

- [x] A folha nunca mostra a um app uma conta que o dono escondeu dele (`NOT_VISIBLE`).
- [x] Cancelar devolve `RESULT_CANCELED` e não muda visibilidade.
- [x] Um índice fora da lista e uma conta removida enquanto a folha está aberta não escolhem nada.
- [x] Referência do Android 15 para os resultados do Intent, com escolha e com cancelamento.
- [x] Ver a folha em um app com janela, com a tela desbloqueada (`0.23.51+209`, 91 de 91).

**Resultado em `0.23.46+204`.** A escolha entre contas existentes está escrita. Com o Mac bloqueado, as oito respostas da rodada sem escolha são iguais às do Android. Na rodada com escolha, seis de oito diferem, porque a folha só abre depois do primeiro quadro na tela. [Evidência](evidencias/201/README.md#escolha-de-conta-02346204).

**"Adicionar conta", em `0.23.47+205`.** Está escrito. As regras vêm da referência do Android 15:

1. Sem conta para mostrar, e com um só tipo, o pedido vai direto ao autenticador, sem lista.
2. Só o resultado da tela de login conta. Um autenticador que cria a conta e responde apenas pelo objeto de resposta deixa o app com "cancelado".
3. Se a tela termina bem e não diz o nome, vale a conta que não existia antes.
4. Uma conta criada sem tela devolve `RESULT_OK` com a mensagem de erro do Android, sem nome.
5. Cancelar o login volta para a lista, quando ela tinha contas. Esta regra vem do comportamento conhecido do Android e não foi gravada na referência.

A tela de login costuma ser privada. A sessão do autenticador só a abre se ele mesmo a ofereceu àquele app e naquele pedido. A palavra da outra sessão não basta.

- [x] Uma tela que o autenticador não ofereceu, ou que ofereceu a outro app, é recusada.
- [x] Um nome de outro tipo, uma conta escondida e uma conta que não existe não chegam ao app.
- [x] O app que é o próprio autenticador abre a própria tela.
- [x] Dois apps reais: a tela privada abre, cria a conta, e o app a recebe.
- [x] Os outros três fins da tela de login em apps reais, com a tela do Mac desbloqueada (`0.23.51+209`).

[Evidência](evidencias/201/README.md#adicionar-conta-02347205).
