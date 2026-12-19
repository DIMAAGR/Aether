# AET-168 — Auditoria arquitetural dos serviços do SystemServer

**Estado:** fase 1 (investigação) aberta em 19/12/2026. Pós-M06, frente estrutural. Vinculada à [AET-157](157-qualidade-arquitetural.md) (encerramento ordenado e QGK) e ao [ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk). Bloqueia a aprovação, sob o [ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo), de todo caso positivo que inicia o SystemServer.

## Pedido do mantenedor (19/12/2026)

- O SystemServer inicia serviços e threads que falham em silêncio ou continuam tentando acessar capacidades indisponíveis. Auditar esses serviços em relação à AET-157 e ao QGK.
- Classificar cada serviço como:
  - necessário à compatibilidade fundamental;
  - necessário só sob demanda;
  - candidato a implementação nativa em Rust;
  - candidato a integração com recursos nativos do macOS;
  - capacidade legitimamente indisponível;
  - dependência transitória do framework original.
- Medir o custo de CPU, memória, threads, wakeups e transações Binder de cada serviço.
- Não incorporar mais bibliotecas Android a cada método JNI ausente sem avaliar se há uma solução estrutural melhor.
- Preservar a compatibilidade externa e investigar como simplificar progressivamente a implementação interna com Rust, Host Native First e integração operacional ao QGK.
- Não ampliar o escopo do build 54. As oportunidades maiores ficam nesta tarefa e nas tarefas que ela gerar.

## Fatos medidos (build 54, 19/12)

A varredura do ADR 084 ganhou, no build 54, a categoria `exceção não capturada` (`^Exception in thread "`). Também passou a ler as sessões LAB (`target/differential/aet-030-window-manager-verified-*`), que antes só entravam no lote depois do caso e por isso não eram lidas. Aplicada aos lotes anteriores, ela mostra 48 ocorrências por lote `host` nos builds 52 e 53 (por exemplo `suites/m05/20261219-032153-fd8fb2f026`) e 21 em cada caso com SystemServer no build 54 (`suites/m05/20261219-040259-49b6fd0d46`). A falha não é nova: só não era detectada.

| Thread morta | Serviço e ponto | Causa observada | Efeito |
|---|---|---|---|
| `batterystats-handler` | `BatteryStatsService` → `CpuPowerStatsCollector.ensureInitialized` | JNI `KernelCpuStatsReader.nativeIsSupportedFeature` ausente | **Corrigido no build 54.** Travava `BatteryStatsService.awaitCompletion` no `am.shutdown` |
| `BatteryStats_wakeupReason` | `BatteryStatsService.WakeupReasonThread` | JNI `nativeWaitWakeup` ausente | Sem motivos de despertar. Não há suspend no hospedeiro |
| `Thread-4` | `soundtrigger_middleware.ExternalCaptureStateTracker` | JNI `connect` ausente | Sem estado de captura externa. Não há HAL de sound trigger |
| `AS.SfxWorker` | `AudioService.SoundEffectsHelper` → `SoundPool` | `libsoundpool.so` fora do fechamento | Sem efeitos sonoros de clique. A thread de efeitos morre |
| `UEventObserver` | `UEventObserver.nativeSetup` | Socket netlink de uevent indisponível | Nenhum observador de dispositivo (dock, HDMI, USB) recebe eventos |
| `MobileDataStatsHandler` | `AggregatedMobileDataStatsPuller` → `NetworkStatsService` | Troca do mapa BPF de estatísticas: `EOPNOTSUPP` (95) | Sem estatísticas de dados móveis |
| `pool-29-thread-1/2` | `AppSearchManagerService` → `IcingSearchEngine` | `libicing.so` fora do fechamento | AppSearch indisponível para o usuário 0 |

Sinais da mesma família nos logs, sem morte de thread:

- `CameraManagerGlobal` tenta conectar a cada ~0,3–0,6 s ("Camera service is unavailable").
- `StorageManagerService` repete "storaged not found" a cada segundo.
- `HardwarePropertiesManagerService.nativeInit` e `DisplayControl.nativeGetHdrOutputConversionSupport` estão ausentes e são capturados pelo `SystemServer`.
- `ConnectivityService` não cria o mapa de portas bloqueadas (BPF `ENOSYS`).
- `EntropyMixer` recebe `EBADF` em `/dev/urandom`.
- `UsageStatsService` falha ao gravar `globalcomponentusage`.

### Divergência estrutural: o tratador de exceções do processo

No Android, `RuntimeInit.commonInit` instala o `KillApplicationHandler`. No `system_server`, uma exceção não capturada encerra o processo e o `init` reinicia o sistema. O `HeadlessServer` não instala esse tratador, e o ART usa o padrão do Java (`Exception in thread "…"`), que só imprime e encerra a thread. **É por isso que as falhas eram silenciosas.** A decisão sobre instalar o tratador original (e com isso transformar cada thread morta em queda do SystemServer) depende desta auditoria. Instalá-lo antes de tratar as sete threads deixaria o boot inviável.

## Hipóteses

- H1. Parte dos serviços acima não tem consumidor nos aplicativos do catálogo (AET-154). Eles podem ser iniciados sob demanda pelo QGK (Gate IN no primeiro consumidor) sem mudar a compatibilidade externa.
- H2. Os reconectores periódicos (câmera, storaged) geram wakeups e transações Binder contínuas e contribuem para a regressão pós-desbloqueio investigada na [AET-156](156-binder-jni-canonico.md).
- H3. Para capacidades sem equivalente no hospedeiro (suspend, sound trigger, BPF de rede), o contrato correto é o de "indisponível" que o próprio framework já trata, por exemplo o serviço ausente do `ServiceManager` ou o `isSupported` falso. Bibliotecas nativas novas não são o caminho.
- H4. Efeitos sonoros (`SoundPool`) e uevents têm equivalentes no macOS (AudioUnit e IOKit). Eles seriam candidatos a Host Native First quando houver consumidor.

## Classificação proposta (a confirmar pela medição)

| Serviço | Classe proposta | Alternativas a avaliar |
|---|---|---|
| `BatteryStatsService` (núcleo, persistência) | Compatibilidade fundamental | Mantido. O `CpuPowerStatsCollector` original já está ligado no build 54 e responde "sem suporte" sem BPF |
| `BatteryStatsService.WakeupReasonThread` | Capacidade legitimamente indisponível | Contrato de "sem motivos de despertar" no JNI original, ou não iniciar a thread quando não houver suspend |
| `soundtrigger_middleware` | Capacidade legitimamente indisponível | Serviço ausente, como num aparelho sem HAL de sound trigger |
| `AudioService.SoundEffectsHelper` | Sob demanda, candidato a macOS (AudioUnit) | Ligado à autoridade única de áudio da [AET-153](153-mediaplayer-system-server.md) (opção C) |
| `UEventObserver` | Dependência transitória do framework; candidato a macOS (IOKit) para dock, USB e energia | Fonte de eventos do Aether em Rust, com o mesmo protocolo de uevent |
| `NetworkStatsService` / `AggregatedMobileDataStatsPuller` | Capacidade legitimamente indisponível (sem rádio móvel nem BPF) | Pular o puller quando não houver transporte celular |
| `AppSearchManagerService` | Sob demanda | Iniciar no primeiro consumidor. Avaliar se algum app do catálogo usa |
| `CameraManagerGlobal` (reconexão) | Sob demanda, candidato a macOS (AVFoundation) | Parar a reconexão periódica sem consumidor |
| `StorageManagerService` → `storaged` | Capacidade legitimamente indisponível | Contrato de ausência do `storaged` sem repetição |
| `HardwarePropertiesManagerService`, `DisplayControl` HDR | Candidato a Rust (valores fixos do perfil do dispositivo) | Avaliar contra o catálogo |

## Plano de medição (instrumentos sob demanda, sem custo permanente)

- **CPU por serviço:** `SystemServerTiming` e `SystemServerTimingAsync`, que já estão nos logs, para o custo de boot. Tempo de CPU por thread do hospedeiro (`thread_info`) amostrado pelo instrumento de janela da AET-156 (`tasks/evidencias/156/unlock_window.py`), com threads agrupadas pelo nome.
- **Threads:** contagem e estado pelo despejo SIGQUIT do mesmo instrumento, antes e depois do desbloqueio.
- **Wakeups:** `idle_wakeups` e `interrupt_wakeups` por processo, já presentes no `activation.jsonl`. Por thread, só se a janela apontar um culpado.
- **Binder:** contagem por descritor e código no broker, ativada por variável de ambiente só na bateria de medição. Os instrumentos de entrega tardia e de spawn do build 54 servem de modelo.
- **Memória:** heap do ART por serviço não é separável sem custo. Usar o `footprint` do processo com e sem o serviço (ablação, como na AET-156).
- **Ablação:** iniciar a sessão sem cada serviço candidato e medir o efeito no desbloqueio e no estado estacionário, com controle negativo (app do catálogo que usa o serviço).

## Subtarefas

- [ ] A1. Inventário completo: serviços iniciados por `SystemServer.startOtherServices` no perfil atual, com consumidores conhecidos nos apps do catálogo.
- [ ] A2. Medição dos custos (plano acima) no build 54, com lote fixado.
- [ ] A3. Classificação final, com motivo, alternativas, consequências e condição de revisão para cada serviço.
- [ ] A4. Contrato de "indisponível" para as capacidades legitimamente ausentes, pelo caminho que o framework já trata, sem biblioteca nova.
- [ ] A5. Plano de ativação sob demanda pelo QGK (Gate IN no primeiro consumidor, Free sem consumidores), em tarefa própria se exigir mudança de arquitetura.
- [ ] A6. Decisão sobre o `KillApplicationHandler` original no SystemServer, depois de A4 (ADR).
- [ ] A7. Casos diferenciais: cada serviço classificado como indisponível responde como num aparelho sem a capacidade.

## Critérios de saída

- Nenhuma `exceção não capturada` nos casos positivos da bateria `host` (ADR 084).
- Cada serviço da tabela classificado com evidência medida e controle negativo.
- Nenhuma biblioteca Android nova sem a avaliação registrada nesta tarefa.
