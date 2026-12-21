# AET-140 — Extrair serviços e subgates do SystemServer

**Marco de aceite** · [M08](../docs/roadmap/roadmap.md#provas-incrementais)

**Em andamento** · M08 · Composição QGK · depende de AET-133.

## Implementação

Cruzar 146 componentes e 223 relações com despachos, callbacks, LocalServices, JNI e efeitos persistentes. Classificar por operação e dono. Remover inicializadores sem consumidor comprovado. Extrair os contratos mínimos de AMS e ATMS com ativação Binder autorizada sem processo global obrigatório.

## Matriz e aceite

Comparar rota upstream e candidata com dependência retirada, morte, cancelamento e duas sessões. Provar prontidão sem SystemServer original na rota migrada, zero autoridade dupla e liberação após o último consumidor. Medir CPU exclusiva, esperas e processos antes do spawn.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 3/8 concluídas.

- [x] S1. Perfil de texto, áudio e conectividade, ativação e demanda do Counter.
- [x] S2. Trabalho disparado pelo modelo de dispositivo e origem das tentativas.
- [x] S3. Instalação visual e áudio lógico (resultado parcial de 17/12).
- [ ] S4. Cruzar 146 componentes e 223 relações com despachos, callbacks, LocalServices, JNI e efeitos persistentes. Coordenado agora pela [AET-169](169-quickcore-autoridade.md) A2/A4.
- [ ] S5. Remover inicializadores sem consumidor comprovado.
- [ ] S6. Extrair os contratos mínimos de AMS e ATMS sem processo global obrigatório.
- [ ] S7. Matriz: dependência retirada, morte, cancelamento e duas sessões.
- [ ] S8. Aceite: prontidão sem o SystemServer original na rota migrada, zero autoridade dupla, liberação após o último consumidor.

## Perfil de texto por consumidor em 16/12/2026

Android 15 r1, SystemServer.java, startOtherServices, linhas 1456 e 2023. A propriedade upstream config.disable_systemtextclassifier usa o contexto config_prop do produto. O domínio exige um único consumidor visual revisado e display autorizado. A decisão é local à geração, antes de publicar propriedades. Somente Hello e Counter assinados usam este recorte, por inspeção das Activities sem edição ou seleção. Preservar Input e Layout. Reavaliar em qualquer alteração das fixtures. A reversão remove a escolha de produto na nova sessão.

[Marcos e registros de oferta](evidencias/140/pre-spawn.jsonl) em ms desde session.prepare. Cinco controles instrumentados com uma inicialização, uma oferta e seis callbacks de fase. O [candidato instrumentado](evidencias/140/counter-f189.json) e a execução pública da68e588 registraram zero nos três indicadores. Foram preservados package, activity e o despacho por shell. Os dois testes Rust de seleção e a prova de 0 → 1 → 2 passaram. O custo inclusivo inicial de 4 ms em 01a6 não explica as diferenças de segundos entre execuções. O recorte não dispensa o SystemServer.

## Áudio e conectividade no Counter público

[Primeiro despacho por código](evidencias/144/consumers.log), sessão 2d86c3908b. Os 22 códigos de política e oito de flinger partiram de system_server. A primeira chamada 51 chegou 987,374 ms depois da oferta. Em src/subsystems/android/audio/mod.rs:17–20 os códigos 51, 52, 53 e 80 correspondem ao registro do cliente, callbacks de porta, callbacks de volume e lista de estratégias. [SystemServer:2262](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#2262) inicia AudioService.Lifecycle. O [trecho StartAudioService](evidencias/144/audio.log) foi de 49 ms inclusivos no managed.stderr:6531–6611. O framework também reportou setParameters -19. A [AET-056](056-audio-dispositivos.md) distingue construção de política e saída física.

Desacoplar a publicação lógica da instalação de observadores, topologia, volume e uso de dispositivo por aplicativo. Garantir estado inicial legítimo antes do primeiro callback, morte do listener, cancelamento concorrente, revogação de captura e última saída. Não remover a oferta porque o APK não reproduz áudio. Não interpretar -19 como sucesso. Comparar perfis sem hardware e com uso real autorizado. O cliente do Counter também aparece em connectivity 32. Investigar o motivo da chamada com a revisão AIDL correspondente antes de remover descoberta, sem autorizar tráfego.

## Ativação e demanda do Counter instalado em 2d86c3908b

[Perfil público](evidencias/125/counter-2d86c3908b.jsonl) · [Inventário](evidencias/125/inventory-2d86c3908b.jsonl) · [146 componentes](evidencias/125/activation-2d86c3908b.tsv) · [37 chaves de despacho do APK](evidencias/125/dispatch-2d86c3908b.tsv).

De session.prepare até activity.spawn foram 6.574,557 ms. Da solicitação até Metal foram 8.628,120 ms. StartServices cobre 3.172 ms inclusivos e contém os 839 ms de StartPackageManagerService. A diferença entre esses intervalos não mede o ganho de remover SystemServer.

| Alcance em closure.tsv | Componentes | Starting | Com callbacks | Boot | Usuário | Callbacks registrados antes de Start proc |
|---|---:|---:|---:|---:|---:|---:|
| Alguma das cinco operações | 24 | 11 | 13 | 85 | 51 | 123 |
| Fora da projeção | 122 | 114 | 119 | 744 | 476 | 1.101 |

A fonte indica o ponto de composição candidato no Android 15 r1, inclusive caminhos condicionais. SystemService é classe base. O cruzamento usa o nome externo antes de `$` sem colisões nesta sessão, as contagens de vizinhos de [services-r1](evidencias/125/services-r1.jsonl) e os rótulos de [closure](evidencias/125/closure.tsv). As somas de entradas e saídas conferem com as 223 relações. Cada linha de starts indica o número em managed.stderr. Contar em callbacks cada término por classe, separando OnBootPhase de ssm.on*. Comparar a linha de término com a linha 12973 de ActivityManager, PID 96577, anúncio do processo 96597. Os 132 registros posteriores são onCompletedEventUser de desbloqueio. A ordem no log não mede bloqueio, CPU nem instante exato do spawn supervisionado. Há callbacks vazios e trabalho concorrente.

SystemServer.java cria diretamente PM em 1248, entrada em 1609 e WMS em 1625. CameraServiceProxy e TextClassificationManagerService têm guardas de produto. Dos sete com callbacks sem Starting, DomainVerification, Overlay, Resources, SensorPrivacy e Font entram como instâncias. PackageInstaller e Staging entram por [composição interna do PM](141-reuso.md#instalador-em-reabertura). Uma política baseada só em Starting perderia esses efeitos.

### Contratos observados fora da projeção

As 37 chaves são primeiros despachos por oferta, remetente e código para 13 nomes. Não cobrem todas as chamadas, respostas ou objetos retornados. Reproduzir com service_inventory.py conforme [procedimento](evidencias/125/README.md), filtrar first.app e cruzar code com os valores estáticos TRANSACTION_* de cada Stub em dexdump 36.1.0 dos dois JARs fixados no TSV. Para as oito chaves nativas conferir display/surface_flinger.rs:28–41 e graphics_allocator.rs:149–198, incluindo consulta de interface e versão. Os tempos em µs seguem o relógio do domínio Binder. since_offer_us inclui o tempo em que o APK ainda não existia.

| Serviço e origem plausível no framework | Recorte por consumidor e prova necessária |
|---|---|
| network_management 31, StrictMode.java:2106–2125 | Configura política de tráfego em claro do próprio UID. Preservar rejeição, auditoria, isolamento e alteração de política. SystemServer:2006 cria esse serviço fora das 146 entradas. Não excluir a proteção ao reduzir conectividade |
| connectivity 32, ActivityThread.java:7384–7399 e ConnectivityManager.java:3733–3752 | Configuração inicial do proxy. Conferir rede vinculada, proxy ausente, troca e restrição por ambiente. A tolerância do framework à ausência em pré-boot não autoriza ignorar configuração existente |
| voiceinteraction 51, Activity.java:1771–1786, 2065, 2213, 2616, 2849 | Notificação de evento com token. Separar observação de Activity de ativação de sessão de voz. Comparar sequência, listener tardio, morte e ausência de assistente. Não adquirir microfone |
| accessibility 3, 19, 25, 26 | Registro de cliente, timeout recomendado, espessura e cor do foco. Preservar configuração inicial, atualizações, contraste e morte do cliente. Não deduzir ausência de demanda de uma tela simples |

As pilhas individuais não foram coletadas. Validar as origens por amostragem e respostas antes de substituir os provedores. O conjunto mínimo precisa combinar Binder, chamadas locais, JNI e efeitos obrigatórios. Não usar os 24 componentes como lista de admissão ou os 1.101 callbacks como economia garantida.

## Trabalho disparado pelo modelo de dispositivo

[Quatro sessões públicas do Counter](evidencias/140/device.jsonl), mesmas gerações da [análise do shell](135-cliente.md#o-que-o-cliente-realmente-espera). Em managed.stderr dividir pela linha de Start proc do pacote, contar Failure starting process e Force stopping service separadamente. Para cada No home screen found seguir a pilha do mesmo TID, preservando o último chamador reconhecido. Os tempos de Timing são inclusivos. As tentativas recusadas não são novos workers.

- Antes do anúncio do processo houve dez falhas de início por abertura. No total 23 de com.android.permissioncontroller, oito de android.ext.services, cinco de com.android.packageinstaller e quatro de com.android.shell. O pacote Android shell pedido ao Zygote é distinto do cliente supervisionado sob UID 2000. zygote.rs:179–215 só encaminha identidades e argumentos permitidos. Manter a recusa. Investigar a solicitação original de cada binding e broadcast. Os serviços retirados incluem PermissionController, RoleController, CacheQuota, ExplicitHealthCheck e o assistente de notificações. A lista de retiradas não identifica sozinha o primeiro solicitante.
- Das 41 buscas de HOME anteriores a Start proc, 29 passam por forceStopPackage, oito por systemReady e quatro por startHomeOnEmptyDisplays. Após o anúncio há mais 16 via resumeFocusedTasksTopActivities. AMS:4498 retoma tarefas depois de force-stop se booted. AMS:9189 e 9221 pedem HOME e retomada. ActivityTaskSupervisor:489,1062,1067,2714 agenda START_HOME_MSG. Não atribuir o motivo da mensagem só pela pilha do handler. RootWindowContainer:1444–1462 resolve HOME antes de canStartHomeOnDisplayArea e shouldDelayHomeLaunch. Bloquear só nessas duas verificações mantém o trabalho. startHomeOnAllDisplays levou 25–26 ms inclusivos por abertura. Não multiplicar essa duração por todas as buscas.
- Três buscas sem sucesso por storaged antes e cinco depois em cada sessão. StorageManagerService:2025–2054 agenda nova tentativa em BackgroundThread a cada segundo e chama onDaemonConnected quando o daemon aparece. O estado mDaemonConnected também participa da proteção de reset em 1078–1081. Separar a disponibilidade de vold da telemetria de armazenamento. Verificar chamadas de entrada e saída por usuário e reconexão sem repetir reset. Nunca fornecer um daemon fictício.

Para AET-119/134/140, verificar política explícita de display hospedado antes de resolver HOME nas três rotas, inclusive ao pausar a última Activity. Preservar resolução explícita de MAIN/LAUNCHER do APK. Manter o controle de dispositivo e a alternância entre tarefas existentes. Exigir zero tentativa automática de HOME no perfil migrado e zero tentativas dos serviços dispensados, contabilizadas no solicitante. Testar consumidor real de permissão e papel, serviço ausente, revogação, queda de vold e retirada durante attach. Não silenciar o erro nem aprovar por ausência de texto no log.

### Origem das tentativas

Android 15 r1, StorageStatsService.java (services/usage) 644–728 condiciona o cálculo a ENABLE_CACHE_QUOTA_CALCULATION e dispara o recálculo sem estado prévio. CacheQuotaStrategy 106–118 solicita o bind. No managed.stderr público 2d86c3908b, 11487 registra o serviço de quota interrompido. ExplicitHealthCheckController 137–178 reconcilia registros mesmo com lista vazia (10743–10744 e 11601–11603). RoleService 298–353 aguarda concessão por até 30 s, mas a falha observada ocorreu em cerca de 8 ms. 369–383 escolhe controlador local ou remoto por versão e flag. PermissionPolicyService 561–655 solicita atualização assíncrona das permissões sensíveis, cancelada para UID -1 em 9184. Não atribuir cada tentativa de processo a um broadcast sem ID causal. Não persistir hash de concessão falha, desativar watchdog ou modificar política global de quota.

## Instalação visual e áudio lógico

No instalador de 2f49410cd9, StartAudioService levou 11.102 ms. O log managed.stderr registra espera por media.audio_policy e duas buscas de media.metrics de cinco segundos cada após falha de leitura da propriedade. O produto público já desativa a coleta opcional na abertura. A instalação ficava fora dessa escolha por não ter canal de Activity.

Matriz de validação antes da bateria

- Isolar a seleção por perfil, digest, modo, reabertura e presença de canal. Preservar o laboratório, a instalação headless e a rota de abertura como controles.
- Conceder somente a área privada de propriedade necessária, validar política de leitura e exigir armazenamento privado e supervisão. Não abrir Activity nem antecipar reprodução física.
- Exigir registro de política lógica, início real de AudioService, ausência das buscas e commit do PackageInstaller. Medir separadamente instalação, preparação, janela, encerramento e total com o mesmo Counter. Revalidar a apresentação e a coleta dos filhos.

### Encerramento concorrente do PackageManager

O controle v6-public de cb15d95744 falhou após o recibo de drenagem. Restaram package-restrictions-backup.xml e a reserva, sem o arquivo principal na projeção. Matriz adicional para o escritor de restrições do PM

- Observar o retorno na fila de escrita antes do recibo, inclusive se o Handler já retirou a mensagem. Não manter mLock enquanto aguarda. Preservar o limite externo, a rejeição de morte, a validação do manifesto e a comparação byte a byte das duas cópias.
- Exercitar protocolo isolado, interrupção, ausência de recibo e novo lançamento pelo catálogo. Após aprovação repetir com instalação temporária e M00.

### Resultado parcial de 17/12/2026

Apple M3, macOS 27, Counter do signed.lock, Android 15 ARM64, javac 25 e D8 36.1.0. [Cinco instalações](evidencias/140/install-audio.jsonl) em ordem de execução. Os dois controles anteriores são históricos, sem alternância nem controle de carga do host.

| Lote | StartAudioService | Esperas por política / métricas | Instalação | Total temporário |
| --- | ---: | ---: | ---: | ---: |
| abb139fed6 | 11.105 ms | 1 / 2 | 24,76 s | 59,26 s |
| 2f49410cd9 | 11.102 ms | 1 / 2 | 23,39 s | 57,49 s |
| 18129b936e | 85 ms | 0 / 0 | 16,15 s | 52,97 s |
| cb15d95744 | 70 ms | 0 / 0 | 19,34 s | 59,19 s |
| 1a7ed01bf7 | 64 ms | 0 / 0 | 13,22 s | 52,42 s |

No diretório v6-temporary, seguir as sessões em ordem no stdout.log. Extrair StartAudioService took to complete de managed.stderr da primeira, contar as buscas por media.audio_policy e media.metrics. Usar os extremos de monotonic_ns em activation.jsonl de cada sessão e os extremos do conjunto. O total inclui três preparações, apresentação, retenção por 1 s e encerramento. Todos os temporários tiveram oito apresentações e 16/16 filhos recolhidos na sessão visual. Não atribuir a variação total ao áudio.

A seleção exige instalação nova de fixture gráfica admitida pelo Core. A propriedade volátil media.metrics.enabled=0 usa o publicador existente e leitura pela política de system_server. O supervisor verifica o valor após o registro legítimo do Service Manager. A instalação continua sem canal de Activity. A reversão consiste em retirar a seleção de instalação em session.py. O caminho de controle ainda existe no laboratório. O framework continua iniciando AudioService e MediaMetricsManagerService. A mudança elimina buscas pelo coletor nativo ausente.

A falha independente no catálogo em cb15d95744 ocorreu com package write requested=false. No Android 15, PackageManagerService.writePendingRestrictions libera mLock antes da escrita e Settings.writePackageRestrictionsLPr também pode enfileirar trabalho. hasMessages não cobre uma mensagem retirada. O DEX visual agora aguarda a passagem pelas filas de escrita após a decisão de flush, fora de mLock, compartilhando uma barreira quando o Looper é o mesmo. O aceite ainda exige os registros protegidos e a projeção final. Não se garante exclusão de futuros produtores.

Reprodução com sh tests/fixtures/framework-probe/build-direct.sh visual e target/release/aether test m06 --only v6-public --only v6-temporary. O digest do servidor em m03.rs e no build deve mudar junto com o DEX em qualquer reversão. Protocolo Java, 18 controles de encerramento e 16 de prontidão passaram. Catálogo isolado 06cb25da1c passou 2/2, seguido do lote 1a7ed01bf7 com 3/3. Até Metal, 10.373 e 8.559 ms respectivamente. Com public_launch(path, hold=12), a fila retornou com requested=false, oito apresentações e 16/16 filhos recolhidos sem retirada forçada (090855.j9E3F0kB). A prova cobre essa decisão sem reproduzir deterministicamente o instante da corrida. Permanecem abertos o desacoplamento do SystemServer, a repetição do provisionamento e a regressão integral M05/M06.

Baseline M00 integral 3558b89399 aprovada (090917.FChWe9rY) após os dois recortes 43c6bbc e 107d35e. O lote final registrou nove apresentações e zero descarte no catálogo, oito apresentações e um descarte no temporário. Também houve um descarte no temporário de controle 2f49410cd9. A [AET-143](143-quadros.md) continua responsável pela fluidez e pelos descartes.

[Plano de provisionamento sem consumidor gráfico](125-qgk-servicos-sob-demanda.md#provisionamento-visual-sem-consumidor-gráfico) · dependências, controles e matriz compartilhados.

## Saúde no perfil sem consumidor

[Counter 49b8b17b0f e 3d39c1f58d](evidencias/138/counter.jsonl) · a primeira preparação em ambos os volumes registrou 38 erros de coluna duplicada, incluindo steps_record_table. O SystemServer.java Android 15 r1, linhas 2990–2992, inicia HealthConnectManagerService incondicionalmente. O jar de 427050 bytes integra a projeção de m03. Não atribuir o custo do banco ao tempo total sem observar a thread e a dependência.

AET-140 com AET-125 e AET-141. Correlacionar publicação, consultas, callbacks de usuário, migrações e primeira utilização em apps de controle. Verificar se o serviço participa de permissões ou jobs antes de abrir o APK. Testar a retirada da composição em perfil explícito e preservar a implementação original para consumidores legítimos. Exigir nenhuma migração sem consumidor, nenhuma oferta fictícia, mesmos resultados de resolução e isolamento e reversão para o controle. Medir por fase com a mesma fixture e separar ganho no caminho crítico de CPU em paralelo.

[Lote de laboratório](138-wal.md#queda-do-escritor-android). Medir separadamente duração síncrona de construção, retorno do callback onUnlockedUser e intervalo até os diagnósticos de coluna duplicada, identificando a thread. Não atribuir a duração das migrações ao construtor. Sem retirada de serviço neste lote.

17/12 · [Medição por thread](evidencias/138/services.jsonl). Executar `python3 tests/differential/recovery_services.py target/differential/recovery-{dfb4c2ee8b,c0aea7555f}` em zsh. Dez preparações completas. SystemServerTiming para HealthConnectManagerService entre 21 e 37 ms e retorno do callback onUnlockedUser entre 3 e 11 ms. Só a primeira preparação de cada volume registrou os 38 diagnósticos de coluna duplicada. O primeiro apareceu 47 e 49 ms após o retorno, em outra thread. Intervalos de log não medem o custo da migração nem demonstram ganho com retirada. Serviço preservado.

AET-148 · 105016.A0sUaA7h registrou um único screen_state=on em vez de dois na rota instalada filtrada. A repetição passou. Preservar os dois eventos e conferir a ordem dos parâmetros e da retirada de AudioSystem em nova captura. [Controles](148-sessao-rust.md#controles-adicionais-de-retenção).

### Controle na CLI

No lote de [intervalos da CLI](134-prontidao.md#intervalos-da-cli-com-o-core-integrado), separar o início de HealthConnectManagerService dos callbacks por usuário. Verificar se o custo observado justifica investigar sua retirada antes do caminho até package.offers.observed. Preservar o serviço e a checagem dos eventos de áudio.

[Sete lotes](evidencias/134/counter-cost.jsonl) · início de Health Connect de 22 a 126 ms nas quatro aberturas instaladas e de 28 a 149 ms nas quinze sessões temporárias. Apenas o marcador do início, sem somar callbacks ou atribuir ganho. Manter serviço e priorizar o intervalo entre o spawn do SystemServer e a publicação de package e activity.

### Áudio na reabertura temporária

17/12 · AET-141 [d3dc6c12f0](evidencias/141/d3dc6c12f0.jsonl), activity-680116f2. Três parâmetros Bluetooth, um único screen_state=on, quatro retornos JNI -19. managed.stderr:7349–7350 mostrou duas alterações do dispositivo na thread 14 com intervalo de 6 ms e um único retorno de parâmetro na thread 104 em 7370, 16 ms depois da segunda alteração. Restaram mais de cinco segundos até o callback de usuário desbloqueado. Não há evidência de que atrasar a retirada do servidor produza uma segunda chamada.

AudioService.java do Android 15 r1 no espelho target/bench/qgk, linhas 1098–1124, 1541–1545, 1576 e 10034–10045. Com DisplayManager a inscrição é de listener no handler do áudio. A rota alternativa usa broadcasts de tela. Duas alterações do dispositivo não provam dois callbacks. Investigar publicação e eventual coalescência em DisplayManagerGlobal antes de mudar agendamento. A [repetição isolada](evidencias/141/72db322c1b.jsonl) passou sem substituir o contrato de dois parâmetros e cinco retornos JNI. Causa ainda aberta.
