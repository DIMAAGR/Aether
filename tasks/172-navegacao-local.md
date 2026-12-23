# AET-172 — Navegação local e ciclo da sessão

Build 104 · QuickCore abriu Notes 13 fora do catálogo. Uma sessão apresentou 34 quadros e encerrou normalmente. Outras perderam a conexão no encerramento. Abertura demonstrada, estabilidade pendente. Splash → MainActivity com filtros MIME e primeiro lançamento singleTask. Reuso de tarefa ainda sem prova.

**Estado** · Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026). Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G2, G9.8, G11.18, G12.4–5. Consultar [evidências de partida](evidencias/169/vinculo-g12.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2, K3, K5–7, K10) e [coorte M07](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-062](062-admissao-apks-terceiros.md), [AET-119](119-substituicao-seletiva-componentes.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-132](132-caminho-run.md), [AET-137](137-gestos.md), [AET-147](147-painel.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-170](170-configuracao-de-compatibilidade.md), [AET-171](171-volume-apos-reinicio.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [x] Identificar a primeira operação que bloqueia instalar, resolver e iniciar o APK fora do catálogo. Separar identidade da instalação, autorização de execução e capacidade ausente no lançamento. Correlacionar PID, perfil, vínculo e primeiro quadro.
- [x] Integrar as operações de navegação e encerramento que faltam nas autoridades existentes de Activity e janela. Registrar os serviços indispensáveis por regime, inclusive as divergências no Híbrido.
- [x] Com Calculator, abrir menu, mudar o tipo de cálculo, visitar Configurações e Sobre, voltar à expressão e obter 15 em 7 + 8. Separar resolução web da entrega externa e verificar idioma em instalação descartável. Repetir redimensionamento e incremento no Counter.
- [x] Recusar pacote alheio, token expirado e gesto reutilizado. Observar perda de foco, pausa, destruição, morte do cliente e liberação de janelas, processos e canais sem afetar outra sessão.
- [x] Comparar entrada da CLI até apresentação Metal, latência de ida e volta e encerramento separado. Reusar a linha de base de cliques apenas se a captura A0 for válida.

## Investigação de 21/12/2026

A primeira barreira do Notes 13 com o SDK presente é a autorização de execução. O instalador publicou o pacote e o launcher. A resolução por nome devolvia erro de argumento (130233.gZIDSMtd), divergindo da resolução pela pasta. A consulta dirigida agora usa a instalação solicitada sem varrer outros pacotes. [Prova de recusa nos três regimes](076-execucao-instalada.md#evidência-dirigida-de-21122026). A sessão para antes de PID convidado, vínculo ou Metal. Não atribuir ao Notes uma ausência de serviços sem alcançar o consumidor. Prosseguir pela prova de identidade e primeira utilização da AET-062. No [Dock](079-launcher-macos.md), o fechamento do Counter preservou a sessão da Calculator.

## Fechamento com a janela coberta · plano de 21/12/2026

**Fatos medidos.** activity-53421747… e activity-95ce2f08… terminaram com EOF no domínio e NotConnected no apresentador. A coleta ocorreu cerca de 6 s depois do hold (10 s e 5 s contados do primeiro quadro), o limite de `windowShouldClose`. Os quadros haviam parado antes do pedido. Nenhum worker registrou falha fatal.

**Leitura de código.** Depois do primeiro quadro, `DropRetry` espera a janela voltar a ser visível quando o Metal descarta um drawable. `Queue::ready_to_finish` exige fila vazia e nenhum quadro em voo. Ao fechar uma janela coberta, um lado espera a visibilidade e o outro espera o recibo. A fila cheia também pode bloquear a thread principal do app em dequeueBuffer. O diagnóstico some porque `finish` fecha o canal antes de gravar a saída, e o supervisor encerra o processo.

**Hipótese a provar.** A cobertura por outra janela explica a parada dos quadros nas duas sessões. Os logs originais não registraram a oclusão.

**Mudança.** Mensagem 10 do apresentador, aceita somente após o fechamento e com o número exato da oferta (zero para o painel). O compositor devolve os buffers do produtor sem declarar apresentação e envia o encerramento normal. O apresentador grava o motivo antes de fechar o canal. Donos: `presentation.rs`, `panel.rs` e `android_window.swift`.

**Alternativas recusadas.** Recibo fictício, que declararia um quadro não exibido. Limite maior, que só adia a falha. Encerrar sem retirada, que pula onPause e onStop.

**Controles.** Mensagem antes do fechamento, número trocado, repetição e oferta ausente são recusados. Buffer devolvido uma vez. AppKit com janela coberta antes e depois do pedido. Sessão real coberta e descoberta. Reversão restrita à mensagem 10.

**Resultado de 21/12/2026.** macOS ARM64, Notes 13 em HOME descartável, sobre o build 105. A hipótese foi confirmada pelo [roteiro de sessão](evidencias/172/covered_session.py), que cobre a janela com outra opaca e pede o fechamento em 5 s.

| Caso | Sem a mudança | Com a mudança |
| --- | --- | --- |
| Descoberta | saída 0 · 201007.Oce0vVY1 | saída 0, 3/3 |
| Coberta | saída 3, 14,5 s, sem motivo gravado · 201007.Oce0vVY1 | saída 0, 3/3, 8,2 a 8,9 s, um quadro devolvido e não contado · 201132.8IWzKZSu, 201153.7EYPnSMy, 201924.I7cwggOP |

O [controle AppKit](evidencias/172/covered_close.sh) passou nos seis casos (201336.sJHcLR7X). Counter encerrou normalmente em QuickCore e Híbrido (201948.cDWfjgiR, 201953.bvmaMaoU). Dois testes locais cobrem número trocado, mensagem antes do fechamento e devolução única. Clippy nos dois perfis (201358.t1DNOEVF, 201412.ASsAItsc). A suíte local em série passou 914 de 914. Em paralelo há falha intermitente em `cold_recovery_is_only_for_authenticated_restrictions_backup`, também presente em 7b4510aa sem a mudança (3 de 12), e em `user_unlock_query_requires_the_admitted_process_and_a_live_ce_grant`, ainda sem comparação válida na base. Causa das duas em aberto.

Seguem sem prova a troca de Activity e o painel modal cobertos em sessão real, o regime SystemServer e a sessão activity-ffe36ebc…, que expirou em 20 s antes do primeiro quadro. M00 não executada.

**Fora do recorte.** App com a janela coberta por muito tempo continua sem novos quadros até ela reaparecer.

## Abertura de APKs AndroidX · plano de 21/12/2026

**Fatos medidos.** Build 106 em HOME descartável pelo [levantamento](evidencias/172/cohort_open.py). Dos 29 APKs em target/compat, 13 passam no preflight visual. Só o Notes abriu (202753.meBJeRh8, 202818.8Zo9pEWx). Os outros 12 pararam em recusas próprias, antes de executar o app.

| Primeira causa | APKs |
| --- | --- |
| Prova de bibliotecas Java opcionais ausente | Clock, OpenCalculator, Markor, Material Files, AntennaPod, Wikipedia |
| Mais de um provider no vínculo | Calendar, Contacts, File Manager, Gallery, Music Player |
| Filtro do launcher | Open Camera |

**Leitura de código.** A instalação inativa calcula `AbsentOptionalLibraries`. A primeira preparação do volume (`visual.rs`, `stage_code`) e a sessão (`regime.rs`) montam o pacote sem ela. O vínculo aceita um único provider.

**Contrato r1.** `ComputerEngine.queryContentProviders` ordena por initOrder decrescente, estável. O empate segue `ComponentResolverBase.queryProviders`, do último para o primeiro em um ArrayMap ordenado pelo hash de ComponentName. `ProviderInfoList` compacta o ApplicationInfo repetido em um deslocamento relativo. A publicação devolve todos os holders, na mesma ordem e sem compactação.

**Mudança.** Levar a prova existente à preparação e à sessão, sem ampliar o que ela aceita. Trocar o provider único por lista em `manifest.rs`, `app_provider.rs`, `bind.rs` e `authority.rs`. Aceitar `grantUriPermissions` como declaração, sem emitir concessão de URI.

**Alternativas recusadas.** Ignorar o provider não suportado, que esconderia do app um componente declarado. Lista por nome de aplicativo. Dispensar a prova quando a biblioteca é opcional, que afirmaria ausência sem consultar a imagem.

**Continua recusado.** Biblioteca obrigatória ou presente na imagem. Provider exportado, com permissão, processo próprio, initOrder, autoridade múltipla ou por recurso, autoridade ou classe repetida, e filho diferente de meta-data. Por isso Contacts, Material Files, AntennaPod e Wikipedia devem parar em uma causa posterior. Open Camera depende de câmera e fica no M13.

**Controles.** Ordem e deslocamento do parcel lidos de volta. Publicação incompleta, fora de ordem, com handle repetido ou autoridade trocada recusada. Notes e Counter preservados. Custo da prova medido na sessão, pois só apps que declaram bibliotecas pagam por ela. Reversão restrita aos arquivos citados.

### Segunda causa · complemento do plano

Com o primeiro recorte compilado (203457.kH4ArhcX), os sete APKs passaram pelas duas recusas. File Manager, Gallery e Music Player executaram código próprio.

| Causa seguinte | APKs | Destino |
| --- | --- | --- |
| Filtro do launcher ou do alvo do alias além de MAIN/LAUNCHER | Clock, Calendar, Markor | Este lote |
| windowSoftInputMode, showOnLockScreen, turnScreenOn e singleTop | OpenCalculator, Markor, Clock | Este lote |
| Destino inicial exportado do próprio pacote | File Manager | Este lote |
| Metadados de Application em getApplicationInfo | Gallery | M12 |
| Consulta de MediaSessionService | Music Player | M08 |
| Queda antes do primeiro quadro só percebida pelo limite de 20 s do apresentador | todos | Este lote |

**Contrato r1.** Filtros não entram em ActivityInfo, e `makeAlias` não herda os do alvo. `checkComponentPermission` admite o mesmo UID antes de olhar exported. `RuntimeInit.KillApplicationHandler` encerra o processo na primeira exceção não capturada, em qualquer thread. Aqui a thread termina e o processo fica vivo sem ela.

**Mudança.** `manifest.rs` e `launcher.rs` aceitam filtros de ação, categoria e dados e projetam os quatro atributos. `authority.rs` do pacote deixa de recusar o destino próprio exportado. `presenter.rs` acompanha o log do worker por kqueue e encerra a sessão quando aparece a exceção não capturada.

**Alternativa adiada.** Instalar o tratador no FrameworkProbe segue o Android mais de perto, mas troca a imagem base e seus digests. Rever quando ela for refeita.

**Controles.** Filtro com MAIN, LAUNCHER e dados não projeta launcher. meta-data, processo próprio e atributo desconhecido continuam recusados. UID alheio continua recusado. Log comum e linha incompleta não encerram a sessão.

### Resultado de 21/12/2026

macOS ARM64, sobre o build 106, HOME descartável. Release 204400.TdNR08PS.

| APK | Antes | Agora |
| --- | --- | --- |
| Notes 13 | abre | abre, 30 quadros, saída 0 |
| Clock | recusado | processo executa. Ringtone exige libmedia_jni, ausente do perfil (M08). Também lê Settings.System |
| File Manager | recusado | chega ao onCreate de MainActivity. Falta ler Settings.System pelo provider (GET_system) |
| Markor, Gallery | recusados | falta GET_META_DATA de Application |
| OpenCalculator | recusado | chega ao onCreate. Falta a classe SdkExtensions no boot classpath |
| Calendar | recusado | NullPointerException na inicialização do androidx.startup, causa em aberto |
| Music Player | recusado | consulta de MediaSessionService (M08) |
| Contacts, Material Files, AntennaPod, Wikipedia, Open Camera | recusados | não repetidos com o binário final. Pela leitura do manifesto, continuam fora do perfil |

Execuções 203457.kH4ArhcX e 204020.D1byX0LX. **Nenhum aplicativo novo abriu.** O ganho é retirar as recusas próprias e chegar à primeira dependência real de cada um. A coorte do M07 tem dez aplicativos e só Calculator e Clock estão disponíveis localmente.

**Queda do app.** A sessão termina em 3 a 4 s contra 23 s, com o motivo do app na mensagem. O log de supervisão mantém os dois lados.

**Custo.** A prova de bibliotecas acrescenta cerca de 230 ms por abertura a quem as declara (mediana 234,3 ms, 223,1 a 318,0, n=5). Sem declaração, 4,5 ms no mesmo intervalo ([medição](evidencias/172/library_cost.py), 204608.ctQijBF8). Reaproveitar os nomes declarados pela imagem fixada é a otimização candidata.

**Regressão.** Suíte local em série 917/917 (204315.KEswZ1EE), CLI 21/21 (204148.BoDPl0J6, antes da última mudança de mensagem), Clippy nos dois perfis (204345.SpsQSGzB, 204352.aCpxIY4c). Counter em QuickCore e Híbrido (204437.VvoZuiAZ, 204443.NLeMpY4d), Calculator (204550.HakbYChd) e Notes coberto e descoberto (204455.06shqA1d) com saída 0 e sem falha fatal. SystemServer e M00 não executados.

## Lote 3 · idioma ao vivo, diálogos e contratos por alcance

Plano de 21/12/2026, antes da implementação dos contratos de pacote. O usuário autorizou compatibilidade até Perfect para os dez da coorte e para Markor, Gallery, File Manager, Clock, OpenCalculator, Calendar e Music Player.

### Idioma do aplicativo

**Causa da falha relatada.** A escolha era gravada, mas o serviço de armazenamento comparava o idioma do volume com o do aplicativo. Na abertura seguinte a sessão caía. Além disso, a troca só valia na próxima abertura.

**Contrato r1.** `LocaleManagerService` muda a configuração do processo. `ActivityRecord` relança a Activity que não declara `locale` e `layoutDirection` em `configChanges`, ou entrega `onConfigurationChanged`. A Activity parada recebe a mudança ao voltar. O volume segue o idioma do sistema.

**Mudança.** `authority/language.rs` agenda configuração, relançamento ou entrega. O compositor drena a última imagem da base que sai e segue para a próxima, sem encerrar a sessão.

### Diálogos

**Contrato r1.** `WindowManagerService.addWindow` não exige que a base esteja na tela. A ordem vem da camada, não da criação.

**Mudança.** Um diálogo pode chegar antes da base, antes do primeiro quadro ou enquanto o menu que o abriu ainda está na tela. Ele só aparece sobre a base apresentada. Continua recusado o segundo diálogo e o pacote alheio.

### Contratos de pacote

| Contrato | Comportamento atual | Esperado em r1 | Alcance local |
| --- | --- | --- | --- |
| Metadados tipados de Application e Activity | recusa ou só texto | `parseMetaData`: recurso, texto, inteiro, booleano e ponto flutuante. A última chave repetida vale | Converter NOW, McSweepy, Markor, Gallery |
| Atributos e filhos da Activity | recusa meta-data e `clearTaskOnLaunch`, `allowTaskReparenting`, `taskAffinity`, `configChanges` no launcher, `label` no alias | projetados em ActivityInfo | Calculator++, Unitto, Clock You, Flutter |
| Dois launchers | recusa | `getLaunchIntentForPackage` usa o primeiro resolvido | Calculator++ |
| `getServiceInfo` de serviço próprio | recusa | ServiceInfo. Desabilitado só com `MATCH_DISABLED_COMPONENTS` | Currencies, Unitto, Clock You |
| Provider com `enabled` | recusa | habilitado é projetado, desabilitado não é publicado | Unitto |
| Bibliotecas comprimidas | recusa | extraídas para `lib/arm64` na instalação | McSweepy |
| `GET_system` e `GET_secure` | recusa | tabelas da imagem com a regra de leitura de `enforceSettingReadable` | File Manager, Clock |

**Alternativas recusadas.** Regra por nome de aplicativo. Devolver metadados vazios. Tratar o serviço declarado como ausente.

**Riscos.** O recurso de meta-data que o parser resolveria pela tabela continua recusado. `launchMode` singleTask e singleInstance em destino secundário continuam fora.

**Controles.** Parcel lido de volta por tipo. Serviço alheio, desabilitado sem o sinal e atributo desconhecido recusados ou nulos conforme r1. Notes, Calculator e Counter preservados.

### Resultado do lote 3 · build 107

macOS ARM64, HOME descartável, uma sessão gráfica por vez. Release 212856.IKlIx66t.

**Idioma.** No Notes, escolher pt-BR relança a tela na hora, o app volta traduzido e a escolha vale na abertura seguinte. As duas aberturas saíram com 0 e sem falha fatal ([roteiro](evidencias/172/notes-language.script), activity-ab65667b31ca10111b7d73059a62d431 e activity-ac27eb30553d99da4615e4d0a26e6c67). A Calculator com o idioma já salvo abre de novo. Gravar o idioma nela não foi exercitado, porque a preferência pessoal fica no mesmo volume.

**Diálogos.** "Lock note" abre o aviso a partir do menu em duas aberturas ([roteiro](evidencias/172/notes-menu-dialog.script), activity-b87677c6621d1bedc43064b6ac954b7e e activity-1f03a31bcdbcef07e840a8f4fd7e9e91). Unit Converter Ultimate, cujo diálogo chega antes da base, passou a abrir.

**Hipótese aberta.** Depois da troca para pt-BR o menu do Notes ganha "Apagar nota". Sem a troca ele não aparece em duas aberturas. O app pode comparar o título gravado com o texto traduzido. Conferir na referência.

| APK | Antes | Agora |
| --- | --- | --- |
| Currencies | recusado | abre, 12 quadros, saída 0 |
| Unit Converter Ultimate | recusado | abre, 11 quadros, saída 0 |
| Converter NOW | recusado | executa. libflutter pede `libandroid.so` |
| Unitto | recusado | executa. WorkManager pede `jobscheduler`, não publicado |
| Calendar | NullPointerException sem causa | mesma pilha do WorkManager |
| Clock You | recusado | executa. `getNotificationChannels` devolve lista nula |
| Calculator++ | recusado | executa. Uma operação do domínio é negada antes do primeiro quadro |
| Markor | recusado | executa. "invalid Activity handoff" no onResume |
| Gallery | recusado | executa. Prioridade de thread recusada (Picasso-Stats) |
| Clock | GET_system | falta `libmedia_jni.so` (M08) |

Abrir não é aceite. Nenhum destes tem os fluxos percorridos. Evidência de abertura com o binário de auditoria anterior à mudança de versão, por [cohort_open.py](evidencias/172/cohort_open.py).

**Regressão.** Suíte local em série 924/924 (212736.9e8APvLF), Clippy nos dois perfis (212824.kdjiJQTv, 212824.NI11xVCl). Notes 30 quadros, CalcYou 3 e Calculator 5, saída 0 no release 107. Counter, Híbrido, SystemServer e M00 não repetidos neste lote. McSweepy ainda exige extração de bibliotecas.

**Correção após o build 107.** O provider passou a responder `GET_system` e `GET_secure` com a região de gerações, mas o broker só admitia a região para `GET_global` no QuickCore. A resposta era negada e a sessão inteira caía. Foi essa a causa do Calculator++ e do File Manager. O broker agora admite as três leituras. PUT, LIST de outras tabelas e outros nós seguem recusados em teste. Testes de binder e settings 167/167 (213300.68T5XqqM), Clippy 213409.qcZ8PUXm, build de auditoria 213300.mgQCJJf9. Calculator++ para agora em uma requisição malformada de `startActivity` (activity-e596833f70c9c27a9820200ae5431171) e File Manager em `appops`, não publicado (activity-64cfce0d8956563e40a637458f47ca3a). Notes abre com 28 quadros.

**Downloads.** Os oito APKs da coorte vieram do F-Droid, com SHA-256 igual ao índice registrado e assinante conferido.

### Lote 4 · contratos da primeira tela — plano de 21/12/2026

Objetivo: passar do primeiro `onCreate`/`onResume` em Calculator++, Markor, Unitto, Calendar, Clock You, Gallery e File Manager. Correções por contrato r1, sem ramo por aplicativo.

| Contrato | Hoje | Esperado (r1) | Dono |
| --- | --- | --- | --- |
| Resultado entre Activities | `requestCode` diferente de -1 recusado | pilha guarda quem pediu e o código. `finishActivity` entrega `ActivityResultItem` antes do resume, com resultado e Intent limitados | `activity/authority/handoff.rs`, `activity/transaction.rs` |
| Abertura sem `finish()` antes do primeiro quadro | sessão perdida | a Activity de origem fica parada embaixo e volta depois | os mesmos e `display/window_session.rs` |
| `appops` | não publicado, objeto nulo no app | modo padrão de cada operação, só para o próprio UID e pacote. Outro UID recebe SecurityException. Sem concessão nova | novo `facades/app_ops.rs` |
| `jobscheduler` | não publicado | consultas vazias, cancelamento sem efeito. `schedule` devolve `RESULT_FAILURE` com registro, porque nenhum job é executado | novo `facades/jobs.rs` |
| Canais de notificação | código recusado, lista nula | criar, listar e apagar canais do próprio pacote na sessão. Notificações seguem desativadas, como em um app sem POST_NOTIFICATIONS | `facades/toast.rs` e novo `facades/channels.rs` |
| Prioridade da própria thread | só 0 e -2 | qualquer nice de -20 a 19 na própria thread. Threads de outro processo recusadas | `linux/threads/scheduling.rs`, `platforms/macos/thread_policy.rs` |

Controles negativos: pacote ou UID de outro, objeto Binder extra, parcel truncado, resultado para token morto, resultado acima do limite Binder, thread alheia. Regressão: Notes, CalcYou, Calculator, Counter e as aberturas novas do lote 3.

Riscos: publicar `appops` muda caminhos em todos os apps, porque o gerenciador deixa de ser nulo. A regressão roda com os três apps do lote 3 que já abrem. Persistência de canais e execução de jobs ficam fora e aparecem na ficha do app.

#### Resultado do lote 4 · build 108

Os seis contratos do plano estão implementados. As primeiras aberturas mostraram outras lacunas, corrigidas no mesmo lote: `PATH` e demais variáveis do init no processo do app, statfs de diretório publicado, Uri hierárquica no canal, `airplane_mode_on`, `isUserUnlocked`, Activity explícita sem `exported` tratada como privada, `enabled` de serviço em recurso booleano e sete atributos de Activity (`noHistory`, `finishOnTaskLaunch`, `maxRecents`, `directBootAware`, `permission`, `resizeableActivity`, `enableOnBackInvokedCallback`).

| App | Antes | Agora |
| --- | --- | --- |
| Calculator++ | recusado | abre, 26 quadros, assistente inicial conferido na imagem |
| Markor | recusado | abre, 11 quadros, introdução conferida na imagem |
| Unitto | recusado | abre, 10 quadros, teclado conferido na imagem |
| Gallery | prioridade de thread | a MainActivity abre outra tela antes do primeiro quadro e a segunda transição é recusada (activity-61772ed47ae1079813d3e02fb0856565) |
| Calendar, Clock You | serviços nulos | falta `alarm`, não publicado (activity-ce8ca1d14a7e99700bfc4027d5010634, activity-8fb8e0f55a5808153b5a5ffe7406b6ef) |
| File Manager | `appops` | `sigaction` de SIGCHLD com SA_NOCLDSTOP fora do perfil encerra a sessão, na preparação de `Runtime.exec` (activity-d72f358e3d4307e58d0fe037f0bf98db). A primeira leitura tomou o argumento hexadecimal 11 por SIGSEGV |

Abrir não é aceite. Nenhum fluxo foi percorrido e nenhuma nota mudou.

**Regressão.** Suíte local 935/935, 22 ignorados (215736.apcNG0S7). Clippy nos dois perfis (215626.anYQ1Ui3, 215608.iUmQoUBP). Saída 0 com Notes (30 quadros), CalcYou (3), Currencies (29), Unit Converter Ultimate (11) e Calculator (6), no binário de auditoria. Counter, Híbrido, SystemServer e M00 não repetidos neste lote.

**Desvios conhecidos do r1.** `willActivityBeVisible` responde verdadeiro enquanto a tela nova espera o primeiro quadro. `appops` recusa qualquer outro UID ou pacote. `schedule` sempre devolve falha. Nice positivo vira a classe utility do macOS, sem granularidade. Uma Activity `noHistory` pode abrir outra só antes do primeiro quadro. O Calculator++ ainda registra um parcel de transação recusado no SurfaceFlinger (`drawing.rs:171`), sem efeito visto na primeira tela.

Lote seguinte, por alcance: `alarm`, cadeia de transições antes do primeiro quadro, o sinal do File Manager e o parcel recusado do Calculator++. Depois, Flutter (Converter NOW, McSweepy) com `libandroid.so`, EGL e extração de bibliotecas. `SdkExtensions` no boot classpath. Mídia fica no M08.

### Lote 5 · primeira tela de Gallery, Calendar, Clock You e File Manager — plano de 21/12/2026

Leitura da imagem r1 fixada e das sessões do build 108.

| Contrato | Hoje | Esperado (r1) | Dono |
| --- | --- | --- | --- |
| `Activity.requestPermissions` | recusado, derruba o app no `onCreate` do Gallery | o pedido é aceito e respondido na hora com o estado atual de cada permissão, como o PermissionController faz com uma permissão fixada por política. Nenhuma é concedida | `activity/authority/handoff.rs`, `activity/transaction.rs` |
| `alarm` | não publicado, gerenciador nulo no app | validações de `set`, `canScheduleExactAlarms` pela permissão concedida, cancelamento e próximo despertador vazio. Nenhum alarme dispara, e cada pedido fica registrado | novo `facades/alarm.rs` |
| `Runtime.exec` | `sigaction` de SIGCHLD com SA_NOCLDSTOP encerra a sessão | a disposição é aceita. O fork responde EAGAIN, o erro do Linux no limite de processos, e o app recebe IOException | `linux/signals/actions.rs`, `linux/threads/clone.rs` |
| Callback ON_COMMIT sem camada | transação recusada com -1 | resposta com o tipo pedido | `display/scene_wire/drawing.rs`, `display/surface_flinger.rs` |
| `PendingIntent` | `getIntentSender` recusado | emissor igual para a mesma chave r1, retirado por `cancel`. O envio só é registrado | novo `activity/authority/senders.rs` |
| `power`, `thermalservice`, `deviceidle` | não publicados, `PowerManager` nulo no app | tela interativa, sem economia nem pressão térmica, wake lock conferido pela permissão. O Mac não é mantido acordado | novo `facades/power.rs` |
| Fuso horário | apps Java em GMT | nome do fuso do Mac em `persist.sys.timezone` e regras em `etc/tz/versioned/8/tzdata` | `core/app/activity/snapshot.rs` |

Controles negativos: pedido de permissão de outro pacote, com componente ou URI, alarme de outro pacote, tipo inválido, alarme exato sem permissão, repetição com listener, parcel truncado, flags de `sigaction` fora de SIGCHLD, clone de thread com outras flags e tipo de callback desconhecido.

Desvios a registrar na ficha: sem prompt real de permissão, alarmes que não disparam, PendingIntent que não envia, wake lock sem efeito no Mac e nenhum processo filho.

### Resultado do lote 5 · build 109

Gallery, Calendar, Clock You e File Manager abrem e mostram a primeira tela, conferida em imagem. Nenhum fluxo foi percorrido e nenhuma ficha muda por isto.

| App | Primeira tela | Evidência |
| --- | --- | --- |
| Calendar | mês de dezembro, com o dia marcado em GMT | activity-2ce2928270730f43903edf1153f74c7d |
| File Manager | pedido de acesso a todos os arquivos sobre as abas | activity-383bf291fe2b2baa45e36a6bffe48806 |
| Clock You | tela de permissão de alarmes | activity-8eb893d891575c1dd84d8ec3baf5f72a |
| Gallery | busca de pastas, sem mídia. Saída 3 ao encerrar, corrigida abaixo | activity-c98dc92a7f47dcadb71cb0f3b6ee655e |

Essas sessões expuseram dois defeitos, corrigidos depois delas:

- O Gallery repete `requestPermissions` no `onResume` durante o encerramento e recebia uma exceção. O início agora responde START_ABORTED enquanto a sessão fecha, e o pedido de permissão traz a resposta em vez de cancelar, o que evita a repetição.
- O Calendar marcava 22/12 às 22h de 21/12. A propriedade de fuso existia, congelada da referência, mas o framework r1 lê as regras em `etc/tz/versioned/8/tzdata`, que a sessão não publicava, e o lançador não executava a parte de `RuntimeInit.commonInit` que entrega o fuso ao Java. Vale para todo app Java. O `http.agent` e os tratadores de exceção da mesma função seguem fora do lançador. Os regimes Híbrido e SystemServer não receberam a correção.

Regressão com o binário anterior às duas correções: Calculator++, Markor, Unitto, Notes, CalcYou, Currencies, Unit Converter Ultimate e Calculator com saída 0. Suíte local 941/941 e 22 ignorados (`run-20261221-222456.oWlYsuHe`), Clippy `222506.ebG5xLTm` e `222456.g4OwRA1y`. Counter, Híbrido, SystemServer e M00 não repetidos.

**Quedas do Notes, encontradas com a captura do Aether Crash.** O bench tinha registrado duas quedas raras. As duas exceções foram reproduzidas, e nenhuma depende do Notes:

- Tecla física. A primeira tecla em um campo de texto faz o `TextKeyListener` observar `content://settings/system`, pedido que o provedor recusava com SecurityException. O app caía em `main`. As tabelas `system` e `secure` podem ser observadas, como no r1, e `auto_caps`, `auto_replace` e `auto_punctuate` respondem sem valor, porque nenhum padrão do r1 as grava. A tabela `global` mantém a regra estreita da AET-169. O bench não registrou se houve tecla. A recusa no log é a mesma.
- Prioridade reduzida no host. Com `nice 5`, situação de um trabalho em segundo plano do zsh, o app era proibido de escolher a prioridade da própria thread e caía em `queued-work-looper`, 5 em 5. O valor do host continua valendo por cima da classe e deixou de aparecer para o app, 3 em 3.

**Saída do Gallery.** `No such process` vinha da espera pelo fim do filho, que desistia em cerca de 3 ms enquanto o Darwin ainda desmontava um processo grande. A espera agora usa o prazo que já existia.

**Bench 108 e 109.** `aether run --bench` no QuickCore, cinco pares alternados, com um binário anterior às correções de fuso e destes três itens. Da CLI até o Metal, mediana: Currencies 3592 e 3574 ms, Markor 3763 e 3685 ms, faixas sobrepostas. Pico de memória 324 e 318 MiB, 352 e 330 MiB. Repouso 154 e 153 MiB, 168 e 171 MiB. A fase dos serviços até o spawn no Markor subiu de 437 para 476 ms, sem causa identificada.

**Permissões.** O maintainer decidiu que o aviso de permitir ou negar e as permissões por app ficam em um app de configurações do Aether, e não nos Ajustes do macOS. O app está em desenvolvimento separado. Até a ligação, o pedido continua respondido sem aviso.

**Binário final.** Saída 0, sem linha fatal: Gallery 3/3 (activity-68b501af714e2e8ec11c756c73d7272b, e8d84625af1330b63915690984ec74ea e 23c858c545a8fecca1e33e56dee33e4f), Calendar com o dia 21 marcado (0585a85da9bfba48474cfde5205e10a5), Clock You (5ac0c76d8b8542fe519fc0663278de06), File Manager (22a51f648dd891fa6911541e615b66e1), Markor, Calculator++, Unitto, CalcYou, Currencies e Unit Converter Ultimate. No Notes a tecla física escreve o texto (64a7febfe6f3fe9d2eb0cb0c7f89ab2b). Suíte 945/945 e 22 ignorados (`run-20261221-232004.7ztV3SPq`), Clippy `232004.hCRCRUvj` e `232040.GFzCjSdV`.

**Falha aberta.** Tocar em um campo que já tem texto derruba o Notes (activity-f2af0e13458d0970cac24fd0f2c7922f). O marcador do cursor é uma janela do tipo 1002, sem foco e sem captura dos toques de fora, e a sessão só admite uma janela modal sobre a base. Alcança todo campo de texto do framework e abre o lote 6.

Pendências vistas: serviços `textservices`, `shortcut`, `netstats`, `usb`, `fingerprint` e `locale` ausentes, armazenamento compartilhado no File Manager e provedor de mídia no Gallery. OpenCalculator depende do módulo `com.android.sdkext` no boot classpath. Converter NOW e McSweepy usam 20 funções EGL e cerca de 120 GLES em uma janela, além de `libandroid` e `libjnigraphics`. O [ADR 058](../docs/decisions/decisoes.md#adr-058--consulta-do-display-egl-pelo-pré-carregamento-da-activity) só admite consultas, então essa ponte gráfica pede decisão e lote próprios.

### Lote 6 · janelas sem foco sobre a principal

Leitura do r1 fixado e da sessão activity-f2af0e13458d0970cac24fd0f2c7922f. `Editor.HandleView` abre um `PopupWindow` do tipo 1002 (SUB_PANEL), gravidade `TOP \| START`, `WRAP_CONTENT` e flags `0x41800208`, com NOT_FOCUSABLE. A sessão hoje trata toda subjanela como modal.

| Contrato | Hoje | Esperado (r1) | Dono |
| --- | --- | --- | --- |
| Admissão | recusada, derruba o app | subjanela com NOT_FOCUSABLE aceita sobre a base do mesmo processo, várias ao mesmo tempo, dentro do limite da sessão | `display/window_session.rs`, `window_session/dialog.rs` |
| Foco | a subjanela toma o foco | a base mantém o foco e o teclado | `display/window_session.rs`, `window_focus.rs` |
| Posição | fixa depois de exibida | muda a cada `relayout`, inclusive parcialmente fora da base | `display/window_session.rs`, `scene.rs` |
| Toque | a subjanela recebe tudo | recebe o gesto iniciado dentro dela. O restante vai para a base | `display/surface_flinger/presentation.rs` |
| Apresentação | uma camada modal | etapa 1, uma camada sem escurecimento. Etapa 2, dois marcadores e a barra de seleção juntos | `surface_flinger/presentation/panel.rs`, `platforms/macos/android_window.swift` |

Controles negativos: token de outra sessão ou de outro processo, subjanela sem base exibida, janela com NOT_FOCUSABLE que pede teclado, flags fora do perfil, excesso de janelas, base retirada com subjanela aberta e gesto que começa fora e entra no marcador.

A leitura da janela do Mac mostrou três lacunas de entrada que a bateria de Perfect exige. Entram no mesmo lote:

| Contrato | Hoje | Esperado | Dono |
| --- | --- | --- | --- |
| Acentos | caractere fora do ASCII descartado | tecla morta do layout do Mac resolvida na janela e enviada como tecla morta do `Virtual.kcm` (`Alt+e`, `Alt+i`, `Alt+n`, `Alt+u`, `Alt+crase`, `Alt+c`), seguida da letra | `platforms/macos/android_window.swift`, `surface_flinger/presentation.rs` |
| Tecla mantida | só o primeiro toque | `ACTION_DOWN` com `repeatCount` crescente, mesmo `downTime` e `FLAG_LONG_PRESS` na primeira repetição | idem, `presentation/input.rs` |
| Rolagem | roda e trackpad ignorados | `ACTION_SCROLL` de mouse com `AXIS_VSCROLL` e `AXIS_HSCROLL`, 64 dp por passo | idem |

Controles negativos da entrada: acento pelo despachante remoto, `Alt` com letra sem tecla morta, repetição sem tecla pressionada, rolagem sem distância e rolagem com bits reservados.

Prova: Notes com texto salvo, toque no campo, digitação, arraste do marcador, seleção, copiar e colar, fechar e reabrir. Repetir menu e diálogo do lote 3.

### Resultado do lote 6 · build 110

Tocar em texto salvo não derruba mais o app. No Notes, em sessões gráficas roteirizadas e conferidas em imagem: digitação com acentos, texto preservado entre aberturas, marcador do cursor, seleção com dois marcadores e barra de ações, copiar, recortar, colar, tecla de apagar mantida e rolagem por arraste e por roda na tela de ajustes.

| Prova no binário final | Evidência |
| --- | --- |
| `text-edit.script` | activity-85e683cbd7db08e41e8eb59f2b47c358 |
| `clipboard.script` | activity-05b7033e2792b20b0968b445315f3541 |
| `notes-settings.script` | activity-caeed3adebbd9cb67a4d9139996a6c88 |
| CalcYou e Unitto, primeira tela | activity-38bb572f659726d2a229f17247753766 e activity-f4e6f5e19a54002f920d98c320f6d6b0 |

Contratos que a prova acrescentou ao plano:

- **Área de transferência.** Copiar era recusado e colar respondia vazio. O clipe agora vive na memória da sessão, sem chegar ao clipboard do Mac, com descrição, limpeza e ouvintes. Clipe com objeto Binder, ícone ou rótulo com estilo é recusado. O r1 apaga o clipe após um prazo, e a sessão ainda não.
- **Roda.** O r1 procura a view sob um evento de mouse pela posição do cursor. Sem ela, nenhuma view recebia a rolagem. O pedido de ícone do ponteiro que vem em seguida é respondido como não aplicado.
- **Tabelas de ajustes.** Uma chave não modelada derrubava o toque longo. As tabelas de usuário novo do r1, colhidas das sessões SystemServer, agora são lidas inteiras de `r1-settings-fresh.tsv`.

Suíte 949/949 e 22 ignorados (`run-20261222-000614.27svCwhB`), Clippy `000548.SyKSQ7f5` e `000548.sYtYWNm0`. Uma execução anterior da suíte (`000548.alOEE2ch`) reprovou `visual_own_priority_does_not_grant_a_child_or_peer`. O teste exige prioridade normal, e o zsh rebaixa trabalhos em segundo plano. Com `nice -n 5` a falha se repete.

Antes dos dois ajustes da roda, Currencies, Calculator++, Unit Converter Ultimate, Gallery, Calendar e File Manager abriram com saída 0. Não foram repetidos no binário final. Counter, Híbrido, SystemServer e M00 não repetidos.

**Falha aberta.** Arrastar um marcador derruba o app (activity-f961af405d19d07351af2ceba7dd463d). A lupa do editor cria duas superfícies filhas da janela e um renderizador do HWUI, que exige GLES. O roteiro `handle-drag.script` reproduz. Depende da ponte EGL e GLES da AET-183 e das superfícies filhas de apps, abaixo.

Sem prova: tecla morta no teclado físico. Os acentos vieram de eventos roteirizados.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M07. A prova desta tarefa cobre somente seus contratos.

## Lote 7 · pedidos ao Mac e pilha de telas · build 111

Levantamento de 22/12/2026 com o build 110, um roteiro por fluxo. As quedas se agrupam por contrato, não por app.

| Causa | Onde aparece | Contrato do r1 | Mudança |
| --- | --- | --- | --- |
| `finishActivity` recusado fora da visita já parada | Calculator++ ao confirmar a saída do assistente | `ActivityClientController.finishActivity` aceita qualquer Activity viva. A ausente responde `true` | Encerrar a raiz pede o fechamento da janela. Encerrar uma Activity coberta a destrói sem mexer na do topo, e o resultado vai para quem a abriu |
| `startActivity` recusado durante uma transição | Markor ao terminar a introdução | `ActivityStarter` aceita durante qualquer transição | Fila ordenada, aplicada quando a janela do topo desenha e a coberta para |
| Intent implícito vira `SecurityException` | Notes em Share, Open file e Export as file | `START_INTENT_NOT_RESOLVED` (-91) vira `ActivityNotFoundException`, que os apps tratam | -91 para o que a sessão não atende e -92 para componente ausente |
| Compartilhar texto | Notes | Seletor do sistema | Seletor nativo do Mac, só texto, só depois de um clique |
| Abrir e salvar documento | Notes, Calendar, Markor | DocumentsUI e provedor de documentos | Painéis nativos do Mac. O app recebe uma URI opaca e só alcança o arquivo escolhido |
| Serviço `shortcut` ausente | Notes em Create shortcut | `isRequestPinItemSupported` devolve `false` sem launcher compatível | Fachada sem suporte a fixar e com listas vazias |
| Menu com formato opaco recusado | Currencies | `WindowStateAnimator` dá superfície translúcida a toda janela acelerada | Aceitar `OPAQUE` quando a janela é acelerada |

Controles negativos: token desconhecido, segundo encerramento, painel cancelado, URI não emitida, escrita em documento aberto só para leitura, pedido sem clique recente e texto acima do limite. Em auditoria nenhum painel nem outro app do Mac abre: a resposta vem do roteiro.

Fora do lote: `print` (o Notes imprime por WebView, que não existe na sessão), compartilhar arquivo e a lupa (AET-183).

### Resultado do lote 7 · build 111

| Prova no Notes, Markor e Calculator++ | Evidência |
| --- | --- |
| Compartilhar texto (`notes-share.script`) | activity-4036ffb7069074e9f4fc0cf0404040d2 |
| Importar arquivo com acentos (`notes-import.script`) | activity-9bf875003bb65654cdef123acd0618fa |
| Exportar nota (`notes-export.script`) | activity-a8aeec898e4121110bfa80b819c7a685 |
| Nota vinculada ao arquivo, editada, e editada de novo após reabrir (`notes-link.script`, `notes-link-again.script`) | activity-ef61583f6f2ceadf6b404571322e2755 e activity-80c2d9e7928209901b07649a8aedd30d |
| Painel cancelado | activity-3268b7ac60c7af72b9250bc3dfc7998c |
| Create shortcut sem launcher | activity-c19d0d0e633a45afa6b9451994e4915b |
| Assistente do Calculator++ e conta (`calculatorpp-setup.script`) | activity-ceccbd862bbee59f1f3d22747c5082e9 |
| Menu do Currencies | activity-5fbf9d025ac3752423c4e614ddfc5962 |
| Diálogos do Markor (`markor-dialogs.script`) | activity-a5287dd04683c82e79aeef156b3b277c |

Contratos que a prova acrescentou ao plano:

- **Pilha de diálogos.** Diálogo sobre diálogo, sobre menu e sobre tela coberta. Diálogo aberto entre o desenho e a exibição da base espera. Os quadros de um diálogo escondido são devolvidos, o que antes travava o app. O foco volta para quem está logo abaixo.
- **Bitmap do app.** O sandbox do Mac nega `shm_open` ao app, e a cópia de um ícone derrubava o processo dentro da `libhwui`. A região criada pelo app agora usa o arquivo anônimo que o sandbox já permitia. Nenhuma permissão nova. Ao chegar a uma fachada, a memória do bitmap é retida e só o resto do pedido passa. Outro destino continua negado.
- **Tipo resolvido.** `startActivity` leva o tipo do próprio Intent. Exigir vazio recusava abrir e salvar.
- **Permissão persistida.** `uri_grants` guarda por pacote o que o app pediu para manter. O registro fica fora dos dados do Android, e o app nunca vê o caminho do Mac.

Controles negativos em teste: escrita com permissão só de leitura, URI não emitida, modo inválido, nome trocado por link simbólico, registro danificado, permissão de outro pacote, resposta malformada do painel, segundo painel, texto acima do limite, intent com destino, arquivo ou estilo.

Suíte 1054 aprovados, nenhuma falha e 24 ignorados (`run-20261222-011252.bDadcmhU`). Clippy `011720.h2av17m3` e `011720.fTOe9dS7`. Counter, Híbrido, SystemServer e M00 não repetidos.

Sem prova: os painéis nativos e o seletor de compartilhamento abertos por uma pessoa. Em auditoria a resposta vem do roteiro. Digitar rápido na busca do Notes levou letras para a nota. Falta comparar com o Android de referência.

## Lote 8 · tamanho da janela e bateria do Notes · build 112

| Falha vista | Causa | Mudança |
| --- | --- | --- |
| Redimensionar com menu ou diálogo aberto travava a janela | O compositor descartava o pedido em silêncio | O tamanho passa a ser da janela do Mac. O compositor guarda o último e o aplica quando não há diálogo nem gesto |
| Abrir outra tela com a janela menor encerrava a sessão | O Mac só aceitava quadro do tamanho pedido, e a tela nova nasce inteira | Cada Activity recebe o tamanho da janela depois do primeiro quadro |
| Voltar a uma tela já redimensionada derrubava o app | O relayout recusava o tamanho que a janela já tinha, pois a superfície é renovada na volta | A janela que retorna mantém o tamanho, e o primeiro quadro dela pode ser menor que a tela |
| Abrir outra tela logo após o pedido travava a troca | A troca esperava um quadro que um app pausado não desenha | O pedido pendente não segura mais a troca |
| Segundo item do checklist congelava o diálogo | A fila de quadros exigia o tamanho antigo do diálogo | Diálogo muda de tamanho. O painel continua limitando os bytes de cada quadro |

A entrada do convidado agora escolhe a Activity em `ON_RESUME`, e não a única viva. O arquivo novo é `visual-worker-v4`. As versões instaladas seguem com o anterior.

**Limite.** Com menu ou diálogo aberto, o tamanho novo só chega ao app quando ele fecha. O r1 reposiciona as janelas ao vivo.

### Bateria do Notes

| Item | Resultado | Evidência |
| --- | --- | --- |
| Menu aberto, redimensionar, Settings e volta | Passou | activity-800222c4d2c977dc33ad18d6f908299e |
| Settings redimensionada duas vezes e volta | Passou | activity-69bf34599bd034c023ee008094d719c2 |
| Checklist com dois itens, um marcado, e reabertura | Passou | activity-6a9a8b5c945c9a04352ae277290e8fec e activity-0f1175866d4450ab692deb2991657ef8 |
| Tema escuro salvo e reaberto | Passou | activity-7a56a43bb59a2a63213c4b5b634d1086 e activity-44e67227abf5dd7b1ef626231818177b |
| PIN criado e nota aberta com ele após reabrir | Passou | activity-4a67b931faa22668deb1245c1111577f e activity-be0c2a92b73035c51a38798d514499c4 |
| Renomear com acento e reabrir | Passou | activity-2f2148fc459b8aa6a0ca71c179fb6339 e activity-7dffac6363d3879da94c05a0cd9e56be |
| Idioma pt-BR e reabertura | Passou | activity-a6825dc1e67a8ff6a3d7e648185f0310 e activity-0cb8502e5549b8ed3c513cfe693f20b4 |
| Perda de foco, com texto e com menu | Passou | activity-e4ca620babbf0328df1c7953a05b7969 |
| Imprimir | Anotado para o M16, exige serviço de impressão e WebView | |
| Lupa ao arrastar o marcador | Passou depois da AET-194 | activity-bfdc7a49 e activity-8371613b |

Medidas no binário de auditoria, com o Mac usando swap: abertura mediana de 3,00 s em três execuções, pico de 243 MiB e repouso de 204 MiB (medianas). Da entrada ao quadro na tela, 45,6 ms (p50) e 47,9 ms (p95) em 36 eventos, com texto digitado em rajada pelo roteiro.

Perfect em 23/12/2026, com a impressão anotada por decisão do mantenedor. Medidas novas na [AET-154](154-catalogo-de-compatibilidade.md#perfect-com-um-limite-de-outro-marco).

Counter redimensionado nos três regimes com saída 0: SystemServer activity-7c04fd64bc1542d4dcbba85bc661cec0, Híbrido activity-cada9ed07d7a76d03af59e84bbd41ecf, QuickCore activity-c0b625e7b2500a56fb5be8757f8b47be. Diálogos do Markor repetidos (activity-6307d9b610d079cb29a0e27247f11ef4). Suíte 1055 aprovados, nenhuma falha e 24 ignorados (`run-20261222-015337.novYsecn`). Clippy dos dois perfis limpo. M00 não repetida.

## Lote 9 · apps que não abriam e baterias seguintes · build 113

| Falha vista | Causa | Mudança |
| --- | --- | --- |
| OpenCalculator encerrava ao abrir | `SdkExtensions` fora do boot classpath | Módulo `com.android.sdkext` da imagem de referência, só para o app |
| Fossify Clock sem regiões de fuso | Os quatro arquivos do ICU iam só para o SystemServer | Publicados também ao app |
| Fossify Clock sem `libmedia_jni.so` | Biblioteca restrita ao SystemServer canônico | Fechamento original publicado ao app. Tocar som continua no M08 |
| Currencies encerrava ao fechar o menu | O menu perde foco e toque enquanto some, e a mudança era recusada | A janela fica inerte até ser removida |
| Currencies acusava falta da permissão INTERNET | Nenhum app recebia o grupo `inet` | O grupo segue a permissão. O resolvedor da sessão responde que não há rede. Nenhum tráfego sai do Mac |

Evidências: Fossify Clock activity-6e64135a1250eb2d0f4cc74e27bce716, OpenCalculator activity-51e3e4430b88619780141c0e1a3aa079, menu do Currencies activity-7f7d03eab4a53870a00241db73838dd8 e aviso sem rede activity-9bed67f16aa71dc4350acd16fc8c4cf9.

**Segunda parte do lote.** Contratos gerais, sem regra por aplicativo.

| Falha vista | Causa | Mudança |
| --- | --- | --- |
| Conversor do Unitto encerrava em `NetworkCallback was not registered` | O ConnectivityManager do app não registrava pedidos | Consultas de quem não tem rede padrão e registro de pedidos com limite de 100, por permissão ([connectivity.rs](../src/subsystems/android/facades/connectivity.rs)) |
| Novo alarme e novo temporizador do Fossify Clock prendiam a thread principal | O cliente do Android espera sem limite por `media.audio_flinger` | `media.audio_flinger`, `media.audio_policy` e `media.player` atendidos sem saída de som. Um player falha ao preparar. Som real é da AET-173, no M08 |
| Não havia como voltar | Nenhuma tecla do Mac chegava como `KEYCODE_BACK` | Esc e Command-[ voltam. `onBackPressed` pede à Activity de cima que termine. A raiz da tarefa fica viva e a janela continua no lugar, como numa tarefa fixada |
| Cronômetro do Clock You não andava | O Activity Manager não atendia serviços do próprio app | Criar, iniciar, vincular, publicar, desvincular e parar, com as regras de `ActiveServices` ([services.rs](../src/subsystems/android/activity/authority/services.rs)) |
| Music Player não achava o próprio serviço | `queryIntentServices`, `resolveService` e `getInfoForIntentSender` sem resposta, e `AudioSystem` sem nativos no processo do app | Consulta pelos filtros do próprio manifesto, descrição do PendingIntent e registros de áudio originais da `libandroid_runtime.so`. Exige refazer `libaether_runtime_visual.so` com `build.sh visual` |
| Avisos internos se perdiam | `registerReceiver` e `sendBroadcast` sem resposta | Entrega a receptores registrados pelo app ([broadcasts.rs](../src/subsystems/android/activity/authority/broadcasts.rs)) |

Limites declarados: serviço em outro processo, instância isolada, broadcast ordenado ou fixo e receptor só do manifesto são recusados ou relatados. A notificação de um serviço em primeiro plano não aparece em lugar nenhum. O processo termina com a janela, e os serviços junto.

Evidências: conversor do Unitto activity-799a7f0d1f5e036e2511a06f78836510, diálogos do Fossify Clock activity-01bd029c9594241abef3fb685b5d1d53 e activity-a50a36bf57d54c83c0d19abda72a255b, voltar no OpenCalculator activity-06afffdabe85d3a26f767d5e8b3b81e8 e no Unitto activity-83be59f1da7d91042c3b731499203306, cronômetro do Clock You iniciado e pausado em 0:04,22 activity-46aa1dd8379c629732989ef4603bb303.

**Pendente no lote.** Nenhuma bateria destes apps está completa.

| App | O que falta | Evidência |
| --- | --- | --- |
| Fossify Clock | Cronômetro, temporizador e alarme pedem antes a permissão de notificações (AET-182, em outra branch) | activity-c87b4fad5f1e4db2f7c59b12b6024dfa |
| Clock You | Temporizador, alarme que dispara e cronômetro depois de minimizar | |
| Currencies | Sem taxas guardadas não há conversão a conferir. Rede é do M11 | activity-9bed67f16aa71dc4350acd16fc8c4cf9 |
| Music Player | Já acha e cria o próprio serviço de reprodução. Para em `media_session` ausente. Tocar exige som real (AET-173, M08) e provedor de mídia | activity-fe0ff65e8ad68dc159c716c049caa14c |

Segunda parte: suíte com 1064 aprovados, nenhuma falha e 24 ignorados (`run-20261222-051419.lRQpWLUf`). Uma execução anterior, com o Clippy rodando ao mesmo tempo, reprovou `removed_primary_storage_is_not_a_path_grant` e `a_closed_or_misbehaving_app_breaks_or_is_refused` (`run-20261222-051152.96BRjCgR`). Os dois esperam eventos do sistema e entram na investigação dos testes intermitentes. Clippy limpo em `keystore` e em `counter-audit`. M00 não repetida.

Primeira parte, no commit d189a445: Suíte 1056 aprovados, nenhuma falha e 24 ignorados (`run-20261222-021443.UhOs3YFm`). Clippy com `keystore` limpo. O perfil `counter-audit` compila, sem Clippy neste lote. M00 não repetida.

### Terceira parte · build 114

| Problema | Causa | Correção |
| --- | --- | --- |
| Fossify Clock não fechava depois de um aviso sobre o diálogo do alarme (saída 3) | `cached_layers` só aceitava o diálogo do topo. O de baixo segue visível e animando, tinha os quadros recusados com `PermissionDenied`, ficava sem buffers e travava a thread principal | Todos os diálogos da pilha podem reapresentar os próprios buffers |
| PendingIntent não chegava a componente algum | `sendIntentSender` (207) e o disparo não existiam | Entrega a serviço ou receptor do próprio app, com `FLAG_ONE_SHOT`, `FLAG_UPDATE_CURRENT` e `fillIn`. Extras dos dois lados, Activity e callback de conclusão são recusados |
| Receptor de manifesto só era relatado | `scheduleReceiver` ausente | Receptores habilitados do próprio pacote, por nome ou filtro |
| Alarmes aceitos e descartados | Nenhuma fila | Fila por relógio de parede ou tempo decorrido, mínimo de 5 s e intervalo mínimo de 60 s como no r1, repetição, listener, cancelamento e `getNextAlarmClock`. Só enquanto o app roda. Não acorda o Mac |

Percursos desta parte, todos com saída 0:

| App | Percurso | Evidência |
| --- | --- | --- |
| Calculator++ | Assistente completo, `(7+8)*3` = 45, histórico, voltar, menu e reabertura com o valor | activity-efc2987989329a319e31259d82b9ea02, activity-816f045893131aeff043dad2dc3c2b68 |
| CalcYou | `7+8×3` = 31, dígito corrigido para 34, gaveta, conversor e 100 °C = 212 °F = 373,15 K | activity-e91e0e930bc5d44e279e0f56f8a48427, activity-c58c582c911a70b72048a99b1855064e |
| Unitto | Entrada mantida ao ir ao conversor e voltar, 100 °C = 212 °F, inversão para 37,778 °C | activity-ab1f19466772c5de3c20478c5bf59557, activity-567336d27775c20f73af8488307b6b24 |
| Clock You | Cronômetro segue contando com a janela sem foco. Minimizar não foi exercitado. Temporizador conta. Alarme salvo, mas não agendado pelo app | activity-8b5145e07183967c5250f093228ebbf4, activity-b337b297d4ac319d393754fcd74ccad6, activity-71b11e19dd23091e52d4b56969ada1a8 |
| Fossify Clock | Novo alarme e aviso empilhado, três repetições. Ligar o alarme pede a permissão de notificações | activity-b8335b0022fa101f8ec9bb19ce98ade9, activity-6b10c5e5e7df2647a62649546b6a9d9a, activity-58880fddeda3e0b89adbe3d506c5702a, activity-1baa6846ef6aa0e523fcb4fe41e2ac72. Falha antes da correção: activity-3fc3b9a98985edd1d264b6793a6aea59 |

Suíte: 1067 aprovados, nenhuma falha e 24 ignorados (`run-20261222-053531.1KiLATgx`). M00 não repetida.

Limite: o disparo de alarme e o receptor de manifesto só têm prova em teste unitário. Dependem da AET-182 para um percurso real: `POST_NOTIFICATIONS` no Fossify Clock e acesso especial `SCHEDULE_EXACT_ALARM` no Clock You.

### Quarta parte · build 115

| Problema | Causa | Correção |
| --- | --- | --- |
| Calculator++ caía ao sair das configurações | Serviço `appwidget` ausente | Fachada sem launcher: nenhum widget, só para o próprio pacote |
| Cores dinâmicas diferentes da referência | 97 das 221 cores `system_*` divergiam. No Android elas vêm de um overlay que o SystemUI gera | As 142 cores da paleta da referência são publicadas como overlay fabricado, com idmap v9 |
| Unitto caía ao criar evento | Provedor inexistente recusado com exceção e `getMimeTypeFilterAsync` sem resposta | Provedor ausente responde nulo e o tipo responde vazio. Usuário diferente de 0 segue recusado |
| Trocar o tema do OpenCalculator derrubava o app | `finish()` seguido de `startActivity()` retomava a tela de baixo. A tela coberta não podia recriar a própria janela. A superfície da tela do topo sumia na recriação e isso encerrava a sessão | A tela aberta por uma que está fechando toma o lugar dela. A coberta guarda o lugar e a janela nova fica oculta e sem foco até a volta. A última imagem fica até a próxima base, como já valia para o idioma |

Uma Activity desconhecida continua recusada em `getDisplayId`, `setTaskDescription` e nos avisos de recriação. Uma janela só ocupa o lugar de uma coberta que retirou a sua, com o mesmo token, processo e sessão.

Percursos desta parte, todos com saída 0:

| App | Percurso | Evidência |
| --- | --- | --- |
| OpenCalculator | 7+8 = 15, menu, Settings, About, tema escuro ao vivo, volta à calculadora, conta, redimensionar e perda de foco | activity-225a054470ae7722a2ab56216ed90cc6, activity-6eb0821ba312d7fef76cdeecbabb44d3, activity-844fe5e73624ccdbb5e30cd3b7843dcf, activity-4ea3a63c01c9cbf1482dd660c7802488. Falha antes da correção: activity-766e9d7d3f8b5527e09c7e6e20097a63 |
| Calculator++ | Settings, conversor, About, redimensionar e perda de foco | activity-ec57f4a975002319f2b2c25231278f9d |
| CalcYou | Digitar, selecionar, copiar, colar, redimensionar, perda de foco e gráfico de x² | activity-bd50927a6ca4472dc2870b7c1b918aa8, activity-408d90a993807f55f70027b5684813b8, activity-17389a2011330a32db36d9e4f806f5d7 |
| Unitto | Copiar e colar, datas, IMC, fusos, Create event e tema escuro que persiste | activity-967732ec7d8ac0f1186526e6b1e8f6a4, activity-3854f276f4653fc7c41b6b1bd5b14a74, activity-6237d9433b1bb9f46524ba149a68325c, activity-156949784a58c0217e4b1acfbefeb80e |
| Currencies | Aviso de rede, menu, Settings, dígitos, redimensionar e perda de foco. As taxas dependem da rede (M11) | activity-f81a060035555da5849a986975ba358c, activity-d2f0ef6828070a716fecc76d36ad7cef |
| Calendar | Abre com menu. Bateria por fazer | activity-9415647518c055e55f8a37e856ada45e |

Suíte: 1073 aprovados, nenhuma falha e 24 ignorados (`run-20261222-064737.PFtLKXt3`). M00 não repetida.

Limites: o plotter do Calculator++ pede `GLSurfaceView`, que está na branch da AET-183.

### Quinta parte · build 116

| Problema | Causa | Correção |
| --- | --- | --- |
| Escolher português no Unitto não fazia nada | Serviço `locale` ausente. O app muda o próprio idioma por `LocaleManager` | Leitura e escolha do idioma do próprio app, sobre a mesma troca ao vivo da folha de idiomas. Outro pacote é recusado com exceção de segurança. Só um idioma é guardado, e a substituição da lista declarada é recusada |
| A escolha se perdia ao reabrir | O AppCompat grava um componente como habilitado para não repetir a própria migração. Sem esse registro, a cada abertura ele limpava o idioma | Estado de componente do próprio app guardado por pacote, fora dos dados do Android ([component_state.rs](../src/subsystems/android/package/component_state.rs)). Vale para serviços, receptores, provedores e Activities internas. Mudança que encerraria o app é recusada, e o ícone do launcher não muda |
| Calendar, Gallery, File Manager e Music Player recusavam a lista de idiomas | Uma etiqueta fora do padrão ou uma variante por versão reprovava a lista inteira | A etiqueta inválida fica de fora e vale a variante da versão do dispositivo |

Os testes da Calculator usam agora volume próprio, com `AETHER_AUDIT_OWN_VOLUME` no build de auditoria. A instalação pessoal foi conferida por data e tamanho antes e depois, sem mudança.

**Selos.** Calculator, CalcYou, Unitto e OpenCalculator cumprem os oito itens da bateria e recebem Perfect no QuickCore. A tabela por item está na [AET-154](154-catalogo-de-compatibilidade.md#selos-no-quickcore). A validação integrada do marco ainda precisa reconfirmar os quatro.

Calendar: novo evento, acentos, aviso de não salvo, ajustes, redimensionar, idioma e tema ao vivo e persistentes passaram (activity-cff4aeae05bfb05f44b2c43f93dfee53, activity-ea73b948cd1154cc09bbc1e08951de0c, activity-fa2484571992983835a8ad920b8ece40, activity-12251cce61a81796f0229ac6b73b6e0b). Salvar o evento pede a permissão de notificações, que está na branch da AET-182 (activity-b266c49986e6b7fa5558a0b5087b594b).

Suíte: 1074 aprovados, nenhuma falha e 24 ignorados (`run-20261222-095828.h6iJr2iG`). Clippy limpo em `keystore` e `counter-audit`. M00 não repetida.

| O que falta | Apps |
| --- | --- |
| Permissão de notificações e alarme exato, branch da AET-182 | Calendar, Fossify Clock, Clock You |
| Flutter, `GLSurfaceView` e lupa, branch da AET-183 | Converter NOW, McSweepy, Calculator++, Notes |
| Impressão | Notes |
| Armazenamento compartilhado, sem plano aprovado | Markor, File Manager, Gallery |
| Rede para obter taxas (M11) | Currencies |
| Sessão de mídia e som (M08) | Music Player |

### Sexta parte · build 117

| Problema | Causa | Correção |
| --- | --- | --- |
| Converter NOW saía com erro ao fechar, 3 de 8 | Prazo menor que o encerramento do engine com o Mac em swap | Janela espera 12 s e o apresentador 16 s. 6 de 6 com saída 0 |
| Gráfico do Calculator++ derrubava o app | `GLSurfaceView` usa EGL e GLES 1.1 pelas classes Java, sem registro nativo no worker visual | Registros do AOSP para EGL e GLES, funções exclusivas do ES 1.1 no driver e no provedor |
| `No supported configuration found` no mesmo gráfico | A ANGLE no Metal só oferece RGBA 8888. O `GLSurfaceView` padrão exige configuração sem alfa | Configurações RGBX 8888 e RGB 565 sobre a mesma superfície. A escolha segue a tabela 3.4 do EGL 1.4 e fica no driver |

O teste do driver contra o provedor real cobre a escolha padrão do `GLSurfaceView`, o quadro opaco e a função fixa. **O gráfico ainda não foi visto no aplicativo.**

| App | Conferido em sessão real | Evidência |
| --- | --- | --- |
| Converter NOW | Distância nos dois sentidos, limpar, menu lateral e reabertura | activity-a929586bc37c336df44ee78cbfa460eb, activity-04611de22063b56f6b72c18e672bbdad |
| McSweepy | Bandeira, jogada e nova rodada | activity-023abf9889fb04afac225570ad2e694c |
| Clock You | Cronômetro antes e depois de perder o foco | activity-26d5b0807bcc8213aa1991ca72656dd9 |
| Fossify Clock | Cronômetro. Criar, iniciar e pausar um temporizador, que conta certo até zero | activity-45272d6989d6bea371d842edcd25bd98, activity-b1e43c00527f607d57866f142e964e86, activity-557d486de67b0b0f6a19301a0438d916 |
| Notes | Exportar uma nota | activity-edd260997d2f7e8e4b7b511ad109b1c1 |

**Defeito aberto.** Ao zerar o temporizador, o Fossify Clock mostra um toast de erro e não avisa. O broker do Binder recusa `enqueueNotification` com vários objetos. Segue na [AET-185](185-notificacoes-macos.md).

Suíte: 1144 aprovados, 1 falha e 24 ignorados (`run-20261222-114413.qltqurXr`). A falha, `the_counter_adds_lays_out_draws_and_removes_its_window`, espera o fim de um canal e recebeu `WouldBlock`. Repetida, passou em 100 de 100 isolada e em 4 de 4 na biblioteca inteira. Hipótese: um processo criado por outro teste em paralelo herda o descritor. Vai para a tarefa dos testes intermitentes. Clippy limpo em `keystore` e `counter-audit`. M00 não repetida.

### Sétima parte · build 118

| Problema | Causa | Correção |
| --- | --- | --- |
| Exportar ou fazer backup derrubava Unitto, Calendar, Fossify Clock e Clock You, com o arquivo vazio | O app abre o arquivo só para escrita. O macOS nega `fstat` a um processo confinado que segura um descritor assim, e o canal Binder caía. O Notes abre para leitura e escrita e não sofria | O anfitrião abre o documento para leitura e escrita, e o convidado continua vendo só escrita. Ler devolve `EBADF` |
| Gráfico do Calculator++ caía depois do primeiro quadro | Limite de 64 MiB para superfícies gráficas de uma sessão | Limite de 160 MiB |
| Clock You e File Manager fechavam ao abrir telas de acesso especial | `ActivityNotFoundException` para ações dos Ajustes sem tela no Aether | Mais ações levam ao Aether Settings ou são aceitas, com o pacote conferido |
| `FileProvider` não achava os próprios metadados no Converter NOW | `resolveContentProvider` sem resposta | Respondido para os provedores do próprio app. Outras autoridades seguem recusadas |

| App | Conferido em sessão real | Evidência |
| --- | --- | --- |
| Calculator++ | O gráfico desenha os eixos, move e muda a escala. Nenhuma curva foi traçada neste roteiro | activity-da3a007ec4ef436fde3f9541e66dda3c |
| Unitto | Backup com ajustes e banco, zip íntegro | activity-1c9da6c77fded6a1cac0e6fdd3554ba2 |
| Calendar | Exporta eventos em `.ics` | activity-73da2bf8c4c67d4c91a94ef4f7773afe |
| Clock You | Passa pela introdução de permissões com tela cheia e bateria | activity-520814b2a93bafe75c7bcf37a1f61aa7 |
| Fossify Clock | Temporizador publica a notificação ao zerar ([AET-185](185-notificacoes-macos.md)) | activity-dd44c843a6fc4fec5eb35bf673177692 |
| Fossify Clock | Exporta alarmes e temporizadores | activity-5fb3f872e0bbe6ee2be32d646ddabb08 |
| Clock You | Exporta o backup | activity-be3de952a367f31baf0af2db80a08463 |

**Queda sem causa.** Antes disso, uma sessão do Clock You caiu no segundo toque da introdução, com `domínio: not connected` e nenhuma causa no log (activity-1b8bc36db2e312f8011fed2e17ff03e3, Mac em swap). A repetição passou. 1 em 3 no mesmo trecho, sem explicação. Hipótese de 22/12, 23h: a tela do Mac apagada, que derrubou outra sessão do mesmo app ([AET-154](154-catalogo-de-compatibilidade.md#bateria-fechada-à-espera-do-som)). A tela esteve apagada das 13:47 às 14:47, mas a evidência antiga não existe mais para confirmar.

**O Unitto já tinha Perfect quando o backup dele falhava.** A bateria do build 116 não cobria esse fluxo. O erro foi achado na conferência por função para o site e está corrigido.

**Em aberto.** File Manager aceita o pedido de acesso, mas o armazenamento compartilhado não existe. A exportação do Converter NOW passou a achar o provedor e agora para na consulta de apps que recebem o arquivo, `objects in a request` (activity-f986ea88dba89903ad244e97c15e3243). O gráfico usa `Process.sendSignal`, sem registro nativo no worker.

Suíte: 1151 aprovados, 2 falhas e 24 ignorados (`run-20261222-150125.Q59F8WhY`). As falhas, `failed_handoff_preserves_the_committed_component_use_boundary` e `requests_reach_only_a_live_session_and_leave_nothing`, passaram 40 de 40 isoladas. A biblioteca inteira, repetida, falhou num teste em 4 de 6 rodadas, cada vez entre três testes diferentes. Alternando no mesmo binário, passou 7 de 7 com os testes novos e 4 de 7 sem eles, logo não vêm deles. Hipótese, a mesma do build 117: um processo criado por outro teste herda o descritor. A taxa subiu com o Mac carregado e a correção segue na tarefa dos testes intermitentes. A primeira tentativa da suíte parou com o disco cheio e não conta. Clippy limpo em `keystore` e `counter-audit`, compilação sem recursos e `cargo fmt` sem erros. MSRV, M00 e regressão integral não rodaram.

## Fechar com um diálogo animando (22/12/2026)

A janela do Fossify Clock às vezes não fechava com o diálogo de novo temporizador aberto, e a sessão estourava o tempo (activity-df6db43d9f46582853de6e2d5648cec6, activity-01162ce0b4d85b6b3d8194cd3af3bd06). Falhou em 7 de 29 fechamentos.

**Causa.** O compositor lia o pedido de fechamento, avisava a Activity e voltava a dormir com dois quadros do diálogo na fila. O app esperava um buffer desses quadros e nunca chegava à pausa. As pilhas mostram o compositor em `poll` e a thread principal do app em espera. Pela leitura do código, qualquer entrada lida logo após o recibo de um diálogo podia adiar o quadro seguinte do mesmo modo.

**Correção.** Em `presentation.rs`, uma mensagem lida e o aviso de fim pedem mais um turno, que oferece o que ficou na fila. O mesmo roteiro fechou 32 de 32 vezes. Não há teste unitário que monte este laço inteiro. A janela de medição passou a gravar o log por linha, porque o supervisor podia encerrá-la antes de o motivo sair.

## Infraestrutura · fechamento coberto com diálogo e troca de Activity (22/12/2026)

Fecha a parte que o plano de 21/12 deixou sem prova. O [roteiro](evidencias/172/covered_transitions.py) cobre a janela da calculadora Fossify 1.4.0 com outra opaca, que não toma o foco, e segue tocando por baixo: menu abre, menu fecha, menu já aberto, Activity começa, Activity termina e fechamento logo após a troca. Cada caso tem um controle descoberto.

Na primeira rodada válida, cinco casos passaram e **voltar de uma Activity com a janela coberta derrubava a sessão** (saída 3, 2 em 2: activity-d7481fbbaf23dadee06d038b6feed714, activity-b79dd9a226371830d8f008366d42b5f9). Eram duas causas:

| Causa | Correção |
| --- | --- |
| A Activity que volta ganha uma camada nova. O compositor só aceitava o fechamento se essa camada já tivesse exibido um quadro, e recusava o pedido com `PermissionDenied`. Pela leitura, também alcança uma janela descoberta fechada no instante da troca, o que não foi reproduzido | O fechamento vale quando a sessão já exibiu alguma tela. Antes da primeira, segue recusado |
| Devolver os buffers de duas telas de uma vez passava de 8 mensagens na caixa Binder do app, e a sessão caía com `WouldBlock` (activity-82c29aec7fcd97fe6c87045dc9ba2621) | Chamadas sem resposta passam a ter espaço próprio, como na metade assíncrona do buffer do Android, com teto de 256 chamadas e 8 descritores. Não recusam mais respostas nem chamadas que alguém espera |

Depois: 10 em 10 no caso que falhava e 18 em 18 na matriz completa (`run-20261222-071412.hmNEf2cc`), sempre com um quadro devolvido e nenhuma linha fatal. Testes locais cobrem fechamento repetido, fechamento antes de qualquer tela, espaço esgotado, teto de descritores e resposta com a fila cheia. 1023 unitários aprovados, 22 ignorados, Clippy limpo.

Regressão no mesmo binário: admissão 1/1 (`20261222-101735-eec0c9e3fc`), Launch Services 4/4 (`20261222-101829-5e7719a5dc`), container 11/11 (`20261222-102607-49a9737689`) e ambientes 9/10 (`20261222-102109-0aff5d8ff7`, falta `Activity.getDlWarning`). Regime SystemServer e M00 não executados.

Duas rodadas anteriores do roteiro não contam: a janela de teste procurava só `aether-window`, mas a sessão com roteiro usa o executável `app-script`, e nada era coberto. O roteiro reprova a sessão quando a cobertura não acontece.

**Dock e painel de queda.** O caso `launcher` da campanha de abertura passou a cobrir os dois (`20261222-102745-df40c84f1c`). Com o app aberto atrás de outro, o evento que o Dock envia traz a mesma janela à frente, sem segunda sessão. Quando o macOS mata o app, a janela some, nenhum processo da sessão sobra e o launcher permanece com um painel que informa `encerrado pelo macOS`. O clique físico no Dock e a leitura visual do painel não foram feitos.

### Lote seguinte da infraestrutura

**Consulta do seletor com objetos.** O seletor que o próprio app monta leva um `IntentSender` nos extras, e o Package Manager recusava qualquer pedido com objetos. `queryIntentActivities` agora lê esse Intent e responde lista vazia quando nenhum filtro do app o atende. As outras consultas continuam recusando objetos. O teste usa um parcel próprio com extras opacos e três controles negativos. Falta repetir a exportação do Converter NOW no app. Entregar o arquivo ao Mac depende da [AET-174](174-documentos-grants.md).

**App que encerra o próprio processo.** `Process.killProcess(myPid())` não tinha registro nativo no worker visual, e `kill` do próprio pid saía como syscall pendente. Agora `sendSignal`, `sendSignalQuiet` e `sendSignalThrows` usam os originais da `libandroid_runtime.so`.

| Pedido do app | Resultado |
| --- | --- |
| `killProcess(myPid())`, `System.exit(0)` ou sinal de término sem tratador | A janela fecha sem aviso e a sessão termina com código 0 |
| Exceção não capturada ou `SIGABRT` | Continua sendo falha |
| Sinal a outro pid | `EPERM` |

- O fim só conta como pedido pelo app se o worker saiu com 0, a janela já tinha aparecido e os logs não têm falha fatal. Sair antes do primeiro quadro continua sendo falha de abertura.
- Prova: caso `leave` de [system_ui_campaign.py](../tests/differential/system_ui_campaign.py), cinco aberturas seguidas da mesma instalação (`20261222-193032-acc8233ef6`, run-20261222-163032.Ym3yOogh). A última abre depois de uma queda.
- Limites: `System.exit` com valor diferente de 0 ainda aparece como falha. Sinal próprio com tratador do app continua fora do perfil.
- `libaether_runtime_visual.so` mudou. Refazer com `build.sh visual` em cada worktree que receber este commit.

## Serviços que os apps pedem ao abrir (22/12/2026)

Os 14 apps do marco foram abertos com a tela do Mac bloqueada, só para colher o que cada um pede e não recebe. Nenhum teve erro fatal. Isso não vale como aprovação, porque nenhum quadro foi visto.

| Pedido | Quem pede | Antes | Agora |
| --- | --- | --- | --- |
| `uimode` | Converter NOW | Serviço ausente | Modo noturno da configuração do processo. As outras respostas são as capturadas no Android de referência |
| `textservices` | Notes, Gallery, File Manager, Calendar, McSweepy, Converter NOW | Serviço ausente | Nenhum corretor ortográfico instalado, conforme a leitura do r1 |
| Arquivo do toque de alarme em `settings` | Fossify Clock | `UnsupportedOperationException` | `FileNotFoundException`, que os apps já tratam |

- `setNightMode` de um app sem a permissão é ignorado, como no r1 com o modo bloqueado. Modo carro, projeção e `setApplicationNightMode` não têm efeito, sem aviso ao app.
- `netstats`, `fingerprint` e `usb`, também pedidos na abertura, entraram na [AET-190](190-servicos-pedidos-por-apps.md).
- O alarme do Clock não tem som enquanto nenhum toque estiver instalado.
- Suíte: 1195 aprovados, 0 falhas e 19 ignorados (`run-20261222-203509.oWjB7d7O`).

## Sair com `finishAndRemoveTask` (23/12/2026)

Voltar de um documento no Markor encerrava o app com `SecurityException: invalid Activity handoff` (activity-3b669cf88b918228d8f0cf92234da019). A sessão só aceitava `finishTask=0`. Agora segue o r1: com `FINISH_TASK_WITH_ROOT_ACTIVITY` a tarefa inteira sai só quando quem termina é a raiz, com `FINISH_TASK_WITH_ACTIVITY` sai sempre, e nos dois casos sem resultado. Fora da raiz é um `finish` comum. Um modo que não existe continua recusado.

O teste `a_task_is_removed_from_its_root_or_with_any_activity` cobre os três modos em cada lugar da tarefa. O controle que usava o modo 1 como inválido passou a usar o 3. Com janela, o Markor salvou, voltou à lista e o texto estava lá ao reabrir (activity-b22a532129571bb02fb36914cb4ec3bc, activity-f002f5601695f04a88b7cc7f246696cc).

## Intent implícito para uma tela do próprio app (23/12/2026)

O botão Editar do Fossify Gallery chama `ACTION_EDIT` sem nomear a Activity. A resposta era -91 e nada abria. Agora o pedido é comparado com os filtros do próprio pacote, como o `IntentFilter.match` do r1: ação, categorias com `DEFAULT`, tipo e esquema.

| Situação | Resultado |
| --- | --- |
| Uma só Activity aceita | Abre, e o Intent leva o nome dela |
| Duas ou mais aceitam | -91. O r1 mostraria um seletor, que o Aether não tem |
| O filtro depende de host, caminho, prioridade ou recurso | -91, sem adivinhar |
| `http` e `https`, compartilhar, abrir e salvar arquivo | Continuam com o Mac |
| `startActivityForResult` com `FLAG_ACTIVITY_NEW_TASK` | Quem chamou recebe `RESULT_CANCELED` na hora, como no r1 |
| App com API 34 ou maior e Activity não exportada | Não é encontrada |

As permissões de leitura e escrita do URI não mudam nada quando o destino é o próprio app. `resolveActivity` e `queryIntentActivities` ainda respondem só ao launcher. Prova: cortar, filtrar e salvar no editor do Gallery criou `foto6_1.jpg`. Código em `package/intent_filter.rs`, com testes das regras de tipo e esquema.

## Tamanho da janela na configuração da Activity (23/12/2026)

Redimensionar a janela mudava o layout, mas o app não recebia a nova `Configuration`. No Fossify Gallery a foto ficava fora do lugar com a janela baixa ou em tela cheia. No Android de referência, a tela da foto é recriada em 1080×1200 e em 1080×880.

- A Activity recebe a configuração do tamanho que ficou 200 ms na tela. O processo continua com a do display.
- Ela é recriada quando não declara a mudança em `configChanges` e o tamanho cruza um limite dos recursos dela. Se declara, recebe `onConfigurationChanged`. A decisão está no [ADR 100](../docs/decisions/decisoes.md#adr-100--tamanho-da-janela-na-configuração-da-activity), à espera de revisão.
- Prova no Gallery: foto centralizada em 1080×1200, 1080×900 e 1080×680, em tela cheia e na volta (activity-c95d34271b647521cfe1e6e16167ae67, activity-2b5255df84039433956d5ad7b58f573e).
- Doze roteiros de janela de 10 apps passaram outra vez, com o conteúdo ajustado e o texto digitado mantido.
- O teste `a_new_window_size_relaunches_only_past_a_size_the_resources_tell_apart` cobre quem declara, quem não declara e quem não cruza limite.

Limites: só há um display e uma Activity visível por vez. A Activity que volta ao topo com outro tamanho usa o mesmo caminho do idioma, sem prova com janela ainda.

## Abrir um arquivo num programa do Mac · 23/12/2026

`ACTION_VIEW` com um arquivo do próprio app não abria nada. Agora a sessão entrega uma cópia somente leitura ao programa padrão do Mac, e "Open with" mostra um menu com os programas instalados ([ADR 101](../docs/decisions/decisoes.md#adr-101--abrir-um-arquivo-do-convidado-num-programa-do-mac)).

| Caso | Resultado |
| --- | --- |
| Foto pelo File Manager e pelo Gallery | Preview, com outros 12 programas no menu, 3b0029e9 e 270a46a9 |
| Nome do arquivo | O nome real (`foto1.jpg`), também ao compartilhar. Antes era um número |
| HTML, SVG, script, executável, extensão desconhecida | Recusados na sessão e de novo na janela, em teste |
| Arquivo que o app não pode ler, ou pedido sem clique | Recusado |

Nas sessões roteirizadas a janela registra o programa escolhido e não o abre. O clique real, com o launcher, passou em 23/12/2026.

## Redimensionar sem travar nem piscar · 23/12/2026

O mantenedor travou a janela do Fossify Clock mexendo na borda sem parar. Um roteiro com os mesmos tamanhos, a passos de 210 e 250 ms, reproduziu. Eram três defeitos:

| Sintoma | Causa | Correção |
| --- | --- | --- |
| Janela parada para sempre | Quando duas transações da mesma superfície se juntam, o quadro cita o ouvinte duas vezes. O Aether recusava esse quadro, e o app ficava sem buffers | O quadro aceita até quatro listas do mesmo ouvinte, e cada aviso roda uma vez |
| Travava ao encolher quase tudo | O pedido de tamanho saía para a Activity que ia embora, e a nova o aplicava. O compositor recusava um tamanho que não tinha pedido àquela janela | Vale também o tamanho que o gerenciador de janelas já aceitou para a janela |
| Piscava a cada parada do mouse | A Activity recriada nascia em 1080×2400 e levava de 190 a 300 ms para voltar ao tamanho da janela | `MATCH_PARENT` ocupa os limites da Activity, como no r1. O primeiro quadro já sai no tamanho configurado |

Prova na tela do cronômetro, 120 mudanças de tamanho por sessão. Antes, dois ritmos de cinco terminaram parados. Depois, todos os pedidos foram apresentados (120 de 120 nas sessões completas), sem quadro recusado. O roteiro que encolhe até 1080×240 e 240×2400 e reabre, em cinco ritmos, terminou com a tela inteira. Algumas repetições pararam porque a janela perdeu o foco para outro programa do Mac.

Os doze roteiros de janela de 11 apps completaram outra vez, sem erro fatal. Suíte: 1240 aprovados, `run-20261223-100014.soqRhpB0`.

Testes: `a_merged_frame_names_its_listener_twice_and_calls_back_once`, com o quadro capturado do app, `a_frame_has_one_listener_and_no_callback_of_two_kinds`, `a_window_draws_the_size_its_authority_gave_it_unasked` e `a_recreated_window_starts_with_the_size_of_its_activity`.

Limites: durante o arraste a última imagem é esticada até o app desenhar a próxima. Uma janela mais larga ainda amplia o conteúdo em vez de dar mais espaço ([AET-197](197-janela-que-cresce.md)).

## Fechamento das subtarefas · 23/12/2026

| Subtarefa | Evidência |
| --- | --- |
| Primeira operação que bloqueia um app de fora | Autorização de execução, na investigação de 21/12. Hoje os apps do marco que não estão no registro do laboratório também abrem depois de instalados ([campanha](070-compatibilidade-apps-reais.md#campanha-contra-o-android-de-referência--23122026)). O recibo de cada sessão traz PID, perfil e primeiro quadro |
| Navegação e encerramento por regime | Pilha de telas, menus, diálogos e volta no QuickCore, lotes 3 a 8. Híbrido e SystemServer seguem com o ActivityManager e o WindowManager originais. O Counter abre, conta e fecha nos três ([AET-137](137-gestos.md#três-regimes-no-mesmo-dia--23122026)) |
| Percurso da Calculator | 7+8 com visita a Settings e About e 15 na volta, `activity-f61a2c3f`, sem abrir nada fora. Idioma ao vivo no lote 3. Redimensionamento e contagem do Counter na [AET-142](142-janelas.md) e na AET-137 |
| Pacote alheio, token expirado, gesto reutilizado, morte do cliente | Testes `calls_from_elsewhere_or_out_of_order_are_refused`, `stale_or_ambiguous_targets_cannot_inherit_focus`, `an_ack_consumes_only_the_current_request_once`, `a_dead_channel_cannot_grant_focus_or_report_first_draw` e `receiver_close_and_session_revocation_leave_another_session_active`. Dois apps juntos no caso `pair`. App morto por `SIGKILL` na [AET-062](062-admissao-apks-terceiros.md#abertura-pelo-launcher--23122026) e CLI morta na [AET-149](149-confinamento-hospedado.md#sessão-órfã--23122026) |
| Abertura, ida e volta e encerramento | [AET-043](043-bench-sessao.md#fechamento-dos-critérios--23122026) |

**Conferido com uma pessoa no Mac em 23/12/2026.** Uma foto aberta no File Manager instalado apareceu no Preview.
