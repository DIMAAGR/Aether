# AET-248 · Criação, autorização e entrega do worker

Referência de linhas em `src/core/app/activity/app_worker.rs` na revisão 78652be7, antes de AW1–2. O inventário local de chamadas separou 35 métodos pendentes dos três já tratados em [pacote](tdd_custo_pacote.md) e [parada](tdd_stop.md). Para os pendentes, 359 sítios sintáticos, 11 grupos com 30 ocorrências repetidas, 11 macros e nenhum sítio marcado em laço explícito. Os oito possíveis pontos de espera marcados em `hosted_base` e `opener` são junções de caminhos. O filtro não resolve o tipo do receptor nem o trabalho em closures, como a varredura de filhos em `retain_mut`. Contagens estáticas não medem execuções ou latência. Os atalhos `spawn` 431 e 603 são somente de teste.

## Fronteiras do processo

| Método e linha | Decisão e custo |
| --- | --- |
| wait_for_activity 47 | Ler precisamente um R. Não antecipar bytes posteriores destinados ao mesmo canal. Em activity.rs 117–136, confine_worker fixa TMPDIR e aplica o confinamento antes da espera. |
| hosted_base 60 | Manter canonicalização e exclusões de áreas de provas e insumos, com exceções para apps e os próprios logs. artd.rs 14 e direct_domain.rs 252 também dependem da base. O prefixo temporário de memória já tem dono em platforms/macos/memory/file.rs 306. |
| profile 77 | Preservar caminhos calculados no escopo da construção, CE e DE próprios, usuário 0, regra de arquivos compartilhados e exceções por pacote em data e obb. A autorização posterior exige canal próprio. Não guardar caminhos canonicalizados entre sessões. |
| SharedStorage::opener 128 | Par de datagramas não bloqueante e emissão de token em confinement::offer para a autorização vigente. regime.rs 442 seleciona esta via quando se pede autorização posterior sem acesso total. Não propagar a abertura aos companions. |
| WorkerSpec::command 155 | Manter APK e splits fixados, caminho validado no store, identidade de base e link único, perfil antes da aquisição dos endpoints, ambiente limpo, saídas exclusivas 0600 e separação Binder/EGL. As cópias de arquivos externos e do canal de permissão entregam posse. As buscas por prefixos diferentes em PROFILE só justificam uma projeção conjunta após medição. |
| start_millis 558 | Ler Monotonic e BootTime para uptime e elapsed. Preservar ordem e falhas distintas. |
| memory_limit 570 | A leitura física já é compartilhada em sysctl.rs 46. Preservar limite superior de pelo menos 2048 MiB ou metade da RAM, com ajuste por ambiente entre 256 e esse teto. |
| killed 584 | Conservar margem de 16 MiB no diagnóstico por pico. A proximidade do limite não comprova causa do SIGKILL. |
| PreparedWorker::spawn_observed 606 | Uptime anterior só com Record. Aplicar limite no último passo antes de spawn (macos/process.rs 863), instalar guarda Running imediatamente e depois record.spawned (startup.rs 58). Falha de registro ainda tem dono do filho. |
| start_service 791 | Abrir stdout e stderr independentes e exclusivos. Running guarda o processo, Command libera cópias. Chamadores em angle.rs 156, presenter.rs 558, direct_domain.rs 143/166 e volume.rs 95. |

## Autoridade e processos secundários

| Método e linha | Decisão e custo |
| --- | --- |
| InitialActivity::prepare 311 | Preservar pacote, UID, permissões e sequências, configuração, locale, display, compatibilidade, provedor e lançamento inicial. As duas negativas de autorização têm causas independentes. Entrada em regime.rs 413/439. |
| InitialActivity::log_plan 399 e DirectLaunch::log_plan 756 | Delegação de diagnóstico somente para Full ou Terminal. Conservar projeções e contagens sem incluir valores privados novos. |
| InitialActivity::check_worker 420 | Start::check_visual em android/activity/authority.rs 477–501 comprova UID, destino, exportação e permissões. Há barreiras distintas em DirectLaunch::new, spawn e Start::visual 519 com PID já conhecido. |
| InitialActivity::may_use_network 434 | INTERNET governa a projeção das raízes de confiança em 914 e a concessão em 452. A permissão de outro processo em 966 vem de Start::holds, authority.rs 770. Preservar os pontos de decisão e propagação de falhas. |
| InitialActivity::spawn_observed 439 | Validar sequência positiva representável por i64, identidade e espera. Conceder rede e vizinhos sob demanda. Depois de criar o filho verificar vida e vincular o PID real. |
| Companions::start 492 | retain_mut examina os filhos anteriores, inclusive removendo a guarda em erro de consulta. Manter pares distintos de Binder e EGL inativo. Verificar o filho novo antes de comunicar Arrival e de novo depois do envio. O callback de liberação descarta o argumento, logo só este caminho dispensa uma cópia de stdin. |
| grant_network 537 e grant_neighbor_code 545 | Manter canais por processo para netd::serve_app e CodeServer::serve (visual/neighbors.rs 560/758). Uma thread atende o canal de código. Reusar canais entre filhos confundiria titularidade e EOF. |
| Worker::require_live 633 | try_wait pode observar saída entre mensagens, preservar nova observação e propagação de erro. |
| Worker::release_activity 643 | **AW1**. Tomar stdin uma vez após verificar vida. Emprestar FD somente durante o callback síncrono. Em falha, fechar sem R e sem permitir repetição. Em sucesso escrever R com o original. |
| Worker::stop_after_drain 652 | Conferir PID e sequência em DrainedActivity antes de Running::stop. A mensagem gerenciada de parada não é um comprovante de drenagem. |

## Lançamento direto e apresentação

| Método e linha | Decisão e custo |
| --- | --- |
| DirectLaunch::new 690 | Preservar validação de worker, titular e empréstimo do lease. |
| DirectLaunch::facades 722, window_opening 726, desktop_extent 730 e app 734 | Projeções pequenas sem nova aquisição. Preservar a superfície usada em direct_domain.rs 51 e presenter.rs 638–640/742. |
| DirectLaunch::arrivals 740 | Evitar canal quando não há outro processo nem vizinhos. A cópia do sender para vizinhos tem consumidor próprio. |
| DirectLaunch::reserve 762 | Consumo exclusivo de self com WindowReservation e Grant, authority.rs 440–470. Manter linearidade. |
| ReservedLaunch::open 800 | Iniciar installd, adquirir vold sob demanda, esperar recibo de armazenamento antes de parar instalador e subir allocator e EGL. Preservar a ordem de falhas. |
| ReservedLaunch::installd 837 | Revalidar janela, lease.data e destino de despacho. Ambiente limpo, testemunho único e transferência restrita de código externo. |
| ReservedLaunch::start 865 | Manter windows.configuration 879/883/893/934/943, binding.checked 881/884/894/942 e host.check 903/935/944. Entre as observações há registro de recibo, preparação de canais, admissão, projeção e consumo de endpoints. VisualHost::check (authority.rs 374) chega a vold::InternalStorage::check e o estado pode perder validade. InstalledCode::admit_direct volta a verificar o destino após esperas. As três referências ao armazenamento alimentam comando, raiz do companion sem abertura posterior e transferência final. Manter app_snapshot::create, raízes confiáveis opcionais e fuso no período instrumentado. |
| RunningActivity::serve 1011 | Conservar eventos de criação e coleta. Tentar as duas paradas de allocator e vold após drenagem com precedência do primeiro erro. |
| Worker::serve 1041 | **AW2**. Conferir PID, sequência e vida. Um escritor independente para o apresentador em cada ramo. Em background, duplicar antes do serviço e manter original em wake. Em foreground, duplicar dentro de release_activity antes de ready. Start::serve_visual (authority.rs 649–745) valida serviços, display e host, chama ready, coordena despertar, drenagem e nova validação. direct_domain.rs 104–113 confirma component_use antes de ready_worker e presenter.rs 686–692/764–778 transfere o escritor à thread supervisora. Duplicar depois da confirmação mudaria a precedência de erro. |
| Worker::explain 1079 | Só tentar esclarecer NotConnected. process::ending, macos/process.rs 966, observa até 1 s com WNOWAIT. Preservar as distinções de morte e saída normal interpretadas junto com diagnósticos em presenter.rs 881–894. |

## Adaptador gerenciado

* ManagedWorker::start 1101 recebe dois descritores sucessivos por stream (binder_domain.rs 42), não o mesmo objeto. Preservar timeout de escrita de 5 s no controle, criação observada, entrega de cliente e PID em visual_request.rs 618.
* ManagedWorker::id 1134 expõe o PID do filho real. ManagedWorker::supervise 1138 mantém R único, P consultando status ou sentinela e T com stop_reporting e resposta única em little endian. binder_policy.rs 16–50 exige sucesso do envio e SIGTERM correspondente. Não compartilhar esse protocolo com a confirmação de drenagem do lançamento direto.

[Resultados de AW1 e AW2](tdd_app_worker.md). O recorte não reduz as observações de autorização, as verificações de processo nem as entregas que exigem posse.
