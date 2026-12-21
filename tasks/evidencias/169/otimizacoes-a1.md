# AET-169 A1 — Auditoria das otimizações existentes

19/12/2026, sobre a baseline `baseline/b55` (fonte 93032cec, binário 0.6.4+55, manifesto [baseline-b55.tsv](baseline-b55.tsv)). Leitura de código, do [diário de engenharia](../../../docs/progress/engineering-log.md) e das tarefas. Nada foi alterado.

Classes, conforme o complemento do ADR 085:

- **R**: reutilizável integralmente nos três regimes;
- **A**: reutilizável com adaptação;
- **S**: específica do SystemServer, mantida só enquanto o regime SystemServer for referência;
- **D**: dispensável no regime QuickCore;
- **I**: depende de investigação.

"Dono atual" é o módulo que mantém o estado ou o comportamento. "Acoplamento" diz o que prende a otimização ao SystemServer original.

## Matriz

| # | Otimização | Dono atual | Evidência | Acoplamento ao SystemServer | Classe | Observação para o QuickCore |
|---|---|---|---|---|---|---|
| 1 | Driver Binder do kernel em Rust (nós, referências, transações, morte) | `subsystems/linux/binder.rs` | M03–M06, AET-156 | nenhum | R | Transporte comum aos três regimes. |
| 2 | Domínio Binder por sessão e mediação de transações (contexto, política, autenticação do chamador) | `android/binder/{domain,context_transport,policy}.rs` | AET-139, 140, 157 (late pickup) | as ofertas observadas (`PackageOffers::observe`) e a prontidão usam os registros feitos pelo SystemServer | A | A mediação é genérica. A prontidão precisa passar a observar o dono da responsabilidade, seja o QuickCore ou o SystemServer. |
| 3 | Serviços Binder implementados no hospedeiro (`host_service`) registrados no Service Manager original | `android/binder/host_service.rs` | build 52 (AudioPolicy), AET-125 | nenhum. O Service Manager original decide o registro | R | Mecanismo natural para apresentar autoridades Rust aos apps com o mesmo nome e descritor (B3). |
| 4 | Parcel canônico: um Binder, um Parcel e um JNI por processo | `runtime/native/`, `single_owner.py`, ADR 080/081 | builds 51 e 52, AET-156 | nos processos de app, nenhum. No SystemServer, o link de `libandroid_servers` canônico ([link-window-manager.py](../../../tests/differential/link-window-manager.py)) | R (apps) / S (SystemServer) | A regra de dono único vale para qualquer processo. O link do `libandroid_servers` só existe por causa do SystemServer original. |
| 5 | Deduplicação de bibliotecas e de autoridades (oráculo `single_owner.py`, fecho de imports por papel) | `tests/differential/single_owner.py` | builds 51 e 52 | os papéis `system_server` e `installer` têm listas próprias | R | Novo papel para o regime QuickCore, com o mesmo oráculo. |
| 6 | Carregador ELF, linker Android e páginas de 16 KiB | `subsystems/execution/{elf,loader}` | M01–M03, AET-014 | nenhum | R | |
| 7 | TLS e registros (thread pointer) | `platforms/macos/thread_pointer` | AET-014 (14,27 ns por leitura) | nenhum | R | |
| 8 | Memória do convidado: busca binária de mapeamentos, desmapeamento localizado, ashmem, reservas, JIT W^X | `subsystems/linux/memory`, `platforms/macos/memory` | build 44 (validação de ponteiro de 7,3% para 0,1% do perfil do SystemServer) | o ganho foi medido no SystemServer, mas o código é genérico | R | O ganho por processo independe de quem é o servidor. |
| 9 | Execução ARM64 nativa sem tradução | `subsystems/execution/runner` | 99,77–100,21% do Mach-O nativo | nenhum | R | |
| 10 | SurfaceFlinger Rust, cena, vsync, travar o mais recente, liberar o exibido na trava, apresentador sem vsync em janela | `android/display/{surface_flinger,scene,vsync}`, `counter_clicks.swift` | builds 46, 47 e 49 (toque até a tela de 182–198 ms para 44,5 ms de mediana) | nenhum. O SurfaceFlinger já é autoridade do Aether | R | Base gráfica comum aos três regimes. |
| 11 | Foco e janelas: autoridade parcial de janelas em Rust | `android/display/window_focus.rs`, AET-119 | AET-119, 142 | a política de janelas ainda é do WMS no SystemServer | A | O WMS e o ATMS são candidatos a fachada, e a autoridade de cena já está no Rust. Decisão na etapa B. |
| 12 | Caminho de entrada: presenter → SurfaceFlinger → relay → `injectInputEventToTarget` no SystemServer → app | `session.py` (relay), `HeadlessServer.visualInput` | build 48: SystemServer de 3 a 4 ms, relay e Binder abaixo de 0,5 ms | a injeção e a autorização acontecem no InputManager do SystemServer | S (injeção) / R (presenter e SF) | No QuickCore, um despachante de entrada da autoridade de janelas entrega no InputChannel do app. Precisa de investigação de contrato na A4 e na A9. |
| 13 | Confinamento por worker (`sandbox_init` com perfil deny-by-default composto pelo Core) | `core/app/worker`, AET-149 | builds 36–43 | o SystemServer tem perfil próprio | R | O perfil do SystemServer só existe nos regimes Híbrido e SystemServer. |
| 14 | Volume trancado, diretórios privados, concessões de WAL e índice de recuperação | `linux/descriptors/{volume,private_directory}.rs` | builds 31, 42, AET-138 | a concessão de WAL reaproveita a do índice de recuperação do SystemServer | A | A concessão é genérica. Falta retirar a origem nomeada no SystemServer. |
| 15 | Reuso por geração de artefatos: manifesto, verificação em blocos de 64 KiB, snapshot sem DEX de laboratório, catálogo HWUI por worker | `core/app/activity`, `core/app/worker/artifact.rs`, `hosted.rs` | builds 17 e 25–30 | nenhum | R | |
| 16 | Cache do parser de pacotes do sistema | `core/app/activity/package_cache.rs` | AET-141 | existe para o PackageManagerService original | S | Com o PackageManager no QuickCore, o inventário vem do catálogo assinado do Core. |
| 17 | Registro `packages.list` conferido pelo Core e recibo do installd lido pelo Core | `core/app/activity`, `installd` | builds 32 e 35 | confere o efeito do PackageManagerService | A | O Core continua dono da conferência. A escrita muda de dono no regime QuickCore. |
| 18 | Instalação sem `apksigner` JVM; registro do catálogo enviado pelo Core | `core/app/activity/catalog.rs`, `installer.rs` | builds 33 e 34 (0,7 a 1,8 s por instalação) | o PackageInstaller do SystemServer ainda verifica a assinatura | A | Verificação de assinatura é candidata a autoridade Rust (A9, gerenciamento de aplicativos). |
| 19 | Admissão genérica por registro revisado | `admitted-apps.lock`, build 40 | build 40 | o servidor confere pacote e launcher no PackageManager | R | Independe do regime. |
| 20 | Threads: política de agendamento nativa, consultas do convidado, CPU por thread | `platforms/macos/thread_policy.rs`, `linux/threads` | builds 53 e 55 | nenhum | R | Instrumento central da A8 e da etapa G. |
| 21 | Encerramento ordenado: Gate OUT → drenagem → `sys.powerctl` → reaping | `core/app/activity/managed.rs` (Drained, Shutdown), `HeadlessServer.requestShutdown` | build 54 (drenagem em 435 e 223 ms) | o lado convidado usa o `ShutdownThread` do SystemServer | A (Core) / S (convidado) | No QuickCore, o Core encerra as autoridades e pede aos apps o término pelo contrato de ciclo de vida, sem ShutdownThread. |
| 22 | Integração ao QGK: Gate IN/OUT, supervisor de workers, serviços sob demanda | `core/app`, AET-125, 130, ADR 083 | AET-125 (3/35), AET-130 | nenhum | R | É o mecanismo de composição do QuickCore. |
| 23 | Propriedades em Rust (áreas, contextos, `sys.powerctl` mutável) | `android/properties` | build 54 | nenhum | R | |
| 24 | Autoridades Rust já existentes: installd, vold, netd, lmkd, health, keystore, gatekeeper, AudioPolicy (plano de controle) | `subsystems/android/*` | M05, builds 52 e 54 | os clientes estão no SystemServer | R | Já atendem às regras do ADR 085. Os consumidores mudam conforme o regime. |
| 25 | Adaptador Python de sessão (boot do SystemServer, relay, prontidão) | `tools/android_session/session.py` (5069 linhas) | AET-148 | conduz o boot e a operação do SystemServer | S / D | No regime QuickCore, o adaptador não tem papel. A AET-148 continua movendo o que é comum para o Rust. |
| 26 | Controlador HeadlessServer (dex fixado) | `tests/fixtures/framework-probe/HeadlessServer.java` | builds 37 e 54 | só existe para conduzir o SystemServer original | S | Fica como controle dos regimes SystemServer e Híbrido. |
| 27 | JNI do SystemServer ligado a partir do r1 (AudioPolicy canônico, CpuPowerStatsCollector) | `link-window-manager.py`, `audio-policy-canonical-jni.lock` | builds 52 e 54 | só existe para o SystemServer | S | Não investir além do necessário para manter a referência (complemento do ADR 085). |
| 28 | Contratos Linux corrigidos para o SystemServer: `fchownat` em `/data/system`, tgkill RT (EAGAIN), `/proc/self/task/<tid>/stat` | `linux/{file_syscalls,signals,procfs}.rs` | builds 54 e 55 | os gatilhos vieram do SystemServer, mas os contratos são do kernel | R | São contratos Linux corretos para qualquer processo. |
| 29 | Fila do statsd sem consumidor, poll do Tethering, `nativeWaitWakeup` sem `suspend_control` | — (custos medidos, sem otimização) | AET-168 A2 (cerca de 70% da CPU ociosa) | só existem dentro do SystemServer | D | Somem no regime QuickCore. No regime SystemServer, só corrigir se for preciso para mantê-lo como referência válida. |
| 30 | Pré-busca do classpath | — | AET-151, revertida sem ganho | — | D | Encerrada. |

## Síntese

- **R:** 18 itens (1, 3, 5–10, 13, 15, 19, 20, 22–24 e 28, mais as partes R dos itens 4 e 12). Formam a base comum dos três regimes: transporte, carregamento, memória, execução, gráficos, confinamento, artefatos, threads, QGK e as autoridades Rust já existentes.
- **A:** 6 itens (2, 11, 14, 17, 18 e a parte Core do item 21). Em todos, a adaptação troca a fonte da prontidão ou do efeito do SystemServer pelo dono da responsabilidade. Os mecanismos continuam os mesmos.
- **S:** 7 itens (12 injeção, 16, 21 convidado, 25, 26, 27 e a parte SystemServer do item 4). Ficam como referência e controle dos regimes SystemServer e Híbrido.
- **D:** 2 itens (29 e 30).
- **I:** nenhum item inteiro. Ficam em aberto dois contratos para a A4 e a A9: a entrega de entrada direta ao InputChannel do app (item 12) e a verificação de assinatura fora do PackageInstaller (item 18).

Nenhuma otimização R ou A depende de código Java do SystemServer. O trabalho já feito em transporte, gráficos, memória, execução, confinamento e artefatos passa intacto ao QuickCore. A perda se limita ao que foi construído para conduzir o SystemServer: adaptador, controlador, JNI ligado do r1 e cache do parser.
