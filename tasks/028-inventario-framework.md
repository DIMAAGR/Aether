# AET-028 — Rastrear os contratos do primeiro APK

**Estado** — Em investigação.

**Dependências** — [AET-023](023-dex-interpretado.md), [AET-027](027-fixture-activity.md).

## Entrega

Identificar a cadeia de framework, serviços, recursos e propriedades usada pelo primeiro APK.

## Critérios de conclusão

- [ ] Registrar chamadas, dependências observadas e política inicial de SDK_INT no recorte.
- [ ] Separar hipóteses de contratos efetivamente observados e atualizar o grafo.
- [ ] Para cada dependência da janela de lançamento e encerramento, registrar o contrato observável, o componente AOSP responsável, a operação que pode ser delegada ao host e a lacuna que impede equivalência. Usar a captura da fixture para escolher a primeira transação da AET-029. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## Inventário inicial

O APK da AET-027 demonstrou no Android de referência a resolução do componente no manifesto, inicialização de `Application`, leitura de recurso compilado, entrega de ação, URI e extra do `Intent`, e o fluxo de `finish()` via looper. O processo Android observou `SDK_INT=35`, coerente com a API mínima e alvo da fixture. Esse valor é o oráculo da referência. Para o Aether, a política deve associar a API declarada ao perfil de contratos efetivamente presente.

O diferencial ainda precisa identificar transações, identidade do chamador e respostas de serviços efetivamente usadas. O sucesso de `am start -W` e os callbacks observados delimitam a janela para essa captura. [AET-027](027-fixture-activity.md) · [Grafo](../docs/compatibility/componentes.md)

## Prova AIDL e Binder na referência

O harness coletou eventos de AIDL, Binder, ActivityManager, WindowManager e carregamento de recursos ao lançar o mesmo Activity Probe no Android 15 ARM64 de 16 KiB. A árvore de processos e o log com PID ligam a Activity ao trace. O analisador cruza ID de transação, thread receptora e marcador AIDL do servidor. A captura final observou 113 requisições entre o processo do app e outros processos, com 80 associadas a métodos e 33 sem associação. O `appId` observado foi 10220 naquela instalação. PID e appId variam entre instalações e não são valores exigidos do Aether.

| Operação observada | Código no recorte | Dados e tabela de offsets | Consequência para o Aether |
| --- | --- | --- | --- |
| `IActivityManager.attachApplication` | `0x19` | 112 e 8 bytes | Serviço de atividade e objeto Binder do cliente precedem a criação da Activity |
| `IApplicationThread.bindApplication` | `0x5` | 6.332 e 168 bytes | Callback do serviço para o processo do app, com múltiplos objetos ou descritores no parcel |
| `IApplicationThread.scheduleTransaction` | Registrado por chamada no JSON | Registrado por chamada | Entrega assíncrona das transições de Activity |
| `IActivityClientController.finishActivity` | `0xf` | 132 e 8 bytes | Pedido do app ao serviço precede os callbacks de saída |

Pacote, permissões, janela, display e input também aparecem no trace. As chamadas de janela da referência incluem infraestrutura gráfica. O recorte headless ainda exige prova para determinar os contratos mínimos. A captura não lê conteúdo de parcels ou respostas nem demonstra autorização em uma sessão do Aether. O inventário estático agora lista a classe de Activity explícita em `inspect`, inclusive a do Activity Probe, cujo manifesto não declara `MAIN/LAUNCHER`. [Harness](../tests/differential/activity-probe.sh) · [Analisador](../tests/differential/activity-binder-trace.py) · [Manifesto de evidências](evidencias/028-029-framework.tsv)

A prova seguinte identificou uma dependência anterior à abertura do transporte. A inicialização do cliente libbinder aguarda o estado publicado pelo `servicemanager` na área de propriedades Android. A sessão precisa disponibilizar metadados e contexto próprios do convidado, além da futura capacidade de transação. [Diagnóstico da AET-029](029-binder-transacao.md#localização-do-timeout)

## Dependências observadas no bootstrap do SystemServer

| Operação | Componente Android | Adaptação observada no Aether | Pendência |
| --- | --- | --- | --- |
| Descobrir e consultar `apexservice` | `ApexManager`, AIDL `IApexService`, Service Manager e `apexd` | Inventário e acesso a arquivo do ART 0004 por sessão, com autorização Binder da referência | Inventário de todos os módulos do perfil e demais operações que o bootstrap exigir |
| Publicar a invalidação do cache de compatibilidade | `PlatformCompat`, `PropertyInvalidatedCache`, Bionic e política Android | Área privada do contexto `binder_cache_system_server_prop`, escrita pelo `system_server`, com tipo, posse da área e negação a `shell` conferidos | Prova de lançamento completo do app e observação da invalidação no cliente |
| Resolver o listener de DeviceConfig | `FeatureFlagsService` e `framework-configinfrastructure.jar` | JAR original fixado. Serviço de flags registrado pelo SystemServer | Provar uso do serviço na janela completa do app, se observado |
| Obter o diretório de estado do sistema | Android init e `SystemServiceManager.ensureSystemDir` | `/data/system` privado e somente leitura, com identidade `system:system`. `UriGrantsManagerService` alcançou o registro original | Escrituras de estado e autorização por app na sessão |
| Consultar `platform_compat` dentro do processo que o registrou | Service Manager, `Parcel::unflattenBinder` e UAPI Binder | O construtor recuperou o objeto original. A fixture NDK perdeu sua referência forte local e recuperou a mesma instância pelo Service Manager | Revalidar a cadeia no lançamento completo da Activity |
| Inicializar ProcessList, AppProfiler e ActiveServices | Debug JNI, libmeminfo, Bionic e ICU4J | Entrada de memória fixada, 100 ticks/s no vetor auxiliar e enumeração privada de recursos ICU | Contabilidade de memória por processo e configuração para o lançamento da Activity |

Esses resultados pertencem ao bootstrap da sessão. A cadeia completa da Activity ainda depende de AET-030 e AET-031. [Evidência](030-inicializacao-sessao.md#consulta-apex-no-systemserver-e-invalidação-de-cache)
