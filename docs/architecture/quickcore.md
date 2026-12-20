# QuickCore — arquitetura da autoridade do ambiente hospedado

Etapa B da [AET-169](../../tasks/169-quickcore-autoridade.md), sob o [ADR 085](../decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado), o [QGK](qgk.md) e a [taxonomia](../../RULES.md). Direção aprovada pelo mantenedor em 19/12 (B1, B3 e B4). As decisões ainda abertas estão marcadas como tal. As evidências vêm da etapa A, em [tasks/evidencias/169](../../tasks/evidencias/169/).

**Revisão 2 (19/12).** Incorpora a revisão externa pedida pelo mantenedor. Mudanças em relação à revisão 1:

- o QuickCore compõe e supervisiona, e a semântica fica nos subsistemas (seção 2);
- o Service Manager só resolve referências e não fica no caminho das transações;
- o PID não existe em transação oneway (seção 3);
- operações do QGK completas e consumidores múltiplos (seção 5);
- resolução de capacidades genérica, sem perfil por APK (seção 6);
- dono do SettingsProvider (seção 7);
- indisponibilidade separada de contrato não implementado (seção 8);
- manifesto do que cada regime executa (seção 4).

## 1. O que o app observa

A compatibilidade é externa (ADR 085, regra 5). Do processo do app, observa-se:

1. **Chamadas do app ao sistema por Binder, com nome.** Na baseline b55, os primeiros despachos do Counter foram sempre os mesmos nas seis aberturas:
   - `activity` (4 códigos), `activity_task` (1), `package` (7), `window` (3) e `display` (4);
   - `input_method` (3), `accessibility` (4), `connectivity` (1), `network_management` (1) e `voiceinteraction` (1);
   - além dos que já são do Aether: `SurfaceFlinger`, `SurfaceFlingerAIDL` e o alocador gráfico.

   Pelas [tabelas AIDL r1](../../tests/differential/aidl/r1-transactions.tsv) do G4, esses códigos são:
   - `activity`: `attachApplication`, `finishAttachApplication`, `getContentProvider` e `checkPermissionForDevice`;
   - `activity_task`: `getActivityClientController`;
   - `package`: `getPackageInfo`, `getApplicationInfo`, `getPackagesForUid`, `hasSystemFeature`, `notifyDexLoad`, `getSdkSandboxPackageName` e `queryProperty`;
   - `window`: `openSession`, `getCurrentAnimatorScale` e `hasNavigationBar`;
   - `display`: `getDisplayInfo`, `registerCallbackWithEventMask`, `getPreferredWideGamutColorSpaceId` e `getOverlaySupport`.

   Esse conjunto é **referência de validação, não insumo de ativação** (seção 6). Ele mostra o mínimo que um app simples já exige. Os cinco APKs externos citam 41 serviços (A6).
2. **Chamadas do sistema ao app** por nós anônimos: `IApplicationThread` (bindApplication, scheduleTransaction), `IWindow` e callbacks registrados pelo app. O instrumento `binder-first` só vê nomes. O contador da C3 identifica esses nós pelo descritor.
3. **Provedores de conteúdo do sistema**, sobretudo `settings`, com consultas, alterações e observadores (seção 7).
4. **Criação do processo e identidade:** protocolo do zygote, UID e GIDs de `packages.list`, contexto SELinux e diretórios de dados.
5. **Recursos declarados** (`hasSystemFeature`), que decidem se o app pede um serviço (A6).

`LocalServices` e os dependentes no boot (A4) existem **só dentro do SystemServer**. Importam nos regimes SystemServer e Híbrido. No QuickCore, o contrato a preservar é o desta seção.

## 2. Donos e fronteiras (B1)

O QGK §3 vale para o código do `core`: o QuickCore não implementa capacidades especializadas, e ser usado por vários Gates não basta para uma função entrar no núcleo. **Ser a autoridade do ambiente não significa implementar toda a semântica dele em `core/app`.** O QuickCore compõe, supervisiona e coordena. Cada subsistema é dono da sua semântica.

| Responsabilidade | Dono | Onde |
|---|---|---|
| Composição do ambiente, escolha do regime, ordem de aquisição e liberação | QuickCore | `core/app` |
| Supervisão de processos (workers, morte, contenção) | QuickCore | `core/app` (já existe) |
| Ciclo de vida do ambiente (Dormant, Activating, Active, Cooling) | QuickCore | `core/app` |
| Semântica do ciclo de vida das Activities (transações, pilhas, resultados) | autoridade de atividades | `subsystems/android/activity` (novo) |
| Resolução de pacotes, consultas e `packages.list` | autoridade de pacotes | `subsystems/android/package` (já tem manifest, dex e inventário) |
| Permissões, AppOps e concessões de URI | autoridade de permissões | `subsystems/android/permissions` (novo) |
| Usuários Android | autoridade de usuários | `subsystems/android/users` (novo, um usuário) |
| Configurações (`settings`, `content`) | a decidir | seção 7 |
| Janelas, displays, foco, entrada e apresentação | autoridade gráfica | `subsystems/android/display` e autoridade de janelas (AET-119) |
| Áudio | autoridade de áudio | `subsystems/android/audio` (AET-153) |
| installd, vold, keystore, gatekeeper, lmkd, health, netd, propriedades | autoridades existentes | `subsystems/android/*` |
| Transporte Binder, broker e `host_service` | subsistema Binder | `subsystems/android/binder` |
| Operações nativas do macOS | plataforma | `platforms/macos` |

Os diretórios novos só nascem com consumidor concreto na C1 (QGK §18, critério 1). Não há trait genérica de "serviço" nem registro dinâmico enquanto uma função ou um `enum` bastar (critério 2).

**Caminho de uma chamada.** O Service Manager resolve o nome e devolve a referência. Depois, as transações vão direto pelo Binder do Aether ao nó do dono. Nem o Service Manager nem o QuickCore ficam no caminho frequente (ADR 083).

```
Processo do app (ART original, framework.jar r1)
   │
   ├─ descoberta ────────────► Service Manager original (nome → referência; SELinux r1)
   │
   │  referência resolvida
   ▼
Binder do Aether (broker da sessão)
   ├─► autoridade de atividades  ─┐
   ├─► autoridade de pacotes      │  nós registrados por host_service
   ├─► autoridade de permissões   │  (mesmo nome, descritor e códigos r1)
   ├─► autoridade gráfica         │
   ├─► autoridade de áudio        │
   └─► …                         ─┘
   ◄── IApplicationThread / IWindow / callbacks (nós anônimos do processo do app)

QuickCore (core/app): compõe as autoridades, supervisiona os processos,
conduz o ciclo de vida. Não recebe as transações.
```

**Critério 6 do QGK (§18).** As autoridades de pacotes, atividades e permissões assumem responsabilidades que o upstream oferece no PackageManager e no ActivityManager. A justificativa técnica a registrar no ADR 085:

- **custo medido:** o PMS gasta 1329,5 ms, 43% do boot por classe (A8), e o laço do statsd consome cerca de 45% da CPU ociosa (AET-168);
- **autoridade duplicada:** sete estados têm dois donos em potencial (A7);
- **objetivo do ADR 085:** a produção não depende do SystemServer.

Continua upstream o que não exige SystemServer: Service Manager, linker, namespaces, ART, framework.jar no processo do app e o formato dos arquivos persistentes.

## 3. Apresentação dos serviços (B3, a questão aberta do ADR 085)

Na composição local da G12.1, o supervisor associa HostedActivity ao app admitido. O endpoint nativo usa UID 1000 e o contexto r1 `u:r:system_server:s0` para publicar os nomes no gerenciador original. O broker distingue esse papel da referência e restringe os pares ao gerenciador, compositor e app correspondente. A sessão recusa dois donos ou a referência junto do dono hospedado. O provedor de settings permanece anônimo. A ligação ao supervisor Android segue pendente.

**Janela, etapa C.** A [política da imagem](../../tasks/evidencias/169/janelas-g12.md#política-da-publicação-e-da-descoberta) separa publicação e atendimento. O compositor é dono do nó de janela, da sessão e da cena. Só o publicador autorizado pode registrar a referência remota no Service Manager e entregá-la no mapa comum de bindApplication. O app usa o nó diretamente. O modelo recebe o token de atividade numa chamada privada síncrona, uma vez por composição, com identidade do publicador e objeto traduzido pelo broker. Ativação e equivalência pendentes.

**Proposta.** O serviço que muda de dono mantém o nome, o descritor AIDL e os códigos de transação r1. Ele é registrado no Service Manager original como `host_service` do domínio Binder da sessão ([host_service.rs](../../src/subsystems/android/binder/host_service.rs)), o mecanismo que já serve o AudioPolicy desde o build 52.

| Aspecto | Contrato | Como, e o que falta provar |
|---|---|---|
| Nome | `activity`, `package`, `window`… | Registro no Service Manager original. A política SELinux r1 continua decidindo quem registra e quem consulta. |
| Descritor | `android.app.IActivityManager`… | `enforceInterface` sobre o Parcel canônico (AET-156). |
| Códigos | `TRANSACTION_*` do AIDL r1 | Tabela por interface extraída das classes `Stub` r1, com teste de cobertura. Um código sem dono responde como o `Stub` r1 a um código desconhecido. |
| Exceções | `Parcel.writeException` r1 | Codificação igual, comparada na suíte diferencial. |
| Identidade | **UID e SID autoritativos; PID só em transação síncrona** | Transação oneway não traz o PID do chamador ([host_service.rs:84](../../src/subsystems/android/binder/host_service.rs#L84)). Nenhuma autorização depende de PID numa interface oneway. |
| oneway | ordem por nó, sem resposta | A ordem FIFO por nó destino precisa valer no broker. Prova na C1. |
| Reentrada | chamada aninhada no mesmo fio, por exemplo o app chamando `activity` durante um callback do sistema | O broker precisa entregar a transação aninhada ao fio que espera. **Não demonstrado para os contratos novos.** |
| Concorrência | vários apps e fios ao mesmo tempo | Pool de fios por autoridade, sem lock global. Cada autoridade define a própria exclusão. |
| Morte e referências | `linkToDeath` nos dois sentidos, contagem de referências dos nós do app | Nós do broker e [NodeHold](../../src/subsystems/android/binder/node_refs.rs). A morte do app vira Gate OUT. A drenagem antecede o Free. |
| Parcelables | `ApplicationInfo`, `ActivityInfo`, `Configuration`… | Codificadores Rust escritos a partir do `writeToParcel` r1, com **igualdade byte a byte** contra a referência nos mesmos dados. |

Hoje o `host_service` já atende dez serviços nativos: installd, vold, storaged, netd, keystore, gatekeeper, health, alocador gráfico, SurfaceFlinger e AudioPolicy. Nenhum deles tem Parcelables grandes, callbacks para o app nem reentrada como AMS, PMS e WMS. Isso não demonstra que o mecanismo atende esses três. Cada garantia marcada acima como não demonstrada vira critério da C1, com teste próprio, antes de qualquer transferência.

| Alternativa | Avaliação |
|---|---|
| `host_service` com autoridade Rust | Preferencial |
| Fachada Java num processo ART enxuto (framework.jar sem services.jar, estado nas autoridades Rust) | Contingência **por interface**, só com evidência de que o codificador Rust é desproporcional. Mantém um processo ART residente. Troca registrada, nunca silenciosa. |
| Alterar os managers no processo do app | Rejeitada, porque quebra a compatibilidade externa |
| Encaminhar ao SystemServer | Proibido no regime QuickCore |

**Decisão (19/12):** o mantenedor aprovou a direção, com `host_service` preferencial e as correções desta revisão. Registrada no [ADR 085](../decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).

## 4. Os três regimes (B4)

**Disponibilidade experimental em C.** Por solicitação do mantenedor, a [CLI do build 56](../../tasks/evidencias/169/regimes.md) permite as três seleções durante a implementação. A tabela abaixo descreve o destino. Ainda não há nova transferência no Híbrido e a preparação QuickCore pode terminar antes de criar o processo. O manifesto declara o plano da sessão, sem atestar prontidão ou equivalência.

| Regime | O que sobe | Quem atende cada nome | Uso |
|---|---|---|---|
| **SystemServer** | Infraestrutura do Aether + SystemServer original | O original | Referência funcional e de desempenho |
| **Híbrido** | Infraestrutura + SystemServer + responsabilidades transferidas | Tabela estática de donos por build | Transição e caça de contratos |
| **QuickCore** | Infraestrutura + QuickCore. **Sem SystemServer** | Autoridades do Aether, hospedeiro e indisponibilidades | Produção |

A **baseline histórica** `baseline/b55` (A0) fica separada dos três.

**Seleção.**

- Um único ponto de decisão: `enum Regime` na composição da sessão em `core/app`, escolhido por argumento explícito da CLI no laboratório.
- Subsistemas e autoridades não conhecem o regime. Recebem da composição só as concessões e os registros que lhes cabem.
- Os três regimes usam os mesmos insumos: mesma semente de volume (clone APFS), mesmos APKs e fixtures, mesmas propriedades de produto (salvo os recursos declarados que o regime define) e mesmas otimizações compartilhadas.

**Manifesto do regime.** Cada sessão grava na evidência, por responsabilidade da [matriz B2](../../tasks/evidencias/169/matriz-b2.tsv), três listas:

- **ativas:** com o dono e a indicação de transferência;
- **eliminadas:** com o motivo e a linha da matriz;
- **indisponíveis:** marcadas como legítimas ou como contrato não implementado (seção 8).

A [projeção G11.1](../../tasks/evidencias/169/hibrido-g11.md) usa planned_default_owner para o subconjunto visual atribuído ao default_owner e reasons para distinguir as omissões compartilhadas. Conferir as tentativas de oferta pelo PID em separado. A publicação efetiva e a aquisição exigem evidências próprias.

A comparação da etapa G lê o manifesto e separa **redução legítima de trabalho** de **ausência de funcionalidade**. O ganho de uma responsabilidade que ficou sem dono não conta como ganho.

**Limite do Híbrido.** Um serviço só sai do SystemServer original se o r1 permitir desligá-lo de forma limpa: por `config.disable_*`, por ausência de recurso ou por não ser iniciado pelo `SystemServiceManager`. O núcleo (AMS, ATMS, PMS, WMS e UserManager) não sai do SystemServer em execução sem reescrevê-lo. **O núcleo só muda de dono no QuickCore**, por operação inteira, com a referência em sessão separada. O Híbrido transfere a periferia, e o manifesto diz qual.

## 5. Operações do QGK (B1)

O QGK §5 separa três dimensões:

- **geração** de cada autoridade: dormente, preparando, pronta, retida, em falha ou encerrando;
- **demanda** de cada consumidor: pendente, acoplada ou encerrada;
- **execução:** cada transação, com seu prazo.

Uma autoridade pronta tem zero ou muitos consumidores. **Gate OUT encerra uma posse e não é Free.** Free exige ausência de trabalho, de referências e de dependências. No último OUT, o dono decide entre liberar e reter por política explícita. **Free também não apaga estado persistente:** pacotes, permissões e configurações ficam no volume.

O vocabulário é aberto (QGK §5). Só se implementa a operação que o contrato local exige, sem `enum` universal de operações:

| Operação | Onde é exigida | Decisão e prova |
|---|---|---|
| Gate IN | Admissão do app (já existe) e primeira demanda de uma capacidade (seção 6) | Autentica a demanda antes do acesso. |
| Await | Prontidão de cada autoridade, dada pelo dono. Por exemplo, `package` fica pronto com o catálogo carregado, e não pela observação de `package.offers.observed` (A1, item 2) | Cada consumidor espera independentemente. |
| Couple | Entrega da referência e da concessão a cada consumidor | Valida juntos identidade, geração, direito e disponibilidade. |
| Execute | Transação direta no nó da autoridade | Sem intermediário (ADR 083). |
| Gate OUT | Morte do processo do app, `finish` ou fechamento da sessão | Retira a posse de quem sai. Os outros consumidores seguem. |
| Free | Último consumidor de uma autoridade sob demanda, ou fim do ambiente | Depois da drenagem (NodeHold, BR_* pendentes), em ordem inversa das dependências. |
| Cancel | Início de Activity ou bind cancelado antes do `bindApplication` | Retira só a demanda pendente. Se Couple venceu, devolve a posse por OUT. |
| Revoke | Revogação de permissão ou de concessão de URI; morte com identificador reutilizado | Invalida antes de drenar e recusa callbacks da geração antiga. |
| Try | `checkService` e consultas que não podem esperar | Distingue indisponível, negado e ocupado sem bloquear. |
| Retain | Catálogo de pacotes analisado entre sessões; pré-carga do ART | Limite de bytes e de prazo. Os digests são revalidados no reuso. A autorização nunca é retida. |
| Trim | Pressão de memória sobre caches reconstruíveis de `PackageInfo` e de recursos | Nunca invalida empréstimos em voo. |
| Inspect | Diagnóstico ao estilo `dumpsys` e instrumentos da C3 | Não ativa autoridade dormente nem renova prazo. |
| Reset | Falha de uma autoridade com causa validada | Um único recuperador. As concessões antigas não são restauradas: os consumidores readquirem. |

**Vários apps num ambiente.** As autoridades são do ambiente, não do app. O encerramento de um app retira só as posses dele: janelas, concessões de URI, receptores, callbacks e nós. As autoridades usadas por outros consumidores seguem. O encerramento ordenado do build 54 passa a ser conduzido pelo QuickCore, sem `ShutdownThread` (A1, item 21).

## 6. Resolução de capacidades

O QuickCore **não** conhece de antemão os serviços que um APK vai usar. Admitir um APK e resolver capacidades são responsabilidades diferentes. Um app nunca testado no desenvolvimento passa pelo mesmo caminho.

| Situação | Comportamento |
|---|---|
| Capacidade fundamental | Pronta com o ambiente: atividades, pacotes, permissões, usuários, configurações e janelas |
| Capacidade opcional com dono | Oferta registrada. Gate IN no primeiro despacho e Free com o último consumidor, como na AET-125 |
| Capacidade pedida depois | Resolvida pelo nome, pelo contrato e pelo dono, sem lista por app |
| Capacidade não autorizada | Recusa com o erro do contrato r1 (`SecurityException`, permissão negada) |
| Capacidade sem suporte no produto | Indisponibilidade compatível (seção 8) |
| Capacidade compartilhada | Mesma geração, com concessões independentes por consumidor |

O conjunto observado na seção 1 serve para validar e medir. Não decide o que sobe.

## 7. Configurações (`settings`)

O SettingsProvider não é só dado. Ele atende:

- `call` e `query` nos três namespaces (system, secure e global);
- alterações com verificação de permissão (`WRITE_SETTINGS`, `WRITE_SECURE_SETTINGS`);
- separação por usuário;
- a geração por chave que sustenta os caches do processo do app (`Settings.NameValueCache` e o GenerationRegistry em memória compartilhada);
- a notificação de observadores pelo serviço `content` (ContentService).

**Fato medido:** na baseline b55, `/system/priv-app/SettingsProvider/SettingsProvider.apk` é aberto pelo PID do system_server (32831). O installd cria os dados de `com.android.providers.settings` com UID 1000 (`android.uid.system`). O provedor roda **dentro do system_server**, e sem SystemServer fica sem processo.

Hoje, [user_settings.rs](../../src/subsystems/android/user_settings.rs) só valida invariantes do estado persistido. Não atende o contrato.

| Alternativa | Avaliação |
|---|---|
| **Autoridade de configurações em Rust** (`subsystems/android/settings`): `IContentProvider` de `settings`, geração em memória compartilhada, observadores por `content` e persistência no mesmo XML binário | Preferencial pela ordem do ADR 085. Exige o contrato de `call` com os códigos r1 e o formato do `Bundle`. |
| **SettingsProvider original num processo ART próprio**, sem SystemServer | Upstream isolado. Reaproveita toda a semântica, mas precisa de `content`, `package` e `activity` prontos para publicar o provedor, e mantém um processo ART. Contingência. |

O dono de `content` (registro de observadores, `notifyChange` e sincronização) entra na mesma decisão, porque o provedor notifica por ele.

**Fato medido (captura do G5, 19/12):** numa abertura do Counter, o app fez três `call` (21), todos `GET_global` com `_track_generation`: `render_shadows_in_compositor`, `force_resizable_activities` e `show_angle_in_use_dialog_box`. Os três valores eram nulos, com índices de geração 0, 1 e 2, geração 1 e um `MemoryIntArray` por descritor de arquivo. Não houve nenhuma chamada a `content` nem escrita. Fixture: [r1-counter-captures.txt](../../tests/fixtures/quickcore/r1-counter-captures.txt).

**Decisão (G8, 19/12/2026):** **autoridade de configurações em Rust**, restrita ao subconjunto que a captura mostrou: leitura `GET_*` com geração, sobre o mesmo XML persistido e a mesma região `SharedRegion::Settings` do broker. Cada outro método recebido, inclusive escritas, `LIST_*`, `RESET_*`, monitores de `config` e observadores de `content`, é recusado e contado como **contrato ausente**. Ele entra quando um consumidor aparecer na contagem.

- **Motivos.** A captura confirmou a hipótese de leitura. A autoridade Rust não cria processo residente e não depende de `activity` para publicar o provedor.
- **Alternativa mantida como contingência:** o SettingsProvider original num processo ART próprio, se a contagem de contrato ausente dos apps do catálogo mostrar escritas ou observadores em volume que justifique a semântica completa.
- **Condição de revisão:** valores diferentes da referência para as chaves capturadas, ou contrato ausente de `settings` na bateria D.

A investigação está em [settings-g8.md](../../tasks/evidencias/169/settings-g8.md).

## 8. Indisponibilidade e contrato não implementado

São coisas diferentes, e a matriz e o manifesto as registram em separado.

**Legitimamente indisponível.** O produto declarado não tem a capacidade. A resposta deve ser a de um aparelho Android real sem ela, e varia por manager, conforme o `ServiceFetcher` de cada um em SystemServiceRegistry r1 e o código do próprio manager:

- o recurso não é declarado;
- `getSystemService` devolve `null` (o `CachedServiceFetcher` trata `ServiceNotFoundException`);
- o manager lança exceção;
- o manager existe e responde vazio.

"Não encontrado" **não** é a resposta padrão correta. `ActivityManager.getService()`, por exemplo, usa um Singleton sobre `IActivityManager.Stub.asInterface(ServiceManager.getService(...))`. Com o nome ausente, o app falha com `NullPointerException`, coisa que nenhum aparelho real faz. A resposta de cada nome vem da referência com a capacidade ausente, na suíte diferencial.

**Contrato ainda não implementado.** O produto deveria ter a capacidade, e o Aether ainda não a atende. O broker conta cada consulta como `contrato ausente`, o manifesto lista o caso e a etapa D o trata como falha. Nunca é apresentado como indisponibilidade legítima.

## 9. Matriz de responsabilidades (B2)

[matriz-b2.tsv](../../tasks/evidencias/169/matriz-b2.tsv) é gerada por [matriz_b2.py](../../tasks/evidencias/169/matriz_b2.py) a partir de A2, A6 e dos despachos da baseline. Usa as classes de responsabilidade e os tipos de dependência da tarefa.

São 171 linhas: as 146 classes do inventário, os 24 nomes que o próprio `SystemServer.java` publica sem uma classe `SystemService` (como `network_management`, `statusbar` e `platform_compat`) e o SettingsProvider, que não é classe do services.jar.

| Classe | Linhas |
|---|---|
| sob demanda | 89 |
| contrato Android com fachada de compatibilidade | 17 |
| infraestrutura interna dispensável do SystemServer | 15 |
| legitimamente indisponível | 14 |
| já exercida por autoridade do Aether | 13 |
| do hospedeiro | 11 |
| fundamental do QuickCore | 9 |
| exige investigação | 3 |

Na coluna `dono_quickcore`, "fundamental do QuickCore" quer dizer **dono no ambiente**. A implementação fica na autoridade do subsistema da seção 2, não em `core/app`. Para as fachadas e as ofertas sob demanda, o dono fica "a definir no B5". A coluna `autoridade_do_dominio` só indica o que o Aether já tem no domínio (A9). As três linhas que exigem investigação são:

- SettingsProvider e ContentService (seção 7);
- PermissionPolicyService, que depende da questão aberta da A5 sobre as permissões em tempo de execução.

Os 31 casos de dependência do tipo 1 (necessária aos apps) incluem `settings` e `content`, usados pelo `ContentResolver` do framework sem `getSystemService`.

## 10. Plano de implementação (B5)

**Branch.** `quickcore/aet-169`, criado a partir da `main` no commit que fecha a etapa B. O regime padrão continua sendo **SystemServer**. A `main`, a tag `baseline/b55` e o caminho de produção atual não mudam até a aprovação da etapa F (ADR 085, organização).

**Pontos de composição existentes:**

| Ponto | Arquivo | Papel no plano |
|---|---|---|
| Perfis de workers por papel | [binder_services.rs](../../src/core/app/activity/binder_services.rs) (`Service::profile`) | Os workers das autoridades novas entram aqui, com concessões nomeadas |
| SystemServer da sessão | [managed.rs](../../src/core/app/activity/managed.rs) | Só é composto nos regimes SystemServer e Híbrido |
| Registro de serviços nativos | [host_service.rs](../../src/subsystems/android/binder/host_service.rs) (`register_with_security_context`) | Apresentação dos nomes (seção 3) |
| Protocolo do zygote | [zygote.rs](../../src/subsystems/android/zygote.rs) | A autoridade de atividades pede o processo do app pelo mesmo protocolo r1 |
| Registro de pacotes | [package_list.rs](../../src/core/app/activity/package_list.rs), [catalog.rs](../../src/core/app/activity/catalog.rs) | Hoje é oráculo. Passa a ser escrito pela autoridade de pacotes |
| Prontidão | [readiness.rs](../../src/core/app/activity/readiness.rs) | Await por dono, sem observar ofertas do SystemServer |

**Grupos, em ordem de dependência.** Cada grupo é um commit coerente no branch. Nenhum dispara bateria funcional (ADR 075). Durante a C só rodam `cargo check`, clippy e testes unitários (C4).

| # | Grupo | Conteúdo | Depende de |
|---|---|---|---|
| G1 | Instrumentos (C3) | Instrumentos de observação. | — |
| G2 | Regimes (C2) | Seleção e composição do regime. | G1 |
| G3 | Transporte | Garantias do `host_service` para os contratos novos. | — |
| G4 | Tabelas AIDL r1 | Descritores e códigos das interfaces transferidas. | — |
| G5 | Parcelables | Codificadores Rust dos Parcelables trocados com o app. | G4 |
| G6 | Usuários e pacotes | Autoridades de usuários e de pacotes. | G2, G3, G5 |
| G7 | Permissões | Autoridade de permissões. | G6 |
| G8 | Configurações | Dono de `settings` e `content`. | G6, decisão da seção 7 |
| G9 | Atividades | Autoridade de atividades. | G6, G7, G8 |
| G10 | Fachadas e ofertas | Fachadas de compatibilidade e ofertas sob demanda. | G2, G3 |
| G11 | Híbrido | Transferência da periferia. | G2, G10 |
| G12 | Regime QuickCore completo | Sessão sem SystemServer. | G6–G10 |

O conteúdo de cada grupo:

- **G1. Instrumentos (C3).**
  - I-169-1: o apresentador só fecha depois de apresentar ou devolver o quadro em voo.
  - Contador Binder por nome, código e descritor, incluindo os nós anônimos e os dois sentidos (completa A0 e A8).
  - Contador de `contrato ausente` no broker.
  - Gravação do manifesto do regime.
- **G2. Regimes (C2).**
  - `enum Regime` em `core/app` e opção `--regime` na CLI do laboratório.
  - A composição escolhe os perfis de workers e se compõe ou não o `managed.rs`.
  - O manifesto lê a matriz B2.
- **G3. Transporte.** Garantias do `host_service`:
  - ordem FIFO de oneway por nó;
  - transação aninhada no mesmo fio;
  - pool de um fio por autoridade no perfil atual, com [despacho local verificado](../../tasks/evidencias/169/transporte-g3.md). Rever a capacidade se aparecer demanda concorrente que o atendimento serial não comporte.
  - `linkToDeath` nos dois sentidos;
  - chamada da autoridade a nós anônimos do app (`IApplicationThread`) como cliente.

  Cada item tem teste unitário com o broker local.
- **G4. Tabelas AIDL r1.**
  - Descritor e códigos `TRANSACTION_*` das interfaces transferidas, extraídos das classes `Stub` r1 por script.
  - Tabelas versionadas com digest da fonte.
  - Teste de cobertura: código sem dono responde como o `Stub` r1.
- **G5. Parcelables.**
  - Codificadores Rust de `ApplicationInfo`, `ActivityInfo`, `PackageInfo`, `Configuration`, `ParceledListSlice` e `Bundle` (subconjunto tipado).
  - Fixtures capturadas da referência para a igualdade byte a byte, comparada na etapa D.
- **G6. Usuários e pacotes.**
  - Autoridade de usuários: um usuário, `userlist.xml`.
  - Autoridade de pacotes: consultas do PMS a partir do catálogo assinado e do mesmo cache de análise. `packages.list` e `packages.xml` passam a ter um só escritor.
  - Os códigos observados vêm primeiro: `package` 3, 9, 20, 104, 110, 145 e 209.
- **G7. Permissões.**
  - Permissões de instalação, AppOps (modo padrão) e concessões de URI com Revoke.
  - As permissões em tempo de execução dependem da questão da A5 (PermissionController com UID 10006 recusado pelo zygote) e são decididas no G7 com a referência.
- **G8. Configurações.** Dono de `settings` e de `content`, conforme a decisão da seção 7.
- **G9. Atividades.**
  - Pedido do processo ao zygote, `attachApplication` e `bindApplication`.
  - Transações de ciclo de vida, acoplamento com a autoridade de janelas, resultados e finalização.
  - Os códigos observados vêm primeiro: `activity` 25, 26, 30 e 257, e `activity_task` 17.
  - Encerramento ordenado pelo QuickCore.
- **G10. Fachadas e ofertas.**
  - `accessibility`, `input_method`, `connectivity`, `network_management` e `voiceinteraction` respondem como um aparelho com a capacidade inativa, com a resposta tirada da referência.
  - As demais fachadas seguem a matriz B2.
  - As 89 responsabilidades sob demanda usam o mecanismo da AET-125. A [inspeção G10.3a](../../tasks/evidencias/169/ofertas-g10.md) identificou 92 nomes. Nomes, proprietários e consumidores têm contagens independentes.
- **G11. Híbrido.**
  - Transferência da periferia pelos `config.disable_*` e pela ausência de recurso, conforme a matriz.
  - Tabela estática de donos por build.
- **G12. Regime QuickCore completo.** Composição sem `managed.rs`, com o encerramento conduzido pelo QuickCore.

**Riscos:**

| Risco | Mitigação |
|---|---|
| G9 é o maior grupo, e a semântica de Activity tem casos implícitos (resultados, `onNewIntent`, configuração) | Implementar a operação inteira do catálogo, comparar na D contra a referência e não declarar suporte por capacidade não demonstrada |
| Divergência de Parcelables | Igualdade byte a byte. Contingência: fachada Java por interface (seção 3) |
| Impasse por reentrada | Testes de G3 antes de G6–G9 |
| SettingsProvider sem dono | Decisão dependente de prova no início do G8, pelos critérios da seção 7 (igualdade de valores e custo do primeiro `get`). O G9 espera essa decisão |
| Permissões em tempo de execução | Questão da A5, resolvida com a referência no G7 |
| Duas autoridades sobre um estado no Híbrido | Tabela estática de donos e o mapa A7. O SystemServer não sobe o serviço transferido |
| Ganho falso por ausência de funcionalidade | Manifesto do regime e contagem de `contrato ausente` (seção 4) |

**Reversão:**

- Por regime: o padrão SystemServer não depende de nenhum grupo novo.
- Por grupo: um revert no branch, porque cada grupo só é composto quando o regime o pede.
- Por interface: a fachada Java registrada.
- A `main` não recebe nada antes da etapa F.

## 11. Tarefas coordenadas (B6)

Reavaliação diante desta arquitetura. O ADR 085 suspende a otimização exclusiva do SystemServer, salvo o necessário para mantê-lo como referência válida.

| Tarefa | Situação | Diante do QuickCore |
|---|---|---|
| [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md) · serviços sob demanda | 3/35 | Passa a ser o mecanismo das 89 responsabilidades sob demanda e das fachadas (G10). Os itens que só aguardam ofertas do SystemServer viram referência. |
| [AET-146](../../tasks/146-escala.md) · escala e memória | 1/7 | As medidas passam a cobrir os três regimes na etapa G. As medidas exclusivas do SystemServer param. |
| [AET-148](../../tasks/148-sessao-rust.md) · sessão Rust | 36/36 | Concluída. É a base da composição onde entra o `enum Regime` (G2). |
| [AET-149](../../tasks/149-confinamento-hospedado.md) · confinamento | 58/68 | Continua. Os workers das autoridades novas recebem o mesmo confinamento e concessões nomeadas. Os processos de app não mudam. |
| [AET-153](../../tasks/153-mediaplayer-system-server.md) · MediaPlayer | 3/14 | Multimídia na autoridade nativa definitiva (ADR 085). Os passos que só corrigem o caminho do SystemServer ficam restritos ao necessário para a referência. A lacuna de volume (A5) vai para a etapa E. |
| [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · catálogo | 2/8 | Continua na produção atual. Os apps do catálogo são o conjunto de aceitação da D e da F, e cada app novo acrescenta seus contratos estáticos à A6. |
| [AET-156](../../tasks/156-binder-jni-canonico.md) · JNI canônico | 10/20 | Continua no processo do app, que não muda. Os itens só do system_server perdem prioridade. O Parcel canônico é pré-requisito de G3 e G5. |
| [AET-157](../../tasks/157-qualidade-arquitetural.md) · qualidade | 9/25 | Os critérios do QGK valem para as autoridades novas. O encerramento ordenado do SystemServer vira referência e passa ao QuickCore no G9. |
| AET-165 · Inspector (Studio) | branch do Studio, somente leitura | Consome Inspect e o manifesto do regime. Nada muda na linha principal. |
| [AET-168](../../tasks/168-auditoria-servicos-system-server.md) · auditoria do SystemServer | 0/7 | Absorvida pela etapa A (A2, A4 e A8). O custo do statsd fica como medida de referência. As fases restantes encerram como absorvidas. |

## 12. Validação e desempenho (B7)

**Funcional (D e F)**, nos três regimes, com a mesma semente:

| Conjunto | Caso positivo | Controle negativo |
|---|---|---|
| Apresentação Binder | Nome, descritor e código respondem como a referência | Descritor errado recusado, código desconhecido como no `Stub` r1, chamada de UID sem direito recusada |
| Identidade | UID e SID corretos em síncronas e oneway | Autorização baseada em PID numa oneway é recusada (teste estático e unitário) |
| Parcelables | Igualdade byte a byte nos mesmos dados | Fixture alterada falha |
| Ciclo de vida | Os sete eventos até `destroy` (AET-031), resultado e reabertura | Morte do app no meio: Gate OUT único, sem callback órfão |
| Vários apps | Dois apps no mesmo ambiente | Fechar um não encerra as autoridades do outro |
| Settings | Valores, alteração com permissão, observador notificado | Escrita sem `WRITE_SECURE_SETTINGS` recusada |
| Indisponibilidade | Resposta por nome igual à da referência sem a capacidade | Nenhum nome do núcleo ausente. `contrato ausente` igual a zero no catálogo |
| Estado | Um escritor por estado (A7) em cada regime | Segundo escritor detectado reprova |
| Catálogo | Apps da AET-154 abrem, interagem e fecham | ADR 084: log fatal reprova o caso positivo |
| Baseline | M00, M05 e M06 preservados | — |

**Desempenho (G)**, com execução intercalada dos regimes (S, H, Q, S, H, Q…) para neutralizar deriva térmica e de carga:

- mediana, p95, p99 e dispersão;
- usuário ocioso (≥ 60 s) antes de cada sessão;
- comparação contra a `baseline/b55`.

| Métrica | Instrumento | Baseline b55 |
|---|---|---|
| CLI até prepare | `session.prepare` | 627,4 ms |
| Prontidão de `package` (b55: ofertas) | activation.jsonl | 4848,7 ms |
| Spawn da Activity | activation.jsonl | 8548,5 ms |
| Primeiro quadro apresentado | apresentador (`presented=1`) | 10905,2 ms |
| Fechamento até retirada | activation.jsonl | 320,0 ms |
| Clique até a tela (p50, p95 e p99) | `counter-audit` e timeline.py, depois do I-169-1 | pendente (I-169-1) |
| CPU ociosa, fios e wakeups | instrumentos da AET-168 | A8 |
| Memória por processo | amostra do worker | managed inutilizável (A0) |
| Transações Binder por operação | contador G1 | pendente (G1) |
| Custo do primeiro uso de cada oferta | Gate IN até a primeira resposta | — |

Cada linha de resultado leva o manifesto do regime. Um ganho só conta se a responsabilidade correspondente estiver **ativa** ou **legitimamente eliminada** no manifesto.
