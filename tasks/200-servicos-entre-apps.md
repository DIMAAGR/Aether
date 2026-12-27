# AET-200 — Serviços e provedores entre apps instalados

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-187 · **Relacionada:** AET-144 (M11)

**Origem.** [Levantamento do ecossistema Google](../docs/research/ecossistema-google.md). Vale para qualquer app, não só para os do Google.

## Problema

O QuickCore só conhece os serviços do próprio app, no próprio processo. `bindService` para outro pacote responde que o serviço não existe. Serviço em outro processo do mesmo app também.

## Critérios de aceite

Com dois apps próprios de teste, assinados com chaves diferentes:

- [x] O consumidor vê o outro pacote somente conforme `<queries>` e recebe a assinatura verdadeira dele.
- [x] `bindService` inicia o provedor uma vez para dois consumidores e entrega o Binder a cada um.
- [x] Serviço não exportado, permissão ausente e assinatura diferente são recusados como no Android 15 de referência.
- [x] Um consumidor que sai ou cancela não afeta o outro. O provedor encerra após o último.
- [x] A morte do provedor chega como `onServiceDisconnected`, e a nova ligação funciona.
- [x] `ContentProvider` exportado de outro app responde, com concessão de URI revogável.
- [x] Serviço declarado em outro processo do mesmo app funciona.
- [ ] Dados, permissões e armazenamento continuam separados, com controles negativos.
- [ ] App que não usa o recurso abre sem processo nem custo adicional, medido antes e depois.
- [x] Settings e CLI mostram os apps em execução a pedido de outro.
- [ ] Casos na suíte diferencial e M00 no encerramento do lote.

## Risco

Um provedor compartilhado amplia o que um app alcança no Mac. Cada concessão vale para um consumidor e termina com ele. Risco [R22](../docs/research/registro.md).

## Desenho

Aprovado no [ADR 105](../docs/decisions/decisoes.md#adr-105--serviço-entre-apps-por-ponte-entre-sessões). Lido em 23/12/2026 sobre c862c2e5:

- `core/app/activity/direct_domain.rs` monta um domínio Binder por app aberto, com um só processo de app.
- `ActivityAuthority::session_client` aceita um PID e um UID. `services.rs` recusa outro pacote e outro processo.
- `binder/policy.rs` dá o UID 10009 a todo app instalado. Sem identidade de apresentação, dois apps passariam por `sharedUserId`.
- `package/authority.rs` já guarda uma lista de pacotes, mas a sessão entrega só o próprio. O manifesto lido não guarda `<queries>`.

| Parte | Dono | Entrega |
| --- | --- | --- |
| 1. Visibilidade | `subsystems/android/package` | `<queries>`, regra do `AppsFilter` e consulta do outro pacote sob demanda, com assinatura e UID de apresentação |
| 2. Segundo processo do mesmo app | `activity/authority`, `direct_domain` | Autoridade por processo, serviço com `android:process` |
| 3. Sessão sem janela | `core/app/activity` | Provedor abre só com serviço e encerra após o último consumidor |
| 4. Ponte | `subsystems/android/binder` | Tradução de objetos, morte, arquivos e limites |
| 5. Autorização | `activity/authority/services` | Exportado, permissão e assinatura, no provedor |
| 6. Provedor de conteúdo | `authority/provider`, `grants` | Consulta e concessão revogável |
| 7. Administração | CLI e Settings | Apps em execução a pedido de outro |

**Parte 1, 23/12/2026.** Concluída em `package/visibility.rs`.

**Parte 2, 23/12/2026.** Concluída. `authority/companions.rs` abre o processo quando um serviço ou um aviso precisa dele, guarda os pedidos até ele ficar pronto e reinicia o serviço depois da morte com a espera do Android. App sem `android:process` não abre canal nem processo a mais.

- Prova: [processes-probe](../tests/fixtures/processes-probe/), mesmo APK (SHA-256 7632322463ea…) no [Android 15](evidencias/200/processes-probe-android.txt) e no [Aether](evidencias/200/processes-probe-aether.txt). As 20 linhas são as mesmas. Muda só a ordem entre aviso e início do serviço, que o Android não garante. Cobre ligação, dados compartilhados, `RunningAppProcessInfo`, morte por sinal 9, reinício e encerramento.
- Suíte: 1254 aprovados, 0 falhas, 20 ignorados. Clippy sem avisos.
- Admissão: processo privado (`:nome`) entra. Processo global continua recusado, porque pode ser compartilhado com outro app.
- Limites: atividade em outro processo, provedor próprio publicado em outro processo e armazenamento liberado com o app aberto, que só chega ao primeiro processo.
- VLC passa desta trava e para na seguinte, o provedor exportado `TVSearchProvider` com `path-permission`, que é a parte 6.

**Parte 4, base, 23/12/2026.** `binder/bridge.rs` liga dois brokers em memória. Os testes cobrem chamada de volta dentro da chamada, objeto que retorna ao dono, ordem de 200 avisos, soltura dos dois lados, fim da ponte com o último uso, morte da outra sessão e referência forjada. Foram 150 repetições sem falha. Ainda não há sessão usando a ponte.

**Partes 3 a 5, 23/12/2026.** Concluídas para serviços. `bindService` acha o outro app instalado, abre a sessão dele sem janela quando preciso e devolve o serviço pela ponte. Exportação, permissão, assinatura e visibilidade são conferidas pelos APKs guardados, nas duas sessões. Um app também entrega a outro um arquivo aberto ou um pipe, com o acesso com que foi aberto.

- Prova: [neighbors-probe](../tests/fixtures/neighbors-probe/), os mesmos APKs no Android 15 e no Aether. Consumidor com outra chave: [Android](evidencias/200/neighbors-caller-android.txt) e [Aether](evidencias/200/neighbors-caller-aether.txt). Consumidor com a chave do provedor: [Android](evidencias/200/neighbors-sibling-android.txt) e [Aether](evidencias/200/neighbors-sibling-aether.txt).
- Iguais: recusa dos serviços privado, de outra assinatura e de permissão não pedida, serviço ausente, app ausente, app fora de `<queries>`, chamada de volta, leitura por pipe, queda do provedor, nova ligação e fim.
- Diferenças: o serviço `Ordinary` é cancelado 2 s depois do pedido. No Aether o provedor ainda estava abrindo, então não chegou a ser criado. A captura do consumidor com a mesma chave no Android parou antes da nova ligação, que lá esperou mais por causa da queda anterior.
- Tempo no Mac de 8 GB: primeira ligação em 2,4 a 2,8 s, com o provedor fechado. Nova ligação após a queda em 3,2 a 3,5 s, das quais 1 s é a espera do Android. No emulador, com o sistema já aberto, 1,1 s e 1,2 s.
- Falha encontrada na prova: o macOS esvazia um soquete enviado a uma conexão que ninguém aceitou ainda. A primeira ponte caía sempre e só a segunda tentativa valia. Agora o provedor atende antes de receber os canais.
- Suíte: 1266 aprovados, 0 falhas, 20 ignorados. Clippy sem avisos.
- Falta provar o custo de quem não usa o recurso. `startService` de outro app ainda não existe.
- Limite: cada app se vê com o UID 10009 e vê os outros com o número da sessão. Os dois lados não mostram o mesmo número.

**Parte 6, 23/12/2026.** Concluída. `getContentProvider` acha a autoridade de outro app visível, responde na hora sem o provedor e avisa o app quando a sessão do outro o entrega, como o Android faz enquanto um processo abre. Para achar o dono, só o manifesto de cada APK é lido. O APK escolhido passa pela verificação completa antes do uso.

- Permissões de leitura, escrita e caminho são conferidas nas duas sessões. `grantUriPermission` e `revokeUriPermission` valem para os provedores do próprio app e acabam com a sessão.
- A ponte troca o UID que o app escreve em `AttributionSource` pelo número dele na outra sessão. Sem isso o provedor recusa toda chamada.
- `IPermissionChecker` passou a existir. `ContentProvider.getType` e todo provedor com permissão dependem dele.
- `notifyChange` e observadores de URI passaram a funcionar, também para provedores do próprio app, onde faltavam. Entre sessões, a mudança chega a quem está ligado à outra naquele momento.
- Prova: a mesma [neighbors-probe](../tests/fixtures/neighbors-probe/), agora com três provedores. Consulta pequena e de 600 linhas, tipo, inserção com observador, atualização, erro do provedor, arquivo, recusa por permissão, concessão, revogação, autoridade desconhecida e queda do provedor. As 62 linhas do consumidor com outra chave são as mesmas no Android 15 e no Aether, menos uma.
- Diferença: um provedor não exportado que concede URIs, com a sessão dele já aberta e sem concessão, devolve vazio em vez de `SecurityException`. Só a outra sessão sabe o que foi concedido, e esperar por ela dentro da chamada poderia travar as duas.
- [Dois consumidores ao mesmo tempo](evidencias/200/neighbors-two-consumers-aether.txt), um com cada chave: um só processo do provedor atendeu os dois.
- A captura do consumidor com a mesma chave no Android terminou antes da queda do provedor. Até ali as linhas são iguais, menos a mesma diferença.
- Um app que cai ao abrir é tentado duas vezes, e quem espera sabe na hora. Antes a sessão tentava sem parar por 55 s.
- Três execuções com espera de 22 a 24 s terminaram com a janela fechada antes da hora. As seis seguintes, uma delas também de 24 s, terminaram bem. A causa provável é a tela do Mac bloqueada: quatro janelas daquele período fecharam por isso, com `screen_locked=1` no registro. A correção está na [AET-187](187-ecossistema-google.md#primeiros-apps-de-fora-do-google--23122026).
- Suíte: 1272 aprovados, 0 falhas, 20 ignorados. Clippy sem avisos.
- Limites: concessão guardada (`takePersistableUriPermission`) de outro app, concessão por `Intent`, morte do cliente quando um provedor estável cai, observador de um app que não está ligado ao outro e UID que o app escreva nos próprios dados.

**Parte 7 e consulta de outro pacote, 23/12/2026.** Concluídas.

- `aether list installed` mostra `em uso por outro app`, e o JSON ganhou `serving`. O Aether Settings mostra **In use by another app** e o botão **Stop**. Desinstalar ou limpar dados encerra antes a sessão sem janela.
- `getPackageInfo`, `getApplicationInfo`, `getPackageUid`, informações de componentes, `resolveContentProvider`, `resolveService` e `queryIntentServices` com o pacote nomeado respondem sobre outro app visível. Entraram `checkSignatures`, `checkUidSignatures`, `hasSigningCertificate`, `hasUidSigningCertificate` e `getNameForUid`. A assinatura vem do APK verificado. Quem chamou um app passa a ser visto por ele, como no Android.
- Prova com a [neighbors-probe](../tests/fixtures/neighbors-probe/) ampliada: consumidor com [outra chave](evidencias/200/neighbors-packages-caller-aether.txt) recebe -3, e com a [chave do provedor](evidencias/200/neighbors-packages-sibling-aether.txt) recebe 0. Um app instalado fora de `<queries>` recebe a mesma resposta de um que não existe. Estas perguntas ainda não rodaram no Android de referência.
- Dois consumidores ao mesmo tempo, quatro voltas: fechar um não afeta o outro. Abrir com janela o app em uso troca a sessão, e o consumidor é religado.
- Falha encontrada na prova: a sessão de um consumidor caía quando o provedor morria enquanto outro consumidor o usava. A resposta levava a referência de um provedor já morto. Agora o provedor sai da lista na hora, quem esperava é atendido depois da volta, uma vez, e uma resposta recusada falha só aquela chamada.
- O processo confinado não alcança o soquete onde as sessões se encontram, nem em uma pasta que ele pode ler. Teste `confined_child_denies_outside_access`.
- Suíte: 1279 aprovados, 1 falha, 20 ignorados. A falha é de `visual_own_priority_does_not_grant_a_child_or_peer`, que exige prioridade 0, e o terminal tinha iniciado a suíte com prioridade 5. Isolado passou 28 vezes em 28. Clippy sem avisos.
- Limites: consulta de serviços ou atividades sem pacote nomeado compara só com o próprio app, `getInstalledPackages` não responde e as permissões do outro app são as do momento da primeira pergunta. Falta `startService` de outro app.

### Desenho das partes 3 a 5

1. **Participante `Peer`.** Em cada sessão, o outro app é um participante do domínio Binder com UID e contexto SELinux próprios. O UID vem do nome do pacote e não muda entre aberturas.
2. **Ponte.** `binder/bridge.rs`. Cada conversa usa um par de threads, uma por sessão, ligadas por um canal. Uma chamada de volta no meio de outra segue pelo mesmo par. Um objeto vira o nó `base + referência` no outro lado. O broker ganha a operação que retira um nó ocioso ou morto, para as duas contagens não divergirem.
3. **Ligação.** O consumidor decide na hora, pelo manifesto do provedor, se o serviço existe, é exportado e permitido. Depois manda o pedido sem esperar, para duas sessões nunca travarem uma à outra. O provedor confere de novo com a identidade do canal. A conexão do app atravessa a ponte como objeto, então `connected`, morte e nova ligação seguem o caminho normal do Android.
4. **Sessão sem janela.** O app chamado inicia o processo e publica provedores, sem lançar atividade. Se já estiver aberto, a mesma sessão atende. Sem consumidores, a sessão sem janela encerra.

As partes 1 e 2 não dependem da ponte. Nenhuma parte lê outro app se o manifesto não pedir.

## Parte 7. Tela de outro app (plano de 27/12/2026)

**Estado: provada na `0.23.51+209`**, com a tela do Mac desbloqueada: 31 de 31 respostas iguais ao Android 15. Falta só fechar a janela à mão sem responder. É a base do login por um autenticador de outro app ([AET-201](201-contas-locais.md)), caso do microG.

**Hoje, lido no código em `0bf67e46`:**

- `authority/accounts.rs` responde `UNSUPPORTED_OPERATION` quando o resultado traz uma tela e quem pediu é outro app.
- `handoff.rs::destination` só aceita Activity do próprio pacote, endereço da web ou pedido atendido pelo Mac.
- A sessão sem janela (`presenter::attend`) chama `direct_domain::run` sem canal de quadros. Com `background`, `FINISH_ATTACH_APPLICATION` não lança Activity e `leave_when_unused_at` encerra a sessão ociosa.
- `presenter::show` liga a janela à sessão por dois pares de soquetes. A janela é um processo à parte, aberto depois que o app está pronto.

**Desenho.** A sessão que já atende o pedido abre a própria janela quando uma tela for pedida.

1. `attend` cria os mesmos pares de `show`, mas não abre o processo da janela.
2. O app que pediu chama `startActivity` com o pacote do outro. `destination` ganha `Destination::Neighbor`. A sessão dele confere visibilidade, exportação e permissão no manifesto, como já faz com serviços, e envia `SCREEN` pela ligação `LINK` sem esperar.
3. A sessão dona confere tudo de novo com a identidade do canal, lança a Activity com `launch()` a partir de `State::Attached` e avisa o supervisor, que abre a janela.
4. Fechar a janela termina a Activity e volta a sessão para `Attached`. Ela não encerra enquanto outro app a usar.
5. Na tela de conta, o Intent leva um Binder de resposta que pertence à sessão dona. Ela confere de novo o Intent que volta do outro app, como o Android: a tela precisa ser exportada, e só entra o objeto de uma sessão de conta ainda aberta. O plano inicial era guardar o original, mas quem pede pode abrir qualquer tela exportada de qualquer forma.

**Alternativas descartadas.** Encerrar a sessão e abrir outra com janela perde o pedido em andamento, que vive na memória do processo. Mostrar a tela na janela de quem pediu mistura dois apps no mesmo compositor e enfraquece a separação entre sessões.

**Perguntas do plano.** As duas primeiras foram respondidas pelo Android 15 com a [screens-probe](../tests/fixtures/screens-probe/), 31 respostas iguais em quatro rodadas ([referência](../tests/differential/screens.expected)).

| Pergunta | Resposta |
| --- | --- |
| Uma tela de autenticador não exportada abre para outro app? | Não. `startActivity` lança `SecurityException`, e quem pediu a conta fica sem resposta até desistir |
| Que resultado recebe quem usa `startActivityForResult` com uma tela em outra tarefa? | Cancelado na hora (`0`, sem dados). A tela abre sem chamador e como raiz da tarefa |
| `serve_visual` aceita canal de quadros sem leitor até a janela abrir? | Pela leitura do código, sim: `poll` só inclui o canal depois de um quadro oferecido. Confirmado nas sessões de contas, que não abrem janela |
| Quanto custa criar sempre a porta de `IosurfaceHub` do Zephyr? | Nada fora da dispersão: 102,5 MB antes e 96,5 MB agora, mediana de cinco |

A referência também mostrou:

- O resultado chega entre a pausa e a volta (`pause result resume`). É a sequência que a volta das Configurações já usa aqui.
- A tela vê quem pediu com `getCallingPackage` só quando há resultado a devolver. O referrer é o app que pediu, menos na primeira abertura, em que veio vazio. A hipótese é o filtro de visibilidade do Android: o dono só passa a ver quem o abriu depois dessa abertura.
- Tela não exportada ou com permissão que falta dá `SecurityException`. App que não se vê e classe que não existe dão `ActivityNotFoundException`.
- Se o dono cai com a tela aberta, quem pediu recebe cancelado.

**Passo 1, objetos nos extras (27/12/2026). Concluído.** Um Intent para uma Activity do próprio app, e o resultado que ela devolve, levam os objetos dos extras: referências do app (`ResultReceiver`, `Messenger`) e `PendingIntent` vivo da sessão. Antes a abertura era recusada. A autoridade segura cada referência enquanto existir uma cópia do Intent (`binder/kept.rs`). Continuam recusados arquivo, nó que não é `PendingIntent` do app e objeto destinado ao Mac. Teste `a_launch_carries_the_objects_of_its_extras_and_lets_them_go`, suíte com 1.344 aprovados. Falta ver em um app com janela.

**Passo 2, a tela (27/12/2026, `0.23.44+202`). Implementado.** Código em `authority/neighbors/screens.rs` e `presenter.rs`. [Evidência](evidencias/200/README.md).

- A janela abre com o primeiro quadro. Uma tela que termina sem desenhar não abre janela, e a sessão volta a atender.
- Uma tela que mostrou janela encerra a sessão ao terminar. Se outra tela já espera, usa a mesma janela. O pedido que chegou tarde vai para a sessão seguinte.
- Abrir por alias que não é o do launcher passou a funcionar, e `getLaunchIntentForPackage` responde por outro app visível.
- **Limite.** Com a tela do Mac bloqueada, a janela não apresenta nem fecha, e o próximo pedido espera o desbloqueio. Causa vista em 27/12/2026: o macOS não chama o aviso de apresentação do quadro, nem como descartado, e a janela só fecha depois dele. Mudar isso pede uma mensagem nova no protocolo da janela. Fica para a [janela em Rust](211-zephyr-apresentador-rust.md), que precisa fechar sem ter mostrado nada.
- **Resolvido em parte na `0.23.52+210`.** A janela que nunca mostrou nada fecha. Com o Mac bloqueado, a sonda foi de 16 para 26 de 31, e a escolha de conta, de 81 para 85 de 91. As seis restantes da escolha dependem de alguém ver a lista. Nas telas, sobra uma segunda tela aberta sobre outra que nunca apareceu: ela espera o desbloqueio.

**Passo 3, o fim de uma sessão (27/12/2026, `0.23.51+209`). Concluído.** No Android, o processo do app continua depois que a janela fecha. Aqui a sessão acaba com ela, e um pedido de conta podia chegar no meio disso.

- A sessão avisa quem falou com ela se fica ou se está terminando (`STAYS`). Terminando, ela não começa um pedido novo.
- Quem pediu guarda para a próxima sessão o que não foi começado, até o limite de tentativas que já existia. Tela que o usuário deixou é cancelada. Queda durante o atendimento continua sendo erro, como no Android.
- O dono passa a ver o app que o abriu, e o referrer deixa de vir vazio a partir da segunda abertura.

**Recusas a provar.** Activity não exportada, permissão que falta, app que não se vê, pedido sem Activity em primeiro plano, segunda tela com a primeira aberta, app dono que morre com a tela aberta, Intent trocado por quem pediu.

**Critérios.**

- [x] `look.ask_add` de outro app abre a tela do autenticador e o resultado chega a quem pediu.
- [ ] Fechar a janela sem responder entrega `cancelado` a quem pediu.
- [x] A sessão sem janela que nunca mostra tela gasta a mesma memória de antes, dentro da dispersão.
- [x] Todas as recusas acima, com teste.
- [x] Mesmas respostas do Android 15 no `accounts-probe`.

**Fica fora.** Tela de outro app por `PendingIntent`, por ação implícita e a escolha entre vários apps. O consentimento do token e a escolha de conta são telas do sistema, tratadas na AET-201.

**Settings.** Nada a configurar.
