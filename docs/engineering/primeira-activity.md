# Caminho até a primeira Activity do Aether

[Resultado da sessão protegida](../../tasks/evidencias/030-sessao-protegida.md) · Dez sessões diretas aprovadas. O controle de reset tardio retira o processo mesmo após os sete eventos. A reabertura usa uma nova geração.

Atualização de 15 de dezembro de 2026 · [AET-030](../../tasks/030-inicializacao-sessao.md) · [AET-031](../../tasks/031-activity-headless.md)

O M05 termina quando o mesmo APK Activity Probe da referência Android executar no macOS, sem janela, da admissão ao encerramento. A prova precisa identificar quem abriu o APK, qual processo recebeu o Intent, quais recursos vieram do pacote e em que ordem o framework chamou o código do aplicativo.

## Pedido de abertura isolado

A [execução sem manutenção](../../tasks/evidencias/030-qgk.md) mantém o oráculo AET-027 e separa o trabalho dos clientes artd. Na mesma instalação, o controle sem HOME não chegou à fase 1000. A próxima prova deve identificar a condição pendente no WindowManager e avaliar alternativas de ativação com o mesmo controle de usuário, visibilidade, autorização e encerramento. [Reprodução](../../tests/differential/README.md#separar-abertura-e-manutenção-no-m05)

## Estado atual

**O primeiro APK completou o ciclo de vida headless no Mac.** Em [4dce97d4](../../tasks/evidencias/031-4dce97d4.log), o ActivityManager abriu o PID 68281 com UID 10009. O próprio APK pediu finish pelo Looper. O [resultado](../../tasks/evidencias/031-4dce97d4.txt) coincidiu byte a byte com a fixture e as execuções por am e Binder no Android de referência. A Activity foi destruída. O processo permaneceu em cache até a limpeza do supervisor. A verificação de áudio reprovou a sessão depois dos callbacks. [Comparação e limites](../../tasks/031-activity-headless.md#sete-eventos-no-macos)

**Dez ciclos comparados.** O [décimo lançamento](../../tasks/evidencias/031-54c71b8c.log) repetiu os sete eventos. O SystemServer carregou o JNI original de mídia e o teste de IVold passou. A [sessão](../../tasks/evidencias/030-services-54c71b8c.log) terminou com código 1 por 34 chamadas de áudio recusadas. A thread android.anim ainda falhou e o WindowManager precisou do timeout de boot. As [medições](../../tasks/125-qgk-servicos-sob-demanda.md#linha-do-tempo-do-pedido-de-teste) separam o pedido do cliente, a espera do boot e a execução do processo.

**Encerramento supervisionado.** A [quarta execução](../../tasks/evidencias/031-54775d19.log) repetiu as três comparações com sucesso. O supervisor recolheu 49 processos e retirou a prontidão Binder após destroy. Os [controles de falha parcial e timeout](../../tasks/030-inicializacao-sessao.md#encerramento-supervisionado-do-apk) passaram. Na quarta execução, a sessão terminou com código 1. A política de áudio recusou chamadas e a consulta HEVC do StorageManagerService falhou ao carregar libmedia_jni. O ensaio não mede a liberação automática ao fechar o último aplicativo.

**Primeira entrega de Intent.** Em [984059d1](../../tasks/evidencias/031-984059d1.log), o PID 63042 emitiu application, create, start e resume na ordem da referência. A ação, a URI, o extra e o contexto coincidiram. A consulta de overlays falhou antes da execução do pedido de finish enfileirado pela Activity.

**Primeira execução da Application.** Em [cdf78f74](../../tasks/evidencias/031-cdf78f74.log), o PID 59409 registrou o pacote dev.aether.activityprobe, o recurso activity-probe-v1 e SDK 35. O Android abriu o APK instalado e o primeiro evento coincidiu com a referência. O Choreographer falhou ao obter o canal de eventos do display antes do segundo evento. A prova exige sete eventos até destroy.

Na sessão `e1e8bfa7`, o próprio Android desbloqueou o usuário 0 e resolveu o pacote instalado com UID 10009. O ActivityManager registrou o PID 56278. O processo entrou em ActivityThread.main e o SystemServer recebeu attachApplication. O transporte recusou bindApplication ao entregar o mapa de fontes. Ao tratar a falha, o SystemServer encontrou o JNI ausente de Process.getRss. [Processo e identidade](../decisions/decisoes.md#adr-057--processo-próprio-do-activity-probe)

Na sessão `cb8aab95`, o ActivityTaskManager registrou Displayed com timeout=false e totalTime=2693 para SystemUserHomeActivity. Esse tempo se refere à HOME da plataforma com UID 1000.

O WindowManager enviou a janela e o pedido de foco na mesma transação. A sessão confirmou as atualizações 3 e 4 da camada 50, primeiro oculta e depois visível. O compositor recebeu o primeiro buffer de 1200 × 2667 e recusou outros dois enquanto o primeiro estava pendente. O diagnóstico `Displayed` pertence ao framework. Ainda falta demonstrar consumo, callbacks de composição e apresentação. [Registro de execução](../../tasks/evidencias/030-binder-system-server.tsv)

Na sessão `c661f4b3`, o instalador recebeu o callback de sucesso do PackageInstaller para `dev.aether.activityprobe`. O cliente de teste não terminou no prazo de 60 segundos, por isso a sessão como um todo reprovou. Na reabertura `6aaa9855`, o PackageManager manteve o UID 10009 e reconheceu o certificado. O installd confirmou os diretórios de armazenamento CE e DE do pacote.

| Prova | O que já foi observado | O que ainda falta no Mac |
| --- | --- | --- |
| AET-030 · Sessão | O SystemServer chegou à fase 1000. O pacote persistiu e o usuário 0 foi desbloqueado. | Verificar confiança, escopo e recursos do display padrão. Exercitar autorização e recusa pelo PackageManagerInternal. Provar limpeza da sessão final em saída normal, falha parcial e timeout. |
| AET-031 · Activity | O APK produziu os sete eventos em ambos os ambientes. | Concluir a validação da sessão da AET-030 e a comparação do encerramento. |
| M06 · Interface gráfica | O compositor mantém camadas lógicas do sistema. | Apresentar a imagem do aplicativo, verificar interação e demonstrar isolamento e encerramento independente. |

### Medições antes da primeira execução

A [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md#caminho-crítico-de-abertura-do-apk) conserva a otimização estrutural para depois do M06. Na [coleta cdf78f74](../../tasks/evidencias/030-activation-cdf78f74.jsonl), a primeira mensagem da Application foi observada 65.944 ms depois da criação da shell, em uma execução interrompida. O ciclo completo ainda não tem tempo válido. Os cerca de 15 s medidos anteriormente representam apenas StartServices e não definem um limite aceitável.

Na [coleta 840b7276](../../tasks/evidencias/030-activation-840b7276.jsonl), uma reabertura com o APK instalado, o supervisor observou 19.377 ms da criação do processo gerenciado ao fim de StartServices. O log interno marcou 16.629 ms nessa fase, dos quais 11.224 ms em StartAudioService. O pedido do cliente veio depois e falhou em 14.865 ms. Durante o intervalo observado da HOME, o processo consumiu 2.194 ms de CPU, registrou 41 wakeups de pacote e 1.746 de interrupção e chegou à limpeza com footprint de 81.152.088 bytes. Dos 36 filhos diretos registrados, incluindo sondas negativas, 12 receberam pedido de término forçado. A HOME e o processo gerenciado saíram com sinal 9. A [análise](../../tests/differential/activation-report.py) mede limpeza do teste após falha. A liberação normal após fechar o último app continua em aberto.

Em `dc4734bd`, com o M3 ligado à alimentação, StartServices levou 36.717 ms, incluindo 12.197 ms em StartAudioService. Em `391de0a8`, com [coleta opcional](../../tests/differential/README.md#observação-de-abertura-no-m05), foram 32.071 ms e 11.705 ms. Ambas reprovaram no mapper. A diferença entre as duas sessões não permite atribuir efeito à coleta.

| Observação na sessão 391de0a8 | Valor |
| --- | ---: |
| Criação do processo gerenciado até o supervisor observar o fim de StartServices | 39.934 ms |
| CPU desse processo no intervalo | 37.659 ms |
| Footprint físico desse processo no fim do intervalo | 141.086.128 bytes |
| Wakeups de pacote e de interrupção no intervalo | 24 e 1.948 |
| Autorização da HOME até a criação do processo pelo supervisor | 54 ms |
| Preparo do cliente de lançamento até o fim da espera com falha | 20.506 ms |

Os valores cobrem só os participantes identificados. Os tempos da CPU e de parede se sobrepõem. A coleta não mede o pico entre amostras nem o custo total da sessão. Para a comparação futura, separar provisionamento, instalação, partida a frio, reativação e abertura com ambiente já ativo. Preservar as falhas em uma série separada.

### Instalação e reabertura

Na instalação limpa `7a83647d`, o cliente terminou com código 0 após a confirmação da sessão 1090124574. A suíte detectou um erro posterior na limpeza do diretório temporário. O AOSP aceita a ausência do estágio já movido para o destino final.

Em `80f04623`, a limpeza passou. A verificação de dados confirmou os 13 pacotes e o hash do APK. O teste ainda esperava que o instalador criasse os dados protegidos pela credencial (CE) junto com os protegidos pelo dispositivo (DE). O usuário bloqueado recebeu apenas DE na instalação. Na reabertura há CE e DE. Reaplicar os critérios específicos de cada fase aos dois registros confirmou UID, rótulos e persistência. As sessões completas continuam registradas como falhas.

A consulta comum de ActivityInfo não devolveu a Activity. Em `a1033328`, o ActivityManager informou que o usuário 0 ainda estava bloqueado. A declaração do aplicativo existe e requer desbloqueio. A consulta com flags explícitas serviu só para diagnóstico. O lançamento exige a consulta normal.

No Android de referência, o mesmo cliente shell rejeitou o certificado incorreto, resolveu a Activity e enviou o Intent pelo Binder. Os sete eventos coincidiram com os obtidos por `am start -W`, até `destroy finishing=true`. O UID da referência é 10207. O Android de cada ambiente atribui seus próprios identificadores.

### Por que o usuário continua bloqueado

Em `b687d0a9`, o SystemServer terminou `StartServices` em 52,529 segundos. O PackageManager resolveu a HOME da plataforma, disponível antes do desbloqueio. O ActivityManager aceitou o Intent da shell para essa HOME. Ao tentar criar o processo `android:ui`, o ProcessList não conseguiu conectar ao socket do Zygote. O WindowManager retirou o registro da HOME. Não houve desbloqueio nem execução do aplicativo.

### Primeiro processo solicitado pelo ActivityManager

O [ADR 046](../decisions/decisoes.md#adr-046--solicitação-de-processo-pelo-zygoteprocess-da-sessão) registra a ativação privada. Em `040f4c81`, o supervisor iniciou o processo `android:ui` com PID 62942. Ele entrou em `ActivityThread.main`, mas a primeira tentativa de attach expirou em 10 segundos. A única thread Binder do servidor aguardava o lançamento solicitado pela shell.

Na sessão `7e110ae7`, a libbinder original criou outra thread e o ActivityManager recebeu o attach do PID 63838. A chamada de volta ao processo, `bindApplication`, falhou. A captura seguinte identificou o mapa de fontes em memória compartilhada como o descritor recusado. Esses resultados pertencem à HOME do Android. A Activity Probe ainda precisa de um processo próprio.

Em `7b39ad75`, o processo recebeu o mapa, mas faltava registrar o JNI de SharedMemory. A abertura transmitida é somente leitura. O teste no Darwin confirmou que o destinatário ainda lê o conteúdo após o fechamento na origem e não pode escrever, elevar a proteção ou reenviar a região.

Em `2d3fe898`, o processo 66506 entrou em `ActivityThread.handleBindApplication`. A thread principal parou na inicialização de StatsLog, chamada pelo código de compatibilidade do Android. A biblioteca original já existia no ambiente do SystemServer. A sessão também registrou um aviso ao tentar ler o DEX bruto de diagnóstico como ZIP e falhas ao ajustar a prioridade do novo processo. Esses sinais ficam separados da exceção que encerrou a thread principal.

Na execução seguinte, `71b7bba1`, StatsLog carregou a biblioteca do APEX com.android.os.statsd. O framework tentou ajustar a versão de compatibilidade de Canvas, antes de criar a Application. Faltava o registro gráfico do HWUI nesse processo. A operação configura o comportamento do framework para o SDK do pacote. Ela não demonstra apresentação de frames.

O primeiro carregamento de HWUI (`38bbf05f`) abortou na verificação de integridade da BoringSSL da imagem. O mesmo módulo hospedado com verificação ativa usado pelo SystemServer permitiu carregar a biblioteca na sessão `558386b5`. O registro das classes exigiu ainda `libandroid.so` para localizar a função de acesso a HardwareBuffer. O [inventário reproduzível](../../tests/differential/README.md#processo-da-home-no-m05) reúne 195 caminhos adicionais, reutilizados diretamente do perfil do WindowManager e do framework. A presença da função não implica alocação de pixels.

Em `27c568c9`, a configuração de Canvas passou. O Java procurou dados de idioma ao iniciar Typeface. O arquivo original já estava presente, mas o diretório que o ICU enumera ainda não estava publicado. Em `67793bf0`, a projeção desse diretório permitiu chegar à consulta das métricas do display. Faltavam a configuração das fontes em XML e o registro JNI para ler as propriedades de sobreposição do display.

Na sessão `ac90bd2e`, o processo leu a configuração das fontes e avançou até `SystemServiceRegistry`. O perfil reduzido da HOME não fornecia todas as classes Java que esse registro inicializa. A exceção não identificou uma classe individual. O processo passou a usar a mesma ordem de JARs de inicialização do SystemServer, sem receber os JARs de implementação dos serviços. Sete arquivos pertencem a APEX já verificados na sessão. Três deles diferem dos artefatos de referência locais. A [prova de composição](../../tests/differential/README.md#processo-da-home-no-m05) verifica o conteúdo e a identidade desses arquivos.

O registro das classes passou em `bf62a1ab`. A consulta do proxy pediu a biblioteca de NetworkUtils. A nova projeção assinada do APEX de tethering conserva as entradas anteriores e acrescenta esse JNI. Em `55788901`, a execução avançou até TrafficStats. Na sessão `c9d4c17f`, a HOME carregou ambos os JNI originais. O Choreographer nativo do HWUI não conseguiu abrir uma conexão de eventos com o compositor e o processo morreu. A resposta de sucesso recebida pela shell coincidiu com a remoção da Activity. Não houve confirmação de onCreate. A consulta seguinte da Activity Probe continuou sem resolução para o usuário bloqueado.

Em `d3407586`, o compositor entregou o canal ao processo da HOME. A biblioteca original tentou duplicar os descritores antes de devolver a mensagem Binder. Após implementar essa operação sobre o mesmo socket, a sessão `17d6ea71` passou pela criação do Choreographer e parou na procura de um driver OpenGL ES pelo pré-carregamento do HWUI. O [ADR 047](../decisions/decisoes.md#adr-047--eventos-nativos-do-display-para-a-home-da-sessão) descreve como o canal usa o relógio do display e encerra a entrega ao perder a concessão. Os testes isolados verificaram o pulso sob demanda. Ainda falta observar a Activity consumindo o evento.

### Como a HOME passou pela inicialização gráfica

A HOME pertence ao pacote persistente do sistema. O [perfil headless](../decisions/decisoes.md#adr-048--política-gráfica-da-home-persistente-no-perfil-headless) publica a decisão de evitar aceleração gráfica. O Android aplicou a política de desenho por software em `8bc06f0a`. A mesma inicialização sem a configuração no cliente falhou em `4bdfc239`. A política é exclusiva do processo da plataforma nesta prova.

Ao obter as configurações, o Android verificou se o processo do SettingsProvider continuava vivo. Ele consulta o estado e a identidade do provedor pelo PID. Em `3a8aaf27`, a leitura do estado funcionou e o SystemServer chegou à consulta do UID. Faltava registrar o método nativo readProcLines, já exportado pelo runtime original.

O registro original de readProcLines permitiu avançar até Activity.attach. Em `03d683a2` houve ANR no início do processo. Em `a151a28e` o construtor de PhoneWindow consultou render_shadows_in_compositor no SettingsProvider. O servidor recebeu EACCES ao responder pelo Binder. Essa sessão terminou antes de onCreate. Na referência, a repetição com horário e PID separados confirmou as duas sequências completas do APK, inclusive o lançamento via Binder.

### Entrada em onCreate da HOME

Em `9f71419c` a resposta recusada continha 4.096 bytes de memória compartilhada, mapeada e restrita a leitura para novos consumidores. O [ADR 049](../decisions/decisoes.md#adr-049--leitura-da-geração-de-configurações-pela-home) explica como a HOME acompanha as mudanças sem copiar os dados nem ganhar permissão de escrita.

Na sessão `20afdba0`, o PID 23018 registrou `SystemUserHome: onCreate` às 06h03min51s. O [código original](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/java/com/android/internal/app/SystemUserHomeActivity.java) imprime essa mensagem depois de chamar super.onCreate e antes de carregar o layout. O ProgressBar da linha 36 pediu uma referência forte para o desenho vetorial. Faltou o registro JNI de VirtualRefBasePtr. O ActivityManager registrou ANR e devolveu timeout=true e totalTime=-1. A sessão reprovou.

Para chegar a esse ponto, o Aether passou a reconhecer a abertura somente para leitura da visão de estatísticas por UID. O JNI original exige essa abertura e lê 24 bytes de metadados. A ausência de medição continua visível como indisponibilidade. A troca de mapas de estatísticas continua pendente e o perfil não concede rede IP.

### Retomada da HOME e compositor

Em `8f14ae68`, depois do registro de VirtualRefBasePtr, a pilha do cliente mostrou ActivityThread.handleResumeActivity na montagem da janela. Em `290555db`, o ViewRootImpl chegou à criação de uma SurfaceSession. O compositor recusou a conexão. O cliente da HOME agora pode pedir a própria conexão, vinculada ao PID, sem receber a autoridade do SystemServer sobre as camadas.

Em `1df275a8` a recusa anterior não reapareceu, mas o log não comprova a aquisição. A thread android.anim do servidor falhou porque faltou o JNI de nativeSetInputWindowInfo. A espera pela HOME expirou com totalTime=-1. O PID 32124 permaneceu vivo durante os 12 segundos de observação após a falha. O prazo de aprovação original continua valendo. A M00 passou com 313 testes Rust e 76 casos Android, dos quais 65 equivalentes, dez diferenças conhecidas e uma divergência esperada.

### Projeção do display e proteção de entrada

O registro original de SurfaceControl expôs uma dependência anterior à criação da janela. Na sessão `5633fbab` o WindowManager incluiu o display numa transação. O compositor a recusou, a thread de animação morreu e o lançamento foi cancelado quando o servidor tentou mudar a prioridade dessa thread. O [ADR 050](../decisions/decisoes.md#adr-050--identidade-binder-do-display-na-transação-do-windowmanager) descreve como o compositor fornece o token da própria sessão ao cliente original da libgui.

A sessão `69f97896` aplicou a projeção integral do display 1080 × 2400, sem rotação, com pilha 0 e entrada habilitada. O servidor criou a camada 48 de proteção de entrada, filha do ActivityRecord 47. O compositor recusou a transação `0x40000002` que combina ordem Z e informações de entrada. O PID 42093 entrou em onCreate. A espera pela HOME expirou novamente. Ainda falta demonstrar o lançamento da Activity Probe.

### Primeira janela de entrada confirmada

Em `4b46e05d` o WindowManager aplicou o estado da camada 48 e criou a camada 49 da janela da HOME. A resposta Binder seguinte falhou com EACCES. O SystemServer abortou após o erro e o cliente recebeu DeadSystemException. A consulta de escalonamento 121 aparece durante o aborto.

Em `d6814842` o listener 1 confirmou a atualização 2 para a camada 48 do PID 51429. A configuração 5 significa NO_INPUT_CHANNEL e NOT_FOCUSABLE. A janela protege o que está abaixo da Activity sem abrir um canal próprio. O canal da janela interativa segue por uma transferência independente.

### Do canal de entrada ao primeiro desenho

Em `5dc2ff21` o ViewRootImpl recebeu o canal por Binder. A próxima falha foi no Choreographer, ao consultar a previsão do VSync. Em `8789e704` a consulta usou a fase do relógio do display. Essa previsão não comprova apresentação de imagem.

A amostra de threads mostrou leitores Binder ociosos disputando o transporte com a thread principal. Agora os leitores convidados esperam fora da seção crítica. A chegada de trabalho ou a revogação fecha a ponta de escrita de um pipe Darwin e acorda quem esperava.

| Sessão | StartServices | Criação do processo até onCreate |
| --- | ---: | ---: |
| 8789e704 | 93.068 ms | cerca de 18 s |
| 45264a0a | 14.371 ms | 1.498 ms |
| 15f031f1 | 15.158 ms | 1.702 ms |

São observações de sessões individuais. O tempo inclui esperas por outros serviços e ainda requer medição controlada.

Em `15f031f1` o compositor criou a camada BLAST 50, filha de 49, inicialmente oculta e sem pixels. O GraphicBufferMapper abortou no PID 54245. O retorno da shell com `timeout=false` e `totalTime=-1` coincidiu com a morte da HOME. A resolução do APK instalado falhou porque o usuário continuava bloqueado e a Activity requer desbloqueio. O teste reprovou.

Na reabertura `03a30311` a consulta de limite da BLAST deixou de ser recusada. O mesmo ELF observou um buffer adquirido no AVD e no Aether. O processo 70158 ainda abortou no mapper. O limite de aquisição é independente do total de slots da fila.

A [sonda de buffers](../../tests/fixtures/graphics-buffer/probe.c) confirmou no AVD que um buffer RGBA de 67 × 13 preserva o ID e os pixels após a transferência por socket e a liberação do produtor. O Android recusou conteúdo protegido com acesso por CPU. O uso combinado de Surface e BLAST inclui textura e composição, além de leitura e escrita por CPU. Esses resultados ainda precisam de comparação no Mac.

### Armazenamento dos pixels

Comparei o mesmo padrão RGBA de 67 × 13 nas três provas. A largura útil é sempre 67. O stride inclui o espaço de alinhamento no fim de cada linha.

| Caminho medido | Stride em pixels | Resultado |
| --- | ---: | --- |
| Android 15, AHardwareBuffer | 67 | ID e pixels preservados após envio por socket |
| M3, IOSurface | 96 | Direito Mach preservou o objeto após liberação do produtor. A textura Metal leu os pixels no mesmo processo |
| M3, memória compartilhada | 68 | Outro processo recebeu um descritor somente leitura. O Darwin recusou mapeamento gravável. A textura Metal leu os pixels |

Os dois caminhos do Mac usaram uma página de 16 KiB cada. O teste copiou os pixels da textura para conferir o resultado, sem apresentar imagem na tela. As cinco repetições adicionais passaram. O [ADR 052](../decisions/decisoes.md#adr-052--armazenamento-de-pixels-da-home-headless) prioriza a memória compartilhada já disponível no Aether. A prova entre processos usou posix_spawn. Ainda falta demonstrar o transporte autorizado por Binder e o uso pelo libui original.

### Prova direta do mapper

A [mesma sonda ARM64](../../tests/differential/README.md#mapper-de-cpu-da-home) carregou o mapper v5 em ambos os sistemas. Duas importações compartilharam um buffer RGBA com stride 68. A segunda conservou os pixels e o identificador depois de liberar a primeira. Tamanho divergente e conteúdo protegido foram recusados.

O AVD possui um provedor próprio Ranchu HIDL 3.0, mantido intacto. Na sessão `7566d881` o libui obteve o sufixo do mapper pelo serviço Binder. O linker procurou a biblioteca no namespace sphal. Depois de projetar o mesmo arquivo em /vendor/lib64/hw, a sessão `649b19a9` chegou a allocate2. O [alocador do ambiente](../decisions/decisoes.md#adr-053--iallocator-da-sessão-e-mapper-stable-c) criou uma região RGBA de 1200 × 2667 com 12.801.600 bytes. ViewRootImpl não conseguiu enviar finishDrawing. O Binder registrou primeiro EACCES, depois BAD_VALUE. Uma tentativa posterior de alocação falhou com -129. A espera da HOME expirou e o teste reprovou.

Em `7c1c9fd7` a visão de leitura para o WindowManager não foi usada. A captura `546b8450` identificou a primeira recusa na transação assíncrona 8 de android.ui.ISurfaceComposer, com 1.040 bytes e sete objetos Binder. O descritor de pixels ocupava o deslocamento 728. A falha em finishDrawing ocorreu depois. A concessão experimental ao servidor foi retirada. O compositor deve conferir o produtor com os metadados de UID e PID gravados por WindowSurfaceController na criação da camada.

No AVD, a FallbackHome observada pelo dumpsys SurfaceFlinger tinha região de toque de 2400 × 1080 e os mesmos dois bits. Na cena hospedada, os ancestrais da HOME ainda não tinham recorte finito na transação inicial. A região herdou os limites provisórios do [LayerSnapshotBuilder](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/surfaceflinger/FrontEnd/LayerSnapshotBuilder.cpp), de (−10800, −24000) a (10800, 24000). As Activities e os momentos da captura são diferentes. Ainda falta comparar a geometria após o layout e provar despacho real de entrada.

### O que conta como execução

O [oráculo da fixture](../../tests/fixtures/activity-probe/events.expected) exige os sete eventos abaixo, na mesma ordem. A primeira linha demonstra que a Application leu o recurso do APK. A segunda confere a ação, a URI, o extra e o Context. A última identifica a destruição após o pedido de encerramento.

```text
application package=dev.aether.activityprobe resource=activity-probe-v1 sdk=35
create action=dev.aether.activityprobe.RUN data=aether-probe://activity/open value=first context=true
start
resume
pause
stop
destroy finishing=true
```

O retorno do ActivityManager confirma a aceitação do pedido. Ainda é preciso observar o processo do aplicativo e esses eventos durante a mesma sessão.

### O que ocorreu na instalação

O registro de `SecurityLog` foi recuperado de `libandroid_runtime.so`. O artd passou a abrir o APK publicado pelo descritor do volume restrito à sessão. A tentativa de criar `oat` está fora da concessão atual. A saída do artd foi 3 e o framework classificou o resultado como `SKIPPED`. Não há prova de VDEX novo nem de compilação AOT desse aplicativo. A prova anterior de reutilização de ExtShared é independente.

### Tentativas anteriores

Em `00f1f2c3`, o Android passou pela validação de código, atribuiu o UID 10009 ao Activity Probe e criou seu diretório DE para o usuário 0. A instalação chegou a `PackageMetrics.onInstallSucceed`, mas o cliente não recebeu o resultado. Um pedido posterior de reinstalação sem substituição recebeu INSTALL_FAILED_ALREADY_EXISTS.

- O serviço original artd não enxergou o APK publicado. O filtro solicitado foi `verify`, o estado foi `FAILED` e o dex2oat não executou. Essa tentativa não produziu VDEX nem código AOT.
- A thread do PackageManager caiu ao chamar `SecurityLog.isLoggingEnabled`. A chamada ocorre antes da resposta ao cliente. O limite de 60 segundos expirou.

Na sessão `bc14464d`, o SystemServer concluiu `StartServices` em 54.054 ms. A thread principal chegou ao Looper e processou uma mensagem. A suíte recusou a sessão porque `settings_secure.xml` mudou. A segunda sessão (`6a30dd6b`) terminou a mesma fase em 49.899 ms e preservou os três registros de custódia. Na terceira (`69bf7748`), o XML permaneceu estável e o teste reprovou operações de áudio recusadas. A causa das mudanças anteriores continua em investigação. A tentativa de criação de processo pelo Zygote também falhou. Ainda não há callbacks da Activity Probe no Mac.

| Etapa | Evidência atual | O que falta demonstrar |
| --- | --- | --- |
| Inicialização do framework | Fases 480 a 600, migração do usuário, retorno de StartServices | Estabilidade das threads e regressões da sessão |
| Processo do aplicativo | Processo separado e attach da HOME do Android | Autorizar, criar e verificar o processo da Activity Probe |
| Admissão e entrega | Callback de instalação, identidade persistida e certificado reconhecido | PackageManager e ActivityManager resolverem a Activity, autorizarem e entregarem o Intent |
| Ciclo de vida | Registro no Android de referência | Comparar Application, Context, callbacks, finish e destruição no Mac |
| Encerramento | Provas parciais do domínio Binder | Sessão final com término normal, falha parcial, timeout e revogação |

## O que já funciona

O ART hospedado executa o SystemServer original. O ambiente já dispõe de Binder, persistência do PackageManager, display lógico, camadas sem buffers e política de áudio. O APK já teve recursos lidos no Aether e seu ciclo completo registrado no Android de referência. Ainda falta comparar esse ciclo dentro de uma sessão real no Mac.

## Por que o áudio aparece no caminho

No Android 15 r1, SystemServer.java inicia AudioService na linha 2262, antes de chamar ActivityManagerService.systemReady na linha 3028. O caminho alternativo de áudio é próprio de ARC. A sessão não é ARC. Uma falha no construtor interrompe essa sequência mesmo quando o aplicativo não reproduz som.

SoundDoseHelper solicita a interface de exposição sonora antes de habilitar a medição. A referência cria um objeto Binder que mantém o callback e recebe a configuração inicial. O serviço pode manter esse controle sem abrir saída, consultar microfone ou estimar decibéis. As interfaces compartilham a identidade audioserver do ambiente. A captura continua sem concessão.

## Até onde chegou a sessão no Mac

Na execução `cd598d4a`, o serviço recebeu o callback real de exposição sonora, aplicou a configuração desativada e retirou a referência ao encerrar a sessão. O ActivityManager informou os 8 GiB físicos do host. O SystemServer entrou em `StartSoundTriggerMiddlewareService`. A verificação encontrou uma mudança na consulta ao HAL Power e a primeira inicialização de volume foi recusada. O teste terminou com erro. A comparação dos callbacks da Activity segue pendente.

Nas execuções seguintes, os doze grupos receberam seus limites. O SystemServer alcançou JobScheduler e, em `f1eb253a`, concluiu o registro de GraphicsStatsService usando o JNI original de libhwui. A thread principal parou quando BiometricService tentou obter GateKeeper. Ainda existem falhas em threads auxiliares e operações de política de áudio recusadas. [Histórico das provas](../../tasks/030-inicializacao-sessao.md#controle-de-exposição-sonora)

### Fase 480 do Android

O serviço de biometria já encontra o GateKeeper do ambiente sem credencial. O SystemServer iniciou os serviços de estatísticas, agendamento e personalização. Em `68b5bc02`, entrou na fase 480 (LockSettingsReady) e esperou a tarefa de fontes. Faltavam os dois arquivos de configuração. Em `e2b531e5`, o Android abriu os dois XML e iniciou o pré-carregamento de Roboto. A tarefa chegou à criação do mapa em memória compartilhada.

A [receita de reprodução](../../tests/differential/README.md#serviços-após-a-política-de-áudio) distingue o classpath do SystemServer dos carregadores de módulos e usa o armazenamento de conteúdo do Aether. O [manifesto das fontes](../../tests/differential/font-assets.lock) referencia os arquivos do AVD local por hash. Em `ba39c2ec` o JNI original de SharedMemory permitiu concluir a tarefa de fontes em 470 ms. O SystemServer concluiu a fase 480 e entrou na 500. O teste confirmou os mesmos 17 eventos da referência, na mesma ordem. Naquela execução a fase 500 ficou incompleta. O PowerManagerService parou no registro nativo do listener HDR. O callback de fase do ActivityManager já executou, mas a chamada posterior a systemReady e o lançamento do APK ainda precisam de prova.

### Fase 500 do Android

O registro do JNI original do listener HDR e a área de propriedades usada pelo PowerManager permitiram concluir a fase 500 na thread principal. A sessão reaberta `5a474fff` repetiu os 18 eventos da referência até o fim dessa fase e chegou a `MakePackageManagerServiceReady`. Um erro no registro de estatísticas ainda interrompeu a thread auxiliar `android.bg`.

Na primeira passagem o teste de persistência detectou uma mudança real. O TrustManager gravou o indicador de inicialização dos agentes de confiança. Retirando só esse registro em memória, o arquivo inteiro recupera o hash anterior. A reabertura conservou o novo hash. A investigação do caso mais antigo `7009f738` continua aberta.

### Reabertura do usuário e permissões

O PackageManager passou pela limpeza de instalação anterior. Como o ambiente não tem partição Android `/metadata`, a tentativa de apagar o registro de falha termina em arquivo inexistente, sem acessar um caminho do Mac.

O Android usa o serial gravado no diretório para evitar que um usuário herde dados de outro. Em `e24b9062`, o UserDataPreparer atribuiu o serial do usuário inicial a quatro diretórios. Em `f6c26b34`, releu os mesmos quatro valores sem regravar. O [verificador](../../tests/differential/check-user-serial.py) confere os dois logs e os atributos persistidos no volume. A enumeração do diretório de aplicativos protegido por credencial ainda precisa de prova.

Ao conceder permissões padrão, o PackageManager consulta os adaptadores de sincronização. O SyncManager depende da thread `android.bg`. A primeira execução perdeu essa thread no registro de estatísticas do compositor. Na segunda, o [registro com libstatspull](../decisions/decisoes.md#adr-042--registro-de-estatísticas-do-compositor-no-perfil-headless) avançou até a consulta de suporte a estatísticas de CPU.

### Entrada no ActivityManager

O JNI original de KernelCpuBpfTracking permitiu que a thread auxiliar continuasse. O PackageManager retornou de systemReady e o PackageWatchdog registrou a inicialização no relógio da sessão. Em `d2721b1e` a fase 520 terminou em 51 ms. O ActivityManager entrou em systemReady e parou ao pedir ao PackageManager a lista de módulos. Faltou o pacote de metadados indicado pelos recursos do sistema. A fase 550 e os callbacks da Activity ainda estão pendentes.

Uma execução anterior falhou na leitura UTF da política de notificações. A mesma política foi lida depois sem mudança de hash. A causa da falha intermitente continua em investigação.

### Entrada na fase 550

O PackageManager encontrou o [APK de metadados do AOSP](../../tasks/030-inicializacao-sessao.md#catálogo-de-módulos-e-entrada-na-fase-550) e preservou sua identidade na reabertura. O ActivityManager registrou `System now ready` e entrou na fase 550. São 19 eventos na ordem observada no Android de referência. Em `b3088048`, a fase terminou e o diferencial passou com 20 eventos. Uma falha capturada na consulta de conversão HDR também permanece aberta.

### Fase 600 e localização

O Android entrou em `ThirdPartyAppsCanStart` após o PermissionMonitor comunicar as permissões de dois UIDs de sistema ao INetd. Isso não concede rede IP. Em `9191eb34`, o LocationManagerService interrompeu a fase porque o PackageManager não encontrou o serviço de localização combinada antes do desbloqueio do usuário. No AVD, o pacote de sistema `com.android.location.fused` atende à consulta e a fase retorna. O nome da fase não comprova que um aplicativo iniciou.

O Aether agora compila e assina o [provedor original](../../tasks/030-inicializacao-sessao.md#provedor-de-localização-e-alimentação-externa). Em `2925fa9e`, o framework escolheu o serviço com UID 1000. Em `3a514a56`, o JNI original informou a indisponibilidade do reconhecimento de atividade e o serviço de fuso horário executou em seguida. Não houve entrega de coordenadas.

Com o Mac carregando, o PowerManager enviou uma notificação de interação ao compositor. A HAL de aceleração estava ausente. O display lógico permaneceu a 60 Hz e o Aether não mudou a política de energia do Mac.

### Saída da fase 600

Em `d08c498a`, a fase retornou e o SystemServer iniciou o usuário 0. O [diferencial](../../tests/differential/README.md#localização-na-fase-600) confirmou os mesmos sete eventos até a entrada em StartNetworkStack. A thread principal alcançou LockSettingsThirdPartyAppsStarted. A thread do ActivityManager encontrou uma biblioteca ausente na verificação VINTF. Outra thread parou nas consultas de memória que antecedem a criação de um processo. As verificações de áudio ainda reprovam o diagnóstico completo.

### Primeira tentativa de criação de processo

Em `b6594c6d`, o primeiro pedido de novo processo observado foi do PermissionController. A preparação de memória avançou e a conexão ao Zygote falhou. O supervisor ainda precisa atender ao pedido com identidade própria para o aplicativo. O Activity Probe não chegou a ser lançado.

O verificador VINTF original carregou e informou a ausência das matrizes de compatibilidade. Em `5b29d2ed`, o registro das leituras de processo do Android eliminou a exceção observada em `readProcFile`. Depois do registro de `freezeCgroupUid`, a biblioteca original informou que faltam os perfis de congelamento. A conexão ao Zygote continua pendente. O próximo passo para a Activity Probe é a instalação pelo PackageInstaller. O PackageManager rejeita pacotes desconhecidos encontrados na varredura de `/data/app` durante o boot.

### Por que o usuário sem senha precisa de uma chave

O Android cria um segredo para proteger o estado do usuário mesmo sem bloqueio de tela. Se o Mac aceitar a importação e perder a chave no encerramento, a próxima sessão poderá perder acesso ao estado anterior.

No AVD, uma chave de teste importada permitiu decifrar, recusou cifrar e foi removida. No M3, um processo protegeu uma chave AES com uma chave P-256 do Secure Enclave. Um segundo processo recuperou o acesso ao conteúdo. A troca do proprietário ou do conteúdo invalidou a operação. O cliente original do LockSettings chegou ao Keystore2 da sessão. O serviço recusou a proteção contra rollback indisponível e o Android solicitou a importação comum. Depois da resposta do IVold para o diretório sem criptografia Android por arquivo, o serviço de manutenção criou duas chaves AES e uma P-521. O LockSettings confirmou a inicialização do usuário 0. A [AET-128](../../tasks/128-keystore-locksettings.md) ainda precisa demonstrar a recuperação completa, o uso da chave pelo cliente Binder e o isolamento em caso de interrupção.

## Como o APK entra no ambiente

No Android 15 r1, a varredura de `/data/app` exige que o PackageManager já conheça o pacote. Copiar um APK para essa pasta não constitui uma instalação. O [cliente de teste](../../tests/fixtures/framework-probe/InstallActivityProbe.java) usa a identidade Android **shell** (UID 2000) para abrir uma sessão do PackageInstaller. Ele confere o SHA-256, envia um descritor somente para leitura e exige o resultado assíncrono com o nome correto do pacote. Essa identidade pertence ao instalador. O aplicativo deve receber seu próprio UID.

No AVD API 35, a execução `run-20261214-025042.RwDNtkxE` recusou um hash errado, instalou o APK assinado e concluiu o lançamento em 1.035 ms segundo `am start -W`. O registro coincidiu com os [sete eventos esperados](../../tests/fixtures/activity-probe/events.expected), incluindo a destruição com `finishing=true`. A prova removeu o pacote ao final. Esse tempo vale apenas para a referência.

### Até onde o Mac chegou

A sessão `5c534a89` levou o pedido de escrita ao SystemServer com UID 2000. O serviço criou a pasta privada, aplicou o contexto SELinux `apk_tmp_file` e recebeu o descritor por Binder. O FileBridge falhou ao abrir o par Unix de fluxo. A pasta ficou vazia. O callback assíncrono trouxe `INSTALL_FAILED_INVALID_APK`, código 4. O APK que passou no AVD ainda não tinha sido gravado. A mensagem do primeiro cliente sobre consumo do arquivo foi prematura. O retorno de `Session.write` sozinho não garante a escrita.

Na execução seguinte com o transporte corrigido (`175266be`), o FileBridge abriu o par de fluxo, o Darwin reservou 12.690 bytes e o Android listou `base.apk` na sessão. O SHA-256 do arquivo gravado coincidiu integralmente com o do APK assinado no AVD. A leitura do diretório central do ZIP parou em `mmap` com `EBADF`. O callback informou `INSTALL_PARSE_FAILED_NOT_APK`. O mesmo cliente, com a verificação de listagem, passou no AVD em `run-20261214-032337.5KwiRBqg`.

### Da assinatura à publicação

O leitor ZIP abriu o diretório central a partir de um clone APFS somente de leitura, desvinculado antes do mapeamento. Em `6b22e193`, a assinatura v3 parou ao tentar antecipar a leitura de 8 KiB. Após o suporte a `MAP_POPULATE`, o Android chegou à verificação independente de integridade. Na sessão `3382cb01`, a thread do verificador caiu por falta do registro JNI de `StrictJarFile`. O PackageManager recusou o APK após 30 segundos.

Em `3d4ee249`, o registro original de `libandroid_runtime.so` permitiu concluir a verificação. O PackageManager registrou `Integrity check passed`. A publicação parou em `mkdir` com `ENOENT`. O Android converte esse erro em `INSTALL_FAILED_INSUFFICIENT_STORAGE` durante a mudança de caminho. Essa mensagem sozinha não mede a capacidade do disco.

Em `b8bfd8e7`, o próprio PackageInstaller identificou cinco diretórios órfãos e o installd os retirou do volume de prova. Os demais permaneceram sob decisão do framework. Um segundo pedido sobre o estágio já removido encontrou `ENOENT`.

### Publicação do APK

O diagnóstico de `58509748` mostrou que a suíte usava a pasta de trabalho da prova como base dos caminhos relativos. O Android procurava criar `/data/local/tmp/aether-diff/data`. Com o SystemServer na raiz virtual e a consulta de existência resolvida antes da escolha da concessão, `d539628c` chegou a mover o APK para o nome aleatório escolhido pelo Android em `/data/app`.

Em `58cd208a`, a política SELinux permitiu trocar o rótulo temporário por `apk_data_file`. O Android recusou o pacote com a mensagem `code is missing`. O arquivo continha o DEX de 4.348 bytes e manteve o SHA-256 original. A leitura do diretório central do ZIP falhou com `EACCES` ao reabrir o arquivo no novo caminho. O método `ScanPackageUtils.apkHasCode` também retorna falso quando a abertura falha.

A correção de alarmes já permitiu chegar a essa chamada sem a queda da thread principal por operação nula. Os dois pedidos de despertar o Mac continuaram negados. A prova de estabilidade do ambiente permanece aberta, inclusive pelas alterações entre sessões de `settings_secure.xml`.

[Executar a prova de instalação](../../tests/differential/README.md#instalação-do-activity-probe-por-shell) · [Política de alarmes](../decisions/decisoes.md#adr-044--alarmes-da-sessão-sem-autorização-para-despertar-o-mac)

## Como verificar o resultado

1. Admitir o APK assinado e resolver a Activity do manifesto pelo PackageManager.
2. Observar o lançamento pelo framework, a identidade do processo, attach, bind, Application e Context.
3. Conferir o recurso e o Intent no contexto da Activity. Comparar a ordem de criação, início, retomada, finish, pausa, parada e destruição com o [oráculo](../../tasks/027-fixture-activity.md).
4. Verificar negações, isolamento, morte dos participantes e retirada dos recursos em saída normal, falha parcial e timeout.
5. Preservar as divergências encontradas e repetir a M00. A aprovação da regressão isolada não prova o lançamento.

## Depois da prova headless

No M06 o Visual Probe precisa produzir a imagem da própria Activity. A interação deve alterar o contador e o próximo frame. Também serão verificados foco, redimensionamento, execução concorrente e encerramento independente. A otimização geral da AET-125 permanece entre M06 e M07.

[Delegação e limites](../decisions/decisoes.md#adr-038--delegação-técnica-para-concluir-m05-e-m06) · [Evidências por execução](../../tasks/evidencias/030-binder-system-server.tsv)
