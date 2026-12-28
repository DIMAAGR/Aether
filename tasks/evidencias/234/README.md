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

| `activity transfer: resource busy`, janela vazia (`0.23.54+212`) | A primeira tela foi pausada antes de desenhar | A próxima entra depois da pausa, como no Android. [AET-199](../../199-menu-em-tela-cheia.md#tela-sem-desenho-e-fechamento-com-pergunta-aberta-02355213) |

Na `0.23.57+215` a tela de entrada abriu três vezes em três, com código 0. **O login depende do mantenedor.** O registro do aparelho no microG estava desligado (`Checkin disabled`), e a loja recebia `android-id = 0`. Ele foi [ligado em 28/12/2026](#registro-do-aparelho-28122026). A loja também não vê a conta que já existe: nenhuma foi liberada para ela.

Continuam sem resposta e não impediram a tela: `permissionmgr` 30 para outro pacote, provedor `downloads`, serviço `slice` e delegação de notificação. `MATCH_ANY_USER` é recusado com `SecurityException`, como no Android.

## Registro do aparelho, 28/12/2026

Ligado só no laboratório, na tela do microG, com autorização do mantenedor. O pedido leva os dados do aparelho e a conta de teste ao Google. O perfil é "Native", com a identificação da própria imagem do emulador. Nada foi falsificado. O Google respondeu, e a tela mostrou "Last registration: 27 seconds ago".

Duas lacunas do runtime impediam isso, corrigidas na `0.23.58+216`:

| Sintoma | Causa | Correção |
| --- | --- | --- |
| O microG fechava ao ligar o registro | `sendOrderedBroadcast` era recusado | Fila como a do `BroadcastQueue` do r1: um receptor por vez, por prioridade, com resultado, interrupção e prazo. O resultado final volta a quem enviou |
| O registro parava com `NullPointerException` | `getDeviceConfigurationInfo` não tinha resposta | Responde pela configuração global, com OpenGL ES 3.0, o maior contexto que o processo gráfico cria |

Diferenças do Android: o prazo (10 s em primeiro plano, 60 s em segundo) inclui a partida do processo, e quem se atrasa é deixado para trás, não encerrado. Resultado com Binder é recusado no envio e perde os extras na volta. `getSystemAvailableFeatures` ainda não traz a entrada da versão do OpenGL ES.

**O botão "Sign in" não fazia nada até a `0.23.58+216`.** O mantenedor clicou e a tela não mudou. A loja pede a conta sem passar uma Activity e abre ela mesma o `LoginActivity` do microG. Nesse caso o r1 encerra a sessão de conta na hora (`getResponseAndClose`), e o Intent leva o objeto já encerrado. O Aether só aceitava objeto de sessão viva e cancelava a tela. Desde a `0.23.59+217` ele aceita também o de uma sessão que terminou entregando uma tela, que não faz mais nada. A janela de login abriu em duas de duas tentativas e foi fotografada em uma.

**O login termina e a loja não percebe.** O mantenedor entrou com uma conta na `0.23.59+217`. A conta foi gravada, e a loja registrou `No new account added: Assume the user canceled`. No cofre, nenhuma das duas contas do laboratório é visível para `com.android.vending`. A loja declara `GET_ACCOUNTS_PRIVILEGED`, que no Android só vale para app de sistema, e por isso lá ela vê todas. Aqui é um app comum, e `resolveAccountVisibility` do r1 esconde a conta. Com a conta de teste liberada, a loja passou do "Sign in" sem novo login e recebeu o token dela pelo microG.

O privilégio não foi dado à loja, porque abriria todas as contas a ela. Desde a `0.23.60+218`, `aether accounts show <tipo> <nome> <pacote>` libera uma conta para um app, e `hide` desfaz. O que o autenticador fixou não muda. Falta a mesma opção no Settings ([AET-201](../../201-contas-locais.md)).

**A loja abriu logada, em 28/12/2026.** Na primeira vez caiu ao mostrar um `PopupWindow` de 0x0, que o Aether recusava. No r1 a moldura vazia vale, e `computeSurfaceSize` dá a ela 1x1. Aceito desde a `0.23.61+219`. Na tentativa seguinte a tela inicial apareceu com busca, abas e apps em destaque, uma vez, no laboratório. O teste parou no aviso de notificações, que é escolha do mantenedor. Atualização não foi testada.

**Busca e página de um app funcionam. Instalar, não (`0.23.62+220`).** Busca por `calculator++`, página do Calculator ++ e clique em "Install", com o nome conferido na tela antes do clique. O app não foi instalado e nenhum download apareceu no registro.

| No clique | Android, para app comum | Aether |
| --- | --- | --- |
| Grava em `Settings.Global` (`PUT_global`) | `SecurityException`, falta `WRITE_SECURE_SETTINGS` | Respondia "não implementado" e a loja caía. Agora recusa igual, e a loja trata |
| Consulta pacote com `MATCH_ANY_USER` | `SecurityException`, falta `INTERACT_ACROSS_USERS` | Recusa igual. É a última chamada recusada antes de a loja parar |

Que a segunda recusa seja o motivo da parada é hipótese: a loja não escreve por que parou. Lidos no código ou no registro, ainda faltariam:

- o provedor de downloads (`Cannot find com.android.providers.downloads`);
- a loja declara `INSTALL_PACKAGES`, e a sessão de instalação só aceita `REQUEST_INSTALL_PACKAGES`;
- apps em vários APKs, recusados pelo instalador ([AET-205](../../205-instalacao-por-terceiros.md));
- provar em qual HOME o Aether Installer grava quando o pedido vem do laboratório, antes de qualquer entrega a ele.

A loja foi feita para ser app de sistema. Dar a ela um papel com parte desses poderes muda a política de acesso e depende do mantenedor.
 A loja também registrou `MobStoreFile.API is not available`, que o microG não oferece, sem cair por isso. Um popup vazio que toma o foco continua recusado.

O identificador está no `gservices.db` do microG, de onde a loja o lê. Não foi observado o uso dele pela loja. O motivo de uma recusa na sessão de fundo não chega a nenhum log: a saída da autoridade dela se perde, o que atrasou este diagnóstico. As sessões do registro foram apagadas porque o log do microG imprime o pedido inteiro.

## Exame do APK e pedido de token

Tempo do pedido até a resposta, com o microG fechado. Cinco pares ABBA, os dois binários com a mesma instrumentação. A sessão é nova em cada rodada, sem processo aquecido. O cache de disco do macOS não foi esvaziado, então não é uma medida de disco frio.

| | Antes | Depois | Diferença |
| --- | ---: | ---: | ---: |
| Mediana, N=5 | 10,83 s | 3,53 s | −67% |
| Mínimo a máximo | 10,55 a 11,53 s | 3,44 a 3,63 s | |
| CPU da sessão do microG, N=3 | 9,82 s | 2,72 s | −72% |
| Pico de memória residente, N=3 | 516 MB | 414 MB | −20% |

São sete processos nos dois. O processo da tela, que ninguém pediu, fica parado com 5 MB. CPU e memória têm N=3 porque as duas primeiras rodadas contaram o próprio medidor e foram descartadas.

O que resta nos 3,53 s: criar a sessão 0,75 s, `installd` 0,15 a 0,23 s, ART 1,03 s, início do app 0,96 s, outros cerca de 0,6 s.

A primeira vez com um arquivo novo ainda faz o exame completo. Uma medida só: 6,40 s.

## Abertura dos apps do M07

Pedido até o primeiro quadro, mediana em ms, seis aberturas por célula, ABBA. As 60 terminaram com código 0.

| App | Antes | Depois |
| --- | ---: | ---: |
| VLC | 4910 | 3395 |
| Gallery | 3413 | 2788 |
| Notes | 2424 | 2190 |
| Clock | 2653 | 2577 |
| Calculadora | 2420 | 2448 |

A Calculadora ficou igual e o Clock quase igual: APK pequeno tem pouco exame a economizar. A memória física não mudou além de 4% em nenhum. Nenhum destes apps usa os serviços Google.

## Drive original

Drive 212668145, laboratório. Cada linha parava o app, na ordem em que apareceu:

| Sintoma | Causa | Correção |
| --- | --- | --- |
| Recusa na preparação | Biblioteca sem compressão alinhada só a 4 KiB | [AET-236](../../236-bibliotecas-4k-sem-extracao.md) |
| `SecurityException` em `grantUriPermission` | A concessão era recusada sem ver antes se quem recebe existe ou já tem acesso | Ordem do Android: provedor ou app ausente não fazem nada, acesso que já existe dispensa a concessão, e só então vale o manifesto |
| `addAccount: bind failure` | Um terceiro app, de visibilidade indecisa, derrubava a lista inteira de autenticadores | Host e caminho não limitam consulta só por tipo. Um app indeciso fica oculto sozinho |

Sem conta liberada, o Drive pede uma e a tela de login do microG abre em outra janela. Com a conta de teste liberada, recebe um token, chega à `NavigationActivity` e cai: `UnsatisfiedLinkError` em `libcronet.102.0.5005.125.so`, que vem de dentro do microG. **O Drive ainda não funciona.** Nenhum e-mail ou token ficou nos registros do Drive.

## Testes

Biblioteca com `keystore`: 1387 passaram, 22 ignorados. Com `counter-audit`: 1389 passaram, 22 ignorados. Falta a comparação com o Android de referência.
