# AET-205 — Vários APKs e atualização com dados

Versão 0.23.64+222, 28/12/2026, macOS em Apple Silicon M3, laboratório local. Decisões: [ADR 119](../../../docs/decisions/decisoes.md#adr-119--app-entregue-em-vários-apks) e [ADR 120](../../../docs/decisions/decisoes.md#adr-120--atualização-troca-o-código-e-mantém-os-dados).

## Fixture

[`splits-probe`](../../../tests/fixtures/splits-probe/build.sh) monta um app próprio com base, código nativo e português em APKs separados, a versão seguinte dele e três conjuntos que devem ser recusados. Os hashes antes da assinatura estão em `sha256.lock` e se repetem.

| Caso | Esperado | Observado |
| --- | --- | --- |
| Conjunto completo | Instala e abre | `splitNames` com os dois, arquivos ao lado do base, texto em português, função nativa devolve 42 |
| Sem o código nativo | Recusa | "falta parte deles (base__abi)" |
| Idioma de outra versão | Recusa | "o split config.pt é de outra versão do app" |
| Idioma com outra assinatura | Recusa | "o split config.pt tem outra assinatura" |
| Só o APK de idioma | Recusa | "este arquivo é só uma parte do app" |
| Versão 7 aberta, atualizada para 8 | Dados ficam | "version=8 since 7", `lastUpdateTime` maior que `firstInstallTime` |
| Atualização feita antes desta correção | Volta a abrir | Mesmo resultado, sem reinstalar |
| Voltar da 8 para a 7 | Recusa | "downgrade recusado" |
| Atualização com outra chave | Recusa | "assinatura incompatível" |
| Código a mais no volume, como em uma parada antes da troca do registro | Abre e limpa | Abriu a 8, sobrou um só diretório |

A parada depois da troca do registro tem teste de unidade, não uma interrupção real.

## App real pela Play Store

A loja original baixou a Wikipedia em três APKs (base, `arm64_v8a` e `mdpi`), 60 MB. A instalação levou 3 s e foi confirmada pela CLI. Para o app abrir foi preciso corrigir duas leituras do manifesto:

| Sintoma | Causa | Correção |
| --- | --- | --- |
| Abertura recusada | `android:targetActivity` em `<activity>` | O leitor recusa só atributos que o r1 lê ali e o Aether não modela. Entraram outros 15 atributos de `ActivityInfo` |
| Queda ao abrir | Nome de `<meta-data>` vindo de `resources.arsc` | Resolvido quando há um só valor, sem variação por configuração |

O app chegou à tela de boas-vindas. As telas seguintes serão avaliadas na [AET-187](../../187-ecossistema-google.md).

## Limites

- Um app dividido visto por outro app mostra só o base.
- `splitClassLoaderNames` vai nulo. O Android manda uma lista de nulos.
- Sem suporte: split com componentes, `isolatedSplits`, módulo pedido depois da instalação.
- `MY_PACKAGE_REPLACED` não é entregue.
- Sem clique real no Aether Installer e sem comparação com um Android de referência.

## F-Droid de ponta a ponta (28/12/2026)

`0.23.66+224`, laboratório, F-Droid 2.0.3 (`target/compat/org.fdroid.fdroid.apk`). Fonte liberada pela CLI só no laboratório.

| Passo | Observado |
| --- | --- |
| Índice | 5184 de 5184 apps gravados, cerca de 100 s na primeira vez |
| Busca e página | Unitto achado, fotos, versões e descrição |
| Instalar sem a fonte liberada | O app abre a pergunta, o Settings é chamado, a volta sem liberar encerra a sessão com `STATUS_FAILURE_ABORTED` e o botão volta a "Install" |
| Instalar com a fonte liberada | Download, `commit`, pergunta aberta pelo app, APK entregue, instalado pela CLI e botão "Open" |

### Causas e correções

| Sintoma | Causa | Solução |
| --- | --- | --- |
| "Preparing installation" sem fim | `requestUserPreapproval` (código 27) sem resposta | Resposta que o r1 dá quando o recurso está desligado: `STATUS_FAILURE_BLOCKED`, legado −129 e `PRE_APPROVAL` |
| Aviso nunca chegava | Extras dos dois lados de um `PendingIntent` eram recusados | União como em `Intent.fillIn`: os do dono prevalecem. Lado novo com objeto vivo ou tipo sem tamanho conhecido continua recusado |
| App fechava ao receber `STATUS_PENDING_USER_ACTION` | Faltava `EXTRA_INTENT` | O aviso leva `ACTION_CONFIRM_INSTALL` com a sessão. O app abre quando quer, direto ou por `PendingIntent` |
| Pergunta recusada depois de um download longo | A janela exigia um clique recente, e o do usuário já tinha passado | Clique dos últimos 10 s abre o Aether Installer. Sem ele, a janela pergunta. "Cancelar" encerra a sessão |
| App encerrado ao cancelar uma conexão | `getsockname` e `SO_ERROR` em socket local | Respostas do Linux. O caso `socketpair` cobre as duas |

A loja com papel dado pelo usuário ([ADR 117](../../../docs/decisions/decisoes.md#adr-117--papel-de-loja-dado-pelo-usuário)) segue sem ver a pergunta, como no r1.

### Não verificado

- Clique real no Aether Installer e a pergunta sem clique recente, que só existe na build normal.
- `socketpair` no Android de referência: só o lado do Aether rodou, por falta de espaço para o emulador.
- "Open", atualização e desinstalação pelo F-Droid.
