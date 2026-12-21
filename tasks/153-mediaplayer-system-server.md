# AET-153 — Queda do SystemServer em `MediaPlayer.native_setup`

**Estado:** investigação concluída (18/12, fase 1), plano registrado abaixo, implementação não iniciada. Achado durante as medidas da [AET-152](152-latencia-de-interacao.md#build-49--lote-1-apresentação). Frente ativa por decisão do mantenedor (18/12), ligada ao catálogo da [AET-154](154-catalogo-de-compatibilidade.md): Fossify Music Player e AOSP Music dependem do mesmo contrato.

## Fato observado (18/12/2026, build 49 com `counter-audit`)

- **Sessão:** lote `target/differential/suites/aet118/20261218-192510-0f914b3171`, fixado com `.keep`. Counter com 30 cliques, interrompido no 18º.
- **Erro** (`managed.stderr`, thread 20 do SystemServer, a `BackgroundThread`): `JNI DETECTED ERROR IN APPLICATION: fid == null in call to GetLongField from void android.media.MediaPlayer.native_setup(java.lang.Object, android.os.Parcel, int)`.
- **Syscall:** logo depois, a camada Linux recusou a syscall 121 (`sched_getparam` no ARM64) como fora do contrato. O SystemServer parou, e o executor registrou `storage.revoked` e `SystemServer did not survive installation`.
- **Momento:** 12,7 s depois do início do SystemServer reaproveitado. A mesma thread repetia `StorageManagerService: storaged not found; trying again` a cada segundo.
- **Frequência:** 1 em 25 sessões de clique do dia. Nenhuma ocorrência anterior nos lotes guardados.

## Leitura e hipóteses

- **Contrato:** o perfil de áudio do M05 não autoriza reprodução (ADRs 037 e 071). ~~Um `MediaPlayer` no SystemServer está fora do contrato.~~ Corrigido pela investigação abaixo: criar o `MediaPlayer` é contrato Android normal (o som de carga). O perfil deve recusar a reprodução de forma coerente, não derrubar o processo.
- **Hipótese H1** (a demonstrar): `fid == null` indica que `MediaPlayer.native_init` não preencheu `fields.context`. A classe teria sido inicializada sem o JNI correspondente.
- **Hipótese H2:** um serviço do SystemServer agendado na `BackgroundThread` cria o player. Candidatos a conferir: efeitos sonoros, notificação e USB.
- **Questão aberta:** a syscall 121 vem do caminho de aborto do ART ou do próprio `MediaPlayer`.

## Investigação (18/12/2026, só leitura)

Fontes: lote fixado acima, `pmset -g log` do host, DEX do `services.jar` e do `framework.jar` fixados (digests em `tests/differential/m03.rs`), lidos com `dexdump` do build-tools 35.0.0, e AOSP `android-15.0.0_r1` ([android_media_MediaPlayer.cpp](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/media/jni/android_media_MediaPlayer.cpp), [IMediaDeathNotifier.cpp](https://android.googlesource.com/platform/frameworks/av/+/refs/tags/android-15.0.0_r1/media/libmedia/IMediaDeathNotifier.cpp)). Leitura de código não é teste diferencial.

**Fatos medidos.**

- **Gatilho: o carregador do Mac.** O `pmset` registra `Using Batt` às 16:25:20 locais e `Using AC` com `chimeOnAttach` às 16:25:23. São 19:25:23 no relógio UTC do convidado, e a queda vem às 19:25:24,070. Às 19:25:23,878 o `EntropyMixer` atende um broadcast, e ele só escuta `POWER_CONNECTED`, `POWER_DISCONNECTED`, `SHUTDOWN` e `REBOOT`. O serviço de saúde do Aether repassa ao convidado as mudanças de alimentação do host (`kIOPSNotifyAnyPowerSource`, `src/platforms/macos/power_source.rs`).
- **Raridade:** das 102 sessões guardadas desde 17/12, só esta cria um `MediaPlayer` no SystemServer, e só ela recusa a syscall 121. A queda não é aleatória: depende de ligar o carregador durante a sessão.
- **Thread 20 é a `BackgroundThread`:** `StorageManagerService.connectStoraged` repete nela via `BackgroundThread.getHandler()`.

**Leitura de código.**

- **Cadeia:**
  1. `BatteryService` repassa a mudança.
  2. `PowerManagerService` chama `Notifier.showWiredChargingStarted`, depois `playChargingStartedFeedback`.
  3. O `mBackgroundExecutor` do `Notifier` é `BackgroundThread.getExecutor()`, passado por `PowerManagerService$Injector.createNotifier`.
  4. Na `BackgroundThread`, `lambda$playChargingStartedFeedback$8` lê `charging_started_sound` e chama `RingtoneManager.getRingtone(...)` e `Ringtone.play()`.
  5. O `Ringtone` cria um `MediaPlayer` e chega a `native_setup`.
  6. No Android de referência, esse é o som normal de carga, e não um caminho fora do contrato.
- **Outros criadores no SystemServer:**
  - `SoundEffectsHelper.onPlaySoundEffect` cria um `MediaPlayer` direto, mas roda na própria thread `AS.SfxWorker`;
  - `DockObserver` usa `Ringtone`.
- **`native_setup` r1:** `parcelForJavaObject(env, jAttributionSource)` e depois `setMediaPlayer`. São dois `GetLongField`: com `gParcelOffsets.mNativePtr`, do `libandroid_runtime`, e com `fields.context`, do `native_init`. O `<clinit>` do `MediaPlayer` chama `loadLibrary("media_jni")` e `native_init()`. O `JNI_OnLoad` do `libmedia_jni` registra tudo ou falha.
- **Duas cópias dos auxiliares de Binder:**
  - O SystemServer e o processo de app registram `android.os.Parcel` e `Binder` a partir de uma cópia compilada pelo Aether: `tests/fixtures/framework-probe/build-queue.sh` gera `libaether_system_server_binder_pool.so` e `libaether_activity_binder_pool.so` a partir de `android_os_Parcel.cpp` e `android_util_Binder.cpp`.
  - Essas bibliotecas exportam `parcelForJavaObject`, `ibinderForJavaObject` e `javaObjectForIBinder`.
  - O `libandroid_runtime.so` fixado também está carregado e exporta os mesmos símbolos, mas o `register_android_os_Parcel` dele nunca roda, então os offsets dele ficam nulos.
  - O `libmedia_jni.so` importa os quatro auxiliares (incluindo `createJavaParcelObject`) e tem o `libandroid_runtime.so` em `NEEDED`.
  - O nativeloader o carrega pelo namespace `system` (`Load libmedia_jni.so using system ns`), não pelo grupo do lançador.
- **Syscall 121:** coerente com o caminho de aborto do ART, que despeja as threads. O ADR 040 já viu o 121 depois de um aborto em 832da820. Não é causa.
- **Depois do `native_setup`:** `setDataSource` chama `getMediaPlayerService()`, que faz `waitForService("media.player")`. O perfil não publica `media.player` (ADR 063).

**Hipóteses.**

- **H4 (principal, a demonstrar):** o `libmedia_jni` liga `parcelForJavaObject` à cópia do `libandroid_runtime`, de offsets nulos. Daí o `fid == null`.
  - Se for isso, todo `MediaPlayer` em processo hospedado cai, inclusive em apps: Fossify Music Player, o `AudioPreview` do AOSP Music, `Ringtone` e `VideoView`.
  - Também cai todo JNI fixado que receba `Parcel` ou `IBinder` Java pelos auxiliares, carregado pelo namespace `system`.
- **H1 (secundária):** `fields.context` nulo. Fica improvável, porque o `<clinit>` sempre roda `native_init`, mas o instrumento distingue as duas.
- **H5:** depois da correção, `waitForService("media.player")` pode bloquear a `BackgroundThread` (o Watchdog vigia essa thread) ou retornar nulo. O comportamento esperado é o do Android sem serviço de mídia: `setDataSource` falha com `IOException`, o `Ringtone` registra a falha, e não toca nada nem cai.

## Plano (fase 2)

| Item | Comportamento atual | Esperado | Arquivos | Controles |
|---|---|---|---|---|
| P1 · instrumento | Sem prova de qual cópia o `libmedia_jni` usa | Em auditoria, `dladdr` do símbolo resolvido no namespace do `libmedia_jni` diz qual biblioteca atende cada auxiliar | sonda JNI da fixture de mídia (P3) | O mesmo instrumento no SystemServer e no app |
| P2 · gatilho determinístico | Só um carregador físico dispara a cadeia | Hook de teste no serviço de saúde, só em `counter-audit`, que alterna `chargerAcOnline` depois de N segundos. Fora da auditoria não existe | `src/subsystems/android/health/` | Sem o hook, o estado continua o do host |
| P3 · fixture `media` | Não existe | Sexto probe visual assinado pela autoridade local, que cria `MediaPlayer()`, chama `setDataSource` num arquivo próprio e informa o resultado na tela | `tests/fixtures/visual-probes/`, `signed.lock`, `verified.lock` | Hoje deve cair com `fid == null`. Depois, `IOException` coerente, sem som no host |
| P4 · dono único dos auxiliares | Duas definições, a do `libandroid_runtime` sem inicializar | Um único dono por processo. Alternativas: (a) tornar a biblioteca de Binder do Aether visível ao namespace `system`, sem cópia nova; (b) registrar `Parcel` e `Binder` pelo próprio `libandroid_runtime` fixado, com a VM já associada como no ADR 039, e retirar a cópia; (c) inicializar também os offsets do `libandroid_runtime` (descartada: dois donos de estado Binder) | `build-queue.sh`, `register_thread_pool.cpp`, carregamento no lançador | Matriz da AET-148, auditorias, P1 a P3, nenhum JNI ligado à cópia nula |
| P5 · `media.player` ausente | A demonstrar (H5) | Recusa coerente e imediata, sem espera indefinida e sem publicar serviço de mídia. Reprodução real fica para tarefa com autorização própria (ADR 071) | ServiceManager Rust, se H5 se confirmar | Watchdog sem disparo, `Ringtone` nulo, nenhum áudio no host |

**Ordem:** P1 e P3 juntos, depois P2. Implementar P4 só com o resultado de P1. P5 só se H5 se confirmar. Nada específico de app: a correção vale para todo JNI fixado que use os auxiliares de Binder.

**Reversão:** P2 e o instrumento de P1 existem só na auditoria. P4 volta ao carregamento atual em nova sessão.

## Início autorizado e investigação da multimídia (19/12)

O mantenedor autorizou o início da implementação nesta ordem:
1. JNI original de mídia;
2. criação do `MediaPlayer`;
3. reprodução controlada da queda do SystemServer;
4. contratos de reprodução, seguindo Host Native First e a integração operacional ao QGK.

Antes da arquitetura, investigar os backends nativos do macOS. Restrições:
- não portar toda a infraestrutura multimídia do Android;
- nada específico do Fossify Music Player;
- infraestrutura preparada sob demanda, com autoridade explícita e liberação quando não houver consumidor.

**Fatos (leitura de código e dos artefatos fixados).**

| Fato | Fonte | Consequência |
|---|---|---|
| A composição de produção só serve o fechamento do JNI de mídia quando existe `AETHER_TEST_MEDIA_JNI`, e só para o SystemServer de `audio-policy` | [m03.rs](../tests/differential/m03.rs), perto da linha 3211 | Variável de teste no caminho público (ADR 082, Q3 da AET-157). O app nunca recebe o JNI de mídia, daí o `library "libmedia_jni.so" not found` |
| Oito bibliotecas do fechamento não estão na imagem base e vêm de `target/m05-media`, extraídas por [extract-media-jni.sh](../tests/differential/extract-media-jni.sh) a partir de [media-jni.lock](../tests/differential/media-jni.lock) | Leitura | A produção precisa recebê-las do armazenamento verificado, com digest, e não de `target/` |
| O `libmedia_jni.so` fixado (`ade698b5…`) tem 52 entradas `NEEDED`. Entre elas: `libmedia`, `libaudioclient`, `libstagefright`, `libcodec2`, `libmedia_omx`, `libgui`, `libhwui`, `libcamera_client`, `libmtp`, `libsonivox`, `libmediadrm` e as interfaces HIDL e AIDL de DRM, CAS e tuner. Todas constam em [art-images.tsv](../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv) | `llvm-readelf -d` do NDK 29 | O JNI original carrega como está. Nenhuma biblioteca é reescrita |
| Desde o build 52, o `libandroid_runtime` original é o único dono de `Parcel` e `Binder` no SystemServer e nos apps ([AET-156](156-binder-jni-canonico.md)) | `single_owner.py`, oráculo do build 52 | A H4 (auxiliares ligados à cópia de offsets nulos) perde a causa estrutural. Falta a prova pela sonda P1 |
| Uso de mídia no catálogo, pela leitura dos tipos nos DEX dos APKs de `target/compat` | Varredura estática (19/12) | Dois contratos diferentes, abaixo |

Uso de mídia por app:

| Contrato | Apps do catálogo | Serviço Android envolvido |
|---|---|---|
| **C1 · `MediaPlayer`, `Ringtone`, `MediaMetadataRetriever`** | AOSP Music, DeskClock, Settings, Messaging, Gallery2, Dialer, Fossify Clock, Calendar, Contacts e File Manager (`Ringtone`), Open Camera, VLC (só `MediaPlayer`). Quase todos usam `MediaMetadataRetriever` | `media.player` (`IMediaPlayerService`, `IMediaPlayer` e `IMediaMetadataRetriever`) |
| **C2 · `MediaCodec` e `AudioTrack` (Media3/ExoPlayer)** | Fossify Music Player, AntennaPod, NewPipe, Wikipedia, LocalSend, Fossify Gallery | HAL Codec2 (`android.hardware.media.c2`), `media.audio_flinger` (`createTrack` e anel em memória compartilhada) |
| `SoundPool`, `ToneGenerator` | Camera2, Open Camera, VLC, Dialer | `AudioTrack` interno |

Consequência: começar pelo `MediaPlayer` está certo para o JNI, para o AOSP Music e para os toques. Mas isso **não** faz o Fossify Music Player tocar, porque ele usa o C2. Uma arquitetura que sirva só o C1 deixaria metade do catálogo de mídia de fora. Fazer o C2 só para o Fossify seria solução específica de app.

**Backends do macOS a avaliar (fase 1, antes da decisão).**

| Necessidade Android | Candidato no host | Observação |
|---|---|---|
| Saída PCM (`AudioTrack` → mixer) | Core Audio `AudioUnit` (`kAudioUnitSubType_DefaultOutput`) ou `AVAudioEngine` | Respeitar o ADR 071: sem trocar a saída padrão, sem mexer no volume global, um consumidor por aquisição |
| Decodificação de áudio comprimido | AudioToolbox `AudioConverter` e `ExtAudioFile` (AAC, ALAC, MP3, FLAC, Opus) | [M5 local](evidencias/153/leitura_host.md) confirmou também Vorbis nas amostras de M4 e leitura de eventos MIDI no macOS 27. Síntese MIDI, AMR e alternativas Android dependem de prova por formato |
| Reprodução de alto nível (`MediaPlayer`) | `AVPlayer` | Esconde o pipeline e o relógio. Pode divergir da máquina de estados do `MediaPlayer`. Candidato fraco |
| Vídeo | VideoToolbox e IOSurface | Fora do primeiro recorte. Depende da apresentação do M06 |

**Opções de arquitetura (decisão dependente de prova).**

| Opção | Resumo | Avaliação inicial |
|---|---|---|
| A. Portar o `mediaserver` com NuPlayer, extratores, Codec2 e AudioFlinger | Infraestrutura completa do Android | Rejeitada pelo pedido: porte indiscriminado |
| B. Servir `media.player` no Rust com `AVPlayer` | Atende só o C1 e esconde o relógio | Fraca: não atende o C2 e diverge da máquina de estados |
| C. Uma autoridade de áudio por sessão, com dois serviços Binder e um único dono da saída | `media.audio_flinger` mínimo (faixas, anel compartilhado, relógio e posição) sobre uma `AudioUnit` do host. `media.player` com o NuPlayer original em processo isolado sob demanda, que usaria essa mesma `AudioTrack`. Codec2 de software original para os formatos sem decodificador no host | Candidata. Um caminho de saída serve C1, C2 e `SoundPool`. A extensão é decidida por prova |

**Plano (fase 2, a detalhar antes de implementar).**

- [ ] M1. Integração fechada do JNI de mídia por papel (app, app visual, SystemServer) no [profile.rs](../src/subsystems/android/runtime/profile.rs), com as bibliotecas vindas do armazenamento verificado. Retirar `AETHER_TEST_MEDIA_JNI` do caminho público.
- [ ] M2. Fixture `media` (P3): `MediaPlayer()` criado no app, sem `fid == null`. A sonda P1 mostra o `libandroid_runtime` como dono dos auxiliares. `setDataSource` falha de forma coerente sem `media.player` (H5).
- [ ] M3. P2: reprodução controlada da cadeia do carregador no SystemServer, só na auditoria. Esperado: `Ringtone` sem queda, falha coerente sem serviço.
- [x] M4. [Fixtures de áudio próprias](evidencias/153/amostras.md), geradas com `ffmpeg` 9.1 e `afconvert` e registradas com comando e digest: WAV PCM 16, AAC em M4A, MP3, FLAC, Ogg Vorbis, Opus, AMR-NB, se houver codificador, e MIDI.
  - Plano 20/12, AET-169 C. No host atual ffmpeg 9.1 substituiu o 8. Registrar versão e hashes da ferramenta disponível sem mudar o ambiente. Em tests/fixtures/media gerar sinal próprio estéreo de dois segundos, mudanças a cada meio segundo para distinguir posição, e MIDI tipo 0. Usar afconvert para AAC e tentar AMR-NB. Gerar apenas em destino novo, conferir fluxos, duração, canais, ordem e identidade por SHA-256 em duas gerações. Rejeitar truncamento e troca de insumo. Sem tocar no APK de P3, na saída do host ou no regime. Em D separar identificação, preparação, reprodução, busca e liberação. Reverter removendo a receita e seus vetores locais.
- [ ] M5. Decisão de arquitetura com o mantenedor, a partir da tabela acima e de medidas de latência e posição da `AudioUnit`.
- [ ] M6. Ciclo do QGK da autoridade de mídia:
  - Gate IN no primeiro consumidor admitido;
  - Couple por sessão;
  - Gate OUT na revogação;
  - drenagem do anel antes do Free;
  - Free da `AudioUnit` quando sai o último consumidor.

## Próximas ações

- [x] Ler no AOSP r1 quem cria `MediaPlayer` na `BackgroundThread` e o `native_init` (18/12, acima).
- [x] Achar o gatilho: o carregador do Mac, ligado durante a sessão (`pmset`).
- [x] P1 e P3: fixture `media` (build 50). O sexto probe é reproduzível (unsigned fbb95dad…, signed 162dd29f…, assinante a038bf7f… da autoridade local). A sonda JNI lê as relocações do `libmedia_jni` e informa qual objeto atende cada auxiliar.
  - **Resultado no processo de app** (lote `aet118/20261218-210425-38914bca37`, fixado): `class=UnsatisfiedLinkError` (`dlopen failed: library "libmedia_jni.so" not found`), `runtimes=1`, `player=NoClassDefFoundError`.
  - O perfil do app não tem o JNI de mídia: lacuna nova e anterior à H4. Todo app que use `MediaPlayer` falha na inicialização da classe.
  - No SystemServer, a H4 segue pela semântica do linker do Bionic: busca no grupo global e depois no grupo local do `libmedia_jni`, que contém o `libandroid_runtime` e não a biblioteca de Binder do Aether.
- [ ] P2: gatilho determinístico em auditoria.
- [ ] P4: substituído pela decisão do mantenedor de 18/12: uma única implementação de Binder e Parcel por processo. Ver [AET-156](156-binder-jni-canonico.md). As alternativas (a) e (c) foram descartadas, porque redirecionar símbolos ou inicializar as duas cópias esconde a origem.
- [ ] P6: JNI de mídia no perfil do app, depois da AET-156 e com decisão do mantenedor sobre o serviço de reprodução (ADR 071).
- [ ] P5: `media.player` ausente, se H5 se confirmar.
- [ ] Validação em lote: matriz, auditorias, fixture antes e depois, sessão com o gatilho.

## Reavaliação pela AET-169 (19/12/2026)

20/12 · A inspeção estática do Fossify Music Player 1.8.6 localizou PlaybackService, ExoPlayerImpl, AudioTrack.Builder, escrita e relógio, foco, MediaCodec e MediaMetadataRetriever em fluxos distintos. A seleção do app no catálogo exige observar os pedidos por ação, sem presumir que media.player seja o primeiro consumidor. [Mapa e plano de controles](evidencias/153/fossify.md).

A multimídia evolui na autoridade nativa definitiva. Os passos que só corrigem o caminho do SystemServer ficam restritos ao necessário para mantê-lo como referência. A lacuna do contrato de volume (AET-169 A5) vai para a etapa E. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).

20/12 · [G11.10a–b, referência explícita build 91](evidencias/153/referencia-soundpool.md#g1110b--insumos-de-sonificação-da-referência). A carga JNI original de SoundPool foi observada e AS.SfxWorker voltou a atender o toque cinco segundos depois. A primeira abertura dos seis efeitos UI falha; o fallback real de MediaPlayer registra ENOENT sem a queda JNI. O `framework-res.apk` efetivo seleciona seis Ogg Vorbis originais do product da imagem fixada. Preparados os seis objetos CAS (38.850 bytes, pinos e controles de adulteração e cache aprovados). AudioToolbox e FFmpeg decodificaram offline o mesmo número de frames (74.140 bytes PCM16 ao todo). A projeção em runtime aguarda fechar a cadeia `MemoryHeapBase`, `media.extractor`, MIME, MediaCodecList, codec e resource manager, com prazo, revogação e liberação. A referência conserva outras exceções não capturadas e permanece diagnóstico parcial. M1, M2, M3, M5 e M6 continuam abertos.

20/12 · [G11.10c · Identidade lógica do AudioFlinger](evidencias/153/identidade-logica.md). Build 91 comprova despacho ao proprietário existente dos códigos 35 e 36 e suas recusas. A leitura r1 identifica CLIENT para o monitor Java, SESSION e referência para o MediaPlayer, além da liberação pelo destrutor. Implementação de C no `Policy` existente, limitada a CLIENT/SESSION, referências por registro autenticado e retirada por morte/revogação. Seis unitários aprovados no lote coordenado, Clippy release com e sem keystore aprovados. Captura dos Parcels 35–37 e equivalência em execução permanecem critérios de D.

20/12 · [Build 93, captura explícita G11.10c](evidencias/153/identidade-logica.md#referência-explícita-do-build-93). Três alocações reais CLIENT/SESSION e aquisição de uma referência de sessão pelo SystemServer observadas no Binder e no dono nativo. Nenhuma transação de liberação 37 nesta janela. As seis aberturas de UI ainda falham e o fallback MediaPlayer chega à IOException ENOENT; a falha independente de `android.anim` e demais lacunas conservam a reprovação do caso. Prova de 37, revogação em execução e equivalência independente preservadas como pendências de D.

20/12 · [G11.10d · Extração nativa por FD delimitado](evidencias/153/extracao-pacotes.md). Sete Ogg fixados, 163 pacotes comprimidos coincidentes com lacing/CRC e FFprobe; CSD-0/1 íntegros no magic cookie nativo. Duas normalizações de comentário, cinco divergências da contabilidade de priming/remainder e diferença de origem de timestamp preservadas; o host também aceita uma cauda truncada como stream menor. Os instrumentos offline de fixture e controles de faixa/digest/EOF passaram. O próximo recorte exige comparação Android de metadados por página e contrato de extração remoto, isolando o decoder por pacote e revogação. M5 e saída aguardam o mantenedor, e nenhum asset foi projetado em runtime.

**21/12 · Próximo recorte independente G11.10d.** [Plano de referência por FD](evidencias/153/extracao-pacotes.md#próximo-recorte--referência-sdk-por-fd-2112) de sete Ogg, CSD, sufixo de amostras, timestamps, EOF e seek no Android API35, sem reprodução sonora.

**Resultado 21/12:** [referência SDK por FD](evidencias/153/extracao-pacotes.md#próximo-recorte--referência-sdk-por-fd-2112) 7 Ogg, 163/163 pacotes, 14 CSDs, 21 seeks e controles de extensão. Android API35 dedicado encerrado. Contratos de serviço e decoder ainda abertos.

**Decoder offline 21/12:** [AudioConverter por pacotes](evidencias/153/extracao-pacotes.md#fronteira-do-decoder-audioconverter--planejamento-2112) 7/7 e reset idêntico, PCM alinhado com FFmpeg até um LSB e excesso final explicitado. M5 e integração de serviço seguem abertos.

**Decoder SDK 21/12:** [MediaCodec original](evidencias/153/extracao-pacotes.md#fronteira-do-decoder-sdk-mediacodec--planejamento-2112) 7/7, 163 pacotes por pass, 129326 frames, EOS e flush bit-idêntico. Diferenças de cauda 0/128 frames frente ao FFmpeg e max1 LSB na faixa comum, max1 contra AudioConverter no comprimento Android. M5 e integração pendentes.

[Mapa de contratos do extrator remoto](evidencias/153/contratos-extrator.md), investigação r1 e matriz de ownership, buffers, retirada e fronteiras de serviço/decoder. Captura operacional e decisão M5 pendentes.
