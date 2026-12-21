# AET-156 — Uma implementação canônica de JNI do framework por processo

**Marco de aceite** · [M13](../docs/roadmap/roadmap.md#provas-incrementais)

**Estado:** implementação dirigida C do SystemServer canônico e ordem do launcher verificadas em 21/12 (startReg original, 2118 tentativas repetidas retiradas na fixture histórica). I4 parcial, I5–I6, provas visuais e validação integrada permanecem abertas. M13, frente estrutural. Origem: [AET-153](153-mediaplayer-system-server.md). Decisão do mantenedor: [ADR 080](../docs/decisions/decisoes.md#adr-080--uma-implementação-canônica-de-jni-do-framework-por-processo).

## Pedido do mantenedor (18/12/2026)

- Nenhum processo mantém duas implementações de Binder e Parcel, nem quando as duas poderiam ser inicializadas ou os símbolos redirecionados.
- Consolidar numa única biblioteca canônica, de preferência com a identidade e a ABI que o Android espera.
- Separar o que do `libandroid_runtime` original se reutiliza inteiro, quais adaptações do Aether continuam necessárias e quais duplicações somem.
- Resultado: uma implementação, um único dono do estado JNI por processo e um único caminho de integração com o Binder do Aether.
- Não se limitar ao `MediaPlayer`: procurar duplicações iguais entre bibliotecas adaptadas e originais.
- Preservar contratos, isolamento, compatibilidade binária, QGK e Host Native First.
- Avançar em incrementos, com testes diferenciais e medidas de inicialização, memória e desempenho. Eliminar a origem arquitetural, não esconder o sintoma.

## Pedido do mantenedor (18/12/2026, segunda mensagem)

- Fundamentar a consolidação na arquitetura real do Aether e no QGK adaptado, sem nova arquitetura genérica de runtime.
- Leitura integral feita:
  - [RULES](../RULES.md), [QGK](../docs/architecture/qgk.md), [arquitetura](../docs/architecture/arquitetura.md), [proposta](../docs/research/architecture-proposal.md) e [migração](../docs/research/architecture-migration.md);
  - [AET-125](125-qgk-servicos-sob-demanda.md), [AET-130](130-consolidacao-qgk.md) e [AET-148](148-sessao-rust.md);
  - ADRs 001, 002, 007, 008, 039, 077, 079 e 080.
- Preservar os cinco pilares e o QuickCore mínimo. Considerar o QGK completo: Gate IN → Await → Couple → Execute → Gate OUT → Free. As operações extras entram só com necessidade local.
- Não criar `RuntimeManager`, `GateManager`, `GateRouter`, QMAP, registro global, executor ou máquina de estados global.
- Avaliar a estrutura candidata `src/subsystems/android/runtime/` arquivo por arquivo, só onde não houver dono.
- Separar Rust do host e código nativo da ABI Android.
- Propor a localização definitiva dos nativos de produção que hoje estão em `tests/`.
- Fixar as 13 regras permanentes ([ADR 081](../docs/decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único)).
- Auditar código morto e dívida técnica, com números antes e depois.

## Fundamentação na arquitetura existente

| Fonte | O que vale para esta tarefa |
|---|---|
| ADR 008 e QGK §18 | Cada capacidade resolve uma vez e depois é invocada diretamente. Uma nova trait, gerenciador, índice ou roteador só entra se cumprir os oito critérios. Um diretório inspirado no QGK sem efeito sobre posse, resolução ou ciclo de vida não cumpre a filosofia. |
| QGK §5 e §13 (escopos) | O estado JNI do framework tem escopo **por processo**. Ele nasce no bootstrap do worker e morre com o processo. Não é por sessão nem sob demanda. |
| ADR 039 | A única VM é associada a `AndroidRuntime::mJavaVM` antes de qualquer registro. Outra VM é recusada. É ABI interna do binário verificado. |
| ADR 077 | Cada capacidade tem uma única autoridade de decisão por geração. A seleção do produto pertence ao Core, antes dos workers. |
| ADR 001, ADR 018 e QGK §17 | Reaproveitar o upstream quando ele cumpre o contrato. Não duplicar linker, namespaces nem `servicemanager`. |
| ADR 002 | Um pacote Cargo, composição estática. Código carregado dinamicamente é só o código **convidado**. |
| AET-148 | A composição de produção sai do laboratório para o Core. O laboratório (LAB) continua como controle independente. Mudar o caminho de um arquivo não conta como migração. |
| AET-125 e AET-130 | Separar compilado, inicializado e residente. Medir footprint físico, memória privada, CPU ociosa, threads, wakeups e latência do primeiro acesso e dos seguintes. |
| RULES | `core/app` compõe, `subsystems` têm os contratos, `platforms` têm as operações do host, `shared` tem o genérico. `tests/fixtures` guarda as fontes dos binários **de teste**. |

## Auditoria da árvore atual (18/12, HEAD 540a16aa)

### Rust de produção (`src/`, 259 arquivos `.rs`, 75.203 linhas)

| Pilar e módulo | Responsabilidade concreta hoje | Relação com o runtime Android |
|---|---|---|
| `core/app/activity/*` (27 arquivos, 7.617 linhas) | Sessão hospedada: domínio Binder, concessões, serviços, instalador, SystemServer (`managed.rs`), worker do app (`app_worker.rs`), catálogo, volume, prontidão | Inicia os workers ART com argumentos e com cerca de 15 variáveis `AETHER_TEST_*` |
| `core/app/worker.rs` e `worker/artifact.rs` | Composição do worker e verificação de artefatos por digest (`Artifact::Library::open`) | Dono da verificação por digest |
| `subsystems/linux/descriptors` e `mod.rs` | `publish_readonly_file`, `publish_filesystem`, `publish_file_relro` | Dono da publicação no caminho convidado |
| `subsystems/linux/arch/aarch64_darwin` (`art-images.tsv`, `library.rs`) | Catálogo de identidades ELF admitidas: RX e RELRO por SHA-256 | Dono da admissão das bibliotecas JNI do Aether |
| `subsystems/android/*` | Contratos Android: Binder, display, áudio, propriedades, pacote, installd, keystore, lmkd, netd, admissão | Nenhum módulo de runtime ou JNI |
| `src/hosted.rs` | Entrada interna dos workers hospedados | **Inclui `tests/differential/m03.rs` (4.245 linhas) e `bionic_resources.rs` por `#[path]`, sob `#[allow(dead_code)]`** |

### Achados estruturais

1. **A composição de produção mora num arquivo de laboratório.**
   - O SystemServer público entra pelo modo de prova `framework … server-bootstrap` do `m03.rs` (`managed.rs:95–126`).
   - Treze variáveis `AETHER_TEST_<capacidade>=1` ligam ramos dessa prova (`PROCESS_CPUSET`, `SESSION_ALARMS`, `COMPANIONS` e outras). As demais `AETHER_TEST_*` levam valores, como `AOSP_PROFILE`.
   - A seleção, a verificação e a publicação dos nativos de produção estão em `m03.rs:2440–3230`, misturadas com os casos da M03.
   - O `#[allow(dead_code)]` de `hosted.rs:91–97` esconde exatamente esse acoplamento. É o padrão que o mantenedor proibiu.
2. **Os nativos de produção são construídos em `tests/fixtures`.**
   - `framework-probe/build-queue.sh`, `build-classloader.sh` e `system-server/build-native.sh` geram as bibliotecas que todo SystemServer e todo app carregam.
   - As saídas vão para `target/differential/framework-probe`, um diretório de laboratório.
3. **O mesmo JNI do framework existe em seis variantes compiladas, mais o original.** São as variantes de Binder do inventário abaixo. Cada uma recompila `android_util_Binder.cpp`, `android_os_Parcel.cpp` e outros cinco fontes.
4. **A identidade e a ABI ficam com o original só na metade dos casos.** A outra metade liga às cópias (AET-153).

### Variantes: produção ou controle histórico

Leitura dos predicados de `m03.rs` e dos argumentos de `managed.rs`, `installer.rs` e `app_worker.rs`. O inventário de mapas de uma sessão (I0) confirma.

| Biblioteca (saída do build) | Quem carrega | Classe |
|---|---|---|
| `libaether_system_server_binder_pool.so` | SystemServer público (`AETHER_TEST_AOSP_PROFILE`) e instalador | Produção, com cópias |
| `libaether_visual_worker.so` | App visual admitido | Produção, com cópias |
| `libaether_activity_binder_pool.so` | App com `ui_start` fora do perfil visual | A confirmar no I0 |
| `libaether_framework_queue.so` | SystemServer (`server-bootstrap`), instalador, provas | Produção, com cópia |
| `libaether_framework_asset_manager.so` | SystemServer, instalador, app, provas | Produção, com cópias |
| `libaether_classloader.so` | App (`probe_app`), provas | Produção, com cópia |
| `libaether_system_server_process_cpuset.so` | SystemServer público (`PROCESS_CPUSET`) | Produção, adaptação Linux (`prctl`) |
| `libaether_framework_process.so` | Workers de app e provas | Produção, adaptação de nome de processo |
| `libaether_alarm_session.so` | SystemServer (`SESSION_ALARMS`) | Produção, substituto de `libalarm_jni` |
| `libandroid_servers-visual.so` | SystemServer (`visual-jni.lock`) | Produção, substituto de `libandroid_servers` |
| `libaether_incfs_file_profile.so` | Perfis sem `libincfs` original | A confirmar no I0 |
| `libaether_framework_binder.so` | Provas M03 (`binder`, `dispatch`, `asset-manager`, `manifest`) sem `libandroid_runtime` | Controle da M03, sem dono duplo |
| `libaether_system_server_binder.so` | SystemServer sem perfil AOSP (provas M04 e M05) | Controle histórico |
| `libaether_system_server_process.so` | SystemServer sem `PROCESS_CPUSET` (LAB) | Controle histórico |
| `libaether_framework_assets.so` | Provas `assets` e `incfs` | Controle da M03 |
| `libaether_visual_server.so` | Ninguém: nenhum modo do `build-queue.sh` gera mais esse nome e nenhum consumidor o referencia | Artefato órfão em `target/` |

## Fronteira entre Rust do host e código nativo da ABI Android

- O JNI roda **dentro do processo convidado ARM64**, chamado pela VM ART: `JNI_OnLoad`, `RegisterNatives`, `javaObjectForIBinder`. Rust do host não chega a esse estado sem atravessar o convidado. Uma camada `jni/` em Rust do host não teria o que possuir.
- O caminho quente (Parcel e transações) é C++ convidado sobre o `libbinder` original e a UAPI Binder mediada (`subsystems/linux` e `subsystems/android/binder`). Esse caminho continua um só.
- Sobra para o Rust do host:
  - escolher **quais** bibliotecas de integração um papel de processo recebe;
  - verificar o digest;
  - publicar no caminho convidado com RELRO;
  - admitir RX e RELRO no catálogo ELF.
- Esses donos já existem: `core/app/worker/artifact.rs`, `subsystems/linux` e `linux/arch/aarch64_darwin`. Falta tirar a decisão do `m03.rs`.
- Host Native First não se aplica ao JNI do framework: o contrato é a ABI do `libandroid_runtime` (identidade, offsets, `mJavaVM`). Aplica-se às operações de host por trás dele, como áudio, energia e cpuset, através das camadas Linux e `platforms`.

## Estrutura candidata `src/subsystems/android/runtime/`

| Candidato | Dono existente? | Decisão |
|---|---|---|
| `runtime/mod.rs` | Não há módulo Rust que descreva os papéis de processo ART | **Criar**, só quando o I1 tirar a seleção do `m03.rs`. Fachada privada. |
| `runtime/profile.rs` | A escolha está espalhada em predicados de modo de prova (`m03.rs:1471–1831`) e em variáveis `AETHER_TEST_*` | **Criar**. Um `enum` fechado de papéis (SystemServer, instalador, app visual, app) resolve uma vez a lista estática de integrações JNI, sem registro em runtime. Substitui as variáveis de capacidade do caminho público. O LAB mantém seus modos. |
| `runtime/artifacts.rs` | Digests em constantes do `m03.rs`, RELRO em `art-images.tsv` | **Criar** um lock de produção `android-runtime.lock` (caminho convidado, digest, RELRO), lido por `include_str!`. A verificação continua em `Artifact`, a publicação em `linux` e a admissão RX em `art-images.tsv`. Sem duplicar esses donos. |
| `runtime/bootstrap.rs` | Os argumentos do launcher `aether-*-launch` estão em `managed.rs` e `app_worker.rs` (`core/app`) | **Não criar**. A composição do processo pertence a `core/app` (RULES). |
| `runtime/jni/vm.rs` e `runtime/jni/registration.rs` | A responsabilidade é do código convidado (`register_runtime.cpp`) | **Não criar em Rust**. A associação da VM e os registros ficam no C++ convidado, que é o único lugar onde existem. |

## Localização dos nativos de produção

**Decisão do mantenedor (18/12): junto do dono.** O destino é `src/subsystems/android/runtime/native/`. As alternativas abaixo ficam registradas.

**Proposta.** `src/subsystems/android/runtime/native/` com:

- os registradores finos (`register_runtime.cpp`, `register_queue.cpp`, `register_assets.cpp`, `register_classloader.cpp`, `register_process.cpp`, `register_alarm.cpp`);
- os `register_*.cpp` de produção que hoje estão em `system-server/`;
- um `build.sh` único com fontes upstream fixadas por digest;
- o `android-runtime.lock`.

Saída em `target/android-runtime/`, fora de `target/differential`.

- **Motivo.** O dono do contrato é o subsistema Android. `src/` já guarda código não Rust com dono (Swift e `.S` em `platforms`). Não entra nenhum `mod.rs` para o diretório nativo.
- **Alternativa.** Raiz `guest/android/`. Separa os toolchains mais claramente, mas afasta o código do dono e cria um sexto pilar físico, o que contraria o ADR 017.
- **O que continua em `tests/`.** As provas M03 (`FrameworkProbe.java`, `libaether_framework_binder`, `framework_assets`), os probes C de `system-server/` (`*_probe.c`, `scheduler_reference.c`) e os oráculos. Tudo isso é laboratório.

## QGK operacional aplicado ao JNI do framework

| Etapa | Onde acontece | Observação |
|---|---|---|
| Gate IN | Core resolve o papel do processo, escolhe a lista estática e verifica os digests antes do spawn | Uma vez por processo, fora do caminho quente |
| Await | Nenhum | A carga é síncrona no bootstrap do ART. Não há condição externa a esperar. |
| Couple | `System.load` → `JNI_OnLoad`: associa a única VM, recusa outra e chama os `register_android_*` originais | O dono do estado é o `libandroid_runtime` original |
| Execute | Chamadas JNI diretas do ART para o original | Sem intermediário |
| Gate OUT e Free | Fim do processo | Escopo por processo. As páginas de arquivo imutáveis são compartilháveis e o estado mutável é privado. |

As operações extras não se aplicam:

- **Cancel, Try, Await.** A carga é síncrona.
- **Revoke.** A revogação de concessão é feita pelo dono da capacidade (Binder, display), não pelo JNI.
- **Retain, Trim, Suspend, Resume, Reset.** Não há estado reconstruível nem recuperação parcial. Descarregar o JNI exigiria descarregar a VM.
- **Inspect.** Fica no verificador do I0, fora do processo.

A regra 7 do ADR 081 não se aplica dentro do processo: há um único consumidor, a VM.

## Auditoria de código morto e dívida técnica

**Método** (por achado):

1. consumidores diretos e indiretos (`grep` em Rust, Python, shell e locks);
2. FFI, JNI e `dlsym`;
3. features do Cargo;
4. diferenciais e contratos Android;
5. classificação: manter, simplificar, consolidar, substituir, remover ou adiar.

Código inativo e código morto são coisas distintas. Controles negativos e provas de marcos anteriores ficam.

**Linha de base (18/12, HEAD 540a16aa, arquivos versionados):**

| Área | Linguagens: arquivos e linhas |
|---|---|
| `src` | `.rs` 259 / 75.203 · `.S` 9 / 805 · `.swift` 4 / 1.095 · `.h` 1 / 110 · `.java` 1 / 51 |
| `tests/differential` | `.rs` 14 / 7.755 · `.py` 134 / 17.867 · `.sh` 48 / 2.509 · `.c` 7 / 2.271 |
| `tests/fixtures` | `.c` 63 / 6.263 · `.cpp` 38 / 2.930 · `.py` 46 / 9.505 · `.java` 47 / 3.531 · `.sh` 76 / 4.460 · `.swift` 13 / 1.434 · `.S` 8 / 637 |
| `tests/support` | `.rs` 22 / 4.254 · `.py` 14 / 2.501 |
| `tools` | `.py` 2 / 5.113 (adaptador de sessão, AET-148) |

Outros números:

- Dependências Cargo diretas: 3 (`libc`, `miniz_oxide`, `sha2`). Pacotes em `cargo tree`: 14.
- `target/release/aether`: 5.159.328 bytes.
- `#[allow(dead_code)]` em `src`: 2, os dois em `hosted.rs`.
- Bibliotecas JNI do Aether em `framework-probe`: 16 variantes, contando a órfã. Mais `libandroid_servers-visual.so` (1,39 MB).
- Símbolos exportados duplicados com o `libandroid_runtime`: 39–41 por variante de Binder e fila, 13 no AssetManager, 4 nos assets e 1 no ClassLoader.

| Achado | Classe | Destino |
|---|---|---|
| JNI do framework copiado em produção (Binder, Parcel, Log, SystemClock, SystemProperties, EventLog, ServiceManager, MessageQueue, AssetManager, ClassLoaderFactory) | Consolidar | I1–I3, ADR 080 |
| `m03.rs` e `bionic_resources.rs` compilados em produção com `allow(dead_code)` | Substituir | Extrair a seleção de produção para `android::runtime` e `core/app`. O LAB fica no driver diferencial. Liga com a AET-148. |
| `AETHER_TEST_*` como protocolo de produção entre o Core e o worker | Simplificar | Papel tipado (`runtime::profile`). Com a AET-148. |
| `libaether_visual_server.so` | Remover | Artefato sem gerador nem consumidor |
| Seis variantes de Binder com fontes copiadas | Consolidar | Uma integração por papel, sem fontes copiadas |
| `libaether_framework_binder`, `_system_server_binder`, `_system_server_process`, `_framework_assets` | Manter (LAB) | Controles M03, M04 e M05. Retirar só por ADR (I5). |
| Cópias `.inc` de `android_os_Debug`, `FileObserver` e da política do HWUI | Consolidar | I4 |
| Substitutos de `libandroid_servers` e `libalarm_jni` | Adiar | I6. As adaptações de comportamento viram contrato Linux. |
| Duplicações entre Rust, Python, C e Swift (oráculos Python contra produção Rust) | Levantar | Lote de auditoria separado. Oráculos independentes ficam por regra. |

## Plano revisado

- **Lote A, sem mudar comportamento.**
  - Verificador de dono único (I0): estático, sobre os símbolos das bibliotecas publicadas por papel, e sobre os natives registrados.
  - Inventário de mapas de uma sessão pública.
  - Medidas de base: StartServices, Counter, `phys_footprint`, faltas de página, threads, FDs, wakeups em repouso e cliques.
  - Remoção do órfão.
- **Lote B, I1–I3, depois da decisão de localização.**
  - Registradores canônicos no destino aprovado.
  - `android::runtime::{profile, artifacts}` substitui a seleção de produção do `m03.rs`. O LAB não muda.
  - Medidas A/B e matriz da AET-148.
- **Lotes C a E.** I4 a I6, como no plano preliminar.

Commits por lote validado, conforme o ADR 075.

## Lote B (I1–I3), implementação do build 51 (18/12)

**O que mudou:**

- **Nativos de produção** em [`src/subsystems/android/runtime/native/`](../src/subsystems/android/runtime/native/):
  - [`runtime.cpp`](../src/subsystems/android/runtime/native/runtime.cpp): VM única, Binder, Parcel, Log, SystemClock, SystemProperties, EventLog e ServiceManager originais; extras de activity e visual; pool de threads;
  - `queue.cpp`, `assets.cpp` e `classloader.cpp`: registradores finos dos originais;
  - `vm.h`: vínculo único da VM, como no ADR 039;
  - [`build.sh`](../src/subsystems/android/runtime/native/build.sh) por papel, e `inputs.lock` com os insumos fixados sem ler locks de `tests/`.
- **Saídas** em `target/android-runtime/`. Nenhuma fonte de `frameworks/base` é compilada. Cada biblioteca exporta só `JNI_OnLoad`, e as três de Binder exportam também a ponte `android::binderFrameworkEnv()` (ver abaixo). O `--as-needed` reduz os `NEEDED` ao necessário. A recompilação é reprodutível.

  | Papel | SHA-256 | Bytes |
  |---|---|---:|
  | `server` | `e67cf196…` | 8.792 |
  | `activity` | `cdf99943…` | 13.104 |
  | `visual` | `524de121…` | 15.664 |
  | `queue` | `8ade8240…` | 6.168 |
  | `assets` | `3ec52230…` | 7.456 |
  | `classloader` | `52792f3b…` | 6.208 |

  Antes, as cópias somavam 161–175 KB por variante de Binder, 33 KB na fila e 167 KB no AssetManager.
- **Rust:**
  - [`android::runtime`](../src/subsystems/android/runtime/mod.rs): `Role` fechado (`SystemServer`, `App`, `VisualApp`) e a tabela única de integrações, que aplica Q3 da AET-157;
  - os testes verificam digest, caminho e a linha RX/RELRO no `art-images.tsv`, o que aplica Q2: o RELRO sai do catálogo pelo digest, sem os literais `0x4000..0x8000` e `0x8000..0xc000` de antes;
  - sete linhas novas no `art-images.tsv`.
- **Seleção no `m03.rs`:**
  - com `canonical_runtime = ui_start` (o processo do app carrega o `libandroid_runtime`), Binder, fila, AssetManager e ClassLoaderFactory vêm do `android::runtime`;
  - o SystemServer de produção e o instalador mantêm as bibliotecas do build 50 até o I2b (ver a bateria abaixo);
  - o SystemServer de laboratório sem perfil AOSP usa `libaether_runtime_server_direct.so` (`cbc39a81…`), compilado pelo `build-queue.sh` a partir do mesmo fonte de produção;
  - as provas M03 sem o original continuam com as cópias (I5).
- **Verificador:** [`single_owner.py`](../tests/differential/single_owner.py) dá 0 duplicados e 0 imports pendentes nos papéis `app` e `visual_app`. O SystemServer mantém os duplicados do build 50 até o I2b.
- **Locais:** clippy com `-D warnings` aprovado, e 468 testes da biblioteca com keystore aprovados.

**Reversão.** Voltar ao commit anterior: os digests das cópias continuam fixados e os modos de build continuam no `build-queue.sh`.

**Para reproduzir o build:**

```
for r in server activity visual queue assets classloader; do
  src/subsystems/android/runtime/native/build.sh $r
done
```

### Matriz de validação do lote B

| Caso | Esperado | Estado |
|---|---|---|
| `aether test host` (reset, reativação, sandbox, duas sessões em paralelo) | Aprovado, sem janela | **8/8** depois de três correções (lote `suites/m05/20261218-220507-dec36b8d31`, fixado) |
| `cargo test --release --locked --features keystore --lib` | Aprovado | **468** aprovados, 5 ignorados |
| Clippy com `-D warnings` em todos os alvos | Aprovado | Aprovado |
| `single_owner.py` com fechamento de imports | 0 duplicados e 0 imports pendentes nos papéis canônicos | **0 e 0** em `app` e `visual_app`. O SystemServer mantém os números do build 50 até o I2b ([single-owner-b51.jsonl](evidencias/156/single-owner-b51.jsonl)) |
| Controle negativo do oráculo: Binder do servidor sem a ponte | O oráculo acusa o import pendente | Acusa `_ZN7android18binderFrameworkEnvEv` nos dois `libandroid_servers` |
| `aether test m06 --only v6-public --only v6-temporary --only v6-buffer --only v6-focus` | Aprovado | Aguarda o Mac ocioso |
| Fixture `media` (`aether run dev.aether.probes.media`) | Os auxiliares ligam ao `libandroid_runtime` e o SystemServer não cai | Aguarda o Mac ocioso |
| Provas M03 de Binder, fila e assets sem o original | Iguais ao build 50 (cópias inalteradas) | Aguarda |
| Bateria funcional da calculadora | Igual ao build 50 | Aguarda o Mac ocioso |
| A/B do build 50 (`target/ab/aether-b50`) contra o 51 | StartServices, abertura do Counter, `phys_footprint`, faltas de página, threads e cliques, intercalados | Aguarda o Mac ocioso |
| Natives registrados por classe numa sessão (I0 dinâmico) | Nenhum native com dois donos | A instrumentar |

### Bateria do lote B: falhas, causas e correções (18/12)

A primeira bateria `host` do build 51 aprovou 3 de 8 casos (`suites/m05/20261218-214526-f4bb33cfa3`). As falhas tinham três causas independentes, corrigidas em conjunto antes de repetir os casos afetados.

1. **Import pendente.** Os 14 `libandroid_servers*.so` fixados, inclusive o de produção `-audio-policy` (`dcba4833…`) e o `-visual`, importam `android::binderFrameworkEnv()`. O `build-native.sh` renomeia `AndroidRuntime::getJNIEnv()` para esse nome nas cópias de HwBinder e SQLite, e só as cópias antigas de Binder o definiam. O SystemServer caía com `UnsatisfiedLinkError: cannot locate symbol "_ZN7android18binderFrameworkEnvEv"`.
   - **Correção:** o `runtime.cpp` exporta a ponte, que repassa para `AndroidRuntime::getJNIEnv()` do original e não guarda VM própria. A autoridade continua única. A ponte sai no I2b, quando os `libandroid_servers` forem religados ao nome original.
   - **Prevenção:** o `single_owner.py` passou a fechar os imports de cada papel. Todo import forte de uma biblioteca publicada deve resolver num original ou noutra biblioteca do mesmo papel. O controle negativo, com um Binder de servidor sem a ponte, acusa exatamente esse símbolo.
2. **Instalador sem `libandroid_runtime`.** O instalador shell não carrega o original, e o Binder canônico depende dele: `library "libandroid_runtime.so" not found`.
   - **Correção:** o instalador volta ao pool autocontido (`08dc07e0…`). Nesse processo ele é o único dono, porque o original não está carregado.
   - A condição `canonical_runtime` errava ao incluir o instalador.
3. **Dois donos no SystemServer.** Com o original carregado primeiro, pelo Binder canônico, o `libandroid_runtime` liga os próprios símbolos aos originais. As cópias do `libandroid_servers` ligam às delas: `InputWindowHandle` e outros 234 símbolos fortes do I2b. A cópia inicializa o cache de campos e o `SurfaceControl.nativeSetInputWindowInfo` original lê o cache nulo: `JNI DETECTED ERROR IN APPLICATION: fid == null`.
   - No build 50 o original entrava como dependência do servers, e as referências dele ligavam às cópias. Na prática a cópia era o dono único.
   - **Correção:** o SystemServer de produção volta às bibliotecas do build 50 até o I2b. O caminho de laboratório sem perfil AOSP mantém o `server_direct` canônico e fica registrado com o mesmo risco.
   - **Consequência para o plano:** no SystemServer, o I1 depende do I2b. O lote B fica restrito aos processos de app.
4. **Bundle do sandbox.** O caso `sandbox` monta um bundle clonado com o que o worker confinado pode ler, e ele não incluía o novo `target/android-runtime`. O Zygote recebia EOF e o Android recusava o processo do app.
   - **Correção:** o `host/hosted_profile.py` clona o diretório. É uma regra genérica, não um caso por app.

Depois das correções, os casos afetados foram repetidos e o `sandbox` aprovou sozinho. Em seguida o grupo `host` inteiro aprovou 8 de 8.

## I2b · fase 1: o `libandroid_servers` de produção (18/12)

Medido no `libandroid_servers-audio-policy.so` (`dcba4833…`), que o SystemServer público carrega. Receita em [`window-manager-link.json`](../tests/differential/window-manager-link.json), religada por [`link-window-manager.py`](../tests/differential/link-window-manager.py) a partir de um pacote de insumos no store.

- **Tamanho:** 1.088 exportações, das quais **274 duplicam o `libandroid_runtime`** ([lista](evidencias/156/servers-audio-policy-dup-runtime.txt)).
  - Outras 26 duplicam o `libinputflinger_base` (`VibrationElement`, `InputReaderBase`), 10 o `libinput`, 6 o `libinputflinger` e cerca de 30 outras bibliotecas, com uma ou duas cada.
- **38 funções `register_*` duplicadas.** No Android quem chama todas é o `AndroidRuntime::startReg` do Zygote, antes do `SystemServer.main`:
  - HwBinder: `HwBinder`, `HwParcel`, `HwBlob`, `HwRemoteBinder`, `HidlMemory` e `NativeHandle`;
  - SQLite: `CursorWindow`, `SQLiteConnection`, `SQLiteGlobal`, `SQLiteDebug` e `SQLiteRawStatement`;
  - entrada e janela: `InputChannel`, `InputEventReceiver`, `InputWindowHandle`, `InputApplicationHandle`, `KeyEvent`, `MotionEvent`, `KeyCharacterMap`, `InputDevice`, `PointerIcon`, `VerifiedKeyEvent`, `VerifiedMotionEvent`, `DisplayViewport`, `SurfaceSession`, `WindowInfosListener` e `TunnelModeEnabledListener`;
  - demais: `Debug`, `SELinux`, `FileObserver`, `LocalSocketImpl`, `MemoryIntArray`, `ResourceTimer`, `PerformanceHintManager`, `ClassLoaderFactory`, `SensorManager`, `HardwareBuffer`, `GraphicBuffer` e `jni_common`.
- **27 funções `register_*` próprias.** São `com.android.server.*` do `services/core/jni`, como `InputManager`, `LightsService`, `PowerStatsService`, `SensorService`, `Vibrator*`, `HintManagerService`, `BatteryStatsService`, `OomConnection`, `LowMemDetector`, `CachedAppOptimizer` e `SystemClockTime`, mais os registradores do Aether (`display_*`, `private_display`, `power_init`, `suspend_blockers`, `istats`, `memtrack`, `meminfo`, `verity`, `charset`, `color_space`, `package_abi`, `incfs_signature` e `audio_capabilities`). Esse é o conteúdo legítimo do `libandroid_servers`.
- **Origem histórica:** as cópias vêm do tempo em que o `mJavaVM` era nulo (antes do ADR 039). Desde então o servers já tem `NEEDED libandroid_runtime.so`. Ele ainda liga contra as cópias `libaether_framework_binder.so` e `libaether_framework_queue.so`.
- **Fato:** o `libandroid_runtime` fixado exporta `android::AndroidRuntime::startReg(JNIEnv*)`.

### Plano do I2b (fase 2)

1. **Registrador canônico do SystemServer** (`runtime.cpp`, papel `server`): chamar o `AndroidRuntime::startReg` original no lugar da lista de 7 registros, como o Zygote faz.
   - A ordem atual continua: o Binder canônico é a primeira biblioteca carregada, e os registradores do Aether carregados depois sobrescrevem os natives hospedados.
   - **A medir:** custo do `startReg` e natives cujo registro falhe no perfil (item "ainda por levantar").
2. **Receita do servers:** tirar as unidades das 38 funções duplicadas e os objetos `VibrationElement` e `InputReaderBase`. Ligar contra `libinputflinger_base` e contra o `libandroid_runtime`, sem `libaether_framework_*`. Retirar a troca `AndroidRuntime::getJNIEnv()` → `binderFrameworkEnv()` do `build-native.sh` e do `link-window-manager.py`.
3. **Unidades adaptadas** (`input_window_handle_region.o`, `surface_transaction_shadow.o`, `jni_env.cpp`, `input-hosted.o`): ler cada uma.
   - Se depende do estado de uma cópia, passa a usar a API exportada do original.
   - Se só sobrescreve natives hospedados, continua como registrador próprio, registrado depois do `startReg`.
4. **Ponte:** retirar o `binderFrameworkEnv` do `runtime.cpp` quando nenhuma biblioteca publicada o importar. O oráculo prova isso.
5. **Seleção:** o SystemServer público passa ao `Role::SystemServer` canônico. Fila e assets passam ao `android::runtime`, e o `libandroid_servers-visual` passa pelo mesmo procedimento.

**Matriz do I2b:**

| Caso | Esperado |
|---|---|
| `single_owner.py` | 0 duplicados com o `libandroid_runtime` e 0 imports pendentes no papel `system_server` |
| Controle negativo | A receita antiga continua acusada |
| `aether test host` | 8/8 |
| M06 `v6-*` com janela, `media` e calculadora | Iguais ao build 51 |
| `media` | O `libmedia_jni` liga `parcelForJavaObject` ao original, sem queda (AET-153) |
| A/B de StartServices | Custo do `startReg` medido contra o build 51 |

**Riscos:**
- natives hospedados que hoje entram por cópia e passariam a ser sobrescritos pelo original;
- ordem de registro;
- classes ausentes no `startReg`.

**Reversão:** manter os digests do build 51 fixados até o I2b ser aprovado.

## I2b · implementação do build 52 (18/12)

**O que mudou:**

- **SystemServer canônico.**
  - O papel `server` de [`runtime.cpp`](../src/subsystems/android/runtime/native/runtime.cpp) chama o `AndroidRuntime::startReg` original, com as 161 entradas do `gRegJNI` do r1 (`AndroidRuntime.cpp` 8afdfcaf…), como o Zygote faz antes do `SystemServer.main`.
  - Logo depois, reaplica o registro hospedado de `android.os.Process` do launcher (`aether_register_process`): `argv0` sobre o bloco de argumentos e grupo e prioridade de thread pelo Aether, no lugar dos cgroups.
    - O launcher e a integração ficam em namespaces diferentes do linker. O `dlsym`, mesmo com o handle do executável, não alcança a dependência do launcher (medido: `undefined symbol`).
    - O hook é resolvido por `dl_iterate_phdr`, no objeto cujo soname é o do launcher, pela tabela GNU hash dele. As invariantes estão documentadas no fonte.
- **Servers sem cópias.**
  - O `link-window-manager.py --canonical-runtime` tira da receita 48 unidades: cópias de `core/jni`, `InputReaderBase`, `VibrationElement`, o `receiver.o` (r1 sem alteração, da234b52…) e o `jni_env.cpp`, que definia o próprio `AndroidRuntime::getJNIEnv`.
  - Também tira as ligações com `libaether_framework_*`, liga ao `libinputflinger_base` do perfil e remove do registrador as chamadas que o `startReg` já faz.
  - O `DisplayViewport` não está no `gRegJNI`, então continua sendo chamado, agora ligado ao original.
  - O coletor hospedado de `Debug.getMemoryInfo` continua como sobrescrita, com nome próprio (`register_hosted_debug_memory_info`).
  - Os usuários de `binderFrameworkEnv` (`power_init_input.cpp` e `input-hosted.o`) passam a ligar ao `AndroidRuntime::getJNIEnv` original, por alias e por `llvm-objcopy --redefine-sym`.
- **Um JNI para os dois SystemServers.** O visual só diferia pelo `VelocityTracker`, que o `startReg` registra.
  - Resultado: `libandroid_servers-audio-policy-canonical.so`, `aced254d…` ([lock](../tests/differential/audio-policy-canonical-jni.lock)).
  - Exportações: 1.088 → 689. Duplicados fortes com o `libandroid_runtime`: 235 → **0**. Restam 79 fracos (templates e typeinfo), que o Bionic liga ao primeiro definidor.
- **Ponte:** o `binderFrameworkEnv` saiu da produção e ficou só no modo de laboratório do `build-queue.sh` (`AETHER_LEGACY_SERVERS_JNI`).
- **Seleção no m03:** o SystemServer público (`audio-policy`) usa o `Role::SystemServer` canônico, mais fila, assets e o JNI acima. As outras variantes de `libandroid_servers` são controles de laboratório.
- **Oráculo:**
  - conta só duplicados fortes, que reprovam, e reporta os fracos à parte;
  - no build 52, **todos os papéis de produção dão 0 duplicados e 0 imports pendentes**, e a saída é 0 ([single-owner-b52.jsonl](evidencias/156/single-owner-b52.jsonl));
  - o controle negativo com o servers antigo acusa 248 duplicados fortes e o import da ponte.

**Natives que passaram a existir.** O `startReg` registra natives que antes faltavam: `LongMultiStateCounter`, `UEventObserver`, `Process.killProcessGroup`, `setProcessGroup`, `Debug.getPss` e outros. Os que alcançam interfaces de kernel ausentes no host recebem contrato Linux honesto, por regra genérica:

| Chamada | Antes | Agora |
|---|---|---|
| `socket(AF_NETLINK, SOCK_DGRAM, NETLINK_KOBJECT_UEVENT)` | Worker encerrado (`família de socket fora do perfil`) | `-EAFNOSUPPORT`, como os outros protocolos netlink sem assinatura. A sessão não tem dispositivos Linux |
| `kill(-pgid ou outro pid)` de um worker que não é app | Worker encerrado (`kill fora do perfil`) | `-EPERM`: nenhum worker tem `CAP_KILL` sobre outro, e a vida de cada um pertence ao supervisor. O próprio processo, o próprio grupo, `-1` e `0` continuam fora do perfil |
| `gzopen("/proc/config.gz")` em `Debug.isVmapStack`, chamado quando um app morre | `CHECK` fatal em `android_os_Debug.cpp:785` (`Kernel configs could not be fetched`) e SystemServer com saída 3 | `/proc/config.gz` da ABI Linux convidada, somente para `system_server`, como `/proc/meminfo`: gzip com bloco *stored*, apenas `CONFIG_64BIT`, `CONFIG_ARM64`, `CONFIG_ARM64_16K_PAGES`, `CONFIG_IKCONFIG(_PROC)` e `# CONFIG_VMAP_STACK is not set`. Kernels Android 15 exigem `CONFIG_IKCONFIG_PROC`. Nenhuma opção é declarada sem implementação ([libvintf KernelConfigs.cpp r1](https://android.googlesource.com/platform/system/libvintf/+/refs/tags/android-15.0.0_r1/KernelConfigs.cpp)) |
| `Debug.getGpuTotalUsageKb` no mesmo relatório de memória | `abort()` sem mensagem em `BpfMapRO("/sys/fs/bpf/map_gpuMem_gpu_mem_total_map")`, porque `bpf()` responde ENOSYS. Ocorria em **todas** as execuções de `reset-restored`. O caso só passava quando o SIGTERM chegava antes da syscall pendente `rt_tgsigqueueinfo` | Native hospedado registrado depois do `startReg`, como o de `Process`, que devolve `-1`. É a mesma resposta do ramo "mapa inválido" de `ReadProcessGpuUsageKb`, que o construtor de [BpfMapRO r1](https://android.googlesource.com/platform/packages/modules/Connectivity/+/refs/tags/android-15.0.0_r1/staticlibs/native/bpf_headers/include/bpf/BpfMap.h) não deixa alcançar. O kernel convidado continua sem BPF |

**Pendente para a AET-157:** encaminhar os pedidos de término do SystemServer ao supervisor, como retirada no QGK, em vez de só negá-los.

### Matriz do build 52

Medições de 18/12, entre 22h e 23h50 no horário local (Mac Apple Silicon, macOS 27.0). Todos os lotes foram fixados com `.keep` e passaram pela varredura fatal do [ADR 084](../docs/decisions/decisoes.md#adr-084--falha-fatal-nos-logs-reprova-o-caso-positivo).

| Caso | Esperado | Observado |
|---|---|---|
| `single_owner.py` | Saída 0 | **0**: nenhum duplicado forte e nenhum import pendente em `system_server`, `app` e `visual_app`; 79 símbolos fracos compartilhados no servers canônico. O comando de reprodução está logo abaixo da tabela. [single-owner-b52.jsonl](evidencias/156/single-owner-b52.jsonl) |
| `cargo test --release --locked --features keystore --lib` | Aprovado | 471 aprovados, 5 ignorados. Inclui os novos testes de `sockets`, `kill_tests` e `procfs` |
| `cargo clippy --all-targets -D warnings` | Sem avisos | Sem avisos |
| Executor de lotes (`tests/support`, `unittest`) | Aprovado | 15 testes. Inclui os 2 novos da varredura fatal |
| `aether test host` | 8/8 | **8/8 em três baterias seguidas com a varredura fatal ativa**: `suites/m05/20261219-023110-4251122c37`, `…023241-890eea6bd1` e `…023409-010824b70d`. O relatório de memória rodou nas três sessões de `reset-restored`, sem abort. A primeira bateria deu 3/8, por `Process.setThreadGroup`; depois vieram `DisplayViewport`, `uevent`, `kill` de grupo, `/proc/config.gz` e `getGpuTotalUsageKb`, corrigidos nessa ordem |
| M06 com janela: `v6-public`, `v6-temporary`, `v6-buffer`, `v6-focus`, `v6-counter`, `v6-input` | Iguais ao build 51 | **16/16** com a varredura fatal (`suites/m06/20261219-023555-48a4c3c7c3`) |
| Fixture `media` (AET-153) | Sem `fid == null` | Sem execução válida. No app, o caso continua bloqueado pela falta do `libmedia_jni` no perfil (P6). No SystemServer, o gatilho depende do carregador (P2). Pela leitura de símbolos, o oráculo mostra uma só cópia do `libandroid_runtime`, o que elimina a H4 por construção. Isso não é execução |
| **Estabilidade** (pedido do mantenedor) | Sessões repetidas sem queda nem falha fatal nos logs, encerramento `-15` | **Demonstrada nas baterias acima**, que somam 6 baterias `host` e 16 casos M06 sem assinatura fatal. A série anterior, sem a varredura, tinha aprovado 3 vezes um `reset-restored` com abort mascarado. Em uma repetição sob carga média 13 do host houve 2 falhas por "Activity Probe ausente" (104 s), sem assinatura fatal. Corrida intermitente conhecida: `packages.list.tmp` cortado pelo SIGTERM em `parallel` (1 de 3), registrada na [AET-157](157-qualidade-arquitetural.md#encerramento-da-sessão-operações-assíncronas-e-gate-out-e-free-1812) |
| **Desempenho** (pedido do mantenedor) | A/B intercalado ABBA do build 50 contra o 52, abrindo o Counter (10 + 10). Os resultados estão na tabela abaixo | Ganhos em `InitBeforeStartServices` e na memória do app, uma regressão depois do desbloqueio e o resto neutro. Lote `suites/aet118/20261219-023935-81031429be`, [ab-b50-b52.jsonl](evidencias/156/ab-b50-b52.jsonl) |

Comando do oráculo:

```sh
. tests/fixtures/ndk.sh
R=target/differential/art/high-heap-apex/files
F=target/m05-window-manager/profile-final/system/lib64
set -- --resolve $F --resolve $R/system/lib64 --resolve $R/apex/com.android.runtime/lib64/bionic --resolve target/differential/aet-030-alarm-upstream/assets-clock
for d in $R/apex/*/lib64; do set -- "$@" --resolve "$d"; done
python3 tests/differential/single_owner.py --nm "$ndk_bin/llvm-nm" --system $F "$@"
```

**A/B do build 50 contra o 52** (medianas, n = 10 por regime, em ms ou MiB).

| Medida | Build 50 | Build 52 | Leitura |
|---|---:|---:|---|
| `InitBeforeStartServices` | 807 | 554,5 | −252 ms |
| `StartServices` | 4182 | 4173,5 | Neutro |
| `StartPackageManagerService` | 1280,5 | 1274 | Neutro |
| `system_server_to_offers` | 3939 | 3998 | +59 ms, dentro da dispersão |
| `preview_open` | 3330 | 3276 | −54 ms |
| `first_frame_ms` | 134,6 | 120,2 | −14 ms |
| `prepare_to_first_frame` | 7967 | 8437 | **+470 ms** |
| Desbloqueio → despacho, por sessão | 92–850 (mediana de cerca de 283) | 272–893 (mediana de cerca de 664) | **Regressão**, ver abaixo |
| Footprint do SystemServer no fim | 137,4 | 138,1 | Neutro |
| Threads do SystemServer | 132 | 133 | Neutro |
| Faltas no `preflight` | 33 950 | 34 103 | Neutro |
| Footprint do app (`core.visual.finish`) | 103,1 | 88,1 | −15 MiB |

**Regressão depois do desbloqueio (aberta).**

- **Fato medido.** Depois do USER_UNLOCKED, o shell faz quatro transações Binder até o despacho. No build 52, as respostas de `114 → 11` e `11 → 169` levam até 286 e 557 ms. No build 50 ficavam entre 20 e 60 ms. O CPU total do SystemServer no perfil amostrado de 10 s caiu cerca de 10% (5736 contra 6347 amostras, [b50](evidencias/156/profile-b50-system-server.txt), [b52](evidencias/156/profile-b52-system-server.txt)), sem ponto quente novo.
- **Hipótese.** É espera, não cálculo: o trabalho pós-desbloqueio que passou a rodar com os natives originais (leitores de CPU e wakelock do BatteryStats: 35 → 56 linhas) disputa locks ou threads Binder com o PackageManager.
- **Próximo instrumento.** Amostrar por thread só na janela do desbloqueio (`guest_profile.py report --thread`) e registrar a espera por lock do PMS.
- A latência de clique ficou fora deste A/B: o executor do M06 só usa o binário atual.

**Investigação causal (19/12, antes de qualquer otimização, pedido do mantenedor).**

Ferramenta: [ablation.py](evidencias/156/ablation.py). Para cada sessão, ela copia a biblioteca do regime no caminho servido, intercala os regimes em ABBA e devolve a biblioteca original no fim. O digest servido conferido depois de cada lote é `800ad25b…`. Dados por sessão: [unlock-ablation-b50-b52-x1.jsonl](evidencias/156/unlock-ablation-b50-b52-x1.jsonl).

| Lote | Regime | Desbloqueio → despacho (ms), mediana e faixa |
|---|---|---|
| `target/ab/ablation-x1-20261219-030839` (6 + 6) | b52 | 198 (145–576) |
| | X1: b52 sem os natives de `LongMultiStateCounter` | 196 (138–753) |
| `target/ab/ablation-b50-20261219-031223` (6 + 6) | b50 | 172 (87–769) |
| | b52 | 316 (101–665) |

Fatos medidos:
- **O intervalo é bimodal nos dois builds.** Somando os dois A/B intercalados, o modo lento (acima de 500 ms) aparece em 4 de 16 sessões no b50 e em 8 de 16 no b52. A diferença das medianas é 289 ms, com p = 0,029 num teste de permutação. Só no lote desta rodada, p = 0,133.
- **O fim a fim não piorou nesta rodada.** O `prepare_to_spawn` foi de 8276 ms no b50 e 8204 ms no b52.
- **X1 não muda o intervalo.** Os leitores do BatteryStats (`LongMultiStateCounter`) estão descartados como causa.
- **Os serviços não explicam o intervalo.** A soma dos `onUnlockedUser` de todos os SystemServices fica em torno de 30 ms em todas as sessões, sem relação com o intervalo: a sessão de 87 ms e a de 769 ms têm o mesmo perfil. Os maiores são ATMS, PeopleService e HealthConnect, com 5–22 ms cada.
- **A tempestade do BOOT_COMPLETED é igual em todas as sessões.** Logo depois do desbloqueio, o ActivityManager tenta iniciar os receptores de `android.ext.services`, `com.android.packageinstaller`, `com.android.permissioncontroller` e `com.android.shell`. Todas as tentativas falham no Zygote e geram pilhas, force-stops e falha de fs-verity nas permissões. São cerca de 390 linhas na janela, tanto nas sessões lentas quanto nas rápidas, e tudo acontece nos primeiros ~90 ms.
- **O modo lento é espera de entrega, não trabalho do PackageManager.** Só dá para medir no b50, porque o JNI canônico do b52 não imprime `onTransact()`:
  - na sessão b50-03 (769 ms), a transação 11 do shell ao PackageManager esperou 534 ms até alguma thread Binder do SystemServer começar a atendê-la;
  - nas sessões rápidas, essa espera ficou entre 5 e 36 ms;
  - durante a espera, as duas únicas threads do pool (7 e 50) estavam em transações longas de entrada, iniciadas em 01.270 e 02.529;
  - a terceira thread (157) foi criada por volta de 02.51–02.53, junto das tids 131 e 155, mas só atendeu a primeira transação em 05.245.

Hipóteses, a provar antes de otimizar:
- **H1.** O crescimento do pool Binder do SystemServer atrasa. O BR_SPAWN_LOOPER sai na hora certa ([binder.rs](../src/subsystems/linux/binder.rs), `request_looper`), mas a thread nova demora a ficar utilizável. Candidatos:
  - a anexação à JavaVM (`javaThreadShell`) durante a tempestade;
  - o `spawn_pending` preso até o BC_REGISTER_LOOPER.
- **H2.** As duas transações longas de entrada vêm do trabalho disparado pelo BOOT_COMPLETED para componentes que o app não usa (instalador, controlador de permissões, ext.services), que o QGK ativaria sob demanda. Se H2 se confirmar, a disputa é estrutural e também aparece no b50, mais rara.
- O b52 cai mais vezes no modo lento. Isso combina com o interpretador `switch` visto na amostragem da janela, que deixa as transações longas ainda mais longas.

**Build 53 (entrega separada).** A tentativa de despejar as pilhas do SystemServer com SIGQUIT parou em três syscalls do ART: 120, 121 e 270. As três agora têm contrato na camada Linux ([dispatch.rs](../src/subsystems/linux/dispatch.rs), [scheduling.rs](../src/subsystems/linux/threads/scheduling.rs)):

- `sched_getscheduler` devolve a classe de qualquer thread do próprio processo;
- `sched_getparam` devolve a prioridade 0 da classe normal;
- `process_vm_readv` só lê a memória do próprio processo, com cópia parcial por página. Outro pid recebe `ESRCH`, e flags ou vetores demais recebem `EINVAL`.

O despejo continua bloqueado pelo `tgkill` com o sinal de tempo real 33, que não tem equivalente no Darwin. Esse caminho foi trocado pela ablação.

Validação:
- testes unitários com 473 aprovados e 5 ignorados, incluindo `process_vm_readv_copies_own_memory_only` e `scheduling_class_is_visible_for_threads_of_this_process_only`;
- clippy sem avisos;
- `aether test host` 7/8, no lote `suites/m05/20261219-032153-fd8fb2f026`, fixado. O `parallel` falhou pelo inventário privado com um arquivo a mais. É a corrida conhecida do encerramento abrupto, registrada na AET-157 e corrigida pelo plano E1–E8 de lá. Repetido sozinho, passou 3/3: `…032424-6c46d761be`, `…032443-64424aec03` e `…032501-6800c8fb63`;
- nenhuma assinatura fatal.

Próximo instrumento: um registro do pool Binder sob demanda, sem custo quando desligado. Ele marca, com relógio monotônico, o pedido de spawn, o registro, a espera e a primeira entrega por tid, além do código, do descritor e do chamador das transações de entrada que passam de 100 ms. O canal de diagnóstico continua sendo o da sessão (`trace` do dono), nunca uma variável de teste. Esse registro decide entre H1 e H2. Só depois entra uma otimização: thread pronta antes, ou ativação sob demanda dos receptores.

### Revisão da resolução manual de símbolos do build 52 (pedido do mantenedor, 19/12)

**O que existe.** `registerHostedProcess` em [runtime.cpp](../src/subsystems/android/runtime/native/runtime.cpp):

1. percorre `dl_iterate_phdr`;
2. escolhe o objeto cujo nome termina em `libaether_system_server_process.so`;
3. lê o `PT_DYNAMIC` (`DT_SYMTAB`, `DT_STRTAB` e `DT_GNU_HASH`);
4. busca `aether_register_process` na tabela GNU hash;
5. chama o hook, que registra de novo os natives hospedados de `Process` depois do `startReg`.

**Correção do código (leitura).**

- **Correto para ELF64 ARM64:**
  - o hash `h*33 + c`;
  - o salto de `bloomWords` palavras de 64 bits;
  - o fim da cadeia pelo bit 0;
  - a exigência de `STT_FUNC` definido.
- **Entrada confiável:** o arquivo é verificado por digest antes do mapeamento. A busca roda uma vez, sob o lock de bibliotecas do ART, e o objeto vive enquanto o processo viver.
- **Ressalvas menores:**
  - não confere `STB_GLOBAL`/`STB_WEAK`;
  - não limita o índice ao número de símbolos;
  - não usa o filtro bloom (só desempenho).

**Problema de arquitetura.**

- A busca contorna de propósito o isolamento de namespaces do linker. A ligação entre a biblioteca de runtime e o launcher é um contrato implícito, por nome de arquivo e de símbolo: o linker não o enxerga, e o oráculo de dono único também não.
- A causa é de ordem. O launcher registra os natives hospedados antes do `InvokeMain`, e o `startReg` roda depois, dentro do `System.load` da biblioteca de runtime, apagando o registro do launcher.
- O Zygote faz o contrário: `startReg` primeiro e registros do processo depois.

**Alternativas.**

| Opção | Leitura | Decisão |
|---|---|---|
| A. Manter, endurecida (binding, limite e bloom) | Funciona, mas o contrato continua implícito | Só como estado de transição |
| B. Liberar a biblioteca do launcher no `ld.config.txt` e usar `dlopen(RTLD_NOLOAD)` + `dlsym` | O `ld.config.txt` é o original fixado (`art.lock`, 24659147…). Alterá-lo muda o contrato de namespaces do Android | Rejeitada |
| C. **O launcher dono da ordem.** Antes do hook, o launcher carrega a biblioteca de runtime pela JNI (`System.load` no carregador de boot, que resolve no namespace `system`). O `startReg` roda, o launcher aplica os registros hospedados e só então chama o `InvokeMain`. O bootstrap Java do SystemServer deixa de carregar essa biblioteca | Mesma ordem do Zygote, sem busca de símbolo nem leitura de ELF. O dono da política do processo (launcher) aplica a política dele. Precisa provar que o `System.load` sem frame Java resolve no namespace `system` e que nenhum outro papel carrega a biblioteca de novo | **Recomendada** |

**Plano da opção C (entrega separada, I4).**

- **Mudanças:**
  - o `activity_launch.cpp` gerado pelo `build-queue.sh` ganha o carregamento antes do `aether_register_process`;
  - o `runtime.cpp` do papel `server` perde `findHook` e `registerHostedProcess`;
  - o bootstrap do SystemServer deixa de chamar `System.load` dessa biblioteca;
  - o `Debug.getGpuTotalUsageKb` hospedado vai para o registro do launcher, junto dos natives de processo.
- **Controles negativos:**
  - sem o carregamento prévio, o `Process.setThreadGroup` original volta e o caso precisa falhar com `SecurityException`;
  - uma segunda carga da biblioteca por outro carregador precisa falhar visivelmente.
- **Validação:** a matriz do build 52 inteira mais o oráculo.

## Origem do problema (fatos e leitura de código)

- O `tests/fixtures/framework-probe/build-queue.sh` compila cópias de fontes do `libandroid_runtime` r1 em bibliotecas próprias. As adaptações são mecânicas:
  - retira `#include <android_runtime/AndroidRuntime.h>`;
  - troca `AndroidRuntime::getJNIEnv()` por `android::binderFrameworkEnv()` ou `android::frameworkEnv()`;
  - inclui os shims `jni_wrappers.h`, `register_binder.h` e `register_assets.h`.
- O `binderFrameworkEnv()` (`register_binder.cpp`) é `vm->GetEnv(..., JNI_VERSION_1_4)`. É o mesmo que o `AndroidRuntime::getJNIEnv()` original faz com `AndroidRuntime::mJavaVM`.
- **Causa histórica:** a VM hospedada não nasce de `AndroidRuntime::startVm`, e o `mJavaVM` ficava nulo. Desde o [ADR 039](../docs/decisions/decisoes.md#adr-039--controle-local-de-exposição-sonora-e-registro-jni-na-vm-da-sessão), o bootstrap associa a mesma VM ao símbolo exportado `_ZN7android14AndroidRuntime7mJavaVME` (`runtimeVm` em `register_audio_policy.cpp` e `register_thread_pool.cpp`). A razão da cópia deixou de existir.
- O `libandroid_runtime.so` fixado (92d438da…) exporta `AndroidRuntime::startReg`, `AndroidRuntime::javaCreateThreadEtc` e `AndroidRuntime::mJavaVM`. Os `register_android_*` estão ali também.
- **Sintoma demonstrado:** o `libmedia_jni` liga `parcelForJavaObject` à cópia original, de offsets nulos, e o SystemServer aborta (AET-153). O inverso também existe: código do Aether liga às próprias cópias e o JNI original às originais. São dois estados de `BinderProxy`, `JavaBBinder`, `DeathRecipientList` e `Parcel` no mesmo processo.

## Inventário (18/12, `llvm-nm -D --defined-only` contra o `libandroid_runtime` fixado)

### Cópias exportadas que coexistem com o original no mesmo processo

| Biblioteca do Aether | Processos | Símbolos sobrepostos | Conteúdo duplicado |
|---|---|---:|---|
| `libaether_system_server_binder_pool.so` · `_binder.so` · `libaether_activity_binder_pool.so` · `libaether_visual_worker.so` · `libaether_visual_server.so` · `libaether_framework_binder.so` | SystemServer, instalador, app, provas | 39–40 | `android_util_Binder`, `android_os_Parcel`, `android_os_SystemClock`, `android_os_SystemProperties`, `android_util_Log`, `android_util_EventLog`, `android_os_ServiceManager`. Inclui `JavaBBinder`, `DeathRecipientList`, `javaObjectForIBinder`, `ibinderForJavaObject`, `parcelForJavaObject`, `createJavaParcelObject` e as contagens do `Debug` |
| `libaether_framework_queue.so` | SystemServer e provas (o app já registra o `MessageQueue` original) | 41 | `android_os_MessageQueue` (`NativeMessageQueue`) |
| `libaether_framework_asset_manager.so` · `libaether_framework_assets.so` | SystemServer, app, provas | 13 · 4 | `android_util_AssetManager`, `ApkAssets`, `StringBlock`, `XmlBlock`, `OverlayConfig`, `android_os_Trace`, `gAssetManagerOffsets` |
| `libaether_classloader.so` | provas | 1 | `ClassLoaderFactory` |

### Resultado do verificador de dono único no build 50 (lote A)

Verificador: [`single_owner.py`](../tests/differential/single_owner.py), que compara os símbolos dinâmicos exportados com os das 197 bibliotecas originais do perfil. Resultado completo em [single-owner-b50.jsonl](evidencias/156/single-owner-b50.jsonl).

| Papel e biblioteca | Exportados | Duplicados | Forte (código / dados) | Originais atingidos |
|---|---:|---:|---|---|
| SystemServer e instalador · `libaether_system_server_binder_pool.so` | 84 | 43 | 32 / 1 | `libandroid_runtime` 40, `_lazy` 3 |
| SystemServer e instalador · `libaether_framework_queue.so` | 45 | 41 | 32 / 9 | `libandroid_runtime` |
| Todos · `libaether_framework_asset_manager.so` | 38 | 13 | 11 / 1 | `libandroid_runtime` |
| SystemServer · **`libandroid_servers-visual.so`** | 1.087 | 362 | 235 / 12 | `libandroid_runtime` 274, `libinputflinger_base` 26, `libinput` 10, outras 30 |
| App visual · `libaether_visual_worker.so` | 84 | 43 | 32 / 1 | `libandroid_runtime` 40, `_lazy` 3 |
| App visual · `libaether_classloader.so` | 2 | 1 | 1 / 0 | `libandroid_runtime` |
| `_process_cpuset`, `_alarm_session`, `_framework_process` | 17, 7, 17 | 0 | — | — |

**Achado novo.** O `system-server/build-native.sh` compila 31 fontes `core/jni` do `libandroid_runtime` dentro do substituto de `libandroid_servers`. Elas aparecem exportadas, não só com ligação interna, enquanto o original também está carregado:

- HwBinder: `android_os_HwBinder`, `HwParcel`, `HwBlob`, `HwRemoteBinder`, `HidlMemory`, `NativeHandle` e `EphemeralStorage`. São vtables de `JHwBinder`, `JHwParcel` e `HwBinderDeathRecipientList` em segunda cópia.
- SQLite: `SQLiteConnection`, `SQLiteCommon`, `SQLiteDebug`, `SQLiteGlobal`, `SQLiteRawStatement` e `CursorWindow`.
- `android_os_Debug`, `android_os_SELinux`, `android_net_LocalSocketImpl`, `android_media_AudioSystem` e `android_util_FileObserver`.
- `android_util_MemoryIntArray`, `android_util_CharsetUtils` e `ResourceTimer`.
- `ClassLoaderFactory`, `NativeLibraryHelper`, `VerityUtils` e `IncrementalManager`.

Há também a entrada de eventos (`NativeInputEventReceiver`, `NativeInputChannel`, `InputWindowHandle`) e `VibrationElement` do `libinputflinger_base`.

Algumas dessas cópias carregam adaptações do Aether, como verity, biblioteca nativa, charset e incremental. As demais são cópias puras. Entram como **I2b**, logo depois do Binder: o original registra, e o que for adaptação vira contrato Linux ou registro fino de um único native, sem copiar o fonte.

### Cópias de ligação interna (`.inc`) cujo original também está carregado

O `nm` não as vê. Levantadas pela leitura de `tests/fixtures/system-server/build-native.sh`:

| Fonte copiada | Original carregado | Risco |
|---|---|---|
| `android_os_Debug.cpp` (meminfo e process) | `libandroid_runtime` | Dois registros de natives de `android.os.Debug` |
| `android_util_FileObserver.cpp` | `libandroid_runtime` | Estado do observador |
| `hwui` `Properties.cpp`, `MemoryPolicy.cpp` e `android_graphics_HardwareRenderer.cpp` (`hwui-policy-*.inc`) | `libhwui` | Estado estático de propriedades do HWUI em duas cópias |

### Substitutos cujo original não é carregado (sem dono duplo, mas fork do upstream)

- `libandroid_servers`: `com_android_server_SystemServer.cpp`, `PowerManagerService`, `PowerStatsService`, `BatteryStatsService` (rails), `OomConnection` e `LowMemDetector`.
- `libalarm_jni`: `AlarmManagerService`, com a adaptação comportamental do `timerfd` para `CAP_WAKE_ALARM`.

Ficam para um incremento posterior, depois dos duplicados reais.

### Ainda por levantar (fase 1)

- [ ] Registros de natives Java por classe e por biblioteca, em execução: nenhum método pode ter dois donos.
- [ ] Dependências e custo de carga do `libandroid_runtime` nas provas que hoje não o carregam (`binder`, `dispatch`, `queue`, `asset-manager`). São casos da M03 e da baseline M00: não podem ser enfraquecidos sem ADR.
- [ ] Natives do `startReg` que o perfil não pode registrar (classes ausentes, efeitos na carga) e o custo dele, comparado ao registro seletivo atual.
- [ ] Outras bibliotecas adaptadas com original carregado, fora do `framework-probe` e do `system-server`.

## Plano preliminar (fase 2, a completar antes de implementar)

**Alvo:** o `libandroid_runtime` original é o único dono dos natives e do estado JNI do framework em cada processo hospedado. A biblioteca do Aether vira uma integração sem fontes copiadas, com três papéis:

1. Associar a única VM ao `AndroidRuntime::mJavaVM`, recusando outra VM (já é o ADR 039).
2. Chamar os `register_android_*` originais na ordem do `gRegJNI` r1, ou o próprio `startReg`, conforme a medida.
3. `androidSetCreateThreadFunc(AndroidRuntime::javaCreateThreadEtc)` e `ProcessState::self()->startThreadPool()`, como o Zygote faz.

O caminho do Binder do Aether continua um só: `libbinder` original sobre a UAPI mediada.

| Incremento | Conteúdo | Medidas e controles |
|---|---|---|
| I0 | Instrumento: verificador de dono único, estático (símbolos e natives por biblioteca) e dinâmico (registro por classe). Linha de base. | Abertura do SystemServer (StartServices), abertura do Counter, `phys_footprint` dos workers, microbenchmark de transação Binder, cliques |
| I1 | Binder, Parcel, Log, SystemClock, SystemProperties, EventLog e ServiceManager pelo original. As fontes copiadas saem do build. | Suítes M03–M06 de Binder, matriz da AET-148, auditorias, fixture `media` e sessão com o gatilho de carregador (AET-153) |
| I2 | MessageQueue pelo original também no SystemServer | Idem |
| I3 | AssetManager, ApkAssets, StringBlock, XmlBlock, OverlayConfig e Trace pelo original | Recursos e temas nas suítes M05/M06 |
| I4 | ClassLoaderFactory, Debug e FileObserver; política do HWUI pelo `libhwui` | Idem, e memória do HWUI |
| I5 | Provas M03 sem cópia: carregar o original ou retirar a prova por ADR | Baseline M00 |
| I6 | Substitutos de `libandroid_servers` e `libalarm_jni`: avaliar o original com `JNI_OnLoad`. Adaptações de comportamento viram contrato da camada Linux, não patch de fonte | Diferenciais de alarme e energia |

**Reversão:** cada incremento troca uma lista de registro e remove fontes do build. A reversão é o commit anterior, em nova sessão.

**Fora de escopo:** reprodução de mídia (ADR 071) e JNI de mídia no perfil do app (AET-153 P6, depois desta tarefa).

## Plano do lote 1 (I1 a I3, fase 2)

**Fatos que o sustentam (18/12):**

- O `libandroid_runtime` fixado exporta todos os registros que as cópias definem:
  - `register_android_os_Binder`, `_Parcel`, `_SystemClock`, `_SystemProperties` e `_ServiceManager`;
  - `register_android_util_Log` e `_EventLog`;
  - `register_android_os_MessageQueue` e `_Trace`;
  - `register_android_content_AssetManager`, `_StringBlock`, `_XmlBlock` e `_res_ApkAssets`;
  - `register_com_android_internal_content_om_OverlayConfig` e `register_com_android_internal_os_ClassLoaderFactory`;
  - `AndroidRuntime::javaCreateThreadEtc` e `AndroidRuntime::mJavaVM`.
- Ele vem do snapshot do sistema de referência, publicado para o SystemServer e para o app.
- O processo de app já registra o `MessageQueue` original, com o comentário de que o receptor e a fila precisam compartilhar os field IDs do `libandroid_runtime`. É o mesmo defeito, corrigido antes caso a caso.

**Mudança:**

1. **Registrador canônico** (`register_runtime.cpp`), que substitui `register_binder.cpp` com as cópias e o `runtime_threads.inc` nos modos `binder-system-server`, `binder-thread-pool`, `binder-activity` e visual. Ele:
   - associa a VM ao `AndroidRuntime::mJavaVM`, recusando outra VM, antes de qualquer registro;
   - chama os registros originais na ordem atual;
   - instala `AndroidRuntime::javaCreateThreadEtc`;
   - inicia o pool do `ProcessState`;
   - mantém os registros extras do app.
   - Linka o `libandroid_runtime.so` fixado (digest 92d438da…) e não compila nenhuma fonte do `frameworks/base`.
2. **`libaether_framework_queue` e `libaether_framework_asset_manager`** no SystemServer e no app viram registradores finos dos originais. Os caminhos e o Java ficam iguais, e os digests de dex não mudam.
3. **Pins novos** em `tests/differential/m03.rs` e nos intervalos RELRO de `art-images.tsv`.
4. **Ficam para o I5:** o modo `binder` das provas da M03 (`libaether_framework_binder.so`), `queue`, `dispatch` e `assets`. Esses processos não carregam o original, então hoje não têm dono duplo.

**Verificador de dono único (I0):** um teste estático, sem Android, que falha se uma biblioteca do Aether publicada num processo com o `libandroid_runtime` definir um símbolo exportado também definido por ele, ou se o build compilar uma fonte de `core/jni` para esses modos.

**Medidas A/B intercaladas** (build 50 contra o lote):

- StartServices e abertura do Counter (10 sessões por regime, como na AET-150);
- `phys_footprint` do SystemServer e do worker do app;
- cliques (mediana e p95);
- a fixture `media` com o carregador simulado (P2 da AET-153).

**Controles:**

- Matriz da AET-148, auditorias e M06 seletiva (`v6-buffer`, `v6-focus`, `v6-public`).
- Na fixture `media`, a ligação dos auxiliares passa a ser `libandroid_runtime.so` com os offsets válidos.
- Nenhuma diferença nas suítes de Binder da M05.

## Subtarefas

- [x] Inventário inicial de cópias exportadas e de ligação interna (18/12).
- [x] Fase 1 sobre a arquitetura real: leituras, auditoria da árvore, variantes, fronteira host/convidado, estrutura candidata, QGK e linha de base (18/12).
- [x] Regras permanentes registradas no ADR 081 (18/12).
- [x] Decisão do mantenedor: nativos de produção em `src/subsystems/android/runtime/native/` (18/12).
- [x] Lote A · verificador estático de dono único e linha de base do build 50 (18/12).
- [x] Lote A · artefato órfão `libaether_visual_server.so` removido de `target/` (18/12). Não havia gerador nem consumidor.
- [ ] Lote A · inventário de mapas e de natives registrados numa sessão pública, e medidas de base. [Recorte C próprio](#recorte-c-de-2112--inventário-observado-de-tentativas-registernatives-no-art-próprio) e [retirada canônica](#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento) 2098 tentativas repetidas removidas, mesmos métodos únicos, sessão pública ainda pendente.
- [ ] Concluir os itens "ainda por levantar".
- [x] Plano do lote 1 (I1 a I3) com matriz e medidas.
- [ ] Plano do I4 ao I6 depois do lote 1.
- [x] Lote B (I1–I3) implementado no build 51 (18/12).
- [x] Lote B · bateria headless (`host` 8/8, biblioteca, clippy e oráculo com fechamento de imports) depois das correções (18/12).
- [x] Lote B · guarda `AETHER_CANONICAL_RUNTIME` do `register_assets.cpp` revertida (18/12).
- [ ] Lote B · casos com janela da matriz (M06, `media`, calculadora) e A/B do build 50, com o Mac ocioso.
- [ ] I2b: tirar dos `libandroid_servers*` as cópias do `libandroid_runtime` e de `inputflinger_base` e religar ao `AndroidRuntime::getJNIEnv()`. Pré-requisito do SystemServer canônico (I1 no servidor) e da retirada da ponte `binderFrameworkEnv`.
- [ ] I4 a I6.

## Reavaliação pela AET-169 (19/12/2026)

Continua no processo do app, que não muda. Os itens exclusivos do system_server perdem prioridade. O Parcel canônico é pré-requisito dos grupos G3 e G5. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).

### Recorte C de 21/12 · Oráculo estático entre integrações do mesmo papel

Revalidação do comando build52 063918.YQzkOpfz exit0, 28 linhas (14 bibliotecas/roles com duas linhas por biblioteca), zero duplicados, zero pendentes, 79 símbolos não fortes compartilhados do SystemServer. Leitura de single_owner.py mostra lacunas independentes de boot: strong/exported deixam sufixo de versão na comparação de donos apesar de strong_imports/symbols separarem o nome; dois provedores fortes Aether no mesmo papel não entram em owners; --resolve inclui qualquer .so, inclusive libaether de outro papel se estiver no diretório; erros do nm em insumos originais são silenciosamente ignorados. No perfil atual a inspeção extra 063957.hvbglaaR deu zero duplicações internas em cada papel e 064015.e21syaul deu 0/0/0 por nome-base com 79 fracos; 064049.m1uondSH confirmou que todos os .so dos diretórios selecionados são legíveis, inclusive diretórios APEX sem ELF. Nenhuma dessas observações resolve o namespace/versionamento efetivo Bionic.

Plano de teste estático: preservar JSONL e o modo baseline nos achados de duplicação/import; comparar candidatos por nome-base sem sufixo de versão (conservador, não ABI resolvida), excluir nomes neutros após normalização; para cada integração considerar também símbolos fortes das demais integrações do mesmo papel, sem compartilhar bibliotecas de papéis independentes. Fechamento de imports aceita nomes visíveis nos originais selecionados ou no papel; omitir libaether e caminhos já declarados como integração ao construir resolve comum. Diretório ausente, original vazio ou erro de ferramenta é falha de insumo com diagnóstico bruto preservado. Não alterar manifesto/role list, execução, autorização ou carregador. Matriz de controles em ELFs próprios ARM64 16 KiB, NDK28c: um import resolvido por integração do próprio papel; outro papel no --resolve não satisfaz; dois exports fortes no mesmo papel recusados, JNI_OnLoad neutro, overlap com original versionado sinalizado por nome-base; insumo original inválido falha, mesmo no modo baseline. Repetir comando real e registrar 28 linhas comparáveis. Reversão retira alteração do oráculo e teste. Inventário runtime de natives permanece pendente.

**Resultado:** `064226.jP8ibjwW` 3/3 iniciais, `064245.WbXVrK6g` 4/4 finais, ELFs próprios NDK28.2.13676358 API35 ARM64 com -z max-page-size=16384, sem executar. Próprio papel resolve import, outro papel e libaether órfã em --resolve não resolvem, JNI_OnLoad neutro, duplicação forte interna e original versionado sinalizadas, baseline só ignora achados de overlap/import, original inválido/missing/empty recusados. Repetição real `064246.2HIG5Fbk` exit0: mesmas 28 linhas, zero duplicados/pendentes em três papéis, 79 fracos; `cmp` byte a byte `064301.cFVxYwsj` exit0 com resultado anterior. Sem alterar artefato, política ou ABI. Reproduzir `python3 -B tests/differential/single_owner_test.py` e o comando do oráculo build52. A prova de registro JNI e namespace real ainda exige execução apropriada.

### Recorte C de 21/12 · Inventário observado de tentativas RegisterNatives no ART próprio

Fonte ART Android 15 r1 original 064346.2qrBk9tX, target/aet156-art-jni-r1-bsjrldjt: jni_internal.cc 9f24252a…:2562–2698 valida classe/método e imprime VLOG(jni) "[Registering JNI native method…]" após IsNative, antes de class_linker->RegisterNative, sem ponteiro/objeto do carregador na mensagem. java_vm_ext.cc 8f43da40…:1112–1142 distingue chamada e retorno do JNI_OnLoad, e :341/:1154 imprime resolução dinâmica; parsed_options.cc d2f297f9…:95–97 aceita categorias -verbose. art_method.cc 31a58b71… inspecionado. O log pode identificar ocorrência e repetição de tentativa por classe/método, mas não prova igualdade ou diferença dos ponteiros nem autoria do código. Uma substituição intencional pode aparecer repetida; não aprovar dono único por contagem isolada.

Plano: no executor histórico LAB, adicionar sinal exclusivo AETHER_TEST_OWN_JNI_INVENTORY, limitado a runner-diagnostics, APK R6b fixado e volume próprio já preparado, reabertura direta sem outros controles. Selecionar -verbose:gc,image,heap,jni somente em SystemServer/historical_app do m03, sem alterar opções da produção normal, sem hook/alteração da VM. Prova dirigida E4 com caso AET-156 e logs novos, inventário separado de managed e activity-probe, método PrettyMethod e tentativas/únicos/repetidos, marcadores de load/unload e falhas explícitas. Não inferir bibliotecas ou revelar endereços pelo log. Exigir evidência de ambas VMs, app oito consultas, sete eventos, drain, custody, 42/fatal0 e contador completo. Parser offline com controles de log ausente/truncado, ocorrência repetida e classe/método. Falhas preservadas; repetição de registro vira investigação de motivo e dono, não alteração automática. Sem nova instalação ou AVD. Reversão remove flag/executor/parser; modo público fora do recorte.

**Primeiro lote:** parser 2/2 064610.H05AsixR, Clippy keystore+runner-diagnostics 064610.0jIXqOXU e default 064630.ZbSwdl1w exit0; controle de volume errado 064631.bBp90haM recusou antes de criar sessão. 064637.sMgsVDUV lote fixado 20261221-094637-75a4d8fa2d FAILED exclusivamente no oráculo de âncoras da VM app. ActivityProbe15549 completou oito SDK/sete eventos, 42/fatal0 e drain normal, Binder1510. Managed15525 teve 7655 tentativas, 5478 métodos únicos, 2177 repetições, 384 classes, 18 OnLoad/18 sucessos (replay somente managed), nenhum Unregister; app sem VLOG jni. Causa concreta: session.py:591–623 cria env explícito para o LAB app (não herda env do supervisor), logo a opção chegou ao managed e não ao app. Manter FAILED, encaminhar flag somente no ramo histórico own LAB do mesmo APK fixado, repetir no mesmo volume próprio. O log real contém PID/TID, classe/método e início/fim OnLoad por thread. Ampliar parser para verificar PID da trilha e empilhar contextos de chamada OnLoad por TID, demandar pares completos; atribuir ocorrência ao contexto de chamada, não ao dono do ponteiro. Contexto fora de OnLoad permanece declarado. Classificar repetição em um/múltiplos contextos; preservar métodos e contagens, rejeitar erro OnLoad, âncora ausente/truncamento, PID estranho e retorno fora de ordem. Sem corrigir duplicação só por contar tentativas.

**Repetição e inventário:** parser com PID/TID/contexto 064841.nWOZ1z5C 2/2, replay managed anterior 064842.P0RlA3K3. Lote fixado 20261221-094927-8e4e2faa11, 064927.UBPY53P5 exit0 1/1 para coleta própria, app15823 oito SDK/sete eventos, 42 recolhidos/fatal0/drain/authority0, Binder1508. ActivityProbe 2644 tentativas/2644 métodos/205 classes, zero repetidos, 10 OnLoad completos. Managed 7655 tentativas/5478 únicos/384 classes, 2177 repetições, 1247 métodos repetidos, dos quais 1245 em mais de um contexto OnLoad/fora dele, 18 OnLoad completos. Nenhuma retirada de natives registrada. `jni-inventory.json` preserva a tabela por método/classe/contexto, replay 065415.vQa8j7p4 coincidiu. Controles R6 065415.0xmElP2Q 4/4 e shutdown 065415.nOfCglMK 6/6. A coleta própria foi aprovada; critério de dono único e sessão pública não fechados. O primeiro lote FAILED preservado.

**Investigação da redundância:** 064919.0mB1Jwif sobre o primeiro managed, distribuição dos pares de contexto: binder→libandroid_servers 1123 métodos, assets→binder 108, binder→queue 6, classloader→binder 1, binder→fora de OnLoad 7; alguns métodos aparecem em mais de um par. Fonte original AndroidRuntime.cpp r1 SHA256 8afdfcaf65fe556219a5a4e05468ea7b8329961b9afc0ecbbc6e0deda3a88ade gRegJNI:1524–1670 contém todos os 16 registrars originais em register_audio_policy.cpp:148–165, que executa depois de runtime.cpp:207–212 (startReg). registerPullers, os métodos Process/Zygote adaptados e registrars hosted específicos permanecem obrigatórios. 065333.oB26bMN6 primeira consulta encontrou 14/16 imports do servers/exportações de libandroid_runtime; os dois de gráficos são C versionados e pertencem ao libhwui. 065344.c25br6uj confirmou os dois imports @LIBHWUI tanto no servers quanto runtime e os exports @@LIBHWUI no libhwui pinado (mesmo SHA e166a4ef… nas duas projeções); runtime 92d438da… e servers df8f6749… confirmados. Os 16 registrars têm candidato original conhecido, sem afirmar o ponteiro final. As três integrações separadas assets/queue/classloader de FrameworkProbe também chamam registrars presentes no startReg. Próximo recorte: planejar remoção integral estrita para canonical_server das chamadas originais repetidas e da aquisição dos três helpers, preservando as variantes legadas, adaptações próprias e DEX/pinos históricos. Validar a mesma fixture diagnóstica comparando diferenças por método/contexto e retenção dos overrides antes de alegar economia. Visual e regressão integral permanecem dependentes de D–G/M00.

### Recorte C de 21/12 · Retirar registros originais redundantes no perfil canônico (planejamento)

A investigação real acima identifica o mesmo AndroidRuntime::startReg do r1 e os 16 registrars originais reentrados em register_audio_policy.cpp, 14 imports resolvíveis no libandroid_runtime e dois C versionados no mesmo libhwui. A execução do primeiro startReg precede libandroid_servers; os 1123 métodos em ambos os contextos são evidência de repetição, não endereço/ponteiro. As três integrações queue/assets/classloader registram exclusivamente funções originais no mesmo gRegJNI (inclui OverlayConfig:1596); os 108/6/1 métodos repetidos foram observados. FrameworkProbe.java:334–345 faz os três System.load, prefetchServerClasses:56 carrega classloader; m03.rs:2336/2831/3270/3480 publica argumentos, bibliotecas e RELRO. O recorte completo retira o trabalho nesses cinco pontos no canonical_server, mantendo SystemServer original, startReg, pool Binder, registro manual Process/Zygote, StatsPull, os overrides hosted e os serviços. Legacy app/installer/queue/binder/resources e outros SystemServer continuam com seus registrars necessários.

Implementação planejada antes do lote: macro da receita canônica para omitir somente os 16 registrars do array register_audio_capabilities, manter registerPullers e os métodos adaptados; novo nome/pin de libandroid_servers, RX/RELRO catalogados, preservar lib anterior no store e no layer-profile. Modo explícito server-bootstrap-canonical/server-rule-updates-canonical no Java do LAB/hosted substitui três argumentos de carga por binder+classpath (+standalone), não usa property/env de app, chama prefetch com classloader já registrado. O m03 usa essa forma exclusivamente junto de canonical_server e retira publicação dos helpers assets/queue/classloader nesse ramo, preservando as dependências originais (libandroidfw etc.) e as rotas legadas. Rebuild dos DEX genérico/direct/visual com pins novos após guardar os bytes originais, verificar reprodução client/worker/app-specialization e preservar alternativas antigas do direct. Atualizar static single-owner roles para composição real atual. Nenhum patch AOSP ou mudança de autorização.

Matriz dirigida: inspeção de ABI/DT_NEEDED, 16 KiB/W^X/RELRO, versões/digests e receita reprodutível; controles estáticos de dono único e três modos Java (legado, canonical, rule updates) com argumentos estritos. Clippy padrão/keystore/diagnóstico, testes unitários pertinentes, parser/hosted protocol. Reabrir a mesma fixture R6b própria uma vez com JNI VLOG, igualar conjunto de métodos dos dois processos ao lote 20261221-094927-8e4e2faa11, exigir retirada das três bibliotecas OnLoad e menor repetição, manter métodos override Process/Zygote e StatsPull no contexto servidores, 42/fatal0/drain, oito SDK/sete lifecycle e custódia. Conservar todo FAILED; perda de método ou mudança nos SDK/logs reprova e exige investigação. Casos locais de queue/binder/asset-manager legados se insumos disponíveis. Não inferir ganho de tempo de VLOG nem execução visual, D–G/M00 só no encerramento com aprovação. Reversão por commit e materialização dos pins antigos já preservados pelo store; nenhum volume de usuário alterado.

**Primeira validação do recorte:** pins anteriores no store 065617.fHADxIRB. Native pin-zero control 065705.EE248Bkp recusou digest novo como esperado; reprodução 065725.prT7aaWE exit0, canonical-startreg SHA256 75cc0dceb16f0e86bbfdfd6ba77c24226cea8fec481394b2c4359671cbdab6f7 797376 bytes, ELF ARM64 W^X/16 KiB RX3f420+41860 RELRO80000..88000 (065742.pcubZhDh), store 065758.Iw9IfWmI. Legado audio-policy reproduziu digest dcba4833… (065933.1b1GFX2e), sem alteração de perfil. DEX genérico 2dcab669… 065758.Iz8ZtiBl, direct e visual be914adb… 065800.beoDhJHQ/065844.JBSaqL4V, mesmos client/worker/app-specialization. Clippy diagnóstico/default 065916–065920 e protocolo visual 065923 exit0. Oráculo estático 070036.BdVXM506 exit0, 24 linhas, 0/0 e 79 fracos, remoção das duas integrações auxiliares do papel. Controle sintético de comparação 070113.R6UdKxz8 FAILED KeyError para contexto ausente, corrigido validador de chaves e somas; 070215.NEmh85br 3/3.

**Sessão própria após retirada:** 070113.bSP4Oo9o 1/1, lote fixado 20261221-100114-4c30a56e3d; managed17713/app17736, exatamente os mesmos 5478/2644 métodos únicos, app inventário idêntico, managed tentativas 7655→6475, 1180 repetições retiradas, 1245→983 métodos em múltiplos contextos, 147 métodos perderam contexto duplicado servers mas mantiveram binder. OnLoad18→15, assets/queue/classloader ausentes, overrides/StatsPull preservados. Oito SDK/sete lifecycle, 42/fatal0/drain, Binder1498. Replay 070215.ZB73XW3u idêntico; nenhum ganho de latência inferido. Persistem 997 tentativas repetidas, 976 métodos no par binder/servers, sete binder/fora de OnLoad (070238.Ds0z4HY1); investigar origem sem remover adaptações. Lote legacy 070228.ko3d7N5z 20261221-100228-3b7eaef193 1/3: queue passou; binder e asset-manager-hosted recusaram antes do boot porque libaether_framework_binder.so local é 2979bdd6… em vez do pin 60cc0e35… (nenhuma alteração nesse artefato pelo recorte). Guardar bytes divergentes no store e reproduzir receita de binder legado do NDK fixado, sem ampliar pinos. Repetir somente dois casos afetados.

**Diagnóstico complementar e correção do lote:** o build legado 070350.wUPTZgM6 terminou com hash 8c5c5a87… e não o 60cc0e35 fixado. Bytes divergentes anteriores 2979bdd6… colocados no store em 070350.2yWyWGRy. A inspeção 070458.LDJqdpkU mostrou a string __FILE__ de android_os_SystemProperties.cpp contendo diretório temporário aleatório libbase.Hokc4hPE/generated no gerado, enquanto 2979bdd6… usa caminho estável target/differential/framework-probe/android_os_SystemProperties.cpp. A mudança histórica de geração de fontes em scratch preserva inputs, mas faltou prefix-map no modo binder. Corrigir somente esse modo do compilador com -ffile-prefix-map do diretório generated para o caminho antigo estável; preservar 8c5c... no store, reproduzir dois builds, verificar hash idêntico e ELF/relro. Se divergir do 60cc anterior, manter o pin antigo no catálogo histórico, introduzir pin do novo artefato reproducível em todos os consumidores deste Binder legado, com casos funcional binder/asset-manager-hosted e queue anterior preservado. Sem alteração das fontes funcionais/JNI ou outras modalidades; reversão retorna 2979 anterior a este recorte.

A leitura do tar fixado 070401.Bz55vdaQ localizou também register_window_manager_surface_session.cpp:192 chama register_android_graphics_classes(env), que o canonical_runtime ainda não removia. É o mesmo export @LIBHWUI confirmado em 065344, presente em startReg e já retirado do register_audio_policy. O primeiro resultado canonical-startreg permaneceu com 976 métodos binder/servers, dominados por RenderNode/Paint/HardwareRenderer/VectorDrawable. Completar o mesmo recorte removendo essa chamada original da lista canonical_runtime *de transformação do registrador fixado* (a chamada deve existir exatamente uma vez), preservar outras adaptações, novo nome/pin e catálogo sem remover o candidato já aprovado. Repetir própria comparação com baseline de 7655, verificar sets/overrides, contexto graphics e reduções observadas, não afirmar igualdade de ponteiros. A retirada não modifica o código original AOSP/libhwui. Depois repetir controles afetados e encerrar recorte C, sem antecipar visual/D/M00.

**Segunda validação parcial e fixture legada:** binder determinístico 2979bdd6… em 070547.arc00C7n e 070550.4caPL20F, idêntico ao artefato inicial; RX e890+c860/RELRO18000..20000 iguais à linha histórica (070615.Ggh6GCUm), pin novo e anterior preservados. Canonical final b56c42c9… reprodução 070615.rLJgXg9s, ELF ARM64/16 KiB RX3f3c0+41820 RELRO80000..88000 070629.fTgsMUqw, store 070653, Clippy 070654/070658, estático 24 linhas 0/0/79 (070700), parser3/3 070705. Lote 20261221-100719-6de1441a80 070719.cKiACl17 2/3: canonical aprovado, app19639 oito SDK/sete eventos, 42/fatal0/drain, Binder1498; managed 5557 tentativas, os mesmos 5478 únicos, 79 repetições (2098 a menos), 67 múltiplos contextos, 15 OnLoad, 1063 métodos perderam apenas contexto redundante. App2644 únicos/0 repetidos idêntico, overrides preservados. Binder legado aprovou o objeto e identidade. Asset-manager-hosted chegou ao runner e falhou antes de Java: properties_serial fora da referência. A árvore ART atual tem b8bc8a73… (manifesto confirma), a snapshot Binder c87ba9cc… (manifesto confirma), prova de recursos exige c1a111f9… (objeto exato 131072 bytes presente no store), demais property_info/build_prop já coincidem. Não substituir digest nem alterar árvores compartilhadas. Plano para reparar insumo: compartilhamento dos três pins originais em lock junto da projeção de configuração do Core; m03 mantém verificação de bytes e proprietário. O executor framework-probe.py da prova local de resources/asset-manager/manifest, somente high-heap Aether e sem snapshot explicitamente indicado pelo chamador, clona a árvore pública para logs próprios sem cópia física fallback, materializa do store apenas áreas cujo digest difere, valida linha única original do manifesto, atualiza manifesto da projeção e prova que origem ficou idêntica. Trace da preparação em JSON (paths guest e hashes), não gerar propriedades nem conceder mutação. Testes de clone/manifesto/pin e repetição do caso legacy-asset-manager-hosted; os demais casos aprovados continuam preservados.

**Resultado final dirigido:** 070547.arc00C7n e 070550.4caPL20F reproduziram bytes 2979bdd6… idênticos ao exemplar inicial do Binder legado, sem path scratch, RX e890+c860 e RELRO18000..20000 iguais à linha histórica, catálogo anterior mantido. Native canonical-registration b56c42c9b29b95ce549af8e0b33c362c829338190133b2674fb831b7889fae01, reprodução 070615.rLJgXg9s, header 070629.fTgsMUqw: 797152 bytes, AArch64/16 KiB, RX3f3c0+41820, RELRO80000..88000, sem W+X. Clippy ambos e oráculo 24 linhas 0/0/79, parser3/3. Lote 070719.cKiACl17 `20261221-100719-6de1441a80`: canonical 1/1 e Binder legado aprovado, AssetManager-hosted FAILED por serial global divergente. Retry de recursos com lock original: controles2/2 071106.xkGnRyqT, Clippy diagnóstico/default 071106.jD3xirMj/071108.zbAzMPxI; lote fixado `20261221-101119-8975f7f7e7` 071119.Ld9L9n9C 1/1, XmlBlock e tabelas de app/sistema, raw exit0/fatal0. property-projection.json registra apenas c1a111… reposto no clone, fonte b8bc8a73… intacta; nenhum pin de semântica enfraquecido. Queue legado aprovado no primeiro lote, Binder e AssetManager aprovados nos respectivos incrementos; lotes FAILED ou parciais permanecem preservados. Clippy keystore 071200.8qeRKiwl, release default 071204.HGg7ik8w e keystore 071204.MrLCYGtP exit0, insumos 3/40 e importação hosted2 revalidados 071204.BItZn7sb/071223.467Fc2pM/071223.588jLdmJ; bytes finais no store 071223.bdmee9hz.

O resultado canônico próprio preservou os conjuntos exatos de 5478 métodos do SystemServer e 2644 do app, reduziu tentativas 7655→5557 (2098), e repetições 2177→79, 15/15 OnLoad frente a 18/18. Os 69 métodos repetidos restantes distribuem-se em 60 pares binder/servers e sete binder/fora de OnLoad (dois repetidos somente no próprio contexto). A maioria das classes pertence a SurfaceControl25, Process14, OverlayProperties6, IncrementalManager5, DisplayEventReceiver4, NativeLibraryHelper4, Debug3, Zygote3, CharsetUtils2, ColorSpace2 e VerityUtils1. Inventário real 070812.btxfXBCy. Cada tentativa permanece observação anterior ao RegisterNative; classificar os overrides restantes pela fonte/símbolo antes de qualquer nova retirada. Sem extrapolar tempo, sem aceite visual do build ou regressão integral.

### Recorte C de 21/12 · Registrars Process e OverlayProperties restantes (planejamento)

No inventário próprio 20261221-100719-6de1441a80, 79 tentativas repetidas, 69 métodos; 60 no par binder/servers, sete binder/fora de OnLoad. Os sete Process fora de OnLoad e no binder aparecem porque o launcher registra a especialização hosted antes de startReg e runtime.cpp:27–40,101–113 reaplica o hook depois (contrato necessário). Os dois únicos contextuais no binder são métodos Zygote do original, inclusive nativeAddUsapTableEntry; não mexer no upstream. Registrars hosted de SurfaceControl, DisplayEventReceiver, IncrementalManager, ColorSpace, Charset, Verity, NativeLibraryHelper, Debug e Process/Zygote adaptados mantêm comportamento específico. Duas inscrições de nativeGetOverlaySupport (private_display.cpp:203, display_device.cpp:233) têm respostas distintas; a ordem arquivo pinado register_window_manager_surface_session.cpp:193,202 mostra private antes de display_device; conservar ambas até prova de fluxo de display. nativeGetNativeTransactionFinalizer também aparece duas vezes no contexto servers; a última perto de NativeInputManagerService init (input-hosted.o). Não alterar finalizadores por nomes. Inventário 070812.btxfXBCy, fonte no tar 071420.KmK4YujP.

Onze candidatas independentes confirmadas: android_util_Process.cpp r1 SHA0b97cdd2…:1400–1418 liga readProcLines/readProcFile/getPids/getPidsForCommands/freezeCgroupUid aos cinco símbolos originais que register_audio_policy.cpp:125–130 repassa diretamente; startReg inclui register_android_os_Process:1534. display_device.cpp:222 chama register_android_hardware_OverlayProperties outra vez, original startReg:1614, seis métodos no log repetidos. Consulta estática 071525.ZhzT7qwP confirmou que o servers importa os seis símbolos e libandroid_runtime pinado os define, sem implementações locais. Retirar somente as cinco entradas do array Process e a chamada original OverlayProperties no macro AETHER_CANONICAL_RUNTIME; preservar getFreeMemory/getTotalMemory, Zygote, private/display methods e todo legado. Atualizar oráculo de comparação: mesmas 5478/2644 únicas, exigir remoção dos 11 contextos precisos e retenção em binder; não exigir que os cinco originais permaneçam em servers como se fossem overrides. Novo artefato versionado, antigo pinnado no store, RX/RELRO preservados por catálogo, dois builds com pin e ABI/strong imports. Repetir own JNI contra baseline inicial e comparar contra o lote aprovado anterior: exatamente 11 tentativas a menos se nenhuma nova dinâmica, mesmos métodos, 68 repetições previstas, overrides e SDK/drain/42/fatal0. Legado audio-policy reproduzido sem macro, sem alteração de Java ou outros locks. Visual/ponteiros/retirada dos casos custom permanecem dependentes de prova; M00 só no encerramento. Reversão por commit e materialização dos pins anteriores.

**Resultado dirigido final:** parser3/3 071627.VDfMxiGZ; recusa planejada do pin zero 071627.30TGqKo7; reprodução 071646.Z29XPqJt, novo `libandroid_servers-audio-policy-canonical-owners.so` SHA256 a7ab937f1305fafd465d80ed13cf12d21dcc7881018354b498988689b0be55ac, 795080 bytes, ELF64 AArch64/16 KiB W^X RX3eef0+417d0 e RELRO80000..88000 071654.T91FhkZw. Store 071720.zhPMcmwi, Clippy diagnóstico/default 071720/071724, oráculo estático 24 linhas 0/0/79 071727.S1eXlj0G e legado audio-policy com digest dcba4833… reproduzido 071733.p5bccxrI, todos exit0. A primeira sessão `20261221-101936-f698368ed4` 071936.TFT0DTV4 foi reprovada pelo parser estrito: activity-probe.stderr:2262 juntou prefixo scheduler ao timestamp de retorno JNI_OnLoad do ART. Oito SDK/42/fatal0/drain/Binder1512 tinham passado, mas inventário não pôde ser aprovado; manter lote bruto. Repetição com o mesmo parser 072042.wMNH6mtg, lote fixado `20261221-102042-ad8c15c849`, exit0 1/1, app21731 oito SDK/sete lifecycle, 42/fatal0/drain, Binder1514. Managed 5546 tentativas/5478 únicas, 68 tentativas repetidas/58 métodos repetidos/56 métodos em múltiplos contextos, 15 OnLoad completos. App2644/2644/0 repetições/10 OnLoad idênticos. Em relação à referência inicial: 2109 tentativas e 1074 contextos servers retirados, conjunto exato e overrides preservados. Em relação ao candidato anterior: exatamente 11 tentativas e 11 métodos repetidos a menos, sem alterar Java. Clippy keystore 072110.pEJc7OTV, builds keystore/default 072115.b0pUrMaF/072134.ni5cXcJr, locks 3/40 e hosted2 072221.*, exit0. Restam métodos adaptados, finalizadores e reaplicações necessárias; a classificação por nomes não prova dono efetivo ou ponteiro. Não retirar overrides sem prova de comportamento e dependência visual. M00 e D–G mantêm aprovação/integração pendente.

### Recorte C de 21/12 · I4 ordem explícita do launcher e namespaces (planejamento)

Releitura de `runtime.cpp:24–113,207–212` confirma que o único consumidor de `findHook` é o papel `AETHER_START_REG`; o LAB `AETHER_LEGACY_SERVERS_JNI` e os apps não entram nesse bloco. `build-queue.sh:337–390` gera launcher a partir de dalvikvm.cc r1 (digest b685e53f…, argv capturado no main, VM criada, verificação de classe, registro de Process antes de InvokeMain). O launcher já está diretamente ligado à lib de Process (defaults do ART), cuja variante cpuset tem mesmo soname; o runtime canônico fica em namespace system. `m03.rs:1828,2061,2209,2260,2325,2955,3315,3759` escolhe launcher e biblioteca; `HeadlessServer.main:405–451` começa listener e delega ao `FrameworkProbe.main`. Boot classpath contém FrameworkProbe, inclusive direct/visual. Libcore r1 original `072711.DK7egq8R`, System.java SHA2e6beed1…:1728–1729 e Runtime.java b7c3cbcc…:923–935: `System.load` usa Reflection.getCallerClass e `load0` dereferencia fromClass e passa o loader/classe ao nativeLoad. Assim a chamada direto de JNI não garante chamador válido. ART r1 java_vm_ext.cc:958–988 associa localização/classe e recusa segunda classe loader diferente. O recorte usa uma chamada Java de `FrameworkProbe` antes de InvokeMain, preservando o chamador já comprovado pelo log (namespace system), em vez de supor comportamento da invocação JNI direta de System.load.

Implantar um launcher canônico distinto, selecionado somente por canonical_server, objeto ainda no caminho guest original, e conservar launcher/process libs anteriores no store. Variante de receita `build-queue.sh system-server-canonical` gera o mesmo processo normal e launcher canônico com chamada JNI direta a `FrameworkProbe.loadCanonicalRuntime()` (sem caminho parametrizado, exatamente biblioteca fixa, uma vez, falha de exceção explícita) antes de chamar `aether_register_process`. Validação de classe (`FrameworkProbe`/`HeadlessServer`), modo canonical e forma/arg de biblioteca antes da chamada; Java canonical main exige marca de preflight no mesmo class loader e conserva legacy System.load. A variante canônica de runtime remove apenas o resolvedor manual ELF e dupla inscrição Process: `JNI_OnLoad` associa VM, startReg original, mantém Debug.getGpuTotalUsageKb e thread pool; launcher aplica Process após return do System.load na mesma VM. Adiar mover Debug para evitar dupla mudança funcional; interfaces/chamadas do app e perfis legados continuam com os bytes originais de nativos. Não alterar ld.config, namespaces, ABI original, autorização ou paths guest. Atualizar pins DEX já conservados, launcher (admissão exata **e** categoria framework de worker), integração canônica e linha RX/RELRO nova; guardar artefatos anteriores, reproduzir novo build, comprovar que o launcher base e Process mantêm hashes, apps/controle legado preservados.

Matriz C: NDK28c ARM64 16 KiB ELF W^X, imports/exports/DT_NEEDED e pin exato, `runtime` sem dl_iterate_phdr/gnuHash, 3 papéis estáticos; build DEX reproduzível generic/direct/visual com worker/client/app-specialization idênticos; Clippy default/keystore/diagnóstico e testes direcionados; na própria reabertura R6b VLOG, ordem OnLoad before Process, mesmo conjunto 5478/2644, retirar sete tentativas de Process fora/antes de OnLoad (o registro hosted fica fora após OnLoad), baseline 7655 e último 5546, alvo 5539 tentativas e 61 repetições se dinâmica igual. Oito consultas SDK/sete lifecycle, 42/fatal0/drain/custódia/Binder. Controle de preflight ausente/forma errada, segundo carregamento e full matriz build52/visual no encerramento; validar localmente guardas de fonte e pins e não marcar integração/matriz M00 aprovada. Se o startReg cedo falhar antes de InvokeMain, preservar lote e voltar pins/artefatos, investigar etapa específica. Reversão por commit e store, sem tocar volumes de usuário.

**Resultado dirigido:** store anterior correto 072826.p9OKnUrK. A tentativa inicial de colocar os objetos no subdiretório errado do store foi corrigida e os clones redundantes criados por esta tentativa removidos após verificar os objetos no store correto. Native `libaether_runtime_server.so` 890d44246638875b0b0a511b102ac3d3a1a17728b9be96230a8c424757c55a6a, 7680 bytes (vs 9296 no original), reprodução 072923.lfN2Lxrv/073023.AvBfqr0T, ELF ARM64 W^X/16 KiB RX9b8+2c8 RELRO0..4000 072944.68eflLtm; sem import dl_iterate_phdr. Launcher canônico ca1fec2860c1bfbd84d19ebfc5d7a4c573b2824fbf7efe76162c86a3573a06eb, 14528 bytes, PIE AArch64 W^X/16 KiB RX11e8+1028, link explícito a libaether_system_server_process e aether_register_process (073115.IE184RQ9). Duas reproduções 072939.Qj9zY5JY/073024.iX22ooqB, launcher antigo e709300b… e Process9a517e4c… byte-exatos 073024.XBwRmgzq. DEX genérico99d04b… 072940, direct/visual d83cfc… 072942.aF3PwcIx/073020.L7S7WwUL, client/worker/app-specialization idênticos. A primeira chamada de scripts sem exec bit teve exit126 072925.*, repetida corretamente via sh, sem alterar permissões. Store dos novos 073136.Y7drPFgq, parser4/4 073115.2aubvmfi, ordem/mesmo TID/ausência recusa, Clippy diagnóstico/default 073115.jnBRMMPD/073119.y0mIpJxF, static24 linhas 0/0/79 073136.dKjhFwPO, perfil3/3 073141.Qld5FQsZ.

Lote fixado `20261221-103201-ee2bb67d63` 073201.Aar4KzRT 1/1, managed24791/app24803. `managed.stderr:1096–1099` confirma caminho /system/lib64/libaether_framework_binder.so usando system ns, caller FrameworkProbe dex, ClassLoader 0x0; retorno OnLoad :4707, todos os sete Process no mesmo fio uma vez antes e outra depois, sem a reinscrição anterior. Managed 5539 tentativas/5478 únicas/61 repetidas, 58 métodos repetidos/56 múltiplos contextos, 15 OnLoad completos. App2644/2644/0 repetidas/10 OnLoad exato. 2116 tentativas a menos desde baseline, sete a menos que 5546, 1074 contextos servers retirados; 42/fatal0/drain/oito SDK/sete eventos, Binder1515 (199 chaves). Summary inclui `jni_launcher_order` com sete métodos e ordem positiva. Lote fixado legacy `20261221-103323-15bccb4a55` 073323.YBfujBlX 3/3 queue/Binder/AssetManager-hosted com DEX novo, exit0/fatal0. Clippy keystore073357.VzARTdrZ, release default/keystore 073400.cBDPgk2J/073400.1Mrp556j, locks3/40 e import hosted2 073400.nqU8uNPh/073418.3wkVuvYS/073418.v9RR8yIR exit0. A nova ordem foi observada na fixture própria e não substitui negativos de carga cruzada, visual ou matriz build52/M00. Debug hosted permanece no runtime, os demais overrides mantêm a prova de função adiada.

### Recorte C de 21/12 · Debug.getMemInfo e getMemoryInfo originais (planejamento)

Arquivo r1 `android_os_Debug.cpp` 4214f7e6… fonte 073559.LBtxsZtT: getDirtyPagesPid:185–258 chama ExtractAndroidHeapStats/memtrack e preenche campos registrados em :841–884; getMemInfo:412–452 usa SysMemInfo/ReadVmallocInfo e recusa null/array curto; gMethods:804/806 declara ambas formas getMemoryInfo, getMemInfo também na tabela. `Debug.java` r1 30073f59… 073713.pkJeemVh:1956/2058 nativos, MEMINFO_TOTAL=0 e MEMINFO_COUNT=26, getters do MemoryInfo. Insumo tar fixado 981a7582… contém `debug-meminfo.inc` (2746 bytes 44e8b922…) e `debug-process.inc` (9177 bytes d2ff55ae…), comparação 073648.fbGBylVN reconstruiu os dois com a receita original e confirmou igualdade byte a byte com r1. Os wrappers `register_meminfo.cpp` e `register_process_stats.cpp` registram somente getMemInfo e getMemoryInfo(pid), sem adaptar função; segundo mantém os mesmos offsets em segunda cópia. Tanto ELF libandroid_runtime 92d438da… original quanto canonical-owners a7ab937f… importam ReadMemInfo/ReadVmallocInfo, ExtractAndroidHeapStats e as seis funções memtrack (073600/073614); as bibliotecas meminfo75eca4ad… e memtrack3696d467… do tar coincidem com lock de publicação. FileObserver e HWUI já têm suas unidades removidas do perfil canônico por canonical_runtime/áudio; preservam legados. Debug.getGpuTotalUsageKb mantém adaptação real em runtime.cpp, pois BPF indisponível. A inscrição repetida dos outros dois Debug permanece no contexto servers, embora ambos copiem a semântica original.

Antes de retirar, acrescentar prova dirigida à própria fixture R6b de inventário, somente runner-diagnostics no managed direct (flag `AETHER_TEST_OWN_JNI_INVENTORY` já restrita pelo runner à fixture própria e volume), propriedade Java de teste, chamada read-only em HeadlessServer.requestShutdown antes da drenagem após destruir Activity. Invocar Debug.getMemInfo array26, exigir total positivo, controlar array curto com RuntimeException original; invocar Debug.getMemoryInfo com PID próprio e objeto MemoryInfo, registrar boolean e PSS/dirty não negativos. Não consultar outro PID, não alterar dados ou concessões. Report único por PID próprio, parse estrito (zero observado válido versus erro) e manter checks existentes JNI launcher/sets/custódia/SDK/drain/fatal. Medir baseline com os dois wrappers atuais, preservar DEX anterior e pins; resultado boolean/shape e negativa formam contrato a repetir, valores dinâmicos ficam observações. Se precondição própria falhar, não retirar antes de entender. Depois, no canonical_runtime exclusivamente, excluir as duas TUs e chamadas exatas no registrar tar, remover alias Debug, manter LowMemDetector/OomConnection e libmeminfo/libmemtrack outros consumidores. Nova versão pinada, catálogo/ABI/import audit, contraste com baseline instrumentada e `REMOVED_ORIGINAL_METHODS` incluindo as duas assinaturas ou nomes. Esperado duas tentativas a menos, métodos/funções restantes e comportamento próprio preservados; legacy audio-policy byte-idêntico, generic DEX idêntico, direct/visual e client/worker/app-specialization verificados, Clippy/default/keystore/diagnóstico e controles locais. Sem inferir valor de memória do host nem custo/visual. Reversão restaura pins e objetos, não D/M00.

**Baseline direta instrumentada:** parser5/5 073840.1g6UmvyA, direct/visual DEX 885eabbd… (073840.fJyqIYTd/073857.o2E5bGY3), client/worker/app-specialization iguais, generic sem alteração. Clippy diagnóstico 073900.U9V7gqyi. Lote fixado 20261221-103901-20057fefd4 073901.K4sCpYsq exit0 1/1, managed25666/app25684, 5539/5478/61, 7 Process na ordem, 42/fatal0/drain/oito SDK/Binder1519. Debug.getMemInfo26 total 8388608 KiB, array25 recusado com RuntimeException indicada; Debug.getMemoryInfo PID próprio retornou false e objeto ficou com PSS/privateDirty zero. Esses zeros são campos não preenchidos por falha, não medição física. Fonte libmeminfo r1 `androidprocheaps.cpp` 49602ae8… 073934.Kg8eqo9p:25–27,201 abre `/proc/<pid>/smaps`; `src/subsystems/linux/procfs.rs:40–56` oferece self/smaps_rollup, mas alias PID próprio somente stat/status/task, sem smaps detalhado. Logo a fixture não comprova suporte a detalhamento próprio da memória Android. Preservar a mesma resposta no recorte de retirada, não fabricar smaps, registrar essa lacuna na AET-146; futura projeção precisa evidência real de mapeamentos/contabilidade e autorização. A comparação deve exigir mesmo total/array curto e boolean false/zeros, não contabilizar PSS como observado.

**Resultado dirigido da retirada:** no perfil canônico, removidas as duas unidades/registrars e alias Debug, preservados BatteryStats/LowMemDetector/OomConnection e Debug.getGpuTotalUsageKb hosted. Parser6/6 074104.0oGa67NZ, pin-zero 074104.dR1WQj0Y recusou o candidato como esperado, reprodução 074123.kOQDGNM1 `libandroid_servers-audio-policy-canonical-debug.so` digest 80ac12b6e783027d2a88815b9bcda43ef34df97be3ab9b74cf7bf788c912cab6, 775288 bytes (−19792 vs a7ab937f…), ELF ARM64/16 KiB W^X RX3d370+3fb20 RELRO7c000..84000, libmeminfo/memtrack continuam dependências 074131.IHuprO22. Store 074202.yGHFFZyP, static 24 linhas/0 duplicados/0 pendentes/56 fracos (−23) 074202.WwMw8VTk, legacy audio-policy dcba4833… byte-exato 074207.sOdYdtKX, Clippy diagnóstico/default 074221.9Bz5btQ1/074225.qYNP26lo. DEX generic inalterado; direct/visual 885eabbd… e pins anteriores preservados, client/worker/app-specialization iguais.

Prova própria 074227.BlJJfQRd lote fixado `20261221-104228-54dbdb6785` exit0 1/1, managed26822/app26836. Managed 5537 tentativas/5478 únicas/59 repetidas, 56 métodos repetidos/54 multi-contextos/15 OnLoad completos; app2644/2644/0 repetidas idêntico. Diferença exata duas tentativas e dois contextos servers em relação à baseline instrumentada 5539, total de 2118 tentativas e 1076 contextos servers retirados desde baseline inicial. Process launcher 7/7 ordem, oito SDK/sete eventos, 42/fatal0/drain/Binder1510. Debug.getMemInfo26 total 8388608 KiB, short rejeitado, getMemoryInfo próprio false, campos de inicialização PSS/privateDirty0; comparação explícita mesma resposta/total/recusa e sem tratar zeros após false como medição. A limitação smaps segue AET-146. Clippy keystore 074313.zdEggbtd, releases default/keystore 074317.vxd9oG4N/074328.s7DZKRGc, locks3/40 hosted2 074328.mZkj19r5/074347.QPOJ57XT/074347.oTVZQhSs, todos exit0. Nenhum patch ao original/r1, nenhum alargamento de permissões ou metadados inventados. Visual, I5/I6, negativo integrado e M00 pendentes.
