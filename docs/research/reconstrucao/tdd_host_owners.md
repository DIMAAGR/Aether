# AET-251 · Responsabilidades de volume, arquivos e processo

Base d2642f2a, macOS 27.0 arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6. A [análise por método](host_fila_2da6.md) delimita as decisões e exclusões. Este corte preserva a autoridade de FILES e as consultas de credenciais, identidade, SELinux e estado do kernel. Não cria configuração, serviço ou permissão nova para o usuário.

## Decisões e provas locais

* **LD1–3, HO1.** A fachada de volume mantém os tipos, grants, acesso por descritor e as duas suítes inline. opening resolve nomes, mutation altera estado e notifica, publication trata criação e APK. O slot compartilhado da descrição guarda um Listed sobre Arc do vetor. No primeiro acesso o enumerador ainda filtra nomes reservados, pode falhar e ser tentado novamente. Em acesso quente, passaram de duas alocações para zero com um nome. A prova cobre ainda 0, 256 e 4.096 entradas com igualdade de endereços, bytes não UTF-8 e um único preenchimento bem-sucedido. A referência atômica acrescenta uma alocação no primeiro preenchimento e conserva as entradas até o último leitor. O trabalho de codificar os registros e o percurso por skip permanecem. Não atribuir O(1) a getdents inteiro.
* LD2 e LD3 eram verdes no contrato de bytes e cursores antes do corte e falhavam na exigência de snapshot compartilhado. Exercitam os corpos de directory_records, getdents, volume_listing, volume_rewind e listed com um diretório privado, inventário sintético e cópia simulada. Cobrem alinhamento, tipo, offsets, EINVAL, EBADF, ENOTDIR, EACCES, dois EFAULT sem avanço, leituras curtas e EOF. Um alias com offset copiado compartilha a referência anterior, outra abertura tem slot independente. Remoção, mudança de nome e inserção são representadas pela troca do vetor na origem. Rewind de um alias invalida o slot e zera só seu cursor, outro leitor pode concluir sobre a referência anterior. A prova modela dup e reabertura, sem executar syscalls convidadas. directory.rs e descriptors/mod.rs ficaram intocados.
* **HO2 e HO11.** private_directory guarda as concessões e a projeção no pai. opening trata admissão e abertura. mappings atualiza a projeção sob empréstimo exclusivo. Em private_rename, o contador de presença de chaves caiu de três para duas, contando a origem, e a classificação de registro para duas, uma por nome. A colisão sem replace continua antes das restrições entre diretórios. Com replace, a presença só interessa após validar os dois nomes. Controle de quota 1.023 e 1.024, ausência, origem igual ao destino, lista restrita, erro do host, falha de persistência, cookie e FDs de inode igual e diferente. A autoridade física permanece no rename do host.
* **HO3, HO7 e HO8.** file_syscalls conserva with_path, openat e faccessat. metadata responde pelos atributos e io pelas transferências e locks. No read em partes, o quarto registrador opaco com u64::MAX provocava overflow no segundo bloco de uma leitura comum. Só pread avança o offset posicional. Controles de parcial, erro tardio, fluxo, Pending e posições. private_write usa writable_document sob a mesma guarda, sem a nova busca de recurso que duplicava a identificação de um documento. Duas consultas extras para duas operações passaram a zero. No caminho privado, in_volume ocorre uma vez quando necessário. Recusa por tipo, offset, teto, acessibilidade ou cópia precede o efeito. A materialização do cabeçalho continua condicionada a progresso.
* **HO4 e HO12.** worker mantém a fachada pública e os pontos de observação. admission mantém os 6.945 bytes de decisões desde adapt_tls até o retorno de PreparedProcess::load, conferidos por SHA-256. entry recebe as imagens com os empréstimos e as reservas vivas. O caminho relativo dispensa Arc, a base do intérprete é consultada uma vez em vez de duas, a pilha uma vez e os limites de arquivo por segmento gravável, sem recalcular por página. A prova inclui PT_INTERP ausente e aninhado, hash recusado antes do resolvedor, retorno cooperativo e falha na publicação após conferir ordem, BSS, RELRO, deslocamento de arquivo, pilha e vDSO. Endereços e resolvedores inertes, sem mapear ou transferir controle para código externo.
* **HO5 e HO9.** process separa watch dos limites de admissão em limits e preserva a fachada e session_usage. Para duas variáveis artificiais, uma de 4 KiB não UTF-8 e outra vazia, oito alocações observadas caíram ao teto de três incluindo o vetor. Uma variável removida não é entregue. NUL continua recusado. Sem alteração do pre_exec, destruição de atributos ou espera. As provas de montagem cobrem o sinal e a inscrição de eventos com dublês.
* **HO6 e HO10.** private_files conserva a prova de versão, publicação, Held e a leitura comum do atributo. directory opera componentes, allocation trata reserva, snapshot, locks e atributos de FD. entry valida componente antes de F_GETPATH e preserva o erro específico do construtor na presença de NUL. No nome válido o caminho completo já precisa de CString. A prova compara com esse custo indispensável, três alocações contra duas antes, duas contra duas depois. Também cobre separadores, nome inválido, alias de grafia e metadados sem seguir link. Piloto inicial 045001.CdSziytH duplicou o símbolo de grafia no dublê. 045014.r7lVowfj supôs uma única alocação inclusive para terminar o caminho. Antes da edição do produto, o controle passou a medir a mesma construção do caminho, metadados e terminador isoladamente. O Red efetivo ainda detectou a alocação descartada.

## Recibos focais

Prefixos R251- e run-20261229-. Comando individual `evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.host_owners.HostOwners.<método>` em série com umask 077 restaurada e limites de mais de 25% de memória livre e 2 GiB de disco antes de cada execução. Rust avulso em diretório privado, edição 2024 e checagem aritmética. HO1–6 reprovavam a antiga localização mesmo preservando os hashes. Green e Refactor têm código zero, Red tem código um. O refinamento retirou a suposição de slot inicializado em listed, organizou os reexports e concentrou a projeção de arquivo na preparação de segmento.

|ID|Método|Red|Green|Refactor|
|---|---|---|---|---|
|LD1|test_snapshot_cost|044523.LMpT6OxW|045003.vmPsZwWt|045426.smbV9pPN|
|LD2|test_snapshot_records|044525.T1sWL2JS|045004.veOIBqDo|045428.H3r3LU4Y|
|LD3|test_snapshot_alias|044525.JvRQSuHq|045004.YHfFTxF1|045429.mxG4hj27|
|HO1|test_volume_owners|044615.P5CGfAO6|045005.t2AypBLx|045429.1eGfgz6S|
|HO2|test_grant_owners|044615.OMLBIgZH|045100.jsgXA99k|045429.9HVmuyHi|
|HO3|test_syscall_owners|044615.vYMej8zS|045100.PzGI5Xa6|045430.iSBaVCuf|
|HO4|test_worker_owners|044615.xcFGu9hC|045141.90zZi7sO|045430.Yd18ge3P|
|HO5|test_process_owners|044616.ivfmqo6Y|045141.mjXLi9g1|045430.l2bCONy7|
|HO6|test_file_owners|044616.HNcmblre|045216.IEVydKqc|045430.VPBwYa1G|
|HO7|test_read_offset|044958.RMxD0lX2|045100.Npt7xHGQ|045430.1xtQDpp5|
|HO8|test_write_lookups|045000.7M7sxQQW|045100.HCMJpzFH|045430.vEGvQmAZ|
|HO9|test_env_bytes|045001.1wTpQrg7|045141.BtoxlzeF|045431.7EeVMS0H|
|HO10|test_entry_component|045028.Otti2JYI|045216.2Hhgl7OA|045431.kZ6ialDo|
|HO11|test_rename_cost|045002.ON786uFj|045101.vhfCgjZ7|045432.bPIfhnQ1|
|HO12|test_worker_pages|045002.6rApmfIy|045143.zsix3vPt|045432.ILUNqQF0|

## Montagens atingidas

55 seletores finais com saída zero. Mesmo comando trocando a parte depois de `tests.reconstrucao.` pelo seletor abaixo. Exceção para a última linha, `evidence-run nice -n 15 python3 tests/reconstrucao/locks.py two_readers_exclude_writer_until_last_guard_drops`. O sinal ! identifica a falha de montagem anterior ao caso. O piloto de installd ainda buscava prepare_empty no módulo de origem, já transferido para contexts.rs em outra frente. A atualização do local da função foi coordenada com a frente Android e ambos os controles foram repetidos. A constante SOURCE de volume_roots continua sendo âncora lógica de consumidores indiretos. volume_text abre as implementações efetivas. Nenhuma cópia sombra ou alteração de oráculo.

|Seletor|Recibos|
|---|---|
|volume_roots.VolumeRoots.test_borrowed_roots|045256.BFc4VgJ3 045440.G4LnHIiI|
|volume_roots.VolumeRoots.test_apk_child|045259.b5NTNvzK 045440.Dk4f4wRa|
|volume_scope.VolumeScope.test_private_pins|045300.9n6oMJnL 045441.Nu9puQc7|
|volume_scope.VolumeScope.test_shared_pin|045301.3chQB58T 045441.NqaVNx6w|
|linux_volume.LinuxVolume.test_policy_hits|045301.mCw2cXJi 045442.geF7wO0j|
|linux_volume.LinuxVolume.test_descendant_range|045302.SgznfXog 045442.EEzdZGNg|
|linux_volume.LinuxVolume.test_private_file|045302.EoLStsGd 045443.sXm8L4YL|
|file_entry.FileEntry.test_path_pages|045303.14Rgkqfu|
|file_entry.FileEntry.test_access_route|045304.svWHdaqn|
|process_policy.ProcessPolicy.test_attributes_ownership|045307.sXlI9EPE|
|process_policy.ProcessPolicy.test_program_once|045308.omIDuu9v|
|stop.Stop.test_one_preflight|045309.WncyxG03|
|stop.Stop.test_unrelated_signal_is_not_an_ack|045309.BzkyKZMH|
|stop.Stop.test_zero_deadline_never_arms|045310.WwYiXB37|
|posix_watch.Posix.test_one_event|045311.oH71fhWX|
|posix_watch.Posix.test_registration_race|045311.gpqbj1GA|
|broker_wire.BrokerWire.test_handoff|045312.UVjiQS5t|
|child_sample.Sample.test_live_probes|045314.fdXO0wxU|
|child_sample.Sample.test_one_line_allocation|045315.QFjgw755|
|private_objects.PrivateObjects.test_entry_allocations|045315.bKTzaGBY|
|private_objects.PrivateObjects.test_complete_note|045316.lU0k77NH|
|startup_reader.StartupReader.test_private_inputs|045316.SPgjO3bi|
|startup_reader.StartupReader.test_replaced_input|045317.qKfJSglr|
|installd_root.InstalldRoot.test_real_attribute|!045318.FeHkofPH 045354.yKjMVUeb|
|profile_presence.ProfilePresence.test_absent|045318.dcsJXaHq|
|profile_presence.ProfilePresence.test_component|045319.3ynPxkYz|
|profile_lock.Reservation.test_single_open|045320.pNn38Upc|
|session_close.SessionClose.test_full_foreground|045320.cbVjkYfG|
|session_close.SessionClose.test_full_background|045321.tnnBcvud|
|session_close.SessionClose.test_zero_write|045321.3p8sUTkS|
|visual_inputs.VisualInputs.test_bucket_cost|045322.fBsVjIWB|
|visual_inputs.VisualInputs.test_current_directory|045323.lUx0t7pN|
|custo_container.Cost.test_borrows_root_for_first_component|045454.mRpbMtB8|
|custo_container.Cost.test_stream_identity|045456.v8DxdIT1|
|custo_container.Cost.test_one_admitted_receipt|045456.zAwOhpbc|
|visual_request.VisualRequest.test_transient_splits|045457.xsaYqwPB|
|visual_request.VisualRequest.test_retained_splits|045457.NyXGtqV4|
|apex_cost.Apex.test_both_scans_preserve_order_and_reject_mutation|045458.fF2i2mvP|
|volumes.Volumes.test_environment_precheck_streams_without_trusting_length|045459.sTgxaw7g|
|volumes.Volumes.test_read_and_map_share_admission_but_not_empty_content|045459.hoq8XDYe|
|selecao.Selection.test_receipt_replaced_during_hash|045459.gNBhxAR9|
|admitted_read.AdmittedRead.test_once|045500.ZLT4PzZB|
|admitted_read.AdmittedRead.test_base_swap|045500.fEJg9sSX|
|admitted_read.AdmittedRead.test_split_swap|045501.JVMCFdXn|
|admitted_read.AdmittedRead.test_parent|045501.veBXk4FP|
|admitted_read.AdmittedRead.test_private_contract|045502.7NpnhOzE|
|admitted_read.AdmittedRead.test_foreign_parent|045502.rK7Gzkqd|
|neighbor_identity.NeighborIdentity.test_verified_manifest|045502.zwO7h088|
|neighbor_identity.NeighborIdentity.test_package_identity|045503.ieb3rgng|
|neighbor_identity.NeighborIdentity.test_mutation|045503.MtrsV438|
|neighbor_identity.NeighborIdentity.test_provider_hint|045504.gskg4JZQ|
|visual_code.VisualCode.test_revalidation|045504.y1Yq7Boz|
|visual_code.VisualCode.test_direct_ownership|045504.mkuwDWm6|
|installd_root.InstalldRoot.test_admission_order|045357.GGBSZsVH|
|two_readers_exclude_writer_until_last_guard_drops|045443.RLLX2aAv|

## Integração da escrita de documentos

O Red integrado 045550.swSszzqz saiu com 101 e incluiu E0425 em file_syscalls/io.rs:293. Ao consolidar o encaminhamento de documentos em private_write, inseri a mesma condição também no corpo de write_document, onde não existe a variável document. HO8 observa a classificação e usa um dublê para a escrita, por isso não compilava esse segundo corpo. Removi apenas as três linhas indevidas dentro de write_document. Ali o controle do limite de documento continua seguido diretamente por write_at ou write. O piloto complementar R251-HO13, test_document_io, extrai a função real e MAX_DOCUMENT para um arquivo próprio no diretório temporário privado. O dublê de tradução de errno exige EBADF nativo e o teste verifica conteúdo, offset compartilhado após dup, escrita posicional, escrita de zero bytes no limite e recusas de tamanho e modo.

O responsável pela compilação integrada registrou saída zero em 045712.ppZPGgJd para a biblioteca com keystore e --no-run. Depois, R251-HO13 passou com o seletor exato test_document_io em 045759.LtFSiJpK, seguido das repetições HO7 em 045801.BhJZFDil e HO8 em 045801.fohSev7p, todas com saída zero. Não houve nova mudança de produção após retirar o despacho duplicado.

## Limites e retomada

Os números provêm dos dublês e de contadores por chamada, sem extrapolar para orçamento total de boot ou latência do host. Mantidas as verificações separadas de find em volume e a limpeza de publicação existente. Mudança de propriedade do estágio, reuso de descritor durante volume_write e redução de observações temporais de metadados dependeriam de provas adicionais. Não houve execução do legado, suíte integrada, benchmark, Android ou M00 neste recorte. O catálogo integrado fica sob coordenação do lote.

O ponto de partida foi a árvore local com 4.681 de 4.681 fontes indexadas. Foram usados daily/RTK nos resumos Git e buscas por origem do índice local, ctx_execute para métodos, dependências e recibos. As leituras exatas de intervalos para recorte e conferência complementaram a consulta após truncamento de uma resposta. O primeiro processamento do mapa usou caminho incompleto e foi repetido em indices/migracao.tsv. Os recibos foram conferidos por argv e exit originais. Cobertura do índice não mede fração de leituras nem economia de memória do produto.
