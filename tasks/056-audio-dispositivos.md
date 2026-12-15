# AET-056 — Avaliar áudio e acesso a dispositivos por demanda

[Revisão, licenças e ensaio de seleção](../docs/research/audio-nativo.md) · O caminho físico depende de prova experimental.

**Estado** — Condicional.  
**Dependências** — [AET-039](039-identidade-e-isolamento-ipc.md), [AET-045](045-expansao-apks-proprios.md).

## Entrega

Escolher um contrato de áudio ou dispositivo conforme a dependência de um APK de referência.

## Critérios de conclusão

- [ ] Comparar a operação da fixture com Android e registrar os requisitos de permissão no Mac.
- [ ] Demonstrar acesso autorizado, negação quando indisponível ou proibido e liberação no encerramento.

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)

## Divisão de responsabilidades pelo ADR 071

| Capacidade | Decisão e limite de aquisição |
| --- | --- |
| Estado Android | Estratégias e curvas estáticas, limites e índices por ambiente. Consulta Binder direta, sem abrir hardware. |
| [Audio Focus](https://developer.android.com/media/optimize/audio-focus) | Preservar a política do framework, prioridade, perda transitória, ducking e abandono por cliente. Foco de janela e permissão de gravação são decisões separadas. |
| Descoberta | [Core Audio](https://developer.apple.com/documentation/coreaudio) para propriedades de dispositivos autorizados. Só instalar observadores durante assinatura ativa. Nenhum port físico admitido no M05. |
| Volume | Traduzir stream, grupo e rota em ganho local do consumidor quando houver sinal. Nunca alterar volume ou dispositivo padrão do Mac. |
| Reprodução | Avaliar Audio Queue ou Audio Unit de saída via [AudioToolbox](https://developer.apple.com/documentation/audiotoolbox) para PCM e requisitos de latência. Avaliar [AVAudioEngine](https://developer.apple.com/documentation/avfaudio/avaudioengine) da família AVFoundation para grafos e mistura quando houver consumidores compatíveis. Escolher uma rota por fluxo. |
| Captura | Verificar UID, permissão Android, AppOps, política do ambiente e consentimento do macOS antes de abrir entrada. Não solicitar microfone para consultas ou reprodução. Parar entrega e retirar buffers na revogação. |
| Conversão e codecs | Negociar formato e layout primeiro. Avaliar AudioConverter só para incompatibilidade demonstrada. Distinguir contêiner, codec e PCM. Consultar MediaCodecList não significa decodificar áudio. |

Por capacidade, Gate IN valida escopo e inicia somente a dependência requisitada. Await aguarda disponibilidade sem polling, Cancel retira apenas o pedido pendente. Couple associa uma concessão à geração autorizada, Execute usa a API direta. OUT ou Revoke retira o consumidor e invalida seus callbacks. Free encerra recursos comuns depois do último uso e dos callbacks em voo. Não reter entrada de microfone ociosa.

- [ ] Medir duas saídas, perda de foco, alteração de ganho local, cancelamento, falha, retirada independente e troca de rota. Confirmar invariância das configurações globais.
- [ ] Testar permissão negada, revogação durante gravação, reabertura e ausência de amostras após revogação. Captura requer prova independente.
- [ ] Comparar a consulta sem fluxo e o primeiro fluxo autorizado. Contar threads de renderização, buffers PCM, callbacks e identificadores de dispositivo. Evitar construir um grafo físico para testar política.

## Origem das solicitações do M05

No [SystemServer r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#2264), startService inicia AudioService.Lifecycle. O construtor do [AudioService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/audio/AudioService.java#1414) enfileira MSG_INIT_STREAMS_VOLUMES. AudioHandler chama onInitStreamsAndVolumes, cria estados de stream e grupo, lê configurações, inicializa curvas e aplica índices via AudioSystem e JNI. Na [abertura 4c4d412d](evidencias/030-cli.md), o PID 45382 iniciou AudioService às 23:21:01.545 UTC. As threads 100 e 103 registraram BAD_VALUE entre 23:21:04.656 e 23:21:04.709. O PID 45451 só foi iniciado às 23:21:07.721.

O Probe não pediu reprodução. O cliente upstream precisa da resposta Binder, dos intervalos, da topologia vazia, da validação e das negativas DEVICE_NONE. O worker de política, os handlers Java e o transporte Binder têm custo. A [implementação Rust](../src/subsystems/android/audio/mod.rs) mantém o estado lógico, o [orçamento de memória](../src/subsystems/android/audio/parameters.rs) não reserva PCM e o [controle de dose](../src/subsystems/android/audio/dose.rs) não é um medidor físico. Não foi exercitado arquivo de áudio pelo APK. A compilação local e o teste avulso do player do Mac com silêncio ficam fora do diferencial.
