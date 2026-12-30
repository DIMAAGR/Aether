# AET-241 · Rodada Linux

## Reconciliação da pasta · 30/12/2026

Estudo estático das 832 posições de [frentes da onda 2](frentes_onda2.md).
As doze primeiras permanecem no registro histórico. As novas tabelas
cobrem 820 posições sem lacunas nem sobreposição, verificadas no original
Markdown. Para reproduzir, conferir os oito objetos de fila do catálogo,
filtrar pela primeira coluna iniciada em `subsystems/linux/`, considerar o
cabeçalho como linha 1 e cruzar o multiconjunto (arquivo, nome) com as
declarações na árvore. As 31 linhas com duas coordenadas contam uma vez.
Os dez pares repetidos exigem identificar o impl ou o contexto, inclusive
os dois Drop de Binder, os controles interno e externo de inotify, os
wrappers de Inet e os dois policy de escalonamento.

Antes e depois das alterações há 832 correspondências em 80 arquivos.
Em arquivos 568, hex permanece como adaptador exclusivo de testes.
A varredura textual em 88 arquivos Rust encontrou 1.188 ocorrências
de `fn nome` em linhas fora de comentários de linha, inclusive auxiliares,
declarações e testes. As 356 adicionais incluem 238 classificadas pela
posição em testes e 118 outras, incluindo a declaração de cycle_from.
Esta classificação textual não determina idade do método, contagem de
implementações distintas nem cobertura de testes. O wrapper mmap em
memory/syscalls/map.rs é de teste. metadata de ashmem preenche registro
fixo do dispositivo consumido por fstat.

Além de memory/mapping, memory/syscalls/map e sockets/options, cinco
arquivos Rust fora das filas definem a composição de arch, as pontes de
aarch64_darwin, errno, o layout de signals/frame e a fachada verity.
linux_entry.S chama as entradas de syscall, clone e gerenciamento de frame.
As pontes de relógio são condicionais. art-images.tsv tem 410 linhas
distintas, tratadas como dados. Sem alteração de ABI, ensaio de montagem
ou validação dos conteúdos das imagens.

**Evidência e limites.** Context Mode com retomada, buscas por fonte,
batch e processamento de filas, fontes, testes e recibos. GitNexus
7f4b1b22, anterior à base, apontou 1.963 arestas CALLS entre funções
com destino em Linux, 822 origens e 751 destinos distintos. O grafo não
cobre todos os consumidores. Posições deslocadas foram confrontadas pelo
nome no arquivo. A leitura de corpos e chamadas foi agregada, com trechos
específicos para decisões e edições. Não equivale à revisão independente.
Estado Git por daily. A skill externa foi lida diretamente. A busca por
prefixo de diretório não encontrou fonte, refeita por arquivo. Erros de
variável e composição de caminho em consultas foram corrigidos localmente.

Reproduzir os três pilotos com `python3 -B -m unittest` e os módulos
`tests.reconstrucao.linux_region`, `tests.reconstrucao.linux_wakeup`
e `tests.reconstrucao.linux_verity_name`. Coleta por evidence-run com
umask do chamador restaurada. rustfmt --check --edition 2024 passou em
ashmem, eventhub_wake e verity/store (`run-20261230-161931.igCRNMsi`).
O coordenador informou 13 aprovações e dois ignorados em conjunto para
verity, GApps e epoll (`gwbkORQc`). O filtro eventhub_wake não selecionou
teste nativo. Sem crédito individual por esse agregado. Permanecem com a
coordenação os índices, o confronto incremental de relações, revisão
independente e validação de encerramento. Não declarar fechamento da AET.

## Plano · linux 633–640

Na base 7e2cb2a6, as oito filas verificadas por SHA-256 contêm 380 posições
Linux em linux (621–1000) e 452 em arquivos (160–611). A árvore tem 88
arquivos Rust. Manter o vínculo por arquivo e método mesmo após deslocamentos.

Em set_name, substituir a construção de outro vetor por cópia no destino
já reservado, preservando a recusa após materialização e o mutex. Verificar
em piloto isolado redução, esvaziamento, crescimento dentro da capacidade,
conteúdo e rejeição sem mutação. Reutilizar state em graphics_credit.
O crédito é consultado também em transferências de fontes, perfil e ajustes.
Conservar a consulta separada até provar o contrato de todas as variantes.
Reverter localmente se mudar a recusa ou a propriedade do descritor.

### Revisão e prova de 633–640

| Posição | Método | Custo, sincronização e consumidor |
|---|---|---|
| 633 | graphics_credit | submit_parcel clona Arc opcional sob mutex, agora por state, mantendo recuperação de poison. |
| 634 | drawing | submit_parcel valida os 88 bytes finais e as palavras imutáveis antes de clonar o leitor. Custo limitado sob mutex. O crédito segue separado. |
| 635 | received_fonts | receive_parcel cria nome fixo para delegar a received. |
| 636 | received | Valida limites antes de readonly_shm e arredonda por página. Só depois publica memória de leitura em Arc, sem leitor reexportável. |
| 637 | set_name | SET_NAME copia até 255 bytes sob mutex. clone_into reutiliza a capacidade disponível. Mesmo limite e recusa com memória. |
| 638 | set_size | SET_SIZE muda escalar antes do mapeamento. Manter a validação de tamanho efetivo em view. |
| 639 | set_allowed | SET_PROT_MASK só reduz permissões sob a mesma guarda. |
| 640 | pin | PIN e UNPIN verificam memória, alinhamento e limite com soma verificada. Comprimento zero usa o restante. Sem paginação adicional. |

No suplemento de ashmem, ioctl separa FILES, Region e cópia para SPACE.
read_name lê fragmentos até NUL ou limite. view materializa uma vez e
constrói o nome a cada vista. Há diagnóstico de falha de criação sob a guarda.
Não há relógio ou log novo nos oito métodos. A autoridade continua no
subsistema Linux, sem serviço Core, registro QGK ou ajuste configurável.

O GitNexus 7f4b1b22 não resolveu as chamadas de produção de graphics_credit,
drawing e set_name. Conferidas em binder/submission.rs e ashmem.rs.
O piloto isolado `python3 -B -m unittest tests.reconstrucao.linux_region`
detectou a troca do endereço do vetor em `run-20261230-161112.cnpfZ2l6`
e passou em `run-20261230-161120.HgKfZUQo`, inclusive recusa após mapeamento.
O primeiro ensaio `161054.uVdLsQdX` falhou na extração do impl, corrigida
antes da comparação. A consulta de ajuda do coletor saiu 127 sem executar
teste. Sem medição de tempo, contagem de chamadas reais ou prova diferencial.
Pendente integração nativa, relatório incremental e revisão independente.

### Plano · 641–702

Na instalação de EPOLLWAKEUP, Queue::attach produz um vetor do prefixo e
um String decimal sob o mutex. Reservar prefixo e até 20 dígitos, escrever
direto no vetor e verificar nomes e alocações novas com 1, 10 e u64::MAX.
Preservar exclusividade, a consulta do pipe e o prefixo reservado usado em
suspend_blocker. Reversão local na geração do nome. A busca por token em
epoll::wait requer analisar manutenção de índices, remoções e custo do caso
unitário antes de mudar o algoritmo.

### Revisão · linux 641–702

| Posições | Métodos na ordem da fila e decisão |
|---|---|
| 641–645 | publication_pages valida a base depois da espera e só reaproveita a prova na guarda atual. ioctl resolve o dispositivo e seleciona a operação. detach desfaz o vínculo da thread. u64_field lê uma palavra LE. read_bytes aceita leitura vazia e valida o intervalo sob SPACE. |
| 646–649 | write_bytes valida escrita sob SPACE. publication_failed desfaz entrega de Parcel. Os Drop nas linhas 366 e 375 liberam respectivamente reserva e marca de espera sob a trava Binder. Não unificar os dois tempos de vida. |
| 650–653 | receive_parcel dimensiona saída por prefixo e registro, separa espera da reserva e revalida mapeamento sob SPACE. A espera de 1 ms em contenção merece medição isolada. append_node serializa campos LE. close_failed_delivery fecha descritores antes de limpar buffer. refused_reply cria o status de falha apenas ao recusar resposta. |
| 654–658 | open usa self_context_path para aliases de proc. submit consulta compute_access e mantém resposta por descritor. read_at copia o recorte disponível. try_write solta FILES antes de write, que limita a consulta a 768 bytes e libera SPACE antes de submit. |
| 659–660 | bounding_member consulta limite escalar e get trata versões de capget, tamanhos 12 e 24, TID e permissão block_suspend em buffer local sob SPACE. |
| 661–663 | clock_gettime escolhe fonte e granularidade, gettimeofday converte nanos para micros. nanosleep valida a duração, dorme fora da guarda e revalida o destino restante. Manter os três contratos de relógio. |
| 664–668 | current clona a opção da thread, set substitui o valor. try_write resolve o descritor. write verifica proprietário, copia no máximo 256 bytes e consulta permissões. requested distingue reset e rótulo válido. Não compartilhar estado entre threads. |
| 669–673 | new zera atômicos. measure_syscall incrementa contador Relaxed e mede uma de 64 chamadas por slot. report percorre slots e emite os ativos. mark usa relógio monotônico. sample_marker observa marcadores no caminho de escrita. Contagem e duração amostrada têm denominadores próprios. |
| 674 | control restringe consulta, WATCH, VSYNC e REFRESH_HZ a system_server. Publica FIFO e fluxo separadamente. A cópia do descriptor exige SPACE. |
| 675–679 | report_abort percorre mapeamentos executáveis no erro. aether_linux_svc separa saída, diagnóstico e syscall. aether_diagnostic_clock delega com trace ou número fora de 113. aether_diagnostic_vdso_clock mantém rota de diagnóstico. aether_linux_clone entrega registradores e retomada à thread. Preservar ABI externa. |
| 680–684 | events calcula máscara por direção e meia conexão. cancel_wakeups percorre registros. forget remove pelo fd e esquece a fila. create publica a fila. wait libera registros durante espera e agrega máscaras na ordem do primeiro evento, ignorando token obsoleto. Até 1024 eventos, busca linear por registro e por relatório sob SPACE e registros. Hipótese de custo O(eventos × registros + eventos²), sem medição de frequência. |
| 685–688 | Queue::new inicia vínculo fraco. attach exige não bloqueante, exclusividade e ausência de escritores bloqueantes. publish não retém a trava durante escrita bloqueante e reverte ativação nova se falhar. set_nonblocking protege a transição com a mesma guarda. |
| 689–692 | attached lê o vínculo. before_wait consulta o pipe sob a guarda de atividade. release encerra a proteção e aborta se a liberação falhar. Drop libera ao destruir o registro. Preservar encerramento fatal visível. |
| 693–696 | pipe publica par e desfaz em falha de cópia. write_pipe prepara bytes e solta SPACE antes da escrita ou publicação com wakeup. pipe_error traduz o erro. read_timeout valida componentes antes de construir Duration. |
| 697–698 | poll decodifica por registro e select percorre conjuntos limitados. Ambos delegam a wait, que resolve descritores, considera prontidão imediata, mede tempo restante quando aplicável e revalida antes da escrita. |
| 699–702 | new cria destino de log. send só escreve linha aceita. format valida pacote e formata threadtime com buffer reservado, conversão de texto e custo linear nos bytes. month_and_day converte dias no calendário sem I/O. |

Suplementos associados. write_read percorre comandos com contagem consumida
e trace condicional. submit_parcel valida limites antes dos dois buffers,
decodifica offsets e solta a tabela antes do broker. Evitar fundir bytes
externos com palavras nativas sem prova de alinhamento e ordem. control de
epoll separa ABI de instalação da inscrição. read_pipe faz a cópia de volta,
try_write_pipe resolve a ponta antes de escrever e always_ready trata a
prontidão sem consulta ao host.

**Consumidores e arquitetura.** Cypher confirmou ioctl → write_read →
receive_parcel, submit_parcel e refused_reply, write_one → try_write e
syscall → esperas. A consulta de impacto de wait perdeu 19 sítios homônimos
por tipagem, sem concluir que todos chamam epoll. A de attach não resolveu
o uso em Epoll::control, confirmado na fonte. A relação é local ao contrato
Linux, sem criar registro de Core, mecanismo QGK ou opção de Settings.

**Otimização e prova.** Em `python3 -B -m unittest tests.reconstrucao.linux_wakeup`,
o contador FRESH registrou duas alocações novas na primeira entrada original
(`run-20261230-161346.1jWMY2QV`). Após escrever os dígitos direto no vetor,
o piloto confirmou uma para cada nome e conteúdo idêntico nos três casos
(`run-20261230-161353.uPV9nLSu`). Não mede realloc, duração, disputa nem
atividade do bloqueador. Prova nativa e relatório incremental pendentes.

### Memória, publicação e sinais · linux 703–848

Leitura estática por posição na fila, com agregação de chamadas dos corpos
atuais pelo Context Mode. Os nomes e linhas originais permanecem na fila.
As estimativas abaixo descrevem custo de código e pontos de espera.

| Posições | Decisão por operação |
|---|---|
| 703–706 | read_with prende SPACE na validação e cópia integral. publish_image verifica ordenação e entrada antes de agrupar páginas de código. image_pages particiona por endereço. protect_image preserva verificações de proteção efetiva, com diagnóstico sob trace. |
| 707–711 | host relata falha e devolve Pending. new inicia o espaço. check_art_address_space ativa o controle correspondente. gaps particiona e percorre intervalos, outside só consulta o host nas lacunas. |
| 712–718 | binder_receiver_at verifica intervalo, identidade do arquivo e backing. copy_encoded_string delega a cópia paginada. mapping_at particiona, owns_page ainda consulta a imagem. shared_file_word classifica a origem, atomic_word verifica acesso e private_file_word discrimina o caso privado. Não reutilizar uma resposta entre mudanças do mapa. |
| 719–721 | new retém cópia para observação. initial_sp filtra o valor inicial. virtual_size soma intervalos. Não publicar referências vivas fora de SPACE. |
| 722–727 | Drop reduz o contador do pin compartilhado e remove a última entrada. pin_shared_wait incrementa a chave para futex. pin_stack acrescenta intervalo, unpin_stack filtra, stack_conflicts testa sobreposição e unpin_thread_mapping procura e remove na sequência ordenada. |
| 728–732 | materialize_array limita o trecho e altera proteção, materialize_header distingue cabeçalho, msync_probe valida faixa e backing antes de sincronizar. page_align arredonda com overflow verificado. data_protection converte a máscara. |
| 733–734 | mprotect chama seal_code_copy para ler, recortar, selar e publicar código. running_code compara páginas e fonte antes de reusar código. Custo por byte e página necessário para W^X e identidade. |
| 735–744 | publish_image encaminha sob SPACE. fmt escreve razão. start_bootstrap_timer registra marco e instante. set_trace e trace_enabled usam atômico. inherit_streams trava FILES. prepare_signals inicializa worker. set_guest_name extrai basename, set_guest_cwd valida pelo runtime, check_art_address_space encaminha sob guarda. |
| 745–752 | signal_fixture registra código. Os três admit_binder de bootstrap, contexto e remoto separam admissão, domínio local e remoto. grant_binder_fixture_file concede arquivo explícito. Os dois attach de propriedades distinguem endpoint e cliente. A fixture service_manager exige política e notificação. |
| 753–758 | observe_visual_files ativa observação sob FILES. admit_package_code acumula imagens. package_code mede leitura, verifica e transforma segmentos. code_segment converte tamanhos. neighbor_image lê bytes, identifica executáveis e calcula identidade. publish_library_code encaminha publicação tardia. Não fundir leituras de origens distintas. |
| 759–764 | publish_readonly_file encaminha publicação simples. Propriedades de pacotes e política de instalação validam servidor, acesso inicial e arquivo regular de leitura. grant_platform_framework é concessão própria. publish_private_observed_file e publish_private_system_directory separam arquivo observado e diretório. |
| 765–772 | Estado privado de tela e de pacotes converge em grant_system_state com perfis diferentes. Estado de servidor, raiz de dispositivo, energia do EventHub, volume, índice de busca e recuperação permanecem concessões explícitas sob FILES. |
| 773–779 | grant_probe_display filtra identidade. admit_log instala saída. grant_network cria configuração. grant_neighbor_code delega autorização de imagem vizinha. App data e armazenamento compartilhado mantêm raízes distintas. publish_probe_cache conserva escopo do probe. |
| 780–784 | grant_shared_memory lê identidade, rebobina e publica o dispositivo. grant_private_user_records delega registros. Stream simples delega à variante com arquivos, que publica sob FILES. Listener tem publicação própria. |
| 785–792 | Publicação com dono, nó de imagem, imagem sem verificação, listagem, alias, filesystem e RELRO encaminham cada contrato sob FILES. effective_protection consulta a plataforma e converte erro só em falha. |
| 793–797 | read_only(flags), shared e measurement classificam acesso e tipo. info monta bytes por id. id fornece identidade. Custo limitado sem chamada ao broker. |
| 798–802 | new cria estado. writable combina compartilhamento e carga atômica. read_only do handle e stats_writer distinguem permissões. claim publica posse. Não confundir os dois read_only. |
| 803–809 | lock decodifica, solta FILES para consultar regras e reconfirma identidade. store passa pela escrita controlada. word lê a condição atômica. errno traduz erros. synchronize_stats é chamado no fechamento. project_absent_ip distingue ausência. control concentra comandos, autoridade system_server e chamadas de rede por geração. Cache de regras exigiria prova de invalidação. |
| 810–815 | set_cwd valida e termina com NUL. child_of_cwd valida componente e concatena caminho. deref limita nome no primeiro NUL. name usa TLS, process_name usa mutex, set_name limita bytes e só reflete a thread inicial no processo. |
| 816–823 | host_signal traduz sinal. load e store publicam ação. sigaction confere ABI, faixa executável e máscara. tgkill verifica processo e thread. own_signal restringe destino. kill distingue saída e sinal. sigtimedwait copia máscara e espera fora da cópia. Conservar diagnóstico de sinal e trace de espera. |
| 824–827 | sigaltstack verifica faixa, sobreposição e uso em curso. restore remove pin após restauração e aborta se falhar. detach protege encerramento. current_range lê intervalo local. |
| 828–835 | new da entrada inicializa limites. set publica a versão e os extremos. containing valida leitura. new da tabela inicia slots. vacant busca posição. put publica uma entrada. A operação de inclusão unitária só publica após sucesso. add_all confere capacidade do conjunto. |
| 836–841 | unmap calcula divisão, executa operação e restaura em erro. get procura intervalo. As três fachadas de inclusão unitária, add_codes e unmap_code centralizam a mutação. code_range consulta o estado publicado. Não colocar mutex no leitor de sinais. |
| 842–848 | inherited_mask lê TLS. initialize_inherited_mask instala máscara. host_mask e guest_mask percorrem sinais em sentidos opostos. sigprocmask valida cópia e atualiza host. worker prepara estado. deliver verifica ação, PC e pilha antes da entrega. |

Suplementos de produção em memória. read_control e write_control mantêm
validação e cópia na mesma guarda. Em mapping, overlaps_immutable_file,
overlapping, remove, clear_names, insert e mapped_prefix distinguem
localização, mutação e contiguidade. copy_string_bytes copia por página e
accessible trata overflow e proteção. residency, views, describe_range e
initial_stack_size pertencem à observação. pin_thread_mapping,
thread_position, check_thread_backing e check_unpinned protegem vínculos
da thread. madvise e name classificam conselhos e nomes. mmap e map separam
ABI e destino. map_shared_data, map_shared_memory e map_binder_receiver
exigem origens próprias. munmap, mremap e grow_anonymous mudam intervalos.
mprotect, late_code e seal_late_code mantêm selagem no dono Linux.
getcwd e thread_name completam a cópia para o runtime.

Cypher ligou read_with a read_control, pin_shared_wait a futex,
seal_code_copy a mprotect, add_codes a signal_fixture e publish_image,
as concessões de biblioteca e volume a launch, e synchronize_stats a
finish_close. Não apareceu justificativa para centralizar política no
Core ou introduzir serviço QGK. Sem alteração de capacidade ou prova de
desempenho nesta faixa. Conferência independente permanece necessária.

### Rede, supervisão e threads · linux 849–1000

| Posições | Operações e custos relevantes |
|---|---|
| 849–852 | app_network toma FILES, app_network_of reutiliza a guarda e app_grant filtra UID. create escolhe família, concessão e publicação. Manter a versão com guarda para evitar reentrada. |
| 853–856 | with_unix_name copia tamanho limitado e solta SPACE antes da operação. bind_uevent confere PID e troca estado. bind e connect separam Inet e Unix e soltam FILES antes das chamadas correspondentes. |
| 857–860 | connect_log atualiza estado, connect_local prepara par e oferece ao destino, connect_endpoint valida nome e rota antes de conectar. shutdown separa stream, pacotes e fila. Preservar o token contra troca de fd. |
| 861–864 | accept publica a ponta conectada. get_peer_name e get_own_name distinguem endereços e truncam no limite informado. listen delega ao transporte. |
| 865–869 | allowed restringe flags. buffer_of limita tamanho, copia dados e publica endereço. source projeta o par. destination interpreta e adota a conexão. message_of processa vetores e solta SPACE antes de transferir. |
| 870–874 | state protege estado, host resolve endpoint pronto, new cria estado padrão, named associa nome e only_v6 consulta opção. |
| 875–879 | bind e listen internos verificam estado, endereço e porta. join cria o par e oferece chegada. is_stream classifica. retain incrementa referência. |
| 880–884 | release fecha na última referência e notifica. adopt reaplica opções e substitui host. seen projeta IPv4 em IPv6, unspecified escolhe família e parse converte os campos de rede. |
| 885–890 | open cria transporte. connect tenta destino local ou host. settled conclui espera e lê erro. transfer usa condição e prazo com relógio em espera, netlink enfileira resposta e wait traduz prazo para poll. Separar custo de bloqueio do de cópia. |
| 891–898 | find e network consultam FILES. create delega a publish. address_bytes lê sob SPACE. connect, bind e listen de ABI separam busca de fd e chamadas internas homônimas. |
| 899–903 | accept materializa endpoint e publica fd. bound_address inspeciona vínculo. shutdown fecha direção selecionada. write_sized valida comprimento e destino, name projeta endereços antes de chamar a cópia. |
| 904–907 | setting converte opção. known delimita suporte. get_option serializa inclusive tempos. set_option valida e altera cache e opção nativa. Preservar ordem de erro e reaplicação em adopt. |
| 908–911 | places guarda vínculos locais. covers verifica família, overlaps distingue nome e endereço/porta e port seleciona a porta mutável. |
| 912–918 | listen limita backlog e estabelece notificação. ready obtém indicador. offer enfileira e sinaliza. close esvazia e acorda. queue centraliza trava. next_port inicia busca com entropia. cycle_from cobre o intervalo circular. |
| 919–923 | transport_error traduz errno. read_guest e write_guest tratam vazio e validam intervalo. read_u64 decodifica palavra. wait consulta uma ponta. |
| 924–926 | all reúne famílias, message escreve cabeçalho e corrige comprimento, attribute alinha a quatro bytes. Manter formato local ao netlink. |
| 927–934 | find clona ponta de pacotes. send delega a send_with_files, que trata espera e diagnóstico. receive repete apenas quando aplicável. receive_buffer confere destino, try_write testa a ponta e send_buffer lê origem. message valida vetores e direitos antes de publicar arquivos. |
| 935–942 | pair e received constroem pontas de origens distintas. pair_end delega a new, que inspeciona metadados e identidade de arquivos. property_service cria destino especializado, is_property_service distingue o contrato, send_property envia e as_fd só empresta. |
| 943 | vectors decodifica e filtra partes sob SPACE. Consumido pelo caminho de streams e process_vm_readv. Custo proporcional às entradas. |
| 944–947 | Supervisões de contexto Binder, display privado, prontidão e propriedades montam argumentos específicos antes do supervisor comum. Não mover política de fixture para o Core. |
| 948–951 | visual_product distingue produto, provisioning_roles escolhe funções, supervise_session_with_display delega à observada, que compõe modos e observação. |
| 952 | change valida autorização de servidor, nome e prefixo reservado antes do bloqueador. Preservado o prefixo do EventHub. |
| 953–957 | clone_process diagnostica modo fora do perfil. clone_bionic aloca TID, fixa memória, herda estado e sincroniza criação. As entradas externas de instalação, teardown e saída de frame controlam TLS e encerramento. |
| 958–963 | wake delega sob trava. cpu_ticks converte tempo da thread. attached_count usa carga atômica. tid consulta TLS. signal copia a chave e solta a guarda antes da plataforma. set_tid_address armazena destino. |
| 964–967 | Drop retira vínculos, desfaz pins e trata falha fatal. allocate_tid usa soma verificada. attach publica chave e trata falhas de herança. O invólucro de entrada estabelece identidade antes de chamar a operação. |
| 968–974 | boost, disk, latency e importance calculam política sem I/O. join compõe grupo, policy projeta a política efetiva e disk_request reutiliza pedido por thread. |
| 975–980 | settle aplica pedido no ponto de I/O. admitted verifica servidor. error encerra com diagnóstico. current resolve política. inherit aplica precedência na criação. retire revoga concessão. |
| 981–987 | policy(target) consulta thread. priority valida solicitante e limites. own_priority confirma ou revoga alteração. set_group e set_cpuset filtram admissão antes de change. reschedule atualiza pedido ou cancela o anterior. |
| 988–992 | getrandom valida destino e solicita entropia. parameters escreve política. process_vm_readv limita PID e percorre vetores. cpus consulta paralelismo. affinity limita e preenche máscara. |
| 993–996 | syscall seleciona contrato. is_stream verifica log sob FILES. sendfile valida e atualiza posição. advise restringe operação e consulta seek. Evitar um segundo roteador. |
| 997–1000 | uname preenche campos de tamanho fixo. getrlimit consulta inclusive pilha inicial sob guarda. write_result adquire SPACE e write_locked reutiliza guarda para validar e copiar. |

Suplementos. pair e app_refusal tratam criação e recusa. buffer, exchange
e message encaminham dados Inet. accept, bind e listening pertencem aos
vínculos locais. not_a_socket, route e look_up resolvem transporte.
has_read, read, message, receive_from, send_to, pair_io e pair_transfer
mantêm direção e destino. answer, interface e ask compõem netlink.
As opções externas encaminham get_option e set_option. authorizes, decode
e encode mantêm a verificação de direitos. write, read_parts, write_parts,
read_stdin e write_one distinguem vetor, entrada e escrita unitária.
wake_in, requeue, wake_positive e futex mantêm precedência na fila,
condição de espera e prazo. sysinfo e system_information separam cópia e
composição dos dados.

Cypher confirmou send_with_files a partir de send e message, look_up para
quatro consumidores, write_sized para cinco, clone_bionic a partir da
entrada externa e settle para gravação, sincronização, alocação e truncagem.
Não inferir ausência de uso a partir de arestas faltantes, em especial em
transfer e funções de mesmo nome. Diagnósticos em falhas de clone, saída e
política continuam distintos do relógio de espera. Nenhuma nova opção,
infraestrutura compartilhada ou validação nativa nesta faixa.

### Plano · arquivos 568–569

O nome de um manifesto ou bloco verity aloca texto hexadecimal e depois
concatena o prefixo num segundo vetor. Remover o codificador local e usar
shared::algorithms::digest::append_hex no destino reservado. Manter as
duas referências históricas em testes via adaptador. Não mudar shared.
O GitNexus aponta cinco consumidores diretos e 19 impactos até três saltos
para object_name, incluindo abertura, publicação e verificação.
Exigir byte a byte os dois prefixos e todos os valores de octeto, e uma
alocação nova para o nome. Reverter localmente em divergência. Sem mudar
o identificador, a medição, a ordem de publicação ou o formato persistido.

### Descritores e permissões · arquivos 160–325

| Posições | Operações, custo e limites |
|---|---|
| 160–164 | directory_records percorre e serializa entradas, getdents valida cópia sob SPACE. check confere conteúdo e versão da origem, read usa offset explícito. absolute rejeita componentes não canônicos. |
| 165–168 | publish_filesystem testa colisão e copia chave. filesystem_by_path consulta identidade. publish lê metadados e delega a publish_metadata, que valida tipo e caminho antes de inserir. |
| 169–175 | grant_platform_framework e publish_system verificam servidor. publish_system_unverified retém a origem para verificação posterior. unverified consulta e verified remove pendência. grant_image_listing controla exposição. publish_observed confere regularidade, vínculos e modo. |
| 176–182 | has_path consulta exata. has_descendant aloca prefixo com barra para duas buscas ordenadas. Começar pelo nome nu confundiria irmãos lexicais. alias valida colisões, by_path consulta a tabela, link trata o prefixo, publish_relro registra faixa. framework_snapshot verifica tamanho, dono e conteúdo. |
| 183–188 | private_reader distingue regular e selado. shareable clona recurso permitido, shareable_refusal explica a recusa. writable_document verifica destino. pipe_end e pipe_wake retornam referências compartilhadas diferentes. |
| 189–197 | materialize renderiza proc sob demanda. character_device e proc_node classificam. resolve_io delega a io_file. mapping_source discrimina origem e grants. available calcula disponibilidade, seek altera cursor e read consome segundo a origem. Não materializar proc durante simples classificação. |
| 198–204 | open_uevent exige domínio e examina unicidade, uevent consulta. publish_unconnected_unix instala estado inicial e unconnected_unix o procura. set_property_endpoint e set_property_client registram lados distintos, property_client recupera o cliente. |
| 205–212 | unix_connect_token captura referência, connection_entry reconfirma identidade. connect_packets muda estado. publish_packet_pair e publish_stream_pair delegam a publish_socket_pair, que fecha a primeira ponta em falha. publish_stream e publish_input_channel distinguem tipos. |
| 213–222 | publish_socket adia formação do nome para place. unix_packets clona a ponta. connect_stream_endpoint e become_server consomem o estado admissível. Publicação e busca de observer, timer e epoll preservam tipo e vida por Arc. |
| 223–228 | open_stats_barrier filtra servidor. publish_network_config valida modo. network_config busca handle. claim_network_writer percorre referências e compara identidade. publish_event_counter e event_counter publicam e obtêm o contador. |
| 229–236 | grant_shared_memory exige admissão única. open_shared_memory cria região. publish_region e shared_memory separam alocação e consulta. admits_binder_path filtra acesso, open_binder reserva fd e instala estado. open e open_proc escolhem a origem antes de open_inner. |
| 237–245 | admit_neighbor_library interpreta segmentos. publish_late_code registra origem. fetch_neighbor_code confere identificação e copia somente a solicitação permitida. Publicação Unix, Inet, stream e listener e buscas correspondentes mantêm variantes distintas. |
| 246–254 | transferable_file filtra recurso. grant_binder_file fixa arquivo de leitura e binder_file compara identidade. publish_transferred reserva a lista e reverte publicação parcial. publish_document e publish_shared verificam flags e tipo. publish_pipe, publish_pipe_end e publish_event_pipe_end compartilham instalação com fechamento em falha. |
| 255–259 | is_list, settled_mode e creation_label projetam política da lista de pacotes. grant_package_files valida acesso inicial. chown_private separa volume e arquivo privado. |
| 260–263 | private_remove valida escopo e descendentes, private_rename verifica ambos os nomes. sync_private_file e private_write tentam volume antes do caminho privado. Não retirar a segunda autorização após resolução. |
| 264–272 | accepts e enumerated distinguem filtro e enumeração. errno traduz erro. grants_directory_watch valida diretório enumerado. device_root_inode consulta raiz. excludes_private_name e private_child verificam nome e pai. notify_parent encaminha mudança. owned_cache_dir identifica cache do dono. |
| 273–278 | grant_eventhub_power e grant_device_root requerem domínio de diretório. publish_system_directory confere caminho. grant_server_state e grant_system_state distinguem perfis. publish_directory autoriza antes de instalar. |
| 279–283 | authorize_directory consulta acesso inicial usando server_directory_domain. place_directory valida metadados e colisão. private_open separa pai e filho, open_private_file verifica permissões e materializa o arquivo. |
| 284–290 | names fornece nomes do registro, record procura correspondência, recovered_by escolhe restauração e record_names filtra o prefixo. is_sealed, private_regular e public_in_system classificam exposições distintas. |
| 291–298 | grant_user_records confere domínio e restaura ambiente. restore_package_records recupera nomes. seal_restored chama seal. dup_record usa next_fd_from, publish_duplicate mantém referência Inet. verity_capable confere elegibilidade e record_path identifica registro. |
| 299–305 | chmod_private confere modo permitido. enable_verity exige regularidade e origem. nonblocking, selinux_access, creation_label_owner e is_file consultam estado. pollable resolve a ponta que deve sobreviver à espera. |
| 306–314 | directory_child valida diretório e componente. in_apk_stage distingue estágio. resource e readable distinguem existência e leitura. set_fd_flags e fcntl operam no fd. set_status_flags coordena alterações nativas e pipe. unlink remove inscrições epoll e libera travas. close traduz o resultado. |
| 315–325 | mount, refusal e parent delimitam recusa. plain normaliza apenas formas admissíveis. unowned verifica dono, opens_for_writing classifica intenção. unowned_entry distingue projeção e diretório. unowned_change e refuse verificam o pai. unowned_rename trata os dois lados. app_owner consulta a identidade visível. |

Suplementos. read_source resolve transporte antes da leitura e open_inner
centraliza a decisão de abertura. place escolhe fd antes de construir nome,
place_transaction preserva a transação. restore, snapshot e verified_view
distinguem recuperação, cópia e validação. dup_over chama duplicate antes
de desvincular o alvo. sendfile e update_open_inode distinguem transferência
e atualização de referências. GitNexus confirmou nove origens de place,
três de next_fd_from e private_open → open_private_file. Não resolveu
has_descendant, verificado em unowned_entry e private_remove na fonte.

### Volumes, publicação e recuperação · arquivos 326–468

| Posições | Revisão de operações e dependências |
|---|---|
| 326–334 | system e app definem credenciais. member consulta associação. directory identifica dispositivo. into_iter expõe entradas. filesystem consulta espaço e relata falha. deref resolve posse. is_directory e class derivam tipo. |
| 335–342 | status projeta atributos. host converte erro. settle aplica política de I/O. require consulta e memoriza autorização, permit combina identidade e associação. identity verifica metadados, enter autoriza travessia. split_last separa nome. |
| 343–349 | in_volume, in_shared_storage e unlinked distinguem origem e vínculo. volume_listing escolhe projeção. volume_status combina metadados e dono. publish_probe_cache confere domínio e pacote. has_data_volume consulta concessão. |
| 350–355 | grant_volume e grant_app_data validam perfis distintos. attach_app_volume forma raiz. attach_volume verifica diretório e modo. volume_file resolve recurso. data_mapping exige arquivo e concessão compatíveis. |
| 356–363 | volume_sync aplica settle antes de sincronizar. volume_write preserva cursor e append. volume_allocate limita extensão. has_app_volume distingue perfil. volume_truncate valida restrições. volume_lock verifica conflitos. volume_rewind reinicia listagem e listed filtra nomes removidos. |
| 364–372 | change, release e may_create exigem autorização da mudança. newborn deriva identidade. user_serial restringe criação. set_times e set_mode validam alvo. shown_label forma o valor de saída e may_set_attributes aplica a permissão. |
| 373–379 | remove e rename resolvem pais e identidade antes da mutação. watched percorre observadores. volume_key usa dispositivo e inode. volume_notify_parent e volume_notify_name notificam por escopo. volume_closed considera desvinculação. |
| 380–387 | volume_followed abre alvo observado. volume_unlinked notifica e esquece. volume_forget verifica referências restantes. volume_attributes_changed informa mudança. volume_user_serial controla contexto. volume_set_times e volume_set_open_times separam caminho e fd. volume_set_mode resolve destino. |
| 388–391 | volume_remove captura chave observada. volume_link verifica situação do destino. volume_rename separa origens e notificações. volume_set_open_mode exige arquivo e perfil compatíveis. |
| 392–400 | resolve e beyond_passage delimitam alcance. parent_below percorre componentes. descend abre um diretório por etapa. find verifica entrada e identidade. open_found aplica acesso. open distingue criação e abertura. status e access preservam permissões diferentes. |
| 401–408 | external_storage reconhece prefixos. package_directory e suffix validam caracteres. scoped filtra componentes. is_root trata barra final. inode consulta identidade. file_access deriva modo e open_host escolhe append ou abertura normal. |
| 409–418 | bind_system_sync fixa diretórios. volume_at escolhe escopo. volume_open reserva fd e abre no escopo resolvido. data_lookup trata caminho relativo. volume_status e volume_access encaminham ao alvo. volume_filesystem, volume_of e filesystem_of ligam origem e estatísticas. volume_watch verifica o alvo antes de expor a chave. |
| 419–425 | publish controla publicação e descarte. make_directory e create_file autorizam o novo objeto. apk_tree_child e published_apk_entry restringem nomes. volume_make_directory confere identidade. apk_child_status consulta estágio autorizado. |
| 426–433 | label_apk_stage valida nome e estado. apk_label consulta permissões. apk_snapshot confere arquivo do estágio. writable_stage restringe escrita. volume_label e volume_open_label separam caminho e handle. volume_set_open_owner verifica dono. allocate_stage reserva espaço sem truncar. |
| 434–440 | header_size e vector_limit definem formato. array e bitmap calculam extensões alinhadas. trie_file reconhece constituintes. writer obtém concessão e admits limita os nomes. |
| 441–445 | allow_resize percorre vínculos ativos e compara inode. pin remove referências vencidas e registra vínculo fraco. index_lease verifica arquivo e coordena processos. app_writer reutiliza concessão viva, resize_guard identifica arquivo sujeito à proteção. |
| 446–453 | app_index valida nome e extensão e pode diagnosticar. interrupt_recovery_frame é controle de interrupção. grant_recovery_index e grant_search_index são distintos. recovery_mapping confere mapeamento e trace. resized_search_array e written_search_header atualizam limites. release_recovery_locks libera no fechamento. |
| 454–461 | identity e created_label derivam identidade compartilhada. resolve limita prefixo e usuário. above_user distingue níveis. everything consulta autorização e reach aplica passagem. grant_shared_storage valida domínio e attach_shared_storage verifica raiz. |
| 462–468 | Apoio de teste. new cria diretório temporário, session instala volumes, access prepara credencial, Drop remove diretório, open exercita abertura, watch associa observação e observed cria observador. Não atribuir a custo de produção. |

Suplementos observed e on_volume verificam alcance e resolução. Os três
attach_test de volume pertencem à preparação de testes. Cypher confirmou
seis operações sobre volume_file e quatro sobre attach_volume, incluindo
as de laboratório. Manter regras de projeção e recuperação no contrato
Linux, sem generalizar um registro de concessões em Core.

### Eventos, metadados e integridade · arquivos 469–611

| Posições | Revisão de operações e dependências |
|---|---|
| 469–475 | as_fd empresta a ponta. empty cria pipe. mark_every_write ativa marcador. read serializa contador. take e add coordenam valor, marcador, espera e notificação. errno traduz falha de I/O. |
| 476–479 | create instala valor inicial e publica fd. try_write solta FILES antes de escrever. wait_read consome antes da cópia. write solta SPACE antes da adição potencialmente bloqueante. |
| 480–486 | available grava quantidade. private_unlink registra trace condicional. new_link e private_rename separam volume e recusa. private_write limita bytes e resolve documento. write_document confere posição e tamanho. truncate trata documento e volume. |
| 487–491 | record_lock copia ABI e consulta volume. decode_lock valida campos e encode_lock monta resposta. app_attributes verifica perfil e nome. lgetxattr consulta rótulo e copia resultado. |
| 492–497 | explicit_times converte tempos com aritmética verificada. system_file_owner resolve dono. readonly_system_directory controla metadados e trace. in_volume consulta recurso. fstatfs e statfs obtêm projeção antes de escrever. |
| 498–504 | fstatat escolhe fd, estágio ou caminho. write_stat e write_status convergem em stat_bytes. with_path lê trechos limitados. openat solta guarda para verificar origem pendente. faccessat aplica perfil antes da resposta. |
| 505–511 | name_len alinha nome. len soma registro. serialize preenche bytes e padding. as_fd empresta ponta. new cria pipe. add do observador verifica duplicação e id. watches_device_root reconhece raiz. |
| 512–518 | enqueue preserva marca de prontidão e coalescência. notify distingue alteração própria. enqueue_for seleciona máscara e copia nome. watching e outside consultam estado. follow instala observação externa e relata falha. collect_outside encaminha eventos. |
| 519–525 | forget remove identidade. remove do observador localiza id e comunica remoção. available soma bytes. read serializa registros inteiros e atualiza marcador. create, add e remove externos resolvem fd e caminho para chamar o observador. |
| 526–529 | seen identifica entrada. follow externo limita referências e captura nomes. forget remove chave. own_change atualiza somente o snapshot correspondente. |
| 530–535 | at classifica nó proc. path distingue nome emprestado de dinâmico. metadata monta registro. render e render_memory geram dados sob demanda. gzip_stored produz representação limitada pelo tamanho. |
| 536–541 | cpu_list formata faixa. stat usa pilha, threads e espaço virtual. task_stat valida identificador. task consulta ticks. stat_line serializa campos e maps percorre vistas. Custo linear na saída. |
| 542–546 | enable ativa por chave. group classifica caminho. record externo filtra coleta e record interno soma atômicos. sample lê contadores para diagnóstico. |
| 547–554 | index constrói mapa de arquivos. enable inicializa uma vez. start_open captura instante opcional, opened acumula tempo, record observa acesso. totals agrega, jar_summary resume e unused_libraries emite identificadores. Não somar amostragem e tempo integral. |
| 555–560 | as_fd expõe timer. read consome expiração e avança. create valida relógio. duration_nanos verifica overflow. set_time copia e valida parâmetros. now consulta fonte do host. |
| 561–564 | program arma ou cancela sob trava. advance atualiza período. elapsed calcula expirações com saturação. get_time devolve intervalo e restante. |
| 565–572 | block_hash preenche bloco. invalid padroniza erro, valid_name filtra caminho. hex só adapta testes e object_name escreve no destino. encode serializa registros, field avança entrada verificada e fixed converte tamanho. |
| 573–579 | acquire verifica âncoras e identidade. vacant seleciona destino livre. create publica geração inicial. identity devolve identidade. install_object trata publicação ou objeto existente. check valida estado. seal mede antes de instalar. |
| 580–586 | replace delega substituição e retirada. change_name valida e publica conjunto atualizado. records itera registros. check_replicas confere consistência, has_only_backup detecta recuperação. replace_replicas valida antes de substituir. read exige verified. |
| 587–594 | of interpreta dispositivo, at resolve nome e metadata forma bytes. as_fd escolhe ponta. finish_close sincroniza estatísticas ou libera Inet. new inicializa tabela. filesystem resolve recurso e observe_visual_files habilita coleta. |
| 595–602 | inherit_streams instala entradas herdadas. has_log, log_socket e is_stream distinguem destino. admit_binder habilita acesso, attach_binder_domain fixa domínio, set_binder_notification instala notificação e binder_domain clona referência. |
| 603–611 | guest_uid resolve identidade. binder_admitted e eventhub_power consultam concessões. binder_thread_exit percorre entradas Binder. binder clona referência. notify_file escolhe nome, notify_observers percorre inscritos. next_fd delega a next_fd_from, que percorre sequência ocupada com incremento verificado. |

Suplementos. read_whole e read separam cópia limitada e roteamento.
user_serial, lsetxattr e copy_attribute mantêm limites de nomes e dados.
utimensat interpreta tempos, fstat consulta recurso e write_filesystem
publica projeção. readlinkat, write_stat_bytes, statx_record e enable_verity
validam memória para cada ABI. names, contains_file e collect mantêm
snapshot externo. sample agrega observação visual. measure percorre blocos,
decode valida manifesto, create_replicas e open estabelecem geração, commit
instala conteúdo e cabeça, verified relê e compara, replace_and_retire
preserva o vínculo de referências existentes. Cypher ligou install_object
a commit e seal e write_status a fstat e fstatat.

**Prova de nomes.** O piloto tests.reconstrucao.linux_verity_name encontrou
duas alocações novas no primeiro caso em `run-20261230-161908.r6gs1gt7`.
Em `run-20261230-161920.YB14MIrS`, uma por nome para ambos os prefixos
e 256 valores de octeto distribuídos em oito blocos. O piloto precede o
ajuste final das fixtures. Na posição 568, o adaptador hex sob
`#[cfg(test)]` delega a digest_hex e devolve bytes com into_bytes.
O coordenador restaurou as duas chamadas históricas de teste após
divergência no inventário. Em produção, object_name usa append_hex
diretamente. As funções compartilhadas não mudaram. O grafo anterior via dois
consumidores diretos de hex e perdeu uma asserção do teste. A fonte
confirmou os três usos.

## Revisão individual

Frequência estimada pela estrutura das chamadas, sem amostragem de sessão. Nenhuma inferência de tempo de boot, RSS ou ganho por escalonamento.

|Linha|Método|Consumidor e decisão|
|---|---|---|
|621|device_path|grant_shared_memory na concessão do dispositivo. Remover no máximo um LF, validar antes de concatenar. A identidade de boot não exige versão 4.|
|622|pages|Usado na recepção, pin e view. Arredondamento verificado com sentinela zero em overflow. Compartilhar o resultado das duas sondagens gráficas.|
|623|settings_array|Chamado em view, settings_reader e received_settings. Formato comum ao dispositivo. Tamanho exato, versão 4 e variante 8 a b permanecem locais.|
|624|Region::new|Inicializar uma região sem descritores, sem memória até o primeiro mapeamento. Mutex por objeto.|
|625|Region::state|Aquisição do mutex em cada leitura e transição. Preservar tratamento de envenenamento existente, sem novo lock ou evento dentro da seção crítica.|
|626|is_bitmap|Consultar nome e ausência de layout gráfico sob a mesma guarda. A fonte confirmou a chamada indireta em binder/submission.rs, submit_parcel, não resolvida pelo grafo.|
|627|profile|Uma sondagem por tentativa de exportar estatísticas gráficas. Rejeitar sinal e prefixo zero antes do parse decimal, sem materializar uma segunda string ao segurar o mutex.|
|628|received_profile|receive_parcel valida PID local antes do arquivo gravável, mantendo tamanho e máscara originais.|
|629|settings_reader|Entregar cópia fixa do nome e referência ao leitor somente sob máscara de leitura e nome aceito.|
|630|received_settings|Validar o nome recebido antes de alocar o vetor e construir a visão com received.|
|631|font_map|Validar máscara e nome, clonar apenas a referência ao leitor existente.|
|632|received_graphics|receive_parcel valida tamanho e sonda gravador e leitor na ordem original. Publicar apenas após os dois aceites. Não transferir crédito em separado.|

## Indicadores

- Métodos · 12 posições da fila congelada examinadas, sem declarar 12 inéditas.
- Custo · `Q9SYu3DP` mediu uma alocação nova em profile com PID máximo, `pQnB0ITd` mediu zero. O cálculo de páginas da recepção gráfica passa de dois locais a um. Não há prova de ganho de tempo de parede.
- Duplicações · Uma regra de forma UUID em vez de duas. O teste `imvdDYV8` exigiu ainda uma regra comum do dígito minúsculo para digest e UUID.
- Core · `core/foundation/identity.rs` recebe a representação canônica, sem I/O, política do dispositivo ou classificação de permissões.
- QGK · Nenhuma nova decisão de ciclo de vida, transferência ou admissão.
- Consumidores · device_path e settings_array usam uuid_text. O validador delega cada campo a hex_text. A versão, a variante e os requisitos dos canais continuam com os donos. submit_parcel também usa settings_reader, profile e font_map conforme canal e sentido do envio.
- Instrumentação · O piloto conta alocações no reconhecimento do perfil em memória. Evitar relógio e escrita a cada leitura da região sob mutex. A contagem por sessão e o custo do trace em tráfego Binder continuam sem medição.
- Validação · Em `pQnB0ITd` passaram os cinco testes iniciais. O piloto de concessão preservou uma alocação para cada formato aceito e nenhuma para cada um dos cinco recusados. O teste de perfil usa arquivo privado de laboratório. A extração intermediária do predicado de dígito mudou o corpo congelado de hex_text em `BbdpIGkI`. A solução final mantém esse corpo intacto e reusa a regra nos cinco campos. O custo temporal da segmentação permanece sem medição.

O recibo final `7NazaCIu` registrou 29 aprovações em 30 casos. Apenas package_admission.test_data falhou. O valor observado `a433e37b` diverge do esperado `e1f6cfe3`. Os controles isolados com git archive confirmaram o mesmo resultado em `372f016a` (`X49RqxiR`) e `51d083ba` (`cwJuDfks`), anterior à alteração de ashmem. Em `38a23f56` ambas as verificações de pacote passaram (`wTkKYRDe`). As três cópias foram removidas depois de confirmar que continuavam idênticas aos arquivos Git. Mantidas as provas brutas e os hashes congelados. rustfmt aprovado em `PrYUgULB`.

Reprodução com python3 -B -m unittest nos módulos tests.reconstrucao.{boot_identity,linux_memory,identity_text,manifest_cost,container_digest,open_reservation,package_admission,admission_cost,json_reader}, expandidos individualmente. O coordenador integra a prova nativa, a verificação incremental e a atualização dos índices. Pendentes revisão independente, validação integrada e M00.

Investigação pelo Context Mode, grafo GitNexus e comparação de consumidores. A skill externa foi lida por trecho filtrado após recusa de caminho externo pelo Context Mode. Estado Git e estatística por daily. O checkpoint histórico foi retomado na linha 633, graphics_credit.

## Plano · 30/12/2026

Fila original `wave2/linux.queue.tsv`, cabeçalho na linha 1, SHA-256 conferido no arquivo local. O trecho começa em `src/subsystems/linux/ashmem.rs`, de device_path a received_graphics. A revisão parte de `372f016a`, grafo `2f965ade`, com conferência de fonte. Não alterar fila nem creditar revisitas.

- Mover a forma canônica do UUID ASCII minúsculo de device_path e settings_array para core/foundation/identity. Manter no Linux a remoção de um LF no boot, os 4096 bytes e a versão e variante do nome de configurações. O sysctl aceita caixa mista, exige NUL e rejeita zero na conversão binária. Manter seu decodificador especializado.
- Remover a alocação de texto do PID durante profile sob mutex. Preservar a identidade decimal canônica, tamanho 584, máscara e vínculo com a memória. Reutilizar o arredondamento de páginas em received_graphics sem dispensar nenhuma das duas validações de descritor.
- Validar com pilotos de grant, UUID e perfil em tests/reconstrucao/boot_identity.py e controles linux_memory. Exigir zero alocações no reconhecimento do perfil em memória, rejeição de sinais, zero, prefixo zero, excesso, caixa e separadores inválidos. Encaminhar o teste nativo de ashmem ao coordenador. Reverter consumidores e validador juntos em caso de divergência. Sem nova opção ou alteração de contrato Android.
