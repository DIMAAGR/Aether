# AET-241 · tabela de descritores em duas origens

## Proveniência e escopo

Leitura de `src/subsystems/linux/descriptors/mod.rs` nas duas versões. Referências numéricas abaixo seguem **W**, inclusive no roteiro dos métodos. Em **H**, para qualquer definição a partir da linha W63, subtrair três do início. Depois da asserção exclusiva W2567, subtrair quatro para o trecho final. Arquivos auxiliares são indicados relativamente a `src/subsystems/linux/`. Não houve edição de produto, execução de testes, compilação, alteração de índice ou decisão de incorporar o trabalho local.

| Origem | Linhas | Bytes | SHA-256 |
|---|---:|---:|---|
| H · Git 1ad2897c | 2571 | 95994 | `8d6378caceeb89f6e2daf1600ee4bc34475bcbc5e3724122ae6d578904a35480` |
| W · arquivo local com alterações do mantenedor | 2575 | 96216 | `0749c6aa9d1c5a0e180b182faa1d4e7d200de81cf19ea010edaf096ff657f418` |

A comparação das fontes mostra quatro operações em três regiões, seis linhas adicionadas e duas retiradas. Os inícios de 109 funções de produção são comuns por nome. **108 corpos são idênticos**. Há 11 provas locais em cada origem, dez com corpo idêntico. O inventário local de chamadas de 96.216 bytes corresponde a W em tamanho e posições. Conta 109 funções de produção, 964 sítios de chamada, 39 grupos de repetição sintática e 25 macros opacas. Não são contagens de execução. A consulta do ledger não encontrou linha para este arquivo na revisão consultada. A numeração ou hash local não deve ser aplicada automaticamente a H.

| Origem | Diferença | Consequência |
|---|---|---|
| W32–34 | Introdução comentada de O_NOCTTY, 0o400 | Bit referente à abertura. Sem terminal controlador neste perfil. |
| H1152 → W1155 | open_inner inclui o bit em SUPPORTED | H recusa o bit como fora de perfil na rota ordinária. W aceita o bit nessa etapa. Ambos constroem status_flags sem o bit. |
| H2560 → W2563 e W2567 | openat_nonblock_on_readonly_export_matches_linux passa o bit e verifica ausência em F_GETFL | A prova de H exercita NONBLOCK e CLOEXEC sem NOCTTY. A de W muda a entrada e acrescenta uma asserção. Preservar ambas em suas origens, sem reescrever legado. |

[open(2)](https://man7.org/linux/man-pages/man2/open.2.html) separa flags da abertura das de estado. É a distinção relevante. O efeito local excede o caminho da prova porque open_inner também recebe procfs, contexto SELinux, dispositivos e O_PATH. Ambas já limpam 0o400 para null sem O_PATH em W1161–1165. As recusas de escrita ordinária precedem SUPPORTED nas duas. A checagem específica de Binder, ashmem, attr/fscreate, SELinux access e as rotas de volume e privado não ganham automaticamente a nova permissão. Em particular, volume.rs:1216–1252 tem máscara própria e private_directory.rs:407–415 delega O_PATH, mas valida separadamente a abertura privada comum.

A sequência efetiva começa em dispatch.rs:338 → file_syscalls.rs:439–481. A verificação de conteúdo pendente solta FILES e volta a adquiri-lo. Depois vêm procfs, null, volume, política de mutação sem dono, diretório privado e fallback da tabela. Não projetar o teste direto de Descriptors::open em todas essas rotas. Testar em matrizes separadas H/W os bits isolados, combinados, modo de acesso, link, diretório, O_PATH, credencial ausente e erro de integridade. Um mesmo corpo, como open, pode atingir resultados diferentes por delegação.

## Roteiro nominal comum

As decisões a seguir valem para H e W salvo a entrada das flags explicitada acima. Manter significa preservar a operação e sua posição no fluxo. Candidatos têm plano abaixo, sem classificação de melhoria comprovada.

### Estado inicial, identidade e Binder

| Métodos W | Consumidores, custo e decisão |
|---|---|
| NeighborNode::of 63 | fetch_neighbor_code reconhece apenas base, dois níveis de biblioteca e nome .so único. Os três next avançam componentes distintos. Não aceitar caminhos do host nem expandir o formato. |
| CharacterDevice::at 94, metadata 102 | file_syscalls.rs:459,532 e open. Identificação exata de null e urandom. Metadados de 128 bytes, major/minor e campos de larguras distintas. Chamadas to_le_bytes por campo não são cópias equivalentes. |
| PollDescriptor::as_fd 167 | fd_events e epoll usam FD emprestado do objeto retido. Os braços são mutuamente exclusivos, sem transferência de posse. |
| Descriptor::finish_close 231 | dispatch.rs:315,346 e sockets/inet/mod.rs:681. Depois de retirar o número, sincroniza StatsBarrier ou chama release de Inet. Pode executar IPC e liberar recursos, portanto manter fora de FILES. |
| Descriptors::new 246 | Inicializa por tabela mapas vazios de finalidades distintas. Oito construções BTreeMap::new não representam oito índices idênticos preenchidos. Não criar novos mapas sem demanda. |
| filesystem 280, observe_visual_files 295 | file_syscalls.rs:573 prioriza a identidade do volume e depois a projeção por nome. Diferenciar FD ausente de referência sem metadados. linux/mod.rs:543 alimenta o coletor com chaves exportadas, sem varrer o host. |
| inherit_streams 299, has_log 337, log_socket 342, is_stream 349 | linux/mod.rs:97, sockets/endpoints.rs:187, dispatch.rs:482 e streams.rs:27–40. Herdar acesso, append e nonblocking, fixar log só para stderr e offset autorizado. Log exige token marcado, stream exige Content::File e nome projetado. Não inferir identidade do inteiro. |
| admit_binder 356, attach_binder_domain 360, set_binder_notification 369 | linux/mod.rs:139,156,169,532–533. Capacidade de bootstrap distinta de domínio admitido. Segundo domínio recusado. Notificação retida por Arc no processo. |
| binder_domain 373, guest_uid 377, binder_admitted 383, eventhub_power 387 | epoll.rs:125–127, dispatch.rs:205,452,459, binder.rs:83 e procfs.rs:44. A cópia Arc sobreviverá à trava quando exigido. A leitura de UID por referência não concede domínio. Não inferir autenticação de um bit. |
| binder_thread_exit 391, binder 401 | binder.rs:23,81. Saída visita todos os abertos sob a trava e serializa a retirada por OpenFile. Não descartar limpeza por resultado de consulta anterior. Um índice auxiliar só com evidência de pressão e invalidação no fechamento. |
| open_uevent 410, uevent 429 | sockets/endpoints.rs:147,269, fd_events.rs:312. SystemServer antes da unicidade, busca linear antes de EMFILE. O estado é novo na reutilização. Não trocar por bool global. |

### Conexões, observadores e eventos

| Métodos W | Consumidores, custo e decisão |
|---|---|
| publish_unconnected_unix 436, unconnected_unix 455 | sockets/endpoints.rs:192,206,287 e fd_events.rs:325. Inicializam token e flags. Há construção equivalente à de publish_socket, mas a falha de next_fd hoje antecede a alocação do token. |
| set_property_endpoint 462, set_property_client 466, property_client 473 | linux/mod.rs:189,513 e sockets/endpoints.rs:489. Endpoint preexistente tem precedência sobre o cliente. Nenhum consumo antes da validação da conexão. |
| unix_connect_token 483, connect_packets 495, connect_stream_endpoint 580, become_server 609 | sockets/endpoints.rs:308–312,366–383,410–487. Após liberar FILES para a operação, confirmar identidade do Arc original. A consulta inicial e a confirmação não são redundantes. A confirmação interna clona Arc e busca novamente a entrada para substituir. Candidato D4. Os dois connects recusam shutdown. become_server não faz esse teste neste corpo. |
| publish_packet_pair 518, publish_stream_pair 526, publish_socket_pair 534 | binder.rs:882, sockets/endpoints.rs:41–57. Publicar em ordem, fechar o primeiro se faltar espaço para o segundo e consumir recursos não publicados. Candidato D5. |
| publish_stream 546, publish_input_channel 550, publish_socket 554, unix_packets 570 | binder.rs:601,919,932, sockets/inet/mod.rs:668 e sockets/packets.rs:25. Entrada do canal exige CLOEXEC e NONBLOCK. Nome socket sintético, acesso 2 e leitura do modo de espera junto à aquisição. |
| publish_observer 626, observer 645, notify_file 652, notify_observers 681 | inotify.rs:408,419,472, file_syscalls.rs:873, private_directory.rs:373,518,721 e volume.rs:1409,1451. Separar EBADF e EINVAL. Excluir O_PATH, verificar identidade atual antes do aviso ao pai, manter ISDIR e aviso pelo inode. Cada evento pode visitar a tabela toda, inclusive sem observador. Candidato D6. |
| publish_timer 689, timer 708, publish_epoll 715, epoll 731 | timerfd.rs:108,130,249,332 e epoll.rs:216,255,297. Flags distintas, incremento de epoll_count apenas após publicação. epoll_count evita procurar relações quando não há epoll. |
| open_stats_barrier 738, publish_network_config 763, network_config 787, claim_network_writer 794 | sockets/endpoints.rs:136 e network_config.rs:139,171,182,280,289. Exigir SystemServer e ausência da rota IP, writer ativo e geração única. Claim recusa leitura e outro writer de mesmo objeto mas não o mesmo Arc. Perseguir custo das varreduras somente com prova de unicidade sob dup e fechamento. |
| publish_event_counter 811, event_counter 830, nonblocking 837 | eventfd.rs:146–154 e file_syscalls.rs:896–903. Conta e modo são duas buscas sob FILES. Não reter o modo através de uma espera. Combinar apenas em API interna se os dois consumidores justificarem mudança de assinatura. |
| selinux_access 843, creation_label_owner 853 | binder_policy.rs:68 e creation_label.rs:34. Primeiro retorna autoridade por Arc e Mutex, segundo devolve TID do dono. Não unir as permissões. |
| grant_shared_memory 860, open_shared_memory 868, publish_region 878, shared_memory 898 | linux/mod.rs:925, binder.rs:563,570,971 e ashmem.rs:140. Caminho único, acesso de abertura exato, região com nome virtual e CLOEXEC. A dupla opção separa ausência de FD e tipo errado. |

### Aberturas, retenção e transferência

| Métodos W | Consumidores, custo e decisão |
|---|---|
| admits_binder_path 905, open_binder 915, open 953, open_proc 1025 | file_syscalls.rs:458–468,494. Hardware exige SystemServer e não herda notificação do driver comum. Na abertura normal o contador é condicional. SELinux access e creation label têm flags e erros próprios. Os dois next_fd em open são ramos exclusivos. Contexto SELinux, dev e proc delegam ao núcleo de abertura. |
| admit_neighbor_library 1035, publish_late_code 1059, fetch_neighbor_code 1068 | linux/mod.rs:650, file_syscalls.rs:657, open_inner. Os três next leem palavras diferentes. Export existente vence. Fora dele, validar nó, limite de 512, ausência de NUL e negativas antes de IPC. Até 64 negativas memorizadas, inclusive algumas falhas transitórias após envio. Tipos recebidos por operações distintas. Manter identidade, admissão do código e digest. Pesquisar posteriormente custo do bloqueio no canal e da busca em filesystems. |
| open_inner 1147 | Única diferença de produção, discriminada acima. Preservar O_NOFOLLOW antes da remoção da barra, alias, recusa de unverified, bind_system_sync só sem O_PATH e checagem do diretório antes de EMFILE. Em falta de export, fetch_neighbor_code consulta o mesmo mapa outra vez. A construção antecipada de name também afeta ENOENT. No sucesso, duas buscas de opened após inserção se o diagnóstico estiver ativo. Candidato D7, sem substituir nenhuma origem. |
| next_fd 1246 | Menor lacuna no intervalo 3..32768, início da árvore em 3 seguido de avanço linear no prefixo denso. Consumidores neste arquivo e private_directory.rs:457 e volume.rs:1251. Não mudar início, limite ou efeito de EMFILE. Candidato D5. |
| publish_unix_stream 1257, publish_inet 1274, inet 1279, unix_stream 1287, publish_unix_listener 1294, unix_listener 1311 | linux/mod.rs:961,975, sockets/inet/mod.rs:558, epoll.rs:266–271, streams.rs:25,166, sockets/endpoints.rs:539,568,583,601. Nomes e flags de publicação de stream/listener repetem publish_socket. Centralização só se conservar falta de capacidade antes de alocar Arc, erro io e estado nonblocking. Os getters retêm a vida do objeto. |
| transferable_file 1318, grant_binder_file 1324, binder_file 1338 | sockets/mod.rs:193, sockets/packets.rs:198, linux/mod.rs:177, binder.rs:620. Grant único, arquivo regular somente leitura, identidade Weak + ptr_eq e não número. O Vec com um único item é candidato secundário a D5. Não inferir reexportação de mera posse. |
| publish_transferred 1347, publish_document 1387 | sockets/mod.rs:275, packets.rs:292, binder.rs:924,986. Publicar todos os números em ordem ou desfazer, não perder CLOEXEC. Documento exige modo nativo e pode reduzir o acesso a escrita, anexando APPEND se presente. D5. |
| private_reader 1408 | binder.rs:621–626. Rota de resposta de aplicativo requer arquivo privado regular não selado e leitura nativa. Verificar também a autoridade lógica O_PATH antes do host. D1. |
| shareable 1422, shareable_refusal 1453 | binder.rs:626–639. Seleção admite pipe sem fila ou arquivo elegível. Preservar selo, flags, tipo regular e controle de acesso. D2 para o cursor. O diagnóstico repete metadata e status na recusa, mas inverte prioridade e pode rodar mesmo quando a rota de aplicativo não foi tentada. Não liberar por um rótulo, nem trocar causas de erro. |
| publish_shared 1495, writable_document 1515 | binder.rs:937, file_syscalls.rs:1009,1086, private_directory.rs:689. FIFO tem caminho próprio. Arquivo recebido importa posição atual e flags. writable_document lê a entrada, volta via transferable_file e pode clonar Arc para descartá-lo na recusa. D3. |
| publish_pipe 1520, publish_pipe_end 1538, publish_event_pipe_end 1547, pipe_end 1568, pipe_wake 1576 | fd_events.rs:49,88–89, display.rs:46, epoll.rs:134, streams.rs:165,199. Compartilhar fila de wake apenas se admitida, publicar par com reversão, preservar acessos e reter FD contra fechamento. |

### Consulta, mutação e término

| Métodos W | Consumidores, custo e decisão |
|---|---|
| is_file 1584, pollable 1588 | epoll.rs:262,279, fd_events.rs:350,358. Preservar diferença entre inexistente, incompatível e alvo emprestável. Binder normal prioriza FD de notificação, Inet depende do destino, pipe requer leitor. Os clones de variantes exclusivas retêm recursos fora da trava. |
| directory_child 1633, in_apk_stage 1675 | file_syscalls.rs:41,628,633. Diretório real antes de construir caminho virtual, componente pai permitido apenas antes da descida. Não simplificar normalização nem tratar prefixo de staging como autorização suficiente. |
| resource 1681, readable 1707, materialize 1713, character_device 1726, proc_node 1733 | file_syscalls.rs:532,536,554,853,923. Os getters classificam tipo. readable exclui O_PATH, a validação de modo continua em read. Snapshot procfs sob demanda e invalidado em seek a zero. Não criar cópia global. |
| resolve_io 1759, mapping_source 1766 | streams.rs:47,200, file_syscalls.rs:917 e dispatch.rs:375–381. Uma entrada comum pode passar por get inicial, resource, resolve_io e novo resource. No candidato APK pode haver ainda outra consulta. Preservar precedência de Binder, ashmem, apk_snapshot, recovery_mapping, data_mapping e arquivo comum, incluindo validações de volume e vínculo de relro/late_code ao nome. D3. |
| set_fd_flags 1813, fcntl 1821, set_status_flags 1832 | dispatch.rs:295–299. CLOEXEC é da entrada. F_GETFL lê flags de estado. Pipe propaga modo ao host com controle de wake e EBUSY. Arquivo rejeita O_PATH e alterações de escrita. Pacotes, Inet e EventCounter fazem uma varredura por identidade de Arc em braços distintos. Não são três varreduras em sequência. A semântica entre aliases merece prova própria D8. |
| unlink 1931, close 1960 | dispatch.rs:308–346, protected.rs:307, sockets/inet/mod.rs:679, fd_events.rs:59–60. Se epoll existe, esquecer alvos antes de remover, liberar locks, avisar inode, fechar volume e cancelar wakeups. close descarta a entrada retirada. Serve em rollbacks de pipes, arquivos e pares locais. Não substituir unlink + finish_close em Inet ou StatsBarrier por close. |
| available 1968 | file_syscalls.rs:791. Distingue O_PATH, observador, procfs, Inet e arquivos regulares. Para privado ou transferível usa posição nativa. Manter wrapping_sub e conversão de ABI. Não reutilizar metadado antigo. |
| seek 2027 | Reinício da listagem via volume_rewind (volume.rs:2190) antecede a rejeição genérica de O_PATH, ordem a verificar para diretório de volume. Nos demais casos validar tipo, sentido, overflow e diferença entre cursor nativo e local. Invalidar procfs em zero. D2. |
| read 2130 | file_syscalls.rs:853–932 antecede com rotas especializadas, checagem de memória e materialização. Preservar EBADF, ESPIPE, entropia em blocos, verified_view de selado, erro de cópia e contagem de IO. A repetição de len em buffers diferentes não justifica cache. D2. |

### Provas congeladas, leitura estática

| Início W | Nome e fronteira |
|---|---|
| 2277 | only_the_package_and_its_libraries_are_asked_of_a_neighbor · classificação de nomes admitidos e aninhados |
| 2300 | virtual_character_devices_have_stable_read_only_metadata · metadados e acesso sem arquivo real |
| 2351 | stats_barrier_needs_a_claimed_config_and_a_live_owner_at_close · writer e falha tardia de fechamento |
| 2375 | only_the_managed_domain_owns_one_device_observer_until_close · domínio, unicidade e reuso |
| 2399 | local_hardware_binder_has_no_shared_driver_or_notification · separação de drivers |
| 2428 | projected_owner_belongs_to_the_export_across_aliases_and_fd_reuse · propriedade apesar de reuso |
| 2451 | system_image_node_keeps_its_mode_and_refuses_privileged_bits · recusa de modos e duplicidade |
| 2506 | null_device_is_virtual_and_always_at_end_of_file · EOF e substituição pelo duplicado |
| 2524 | a_document_open_for_writing_alone_does_not_read · restrição de acesso lógica |
| 2540 | export_does_not_open_host_paths_and_resolved_handle_survives_reuse · FD retido e falha de copyout |
| 2558 | openat_nonblock_on_readonly_export_matches_linux · ver divergência H/W, sem equiparar entradas |

Nenhuma dessas provas foi alterada ou executada nesta análise.

## Medidas elegíveis e dependências

**D1 e D2 são prioridades comuns.** [Pilotos de concessão e posição](tdd_descriptor_grants.md). Os métodos alvo eram idênticos nas origens comparadas, antes dos ajustes coordenados. O teste de protected.rs:626–641 lê quatro bytes antes da primeira transferência. Nessa sequência o deslocamento contábil cresce com a leitura e ainda coincide com a posição do host. Não prova equivalência depois de lseek ou de avanço por outro alias. A alteração de O_NOCTTY não resolve nem causa essas divergências.

- **D1.** Em volume.rs:592–595,1243–1245,1285–1298, a referência de caminho pode ser respaldada por um FD legível no host. Os bits baixos nulos não demonstram uma abertura Linux para leitura. Recusar O_PATH em private_reader antes das consultas nativas, sem ampliar o critério existente nem alterar binder_file ou shareable. Preservar as verificações independentes do broker.
- **D2.** Para arquivos com cursor nativo, a clonagem compartilha a descrição aberta e basta para preservar a posição. Para exportações com cursor virtual, conservar a projeção intencional de entry.offset. Não trocar a regra por leitura de posição seguida de seek, pois um alias pode avançar no intervalo. [dup(2)](https://man7.org/linux/man-pages/man2/dup.2.html) distingue compartilhamento da posição e independência de FD_CLOEXEC.
- **D3.** Reaproveitar uma entrada emprestada nos getters resolve_io, writable_document, private_reader e no caminho comum de mapping_source. Contar buscas e clones por tipo com dublês do mapa. No caso comum de arquivo em mapping_source são quatro buscas, até cinco se o nome é candidato a APK fora do volume. Manter verificações reais de identidade, permissões e recuperação. Não reter referência depois de soltar FILES. Testar O_PATH, recusa de escrita, documento transferível, selado, Binder, ashmem, APK e mapeamento autorizado ou negado.
- **D4.** Validar a entrada mutável na confirmação de conexão sem criar um segundo Arc temporário. Preservar a aquisição inicial e a comparação ptr_eq depois da pausa. Provar contagem de buscas na confirmação, EBADF por ausência ou reuso, EISCONN por conversão concorrente, shutdown, fallback consumido só no sucesso e posse em erro.
- **D5.** Para publicar k transferidos com prefixo contíguo de n abertos e espaço suficiente, next_fd hoje revisita n·k + k·(k−1)/2 entradas ocupadas do prefixo, além do custo de posicionar o iterador e da possível leitura da chave após uma lacuna. Provar primeiro um cursor local crescente restrito à chamada, sem cache entre chamadas e sem alocar índice global. Cobrir tabela vazia, densa, esparsa, último slot, falta de capacidade no meio, rollback, nulos, CLOEXEC e reuso imediato. protected.rs:267–320 preserva mínimo de dup_record e só chama retain de Inet depois das verificações. Não misturar essa propriedade com uma contagem de Arc. Para publish_document/grant_binder_file avaliar atalho de um elemento com mesmo protocolo de publicação.
- **D6.** Medir notify_observers sem observador, com um e vários e durante a retirada. epoll_count já modela uma possível guarda. Somente adotar contador de observadores se todas as entradas, remoções, dup_over e futuras permissões de duplicação forem cobertas. Evitar alteração na ordem dos avisos, identidade de inode, máscara e cookie.
- **D7.** Medir miss duplo de exports no caminho de vizinho, sucesso comum com e sem observação, custo de clone de canonical em negativa, recusa de link e falha EMFILE. Reutilizar o descritor publicado nas duas observações sem eliminar a chamada de notify_file. Não mover leitura de relógio através de IO. Exige matrizes próprias em H e W e coordenação de autoria antes de editar open_inner.
- **D8.** Verificar aliases de pipe, stream pareado, arquivos e pacotes sob F_SETFL e uso de cursor em duplicatas. protected.rs:321–358 copia offset/status_flags para alguns tipos, enquanto o backend pode compartilhar estado. EventCounter não é duplicável por esse match hoje, logo a varredura de seus aliases merece piloto de unicidade antes de supressão. Não generalizar sem um caso Linux de referência e sem rever o contrato do host. Verificar separadamente volume_rewind com O_PATH, sem antecipar decisão de compatibilidade.

Em D2, a chave de segurança é evitar coerção de um identificador ou autorização pela capacidade nativa. Em D3–D8 há hipóteses derivadas do grafo, sem medições de desempenho. A análise das chamadas de H usa a mesma superfície dos consumidores inspecionados em W, sem alegar que todos os outros arquivos das duas árvores são idênticos.

## Rastreabilidade local

RTK via daily para resumos de revisão e estado. Context Mode no índice da árvore, comparação de origens por Git somente leitura, processamento de inventário, métodos e consumidores. O recorte amplo W1686–2275 sofreu truncamento e foi recuperado em blocos menores. Uma consulta indicou linux/mod.rs desatualizado no índice e o grafo foi conferido no arquivo local. Não houve sync adicional, coleta de dados do usuário, medição temporal ou execução da baseline.
