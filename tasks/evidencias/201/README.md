# Evidências da AET-201 · contas

## A folha com o Mac desbloqueado, `0.23.51+209`

27/12/2026 · Mac M3, macOS 27, laboratório em Legacy. Referência: Android 15. [Resposta do Aether](choice-aether-209.txt)

| Prova | Execução | Resultado |
| --- | --- | --- |
| Escolha e adição de conta | `-084254.RUEFzQcF` | **91 de 91 iguais** |
| Contas | `-091246.3yYr4jup` | 105 de 105 |

A lista de contas abriu na janela, foi respondida, e o pedido de acesso também (`permission prompt answered 1`). A resposta é dada pela janela de auditoria, e não por uma pessoa.

**Duas rodadas que não valem.** `-083047.6e2YYqs3` e `-083657.PvEFiBTe` pararam na lista, 70 e 71 de 91. A janela de auditoria só entra com um roteiro, e a variável da resposta não chegava a ela.

## Adicionar conta, `0.23.47+205`

27/12/2026 · Mac M3, macOS 27, **tela bloqueada**, laboratório em Legacy. Referência: AVD `Aether_API35_16K`, Android 15. A sonda ganhou uma tela de login não exportada, que termina de quatro jeitos. [Resposta esperada](../../../tests/differential/account_choice.expected) · [Resposta do Aether](choice-aether-205-locked.txt)

| Prova | Execução | Resultado |
| --- | --- | --- |
| Android 15 | `-050757.fF23D8fE` | 91 respostas, 69 delas da preparação |
| Aether, ninguém escolhe | `-055816.ABuGaNNm` | 9 de 9 iguais |
| Aether, alguém escolhe | a mesma | **3 de 13 iguais. Rodada incompleta** |
| Contas | `-060504.mOgvTGcQ` | 105 de 105 |
| Testes unitários | `-055146.9bhrYFCJ` | 1.365 aprovados, 21 ignorados |
| Alterações propositais | 15, uma por vez | todas pegas ao final |

**O que ficou provado em dois apps reais.** `told`: o app pede uma conta, a tela de login privada do outro app abre, cria a conta, e o app recebe nome e tipo. `new`: conta criada sem tela.

**O que falta, e por quê.** Quatro respostas dependem da lista, que não abre com a tela bloqueada. As outras seis vêm depois de `told`: com a tela bloqueada, a janela do login não fecha, e a sessão do autenticador não atende o pedido seguinte. É o limite já registrado na [AET-200](../../200-servicos-entre-apps.md).

**A referência mudou o código.** A primeira versão aceitava a resposta do autenticador e a conta criada sem tela. O Android 15 não aceita nenhuma das duas, e o Aether passou a seguir.

**Rodadas da referência que não valem.** `-045821.LYiuVmp8` e `-050306.ydiZ3L25` falharam. O roteiro apertava "voltar" antes de a lista aparecer, e o disco tinha menos de 1 GB livre. O roteiro agora espera a lista.

**Alterações propositais.** Na primeira rodada, duas passaram e uma travou o teste. Os testes foram reforçados e as três são pegas.

## Escolha de conta, `0.23.46+204`

27/12/2026 · Mac M3, macOS 27, **tela bloqueada**, laboratório em Legacy. Referência: AVD `Aether_API35_16K`, Android 15. [Roteiro](../../../tests/differential/account_choice.py) · [Resposta esperada](../../../tests/differential/account_choice.expected) · [Resposta do Aether](choice-aether-204-locked.txt)

| Prova | Execução | Resultado |
| --- | --- | --- |
| Android 15 | `-041831.4CiMYm7l` | 85 respostas, 69 delas da preparação |
| Aether, ninguém escolhe | `-042823.3Dn9yPz9` | 8 de 8 iguais |
| Aether, alguém escolhe | a mesma | **2 de 8 iguais. Não verificado** |
| Contas | `-043352.LDdVWrwG` | 105 de 105 |
| Rede | `-043915.3N4Kld1d` | 115 de 117 |
| Testes unitários | `-042537.yr4hNhW4` | 1.361 aprovados, 21 ignorados |

**Por que falta.** A folha só abre depois que a janela mostra um quadro, e o macOS não mostra nenhum com a tela bloqueada. Passados cinco segundos, o app ouve "cancelado". A rodada sem escolha dá certo por esse mesmo caminho, então ela também não prova a folha.

**Rede.** `online.socket_ping` já diferia. `online.https_expired` esgotou o tempo em um servidor externo. A mudança não toca na rede, mas a causa não foi conferida.

**O que o Android faz e a documentação não diz.** Com recursos exigidos e mais de uma conta, `getAuthTokenByFeatures` nunca responde no Android 15. O sistema abre a tela em nome do autenticador e recusa a si mesmo. O Aether pergunta ao usuário, como a documentação descreve.

**Alterações propositais.** Dez, uma por vez. Duas passaram na primeira rodada e ganharam teste. Uma terceira mostrou código que não fazia nada, e ele foi removido.

## Consentimento do token, `0.23.45+203`

27/12/2026 · Mac M3, macOS 27, tela bloqueada, laboratório em Legacy. Mesma referência das rodadas abaixo.

| Prova | Execução | Resultado |
| --- | --- | --- |
| Contra o Android 15 | `-035009.24IsxBlQ` | **105 de 105 iguais** |
| Testes unitários | `-034725.jYovy7MM` | 1.357 aprovados, 21 ignorados |
| Alterações propositais nas regras novas | 12, uma por vez | todas pegas |

Na primeira rodada, a alteração que trocava um pedido por outro passou despercebida. Um teste com dois pedidos à espera foi acrescentado e a pegou.

**O que a comparação mostra.** O app recebe a tela do sistema, como no Android. Ela não cobre o que vem depois: a sonda não abre a tela.

**O que só foi visto em teste.** A pergunta na janela, a resposta do usuário e a nova tentativa. Falta ver em um app com a tela desbloqueada.

## As chamadas que faltavam, `0.23.41+199`

26/12/2026 · Mesmo ambiente e mesmo roteiro da rodada abaixo, com 36 casos a mais: buscar conta por recurso, criar já com visibilidade, mapas de visibilidade, renomear, editar, atualizar credencial e ouvir mudanças.

| Lado | Execução | Resultado |
| --- | --- | --- |
| Android 15 | `-224034.pOOJghvp` | 105 respostas |
| Aether | `-224424.P4nvxb2M` | **104 de 105 iguais**, sem falha fatal |

A única diferença continua sendo `look.ask_token`, a tela em que o usuário libera o token. Sete alterações propositais nas partes novas, uma por vez, foram todas pegas.

`only_a_live_session_is_found_and_it_leaves_nothing` falhou uma vez na suíte (`-225249.KRN94zCc`). O defeito era do teste: o processo filho de outro teste segura uma cópia do soquete por um instante. O teste agora espera essa cópia fechar, com prazo.

## Contra o Android de referência, `0.23.40+198`

26/12/2026 · Mac M3, macOS 27, tela bloqueada, laboratório em Legacy. Referência: AVD `Aether_API35_16K`, Android 15. [Roteiro](../../../tests/differential/accounts.py) · [Resposta esperada](../../../tests/differential/accounts.expected) · [Fixture](../../../tests/fixtures/accounts-probe/build.sh)

| Rodada | Execução | Iguais |
| --- | --- | --- |
| Antes, só com o app dono pedindo ao autenticador | referência `-215200.X8GaR8NC`, Aether `-214916.9thcIuJ4`, `-215010.102bTPJm`, `-215019.d7aW63Py` | 39 de 62 |
| Depois, mesmos APKs | `-221317.wYm7xOm1` | 62 de 62 |
| Com sete casos a mais entre os dois apps | referência `-222335.xqLXBTEr`, Aether `-222352.H4nwrs7p` | 67 de 69 |
| Final, com a regra de `hasFeatures` da referência | `-223220.WqL40uxe` | **68 de 69** |

**Diferença que continua.** `look.ask_token`. O Android devolve uma tela do sistema em que o usuário libera o token para o outro app. Essa tela não existe no Aether, e o app recebe `AuthenticatorException`. O caso fica na lista para a comparação falhar até ela existir.

**O que a leitura do código tinha errado.** `hasFeatures` não olha se o app vê a conta. Recusa só o tipo que ninguém declara. A referência mostrou.

**Limites desta rodada.** Com a tela bloqueada, a janela não apresentou quadro e cada sessão saiu com código 3 (`apresentador: timed out`) depois do fim da prova. As respostas vêm do log do app, sem falha fatal. A saída limpa com janela visível falta repetir.

## Testes e controles negativos

1.330 testes com `keystore` (`-223102.G4JzsY89`). Dez alterações propositais no código, uma por vez, foram todas pegas: token no nome de outro app, tela que empresta URI, tela de outro pacote, token vazando no resultado, token sem consentimento, remoção por outro app, tipo sem dono, segredo ilegível ignorado, cópia velha do cofre e resposta de sessão estranha.
