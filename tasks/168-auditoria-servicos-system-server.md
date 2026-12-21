# AET-168 — Auditoria arquitetural dos serviços do SystemServer

**Marco de aceite** · [M15](../docs/roadmap/roadmap.md#provas-incrementais)

**Estado:** fase 1 (investigação) aberta em 19/12/2026. M15, frente estrutural. Vinculada à [AET-157](157-qualidade-arquitetural.md) (encerramento ordenado e QGK) e ao [ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk). Insumo da [AET-169](169-quickcore-autoridade.md) ([ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado)): as classes desta tarefa correspondem aos quatro destinos do ADR 085. Bloqueia a aprovação, sob o [ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo), de todo caso positivo que inicia o SystemServer.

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

## Medição do regime estacionário (A2, 19/12, build 55 em preparação)

Instrumento: [`steady_state.py`](evidencias/168/steady_state.py). O Counter fica aberto com o Mac ocioso. Dez segundos depois do `USER_UNLOCKED`, o instrumento tira duas amostras com 40 s de intervalo. Cada amostra tem o despejo de threads do ART (SIGQUIT, só no laboratório), o `proc_pid_rusage` do processo e a CPU por thread do hospedeiro (`proc_pidinfo`). Os lotes estão fixados em `target/differential/suites/aet-168/20261219-103920-steady-b55` (3 rodadas) e `…-104354-steady-b55-host` (2 rodadas), e os relatórios estão em [evidencias/168](evidencias/168).

| Medida, SystemServer ocioso | Valor por janela de 40 s |
|---|---|
| CPU do processo | 803–855 ms, ou seja, cerca de 2% de um núcleo |
| Wakeups de interrupção | 153–173 por segundo |
| Wakeups ociosos | 2,2–4,4 por segundo |
| Threads do hospedeiro / Java | 133–134 / 130–131 |
| Footprint | 134–142 MiB |

**Atribuição por thread** (CPU do hospedeiro, ordem de criação):

| Thread | CPU em 40 s | Fonte |
|---|---|---|
| `socket_writer_queue` (8ª thread criada, nativa) | 348–381 ms (~45%) | `libstatssocket` `BufferWriterQueue::processCommands` (simbolizado). No r1 (`stats_buffer_writer_queue.cpp`, 7052e217…), todo atom do `AID_SYSTEM` passa pela fila. Sem `statsd`, `access("/dev/socket/statsdw")` falha e o mesmo atom é tentado de novo **a cada 5 ms (`kDelayOnFailedWriteMs`) para sempre**. É a maior parte dos wakeups |
| `Thread-5` | 209–211 ms (~25%) | `TetheringManager.startPollingForConnector`: sondagem sem fim do conector de tethering, que nunca aparece |
| `android.bg` | ~50–60 ms | Looper em segundo plano (a detalhar) |
| `binder:*`, `pool-23-thread-1`, `ActivityManager`, `appscheduling.default` | 10–30 ms cada | Transações e tarefas agendadas |

### Achados de contrato durante a medição

- **SIGQUIT derrubava o SystemServer.** O despejo do ART desenrola as pilhas nativas com `tgkill(…, 33)`, um sinal de tempo real sem equivalente no Darwin. A syscall ficava pendente e o processo morria. O `ActivityManagerService` envia SIGQUIT ao próprio `system_server` ao registrar um ANR, então isso também derrubaria uma sessão real. Contrato novo: sinal de tempo real sem equivalente → `EAGAIN`, como o Linux com a fila RT cheia. O `libunwindstack` registra "Unwind failed" e o ART segue com as pilhas Java.
- **`/proc/self/task/<tid>/stat`** não existia, e o despejo e o `ProcessCpuTracker` liam `utm=0 stm=0`. Contrato novo: `utime` e `stime` do `thread_info` do hospedeiro, lidos só quando o convidado abre o arquivo. O `comm` é o nome do processo, porque o nome de cada thread só existe para ela mesma.
- O despejo registra várias vezes `monitor.cc:1540 Encountered bad lock object`: o ART não lê a referência do lock em quadros compilados. Fica como observação, sem efeito funcional visto.

### Classificação por evidência (primeiros itens)

| Componente | Classe | Motivo | Alternativas | Decisão proposta |
|---|---|---|---|---|
| `statsd` (destino dos atoms) | **Candidato a Rust** (Host Native First) | Sem destino, a fila do `system_server` tenta de novo a cada 5 ms. Um `statsd` sem configuração descarta atoms que ninguém assinou | (a) Destino Rust em `/dev/socket/statsdw` que recebe e descarta, com contador sob demanda para o QGK Inspector; (b) portar o `statsd`; (c) manter ausente | (a). Ela preserva o contrato externo de entrega e não exige biblioteca nova. A condição de revisão é um app do catálogo ler métricas do `statsd` |
| Tethering | **Capacidade legitimamente indisponível** | Sem módulo de tethering, a sondagem é eterna | Registrar o serviço de tethering como ausente pelo caminho do próprio framework, ou não iniciar a sondagem | A definir no A3 com o r1 de `TetheringManager` |

### A3 — classificação do conjunto acionável (19/12, em andamento)

A coluna "r1" separa o que foi lido no código do Android 15 r1 do que ainda é leitura de log.

| Item | Thread ou sinal | r1 | Classe proposta | Contrato candidato | Custo medido |
|---|---|---|---|---|---|
| Destino do `statsd` | `socket_writer_queue` | Lido: `stats_buffer_writer_queue.cpp`, `statsd_writer.cpp` (`access("/dev/socket/statsdw")` → `-EBADF`, nova tentativa em 5 ms) | Candidato a Rust | Destino em `/dev/socket/statsdw` que recebe e descarta, como um `statsd` sem configuração, com contador sob demanda | ~45% da CPU ociosa, maior parte dos wakeups |
| Tethering | `Thread-5` | [r1 e quatro ações sem candidato](evidencias/169/hibrido-g11.md), repetição de 200 ms | Legitimamente indisponível | No QuickCore evitar a aquisição sem consumidor. Ausência mantida no r1 ainda causa sondagem | ~25% da CPU ociosa |
| Motivos de despertar | `BatteryStats_wakeupReason` | Lido: `nativeWaitWakeup` registra callback no `suspend_control` e espera num semáforo. O `getSuspendControl()` espera o serviço indefinidamente | Legitimamente indisponível (o hospedeiro não suspende o convidado) | [G11.9](evidencias/169/hibrido-g11.md) usa o fim da leitura já previsto por WakeupReasonThread em r1 (valor negativo). Zero geraria eventos desconhecidos em laço | Confirmar saída normal na etapa D |
| Captura externa do sound trigger | `Thread-4` | [G11.10](evidencias/169/hibrido-g11.md), listener r1 e política 95 | Consumidor presente mesmo sem HAL | Observação sob demanda no dono de áudio | Validar morte e liberação em D |
| Efeitos sonoros | `AS.SfxWorker` | [G11.10](evidencias/169/hibrido-g11.md), carga obrigatória antes dos assets em r1 | Sob demanda, candidato a macOS (AudioUnit) | Pela autoridade de áudio da AET-153, sem `libsoundpool` avulsa | Thread morta |
| Uevents | `UEventObserver` | Contrato atual do Aether: `NETLINK_KOBJECT_UEVENT` → `EAFNOSUPPORT` (build 52) | Candidato a Rust, com IOKit no futuro | Socket uevent aceito que não entrega eventos (sem hotplug), e o thread bloqueia sem wakeups | Thread morta |
| Estatísticas de dados móveis | `MobileDataStatsHandler` | A ler: `AggregatedMobileDataStatsPuller`, troca de mapa do `netd` (`EOPNOTSUPP`) | Legitimamente indisponível (sem rádio celular) | Estatísticas vazias pelo dono do `netd` ou puller não criado sem transporte celular | Thread morta |
| AppSearch | `pool-29-thread-1/2` | A ler: `AppSearchUserInstanceManager` | Sob demanda | Iniciar no primeiro consumidor. Antes, medir os consumidores no catálogo | Threads mortas |
| Câmera | `CameraManagerGlobal`, reconexão a cada 0,3–0,6 s | A ler | Candidato a Rust (zero câmeras), macOS (AVFoundation) depois | `media.camera` com zero câmeras, como um aparelho sem câmera | A medir (provável parte do `android.bg`) |
| `storaged` | "storaged not found" por segundo | A ler | Dependência transitória | Serviço mínimo ou ausência sem nova tentativa | A medir |

Regra aplicada: nenhuma biblioteca Android nova entra antes da comparação com o contrato de "indisponível" e com um dono em Rust. As decisões finais vão para o plano integral da fase 2, com controle negativo por item.

## Recorte 21/12 · AppSearch no SystemServer original

[AET-169 G11.13y/z e G11.16h](evidencias/169/hibrido-g11.md#g1116h--retirada-do-canal-histórico-headless-2112) comprovam consumidor próprio LAB de persistência por três processos (mesmo SDK Android API35). A categoria anterior libicing/JNI ausente não se reproduziu no caso positivo, zero fatal, mas a inicialização da manutenção registra exceção capturada: `AppSearchMaintenanceService` não declarado no manifesto da imagem e do r1 consultados. O destino por consumidor continua sob demanda. Manter separada a oferta, saúde de manutenção e o caso positivo próprio, e a recuperação de derivados após prepare. [G11.14b](evidencias/169/hibrido-g11.md#g1114b--falha-assíncrona-de-manutenção-no-verificador-2112) planeja registrar o marcador de falha assíncrona na comparação G11, preservando as recusas anteriores. Nenhum novo módulo nem estimativa de CPU/FD por serviço. Replays 11/11 e três managed PIDs (`033005.MGOjJRbX`, `033005.d4F0OwC2`): quatro falhas capturadas por fase (AltitudeService, Network Stack, Tethering e AppSearch maintenance). Diferentes das sete exceções não capturadas da linha de base. O marcador de manutenção entra no controle G11, sem reprovar retroativamente o contrato SDK próprio.

**G11.7a:** após paridade do manifest framework no LAB companion, `034347.q0cZ6fTI` direct 1/1 e offer altitude único PID88243 (`034414.tFtL6T0t`). `034436.20HFDXDk` reprocessou 187 ofertas (169 do servidor), 134 componentes com lifecycle, 127 inícios, oito TIDs de timing, 47 interesses e 13 ofertas com primeiro despacho do app próprio. Altitude sem consumidor no caso. Network Stack, Tethering e AppSearch maintenance ainda são três falhas capturadas; nenhuma fatal. Custo por serviço e ablação continuam pendentes.

**G11.13ab/G11.14c:** a [referência API35](evidencias/169/hibrido-g11.md#g1113ab--referência-da-declaração-de-manutenção-appsearch-2112-planejamento) comprova manutenção ausente, job desconhecido, mesma exceção capturada. O manifesto gerenciado agora declara essa única ausência de componente; o verificador retém o diagnóstico e só reconcilia causa idêntica na imagem fixada, erro diferente e fatal continuam reprovação. 12/4/5 controles, replay dos quatro PIDs e da referência. Network Stack/Tethering ainda impedem saúde G11 completa.

**G11.8c:** [identidade dos módulos de conectividade](evidencias/169/hibrido-g11.md#g118c--fronteira-de-identidade-e-ativação-dos-módulos-de-rede-2112-investigação) 1/1 referência `040316.BLRRodcw`, mesmo UID1073 e processo network_stack dos serviços esperados, terceiro pacote CellBroadcastService no grupo. Falhas de bind do original ainda não resolvidas, sem concessão de capacidade ou implantação compartilhada.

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
- [ ] A2. Medição dos custos (plano acima), com lote fixado. (19/12: regime estacionário medido e atribuído por thread. Faltam a contagem Binder e a ablação.)
- [ ] A3. Classificação final, com motivo, alternativas, consequências e condição de revisão para cada serviço.
- [ ] A4. Contrato de "indisponível" para as capacidades legitimamente ausentes, pelo caminho que o framework já trata, sem biblioteca nova.
- [ ] A5. Plano de ativação sob demanda pelo QGK (Gate IN no primeiro consumidor, Free sem consumidores), em tarefa própria se exigir mudança de arquitetura.
- [ ] A6. Decisão sobre o `KillApplicationHandler` original no SystemServer, depois de A4 (ADR).
- [ ] A7. Casos diferenciais: cada serviço classificado como indisponível responde como num aparelho sem a capacidade.

## Critérios de saída

- Nenhuma `exceção não capturada` nos casos positivos da bateria `host` (ADR 084).
- Cada serviço da tabela classificado com evidência medida e controle negativo.
- Nenhuma biblioteca Android nova sem a avaliação registrada nesta tarefa.

## Reavaliação pela AET-169 (19/12/2026)

Absorvida pela etapa A da AET-169 (A2, A4 e A8). O custo do statsd fica como medida de referência. As fases restantes encerram como absorvidas. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).

### Releitura dirigida G11.17 (21/12)

[Auditoria em cinco sessões próprias aprovadas e referência restore](evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano). Contadores completos mostram 5–8 ausências storaged (retry ~1 s), 67–71 consultas media.camera e 4–8 avisos; restore existente com papel storaged uma carga e um start, zero rejeições/retries, mas modo diferente sem contador. EntropyMixer ainda falha no fstat do descritor virtual urandom, não na fonte Darwin, além da recusa intencional de escrita. G11.17 corrige metadata sem ampliar acesso. D–G/ablação e medidas temporais permanecem abertas.

**G11.17 resultado:** fixture própria 1/1 sem erro de leitura EntropyMixer, duas atualizações e recusa explícita de escrita preservada, 42/fatal0/drain. Não adicionar bibliotecas ou capacitar host random write. A reconexão storaged/câmera continua no perfil histórico, fontes e contagens preservadas.
