# G10.3b–c · Dependências por operação

19/12/2026, etapa C sobre `b78ed680`, macOS 27 ARM64, Android 15 r1. [Ofertas](ofertas-g10.md) e [revisão por consumidor](operacoes-g10.tsv). As 43 relações estáticas de A4 correspondem a 59 consultas identificadas em 21 proprietários. A coluna final registra exemplos de uso verificados no código. Uma classe pode publicar várias interfaces. O levantamento não mede frequência nem cobre reflexão, todos os usos transitivos ou os 23 casos fora de A4. Nenhum TSV é lido pelo runtime.

## Atividades

- `deviceidle` · ActivityManagerService (AMS) guarda a interface em 9041. Na exceção temporária de UID (17680–17762) consulta o tipo e encaminha a solicitação. Não exigir no vínculo. Não conceder exceções implícitas a PendingIntent. Alarmes e jobs têm operações próprias e também usam AppStateTracker.
- `jobscheduler` · AMS precisa coordenar a limpeza de dados (3710) e o backup (14451–14578). Não começar nenhum desses trabalhos no lançamento. Preservar a dependência no momento de cancelar jobs ou mudar o estado de backup. Recusar antes de uma mutação parcial se a coordenação necessária estiver ausente.
- `device_identifiers` · AMS lê o serial em 9054–9055. Em 4767–4769, só o transmite ao aplicativo não instantâneo anterior a P. O [codec](../../../src/subsystems/android/activity/bind.rs) usa a regra de ApplicationInfo (flag privada 7 e target), sem receber o serial como entrada. Para o catálogo atual grava Build.UNKNOWN. Antes de P sem a exceção instantânea, recusa antes de observar o Binder ou enviar. Não deriva identidade do Mac. O contrato explícito getSerialForPackage e sua autorização continuam separados.
- `uri_grants` · separar restauração de concessões persistidas (AMS 9112) de coleta no lançamento (ActivityTaskManagerService 2191). UriGrantsManagerService 614–650 examina EXTRA_STREAM, dados e ClipData. Sem conteúdo concedível a flag isolada não cria concessão. O codec atual recusa URI, ClipData e extras. Os demais consumidores conservam suas obrigações de verificação, revogação e liberação por proprietário. Não descartar conteúdo ou restaurar permissões fictícias.
- A leitura de configuração pode consumir gênero gramatical e estado do display. Acesso à conta para sincronização em ContentService não torna a leitura do provedor de configurações dependente da sincronização. Conferir configuração, imagem e identidade por consumidor em G12.

## Cinco ausências no Counter

[Contagens e hashes](ausencias-g10.tsv) dos seis managed.stderr das mesmas sessões do build 55, em `221940.jlWkU5NR`. São ocorrências literais, inclusive possíveis repetições da mesma exceção.

- Nenhum marcador de início para `consumer_ir`, `textclassification` e `network_time_update_service`. SystemServer 1596 exige FEATURE_CONSUMER_IR. Ausência de trace não prova o valor da feature. Em 2023 e 2427 há condições por propriedades. O produto direto desativa hora de rede e o visual do Counter desativa classificação em [readiness](../../../src/subsystems/android/properties/readiness.rs) e [service](../../../src/subsystems/android/properties/service.rs). Não generalizar essa seleção a outros perfis.
- `hardware_properties` · uma falha de partida por sessão e duas menções à ausência de nativeInit. O construtor antecede a publicação (2342–2348).
- `tethering` · uma falha de partida por sessão e seis menções ao erro de resolução do módulo de rede. A publicação depende do callback de ITetheringConnector (3198–3209). Não atribuir todas as menções ao tethering. Preservar a investigação da AET-170.

Não converter falha em ausência legítima nem classificar esses boots como novos positivos. Na etapa D verificar a superfície, os erros e os efeitos por operação em cada regime, inclusive tentativas sem autorização, alvo legado, morte e nova aquisição. Aplicar ADR 084.

## Reprodução

Usar o tag android-15.0.0_r1 de frameworks/base, arquivos de produção de services e apex (inclusive jobscheduler/service), Build e ApplicationInfo de core/java. Reunir por basename os arquivos da [lista SHA-256](operacoes-g10.sha256) em uma pasta. Os tar.gz locais de services e apex diferem nos hashes dos arquivos compactados da coleta A4. A verificação é por arquivo utilizado, sem afirmar igualdade global. SystemServer coincide com SOURCE_SHA de service_inventory.

Com JDK 25, a inspeção inicial por JavacTask.parse e TreeScanner de MethodInvocationTree registrou método, primeira expressão, seletor e linha (`221007.9wRmI5Rs`). Revisão manual do uso. O verificador confere relação A2/A4, fonte, linha, chamada e argumento. Nomes de métodos e interpretações continuam revisão humana. O primeiro verificador não reconhecia o seletor quebrado entre linhas (`222057.IA0bNld8`). Corrigido, 33 hashes, 43 relações e 59 consultas em `222108.uJaVYwER`.

```sh
python3 tasks/evidencias/169/operacoes_g10.py "$fontes"
python3 tasks/evidencias/169/ausencias_g10.py target/differential/suites/aet-169/20261219-084249-baseline-b55
cargo test --release --features keystore --lib
```

A primeira execução unitária usava palavras incorretas na fixture de Intent (selector e contentUserHint). Corrigida para 1, 11 e 13 em um Intent vazio. A mesma execução detectou a intermitência da [AET-149](../../149-confinamento-hospedado.md). Em `221937.Ufzx56ez`, 570 aprovados, cinco ignorados. Inclui captura G9, targets 27, 28 e 35, instantâneo e recusa sem observador. Sem integração ou equivalência demonstrada.

## Primeiro uso por dono e consumidor (G10.3d)

O instrumento separa papéis no mesmo PID e atribui window ao nó original do compositor. O lookup de SurfaceFlingerAIDL indica interesse. A reoferta limpa apenas o uso do nó correspondente. A leitura do handle ocorre antes da tradução, sem reter o objeto ou mudar a política. O gate de pacotes continua exclusivo das ofertas locais do SystemServer. A observação depende de AETHER_TEST_FIRST_USE e não adquire serviços. Clippy inicial 001336.FPBBgruK e 001344.KutKQFqJ saiu 101 por referência redundante, removida antes de repetir rustfmt (001404.NPR3ymWi) e Clippy.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (613 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 001255.KQG3y7ip, 001255.Eg7WIVSl, 001404.p1bldPdw e 001413.T6jGjlWu. Saídas zero. Sem boot ou aceite.

## Escala de animação por consumidor (G10.3e)

A projeção de janela autorizada usa a escala da autoridade de configurações da sessão somente quando as animações estão habilitadas. No r1 WindowManagerService.java (ecb8411e990e49ac, 1045–1046, 1330–1352, 1395, 1481–1484 e 3691–3694), a escala inicial é 1 e o efeito de ServiceType.ANIMATION pode zerar a resposta. WindowManager.java (14952a57a161a7e2, 1925) restringe a 0–20. A composição passa a política efetiva, sem criar uma autoridade de energia no boot. O compositor recebe apenas o resultado para IWindowManager.getCurrentAnimatorScale. Nenhuma leitura adicional no coreSettings ou permissão de acesso do aplicativo à tabela.

A conversão decimal finita é a mesma de DeviceConfig. Ausência ou nulo usa 1. Formatos fora do recorte (inclusive lixo que Java poderia substituir pelo padrão) recusam a projeção afetada. Falta compor a política na sessão real, observar mudanças após o lançamento e comparar com r1 em D. Controles da tabela, ausência de provedor, autorização e escala inválida em 004730.1d8xEcaj, 004730.6CaXHMju, 004810.H0wuPelE e 004818.Q2eUBKma (626/8 e verificações verdes). Controle adicional confere no plano do compositor limites, zero positivo, valor fracionário, erro sem publicação parcial e supressão por política mesmo com entrada inválida.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (627 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 004826.sc2pi9XA, 004826.PepYu0iM, 004906.kBJ66104 e 004915.Tshrjfwb. Saídas zero. Sem boot ou aceite.

## Gênero gramatical por consumidor (G10.3f)

O vínculo e o lançamento recebem a mesma projeção do gênero gramatical do aplicativo, sem herdar diretamente o valor privado do usuário. Em frameworks/base r1, WindowProcessController.java (cc74f752f37bc0a7, 351–352 e 2151–2177) e ActivityRecord.java (84266fe352c189be, 2322 e 9467) aplicam a mesma regra. PackageConfigPersister.java (f955819943d969e3, 159–175) chama applyAppSpecificConfig mesmo sem registro. ConfigurationContainer.java (58e9a9741791f460, 653) converte ausência em 0. ActivityManagerService 4841 envia a configuração do processo. ActivityTaskSupervisor 910–912 distingue configuração do processo e override da atividade.

GrammaticalInflectionService.java (c3ce48bdcedb37ba, 196–223 e 370–381) distingue valor global, persist.sys.grammatical_gender e autorização do UID. GrammaticalInflectionUtils.java (186d30ce076b1ca0) exige checkPermissionForDataDelivery. No perfil comum de instalação nova, override válido ganha, sem override e flag desligada basta o valor de desenvolvedor. Com flag ativa, uma negativa do dono de permissões exclui o valor do usuário. Um grant isolado ainda não prova entrega autorizada e recusa a preparação. O r1 consulta a permissão mesmo com override. A projeção local evita a consulta quando a resposta independe dela, sem afirmar equivalência de efeitos de auditoria. Sem nova autoridade durante o boot. A leitura de preferência e propriedade reais e o caso autorizado de herança continuam pendentes.

Inspeção local 005052.mZY3CQf3 com dexdump -d 36.1.0 sobre framework.jar autenticado f3a7bca4fadf18b9. android.app.FeatureFlagsImpl.systemTermsOfAddressEnabled (4ef874) e com.android.window.flags.FeatureFlagsImpl.configurableFontScaleDefault (33e554) retornam 1. Controles com preferência, UID e grant sintético, além do Counter com 3 na entrada global e 0 no bind e nas duas configurações do lançamento.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (628 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 005026.f4U2KDtl, 005026.kr8yIysz, 005109.9UE7x0la e 005117.l32Wc0f3. Saídas zero. Sem boot ou aceite.

## G10.3g · Armazenamento interno na abertura instalada

Inspeção de 20/12/2026 das contagens existentes por sessão de [Counter G5](binder-count-capture-g5.tsv), [Counter G9](binder-count-capture-g9.tsv) e [Math G10](binder-count-discover-g10.tsv). Filtrar tipo call e destino installd ou vold. Agrupar total por remetente, interface e código. Só system_server enviou essas chamadas nas três capturas. Tabela de métodos em installd/mod.rs e constantes em vold.rs. Os totais agregados não determinam a ordem nem o pacote de cada item de um lote.

| Operação observada | G5 | G9 | G10 | Consumidor e escopo no caminho direto |
|---|---:|---:|---:|---|
| IInstalld 5, 8 | 15 + 12 | 15 + 12 | 15 + 12 | Criação em lote e migração do sistema. Na abertura do pacote existente o supervisor pede inspeção de duas raízes, sem migração |
| IInstalld 39, 49 | 5 + 2 | 5 + 2 | 5 + 2 | Invalidação de montagens e limpeza de pacotes, fora da abertura instalada |
| IInstalld 1, 11, 45 | 1 cada | 1 cada | 1 cada | Preparação do usuário, reparo e inventário de snapshots. Conferir layout preexistente em ICE1, recusar divergência |
| IVold 1, 4, 6, 48 | 1 cada | 1 cada | 1 cada | Listener, reset, usuário e preparo de CE, exigidos pelo dono da concessão de armazenamento |
| IVold 3, 12 | 0 + 2 | 0 + 2 | 3 + 2 | Monitor e estado do bloqueio, sem consumidor na preparação privada |
| IVold 45, 53, 57, 62 | 1 cada | 1 cada | 1 cada | Políticas CE e checkpoint. O inventário do perfil de diretório exclui bloco, FBE e rollback ativo antes de usar esse caminho |

Hipótese da etapa C. Liberar installd após a prova de abertura OPN1 e antes da entrega dos canais do app. Manter vold enquanto houver concessão. Em D, observar cliente, método e retirada nas duas fixtures, incluindo pedido posterior, queda prematura e revogação. Uma nova necessidade de pacote exige revisar a aquisição na operação consumidora. Preservar o regime gerenciado e medir separadamente o custo de reaquisição. A ausência de chamada direta nas três capturas não demonstra ausência universal de demanda.

## G10.3h · Aquisição do alocador pelo produtor visual

Inspeção de [G5](binder-count-capture-g5.tsv), [G9](binder-count-capture-g9.tsv) e [G10](binder-count-discover-g10.tsv), uma sessão por arquivo. Filtrar linhas call com destino hal_graphics_allocator_default. Em cada captura as sete chamadas vêm do próprio app (Counter em G5 e G9, org.fossify.math em G10). IAllocator método 2 (alocação) três vezes, 4 (sufixo do mapper) uma, 16777215 (versão) duas, 1598968902 (descritor) uma. Fonte da interpretação em src/subsystems/android/graphics_allocator.rs, Allocator::dispatch e transporte Binder. Contagem não prova ordem, sucesso ou obrigatoriedade para outro produtor.

Ativar o serviço existente somente na aquisição dos canais do produtor visual admitido após CE e inspeção do pacote. Reutilizar o papel, a estabilidade VINTF, a política de produtor e o crédito por referências. Exigir confirmação privada depois do registro e retirada após o produtor. Falha antes da aquisição não pode iniciar alocador. A conexão EGL é distinta. tools/android_session/session.py em angle_requested e acquire_angle preserva o primeiro byte e adia SDK, hashes e processo até demanda real. Manter esse limite no domínio direto. Validar depois em lote com ausência de requisição, revogação, produtor recusado e liberação dos buffers.

## G10.3i · Oferta de display e aquisição do callback

Nas mesmas capturas G5, G9 e G10, contar chamadas de IDisplayManager por processo. Counter 13/2/1/1 em cada sessão e org.fossify.math 19/2/1/1, respectivamente métodos 1 getDisplayInfo, 5 registerCallbackWithEventMask, 41 getPreferredWideGamutColorSpaceId e 55 getOverlaySupport. O consumidor é o app. A reserva do produtor já detém o display. A oferta local usa essa geometria, sem novo processo ou consulta externa. A primeira inscrição retém o callback e a segunda só troca a máscara. Conferir retirada na morte e no drain e recusa após revogação na etapa D.

## G10.3j · Consultas ao pacote sem iniciar o SDK sandbox

G5 e G9 de Counter em cada sessão, IPackageManager do app para system_server. Métodos 3/9/20/104/110/145/209, frequências 1/2/1/6/1/1/1. G10 da Calculadora, mesmos métodos 5/2/1/8/1/2/0 e ainda 11×4, 14×1, 15×1 e 35×1. Excluir o consumidor shell. O método 145 resolve o pacote do papel na imagem fixa (roles.py, role_apex.lock, PackageManagerService.java r1 3639–3655). Não demanda processo do SDK sandbox. O 104 pede recursos pela primeira vez. Reaproveitar o coletor de splits se existir, adiar os XML APEX e propriedades até a requisição. AOSP r1 SystemConfig.java 717–733 e 1668–1711 (71cd10cced12), Build.java 420, StorageManager.java 1739 (6501ef7c388c), IncrementalManager.java (0500d1a8c4e4). Não projetar IncFS ou EROFS no perfil de diretório. Acesso a propriedade no método 209 ainda depende de inventário. Conferir a lista completa de recursos e métodos adicionais da Calculadora em D.

## G10.3k · Ofertas da sessão sem inicializar IME ou rede

G9 Counter e G10 Calculadora mostram a mesma distribuição por app. Uma chamada por método para accessibility 3/19/25/26, input_method 1/13/25, connectivity 32, network_management 31 e quatro oneway de voiceinteraction 51. A oferta do nó não implica registro do cliente. O método 1 de input_method retém o cliente até morte ou retirada. Calcular a largura de foco só no método 25 de accessibility. Seleção de IME, proxy global, interação por voz e ajustes de acessibilidade fora do recorte excluem a oferta afetada. Nenhum serviço recebe poderes adicionais de rede. Medir em D o cache de bind, consultas de voz fora dele, registro, callback e saída.

## G10.3l · Modo de toque sob demanda no display do app

G9 Counter e G10 org.fossify.math em binder-count-capture-g9.tsv e binder-count-discover-g10.tsv registram 4, 41 e 73 de IWindowManager na abertura, sem 42 ou 44. Em r1, ViewRootImpl.java 6965–6986 e 8914–8921 solicita a transição conforme a entrada. Não antecipar pelo tipo de tecla ou movimento. O pedido usa a conexão já concedida e o retorno finished. Sem novo serviço, canal ou consulta no início. Em D observar mudanças de foco e navegação por teclado e toque.

## G10.3m · Fontes pré-instaladas no vínculo visual

Não houve chamada IFontManager nas contagens G9 e G10. O ramo ui_start do worker (app_worker.rs, src/hosted.rs e tests/differential/m03.rs 1551–1578, 2986–2996) publica os ativos já verificados no perfil visual. ActivityThread 7286–7292 e Typeface 1361–1382 aceitam o mapa nulo. [Inspeção G12.4ab](vinculo-g12.md). Não antecipar a fachada font ou exportar uma região de outro domínio para esse consumidor. Atualização de fontes e clientes de memória compartilhada precisam de evidência própria.

## G10.3n · Grupos de packages.list apenas no escritor

Settings.java 3034–3037 pede os GIDs ao dono de permissões. PermissionService.kt 640–665 considera grupos globais e os de permissões concedidas para o UID, sem solicitar grupos exclusivos de um processo. SystemConfig.java 722–732, 847–884 e 1791–1805 não concede ALLOW_PERMISSIONS aos APEX. No perfil fixado, a ausência de mapeamentos basta para demonstrar o conjunto vazio. Sem avaliar grants adicionais, iniciar SystemServer ou mudar DAC, SELinux e sockets. [Controle G6.7g](pacotes-g6.md).

## G10.3o · DeviceConfig no primeiro ponteiro

Counter b66, activity-09ef4f6806e0b5f2cb639e080c1d937c e activity-40a4a27fbd99da22c98784b4b0d3c571. Em ambos, activity-probe.stderr 443–523 aponta ViewRootImpl.processPointerEvent → AutofillManager → AutofillFeatureFlags → DeviceConfig → LIST_config. O compositor morre depois. AOSP r1 Settings.java 3700–3825, DeviceConfig.java 758–761, 1115–1150 e SettingsProvider.java 1338–1405. A consulta não exige iniciar um serviço de preenchimento. Parcel.java 2525–2644 codifica o HashMap em VAL_MAP com tamanho, nomes completos e valores anuláveis. A projeção só cobre a tabela disponível da sessão. Não atribuir equivalência de ordem, defaults aconfig ou suporte a escrita.

## G10.3p · Estado do usuário na aquisição de SharedPreferences

Aberturas manuais activity-4d70271401eea2140da329b20461bf12 e activity-edaa10cbab2f3b7b450d420ef9aed117 de org.fossify.math em QuickCore. Falha antes de apresentar, em FossifyApp, sem UserManager para SharedPreferences. A contagem de referência [G10](binder-count-discover-g10.tsv) linha 119 já registrava uma transação 77. O Android r1 inclui user no cache em ActivityManagerService.java 2906. SystemServiceRegistry.java 852 adquire a interface. ContextImpl.java 625–629 pede isUserUnlockingOrUnlocked. UserManager.java 3781 e 3839, IUserManager.aidl 126 e UserManagerService.java 2422 e 7664–7681. A operação distingue acesso do próprio usuário, estado em execução e CE. Não demanda um controlador de múltiplos usuários. A oferta local toma emprestada a concessão de vold. Demais consultas, inclusive 88, continuam fora do recorte.

## G10.3q · Identidade da Activity do próprio aplicativo

Em binder-count-discover-g10.tsv, linha 36, org.fossify.math chama IPackageManager 11 quatro vezes. Desconsiderar as duas chamadas do shell. Frequências sem argumentos não identificam classes, flags ou conteúdo dos retornos. Resolver na chamada com manifesto, estado admitido, perfil low_ram já disponível e relógio. O teste torna fatais consultas aos inventários de recursos e de pacotes do sistema. Em D, capturar os quatro pares e comparar com [G6.5a](pacotes-g6.md). Os códigos 14, 15 e 35 exigem investigar outros contratos.

## G10.3r · Consulta ao provedor privado e publicação pelo processo

Contagem G10, linhas 107, 110, 111 e 113. Uma chamada de org.fossify.math a cada um de AMS 31 e IPackageManager 14, 15 e 35. Sem cargas para atribuir classes ou flags. A inspeção aapt2 36.1.0 dump xmltree do APK instalado (evidence-run 115848.G75IHaA2, saída zero) mostra um serviço privado Room MultiInstanceInvalidationService directBootAware e um provedor privado AndroidX com três metadados de texto. A presença de Room não ordena a criação de serviço. IPM 35 pesquisa provedores por Intent, contrato distinto de queryContentProviders por processo e UID (IPackageManager.aidl:156,210). Não devolver lista vazia por inferência.

Android 15 r1. ActivityManagerService.java:565,4694–4697,4824 e ContentProviderHelper.java:1243–1252 selecionam os provedores do processo com GET_SHARED_LIBRARY_FILES, GET_URI_PERMISSION_PATTERNS e MATCH_DIRECT_BOOT_AUTO, sem GET_META_DATA. ProviderInfoList.java:51–55 transmite lista tipada, permitindo compartilhamento de ApplicationInfo. ActivityThread.java:7485–7490,7794–7819 instala os provedores antes de onCreate e publica os holders pelo próprio IApplicationThread. ContentProviderHolder.java:58–67 e ContentProviderHelper.java:729–765 ligam a identidade do processo ao nome previamente selecionado. IPM 15 é uma consulta por componente e flags, independente dessa publicação. PackageInfoUtils.java:671–714 diferencia padrões nulos, arrays vazios e Bundle solicitado.

G12.2af pendente. bind.rs:131 ainda envia lista nula. Compor com a seleção do processo somente após preparar AMS 31. Verificar PID, UID, SID, IApplicationThread ligado, nome e autoridade contra o manifesto, rejeitar referências estranhas, duplicadas ou vencidas e liberar com a sessão. Sem aquisição externa ou colisão com settings. Manter os bytes do Counter sem provedores. Conferir em D o vínculo, a publicação e os pedidos reais separadamente.

## G10.3s · QueuedWork e escalonamento do host

O mantenedor confirmou a restrição em 20/12. Continuam vigentes ADR 021 e o negativo AET-030. A ocorrência Hybrid e o caminho de HandlerThread até o JNI estão em [G6.6a](pacotes-g6.md). scheduling.rs:96–112,144–149,170–214 reserva a mediação a system_server e aceita apenas a reafirmação do zero atual pelo próprio probe. Sem concessão por nome de thread, classe Java ou pacote. Sem mascarar SecurityException ou devolver sucesso para alteração não aplicada.

Provas unitárias no macOS ARM64 com pthreads descartáveis e uma testemunha concorrente, sem convidado. A precedência Mach 0 → 2 → 0 deixou a QoS pedida em 21 → 0 → 0. O SDK local em pthread/qos.h:119–156 documenta perda permanente em ajustes incompatíveis. Com pthread_set_qos_class_self_np e sys/qos.h:130–138, DEFAULT → USER_INITIATED → DEFAULT registrou 21 → 25 → 21 e a mesma precedência, política de disco, latência e prioridade relativa. Em ambas, o estado da testemunha durante e após e o nice do processo permaneceram iguais. Classe solicitada não mede prioridade efetiva nem demonstra equivalência a nice -2.

Hipótese para D, sem mudança de produção. Observar primeiro o Android para a thread chamadora com o mesmo UID e conferir nice, grupo, herança e retorno. Comparar custo e efeito do perfil nativo no worker descartável. Qualquer proposta depende de autorização explícita pelo compositor e thread viva, classe inicial restaurável, leitura de volta, restauração integral, recusa se já optou por Mach e descarte do worker se a reversão falhar. Não misturar mecanismos, aplicar a outra thread nem manter estado paralelo ao registro Linux.

Evidence-run 20/12. Mach inicial 124420.oV5V6hXh, 124420.Kcdc9v2n (698 passaram, onze ignorados), 124501.IfJzghqk, 124510.Nqn0dnLr e 124516.R71MLDgK. Comparação 124545.H8gad0kp, 124545.ie7fWo9u (699 e onze), 124640.YnbuFABQ e 124654.x3Zs5BiR (Clippy 101 por posição do comentário unsafe), 124701.PUTBtXtK. Após compartilhar a prova e documentar o bloco, rustfmt 124730.CUAWY5LX, biblioteca release keystore 124730.Stt8Cjqn (699 passaram, onze ignorados), Clippy com e sem keystore 124822.AW7aYAi8 e 124833.gNDFqJJi, filtro round_trip_ com nocapture 124841.r9qEZAlj (cinco testes, incluindo os dois acima). Saídas finais zero.

## G10.3t · Consulta de serviço ausente pelo próprio aplicativo

Inspeção estática do APK instalado de org.fossify.math com dexdump 36.1.0 -d e os reconhecedores HEADER, METHOD e CALL de tests/differential/service_edges.py. Evidence-run 20/12, saídas zero. 125052.pTX86bg3 identifica chamadas diretas de PackageManager nos offsets 2b2e3e (serviço), 23efbc (provedor), 2f29f0 (pesquisa de provedores), 2b0ce6 e 377552 (Activity). 125103.KOlDSSkV e 125135.zd9NuS0j indicam InitializationProvider.onCreate com GET_META_DATA e a ação androidx.content.action.LOAD_EMOJI_FONT sem flags. Os dois pontos de consulta de Activity contêm combinações de Direct Boot e, em um deles, metadados e componentes desabilitados.

125154.PC1K42Hl e 125205.biEHHBna. Em j.n.c há construção de ComponentName(context, j.E.class) e combinação de 512 de j.D.a com 128. O manifesto conferido por aapt2 só declara androidx.room.MultiInstanceInvalidationService. r1 ComputerEngine.java:1817–1851 devolve null quando não encontra o serviço. ApplicationPackageManager.java:624–634 gera NameNotFoundException no cliente. A contagem G10 confirma uma operação 14. A identidade e os argumentos dinâmicos continuam pendentes. A leitura não requer criação de Room ou inicialização de banco de dados.

## G10.3u · Resolução implícita de provedores por ação

Em G10.3t a inspeção local encontrou a pesquisa de fonte emoji. IPackageManager.aidl:156 e ApplicationPackageManager.java:1679–1683, ResolveIntentHelper.java:514–524, BaseParceledListSlice.java:179–181. O índice fixado pelo produto contém uma ocorrência de DOCUMENTS_PROVIDER e três de SEARCH_INDEXABLES_PROVIDER. A comparação com todos os APKs só ocorre na revisão offline. Na operação, a autoridade exige identidade e ausência de candidatos no aplicativo e no índice verificado. Rejeitar resultados potencialmente não vazios. Não obter ou iniciar provedor para uma pesquisa.

## G10.3v · Volume primário ausente e diretório externo recusado

Referência de descoberta G10, org.fossify.math chama IStorageManager 30 duas vezes e 35 uma vez. Hybrid activity-34bab36b1c5c12bbac079cf41d42617d, managed.stderr:9833–9835, duas sínteses de volume após startActivity da MainActivity. activity-probe.stderr às 11:33:25.141, ContextImpl registra SecurityException no caminho /sdcard/Android/data/org.fossify.math/files. O erro separado de QueuedWork invalida a sessão positiva.

Android 15 r1 IStorageManager.aidl:84,92 (offsets 29 e 34), ActivityThread.java:1331, StorageManager.java:491,1375–1410, Environment.java:185 e ContextImpl.java:3690–3710. O cache no vínculo basta para os dois consumidores. StorageManagerService.java:3751–3821,3823–3844,4012–4034. Sem montagem, a primária é stub_primary, removida. StorageVolume.writeToParcel, Parcel.java:2762–2764 e UserHandle.java:627. EXTERNAL_STORAGE do produto em tests/differential/m03.rs:215. aapt2 36.1.0 dump resources no framework-res 3e20b77d…19a5d, evidence-run 125700.PAMwVVlo, saída zero, string/unknownName é Unknown no perfil en-US. O dono interno de CE continua em vold.rs. Não usar caminho do hospedeiro nem oferecer uma montagem para satisfazer a consulta.

## G10.3w · Transição explícita antes da primeira janela

No pedido IActivityTaskManager 1, o chamador vinculado identifica um destino privado próprio. Usa a mesma PackageAuthority e configuração do processo. A referência da janela publicada fica retida até primeiro desenho, transferência, fechamento ou retirada. IActivityClientController 15 marca o término da origem. Somente a pausa confirmada troca tokens diretamente no compositor, sem novo lookup ou publicação. A retomada do destino dispara a destruição da origem. Sem pilha geral, troca de processo ou janela já aberta. Ver [G12.4ag e ah](vinculo-g12.md).

## G10.3x · Herança de QoS

20/12/2026 · macOS ARM64. linux/threads/clone.rs:33–49 copia Scheduling e cria a filha com std::thread::Builder. threads/mod.rs:165 aplica inherit antes do registro. scheduling.rs:127–141 passa pelo Mach para nice não zero. Essa política de herança não serviria como autorização individual de QoS. Não houve alteração na produção.

No laboratório, uma filha de controle antes da mudança e outra iniciada durante a solicitação USER_INITIATED ficaram ambas em DEFAULT (21). A segunda continuou em 21 após a restauração da criadora (21 → 25 → 21). Pthread descartável, sem attach ou convidado. Mesma política de disco, precedência, latência e prioridade relativa. Testemunha e nice do processo inalterados. Tanto pth_priority como pth_curpri ficaram em 31 nas amostras, inclusive na criadora. Sem conclusão quanto a prioridade efetiva sob disputa. Manter o limite do ADR 021. Uma eventual concessão teria de ser verificada na thread viva e separada do estado copiável de Scheduling, sem tornar o pedido de uma thread autorização para a filha.

Evidence-run · rustfmt 131602.cg2eYGhB, 708 testes passaram e 12 ignorados 131602.5XLBdTX1, amostra inicial 131630.fURk7jhD, Clippy com e sem keystore 131630.p5gimAUz e 131636.BDTkxhq0. Controle adicional com pth_curpri e comparação explícita das filhas 131752.JBeP7xXI no build 70. Todos zero.

## G10.3y · Efeito de clique do usuário da sessão

[Diagnóstico do Counter](janelas-g12.md) · áudio consultado por View.performClick antes de onClick, após o primeiro recibo. R1 View.java:8027,28588, ViewRootImpl.java:9153,9559–9570 e AudioManager.java:942–947,3969,4005–4028. Falta de objeto em ServiceManager.getService, sem chamada ao destino. A causa não foi uma recusa do método 182 pelo serviço.

IAudioService.aidl r1 linhas 212 e 547, posições 51 (oneway) e 182. AudioService.java:1010,3448–3456 e 6468–6500. Valor inicial falso para repetição de navegação. Sem setter no perfil. O pedido 51 é posterior, previsto por leitura do r1, não observado na execução que morreu. FX_KEY_CLICK 0, USER_CURRENT -2. A tabela System da instalação do Counter contém sound_effects_enabled=1. Separar a preferência do direito de reprodução. Sem dispositivo concedido pelos ADRs 037 e 071, registrar a ausência de saída para pedido válido habilitado. Não informar reprodução. Sem áudio físico nesta etapa. AET-153 mantém a responsabilidade pelo backend.

A oferta local usa o domínio Binder da sessão e não entra no cache COMMON de bind. Sem consulta de hardware, serviço de mídia, processo ou thread extra. A aquisição parte do consumidor. Verificar em D busca, 182, 51, incremento no drawable, retorno ao repouso, retirada e ausência de erros fatais. Manter o controle de usuário, UID, SID e recusa de outros códigos. Sem alterações nos regimes administrados.

## G10.3z · Estratégia de velocidade no primeiro toque

20/12 · Fossify, activity-a303ff842e41b12850dce0e7e7f710a8, PID 88273. regime.json QuickCore sem oferta input. preview.stdout registra apresentações 1, 4, 6, 8 e 9. activity-probe.stderr 493–498 às 16:52:34 registra falha no despacho para NestedScrollView.onInterceptTouchEvent → VelocityTracker.obtain → construtor linha 305. InputManagerGlobal.getInstance() nulo. A morte do compositor aparece depois, às 16:52:38.999. A sessão registra coleta. Não há chamada de estratégia bem-sucedida nem prova de destruição ordenada. A falha antecede a resolução da estratégia.

Android 15 r1 em frameworks/base, core/java/android/hardware/input/InputManagerGlobal.java 124–149 consulta input e guarda o retorno de IInputManager.aidl 52 (1, sem argumentos). services/core/java/com/android/server/input/InputManagerService.java 475 e 940 usa DeviceConfig input_native_boot/velocitytracker_strategy. core/java/android/view/VelocityTracker.java 301–316 escolhe a estratégia padrão com null ou vazio. Fontes locais em target/g10-src-ViSf7O. Leitura de contrato, sem incorporar implementação upstream.

A fachada da atividade resolve apenas essa chave na primeira chamada e nas seguintes a partir do mesmo snapshot imutável, com override, String16 ou null. Não concede LIST_config privado, dispositivos, alteração de estratégia, injeção, captura do ponteiro nem cria thread ou serviço extra. Autoridade verifica sessão, PID e UID. first_use distingue input de input_method. Em D registrar a transação 1, primeiro toque e rolagem, resposta da UI, callbacks, logs fatais e destruição nos três regimes. Não inferir incremento, reprodução ou equivalência a partir de um quadro.

Evidence-run 20/12, formatação, biblioteca release com keystore e Clippy all-targets com e sem keystore. Primeira passagem 170017.AamrL3G5, 170017.2I99mgd5 (729), 170048.ZDdrqh3Q, 170057.IcM4aAy0. Com controles de chave, override vazio, tabela ausente, argumentos, interface, objetos e códigos alheios 170122.OM2HsAwl, 170122.gxNL7ubM (731), 170153.SJBLDaO3, 170200.yvKXLrqJ. 17 ignorados. Controles de processo e revogação em [G11.3](hibrido-g11.md).

## G10.3aa · Teclado virtual e observador de dispositivos

20/12 · Sobre 5dec0c7f. M06 20261218-182609-143c972567/native-counter, activity-76bd65b4685d3be006a7bb1674119672. Counter, PID 95883, registrou input 1, 24, 3 e 2 nessa ordem. InputReader aponta Virtual, id -1. Isso não identifica o evento causal nem os bytes da resposta. InputManagerGlobal.java r1 194–242 e InputManagerService.java 950–1028. Registro síncrono 24 pelo PID autorizado com um único handle do broker, vigilância, morte ou liberação da sessão. Controles de nulo, objetos inválidos, recusa, duplicação, morte alheia e drenagem repetida. Sem notificação artificial. 3 e 2 dependem da representação real de InputDevice e KeyCharacterMap. Ainda recusados. Não há tecla global.

Laboratório counter-audit separado, compilação 171714.BLsgw7cA e versão 171749.GK5Jj8MU. Três testes do leitor 171839.nkjs3rcn. A coleta com python3 -B tasks/evidencias/169/capture_click.py --keyboard-reference requer Mac ocioso e sem uso simultâneo. A verificação de ociosidade anterior à coleta devolveu 3. Não houve lançamento. Formatação 172024.hybIXVa0, 736 aprovados e 17 ignorados em 172024.QRelFLbR, Clippy com e sem keystore 172104.q4ql5tpp e 172111.DpIoayW1.

G4 · A primeira geração 172150.YX7rEZ0Q expôs um erro nos IDs explícitos de IStorageManager. AIDL SDK 35.0.0, IExplicit local, primeira tentativa sem raiz de importação 172228.GJUYRPo1. Com -I 172237.9ZzXf38y confirma FIRST_CALL_TRANSACTION somado a 0, 29 e 34. Novo gerador 172320.TiA4yz3f devolveu 1, 30 e 35. 172320.t2ZjOsPy acrescentou 391 métodos de input, áudio e armazenamento, sem alterar as 1386 linhas anteriores. Três controles em 172415.Awz0gYnn. 017bf8d9 recusada por faltar binder-count-end em 172205.oDUecnaQ. Releitura de 4d0fad19 em 172332.iEWekEhC identifica getVolumeList duas vezes e mkdirs uma. Sem reescrever a evidência antiga.

## G10.3ab · Observadores de DeviceConfig

20/12 · Três execuções manuais do Fossify no build 74 em target/differential, após input 1 e audio 182/51. Em activity-9876ac69f4e310f7cf9ffa4478fa0714, PID 96940, a primeira NPE da main vem de IContentService ausente. AbsListView.java:916 registra content_capture via DeviceConfig.java:1514,1600, SettingsConfigDataStore.java:98, Settings.java:20585 e ContentResolver.java:2676,2728. Android 15 r1, IContentService.aidl:35,44 e ContentService.java:363–413. Operações 2 e 1 usam a identidade da sessão, o chamador de Settings, usuário 0, target SDK e a lista pública de LIST_config. Uri tipos 1 e 3 com String8 canônica. Só o primeiro registro adquire vigilância, liberada por remoção, morte ou término. O snapshot é imutável, sem escrita, sincronização ou callbacks simulados.

Em activity-24ffdcbaa26256d4797df01c597b5839, PID 96613, Dialog.show em ViewRootImpl.setView esbarra no tipo de janela de addToDisplay. Em activity-e71a9734fcfd1fb306022bf01c3c8176, PID 98504, activity-probe.stderr:503–533, onMenuItemClick chama startActivity após desenho e recebe SecurityException invalid Activity handoff. Não há prova do destino. A falha anterior de input_method 36 acompanha erros de transação e activity 258. Separar do encerramento da main e da prioridade -2 em queued-work-looper. Manter as três restrições até modelar cada operação.

Mac ARM64, release keystore. Primeira passagem 736 testes, depois 738 aprovados, 17 ignorados. Controles de identidade, URI, SDK, objetos, duplicata e limpeza. Rustfmt e Clippy nos dois perfis limpos. Logs locais run-20261220-172610.Wu4jGSUg, 172611.chqEhanQ, 172721.hGkGAxaw, 172739.2CLaYq7L, 172754.mxLK2MG2, 172754.mkx1aY0M, 172911.HQiSajnK, 172926.50rQAw8V. Menu, janelas e transição pendentes em D.

## G10.3ac · Consulta do rastreador de IME

20/12 · Fossify e71a9734, ocultação pelo menu. Em r1 IInputMethodManager.aidl:227 e r1-transactions.tsv definem a consulta síncrona 36. InputMethodManagerService.java:1270,6761 oferece um rastreador. IInputMethodManagerGlobalInvoker.java:691–702,721–728,823–841 também prevê ausência, cria seu próprio token vazio e dispensa a notificação. O perfil local sem IME selecionado declara essa ausência por Binder nulo sem offsets. Sem endpoint, fila, token do host ou trabalho prévio. Divergência deliberada de telemetria a comparar em D. Não explica nem corrige a transição posterior.

A sessão confere PID e UID, a fachada exige SID visual, descritor e consulta sem argumentos nem objetos. O escritor de Binder nulo também atende vínculo, lançamento e InputBindResult. Controles de estabilidade, resto, objetos, SID, perfil com IME e operação 35. Mac ARM64, release, 739 aprovados e 17 ignorados com keystore, Clippy nos dois perfis e rustfmt limpos. run-20261220-173204.945p9rRh, 173205.XIjBxbnS, 173233.SMpFQHVe e 173239.4iCtqYBG.

## G10.3ad · Identidade do dispositivo de entrada

20/12 · Depois de 1fb56680. InputManagerGlobal.java:194–242 consulta 3 e 2, InputManagerService.java:950–1001 enumera e devolve nulo para id alheio. EventHub.cpp:1542–1568,2670–2684 e o log de 76bd65b4 identificam o mesmo dispositivo Virtual, id -1, descriptor a718a782d34bc767f4689c232d64d527998ea7fd, KEYBOARD | DPAD. O emissor e o leitor locais usam uma constante. A geração 1 é da sessão imutável QuickCore. Nenhum acesso a teclados físicos, sem alteração de dispositivos ou injeção.

O gerador offline lê os dois arquivos fixados, ordena os códigos e preserva a precedência inversa dos comportamentos e o número derivado em KeyCharacterMap.cpp:1084–1146. Não exige o CAS em runtime. Apenas a consulta 2 autorizada de -1 serializa o mapa. Layout Android 15 r1 em android_view_KeyCharacterMap.cpp, KeyCharacterMap.cpp:702–746, android_view_InputDevice.cpp:39–115 e InputDevice.java:1604–1642. Controles para 107 teclas, Shift e Caps Lock, fallback de NUMPAD_0, terminador, metadados, id ausente, argumentos, SID e objetos. Sem validação funcional. Conferir mapa, classificação, geração, associação e cauda do Parcel com a coleta de G10.3aa. Registrar diferenças, sem descartar campos silenciosamente.

Mac ARM64, Python 3.11, release keystore. Logs run-20261220-173612.UPvb7M1D recusou o caractere de fechamento de chave. Corrigida a delimitação por linha em 173622.XFLXGdUQ. Geração com descriptor e conferência 173704.Xr8anuLz e 173704.5YTOJg17. Primeira passagem 739 aprovados, 17 ignorados, rustfmt e Clippy nos dois perfis (173704.0jHqljQG, 173705.ECBJw2Bi, 173732.OQT303yo, 173737.z1YUtC8D). Com os novos controles 741 aprovados, 17 ignorados, rustfmt, Clippy nos dois perfis e reprodução do gerador (173744.OQ5oRXub, 173744.SNvQBnq8, 173811.6nSIN571, 173816.es1dhNq0, 173820.Hcnh7HZg).

## G10.3ae · Tecla local e comparação do Parcel

20/12 · target/differential/suites/aet-169, Mac ARM64. Em 20261220-205532-keyboard-reference, 585fb1e2, build de laboratório 74, houve dois quadros e nenhum passo antes do limite da janela de 25 s. Vision carregava mesmo sem expect (run-20261220-175532.MsgwcWd8, saída 1). O instrumento adquire a fila de OCR apenas se houver expect. Nos demais roteiros o prazo começa com a primeira apresentação. A guarda de foco e a validação do drawable continuam obrigatórias. Compilação counter-audit separada 175638.EwlWlk8L e identificação 175703.Mr1EsJ3A.

Repetição seletiva 175710.0xZ0SqBB, 20261220-205710-keyboard-reference/keyboard-reference/activity-87e5ffe0b63fde06fed8d610efd874e9. SystemServer explícito, 0.9.3 build 76 instrumentado. Tecla A local no quadro 1 em 903 ms do roteiro e quatro passos em 2476 ms. Operações 1, 24, 3, 2 do Counter, PID 10321. Resposta 2 com 6744 bytes. Em 175757.mKKaagl5 foram comparadas as 107 teclas. Em 175817.jldVT93f a resposta original sem alteração foi extraída por keyboard_replies para target/audit-169/input-87e5ffe0.parcel. Executar AETHER_INPUT_REFERENCE=target/audit-169/input-87e5ffe0.parcel cargo test --release --features keystore --lib captured_virtual_keyboard -- --ignored. O controle exige o digest integral e exatamente uma diferença, offset 6552, geração 1 na primeira geração imutável local e 3 no InputReader r1. Registro da divergência, sem mudar o contador nem presumir equivalência funcional.

**Lote reprovado, saída 1, ADR 084.** PID 10281, managed.stderr:806,4615,6449,7162,7393,8938,8960. Sete exceções não capturadas de wakeup, captura externa, SoundPool, UEventObserver, dados móveis e duas de Icing. Observação 175757.Dq4FWoHA preserva BOOT FAILURE nas linhas 7047 e 7073, Network Stack e Tethering. Há uma oferta do próprio PID para altitude e outra para hardware_properties. As três falhas anteriores de G11.5–7 não reapareceram. Não há aceite de inicialização.

175818.WW9ccgPf rustfmt, 175818.c9sMwA15 744 aprovados e 18 ignorados, 175845.HZVBSNL9 comparação offline isolada aprovada, 175845.NyHGfC2f e 175851.56p6MEcN Clippy nos dois perfis limpos.

## G10.3af · Consultas repetidas ao display

20/12 · 683ed266, PID 20800, 13 avisos cache_key.display_info, sete has_system_feature e seis package_info. Fossify gerenciado 220708 também apresenta os avisos. A avaliação libsepol 191755.zqp0Luor permite open/read/map/getattr no contexto binder_cache_system_server_prop e recusa escrita e property_service set do aplicativo. Isso não prova que a chave existe. A leitura r1 de PropertyInvalidatedCache.java 676–694 e 913 explica a recomputação sem geração. Não criar uma geração sintética nem projetar o escritor para o app.

192006.5fHF16Wv · Em cada captura G5 e G9, seis argumentos distintos em package 104. Em display 1, 13 chamadas para o display padrão com variação do primeiro campo de política e uma resposta de 476 bytes idêntica, sem objetos. DisplayManager mantém a configuração lógica imutável na sessão. O resize em surface_flinger/presentation.rs 548 altera a extensão apresentada. Materializar somente a primeira resposta válida e liberar junto dos callbacks. Toda solicitação continua validando interface, objetos, argumentos e fim. Cada Parcel de saída mantém sua própria cópia. Sem alteração de permissões ou promessa de ganho.

Mac ARM64 192029.qonqerCH rustfmt, pmY2iUED 4/4 incluindo as 17 transações da captura e geometria alternativa, Clippy 192054.9R7rj9Am e 192059.f39XYqRw. Em D conferir contagem, apresentação, resize, tempo e memória. Se o display lógico passar a mudar, invalidar na mudança ou remover a retenção.

## G10.3ag · Prioridade da própria HandlerThread

20/12 · 220708, activity-probe.stderr 417–419. O r1 cria a thread em QueuedWork.java 107–108. HandlerThread.java 74–86 publica o Looper antes de android_util_Process.cpp 555, que encaminha a solicitação ao escalonador. No Aether threads/scheduling.rs 170–191 aceita no app só a própria prioridade padrão inalterada. Preservados ADR 021 e o controle EACCES de scheduler_probe.c 55.

[Coletor](priority_reference.py) e [reprodução](../../../tests/differential/README.md#referência-de-prioridade-por-thread-aet-169-g103ag). JDK 25, build-tools 36.1.0, API 35 e referência de 16 KiB. APK próprio sem permissões, alinhado antes da assinatura temporária, SHA-256 272ed27e4c026f8b61463148505dcac301a4904a35f00583ea9fd4360f887368. O nome de teste não é queued-work-looper. Não usar nome como concessão.

192557.JQRIF33R e 192614.QlYTB0bd iniciaram e conferiram a referência. 192640.oUhS842q expôs grupo ausente na rotação. 192653.inBgWEBz falhou antes da instalação, AVD já encerrado. Registrar os novos IDs canônicos de aet-169 nos dez lotes globais. Storage 3/3 192717.9gO5MzFU, controles do leitor 192735.4wbCrtjt e 192818.WD6LBc3K 3/3. Coleta única com AVD na mesma sessão de comando 192709.oz1heFv0, 192726.ILXNT4wD hashes, 192749.U18xzBLD, 192755.4o6FsAaL retirada. Confirmação offline com critérios de instalação, prioridade inicial e remoção 192818.1Of6XW8E.

20261220-222749-267343f7d7, priority/probe.stdout, UID 10207, PID 3291. Criadora 3307 nice −8 antes e depois, HandlerThread 3308 0 → −2 → 0, filha Java 3309 em 0. CPU e cpuset foreground nas seis amostras. Não extrapolar para clone nativo nem confundir instrumentação com estado visual. Somente referência Android aprovada. A política de produção não mudou.

## G10.3ah · Herança Java e prioridade da thread

20/12 · AOSP android-15.0.0_r1. libcore Thread.java 560 copia a prioridade Java da criadora. Thread.setPriority 1338–1346 grava o campo e aciona o nativo se viva. ART thread.cc 645–646 e 4834–4837 chama PaletteSchedSetPriority antes de entrar em run. [palette_android.cc](https://android.googlesource.com/platform/system/libartpalette/+/android-15.0.0_r1/palette_android.cc) 52–54 e 68–78 associa 5 a nice 0 e 6 a −2. Process.setThreadPriority pelo JNI não muda aquele campo. Não inferir comportamento de clone bruto pela filha Java.

Android API 35 de 16 KiB, mesma ferramenta da G10.3ag, nova fixture 0453ee2fb2b8638698804eac0e72efb295bdf35bd6e2d79c394b910ba9edf4b4. 192959.9mPRWfcD leitor, 192959.PcpGZBDF início, 193016.JdQuo3Fr hashes, 193038.DI8LQh5O coleta, 193045.0RgVqjqz retirada. Lote 20261220-223038-5c7b969d2b UID 10207, PID 3236. Em pares (Java, nice), criadora 3248 (5, −8) antes e depois. HandlerThread 3249 (5, 0) → (5, −2) com filha 3250 (5, 0) → (5, 0) → (6, −2) com filha 3251 (6, −2) → (5, 0). Confirmado offline após fixar o controle das filhas em 193103.WBlAt6Zo e LHh6MyPf. A prova anterior não distinguia estes casos.

Mac ARM64. Rustfmt 193030.aLHKQ75O. Seis casos 193030.LWp3PDWe. A filha nova da pthread em USER_INITIATED conservou 21 e só mudou sob pedido próprio 21 → 25 → 21, com o pai restaurado e invariável. Prioridades observadas (31,31) em todas as etapas. Não prova equivalência de escalonamento efetivo. 193103.YjInC4ef controle negativo do app e Clippy 193103.iFbPPpWw e 193109.LEOw4LcV. Preservar ADR 021. Uma concessão futura terá de autorizar cada thread, incluindo a chamada de ART independente.

## G10.2a · Despacho de áudio durante interação

20/12 · 195645.3n15nb0O com donos_g11.observed, visual_metrics e batch.fatal, nas 9 sessões de 20261219-084249-baseline-b55 e 6 de 20261219-220302-calculator-snapshot. Entre os 12 nomes, nenhum primeiro despacho pelo app nas seis aberturas sem toque do Counter. Nas três sequências de clique do Counter e em quatro sessões interativas da calculadora o PID do app despachou audio 182 e em seguida 51 ao PID gerenciado. Inclui tentativas que falharam. Exemplo c3c3fa0d, PID 19916, 8917387 e 8917732 µs na escala do broker. AIDL r1 liga 182 à consulta de repetição de navegação e 51 ao efeito de som oneway. São primeiros despachos. Sem contagem total, confirmação de argumentos, resposta ou reprodução sonora nessas linhas. Não iniciar AudioFlinger ou MediaPlayer com base nelas.

Correção de leitura histórica da AET-170 em 195903.rdXzjAoM. Os roteiros de 10 e 9 passos atingiram os respectivos digests mas há oito ocorrências fatais por sessão pelos critérios atuais. Em c3c3fa0d, activity-probe.stderr 417 e managed.stderr 790, 4609, 6447, 7161, 7389, 8972 e 9108. A falta de permissão de escalonamento no queued-work-looper permanece visível. A observação de interface não aprova o processo.

Com tela desbloqueada e host ocioso, via evidence-run python3 -B tasks/evidencias/169/capture_g10.py "$PWD/target/audit-169/release/aether" auto capture android.media.IAudioService:182,51 0 após compilar counter-audit. Usar auto ou caminho canônico datado de aet-169. A opção discover continua disponível. O coletor exige o roteiro de escala 1,0, regime explícito, fim da contagem, direção, ID e conteúdo de chamadas de áudio. O executor recolhe apenas a sessão anunciada, preservando as demais. Manter a coleta de áudio separada dos demais serviços e sujeita ao ADR 084. Mac ARM64 em ~/.local/share/aether-context-tools/logs/run-20261220-195848.SweRnghd, 10/10 testes sintéticos de captura. 195849.n8q5YZa7, roteiro de c3c3fa0d reconhecido, ca75036d e 58508144 recusados. Sem nova captura interativa.

## G10.2b · Integridade da contagem

20/12 · transaction_count.rs:94–122 emite uma linha por chave e fim único. O leitor agora rejeita duplicação, corte, linhas inválidas ou totais nulos, sem produzir média na falha. Mac ARM64, Python 3, logs run-20261220-200841.8OfKod8t e QXyUNHwL (3 testes do leitor e 10 de captura). 200841.UCZbbMKJ incluiu por engano três sessões sem fim junto à descoberta e saiu 1 com stdout vazio. G5 e G9 idênticos (200841.3n44jXKB e ygmwnY8G). Em 215927/discover-00 o TSV 200851.JsAwbsJv divergiu na comparação 200859.eDAhBg2M porque r1-transactions passou a nomear operações de IStorageManager. Com a tabela da revisão original 3adf44ee, 200912.kqESUb84 reproduziu os bytes exatos de G10. Sem alterar arquivos históricos ou aprovar as sessões.

## G10.2c · Interesse por consumidor

20/12 · IServiceManager.aidl local (aet-029, linhas 64–78), códigos 1 e 2. FirstUse restringe os nomes das doze fachadas a constantes, sem publicar, reter objetos ou exigir consulta anterior ao despacho. service_inventory distingue PID, papel, nome e código. Mac ARM64, run-20261220-201044.CH1rxJCW e 0U357XPQ (5 inventário e 6 ofertas), X2yOTjKX (2 Rust), 201140.nwZR2Zc0 e 201151.FTVYWTqr (Clippy keystore e padrão). 201053.06c6YfLQ falhou porque QuickCore só registrava a coleta em activation.jsonl. 201109.jZqIwdkj usou o PID de attach 25 para inspeção. Counter 683ed266, PID 20800, checkService audio seguido de 182 e 51 no dono 20784. Calculator 4d0fad19 sem ambos e c3c3fa0d com 182 e 51 sem consulta registrada. Instrumentação antiga não exclui consulta e despacho não comprova reprodução. Sem boot ou aceite.

## G10.3ai · Pthread criada sem vínculo com o ART

20/12 · Android 15 r1, Bionic [pthread_attr.cpp](https://android.googlesource.com/platform/bionic/+/android-15.0.0_r1/libc/bionic/pthread_attr.cpp) 50–51 e 76–83 e [pthread_create.cpp](https://android.googlesource.com/platform/bionic/+/android-15.0.0_r1/libc/bionic/pthread_create.cpp) 164–195, clone e atributos padrão. A fixture própria compila JNI ARM64 com NDK r28c, Android 35 e alinhamento 16 KiB. APK alinhado SHA-256 1adebbc361bdf83f8d47b2abb7e7bfbe53f8b74c09189f80f8ef22f73bee32da. Sem root ou permissões adicionais.

Registros locais run-20261220-201617.5PR2Qz12 (4 controles). Após 201535.38OZAJtn e 201620.Dg7lZTIm o AVD desapareceu antes da instalação (201710.v90N7aqv, falha). No mesmo supervisor, 201729.oJwhlLf8, 201813.DYTVknYX, 201905.TDrRAVAS e 201923.6aNVin1L iniciaram, conferiram hashes, coletaram e encerraram com sucesso. Lote 20261220-231906-e74d06c0e5, UID 10207 PID 3462. HandlerThread 3475. Após Process.setThreadPriority, pthread 3476 em −2 e Java 3477 em 0. Após Thread.setPriority(6), pthread 3478 e Java 3479 em −2. Após restauração, pthread 3480 em 0. Classe 0 nas três. Criadora 3474 em −8 antes e depois. Remoção confirmada.

No Darwin a solicitação da criadora não elevou a filha em G10.3ah. Não copiar uma concessão via Scheduling ao clonar. Qualquer implementação terá de resolver a autorização da nova thread antes de executar nela e permitir a posterior decisão do ART. ADR 021 preservado. Só coleta de referência.

## G10.2d · Contrato de áudio dos toques

20/12 · run-20261220-213000.nLKS6Ohw, lote 003000-b195eeb885, 82a10749, referência SystemServer explícita, counter-audit 86 instrumentado. Calculator mostrou 7+8 e digest do resultado 15. Uma consulta síncrona 182 de 72 bytes com resposta falsa, quatro pedidos 51 de 80 bytes oneway, efeito 0 e usuário −2. 213102.KyOB6iQg conferiu contadores e formas. Exit 1 na coleta por ADR 084, prioridade em queued-work-looper e AS.SfxWorker sem libsoundpool.so em managed.stderr:6577. Não comprova áudio audível. G11.13 avançou até namespace_mapper em 9448–9451.

213343.K2rmvi8M reproduziu os pedidos originais na fachada, comparou a resposta inteira e a ausência de chamadas de volta. AETHER_AUDIO_REFERENCE aponta ao captures.txt do lote fixado. 213418.jkrmJbwY controles do coletor. G6.7aa também precisava compilar sem keystore, 213258.Z9fBH8cT falhou por depender do módulo settings. O inventário revisto passou ao proprietário de pacotes. 213337.vZY6Odml formatação e 213337.0i0sz5Ao Clippy sem keystore passaram. Sem ampliar a oferta estática ou aceitar novos serviços.

## G10.3aj · Resposta tátil de tecla virtual

20/12 · Calculator 1.4.0, macOS ARM64. 82a10749 registrou IVibratorManagerService 9 quatro vezes. Na visita c2aa0b13, activity-probe.stderr 494, 501 e 513 sem oferta. Coleta específica 214525.1USwCmsp, SystemServer de referência, counter-audit 86, 004526-76a428c565. PID 68170 → 68147. Quatro pedidos oneway de 208 bytes, UID 10009, dispositivo 0, pacote próprio, VIRTUAL_KEY 1, always 1, razão View#performHapticFeedback, fromIme 0. Sem objetos. managed.stderr 6537 não encontrou vibrador. Exit 1 devido às exceções de prioridade e libsoundpool, não usar como aprovação. Android 15 r1 IVibratorManagerService.aidl:43, SystemVibratorManager.java:150–160, HapticFeedbackConstants.java:43, VibratorManagerService.java:417–461.

Oferta local vibrator_manager distinta de vibrator, fora do mapa comum. A autoridade exige sessão ativa, UID, SID e PID zerado do oneway. A fachada confere a atribuição contra o vínculo, sem reter a razão. No perfil sem atuador não há efeito físico, objeto, callback, resposta síncrona, thread, permissão ou HAL. Consultas de hardware e outros efeitos continuam sem suporte. Rever antes de expor um atuador. FirstUse distingue consulta de despacho.

Rustfmt 214705.0BXpMqPw, release keystore --lib 214705.hjbKxz9B (788 passaram, 23 ignorados). Reprodução separada 214742.JCOFV6wt, AETHER_HAPTIC_REFERENCE no captures.txt fixado, teste captured_virtual_key_feedback -- --ignored. Clippy release --all-targets -D warnings com e sem keystore 214742.crUBU8yo e 214753.nBpnkeC7. Integração e comparação pendentes.

## G7.5a · Descoberta por consumidor de AppOps

20/12 · [Permissões G7](permissoes-g7.md). Dez sessões QuickCore com 20 consultas sem Binder; seis SystemServer com oferta. Nenhum despacho do Counter ou da Calculator para IAppOpsService nas dezesseis sessões selecionadas pelo contador completo. FirstUse agora reconhece appops, sem oferta nem concessão. 220646.rDuD6GmB, 220851.rMYyacXA; lote local 221533.ukc8EPIx com 795 aprovados, 25 ignorados e Clippy 221645.d36MBfuD e 221656.6BtQlAHE. G7.5 permanece aberta para o primeiro consumidor efetivo.

## G10.2e–f · Consumidores da SettingsActivity

20/12 · [Clipboard G10](clipboard-g10.md). Execução manual 853ac69473837d785663d86f3af6338d, PID 88469, activity-probe.stderr:578–607. O clique em Settings passou a transferência e J0.i lançou NullPointerException por ClipboardManager ausente ao anexar a vista Compose. authority.stderr observou accessibility 6 e atividade 258, além da consulta sem clipboard. AIDL IAccessibilityManager r1:62, AccessibilityManagerService.java:1339–1374 itera exclusivamente serviços vinculados do usuário resolvido. O perfil sem acessibilidade configurada retorna lista vazia, com presença da fachada condicionada ao mesmo perfil; recusa outro usuário, offsets ou dados extras. O aviso de frozenBinderTransactionDetected, IActivityManager.aidl 975, segue separado dessa causa (não há congelamento admitido a implementar).

G10.2f, r1 IClipboard 4 e 5, [evidência](clipboard-g10.md), consumidor do construtor e caminhos estáticos de consulta. O dono conhece o pacote por referência do vínculo e confere usuário 0, dispositivo padrão, pacote, atribuição nula e SID da sessão. Resposta nula de leitura no perfil que começa e permanece vazio. Nenhum acesso ao pasteboard do host, conteúdo retido, listener ou escrita simulada. Outros métodos continuam recusados até operação observada.

Rustfmt 222514.va664j3o. No lote 223045.P5xTmqDZ, 803 passaram e o teste de perfil esperava nove fachadas, agora são dez. Atualizado também o oráculo positivo dos perfis com proxy e acessibilidade personalizada, preservada sua recusa. 223147.pLJJxytD e 223147.wcR58aro (804 passaram, 25 ignorados), controles de acesso alheio e leitura vazia, Clippy 223224.OgZX2AXA e 223238.BmMEHjFv. A captura diferencial do pedido completo fica para a coleta autorizada da interface gráfica. Fonte e testes locais não comprovam volta da Settings.

## G10.2g · Observer de duração de animação

20/12 · Build 90, sessão 3af752f4d7c62742043b76b896eadc91, PID 95099. SettingsActivity ultrapassou ClipboardManager, mas activity-probe.stderr:573–599 mostrou SecurityException observer outside session em IContentService.registerContentObserver e J0.l1. A execução posterior sem evidência foi relatada pelo mantenedor como funcionando. O dexdump autenticado 222719.FkKywnBW linhas 249877–249887 e 248797–248806 liga Settings.Global.getUriFor("animator_duration_scale") ao getFloat com padrão 1.0. JADX 223640.CXWHjlzS mostrou registro sem descendentes e unregister no encerramento. R1 Settings.java 16213–16221 é @Readable; Uri.java 1224–1226 escreve TYPE_ID e string8; ContentService.java 363–405 aplica acesso e usuário.

Permitir apenas a URI exata do global animator_duration_scale sem descendentes, usuário 0, targetSdk e SID do vínculo, Binder observer válido e dono de Settings confirmar cobertura e legibilidade. Reusar watch/forget já existentes, tabela de sessão imutável, sem callbacks de mutação, acesso a outras URIs ou escrita. No perfil fresco modelar a ausência explícita para que getFloat do convidado use 1.0, assim como o dono da janela. Valores persistidos continuam vindos da tabela.

223947.SKL2Vuhu rustfmt; 224214.CSUsuwQ7 lote inicial aprovado (807/25); 224557.fpYbiFuM aprovou 809/25 com recortes agrupados, incluindo only_the_modeled_animation_scale_can_be_observed_in_global_settings e fresh_user_binds_defaults_and_refuses_unknown_global_values. Clippy 224629.gXeMgWLM e 224635.7lxDdpUm. Prova dirigida 224112.VC1GsSx1 (About) saiu 3 por ocupação da sessão gráfica, sem execução. Aceite integrado permanece D.

## Verificação da descoberta com roteiro (21/12/2026)

Releitura offline, sem sessão nova. Lote `20261221-003000-b195eeb885`, sessão 82a10749, SystemServer explícito, `binder_count.py` com `r1-transactions.tsv`. Saída 0 e tabela idêntica, byte a byte, à do lote. Cópia versionada: [binder-count-script-g10.tsv](binder-count-script-g10.tsv).

| Fachada do G10.2 | Chamadas da calculadora com toques |
| --- | --- |
| `audio` | 182 `areNavigationRepeatSoundEffectsEnabled` 1 vez, síncrona; 51 `playSoundEffect` 4 vezes, oneway |
| `clipboard`, `font`, `location`, `notification`, `power`, `dropbox`, `serial`, `uimode`, `search`, `slice`, `usagestats` | nenhuma |

Em relação à abertura sem toque de 19/12 ([contagem](binder-count-discover-g10.tsv)), aparecem também `IInputManager` 1, tratado no G10.3z, e `IVibratorManagerService` 9, quatro vezes, tratado no G10.3aj. Nenhuma operação aparece só na abertura.

O lote está reprovado por exceções não capturadas (ADR 084). Serve para descobrir chamadas. Não aprova o caso nem demonstra som. É um único app e uma única sessão: a ausência das 11 fachadas não vale para outros apps, e a SettingsActivity da própria calculadora já consulta `clipboard` (G10.2f).

### Releitura fatal das sessões de 19/12

Os registros de 19/12 diziam "sem logs fatais" com base em uma busca que não incluía exceções não capturadas. Apliquei os padrões de `batch.FATAL` às 17 sessões dos lotes citados.

| Lote | Sessões | Exceções não capturadas por sessão | Abort do apexd |
| --- | --- | --- | --- |
| `20261219-160644-capture-g9` (Counter) | 1 | 7 | 0 |
| `20261219-215927-discover-g10` | calculadora 1, Counter 1 | 8 e 7 | 0 |
| `20261219-220302-calculator-snapshot` | 6 | 8 | 3 |
| `20261219-220756-calculator-controls` | 3 | 8 | 2 |
| `20261219-225815-broker-reap` | 4 | 8 | 0 |
| `20261219-231045-apex-compatconfig` | 1 | 8 | 0 |
| `20261219-231814-art-specialization` | 1 | 8 | 0 |

Sete vêm do system_server, com as mesmas threads em todas: `BatteryStats_wakeupReason`, `Thread-4`, `AS.SfxWorker`, `UEventObserver`, `MobileDataStatsHandler` e duas do `pool-28`. A oitava é do processo da calculadora, `queued-work-looper`, por `SecurityException` ao definir a prioridade. Nenhuma dessas sessões conta como aprovada. Permanecem as medidas de geometria, digests, contagem Binder e parcels, e o resultado do abort do apexd da AET-149 (0 de 4 com a correção).
