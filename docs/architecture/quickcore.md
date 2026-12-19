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

Hoje o `host_service` atende um serviço pequeno, e isso não demonstra que atende AMS, PMS ou WMS. Cada garantia marcada acima como não demonstrada vira critério da C1, com teste próprio, antes de qualquer transferência.

| Alternativa | Avaliação |
|---|---|
| `host_service` com autoridade Rust | Preferencial |
| Fachada Java num processo ART enxuto (framework.jar sem services.jar, estado nas autoridades Rust) | Contingência **por interface**, só com evidência de que o codificador Rust é desproporcional. Mantém um processo ART residente. Troca registrada, nunca silenciosa. |
| Alterar os managers no processo do app | Rejeitada, porque quebra a compatibilidade externa |
| Encaminhar ao SystemServer | Proibido no regime QuickCore |

**Decisão (19/12):** o mantenedor aprovou a direção, com `host_service` preferencial e as correções desta revisão. Registrada no [ADR 085](../decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).

## 4. Os três regimes (B4)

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

**Decisão:** exige investigação. Medidas: o custo do primeiro `Settings.*.get` e a igualdade dos valores contra a referência.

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
