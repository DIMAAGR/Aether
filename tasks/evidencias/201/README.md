# Evidências da AET-201 · contas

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
