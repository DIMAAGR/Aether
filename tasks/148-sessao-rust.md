# AET-148 · Sessão de aplicativos em Rust

**Marco de aceite** · [M07](../docs/roadmap/roadmap.md#provas-incrementais)

**Concluída em 23/12/2026.** O mantenedor moveu o restante do aceite 3 para a [AET-203](203-sessao-sem-python.md), no M08.

Iniciada no M07, sobre 5be65da. AET-135 → AET-148 → AET-130. Manter AET-138/139/140 observáveis durante a migração. A CLI e a composição são Rust. Inicialmente activity.rs::session chama hosted.py, que seleciona o perfil de session.py::bootstrap → exercise_readiness. A sessão usa Binder, workers, descritores herdados, catálogo, inventário ABX, apresentação e encerramento. Seis arquivos Python em src, 4943 linhas. Também depende de scripts em tests/differential e tests/support.

1. Core assume diretório transitório, retenção, classificação e diagnóstico final em Rust. Isolar a implementação de transição em tools/android_session, compartilhada com o laboratório. Preservar -I, canal privado, seleção do perfil, argumentos e distinção LAB. Reverter supervisor e entrada juntos se houver divergência. Mover o adaptador sozinho não elimina o interpretador.
2. Portar leitura de inode e espera kqueue em platforms, ABX e validação do inventário nos contratos Android. Comparar entradas truncadas, troca de inode, saída concorrente e catálogo adulterado. Depois portar projeções, domain, start_*, supervisão de setup e UI e encerramento em core/app com os mesmos FDs, prazos, autorização e limpeza. Preservar o backend diferencial como controle. Evitar embarcar CPython.
3. Aceite final com instalação, reabertura, execução temporária e headless sem Python no PATH, processos observados sem interpretador e sem importações dos scripts de testes. Migrar também o despacho de testes da CLI para Rust. Preservar fixtures upstream e oráculos independentes.

Matriz do lote atual no Mac ARM64 com keystore e Counter assinado. Testes Rust de severidade, modo 0700, seleção, saída e limpeza. hosted_launch_test.py, package_cache_test.py e activity-shutdown-test.py para perfil e negativas. CLI instalada e temporária em v6-public e v6-temporary. AET-138 exige queda e retomada sem APK, AET-139 e 140 usam sessões completas do controle. Executar seletivamente antes da integração do ADR 075. Não atribuir ganhos sem séries.

## Primeira entrega

17/12/2026 · sessão de desenvolvimento sobre 5be65da. activity.rs::session mantém a admissão e supervisiona o filho. diagnostics.rs controla retenção, modo privado, classificação, último motivo de falha e limpeza por RAII. A entrada de transição em tools/android_session/hosted.py continua a carregar session.py. O inventário package_cache.lock permanece no Core. O caminho de produção ainda inicia Python e usa auxiliares diferenciais.

Mapa para o próximo recorte em tools/android_session/session.py. process:88 fornece FDs explícitos, stdin e coleta após falhas. domain:566 monta o broker. stage_role_apex:721 e stage_readiness_areas:1947 preparam o snapshot. start_keystore:922, start_gatekeeper:975 e start_vold:1365 usam autoridades independentes. supervise_setup:318 e supervise_ui:330 divergem antes do APK. supervise_artd:530 observa o compilador. complete_installer:2607 e present_visual:2289 dependem da admissão privada. Preservar as vias separadas de bootstrap:4541 e exercise_readiness:2680 durante a substituição.

Clippy com recovery-fault e formatação aprovados. 15/15 com `cargo test --locked --features keystore --lib core::app::activity -- --include-ignored`, incluindo catálogo dos quatro APKs (102648.DDU913RI). Perfil 6/6, cache 11/11 e encerramento 18/18 em Python (102340.EljpxljF, 102708.253KsR5C e 102341.5INBhHoH). O coletor restaurou a umask original no subprocesso.

[CLI d7dbdc0b51](evidencias/138/cli-d7dbdc0b51.jsonl) 3/3 com `target/release/aether test m06 --only v6-public --only v6-temporary`. A primeira seleção sem repetir --only saiu com 2 antes de executar casos. Nos controles adicionais, diretórios projetados APEX somente leitura impediram a limpeza. O modo filtrado 102855.zuNraQ0B também observou revogação na apresentação em android_window.swift:579, saída 3. Essa linha cobre falha ou esgotamento de tentativas de apresentação. A causa permanece aberta na AET-143.

A correção após o lote percorre somente diretórios da própria sessão por FD sem seguir links, após a coleta dos filhos. Os dois resíduos do primeiro teste foram removidos. Clippy passou e o teste de diretório externo elevou o recorte a 16/16 (102958.Av6McuyI). Rebuild release com keystore e novas execuções de `target/release/aether run dev.aether.probes.counter --hold 1` e com `-l --only err` saíram com 0, sem resíduos .scratch (103022.SNhxYw9r e 103036.FO4oNtC0). A repetição não demonstra correção gráfica. A regressão integral aguarda consolidação.

## Validação nativa dos dados de sessão

Retomada sobre 5be65da. Manter as implementações Python de referência no laboratório. Portar a leitura de packages.xml em subsystems/android/package e reaproveitar o cálculo de verity de Linux. Comparar o inventário privado, assinatura de conteúdo, inode, tempo e projeção com o controle. Conferir duplicatas, índices inválidos, entrada truncada, substituição, links e cache vencido. Portar em platforms/macOS a espera kqueue de saída ou escrita, mantendo prazo, leitura final e negativa por troca. Usar os testes do perfil e as rotas v6-public e v6-temporary como integração. A entrega sem Python depende também de portar a composição de todos os workers. Não aprovar por mera mudança de caminho.

### Resultado em 0.6.0+1

17/12/2026 · Mac ARM64, Android 15 r1, Counter assinado, alterações locais sobre 5be65da. Primeira identificação explícita conforme o ADR 078. A sessão pública usa readiness.rs e platforms/macos/trace.rs para receber registros completos, observar a morte do produtor e drenar a última escrita. private_files::attribute lê os bytes do inode no FD recebido. A leitura de packages.xml em subsystems/android/package/settings.rs usa o objeto verificado de IntegrityEnvironment. package_cache.rs valida quatro projeções e o registro do framework, incluindo igualdade com a reserva e ausência de backup. A resposta de cache é vinculada à geração e não admite o APK. A CLI diagnóstica conserva o controle anterior.

O primeiro desenho transportava outro socket a cada solicitação. [d5d06a7e41](evidencias/148/d5d06a7e41.jsonl) falhou com EINVAL após o fechamento da janela instalada. A troca por três canais fixos com uma única solicitação por canal separou as respostas. [a00a1597e5](evidencias/148/a00a1597e5.jsonl) passou 3/3. As duas rotas registraram platform.directories.preserved.4. Não atribuir diferença de duração à intervenção. Reverter o transporte, a decisão de cache e a entrada do adaptador juntos em caso de divergência. Os controles Python estão em tests/differential/host.

- `cargo test --locked --features keystore --lib -- --include-ignored core::app::activity android::package::settings` passou 19/19 em 104729.RmsXvXYq. A primeira invocação com dois filtros antes de -- foi rejeitada pelo Cargo. Clippy 104746.7C4bvr3E e formatação passaram.
- `python3 tests/differential/host_readiness_test.py -v` 18/18, hosted_launch_test.py 6/6, package_cache_test.py 11/11 e activity-shutdown-test.py 18/18. São controles independentes. Reproduzir a integração com `target/release/aether test m06 --only v6-public --only v6-temporary`.
- **Bloqueio de aceite.** Com `env PATH=/nonexistent target/release/aether` seguido de `resolve counter` ou `install --check target/differential/visual-probes/ref-m05-close4/counter.apk`, ambos retornaram 0. Com `run counter --hold 1` e `run target/differential/visual-probes/ref-m05-close4/counter.apk --hold 1`, ambos retornaram 3, ENOENT (104842.GLHDccdj e 105112.kscnJQcd). activity.rs::session ainda inicia python3. O controle de PATH por si só também exclui outras ferramentas. O código confirma a dependência direta. Nenhuma execução sem interpretador foi aprovada.

Pendente em tools/android_session/session.py. Portar process:128, domain:606 e a autoridade de binder-policy.py preservando a lista de FDs de cada papel e o fechamento do último escritor. Portar stage_role_apex:761, stage_aosp_profile:873 e stage_readiness_areas:1987, com a verificação de artefatos. Seguem start_keystore:962, start_gatekeeper:1015, start_audio_policy:1181, start_vold:1405 e start_installd:1493. Manter os oráculos de settings_secure e áudio, que ainda usam o leitor ABX Python. Substituir a composição de exercise_readiness:2720, os supervisores de instalação, preparação, UI e encerramento e a entrada hosted.py. Remover os canais de transição assim que os respectivos consumidores forem Rust. A CLI de testes ainda invoca cinco scripts. Não marcar concluída antes de validar também o caminho headless e a ausência de processos Python.

### Controles adicionais de retenção

O modo sem logs retornou 0 em 105051.ujLojWGj. Com `target/release/aether run dev.aether.probes.counter -l --only err --hold 1` houve apenas um dos dois parâmetros de tela exigidos por start_audio_policy.validate (105016.A0sUaA7h, saída 5). Repetição com 1 s aprovada em 105139.vYpuDy2x. Com 3 s, 105157.fRlpW8wu voltou a registrar revogação de apresentação na linha 579 (saída 3), já observada em 102855.zuNraQ0B. Isso não altera os três resultados do perfil de logs completos. A série filtrada continua instável. Manter os dois parâmetros de áudio, o recibo Metal e a recusa por perda do proprietário. Não extrapolar desempenho nem atribuir causalidade sem outra captura.

### Etapa incremental · ciclo do avaliador Binder

17/12, base local 5be65da, candidata 0.6.0+2. Reutilizar um dos três canais de observação no início da sessão. O Core fixa a fase e o caminho do avaliador e da política. domain solicita instalação, preparação ou abertura após preparar os artefatos. Antes de entregar o descritor privado ao broker de m03.rs, conferir a negativa de escrita e os direitos de leitura das propriedades do perfil usando o transporte de Policy. Não antecipar a autorização de armazenamento ou a entrega do APK. Com a saída do adaptador, aguardar o avaliador até 3 s, interromper e coletar somente o próprio filho se necessário. Manter stderr privado. Laboratório conserva binder-policy.py e a matriz original. Reverter entrada, supervisor e protocolo juntos.

Controles em Apple Silicon com keystore. Negar fase diferente, resposta inválida, permissão faltante e escrita indevida. Verificar consultas por perfil, saída normal, timeout e retirada. Validar CLI instalada e temporária do Counter, painel, perfil de laboratório e retenção. Não atribuir ganho de desempenho. Incrementar só o build porque o contrato público não muda.

### Resultado em 0.6.0+2

17/12/2026, macOS 27.0 26A428 arm64, rustc 1.100.1, Python 3.11.6, keystore. Em activity/binder_policy.rs o Core passou a iniciar e recolher check-policy. binder/policy.rs confere 5 consultas de instalação ou 21 de preparação e abertura antes de ceder o socket uma única vez. O perfil de laboratório permanece em binder-policy.py. Na captura 110220.uWAIBNif o pai do avaliador 57295 era a CLI 57189. Após o lote não restou avaliador ou diretório .scratch. O adaptador continua responsável por domain e process, inclusive os FDs de autoridade e notificação, o encerramento dos workers, as projeções e a UI. Próximo passo em session.py, portar a montagem do broker de domain (606–702) preservando pass_fds, writer, notification e a coleta de process (128). Despacho de testes também depende de Python.

Cargo fmt, Clippy com keystore e release passaram. 20 testes em `cargo test --locked --features keystore --lib -- core::app::activity android::binder::policy::visual_tests` (110039.MVTxYV4e), mais o catálogo assinado executado separadamente com --ignored (110134.IG7pBicM). Perfil 8/8, prontidão 18/18 e encerramento 18/18. [CLI 3/3](evidencias/148/cf36516bab.jsonl) com `target/release/aether test m06 --only v6-public --only v6-temporary`. Counter instalado com --hold 1 sem logs e com -l --only err, ambos saída 0 em 110259.2bsvr8iV e 110310.uPZo3RuU. WindowManager registrou ausência de HOME no perfil filtrado. Uma execução não encerra as intermitências anteriores.

### Lote do broker hospedado

17/12, 5be65da local. Os anexos de cache e sessão coincidem com os originais da revisão. Na build 3 o adaptador recebia a conexão de política e montava argv em domain, iniciando authority via process. Na 0.6.1+4 o Core conserva a política e escolhe o próprio executável, fase, fixture, ordem de papéis, áreas e flags de m03::broker. O adaptador só fornece canais dos serviços restantes, recebe pares de cliente, notificação e uma referência de supervisão. O PID é para observação e não autoriza sinais. Recolher o filho no Core ao concluir, ao perder o adaptador ou em falha parcial. Preservar a autoridade diferencial e a separação das propriedades, readiness e notificação. Reverter adaptador e compositor juntos.

Matriz em macOS arm64 com keystore. Rejeitar papel ou fase divergente, resposta parcial, FD inválido e reutilização. Exercitar saída, consulta, perda do controlador e timeout. Comparar perfis de instalação, preparação e apresentação. Preservar logs privados e validar com Counter instalado e temporário, incluindo serial e retirada, e conferir a filiação dos processos. Não alterar o aceite final sem Python.

[Primeira bateria do broker](evidencias/148/8f611abbd5.jsonl) 3/3, instalado e temporário, 17/12 macOS 27.0 Apple Silicon rustc 1.100.1. Clippy com keystore 111324.4WNZ1jlo, 24/24 com catálogo 111334.2SWvZPzf, 10 de perfil, 18 de prontidão, 18 de encerramento e 11 de cache aprovados. 111419.iYLHBBW2 mostrou check-policy 60003 e broker 60004 filhos de aether 60001. Sem logs e com -l --only err ambos saída 0 em 111514.1RACAtsZ e 111525.U18QM271. Sem broker, avaliador ou .scratch residual. A configuração de leitura do ps anterior truncava comm.

### Serviços com um canal de sessão

Mesma candidata 0.6.1+4. Em session.py, start_health, start_netd, start_audio_policy e supervise_ui iniciam quatro papéis de m03.rs com um único cliente Binder, sem volume, e o retiram após verificar o protocolo de cada serviço. O alocador só entra após autorização da UI. Manter decisões e ordem de start e stop. Usar um par de controle privado por cliente, reter o FD Binder no Core e só iniciar ao pedido de seu dono. Usar o mesmo poll do monitor, sem criar quatro threads nem aceitar escolha livre de programa, flags, PID ou caminho. O papel determina programa, flags, arquivos e SIGTERM. Preservar perfil de laboratório, mensagens de ativação, verificações e prazos. Reverter o conjunto se divergir. Retirar a interface temporária quando a coordenação dos serviços migrar integralmente. Testar solicitação indevida, entrada repetida, retirada, inatividade, perda do adaptador, e os mesmos dois fluxos e filtros da primeira bateria.

[Bateria de quatro serviços](evidencias/148/208342549f.jsonl) 3/3, 26/26 lib com catálogo, 11 de perfil e dois controles de 18 aprovados. 111816.Qe86PhmS mostra os quatro sob o mesmo pai 60681 do broker e check-policy. Retenção 111915.TSHMdgqM e 111925.DChXqEsh com saída 0. Clippy 111735.3LvCMpvE apontou o tamanho da variante pendente e literal de bytes no teste. Corrigir em conjunto, repetir os controles afetados.

### Canais adicionais e armazenamento

Ainda na candidata 0.6.1+4, sobre 5be65da. Portar os processos de start_keystore e start_gatekeeper (diretório privativo e identidade somente leitura), start_lmkd (uma das duas conexões e canal de propriedades), start_installd (dados e recibo exclusivo na abertura) e start_vold (inventário de diretório e canal de admissão após preparar CE). Manter o segundo par de lmkd reservado. O Core fixa os caminhos a partir do volume da CLI e o pacote a partir do catálogo. Não aceitar caminhos do adaptador, nem publicar chaves ou conceder o volume ao vold. A matriz exige inventário original sem slot, metadata ou chaves, área de propriedades e mounts válidos, modo e dono de diretório, bloqueio de links, recibo por sessão, controles de vida útil e repetição das duas rotas do Counter. O laboratório preserva os casos de restauração e interrupção. Reverter as concessões e o envio juntos.

[Serviços e armazenamento](evidencias/148/9b47647e27.jsonl) 3/3. Clippy 112154.zg8FJwQ8 e 28/28 incluindo modo, symlink, mounts e catálogo em 112201.NV8XDT0J. Filiação em 112243.NkUmXpF4, nove serviços, broker e avaliador filhos da CLI 61366. Sem logs e filtrado em 112344.cIeUbpj3 e 112355.tyukCcUs, ambos 0.

### ABX de SettingsProvider na mesma candidata

Usar o leitor enviado como referência. Separar o leitor binário opaco do contrato de packages.xml, conservar raiz e filho imediato para PackageManager. Ler settings_system e settings_secure com o volume já bloqueado antes de iniciar installd. Guardar a configuração anterior só no Core. Em InstallSystemProviders conferir igualdade integral na abertura, e na preparação aceitar somente os defaults do oráculo secure-settings.py, com validação de agenda e identidade. O canal de installd aceita uma verificação, nunca valores de configurações. Devolver apenas campos alterados autorizados para a trilha. Preservar o oráculo de laboratório. Cobrir referências inválidas, duplicatas, truncamento e bytes opacos, perfis de volume, troca de identidade, ID duplicado e agenda sem evidência. Repetir instalação, preparação e abertura e reverter o leitor e a ponte juntos em caso de divergência.

[ABX e CLI em 0.6.1+4](evidencias/148/fc594ea453.jsonl) 3/3, macOS 27.0 arm64, rustc 1.100.1. Clippy 112723.rdXQS5z6, 33/33 com o filtro de activity, binder::policy::visual_tests, binary_xml, user_settings e package::settings incluindo o catálogo em 112731.nSwF3aYG. Identidade, perfil e cache 11/11 cada. No watch local dois lotes durante edição falharam por código ainda desconectado (985a318141 e aba0db6915), seguidos por d7cf1da170, 1da922a29c e 6bc88f927a aprovados. Sem logs saída 0 em 112933.GLzPBB5f. Com --only err em 112949.x9w5d8Na houve erro JNI em android.os.Process.sendSignalQuiet, seguido de canal rompido e coleta forçada, saída 3. Investigar o primeiro erro de ciclo de vida. Não conceder sinal por PID do convidado para contornar o problema.

### Service Manager e provedor APEX

17/12, 5be65da, build 6. Na sessão pública o adaptador ainda recebe o pipe de prontidão, Binder de servicemanager e apexd e compõe comandos linux-launch em session.py:3319 e start_apex_provider. Manter em Rust os dois pares de propriedades do manager, a notificação, os clientes Binder e os argumentos de projeção definidos em activity.args. Em binder_domain e binder_services aceitar apenas marcadores distintos no canal privado de cada papel, manter logs privados, inicialização false, publicação true, retirada false e SIGTERM verificado. Preservar observação do primeiro erro quando a coleta em cascata perder um canal. A via LAB conserva os produtores e consumidores originais. Reversão conjunta de domain, services e ponte. Negativas de marcador, ordem de FDs, falha de canal e duplicação, além de CLI 3/3, lançamento filtrado e prova sem PATH. Não alterar JNI ou prazos do Android para disfarçar a falha de attachApplication.

[Build 6](evidencias/148/2fb97b57e6.jsonl) em macOS 27 arm64, Rust 1.100.1, 3/3. Manager e provider iniciados e recolhidos pelo Core. Clippy 113830.9JWjgO5r, perfil 12/12 em 113837.H7VlOUHn. Após corrigir a posição dos filtros do Cargo e manter o par do socket vivo no teste do Darwin, 34/34 em 113915.ix9Y82b9. Log filtrado 114036.89nKC1Da saiu com 0, sem prova de resolução do JNI. PATH=/nonexistent com resolve counter saiu com 0 e run counter com 3, 114047.Rz1CBQui e 114047.Xy0hgNPm.

### Ativação de artd

O broker em context_transport.rs::request_artd aguarda por dois segundos a resposta de supervise_artd em session.py. O controle atual passa pelo adaptador antes da ativação e usa um pool de reaper. No perfil público transferir a criação do par para binder_domain e a recepção exclusiva para Rust. Responder 1 ao criar, 2 se a geração anterior ainda estiver viva e 0 em erro de spawn. Aceitar só o socket do broker e caminhos do perfil. Aguardar via kqueue o controle ou a saída do filho. Recolher na retirada, registrar geração, PID, amostras e retorno, usando os mesmos tempos de atividade e contadores Darwin. Preservar no laboratório as observações de manutenção. Negativas de arquivo em lugar de socket, perda do broker e reativação. Validar uma instalação com contadores, reabertura sem criação de artd e o lote CLI. Reverter supervisor e transporte juntos se a ativação ou coleta divergirem.

[Build 7](evidencias/148/3a2b176fb2.jsonl) em macOS 27 arm64, Rust 1.100.1, 3/3. O Core controla artd e registra eventos em activation.jsonl, relatório 114451.HkfhjuUi com uma geração na instalação, retirada forçada -9 como no adaptador anterior. Primeiro lote 35/36 e duas anotações FFI deslocadas. O timeout de escrita num canal já retirado retornava erro antes da observação de EOF. Após mover a configuração para o primeiro pedido e ajustar os comentários, Clippy 114437.UfgRonT2 e 36/36 em 114441.HIZrmpk5. Controle de perfil 12/12.

### Cliente de instalação e snapshot privado

No build 8 migrar os clones da base de propriedades de exercise_readiness e prepare_installer para o host macOS. Manter arquivos de 128 KiB, hashes do Android 15 e cópias de readiness e serial correntes, sem compartilhar escrita. Na sessão pública binder_domain deve manter o cliente shell e iniciar o comando com o catálogo e a operação da CLI em ambiente limpo, sem caminho, assinatura ou componente recebidos do adaptador. Conservar no LAB o cliente de referência. Separar desbloqueio e despacho. O modo de preparação não pode despachar. Validar ordem, rejeição de comandos repetidos, retirada do canal e divergência de área, depois as rotas reais incluindo a inicialização de artd no novo perfil. Reverter transportes e snapshots juntos. O volume de instalação é APFS local no Mac de prova.

[Build 8](evidencias/148/352ff392b3.jsonl) 3/3 em macOS 27 arm64, Rust 1.100.1. Testes internos 38/38 em 114752.JagKweiQ e perfil 12/12. Clippy 114746.lEelnKSN pediu duas comparações de bytes mais simples. O caminho de produção usa clones APFS no mesmo volume. As cópias convencionais em sistemas sem clone permanecem limitadas ao laboratório. O cliente da instalação e da abertura lê o catálogo do Core. A ponte ainda observa a prontidão e solicita a liberação.

### SystemServer

Build 9. No perfil hospedado session.py:3550 cria o ambiente do processo managed, publica o boot-id e fornece os FDs de propriedade e Binder. Transferir ao Core em binder_domain e managed, manter LAB separado. Vincular cache a uma decisão de package_cache::prepare, sessão e volume específicos. Nenhuma flag, PID, seletor ou caminho do adaptador. Um único pedido de atividade definido pela fase, seguido de drenagem, antes de terminar com SIGTERM. Na instalação não despachar nem drenar. Preservar o observador de evidência, instrumentação, perfis temporários de recuperação e timeout. Validar ordem, falha de canal, cache indisponível, ativação, encerramento, rotas CLI e abertura com retenção. Reverter o transporte e o ambiente como conjunto.

[Build 9 inicial](evidencias/148/5ee4d12ca0.jsonl) 1/3. A janela consultava stdin do adaptador depois da transferência do SystemServer. Emitir uma única cópia do descritor de entrada na fase interativa, manter o original para a drenagem. O encaminhador conserva a montagem dos pacotes de 13 bytes, revogação e controle de saturação. [Repetição](evidencias/148/d8bfef378d.jsonl) 3/3 em macOS 27 ARM64, Clippy 115417.uEybuPvQ, Rust 41/41 115422.zfnf5pI7, perfil 12/12 115433.zDUm6NOx, log filtrado 115604.eo5dP0FI passou. Painel 14/14 com PTY 115240.7qTjzBjq.

### Processo visual

Build 10. supervise_ui verifica o recibo de installd e armazenamento, aguarda admissão, prepara ICU, JARs dos módulos, JNI e APK, inicia activity-thread e informa PID. Após admit em visual_request.rs, produzir app-session nativo apenas após pedido da mesma geração. Manter o APK pinado, arquivos de inicialização vindos do manifesto verificado, propriedades independentes, EGL sob demanda e revalidação de armazenamento após cópia. Recusar anexação de outro PID. Aceitar apenas o canal Binder e o socket EGL, argumentos fixados no Core. Preservar o monitor de revogação do adaptador, entrada interativa, seletor de auditoria e coleta por guarda. Comparar projeções com o lote anterior, negativas de linhas ausentes, duplicadas, alteradas, tamanho, PID e cancelamento, e ambas as rotas. Reverter o par de transporte em caso de divergência.

[Build 10 inicial](evidencias/148/596056d522.jsonl) 1/3. ANR na perda de foco da janela e verificação de configurações ausente no preparo temporário. Havia compilação concorrente, sem causa demonstrada. [Repetição sem alteração](evidencias/148/684ed2bd37.jsonl) 3/3 em 85,93 s. Na abertura instalada, os mesmos 198 registros sem duplicação e 71 arquivos APK, JAR, SO, XML, TSV ou DAT idênticos ao build 9 (120720.kcHl9TWP). Rust 42/42, perfil 12/12, painel 14/14 e PTY, Clippy e retenção filtrada passaram. Com PATH vazio resolve passou e run saiu com código 3.

### Pacotes do sistema

Build 11. stage_aosp_profile em tools/android_session/session.py publica pacotes durante a preparação do snapshot. Mover o perfil hospedado fixo para o Core antes da entrega dos canais. Reutilizar pins de package_cache, verificar os dois arquivos concedidos separadamente no produto e os bytes publicados a partir do perfil original ou do armazenamento por digest. Recusar links, digest divergente, statfs ausente ou ambíguo e estado reaproveitado. Laboratório conserva o projetor anterior como controle e reversão. Comparar manifesto e arquivos do sistema ao build 10, repetir testes de perfil, painel e as duas rotas da CLI. Nenhuma mudança de contrato Android.

### Projeção dos módulos APEX

Build 12 planejado. stage_role_apex e stage_apex_inventory leem projection.py no caminho público. Para o produto fixo, conferir com check_classpaths os quatro registros ativos e os arquivos exportados no build 10 antes de fixar hashes em role_apex.lock. Recusar toda mudança de identities.tsv, classpaths.txt, record.json, container, entradas ou árvore até nova verificação independente. Não aceitar módulo, digest ou caminho escolhido pelo adaptador. Revalidar identidades após cópia, conferir cada caminho e recusar links, arquivos extras e etiquetas inesperadas. Trocar apenas os módulos da cópia privada. Publicar a lista XML e TSV, mantendo ART separado, e comparar com o controle anterior. LAB conserva a projeção dinâmica. A alteração exige repetir negativas locais, CLI instalada e temporária, retenção, painel e comparação dos artefatos. Reverter o conjunto se falhar.

[Build 11](evidencias/148/52a2c2581a.jsonl) 2/3. Counter instalado e abertura filtrada passaram, temporário exibiu sete quadros e falhou com Broken pipe no encerramento. Rust 44/44, perfil 12/12, painel 14/14 e PTY. Em 121243.liqQ7KlL a comparação integral incluiu XMLs de estado mutável. 121253.xsKMIJnr registrou todas as diferenças, restritas a 0.xml, package-restrictions.xml e packages.xml em data/system. Os 398 registros, três listas e 104 arquivos selecionados do sistema coincidiram. Verificação independente dos quatro módulos em 121107.8RNfB5bx. Build 12 deve ainda preservar a cadeia limitada de erros durante a limpeza e testar recusa de scripts do laboratório.

[Build 12](evidencias/148/2712b125ce.jsonl) 3/3 em 103,55 s. Rust 45/45, perfil 14/14, painel 14/14 e PTY, Clippy, fmt, quadro, log filtrado e versões passaram. 121909.Haj4Xfdo verificou os 398 registros, três listas e 104 arquivos selecionados em system, apex e product contra o build 10, mesmas três diferenças de XML em data/system. O carregador de scripts do laboratório recusa o caminho hospedado. Ainda observado processo Python 76910 com hosted.py. PATH=/nonexistent em 122042–122043, resolve e dashboard --version passaram, run saiu com 3 e test m06 --help com 4. Isso impede o aceite.

### Preparação anterior ao boot

Build 13. Transferir de exercise_readiness e stage_artd_mounts ao Core as áreas voláteis e somente leitura, /data/system, IFW, ICU, VINTF e montagem de artd. Compor os HALs apenas para a fase apropriada. Preservar as áreas herdadas, ordem dos nomes mutáveis, cabeçalho de trie vazio, montagem de dados e concessões independentes. Recusar alteração de digest e geometria, diretórios reaproveitados e gravação duplicada. Verificar o resultado com as três fases do build 12, controles negativos Rust e matriz seletiva do build 12. Reverter conjuntamente a preparação nativa e a seleção do adaptador, preservando o controle LAB.

[Build 13](evidencias/148/5fdb6591bc.jsonl) 1/3. Rust 47/47, perfil 14/14, painel 14/14, PTY e Clippy passaram. Instalado apresentou dez quadros e apenas um screen_state=on. Temporário interrompido após audio.before_shutdown no quarto boot, resposta Binder incompleta e ESRCH. Retenção também falhou ao receber resposta. Em 122409.Q7LNRv5f os 398 registros e 104 arquivos de sistema coincidiram. Em 122555.MICzkFMS faltou a quinta sessão. Em 122606.Wom4C24Z as quatro existentes coincidiram nas propriedades declaradas, manifestos, montagens, IFW, VINTF e inventário APEX.

### Registro de saída no Darwin

Build 14. binder_services::request e app_worker::supervise enviam SIGTERM antes de registrar NOTE_EXIT. Uma saída durante esse intervalo pode esgotar as três tentativas de registro de watch_child. Hipótese compatível com ESRCH, sem atribuir a ela a contagem do áudio. Registrar antes do sinal, manter o prazo único, Child exclusivo, status de waitpid e verificação de SIGTERM. Não sinalizar PID externo. Testar saída já coletada, prazo zero e término rápido repetido. Repetir as duas rotas, comparação das cinco sessões e retenção. Não reduzir as duas notificações obrigatórias. Reversão conjunta dos dois consumidores e do método em platforms.

[Build 14](evidencias/148/2bd48e055d.jsonl) 2/3. Rust 48/48 em 122715.1GZCdhTc incluindo 24 processos, prazo zero e saída já coletada. Perfil 14/14, painel 14/14 com PTY, Clippy dos dois executáveis, fmt, quadro e diff passaram. Versão dos três caminhos 0.6.2+14. O Counter instalado e a retenção filtrada 123014.e1cCyhvM passaram. Na quarta sessão do temporário, PID 79438, ActivityManager registrou conexão, falha e nova conexão após 1000 ms. check_lmkd_boot rejeitou as duas conexões. Nenhuma alteração do oráculo, sem atribuir causalidade ao novo monitor.

[Repetição seletiva do build 14](evidencias/148/1bb8f1fc4f.jsonl) 2/2 em 132,05 s, sem alteração. Em 123320.hZ807J8d, as cinco sessões temporárias coincidiram com 2712b125ce nos registros do manifesto (397, 398, 398, 398, 398), nomes de áreas, lista mutável, fingerprint, build_vendor, montagens, VINTF, IFW e XML APEX. Os resultados não demonstram eliminação da intermitência de áudio ou lmkd. Volume do host a 99% com 2 GiB disponíveis. O lote temporário ocupa 1,3 GiB aparentes, com clones APFS, sem estimativa de espaço físico exclusivo. Preservar evidências.

### Aceite ainda pendente

Não fechar. Em src/core/app/activity.rs, session ainda inicia Python para a composição do perfil hospedado e do controle diferencial. Em tools/android_session/session.py migrar trava e inventário do volume, sequência de ativação e verificação dos serviços, boot, controle da janela, entrada, recibos, telemetria e encerramento. Manter controles negativos e o laboratório independente. Em src/interfaces/cli/mod.rs migrar o executor das cinco campanhas, incluindo o watch e as dependências do seletor do painel em tests/support/dashboard/request.py. Repetir instalação, reabertura, temporário, headless, observação de processos e PATH sem Python. A confirmação de encerramento inclui a regressão autorizada do ADR 075.

Controle final 0.6.2+14 em 123345. Com PATH=/nonexistent, resolve counter retornou 0, test m06 --help retornou 4 e run counter --hold 1 retornou 3. Os dois últimos registraram ENOENT. Quadro e git diff --check passaram. Nenhum processo da prova permaneceu ativo. Dashboard do usuário preservado.

Em 17/12 o mantenedor priorizou a retomada do desempenho. Integrar gradualmente a AET-148 nas alterações dos componentes envolvidos. Os critérios de aceite permanecem em aberto. [Retomada com a AET-134](134-prontidao.md#resultado-dos-sete-lotes).

### Leitura de arquivos fixados

[AET-141](141-reuso.md#verificação-de-artefatos-em-blocos) · build 17. Leitura incremental Rust em perfil de sistema, APEX, projeção do app, cache e APK instalado. Nenhuma extensão do contrato de admissão. Continuam obrigatórios os testes de sessão sem Python.

[Build 20](146-escala.md#resultado-do-build-20) · artd e os cinco serviços reutilizam o emissor Rust child_sample.rs. A prévia continua sob o adaptador e recebeu apenas a chamada de diagnóstico no fechamento. A migração da supervisão visual segue pendente.

[Cliente do build 21](135-cliente.md#candidato-isolado-para-a-abertura-instalada) · conferir os intervalos de CPU junto dos sinais do Core em processo separado. Manter registro do cliente ART como controle.

[Resultado do build 21](135-cliente.md#resultado-do-build-21) · 64 filhos recolhidos em quatro aberturas. Cliente experimental em Rust, supervisão do adaptador ainda em Python.

[Plano do build 22](135-cliente.md#vínculo-direto-do-despacho-no-build-22) · decisão do Core no supervisor e validação offline independente das duas rotas.

[Resultado do build 22](135-cliente.md#resultado-do-build-22) · decisão direta entre supervisores Rust, 32/32 processos recolhidos. O adaptador ainda transmite U e D.

### Resolução e despacho sem retransmissão no build 23

Base f9d9a07, AET-135/136/146/148. session.py:2941–2961 aguarda o desbloqueio observado, envia U, pede ao Core por SCM_RIGHTS que espere a linha de resolução e consulta P. Após couple, a rotina registra core.visual.dispatch e devolve D ao supervisor. VisualRequest::authorize já verifica a resposta da geração e do seletor. O adaptador ainda escolhe quando retransmitir. O plano DEX e o cliente Rust já imprimem a identidade confirmada antes de ler o byte 3. Manter o diferencial LAB com seus próprios sinais.

No perfil hospedado trocar o pedido U de abertura por R, preservando U para preparo. O dono de installer.rs abre antes do spawn um leitor do mesmo inode da saída, usa readiness::wait com prazo de 12 s, kqueue e PID do filho, confere pacote, classe do catálogo, UID e vida antes de confirmar R. Compartilhar referência fraca ao filho e pipe, por sessão, somente após confirmação. Em authorize, o Core verifica o dono e o código novamente e escreve o byte 3 diretamente, consumindo a fase sob exclusão. Mover o marcador do despacho para Rust e conservar amostras e prazos. O bloqueio não cobre a leitura do socket do adaptador. Recusar D externo, W antes da decisão, perda do filho, EOF, ausência da linha, mudança do titular e repetição. Não criar thread, serviço, canal ou nova política. A referência fraca não prolonga a vida do filho. Um novo socket e sondagem para aguardar D duplicariam o caminho de observação atual.

Validar com filho local programado, incluindo linha de identidade incorreta, EOF parcial, saída após resolução, duas tentativas de despacho e suspensão entre R e couple. Conferir as duas aberturas reais, ordens no launch_cost e v6-public no controle, regressão local do adaptador, painel, Clippy, fmt e quadro. Registrar custos sem aprovar latência. Reverter o adaptador e executável juntos. Confirmar o efeito na abertura temporária com preparo isolado. M06/M05/M00 integrais permanecem no encerramento.

### Resultado do build 23

17/12/2026, macOS 27 ARM64, Rust 1.100.1 e Counter assinado Android 15. [CLI e cliente de laboratório](evidencias/148/build23.sha256) 0.6.4+23. Após observar o desbloqueio, o adaptador pede resolução. O supervisor Rust fixa o leitor da saída antes do spawn e descarta registros anteriores ao pedido. Somente uma linha completa e exata de pacote, classe e UID do catálogo, com o cliente ainda vivo, arma a referência fraca. O Core confere o recibo da geração, titular e APK instalado e escreve diretamente o byte 3 no pipe. O adaptador já não espera a linha de PM, consulta o PID nessa etapa ou retransmite D. A instalação e o preparo não adquirem o despacho. O diferencial conserva sua sequência original.

52 testes na seleção Rust experimental e 58 no controle com casos em comum, 14 do adaptador, sete do perfil gráfico, 29 do painel. Em onze cenários com processo local, somente o caso válido recebeu 3 uma vez. Exercitados perda de dono, desconexão, comando externo, espera adiantada, UID, classe, prefixo, linha incompleta, saída e linha antiga. Clippy e formatação dos dois pacotes, quadro e diff passaram. Esses casos usam respostas programadas. A remoção via PM real e a recusa de AMS em sessão continuam abertas.

[Lote seletivo b9708032b5](evidencias/148/b9708032b5.jsonl) 3/3 em 67,8127 s, incluindo o build, CLI pública e temporária. [Cronologia](evidencias/148/counter23.jsonl) e [contagens do temporário](evidencias/148/temporary23.json). Uma instalação, três preparos sem lançamento e uma abertura. O oráculo JNI original confirmou a sequência. [Três aberturas](evidencias/148/launch23.jsonl) com oito apresentações cada e 16 filhos recolhidos por abertura, sem encerramento forçado. No instalado, CPU do shell até D e tempo até Metal, em ms, foram 6,326 e 9707,741 para [Rust](evidencias/141/native23-load.jsonl), 387,186 e 9696,848 para [ART](evidencias/141/control23-load.jsonl). Studio apareceu nas duas coletas. Diferença de 10,893 ms a mais no tempo total do candidato neste par, sem evidência de ganho fim a fim. A feature continua desligada por padrão.

Logs locais run-20261217-141207.hJlRBLP8 até 141254.AEchI0Rs. Abertura experimental 141319.15YDpaZV, controle restaurado 141336.jrtP67z3, lote 141402.TR627tUC e verificações 141528.vrB5jXcT a 141535.azQPGZSI.

```sh
cargo test --locked --features native-launch-client --lib -- --include-ignored host_service binder::offers core::app::activity
cargo build --release --locked --features native-launch-client
cp -n target/release/aether target/release/aether-native-23
target/release/aether-native-23 run dev.aether.probes.counter -l --hold 1
cargo build --release --locked --features keystore
target/release/aether test m06 --only v6-public --only v6-temporary
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example counter_cost -- target/differential/suites/m06/*b9708032b5
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example launch_cost -- target/differential/activity-9e869f51* target/differential/suites/m06/*b9708032b5/{v6-public/activity-e3d17c5f*,v6-temporary/activity-eadfc2c2*}
```

[Plano do build 24](134-prontidao.md#sequência-observada-no-build-24) · observação da prontidão do SystemServer pelo Core e confirmação de persistência após saída.

[Resultado do build 24](134-prontidao.md#resultado-do-build-24) · Core observa armazenamento, idle e desbloqueio e acorda o cliente. O adaptador conserva a coordenação geral.

## Integração no build 25

[AET-141](141-reuso.md#resultado-do-build-25). O Rust vincula a decisão de cache ao catálogo e à geração de preparo. A saída bem-sucedida do shell é confirmada no supervisor antes da criação do app. O adaptador ainda solicita o serviço, interpreta a previsão para o oráculo e espera a aquisição de PM e AMS. Migração incremental em andamento. Controle ART preservado.

## Integração no build 26

[AET-141](141-reuso.md#resultado-do-build-26). O Core retém os descritores de origem, os destinos privados e as linhas do manifesto até a decisão de preparo ou abertura. Os consumidores antecipados recebem um manifesto coerente sem os quatro APKs adiados. Nenhum caminho, digest ou novo comando vem do adaptador. A coordenação do lock e a verificação das coletas observadas continuam no adaptador.

## Integração no build 27

[AET-141](141-reuso.md#resultado-do-build-27). A seleção de arquivos do manager e do provider pertence à entrada Rust hospedada. O adaptador não recebe seletor de perfil nem lista de exceções. A entrada diferencial mantém a publicação integral. A coordenação do lock continua dependente do adaptador.

## Integração no build 28

O [leitor Rust do worker](141-reuso.md#resultado-do-build-28) verifica e entrega o mesmo descritor para APEX, classes, bibliotecas e APK nos caminhos migrados. O app e o instalador com ART recebem só a opção de medição adicional no diagnóstico completo. A coordenação externa restante mantém a AET-148 aberta.

## Integração no build 30

A [seleção dos DEX de sessão](141-reuso.md#resultado-do-build-30) fica no publicador Rust hospedado. O controle diferencial não usa o filtro. A composição do adaptador e a posse do lock do volume ainda estão pendentes.

## Plano do build 31 · base 3ed0ca0

Em visual.rs::open, reserve(dir) protege clientes novos, mas a reserva de volume é temporária e termina depois de resolve_locked. O adaptador em session.py:3510–3524 cria a raiz, anchor, objects e data ou reabre o caminho e adquire flock não bloqueante após iniciar o gerenciador. O intervalo anterior inclui leitura de catálogo, preparação de APEX e criação do processo. O cliente legado só conhece o lock de volume. O Core deve adquirir a mesma trava antes da resolução ou da criação dos subdiretórios, mantê-la entre instalação e preparações e encerrar após a coleta. Preservar a reserva do diretório do aplicativo e os locks independentes de verity, data e WAL.

Usar diretórios privados do usuário, operações relativas sem seguir links e identidade de raiz e data por dispositivo e inode. Fixar a mesma identidade antes do spawn, nas concessões Binder e no retorno. Em vez de soltar a reserva e tentar recuperar a exclusividade depois, herdar no adaptador uma duplicata do descritor bloqueado, sem novo flock nem LOCK_UN, com fechamento em exec para descendentes. Preservar a cópia até o fim do adaptador inclusive se o pai morrer. LAB mantém a criação e o lock existentes. Reverter juntos a preparação Rust e a entrada do adaptador.

Matriz do build 30 mais instalação exclusiva, reabertura, rejeição de concorrente que só abre volume, exclusão entre preparações, troca de raiz ou data, link, modo incorreto, falha de spawn, encerramento de pai ou adaptador, descritor sem herança para o próximo exec e liberação final. Repetir a recusa de concessão WAL sem autorização e os testes de recuperação e concorrência locais de AET-138. Validar também abertura com logs desligados e concorrência externa durante a apresentação. Sem promover WAL instalado nem alterar os contratos públicos.

## Resultado do build 31

Aether 0.6.4, build 31. Mudou o protocolo interno de entrega do volume ao adaptador. A CLI mantém a reserva do aplicativo e a trava do volume desde a resolução até a coleta. O adaptador recebe uma duplicata que fecha no próximo exec. A prova local de saída antecipada do pai simula o fechamento da cópia após spawn. LAB conserva seu fluxo. O adaptador ainda supervisiona o boot e o encerramento. Tarefa aberta.

Em 17/12/2026, macOS Apple Silicon e Counter Android 15, a primeira matriz iniciada em 194014.5sDsv7WJ aprovou 8a08c365c3 e a sessão nativa 8da32fa1. Faltou espaço ao compilar o dashboard em 194212.etW7zwXU. O executável ainda indicava build 30. Após a limpeza, recompilação seletiva 194950.uFKO7aVb, versões e PTY 194955.YJq3QHA9 passaram.

Na repetição a partir de 195045.2ofo2oNd, passaram os recortes Rust com keystore (77), nativo (71), sem features (3), hospedados (5 em cada configuração), recuperação (40), dashboard (13 e 16), adaptador, auditorias e PTY 195339.BDvm04vh. CLI padrão restaurada. Lote db42dfba65 com build, v6-public e v6-temporary aprovados, nativo cd24dbb403 aprovado. Os [três lançamentos](evidencias/148/launch31b.jsonl) tiveram 16 coletas cada. O [Counter](evidencias/148/counter31b.jsonl) manteve quatro erros de índice no instalado e zero no temporário. Sem promoção do WAL ou conclusão de ganho de tempo sob carga concorrente.

Compilar o [controle de concorrência](evidencias/148/lease.rs) com `rustc --edition 2024 -D warnings tasks/evidencias/148/lease.rs -o target/lease31`. Executar pelo executor de lote com Counter instalado. Nos lotes 2230fff5c0 e e6ed457a11, uma trava legada impediu a resolução, a execução visual bloqueou a segunda CLI e a resolução voltou a funcionar após a saída. [Amostras](evidencias/148/lease31.jsonl) de 274 e 414 tentativas sem lacuna observada. Abertura sem logs aprovada em 3f456777b5 e 22ce6dbbbd. Testes do executor em 195444.fwcP4QW4. Evidências brutas locais com prefixo run-20261217- nos logs de aether-context-tools.

## Plano do build 32 · comprovantes de installd

Base f66714c. Em session.py:1679, 1737 e 3565 o adaptador cria o par de sockets e devolve o escritor por SCM_RIGHTS a binder_grants.rs:106. installd/mod.rs:175–201 envia ICE1 para o /data reaberto após registro e validação CE. Na criação para flags 3, usuário zero e pacote selecionado, create_app_data consome o escritor mesmo na falha e publica APP1 somente com sucesso e inodes positivos (386–413). supervise_ui:462–505 lê APP1 antes do pedido ao Core. visual_request.rs:194 já confere os mesmos inodes contra o volume. installed_package deriva o nome dos pins das fixtures para LAB e para a seleção da UI. catalog.rs::Entry::resolve e visual.rs::resolve_locked já escolhem o pacote a partir de conteúdo verificado. O comprovante não é um commit de instalação nem substitui o catálogo ou a recuperação WAL.

Passar o par diretamente de binder_grants a installd e ao VisualRequest da mesma geração. Validar ICE1 antes de vold e APP1 antes da admissão, uma vez, com EOF e prazos absolutos de 12 s e 1 s. Conferir identidade de data nas duas etapas e preservar sondagens do produtor, diretórios, APK, IVold, concessão e coleta. Evitar bloquear a fila do broker durante a espera. Instalação, preparação e LAB não recebem esse canal. Em falha descartar a geração, nunca recuperar autorização de transcrição ou sessão anterior. Reverter protocolo e adaptador juntos. Manter o leitor anterior só como oráculo diferencial.

Matriz do build 31 mais produtor installd, oráculo de encerramento, fragmentação, EOF antecipado ou ausente, campos e pacote divergentes, repetição, volume alterado e prazos. Conferir o despacho de geração antes do início de vold. Usar Counter assinado, registro sem logs e nativo além de CLI instalada e temporária. A mudança elimina uma passagem de FD, sem hipótese de ganho global mensurável nesta série.

### Subtarefas do build 32

- [x] Core cria o par de installd em binder_grants e entrega o escritor diretamente a installd ([install_receipt.rs](../src/core/app/activity/install_receipt.rs)).
- [x] VisualRequest valida ICE1 antes de vold e APP1 antes da admissão, uma vez, com EOF e prazos de 12 s e 1 s.
- [x] Adaptador deixa de criar o par e de transcrever o comprovante. InstallReceipt removido de session.py.
- [x] Testes locais de fragmentação, EOF antecipado ou ausente, campos e pacote divergentes, repetição e volume alterado.
- [x] Pending retém o descritor original do manifesto e publica somente os bytes vinculados antes da decisão.
- [x] Preparo revalida o APK por hash completo, rótulo e vínculo quando só o ctime muda, antes e depois da decisão de cache.
- [x] Manifesto com identidade estrita (dispositivo, inode, tamanho, links, modo, dono, grupo e mtime) e conteúdo idêntico quando só o ctime muda. Negativas de troca, conteúdo alterado com mtime restaurado, mesmo tamanho e modo.
- [x] Matriz do build 31 com produtor installd, CLI instalada e temporária, nativo, registro sem logs e auditorias.
- [x] Registrar resultado, evidências e quadro.
- [x] Retirada sem eventos quando o Core recusa a decisão. hosted_worker em session.py:774 delega a limpeza aos guardas do Core e a sessão terminava em manager.ready, fora da coleta. Depois de recolher o adaptador e unir os monitores, que reapam os guardas em retorno antecipado, o Core registra session.core.collected apenas em falha com logs completos. suite_store.collect aceita esse evento terminal. As sessões aprovadas mantêm o último evento. Oito diretórios órfãos anteriores foram compactados em 17/12 para target/differential/orphans-build32.tar.gz, 1472 arquivos conferidos antes da remoção. Como eram em boa parte clones APFS, a remoção liberou pouco espaço.

### Mudança de ctime sem autor identificado

Em 17/12/2026, macOS 27 arm64, cinco execuções seletivas de v6-temporary. Um observador por sondagem de 0,5 ms registrou em todas as sessões, inclusive instalação aprovada, uma única alteração apenas de ctime 0,25–1,05 s após a última escrita do manifesto de sessão. Modo 0644, um link, dono, tamanho, mtime e conteúdo inalterados. Único atributo estendido com.apple.provenance. No instante, lsof mostrou apenas o Core com o descritor retido, e nenhum processo na instalação. O adaptador não chama chmod, chown, utime nem rename sobre o arquivo. Ensaios isolados no mesmo diretório, com escrita, fsync, F_FULLFSYNC, flock, clone e leitura, não reproduziram a mudança. chmod, chown e utime para o mesmo valor reproduzem o padrão. Autor desconhecido. O ctime deixou de ser aceito como única prova de versão. A comparação estrita continua em todos os demais campos e uma divergência só de ctime exige o conteúdo integral igual ao vinculado.

## Resultado do build 32

Aether 0.6.4, build 32. O Core emite o canal de installd e consome ICE1 e APP1 sem transcrição do adaptador. O preparo e a publicação do manifesto deixaram de aceitar o ctime como única prova de versão, mantendo identidade estrita e exigindo o conteúdo integral vinculado. Em falha, o Core registra session.core.collected depois de recolher os guardas. O adaptador ainda supervisiona boot e encerramento. Tarefa aberta.

Em 17/12/2026, macOS 27 Apple Silicon, Counter Android 15. As [tentativas anteriores](evidencias/148/attempts32.jsonl) falharam no temporário por mudança só de ctime, primeiro no APK, depois no manifesto. Na primeira matriz completa 41/43 passos aprovados. Os dois recortes Rust falharam no mesmo caso, manifest-mode, porque sob umask 077 a fixture já nascia 0600 e o chmod virava mudança só de ctime, corretamente aceita. A fixture passou a inverter sempre um bit de modo e o caso passou nas umasks 077 e 022. Sessões dessa matriz aprovadas: nativo 95b384f73c, CLI db44d4488e 3/3, concorrência 2f58f3c7c1 e sem logs d3c8f33cf0.

Repetição integral 42/42. Formatação, catálogo, checks, recortes Rust com keystore (86) e nativo (80), hospedados, recuperação, Clippy, sete testes Python do perfil, executor com o novo evento terminal, dashboard, auditores, PTY, quadro e git diff --check. Nativo 8d9d73e7da, CLI 04d15c1110 3/3, concorrência b23fba6da3 e sem logs d870070707. CLI e00998937e, nativa 7231902f. CLI padrão restaurada.

Auditorias da repetição: [sessões](evidencias/148/session32e.jsonl), [projeção nativa](evidencias/148/projection32e.jsonl), [arquivos](evidencias/148/files32e.jsonl), [E/S visual](evidencias/148/visual32e.jsonl), [artefatos](evidencias/148/artifact32e.jsonl), [reuso](evidencias/148/reuse32e.jsonl), [prontidão](evidencias/148/readiness32e.jsonl), [lançamentos](evidencias/148/launch32e.jsonl) e [Counter](evidencias/148/counter32e.jsonl). As três aberturas tiveram 16 coletas cada e 7 a 8 apresentações. O WAL instalado manteve quatro erros de índice e o temporário zero, como no build 31. [Carga do host](evidencias/148/load32.jsonl) sem compilação durante as sessões da CLI. Na janela da nativa houve processos de build em 27 de 43 amostras. Sem conclusão de desempenho. Os oito diretórios órfãos anteriores à correção continuam em target/differential.

## Plano do build 33 · pacote pelo registro do Core

Base 42077bf. No preparo e na abertura hospedados fora do LAB, catalog.rs::Entry::send envia digest, signer, pacote e componente. session.py::read_catalog:2362 confere o registro contra verified.lock e devolve só signer e componente. O pacote usado depois vem de installed_package:2357, que o deriva de signed.lock em supervise_ui:472, nas expectativas do PackageManager:1955, na verificação de installd:2094 e na espera da resolução:2941 e 2960. A instalação inicial e o LAB não recebem registro e continuam a derivar o nome com verify_activity.

Fixar o registro do Core uma única vez por processo depois de conferi-lo. installed_package passa a devolver o pacote desse registro para o mesmo digest e recusa outro digest enquanto ele estiver fixado. A tabela de fixtures permanece apenas como oráculo de consistência em read_catalog. Instalação e LAB mantêm a derivação. Reverter adaptador e teste juntos.

### Subtarefas do build 33

- [x] read_catalog e prepared_catalog devolvem o pacote do registro, depois das mesmas conferências.
- [x] Registro fixado uma vez por processo, recusa de segunda fixação e de digest divergente.
- [x] installed_package usa o pacote do registro fixado e mantém a derivação só sem registro.
- [x] main fixa o registro no preparo e na abertura hospedados.
- [x] Testes do adaptador com registro válido, pacote divergente, segunda fixação, digest divergente e ausência de registro.
- [x] Matriz do build 32.
- [x] Registrar resultado, evidências e quadro.

## Resultado do build 33

Aether 0.6.4, build 33. No preparo e na abertura hospedados, o adaptador fixa uma vez o registro do Core e passa a usar o pacote dele em installed_package. Outro digest ou segunda fixação são recusados. verified.lock e signed.lock seguem como oráculo em read_catalog. Instalação inicial e LAB mantêm a derivação. O adaptador ainda supervisiona boot e encerramento. Tarefa aberta.

Em 17/12/2026, macOS 27 Apple Silicon, Counter Android 15. Matriz do build 32 aprovada na primeira execução, 42/42, com 18 testes do adaptador, inclusive o novo caso de fixação. Nativo b37746f98a, CLI 68277ffb00 3/3, concorrência 421ebe132d e sem logs e08168caad. CLI d57a6cf0ef, nativa 8e9364b1. CLI padrão restaurada. Auditorias 10/10 com os [lançamentos](evidencias/148/launch33a.jsonl), [Counter](evidencias/148/counter33a.jsonl), [sessões](evidencias/148/session33a.jsonl), [projeção](evidencias/148/projection33a.jsonl), [arquivos](evidencias/148/files33a.jsonl), [E/S visual](evidencias/148/visual33a.jsonl), [artefatos](evidencias/148/artifact33a.jsonl), [reuso](evidencias/148/reuse33a.jsonl) e [prontidão](evidencias/148/readiness33a.jsonl). Três aberturas com 16 coletas e 8 a 10 apresentações. WAL instalado com quatro erros de índice, temporário com zero. [Carga](evidencias/148/load33.jsonl) registrada. Nessas amostras e nas do build 32 o campo studio também contou o Visual Studio Code por um erro do amostrador e não indica Android Studio. O [amostrador corrigido](evidencias/148/load.py) só conta Android Studio. O watch de M05 do mantenedor recompilou em paralelo durante parte da série. Sem conclusão de desempenho.

Reproduzir com `sh tasks/evidencias/148/matrix.sh <tsv> <rótulo>` e `sh tasks/evidencias/148/audit.sh <lote-v6> <lote-nativo> <sufixo> <tsv>`.

## Plano do build 34 · registro do Core na instalação

Base 44ff8a4. visual.rs::create lê a origem uma vez, fixa o digest em VisualFixture e publica a cópia antes de provision. activity.rs::session em Phase::Install hospedada não envia registro. main em session.py:4760 chama verify_activity, que confere o hash, o APK base não assinado e executa apksigner do SDK, e o pacote é derivado de signed.lock. O PackageInstaller original verifica a assinatura no commit. O catálogo launcher-v1 só é publicado por Entry::resolve depois do commit e da verificação do código instalado, o que não muda.

Na instalação hospedada, o Core lê a cópia publicada uma vez, confere o digest, aplica Entry::inspect ao manifesto e envia o mesmo registro do preparo pela entrada padrão, sem concessão. O adaptador lê o registro, exige EOF, fixa o pacote e dispensa verify_activity. LAB e o Activity Probe mantêm verify_activity. Falha de inspeção impede o spawn. Não publicar o catálogo antes do commit. Reverter Core e adaptador juntos.

### Subtarefas do build 34

- [x] Entry::installation lê a cópia, confere o digest e o manifesto e devolve o canal com o registro.
- [x] session envia o registro apenas na instalação hospedada de fixture visual.
- [x] Adaptador usa prepared_catalog e pin_catalog na instalação hospedada e mantém verify_activity em LAB.
- [x] Testes Rust com APK alterado, manifesto divergente e registro idêntico ao do preparo.
- [x] Teste do adaptador para a seleção do leitor por modo.
- [x] Matriz e auditorias.
- [x] Registrar resultado, evidências e quadro.

## Resultado do build 34

Aether 0.6.4, build 34. Na instalação hospedada de fixture visual, Entry::installation lê a cópia publicada, confere digest e manifesto e envia pela entrada padrão o mesmo registro do preparo. O adaptador seleciona o leitor por catalog_reader, fixa o pacote e não executa verify_activity nem apksigner. LAB e o Activity Probe mantêm a verificação independente. O catálogo launcher-v1 continua publicado só depois do commit. Tarefa aberta.

Em 17/12/2026, macOS 27 Apple Silicon, Counter Android 15. Matriz 42/42 na primeira execução, com os testes de catálogo incluindo os quatro APKs assinados e registro idêntico entre instalação e preparo, e 19 testes do adaptador. Nativo 3ffde3a150, CLI 15df253a7f 3/3, concorrência 1bf7900b1b e sem logs 1c41b01086. Nativa 835dbb18. CLI padrão restaurada. Auditorias 10/10 com [lançamentos](evidencias/148/launch34a.jsonl), [Counter](evidencias/148/counter34a.jsonl), [sessões](evidencias/148/session34a.jsonl), [projeção](evidencias/148/projection34a.jsonl), [arquivos](evidencias/148/files34a.jsonl), [E/S visual](evidencias/148/visual34a.jsonl), [artefatos](evidencias/148/artifact34a.jsonl), [reuso](evidencias/148/reuse34a.jsonl), [prontidão](evidencias/148/readiness34a.jsonl) e [carga](evidencias/148/load34.jsonl). Três aberturas com 16 coletas e 7 a 9 apresentações. WAL instalado com quatro erros de índice, temporário com zero.

O trabalho retirado foi medido isoladamente com `python3 tasks/evidencias/148/verify_cost.py 5`: [700,5 a 1811,0 ms, mediana 840,4 ms](evidencias/148/verify34.jsonl) e um processo JVM por instalação. O total do temporário em uma amostra por build variou de 56.664 a 66.104 ms entre os builds 33 e 34, sem conclusão de ganho global.

## Plano do build 35 · registro do PackageManager conferido pelo Core

Base 980c176. session.py::check_package_settings:1924 roda em exercise_readiness:4351 no caminho de produção. Ele lê os logs de installd e o packages.list e confere UID, depuração, caminho, seinfo, grupos, versão e instalador do app, além dos pacotes do sistema do perfil. visual.rs::create publica identity e o catálogo launcher-v1 depois de verified_code, sem conferir o registro do PackageManager em Rust. O primeiro desenho supôs o arquivo no armazenamento íntegro do volume. A leitura do volume instalado do Counter deu NotFound. O Android reescreve packages.list a cada boot no snapshot privado da sessão, em session/data/system/packages.list, onde a linha exata do app apareceu nas sete sessões do build 34.

Novo package_list no Core lê esse arquivo por descritores, sem seguir links, depois de recolher o adaptador e antes de retirar os logs, em toda sessão hospedada bem-sucedida de fixture visual. Exige linhas únicas, depuração zero em todas e a linha exata do app admitido. Uma recusa reprova a sessão. A verificação Python continua como oráculo independente, inclusive dos pacotes do sistema. Reverter a chamada e o módulo juntos.

### Subtarefas do build 35

- [x] package_list::check com UTF-8, limite, final de linha, campos, duplicatas, depuração e linha do app.
- [x] package_list::verify pelo snapshot privado da sessão, arquivo regular com um link.
- [x] session confere o registro após recolher o adaptador e antes da retirada dos logs.
- [x] Testes de linha válida, duplicata, depuração, UID, caminho, seinfo, versão, ausência, campo extra, bytes inválidos e tamanho, e leitura recusada com link físico, link simbólico ou fixture diferente.
- [x] Primeira matriz 35a: 41/42. v6-temporary falhou com Visual preview input revoked. O apresentador perdeu o foco, o quadro 2 foi descartado oito vezes e finish(false) encerrou em android_window.swift:579. A verificação nova roda só depois da sessão. O mesmo erro já aparecera em v6-public no build 32 (b1d9a91783).
- [x] Apresentador: DropRetry. Depois do primeiro quadro apresentado, um descarte com a janela fora da tela não gasta tentativas e espera windowDidChangeOcclusionState. Antes disso, o recuo por vsync permanece, porque o AppKit publica tarde a oclusão de uma janela recém-exibida. A primeira versão, aplicada também ao quadro 1, elevou o primeiro quadro de 131–392 ms para 576 ms e foi restrita. window_checks cobre os seis casos.
- [x] Repetição dos casos afetados: v6-metal, v6-resize, v6-public e v6-temporary 6/6 (d350fc2082). A oclusão real não foi forçada no teste.
- [x] Matriz 35b: 40/42. bitten (watchdog do lmkd, 20 ms contra limite de 100 ms) falhou com load average 26, causado por StorageManagement, VS Code e compilação. v6-temporary falhou na preparação do usuário: o Core recusou settings_secure.xml com InvalidData genérico e o adaptador relatou missing settings verification. Essa preparação foi além do BOOT_COMPLETED, ao contrário das aprovadas, e o XML temporário não foi preservado.
- [x] Diagnóstico de user_settings: a recusa passa a nomear a configuração e o motivo (removed, default missing, default differs, schedule not proven, added, changed), nunca o valor, e só nomes em minúsculas, dígitos e sublinhado até 64 bytes. Teste refusal_names_the_setting_without_its_value. Repetições: bitten aprovado, v6 3/3 duas vezes.
- [x] Matriz completa 35c e auditorias.
- [x] Bateria estática da calculadora no build 35.
- [x] Registrar resultado, evidências e quadro.

## Resultado do build 35

Aether 0.6.4, build 35. Toda sessão hospedada bem-sucedida de fixture visual confere em Rust a linha exata do app no packages.list privado da sessão, com linhas únicas e depuração zero. O apresentador não gasta tentativas com quadros descartados enquanto a janela está coberta depois do primeiro quadro. A recusa das configurações do usuário nomeia a configuração e o motivo. Tarefa aberta.

Em 17/12/2026, macOS 27 Apple Silicon, Counter Android 15. Três matrizes. 35a: 41/42, falha de apresentação sob perda de foco, corrigida. 35b: 40/42, bitten sob load average 26 e recusa sem nome das configurações do usuário numa preparação que passou do BOOT_COMPLETED. Diagnóstico adicionado, repetições aprovadas. 35c: 41/42, só a formatação do teste novo, repetida e aprovada com git diff --check. Nativo d6a3bc95a7, CLI 82a0706ff7 3/3, concorrência a8ff10dd23 e sem logs 328f5c835d. Auditorias 10/10 com [lançamentos](evidencias/148/launch35c.jsonl), [Counter](evidencias/148/counter35c.jsonl), [sessões](evidencias/148/session35c.jsonl), [projeção](evidencias/148/projection35c.jsonl), [arquivos](evidencias/148/files35c.jsonl), [E/S visual](evidencias/148/visual35c.jsonl), [artefatos](evidencias/148/artifact35c.jsonl), [reuso](evidencias/148/reuse35c.jsonl) e [prontidão](evidencias/148/readiness35c.jsonl). Três aberturas com 16 coletas cada, 7 a 8 apresentações e um descarte no primeiro quadro, como no build 34. [Carga do host](evidencias/148/load35.jsonl).

A causa da configuração recusada na 35b continua aberta. O XML temporário não foi preservado e as repetições passaram. A próxima recusa trará o nome. A [bateria da calculadora](evidencias/118/external/calculator-b35.jsonl) repetiu a referência do build 34 em todos os passos.

**Encerramento com drenagem (18/12).** A sequência Gate OUT → drenagem pelo `shutdown` original → Free proposta na [AET-157](157-qualidade-arquitetural.md#encerramento-da-sessão-operações-assíncronas-e-gate-out-e-free-1812) pertence à sessão em Rust. Não duplicar na sessão em Python.

## Reavaliação pela AET-169 (19/12/2026)

Concluída. A sessão Rust é a base da composição onde entra a seleção do regime (grupo G2). Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).

## Conferência no encerramento do M07 · 23/12/2026

A [matriz](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026) passou, mas o aceite 3 não. O regime SystemServer ainda inicia o adaptador em Python (`src/core/app/activity.rs`), e `aether test` inicia o executor de campanhas em Python. O QuickCore, regime dos apps instalados e do pacote público, não usa nenhum dos dois. O mantenedor decidiu em 23/12/2026 mover o restante para a [AET-203](203-sessao-sem-python.md), no M08.
