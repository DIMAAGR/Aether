# AET-169 · Donos por operação no Hybrid

## Perfil visual administrado e controle G11.2 (G11.1)

Hybrid e SystemServer compartilham a política de produto nas onze linhas B2 revistas. As seis autoridades do núcleo e display, time_detector e time_zone_detector continuam com o SystemServer. A disciplina de relógio cabe ao macOS. O cliente de hora de rede é eliminado e não há provedor de câmera. O classificador depende da política omit_text_classifier, reutilizada diretamente. Nenhuma transferência nova. O provisionamento não recebe a política de uma Activity e o QuickCore continua separado.

SystemServer.java r1 1274, 1456–1462, 1616, 2023, 2183, 2427. CameraServiceProxy.java 126 e 1052. linux/mod.rs seleciona o produto em 414–432, properties/readiness.rs:53–66 e service.rs:74–100 publicam as propriedades. OTA dexopt é uma condição do produto sem linha específica neste recorte. Não eliminar detectores nem transformar serviço ausente em capacidade disponível.

Em D usar python3 tasks/evidencias/169/donos_g11.py DIRETORIO_DA_SESSAO. Compara o PID managed.spawn e os nomes principais, uma geração por oferta, sem inferir autorização, prontidão, uso ou ganho. O modo --observe-only leu os arquivos antigos 34bab36b (Hybrid, PID 34492) e 78765674 (SystemServer, PID 52848) com Fossify. Cada PID tentou os nove nomes previstos para esse perfil e não houve tentativa para media.camera.proxy ou network_time_update_service (132348.97CX4kHX). Sem aprovação dessas sessões. Três testes locais de donos_g11_test.py passaram em 132409.wfaE4mva. Primeiro teste Rust 132214.HhPC4JbS reprovou por esperar dez componentes em vez dos onze enumerados. A contagem foi corrigida após confrontar B2.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (710 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 132255.t5n05Lws, 132255.CuOTyCac, 132319.Eb5IukZ7 e 132319.StID002P. Saídas zero. Sem boot ou aceite.

## G11.3 · Entrada e canal da janela

20/12 · SystemServer.java r1 1608–1609, 1630 e 1667 constrói, publica e inicia InputManagerService. O canal da janela pertence à autoridade de janela. A consulta de estratégia pertence à fachada [input](operacoes-g10.md) só no QuickCore. B2 com doze componentes no recorte administrado. Nenhuma transferência nova. Prova em D requer os manifestos novos e os PIDs da mesma sessão.

Evidence-run 170240.psPFuC8w formatação, 170240.TlyeUxL6 quatro testes Python. Em 170240.DUUrwKLR o observador recusou 017bf8d9 sem activity.spawn (shell). Em 170314.UI2Af5mI, --observe-only leu as duas sessões antigas já identificadas em G11.1. Uma oferta de input pelo PID 34492 no Hybrid e uma pelo PID 52848 na referência. Sem comparar manifestos antigos nem inferir uso. 170314.brAVG7X5 biblioteca release com keystore 731 aprovados, 17 ignorados, incluindo PID e UID alheios e revogação do display. Clippy all-targets com e sem keystore 170345.0OXFi1dy e 170352.uFNJ3bHC, ambos zero.

## G11.4 · Falha depois da oferta

20/12 · donos_g11.py cruza managed.spawn com as linhas SystemServer de managed.stderr. Recusa ausência de log desse PID e falha explícita mesmo quando o plano coincide com as ofertas. Preserva todas as linhas encontradas e segue para as outras sessões. Usar --observe-only para material antigo, sem aprovar a comparação. A ausência de diagnósticos conhecidos não prova prontidão. O controle geral do ADR 084 continua obrigatório.

As duas sessões de G11.3 têm as mesmas cinco falhas. Linhas em ordem Hybrid / SystemServer.

| Operação | Linhas | Diagnóstico |
|---|---|---|
| Altitude | 4550 / 4522 | Tentativa de oferta seguida de erro de declaração VINTF |
| Propriedades de hardware | 4681 / 4653 | Falta HardwarePropertiesManagerService.nativeInit antes da oferta |
| Prontidão de display | 5792 / 5694 | Oferta observada. Falta DisplayControl.nativeGetHdrOutputConversionSupport |
| Rede | 7134 / 7035 | Resolução do módulo de rede |
| Tethering | 7160 / 7092 | Resolução do módulo de rede na partida da operação |

Em separado, PackageManager.java r1 3243 e SystemServer.java 1596–1599 condicionam consumer_ir a android.hardware.consumerir. O teste offline do SystemConfig fixado não encontrou a feature nas classes normal e low RAM. Nenhuma oferta nos dois logs. Não fazer a composição visual ler XML antecipadamente para produzir o manifesto. Não atribuir ganho às cinco falhas. Para D preservar A0 e classificar separadamente por operação.

Evidence-run 20/12. Cinco testes locais 171119.M6OvKMBB, leitura histórica 171120.h5YKgvep. Controle negativo 171218.Nr0F5jlQ com saída 1 para as duas sessões antigas sem plano de donos, continuou depois da primeira. Formatação 171134.oRvV6GH8, teste offline do perfil 171135.FxU7ahqj, 735 aprovados e 17 ignorados em 171316.oQbtlKuf, Clippy com e sem keystore 171318.pqe5NYCO e 171324.O8t9wsYz.

## G11.5 · Conversão HDR na prontidão de display

20/12 · 76bd65b4, managed.stderr:8140–8150, PID 95875. Android 15 r1 SystemServer.java:2931 chama DisplayManagerService.java:794,2331,2521,3480 e DisplayControl.java:41,145. O método nativo ()Z não estava registrado. A consulta global do adaptador canônico declara ausência de conversão no perfil SDR (display_device.cpp sem tipos HDR, android_window.swift com bgra8Unorm). A referência com_android_server_display_DisplayControl.cpp consulta SurfaceComposerClient. A resposta local independe de token, não cria display nem toca no Java. Nenhum método de conversão oferecido. QuickCore continua separado.

A receita python3 tests/differential/link-window-manager.py SAIDA --audio-policy target/m05-window-manager/layer-profile/system/lib64 --canonical-runtime usa o nome do lock no diretório layer-profile para a implantação. single_owner.py lê o mesmo nome. A0 permanece em libandroid_servers-audio-policy-canonical.so. O novo arquivo -canonical-sdr.so tem 794088 bytes, SHA-256 173ea515606c33d8aa048eadf7ebd147cbfe525be9512cd6d368c122b36d5090. Janela RX de arquivo 3f300 + 40f60 e RELRO 80000..88000. Mac ARM64, NDK do projeto, Android 15. Reproduzido 8fe6e77e antes da mudança em run-20261220-173939.EtYMsQ3Y. A primeira ligação com lock antigo recusou o hash (174016.Eq0K3TLj). Nova ligação 174038.BZpfuwyN, readelf 174046.uAvahqN7, single_owner 174046.37f6bC1r sem duplicações ou imports pendentes. Auditoria 174117.VRHp9BbF conferiu ELF64 AArch64, páginas 16 KiB, W^X, inclusão do nome JNI, 690 símbolos definidos, 397 indefinidos e 53 NEEDED idênticos. Receitas anteriores de áudio e visual preservaram os digests em 174128.IZ2Ed4tH e 174148.KHjcX2Vu com avisos de upstream. Release keystore 741 aprovados e 17 ignorados (174127.V9V5MRb3), Clippy nos dois perfis 174201.P35TBQnC e 174208.Fs40uyB6. Em D verificar a continuação de systemReady e os erros seguintes.

## G11.6 · Propriedades sem HAL térmica

20/12 · Referência 76bd65b4, PID 95875. HardwarePropertiesManagerService falhou antes de addService por falta de nativeInit. ThermalManagerService registrou ausência da HAL após tentar 2.0, 1.1 e 1.0. Android 15 r1, SystemServer.java:2342–2349, HardwarePropertiesManagerService.java:52–104,169–192. AppOps, pacote, usuário, proprietário, DEVICE_POWER e VR permanecem sob decisão original em Java. O adaptador do processo gerenciado registra ausência de HAL no construtor. Para consulta autorizada, segue com_android_server_HardwarePropertiesManagerService.cpp:146,193–199,303–310,317–327. Sem conexão ou leitura de sensores do host. Coleções vazias tipadas em vez de valores físicos inventados. CpuUsageInfo só é resolvida na consulta de CPU. Sem referência global, sem limpeza de exceções. Outro contrato é a notificação thermalservice. QuickCore não adquire hardware_properties.

A receita canônica da G11.5 agora entrega libandroid_servers-audio-policy-canonical-hosted.so, SHA-256 06b555c75963426c5856a0503437451597dae81dc7b73714318caf1ab9d41acc, 796864 bytes, RX 3f5d0 + 41490 e RELRO 80000..88000. A0 preservada. Plano de 13 componentes, exigindo uma oferta do PID gerenciado para hardware_properties. Em D confrontar recusa ao app normal, resposta ao chamador autorizado, presença da oferta, ausência de dados físicos e preservação das falhas posteriores.

Mac ARM64, NDK 28.2.13676358. Logs run-20261220-174337.zgfSoBQT recusou a ligação com declaração local em JNI_OnLoad. Declaração movida ao namespace android e verificada pelo linker. 174357.V0nuwB3X recusou o digest antigo. 174409.h6yhV9B1 seis testes offline de donos, 174409.rATBBhSP rustfmt. 174417.tRVCc6ER religação com lock atualizado, 174425.RI9tXOTD comparou as quatro assinaturas com o JNI r1 e preservou o conjunto dinâmico do build 55, ELF64, W^X e 16 KiB. 174425.jGalfINl sem duplicação ou import pendente. Release keystore 741 aprovados e 17 ignorados 174434.7mvlw4HG, Clippy nos dois perfis 174502.rdbSidtf e 174508.fDYLxIaD.

## G11.7 · Declaração de altitude

20/12 · 76bd65b4. O PID 95875 tentou oferecer android.frameworks.location.altitude.IAltitudeService/default. A falha em SystemServer.java:2212 é IllegalArgumentException de VINTF em IServiceManager.addService, disparada por AltitudeService.java:107. Frameworks/base services/manifest_services.xml r1 inclui altitude v2 e o controle de vibração. Só altitude entra no inventário gerenciado ao lado de IStats e keystore2. O QuickCore direto segue com framework sem HAL, vendor inalterado. Nenhum acesso a localização ou sensor é adquirido pela declaração. A resolução já existente de publicacoes-g10.tsv associa SERVICE_NAME à classe correta. O plano dos dois regimes gerenciados exige um único PID para 14 componentes entre ativos e omissões. Sem alteração dos contadores históricos de oferta.

Mac ARM64 release, logs run-20261220-174642.4nGPqQIj (7 controles, inclusive oferta faltante, duplicada e PID incorreto), 174642.ewWFTm0I (rustfmt), 174642.kA43adOI (742 passaram, 17 ignorados), 174710.30kx6VNT e 174716.2esWtPp1 (Clippy com e sem keystore), 174735.STMFp3g0 (XML extraído idêntico ao primeiro HAL do arquivo r1 por digest e árvore). Teste local de composição exige os três elementos únicos, recusa envelope incompleto e exclui vibração e alocador. Verificar em D a ausência do erro após a oferta.

## G11.8 · Resolução dos módulos de rede

20/12 · 76bd65b4, PID 95875. managed.stderr:9700–9705 e 9729–9734. O carregamento de service-connectivity.jar e das duas bibliotecas JNI não fornece os serviços que SystemServer.java:3192,3201 pede. [NetworkStackClient.java](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/net/java/android/net/NetworkStackClient.java#229) e [ConnectivityModuleConnector.java](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/net/java/android/net/ConnectivityModuleConnector.java#151) resolvem primeiro a variante .InProcess para SYSTEM_UID e depois a ação base para NETWORK_STACK_UID com permissão de módulo. A falha ocorre antes do vínculo. O APEX de tethering da sessão contém ServiceConnectivityResources.apk. A inspeção local visitou 13 pacotes e 36 ações de serviço. Nenhuma candidata a android.net.INetworkStackConnector ou android.net.ITetheringConnector em nenhuma das duas formas. Controle positivo da ação SdkSandboxService preservado. O teste exige nova revisão se aparecer um candidato. Sem varredura no boot.

SystemServiceRegistry.java:457–463 cria [TetheringManager.java](https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/Tethering/common/TetheringLib/src/android/net/TetheringManager.java#284) com fornecedor Binder. Se ausente, a thread repete a consulta a cada 200 ms até receber um Binder, inclusive depois de interrupção (75,328–344). Uma simples declaração de ausência mantém o custo medido na AET-168. Em SystemServer e Hybrid a oferta manual de um nome não resolve o Intent e deixa o BOOT FAILURE. Preservar as duas reprovações. Exigir pacote autêntico coerente com a imagem, UID, permissões, autorização de vínculo e isolamento antes de admitir o módulo. AET-170(b) muda XML, não fornece o serviço. QuickCore não deve iniciar os módulos por essa dependência do SystemServer. Investigar consumidores de callbacks antes de propor uma transferência. Sem ganho atribuído.

Mac ARM64, release. Logs run-20261220-175044.bvqAJII2, 175044.Fog1FNxE (cargo test --release --features keystore --lib installed_permission_profile_matches_counter_checks -- --ignored --nocapture), 175115.OlUGsuFD (742 aprovados e 17 ignorados), 175118.znV1iHMp e 175129.WqB5YkPZ. Formatação e Clippy nos dois perfis limpos.

## G11.9 · Fim da leitura de despertares

20/12 · A referência 205710, managed.stderr:806, perdeu BatteryStats_wakeupReason por UnsatisfiedLinkError. Android 15 r1, services/core/jni/com_android_server_am_BatteryStatsService.cpp:127–195,349 usa suspend_control e preserva NullPointerException para buffer nulo. Em BatteryStatsService.java:2734–2802, bytes negativos encerram a leitura, zero publica unknown e repete. Sem fonte de suspend Android, o registro único de rails do perfil canônico sinaliza fim e registra o motivo. Evita o semáforo permanente cogitado na AET-168. Sem toque nos bloqueadores IOKit, no QuickCore ou nas receitas históricas.

Mac ARM64, evidências run-20261220-* locais. O pin antigo recusou a alteração (180220.m6gGFoTO), reconstrução canônica 180237.yR6qEsdQ, ELF 180246.IyyRgiKK e proprietários 180246.VppoyK92. Assinatura r1 única, RX 3f6b0+41520, RELRO 80000–88000, páginas 16 KiB, W^X, mesmos 690 símbolos definidos, 397 importados e 53 dependências, resolução sem lacunas. Release keystore 180255.IC46Kwjm 744 passaram e 18 ignorados, Clippy com e sem keystore 180321.iKI9NvX6 e 180326.0rt57JVp. D deve confirmar uma única saída normal sem evento nem repetição, exceção para nulo e ausência da falha nos regimes gerenciados. A coleta original continua reprovada.

## G11.10 · Observador de captura externa

20/12 · 205710 managed.stderr:4615, Thread-4 sem ExternalCaptureStateTracker.connect. audio.stderr registra PID 10281 nos nós 1 e 2. Em r1 DefaultHalFactory.java:45 constrói o observador mesmo sem HAL. ExternalCaptureStateTracker.java:33–108 assume captura enquanto aguarda o primeiro estado. O semáforo só libera nova tentativa após morte. AudioSystem.cpp:2641–2691 informa morte também na falha de registro. Um retorno vazio ou uma recusa contínua não satisfaz esse consumidor.

O link canônico seleciona o Listener, connect e tabela originais de frameworks/base services/core/jni e a declaração r1 AudioSystem.h:698–719 de frameworks/av (SHA-256 fixados na receita). A VM existente fornece o ambiente de cada thread. A falha de referência global propaga antes de chamar a política. AIDL 95, AudioPolicyInterfaceImpl.cpp:2348 e CaptureStateNotifier.cpp:31–63. Um listener por domínio, PID não nulo, UID e contexto system_server, objeto validado, retenção e notificação de morte no dono. A duplicata recebe erro em vez de abortar o dono. O estado inicial false segue AudioPolicyService.cpp:228, sem produtor de captura admitido. A introdução de uma rota de gravação exige implementar as notificações antes de admiti-la. Nenhum acesso ao microfone, HAL ou autorização de reconhecimento.

Mac ARM64, run-20261220-180501.KAcXMWVr (pin e aviso de linkage corrigido), 180521.nhlaCpuV (pin anterior recusado), 180552.QAKC6SjN (relink), 180602.ajPquizY (ELF, W^X, páginas 16 KiB e delta único de importação registerSoundTriggerCaptureStateListener na libaudioclient já autenticada), 180602.ggya7edV (resolução e dono). RX 3fb00+418a0, RELRO 80000–88000. Formatação 180614.58nO6PAT, 745 unitários passaram e 18 ignorados 180614.9gokR86N, Clippy release nos dois perfis 180644.BBLHnUXF e 180650.PmMdCzhm. Em D conferir aquisição única, ausência de reconexão em laço, morte, tentativa duplicada e revogação. Coleta original reprovada.

Próxima exceção independente em managed.stderr:6449. AudioService.java:1632 agenda carga incondicional na prontidão. A opção de toque em 6470 só controla reprodução. SoundEffectsHelper.java:176–199 cria SoundPool antes de procurar assets. Falta libsoundpool.so. AET-153 deve tratar a cadeia inteira, sem biblioteca avulsa nem resposta de sucesso sintética.

## G11.11 · Assinatura de eventos de dispositivos

20/12 · Referência 205710, managed.stderr:7162. UEventObserver.java:186 chama android_os_UEventObserver.cpp:38, que lança RuntimeException se uevent_init falhar. Android 15 r1 hardware/libhardware_legacy/uevent.c:43–92, Apache 2.0. O ELF AArch64 do perfil b8888ea82ba51669 confirma socket(16,2,15), tentativa de SO_RCVBUFFORCE, bind de 12 bytes e espera por POLLIN. Não é o caminho CLOEXEC de libcutils. run-20261220-184411.VHvsu7wY e 184411.gxZCncCH. Sem biblioteca nova.

O domínio Binder SystemServer pode abrir uma assinatura na tabela existente. Aceita somente porta do próprio processo e todos os grupos na sessão vazia. Sem CAP_NET_ADMIN a opção de força retorna EPERM. Poll nativo preserva prazo, sinais e demais descritores sem registrar dispositivo do Mac. Nenhum evento sintético, thread adicional ou efeito no QuickCore. Revogação pelo fechamento do descritor. Perfis sem principal e demais domínios continuam sem a família. Reavaliar ao admitir o primeiro produtor real.

Mac ARM64, rustfmt 184451.orKyCrur, 761 unitários, 18 ignorados 184451.ydCPMG6m, Clippy release com e sem keystore 184518.f7Cb3b51 e 184525.NFbVhWCi. Em D verificar nativeSetup, ausência de espera ativa, fechamento e ADR 084.

## G11.12a · Seletor de contabilidade e sincronização

20/12 · 205710, managed.stderr:7393–7415. MobileDataStatsHandler perde a troca antes da sincronização. Android 15 r1 packages/modules/Connectivity, NetworkStatsFactory.java:181–217 pede a troca e só então lê a vista inativa. BpfNetMaps.java:122–123,746–770 alterna 0 e 1. BpfMap.java:266 e BpfUtils.h:61–78 fazem a barreira por fechamento. ELF do consumidor 95dfd7ccf0bcf393, instruções 53ec–5414. Auditorias run-20261220-184634.UxpCQPKB e 184634.tmPdRuMR.

O Lease já mantém o seletor e serializa o acesso. No perfil sem tráfego IP nem programas de pacotes admite A e B e preserva a recusa de seletor inválido. Apenas SystemServer com configuração gravável recebe um descritor virtual para a forma de sincronização observada. Ao fechar fora do lock de descritores, a leitura da geração no netd aguarda todas as mutações anteriores. Ausência do proprietário propaga erro. Sem PF_KEY do Mac ou novos contadores. Rever com o primeiro produtor de pacotes.

Mac ARM64 release, rustfmt 184712.lrM5TZL5, 763 unitários e 18 ignorados 184713.oYBklgvk, Clippy com e sem keystore 184739.s57T1EbS e 184745.STZsgAqC. Resta a abertura da vista de leitura do JNI.

## G11.12b · Leitores nativos de estatísticas

20/12 · Android 15 r1 packages/modules/Connectivity, service-t/native/libs/libnetworkstats/BpfNetworkStats.cpp:43–49,194–235 e BpfMap.h:62–86,260–273. JNI abre a configuração e estatísticas de interface por BpfMapRO. A e B usam BpfMap. clear termina com ENOENT na primeira chave ausente. O ELF 8ce7fb83ffb775ef já admitido confirma flags 8 na configuração (23188–231bc) e 0 nos dois mapas (23264). run-20261220-184935.WncKkGBw e 184935.K4RQYU50. Sem essa abertura, abortOnMismatch reprovaria o processo após o seletor.

Modo de abertura imutável no Handle compartilhado por dup. Somente os três consumidores identificados recebem leitura direta. Recusa de escrita, de promoção por lock e de uso como escritor da barreira. Preservada exclusividade do escritor Java. As vistas vazias de medição continuam sem registros. Perfil sem IP. Mac ARM64 release, rustfmt 184936.6VPfZMQm, 764 unitários e 18 ignorados 184936.Rp2Xc1HU, Clippy 185004.WzdGsnfp e 185010.mOraXG8l. Em D acompanhar seleção, leitura, limpeza e retorno ao handler.

## G11.13 · Namespace nativo do AppSearch

20/12 · 205710 managed.stderr:173,8871,8920,8938,8957,8960,8974. O classloader conhece libicing.so. O primeiro initialize não a encontra e o segundo falha ao reinicializar a mesma classe. SystemServer.java r1:2972 inicia o módulo. Em packages/modules/AppSearch, AppSearchManagerService.java:2224–2254 e AppSearchUserInstanceManager.java:102,208–230 criam a instância no CE de cada usuário sob demanda. O servidor da sessão já recebe o JAR com companions.

Extração local de system.img fixada sem boot. run-20261220-185056.z3xZyPz1 e 185059.zOOAtUCl, 185059.fqN6hUS3, 185059.V5RMC4FM, 185059.kabQQwqV. libicing.so ARM64 d350a9524fa84a9c com RX 38000+1427a0, RELRO 17c000–184000 e alinhamento 16 KiB. ICU, log, z, libc, m e dl do perfil. libc++ e protobuf lite idênticos a objetos locais. Três rótulos system_file confirmados em 185445.TlG8GN09, 185445.rlR07hLQ e 185445.5pBY0LNa. Exigir principal SystemServer e acesso de arquivo pela política. Publicar as três bibliotecas imutáveis do mesmo payload no namespace gerenciado. Carregamento pelo classloader do consumidor, sem índice antecipado ou concessão ao APK. Não redistribuir binários.

Mac ARM64. python3 -I tests/differential/prepare-appsearch.py em 185318.3gdn8Nbu e 185321.V3bNsNAM, provisionamento e reuso. 185324.I4tCVKpo e 185503.8ZYARFX3, 764 unitários e 18 ignorados. 185351.qPJ9CeiG, 185356.T39g2coL e após política 185530.iEaKsZOs, 185536.TFJ2slao Clippy release nos dois perfis. 185445.Fk5iufop controle offline da CLI verifica os três arquivos, digest errado, RELRO e recusa sem autoridade. Pendentes em D o carregamento, armazenamento, isolamento e encerramento reais.

## G11.12c · Estatísticas sem upstream

20/12 · Referência G12.4ai com 78, auditoria 185934.ElytLO6y e 190001.mywkAtW4. Lote 20261220-220034-picker-reference, 190034.rR8dob6T, falha antes do toque. managed.stderr 6374–6388 e netd.stderr 3 mostram a primeira exceção fatal da thread principal na fase 550 após liberar a troca dos mapas. INetd 14 chegava ao caminho de operação ausente.

INetd.aidl, NetdNativeService.cpp 458–468, TetherController.cpp getTetherStats e NetworkStatsService.java 3314–3338 de r1. Sem interface IP admitida desde o início, nenhum upstream a enumerar. Devolver vetor vazio não nulo ao solicitante síncrono autenticado. Reavaliar antes de admitir IP ou histórico de upstream. Sem coleta do host. Rustfmt 190149.5DGbwB5Z, netd 17/17 qcCp1mpN, Clippy nos dois perfis 190214.7tFJLs3Y e 190220.tR6rjOHT, auditoria 190224.dFWSwYbe. Recoleta 190355.976CAN08, lote 220356, atingiu fase 600, falhou em fstatfs 44, fd 287, antes da janela. Persistem AS.SfxWorker, Network Stack e Tethering. Nenhum aceite.

## G11.13a · Montagem do AppSearch

20/12 · A coleta com diagnóstico temporário de fstatfs no binário de auditoria (190430.KxsOhI47, 190449.Oa9CHdL5, 220449-picker-reference) confirmou fd 288 em /apex/com.android.appsearch/lib64/libicing.so. O snapshot só listava o diretório. Diagnóstico removido. AVD dedicado iniciado, conferido com reference.sh check --hashes e encerrado (190548.B82A51qb, 190609.PTmwOQzI, 190643.Z2H8vlLE). Coleta 190632.9dsI2aSu com sha256sum e aether-ref fs-info em cada um dos três ELF de appsearch-native.lock. Caminhos e hashes idênticos ao manifesto. Mesma resposta de 120 bytes nos três, preservada em tests/differential/appsearch-fs.txt. Recolher se mudar a referência. Publicação só após autenticação do arquivo no perfil gerenciado, sem sondar o host ou criar nova autoridade. Controle de recusa offline 190807.vIqh3CHT.

Auditoria 190643.tToFas07. Lote 20261220-220708-picker-reference, 190708.iXxcKBoc, BLOQUEADO por screen_locked=1 no preview.stdout. Sem toque. Icing carregou mas managed.stderr 8794 registra EBADF em mmap de CreateUriMapper. A inicialização do índice e a equivalência seguem pendentes.

## G11.13b · Índices materializados do Icing

20/12 · Inspeção do lote 220708 e do volume CE, persistent_hash_map.b com 65536 bytes, .e e .k com 24, usuário e grupo system, 0600 system_data_file. Em external/icing android-15.0.0_r1, document-store.cc 208–238 e 718, persistent-hash-map.cc 352–400, file-backed-vector.h 922–933, filesystem.cc 334 e memory-mapped-file.cc 186–196 e 326–360. A geração de buckets faz mmap compartilhado e MS_SYNC. O perfil anterior só admitia WAL. Sem nova concessão para APK, artd ou QuickCore.

Composição de teste m03 com APEX verificado e volume autenticado habilita somente os quatro arquivos do URI mapper. Descritor RW, política, identidade, vínculo no diretório e escritor exclusivo revalidados. Pinos de WAL e de Icing independentes, revogação no último fragmento. MS_SYNC só para intervalo materializado contido numa visão de Icing. Sem permissão de execução. Restam pré-mapeamento de .m e integração. Falha de compilação 191244.t5QrYT9s por argumento adicional da fixture artd, corrigida. Rustfmt 191302.AO5T3adM, 10/10 casos index_ em 191302.NgDe9WL3, Clippy dos dois perfis 191325.OV62ybDg e 191330.ub1QFv76. Não avalia inicialização completa.

## G11.13c · Cabeçalho sob demanda

20/12 · Em external/icing r1, persistent-hash-map.h 105–106, persistent-hash-map.cc 393–400 e memory-mapped-file.cc 141–165 e 281–299, o arquivo .m é mapeado vazio antes do append dos 32 bytes. Somente esse inode e essa extensão admitem a espera. A página Darwin fica PROT_NONE e não pode ser substituída, sincronizada ou liberada via mprotect. O write autenticado mantém a ordem de bloqueios SPACE e FILES. Só a confirmação de tamanho e da identidade habilita leitura e escrita. Nenhuma extensão artificial do arquivo, cópia ou nova thread.

Rustfmt 191529.btDKuJJt, testes index_ 191529.lGgNFMaJ 11/11, Clippy 191554.QIw185a8 e 191600.q2jZQutL. Na fixture vazia confirmar tamanho zero, descartar uma das duas vistas, fechar o descritor, recusar outro inode e 16 bytes, conferir 16 + 16, leitura, MS_SYNC e bloqueio de truncamento até a última retirada. O teste não exercita o processo gerenciado completo. Ainda faltam os demais consumidores e a verificação de boot.

## G11.14 · Oferta, limpeza e falha de thread

20/12 · Na referência 220708 a declaração visual passa a ter três associações adicionais no modelo para sessões futuras. AudioService.java 1063 oferece audio. NetworkStatsServiceInitializer.java 47–54 e 74–81 oferece netstats em r1 a partir de T. AppSearchModule.java 90–95 delega a AppSearchManagerService.java 210–211, que oferece app_search (Context.java 6275). O componente B2 continua o mesmo. A ausência de nome na matriz histórica não descreve essa publicação indireta. Na linha 347 em diante o desbloqueio agenda limpeza se o diretório existe. Nenhuma dessas constatações instala um serviço na partida do QuickCore.

192412.k9yon5zT, donos_g11.py --observe-only, activity-2ead191bc1d605e1e956db446b3b2750. Ofertas únicas no PID 30165. Network Stack e Tethering falharam em managed.stderr 6878 e 6904. Limpeza de pacotes do AppSearch falhou em 9082 na thread 150. batch.fatal localizou exceções não capturadas em managed.stderr 6352 (SoundPool) e activity-probe.stderr 417 (queued-work-looper). Lote antigo bloqueado, sem aprovação retroativa. Modo de comparação rejeita falhas e manifestos antigos. Em D combinar com estado do lote, disponibilidade e aquisição. Mac ARM64, 192347.YjbRwhii rustfmt e tIO6WFqo 5/5, Clippy 192411.40CExt3i e 192417.1NDG11Pf, 192412.j8APxWte 8/8 Python.

## G11.13d · Crescimento e reabertura do índice

20/12 · external/icing r1 filesystem.cc 334–356, memory-mapped-file.cc 272–295 e file-backed-vector.h 913–932. O auxiliar OpenForAppend reabre com O_RDWR | O_CREAT e faz SEEK_END explícito. Em arquivo de teste de 24 bytes reproduzir o crescimento por páginas até 65536 e preservar a vista de buckets enquanto se cresce o cabeçalho vazio em outra abertura. Confirmar separadamente MS_SYNC, bloqueio de truncamento e leitura dos bytes gravados após retirar as duas vistas e renovar a geração. Os marcadores são próprios do teste, sem inferir validade de checksums do Icing.

Mac ARM64 release keystore em ~/.local/share/aether-context-tools/logs/run-20261220-194528.ZKQz2QEn, 3/3 search_index_ incluindo o controle anterior com O_APPEND. Clippy em 194553.zU7KbBPz passou. Sem prova de limpeza de AppSearch.

## G11.13e · Escrita no final do volume

20/12 · O limite anterior usava a posição do descritor, inclusive no modo O_APPEND. Darwin em 194542.jfuJMxL2 produziu CB com pwrite no offset zero sobre AB. O [contrato Linux](https://man7.org/linux/man-pages/man2/pread.2.html) apenda e mantém a posição. A autorização APPEND continua separada de WRITE. Conferir o tamanho do inode aberto apenas no modo de acréscimo. No pwrite correspondente, usar a operação atômica de append do hospedeiro e restaurar o cursor sob o bloqueio dos descritores privados. O limite é verificado antes da escrita, sem reserva de espaço contra escritores de outros processos. O Icing r1 usa SEEK_END, ver G11.13d.

Mac ARM64, ~/.local/share/aether-context-tools/logs/run-20261220-194703.mx1a6Gp9 (101, EFBIG indevido), após correção 194746.LgRmHehz (1/1), 194827.ADfimC1U (42/42 descritores), 194827.OX5TWVPK e 194841.EkKQ8tlk (Clippy release com e sem keystore). Android 15 ARM64 16 KiB dedicado, NDK r28c API 35, 194925.FBJDz0qF, 195004.QZJJHkai (hashes), 195051.ykd5ixhr e 195057.F0xcH9Sh. Em 20261220-225051-7edc89135d, ELF dfa8f7f33dbae4f252dd46e839cf739e1e816f3397b32287720b3a4a8d4274fc. O resultado abc com posição zero, abcd com posição 4 e zbcd no descritor normal confere com o modelo local. Limpeza e parada confirmadas. [Reprodução](../../../tests/differential/README.md). Sem equivalência integrada de APK ou índice.

## G11.15 · Vínculo do processo nas séries

20/12 · A partir de G12.2aj, o executor preserva o PID da CLI que criou e lê o PID do aplicativo no relatório. Mesmo nome e versão não bastam para G. Cruzar o primeiro despacho activity 25 com a geração de oferta, o PID e o papel. S e H exigem G11.14, inclusive os valores dos motivos de omissão e nenhuma falha capturada pelo SystemServer. Q exige retirada pelo Core, sem managed.spawn ou log do servidor, e cada oferta direta no PID da CLI. O perfil filtrado de Profile::offers orienta só a conferência dos nomes, sem conceder serviços ou disparar aquisições. O controle de fatalidade segue em batch.run. Mesmo uma série utilizável não comprova equivalência dos contratos.

Mac ARM64 em ~/.local/share/aether-context-tools/logs/run-20261220-200128.R0E0OKDc e 200128.f4fjnezo, testes sintéticos de séries 5/5 e donos 10/10. 200128.0QOCsW5E releu Counter 683ed266 com PID observado 20784 e aplicativo 20800. Alterar uma das identidades recusa a prova. Não era uma execução --bench. Com o controle de motivo presente mas divergente, 200143.Gg6RJVFA e 200143.UASsygzU, 5/5 e 10/10. Nenhum ganho atribuído.

## G11.8a · Origem dos callbacks de tethering

20/12 · SystemServer.java r1 2720–2723 inicia [RebootReadinessManagerService](https://android.googlesource.com/platform/packages/modules/Scheduling/+/android-15.0.0_r1/service/java/com/android/server/scheduling/RebootReadinessManagerService.java) 167–171,231–233,395. O número de clientes bloqueia a avaliação de reinício. NetworkStatsServiceInitializer.java 66–70 chama systemReady em 550. NetworkStatsService.java 1047–1049,1200–1202,2235–2245 registra onUpstreamChanged para contabilização e desfaz o registro no encerramento. TetheringManager.java 284–308,1344–1467 enfileira inclusive um callback próprio. A inscrição local não garante que o conector tenha recebido a operação.

Mac ARM64 run-20261220-202211.QwvrxS7V, cruzamento de managed.spawn, managed.stderr, binder_count e service_inventory. G5 1290ddff PID 45425 linhas 4594–4595,6004,9841. G9 cb8f031a PID 65615 linhas 4556–4557,5966,9802. G10 4d0fad19 PID 18500 linhas 4842–4843,6249,10399. Ofertas únicas netstats e reboot_readiness, nenhum primeiro despacho nelas, nenhuma oferta tethering, 41,42,313 consultas sem objeto pelo servidor. Sem atribuir cada consulta a uma thread ou classificar registro local como entrega. BOOT FAILURE mantido.

Manifesto após build 83 explicita o publicador da prontidão do reinício nos regimes gerenciados. Controle G rejeita antecipação dos três nomes no direto, sem transformar ligação estática em requisito de boot. Um pedido posterior precisa de evidência própria. 202327.yBte4kd3 rustfmt, 202327.wzFruZxN 10 testes, 202328.QIJCd75L 6 testes com casos negativos sintéticos, 202328.L3TLMiec 5 testes de regime, 202429.6JO5DSw9 e 202441.6Z48vvyp Clippy nos dois perfis. Sem boot ou transferência.

## G11.13f · Crescimento dos índices de namespaces e corpus

20/12 · Na referência explícita 213000.nLKS6Ohw (82a10749, build instrumentado 86), managed.stderr 9448–9451 registra EBADF em icing-mmapper.cc:70, falha de mapa em icing-dynamic-trie.cc:473 e de namespace_mapper em document-store.cc:417. Inspeção do volume encontrou key_mapper.h de 16384 bytes e .n/.x/.s vazios. AOSP external/icing android-15.0.0_r1, document-store.cc 101–102 e 510–528, dynamic-trie-key-mapper.h 198–222, icing-dynamic-trie.cc 421–475 e 507–526, icing-array-storage.cc 194–205 e 377–383 e icing-flash-bitmap.cc 32–37 e 114–137. Cada trie reparte 384 KiB em três vetores. Bitmap de exclusão em blocos de 4096 bytes com cabeçalho de 16, limitado a 8192 e 4096 bytes conforme os IDs. Sem liberar propriedades ou diretórios genéricos.

Reserva limitada com páginas ainda sem acesso até ftruncate do inode correto. Preservar pin, fragmentos, bloqueio de redução, proteções e sincronização. Controles locais de crescimento, reabertura e negativas. Clippy 214016.RA4IL93F apontou incompatibilidade com Rust 1.85, corrigida por resto inteiro. Mac ARM64, rustfmt 214141.Uoq5rtNY, cargo test --release --features keystore --lib 214141.pO919aDb (787 passaram, 22 ignorados), Clippy release --all-targets -D warnings com e sem keystore 214213.RZkaHSG3 e 214220.xErR9z4C. Nenhuma nova execução integrada. Verificar em D a progressão do AppSearch e a ausência de falhas fatais.

## G11.15a · Perfil de fachadas por build

20/12 · O build 88 oferece vibrator_manager (G10.3aj). O verificador check_bench da série G ainda aceitava somente oito nomes antigos, portanto rejeitaria o manifesto do novo build mesmo com todos os donos corretos. Extrair o número já validado do cabeçalho bench e exigir a nova fachada a partir do 88. Preservar leitura do perfil histórico até 87. Comparar cada nome declarado à oferta do PID do Core. Duplicata de geração, ausência de oferta, PID estranho e perfil divergente continuam falhando. Nenhuma mudança no runtime, medição ou critérios de aprovação. Em 221120.qWNrfqYA o controle de duplicata recebeu a recusa antecipada de service_inventory (ambiguous service generation); corrigida a expectativa da categoria. 221133.T6BAGeqP, 44 controles dos instrumentos aprovados.

## G11.10a · Biblioteca original para a referência gerenciada

20/12 · [Cadeia SoundPool](../153/referencia-soundpool.md). Android 15 r1, imagem autenticada reference.lock. libsoundpool.so é o único digest faltante na cadeia projetada de 225 pares namespace/objeto, 223 caminhos. 221227.hXHF6Qvl, nenhuma divergência ou DT_NEEDED ausente. 221537.O9JanID8, 111 imports da raiz com fornecedores, wrapper original de AFileDescriptor_getFd confirmado em 221603.YnefKl8L. Pin ELF, RX/RELRO e W^X no catálogo. Extração pela receita existente 221449.5NjSivKq 9/9, 120368 bytes. Seleção apenas em m03 para papel canônico gerenciado sob MEDIA_JNI com controle de perfil, sem exposição da biblioteca ao app ou QuickCore. 221616.QRe1mnNJ aprovou controle específico. Lote 221533.ukc8EPIx (795 testes e 25 ignorados) e Clippy 221645.d36MBfuD/221656.6BtQlAHE. A próxima coleta explícita deve confirmar carregamento, AS.SfxWorker e decodificação de amostra real, sem aceitar ausência de amostras como sucesso. M3 e M5 pendentes.

## G11.8b · Identidade dos módulos NetworkStack e Tethering

20/12 · A referência explícita 004526-76a428c565, managed.stderr 7074–7086 e 7101–7113, repete a falha de resolução antes de bind. Na imagem Android 15 ARM64 de páginas 16 KiB fixada por reference.lock, debugfs 221442.CwqFfOgq encontrou /system/priv-app/NetworkStackGoogle e com.google.android.tethering.capex. 221559.uYPMNXdM conferiu camadas CAPEX/APEX/ext4. O [instrumento offline](network_reference.py) 222155.s3iiNw5f reproduziu a extração e verificou hashes e assinaturas no SDK 36.1.0, API 35 (exit 0), após inspeção inicial 221637.my18i0fH. O SDK emitiu aviso de acesso JNI Java, sem alterar a política.

NetworkStackGoogle.apk, 1336234 bytes, com.google.android.networkstack, ação android.net.INetworkStackConnector. TetheringGoogle.apk, 1108208 bytes, com.google.android.networkstack.tethering, ação android.net.ITetheringConnector. Ambos usam Android 35, certificado e0d4bfd3…, sharedUserId android.uid.networkstack, processo com.android.networkstack.process e serviços exportados protegidos por MAINLINE_NETWORK_STACK. A guarda r1 ConnectivityModuleConnector resolve a variante InProcess para SYSTEM_UID ou a externa para NETWORK_STACK_UID (linhas 151–180, 216–237, 285–299). Os APKs não estavam no conjunto projetado de G11.8. A dependência real do SystemServer é resolver dois serviços autenticados no mesmo grupo de identidade e executar o vínculo.

Próxima investigação: comparar regras de app id, shared UID, contextos SELinux, namespace e política do zygote, grants de rede e chamadas dos callbacks antes de propor a composição. O perfil dos APKs visuais ordinários da AET-062 recusa shared UID; não reaproveitar essa admissão para um módulo privilegiado. Em S/H, só eventual perfil próprio da referência. Em QuickCore, depender do consumidor real e não do vínculo exigido pelo original. Manter a falha explícita enquanto não houver módulo admitido. Sem instalar/executar APK, conceder rede ou medir.

## G11.15b · Oferta de Clipboard na série G

20/12 · G10.2f acrescentou a fachada clipboard. O perfil do build 90 exige o nome e a oferta do PID direto, mantendo 87 e 88/89 conforme G11.15a. O verificador recusa plano incompleto, oferta ausente ou PID divergente. 222934.mDXtlCZz, 45 testes de instrumentação aprovados, incluindo os quatro casos de navegação. Não houve série G.
