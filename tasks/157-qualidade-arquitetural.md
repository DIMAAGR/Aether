# AET-157 — Qualidade arquitetural idiomática em Rust sobre o QGK

**Marco de aceite** · [M14](../docs/roadmap/roadmap.md#provas-incrementais)

**Estado:** fase 1 (investigação) iniciada em 18/12/2026. M14, frente estrutural, em paralelo com a [AET-156](156-binder-jni-canonico.md) sem interrompê-la. Precedência do QGK: [ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk). Princípios subordinados: [ADR 082](../docs/decisions/decisoes.md#adr-082--qualidade-idiomática-de-custo-zero-sobre-o-qgk) e [ADR 081](../docs/decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único).

## Pedido do mantenedor (18/12/2026)

- Elevar a qualidade de engenharia de todo o Aether com o rigor de uma aplicação bem estruturada, usando os recursos idiomáticos do Rust.
- Respeitar o QGK, as fronteiras de ABI e o desempenho.
- Buscar o máximo de DRY, coesão, segurança de tipos, encapsulamento, reúso e clareza arquitetural.
- Ferramentas candidatas: value objects e newtypes, structs com invariantes, traits para contratos reais, extension traits, generics, enums de estado e de resultado, typestate, RAII, os padrões Factory, Strategy, Adapter, Facade, State e Composition, builders com complexidade real, erros tipados e abstrações de custo zero.
- Procurar:
  - obsessão por primitivos;
  - validações e conversões repetidas;
  - booleanos combinados como estado;
  - strings e números mágicos;
  - parâmetros relacionados soltos;
  - estruturas e módulos pouco coesos e acoplamento;
  - regras de autorização e identidade repetidas;
  - implementações parecidas sem contrato comum;
  - recursos manuais sem RAII;
  - estados inválidos representáveis;
  - código procedural repetido;
  - violações de fronteira.
- Não importar mecanicamente Dart, Java ou Clean Architecture.
- Não criar trait para toda struct, gerenciador global, heap, `dyn`, lock, wrapper ou cópia só para cumprir um padrão.
- O QGK continua sendo a arquitetura. Os padrões só melhoram a implementação dele.

## Complemento do mantenedor (18/12): o QGK em primeiro lugar

- O objetivo principal é uma implementação mais madura do QGK. Rust idiomático e menos duplicação são meios.
- Cada refatoração relevante demonstra, antes e depois, que a aderência ao QGK foi preservada ou melhorada.
- Mudança de semântica do QGK fica numa proposta separada, que depende de aprovação explícita.
- Duas auditorias são exigidas:
  1. aderência operacional por subsistema;
  2. matriz de integração operacional.
- Também são exigidos testes arquiteturais e comportamentais que detectem regressões.

### Auditoria de aderência por subsistema (fase 1)

Campos por capacidade:

- identidade, dono e autoridade, escopo, geração;
- resolução, preparação e prontidão (Await);
- aquisição e retirada pelo consumidor (Couple e Gate OUT);
- execução direta;
- política de permanência;
- liberação física (Free);
- invariantes garantidas por tipos e invariantes ainda verificadas em execução;
- partes do QGK que ainda só existem na documentação.

A ordem de leitura acompanha o método abaixo.

### Matriz inicial de integração operacional (leitura de código e evidências já registradas; a fase 1 completa)

| Capacidade e dono | Estado | Mecanismos QGK existentes | Falta | Prova |
|---|---|---|---|---|
| Processo filho · `core/app/supervisor.rs` e `platforms/macos/process.rs` | Integrada | Gate IN no spawn com posse exclusiva de `Child`. Await por `NOTE_EXIT` em kqueue privado com prazo. OUT e Free na coleta, com RAII da fila. | Inspeção sem evento | AET-130, checkpoint 1 |
| Fila Binder do cliente · `binder/parcel.rs` (`Endpoint`) e `node_refs.rs` (`NodeHold`) | Integrada | Espera por evento fora da trava. Drenagem separa a saída do titular das confirmações `BR_*`. Largar uma cópia cancela só a espera local. | Medir FDs retidos quando todos desistem | AET-130, checkpoint 2, e testes de `parcel.rs` |
| Observador de energia · `android/health` | Integrada (submódulo) | O primeiro assinante prepara. Aquisição e aviso de morte vêm antes da publicação. A saída retira um assinante. A última saída libera. | Reativação medida | AET-130, checkpoint 3 |
| Conexão VSync · `display/vsync.rs` | Integrada (recurso) | Vagas limitadas, pedido único, devolução em `Drop`. | Geração de janela (AET-119) | AET-125, auditoria por nível |
| Domínio Binder · `binder/domain.rs` (`install_context`, `revoke`) | Parcial | Exclusividade com um vencedor. A revogação retira a prontidão. | Posse do ambiente por geração, consumidores concorrentes, retirada sem reúso de credencial | AET-125 |
| artd · `core/app/activity/artd.rs` | Parcial | Ativação por demanda com geração, coleta e reativação | Cancelamento individual, prazo por solicitante | AET-125 e AET-148, build 7 |
| Janelas e foco · `display/window_authority.rs` e `surface_flinger.rs` | Parcial | Autoridade por display, trincas com RAII, foco consumido uma vez | Gerações de sessão, janela e display, transferência do WMS | AET-119 |
| Volume e diretório privado · `linux/descriptors/{volume, private_directory}.rs` | Parcial | Trava exclusiva por ambiente, duplicata herdada, identidade por inode | Concessão por app como valor com geração (Q6) | AET-148, build 31 |
| Seleção do produto e admissão · `core/app/activity/{catalog, visual_request}.rs` | Parcial | Autoridade do Core antes dos workers (ADR 077), recibo por geração | Concessão tipada consumida por referência | ADR 077 e AET-130 |
| JNI do framework · `android::runtime` | Em integração | Gate IN no Core (papel resolvido uma vez). Couple em `JNI_OnLoad` com dono único. Execução direta. OUT e Free no fim do processo. | Inventário de natives em execução (I0) | AET-156 |
| Política de áudio · `android/audio` | Parcial | Fila única por sessão. A retirada libera callbacks e verifica a revogação. | Gatilho de demanda no Core, sem ler logs | AET-130 |
| Serviços Java do SystemServer | Não integrada | Upstream em bloco | Prontidão por operação e aquisição por consumidor | AET-125, item 9 |

**Mecanismos reutilizáveis:**

- RAII com `release(self)`: `Reservation`, `LoadedImage`, `Attachment`, vaga de VSync.
- Espera Darwin por evento: kqueue de saída e de escrita em `platforms/macos`.
- Exclusividade com um vencedor: `install_context`.
- Drenagem: `NodeHold`.
- Sinal compartilhado com cancelamento local: `Endpoint`.
- Eventos de ativação (`activation.jsonl`, `child_sample.rs`), que são a fonte atual do QGK Inspector.

**Ainda não materializados no código:**

- concessão por consumidor como valor com geração (Q6);
- `Try` com retorno imediato garantido;
- `Retain` com orçamento;
- contrato de inspeção publicado pelo dono, sem custo sem observador. Este último se coordena com a AET-165 do branch do Studio, sem editar aquele worktree.

### Coordenação com a AET-165 e DRY no próprio QGK (pedido de 18/12)

**Divisão de papéis.**

- A AET-157 fortalece a implementação operacional dentro de cada dono.
- A [AET-165](../../aether-studio/tasks/165-contrato-gates.md) (branch `interfaces/studio`, preservada e sem edições daqui) observa essa implementação real. Ela não simula estados nem cria uma segunda fonte de verdade.
- O ponto de contato é um contrato de inspeção **publicado pelo dono**, com os campos que a AET-165 pede: estado, consumidores, política, recurso, geração e motivo de retenção. Hoje o Inspector deriva estados de `activation.jsonl`, e um gate sem evento aparece como não observado.
- Coordenação: o formato do valor inspecionado é definido aqui, no dono, e versionado. A AET-165 consome. Mudanças nos dois lados passam pelo mantenedor.

**Linha de base da duplicação no QGK:**

- a geração aparece em 20 arquivos de `src`, como `u64` (8), `u32`, `i32` e `AtomicUsize`, sem tipo comum;
- os clientes são coleções locais (`Vec<Client>` no lmkd, `BTreeMap` no áudio e em `window_authority`);
- os estados são `enum`s locais (`Phase`, `State`, `BootStatus`, `DeathState`).

**Tipos comuns candidatos.** Ficam em `core/foundation`, que pelo RULES é o lugar de "identidades, estados e invariantes de propriedade". São vocabulário compartilhado, sem autoridade.

| Tipo | Invariante | Quem continua dono |
|---|---|---|
| `Generation` (newtype, monotônico, só comparável e avançável pelo dono) | Uma concessão antiga não vale numa geração nova. Não há aritmética livre nem mistura com PID ou UID. | Cada capacidade mantém o próprio contador |
| `Scope` (`enum`: global, processo, sessão, execução, sob demanda, conforme QGK §13) | O escopo é declarado e não deduzido | O dono declara o seu |
| `Participation<'o, O>` (guarda RAII genérico; o dono implementa um método de retirada) | Cada Couple tem exatamente um Gate OUT, também em erro e em pânico. OUT não é Free. | O dono decide Free e retenção após o OUT |
| `Readiness` e `Permanence` (`enum`s de estado da geração e de política, conforme QGK §5) | Pronto não é autorizado. Retido tem orçamento. | O dono transita |
| `Inspection` (valor puro, montado sob pedido) | Leitura não concede posse nem ativa a capacidade. Custo zero sem observador. | O dono preenche. A AET-165 consome. |

Não entram: registro, gerenciador, `dyn` ou lock compartilhado. Os tipos são genéricos e monomorfizados. Cada dono continua com sua trava e sua decisão.

**Adoção.** Um dono por vez, a partir das linhas integradas da matriz (supervisor, fila Binder, observador de energia, VSync). Para cada adoção:

- testes de dois consumidores, último OUT e geração antiga recusada;
- inspeção dormente sem ativação;
- release do caminho quente comparado antes e depois.

### Encerramento da sessão, operações assíncronas e Gate OUT e Free (18/12)

Pedido do mantenedor depois da bateria de estabilidade do build 52. Esta seção registra a investigação e não amplia o escopo do build 52. A regra de validade dos testes está no [ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo).

**Fatos medidos (build 52, lotes de `suites/m05`).**

| Evidência | Observado | Relação com o encerramento |
|---|---|---|
| `reset-restored`, 4 de 4 sessões até a correção | Depois da morte do app, a thread do `AppProfiler.reportMemUsage` abortava em `Debug.getGpuTotalUsageKb`. O caso passou 3 vezes porque o SIGTERM chegou antes da syscall pendente | O encerramento escondia uma falha fatal em voo |
| `reset-restored`, 1 de 4 depois da correção | O SIGTERM chegou antes do próprio relatório de memória, que não rodou. A correção só aparece nas sessões em que o relatório roda antes do fim | A prova depende de corrida e não de uma barreira |
| `parallel`, 1 de 3 | `data/system/packages.list.tmp` vazio, com o `JournaledFile` do PackageManager interrompido entre `chooseForWrite` e o `rename`. O inventário privado acusou um arquivo a mais | A persistência autorizada foi cortada no meio |
| `kill(-pid, 9)` do `libprocessgroup` | `EPERM`, porque nenhum worker tem `CAP_KILL` sobre outro. O AMS registra e segue | A retirada do grupo do app não chega ao supervisor como pedido |

**Leitura de código.**

- A sessão de teste ([session.py](../tools/android_session/session.py), `session.stop.requested`) envia SIGTERM ao SystemServer e exige o status `-15`.
- O convidado não tem tratador de SIGTERM, então o processo termina na hora, sem `ShutdownThread`, sem `ActivityManagerService.shutdown` e sem `PackageManagerService.shutdown`, que grava as configurações pendentes.
- Os serviços e workers de produção usam `process::terminate_and_wait` (SIGTERM com prazo de 12 s) em [app_worker.rs](../src/core/app/activity/app_worker.rs) e [binder_services.rs](../src/core/app/activity/binder_services.rs).

**Análise pelo QGK.**

- Pela seção [Vida útil do ambiente](../docs/architecture/qgk.md#vida-útil-do-ambiente), a fase Cooling drena operações e persiste alterações antes de o Free soltar dependências. Hoje o Gate OUT da sessão e o Free coincidem num único sinal, e o trabalho em voo é cortado em vez de drenado. Isso contraria a regra 3 do ADR 083, que mantém Gate OUT e Free distintos.
- O status `-15` prova que o processo terminou. Ele não prova que o Free foi limpo: último uso, fim da drenagem e liberação confirmada não são medidos separadamente.
- O Free sem drenagem tem três efeitos:
  - esconde falhas fatais;
  - deixa estado persistente parcial;
  - torna a evidência dependente de corrida.

**Proposta, sem implementação neste lote.**

1. **Gate OUT da sessão.** O supervisor recusa novas admissões e pede o encerramento pelo caminho original do framework: `IActivityManager.shutdown(timeout)`, que leva ao `PackageManagerService.shutdown` e ao BatteryStats. O pedido tem prazo próprio.
2. **Await da drenagem.** O supervisor espera o retorno do `shutdown` e a ausência de trabalho em voo. A partir daí, ele mede separadamente o último uso, o fim da drenagem e o Free.
3. **Free.** Só então vem o SIGTERM. Se o prazo vencer, vem o SIGKILL, registrado como `drenagem expirada`. Esse registro é uma falha do caso positivo.
4. **Retirada do grupo do app.** Um pedido do SystemServer para matar o grupo do app vira retirada no supervisor, dono da vida dos workers, e não sinal entre workers.
5. **Testes.**
   - Inventário e varredura fatal (ADR 084) depois da drenagem.
   - Controle negativo com prazo esgotado: o SIGKILL e o motivo ficam registrados.
   - Repetições de `reset-restored` e `parallel` sem dependência de corrida.

| Campo | Valor |
|---|---|
| Dono | Sequência de encerramento na sessão em Rust ([AET-148](148-sessao-rust.md)). Contrato da chamada original em `subsystems/android`. Registro do QGK nesta tarefa |
| Dependências | AET-148, para não duplicar a sequência em Python. A chamada Binder de shutdown já existe no framework original |
| Riscos | O `shutdown` original também envia `ACTION_SHUTDOWN` aos apps e pode alongar o fim da sessão. O prazo precisa ser medido |
| Reversão | Manter o SIGTERM direto atrás do prazo, como hoje |
| Decisão | Aprovada pelo mantenedor em 19/12, com o plano abaixo |

#### Plano aprovado do encerramento ordenado (19/12)

Pedido do mantenedor:
- seguir o QGK separando Gate OUT, drenagem e Free;
- manter o supervisor como autoridade sobre a vida dos processos;
- usar os contratos originais do Android quando adequados, sem tomar o retorno do `shutdown` como prova de que tudo terminou;
- validar integridade, recuperação depois de interrupção, prazos e liberação.

**Investigação complementar (fase 1, leitura de código).**

| Fato | Fonte | Consequência |
|---|---|---|
| O dono do SystemServer em Rust já existe: [managed.rs](../src/core/app/activity/managed.rs) leva o processo por `Select → Window → Drain → Stop`. `Q` envia `P` (drenagem de pacotes) e `T` envia SIGTERM com prazo de 12 s ([binder_services.rs](../src/core/app/activity/binder_services.rs), `request`) | Leitura | A sequência nova entra nesse dono. O Python só pede o passo, sem esperar a AET-148 inteira |
| A drenagem `P` existe só nas sessões visuais (seletores 5 e 9). A sessão direta (`aether activity open`, seletor 1), a instalação e o controle 3 terminam sem drenagem | `HeadlessServer.main` e `Step::advance` | Explica o `packages.list.tmp` do caso `parallel`, que usa a sessão direta |
| A drenagem `P` é uma réplica por reflexão do ramo de configurações do `PackageManagerService.shutdown`, em [HeadlessServer.java](../tests/fixtures/framework-probe/HeadlessServer.java). Ela não cobre `ACTION_SHUTDOWN` aos apps, a pausa das Activities (`ActivityTaskManagerInternal.shuttingDown`), AppOps, UsageStats, BatteryStats nem ProcessStats | Leitura | Comportamento do Aether em vez do contrato original. Viola a precedência do ADR 082 |
| O controlador privado do SystemServer mora em `tests/fixtures`, mas roda nas sessões de produção | Leitura | Acoplamento entre produção e laboratório, a mover na Q3 e na AET-148. Não entra neste lote |
| O contrato original de encerramento é `IPowerManager.shutdown(confirm, reason, wait)` → `ShutdownThread.run`: `ACTION_SHUTDOWN` (até 10 s) → `IActivityManager.shutdown(10 s)` (`shuttingDown`, AppOps, UsageStats, BatteryStats e ProcessStats) → `PackageManagerInternal.shutdown` → rádios (até 12 s) → `lowLevelShutdown`, que grava `sys.powerctl`. O init observa a propriedade e encerra os processos | AOSP `android-15.0.0_r1`: `ShutdownThread.java` e `ActivityManagerService.shutdown` | O `sys.powerctl` é o sinal do framework de que terminou a parte dele. O Free continua com o supervisor, como no init |
| O serviço de propriedades do Aether responde `SET_FAILED` a `sys.powerctl` | [service.rs](../src/subsystems/android/properties/service.rs), `set` | Precisa virar um aviso ao supervisor, sem ação de energia no host |
| O `ShutdownThread` mostra um `ProgressDialog`, pede wakelocks, vibração, `SurfaceControl.notifyShutdown` e grava os checkpoints em `/data/system/shutdown-checkpoints` | Leitura | Riscos a medir na primeira bateria: diálogo sem tela no modo headless, JNI do SurfaceFlinger, arquivos novos no inventário privado |

**Alternativas.**

| Opção | Avaliação |
|---|---|
| A. Manter o SIGTERM direto | Rejeitada: corta trabalho em voo e esconde falhas fatais (fatos de 18/12) |
| B. Estender a drenagem por reflexão a todos os modos | Rejeitada: é réplica do Aether, cobre só o PackageManager e não pausa o app |
| C. Pedir o `IPowerManager.shutdown` original dentro do SystemServer, observar o `sys.powerctl`, verificar a drenagem de forma independente e então liberar | **Escolhida** |

**Sequência alvo (QGK).**

1. **Gate OUT.** O supervisor fecha as admissões da sessão: relé de entrada, novos despachos e novos workers. Evento `session.gate_out`.
2. **Pedido.** O supervisor envia um passo `S` ao dono do SystemServer, que escreve um byte de controle. O controlador chama `IPowerManager.shutdown(false, "aether-session", false)` pela interface pública, como o `cmd power shutdown`. Não usa reflexão.
3. **Await da drenagem.** O supervisor espera o `sys.powerctl` publicado pelo `system_server`, com prazo medido (início em 30 s). O serviço de propriedades aceita o valor só do papel `system_server` e o repassa como aviso de uso único.
4. **Verificação independente.** O retorno do framework não basta. O supervisor confere:
   - o inventário privado sem `*.tmp`, `*-backup.xml` nem `reservecopy` divergente;
   - o app pausado, parado ou saído;
   - a varredura fatal do ADR 084;
   - nenhuma transação Binder pendente no domínio, quando o dono do Binder expuser o contador.
   Evento `session.drain.completed`.
5. **Free.** SIGTERM ao SystemServer e aos filhos, depois SIGKILL no prazo. Eventos `session.free.completed` e `reaped`. Prazo vencido no passo 3 ou 4 gera SIGKILL, o registro `drenagem expirada` e falha do caso positivo.
6. A drenagem `P` por reflexão sai depois que a sequência original passar na matriz. Até lá ela fica como reversão.

**Matriz de validação (fase 4).**

| Caso | Tipo | Resultado esperado |
|---|---|---|
| `activity open` direto, 5 repetições | Positivo | `ShutdownThread` até `Performing low-level shutdown`, `sys.powerctl` observado, inventário limpo, sem assinatura fatal |
| `parallel`, 5 repetições | Positivo | Sem `packages.list.tmp` nem arquivo a mais no inventário |
| Counter visual com cliques e `reset-restored` | Positivo | Drenagem sem a réplica `P`, memória do app relatada antes do Free, sem corrida |
| Reabertura do mesmo ambiente depois do encerramento | Integridade | Pacotes, AppOps e UsageStats lidos sem recuperação de `JournaledFile` ou `AtomicFile` |
| SIGKILL do SystemServer no meio do `ShutdownThread` | Negativo, recuperação | A sessão seguinte sobe e a recuperação original dos arquivos atua. O caso declara a interrupção |
| Prazo de drenagem menor que a duração medida (só no laboratório) | Negativo, prazo | SIGKILL e `drenagem expirada` registrados, caso positivo reprovado |
| `sys.powerctl` gravado por `shell` ou app | Negativo, autoridade | Negado. O supervisor não recebe aviso |
| Depois do Free | Liberação | Nenhum worker vivo da sessão, volume temporário desmontado, descritores e mapeamentos devolvidos ao dono |
| Duração Gate OUT → Free | Desempenho | Medida por fase. O aumento do fim da sessão fica registrado e não esconde falha |

| Campo | Valor |
|---|---|
| Donos | `core/app/activity/managed.rs` (sequência e prazos), `subsystems/android/properties` (aviso do `sys.powerctl`), controlador privado do SystemServer (pedido original). Python só envia o passo |
| Instrumentos | Eventos `session.gate_out`, `session.shutdown.requested`, `session.powerctl.observed`, `session.drain.completed`, `session.free.completed` no `activation.jsonl`. Linhas `ShutdownTiming` do próprio Android |
| Reversão | Reverter o commit. A drenagem `P` fica até a matriz passar |
| Revisão | Se o `ShutdownThread` exigir componente ausente sem equivalente honesto (diálogo, rádio), registrar e decidir com o mantenedor antes de contornar |

### Resultado do build 54 (19/12)

**Sequência implementada.** O passo `S` chega ao `HeadlessServer`, que executa os passos do `ShutdownThread.run` do r1, cada um pelo método original e na ordem original:

1. `ACTION_SHUTDOWN` ordenado, com `FOREGROUND` e `REGISTERED_ONLY`, por até 10 s;
2. `IActivityManager.shutdown(10000)`, que cobre ATM, AppOps, UsageStats, BatteryStats e ProcessStats;
3. `PackageManagerInternal.shutdown()`;
4. `PowerManagerService.lowLevelShutdown`, que grava `sys.powerctl`.

Cada passo roda numa thread com prazo. Ao expirar, o passo imprime as pilhas Java das threads envolvidas e não grava `sys.powerctl`. O supervisor só aceita o valor `shutdown|reboot[,motivo]` do `system_server` durável. Depois verifica o inventário (`*.tmp`, `*.new`) antes do Free.

**Desvio a revisar pelo mantenedor.** A condição de revisão da linha acima foi atingida. `IPowerManager.shutdown` abre o `ProgressDialog` do `ShutdownThread`, que exige HWUI e Choreographer. Sem display, a inicialização falha (status −19), o HWUI aborta e a sessão termina com sinal. Os passos foram compostos sem o diálogo, sem os rádios (não há nenhum) e sem a vibração (não há vibrador). Os demais são os métodos originais. A alternativa seria um `SystemUI` que trate o diálogo. Fica para quando houver display no SystemServer.

**Causas encontradas e corrigidas no caminho, cada uma com evidência no lote indicado:**

| Sintoma | Causa | Correção |
|---|---|---|
| `am.shutdown` preso em `BatteryStatsService.awaitCompletion` (`suites/m05/20261219-034616-c27d9988ee`) | A thread `batterystats-handler` morria no boot: JNI `CpuPowerStatsCollector$KernelCpuStatsReader.nativeIsSupportedFeature` ausente | Unidade r1 original `com_android_server_power_stats_CpuPowerStatsCollector.cpp` (6fc43749…) ligada no `libandroid_servers` canônico (`link-window-manager.py`), com `cputimeinstate.h` r1 (cbdde5e9…). Novo lock `8fe6e77e…` e RELRO no `art-images.tsv`. O `libtimeinstate` já era carregado pelo `libandroid_runtime`: **nenhuma biblioteca nova no processo**. Sem BPF, o original responde "sem suporte" e o coletor recua |
| `ClassNotFoundException: PackageManagerInternal` | Classe dos serviços resolvida no carregador do framework | Carregador do `services` |
| `sys.powerctl` com `ENOENT` | A sessão só cria as áreas de propriedade que usa, e `powerctl_prop` não existia | Área vazia e mutável `powerctl_prop` nas sessões gerenciada (`boot_files.rs`) e LAB (`session.py`) |
| `syscall pendente nr=54` | `FileUtils.setPermissions` depois do `AtomicFile` do `PackageUsage` (`fchownat` system:package_info) | Contrato `system_file_owner`: só `system_server`, sob `/data/system`, uid e gid admitidos. EPERM para arquivo existente, porque o Aether não guarda grupo de arquivo privado arbitrário, e ENOENT para ausente. O `fchown` da lista de pacotes por descritor continua igual |
| `syscall pendente nr=53` (GameManager) | `chmod("AtomicFile[...]")` relativo, o `toString()` do `AtomicFile` | ENOENT quando o primeiro componente relativo não existe em nenhuma visão do convidado, como no Linux |

**Medido (lote `suites/m05/20261219-040828-afec1b2a69`).** Do Gate OUT à drenagem verificada: 435 ms em `reactivation` e 223 ms em `sandbox`, com `headless: framework shutdown completed` e `sys.powerctl` observado. Os casos de reset tardio não pedem o encerramento, por projeto.

**Varredura do ADR 084 ampliada.** Foram dois acréscimos:

- a categoria `exceção não capturada` (`^Exception in thread "`);
- a leitura das sessões LAB pelo nome relativo. Antes elas só entravam no caso depois do lote e não eram lidas.

O resultado são 7 threads do SystemServer mortas em todo caso com SystemServer, já presentes nos lotes dos builds 52 e 53. A bateria `host` do build 54 ficou em **3/8**. Os 5 casos reprovados falham só por essa categoria, e o fluxo de cada um terminou com o código esperado. **A estabilidade não está demonstrada.** A auditoria e a correção ficaram na [AET-168](168-auditoria-servicos-system-server.md), sem ampliar este build.

### Testes arquiteturais e comportamentais

| Teste | Garante | Estado |
|---|---|---|
| `single_owner.py` | Um único dono estático candidato por símbolo exportado em cada papel (ADR 080) | [Recorte AET-156](156-binder-jni-canonico.md#recorte-c-de-2112--oráculo-estático-entre-integrações-do-mesmo-papel), quatro controles ELF, duplicatas internas/nomes versionados e imports entre papéis; inventário real igual |
| `android::runtime` (unitários) | Cada integração tem digest, caminho e linha RX/RELRO admitida | Existe (AET-156) |
| Produção sem `tests/` | Nenhum `include_str!`, `#[path]` ou caminho de `tests/` em `src`, com lista de exceções que só diminui | [Recorte C](evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--insumos-de-compilação-da-produção): dep-info real default 3/keystore 40 com lock e controles 2/2, revalidado após E6/E4/R6c (21/12 06:25). [Importação runtime](evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--entradas-runtime-na-inicialização-do-adaptador-planejamento-2112) hosted 2/LAB12, controles2/2; boot inteiro, direção e migração Q3 pendentes |
| Direção das dependências | Sem import proibido entre pilares (RULES) | A criar |
| Dois consumidores e último OUT | Por capacidade integrada: a saída de um preserva o outro e Free só ocorre depois do último | Parcial (vários donos), completar por linha da matriz |

## Método

Para cada pilar (`core`, `subsystems`, `interfaces`, `platforms`, `shared`) e para o laboratório que ainda carrega produção (`tests/differential/m03.rs`, AET-148):

1. **Medir antes:** repetição de literais, de validações e de sequências; tamanho e coesão dos módulos; arestas proibidas.
2. **Registrar cada oportunidade com os dez campos:** problema, arquivos, duplicação, recurso Rust, invariante, dono, impacto na manutenção, custo de execução e memória, testes, prioridade e dependências.
3. **Medir o custo de cada mudança.**
   - No caminho quente (syscalls, Binder, JNI, memória, sinais): comparar o release antes e depois e inspecionar o código gerado quando a mudança tocar layout ou chamada. A mudança só entra sem custo adicional mensurável.
   - Fora dele, basta mostrar que não há alocação nem despacho novos.
4. **Executar** em incrementos dentro das tarefas donas: AET-156 para o runtime, AET-148 para a sessão, e esta tarefa para o restante. Seguir o ADR 075, com testes junto do dono.

## Linha de base (18/12, HEAD daf2098f)

| Medida | Valor |
|---|---:|
| Literais de SHA-256 em hexadecimal em `m03.rs` / `src` | 129 / 96 |
| `publish_readonly_file` / `publish_filesystem` / `publish_file_relro` em `m03.rs` | 52 / 33 / 17 |
| Abertura `Artifact::Library` com digest literal em `m03.rs` | 17 |
| Variáveis de ambiente `AETHER_TEST_*` distintas em `m03.rs` / `src` | 55 / 49 |
| `#[allow(dead_code)]` em `src` | 2 |
| Maiores módulos (linhas) | `descriptors/private_directory.rs` 2.358 · `descriptors/mod.rs` 1.764 · `descriptors/volume.rs` 1.729 · `binder/parcel.rs` 1.642 · `binder/context_transport.rs` 1.634 |

## Oportunidades iniciais

### Q1 · Digest como valor tipado

- **Problema.** Os digests circulam como `&str` hexadecimal. A validação (64 dígitos minúsculos) e a conversão são repetidas na abertura (`Artifact::open`), nos locks e na busca de RELRO (`art_file_relro(digest)`). Um erro de digitação só aparece em execução.
- **Arquivos.** `core/app/worker/artifact.rs`, `linux/arch/aarch64_darwin/library.rs` e `art-images.tsv`, `m03.rs` e os leitores de lock em `core/app/activity`.
- **Duplicação.** 225 literais, conversões hexadecimais em vários leitores e comparações de texto.
- **Recurso.** Newtype `Sha256([u8; 32])` com construtor `const fn` que decodifica o literal em compilação e um parser de lock que devolve `Result`.
- **Invariante.** Todo digest tem 32 bytes válidos, e a comparação é de bytes.
- **Dono.** `shared/algorithms` para o tipo, consumidores sem mudança de contrato.
- **Impacto.** Erros de digitação viram erro de compilação, e as conversões desaparecem.
- **Custo.** Nenhum em execução: 32 bytes por valor, sem heap.
- **Testes.** Literal inválido rejeitado em compilação (`compile_fail` em doc test), parser de lock com linha truncada, igualdade com o `sha2`.
- **Prioridade.** Alta. Depende de nada e destrava Q2.

### Q2 · Publicação de biblioteca convidada como operação de domínio

- **Problema.** A sequência "abrir verificado → publicar somente leitura → publicar filesystem → publicar RELRO" é repetida à mão. Os intervalos de RELRO às vezes vêm de literais (`0x8000..0xc000`) e às vezes do catálogo. Duas fontes para o mesmo fato.
- **Arquivos.** `m03.rs` (17 sequências), `subsystems/linux/mod.rs` e `art-images.tsv`.
- **Recurso.** Uma função de domínio `publish_library(guest, host, Sha256, fs)` que consulta o RELRO do catálogo pelo digest e falha se a linha não existir. Uma única fonte de RELRO.
- **Invariante.** Nenhuma biblioteca é publicada sem digest verificado e sem linha de RELRO e RX admitida. A ordem das publicações é fixa.
- **Dono.** `subsystems/linux` publica, `core/app/worker` compõe.
- **Custo.** Igual ao atual, porque são as mesmas chamadas.
- **Testes.** Digest sem linha no catálogo, arquivo trocado, ordem de publicação.
- **Prioridade.** Alta, junto do I1 da AET-156.

### Q3 · Papel do processo em vez de combinações de booleanos

- **Problema.** O worker deduz o papel a partir de cerca de 30 booleanos (`queue_probe`, `server_bootstrap_probe`, `activity_thread_probe`, `probe_app`…) combinados com `||` e `&&`, mais 55 variáveis `AETHER_TEST_*`. Combinações inválidas são representáveis. O SystemServer público é um modo de prova.
- **Arquivos.** `m03.rs:1454–1831`, `core/app/activity/{managed, installer, app_worker}.rs`.
- **Recurso.** Um `enum` fechado de papel (SystemServer, instalador, app visual, app), com dados por variante, resolvido uma vez. A lista de integrações JNI fica estática por papel (`android::runtime::profile`). Os modos do LAB ficam num `enum` próprio do driver diferencial.
- **Invariante.** Um processo tem exatamente um papel. As capacidades de cada papel são fixas em compilação, e o caminho público não depende de variável de teste.
- **Dono.** `subsystems/android/runtime` para o perfil, `core/app` para a composição.
- **Custo.** Zero: `match` estático.
- **Testes.** Cada papel publica exatamente sua lista, o LAB continua igual, e um papel desconhecido é recusado.
- **Prioridade.** Alta. É a AET-156 (B2 e B3) junto com a AET-148.

### Q4 · Caminho convidado e descritor como newtypes

- **Problema.** Os caminhos convidados são `&[u8]` ou `&str` livres (`publish_readonly_file(path: &[u8], …)`). O fd convidado, o fd do host, o PID e o UID circulam como `i32` ou `u32` em vários limites. A proposta de arquitetura já registrava `GuestFd` e `GuestTid` como candidatos.
- **Arquivos.** `subsystems/linux/{mod.rs, descriptors/*}` e `subsystems/android/binder/*`.
- **Recurso.** Newtypes `#[repr(transparent)]` (`GuestPath<'a>`, `GuestFd`, `GuestPid`, `AndroidUid`), validados no limite da syscall ou da concessão.
- **Invariante.** Um número do convidado não é usado como recurso do host, e um caminho publicado é absoluto e normalizado.
- **Custo.** Zero, pelo layout transparente. Conferir no release do caminho de syscall.
- **Testes.** Caminho relativo ou com `..`, fd reutilizado, UID trocado.
- **Prioridade.** Média. Seguir por módulo, começando pela publicação (Q2).

### Q5 · Módulos de descritores com baixa coesão

- **Problema.** `descriptors/private_directory.rs` (2.358 linhas), `mod.rs` (1.764) e `volume.rs` (1.729) concentram tabela, ProcFS, volume, diretório privado e concessões.
- **Recurso.** Divisão por responsabilidade com a mesma fachada (`mod.rs`). Typestate para a concessão de diretório (aberto → concedido → revogado) onde a ordem é hoje verificada em execução.
- **Invariante.** Uma concessão revogada não pode ser usada, e o fechamento acontece uma única vez.
- **Custo.** Zero, porque o typestate usa marcadores de tamanho zero.
- **Testes.** Os existentes, mais o caso de uso após revogação rejeitado em compilação.
- **Prioridade.** Média. Depende da leitura completa na fase 1.

### Q6 · Regras de identidade e autorização repetidas

- **A investigar.** Verificação de UID, PID, geração e assinatura no domínio Binder, no volume, na prontidão visual (`visual_request.rs`), no catálogo e nos serviços.
- **Recurso candidato.** Valor `Grant` com geração, emitido por um único dono e consumido por referência. Sem registro global.
- **Prioridade.** A definir na fase 1.

## Plano

| Fase | Conteúdo |
|---|---|
| 1 | Leitura por pilar: `core` e `interfaces`, depois `subsystems/linux`, `subsystems/android`, `platforms` e `shared`. Completar a tabela de oportunidades com os dez campos. Cruzar com a [auditoria de origem](../docs/research/architecture-audit.md) e com a [proposta](../docs/research/architecture-proposal.md) para não repetir decisões já tomadas. |
| 2 | Ordenar por prioridade e dependência e distribuir entre as tarefas donas. Atualizar RULES e ADRs com os princípios aprovados. |
| 3–5 | Incrementos com testes junto do dono, medida de custo no caminho quente e matriz por lote (ADR 075). |

## Critérios de conclusão

- [ ] Tabela de oportunidades completa nos cinco pilares, com os dez campos.
  - [Recorte da investigação C, 20/12](evidencias/157/qualidade-c.md). Onze oportunidades nos cinco pilares e sete capacidades analisadas pelo QGK. A auditoria integral e as provas de cada refatoração permanecem pendentes.
- [ ] Q1 a Q3 implementados com testes e sem custo adicional medido.
- [ ] Nenhum literal de digest fora de lock ou de `const` tipada. Nenhuma variável de teste no caminho público.
- [ ] Princípios no RULES e no ADR 082, e decisões novas registradas.
- [ ] Baseline M00 verificada no encerramento.

## Subtarefas

- [x] Tarefa, linha de base e oportunidades iniciais Q1–Q6 (18/12).
- [x] Princípios do mantenedor no ADR 082 e no RULES (18/12).
- [x] Precedência e integração do QGK no ADR 083 e no RULES. Matriz inicial de integração (18/12).
- [ ] Auditoria de aderência por subsistema com os campos acima.
- [x] Coordenação com a AET-165 e tipos comuns do QGK propostos (18/12).
- [ ] Contrato de inspeção versionado com a AET-165 e primeira adoção de `Generation` e `Participation` num dono integrado.
- [ ] Testes arquiteturais "produção sem `tests/`" e "direção das dependências".
- [ ] Fase 1 por pilar.
- [ ] Q1, Q2 e Q3 junto do lote B da AET-156.
- [x] Investigação do encerramento da sessão diante do Gate OUT e do Free, com proposta registrada (18/12).
- [x] Gate OUT da sessão: aprovação do mantenedor, investigação complementar e plano com matriz (19/12).
- [x] E1. Serviço de propriedades: `sys.powerctl` do `system_server` vira aviso de uso único ao supervisor. Nega os outros papéis.
- [ ] E2. (Implementado no build 54 com testes unitários. Falta a validação viva no Counter visual, que exige o usuário ocioso.) `managed.rs`: passo `S` com Gate OUT, pedido, espera do aviso com prazo, verificação independente e Free. Eventos por fase.
- [x] E3. Controlador do SystemServer: os passos originais do `ShutdownThread` pelo byte de controle, sem o diálogo (desvio registrado em "Resultado do build 54"). Build 54.
- [x] E4. Verificação independente da drenagem: inventário, app e varredura fatal. [Lote próprio 21/12](evidencias/157/power-denial.md#e4--drenagem-com-contador-binder-e-estado-do-app-planejamento-2112) 1/1, oito consultas/sete eventos, 42 recolhidos/fatal0, inventário limpo, autoridade exit0, contador completo da sessão (1508 chamadas, 100 app→SystemServer e 7 callbacks). Validação visual integrada pendente.
- [x] E5. Sessão Python: todos os modos com drenagem pedem `S` antes do Free (build 54). Os casos de reset tardio e de controle não pedem, por projeto.
- [x] E6. Controles negativos de autoridade, prazo e interrupção. Prazo, inventário, saída e valores aceitos verificados offline; recusa Shell viva, interrupção na fase AppOps original e reabertura do mesmo volume próprio aprovadas no LAB em 21/12. [Evidência](evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112). Validação integrada visual pendente.
  - [Recorte E6 Shell](evidencias/157/power-denial.md) (21/12), domínio próprio de propriedades com manager original, prova wire 1/1, status0x24, área própria byte-idêntica, manager e autoridade recolhidos. ELF diagnóstico separado, original fixado. Interrupção de ShutdownThread e reabertura aprovadas no lote repetido 20261221-091205-a70e6c9076; o primeiro FAILED por reconexão LMKD permanece preservado.
- [ ] E7. Matriz da fase 4 e retirada da drenagem `P` por reflexão.
- [ ] E8. Retirada do grupo do app pelo supervisor (`kill(-pid)` hoje negado entre workers).
- [x] Achado de 19/12: [visual-protocol.sh](../tests/differential/visual-protocol.sh) quebrou desde 2ee5d5c9 (AET-149), com `NoSuchMethodException: HeadlessServer.visualInput(int)`. O método perdeu o argumento quando o pacote passou a vir do catálogo, e o teste não acompanhou. O teste não está em nenhuma bateria. Atualizar o teste para o protocolo atual, sem enfraquecer os casos.
  - Recorte independente de 21/12. `HeadlessServer.java:186–206,417–428` consome identidade de catálogo antes de `visualInput()`, lê ação (P retira) seguida de três i32 e só depois consulta o serviço. O teste exclusivamente host ainda chama assinatura anterior. Reprodução `sh tests/differential/visual-protocol.sh`, NoSuchMethodException `022509.IDC0FQIe`. Ajustar a reflexão a zero argumentos e manter P + sentinela, EOF e cinco ações truncadas. Ampliar os cortes a 0–11 bytes após ação, com P dentro de payload incompleto (60 controles); não chegar aos stubs Android. Nenhuma mudança no DEX ou no servidor. Reversão restaura apenas a fixture. Script isolado aprovado em `022529.hOrbCDeJ`, saída 0, 62 verificações de framing (P, EOF e 60 truncamentos). Efeito Android visual e E2 continuam pendentes.


## Reavaliação pela AET-169 (19/12/2026)

Os critérios do QGK valem para as autoridades novas. O encerramento ordenado do SystemServer vira referência e passa ao QuickCore no grupo G9. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).
