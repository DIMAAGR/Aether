# Evidências da AET-234

Laboratório, build `counter-audit`, 27/12/2026. Mac M3 com 8 GB.

## Play Store original

Play Store 29.2.15 (82921510), microG 0.3.19 como provedor, sem conta oferecida. A última execução abriu `AssetBrowserActivity`, passou a `UnauthenticatedMainActivity` e mostrou o logotipo, o texto e o botão "Sign in". A foto da janela foi conferida e não entra no repositório. O Google respondeu 200. O app ficou de pé até o roteiro fechar a janela, com código 0. Os registros não têm exceção fatal, SIGABRT, descritor recusado, e-mail ou token.

**Não testado:** login, catálogo, busca, download e instalação.

Cada linha parava a abertura, na ordem em que apareceu:

| Sintoma | Causa | Correção |
| --- | --- | --- |
| `Failed to find provider info` | A sessão de fundo só procurava o provedor no processo principal | O manifesto decide o processo |
| `getStableDisplaySize` nulo | Chamada não respondida | Devolve o tamanho natural |
| Provedor do próprio app nunca chega | `canRunHere` ausente | O processo que declara cria a própria instância |
| `getInstalledPackages 0x40200000` e `getPackageInfo 0x40000000` | `MATCH_FACTORY_ONLY` e `MATCH_APEX` recusados | Aceitos. Os APEX não são listados |
| `window transfer: resource busy` | Activity que termina depois de criar a janela | A próxima a cobre, e só então ela termina |
| 1.211 parcelas recusadas na ponte | Limite de 512 objetos vivos, abaixo dos 1.000 entre coletas do Android | 2.048 objetos, e 4.096 por processo |
| Tela branca, com aborto do microG | A fonte da imagem do sistema não podia ir a outro app, e a resposta recusada derrubava o Binder do processo | Arquivo regular do sistema, público e só de leitura, pode ir. Resposta recusada vira `FAILED_TRANSACTION` para quem espera |

Continuam sem resposta e não impediram a tela: `permissionmgr` 30 para outro pacote, provedor `downloads`, serviço `slice` e delegação de notificação. `MATCH_ANY_USER` é recusado com `SecurityException`, como no Android.

## Exame do APK e pedido de token

Sessão do microG fechado até a resposta, antes da mudança: 11,41 s, dos quais 5,44 s em quatro exames completos do mesmo APK.

| Pedido | Antes | Depois |
| --- | ---: | ---: |
| Um par, provisório | 10,71 s | 6,03 s |
| Primeira vez com o arquivo, com exame | não se aplica | 6,40 s |

N=1. Não serve de conclusão. Faltam cinco pares ABBA.

## Testes

Biblioteca com `keystore`: 1383 passaram, 22 ignorados. Com `counter-audit`: 1385 passaram, 22 ignorados. Falta a comparação com o Android de referência.
