# AET-241 · Responsabilidades de Subsystems

## 02/01/2027 · Origem da instalação e namespace de Jobs

Em `package/authority/state.rs`, dispatch seleciona named por NAMED a cada requisição. O GitNexus de e1dc2ba4 não representa essa entrada no método. A fonte de `projection.rs:134` mostra que a leitura do nome, o fechamento do pedido, usuário, flags, absent e seen continuam anteriores à projeção. Um nome nulo é recusado no pedido. Um instalador desconhecido pode ser nulo na resposta. O chamador não ganha acesso a outro pacote.

Antes, GET_INSTALLER_PACKAGE_NAME repetia o tratamento de String16 opcional e GET_INSTALL_SOURCE_INFO usava uma closure local em quatro campos. Ambos passam os nomes emprestados ao Writer de Binder. O marcador de presença, a assinatura ausente (-1) e package_source continuam no Android Package. Não há estado compartilhado novo, mudança no QGK ou motivo para mover a regra do Parcel ao Core. Para reverter, restaurar os dois braços da projeção, retendo os vetores de referência.

O piloto test_install_source executa esses braços reais com Writer de produção. SWUwwxn8 conferiu os bytes anteriores e falhou por zero de cinco delegações. DCSxU7Pl passou os quatro testes, inclusive o digest legado reconstruído. Em L6fvnPRL a troca isolada do marcador de assinatura por zero em memória falhou no byte 12 (base zero). O piloto não executa a autorização de dispatch. Os testes nativos de pacote permanecem na validação em lote.

Em `jobs/protocol.rs:89`, stop_job e start_bound_jobs enviam o namespace antes dos extras. test_parameters_namespace executa o método real e observa o deslocamento do callback com um emissor de teste. Distingue nulo, vazio, ASCII e par substituto. agir3IW5 recusou a mutação que trocava nulo por vazio. WiGAaB1A passou os três casos de consulta, parâmetros e callback. A entrega Binder ao processo convidado permanece fora deste piloto.

## Escopo e identidades

Em 30/12/2026, árvore 2312598f e alteração local de assinatura, grafo 678366da. Sem diferença entre esses dois commits em `src/subsystems`. [Requisitos](requisitos.md), [segunda onda](frentes_onda2.md), [decisões individuais](indices/fase_subsystems.tsv). Os IDs de origem têm linha e coluna a partir de um. As referências a testes identificam cobertura existente ou pretendida. Apenas os recibos explícitos abaixo registram nova execução.

O Context Mode conferiu SHA-256 dos oito objetos descompactados de `wave2/*.queue.tsv` em 67ed4478. São 4.019 IDs distintos de 484 arquivos em 107 diretórios. A árvore de trabalho tem 581 arquivos Rust em 112 diretórios. A raiz contém a fachada. A fila de cada subpasta é a projeção do caminho da origem, conciliada com [migrações](indices/migracao.tsv) e [suplemento](indices/suplemento.tsv). Preservar a identidade ao mover a responsabilidade.

| Pasta | Originais | Registros prévios em revisoes.tsv |
| --- | ---: | ---: |
| android | 3.006 | 3.618 |
| linux | 832 | 943 |
| execution | 135 | 146 |
| environment | 20 | 20 |
| zephyr | 21 | 47 |
| guest_abi | 5 | 5 |

Dos 4.779 registros prévios, 1.887 mantêm o SHA-256 do arquivo inteiro. Divergência de arquivo pede conferência do método. Nove posições da fila original diferem de revisoes.tsv. Em android/package/authority/mod.rs, own_user_only, malformed, unanswered, finish, answer, oneway e reply_flags avançaram oito linhas no registro e nove na árvore. Em android/activity/authority/transport.rs, oneway e reply_flags avançaram duas no registro e três na árvore. Comparação de corpos com 67ed4478 mostrou sete idênticos. own_user_only passou a importar INTERACT_ACROSS_USERS do Core e transport::oneway passou a usar SYSTEM_UID. Não contar novamente.

## ABI do convidado

[Fila 616–620](rodada_guest_abi.md). GitNexus context e impact upstream incluindo testes, com risco HIGH em todos. Chamadores diretos e impacto total por método foram 14/24 em of, 6/13 em entries, 6/7 em socket_address, 2/30 em admitted_family e 7/31 em ip_available. O relatório anterior tinha 6/10 e 7/28 em entries e ip_available. O aumento exige reconciliação dos indiretos antes do fechamento. Confirmar na fonte as closures de volume/publication e inet/messages que não aparecem nas arestas. A tradução de ABI atende autoridades Android e adaptadores Linux por operação, sem criar estado global ou depender do regime do servidor. Dados temporários pertencem ao chamador, inclusive o vetor de endereço. O iterador toma emprestado o snapshot. O perfil direto não concede acesso mediado de rede.

## Ambiente

[Fila 606–625](rodada_environment.md). O leitor síncrono conserva a ordem dos erros, inclusive o tratamento diferente das chaves restantes em Manifest::parse e ManifestInstallSource::parse. A validação de publicação usa o mesmo leitor da inspeção. Confirmados em fonte os consumidores indiretos e os omitidos pelo grafo, inclusive a CLI em inspect/container.rs, a publicação em core/app/activity/visual/container/publication.rs:85 e as leituras em location.rs:105,321. O descritor local de read termina na leitura. validate detém os bytes para confrontar o hash e inspecionar o mesmo APK. Os dados do manifesto saem por valor e os acessores emprestam os detalhes ou produzem o caminho solicitado. O item 613 de 67ed4478 validava comprimentos de 32 e 64 dígitos. A revisão de Shared e a comparação do original corrigiram a correspondência para core/foundation/identity.rs:14 hex_text, compartilhada em 48a2c7d1 via android/admission/digest. O wrapper hex na linha 22 especializa apenas o caso 64.

## ELF

Em android/package/inspection/native.rs:64, built_for_4k recebe File por empréstimo de core/app/activity/app_snapshot.rs:229. Usa leitura posicional e libera o prefixo ao retornar. Em execution/elf/aligned.rs:33, o homônimo recebe bytes, verifica o cabeçalho e procura PT_LOAD com alinhamento menor que a página. Também é chamado em native.rs:54. O grafo registrou impacto 4 no adaptador e zero no leitor, omitindo a delegação explícita. Manter a regra no executor, já compartilhada por ambas as entradas. A consulta de página física de Platforms tem outro contrato. Consenso de Subsystems, Shared, Interfaces, Platforms e coordenação. R241-NA1 e NA2 são controles de admissão adjacentes. Os testes de aligned.rs:316–350 exercitam o predicado.

## ZIP e assinatura

Em shared/codecs/zip/directory.rs, o método original apk_sig_block_from_file conhecia a marca APK e o tamanho do rodapé. GitNexus registrou quatro impactos e dois chamadores diretos, um teste e verified_signing_info_from_file. Este último continua em android/package/settings/signing/authentication.rs:85, sob keystore. O descritor emprestado não muda de posição. O chamador verifica tamanho, digest e signatário, pede o bloco limitado a um MiB, lê metadados e confronta a identidade admitida.

Consenso dos quatro responsáveis. O ZIP mantém a localização do diretório e rejeita deslocamento além do arquivo. A interpretação do rodapé passou a signing/file.rs. O formato APK pertence ao Android e independe de política do Core, apresentação ou API particular do hospedeiro. A leitura do bloco e os buffers temporários terminam na operação. Uma divergência na constante 24, na soma verificada ou no teto permitiria leitura indevida. Preservar esses controles ao reverter o par de alterações. A coordenação mantém a identidade do método transferido. Não há ganho de tempo demonstrado.

Piloto isolado Rust, `tests/reconstrucao/android_signing_file.py`. Recibos de 30/12/2026 com prefixo `run-20261230-`. Vermelho 195134.d4AWNjYq, extração sem o novo método. Após a transferência, 195154.1E5mPWN9 falhou com E0277 porque a extração do piloto omitiu derive de ZipErrorKind. A correção incluiu a derivação original. Verde 195212.JGAruTp3, saída 0 para ZIP vazio com comentário, offset além do arquivo, bloco exato, limite excedido e ZIP válido sem bloco. Shared revisou o resultado. O registro posterior em R241-ZIP6 é coordenado separadamente. O piloto não compila o runtime inteiro.

## Propostas em aberto

* android/binder/reference_capture.rs:139 hex escreve bytes em hexadecimal minúsculo para request e reply. GitNexus não viu os consumidores dentro da formatação. Shared oferece digest_hex e já atende linux/verity/store. O push_hex de Platforms escreve usize com prefixo e largura variável. Shared e Interfaces concordam em avaliar a reutilização, desde que os pilotos isolados binder_capture, binder_clear_capture e reference_capture_log continuem compilando. Conferir vazio, 00, ff e emissão integral antes de qualquer migração.
* shared/testing.rs isolated e isolated_output usam processo selado do host. Parecer favorável a Platforms sob cfg(test), preservando eventually em Shared. Verificar execução em filho, ambiente e falha. Aguardar autorização conjunta antes de mover chamadas de teste em Android, Linux e execution.

## Coleta

RTK via daily git status. Após latência de vários minutos do cliente Context Mode, o servidor context-mcp local via stdio retomou o processamento dos originais. Leitura direta restrita à skill, instrução anexada pelo mantenedor e trechos exatos de ZIP e signing para edição do piloto. A tentativa de ajuda do coletor interpretou --help como programa e saiu 127. As provas usaram diretamente o comando Python no coletor. Sem Cargo, bateria, otimização ou fechamento de unidade. A coordenação centraliza índices, recibo incremental e revisão independente.

## Zephyr

Conferir [a fila original](rodada_zephyr.md) e [o levantamento de sessão](revisao_zephyr_session.md). Os 21 originais incluem duas projeções já consolidadas em runtime.rs:82. A consolidação histórica foi confirmada por Shared em fb786bdd. O GitNexus atual confirma dois consumidores de capabilities, criação e reaplicação. A tabela mantém uma linha por origem e preserva a convergência em um único destino. Os demais 26 registros suplementares cobrem transições e compositor. Os contratos de orçamento e ciclo vêm de core/contracts/graphics e a escolha da sessão de core/app/graphics. O nível de pressão é consultado no host por current_pressure e adaptado por callback. O mixer em android/display/surface_flinger/app_layers/mixer/composition.rs:43 consulta o nível durante a composição. Em core/app/activity/binder_domain/direct/angle.rs:75,154 a sessão valida transições por componente.

A sessão possui o descritor, o orçamento base e oito estados. A mutação da tabela e do histórico do compositor exige empréstimo exclusivo. O portão atômico trata um cenário distinto, em que a conclusão pode concorrer com a liberação. Os consumidores diretos de InitGate encontrados na árvore são testes. A ausência de chamadas produtivas exige confirmar a superfície pública antes de considerar remoção. A média ponderada em compositor.rs:70 e o recuo em choose pertencem à política de composição da instância. Avaliar futuramente o custo de consultar a pressão por quadro. Nenhuma medição ou migração nova neste recorte.

## Execução

Em fefb1b58, o delta com o grafo 678366da limita-se aos três arquivos de assinatura em Android. [Rodada Execution](rodada_execution.md), fila Linux 481–615 e onze métodos suplementares. O caminho de invocação preserva a validação antecipada no runner e a validação local da chamada nativa para outras entradas. A declaração, o relatório de valores e a ponte assembly possuem contratos distintos. O arquivo mapeado sobrevive às chamadas e aos finalizadores. No caminho cooperativo as reservas são liberadas no retorno. A entrada em Bionic troca a pilha e não usa o epílogo cooperativo. A propriedade do processo e o uso da memória permanecem no executor. A seleção e a composição do fluxo ficam no Core.

O grafo encontrou dez chamadas externas de art_file_relro, três de executable_ranges, duas de aligned_copy e uma da inspeção de biblioteca inteira. As origens incluem lançamento, publicação de bibliotecas, serviços, sondagem de APK, formação de imagens e entrada de processo. A fonte confirma delegação do adaptador de arquivo a ELF e chamadas por closures na resolução de inicializadores. Os wrappers measure_window, measure_window_threads e measure_load existem para provas TLS com contratos diferentes de concorrência ou trecho medido. Verificar a superfície reexportada antes de eliminar fachada sem aresta. Hipóteses de custo ficam em [Execution](rodada_execution.md), incluindo consulta de segmentos em read_vaddr, varreduras de relocação por slot e consulta atual de proteções. Não alterar ordenação, autorização ou W^X.

### Leituras limitadas

runner/input.rs:43 read_file usa um descritor aberto, tamanho como indicação de capacidade, teto e erro TooLarge com tamanho observado. read_provider exige arquivo regular sem seguir link final e sem abertura bloqueante. read_limited abre a imagem principal. environment/container.rs:115 read traduz limites e falhas para a regra AET. O mecanismo comum é std::io::Read::take. Parecer convergente de Subsystems, Shared, Core, Interfaces e Platforms para manter políticas locais. O Core apontou variantes em activity/package_cache e visual/selection. O leitor administrativo controla também identidade do arquivo. Traces lê UTF-8. Shared possui limites internos de arquivo compactado e cálculo de digest sem retorno dos bytes. Preservar controle de limite exato, crescimento após consulta e um byte excedente.

### Origem de instalação

Interfaces apontou a repetição de PACKAGE_SOURCES de cli/natural/validation.rs em environment/manifest.rs:461. O intervalo é i32 de zero a cinco em ambos. A validação JSON, o padrão zero e a primeira chave restante ficam no manifesto, com diagnóstico de CLI no adaptador. Avaliar um único proprietário da constante junto ao coordenador. Controles propostos para ausente, limites inclusivos, -1, 6 e formato inválido.

## Ashmem e alocador gráfico

[Rodada Linux](rodada_linux.md). A região guarda tamanho, nome, máscara, backing, leitor e crédito sob mutex. view valida antes de materializar o backing. A primeira materialização fixa nome e tamanho. As transferências via binder/submission.rs:63–89 passam por perfis distintos. O grafo omitiu chamadas em closures, inclusive drawing e settings_reader. Uma vista emprestada mantém a memória por Arc. O crédito não concede permissão de escrita. read_name respeita limites de página antes de buscar o próximo trecho. As referências existentes de device_path e settings_array a core/foundation/identity::uuid_text não constam na permissão subsystems/linux de policy.tsv. Pendência encaminhada à coordenação, sem alterar política.

IAllocator registra o canal com contexto de segurança e invoca o callback de prontidão após registro. O despacho separa admissão do produtor, validação de descrição e alocação. O orçamento pertence à instância. Créditos visuais dependem do fim das referências. O arquivo compartilhado e seu leitor são criados pelo hospedeiro. A conferência de tamanho é usada também em binder/parcel/codec.rs:97 e ashmem::received_graphics. O teto vem das constantes Android do Core. A função de conversão de pixels serve a descriptor e buffer_data.

### Marca do GraphicBuffer

A marca GB01 é uma constante do formato Android. Em ashmem.rs:260 drawing compara as palavras ao handle emitido antes de repassar leitura a submit_parcel. Em scene_wire/drawing.rs:466 buffer_data verifica representação, dimensões, uso, PID, fence e objetos de Binder para a própria transação e app_layers.rs:259. GitNexus registrou 1/1 e 2/7 em chamadas diretas e impacto. valid_buffer_size tem 3/17. A dependência Linux para Android é permitida e já atendia a verificação de tamanho. Os quatro responsáveis concordaram em concentrar a marca em android/graphics_allocator.rs, sem unificar validadores, introduzir aresta ou mover decisão de formato para Core, Shared ou host. Não há mudança de custo reivindicada.

O piloto R241-GB01 usa a função de exportação com objetos inertes e o prefixo real da leitura de BufferData antes do retângulo. Compara 0x47423031, versão alterada e ordem invertida. A fixture unitária de ashmem conserva o literal independente. O piloto de composição display_mount importa a declaração real no alocador de teste. Recibos com prefixo run-20261230-, vermelho 200556.HTUEIjJp por ausência da constante, verde 200608.0aaSMiCK. Após manter a documentação de USAGES no item correto, 200622.wsXmGArB passou R241-GB01 e R250-TURN1. A prova unitária de exportação com descritor real é separada. Reversão conjunta da constante e dos dois consumidores exigiria restaurar as duas leituras big-endian sem retirar os controles negativos.

## Captura Binder

A primeira proposta em aberto acima foi resolvida. A captura sob demanda é configurada no contexto do broker em domain/context.rs:101. Os controles de seleção e a reserva atômica do identificador permanecem em request, inclusive a falha de escrita que impede associar a resposta. A política de observação não muda a autoridade da transação. domain/request.rs:290,481 consome as duas operações. Os formatos de identificação, limites e offsets pertencem ao observador. O texto hexadecimal minúsculo sobre bytes arbitrários é o mesmo de shared/algorithms/digest.rs:36. O algoritmo recebe uma fatia, aloca espaço para dois dígitos por byte e chama append_hex. Não calcula outro digest. A apresentação de ponteiros do host tem largura e prefixo diferentes. Não há contexto de runtime que justifique dependência de Core para o conversor.

A coordenação e os responsáveis por Shared, Subsystems e Interfaces/Platforms concordaram em eliminar hex local e usar digest_hex diretamente. O grafo indicava zero chamadas ao auxiliar local, ocultas em writeln!, e 10 chamadores de digest_hex, impacto 109. Nada foi mudado no algoritmo comum. A fixture instrumenta a entrada do método compartilhado no mesmo contador usado antes, preservando o controle de quadros privados. Os três pilotos compilam os métodos reais digest_hex e append_hex e os contratos atuais do Core.

Recibos de 30/12/2026. O piloto inicial 200815.2PlnTZsj encontrou E0433 porque a cópia isolada não montava as constantes do Core. A correção usa constant_modules.CORE. Vermelho 200832.8S9LbKlM, E0425 no novo nome ainda não importado. Verde 200841.NrMK9QLE em nove casos das famílias R249-CAP, R245-BCC e R245-RCLG. Os controles incluem todos os 256 valores contra formatação independente, entrada vazia, falhas parciais, seleção e limite de captura. A equivalência de representação não mede custo de CPU.

## Recibos publicados

A assinatura foi transferida em fefb1b58 e a marca gráfica em d0caef3b. Em 9543d343 a coordenação manteve o nome hex somente como alias de teste do conversor compartilhado para conservar a asserção histórica. Os dois caminhos produtivos chamam digest_hex. Contabilizar uma consolidação do codificador. Os métodos de controle sem mudança de responsabilidade conservam a identidade anterior.

## Linux · fila 641–848

[Reconciliação de origem e decisões por intervalo](rodada_linux.md). As chamadas de Binder em write_read preservam dois tempos de vida. ReservedSlot solta a reserva e WaitingLooper remove a marca sob a trava do arquivo Binder. Não fundir a propriedade da reserva com a espera. No caminho de epoll distinguir propriedade da fila, vínculo fraco do EventHub e guarda da atividade, inclusive encerramento fatal visível. A consulta de prontidão e a escrita de retorno ocorrem em momentos distintos. A hipótese sobre busca por registro em epoll::wait continua sem frequência medida. O código de diagnóstico Linux distingue contagem total e duração de uma em 64 operações. A rotina de log formata o datagrama do convidado e não define política geral de telemetria.

Os acessos à memória do convidado e as cópias são coordenados por SPACE. A publicação de páginas mantém identidade de imagem e proteção efetiva. A observação em procfs copia metadados. A retenção de pilha alternativa termina após restauração. A publicação de intervalos de código serializa escritores e o leitor de sinais consulta entradas versionadas sem adquirir a mesma trava. A transição de máscara e o estado local da thread precedem a entrega. Os destinos externos de aether_linux_svc, aether_linux_clone e relógios de diagnóstico precisam continuar rastreados pela ABI, mesmo sem aresta no grafo.

Em linux/mod.rs o adaptador encapsula FILES e SPACE. core/app/worker/entry.rs consome preparação de streams, sinais, nome, diretório, relógio, verificação ART e publicação. As fixtures de tests/differential/m03.rs usam as concessões explícitas de arquivos, serviços e rede. signal_context.rs consome signal_fixture. linux_memory.rs e bionic_resources.rs também exercitam a publicação. A leitura desses consumidores não equivale a executar os casos. Em network_config, o papel compartilhado do objeto, o modo escolhido na abertura e a posse por operação atômica são verificações diferentes. A tradução de falha do protocolo netd inclui NotConnected como -19 e StorageFull como -7. eventfd trata WouldBlock e Interrupted e private_directory preserva AlreadyExists. Manter as três políticas de erro locais, distintas de errno::of que traduz número Darwin positivo.

## Linux · fila 849–1000

[Levantamento anterior](rodada_linux.md). Em sockets, app_network_of usa a guarda que bind, connect e get_option já detêm. app_network adquire a guarda quando o chamador ainda não resolveu a tabela. As variantes de vínculo, conexão e escuta de INET têm consumidores e estados distintos. Os adaptadores de syscall resolvem fd e argumentos. As operações da ponta verificam endereço e estado antes de iniciar transporte. O último descritor encerra o transporte. Em local.rs:262 cycle_from é a implementação e a declaração anterior no trait não constitui outra implementação. Manter direitos de transporte de propriedades separados dos pares comuns e validar vetores antes de publicar descritores.

Em supervision.rs as quatro entradas de fixture combinam papéis diferentes antes do supervisor comum. A autoridade para ativar essas fixtures não muda. No escalonamento, Scheduling::policy projeta estado já obtido e policy(target) resolve a thread. A política de disco é aplicada no ponto de E/S e revogada durante a retirada do anexo. O portador de frame mantém entradas FFI próprias, distintas da seleção de syscall. Evitar contagem duplicada da declaração assembly e da implementação Rust. A ABI usa snapshots para process_vm_readv e mantém controle de PID e permissões na operação.

### Palavras de 64 bits

Origem da fila linux 921 em sockets/mod.rs:138, localizada na linha 131 antes da transferência. GitNexus encontrou cinco chamadores e seis afetados. Usos em message, message_of, set_option e decode passam deslocamentos em bytes. O mesmo contrato já existe em shared/codecs/binary/little_endian.rs:12, com 11 chamadas e 34 afetados. A leitura de sockets foi substituída por importação com alias, mantendo os nomes locais. Binder/mod.rs:68 u64_field aceita índices de campos e faz a tradução por oito para o mesmo leitor. Há dois consumidores diretos e três afetados. Os índices existentes em write_read e submit_parcel são literais de zero a sete em cabeçalhos de extensão conhecida. A verificação de acesso e comprimento permanece antes da leitura. O codec comum só trata fatias já validadas.

A coordenação, Shared, Interfaces/Platforms e Subsystems concordaram em usar o codec existente. Os leitores do host em window/packet e iosurface_hub/publication operam com arrays de tamanho fixo. Nenhuma decisão de protocolo foi movida para Shared. O piloto R241-LW1 usa o módulo real por caminho e verifica o primeiro e o último campos e uma fatia desalinhada. Recibos de 30/12/2026. Vermelho 202903.BtVZoDIF pela ausência de delegação. A primeira rodada 202916.vFcvs053 revelou E0433 nos quatro casos INET por referências prévias ao contrato de bytes do Core. O piloto passou a montar UNIT_CONTRACT. Verde 202946.3dVBjUkV, dez casos incluindo R249-SUB1–3, R241-LI1–4, R241-SV2 e R251-LKU14. Este último verifica a ordem do controle do cabeçalho, inclusive recusa sem leitura. Nenhuma mudança de capacidade ou de custo declarada.

## Linux · arquivos 160–325

A [revisão de arquivos](rodada_linux.md) distingue o objeto publicado, a entrada do descritor e a autorização de leitura. Em file_syscalls/mod.rs:77 openat obtém Unverified, solta FILES durante a conferência, read_at lê por posição e same_version confronta os metadados. Duas primeiras aberturas concorrentes podem repetir o cálculo. A redução desse custo é hipótese pendente de medição. A partir de exports.rs a prova cobre a origem, ao passo que protected.rs detém o vínculo do registro selado com o recurso, inclusive a recuperação. Manter a consulta e a alteração de estado separadas pelas respectivas guardas.

As operações de abertura conservam a referência de conexão durante a liberação da tabela. A operação que publica duas pontas desfaz a primeira se a segunda falhar. A entrega em Binder tem direitos e perfis distintos da publicação simples. Na duplicação, publish_duplicate conserva a referência INET, e close usa unlink para remover inscrições epoll e liberar travas. Nos caminhos fora dos domínios, unowned.rs:95–117 usa o primeiro componente para distinguir EROFS de EACCES. Essa regra pertence ao contrato Linux de montagem e não a um normalizador genérico de caminhos.

## Linux · arquivos 326–468

A fonte atual corrige dois detalhes da [revisão anterior](rodada_linux.md). Em descriptors/volume/mod.rs:291 settle extrai o resultado ou erro de Outcome. A aplicação da política de E/S pertence a threads/scheduling.rs:87. O primeiro não define nem propaga política de thread. Em volume/opening.rs:7 o item 392 é parent, que usa shared::resolve no ramo compartilhado e mantém a distinção entre atravessar e alterar. O mesmo módulo delimita escopo de aplicativo em arquivos publicados. O código de publicação materializa identidade antes da troca do nome e descarta o estágio em falha. A retenção de índices controla identidade do arquivo e encerramento por referência. Os sete itens 462–468 são auxiliares de teste.

A comparação de package_directory em volume/opening.rs:226 com core/app/activity/visual/neighbors/code.rs:136 mostrou contratos distintos. O primeiro delimita um diretório com dois sufixos fixos de 24 bytes incluindo preenchimento. O segundo extrai pacote de um caminho de base.apk e admite identificadores variáveis não vazios. A geração de nomes pertence a android/package/app_info/identity.rs. Shared, Interfaces e Platforms não usam esse prefixo. Não substituir um predicado pelo outro. Exercitar sufixos de 23, 24 e 25 bytes, grafia e presença de base.apk na eventual unificação de constantes.

O recibo da consolidação de palavras LE em a3ed6689 abrange duas chamadas Binder e cinco de sockets. As duas implementações de message ficam em sockets/mod.rs e sockets/packets.rs. A revisão de Shared confirmou a diferença entre índices e bytes.

## Linux · arquivos 469–611

O caminho de eventfd associa contador e notificações do pipe. A espera por incremento ou leitura ocorre fora das guardas de FILES e SPACE. Em inotify, os métodos internos add e remove atuam em inscrições existentes. Os homônimos da fronteira de syscall resolvem descritor e caminho. O snapshot externo evita duplicar mudanças do próprio processo. Em scan_io::record a observação de arquivos visuais ocorre antes da verificação de ACTIVE para os contadores gerais. O segundo record do arquivo é Counts::record, que separa mapa de leitura e volume de chamadas. A amostra não sinaliza prontidão.

Em descriptors/mod.rs:66 o item 587 é NeighborNode::of. A descrição anterior como dispositivo corresponde ao método seguinte. O alias Node::of em opening.rs:565 explica a ausência da chamada produtiva no grafo. Ele classifica base.apk, diretório e biblioteca antes da consulta ao canal autorizado. O prefixo APP_DIR_PREFIX em core/constants/android/storage.rs:5 não inclui os marcadores de diretório e tem apenas consumo privado por installd no subsistema. A política não permite dependência Linux para core/constants. Manter a classificação de nó, a gramática de diretório e a extração de nome por vizinhança separadas. As posições 568–569 distinguem a adaptação de fixture e a emissão produtiva via append_hex em verity/store.

### CRC do arquivo de configuração

Em procfs.rs:223 gzip_stored monta a configuração do convidado em um bloco sem compressão. A soma IEEE refletida duplicava o polinômio, valor inicial e complemento final de shared/algorithms/checksum.rs:42. Subsystems, Shared, Interfaces, Platforms e coordenação aprovaram a substituição apenas do cálculo. O enquadramento do arquivo e o limite u16 pertencem à projeção de procfs. O algoritmo de Shared é pub(crate) e devolve a soma já complementada. O grafo mostrou quatro chamadas e 32 afetados no codec, que permaneceu intacto. No gerador são dois chamadores e dois afetados.

R241-GZ1, teste isolado com os originais do codec, configuração e gerador. Compara toda a saída com um quadro independente montado em Python e CRC de zlib. A descompressão pelo leitor gzip precisa devolver os bytes originais para configuração real, vazio, 123456789, os 256 valores e bloco de 65.535 bytes. O controle negativo em processo separado exige saída 101 e diagnóstico de comprimento para 65.536 bytes. Vermelho 203802.VovltBlu em 30/12/2026 por ausência da delegação após validar comportamento. Verde 203817.Rjab6GTj. Não foi medida velocidade. A consolidação do algoritmo não elimina a função gzip_stored.

## Complemento Linux e revisão cruzada

Os 107 registros restantes de Linux em revisoes.tsv complementam a fila congelada. As referências individuais apontam a análise do contrato de origem. O cruzamento de chamadas do GitNexus com os arquivos confirma que sockets/mod.rs conserva a classificação de descritores e direitos sob FILES. A migração histórica f6258dee de endpoint para route abrange as consultas de endpoints e options. look_up adquire a guarda quando o chamador ainda não a tem. R251-LKU3 e R251-LKU4 documentam os controles históricos. Revisão cruzada e relatório incremental continuam pendentes.

O recheck_location de verity/store.rs#44:4#hex em 19a7253d identificou erro de correspondência. O diff 0ff4ee7a e a chamada object_name → shared/algorithms/digest.rs#44:15#append_hex comprovam a convergência em produção. O homônimo em linha 46 apenas usa digest_hex em teste. Shared conferiu a origem. O relatório deve reavaliar o destino. O piloto R241-GZ1 corresponde ao commit 19a7253d.

## Prefixo de dados de usuário

Core, Shared, Interfaces e Platforms concordam com core/constants/paths.rs como dono de APPLICATION_SUPPORT. policy.tsv autoriza essa aresta. A abertura de apksig-v1 continua componente a componente com descritores em package/signature/cache.rs. Os literais de fixture em cache.rs e signature/mod.rs ficam independentes. settings_path atende load_enabled e save_enabled, com impacto alto no grafo. A busca em fonte encontrou sete chamadas em facades/accounts/vault/revision.rs e sete nos testes para accounts_dir, ausentes no grafo. As dez revisões à frente do grafo não mudavam esses arquivos antes da edição.

R241-SUP2 usa os dois corpos de produção e a constante real contra literais independentes. Quatro homes cobrem vazio, relativo, absoluto com separador e bytes não UTF-8. O teste de persistência e entrada corrompida de microG continua intacto. Em 30/12/2026 o piloto falhou em 204419.HRZZOPpL por falta da referência e em 204438.8j8R74Fh por E0425 antes da publicação da constante. Verde 204456.ILepkx6v. A prova é lexical, sem abertura de contas ou exposição de dados.

## Catálogo ART

O include de platforms/macos/thread_pointer/library.rs compartilha a tabela linux/arch/aarch64_darwin/art-images.tsv com sete consumidores de testes e extração, entre eles differential/m03.rs, hwui_catalog.rs e fixtures/aosp-profile/audit/run.sh. android/runtime/profile.rs documenta a ligação dos digests. Em consenso com Platforms, manter o catálogo do convidado e registrar a aresta de dados para revisão. inspect_fixed_code calcula o hash em leitura única e não recebe layout. execution não pode depender de Linux. Uma nova leitura, inversão de chamada no sinal ou repetição do parser exigiria revalidar as garantias de RELRO e W^X.

## Leituras unsigned sobre campos validados

O papel do Shared é a conversão little-endian em posição de byte já admitida. O dono do ABI preserva validações, casts, política de máscaras e campos com sinal. Os pareceres de Shared, Core, Interfaces e Platforms concordaram com a separação. O levantamento do Shared e a conferência em fonte identificaram 22 expressões. As operações em arrays completos e os caminhos que retornam erro na própria conversão ficaram locais.

- d140a2ce. guest_abi/iovec.rs entrega os campos 0 e 8 de cada linha de 16 bytes de chunks_exact. dispatch::process_vm_readv, streams::write e vectors e três implementações de mensagem permanecem responsáveis pelos segmentos. linux/fd_events.rs mantém pollfd.fd em i32 e lê a máscara na posição 4 de cada registro de 8 bytes. GitNexus deu impacto alto para entries. A aresta wait → poll também inclui a chamada da plataforma. R241-LW2 vermelho 204821.glgiWEzl. Em 204915.BIjkHzE3 passaram 11 de 12. R241-LCX5 encontrou E0433 no extrator de streams, que não incluía o contrato Core de unidades. A inclusão de UNIT_CONTRACT corrigiu esse piloto em 205401.N4xjymRg. R243-IOV1–3, R251-POLL1–3 e R241-LI1–4 completam o recorte.
- ffc19410. signals/actions.rs usa 0, 8, 16 e 24 nos 32 bytes de sigaction. alt_stack.rs usa 0 e 16 nos 24 de sigaltstack, mantendo flags com sinal. network_config.rs lê quatro palavras em attr de 256 e uma em owner de 8. binder/ioctl.rs usa info e object de 24 com deslocamentos de 0 e 4, 8, 16 respectivamente. A chamada em dispatch.rs:237 foi conferida pela fonte devido à reexportação. capabilities.rs conserva pid assinado. inet/messages.rs extrai msg_namelen na posição 8 do cabeçalho de 56. endpoints.rs usa 0, 4 e 8 para bind_uevent de 12. ashmem.rs mantém a subtração verificada dos 88 bytes e índices de palavra de 0 a 14 usados no layout.
- R241-LW3 vermelho 205607.50E6VfSG e verde 205657.gp5DUmqV com R249-IOC1–4, R241-GB01 e R241-LI1–4, 10/10. O piloto dos campos compara as expressões do código com o oráculo independente de inteiros Python e o módulo real sobre entrada desalinhada. Não executa todas as syscalls. Shared conferiu as 19 expressões de LW3, incluindo larguras, casts e limites. O coordenador verificou 15 testes nativos do grupo LW2 e LW3 em 1mLkbr9v.

## Capacidades de sockets

e64487e5 preserva o transporte de Android. A única consulta de capacidade em subsystems é sockets/options.rs. O construtor de PacketStream também atende display, lmkd e Binder, que não consultam o padrão. A proposta inicial de passar um padrão no construtor foi descartada após o levantamento. Platforms propôs representar ausência com zero interno e devolver Option. O único setter recebe NonZeroI32 e preserva a publicação após sucesso sob a trava do emissor. O piso físico de Darwin é propriedade de Platforms. O limite pedido, a duplicação e os pisos 2048 e 256 de Unix pertencem à camada Linux. INET compartilha apenas o padrão de 212992 e mantém sua própria multiplicação saturada.

O contrato de R241-PKT1 compara a resposta a solicitações de i32 mínimo, zero, 64, 129, 1025, teto e i32 máximo, nos dois sentidos. R251-SHD1 e 2 conservam a tabela anterior. O log registra o pedido quando seus quatro bytes são efetivamente lidos. O dublê grava cada entrega de capacidade e confirma a ausência de guardas durante a passagem ao transporte. A solicitação de 64 corresponde a uma entrega única de 2048 no envio. O primeiro vermelho 205933.tCFvTiZk mostrou o comportamento do dublê anterior. O segundo 210007.b4FPgHqM mostrou E0605 e E0308 diante da nova interface. Verdes 210045.ZyQST3Ki e 210102.51LwTwHa, 8/8 incluindo R241-LCX4 e R241-LI1–4. Os pilotos de INET não validam todos os ramos de getsockopt. Platforms registrou a prova de falha nativa em 210031.tg3SNb2o. O coordenador confirmou 27 testes nativos em kJhYrJLi.

A revisão de endpoint com Shared distinguiu R251-LKU3 e 4, que exercitam a rota de transferência, das chamadas históricas diretas. R251-SHD1 e 2 cobrem get_option, set_option, get_peer_name e get_own_name. R241-LCX4 cobre SO_PEERCRED. A revisão da identidade de endpoint pelo Core é independente da mudança de capacidade.

A retomada consultou ctx_resume e a fonte indexada da árvore, conferiu o delta do grafo pelos arquivos e usou daily git status. Durante a sincronização central, uma consulta local MCP retornou database is locked. A repetição via MCP direto recuperou o primeiro diagnóstico. ctx_stats direto expirou em 300 segundos e a consulta local stdio retornou as métricas históricas de 51.887 chamadas do projeto, sem atribuição de consumo individual. Não houve investigação pelo terminal para contornar essas falhas.

## Destinos posteriores à fila inicial

O cruzamento dos dez destinos indicados por Shared com revisoes.tsv, posicoes_onda2.tsv e a fila congelada confirmou a ausência da dupla arquivo e método nas três fontes. Os dez create são registrados à parte dos métodos originais. O histórico Git por introdução do símbolo deu 48a2c7d1 para os dois auxiliares de ambiente, 0ff4ee7a para page_segments e f6258dee para as sete entradas Linux.

Em environment, inspect repassa digest e bytes de validate, enquanto container_package combina o limite do container com o nome Android. Em execution, a janela ELF de page_segments serve aligned_copy e finalize_compat_4k_protections. Em Linux, file_syscalls/io.rs:79 consome read_source, nove rotas publicam via place, open usa place_transaction, volume_watch exige a autorização combinada de observed e unowned.rs:239 e file_syscalls/metadata.rs:190 precisam da consulta on_volume. R251-DOF1 é estrutural e não demonstra sozinho os cenários de publicação ou EMFILE. Não identifiquei prova isolada de on_volume. Essas lacunas continuam pendentes. Os demais testes de origem estão indicados para revisão e não foram reexecutados neste recorte.

### sysinfo

O único getloadavg em src estava dentro de sysinfo. O grafo atribui a syscall uma chamada direta e impacto baixo. Há duas chamadas de system_information incluindo o teste de layout, com impacto alto. Sem alterações prévias no recorte após 649fecb6. A separação aprovada por Core, Shared e Platforms coloca o acesso nativo e o tratamento de leituras parciais em process::load_average. O Linux mantém a ordem de falhas, a subtração verificada de páginas especulativas e a escala da ABI. Nenhum extrator anterior de sysinfo ou getloadavg foi identificado em tests/reconstrucao.

Em 30/12/2026, R241-SYSINFO1 falhou em 210334.rMxLkoXx ao detectar a chamada nativa no Linux e passou em 210437.HfqukF97. O dublê confere todos os 112 bytes, endereço e quantidade de escritas, com quatro controles de falha sem escrita. A prova separada em Platforms registrou 210353.JtGfI2kB e 210410.xDOP9mWr. O commit de introdução nos create é distinto da transferência posterior da leitura para o host.

## Raiz Android

Foram cotejados 50 métodos de oito arquivos com as referências históricas indicadas individualmente. Em binary_xml a leitura de índice e a emissão de índice se chamam intern mas têm estados opostos. A tabela de leitura resolve uma referência de entrada. A escrita precisa recalcular índices após remoção, incluindo os registros não relacionados. O comprimento é big-endian e os textos permanecem em UTF modificado opaco. A gramática de SettingsState separa namespaceHashes. Os controles de instalação continuam em package/settings e as regras de configuração no consumidor user_settings.

Gatekeeper e storaged têm consumidores fora de src em tests/differential/m03.rs:390,403,479. O primeiro admite consulta restrita da identidade sem inscrição. O segundo rejeita histórico não vazio para não descartá-lo. Os dois contratos de serviço mantêm seus próprios perfis de admissão. O endpoint de suspend_blocker é criado em binder/context_transport/endpoint.rs:117. O estado real da asserção e os eventos de contagem têm responsabilidades separadas. Em inode, a identidade persistida usada por installd e pelo volume Linux continua distinta do nome aleatório de apagamento e da expressão de confinamento. Em uuid, a máscara de versão e variante e o formato de 36 bytes pertencem aos consumidores Android. O predicado uuid_text do Core apenas valida texto existente. VisualFixture continua projetando o catálogo de admissão para o apresentador. Não houve mudança de produção neste recorte. As referências a chamadas de testes constituem inspeção e não execução.

### Verificação complementar de descritores

A lacuna de prova isolada de on_volume, place e place_transaction foi tratada em 30/12/2026 com R241-DPL1 e R241-DPL2. O recibo 210821.LnefiCDT contém duas aprovações. O piloto de alocação executa next_fd, next_fd_from, place e place_transaction reais com três posições de teste. Confere a não avaliação do nome em tabela cheia, EMFILE sem mutação, reutilização do menor número, flags, deslocamento e preservação de bytes não UTF-8. O piloto de resolução usa volume_at e on_volume reais com concessões e consultas locais controladas. Verifica ausência, atribuição, precedência das concessões, byte nulo, escopo de aplicativo, restrição de APK e propagação de Pending para componente ascendente. Os ramos completos em unowned.rs e metadata.rs continuam distintos da prova do predicado.

A execução em diretórios temporários independentes coincidiu com MEKb9Edu do coordenador. Ela comprova os contratos funcionais do piloto e não serve para comparação de tempos. Não houve repetição nem alteração de produção. R251-DOF1 permanece apenas como verificação estrutural.

## Admissão Android e arestas de Foundation

O símbolo removido em android/admission/digest.rs#49:15#hex recebeu decisão de merge. O histórico f4b92f86 mostra hex_text(value, 64) no corpo antigo, igual a core/foundation/identity.rs#22:15#hex. Em contraste com o antigo auxiliar de manifest, a largura é fixa. Shared e Core confirmaram a correspondência. R247-IDT1 inclui controles de representação. O registro de bind_session e registry::row continua condicionado à validade de digest e assinatura. O alias hex_digest em package/signature/mod.rs:26 atende contents, signature/cache e signature/verifier. O alias de mesmo nome em core/app/activity/visual/installation_identity.rs vem diretamente de Core. A regra decimal do catálogo exige valor positivo e gramática sem sinal. A distinção entre tupla compilada de lançamento, consulta por digest e sessão vinculada permanece em AdmittedApp.

A busca em fontes Rust Android encontrou três referências explícitas a foundation. Apenas a entrada em admission/digest.rs:49 reexporta identidade. As outras são activity/authority/opening.rs:210 para a espera do compositor e binder/context_transport/mod.rs:672 para observação dos resultados de threads. O grafo não cobre todos os canais e reexports. A conferência em session.rs:143 atesta consumo da prontidão, e em client.rs e endpoint.rs distingue o tráfego de acesso e o de slots. policy.tsv não admite essas arestas. Foram registradas como pendentes sem movimento, adaptador ou mudança de política. A migração de getloadavg para o host consta de 677e7656.

## Intent, runtime, vold, WebView e Zygote

O levantamento confrontou 68 entradas dos cinco diretórios com o grafo e os arquivos de origem. As formas de Intent permanecem separadas por perfil de Parcel. Os pontos de decisão efetivos para callbacks e encaminhamento de ações aparecem em activity/authority/handoff/request.rs:235,436,463,479,515,552. Em ART as bibliotecas dependem do papel e a política de compatibilidade depende do SDK. A lista de mudanças transmitida pelo Zygote exige sua própria verificação na fronteira de comando. O canal deve recolher o worker ao encerrar. O serviço Vold separa a autenticação do pedido, o estado do listener e a concessão por geração do armazenamento CE. A verificação de marcador, EOF ou byte inesperado permanece no dono da concessão.

Em web/mod.rs a verificação de HEAD continua antes da extração de palavras. Piece::decode emprega o mesmo leitor u32_at do Shared nos deslocamentos 0, 4, 8, 12 e 16. O campo de tipo, o marcador de continuação e o tamanho são verificados antes de esperar pelo corpo. O grafo registrou impacto baixo, apenas Pages::receive. Shared e Platforms concordaram com essa divisão. R241-WP1 comprova todos os prefixos truncados de uma peça UTF-8, múltiplas peças, entrada desalinhada, tipos fora do intervalo e reservado, marcador inválido, UTF-8 inválido, máximo de 240000 e excesso. O primeiro resultado de 30/12/2026 foi vermelho 211825.ofVKJinK pela ausência do leitor compartilhado. Verde 211914.ZsKdi9Dl com R251-CNP3 e R251-NATIVE3, 3/3. O piloto de canal privado agora inclui o codec real. As verificações de código do provedor não foram alteradas ou executadas.

Durante a inspeção do vermelho, duas chamadas por stdio ao Context Mode encontraram o banco ocupado. A consulta direta ao mesmo MCP confirmou a causa e o espaço disponível antes da execução sequencial coordenada com Platforms. A etapa usou daily git status e não recorreu a leituras diretas de arquivos pelo terminal.

## Transporte Binder e permissões

Em context_transport, o grafo liga run_endpoint aos dois caminhos serve_with_observer e serve_endpoint. O encaminhamento por métodos remotos precisou de conferência na fonte em domain/connection.rs. node_counts é consumido na linha 212, receive_parcel nas linhas 241, 256 e 281. O cliente também atende bridge/mod.rs:137 e bridge/outgoing.rs:130. Em consenso com os três responsáveis, o codec de palavras recebe apenas campos sem sinal após read_exact. Os quadros de controle têm larguras distintas por operação e receptor. Status, despacho, autorização e ordem de leitura continuam locais.

R241-BF1 usa nove quadros e todos os prefixos incompletos. Extrai as leituras integrais da fonte, exige os acessos por campo e confere os bytes com o oráculo independente de Python. Não substitui uma sessão Binder. Em 30/12/2026 houve vermelho 212258.6CzGR3Ga. R241-BF1 e R251-CNP8 passaram em 212342.nbroWkvd. Os quatro R249-BUF encontraram E0425 em KIB no extrator de MAX_PARCEL. A inclusão das constantes reais e do codec compartilhado no piloto resolveu o grupo em 212428.Bh76Hm2W, 4/4.

Em permissions, o agrupamento de solicitações é condicionado ao SDK e exclui segundo plano. A UI administrativa não autoriza os nomes. O método apply consulta as permissões de runtime declaradas e trata acessos especiais por nome. Interfaces confirmou a distinção de escopo. As duas funções parse de decisions.rs atendem formatos distintos. O registro completo tem proprietário, limite e gramática validados, e sua atualização requer as travas do container e do escritor. A escolha individual usa vocabulário fechado com recusa temporária e recusa permanente.

## Revisão das representações de identidade

O histórico 48a2c7d1 transferiu o predicado de largura variável de environment/manifest.rs para Foundation e f4b92f86 transferiu o wrapper de 64 de android/admission/digest.rs. A migração subsequente moveu ambos os corpos para shared/algorithms/digest.rs, preservando as APIs por reexportação. O primeiro corresponde a hex_text na linha 101 e o segundo a hex na linha 109. A nova aresta Android → Shared é autorizada. As arestas de sincronização e monitoramento em Foundation permanecem abertas. A prévia em que três dependências estavam pendentes é anterior à transferência do predicado.

O levantamento confirmou bind_session:80,81,86 e registry::row:36. A reexportação de package/signature/mod.rs:26 é usada por contents:53,63, signature/cache:77,96 e signature/verifier:158,211,286,295,303. No manifesto os usos de 64 ficam em 166 e 427, o de 32 em 332. A semântica estrita em minúsculas difere da conversão em bytes de parse_digest_hex e de valores de plataforma que aceitam maiúsculas. Campos de UUID e autenticação dos arquivos mantêm seus próprios contratos.

R247-APX1 vermelho 212519.aKwSMV5y pelo dono anterior. Foram preservados os fingerprints históricos dos corpos. O extrator de profile_lock usa java_name, package_name e class_name e não precisa da mudança. Em 212723.In4jAbbA passaram 10 de 11 pilotos, incluindo os consumidores de receipt_codec, container_digest e publication_record. R249-ZR3 revelou a ausência de core/constants/android/identity.rs no extrator de admission_cost, e 212844.JmKvM81Q revelou a dependência irmã selinux.rs. Com ambos os módulos reais, R249-ZR3 e R247-ADM1–3 passaram em 212907.4Dj5vRXb, total final 11/11. Os testes da operação compartilhada e de outros consumidores do Core ficam com os respectivos responsáveis.

### Recibos e posições após publicação

O commit 8910fc7e contém a migração de Binder. Shared confirmou 18 expressões antigas convertidas em 23 pontos explícitos de leitura, 13 u32 e dez u64, após substituição das closures de metadados. A contagem dos pontos de leitura não é contagem de métodos ou de execuções. Em f272f208 os dois predicados hexadecimais passaram a Shared e os 18 pilotos de Core foram confirmados em 5gpXy0wP. Details::take também aplica list(..., hex) à linhagem e aos signatários em environment/manifest.rs:349,370. O caminho de largura 32 está na linha 332. O predicado uuid_text permanece no Core em foundation/identity.rs:16:15, com pendência de dependência para device_path e settings_array em Linux.

## netd e raízes do sistema

O grafo e as chamadas em processes/companions.rs:83 e tests/differential/m03.rs:447,449,453 distinguem o transporte por processo e o plano de controle INetd. Os canais não concedem acesso de rede pela mera publicação de IDnsResolver. A passagem de descritor depende do resultado de abertura e da verificação de destino. A política de coordenar os estados e a permissão por UID segue separada das consultas por appId e geração.

O ADR 106 fixa o conjunto de autoridades nas raízes de sistema do macOS sem as inclusões individuais do usuário. No commit 03e08705, trust_store::system_roots_pem é a única leitura de produção do arquivo fixo /etc/ssl/cert.pem sob keystore. A constante independente HOST_ROOTS permanece restrita ao teste existente. Não há fonte alternativa. A nomeação, o processamento de certificados e a ordem de erros permanecem em Android. app_snapshot.rs:252 recebe a lista antes de abrir o destino.

R241-ROOT1 vermelho 213338.6UmR3ye1 e verde 213500.4G67QicN. A prova executa o corpo de roots e o prefixo de add_trusted_roots até a primeira abertura de destino, interceptada por uma falha explícita se atingida. A leitura e a interpretação são dublês determinísticos. Os controles de erro nativo e formato inválido não alcançaram o destino e o texto chegou sem alteração ao interpretador. Platforms verificou separadamente o leitor em 213409.UgbsMJYQ e 213434.UfVeWW1W.

A conversão de campos de netd/control.rs usa u64_at nas posições 1 e 9 e u32_at nas posições 9 e 13 com entrada fixa de 17 bytes. Os dois códigos de cookie continuam consumindo os oito bytes finais. O receptor em context_transport/endpoint.rs:186 lê o quadro completo primeiro. Em certificates.rs apenas a leitura inicial de quatro bytes de uma sequência fixa de 16 foi delegada. Os pilotos R241-NETD1 e 2 falharam antes da troca em 213927.kcz4Gexl e passaram em 214003.5BHblTII. O primeiro cobre codificação, leitura de campos, bits reservados e geração inválida. O segundo usa sequência controlada para comprovar ordem de bytes, zeros iniciais, colisão de nomes e propagação de erro. Não executa o digest nativo.

Shared identificou usos de decisões de permissões que o grafo não cobria. O cruzamento da fonte confirmou permission_choices.rs:49,85,88,90,165 e neighbors/identity.rs:63. Foram acrescentadas também as chamadas de installed_for, may_open_all_files, battery_optimization e may_offer_installs em processos do Core e na autoridade Android.

## Áudio Android

Os 48 métodos de audio mantêm Binder, política de volume, identidade e notificação sob o contrato Android. A revisão combinou GitNexus, fontes de produção, testes no módulo e tdd_service_owners.md. Métodos de trait como answer e died passam pelo serviço registrado. Core chama serve_silent em binder_domain/direct/mod.rs:123. O despachante audioserver de tests/differential/m03.rs:422–426 cobre as entradas públicas serve e observe ausentes na busca limitada a src.

O aviso unidirecional em events.rs:22 exige PID zero, enquanto system_server em protocol.rs:8 exige PID diferente de zero. Os dois verificam UID e contexto. Unificar esses predicados mudaria a autorização. A liberação do nó revoga as referências de sessão. A morte de um handle remove somente clientes associados e preserva o tratamento de falha de forget. A resposta do player, os códigos da política e o orçamento do serviço de parâmetros seguem regras próprias. Referências de testes indicam cobertura identificada, sem nova execução.

Na retomada o cliente de ctx_resume demorou e a chamada stdio local retornou sessão sem entradas. A busca pela fonte do parecer recuperou R241-BF1. Interrompi uma busca recursiva lenta de m03.rs no Context Mode e confirmei os dois consumidores pelo conteúdo versionado com ctx_execute.

## Binder, objetos da ponte e política

Em d0f5bc91 seis métodos delegam somente a leitura de campos little-endian sem sinal ao módulo Shared. Os 47 contratos de bridge/{outgoing,wire}, parcel/rights e policy/access continuam com Android. Em GitNexus 09d18492 outgoing, submit, file_offset e translate_object tiveram impacto baixo. Para read e access_vector o grafo foi inconclusivo. A fonte confirma as chamadas da ponte e de domain/context.rs:217. A busca textual de Parcel::new encontrou 263 ocorrências em 96 arquivos, incluindo testes. É limite de investigação, sem afirmar resolução de cada alias.

- R241-BF2 verifica os 22 prefixos incompletos do cabeçalho, duas mensagens consecutivas, a tabela, o marcador e o fim do objeto com soma verificada. O extrator exige os campos de outgoing e submit. A prova de tradução de saída é R241-BB3. A submissão completa requer integração.
- R241-BF3 usa file_offset e transfer reais, com endpoint de prova. Verifica posição desalinhada, fim inválido, sobreposição, overflow, flag, endereço e cookie ao retornar ao dono. translate_object só recebe objetos de 24 bytes validados. O predicado returns de Parcel mantém Option em campos potencialmente ausentes. withhold preserva a seleção por i32.
- R241-BF4 usa a conexão da política, todos os prefixos incompletos do vetor, aposentadoria depois de erro e seis valores distintos após read_exact. Código de ausência independente no R241-BA1.

A revisão com Core, Shared e Interfaces preservou o controle de permissões, a conversão de tipos e os erros no dono. R241-BF2/3/4 falharam apenas nas exigências de delegação em 215215.GNC7QBE6. Passaram com R241-BB1–5, R241-BA1, R249-BOW2, R249-CDN2 e R165-HREG1/2 em 215309.1JPuMz4U, 13 casos. Os cinco extratores ajustados não constam de legado.tsv. As verificações originais foram mantidas com os módulos reais de constantes, palavras e encerramento de canal. Os demais testes indicados na fase são referências, sem atribuir nova execução.

## Suplemento Android de cinco criações

Conferi ausência das cinco origens nas filas históricas, revisoes.tsv e posicoes_onda2.tsv por arquivo e nome. O histórico de cada definição consta do TSV. O grafo 1dcef85a confirma supervise_observed, app_writer, decode, verify_identity e Reporter::answer. A passagem por and_then(Self::fields) em Identity::verify exigiu complementar o grafo pela fonte. A mesma revisão confirmou as nove ligações de Binder aos leitores de Shared, incluindo word de read e word e long de translate_object.

R241-INODE1 passou em 215912.uXGQsfoI. O piloto usa as funções reais com leitura simulada de atributo. Verifica ausência, dados malformados ainda presentes, quatro divergências de identidade, igualdade e falha propagada. Não comprova persistência de atributos no sistema de arquivos. Shared não detém gramática equivalente. Platforms conserva o acesso ao atributo e Android distingue presença de validade. Os controles de artd e INetd são referências anteriores.

## Health Android e observação

Nos 45 métodos de health, o serviço interpreta a fonte de energia, administra os callbacks e responde ao Binder. inspection observa transições de inscrição após a execução em Health, sem substituir sua leitura de energia. O Core recebe o evento em gate_trace.rs:73 e as entradas públicas de prova têm chamadores em tests/differential/m03.rs:764 e 787.

GitNexus e leitura da fonte distinguiram quatro implementações de Peers em HostService, o comportamento padrão de acknowledge_late e os pares de teste. Os auxiliares de reconstrucao_health e reconstrucao_trim exercem morte, reativação e liberação de recursos. Permanecem sob a fixture do próprio serviço. R165-HREG1 e HREG2 foram exercitados pela prova de Binder. Os demais vínculos de teste identificam controles anteriores. Não houve alteração de instrumentação nem nova medição.

## Inspeção e verificação de APK

c8cb1933 inclui R241-INODE1 e a leitura limitada de APK. GitNexus e Context Mode confirmaram três consumidores com o mesmo limite e impacto baixo. O consenso entre Core, Shared, Platforms e Android foi manter em package::read_apk_prefix a leitura bruta do teto mais um byte, com reserva zero ou o tamanho previamente verificado. R241-APKR1 e R241-APKR2 controlam limites e ordem. O coordenador conservou o vermelho DvUws5IV e a prova conjunta.

installed conserva digest, conferência no volume e verificação de perfil nessa ordem. read_stream mantém o erro de leitura Android e check_apk_size. O verificador confere digest e cache antes de clonar, conferir tamanho e reposicionar. O byte excedente chega ao consumidor. As variantes de seleção de arquivo do host e leitura do JAR têm contratos próprios.

A origem signature/verifier.rs#260:25#hex_digest aceitava precisamente 64 dígitos hexadecimais minúsculos. A revisão anterior a 48a2c7d1 confirma a gramática. O alias em signature/mod.rs segue admission::hex até a origem comum de f272f208.

f6258dee substituiu os três consumidores de verify_for_storage por verify_for_storage_with_digest em approval, launch e staging. A busca textual e o grafo não encontraram consumidor Rust restante do invólucro. R247-REC6 exige a guarda keystore e REC4 controla o conjunto de métodos. Acrescentar cfg(test) antes da guarda conservaria a substring e mudaria a semântica sem consumidor de teste. Aguardamos reconciliação explícita desses controles.

A dependência de empacotamento em verifier.rs:99 confirma confianca.md:16. O arquivo Java atende diagnóstico e admissão. A política não permite Android depender de Interfaces. Os pares favorecem mover o adaptador para junto do verificador, preservando os 3338 bytes e SHA-256 fb7ef8cd54f707e4ab60c35608e754a9e9ebe2665dc83c9232d2fbb6b98fd3c7. Antes da transferência, controlar a ocorrência única de include_bytes, a localização real de REC6 e o hash de verifier em revised de REC4. A lista de compat_campaign.py:34 também precisa da nova localização. Como inclui o próprio script na impressão de ferramentas, a mudança invalida a reutilização de checkpoints anteriores.

## Keystore

A leitura de 25 métodos confrontou o grafo com os pontos de despacho em mod.rs e o chamador externo tests/differential/m03.rs:373. O sufixo do alias em import.rs:35 tem largura variável e veda zero à esquerda. A validação da senha em mod.rs:94 emprega a gramática de dígitos ASCII em ambas as caixas. Esses contratos divergem da representação minúscula de SHA-256 em Shared. As operações do hospedeiro continuam nas primitivas existentes. A autorização pelo principal, a revogação da sessão e o protocolo Binder permanecem no subsistema. Esta revisão não executou as provas indicadas.

O recibo adicional da leitura de APK foi recuperado por Shared. A série de oito casos em 220230.PW5uNREN inclui R241-APKR1 e R241-APKR2 após a reconciliação de assinaturas históricas.

## Contratos de conclusão e empacotamento

7fbee14a resolve wait_for_compositor e supervise_observed. A classificação anterior em Foundation não era permitida para Android. RULES.md atribui resultados de supervisão a contratos. O contrato de conclusão permanece no Core e os papéis, prazos e ordem continuam com cada chamador. Em GitNexus o segundo alcançou dois consumidores diretos e sete atingidos. A lacuna do primeiro foi resolvida em authority/session.rs:143 e nos testes. Depois do vermelho OFXm86M9 do coordenador, R249-BC1 e R248-BDM4 passaram em 220638.XPSLnL1z usando o módulo real.

b694217c resolve o empacotamento do Java com o proprietário Android. O risco do verificador no grafo era crítico, dois chamadores diretos e dezesseis atingidos. A mudança do arquivo preservou o hash completo acima antes e depois do rename. O único ajuste Rust foi o argumento de include_bytes. Interfaces confirmou R241-JAVA1 e R241-JAVA2 em NOQ04nCR após o vermelho oJsuQGTu. Os recibos de compatibilidade dependem da ferramenta de checkpoint atual. O invólucro verify_for_storage segue pendente por motivo independente.

## Registro de processos da sessão LMKD

Em e13ff5cc o contrato privado Process continua em Admitted e na fixture Fake. Os três métodos de ProcessIdentity, originados em 0722c5f4, não tinham consumidores. GitNexus por identificador exato deu zero entradas e impacto desconhecido nos três métodos. A confirmação veio da fonte. O registro de supervisão é Registry<Admitted> em mod.rs:58, inclusive a inicialização inferida em supervision.rs. O adaptador de pressure.rs opera sobre a identidade mantida pelo admitido. Os testes de registry.rs usam Registry<Fake>. O trait pub(super) não tem consumidores externos e a identidade nativa permanece inalterada.

O consenso entre os quatro donos permitiu retirar somente o impl do tipo bruto. A montagem anterior em lmkd_state.py recortava esse mesmo trecho antes de compilar. Substituí o recorte pelo registro integral de produção e incluí o diagnóstico real, também consumido por lmkd_split.py. O primeiro piloto R249-LMK7 falhou só por importar ProcessIdentity em 221115.J1lAVJFg. Com a remoção, R249-LMK7 e R243-LMS1–3 passaram em 221126.IpVVwSFl. O coordenador obteve 24 aprovações nativas em ToQA6AFk. As demais referências do TSV indicam cobertura histórica. Nenhum piloto isolado enviou sinal a processos reais.

## Identificadores de região e Settings

A gramática de uuid_text surgiu em 0838045c e não consta das filas originais. Registro a criação suplementar no destino de d8a802d0. A política vedava a dependência de Linux em Foundation. GitNexus e13ff5cc apontou impacto alto, com dois consumidores diretos e doze atingidos. Todos os usos de produção pertencem a ashmem. Após considerar Shared para o formato, os pares e o coordenador escolheram função privada em ashmem, com a validação de dígitos ainda em Shared. O dispositivo admite uma quebra final. A região de Settings exige tamanho de 4096 bytes, versão 4 e variante válida. A regra de host em sysctl.rs admite maiúsculas. O teste independente labels_are_version_4_uuids em Android permanece como oráculo.

R241-LR5/6 falharam pela ausência do método em NkeunmQx, depois passaram em KEHKpo5v com a implementação real de hex_text. O coordenador confirmou 5/5 com identity_text em 4X6ubcAx e 8/8 nativos em yOGNxioO.

Os 69 métodos de settings incluem código de produção e auxiliares de referência. A política de leitura, a distinção entre valor ausente e estado não modelado e a seleção por SDK pertencem ao provedor. A leitura do estado do volume chega por core/app/activity/volume.rs. O registro de geração conserva a aquisição somente após autorização e a publicação por Release/Acquire. O hex da fixture converte pares de caracteres em bytes para remontar os pedidos capturados. Ele não é um predicado de identidade. Os controles referenciados em Settings são históricos.

## Capturas Android e contrato de transação

Em cee7b064, `src/subsystems/android/capture.rs` passou a fornecer `field` e `hex` somente sob `cfg(test)`. As cinco definições anteriores estavam em `activity/mod.rs` e `package/authority/mod.rs` (ambos os auxiliares) e `package/parcel_info/mod.rs` (somente field). A reexportação de teste em activity mantém os consumidores em facades e display (window_manager, window_parcels, display_manager e window_session). A leitura de captura também alimenta bind e transaction. O grafo anterior apontou impacto crítico em activity com 10 diretos e 53 atingidos. Os auxiliares de teste não constavam como origens nas filas ou no recibo d1826e11. Não atribuí IDs de produção.

Shared, Interfaces e Core concordaram em manter o leitor de fixture no domínio Android e preservar os arquivos protegidos. A cobertura integral por SHA-256 em `base.tsv` excluiu da migração `activity/authority/tests.rs` (0b512e4d), `settings/tests.rs` (c2639b68) e `permissions/tests.rs` (ed697a96). Os dois primeiros mantêm field e hex, o último conserva field. Os 47 corpos de teste comparados mantiveram a soma conjunta 8b66afa8c5cc0b8206584d5530d538b53c624868847a23354a2222f066b98cd1. R241-CAPTURE1 falhou antes da extração (jwFaK4hM) e passou em RSLPtV0G com 234 mensagens das duas capturas e comparação independente de bytes.

O nativo uvn8wZCJ passou na comparação dos bytes e offsets e falhou em `activity/transaction/tests.rs:16` nos nomes curtos. A leitura dos dois auxiliares coincidiu com d8a802d0. Em 1100ef62^ a classe era curta e o escritor acrescentava o pacote. Em 1100ef62 a classe passou a vir qualificada também para a asserção. O teste permanece protegido por 3789772b em base.tsv. O grafo e13ff5cc não identificava o chamador de Item::write e atribuía homônimos a class. A fonte confirmou delivery.rs:13, encode.rs:48 e o ponteiro Item::class em tests.rs:11. A pasta não tinha delta até 65c845ba. Em fa04705c, `Item::wire_class` mantém o nome completo para o escritor e `Item::class` sob cfg(test) extrai estritamente o sufixo com PACKAGE. Nenhum mapeamento, assert ou byte de fixture foi substituído. O coordenador confirmou 666 aprovações e 6 ignorados em JGptjqdu.

## Arquivos privados e propriedades

Em 65c845ba, `execution/runner/input.rs::read_provider`, `android/package/signature/verifier.rs::{verifier,diagnose_file}` e `android/properties/persistent.rs::Persistent::open` delegam somente a abertura de leitura com O_NOFOLLOW e O_NONBLOCK a Platforms. Contratos de regularidade, tamanho, cópia, autenticação do JAR e erros permanecem locais. O lock de propriedades continua separado por exigir criação e escrita com modo 0600. R241-PATHOPEN1 cobre as rotas e R241-ER3 inclui a primitiva real no extrator do runner. A migração anterior do Java permanece em b694217c. R249-PRP5 extrai save e codec sem executar Persistent::open.

A política de leitura de `property_info` é comum a PropertyReader e SessionAreas. Core, Shared e Interfaces concordaram com um leitor local do serviço que mantém o teto sem sentinela. O proprietário fecha o arquivo antes de PropertyInfo::new ao mover File no primeiro caso. No segundo, passa &mut File e o descritor continua vivo até o retorno de open. O grafo e13ff5cc omitiu os cinco consumidores de PropertyReader::open confirmados em fonte e o supervisor Linux em supervision.rs:237 para SessionAreas::open. R241-PINFO1 detectou a ausência da função em CQRaPYau. jCS9NDKD aprovou R241-PINFO1 e R241-PSV1 com ordem de descarte, byte além do limite preservado e erros distintos de leitura e validação. O piloto usa um validador instrumentado e não prova a interpretação real do trie. O leitor de respostas do host em unix_stream admite EOF parcial e prazo próprio, enquanto o serviço exige leitura integral no prazo absoluto. Mantêm-se separados.

## Propriedades da sessão e recibo 698ed5b4

O recibo Rust de 698ed5b4 inclui `capture.rs` field (3:15), hex (8:15) e `properties/service.rs` read_info (45:15). Registrei os três destinos suplementares como create. Os leitores de captura permanecem ausentes da produção. A migração do leitor de propriedades em 698ed5b4 passou nos 46 testes nativos de T5Ihugpo. A classificação individual em fase_subsystems preserva as origens de Reader, SessionAreas e Persistent.

`properties/mod.rs::word` trata overflow ou fatia truncada como ausência. A leitura direta do Shared pressupõe extensão validada. O mesmo módulo mantém a separação entre `notify_global` para inserção e `Publisher::update` para atualização. Inserir exige apenas incrementar o serial global em Release antes do wake global. Atualizar publica a sequência do registro, depois incrementa o serial global antes dos dois despertares. A execução do segundo wake deve ocorrer ainda que o primeiro tenha falhado, e o erro da propriedade precede o global. Core, Shared e Platforms concordaram com a separação. Teste negativo a manter na revisão integrada inclui falha do primeiro despertar com execução do segundo.

O consumidor externo de SessionProperty::open e update é o publicador de `tests/differential/m03.rs` nas linhas 4912 e 4918. A capacidade interna Readiness usa open_existing para a propriedade reservada. Os consumidores do supervisor Linux aparecem em supervision.rs:64 e 240. Binder usa authorization.rs:141,172,177 e context.rs:265,292. A entrada de prontidão em context_transport/mod.rs:290 exige apenas o literal true e opera com timeout de doze segundos. A política geral de autorização permanece na sessão. Esta revisão consultou o diferencial sem executá-lo.

## Assinatura para armazenamento

Em 4c521b4f, `package/signature/verifier.rs::verify_for_storage` e o reexport de escopo crate saíram após acordo entre Core, Shared, Platforms e Subsystems. O grafo fa04705c classificou o impacto do invólucro como desconhecido. A busca integral não encontrou chamador Rust após f6258dee. Os dublês Python em activity_copies e approval_cost não dependem do símbolo da crate. O grafo de verify_for_storage_with_digest mostrou quatro diretos e nove atingidos antes da remoção, incluindo a ponte retirada. Permanecem read em container/approval.rs:16, authorize em visual/launch.rs:151 e split_signers em package_installer/staging.rs:107. A documentação de identidade v1 acompanha o método com digest. sha256_hex continua necessário para o JAR e verify_bytes.

A reconciliação autorizada de R247-REC4 retirou da lista de e14fcdaa apenas o corpo de SHA-256 9ac05e53efbd7b51c7a33f1df81de9f57967fdcb8db75fde5a4943ea8fcd7d4a. A lista resultante coincidiu integralmente com a atual. O agregado de 24 corpos e59c70b9 passou a 23 f8642036 sem mudar os cinco hashes individuais ou a fixture. R247-REC6 exige ausência do símbolo tanto no módulo quanto na fachada e nos três consumidores, guardas keystore na fachada e nas duas funções remanescentes e chamada com os argumentos originais em cada consumidor. RED ik1jXOng pelos dois controles, GREEN G8nKgXs5 2/2. Shared confirmou independentemente a comparação e os recibos.

## Tipos de propriedade e conversão numérica

Em b589056a, `properties/service.rs:396` conserva o predicado double e rejeita infinito, permitindo NaN como antes. O valor vazio continua aceito por valid_type sem chamar o parser. Platforms possui a parte que cria a locale C privada, captura errno antes de liberar a locale e exige conversão não vazia com consumo integral, em `platforms/macos/locale.rs`. Core, Shared e Platforms concordaram com a separação. Arestas anteriores do GitNexus apontam double (um direto, dez atingidos) e valid_type (três diretos, nove atingidos). As decisões chamadoras são boot_value, load_persistent e set.

R241-PDOUBLE1 falhou em FIBq5pYf antes da delegação. O primeiro piloto montado na raiz falhou em G95LaC9s com E0433 por causa de pub(super) em integer_parts. A montagem em módulo service preservou a visibilidade e os dois testes R241-PDOUBLE1 e R241-PSV1 passaram em qkMc01NE. O primeiro exercita as decisões reais de valid_type e double com retornos controlados da função hospedeira. O segundo mantém o delimitador histórico fn double e não exercita a conversão. Execução nativa do coordenador KBfCYRbp com 12 aprovações. A abertura de área em service::open continua distinta da abertura somente de leitura de PATH1, pois pode exigir escrita e confere arquivo regular.

## Installd, abertura e preparação

A origem `installd/mod.rs#220:4#receipt` passou para `core/contracts/install_receipt.rs#14:15#receipt` em a5babdc4. A comparação com o pai confirmou a mesma sequência de tag, UID, SDK, CE, DE e pacote. Não havia origem homônima no destino em revisoes.tsv. O GitNexus associou create e verify, enquanto a fonte também mostrou o OPN1 sob demanda privada em endpoint.rs:32. O registro ICE1 fica em registration no Core. O envio em caso de criação ainda depende do aplicativo esperado, usuário, armazenamento e inodes. A ausência de chamada interna para a API pública serve não permite suprimi-la. O coordenador confirmou manter o adaptador guardado por R247-APX5. O diferencial m03 usa serve_with_receipt e observe.

O fluxo privado inicial usa outra marca, ICD1, em ambos os sentidos. Dentro de initial.rs, header tinha três chamadores e oito impactos no grafo, decode tinha um e quatro. A fonte só usa a versão 1. Os quatro primeiros bytes pertencem à marca, seguidos de dois u64 de volume e da contagem i32. Em 0171bc1b uma constante local determina os quatro bytes e seu comprimento. Core, Shared e Platforms concordaram em manter o protocolo em Android. R241-ICD1 falhou pela origem duplicada em y9p031CT. Em 4PRuw9yA passaram R241-ICD1 e R241-ILD6, incluindo literal independente, mutação de cada byte de marca, dispositivo ou inode incorretos e todos os prefixos incompletos. As provas diferenciais foram apenas consultadas.

## Limite de UID de busca e integridade da autoridade

Em 9a784f71, `authority/components.rs::own_searchability` conserva a exigência de pacote próprio e usa o intervalo inclusivo de UIDs de aplicativo do Core. A faixa de 10.000 a 19.999 equivale à anterior 10.000..20.000 para u32. A coincidência de 20.000 com o começo das faixas de cache e SDK sandbox não lhes atribui a mesma semântica. O modelo G10.3b segue sem exposição de serviço. A consulta GitNexus não encontrou chamadas de produção e a fonte confirmou quatro usos em teste. Para own_user_only, também sem aresta no grafo, os dois consumidores constam em listing.rs:22 e projection.rs:244.

R247-FRT5 já falhava em hquOi3Yi antes de qualquer alteração nesta unidade. A comparação com 67ed4478 reproduziu os 16 corpos de soma 16fc745a e a cauda 7d3c57fb. A cauda atual 17c7b6a7 incorpora exclusivamente o mesmo TYPE_HANDLE de 086013a8 e os leitores de captura transferidos em cee7b064. Entre os 16 métodos, aba126b0 substituiu o literal da permissão ACROSS em own_user_only e o caminho de dados em placed. As nove importações de constantes vêm de b6c45dad, cf1171a4 e aba126b0, com a faixa incluída na importação de identidade nesta migração. Shared reproduziu a comparação e confirmou os valores independentemente. O teste exige os nove imports nos módulos revisados e as três expressões atuais uma vez cada antes de normalizá-las para comparar à mesma soma de 16 corpos. O piloto R241-SEARCH1 compila as constantes reais e o método, verifica as fronteiras e mede as consultas ao dublê de proprietário. RED rK6OK7d4 e PuvROmB6, GREEN ABPCx8FL 2/2. O nativo O8bMHKTY teve 27 aprovações, inclusive a negativa de identidade alheia.

## Installd e identidade de diretório

O caminho de dados e o perfil SELinux continuam sob o proprietário Android. Na leitura de seapp_contexts o usuário e o aplicativo selecionam categorias e tipos. O limite SDK sandbox tem semântica própria, embora coincida numericamente com o começo dos grupos de cache. O formato de pacote em app_data/paths.rs permite o sufixo de instalação e exige inicial alfabética em cada componente. A validação de nomes Java em admission admite sublinhado inicial e exige ponto. O canal de preparação inicial rejeita ainda o hífen. A abertura de Directory::private exige descritor de diretório de modo 0700 sem consultar novamente o UID. A política de keystore inclui essa consulta e não substitui a de installd.

Em 4724205c, a linha APP do layout e o gerador do cache em Core adotam storage_paths::APK_DATA. Os perfis de criação e reabertura mantêm modo e identidade e compartilham o rótulo já exigido pelo descarte de estágio em creation.rs. Os registros estruturados de visual_request e literais de teste Linux continuam independentes. GitNexus apontou dois consumidores diretos para prepare e dois para reopen. R241-APKDATA1 falhou antes da migração nos dois consumidores (NxrQtHcH), preservando a comparação de valores. A mesma prova com R247-IPT1 passou em ELurPP5K. O controle compila a linha APP, o construtor de identidade do cache e constantes reais, comparando o rótulo literal e modos 0771, 0755 e 0644.

Em 9be7b0c4, a antiga operação de remoção de storage.rs:152 passou a exigir um diretório previamente autorizado em remove_pinned:190. O corpo anterior abria o nome e o renomeava antes da descida. A nova versão confere o descritor, renomeia sem substituir e revalida antes de percorrer. Os consumidores de produção são delete em creation.rs:353 e migrate em migration.rs:100. O adaptador remove:184 existe apenas sob cfg(test) para as provas de nomes, links e grafia. Registrei uma reescrita com destino único e não contei o adaptador ou o destino outra vez. A recursão de remove_tree usa o diretório fixado. Os controles R247-IPT3 a IPT11 acompanham os cenários de autorização e troca concorrente, sem nova execução nesta revisão.

O recibo 698ed5b4 comprova sete funções adicionais sem origem anterior. As duas variantes de CE vieram de 48a2c7d1, verify_same de 104a819c e as outras quatro de 9be7b0c4. A correspondência dos consumidores de cache, autorização, retirada e migração foi reconstituída também pelas chamadas dentro das closures. Os pilotos que constam no índice indicam cobertura associada e não afirmam execução da bateria.

## Binder, receptor e referências

Em buffers e device a geometria do receptor é da ABI convidada e a verificação do backing ocorre em Linux a cada operação. Os consumidores concretos de reserve, full, reserved_address, publish e clear ficam em linux/binder/mod.rs:455,456,460,674,774. O slot e a página reservada não são intercambiáveis. A ausência de leitura da opção de detecção de spam após o ioctl não comprova capacidade implementada. As linhas da fila preservam o setter como estado da abertura.

O GitNexus fa04705c tinha lacunas de consumidores em NodeRefs e membros. Não houve delta de produção no diretório Binder entre a revisão do grafo e a conferência. A fonte confirma hold em parcel/lifetime.rs e parcel/rights.rs, transições e contagem em context_transport/endpoint.rs:581,665 e a busca de membros em domain/authorization.rs:121. Os adaptadores de retenção de mensagem têm outro contrato. A última cópia de Kept entrega handles à fila Released e a autoridade os recolhe em let_go. NodeHold em contrapartida mantém contadores e agenda transições do nó nativo. Os pilotos de referência no índice são associados a esses contratos sem execução nesta leitura.

## Diretório do keystore e observadores Binder

Store::open passou a usar private_files::is_private_directory em 20cf5cb2. O mesmo descritor fornece metadata antes da avaliação. Um diretório que falha o tipo ou o modo já é recusado sem consultar o UID, que não tinha outro uso nesse método. O erro continua PermissionDenied antes de provisionar ou ler o registro. Verity compartilha uma única captura para dois diretórios e não foi alterado. O grafo não retornava consumidores, mas o serviço usa Store::open em mod.rs:186 e testes adicionais ficam em import.rs e store.rs. REDs 8end63PC e buJsB8y1, R241-DIRUID1 e R251-PO3 passaram em 0NCSCWnu. A revisão de Platforms informou ainda 16 aprovações nativas em caNWBjZo.

Em 0c7e1f0d, sample em binder/offers.rs e Startup::request em binder/startup.rs delegam a conversão de UptimeRaw a process::clock_ns. Ao receber uma fração inválida, segundos negativos ou valor não representável o observador omite a marca. O relatório não interfere na transação. A leitura anterior de sample já tratava transbordamento, e a de startup dependia de multiplicação representável. O relógio permanece condicionado a keystore, à ativação da amostra e ao filtro de despachos elegíveis. Nada mudou nos domínios de Monotonic, BootTime ou Realtime. GitNexus 20cf5cb2 mostrou sample chamado por observe e request pela fixture, enquanto domain/request.rs:324 e 341 mostram a criação da marca antes de post e seu commit somente em sucesso. R241-BUP1 detectou a chamada antiga em DJuCfNuh e passou em kKThpztQ com e sem keystore, usando retorno controlado do relógio. Preserva zero chamadas quando desabilitado, falha recuperável sem marca e conteúdo temporal exato na primeira entrega efetiva.

A contagem de transações e o observador de primeiro uso distinguem prefixo de consulta e requisição completa. A oferta aceita até 127 bytes de nome, o contador 96 e a primeira utilização só expõe nomes estáticos. A escolha de critérios mais amplos em um deles não se estende aos demais. As notificações de recusa separam motivo da resposta privada e campos permitidos no diagnóstico.

## Display e relógio monotônico

Em 86f32533, Android conservou as decisões dos três consumidores e delegou a leitura e a conversão a Platforms via `clock_ns(Clock::Monotonic)`. A validação da plataforma encaminha segundos negativos, fração inválida e overflow como InvalidData pelas rotas de erro existentes. Shared, Interfaces, Platforms e Core concordaram com a separação. O relógio de vsync e as projeções em milissegundos não mudaram.

- `input_dispatcher/focus.rs::cancel_gesture` consome o movimento antes de ler o relógio. A falha impede o próximo ID e envio. A fonte mostrou o chamador adicional em delivery.rs:159.
- `surface_flinger/endpoint.rs::idle` preserva a tentativa posterior antes de avançar a sequência e publicar. O despacho dinâmico em binder/host_service/contract.rs:155 complementa o grafo 20cf5cb2.
- `presentation/metrics.rs::now` devolve o resultado integral. O levantamento na fonte inclui as chamadas em coordenador, recibos e sobreposições além de timing.

R241-DCLK1 falhou em WtuXBRMn e passou em LD0VpUOA com R250-DW1 e R250-TURN1. Os dublês entregam os mesmos tempos em nanossegundos e preservam a contagem das leituras. O coordenador confirmou 18 testes nativos em O8lHWkqc.

## Referências Binder e autenticação de IBulkCursor

Em e9453f1b, `Reader::nullable_handle` passou a consumir a decisão de `Reader::binder`. Mantém o valor remoto e a ausência. Uma referência local continua inválida depois da leitura de estabilidade. Um handle sem offset não consome a marca. A validação de cookie e a diferença entre objeto não listado e nulo seguem no leitor local. Os pares confirmaram que a decisão pertence ao Parcel de Android. O grafo 20cf5cb2 omitiu os 34 pontos recuperados na fonte.

- Binder tem service_handle em host_service/registration.rs.
- Activity usa ui_mode, published_providers, send_sender, send_broadcast, broadcast_call, service_call, provider_call em dois pontos e provided.
- Facades usa set e answer de alarm, discovery::connect, power::acquire duas vezes e power::answer, register_device_listener, answer em app_ops, clipboard e audio/client, text_toast, content::body e observer, connectivity::register duas vezes, playback::controlled e volume::request_focus três vezes.
- Display usa window_manager::dispatch, display_manager::register, scene_wire::focus_request e duas leituras em input_sink.

R241-BH1 cobre truncamentos, marca diferente, faixa assinada, nó, cookie, offset, cursor e leitura do próximo objeto. Passe inicial com seletor estrutural incompatível em wogfKyGK. O seletor foi corrigido antes do RED de R241-BH2 kXAnz2XT. Ambos passaram em shQYBMhH. R249-JBR10 falhou em b3dfA8ro por falta das constantes Core e da importação de note. JBR10 e 11 passaram em bJwN1kfV com as duas importações corrigidas.

Em 76d5b4c2, Cursors::answer usa o verificador estrito de interface no lugar da observação do nome. O controle por sessão e nó continua em transport.rs::answer_with_file. As recusas mantêm o Parcel EX_SECURITY mesmo quando o leitor distingue PermissionDenied e InvalidData. Permanecem observadores os usos em transaction_count e reference_capture. R241-CUR1/2 passaram em zTc8lLGY após RED B9AztTxk. Cada comprimento truncado, nome incorreto, nulo, cabeçalho e substituto UTF16 inválido conserva posição e resposta. R249-ACX1 exigiu a assinatura de interface no dublê em eXZiDWqX e passou em J0F8LoES com os mesmos limites e contadores.

## Diretório do verificador

Em 76d5b4c2, a abertura do diretório de trabalho em signature/verifier.rs foi delegada a Platforms. Permanecem no chamador a criação em modo privado, o guardião de remoção, a publicação por descritor e a autenticação prévia do JAR. O cache conserva a combinação própria com O_CLOEXEC. O impacto de verifier no grafo alcança 15 métodos com dois diretos. REC4 passou na origem em shQYBMhH e recusou a ausência da nova chamada em fyqrpGv2. O controle exige uma única ocorrência com o mesmo argumento e reconstrói só essa abertura para comparar ao hash anterior. REC4/6 passaram em FJsNcLx2.

## Confirmação de referências em Binder

Em ca858333, o Domain recebeu a ordem de confirmação de uma máscara de aquisições. As três rotas tinham a mesma iteração fraca seguida de forte. Cada bit chama o método unitário com o nó e cookie originais e reavalia a conexão. A primeira falha interrompe o laço. A máscara sem bits conhecidos não consulta o transporte. Os pareceres de Shared, Interfaces, Platforms e Core mantiveram a sequência no domínio convidado.

- Bridge::node mantém a liberação da raiz e a distinção entre aquisição e entrega sem aquisição.
- offer preserva o envio unidirecional e as confirmações do primeiro thread exportador.
- HostClient::next devolve aquisição e liberação originais ao chamador. O contrato de serviço usa next além de transact_answering observado no grafo.
- Linux preserva o reconhecimento unitário em write_read. Os oráculos em bridge/tests.rs e context_transport/tests.rs continuam independentes. A importação WEAK da ponte só serve aos testes e deve ficar junto deles para preservar a extração do piloto.

R241-BACK1/2 tiveram RED em VSdOcEqA e passaram em TS1GgrbB. Após conferir o delimitador do extrator, gPRfdBty confirmou os dois, R249-BOW3/9 e R241-BB5. As 256 máscaras foram testadas sem falha e com falha em cada tipo de referência. O grafo 20cf5cb2 não mostrou consumidores de Domain::acknowledge nem de offer, ambos conferidos no código. O emissor de registro de chamadas precisa confirmar a nova função antes da inclusão suplementar.

## Referência nula nas janelas e construtores de atributos

Em fb718e96 os seis usos de produção antes encaminhados por window::null_binder chamam Writer::null_binder. Os pares confirmaram a ausência de transformação e a preservação do adaptador apenas sob cfg(test) para a fixture congelada. R241-DS4 passou antes em BDW3ruZK. R241-DS5 exercitou as duas rotas reais antes de exigir o isolamento do adaptador em ERrhyHuT. A retirada de foco emite uma referência nula, o token presente emite zero, a janela de consumidor emite cinco sem offsets. O controle mantém os bytes literais e o contador independente. R241-DS3/4/5 e R250-DW4 passaram em q2cCRc71.

Em d762221c as funções const attr de app_info e authenticator convergiram no construtor privado de core/constants/android/manifest.rs:10. O Context Mode comparou os pares de nome e ID de d762221c^ com o arquivo atual. Todos os 81 e os seis pares, respectivamente, estão presentes. O homônimo de icon/mod.rs consulta valores existentes por empréstimo e tem 11 usos na fonte, sem arestas no grafo. A conferência é estática.

O coordenador publicou a confirmação de referências da ponte em ca858333 e informou 12 nativos verdes em wdbFFtp0.

## Conexão do domínio Binder

Foram conferidos os 39 contratos de connection.rs ainda na fila. A composição local mantém a autoridade e o principal. A conexão remota mantém o canal associado ao participante autorizado. Uma função connected compartilhada por 18 métodos já concentra a recusa NotConnected. node_counts exige PermissionDenied, enquanto thread_exit e free_buffer locais aceitam sem RPC. Conservar essas decisões distintas evita que uma operação local adquira um canal por engano.

O grafo de 76d5b4c2 mostrou as relações internas de access_vector, permits e connected. A comparação com as chamadas de 76d5b4c2-r2 recuperou os consumidores em rede, Linux, ponte, serviços nativos e memória. Foram separados os métodos homônimos dos proprietários remotos e os de Authority. receive_native faz polling ou aguarda fora da trava, repete EINTR e rejeita qualquer byte efetivamente lido. receive_or_wait entrega a espera ao Linux. O mesmo formato de mensagem não constitui política única de espera. R249-BDC6 cobre a fronteira do proprietário remoto e R249-BOW9 a organização. A referência aos pilotos não acrescenta execuções.

## Atributos e consumidores homônimos de Binder

R241-ATTR1/2 passaram em zF5V18V1. O piloto de app_info verifica 79 declarações importadas e duas referências diretas (required e persistentWhenFeatureAvailable). O de authenticator cobre seis atributos. Os hashes vieram dos pares ordenados de nome XML e ID em d762221c^ e os controles também comparam os valores da estrutura compilada.

A lista abaixo discrimina chamadas diretas relativas a `src/subsystems/android` em fb718e96. Inclui testes e macros. Shared reconciliou as 53 relações dos cinco destinos no grafo 76d5b4c2, anteriores à substituição dos seis usos indiretos de null_binder. As contagens de pontos de chamada divergem das arestas por causa das referências repetidas pelo mesmo consumidor e da cobertura incompleta do grafo. O recibo 76d5b4c2-r2 exclui parte das fixtures.

O levantamento de fonte separou o retorno Result dos leitores e o encadeamento de escrita depois de balancear os argumentos. Excluiu o handle de objetos retidos e o binder de camada, papel ou superfície. Para interface, entre 527 usos, 175 consomem o resultado do leitor e 352 escrevem. Em particular, a expressão de facades/tests.rs:1742 usa unwrap no argumento do escritor. Em display/display_manager/callbacks.rs:41 a expressão entre parênteses continua escrevendo i32.

### Reader::interface (175)
- `activity/authority/accounts/discovery.rs:73`
- `activity/authority/accounts/session.rs:239`
- `activity/authority/broadcasts/delivery.rs:164`
- `activity/authority/broadcasts/filters.rs:142`
- `activity/authority/companions/members.rs:137`
- `activity/authority/cursor.rs:157`
- `activity/authority/documents/permissions.rs:152`
- `activity/authority/documents/protocol.rs:44`
- `activity/authority/grants/prompt.rs:140,169`
- `activity/authority/jobs/execution.rs:78`
- `activity/authority/jobs/protocol.rs:149`
- `activity/authority/language.rs:37`
- `activity/authority/media/cursor.rs:92`
- `activity/authority/neighbors/identity.rs:112,126`
- `activity/authority/neighbors/links.rs:254`
- `activity/authority/neighbors/providers/dispatch.rs:12`
- `activity/authority/neighbors/tests.rs:296`
- `activity/authority/neighbors/tests/accounts.rs:165,212,338,930,934,1085,1140,1289,1388,1413`
- `activity/authority/neighbors/tests/screens.rs:78,125,389`
- `activity/authority/package_installer.rs:559`
- `activity/authority/package_installer/installer.rs:62`
- `activity/authority/pages.rs:49,51,162,234`
- `activity/authority/processes.rs:75`
- `activity/authority/provider.rs:169`
- `activity/authority/requests.rs:79,110,154,170,184,204,210,216,238,244,250,257,281`
- `activity/authority/services/dispatch.rs:12`
- `activity/authority/shared_files/acquisition.rs:71`
- `activity/authority/storage.rs:54`
- `activity/authority/storage_stats.rs:68`
- `activity/authority/tests.rs:2126,2230,2307,2412,2616,4266,4386,4426,4473,4698,5649,5899`
- `activity/authority/transport.rs:393,612,622,633,651`
- `activity/authority/ui_mode.rs:42`
- `activity/bind/tests.rs:12`
- `activity/transaction/mod.rs:153`
- `audio/dose.rs:20,73`
- `audio/events.rs:32,37`
- `audio/identity.rs:133`
- `audio/parameters.rs:27,88`
- `audio/player.rs:56`
- `audio/protocol.rs:38`
- `binder/bridge/mod.rs:112`
- `binder/domain/authorization.rs:219,281,297,303,401`
- `binder/domain/request.rs:162,188`
- `binder/first_use.rs:138`
- `binder/host_service/mod.rs:210`
- `binder/offers.rs:41`
- `binder/startup.rs:65`
- `binder/wire.rs:457,513`
- `display/display_manager/projection.rs:99`
- `display/display_manager/tests.rs:314`
- `display/scene_wire.rs:165,1212`
- `display/scene_wire/app_layers.rs:386,420`
- `display/scene_wire/drawing.rs:789`
- `display/surface_flinger/dispatch.rs:34,161`
- `display/surface_flinger/mod.rs:179,205`
- `display/surface_flinger/submission.rs:113,250,292,454,527,613`
- `display/window_manager/dispatch.rs:36,106`
- `display/window_manager/publication.rs:75`
- `display/window_manager/window_id.rs:49,91`
- `display/window_parcels/tests.rs:58,121,238,254,268`
- `display/window_session/protocol.rs:109`
- `display/window_session/tests.rs:981,1008,1096,2716`
- `facades/app_ops.rs:234`
- `facades/audio/tests.rs:27`
- `facades/connectivity/mod.rs:338`
- `facades/content.rs:54,118`
- `facades/discovery.rs:178`
- `facades/dispatch.rs:20,275,280,287`
- `facades/media_session/protocol.rs:98`
- `facades/media_session/tests.rs:121,144`
- `facades/state.rs:9,329`
- `facades/tests.rs:1423,1485,1489,1497`
- `gatekeeper.rs:31`
- `graphics_allocator.rs:219`
- `health/mod.rs:222,377`
- `installd/protocol.rs:101`
- `keystore/import.rs:63`
- `keystore/mod.rs:80,101,132`
- `keystore/operation.rs:27,105`
- `netd/mod.rs:134,149,170,184`
- `netd/permissions.rs:40`
- `netd/resolver.rs:53`
- `package/authority/mod.rs:293`
- `package/authority/others.rs:56`
- `package/authority/state.rs:67`
- `permissions/tests.rs:61`
- `settings/request.rs:76`
- `storaged.rs:38`
- `vold/endpoint.rs:63`
### Reader::handle (84)
- `activity/authority/accounts/discovery.rs:75`
- `activity/authority/attach.rs:7`
- `activity/authority/broadcasts/delivery.rs:166`
- `activity/authority/broadcasts/filters.rs:150,159`
- `activity/authority/companions/members.rs:146`
- `activity/authority/handoff/request.rs:195`
- `activity/authority/handoff/task.rs:504`
- `activity/authority/neighbors/accounts.rs:63`
- `activity/authority/neighbors/changes.rs:30`
- `activity/authority/neighbors/links.rs:276,298,329`
- `activity/authority/neighbors/providers/acquisition.rs:195,267`
- `activity/authority/neighbors/screens.rs:294`
- `activity/authority/neighbors/tests.rs:297`
- `activity/authority/package_installer/installer.rs:208,229`
- `activity/authority/pages.rs:139`
- `activity/authority/provider.rs:175`
- `activity/authority/providers.rs:21,41,72,116`
- `activity/authority/senders.rs:240`
- `activity/authority/services/dispatch.rs:66,84,160`
- `activity/authority/tests.rs:4272,4387,4427,4474`
- `audio/dose.rs:22`
- `audio/protocol.rs:60`
- `binder/bridge/tests.rs:38,161`
- `binder/context_transport/mod.rs:979`
- `binder/context_transport/tests.rs:49`
- `binder/host_service/artd.rs:37,100`
- `binder/offers.rs:56`
- `binder/wire.rs:249,478,485`
- `display/scene_wire.rs:944,1046`
- `display/scene_wire/app_layers.rs:133,345`
- `display/scene_wire/drawing.rs:93,101,175,192,305,374,504`
- `display/scene_wire/layer.rs:48`
- `display/scene_wire/window.rs:79,132,199`
- `display/surface_flinger/dispatch.rs:186,324,368`
- `display/window_manager/dispatch.rs:38,79`
- `display/window_manager/publication.rs:76,146`
- `display/window_manager/window_id.rs:50,100`
- `display/window_session/tests.rs:982,1009,1097,2717`
- `facades/media_session/playback.rs:268`
- `facades/media_session/protocol.rs:132`
- `facades/state.rs:252,284`
- `facades/tests.rs:1486,1490`
- `facades/toast.rs:106`
- `health/mod.rs:228,254`
- `netd/mod.rs:171`
- `vold/endpoint.rs:103`
### Reader::binder (13)
- `activity/bind/tests.rs:173`
- `binder/wire.rs:208,243`
- `display/window_parcels/layout.rs:81,82`
- `display/window_parcels/response.rs:172,204`
- `display/window_parcels/tests.rs:59,122,239,255,269`
- `display/window_session/protocol.rs:35`
### Reader::nullable_local_binder (46)
- `activity/authority/handoff/finish.rs:72,139,318,554`
- `activity/authority/handoff/request.rs:244,361`
- `activity/authority/handoff/task.rs:411`
- `activity/authority/neighbors/providers/dispatch.rs:99`
- `activity/authority/neighbors/tests/accounts.rs:215,1416`
- `activity/authority/neighbors/tests/screens.rs:128,391`
- `activity/authority/package_installer.rs:787,808`
- `activity/authority/requests.rs:49`
- `activity/authority/senders.rs:78,202,217,246,247`
- `activity/authority/services/dispatch.rs:59,187`
- `activity/authority/tests.rs:564,566,3688,5903`
- `binder/bridge/tests.rs:47`
- `binder/host_service/artd.rs:39`
- `binder/host_service/mod.rs:212`
- `binder/wire.rs:252`
- `display/scene_wire/display.rs:20,23`
- `display/scene_wire/drawing.rs:287`
- `display/scene_wire/layer.rs:161`
- `display/scene_wire/values.rs:42,51,63`
- `display/surface_flinger/dispatch.rs:42`
- `display/surface_flinger/mod.rs:217`
- `display/surface_flinger/query.rs:138`
- `display/window_manager/tests.rs:537`
- `facades/alarm.rs:185`
- `facades/media_session/playback.rs:180`
- `facades/notification.rs:102`
- `facades/tests.rs:724,2759`
### Writer::null_binder (61)
- `activity/authority/companions/providers.rs:15,17,26,27`
- `activity/authority/documents/protocol.rs:48`
- `activity/authority/documents/tests.rs:83,141,142`
- `activity/authority/media/cursor.rs:96`
- `activity/authority/media/tests.rs:337,338`
- `activity/authority/neighbors/providers/acquisition.rs:253,298`
- `activity/authority/neighbors/tests.rs:215,611,850`
- `activity/authority/package_installer.rs:1568`
- `activity/authority/requests.rs:104`
- `activity/authority/services/binding.rs:46`
- `activity/authority/services/dispatch.rs:151`
- `activity/authority/shared_files/acquisition.rs:57,63`
- `activity/authority/shared_files/tests.rs:50`
- `activity/authority/tests.rs:1507,3673,4351,4379,4527,4623,4666,4683,4685,5616`
- `activity/bind/encode.rs:77,78`
- `activity/bind/tests.rs:30`
- `binder/host_service/launch/mod.rs:95,111`
- `binder/host_service/launch/tests.rs:144`
- `display/scene_wire/drawing.rs:650`
- `display/scene_wire/transaction.rs:11`
- `display/scene_wire/window.rs:285,297,399,407,415,417`
- `display/window_manager/window_id.rs:56`
- `facades/audio/tests.rs:65`
- `facades/connectivity/callbacks.rs:416`
- `facades/connectivity/mod.rs:193`
- `facades/dispatch.rs:198`
- `facades/state.rs:32`
- `facades/tests.rs:672,1378,1529,1956,2386,2626,2741,2765`

## Autoridade, concessão e autorização Binder

A autoridade confirma política, identidade e sentido das transferências em authorization.rs, context.rs e request.rs. window_peers e activity_region_peers coincidem no subconjunto de clientes do SystemServer. Os proprietários divergem em sessões hospedadas, onde a tela pertence ao compositor e a região pertence à atividade admitida. Core e Platforms concordaram com políticas separadas. Os pilotos R249-DOM1 e R249-BOW9 distinguem os pontos de decisão e a composição do módulo.

O Context Mode suplementou o grafo na chamada por matches! de authorize_artd_start e nos receptores dinâmicos de run_endpoint. A destruição de RemoteLease é acionada pelo ciclo de vida. A prontidão da autoridade e a retirada da concessão permanecem sob trava. O predicado de leitura de configuração não substitui a autorização de chaves no provedor. A sessão direta inicia sem herdar captura do ambiente. As observações da transação respeitam a exclusão de carga privada e a confirmação do envio.

Shared reconfirmou 175 pontos de Reader::interface após resolver as duas chamadas de escrita em parênteses. Em 76d5b4c2, 19 dos 175 pontos estão nos intervalos de chamador do grafo e 156 foram recuperados fora desses intervalos.

## Envelope Bundle, posições e valores escalares

O recibo requirements-3d5e9085 confirmou o novo acknowledge_acquired em connection.rs:191:29. A origem de cada uma das três chamadas foi mantida. A fila de wire.rs separa por assinatura os valores de leitura e escrita. O método parcelable do escritor inclui a palavra de tamanho, enquanto sized a exclui. O leitor de resposta nulável recusa substitutos isolados. A serialização de unidades UTF16 já fornecidas em Bundle conserva os valores crus. A ordem de chaves segue String.hashCode em unidades Java, distinta do acumulador de listas iniciado em um.

A análise de Bundle distinguiu leitura estrita de entradas, inspeção de prefixo legível, validação de envelope e valores privados com offsets. PrivateExtras::objects_in recebe uma subfatia já extraída. Reader::objects_in examina o campo anterior em relação à tabela do broker. A reconstrução ordena de forma estável e realoca objetos. A operação de preenchimento retém a precedência e recusa objetos vindos do outro corpo.

Em dabe2e9d a emissão comum de PrivateExtras::write e write_with_objects preserva o início imediatamente após MAGIC e devolve ausência para o corpo vazio. A autorização por nó, as referências retidas, a ordenação e a deduplicação ficam em write_with_objects. O grafo 76d5b4c2 não mostrou consumidores diretos, complementados pelo recibo de chamadas e pela fonte dos clientes do Intent e contas. O controle cobre três prefixos com autorização e recusa, nó nulo, repetição, ordem do callback, corpo vazio, bytes literais e offsets prévios.

Os extratores de WIRE5 e BND1 de AET-249 não importavam Core e KIB em KDXndg3t e JczkL2mb. Com os imports reais, qle3G0UI registrou apenas a ausência da emissão comum. O recibo 1wivdxhg aprovou R241-BND1/2, R249-WIRE4/5 e R249-BOW5. VpPRehHc aprovou R249-BND1 e R249-ACC4. Esses resultados se limitam aos casos executados.

## Transporte de contexto e identidades de participantes

O tipo de entrega e a presença de direitos determinam a ordem de escrita. O contexto segue os descritores quando há arquivo ou par. O filtro de transação combina identidade do emissor, tíquete e limite de profundidade. notify_frames trabalha com entradas já iniciadas enquanto notify_undelivered só alcança chamadas síncronas retiradas da fila. O envio de Message::Dead é a mesma operação de Endpoint::post e não exige outro proprietário. O Context Mode confirmou os dois usos indiretos de TransactionFrame::caller.

A identidade do participante e o principal usado pela política devem continuar distintos do papel observado. A relação por UID e pacote é estável. As categorias de SID preservam a identificação exata da prova visual. O Context Mode confirmou no Core o consumidor adicional neighbors/connection.rs::enter de PeerIdentity::new e a seleção anterior às mutações em participants::supervise e supervise_observed_session.

## Parcel, fila e vida das referências

O codec compartilha with_layout entre emissor vetorial e escritor de quadro completo. A leitura de tamanho usa InvalidData e apaga alocação parcial, enquanto a admissão no emissor usa InvalidInput. A escrita vetorial com avanço parcial não substitui a transferência dos direitos marcada entre corpo e contexto. SharedRegion::fonts é chamada na leitura e na emissão em activity/bind/encode.rs.

Na fila, entrega ordinária, resposta aninhada, sinal de controle e trabalho em um sentido ocupam classes de admissão distintas. O cancelamento deixa a liberação dos objetos para fora da trava. O descarte de Parcel protege bytes privados e o de BufferReference libera a retenção transitória. Os dois drops e os dois métodos de reconhecimento entre Endpoint e Domain foram diferenciados por tipo e posição. A confirmação do nó verifica cookie no Endpoint. A conexão apenas encaminha a operação ao transporte.

## Exportação e resposta de serviços Binder

As 75 origens de `binder/host_service` completam a fila posterior a `HostClient::next`. O GitNexus a8232dc5 informa as chamadas diretas de registro e de lançamento. O Context Mode no original também mostra a invocação por `Service` em `contract.rs::run`, a referência externa de `observe_artd` na prova diferencial M03 e a aquisição persistente por `visual/neighbors/connection::enter`. O método `answer` de closure é a implementação concreta da linha 146, distinta da exigência do trait na linha 104. A observação de artd não executa durante uma consulta ordinária.

### R241-EXP1 e R241-EXP2

Em 26c1596c, `push_stable_binder` conserva o registro do offset e a escolha de contexto. `HostService::add_service` registra o deslocamento após descritor e nome e passa as flags recebidas. Somente as cinco escritas comuns pertencem a `host_service/contract.rs::write_local_binder`. Preservam tipo, flags, nó, cookie igual ao nó e nível de estabilidade. A fonte local de referência `essentials/android/upstream/frameworks-native/libs/binder/Parcel.cpp` nas linhas 217–243 e 309–329 associa o objeto ao nível posterior e identifica a flag de contexto. O cabeçalho `linux/android/binder.h` do NDK 28.2.13676358 define 0x100 e 0x1000. Não se inferem novas flags para o Aether. SurfaceFlinger combina as duas, e o transporte lê o bit de contexto como u32. O Core declara os valores junto aos tipos Binder e a fachada de parcela conserva a visibilidade anterior. Consenso de Core, Shared, Interfaces, Platforms e Subsystems.

O registro com contexto teve impacto crítico de 16 no grafo. No piloto anterior o oráculo de bytes passou e a rota falhou em GQEynnyD. Ampliada a exigência das constantes, bmIlBu4S recusou ambas as provas. LoyrFsO7 passou 2/2 com prefixo não vazio, duas estabilidades, valores de nó 1 e máximo u64 e flags 0, 0x100, 0x1000 e 0x1100. KE9QwX81 passou ACC4, SRV1, DA2, FAC9, PQ3 e TURN1. END1 falhou na compilação pela ausência dos módulos de constantes e de leitura little endian na montagem. Após incluir os módulos originais em `binder_release.py`, duLfpCSt passou END1 sem alterar o oráculo. A leitura AOSP só fundamenta os nomes.

### R241-ATT1 e R241-ATT2

`Parcel::has_reply_objects` responde somente pela presença de offsets, arquivo, região ou tubo na resposta. Os caminhos `launch::call` e `HostService::void_status` tinham o mesmo predicado. As duas rotas liberam o buffer antes de recusar anexos. O lançamento ainda retorna bytes e a chamada void ainda distingue status de indisponibilidade, permissão e cauda. Esta regra não autoriza anexos nem decide o transporte de desenho. GitNexus registrou dois chamadores em call e três em void_status e nenhum método equivalente em Parcel. A fonte confirmou ambos e as implementações de direitos. Os pares concordaram com o proprietário local. GnDRsGx6 recusou as duas novas provas com LA3 verde. AJQeLkia passou ATT1, ATT2 e LA3 com 16 combinações, status negativos, cauda, ordem da liberação e falha ao liberar.

A mudança ATT foi publicada em bc78d287. RjT8I2Ux passou 31 testes de host_service e parcel em Cargo offline com keystore e telemetry, sem ignorados. As recusas observadas correspondem aos casos negativos de perfil e reentrada.

## Contas e visibilidade

Em `facades/accounts`, a autoridade de atividade pede a descoberta quando necessária, olha o tipo registrado, solicita o consentimento e consome as mudanças. A fachada aplica a visibilidade por conta, verifica o pacote e condiciona concessões à existência do registro. O cofre entrega notícias sem credenciais e mantém separados os acessos ao índice público e aos dados protegidos. A fonte confirmou as ligações de `accounts_command`, `declared_authenticators`, `uninstall` e as chamadas de sessão que o grafo a8232dc5 não enumerou. Nenhuma escolha administrativa nova foi introduzida.

Em f6258dee as três emissões de `protocol.rs` deixaram de usar `write_filtered` e passaram a `Writer::counted`. Ambas as versões gravam a posição antes de escrever os itens, avaliam cada item uma vez e atualizam o prefixo após possíveis realocações. O destino conta em i32 e a origem convertia usize para i32 ao final. O contrato é o de contagem representável em uma palavra assinada. O limite de 64 se aplica às alterações do cofre e ao carregamento de registros protegidos. Não há prova desse mesmo limite sobre todo índice importado ou sobre o catálogo de autenticadores. O parecer de Shared ressalvou esse alcance. Interfaces, Platforms e Core concordaram com a reutilização em Binder.

R241-ACNT1 passou em FncRfY2f com o Writer e `write_accounts` reais, prefixo não vazio, contagem zero, filtro parcial, duplicata, par substituto e ordem das visitas. R249-FACCT4 contém as demais projeções, incluindo autenticadores e mapa de visibilidade. Não foi reexecutado neste recorte.

A leitura de palavra em `vault/codec.rs::decode_u32` recusa truncamento antes de avançar a referência da fatia e consome os quatro bytes separados. Shared não expõe o mesmo contrato de cursor. A conversão em si usa o método da biblioteca padrão. Com Platforms, a comparação de `vault/directory.rs::write_private` com `private_files::publish` mostrou diferenças de diretório preso, nome temporário, verificação de inode, sincronização e limpeza. Mantida a operação local sem atribuir ao arquivo de contas as garantias do outro caminho.

## Fachadas de ausência, alarmes, AppOps e áudio

A seleção do descritor por nó em `absent` precede a interpretação de códigos coincidentes. A captura R249-FAC9 percorre 18 ofertas e combina permissões de WiFi e rollback. O catálogo de AppOps lê a tabela r1 uma vez por LazyLock e associa a decisão ao switch efetivo. Isso difere da identificação de um serviço ausente pelo par de nó e código.

Em `alarm`, o relógio civil e o tempo desde a inicialização coexistem. O prazo mais cedo usa tempo decorrido mesmo para disparos de calendário. A fonte confirma consumidores em jobs e reprodução além de `state::next_alarm` e `due_alarms`. O identificador de PendingIntent aparece também em duas expectativas independentes. As provas AAM3 e AAM4 tratam substituição e retirada de alarmes.

Em `audio`, a observação do callback e do dispatcher é compartilhada quando coincidem. A perda de foco mantém separados o motivo e a obrigação de notificar, incluindo falha durante a segunda aquisição. O identificador numérico de stream também pode ser alias de volume, com conversão de faixa antes da escrita. AAM1 e AAM2 são as referências focais para ganho e referências. Os nomes dos métodos de teste foram confrontados com a montagem, sem contar nova execução.

## Canais, rede, área de transferência e descoberta

A revisão por método inclui `facades/{channels,clipboard,connectivity,content,discovery,dispatch,jobs}`. As notificações distinguem presença explícita por palavra da string opcional representada por comprimento. A área de transferência valida os campos antes da cópia e limita o conteúdo à sessão. Em conteúdo, o import agrupado em `activity/authority/neighbors/changes.rs` liga `named` a `find_observed` e `Notice::read` a `tell_neighbors`. Em descoberta, um pedido conhecido pode resultar na entrega da falha interna pelo callback. O reconhecimento do código não comprova acesso à rede local.

### R241-HRES1 e R241-HRES2

A revisão 43980391 transferiu a leitura do caminho fixo do resolvedor a `platforms::inet::resolver_config`. O Android continua obtendo os endereços antes da leitura, omitindo consulta quando não há saída, tratando erro de leitura como lista vazia e filtrando apenas linhas do formato aceito sem loopback. O valor do campo `probe` em `Networks::default` liga a produção a `projection.rs::host_link`, chamado por `refresh` indiretamente. GitNexus 686c4970 não registrou essa aresta direta. A prova de host de Interfaces passou em TddIBHTx, após b23v97IG. O caso da projeção recusou a leitura direta em OWwOeyqD e DalvmtOu. A montagem inicial em rM331Fp7 expôs visibilidade super inválida na raiz do piloto. A correção removeu apenas o qualificador no recorte e manteve a fonte de produção. RydRoZBx confirmou ordem, erro, tratamento de IPv4 e IPv6, repetição, loopback e entradas inválidas com valores sintéticos.

### R241-NSTR1 e R241-NSTR2

Também em 43980391, os dois `write_nullable` de contas e canais convergiram para `binder/wire.rs:437 Writer::nullable_string`. O método homônimo do Reader na linha 153 continua com responsabilidade de decodificação. O novo método seleciona o marcador assinado -1 para ausência ou a escrita UTF16 existente para presença. O método `string` preexistente, de impacto crítico no grafo, não mudou. As origens de 686c4970 na linha 75 de contas e 28 de canais tinham SHA-256 de corpo a47aafc3cfb5fb6fdb579c0840fd24b65364936ecc8c6da9f92cfa7252d1bc1b e 2929d4f6a70b8668883ebc6b3e8535e628ac75dc0cd398382d60630c06374870. A linha histórica da fila para contas é 88. Confirmados quatro usos em contas e três em canais, distintos dos campos com presença em 0 ou 1. Core, Shared, Interfaces e Platforms concordaram com ambos os movimentos.

rM331Fp7 recusou ausência de método e as duas rotas antigas. RydRoZBx aprovou NSTR1, NSTR2, HRES2 e JBR10/11, com duas falhas de montagem de FACCT4 e NTF4 por símbolos de Core e diagnóstico ausentes. vtaiGKIA resolveu a montagem de canais e revelou que o auxiliar de constantes habilitava keystore no piloto de contas. Com o módulo CORE direto e os recursos originais, qra5WevE aprovou FACCT4 e NTF4. O Cargo focal CrWNCK8Z passou 20 testes sem ignorados em contas, conectividade, canais e wire. Mantidos os controles de bytes independentes e o resultado da execução nativa em separado.

## Fecho das origens de facades e leitura booleana

A fila histórica de facades inclui também teclado, sessão de mídia, notificações, ofertas, energia, sensores, atalhos, ortografia, estado de sessão, avisos temporários, widgets e auxiliares das capturas. A disponibilidade por código e as regras de cada chamada permanecem distintas. O serviço de energia pode aceitar um wake lock sem impedir o repouso do host. A sessão de mídia admite a fila sem descritor apenas no nó reservado. O decodificador de notificações conserva o diagnóstico de uma leitura parcial depois do cabeçalho. `Facades::network_id` é usado em `stop_job` e `start_bound_jobs` por referência de método.

### R241-BOOL1 e R241-BOOL2

Em 0afdbe65, três origens convergiram para `binder/wire.rs:297 Reader::strict_bool`. Foram conferidas nove chamadas em layout, três em response, três em alarm e treze em notification. A função só admite 0 ou 1. Truncamento mantém o cursor e classe InvalidData. Palavra completa inválida consome quatro bytes e devolve InvalidData. O alarme mantém a projeção para EX_BAD_PARCELABLE através de `malformed`. Campos permissivos continuam aceitando i32 diferente de zero segundo seus respectivos contratos.

As três chamadas de `activity/configuration` e as 24 de `activity/transaction` ficaram separadas como referência de teste. O Context Mode conferiu os dois arquivos byte a byte contra 43980391, além de conferir as substituições nas quatro fontes produtivas. Os dois pares e o Core aprovaram os três destinos convergentes. GitNexus registrou impactos de 1 para layout, 3 para alarm e 10 para notification. A fonte completou os vínculos do import em response. O método i32 com impacto crítico não foi alterado. A inserção deslocou os destinos Writer em nove linhas, inclusive ambos os merges de `nullable_string` para 446.

ddNkV2ZV confirmou ausência de método e de delegação. yOUY0olm aprovou BOOL1, BOOL2, DW2, AAM3, AAM4, NTF1 e NTF6. tidX9OzX passou 20 testes nativos sem ignorados, distribuídos em sete de parcelas de janela, cinco da fachada, quatro de configuração, três de transações e um de alarmes. O extrator DW2 conserva as verificações de pós-desenho e usa o Reader real.

A revisão independente de Shared acrescentou referências por callback para Linux, Settings e fachadas. A fonte confirmou os grupos de memória e volume, `Record::names` em flat_map, `Event::len` no cálculo de disponibilidade, `public_namespace` na admissão de observadores e as cinco construções da função de teste `caller`. O grafo não registrou todos os usos por função de ordem superior. A linha de criação de grupo em channels passa por try_for_each e a emissão de grupo tem também a rota de lista por closure.

## Parcelas de janela e recibo de criação

O `string8` de título em `display/window_parcels/layout.rs` admite NUL interno, requer o byte final nulo e valida UTF8 antes de criar a string. O Reader Binder geral rejeita NUL interno. O protocolo de título continua local. Em `response.rs` há sete emissores chamados write. A revisão distinguiu as implementações por tipo e posição, incluindo o canal de entrada com descritor, a superfície com os nós exportados e a resposta de relayout que os agrega. Os IDs de transação já mesclados permanecem sujeitos à verificação de limite no pós-desenho. A sessão não aceita modificações nesse caminho. A revisão aproveitou os casos DW2 e BOOL e a execução nativa tidX9OzX, sem repetir a compilação.

O recibo `requirements-43980391-graph/calls-core.stdout` confirmou as posições de `PrivateExtras::write_body`, `write_local_binder` e `has_reply_objects`. O primeiro é distinto de `binder/parcel/codec.rs::write_body`. Registrados três create sem origem histórica e sem contar novamente os destinos já registrados por merges.

## Sessão de janelas

Em 109 origens de display/window_session, o perfil de LayoutParams é aplicado antes da projeção. Em relayout, os flags novos são comparados com o estado anterior de Window. O predicado dialog::is_overlay lê a classificação do painel e FLAG_NOT_FOCUSABLE. Window::is_overlay consulta o overlay já projetado. Window::is_subwindow_overlay e Window::is_inert_app usam is_some_and com as funções de atributos. A distinção impede inferir autorização de entrada da presença de uma superfície. O fechamento via released e died conserva o recolhimento das referências pendentes. Em switching, sondagem de confirmação em shown_connections permanece separada da escolha de destino em target_connection.

GitNexus f9e76f06 e fontes no Context Mode, sem mudança local de sessão desde 43980391. A fonte também confirma o uso das capturas por window_manager/tests, inclusive received com alias session_request. Os 25 auxiliares em tests.rs mantêm preparação e decodificação independentes. R250-DW5 chama vacate e sweep_vacant, R250-DW3 substitui admit por dublê e só prova offer. Esta revisão de vínculos não executou pilotos.

## Configuração, gerenciador de display e despacho de entrada

A densidade de dispositivo lida por CompatibilityInfo tem precedência de propriedades própria. A densidade lógica usada por Fullscreen e a extensão inicial da tarefa são dependências distintas. DisplayManager mantém um callback por processo, filtra a máscara e esvazia os registros em drained via map(DisplayManager::release), inclusive se algum forget falhar. A simulação em testes preserva a leitura independente dos objetos e exceções da resposta.

Em input_dispatcher, o prazo vence quando a espera do evento mais antigo excede o limite. A fila de controle em publish e a entrega local em publish_local aplicam limites diferentes. cancel_gesture entrega a ação final via send. R250-DW1 verifica o canal inicial, perda de foco, retorno antecipado e a fronteira do prazo. Conferência por CM e GitNexus em 61 origens, sem nova execução.

## Parecer independente de Guest ABI

Shared confrontou os cinco IDs com GitNexus e as fontes em review_subsystems_guest_abi.tsv da campanha 241-migration.IH2ZUnMu. O relatório requirements-0286f6c6-graph/phases.json marca apenas a pendência declarada nesses IDs. A segunda leitura independente confirmou os ajustes de consumidores. Não houve mudança de dono nem nova execução.

- `subsystems/guest_abi/errno.rs#7:15#of` inclui write_document em io.rs:294 e host em volume/mod.rs:287, que aplicam o sinal após a tradução.
- `subsystems/guest_abi/iovec.rs#10:15#entries` mantém seis vínculos, inclusive dois message, sem delegar acesso à memória.
- `subsystems/guest_abi/network.rs#12:15#socket_address` inclui name em inet/mod.rs:777.
- `subsystems/guest_abi/network.rs#33:15#admitted_family` rege o acesso direto em create e ip_available.
- `subsystems/guest_abi/network.rs#37:15#ip_available` inclui global_alert, synchronize_stats, confirm_initial_firewall e tether_stats, além de três usos já registrados.

## Cabeçalho Binder e métodos de Writer

A revisão independente de `subsystems/android/binder/wire.rs#304:8#interface_header` em 6f466ee8 confirma duas leituras na ordem anterior. A primeira pula oito bytes e a segunda lê o inteiro que identifica a interface. A marca incorreta ainda gera InvalidData em descriptor e PermissionDenied em interface. A validação de UTF16 continua integral nos dois caminhos. R241-IHDR1 verifica a delegação, R249-WIRE3 exercita as duas operações e R241-CUR1 cobre o consumidor. Recibo do coordenador mE4ZsDij. O relatório anterior de 0286f6c6 não contém o método novo.

O relatório de 0286f6c6 deixou sem origem sized e slice de Writer. A consulta histórica f6258dee comparada ao pai confirma extrações de trechos de métodos mantidos, sem origem inteira transferida. As posições agora são 372:19 e 411:19. Em sized, os quatro ramos de Bundle e a resposta de contas estão na fonte, ausentes do grafo. Em slice, GitNexus aponta write_slice e a fonte também mostra inline_list. Os controles de service_frames distinguem comprimento aninhado e vazio (R249-SFR1) de contagem de itens após filtro (R249-SFR2).

## Parecer independente de environment

Shared confirmou os 22 vínculos após correção. field participa dos dois parse, de take, number, list, splits e opt_pkg. Manifest::splits também alimenta publication::matches_set. Details::take usa hex_text diretamente na largura 32 e passa digest::hex de 64 para list nas listas de signatários e linhagem. A referência em and_then(schema) está na fonte da linha 138. A conferência dos 22 IDs usa `review_subsystems_environment.tsv` e `requirements-0286f6c6-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/environment/container.rs` — `#35:12#label`, `#62:19#new`, `#71:8#fmt`, `#91:4#entry`, `#115:4#read`, `#133:8#validate`, `#133:4#inspect`
- `subsystems/environment/manifest.rs` — `#67:4#field`, `#80:15#base_path`, `#100:4#schema`, `#115:12#parse`, `#198:12#splits`, `#203:19#split_path`, `#209:12#generation`, `#214:19#installed`, `#296:8#take`, `#298:12#number`, `#305:12#list`, `#386:4#splits`, `#416:8#parse`, `#71:4#hex`, `#75:8#container_package`

## Parecer independente de zephyr

Shared confirmou os vínculos após a correção de SessionLifecycle::state e transition_to. Os métodos de ComponentTable acessam o elemento pelo índice em lifecycle.rs:87,95. As duas origens de projeção de capacidades continuam convergindo para capabilities em runtime.rs, com distinções de perfil nos dados. A conferência dos 47 IDs usa `review_subsystems_zephyr.tsv` e `requirements-0286f6c6-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/zephyr/lifecycle.rs` — `#15:8#default`, `#22:18#new`, `#29:18#state`, `#33:12#transition_to`, `#44:12#begin_init`, `#48:12#activate`, `#52:12#mark_idle`, `#56:12#suspend`, `#60:12#release`, `#72:8#default`, `#79:18#new`, `#86:18#state`, `#90:12#transition`, `#100:12#apply_pressure`, `#112:8#suspend_idle`, `#134:8#default`, `#141:18#new`, `#150:12#try_begin_init`, `#184:12#finish_init`, `#206:12#release`
- `subsystems/zephyr/runtime.rs` — `#33:14#map_pressure`, `#43:8#current_pressure`, `#49:8#retention_cli_arg`, `#63:14#effective_budget`, `#120:18#new`, `#148:18#descriptor`, `#153:18#state`, `#158:18#component_state`, `#162:12#begin_init`, `#166:12#activate`, `#171:12#release`, `#187:12#transition_component`, `#201:12#apply_pressure`, `#83:14#angle_metal_capabilities`, `#96:14#software_capabilities`
- `subsystems/zephyr/compositor.rs` — `#52:8#default`, `#70:4#mean`, `#76:18#state`, `#80:8#retention`, `#89:12#choose`, `#131:12#mixed_in_memory`, `#137:12#mixed_on_gpu`, `#147:8#slower`, `#157:12#opened`, `#174:19#opening_failed`, `#182:12#rest_at`, `#193:12#rest`

## Mensagens de entrada, canais e árvore de camadas

Response::decode valida HEADER_SIZE de oito bytes antes da leitura de tipo e sequência. field continua necessário para os tempos i64, o identificador i32 e o leitor de teste. Shared e Platforms verificaram que a leitura de dois u32 poderia usar u32_at sem risco de truncamento. A decisão é preservar a primitiva local de largura constante. Substituir apenas dois campos manteria a mesma operação no módulo e introduziria uma segunda forma de ler o mesmo pacote. GitNexus encontra o símbolo mas omite o vínculo em input_dispatcher/delivery::receive, confirmado em fonte.

A decisão de ancoragem em Scene::anchor permite anexar à janela autorizada sem transferir sua propriedade. Em scene/channels, Layer::historical_probe delega por is_some_and a InputSink::historical_probe, que classifica variantes de canal. A permanência das duas operações preserva o tratamento de destino ausente. SharedSlot::pixels em display/mod.rs só representa a variante vazia no perfil sem a combinação macOS e keystore.

## Parecer independente de accounts

Interfaces confirmou cinco ajustes. A chamada de key ocorre apenas em load_index. answer usa of duas vezes e managed também usa of. O consumidor de known é reply_flags. Os casos de refresh_accounts são FACCT2 e FACCT3. O vínculo a FACCT4 foi retirado do método de escrita de string opcional porque o piloto não seleciona essas transações. Permanecem NSTR1 e NSTR2. A conferência dos 85 IDs usa `auditoria_android_facades_accounts.tsv` e `requirements-0286f6c6-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/accounts/vault/directory.rs` — `#4:25#accounts_dir`, `#8:15#ensure_private_dir`, `#18:15#write_private`, `#32:15#load_index`, `#79:15#save_all`, `#138:15#load`, `#157:15#lock`
- `subsystems/android/facades/accounts/mod.rs` — `#80:8#from`
- `subsystems/android/facades/accounts/protocol.rs` — `#5:15#put`, `#31:4#write_accounts`, `#44:4#write_filtered`, `#59:4#read_account`, `#75:15#nullable_account`, `#88:4#write_nullable`, `#105:15#visibilities`, `#127:4#check_visibility`, `#138:4#now_ms`, `#145:25#answer`
- `subsystems/android/facades/accounts/session.rs` — `#5:19#asks_account_types`, `#9:19#set_account_types`, `#13:19#account_types`, `#18:19#account_token`, `#27:19#account_token_allowed`, `#46:19#show_account`, `#71:19#allow_account_token`, `#89:19#save_account_token`, `#98:19#account_confirmed`, `#106:19#account_authenticated`, `#115:19#accounts_shown`, `#140:19#rename_account`, `#164:19#account_news`, `#184:19#refresh_accounts`, `#190:19#remove_account`
- `subsystems/android/facades/accounts/tests.rs` — `#14:8#new`, `#22:8#vault`, `#28:8#drop`, `#33:4#account`, `#38:4#invoke`, `#80:4#seen`, `#168:4#add`, `#177:4#password`, `#183:4#set`
- `subsystems/android/facades/accounts/vault/codec.rs` — `#5:15#escape`, `#17:15#unescape`, `#29:29#key`, `#35:19#notice`, `#44:19#has_secrets`, `#49:25#valid_id`, `#57:4#encode_u32`, `#61:4#encode_str`, `#66:4#decode_u32`, `#75:4#decode_str`, `#85:15#serialize_secrets`, `#114:15#deserialize_secrets`, `#162:4#load_or_create_keys`, `#188:15#encrypt_secrets`, `#194:15#decrypt_secrets`
- `subsystems/android/facades/accounts/vault/revision.rs` — `#4:4#stamp`, `#19:4#told`, `#31:29#at`, `#38:8#directory`, `#48:8#refresh`, `#63:8#replace`, `#71:29#touch`, `#77:29#take_news`, `#82:29#read`, `#89:8#read_in`, `#106:29#change`, `#138:8#list_public`, `#150:8#remove_account`, `#155:8#list_token_grants`, `#172:8#revoke_tokens`, `#191:8#set_shown`, `#232:8#remove_by_owner`
- `subsystems/android/facades/accounts/visibility.rs` — `#7:15#resolved`, `#18:15#is_visible`, `#25:25#known`, `#54:19#of`, `#58:19#managed`, `#66:29#asks_types`, `#79:29#token`, `#88:29#save_token`, `#102:29#confirmed`, `#115:29#authenticated`, `#122:29#remove`

## Camadas, transações de cena e concessão de display

Entre as 71 origens deste recorte, a projeção de propriedade em producer_layer exige UID, PID e metadados da superfície. may_submit acrescenta a elegibilidade em accepts_submission, inclusive retirada e perfil legado. O chamador de configuração BLAST não herda permissão de envio. O vínculo por is_some_and foi conferido na fonte, assim como os dois leitores de callbacks em app_layers.

O comprimento de blob_with_size conta quatro bytes do prefixo. blob lê diretamente o tamanho do corpo. As diferenças de validação impedem trocar os dois leitores entre si. Os consumidores agrupados de invalid e unsupported preservam o diagnóstico do ponto da chamada por track_caller. O controle fraco de revogação e a leitura da ponta de desconexão não ampliam a autoridade dos observadores. O fim automático de PrivateDisplay recolhe a Vsync quando o supervisor direto solicitou o recibo.

## Emissão de exceções Binder

Em 33a80e9a, `subsystems/android/binder/wire.rs#459:19#exception_header` recebe código e motivo. A fonte confirma 23 usos em 16 arquivos e 17 métodos, antes distribuídos em 24 sequências. Os sufixos de exceções de serviço permanecem com cada emissor. A verificação cruzada da estrutura não substitui a execução de cada ramo. Recibos do coordenador HwdZKIjB (11/11), 8aOToV93 (7/7) e 0E5j7RMY (55 aprovados e um ignorado).

## Campos opcionais de notificações e referências de teste Binder

Em 59d98639 o método `subsystems/android/facades/channels/protocol.rs#13:4#marked` conserva a projeção Option de string. A delegação para strict_bool limita-se ao discriminante de 32 bits usado em quatro campos de Channel::read e três de read_group. Interfaces identificou o caso, Shared confirmou os erros e GitNexus mostrou dois consumidores com impacto baixo. A primeira montagem de MRK1 não importou TYPE_FD (yaUG0CQB). Corrigida a montagem, o comparador com a implementação anterior passou e a ausência da chamada foi detectada em o4bUkO4Q. W3kSUfyp confirmou 5/5 em MRK1, BOOL1/2, HFA6 e NTF4. Os controles de cursor e truncamento pertencem a MRK1. NTF4 não lê esses sete campos.

Em 0286f6c6, transaction_count.rs:104 lookup e first_use.rs:198 dispatched só existem sob cfg(test). Estão fora de revisoes.tsv e do conjunto call-function do recibo Rust. São auxiliares de observação dos testes e não originam criações de produção. Em Linux, o método reserved_address do receptor é consultado em receive_parcel:460 e no argumento de publication_pages:651. No endpoint do transporte, take_transitions e node_counts têm usos nas linhas 582 e 666.

## Parecer independente de binder_receiver

O coordenador confirmou os usos de Receiver em write_read, ReservedSlot::drop, receive_parcel e close_failed_delivery. As posições 460 e 651 em linux/binder/mod.rs comprovam a consulta antes de mapear páginas. Em context_transport/endpoint.rs, run_endpoint consome take_transitions na linha 582 e node_counts na 666. A conferência dos 31 IDs usa `review_subsystems_binder_receiver.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/buffers.rs` — `#23:19#new`, `#33:19#full`, `#48:8#occupied`, `#67:19#reserve`, `#85:19#unreserve`, `#89:8#address`, `#93:19#reserved_address`, `#99:19#publish`, `#152:19#free_pointer`, `#163:19#clear`
- `subsystems/android/binder/device.rs` — `#58:19#hardware`, `#65:19#device`, `#69:19#hold_context`, `#73:19#looper_command`, `#99:19#waiting`, `#107:19#request_looper`, `#134:19#cancel_spawn`, `#139:19#thread_exit`, `#144:19#receiver_mapped`, `#148:19#register_receiver_mapping`, `#152:19#receiver`, `#156:19#set_oneway_spam_detection`, `#160:19#set_max_threads`
- `subsystems/android/binder/node_refs.rs` — `#19:8#needed`, `#25:19#idle`, `#29:8#schedule`, `#46:19#hold`, `#73:19#node_counts`, `#82:19#take_transitions`, `#93:19#acknowledge`, `#104:8#drop`

## Parecer independente de binder_support

O parecer do coordenador cobre os vínculos de observação, arquivos, registros de processo e recusas. write_refusal passou a delegar o prefixo em 33a80e9a, preservando a produção do diagnóstico desde report_refusal. Os vínculos aos pilotos representam inspeção do escopo, sem presumir resultados novos. A conferência dos 26 IDs usa `review_subsystems_binder_support.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/reference_capture.rs` — `#27:19#enabled`, `#35:8#parse`, `#66:19#request`, `#110:19#reply`, `#122:4#list`, `#138:4#hex`
- `subsystems/android/binder/kept.rs` — `#9:19#take`, `#22:19#new`, `#31:8#eq`, `#39:8#drop`
- `subsystems/android/binder/members.rs` — `#34:8#lock`, `#38:19#join`, `#61:19#find`, `#68:8#drop`
- `subsystems/android/binder/offers.rs` — `#28:19#decode_at`, `#89:4#sample`, `#101:19#new`, `#111:19#observe`
- `subsystems/android/binder/refusal.rs` — `#8:4#label`, `#18:15#report_refusal`, `#30:15#write_refusal`, `#43:15#notice`, `#51:15#report_io`
- `subsystems/android/binder/startup.rs` — `#27:19#new`, `#33:19#request`, `#77:19#commit`

## Parecer independente de binder_wire

O parecer do coordenador confirma a extração de interface_header em 6f466ee8 com recusa específica por consumidor. Acrescentei o vínculo de truncamento e posição em WIRE3, a leitura de Offer::decode_at e a codificação do motivo na prova EXHDR1. Writer::sized e slice têm controles separados em SFR1 e SFR2. A conferência dos 41 IDs usa `review_subsystems_binder_wire.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/wire.rs` — `#82:19#objects_in`, `#113:19#file_object`, `#127:8#nullable_utf16`, `#146:8#scalars`, `#196:19#handle`, `#207:19#nullable_handle`, `#219:19#nullable_local_binder`, `#235:19#binder_token`, `#240:19#nullable_binder_token`, `#245:19#binder`, `#268:19#descriptor`, `#276:19#interface`, `#302:19#null_binder`, `#8:4#invalid`, `#32:19#new`, `#36:19#with_objects`, `#44:19#take`, `#53:19#string8`, `#68:19#i32`, `#72:19#i64`, `#76:19#position`, `#121:19#is_empty`, `#153:19#nullable_string`, `#164:19#string`, `#168:19#list`, `#182:19#parcelable`, `#256:19#rest`, `#261:19#remaining`, `#306:19#handle`, `#315:19#i32`, `#320:19#i64`, `#325:19#string`, `#340:19#parcelable`, `#353:19#counted`, `#370:19#inline_list`, `#386:19#f32`, `#391:19#string8`, `#402:19#interface`, `#304:8#interface_header`, `#372:19#sized`, `#411:19#slice`

## Parecer independente de execution

Shared confirmou as correções de consumidores. Em ELF, o trio new, push e finish é utilizado em inspection/inventory::inspect_internal. ElfImage::parse_compat_4k é API pública exercitada diretamente por dois testes locais. Não confundir com a função de mesmo nome em headers. As consultas vaddr e end de Relro são de report::image. O arredondamento page_range é usado em report::image, report::relocations e bind. A API art_file_relro atende inclusive os testes diferenciais m03 e bionic_resources. LoadedImage::len ocorre no relato de relocações, e RunnerError::class também alimenta a projeção do Core. A conferência dos 147 IDs usa `review_subsystems_execution.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/execution/elf/aligned.rs` — `#33:15#built_for_4k`, `#71:4#overlap`, `#100:15#aligned_copy`, `#226:4#sections`, `#75:4#page`
- `subsystems/execution/abi.rs` — `#33:8#values`, `#51:8#eq`, `#80:8#eq`, `#89:12#check`, `#97:12#declaration`, `#128:12#render`, `#160:8#fmt`, `#181:22#call`, `#236:22#call_lifecycle`
- `subsystems/execution/elf/error.rs` — `#21:12#label`, `#39:19#new`, `#48:8#fmt`, `#55:15#format_err`, `#59:15#unsupported`
- `subsystems/execution/elf/headers/layout.rs` — `#41:8#expected_sizes`, `#47:8#read`, `#54:8#end`, `#66:8#rows`, `#71:4#parse_header`, `#138:25#executable_sections`, `#178:25#header_table_end`, `#209:8#new`, `#223:19#push`, `#270:25#exec_scanners`, `#294:25#parse`, `#298:25#parse_with_scs`, `#313:25#parse_compat_4k`, `#317:25#parse_compat_4k_with_scs`, `#327:4#compat_4k`, `#337:4#parse_with_granularity`, `#460:4#machine_name`
- `subsystems/execution/elf/mod.rs` — `#67:15#inspect_library_compatibility`, `#81:15#header_table_end`, `#98:19#new`, `#110:19#push`, `#146:19#finish`, `#157:4#inspect_library_compatibility_streamed`, `#198:15#executable_ranges`, `#230:8#fmt`, `#252:12#vaddr`, `#257:12#end`, `#262:12#memsz`, `#266:12#offset`, `#270:12#filesz`, `#274:12#align`, `#278:12#flags`, `#283:12#page_range`, `#287:8#contains_file_range`, `#315:12#parse`, `#382:12#parse`, `#392:12#parse_compat_4k`, `#403:12#is_compat_4k`, `#407:8#from_headers`, `#439:12#segments`, `#444:12#relocations`, `#449:12#relro`, `#456:12#executable_stack_requested`, `#460:12#soname`, `#464:12#needed`, `#469:12#initializers`, `#475:12#finalizers`, `#479:12#versioned_symbols`, `#483:19#bytes`, `#488:12#page_span`, `#496:8#read_vaddr`, `#507:8#align_down`, `#511:8#align_up`, `#258:15#page_segments`
- `subsystems/execution/elf/relocations.rs` — `#43:12#offset`, `#49:12#addend`, `#53:12#source`, `#82:12#vaddr`, `#87:12#end`, `#94:12#page_range`, `#100:15#validate_relro`, `#126:19#parse_rela`, `#193:8#validate_target`, `#218:8#place_of`, `#240:4#relocation_name`
- `subsystems/execution/elf/symbols.rs` — `#29:12#name`, `#34:12#value`, `#38:12#size`, `#58:12#find_function`, `#67:8#callable`, `#100:19#absolute_symbol`, `#121:19#read_string`, `#125:8#string_at`, `#138:8#read_symbol`, `#157:8#gnu_lookup`, `#212:4#gnu_hash`
- `subsystems/execution/loader/binding.rs` — `#14:8#offset_in`, `#85:8#finalize_compat_4k_protections`, `#141:12#relative_value`, `#147:19#address_of`, `#155:15#relocated_value`, `#21:19#bind`
- `subsystems/execution/loader/mod.rs` — `#43:8#fmt`, `#71:12#load`, `#115:19#initialize`, `#134:19#finalize`, `#147:12#dependency`, `#151:12#base`, `#155:12#len`, `#160:12#regions`, `#179:19#call`, `#197:12#release`
- `subsystems/execution/loader/segments.rs` — `#6:19#map`, `#58:45#map_segments`, `#116:4#protection_for`, `#17:8#map_compat_4k`, `#65:45#map_segments_with_code`
- `subsystems/execution/process/diagnostic_vdso.rs` — `#12:15#map`
- `subsystems/execution/process/entry.rs` — `#30:22#enter_bionic`
- `subsystems/execution/process/initial_stack.rs` — `#11:15#build`
- `subsystems/execution/process/mod.rs` — `#37:8#art_file_relro`, `#61:19#load`, `#184:19#pie_base`, `#187:19#interpreter_base`, `#191:19#vdso_base`, `#197:19#stack_base`, `#201:19#release`, `#211:8#measure_thread_pointer`
- `subsystems/execution/runner/input.rs` — `#10:15#read_provider`, `#35:15#read_limited`, `#43:4#read_file`
- `subsystems/execution/runner/mod.rs` — `#34:12#class`, `#50:8#fmt`, `#72:8#call`, `#96:8#call_image`, `#113:4#execute_checked`
- `subsystems/execution/runner/report.rs` — `#10:15#image`, `#62:15#relocations`, `#126:15#regions`, `#132:15#jit_regions`, `#147:15#released`
- `subsystems/execution/tls.rs` — `#13:8#measure_window`, `#23:8#measure_window_threads`, `#45:8#measure_load`
- `subsystems/execution/elf/dynamic.rs` — `#210:8#lifecycle_array`, `#69:19#parse_dynamic`
- `subsystems/execution/elf/headers/admission.rs` — `#10:25#verify_16k_wx_separation`, `#78:15#validate_load_impl`

## Parecer independente de linux_01

Shared confirmou os 176 registros, incluindo 18 complementos de consumidores. A construção de Log está em inherit_streams, enquanto log_socket consulta o objeto existente. Na entrega Binder, a confirmação do mapeamento ocorre em receive_parcel e no callback de publication_pages. O contexto do chamador distingue a emissão por streams::write da chamada a is_property_service em receive_from. A conferência dos 176 IDs usa `review_subsystems_linux_01.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/linux/ashmem.rs` — `#41:15#device_path`, `#54:15#metadata`, `#66:4#pages`, `#74:4#settings_array`, `#108:19#new`, `#120:8#state`, `#125:19#view`, `#168:19#is_bitmap`, `#175:19#profile`, `#188:19#received_profile`, `#203:19#settings_reader`, `#214:19#received_settings`, `#221:19#font_map`, `#229:19#received_graphics`, `#255:19#graphics_credit`, `#263:19#drawing`, `#284:19#received_fonts`, `#288:8#received`, `#303:8#set_name`, `#312:8#set_size`, `#321:8#set_allowed`, `#332:8#pin`, `#352:15#ioctl`, `#409:4#read_name`
- `subsystems/linux/binder/delivery.rs` — `#11:15#publication_pages`
- `subsystems/linux/binder/ioctl.rs` — `#22:25#ioctl`
- `subsystems/linux/binder/mod.rs` — `#20:15#detach`, `#68:4#u64_field`, `#77:4#read_bytes`, `#86:4#write_bytes`, `#348:4#publication_failed`, `#366:8#drop`, `#375:8#drop`, `#383:4#receive_parcel`, `#754:4#append_node`, `#769:4#close_failed_delivery`
- `subsystems/linux/binder/submission.rs` — `#14:15#refused_reply`
- `subsystems/linux/binder_policy.rs` — `#12:15#self_context_path`, `#40:8#submit`, `#58:19#read_at`, `#66:15#try_write`, `#74:4#write`
- `subsystems/linux/capabilities.rs` — `#16:15#bounding_member`, `#25:15#get`
- `subsystems/linux/clock.rs` — `#5:15#clock_gettime`, `#45:15#gettimeofday`, `#69:15#nanosleep`
- `subsystems/linux/creation_label.rs` — `#24:15#current`, `#28:15#set`, `#32:15#try_write`, `#40:4#write`, `#87:4#requested`
- `subsystems/linux/diagnostics.rs` — `#17:14#new`, `#28:15#measure_syscall`, `#47:15#report`, `#64:15#mark`, `#71:15#sample_marker`
- `subsystems/linux/display.rs` — `#12:15#control`
- `subsystems/linux/entry.rs` — `#6:4#report_abort`, `#43:22#aether_linux_svc`, `#88:22#aether_diagnostic_clock`, `#112:22#aether_diagnostic_vdso_clock`, `#121:22#aether_linux_clone`
- `subsystems/linux/epoll.rs` — `#42:4#events`, `#70:19#cancel_wakeups`, `#77:19#forget`, `#200:15#create`, `#281:15#wait`
- `subsystems/linux/eventhub_wake.rs` — `#30:19#new`, `#40:19#attach`, `#69:19#publish`, `#100:19#set_nonblocking`, `#114:19#attached`, `#132:19#before_wait`, `#143:8#release`, `#155:8#drop`
- `subsystems/linux/fd_events.rs` — `#29:15#pipe`, `#95:4#write_pipe`, `#128:4#pipe_error`, `#153:4#read_timeout`, `#172:15#poll`, `#219:15#select`
- `subsystems/linux/logger.rs` — `#23:19#new`, `#28:19#send`, `#37:4#format`, `#75:4#month_and_day`
- `subsystems/linux/memory/access.rs` — `#19:4#read_with`
- `subsystems/linux/memory/image.rs` — `#27:41#publish_image`, `#59:19#image_pages`, `#64:19#protect_image`
- `subsystems/linux/memory/mod.rs` — `#60:4#host`, `#66:25#new`, `#80:19#check_art_address_space`, `#87:8#gaps`, `#106:8#outside`, `#119:19#binder_receiver_at`, `#144:19#copy_encoded_string`, `#261:8#mapping_at`, `#266:8#owns_page`, `#274:19#shared_file_word`, `#282:19#atomic_word`, `#298:19#private_file_word`
- `subsystems/linux/memory/observation.rs` — `#18:8#new`, `#32:41#initial_sp`, `#36:41#virtual_size`
- `subsystems/linux/memory/pins.rs` — `#8:8#drop`, `#24:41#pin_shared_wait`, `#32:41#pin_stack`, `#36:41#unpin_stack`, `#40:41#stack_conflicts`, `#87:41#unpin_thread_mapping`
- `subsystems/linux/memory/syscalls/advice.rs` — `#157:41#materialize_array`, `#212:41#materialize_header`, `#242:41#msync_probe`
- `subsystems/linux/memory/syscalls/mod.rs` — `#46:4#page_align`, `#54:4#data_protection`
- `subsystems/linux/memory/syscalls/protection.rs` — `#203:8#seal_code_copy`, `#244:8#running_code`
- `subsystems/linux/mod.rs` — `#64:22#publish_image`, `#78:8#fmt`, `#91:15#start_bootstrap_timer`, `#97:15#set_trace`, `#101:4#trace_enabled`, `#105:15#inherit_streams`, `#112:15#prepare_signals`, `#116:15#set_guest_name`, `#120:15#set_guest_cwd`, `#124:15#check_art_address_space`, `#138:15#signal_fixture`, `#147:8#admit_binder_bootstrap_fixture`, `#160:8#admit_binder_context_fixture`, `#173:8#admit_binder_remote_fixture`, `#185:8#grant_binder_fixture_file`, `#193:8#attach_property_service_fixture`, `#259:8#attach_session_property_client_fixture`, `#272:8#admit_binder_service_manager_fixture`, `#292:8#observe_visual_files`, `#304:8#admit_package_code`, `#322:4#package_code`, `#360:4#code_segment`, `#372:4#neighbor_image`, `#399:8#publish_library_code`, `#408:8#publish_readonly_file`, `#417:8#publish_package_manager_properties`, `#440:8#publish_package_install_policy`, `#469:8#grant_platform_framework`, `#486:8#publish_private_observed_file`, `#497:8#publish_private_system_directory`, `#511:8#grant_private_display_state`, `#521:8#grant_private_package_state`, `#531:8#grant_private_server_state`, `#541:8#grant_private_device_root`, `#550:8#grant_eventhub_power`, `#560:8#grant_data_volume`, `#569:8#grant_search_index`, `#578:8#grant_recovery_index`, `#587:8#grant_probe_display`, `#599:8#admit_log`, `#606:8#grant_network`, `#613:8#grant_neighbor_code`, `#622:8#grant_app_data`, `#635:8#grant_shared_storage`, `#649:8#publish_probe_cache`, `#659:8#grant_shared_memory`, `#682:8#grant_private_user_records`, `#696:8#publish_connected_unix_stream`, `#705:8#publish_connected_unix_stream_with_files`, `#720:8#publish_unix_listener`, `#735:8#publish_readonly_file_with_owner`, `#751:8#publish_system_image_node`, `#766:8#publish_system_image_unverified`, `#781:8#grant_system_image_listing`, `#789:8#publish_file_alias`, `#797:8#publish_filesystem`, `#805:8#publish_file_relro`, `#814:8#effective_protection`

## Parecer independente de channels_clipboard

Interfaces confirmou a consulta de clipboard::changed em FAC4. O leitor marked conserva a distinção entre ausência, vazio e erro. O vínculo MRK1 cobre as sete posições por meio do método comum. A conferência dos 39 IDs usa `auditoria_android_facades_channels_clipboard.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/channels/protocol.rs` — `#4:4#invalid`, `#8:15#illegal`, `#13:4#marked`, `#21:15#write_marked`, `#28:4#write_nullable`, `#35:4#size`, `#39:25#skip_sound`, `#49:4#skip_alerts`, `#76:25#skip_attributes`, `#95:4#skip_audio`, `#101:8#read`, `#136:19#write`, `#168:15#write_slice`, `#189:4#read_slice`, `#210:25#known`, `#235:29#answer`, `#430:4#check_reply`, `#437:4#read_group`
- `subsystems/android/facades/channels/publication.rs` — `#7:19#enqueue`, `#35:29#post_service`, `#46:29#end_service`, `#62:8#post`, `#136:29#answered`, `#157:19#live`, `#164:19#create`, `#227:19#create_group`, `#245:19#write_group`, `#258:15#withdraw`, `#265:19#delete`
- `subsystems/android/facades/clipboard.rs` — `#23:15#known`, `#43:4#text`, `#54:4#bundle`, `#73:8#read`, `#104:8#store`, `#120:19#answer`, `#234:8#changed`, `#254:19#died`, `#262:19#release`, `#272:4#outside`

## Parecer independente de connectivity

Interfaces confirmou a inclusão do vínculo de Asked::read via reexport de Capabilities no módulo jobs. Os pilotos de registro que não enviam a carga opcional não comprovam a leitura dela. A conferência dos 27 IDs usa `auditoria_android_facades_connectivity.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/connectivity/callbacks.rs` — `#6:19#refresh`, `#18:8#has_listeners`, `#26:8#start_watch`, `#36:29#follow`, `#45:29#has`, `#49:29#shown`, `#53:29#signal`, `#58:29#tell`, `#104:8#drop_messenger`, `#115:29#release`, `#125:29#died`, `#143:29#answer`, `#256:19#register`, `#373:4#notify`
- `subsystems/android/facades/connectivity/mod.rs` — `#105:8#default`
- `subsystems/android/facades/connectivity/projection.rs` — `#4:25#known`, `#25:15#host_link`, `#39:4#write_bytes`, `#46:4#write_address`, `#58:19#capabilities`, `#70:19#link_properties`, `#113:15#network_info`, `#130:19#default_network`, `#144:19#read`, `#198:19#satisfied`, `#208:19#write`, `#236:15#denied`

## Parecer independente de media_session

Interfaces confirmou as correções dos vínculos de Session::told e controlled e a presença apenas do registro de callback em listen. AAM7 exercita told. AAM6 exercita controlled. A conferência dos 36 IDs usa `auditoria_android_facades_media_session.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/media_session/playback.rs` — `#5:4#moved`, `#34:4#items`, `#53:15#write_queue`, `#69:19#told`, `#174:8#sender`, `#197:19#enqueue`, `#237:19#controlled`, `#358:8#follow`, `#389:4#media_button`
- `subsystems/android/facades/media_session/protocol.rs` — `#4:15#invalid`, `#8:15#security`, `#13:4#place`, `#18:25#owns`, `#22:25#descriptor`, `#32:25#known`, `#46:15#rest`, `#60:15#told`, `#65:29#serves`, `#82:29#answer_session`, `#118:29#answer`, `#199:29#died`, `#219:29#release`
- `subsystems/android/facades/media_session/publication.rs` — `#6:19#tell_queue`, `#14:19#node`, `#19:19#tell`, `#34:19#ask`, `#56:19#end`
- `subsystems/android/facades/media_session/tests.rs` — `#16:8#watch`, `#19:8#forget`, `#23:8#send`, `#34:8#new`, `#40:8#send`, `#66:8#create`, `#77:8#listen`, `#86:4#node`, `#94:4#state`

## Parecer independente de content_discovery_dispatch_jobs_keyboard

Interfaces confirmou as provas de leitura de configurações e despacho. FAC7 usa selected e dublês. FAC5 exercita HAS_KEYS sem passar por write_device. A conferência dos 32 IDs usa `auditoria_android_facades_content_discovery_dispatch_jobs_keyboard.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/content.rs` — `#10:4#settings_table`, `#43:4#uri`, `#51:19#read`, `#59:8#checked`, `#80:8#body`, `#112:15#named`, `#127:4#authority`, `#132:4#is_media`, `#145:8#hears`, `#157:4#no_provider`, `#168:19#observes_media`, `#173:19#changed`, `#211:19#admit_authority`, `#215:19#knows_authority`, `#220:19#notify`, `#233:19#observer`
- `subsystems/android/facades/discovery.rs` — `#17:4#failure`, `#30:15#known`, `#42:15#owns`, `#54:19#connect`, `#92:19#answer`, `#113:19#died`, `#124:19#release`
- `subsystems/android/facades/dispatch.rs` — `#5:8#dispatch`, `#232:19#answer_with_toast`, `#261:19#oneway`, `#296:19#died`, `#346:19#reply_flags`
- `subsystems/android/facades/jobs.rs` — `#5:15#known`
- `subsystems/android/facades/keyboard.rs` — `#16:15#query`, `#75:4#sent`, `#79:4#write_device`

## Parecer independente de absent_alarm_app_ops_audio

Interfaces confirmou o uso de clear em REMOVE_ALL por AAM4, e a chamada direta de request_focus por AAM1, sem passar por answer. A conferência dos 56 IDs usa `auditoria_android_facades_absent_alarm_app_ops_audio.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/absent.rs` — `#231:4#service`, `#235:15#offers`, `#241:15#descriptor`, `#245:4#words`, `#253:15#known`, `#258:4#needs_wake_lock`, `#270:4#rollback_call`, `#279:15#answer`, `#310:4#no_connection`
- `subsystems/android/facades/alarm.rs` — `#42:19#read`, `#72:8#left`, `#90:19#due`, `#108:19#next`, `#115:8#remove`, `#129:19#clear`, `#133:19#died`, `#143:15#notify`, `#164:15#known`, `#168:4#security`, `#172:4#owned`, `#184:4#sender`, `#191:4#present`, `#199:4#operation`, `#203:4#set`, `#298:15#answer`
- `subsystems/android/facades/app_ops.rs` — `#46:4#find`, `#50:4#parse`, `#64:4#op`, `#70:4#mode`, `#84:15#known`, `#100:15#answer`
- `subsystems/android/facades/audio/client.rs` — `#4:25#known`, `#30:25#told`, `#43:29#answer`, `#150:29#died`, `#166:29#release`
- `subsystems/android/facades/audio/mod.rs` — `#99:8#default`
- `subsystems/android/facades/audio/tests.rs` — `#16:8#watch`, `#20:8#forget`, `#24:8#send`, `#34:4#send`, `#58:4#focus`
- `subsystems/android/facades/audio/volume.rs` — `#6:8#loss`, `#14:8#dispatch`, `#29:8#handles`, `#33:19#holds`, `#39:4#rescale`, `#48:4#attributes`, `#71:19#index`, `#79:19#set`, `#86:19#adjust`, `#108:8#unused`, `#115:19#drop_unused`, `#128:19#remove`, `#145:19#position`, `#149:19#request_focus`

## Parecer independente de mod_notification_offers_power_sensors_shortcuts_spelling

Interfaces confirmou as correções na reconciliação de 59d98639. NTF1 cobre plain e NTF2 alcança o discriminante de ação e tail. NTF6 não percorre a leitura da notificação. O recebimento unidirecional também verifica supports. A conferência dos 34 IDs usa `auditoria_android_facades_mod_notification_offers_power_sensors_shortcuts_spelling.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/mod.rs` — `#264:4#malformed`, `#268:4#unanswered`, `#272:4#finish`
- `subsystems/android/facades/notification.rs` — `#33:19#sticky`, `#37:19#of_service`, `#41:19#alerts_once`, `#46:4#invalid`, `#50:4#unsupported`, `#55:4#present`, `#64:4#words`, `#77:4#icon`, `#100:4#sender`, `#108:4#no_views`, `#116:4#plain`, `#142:4#action`, `#168:15#read`, `#175:4#head`, `#220:4#tail`, `#254:4#end`
- `subsystems/android/facades/offers.rs` — `#6:19#read`, `#44:19#offers`, `#82:19#supports`, `#125:15#pixel_size`, `#133:15#descriptor`
- `subsystems/android/facades/power.rs` — `#25:15#known`, `#43:4#security`, `#47:4#acquire`, `#75:15#answer`
- `subsystems/android/facades/sensors.rs` — `#11:15#known`, `#20:15#answer`
- `subsystems/android/facades/shortcuts.rs` — `#28:15#known`, `#38:15#answer`
- `subsystems/android/facades/spelling.rs` — `#12:15#known`, `#22:15#answer`

## Parecer independente de state_tests_toast_widgets

Interfaces confirmou as correções na reconciliação de 59d98639. O callback de release está em drained, e as duas chamadas diretas para controladores de serviço estão em foreground. O nome node dentro da prova de recursos ausentes é uma closure própria. As provas de feedback chamam virtual_key_feedback e sound_effect, distinguindo construção e entrega de cada solicitação. A conferência dos 55 IDs usa `auditoria_android_facades_state_tests_toast_widgets.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/facades/state.rs` — `#7:15#virtual_key_feedback`, `#25:4#no_ime`, `#41:19#new`, `#70:19#with_grants`, `#76:19#with_full_screen_intents`, `#82:19#with_all_files`, `#88:19#with_install_packages`, `#94:19#with_battery_optimization`, `#99:19#with_network`, `#106:19#tell_network_callbacks`, `#111:19#network_has`, `#116:19#network_id`, `#121:19#follow_network`, `#126:19#network_signal`, `#131:19#due_alarms`, `#142:19#next_alarm`, `#147:19#allow_notifications`, `#152:19#post_service`, `#162:19#end_service`, `#172:19#notice_answered`, `#177:19#allow_all_files`, `#181:19#set_install_packages`, `#185:19#set_battery_optimization`, `#189:19#allow_exact_alarms`, `#193:19#release`, `#217:19#register_device_listener`, `#245:19#add_input_method_client`, `#274:19#start_input`, `#323:19#sound_effect`
- `subsystems/android/facades/tests.rs` — `#23:8#watch`, `#31:8#forget`, `#36:8#send`, `#51:4#objects`, `#58:4#node`, `#70:4#conversation`, `#99:4#received`, `#131:4#call`, `#204:4#exception`, `#1510:4#enqueue`, `#1534:4#toast_call`, `#1715:4#channel`, `#1734:4#ask`, `#1749:4#status`, `#1914:4#post`, `#1936:4#own_sender`, `#1943:4#timer`, `#1948:4#timer_with`
- `subsystems/android/facades/toast.rs` — `#29:8#notify`, `#39:19#release`, `#47:19#died`, `#60:19#toast_deadline`, `#74:8#hide_toast`, `#86:19#text_toast`
- `subsystems/android/facades/widgets.rs` — `#19:15#known`, `#33:15#answer`

## Seleção de descritores para diagnóstico

Em a8fd24e1 o método `subsystems/android/binder/transaction_count.rs#167:4#platform_interface` migrou para `subsystems/android/binder/observation.rs#4:15#platform_interface`. O contador via shown e ReferenceCapture::parse aceitam os mesmos prefixos Android, limite de 128 bytes, alfanuméricos ASCII, ponto, sublinhado e cifrão. service_name mantém seu limite de 96 para diagnóstico. Offer::decode_at limita a 127 antes da tradução. Embora admitam o mesmo alfabeto, são decisões distintas. O coordenador registrou 8e7XejCs, qZlRncsk (10/10) e kMP01iv8 (10 nativos), incluindo os vínculos OBSL1 e CAP3. O destino pós-migração requer novo relatório.

## Diagnóstico de recusas

O recibo de 59d98639 contém note e reject, nascidos em f6258dee, e note_static de aba126b0. A forma estática recebe bytes com quebra de linha já incluída. A forma formatada constrói a linha antes de escrever. reject limpa a resposta antes de escrever o cabeçalho e só então chama note. Os chamadores são confirmados pela fonte, inclusive as importações diretas que o GitNexus não recuperou. A prova test_checkpoint_messages em service_frames.py chama note_static e não tem caso nominal no cadastro consultado. Os vínculos SFR3–7 verificam respostas e não demonstram cobertura de todos os diagnósticos de cada serviço.

## Texto em Bundle

Em 0210c5af, `subsystems/android/binder/bundle/validation.rs#32:4#read_char_sequence` lê a marca estrita antes da string8. A projeção de legible recebe o texto antes da leitura do terminador de spans. Assim, a prévia conserva o par mesmo quando esse terminador está truncado ou contém span sem suporte. text só entrega o resultado depois de validar o terminador. Tipo simples ou texto nulo não consomem o próximo campo. A verificação independente de CHAR1 confirmou o controle de cursor e os dois resultados distintos no mesmo corpus. HDbwhRmG registrou somente a divergência estrutural esperada no RED. e9YNX7UP registrou 7/7.

## Parecer independente de linux_02

Shared confirmou os complementos de rede, threads, sockets e sinais. O reexport supervise_session_properties_fixture continua uma API pública oculta da documentação, sem uso direto encontrado em src ou tests. As pontes de frame foram conferidas em linux_entry.S. A consulta find é feita por buffer antes de exchange. A conferência dos 208 IDs usa `review_subsystems_linux_02.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/linux/network_config.rs` — `#34:19#read_only`, `#43:8#shared`, `#55:8#measurement`, `#71:8#info`, `#100:19#id`, `#105:19#new`, `#113:19#writable`, `#118:19#read_only`, `#122:19#stats_writer`, `#126:19#claim`, `#133:15#lock`, `#187:4#store`, `#191:4#word`, `#196:4#errno`, `#212:15#synchronize_stats`, `#222:4#project_absent_ip`, `#230:15#control`
- `subsystems/linux/runtime/identity.rs` — `#17:37#set_cwd`, `#25:37#child_of_cwd`, `#55:8#deref`, `#61:37#name`, `#65:37#process_name`, `#69:37#set_name`
- `subsystems/linux/signals/actions.rs` — `#34:21#host_signal`, `#70:19#load`, `#78:8#store`, `#86:37#sigaction`, `#170:37#tgkill`, `#207:4#own_signal`, `#221:37#kill`, `#256:37#sigtimedwait`
- `subsystems/linux/signals/alt_stack.rs` — `#23:37#sigaltstack`, `#110:4#restore`, `#127:37#detach`, `#139:15#current_range`
- `subsystems/linux/signals/code_ranges.rs` — `#24:14#new`, `#32:8#set`, `#40:8#containing`, `#64:14#new`, `#73:8#vacant`, `#84:8#put`, `#91:8#map`, `#102:8#add_all`, `#120:8#unmap`, `#172:8#get`, `#179:37#map_code`, `#190:37#add_codes`, `#200:37#unmap_code`, `#211:15#code_range`
- `subsystems/linux/signals/mod.rs` — `#20:15#inherited_mask`, `#24:15#initialize_inherited_mask`, `#30:4#host_mask`, `#37:4#guest_mask`, `#61:15#sigprocmask`, `#107:15#worker`, `#112:15#deliver`
- `subsystems/linux/sockets/endpoints.rs` — `#67:15#app_network`, `#71:4#app_network_of`, `#75:15#app_grant`, `#111:37#create`, `#215:4#with_unix_name`, `#245:15#bind_uevent`, `#261:37#bind`, `#324:37#connect`, `#350:4#connect_log`, `#365:4#connect_local`, `#390:4#connect_endpoint`, `#510:37#shutdown`, `#560:37#accept`, `#606:37#get_peer_name`, `#649:37#get_own_name`, `#665:37#listen`
- `subsystems/linux/sockets/inet/messages.rs` — `#37:4#allowed`, `#48:4#buffer_of`, `#115:15#source`, `#122:4#destination`, `#155:4#message_of`
- `subsystems/linux/sockets/inet/mod.rs` — `#88:8#state`, `#93:41#host`, `#99:19#new`, `#110:19#named`, `#116:8#only_v6`, `#123:8#bind`, `#146:8#listen`, `#176:8#join`, `#186:41#is_stream`, `#191:41#retain`, `#197:41#release`, `#211:8#adopt`, `#226:8#seen`, `#235:8#unspecified`, `#245:8#parse`, `#278:8#open`, `#293:8#connect`, `#356:8#settled`, `#379:8#transfer`, `#480:8#netlink`, `#507:4#wait`, `#523:4#find`, `#528:4#network`, `#534:15#create`, `#555:15#publish`, `#566:4#address_bytes`, `#583:15#connect`, `#599:15#bind`, `#616:15#listen`, `#632:15#accept`, `#688:4#bound_address`, `#695:15#shutdown`, `#720:15#write_sized`, `#743:15#name`
- `subsystems/linux/sockets/inet/options.rs` — `#22:15#setting`, `#37:4#known`, `#55:46#get_option`, `#114:46#set_option`
- `subsystems/linux/sockets/local.rs` — `#71:4#places`, `#76:4#covers`, `#85:8#overlaps`, `#98:8#port`, `#106:19#listen`, `#130:19#ready`, `#135:19#offer`, `#179:19#close`, `#191:8#queue`, `#242:15#next_port`, `#262:8#cycle_from`
- `subsystems/linux/sockets/mod.rs` — `#121:4#transport_error`, `#133:4#read_guest`, `#138:4#read_u64`, `#146:4#write_guest`, `#445:4#wait`
- `subsystems/linux/sockets/netlink.rs` — `#17:4#all`, `#28:4#message`, `#49:4#attribute`
- `subsystems/linux/sockets/packets.rs` — `#22:15#find`, `#29:4#send`, `#33:4#send_with_files`, `#68:4#receive`, `#79:15#receive_buffer`, `#112:37#try_write`, `#120:15#send_buffer`, `#143:15#message`
- `subsystems/linux/sockets/rights.rs` — `#30:19#pair`, `#35:41#received`, `#41:19#pair_end`, `#50:41#new`, `#76:41#property_service`, `#85:41#is_property_service`, `#89:41#send_property`, `#104:8#as_fd`
- `subsystems/linux/streams.rs` — `#140:4#vectors`
- `subsystems/linux/supervision.rs` — `#5:8#supervise_binder_context_fixture`, `#25:8#supervise_private_display`, `#51:15#supervise_binder_readiness_fixture`, `#83:15#supervise_session_properties_fixture`, `#111:15#visual_product`, `#127:15#provisioning_roles`, `#147:15#supervise_session_with_display`, `#184:22#supervise_observed_session`
- `subsystems/linux/suspend_blocker.rs` — `#8:15#change`
- `subsystems/linux/threads/clone.rs` — `#17:37#clone_process`, `#30:37#clone_bionic`, `#96:15#aether_linux_set_thread_frame`, `#101:22#aether_linux_teardown_frame`, `#118:22#aether_linux_exit_thread_frame`
- `subsystems/linux/threads/futex.rs` — `#24:15#wake`
- `subsystems/linux/threads/mod.rs` — `#60:15#cpu_ticks`, `#73:15#attached_count`, `#77:15#tid`, `#84:15#signal`, `#109:15#set_tid_address`, `#121:8#drop`, `#164:4#allocate_tid`, `#176:4#attach`, `#217:8#run`
- `subsystems/linux/threads/scheduling.rs` — `#36:8#boost`, `#45:8#disk`, `#53:8#latency`, `#62:8#importance`, `#66:8#join`, `#71:8#policy`, `#81:15#disk_request`, `#87:37#settle`, `#96:15#admitted`, `#104:4#error`, `#117:15#current`, `#132:15#inherit`, `#149:15#retire`, `#162:15#policy`, `#186:15#priority`, `#245:4#own_priority`, `#282:15#set_group`, `#303:15#set_cpuset`, `#320:4#change`, `#336:4#reschedule`
- `subsystems/linux/dispatch.rs` — `#15:4#getrandom`, `#46:4#parameters`, `#74:4#process_vm_readv`, `#147:15#cpus`, `#153:4#affinity`, `#193:8#syscall`, `#488:4,489:4#is_stream`, `#508:4,509:4#sendfile`, `#548:4,549:4#advise`
- `subsystems/linux/runtime/mod.rs` — `#11:15#uname`, `#28:15,85:15#getrlimit`, `#54:4,111:4#write_result`, `#59:4,116:4#write_locked`

## Parecer independente de linux_03

Shared confirmou as rotas de abertura, leitura, entrada de observador e encerramento. dispatch usa unlink e a finalização do descritor. close também serve às saídas de falha em pipe, pares de sockets e entrega Binder. A conferência dos 166 IDs usa `review_subsystems_linux_03.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/linux/descriptors/directory.rs` — `#21:8#directory_records`, `#135:37#getdents`
- `subsystems/linux/descriptors/exports.rs` — `#19:41#check`, `#22:16#read`, `#39:15#absolute`, `#47:41#publish_filesystem`, `#59:41#filesystem_by_path`, `#74:41#publish`, `#87:8#publish_metadata`, `#122:41#grant_platform_framework`, `#182:41#publish_system`, `#218:41#publish_system_unverified`, `#239:41#unverified`, `#244:41#verified`, `#252:41#grant_image_listing`, `#271:41#publish_observed`, `#293:41#has_path`, `#299:19#has_descendant`, `#316:41#alias`, `#331:41#by_path`, `#336:41#link`, `#344:41#publish_relro`, `#364:4#framework_snapshot`
- `subsystems/linux/descriptors/io.rs` — `#7:29#private_reader`, `#26:29#shareable`, `#60:29#shareable_refusal`, `#102:29#writable_document`, `#110:29#pipe_end`, `#118:29#pipe_wake`, `#125:29#materialize`, `#138:29#character_device`, `#145:29#proc_node`, `#171:29#resolve_io`, `#181:8#io_file`, `#185:29#mapping_source`, `#232:29#available`, `#291:29#seek`, `#394:29#read`
- `subsystems/linux/descriptors/opening.rs` — `#7:29#open_uevent`, `#26:29#uevent`, `#33:29#publish_unconnected_unix`, `#52:29#unconnected_unix`, `#59:29#set_property_endpoint`, `#63:29#set_property_client`, `#70:29#property_client`, `#80:29#unix_connect_token`, `#95:8#connection_entry`, `#107:29#connect_packets`, `#126:29#publish_packet_pair`, `#134:29#publish_stream_pair`, `#142:8#publish_socket_pair`, `#154:29#publish_stream`, `#158:29#publish_input_channel`, `#162:8#publish_socket`, `#178:29#unix_packets`, `#188:29#connect_stream_endpoint`, `#211:29#become_server`, `#225:29#publish_observer`, `#244:29#observer`, `#251:29#publish_timer`, `#270:29#timer`, `#277:29#publish_epoll`, `#293:29#epoll`, `#300:29#open_stats_barrier`, `#325:29#publish_network_config`, `#349:29#network_config`, `#356:29#claim_network_writer`, `#373:29#publish_event_counter`, `#392:29#event_counter`, `#399:29#grant_shared_memory`, `#407:8#open_shared_memory`, `#417:29#publish_region`, `#437:29#shared_memory`, `#444:29#admits_binder_path`, `#454:8#open_binder`, `#492:29#open`, `#564:29#open_proc`, `#574:8#admit_neighbor_library`, `#598:29#publish_late_code`, `#607:29#fetch_neighbor_code`, `#686:29#publish_unix_stream`, `#703:29#publish_inet`, `#708:29#inet`, `#716:29#unix_stream`, `#723:29#publish_unix_listener`, `#740:29#unix_listener`, `#747:29#transferable_file`, `#753:29#grant_binder_file`, `#767:29#binder_file`, `#776:29#publish_transferred`, `#821:29#publish_document`, `#841:29#publish_shared`, `#860:29#publish_pipe`, `#878:29#publish_pipe_end`, `#887:8#publish_event_pipe_end`
- `subsystems/linux/descriptors/package_state.rs` — `#19:4#is_list`, `#24:15#settled_mode`, `#30:15#creation_label`, `#37:19#grant_package_files`, `#63:41#chown_private`
- `subsystems/linux/descriptors/private_directory/mappings.rs` — `#6:41#private_remove`, `#63:41#private_rename`, `#156:41#sync_private_file`, `#181:41#private_write`
- `subsystems/linux/descriptors/private_directory/mod.rs` — `#76:8#accepts`, `#82:19#enumerated`, `#87:4#errno`, `#99:41#grants_directory_watch`, `#108:41#device_root_inode`, `#114:41#excludes_private_name`, `#126:19#private_child`, `#135:19#notify_parent`, `#3059:4#owned_cache_dir`
- `subsystems/linux/descriptors/private_directory/opening.rs` — `#6:41#grant_eventhub_power`, `#24:41#grant_device_root`, `#46:41#publish_system_directory`, `#59:41#grant_server_state`, `#77:41#grant_system_state`, `#116:29#publish_directory`, `#129:8#authorize_directory`, `#143:8#server_directory_domain`, `#157:19#place_directory`, `#244:41#private_open`, `#256:8#open_private_file`
- `subsystems/linux/descriptors/protected.rs` — `#55:8#names`, `#60:4#record`, `#65:15#recovered_by`, `#72:15#record_names`, `#132:41#is_sealed`, `#135:41#private_regular`, `#139:41#public_in_system`, `#172:41#grant_user_records`, `#232:19#restore_package_records`, `#255:19#seal_restored`, `#259:8#seal`, `#267:41#dup_record`, `#314:8#publish_duplicate`, `#438:41#verity_capable`, `#447:19#record_path`, `#466:41#chmod_private`, `#495:41#enable_verity`
- `subsystems/linux/descriptors/status.rs` — `#5:29#nonblocking`, `#11:29#selinux_access`, `#21:29#creation_label_owner`, `#29:29#is_file`, `#33:29#pollable`, `#78:29#directory_child`, `#120:29#in_apk_stage`, `#126:29#resource`, `#152:29#readable`, `#158:29#set_fd_flags`, `#166:29#fcntl`, `#177:29#set_status_flags`, `#276:29#unlink`, `#305:29#close`
- `subsystems/linux/descriptors/unowned.rs` — `#95:4#mount`, `#103:4#refusal`, `#111:4#parent`, `#120:4#plain`, `#149:8#unowned`, `#154:8#opens_for_writing`, `#162:8#unowned_entry`, `#182:41#unowned_change`, `#201:8#refuse`, `#232:41#unowned_rename`, `#269:41#app_owner`

## Parecer independente de linux_04

Shared confirmou os acessos de metadados e os caminhos de recuperação em volume. A injeção de falha em interrupt_recovery_frame exige recovery-fault e correspondência de 24 bytes no resultado e na entrada. A conferência dos 143 IDs usa `review_subsystems_linux_04.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/linux/descriptors/volume/mod.rs` — `#59:8#system`, `#68:8#app`, `#76:8#member`, `#92:8#directory`, `#165:8#into_iter`, `#200:8#filesystem`, `#242:8#deref`, `#256:8#is_directory`, `#260:8#class`, `#273:4#status`, `#282:4#host`, `#291:4#settle`, `#296:8#require`, `#338:8#permit`, `#362:8#identity`, `#371:8#enter`, `#383:4#split_last`, `#392:41#in_volume`, `#396:8#in_shared_storage`, `#400:8#unlinked`, `#404:19#volume_listing`, `#412:41#volume_status`, `#426:41#publish_probe_cache`, `#474:19#has_data_volume`, `#481:41#grant_volume`, `#509:41#grant_app_data`, `#564:8#attach_app_volume`, `#606:8#attach_volume`, `#635:8#volume_file`, `#653:19#data_mapping`, `#672:19#volume_sync`, `#691:41#volume_write`, `#744:41#volume_allocate`, `#788:41#has_app_volume`, `#792:41#volume_truncate`, `#826:41#volume_lock`, `#859:19#volume_rewind`, `#874:15#listed`
- `subsystems/linux/descriptors/volume/mutation.rs` — `#7:19#change`, `#13:8#release`, `#28:19#may_create`, `#39:19#newborn`, `#63:8#user_serial`, `#82:8#set_times`, `#108:8#set_mode`, `#121:19#shown_label`, `#125:8#may_set_attributes`, `#132:8#remove`, `#153:8#rename`, `#188:19#watched`, `#193:19#volume_key`, `#200:19#volume_notify_parent`, `#212:29#volume_notify_name`, `#227:29#volume_closed`, `#239:41#volume_followed`, `#246:8#volume_unlinked`, `#253:8#volume_forget`, `#267:8#volume_attributes_changed`, `#276:41#volume_user_serial`, `#297:41#volume_set_times`, `#322:41#volume_set_open_times`, `#346:41#volume_set_mode`, `#359:41#volume_remove`, `#378:41#volume_link`, `#393:41#volume_rename`, `#441:41#volume_set_open_mode`
- `subsystems/linux/descriptors/volume/opening.rs` — `#7:19#parent`, `#21:19#beyond_passage`, `#33:8#parent_below`, `#76:8#descend`, `#81:19#find`, `#104:8#open_found`, `#145:19#open`, `#160:19#status`, `#167:8#access`, `#195:15#external_storage`, `#209:15#package_directory`, `#210:8#suffix`, `#231:15#scoped`, `#236:4#is_root`, `#240:15#inode`, `#245:15#file_access`, `#254:15#open_host`, `#266:29#bind_system_sync`, `#284:19#volume_at`, `#321:41#volume_open`, `#415:41#data_lookup`, `#425:41#volume_status`, `#432:41#volume_access`, `#442:41#volume_filesystem`, `#459:19#volume_of`, `#468:29#filesystem_of`, `#475:41#volume_watch`
- `subsystems/linux/descriptors/volume/publication.rs` — `#7:19#publish`, `#31:8#make_directory`, `#56:19#create_file`, `#84:15#apk_tree_child`, `#105:15#published_apk_entry`, `#126:41#volume_make_directory`, `#180:41#apk_child_status`, `#216:41#label_apk_stage`, `#271:41#apk_label`, `#291:29#apk_snapshot`, `#332:29#writable_stage`, `#350:41#volume_label`, `#364:41#volume_open_label`, `#379:29#volume_set_open_owner`, `#400:41#allocate_stage`
- `subsystems/linux/descriptors/volume/recovery.rs` — `#79:4#header_size`, `#88:4#vector_limit`, `#129:8#array`, `#137:8#bitmap`, `#145:4#trie_file`, `#206:8#writer`, `#218:8#admits`, `#236:19#allow_resize`, `#277:8#pin`, `#296:8#index_lease`, `#429:8#app_writer`, `#469:19#resize_guard`, `#478:8#app_index`, `#545:19#interrupt_recovery_frame`, `#563:41#grant_recovery_index`, `#576:41#grant_search_index`, `#585:54#recovery_mapping`, `#638:41#resized_search_array`, `#650:41#written_search_header`, `#670:54#release_recovery_locks`
- `subsystems/linux/descriptors/volume/shared.rs` — `#32:15#identity`, `#41:15#created_label`, `#47:15#resolve`, `#82:15#above_user`, `#89:8#everything`, `#110:19#reach`, `#146:41#grant_shared_storage`, `#175:19#attach_shared_storage`
- `subsystems/linux/descriptors/volume/shared/tests.rs` — `#14:8#new`, `#47:8#session`, `#70:4#access`, `#79:8#drop`, `#84:4#open`, `#267:4#watch`, `#280:4#observed`

## Parecer independente de linux_05

Shared confirmou a revisão de integridade. IntegrityEnvironment::create atende launch em m03 e testes de recuperação. O caminho publish_checked chama create_replicas. A substituição individual é API pública com usos confirmados em testes. Não se presumiu um chamador de produção. A conferência dos 146 IDs usa `review_subsystems_linux_05.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/linux/eventfd.rs` — `#37:8#as_fd`, `#43:19#empty`, `#57:19#mark_every_write`, `#61:19#read`, `#69:8#take`, `#94:8#add`, `#121:4#errno`, `#129:15#create`, `#151:15#try_write`, `#161:15#wait_read`, `#178:4#write`
- `subsystems/linux/file_syscalls/io.rs` — `#5:25#available`, `#166:25#private_unlink`, `#200:25#new_link`, `#214:25#private_rename`, `#232:25#private_write`, `#285:4#write_document`, `#308:25#truncate`, `#339:25#record_lock`, `#374:25#decode_lock`, `#391:4#encode_lock`
- `subsystems/linux/file_syscalls/metadata.rs` — `#8:25#app_attributes`, `#128:25#lgetxattr`, `#202:15#explicit_times`, `#245:25#system_file_owner`, `#288:25#readonly_system_directory`, `#415:25#in_volume`, `#420:25#fstatfs`, `#429:25#statfs`, `#461:25#fstatat`, `#542:4#write_stat`, `#566:4#write_status`, `#578:4#stat_bytes`
- `subsystems/linux/file_syscalls/mod.rs` — `#22:15#with_path`, `#74:15#openat`, `#120:15#faccessat`
- `subsystems/linux/inotify.rs` — `#56:8#name_len`, `#64:8#len`, `#68:8#serialize`, `#96:8#as_fd`, `#127:19#new`, `#145:19#add`, `#172:19#watches_device_root`, `#181:8#enqueue`, `#219:19#notify`, `#226:8#enqueue_for`, `#243:19#watching`, `#248:8#outside`, `#254:19#follow`, `#261:19#collect_outside`, `#270:19#forget`, `#291:8#remove`, `#315:19#available`, `#325:19#read`, `#395:15#create`, `#412:15#add`, `#470:15#remove`
- `subsystems/linux/inotify/outside.rs` — `#34:4#seen`, `#67:19#follow`, `#82:19#forget`, `#87:19#own_change`
- `subsystems/linux/procfs.rs` — `#24:19#at`, `#71:19#path`, `#92:19#metadata`, `#116:19#render`, `#153:8#render_memory`, `#223:4#gzip_stored`, `#242:4#cpu_list`, `#249:4#stat`, `#263:4#task_stat`, `#274:4#task`, `#285:4#stat_line`, `#304:4#maps`
- `subsystems/linux/scan_io.rs` — `#19:15#enable`, `#25:4#group`, `#41:15#record`, `#51:8#record`, `#64:15#sample`
- `subsystems/linux/scan_io/visual.rs` — `#22:4#index`, `#51:37#enable`, `#58:37#start_open`, `#62:37#opened`, `#77:15#record`, `#83:4#totals`, `#107:4#jar_summary`, `#119:4#unused_libraries`
- `subsystems/linux/timerfd.rs` — `#45:8#as_fd`, `#51:19#read`, `#84:15#create`, `#113:4#duration_nanos`, `#122:15#set_time`, `#151:8#now`, `#163:8#program`, `#220:8#advance`, `#238:4#elapsed`, `#244:15#get_time`
- `subsystems/linux/verity/digest.rs` — `#7:4#block_hash`
- `subsystems/linux/verity/store.rs` — `#32:4#invalid`, `#36:4#valid_name`, `#44:4#hex`, `#52:4#object_name`, `#56:4#encode`, `#70:4#field`, `#76:4#fixed`, `#122:8#acquire`, `#146:8#vacant`, `#159:12#create`, `#204:12#identity`, `#269:8#install_object`, `#283:8#check`, `#303:8#seal`, `#313:12#replace`, `#344:41#change_name`, `#369:41#records`, `#380:19#check_replicas`, `#403:19#has_only_backup`, `#422:19#replace_replicas`, `#444:12#read`
- `subsystems/linux/descriptors/mod.rs` — `#63:8,66:8#of`, `#94:19,97:19#at`, `#102:19,105:19#metadata`, `#167:8,170:8#as_fd`, `#231:19,234:19#finish_close`, `#246:25,249:25#new`, `#280:19,283:19#filesystem`, `#295:19,298:19#observe_visual_files`, `#299:19,302:19#inherit_streams`, `#337:19,340:19#has_log`, `#342:19,345:19#log_socket`, `#349:19,352:19#is_stream`, `#356:19,359:19#admit_binder`, `#360:19,363:19#attach_binder_domain`, `#369:19,372:19#set_binder_notification`, `#373:19,376:19#binder_domain`, `#377:19,380:19#guest_uid`, `#383:19,386:19#binder_admitted`, `#387:19,390:19#eventhub_power`, `#391:19,394:19#binder_thread_exit`, `#401:19,404:19#binder`, `#408:8,411:8#notify_file`, `#437:8,440:8#notify_observers`, `#544:8,547:8#next_fd`, `#548:8,551:8#next_fd_from`, `#445:8,448:8#open_inner`
- `subsystems/linux/binder/mod.rs` — `#95:4#write_read`
- `subsystems/linux/binder/submission.rs` — `#20:15#submit_parcel`

## Parecer independente de linux_06

Shared confirmou as 19 correções finais, inclusive aliases de controle de memória em ashmem e network_config, encaminhamento de write_one e os vínculos de verificação de integridade. As seis tabelas de Linux cobrem 951 IDs. No total, o parecer de Shared atingiu 1.172 IDs fora de Android, sem equivaler à execução desses caminhos. A conferência dos 112 IDs usa `review_subsystems_linux_06.tsv` e `requirements-59d98639-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/linux/descriptors/protected.rs` — `#144:4#snapshot`, `#157:15#verified_view`, `#292:41#dup_over`, `#321:8#duplicate`, `#362:41#sendfile`, `#451:8#update_open_inode`, `#91:15#restore`
- `subsystems/linux/dispatch.rs` — `#494:15,495:15#write_one`
- `subsystems/linux/epoll.rs` — `#221:15#control`, `#84:8#control`
- `subsystems/linux/fd_events.rs` — `#144:4#always_ready`, `#297:4#wait`, `#65:15#read_pipe`, `#81:15#try_write_pipe`
- `subsystems/linux/file_syscalls/io.rs` — `#28:4#read_whole`, `#52:25#read`
- `subsystems/linux/file_syscalls/metadata.rs` — `#107:25#lsetxattr`, `#147:4#copy_attribute`, `#162:25#utimensat`, `#379:25#fstat`, `#453:4#write_filesystem`, `#510:25#readlinkat`, `#615:4#write_stat_bytes`, `#625:25#statx_record`, `#65:25#user_serial`, `#704:25#enable_verity`
- `subsystems/linux/inotify/outside.rs` — `#40:4#names`, `#49:4#contains_file`, `#97:19#collect`
- `subsystems/linux/memory/access.rs` — `#12:37#read_control`, `#48:37#write_control`
- `subsystems/linux/memory/mapping.rs` — `#131:19#overlaps_immutable_file`, `#150:19#overlapping`, `#156:19#remove`, `#193:19#clear_names`, `#221:19#insert`, `#242:19#mapped_prefix`
- `subsystems/linux/memory/mod.rs` — `#153:19#copy_string_bytes`, `#215:19#accessible`
- `subsystems/linux/memory/observation.rs` — `#143:8#describe_range`, `#199:41#initial_stack_size`, `#40:41#residency`, `#69:41#views`
- `subsystems/linux/memory/pins.rs` — `#109:19#check_thread_backing`, `#115:19#check_unpinned`, `#50:41#pin_thread_mapping`, `#99:8#thread_position`
- `subsystems/linux/memory/syscalls/advice.rs` — `#11:41#madvise`, `#332:41#name`
- `subsystems/linux/memory/syscalls/map.rs` — `#26:41#map`, `#386:8#map_shared_data`, `#424:8#map_shared_memory`, `#462:8#map_binder_receiver`, `#512:41#munmap`, `#556:41#mremap`, `#629:8#grow_anonymous`
- `subsystems/linux/memory/syscalls/protection.rs` — `#147:8#late_code`, `#161:8#seal_late_code`, `#19:41#mprotect`
- `subsystems/linux/runtime/identity.rs` — `#34:37#getcwd`, `#79:37#thread_name`
- `subsystems/linux/scan_io/visual.rs` — `#131:15#sample`
- `subsystems/linux/sockets/endpoints.rs` — `#23:37#pair`, `#81:15#app_refusal`
- `subsystems/linux/sockets/inet/messages.rs` — `#146:46#message`, `#20:37#buffer`, `#28:46#exchange`
- `subsystems/linux/sockets/local.rs` — `#150:19#accept`, `#197:15#bind`, `#268:15#listening`
- `subsystems/linux/sockets/mod.rs` — `#101:19#has_read`, `#107:19#read`, `#157:15#message`, `#348:15#receive_from`, `#426:15#send_to`, `#461:15#pair_io`, `#479:4#pair_transfer`, `#56:4#endpoint`, `#70:4#not_a_socket`, `#80:15#route`, `#94:4#look_up`
- `subsystems/linux/sockets/netlink.rs` — `#126:37#interface`, `#158:4#ask`, `#57:15#answer`
- `subsystems/linux/sockets/options.rs` — `#90:37#set_option`, `#9:37#get_option`
- `subsystems/linux/sockets/rights.rs` — `#111:15#decode`, `#130:15#encode`, `#93:19#authorizes`
- `subsystems/linux/streams.rs` — `#159:15#read_parts`, `#17:15#write`, `#198:15#write_parts`, `#233:15#read_stdin`
- `subsystems/linux/threads/futex.rs` — `#29:4#wake_in`, `#43:4#requeue`, `#78:4#wake_positive`, `#88:37#futex`
- `subsystems/linux/verity/digest.rs` — `#13:37#measure`
- `subsystems/linux/verity/store.rs` — `#168:19#create_replicas`, `#209:12#open`, `#246:8#commit`, `#287:41#verified`, `#319:41#replace_and_retire`, `#80:4#decode`
- `subsystems/linux/descriptors/io.rs` — `#127:29#read_source`
- `subsystems/linux/descriptors/opening.rs` — `#154:8#place`, `#467:8#place_transaction`
- `subsystems/linux/descriptors/volume/opening.rs` — `#174:8#observed`, `#443:41#on_volume`
- `subsystems/linux/runtime/mod.rs` — `#29:15#sysinfo`, `#52:4#system_information`
- `subsystems/linux/ashmem.rs` — `#77:4#uuid_text`

## Reconciliação do recibo 59d98639

O cruzamento de arquivos e nomes apresentou 20 destinos adicionais contra duas origens ausentes. O histórico identifica 19 criações, incluindo as três de refusal já descritas, e uma reescrita de class em wire_class. O método class que resta sob cfg(test) não acrescenta uma origem. Em 4ad4996e, write_filter incorporou o trabalho de list. As ações seguem na ordem recebida. A presença de categorias precede a remoção de repetidas, que conserva a primeira ocorrência. Writer::counted apenas codifica a contagem e chama o emissor. Shared, Interfaces e Core concordam com a fusão no consumidor. R247-PIF3 compara bytes de duas ações e listas com 0, 1 e 32 categorias distintas seguidas da ordem inversa.

Entre as criações, a fonte confirma open_write, seal e app_metadata em answer_session, e seal também em commit_session. service_record atende retrieve e bind_resolved. bind_for_other consulta bind_resolved fora de services. No cache da apresentação, set é interno a change e aplicado aos seis campos. O alias de ApkError::read em map_err cobre abertura, consulta de metadados e leitura. As verificações em GitNexus foram complementadas pela fonte em callbacks e usos por referência. A existência de uma criação no recibo não demonstra execução de todos os seus ramos.

## Presença de atributos e controles de leitura

Em 0d878ce5, window_session/protocol.rs#41:15#layout_params encaminha a presença a Reader::strict_bool e preserva map_err(malformed). creation::add e layout::relayout continuam recebendo os atributos somente com 1. R241-LAY1 comparou a leitura real da flag e um substituto de LayoutParams que emite sucesso ou erro. A matriz de 162 combinações verifica posição e diagnóstico inclusive em entradas parciais e valores inválidos. pfdQbjkJ detectou a falta da delegação e oj6g2m7I passou cinco controles incluindo BOOL1/2, MRK1 e BRF2.

HCeqmisL executou três controles. R241-PKR1 injeta UnexpectedEof e verifica classe, mensagem e apresentação de ApkError. R241-PKR2 compara strings simples e compostas, ordem, truncamentos, tipos inválidos, referências, densidade e conflitos de configuração. R241-SCHK1 exercita a emissão de mensagens literais pelo caminho de armazenamento com note_static. As demais associações a testes nativos do recorte são referências verificadas por leitura. APKR2 cobre a rota de leitura do APK.

## Controle e destino de mensagens em 24d942f8

A comparação com 0d878ce5 confirma que Message::destination_expired consulta a contagem forte sem adquirir a rota em post e cancel_thread. Message::is_control identifica Death, DeathCleared e NodeWork na admissão e na partição de drain(false). A ordem, os erros e o descarte fora da trava permanecem com a fila. R241-INB1 exercita o limite de chamadas, a reserva de retornos, controles intercalados, cancelamento de três destinos expirados e preservação da chamada sem retorno. O coordenador registrou 8xEzGcN9, a correção de path do piloto vuVUk7SG e o resultado verde gw6DDWZd. A inspeção independente utilizou os originais via Context Mode e o grafo anterior à extração.

## Parecer independente de binder_policy

O coordenador confirmou as decisões de permissão e o canal de consulta. A identidade do chamador e os limites de cada capacidade permanecem no domínio da política Android. A conferência dos 26 IDs usa `review_subsystems_binder_policy.tsv` e `requirements-0d878ce5-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/policy/access.rs` — `#15:29#new`, `#27:29#context_manager`, `#32:29#manage_display`, `#50:29#enable_system_data_verity`, `#60:29#suspend_blocker`, `#74:29#change_keystore_user`, `#88:29#locksettings_key`, `#102:29#binder_call`, `#114:29#binder_transfer`, `#126:29#fd_use`, `#138:29#reach_zygote`, `#149:29#reach_lmkd`, `#160:29#end_process`, `#167:29#set_manager_readiness`, `#174:29#set_property`, `#185:29#access_vector`, `#200:8#query`, `#210:8#query_all`, `#220:8#exchange`, `#255:15#visual_property_policy`
- `subsystems/android/binder/policy/principal.rs` — `#47:19#new`, `#78:19#matches_visual_context`, `#82:29#context`, `#108:19#uid`, `#131:29#name`, `#160:29#is_host_service`

## Parecer independente de binder_bundle

A revisão do coordenador distingue o texto estrito da projeção legível de CharSequence, inclusive quando aparece um span não suportado. A posse de objetos, os deslocamentos e a validação de tamanhos continuam independentes da escolha de projeção. A conferência dos 35 IDs usa `review_subsystems_binder_bundle.tsv` e `requirements-0d878ce5-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/bundle/images.rs` — `#6:15#without_pictures`
- `subsystems/android/binder/bundle/mod.rs` — `#111:8#fmt`
- `subsystems/android/binder/bundle/objects.rs` — `#6:19#of`, `#13:19#read`, `#22:19#from_body_with_objects`, `#31:8#from_field`, `#57:19#handles`, `#62:19#nodes`, `#67:19#strange`, `#75:19#keep`, `#88:19#filled`, `#121:19#entries`, `#130:19#asked_entries`, `#136:19#whole_entries`, `#141:8#spans`, `#217:19#visit_with_inner`, `#250:19#objects_in`, `#266:19#with`, `#269:12#relocate`, `#336:19#strings`, `#365:19#answers`, `#391:19#write`, `#399:19#write_with_objects`, `#396:8#write_body`
- `subsystems/android/binder/bundle/validation.rs` — `#4:15#invalid`, `#8:15#parcelables`, `#26:15#text`, `#40:15#envelope`, `#56:15#validate_body`, `#66:15#legible`, `#119:15#read`, `#155:15#java_hash`, `#160:15#string16`, `#172:15#write`, `#32:4#read_char_sequence`

## Tabela de deslocamentos de Parcel e Bridge

As quatro criações de fila e tabela constam em requirements-4bc72566-graph/calls-core.stdout. Interfaces conferiu independentemente os dois predicados de 24d942f8. O coordenador escreveu o codec comum em 4bc72566. A revisão independente de Subsystems confirmou limite 64, codificação little endian, leitura vazia sem avanço e posição do marcador de descritor. Parcel antepõe a tabela à carga e Frame faz o inverso. GitNexus mostrou as chamadas de read_parcel e with_layout. A fonte de bridge/wire.rs confirma as duas chamadas por reexportação omitidas no grafo. BB1 e BB2 verificam os quadros da ponte. BDC2 cobre número de leituras e truncamento no Parcel. São vínculos inspecionados nesta revisão.

## Composição de camadas, serviço e proporção da janela

A fila de SurfaceFlinger recebeu 83 decisões individuais de app_layers, dispatch, endpoint e picture. A composição preserva o crédito do produtor até a devolução do buffer, a ordem das conclusões por apresentação e a confirmação por geração de cena. O misturador seleciona caminhos de memória, dispositivo ou janela. O enquadramento de vídeo depende de observações estáveis. A ligação de callbacks à implementação de Service foi verificada diretamente em host_service/contract.rs, inclusive active, retry_pending e event_source. As referências de testes nativos registram chamadas na fonte sem execução nova. O parecer independente e o relatório deste grupo seguem pendentes.

## Parecer independente de binder_observations

O coordenador confirmou o uso de platform_interface por shown e ReferenceCapture::parse após a movimentação a8fd24e1. A regra de rótulo de observação continua separada dos limites 96 e 127 da seleção de serviço e de oferta. A conferência dos 20 IDs usa `review_subsystems_binder_observations.tsv` e `requirements-4bc72566-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/first_use.rs` — `#36:19#enabled`, `#41:19#new`, `#52:8#emit`, `#66:19#tracks_releases`, `#73:8#report_releases`, `#107:19#finish`, `#122:19#lookup`, `#145:19#interest`, `#152:8#listed`, `#214:19#delivered`
- `subsystems/android/binder/transaction_count.rs` — `#36:4#increment`, `#48:19#enabled`, `#57:19#call`, `#81:8#read_lookup`, `#106:19#absent`, `#115:8#drop`, `#131:19#report`, `#158:4#shown`, `#167:4#platform_interface`, `#177:4#service_name`

## Parecer independente de binder_refusal_created

O parecer do coordenador foi conciliado com o cadastro de SCHK1 para note_static. O caso comprova emissão literal de mensagens de armazenamento sem extrapolar o resultado para todos os chamadores. A conferência dos 3 IDs usa `review_subsystems_binder_refusal_created.tsv` e `requirements-4bc72566-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/refusal.rs` — `#11:15#note`, `#18:15#note_static`, `#24:15#reject`

## Conversão de nó em identificador na ponte

Em 30722d0e, node_handle em bridge/mod.rs:46 usa checked_sub(FIRST_NODE) e conversão para u32. A comparação das quatro expressões anteriores mantém PermissionDenied em outgoing, InvalidData em submit, retirada condicional em node e seleção explícita de ROOT_NODE em forward. O coordenador registrou vsGCbwcN → hIMzIXy3, seis provas incluindo BB3 nos extremos da faixa e nas rejeições. A revisão de Subsystems comparou o código e o controle sem nova execução. A criação depende do recibo de funções atual.

## Parecer independente de binder_parcel

O parecer do coordenador confirma a tradução, posse e descarte dos objetos, a fila e o controle de despachos. As duas criações de INB1 são tratadas separadamente com parecer de Interfaces. A conferência dos 51 IDs usa `review_subsystems_binder_parcel.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/parcel/rights.rs` — `#5:19#new`, `#26:19#bit_tube`, `#38:19#check_tube`, `#53:29#pin_target`, `#63:19#window_channel`, `#99:19#withhold`, `#119:29#local_export`, `#127:29#returns`, `#145:19#file_offset`, `#170:29#transfer`, `#210:8#translate_object`, `#26:29#has_reply_objects`
- `subsystems/android/binder/parcel/codec.rs` — `#4:15#valid_transaction_flags`, `#16:25#read_payload`, `#31:25#payload_len`, `#38:15#write_body`, `#44:4#received_socket`, `#53:25#read_parcel`, `#206:4#parcel_kind`, `#275:25#with_layout`, `#319:25#write_parts`, `#334:25#encode_parcel`
- `subsystems/android/binder/parcel/inbox.rs` — `#5:19#destination`, `#17:8#admits`, `#59:29#cancel_thread`, `#96:12#post`, `#126:29#wake_readers`, `#130:29#receive`, `#174:12#drain`
- `subsystems/android/binder/parcel/lifetime.rs` — `#5:25#wipe`, `#14:8#drop`, `#22:8#deliver`, `#35:8#watch`, `#50:8#mark_dead`, `#64:8#drop`, `#80:12#new`, `#100:29#mark_looper_entered`, `#104:29#has_active_looper`, `#108:19#export`, `#142:19#import`, `#180:29#object`, `#194:29#offered_object`, `#207:29#retire`, `#230:29#acknowledge`, `#240:29#change_reference`, `#267:29#watch_death`, `#292:29#update_watch`, `#320:29#forget_watch`, `#328:29#revoke_exports`, `#341:8#update`
- `subsystems/android/binder/parcel/mod.rs` — `#69:19#fonts`

## Parecer independente de binder_bridge

As chamadas de tradução de referências externas preservam a diferença entre nó raiz e identificador transportado. As quatro conversões do novo auxiliar foram verificadas por Subsystems separadamente da avaliação do coordenador. A conferência dos 32 IDs usa `review_subsystems_binder_bridge.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/binder/bridge/outgoing.rs` — `#10:8#outgoing`, `#65:8#submit`, `#137:8#retire`, `#148:8#node`, `#184:8#next`, `#213:19#start`, `#221:19#answer`, `#233:8#forward`, `#302:8#reply`, `#323:8#deliver`
- `subsystems/android/binder/bridge/wire.rs` — `#5:19#plain`, `#17:19#status`, `#26:19#returns`, `#36:19#write`, `#70:19#read`, `#101:15#object`
- `subsystems/android/binder/bridge/lifecycle.rs` — `#7:19#new`, `#35:19#run`, `#59:8#end`, `#84:19#close`, `#88:19#table`, `#92:19#tell`, `#98:8#notices`, `#125:19#unpin`, `#135:19#pin`
- `subsystems/android/binder/bridge/mod.rs` — `#110:4#present`, `#130:15#offer`
- `subsystems/android/binder/bridge/tests.rs` — `#18:4#app`, `#32:8#answer`, `#60:4#call`, `#103:4#number`, `#107:4#streams`

## Parecer independente de display_input

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 43 IDs usa `auditoria_android_display_input.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/input_dispatcher/delivery.rs` — `#5:19#dispatcher_id`, `#14:8#take_seq`, `#22:19#publish`, `#29:19#send`, `#40:19#queued`, `#46:8#flush`, `#71:19#receive`, `#114:19#oldest_wait`, `#121:19#unresponsive`, `#128:29#monitor`, `#173:19#broken`
- `subsystems/android/display/input_dispatcher/focus.rs` — `#5:19#new`, `#19:29#initial_focus`, `#33:29#publish_local`, `#76:29#focused`, `#80:29#focus`, `#96:29#touch_mode`
- `subsystems/android/display/input_dispatcher/tests.rs` — `#4:4#focus`, `#11:4#finished`, `#19:4#connected`, `#24:4#read`, `#174:4#motion`, `#205:4#action`
- `subsystems/android/display/input_message/axes.rs` — `#4:15#bad`, `#9:19#bit`, `#14:19#set`
- `subsystems/android/display/input_message/encoding.rs` — `#8:8#new`, `#15:8#put`, `#20:8#i32`, `#24:8#i64`, `#28:8#f32`, `#32:8#origin`, `#43:19#encode`, `#118:15#field`, `#129:19#decode`
- `subsystems/android/display/input_message/tests.rs` — `#5:4#origin`, `#15:4#at`, `#19:4#i32_at`, `#23:4#i64_at`, `#27:4#f32_at`, `#31:4#assert_origin`, `#40:4#touch`, `#52:4#motion`

## Parecer independente de display_manager_configuration

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 38 IDs usa `auditoria_android_display_manager_configuration.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/compatibility.rs` — `#31:19#device_density`, `#43:19#for_device`
- `subsystems/android/display/display_manager/callbacks.rs` — `#5:19#new`, `#15:19#release`, `#25:19#resize`, `#56:19#register`
- `subsystems/android/display/display_manager/mod.rs` — `#101:4#malformed`, `#105:4#unanswered`, `#109:4#finish`, `#118:8#answer`, `#145:8#died`, `#158:8#reply_flags`
- `subsystems/android/display/display_manager/projection.rs` — `#8:4#write_display_info`, `#96:19#dispatch`
- `subsystems/android/display/display_manager/tests.rs` — `#19:8#watch`, `#24:8#forget`, `#29:8#send`, `#44:4#conversation`, `#74:4#received`, `#94:4#call`, `#106:4#exception`
- `subsystems/android/display/fullscreen.rs` — `#21:19#matches`, `#26:19#window_info`, `#37:4#screen_layout`, `#62:15#activity_within`, `#70:15#task_configuration`, `#98:4#standard_activity`, `#107:15#process_configuration`, `#133:19#initial_layout`, `#146:8#bounds`, `#155:19#fullscreen`, `#168:8#configure_bounds`
- `subsystems/android/display/geometry.rs` — `#6:19#finish`, `#17:19#desktop`, `#43:19#desktop_extent`, `#49:19#opening`, `#54:29#density_dpi`, `#57:12#new`

## Parecer independente de display_scene

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 60 IDs usa `auditoria_android_display_scene.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/mod.rs` — `#85:19#pixels`
- `subsystems/android/display/scene/channels.rs` — `#5:29#channel`, `#12:29#handles`, `#28:19#historical_probe`, `#40:29#historical_probe_passive`, `#46:19#requires_channel_retirement`, `#62:29#managed_parent_of`, `#79:19#retires_channel`, `#118:19#reactivates_home_channel`, `#156:19#historical_probe`, `#165:29#is_overlay`, `#176:29#overlays`, `#198:29#dialog`, `#204:29#dialogs`, `#210:8#dialog_stack`, `#253:29#input_panel`, `#301:19#input_windows`
- `subsystems/android/display/scene/geometry.rs` — `#6:25#compat_factor`, `#19:25#app_extent`, `#31:15#contains_region`, `#41:29#content_origin`, `#48:29#managed_frame`, `#71:25#home_window`, `#78:25#historical_probe_window`
- `subsystems/android/display/scene/layers.rs` — `#5:29#revoke`, `#16:8#live`, `#23:19#owned`, `#33:19#anchor`, `#46:29#app_layer`, `#59:29#window_producer`, `#70:29#app_window`, `#82:29#has_children`, `#92:29#has_other_surface`, `#105:29#app_tree`, `#111:8#visit`, `#137:19#drawn`, `#184:29#create_child`, `#207:29#create`, `#227:8#insert`, `#287:29#owner`, `#294:29#name`, `#298:29#layer_metadata`, `#307:29#release`, `#348:19#hidden_by_policy`, `#362:19#collect_detached`
- `subsystems/android/display/scene/mod.rs` — `#29:19#from_binder`, `#34:19#binder`, `#38:19#sequence`
- `subsystems/android/display/scene/producer.rs` — `#7:19#producer_pid`, `#18:19#accepts_submission`, `#28:29#retire_producer`, `#42:29#configure_blast`, `#64:29#blast_destination`, `#68:29#may_submit`, `#73:29#producer`, `#77:8#producer_layer`, `#86:29#latch`, `#117:29#accepts_managed_popup_extent`, `#145:29#latch_managed_popup`
- `subsystems/android/display/scene/transaction.rs` — `#5:29#apply`

## Parecer independente de display_window_session_lifecycle

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 56 IDs usa `auditoria_android_display_window_session_lifecycle.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/window_session/creation.rs` — `#5:19#add`
- `subsystems/android/display/window_session/dialog.rs` — `#34:15#is_overlay`, `#41:15#is_panel`, `#49:15#is_leaving`, `#55:15#is_inert_app`, `#71:15#overlay_geometry`, `#153:15#menu_geometry`, `#215:4#axis`, `#252:4#anchored_axis`, `#333:15#geometry`, `#501:15#is_dialog_activity`, `#524:15#supported_activity`, `#540:4#gravity_axis`, `#593:15#activity_geometry`, `#681:15#supported`, `#720:19#projection`
- `subsystems/android/display/window_session/drawing.rs` — `#6:19#finish_drawing`
- `subsystems/android/display/window_session/layout.rs` — `#5:19#relayout`
- `subsystems/android/display/window_session/protocol.rs` — `#6:19#name`, `#11:15#refused`, `#18:15#malformed`, `#26:15#finish`, `#34:15#client`, `#41:15#layout_params`, `#49:15#whole`, `#62:29#answer`, `#100:8#dispatch`
- `subsystems/android/display/window_session/removal.rs` — `#6:19#vacate`, `#26:19#sweep_vacant`, `#41:19#holder`, `#54:19#focus_holder`, `#74:19#menu_owner`, `#86:8#has_floating_child`, `#95:19#active_parent_frame`, `#104:19#awaits_parent`, `#113:19#ready`, `#126:8#on_screen`, `#140:8#floats_on_screen`, `#151:29#reveal_waiting`, `#172:29#announce`, `#191:29#covered_dialog`, `#197:29#unannounced`, `#204:29#waits`, `#208:19#reveal`, `#296:19#close`, `#314:29#released`, `#325:29#revoke_all`, `#337:29#died`
- `subsystems/android/display/window_session/switching.rs` — `#9:52#switch_activity`, `#174:8#cover_floating`, `#255:8#leave_floating`, `#312:8#uncover`, `#336:29#in_touch_mode`, `#340:29#set_touch_mode`, `#381:29#shown_connections`, `#388:29#target_connection`

## Parecer independente de display_window_session_tests_window

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 53 IDs usa `auditoria_android_display_window_session_tests_window.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/window_session/tests.rs` — `#24:8#watch`, `#29:8#forget`, `#34:8#send`, `#39:48#display`, `#43:4#line`, `#47:4#capture`, `#61:48#received`, `#65:48#translated`, `#72:4#translate`, `#108:48#counter`, `#145:8#new`, `#156:8#call_as`, `#184:8#call`, `#193:4#exception`, `#198:4#after_channel`, `#204:4#after_surface_name`, `#613:4#lays_out_alone`, `#1005:4#centered_dialog`, `#1090:4#modal_request`, `#1123:4#dropdown`, `#1985:8#reveal`, `#2097:4#context_menu`, `#2418:4#handle`, `#2701:4#floating_activity_request`, `#2902:4#turn`
- `subsystems/android/display/window_session/window.rs` — `#7:19#extent`, `#18:29#from_start`, `#54:29#node`, `#66:19#yields`, `#75:19#undrawn`, `#79:19#is_popup`, `#87:19#is_floating_activity`, `#95:19#is_overlay`, `#99:19#is_subwindow_overlay`, `#105:19#is_inert_app`, `#111:19#dialog_parent_frame`, `#120:19#renew_surface`, `#149:19#show`, `#185:19#frame_extent`, `#236:29#new`, `#249:29#admit`, `#277:29#replace_activity`, `#309:29#change_language`, `#342:29#change_size`, `#365:29#immersive`, `#369:29#sized`, `#404:29#replacing_base`, `#412:29#owns_handle`, `#423:29#revoke_process`, `#440:29#opacity`, `#453:29#process`, `#460:29#focused`, `#467:19#window`

## Parecer independente de display_wire_parcels

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 34 IDs usa `auditoria_android_display_wire_parcels.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/scene_wire/drawing.rs` — `#448:15#buffer_data`
- `subsystems/android/display/input_dispatcher/focus.rs` — `#64:19#cancel_gesture`
- `subsystems/android/display/surface_flinger/endpoint.rs` — `#395:8#idle`
- `subsystems/android/display/surface_flinger/presentation/metrics.rs` — `#4:15#now`
- `subsystems/android/display/scene_wire/transaction.rs` — `#5:29#parcel`
- `subsystems/android/display/scene_wire/window.rs` — `#280:15#null_binder`, `#285:25#write_window`
- `subsystems/android/display/window_parcels/layout.rs` — `#16:15#boolean`, `#4:15#unsupported`, `#8:15#bad`, `#12:4#float`, `#25:4#string8`, `#43:4#char_sequence`, `#51:4#no_array`, `#60:19#read`, `#131:15#scaled`
- `subsystems/android/display/window_parcels/response.rs` — `#6:19#write`, `#22:8#write`, `#55:19#for_display`, `#81:19#write`, `#96:19#write`, `#113:19#write`, `#126:19#write`, `#154:15#post_draw_transaction`, `#200:19#read`, `#215:15#add_to_display_reply`, `#244:19#write`
- `subsystems/android/display/window_parcels/tests.rs` — `#13:4#line`, `#27:4#received`, `#57:4#layout_params`, `#64:4#word`, `#130:4#channel`, `#147:4#shift`, `#152:4#same`

## Parecer independente de display_wire_session

O parecer de Interfaces inclui a conferência dos ajustes de vínculo em `reconciliacao_android_display_0d878ce5.tsv`. As chamadas indiretas foram distinguidas dos consumidores imediatos. A conferência dos 53 IDs usa `auditoria_android_display_wire_session.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/display/scene_wire/app_layers.rs` — `#115:48#first_target`, `#130:4#callbacks`, `#152:4#state`, `#307:48#app_transaction`
- `subsystems/android/display/scene_wire/display.rs` — `#4:15#blob_with_size`, `#12:15#display_state`
- `subsystems/android/display/scene_wire/drawing.rs` — `#27:15#expect`, `#39:15#rect`, `#55:4#configure`, `#75:48#control`, `#127:48#synchronous`, `#214:4#drawing_fields`, `#235:4#log_damage_if_traced`, `#257:4#frame_rects`, `#276:4#transaction_end`, `#325:48#parse`, `#367:4#listeners`, `#420:19#frame`
- `subsystems/android/display/scene_wire/layer.rs` — `#4:25#drawing_target`, `#11:15#layer_header`, `#22:15#rate_preferences`, `#40:15#read_completion`, `#80:15#layer`
- `subsystems/android/display/scene_wire/transaction.rs` — `#19:15#focus_request`, `#49:15#fixed_schedule`, `#60:25#transaction`
- `subsystems/android/display/scene_wire/values.rs` — `#5:15#invalid`, `#14:15#unsupported`, `#23:15#empty`, `#32:15#blob`, `#37:15#float`, `#41:15#surface`, `#47:15#related`, `#62:15#no_binder`
- `subsystems/android/display/scene_wire/window.rs` — `#4:15#input_sink`, `#421:15#visual_flags`
- `subsystems/android/display/session.rs` — `#5:19#new`, `#29:19#collect_vsync_on_drop`, `#56:12#with_preview`, `#73:19#with_iosurface_hub`, `#83:12#revocation`, `#87:19#view`, `#98:19#active`, `#106:19#disconnection`, `#110:19#connect_vsync`, `#124:19#refresh_hz`, `#129:19#descriptor`, `#144:19#owns`, `#150:8#drop`, `#192:12#revoke`, `#205:19#disconnect_reader`, `#211:19#alive`, `#215:19#configuration`

## Parecer independente de suplementos_3144_3161

Interfaces confrontou as origens das criações e os destinos históricos de class e list com os arquivos anteriores à mudança. A conferência dos 18 IDs usa `auditoria_android_suplementos_3144_3161.tsv` e `requirements-30722d0e-graph/phases.json` na campanha 241-migration.IH2ZUnMu. O relatório aponta somente a pendência declarada nesses IDs. Não houve reexecução de pilotos.

- `subsystems/android/activity/authority/package_installer.rs` — `#372:8#app_metadata`, `#376:8#seal`, `#395:8#open_write`, `#425:4#write_descriptor`
- `subsystems/android/activity/authority/services/binding.rs` — `#70:29#bind_resolved`
- `subsystems/android/activity/authority/services/dispatch.rs` — `#234:8#service_class`, `#240:8#resolved_service`
- `subsystems/android/activity/authority/services/registry.rs` — `#72:19#service_record`
- `subsystems/android/display/surface_flinger/app_layers/cache.rs` — `#102:12#set`
- `subsystems/android/display/surface_flinger/presentation/input.rs` — `#64:4#touch_mode_flag`
- `subsystems/android/package/app_info/attributes.rs` — `#56:19#class_match`
- `subsystems/android/package/app_service.rs` — `#23:4#component_flags`
- `subsystems/android/package/diagnostics.rs` — `#34:19#read`
- `subsystems/android/package/launcher.rs` — `#447:4#embedding_certs`
- `subsystems/android/package/manifest.rs` — `#237:8#activity_references`
- `subsystems/android/package/resource_table.rs` — `#50:15#strings`
- `subsystems/android/activity/transaction/encode.rs` — `#27:19#class`
- `subsystems/android/package/parcel_info/resolution.rs` — `#49:8#list`

## Conferência do recibo 30722d0e

O novo inventário confirma node_handle em bridge/mod.rs#46:4. Os destinos binder/parcel/inbox.rs#5:8#destination_expired e #10:8#is_control e binder/parcel/codec.rs#56:25#read_offsets e #69:25#encode_offsets tinham somente a pendência de parecer no relatório 30722d0e. A confirmação de Interfaces para a fila e a revisão independente de Subsystems para os dois auxiliares de tabela, descritas acima, encerram essa pendência específica.

## Apresentação e devolução de quadros

As 77 decisões de presentation separam retirada, fechamento e cobertura, a escolha dos destinatários da entrada, a contabilização de crédito e a confirmação das ofertas. Em a1a50d36, release_hidden e release_queued chamam return_frame no mesmo ponto em que enviavam a devolução e notificavam commit e conclusão. Cada caminho retém a sua transição de estado, os registros e a retirada da cobrança. Gq5roI3O comprovou a matriz anterior e recusou a ausência das duas chamadas. rrPyQQOy passou RET1, POW1 e POW2. RET1 usa os dois métodos originais e substitutos para os formatos dos callbacks. Verifica sequência, combinações de presença, encerramento no primeiro erro, fila restante, guarda de recibo e devolução única da imagem anterior. GitNexus mostrou discard como consumidor de release_hidden, sem vínculos para release_queued. Os demais foram identificados na fonte, incluindo present_next:487.

Em 2986ac6a, HostService::watch e forget preservam o cookie do chamador e Bridge::pin e unpin convertem o identificador de referência. Domain::retain_and_watch conserva a precedência de erro ao desfazer a retenção e unwatch_and_release mantém o reconhecimento da morte antes de cancelar a observação. Health continua tratando o aviso tardio separadamente. O coordenador registrou wDodftwC, a falha de montagem rCIrCOQ0, a correção XzwMKBbc com onze controles e 8Tv3DXe7 com HREL2 reforçado para limite e caminhos reais da ponte. As associações de teste estrutural em installd e authority não demonstram execução dos métodos substituídos por dublês.

## Revisão das novas referências

O recibo 2986ac6a confirma a inclusão dos dois métodos de Domain e de return_frame. O deslocamento de acknowledge_acquired para 192:29 atualiza a identidade da criação. Em installd, APKDATA1 é um controle do insumo de layout. A lógica de identity e reopen tem IPT1 e prepare tem IR2. O dublê de Directory::create em ILD2 não cobre a criação de diretório do armazenamento. O exercício de boot_records vem de PRP5. O teste da política de energia que chega a power_request é power_command_accepts_only_init_shutdown_and_reboot_values.

## Painel, recibos, submissão e sincronização

O registro reúne 85 decisões sobre as fases do painel e da fila, o encaminhamento das transações, os pulsos de sincronização e a autoridade da janela. O recibo lógico de apresentação difere do aviso de leitura do buffer. read e message conservam os controles de serial e a leitura parcial. O relógio de fase e prazo de vsync usa u64. A versão assinada clock_ns restringiria o intervalo e por isso não foi aplicada. Os dois destruidores de subscriptions liberam respectivamente a reserva da conexão e o sentido de escrita da ponta de eventos. O chamador de entrada continua exigindo a dupla de foco e de autoridade do produtor. Os vínculos nativos deste recorte resultam da leitura e aguardam revisão independente.

## Controle de apresentação em b501a114

A origem de resize_packet passou a Control::packet em core/contracts/presentation.rs#14:19. A mesma trama de 13 bytes big endian cobre anúncio, redimensionamento e fechamento. Os emissores de presentation/control.rs:21 e presentation/coordinator.rs:102,463,489,515 conservam a ordem das verificações e escritas. O receptor Rust em presenter/window.rs::observe trata leitura parcial, tempo e estado. Event::packet conserva o protocolo remoto de entrada. A fachada de presentation.rs perdeu somente a importação antiga. O piloto PRCT1 começou em aCU52nKL, o coordenador informou Xid8cLMb, GdKmLxgW, cseWwVsZ e a validação nativa de 32 casos em woatjPmG. A consulta ao grafo mostrou resize como consumidor antigo de resize_packet. A chamada adicional de present_next foi confirmada pelo Context Mode.

## Foco, publicação de janelas e identidade de observadores

As 61 decisões finais de display distinguem Target::matches, que examina todo o alvo da concessão, da função livre que seleciona candidatos pelo token. A abertura de sessão e o registro de observadores têm condições diferentes para autorizar e liberar a observação. forget_last controla compartilhamento entre sessões e forget_observer controla listas por identidade de janela. A conexão de atividade prepara o processo e publica o serviço filho antes do consumo no compositor. As chamadas pela implementação de App em Recorder são vínculos de teste. Esta passagem esgota as origens de display em revisoes.tsv, mantendo os pareceres e o relatório como condições separadas.

## Componentes, provedores e autenticadores

Foram examinadas 37 origens em app_components, app_provider, app_service e authenticator. A resolução de autoridades requer um inventário completo. A escolha por filtro de Intent permanece separada da projeção de componentes em PackageInfo. O Context Mode confirmou provider_infos em complete e own_providers e as referências qualificadas de provider_class que não apareceram integralmente no GitNexus 2986ac6a. Vínculos com testes nativos refletem a inspeção da fonte. As decisões aguardam parecer independente e relatório incremental.

## Aplicação, filtros, visibilidade e configuração de recursos

As 46 origens deste recorte separam filtros de abertura de consultas de visibilidade. Os dois métodos add_data recebem atributos de origens com regras distintas. O de queries rejeita restrições conflitantes e o de filtros mantém conjuntos de correspondência. A leitura do manifesto usa visibility::read em 63:19 e não o auxiliar homônimo de teste. Em Settings a correção de 18 entradas distingue os métodos reais de geração dos dublês e os caminhos GET de LIST_config. O Context Mode e o GitNexus sustentam os vínculos indicados, sem execução nova.

## Atributos, instalação e inventário do APK

O confronto do grafo com as declarações separou os três métodos da interface Declares das implementações em Inventory e Outline. Um tipo mantém os arquivos nativos e o outro guarda a relação de ABIs. A mesma consulta pública admite as duas representações sem exigir conversão. A validação incremental de DEX mantém os limites de cabeçalho no leitor e usa o Adler32 de Shared. As 55 decisões são arquiteturais e não alteram o comportamento do runtime.

## Parecer de Interfaces sobre settings

A revisão confirma os 18 ajustes de consumidores e testes de geração e consulta de configurações. O caso STB2 chega a call e value_reply, enquanto o controle de LIST_config passa pela enumeração do prefixo. A conferência de 69 IDs cruzou auditoria_android_settings_*.tsv e reconciliacao_android_settings_*.tsv com requirements-e0e01712-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/settings/core_settings.rs` — `#102:43#int_setting`, `#111:8#float_setting`, `#115:43#velocity_tracker_strategy`, `#125:8#device_flag`, `#129:8#prefixed_flag`, `#171:19#binding_settings`, `#210:19#animator_duration_scale`, `#217:8#core_settings`, `#323:15#image_defaults`, `#56:4#text`, `#62:4#decimal`, `#70:4#integer`, `#85:8#resolve`
- `subsystems/android/settings/generation.rs` — `#28:8#map`, `#44:8#slot`, `#53:8#drop`, `#77:8#create`, `#95:19#track`, `#99:8#track_with`
- `subsystems/android/settings/request.rs` — `#15:4#malformed`, `#167:8#value_reply`, `#198:19#reply`, `#19:15#unanswered`, `#224:8#answer`, `#24:25#public_namespace`, `#275:8#oneway`, `#287:8#reply_flags`, `#38:4#config_request`, `#56:4#tracked_config_request_for`, `#5:8#of`, `#62:15#tracked_config_request`, `#66:15#tracked_textclassifier_request`, `#73:8#call`
- `subsystems/android/settings/retained.rs` — `#117:19#can_observe_global`, `#11:19#new`, `#125:19#identify`, `#131:19#keys`, `#140:19#enforce_readable`, `#26:19#keep_for_itself`, `#31:19#kept_reply`, `#5:19#len`, `#94:19#for_application`
- `subsystems/android/settings/table.rs` — `#110:19#read`, `#131:19#prefix`, `#142:43#get`, `#149:19#unmodelled`, `#156:19#set`, `#162:19#covers`, `#169:8#fresh`, `#191:19#fresh_global`, `#196:19#fresh_secure`, `#201:19#fresh_system`, `#33:19#global`, `#37:19#system`, `#41:19#secure`, `#45:8#parse`, `#64:19#get`, `#71:4#utf16`
- `subsystems/android/settings/tests.rs` — `#100:4#reply_entries`, `#10:4#field`, `#132:4#status`, `#15:4#hex`, `#23:15#exchanges`, `#488:15#captured_provider`, `#53:4#caller`, `#61:4#authority`, `#69:4#call`, `#81:4#request`, `#94:4#get`

## Parecer de Interfaces sobre properties

A leitura de propriedades foi conferida desde a inicialização da área até a publicação. A revisão separa a recusa anterior à interpretação do comando de energia e a validação real do comando, além de identificar boot_records em PRP5. A conferência de 89 IDs cruzou auditoria_android_properties_*.tsv e reconciliacao_android_properties_*.tsv com requirements-e0e01712-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/properties/area_add.rs` — `#108:19#add`, `#10:4#insert`, `#129:15#with_property`, `#64:4#put`, `#76:4#plan`
- `subsystems/android/properties/info.rs` — `#11:19#new`, `#21:8#string`, `#27:8#offset`, `#32:8#offsets`, `#40:8#apply`, `#50:8#matches`, `#73:8#child`, `#87:8#entry_string`, `#95:19#resolve`
- `subsystems/android/properties/mod.rs` — `#109:8#map`, `#124:8#snapshot`, `#134:8#serial`, `#142:8#drop`, `#161:4#validate_area`, `#170:8#open`, `#187:8#map_context`, `#205:19#open`, `#213:15#open_existing`, `#227:12#update`, `#233:8#notify_global`, `#241:8#update`, `#36:4#invalid`, `#43:4#word`, `#49:4#data`, `#60:4#find_sibling`, `#82:4#find_property`, `#88:4#find_record`
- `subsystems/android/properties/persistent.rs` — `#102:19#set`, `#111:8#save`, `#143:4#read_varint`, `#160:4#read_field`, `#171:4#decode`, `#187:4#write_field`, `#22:19#open`, `#66:19#boot_records`, `#85:19#complete_boot`
- `subsystems/android/properties/reader.rs` — `#101:4#read_value`, `#106:4#snapshot_value`, `#18:19#open`, `#30:19#context`, `#37:19#get_int`, `#42:19#checked_value`, `#55:19#get`, `#62:19#get_if`, `#74:15#parse_bool`, `#85:4#parse_int`
- `subsystems/android/properties/readiness.rs` — `#104:19#update`, `#111:4#number`, `#119:4#matches_text`, `#127:15#serve_readiness`, `#160:15#omit_text_classifier`, `#33:26#new`, `#43:19#with_session`, `#77:19#artd_control_context`, `#81:19#set`, `#94:19#request_power`
- `subsystems/android/properties/service.rs` — `#104:19#without_text_classifier`, `#115:19#disable_media_metrics`, `#124:8#boot_value`, `#141:19#load_persistent`, `#177:19#artd_control_context`, `#183:19#set`, `#247:19#request_power`, `#276:8#publish`, `#305:15#open`, `#317:4#legal_name`, `#332:4#power_request`, `#341:4#valid_type`, `#364:4#integer`, `#374:15#integer_parts`, `#391:4#double`, `#422:4#read`, `#454:4#number`, `#45:15#read_info`, `#460:4#text`, `#478:4#serve`, `#48:19#open`, `#514:15#serve_participant`, `#549:19#new`, `#556:19#connect`, `#569:19#set`, `#66:19#system_user_home`, `#84:19#direct_product`, `#93:19#without_camera_provider`

## Manifesto, XML binário e tabela de recursos

O parser e a projeção de AppInfo usavam a mesma regra para nomes relativos, simples e completos. A consulta com Core, Interfaces e Shared confirmou o dono em manifest::qualify. class_name continua filtrando ausência e texto vazio. class_match compara sem produzir o nome e mantém a distinção entre ausência e divergência. R241-QUAL1 verificou nomes emprestados e próprios, Unicode, pontos e conservação do endereço de uma String completa. O controle inicial EDVm1PO5 detectou a falta de delegação. A primeira integração skY9tqvL revelou a falta de class_match no extrator de PackageCalls. Com o método real incluído, RwTCJYgL aprovou QUAL1, IDP2, PCX3 e CPJ1–6, nove pilotos isolados. A verificação integrada continua separada.

## Parecer de Interfaces sobre display_surface_flinger

O vínculo de serve foi confirmado em reconciliacao_android_display_endpoint_0d878ce5.tsv. A atribuição de rows e bytes inclui os caminhos de AppLayers::picture. Os controles do mixer preservam os momentos de suspensão e retorno. A conferência de 83 IDs cruzou auditoria_android_display_surface_flinger_*.tsv e reconciliacao_android_display_surface_flinger_*.tsv com requirements-e0e01712-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/display/surface_flinger/app_layers/cache.rs` — `#111:29#enqueue`, `#161:29#evict`, `#169:29#remove`, `#178:29#latch`, `#18:29#declared_opacity`, `#225:29#offer`, `#22:29#window_opacity`, `#231:29#read`, `#241:29#displayed`, `#251:29#finish`, `#30:29#dirty`, `#34:29#touch`, `#38:29#waiting`, `#46:29#check`, `#5:29#cached`, `#86:19#layer`, `#99:29#change`
- `subsystems/android/display/surface_flinger/app_layers/mixer/composition.rs` — `#18:8#opening_result`, `#26:29#mix`, `#5:29#new`, `#72:19#suspend`, `#78:29#mixed_in_memory`, `#82:29#rest_at`, `#88:29#rest`
- `subsystems/android/display/surface_flinger/app_layers/mixer/gpu.rs` — `#13:19#new`, `#22:8#texture`, `#34:19#mix`, `#5:25#on_gpu`
- `subsystems/android/display/surface_flinger/app_layers/mixer/tests.rs` — `#11:4#id`, `#14:4#drawn`, `#23:4#image`, `#38:4#show`, `#68:4#read`, `#80:4#noise`, `#90:4#hub`
- `subsystems/android/display/surface_flinger/app_layers/picture.rs` — `#129:29#mix_with`, `#142:29#rest_at`, `#148:29#rest`, `#159:29#next_is_picture`, `#182:29#whole`, `#201:29#compose`, `#218:8#render`, `#383:8#refresh`, `#416:19#latched`, `#421:19#upcoming`, `#430:19#item`, `#78:8#items`, `#7:29#picture`
- `subsystems/android/display/surface_flinger/app_layers/pixels.rs` — `#102:15#blend`, `#129:15#cover`, `#147:4#sample`, `#190:15#paint`, `#19:29#readable`, `#266:15#place`, `#26:19#rows`, `#36:19#widened`, `#5:29#new`, `#67:19#bytes`, `#73:19#covers`, `#79:15#alone`
- `subsystems/android/display/surface_flinger/app_layers/remote.rs` — `#13:15#scene`
- `subsystems/android/display/surface_flinger/dispatch.rs` — `#416:19#remove`, `#433:19#update_tunnel_listener`, `#5:19#event_call`, `#73:19#dispatch`
- `subsystems/android/display/surface_flinger/endpoint.rs` — `#111:8#drop`, `#124:19#read`, `#142:8#drawing`, `#153:8#answer`, `#267:8#reply_flags`, `#280:8#released`, `#305:8#died`, `#333:8#active`, `#337:8#retry_pending`, `#343:8#event_source`, `#4:15#serve`, `#73:19#watch_once`, `#85:19#authorizes_focus`, `#99:19#current`
- `subsystems/android/display/surface_flinger/picture.rs` — `#40:4#video`, `#49:19#left`, `#62:19#due`, `#68:19#next`

## Distribuição Open GApps e inventário

As 46 decisões distinguem abertura, leitura por componente, classificação, inventário, apresentação e controle sintético. A seleção da saída e o destino da escrita ficam em interfaces/cli/gapps. O domínio fornece Inventory::to_json e to_text como API pública. A presença da marca no ZIP distingue candidatos e não autentica o APK. O piloto R241-CX3 usa dublês dos dois formatos. As referências de teste nesta seção indicam os vínculos nativos encontrados na fonte e não representam novas execuções.

## Ícones, atividades, identidade projetada e inspeção de APK

A leitura de classes referidas por alias e a interpretação dos atributos suportados permanecem distintas da escolha de uma atividade. A verificação de identidade do pacote real antecede a projeção opcional de assinatura. A enumeração de imagens nativas parte dos bytes originais ou de DigestCheckedApk, cujo check vincula o digest à fatia recebida. As decisões identificam vínculos de código e casos nativos sem atribuir uma execução desta rodada.

## Autoridade de pacotes e estado dos componentes

A identificação dos vizinhos em others::named alimenta a consulta de sujeitos desconhecidos. projection::named interpreta uma transação já admitida. A diferença de consumidor, entrada e erro impede fundir os dois. A projeção de assinatura opcional segue a consulta de visibilidade e não substitui real_signing em decisões de identidade. As provas PCX1 e PCX3 usam os corpos locais de propriedades e de estado. Os controles de visibilidade e Binder continuam nos testes da autoridade.

## Prefixo de ServiceManager e integração de qualificação

Em e8fcf23f, service_request escreve somente SERVICE_MANAGER_DESCRIPTOR e o nome. O piloto R241-SMP1 executa remote_registration com nome vazio, ASCII, acento e caractere suplementar, lê os campos, verifica a posição do handle e a ausência de cauda. Também confere a ligação dos cinco locais nos três arquivos. A inspeção das demais quatro chamadas não equivale a executá-las por esse piloto. A autoridade sobre cookies, transporte e resposta continua com os chamadores. No mesmo commit, a integração de SMP e QUAL passou nos 32 casos de XOglhL1o conforme o recibo do coordenador.

## Representação de pacotes em Binder e declarações de permissão

Os emissores de ComponentInfo e de provedores mantêm deslocamentos de ApplicationInfo dentro da parcela, inclusive para listas. O código de variante usado por ActivityInfo e ServiceInfo pertence a cada chamador. write_filter permanece como destino da fusão histórica de list e recebe sua decisão original separadamente. Em Out::s16 identificamos sete usos de UTF16 opcional em quatro tipos. A rotina repete a seleção entre Writer::string e i32(-1) de Writer::nullable_string. Shared e Interfaces confirmaram o mesmo contrato. A validação posterior deve cobrir None, vazio, caracteres suplementares, saída após prefixo e alinhamento, conservando o adaptador Out. A delegação ficou adiada durante a entrega da imagem. Nenhuma alteração de produção nesse recorte.

## Registros de instalação, restrições e provedor de configurações

A instalação nova e a atualização dependem de tempos diferentes. InstallTimes::stamp conserva a data de atualização dos pacotes da imagem quando há instalação prévia. A implementação para capturas sob cfg(test) recebe dois instantes independentes. O componente que escreve a lista e a publicação de dados usam a mesma escolha de contexto SELinux. R247-REC1 e REC2 são controles de integridade estrutural dos métodos selecionados. O vínculo com um controle de integridade não demonstra execução do método.

## Assinatura, cache e configuração do sistema

A descrição do assinante em settings/signing mantém o consumo exato dos campos e a distinção entre entrada admitida, imagem da plataforma e resultado autenticado. Os controles REC3, REC4 e FRT3 são estruturais. O modo de teste de cache_dir recusa o acesso ao cache de produção. Na resolução de bibliotecas, resolve_absent_optional_libraries não teve consumidor produtivo confirmado na busca atual. FRT3 conserva o recorte de origem e FRT4 e CATX1 chamam explicitamente o método. A revisão de visibilidade requer prova separada antes de restringir sua guarda.

## Parecer de Interfaces sobre composição e ícones

Conferimos complete e provider_classes na lista instalada e na construção de componentes. activity_info é chamada por uma closure de teste e também por complete. A conferência de 57 IDs cruzou auditoria_android_package_componentes.tsv, auditoria_android_package_icones_launcher.tsv e reconciliacao_android_pkg1_e0e01712.tsv com requirements-7e151757-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/app_components.rs` — `#112:4#parse_feature`, `#149:4#parse_feature_group`, `#166:52#requests_signing`, `#172:15#complete`, `#41:4#classes`, `#56:4#some`, `#60:4#check_attrs`, `#79:4#parse_configuration`
- `subsystems/android/package/app_provider.rs` — `#103:15#process_providers`, `#146:15#offered_provider_with_libraries`, `#164:4#shares`, `#168:4#declarations`, `#176:4#declared_name`, `#184:4#project`, `#26:15#provider_info`, `#308:4#pattern`, `#328:4#path_permission`, `#50:19#provider_infos`, `#68:15#provider_classes`, `#78:15#provider_class`, `#95:15#binding_providers`
- `subsystems/android/package/app_service.rs` — `#116:15,130:15#service_info`, `#15:4,33:4#declared`, `#191:15,206:15#foreign_with_libraries`, `#217:15,232:15#offered_with_libraries`, `#237:15,252:15#offered_activity`, `#259:4,274:4#accepting`, `#292:25,307:25#matching_services`, `#301:25,316:25#matching_receivers`, `#311:15,326:15#accepting_services`, `#321:15,336:15#accepting_receivers`, `#334:15,349:15#described_services`, `#37:15,55:15#matches`, `#45:15,63:15#receiver_info`
- `subsystems/android/package/authenticator.rs` — `#106:4#text`, `#53:15#declared`, `#77:4#parse`
- `subsystems/android/package/icon/metadata.rs` — `#141:15#check_png`, `#153:4#reference`, `#17:15#launcher_metadata`, `#31:25#launcher_fields`
- `subsystems/android/package/icon/mod.rs` — `#37:4#resolve`
- `subsystems/android/package/icon/vector.rs` — `#118:15#base64`, `#136:4#paint`, `#168:15#gradient`, `#19:4#number`, `#244:4#paths`, `#33:15#path_data`, `#42:4#viewport`, `#57:15#vector`, `#85:4#draw`, `#8:4#color`
- `subsystems/android/package/launcher.rs` — `#126:4#check_alias`, `#155:15#launcher_info`, `#165:15#activity_info`, `#180:4#project`, `#461:4,483:4#alias_info`

## Parecer de Interfaces sobre manifesto

Além da qualificação compartilhada, conferimos o acesso indireto a recursos em authenticator e theme. A conferência de 53 IDs cruzou auditoria_android_package_manifesto.tsv e reconciliacao_android_pkg1_e0e01712.tsv com requirements-7e151757-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/axml.rs` — `#134:15#chunk_header`, `#157:4#spend`, `#166:4#element`, `#252:19#parse`, `#276:19#get`, `#298:4#utf8_length`, `#307:4#utf8_string`, `#315:4#utf16_string`, `#71:15#parse`, `#76:15#drawable`, `#80:4#parse_xml`
- `subsystems/android/package/contents.rs` — `#34:10#digest`, `#43:4#name`, `#47:4#verdict`, `#52:15#examined`, `#56:4#kept`, `#62:15#remember`, `#71:4#keep`
- `subsystems/android/package/manifest.rs` — `#276:4,278:4#values`, `#284:8,286:8#last_of`, `#294:8,296:8#component_references`, `#324:8,326:8#own_themes`, `#344:19,351:19#is_see_through`, `#348:19,355:19#needs_resources`, `#352:19,361:19#has_component_references`, `#359:19,368:19#has_provider_references`, `#373:19,382:19#resolve_components`, `#472:15,484:15#unknown_feature_flag`, `#478:4,490:4#plain`, `#488:15,500:15#find`, `#500:19,512:19#needs_splits`, `#507:19,519:19#isolates_splits`, `#515:19,527:19#split_types`, `#526:19,538:19#revision`, `#533:19,545:19#has_components`, `#539:19,551:19#declared_permission_names`, `#548:4,560:4#string`, `#556:4,568:4#process`, `#560:4,572:4#int`, `#567:4,579:4#sdk`, `#576:4,588:4#qualify`, `#587:15,599:15#is_package_name`
- `subsystems/android/package/manifest/parser.rs` — `#11:25#parse_platform`, `#23:25#with_provider`, `#34:4#alias_pair`, `#3:25#parse`, `#48:4#parse_as`
- `subsystems/android/package/resource_table.rs` — `#149:15,173:15#entry_value`, `#15:15#lookup`, `#29:15#complex_entries`, `#50:4,74:4#types`, `#7:4#chunk`, `#98:4,122:4#entry`

## Parecer de Interfaces sobre distribuição e autoridade

As chamadas ao inventário estão separadas da leitura independente de um componente. matching_activity da autoridade recebe a chamada do homônimo de handoff. A conferência de 93 IDs cruzou auditoria_android_package_gapps.tsv, auditoria_android_package_autoridade.tsv e reconciliacao_android_pkg1_e0e01712.tsv com requirements-7e151757-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/authority/components.rs` — `#100:19#own_service`, `#126:19#declared_provider`, `#139:19#providers_in`, `#150:19#declares_process`, `#160:19#own_receivers`, `#184:19#own_services`, `#303:19#own_provider`, `#362:19#own_providers`, `#38:19#own_activity`, `#404:19#own_activities`, `#48:19#see_through`, `#61:19#matching_activity`
- `subsystems/android/package/authority/mod.rs` — `#241:4#malformed`, `#245:4#unanswered`, `#249:4#finish`, `#261:8#answer`, `#290:8#oneway`, `#297:8#reply_flags`
- `subsystems/android/package/authority/others.rs` — `#110:19#identity`, `#220:4#real_signing`, `#53:4#named`
- `subsystems/android/package/authority/others/admission.rs` — `#23:19#admit`, `#35:29#everyone`, `#39:29#other`, `#46:29#seen`, `#53:19#named_app`, `#5:19#unknown`, `#64:19#app_of`
- `subsystems/android/package/authority/others/listing.rs` — `#8:29#installed_list`
- `subsystems/android/package/authority/projection.rs` — `#103:19#bound`, `#110:19#own`, `#118:19#absent`, `#133:19#named`, `#218:19#info`, `#34:19#reported_signing`, `#47:19#application_info`, `#62:19#package_info`, `#6:15#themed`, `#83:19#direct_activity`
- `subsystems/android/package/authority/properties.rs` — `#131:19#query_property`, `#26:4#declared`, `#62:15#check`, `#66:4#write`, `#84:4#required`, `#91:19#property`
- `subsystems/android/package/authority/state.rs` — `#64:19#dispatch`, `#8:8#component_setting`
- `subsystems/android/package/gapps/archive.rs` — `#147:19#unchanged`, `#159:4#unproven`, `#23:8#of`, `#34:12#open`, `#72:12#properties`, `#76:12#components`, `#82:12#outside`, `#89:19#walk`
- `subsystems/android/package/gapps/inventory.rs` — `#135:12#place`, `#154:8#push`, `#169:8#finish`, `#188:12#opened`, `#192:12#count`, `#201:12#alternatives`, `#213:15#merge`, `#42:8#of`, `#56:12#group`, `#68:12#reason`, `#98:19#read`
- `subsystems/android/package/gapps/mod.rs` — `#48:8#new`, `#55:8#within`, `#62:8#fmt`, `#70:8#from`
- `subsystems/android/package/gapps/open_gapps.rs` — `#26:15#recognize`, `#36:4#parse`, `#73:15#components`
- `subsystems/android/package/gapps/render.rs` — `#128:12#to_text`, `#15:12#id`, `#24:12#title`, `#35:12#id`, `#48:4#properties`, `#59:4#component`, `#69:4#amount`, `#80:12#to_json`
- `subsystems/android/package/gapps/snapshot.rs` — `#12:12#inspect`, `#26:12#copy`, `#56:12#inventory`, `#86:8#sha256`
- `subsystems/android/package/gapps/tests.rs` — `#15:8#new`, `#24:8#open`, `#30:8#drop`, `#35:4#component`, `#44:4#package`, `#53:4#apk`, `#65:4#failure`, `#74:4#failure_of`

## Parecer de Interfaces sobre janelas

A reconciliação de scene acrescentou os usos em dispatch e submission. Os usos de publicação identificam explicitamente os testes. A conferência de 102 IDs cruzou auditoria_android_display_window_focus.tsv, auditoria_android_display_window_ids.tsv, auditoria_android_display_vsync_authority.tsv e reconciliacao_android_win1_e0e01712.tsv com requirements-7e151757-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/display/vsync/cadence.rs` — `#10:19#deadline`, `#16:35#period`, `#20:29#hz`, `#28:25#max_acquired_buffers`, `#35:15#acquired_limit`, `#39:15#monotonic_ns`, `#46:15#event`, `#5:19#phase`, `#61:25#latest`
- `subsystems/android/display/vsync/subscriptions.rs` — `#115:4#serve`, `#12:8#drop`, `#18:29#new`, `#45:29#steal`, `#49:29#request`, `#57:25#connect`, `#6:8#drop`
- `subsystems/android/display/window_authority.rs` — `#101:19#scene`, `#105:19#create`, `#125:19#released_reference`, `#133:19#retire_producer`, `#138:19#release`, `#145:19#cancel_focus`, `#149:19#revoke`, `#157:19#deliver_focus`, `#168:19#presentation_target`, `#190:19#permits_input`, `#198:19#apply`, `#299:19#open_app_window`, `#365:19#show_app_window`, `#398:19#show_base`, `#417:19#hide_base`, `#436:19#focus_app_window`, `#43:19#new`, `#449:19#close_app_window`, `#50:19#headless`, `#54:19#connect`, `#63:19#owns`, `#67:19#disconnect`, `#72:19#latch`, `#83:19#configure_blast`, `#87:19#latch_managed_popup`
- `subsystems/android/display/window_focus.rs` — `#107:19#mark_coalesced_historical_retirement`, `#153:19#stage`, `#218:19#local`, `#24:8#matches`, `#269:19#release`, `#287:8#withdraw`, `#293:19#reconcile`, `#311:19#deliver`, `#328:8#take_acknowledged`, `#338:8#submitted`, `#343:19#permits`, `#37:8#current`, `#97:4#matches`
- `subsystems/android/display/window_manager/dispatch.rs` — `#177:29#answer`, `#211:8#control`, `#242:29#released`, `#254:8#forget_last`, `#262:29#revoke`, `#272:29#died`, `#298:29#reply_flags`, `#5:8#dispatch`
- `subsystems/android/display/window_manager/mod.rs` — `#103:4#malformed`, `#107:4#unanswered`, `#111:4#finish`
- `subsystems/android/display/window_manager/publication.rs` — `#100:29#shown_connections`, `#106:29#target_connection`, `#113:29#opacity`, `#122:29#has_session`, `#129:29#owns`, `#133:19#session`, `#137:19#open_session`, `#186:29#replacing_base`, `#190:29#waits`, `#194:29#covered_dialog`, `#199:29#immersive`, `#203:29#unannounced`, `#208:29#announce`, `#222:29#sized`, `#249:29#reveal_waiting`, `#24:19#prepare`, `#42:29#new`, `#56:29#offer`, `#6:15#publish`, `#91:29#admit`
- `subsystems/android/display/window_manager/tests.rs` — `#117:4#call`, `#129:4#exception`, `#23:8#watch`, `#31:8#forget`, `#36:8#send`, `#50:4#manager`, `#64:4#objects`, `#71:4#conversation`, `#97:4#received`
- `subsystems/android/display/window_manager/window_id.rs` — `#126:19#report_focus`, `#154:19#release_window_id`, `#162:19#sweep_window_ids`, `#187:8#forget_observer`, `#26:15#answers`, `#34:19#window_id`, `#39:19#name_window`, `#80:19#answer_window_id`

## Parecer de Interfaces sobre controle de apresentação

Queue::may_draw ficou separado do homônimo de SurfaceFlinger. A conferência de 40 IDs cruzou auditoria_android_display_control.tsv e reconciliacao_android_pc_e0e01712.tsv com requirements-7e151757-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/display/surface_flinger/presentation/control.rs` — `#100:29#release_hidden`, `#142:19#release_queued`, `#165:29#awaiting_receipt`, `#171:19#admit_extent`, `#182:29#authorize`, `#193:19#may_draw`, `#198:19#can_resize`, `#19:15#resize_packet`, `#207:29#settled_size`, `#211:29#can_switch`, `#223:29#retire`, `#235:19#rests`, `#239:29#presented_base`, `#244:19#holds_offer`, `#254:19#accepts_covered`, `#258:19#offers_image`, `#264:19#discard`, `#307:19#accepts_close`, `#314:19#accepts_unseen`, `#31:15#covered`, `#322:19#ready_to_finish`, `#326:29#input_deadline`, `#330:29#new`, `#36:15#unseen`, `#381:29#check`, `#40:15#admission`, `#412:29#owns_cache`, `#418:29#evict`, `#424:29#cached`, `#5:15#resize`, `#65:15#next_serial`, `#74:29#withdraw`, `#81:29#restore`, `#85:29#withdrawn`, `#93:29#draws_while`
- `subsystems/android/display/surface_flinger/presentation/coordinator.rs` — `#13:8#release_retired_dialog`, `#28:29#present_visible`, `#41:8#settle_app_layers`, `#71:8#present_next`, `#7:15#base_format`

## Parecer de Interfaces sobre eventos, recibos e submissão

A revisão de eventos confirmou forget_end. A de métricas confirmou app_layers::latch. A conferência de 82 IDs cruzou auditoria_android_display_receipts_submission.tsv, auditoria_android_display_events_panel.tsv e reconciliacao_android_p2_e0e01712.tsv com requirements-7e151757-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/display/surface_flinger/presentation/control.rs` — `#417:4#return_frame`
- `subsystems/android/display/surface_flinger/presentation/events.rs` — `#128:15#gesture`, `#168:19#forget_end`, `#42:15#keyboard`, `#7:15#wheel`
- `subsystems/android/display/surface_flinger/presentation/input.rs` — `#13:19#transition`, `#33:19#repeat`, `#42:19#is_local`, `#65:19,77:19#control`, `#73:19,85:19#packet`, `#82:19,94:19#local`
- `subsystems/android/display/surface_flinger/presentation/metrics.rs` — `#102:25#readable`, `#111:15#answer`, `#122:15#show_whole`, `#12:25#timing`, `#156:15#show`, `#165:4#offer_iosurface`, `#187:15#shape`, `#25:25#timing`, `#30:25#stats`, `#85:4#offer`
- `subsystems/android/display/surface_flinger/presentation/pacing.rs` — `#15:19#shown_alone`, `#164:19#unreturned`, `#171:19#frames_ahead`, `#178:8#takes_more`, `#193:19#takes_layers`, `#198:19#takes_next`, `#21:19#sent_ahead`, `#28:19#slow`, `#34:29#enable_backpressure`, `#51:8#supersede`, `#87:29#enqueue_charged`
- `subsystems/android/display/surface_flinger/presentation/panel/mod.rs` — `#21:4#write_panel`
- `subsystems/android/display/surface_flinger/presentation/panel/overlays.rs` — `#100:29#update`, `#228:29#modal_base`, `#7:29#update_overlays`
- `subsystems/android/display/surface_flinger/presentation/panel/visibility.rs` — `#100:29#busy`, `#105:29#absent`, `#115:29#abandon`, `#125:19#take_receipt`, `#142:29#confirm`, `#19:12#dialog`, `#36:69#holds_dialog`, `#52:69#idle_for_switch`, `#56:69#uses_base`, `#5:12#pose`, `#63:29#modal`, `#69:29#anchor`, `#82:29#accepts_input`, `#92:29#accepts_managed_pose`, `#96:29#displayed_modal`
- `subsystems/android/display/surface_flinger/presentation/receipts.rs` — `#11:8#release_read`, `#121:8#advance`, `#131:19#sent`, `#149:19#drain_receipt`, `#171:19#receipt`, `#182:8#message`, `#223:25#release`, `#227:25#release_id`, `#238:15#drain_offer`, `#28:19#mark_read`, `#296:15#discard_producer`, `#4:15#read`, `#66:19#confirm_frame`
- `subsystems/android/display/surface_flinger/query.rs` — `#104:15#surface_client_call`, `#114:15#read_boost`, `#122:15#scene_exception`, `#132:15#read_creation`, `#163:15#encode_update`, `#22:15#unlatched_stats`, `#4:15#display_query`, `#62:15#write_display_query`
- `subsystems/android/display/surface_flinger/submission.rs` — `#161:19#accept_frame`, `#16:19#retire`, `#244:19#names_app_layer`, `#254:19#app_transaction`, `#408:19#apply_transaction`, `#43:19#cached_layers`, `#6:19#withdraw_offer`, `#76:19#submit`, `#88:8#may_draw`, `#99:8#submit_window`

## Activity, vínculo, configuração e transações

A referência de BindApplication é lida sob teste e não substitui a emissão de produção. A validação de geometria mostrou a mesma ordem esquerda, topo, direita e base em configuration::Rect::write e transaction/encode::write_rect. Token::Null repete a emissão de Writer::null_binder sem deslocamento de objeto. Shared e Interfaces concordaram com a possibilidade de delegação depois da entrega. R249-AOW4 ainda exige write_rect e preserva a captura e o leitor de referência por digest. R249-AEX4 inclui uma representação parcial de Rect que precisaria da escrita real. Não houve mudança em produção ou nesses controles.

## Autoridade de Activity, entrada de processo e provedores

A ponte de escrita mantém o limite do instalador, o estado de fechamento e o encerramento do transporte no descarte. Os dois known de WebView e de ContentProvider têm consumidores distintos. A fachada publica o primeiro sob o nome web_call, enquanto o método web_call recebe a transação. As implementações padrão de App recusam recursos indisponíveis. O destino efetivo depende do tipo da sessão e a referência a uma chamada por trait não prova que o corpo padrão foi executado.

## Autoridade de Activity, pedidos e transições

O levantamento dos quatro auxiliares de recusa e encerramento cruzou as importações de requests no módulo pai com os usos de map_err e as chamadas locais. O encerramento da sessão por ActivityAuthority::finish é distinto da validação da cauda de uma mensagem. A faixa de nós de remetente já emitidos também não demonstra que o remetente segue ativo. Em tamanhos, o filtro dos recursos e a projeção da configuração do processo têm consumidores próprios.

## Activity — sessão, captura de referência e transporte

Em session.rs a sessão síncrona requer o processo próprio ou companheiro. A notificação sem resposta exige o PID apagado, UID e contexto visual. Preservar a distinção evita estender a autorização entre as rotas. Em transport.rs o despacho genérico de Service em binder/host_service/contract.rs chama diretamente os métodos, inclusive run:174. O dreno tenta as liberações de cada cookie e recusa sucesso sem o estado Destroyed. Os auxiliares de tests.rs pertencem à captura independente. Conferência pelo Context Mode e GitNexus 7e151757, com leitura dos callbacks e de referências de teste. R249-AOW16 é evidência estrutural. A revisão também separou o preparo de VisualHost do método de HostedWindows em opening.rs e confirmou os vínculos do Core em processes/direct.rs.

## Parecer de Interfaces sobre installd

Foram reconciliadas as chamadas em grants, os contratos de serviço e as distinções entre implementação real e dublê em installed_inodes e Directory::create. O rótulo APK_DATA identifica um insumo do layout. Os testes que montam os corpos completos têm referências próprias. A conferência de 106 IDs cruzou auditoria_android_installd_layout_storage.tsv, auditoria_android_installd_app_data.tsv, auditoria_android_installd_protocol.tsv e reconciliacao_android_installd_0d878ce5.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/installd/app_data/creation.rs` — `#102:8#create_locked`, `#177:8#create_data_directory`, `#213:19#prepare`, `#21:8#remove_stage_locked`, `#233:8#create_directory`, `#257:8#repair_cache`, `#274:8#force_cache_group`, `#285:8#relabel_tree`, `#292:8#relabel`, `#304:8#prepare_profiles`, `#330:8#destroy`, `#341:19#delete`, `#64:29#installed_inodes`, `#6:29#remove_stage`, `#92:29#create_app_data`
- `subsystems/android/installd/app_data/migration.rs` — `#104:29#fixup_app_data`, `#114:8#fixup_user`, `#134:8#fixup_group`, `#27:19#migrate`, `#60:29#cleanup_invalid_package_dirs`, `#8:29#migrate_app_data`
- `subsystems/android/installd/app_data/mod.rs` — `#83:8#require`
- `subsystems/android/installd/app_data/paths.rs` — `#102:15#open_optional`, `#112:15#subdirectories`, `#21:15#check_package`, `#30:25#check_user`, `#41:15#check_volume`, `#54:15#uid`, `#59:15#cache_gid`, `#67:15#shared_gid`, `#6:25#valid_package`, `#75:15#home_mode`, `#83:15#ce_path`, `#90:15#de_path`, `#95:15#sandbox_paths`
- `subsystems/android/installd/contexts.rs` — `#15:15#verify_contexts`, `#27:15#prepare_empty`, `#6:15#session_contexts`
- `subsystems/android/installd/endpoint.rs` — `#11:8#event_source`, `#133:8#observe`, `#49:8#serve`, `#66:8#serve_with_receipt`, `#6:8#answer`
- `subsystems/android/installd/initial.rs` — `#11:4#configure`, `#127:15#request_data`, `#137:4#create_all`, `#178:8#serve_initial_data`, `#17:4#receive`, `#26:4#send`, `#34:4#header`, `#46:4#encode`, `#63:4#decode`, `#96:4#response`
- `subsystems/android/installd/layout.rs` — `#108:15#reopen`, `#128:15#prepare`, `#72:15#prepared_ce`, `#80:15#reopened_ce`, `#84:4#internal_ce`, `#89:4#identity`
- `subsystems/android/installd/mod.rs` — `#220:4#receipt`, `#232:4#create`, `#53:8#valid_identity`, `#57:19#new`
- `subsystems/android/installd/protocol.rs` — `#14:19#argument`, `#18:19#service`, `#217:15#create_args`, `#230:4#write_created`, `#26:19#io`, `#43:8#write`, `#51:15#transaction`, `#56:15#answer`, `#6:8#exception`, `#92:4#dispatch`
- `subsystems/android/installd/seapp.rs` — `#101:8#parse`, `#107:12#once`, `#177:8#parse`, `#207:19#parse`, `#240:19#data_label`, `#27:4#invalid`, `#41:8#label`, `#80:4#rank`, `#88:4#matches`
- `subsystems/android/installd/storage.rs` — `#102:19#hand_over`, `#107:19#single_file`, `#117:19#remove_stage`, `#122:19#verify_same`, `#141:19#entries`, `#152:19#remove`, `#15:19#root`, `#161:4#remove_tree`, `#197:8#finish_removal`, `#207:8#check_retired`, `#24:19#private`, `#33:19#require_empty`, `#40:19#open`, `#44:19#walk`, `#56:19#create`, `#71:19#identity`, `#75:19#set_identity`, `#76:19#verify_identity`, `#79:19#inode`, `#84:19#noted_inode`, `#89:19#note_inode`, `#90:19#named_inode`, `#93:19#has_mark`, `#97:19#mark`

## Parecer de Interfaces sobre inspeção e assinatura

A inspeção de CLI segue a rota de bytes e inspect. O callback de manifesto é passado a with_verified_apk. Diferenciam-se a leitura do bloco ZIP e a integridade do código da autenticação. A conferência de 39 IDs cruzou auditoria_android_package_inspection_signature.tsv e reconciliacao_android_package_0d878ce5.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/app_info.rs` — `#27:10#attr`
- `subsystems/android/package/authenticator.rs` — `#18:10#attr`
- `subsystems/android/package/authority/components.rs` — `#15:19#own_searchability`
- `subsystems/android/package/authority/mod.rs` — `#223:4#own_user_only`
- `subsystems/android/package/authority/projection.rs` — `#12:4#placed`
- `subsystems/android/package/icon/mod.rs` — `#73:4#attr`
- `subsystems/android/package/inspection/file.rs` — `#115:15#unverified_manifest_for_providers`, `#127:4#resolve_manifest_components`, `#142:15#unverified_manifest`, `#151:15#provided_libraries_from_file`, `#169:15#platform_manifest_from_file`, `#16:8#inspect_file`, `#176:15#platform_manifest`, `#181:25#manifest_xml`, `#21:8#read_file`, `#27:15#read_stream`, `#34:15#read_apk_prefix`, `#40:15#check_apk_size`, `#40:4#peek_manifest`, `#53:15#unverified_manifest_light`, `#58:4#with_peeked_entry`
- `subsystems/android/package/inspection/mod.rs` — `#32:8#read`
- `subsystems/android/package/inspection/native.rs` — `#63:15#built_for_4k`
- `subsystems/android/package/microg/preference.rs` — `#3:8#settings_path`
- `subsystems/android/package/settings/signing/authentication.rs` — `#84:15#verified_signing_info_from_file`
- `subsystems/android/package/signature/verifier.rs` — `#114:8#diagnose_file`, `#131:8#verify_bytes`, `#138:15#verify_bytes_with_digest`, `#150:15#verify_file_with_digest`, `#16:8#fmt`, `#181:15#verify_for_storage`, `#189:15#verify_for_storage_with_digest`, `#197:15#verify_snapshot_cached`, `#260:25#hex_digest`, `#267:15#parse_verified`, `#27:8#from`, `#37:8#drop`, `#42:4#verifier`, `#7:19#who`

## Parecer de Interfaces sobre AppInfo e Parcel

O método class_match já tinha parecer registrado e foi excluído desta contagem. A validação distinguiu as chamadas de invalid do termo unsupported em mensagens de erro e de referências em comentários. A conferência de 90 IDs cruzou auditoria_android_package_{app_info,parcel_application,parcel_resolution}.tsv e reconciliacao_android_{pkgattr,parcel0,parcel25,pkgattr_final}_ae677be0.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/app_info.rs` — `#183:19#package_list_row`, `#234:19#supports_native_display`, `#246:19#is_test_only`, `#250:19#is_system_or_platform_signed`, `#257:19#needs_legacy_build_serial`, `#294:4,300:4#unsupported`, `#297:4,303:4#invalid`, `#360:4,366:4#set`, `#381:8,387:8#version`, `#386:4,392:4#parse_base`, `#671:15,677:15#application_info_with_libraries`, `#685:15,691:15#package_info`, `#694:15,700:15#package_info_with_libraries`
- `subsystems/android/package/app_info/attributes.rs` — `#109:15#has_other_process`, `#118:4#reserved_global_process`, `#135:15#valid_process_name`, `#13:19#bool`, `#156:15#declared_processes`, `#167:15#compound_name`, `#180:15#sdk_level`, `#22:19#int`, `#30:19#resource`, `#40:19#text`, `#47:19#string`, `#4:19#value`, `#52:19#is_class`, `#63:19#tristate`, `#72:15#class_name`, `#7:19#reference`, `#84:4#valid_name`, `#97:15#component_process`
- `subsystems/android/package/app_info/declarations.rs` — `#14:15#parse_declarations`, `#18:4#parse_declarations_with_libraries`, `#3:15#parse_with_libraries`
- `subsystems/android/package/app_info/identity.rs` — `#11:15#base64_url`, `#32:15#default_se_info`, `#3:15#code_path`
- `subsystems/android/package/app_info/projection.rs` — `#24:25#scan_info_with_libraries`, `#33:15#debuggable`, `#45:15#target_sdk`, `#7:25#image_info`
- `subsystems/android/package/parcel_info/application.rs` — `#155:19#write_to`, `#22:19#builtin`, `#338:19#write`, `#510:19#write_squashed`, `#54:8#write`, `#612:8#write`, `#616:19#write_squashed`, `#662:19#write_to`, `#687:19#write`, `#691:19#write_squashed`, `#698:19#write_to`
- `subsystems/android/package/parcel_info/permission.rs` — `#109:19#write_to`, `#113:8#write`, `#135:8#write`, `#154:19#of`, `#176:19#write_to`, `#184:8#write_fields`, `#209:19#oldest`, `#303:19#write_to`, `#307:19#write`, `#80:8#write`
- `subsystems/android/package/parcel_info/primitives.rs` — `#107:19#int`, `#110:19#long`, `#113:19#flag`, `#116:19#s8`, `#119:19#s8_array`, `#129:19#int_array`, `#139:19#s16`, `#147:19#absent`, `#150:19#byte_array`, `#157:19#typed`, `#245:19#write`, `#267:4#write_metadata`
- `subsystems/android/package/parcel_info/replies.rs` — `#12:15#service_reply`, `#45:4#reply_with`, `#58:15#application_reply`, `#73:15#package_reply`
- `subsystems/android/package/parcel_info/resolution.rs` — `#131:19#accepts`, `#14:29#resolve_info`, `#153:8#write`, `#162:4#glob`, `#20:29#resolve_info`, `#241:8#write`, `#245:19#write_squashed`, `#267:19#write_list`, `#295:19#write_to`, `#38:29#new`, `#48:4#write_filter`, `#78:4#resolve_info`

## Activity — contas, autorizações e callbacks

As 82 origens da autoridade de contas foram comparadas à fonte e ao GitNexus 7e151757. O resultado enviado entre autoridades tem formato próprio. A escolha mantém os limites e a ordem das ofertas, enquanto o consentimento só sinaliza nova tentativa após gravar a decisão. O tratamento nulo de put_text é candidato a Writer::nullable_string, sujeito à prova de bytes, alinhamento e montagem dos extratores antes da mudança. A leitura de bundle aceita marcador não zero e não equivale a strict_bool. Os pilotos account_choice e account_authority usam dublês diferentes para o processamento de telas. As referências apontam para corpos e rotas consultados, sem nova execução.

## Parecer de Interfaces sobre Activity inicial

A inspeção separou as implementações de prepare e reconstituiu os vínculos de configuração, reserva de janela, identidade e permissão a partir das chamadas do Core e dos módulos de atendimento. A conferência de 50 IDs cruzou auditoria_android_activity_entrada.tsv e auditoria_android_activity_abertura.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/cursor.rs` — `#104:19#describe`, `#135:19#owns`, `#139:19#known`, `#143:19#answer`, `#188:4#refuse_cursor`, `#27:4#room`, `#46:8#measure`, `#66:4#push_window`
- `subsystems/android/activity/authority/opening.rs` — `#136:19#host_principal`, `#147:19#check_window_start`, `#157:19#bind_windows`, `#193:19#check_display`, `#19:19#check`, `#204:19#wait_for_compositor`, `#218:19#serve_visual`, `#25:19#configuration`, `#317:19#register`, `#339:19#holds`, `#33:19#reserve`, `#345:19#valid_target`, `#352:15#valid_application`, `#4:19#prepare`, `#61:19#check_visual`, `#90:19#visual`
- `subsystems/android/activity/bind/encode.rs` — `#11:19#common_services`, `#27:19#parcel`, `#38:19#write`, `#3:4#long_array`
- `subsystems/android/activity/bind/tests.rs` — `#9:49#read`
- `subsystems/android/activity/configuration.rs` — `#143:15#locale_overlay`, `#15:15#put_float`, `#170:19#for_app`, `#210:15#low_ram`, `#227:19#apply_locales`, `#278:19#apply_visual_policy`, `#349:19#write`, `#39:19#read`, `#405:19#write`, `#48:19#write`, `#6:4#bad`, `#85:8#write`
- `subsystems/android/activity/intent.rs` — `#10:19#inherit_reset`, `#16:19#launcher`
- `subsystems/android/activity/transaction/delivery.rs` — `#4:15#schedule`
- `subsystems/android/activity/transaction/encode.rs` — `#14:4#flag`, `#168:8#write`, `#18:4#write_rect`, `#206:19#write`, `#47:19#write`, `#4:8#write`

## Activity — entrega de broadcasts e processos companheiros

A fila de confirmação preserva o resultado ordenado e distingue expiração e morte da thread. O processo companheiro é selecionado antes do envio. JBR3 e JBR4 exercitam a entrega confirmada e o prazo, ACT4 monta o pacote com data ausente e AOW5 e AOW9 controlam a estrutura. O Context Mode e o GitNexus 7e151757 distinguem o leitor de resultados do leitor de filtros e o destino de cada thread. Interfaces e Shared confirmaram a correspondência de Results::write e accounts/protocol::put_text com Writer::nullable_string. Antes de delegar, comparar bytes com prefixo, texto ausente, vazio e UTF-16, mantendo os extras depois do texto. Os extratores de account_choice e account_authority usam fn put_text como delimitador.

## Activity — documentos, escolhas e concessões

As 63 origens foram conferidas com as chamadas do Core, do transporte e dos testes contíguos. A autoridade de documentos verifica os modos por URI e controla a persistência com reversão. As escolhas da sessão possuem outros donos e políticas de atualização. DGR4 usa quatro consultas reais e substitui a recarga por um contador. O teste test_callbacks consta por nome de método e não tem ID próprio em cases.tsv. AOW7 e AOW8 inspecionam a estrutura dos módulos. Fontes agregadas pelo Context Mode com chamadas de GitNexus 7e151757.

## Activity — mudanças de tarefa e ciclo de vida

A revisão de 78 origens separa identidade e autorização de partida em request, estado da tarefa em task, transferência de janela em transfer e retorno ao chamador em finish. Os nós de atividade emitidos em task::issued não são os identificadores de senders::issued. O Context Mode confirmou que os testes HOF de reuso e retorno substituem transfer e finish_covered. AOW15 é controle estrutural. O GitNexus 7e151757 foi complementado por consultas dos receptores reais e das referências de teste.

## Activity — agendamento e callbacks de tarefas

As 31 origens de jobs distinguem o identificador público da tarefa e o identificador da execução. A consulta por namespace conserva a distinção entre ausente e vazio. O Context Mode conferiu chamadas indiretas do GitNexus 7e151757. JBR1 monta a lista, JBR2 percorre confirmações e JBR7 e JBR8 simulam a ligação do serviço. A montagem substitui bind_job e não comprova esse método. O helper write_optional tem a mesma representação de Writer::nullable_string e é utilizado na construção do pedido do próprio piloto. Preservar um emissor independente no controle antes de consolidar.

## Parecer de Interfaces sobre Contexto Binder

Distinguir as chamadas diretas de RemoteContext e os consumidores indiretos de Domain em bridge e HostService. A leitura de quadros também aparece no callback de entrega. A conferência de 68 IDs cruzou auditoria_android_binder_{client,client_final,context,delivery}.tsv e reconciliacao_android_{bc1,bc2,bc3,bc4,bd1,bh1,bh2}_ae677be0.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/binder/context_transport/admission.rs` — `#15:4#classify`, `#60:15#hosted_visual_app`, `#69:15#select_visual`
- `subsystems/android/binder/context_transport/client.rs` — `#114:29#display_descriptor`, `#118:29#require_verity_policy`, `#122:29#watch_display`, `#130:29#connect_zygote`, `#134:29#connect_lmkd`, `#138:29#connect_display_vsync`, `#142:29#display_refresh_hz`, `#147:29#serve_lmkd`, `#151:8#receive_stream`, `#167:29#admit_process`, `#16:4#display_value`, `#190:29#suspend_blocker`, `#212:29#submit_parcel`, `#250:29#thread_exit`, `#263:29#receive_parcel`, `#29:29#new`, `#335:29#looper_entered`, `#342:29#death_notification`, `#367:29#acknowledge`, `#381:29#retire`, `#394:29#free_buffer`, `#401:29#node_counts`, `#419:29#change_reference`, `#431:8#request`, `#43:29#disconnect`, `#441:19#exchange`, `#449:8#exchange_with_file`, `#48:29#install`, `#57:29#release`, `#61:29#require_manager_policy`, `#65:29#compute_access`, `#6:4#policy_status`, `#85:29#network_control`
- `subsystems/android/binder/context_transport/delivery.rs` — `#115:15#notify_dead`, `#11:15#send_parcel_files`, `#126:15#notify_undelivered`, `#137:15#notify_frames`, `#154:15#late_pickup`, `#29:15#send_received`, `#4:15#send_death`, `#77:19#caller`, `#85:15#eligible_transaction`
- `subsystems/android/binder/context_transport/endpoint.rs` — `#102:4#run_endpoint`, `#23:15#serve_with_observer`, `#4:15#serve`, `#92:15#serve_endpoint`
- `subsystems/android/binder/context_transport/mod.rs` — `#104:4#read_slot`, `#114:4#policy_error`, `#126:4#request_artd`, `#128:4#activate_artd`, `#233:8#drop`, `#257:19#new`, `#265:19#subscribe`, `#271:8#serve`, `#340:4#suspend_watch`, `#357:8#change`, `#365:15#supervise`, `#386:15#supervise_observed`, `#85:4#read_access_frame`, `#97:4#slot_frame`
- `subsystems/android/binder/context_transport/tests.rs` — `#18:8#receive`, `#22:8#parcel`, `#29:8#send`, `#41:4#connect`, `#57:4#run_pair`

## Parecer de Interfaces sobre Domínio Binder

A criação de domínio local foi separada da admissão remota usada por observadores, servidores e pelo lançamento. A revisão cruzou ambas as variantes Linux. A conferência de 82 IDs cruzou auditoria_android_binder_{domain_connection,domain_context,domain_operacoes,domain_authorization}.tsv e reconciliacao_android_{bc1,bc2,bc3,bc4,bd1,bh1,bh2}_ae677be0.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/binder/domain/authorization.rs` — `#110:29#admit_process`, `#127:29#authorize_artd_start`, `#147:29#set_session_property`, `#181:15#apps`, `#193:15#allows_shared_request`, `#206:15#font_binding`, `#237:15#allows_withheld`, `#246:15#window_peers`, `#267:15#provider_file`, `#283:15#window_add`, `#299:15#profile_request`, `#29:29#require_verity_policy`, `#311:15#hosted_storage_call`, `#330:15#activity_peers`, `#348:15#activity_region_peers`, `#360:15#settings_request`, `#397:4#settings_method`, `#43:29#authorize_suspend_blocker`, `#56:29#serve_lmkd`, `#5:29#authorize_display`, `#71:29#retire_lmkd`, `#75:29#authorize_zygote`, `#85:29#connect_lmkd`
- `subsystems/android/binder/domain/connection.rs` — `#108:19#access_vector`, `#118:19#display_descriptor`, `#122:19#require_verity_policy`, `#129:19#watch_display`, `#12:19#remote`, `#133:19#connect_display_vsync`, `#137:19#display_refresh_hz`, `#141:19#has_suspend_authority`, `#145:19#suspend_blocker`, `#149:19#connect_zygote`, `#154:19#connect_lmkd`, `#159:19#serve_lmkd`, `#164:19#admit_process`, `#168:19#submit_parcel`, `#180:19#thread_exit`, `#187:19#acknowledge`, `#191:29#disconnect`, `#192:29#acknowledge_acquired`, `#197:19#retire`, `#201:19#free_buffer`, `#208:19#node_counts`, `#215:19#change_reference`, `#219:19#death_notification`, `#228:19#transport_looper_entered`, `#235:19#receive_parcel`, `#23:8#connected`, `#246:29#retain_and_watch`, `#247:29#receive_native`, `#260:29#unwatch_and_release`, `#280:19#receive_or_wait`, `#284:19#install_context`, `#30:19#require_manager_policy`, `#37:19#security_context`, `#41:19#network_control`, `#48:19#is_artd`, `#52:19#is_activity_probe`, `#59:19#probe_package`, `#5:19#new`, `#63:19#is_system_server`, `#67:19#uid`, `#71:19#compute_access`, `#79:19#require_initial_access`, `#97:19#permits`
- `subsystems/android/binder/domain/context.rs` — `#106:29#observe`, `#111:29#finish_observation`, `#123:29#direct`, `#150:29#owns_context`, `#155:29#manager_is_listening`, `#164:29#require_manager_policy`, `#177:29#compute_access`, `#225:29#install_context`, `#258:29#revoke`, `#272:29#publish_readiness`, `#4:15#host_ready`, `#91:8#drop`, `#97:29#new`
- `subsystems/android/binder/domain/request.rs` — `#17:29#send_call`, `#362:29#send_reply`, `#6:4#once`

## Parecer de Interfaces sobre Serviço Binder

O ciclo do handle passa por entrega explícita de propriedade em into_service, que usa mem::forget. A lista de emissores de push_binder é exemplificativa. A conferência de 80 IDs cruzou auditoria_android_binder_{host_contract,host_registration,host_client,host_launch}.tsv e reconciliacao_android_{bc1,bc2,bc3,bc4,bd1,bh1,bh2}_ae677be0.tsv com requirements-ae677be0-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/binder/bridge/mod.rs` — `#46:4#node_handle`
- `subsystems/android/binder/host_service/artd.rs` — `#14:4#response`, `#25:8#observe_artd`
- `subsystems/android/binder/host_service/client.rs` — `#127:8#call_visible_service`, `#14:19#transact`, `#150:19#into_service`, `#159:19#next`, `#26:19#transact_parcel`, `#37:19#transact_answering`, `#6:19#new`, `#99:19#call_by_name`
- `subsystems/android/binder/host_service/contract.rs` — `#103:8#oneway`, `#106:8#drawing`, `#116:8#reply_flags`, `#119:8#released`, `#120:8#active`, `#124:8#died`, `#127:8#retry_pending`, `#130:8#event_source`, `#133:8#idle`, `#137:8#answer`, `#144:19#run`, `#38:15#push_binder`, `#42:15#push_stable_binder`, `#64:15#write_local_binder`, `#73:19#borrowed`, `#7:15#service_request`, `#98:8#answer_with_file`
- `subsystems/android/binder/host_service/launch/fault.rs` — `#23:19#from_env`, `#32:8#named`, `#42:19#apply`
- `subsystems/android/binder/host_service/launch/info.rs` — `#116:8#activity`, `#12:8#expect`, `#152:15#check`, `#18:8#words`, `#21:8#string`, `#33:8#strings`, `#39:8#array`, `#46:8#empty`, `#52:8#item`, `#67:8#application`, `#9:8#int`
- `subsystems/android/binder/host_service/launch/mod.rs` — `#113:4#signal`, `#121:4#launch`, `#16:4#endpoint`, `#171:15#run`, `#27:4#descriptor`, `#35:4#call`, `#62:4#scalar`, `#70:4#string8`, `#77:4#name_bytes`, `#83:4#request`, `#89:4#start_request`
- `subsystems/android/binder/host_service/launch/tests.rs` — `#12:4#activity`, `#3:4#item`, `#87:4#exercise`
- `subsystems/android/binder/host_service/registration.rs` — `#11:8#drop`, `#120:19#publish_child`, `#137:19#remote_registration`, `#145:8#register_object`, `#160:19#domain`, `#166:19#lookup`, `#170:19#lookup_with`, `#17:19#register`, `#180:8#request_handle`, `#192:19#service_handle`, `#207:19#retain`, `#216:19#watch`, `#21:19#register_with_security_context`, `#226:19#forget`, `#236:19#notify`, `#240:19#notify_parcel`, `#29:8#register_with_flags`, `#41:19#connect`, `#49:19#ask`, `#5:19#handle`, `#64:19#call_void`, `#80:19#void_status`, `#99:19#add_service`
- `subsystems/android/binder/wire.rs` — `#459:19#exception_header`

## Activity — catálogo e cursores de mídia

As 49 origens separam projeção, seleção, enumeração e observação de alterações. O mapa de usos inclui Item::uri como função passada por Media::scanned. O nome do arquivo aberto pela rota de compartilhamento vem de open_named e Item::name. Media::name fica restrito ao teste. O piloto AMED substitui scan e a abertura da pasta pai. AOW6 inspeciona o proprietário e a integridade da fixture. Conferência por fonte no Context Mode e grafo 7e151757.

## Activity — catálogo de vizinhos, identidade e vínculos

As 55 origens separam os métodos padrão da interface Others das decisões da implementação em core/app/activity/visual/neighbors. Os vínculos via trait indicam quem consulta uma capacidade, sem garantir que o corpo padrão seja escolhido. A autoridade mantém o ciclo de conexões e as validações do protocolo. AOW14 verifica estrutura. NBR1 e NBR2 isolam pressão e notificação. Fontes por Context Mode, com chamadas e lacunas do GitNexus 7e151757.

## Activity — provedores e telas de outras sessões

As 54 origens preservam duas responsabilidades. Uma referência a provedor mantém contagens de clientes e distingue estabilidade. A autorização de caminho confere aplicativo, modos e segmentos. As telas mantêm tokens e respostas por sessão. O Context Mode confirmou as chamadas e os dublês de NBR3, NBR4, NBR5 e NBR7 em relação ao GitNexus 7e151757. O marcador de nullable_uri é candidato a strict_bool mantendo a leitura posterior e o erro de formato. Os dois marcadores de handoff que recusam por denied permanecem separados.

## Activity — fixtures de vizinhança

Os 74 auxiliares de neighbors/tests.rs e seus submódulos foram conferidos por Context Mode e GitNexus. As posições indicadas nos consumidores referem-se ao arquivo de teste do método, incluindo auxiliares chamados a partir de outras funções locais. Os contratos simulados de App e Others são chamados por despacho genérico. AOW14 é o controle estrutural dos quatro arquivos. Os nomes dos testes Rust representam vínculo em fonte, sem inferência de execução.

## Parecer de Interfaces sobre instalação e assinatura

As assinaturas entram tanto na escrita em tabela como na montagem do documento de publicação. A imagem consulta os metadados do bloco de assinatura. A conferência de 75 IDs cruzou auditoria_android_package_{settings,initial,signing}.tsv e reconciliacao_android_{ps3,ps4,px2,px3,px4,px5}_ae677be0.tsv com requirements-b9c8d29b-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/settings/domains.rs` — `#12:4#state_hash`, `#29:19#add`, `#55:19#write`
- `subsystems/android/package/settings/entry.rs` — `#152:15#permissions`, `#18:19#emit`, `#34:15#start_package`, `#96:15#write_header`
- `subsystems/android/package/settings/identity.rs` — `#158:19#read`, `#163:19#from_rows`, `#28:15#core_shell`, `#45:15#recorded`, `#5:15#framework_time`, `#66:15#validate_code_path`, `#91:15#from_records`
- `subsystems/android/package/settings/initial/certificates.rs` — `#24:15#check_external_certificate`, `#40:19#new`, `#57:19#authenticated`, `#76:8#with_signing`, `#7:15#certificate_metadata`
- `subsystems/android/package/settings/initial/image.rs` — `#106:15#allocate`, `#152:15#image_permissions`, `#169:15#scan`, `#23:19#provided_java_library_names`, `#27:19#name`, `#32:4#image_entry`, `#6:19#parse`
- `subsystems/android/package/settings/initial/libraries.rs` — `#101:19#code_path`, `#20:15#select_libraries`, `#50:19#with_splits`, `#60:19#splits`, `#65:19#abi`, `#71:19#inventory`, `#75:19#apk`, `#7:15#guest_abi`, `#82:19#extracted_libraries`
- `subsystems/android/package/settings/initial/mod.rs` — `#155:8#stamp`, `#360:15#restrictions`
- `subsystems/android/package/settings/initial/publication.rs` — `#120:19#updated`, `#157:19#fresh_document`, `#171:19#document`, `#6:19#files`
- `subsystems/android/package/settings/listing.rs` — `#100:4#system_row`, `#76:15#system_se_info`, `#9:19#list`
- `subsystems/android/package/settings/mod.rs` — `#91:15#on_component_use`
- `subsystems/android/package/settings/restrictions.rs` — `#113:15#user_state`, `#30:15#package_state`, `#41:19#state`, `#5:15#data_inodes`, `#83:15#time`, `#97:15#shell_installed`
- `subsystems/android/package/settings/signing/authentication.rs` — `#104:25#authenticated`, `#111:4#authenticated_with_digest`, `#15:8#check`, `#32:25#admitted`, `#36:4#admitted_with_digest`, `#54:15#signing_info_with_digest`, `#64:15#platform_signing_info`, `#6:8#info`, `#72:15#verified_signing_info_with_digest`
- `subsystems/android/package/settings/signing/keys.rs` — `#17:29#package`, `#29:29#signatures`, `#50:8#certificate`, `#6:29#install`, `#80:29#finish`
- `subsystems/android/package/settings/signing/metadata.rs` — `#11:4#word`, `#142:4#proof_of_rotation`, `#15:4#prefix`, `#21:4#field`, `#27:25#metadata`, `#5:4#take`, `#64:15#single`, `#75:15#for_device`, `#94:4#one`
- `subsystems/android/package/settings/version.rs` — `#21:15#start`

## Parecer de Interfaces sobre cache, visibilidade e bibliotecas

As consultas à biblioteca distinguem o encaminhamento do manifesto em image.rs de consumidores diretos e mantêm explícita a visibilidade avaliada no Core. A conferência de 76 IDs cruzou auditoria_android_package_{inspection_cache,visibilidade_permissoes,configuracao}.tsv e reconciliacao_android_{ps3,ps4,px2,px3,px4,px5}_ae677be0.tsv com requirements-b9c8d29b-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/inspection/inventory.rs` — `#106:4#inspect_internal`, `#16:15#read_manifest`, `#27:4#whole_manifest`, `#51:15#outline`, `#69:8#inspect`, `#77:15#inspect_with_arm64_native_compat_and_digest`, `#95:15#inspect_permissions`
- `subsystems/android/package/inspection/native.rs` — `#104:19#images`, `#111:4#collect_images`, `#11:8#extract_native_library`, `#46:15#loadable_library`, `#87:8#native_code_images`, `#99:19#check`
- `subsystems/android/package/manifest/filters.rs` — `#32:29#accepts`, `#37:29#accepted`, `#6:19#new`
- `subsystems/android/package/manifest/libraries.rs` — `#25:19#has_requested_java_libraries`, `#31:29#requested_java_libraries`, `#3:4#library_name`, `#61:29#provided_java_library_names`
- `subsystems/android/package/permission_decl.rs` — `#100:4#unsupported`, `#103:4#invalid`, `#107:4#string`, `#111:4#literal`, `#126:4#int`, `#161:8#read`, `#198:19#base`, `#204:4#fix_protection_level`, `#224:15#permission_trees`, `#237:4#visit_trees`, `#251:15#definitions`, `#303:15#requested`
- `subsystems/android/package/signature/cache.rs` — `#100:15#write_cached`, `#19:15#open_cache_dir`, `#60:15#format_cache_entry`, `#6:25#cache_dir`, `#81:15#read_cached`
- `subsystems/android/package/signature/signers.rs` — `#18:19#installed`, `#27:8#fmt`, `#37:8#same`, `#47:8#has`, `#57:19#allow`, `#65:19#may_update`, `#6:8#from`, `#71:19#shares`, `#80:19#serves`
- `subsystems/android/package/system_config/libraries.rs` — `#12:4#unsupported`, `#17:29#check`, `#24:19#resolved`, `#35:19#resolve_absent_optional_libraries`, `#49:19#resolve_java_libraries`
- `subsystems/android/package/system_config/mod.rs` — `#128:19#new`, `#135:8#add`, `#143:19#read`, `#262:19#splits`, `#267:19#take_splits`, `#274:19#package_list_gids`, `#281:19#finish`, `#327:19#has`, `#334:19#iter`
- `subsystems/android/package/system_config/xml.rs` — `#133:15#tokens`, `#22:15#unescape`, `#57:4#is_name`, `#64:4#tag`, `#8:15#invalid`
- `subsystems/android/package/visibility.rs` — `#113:8#add_data`, `#129:8#has_data`, `#134:8#reaches`, `#142:8#matches`, `#202:15#in_sight`, `#213:4#offers`, `#248:15#seen_by_all`, `#257:15#sees`, `#52:4#once`, `#61:4#text`, `#71:19#read`

## Parecer de Interfaces sobre inventário e projeção de pacotes

Ambas as implementações de Declares recebem chamadas por static_profile. O caminho de alias usa check_alias e os dois vínculos de check_activity vêm de project. A conferência de 70 IDs cruzou auditoria_android_package_{inventario,projecoes,compat}.tsv e reconciliacao_android_{ps3,ps4,px2,px3,px4,px5}_ae677be0.tsv com requirements-b9c8d29b-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/package/app_info/projection.rs` — `#128:15#split_names`, `#136:15#install`, `#50:15#check_flags`, `#63:15#apply_shared_libraries`, `#84:15#application`
- `subsystems/android/package/app_metadata.rs` — `#10:15#bundle`
- `subsystems/android/package/compat_changes.rs` — `#14:19#for_target`
- `subsystems/android/package/component_state.rs` — `#19:8#parse`, `#36:8#record`, `#59:19#restore_component_states`, `#64:19#component_state`, `#74:19#component_enabled`, `#82:19#declares_component`, `#96:19#set_component_state`
- `subsystems/android/package/dex.rs` — `#120:15#is_dex_entry`, `#22:25#new`, `#31:19#push`, `#46:19#finish`, `#65:4#parse_header_fields`
- `subsystems/android/package/diagnostics.rs` — `#16:12#label`, `#34:19#new`, `#43:8#fmt`, `#51:8#from`
- `subsystems/android/package/dynamic_colors.rs` — `#25:4#colors`, `#34:15#overlay`, `#42:15#idmap`, `#43:8#word`, `#46:8#text`, `#90:15#files`
- `subsystems/android/package/intent_filter.rs` — `#114:4#same_type`, `#64:19#add_data`, `#86:19#accepts`, `#94:19#accepts_data`
- `subsystems/android/package/inventory.rs` — `#108:15#native_abi`, `#117:15#dex_order`, `#36:12#page_aligned`, `#70:8#sha256`, `#74:8#manifest`, `#78:8#has_native`, `#84:8#sha256`, `#88:8#manifest`, `#92:8#has_native`, `#99:12#abis`
- `subsystems/android/package/launcher/eligibility.rs` — `#12:4#known`, `#20:4#validate`, `#45:25#check_attributes`, `#4:25#label`, `#54:15#check_activity`, `#62:15#check_asked`
- `subsystems/android/package/locale_config.rs` — `#101:15#xml_path`, `#15:15#languages`, `#41:4#parse`, `#84:4#valid_tag`
- `subsystems/android/package/microg.rs` — `#119:8#is_official_microg`, `#125:8#is_official_microg_companion`, `#133:8,139:8#is_play_store`, `#140:8,149:8#may_report_google_signature`, `#153:15,162:15#effective_signing`
- `subsystems/android/package/microg/preference.rs` — `#16:8#save_enabled`, `#8:8#load_enabled`
- `subsystems/android/package/search.rs` — `#112:4#activity_index`, `#140:19#lookup`, `#36:4#unique`, `#50:19#empty`, `#57:19#observe`
- `subsystems/android/package/settings_provider.rs` — `#24:15#settings_provider`, `#33:4#derive`
- `subsystems/android/package/theme.rs` — `#30:4#version`, `#37:4#boolean`, `#62:15#see_through`

## Activity — sessões de instalação

As 55 origens da autoridade tratam os campos, a posse da sessão, a preparação de arquivos e a confirmação. As implementações de split_signers são mutuamente exclusivas por keystore. O instalador prepara metadados antes de entregar o diretório protegido. A representação de texto opcional foi comparada com Writer::nullable_string e tem gerador independente nas fixtures. R249-VAR6 e R249-AOW7 são controles estruturais. Os demais nomes de testes representam chamadas encontradas em fonte e cruzadas com o GitNexus.

## Activity — serviços e vínculos

Nas 49 origens de services, o detentor de uma ligação identifica o modo de entrega e a titularidade da observação. A contagem por handle também sustenta respostas e objetos de outras capacidades. A seleção de processo fica na autoridade e a operação de transporte na implementação do App. Os controles SRV usam dublês de processo e aplicação. AOW11 é controle estrutural. Atribuições de fonte conferidas por Context Mode e GitNexus.

## Activity — arquivos compartilhados e revisão dos marcadores

O recorte final de 25 origens distingue a abertura pelo provedor, a cópia limitada e a entrega da pasta. R249-AOW3 inspeciona estrutura e R249-AOW20 exerce receive_files_in com open_shared substituído. Os testes adjacentes exercitam a expectativa do provedor. A revisão de c739ac42 preservou a identidade de origem e atualizou 39 posições. Dez chamadas em nove métodos de sete arquivos delegam a validação estrita ao Reader. R241-BOOL3 executa nullable_uri com o leitor real e um provedor de teste, conta as dez chamadas e conserva for_transferred com a regra anterior. R241-BOOL1 exercita cursor e erros do leitor. Recibos do coordenador yf6UTTuD, eSP6G08t e LhKY9uq9. A cobertura de origens depende de novo relatório incremental e de revisão independente.

## Parecer de Interfaces sobre Activity, páginas e pedidos

Os vínculos de recusa incluem chamadas indiretas por map_err. A emissão de tokens de atividade em find_destination não usa o registro de remetentes. A conferência de 104 IDs cruzou auditoria_android_activity_{attach,pages,requests,sizes}.tsv com requirements-b9c8d29b-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/attach.rs` — `#124:15#launch_info`, `#134:15#scope_affinity`, `#147:15#initial_launch`, `#51:19#launch_items`, `#5:19#attach`, `#65:19#launch`, `#95:19#window_drawn`
- `subsystems/android/activity/authority/file_bridge.rs` — `#26:19#start`, `#45:19#is_closed`, `#51:8#drop`, `#56:4#serve`
- `subsystems/android/activity/authority/language.rs` — `#103:19#apply_language`, `#118:19#change_language`, `#14:4#changes`, `#156:19#deliver_configuration`, `#180:19#reconfigure`, `#31:19#answer_locales`, `#35:8#locales`, `#78:8#choose_locales`
- `subsystems/android/activity/authority/mod.rs` — `#219:8#change_activity`, `#229:8#change_language`, `#239:8#change_size`, `#252:8#ask`
- `subsystems/android/activity/authority/package_changes.rs` — `#31:4#intent`, `#63:19#attend_packages`
- `subsystems/android/activity/authority/pages.rs` — `#102:8#web_package`, `#137:8#web_attach`, `#151:19#web_message`, `#188:19#attend_pages`, `#205:8#end_pages`, `#220:19#web_app_died`, `#231:19#has_web_feature`, `#245:4#message`, `#25:15#known`, `#40:19#web_call`, `#66:8#web_update`
- `subsystems/android/activity/authority/processes.rs` — `#25:15#answers`, `#38:8#write_state`, `#67:19#process_call`
- `subsystems/android/activity/authority/provider.rs` — `#108:15#skip_attribution`, `#116:15#read_projection`, `#128:15#typed`, `#143:15#opened`, `#162:15#greet`, `#174:15#known`, `#179:15#type_question`, `#191:15#type_answer`, `#32:15#mime`, `#84:15#open_mode`, `#99:15#read_uri`
- `subsystems/android/activity/authority/providers.rs` — `#107:19#content_provider`, `#166:19#publish_providers`, `#4:15#published_providers`, `#61:19#mime_type`, `#86:19#media`
- `subsystems/android/activity/authority/requests.rs` — `#27:15#malformed`, `#31:15#unanswered`, `#35:15#out_of_order`, `#39:15#finish`, `#48:19#activity`, `#55:19#dispatch`, `#5:15#tell_mac`
- `subsystems/android/activity/authority/resting.rs` — `#23:19#wake_or_rest`, `#42:19#asleep`, `#47:19#bound`, `#51:19#wake`, `#64:19#hold`, `#75:19#rested`
- `subsystems/android/activity/authority/senders.rs` — `#199:19#cancel`, `#208:19#describe`, `#230:19#issued`, `#237:19#send_sender`, `#268:19#notice_answered`, `#285:19#send_pending`, `#50:4#illegal`, `#55:19#owns`, `#60:19#get`
- `subsystems/android/activity/authority/sizes.rs` — `#101:19#changes`, `#137:19#size_buckets`, `#152:19#window_sized`, `#182:19#apply_size`, `#199:19#with_process`, `#230:8#process`, `#243:19#change_size`, `#43:8#read`, `#69:8#filter`
- `subsystems/android/activity/authority/storage.rs` — `#21:15#answers`, `#233:4#own_directory`, `#250:4#make_all`, `#30:4#allocatable`, `#36:8#allocatable_bytes`, `#44:19#storage_call`
- `subsystems/android/activity/authority/storage_stats.rs` — `#133:8#no_statistics`, `#146:8#occupied_by`, `#182:4#check_user`, `#193:4#rounded`, `#206:4#total`, `#35:8#write`, `#46:4#write_cause`, `#56:15#answers`, `#61:19#storage_stats_call`
- `subsystems/android/activity/authority/ui_mode.rs` — `#20:15#known`, `#36:19#answer_ui_mode`, `#40:8#ui_mode`

## Fechamento da primeira leitura de Subsystems

A conferência local por ID original em revisoes.tsv e posição atual encontrou 4.845 decisões distintas, nenhuma origem ausente e nenhuma posição divergente em relação ao código de 9d1142ba. O registro inclui 66 criações. Das 1.177 linhas que ainda requerem parecer ou reconciliação, 726 são de Activity e 451 de outras partes de Android. É uma verificação local anterior ao próximo relatório incremental do coordenador.

Em package_installer.rs, write_info delega cinco campos a Writer::nullable_string. A origem produtiva de protocol.rs foi fundida com o emissor em wire.rs:450. O auxiliar de referência em protocol.rs:261 e seu import ficaram sob cfg(test). Os nove usos no gerador de parâmetros, na criação de sessão e na consulta ao instalador permanecem independentes. R241-SIT1 verifica a quantidade e a forma das escritas. Os recibos asmB4Nhm, qk4WKpL6 e M9XwDzV0 correspondem à passagem do controle negativo para a prova focal e à verificação de compilação da biblioteca e dos testes informada pela coordenação.

O cruzamento por fonte diferenciou os 80 nomes em 81 pares de arquivo e função que usam captured_start. O auxiliar result de authority/tests.rs tem 42 chamadas em sete cenários e start tem 20 chamadas em 15 funções. A lista não conta como execução. O parecer de Interfaces complementou os vínculos de sessão e o de Shared identificou chamadas de finish_installs em end_session e o segundo teste direto de difference no observador de mídia.

## Parecer de Interfaces sobre sessão e transporte de Activity

O parecer separa envio por App e por ActivityAuthority e confere as 42 ocorrências de result, as 20 chamadas de start e as 16 de conversation. A conferência de 66 IDs cruzou auditoria_android_activity_session.tsv, auditoria_android_activity_transport.tsv, auditoria_android_activity_recorder.tsv, reconciliacao_android_ae_b9c8d29b.tsv, reconciliacao_android_ah_b9c8d29b.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/session.rs` — `#107:19#matches`, `#113:19#request`, `#126:19#run_until_destroyed`, `#136:19#publish_window`, `#154:19#new`, `#198:19#offer_display`, `#253:19#arm_finish`, `#275:19#own_process`, `#280:19#session_client`, `#286:19#session_notification`, `#294:19#release_thread`, `#303:19#ends_app`, `#307:19#drained`, `#339:19#send`, `#34:8#change_language`, `#354:19#set_process_state`, `#360:19#schedule`, `#368:19#token`, `#375:19#let_go`, `#382:19#finish`, `#413:19#pause`, `#417:19#pause_for`, `#4:8#change_activity`, `#62:8#change_size`, `#83:8#watch`, `#87:8#forget`, `#91:8#send`, `#95:8#ask`
- `subsystems/android/activity/authority/tests.rs` — `#1042:15#captured_drain`, `#114:4#field`, `#119:4#hex`, `#126:4#objects`, `#133:4#conversation`, `#159:4#received`, `#163:4#received_for`, `#192:4#node`, `#201:15#captured_start`, `#2055:15#calculator_plan`, `#205:4#start`, `#219:4#start_without_font_map`, `#2940:4#control`, `#38:8#change_activity`, `#4156:4#manage`, `#4180:4#result`, `#4468:4#given`, `#4945:4#without_token`, `#60:8#change_language`, `#614:4#shift`, `#73:8#change_size`, `#770:4#refused_before_watch`, `#797:15#captured_settings`, `#85:8#watch`, `#90:8#forget`, `#95:8#send`
- `subsystems/android/activity/authority/transport.rs` — `#104:8#event_source`, `#13:4#notice`, `#21:15#service_reply`, `#237:8#active`, `#241:8#died`, `#273:8#answer`, `#277:8#answer_with_file`, `#45:8#tell_media_observers`, `#506:8#oneway`, `#5:4#report_failure`, `#668:8#reply_flags`, `#80:8#fire_alarms`

## Parecer de Shared sobre serviços de dispositivo e auxiliares

Os 31 itens cobrem o alocador gráfico, o bloqueio de suspensão, storaged, gatekeeper, UUID, a fixture visual, o perfil do runtime e a captura de teste. Os consumidores e os controles pertencem aos respectivos contratos Android. A conferência de 31 IDs cruzou auditoria_android_shared_1.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/capture.rs` — `#3:15#field`, `#8:15#hex`
- `subsystems/android/gatekeeper.rs` — `#17:4#query`, `#42:8#serve`, `#71:8#visible`
- `subsystems/android/graphics_allocator.rs` — `#11:15#authorized_producer`, `#131:8#allocate`, `#196:8#dispatch`, `#258:8#answer`, `#35:15#valid_buffer_size`, `#45:15#pixel_bytes`, `#54:8#serve`, `#59:8#serve_with_registration`, `#90:4#descriptor`
- `subsystems/android/runtime/profile.rs` — `#67:18#binder`
- `subsystems/android/runtime/specialization.rs` — `#23:8#art_disabled_changes`
- `subsystems/android/storaged.rs` — `#22:4#started`, `#46:8#load`, `#67:8#answer`, `#88:8#serve`
- `subsystems/android/suspend_blocker.rs` — `#101:19#change`, `#116:8#publish`, `#129:8#drop`, `#14:19#change`, `#61:8#trim`, `#90:19#new`
- `subsystems/android/uuid.rs` — `#17:15#label`, `#5:15#random_v4`, `#9:15#random_bytes`
- `subsystems/android/visual_fixture.rs` — `#27:12#package`, `#38:12#stem`

## Parecer de Interfaces sobre contas e descoberta

O catálogo e a decisão de visibilidade ficam separados do retorno ao solicitante. A conferência de 44 IDs cruzou auditoria_android_activity_accounts_choice.tsv, auditoria_android_activity_accounts_discovery.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/accounts/adding.rs` — `#106:8#adding`, `#115:29#adding_told`, `#121:19#adding_reply`, `#167:29#adding_left`, `#196:29#show_adding`, `#223:29#adding_finished`, `#235:8#added`, `#253:8#adding_failed`, `#42:15#screen_in`, `#60:8#names_of`, `#72:29#add_chosen`
- `subsystems/android/activity/authority/accounts/choice.rs` — `#100:4#chosen`, `#113:29#account_choices`, `#166:29#account_chosen`, `#181:29#tell_choice`, `#192:25#result`, `#197:25#failure`, `#203:4#answer`, `#45:4#account`, `#55:8#read`, `#86:25#is_screen`, `#91:25#label`
- `subsystems/android/activity/authority/accounts/consent.rs` — `#114:19#id`, `#120:8#consent`, `#125:29#consent_of`, `#138:19#token_allowed`, `#146:19#ask_consent`, `#181:29#consent_purpose`, `#194:29#end_consent`, `#223:19#drop_consents`, `#232:29#consent_result`, `#25:4#retry`, `#44:15#line`, `#58:4#bundle_of`, `#76:4#screen`
- `subsystems/android/activity/authority/accounts/discovery.rs` — `#167:29#account_for_other`, `#19:15#search_outcome`, `#210:8#rename_account`, `#241:19#tell_account_news`, `#45:29#find_authenticators`, `#4:4#account_list`, `#63:19#authenticator`, `#70:29#account_call`, `#90:8#ask_account`

## Parecer de Interfaces sobre protocolo e sessão de contas

O reencontro com o autenticador usa attend_accounts. A prova de publicação invoca esse caminho em neighbors/tests/accounts.rs. put_strings inclui a produção de listas em Outcome::write. A conferência de 38 IDs cruzou auditoria_android_activity_accounts_protocol.tsv, auditoria_android_activity_accounts_session.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/accounts/mod.rs` — `#161:4#text`, `#168:4#has`, `#172:4#now_ms`
- `subsystems/android/activity/authority/accounts/protocol.rs` — `#135:29#write`, `#147:29#receive`, `#168:19#account`, `#174:29#write`, `#190:29#receive`, `#206:29#continues`, `#20:4#about_type`, `#217:29#handle`, `#28:15#searches`, `#32:25#owns`, `#36:15#put_text`, `#3:15#answers`, `#43:15#put_strings`, `#50:4#strings`, `#60:15#bundle`, `#69:19#read`
- `subsystems/android/activity/authority/accounts/session.rs` — `#153:29#attend_accounts`, `#178:8#run_account`, `#20:8#handed_over`, `#228:29#account_answered`, `#267:8#account_result`, `#30:29#passes`, `#322:8#searched`, `#344:8#account_outcome`, `#36:29#waits`, `#424:8#own_screen`, `#447:8#end_account`, `#44:19#open_account_session`, `#464:29#tell_asker`, `#469:8#release_asker`, `#475:29#tell`, `#484:29#account_response`, `#4:29#tell`, `#527:29#account_asker_died`, `#9:29#offered`

## Parecer de Interfaces sobre ciclo da tarefa de Activity

A chamada de elsewhere atribuída pelo grafo a read foi resolvida em fonte como parte da fixture em handoff/mod.rs. A produção verifica as opções por find_destination. A conferência de 78 IDs cruzou auditoria_android_activity_handoff_finish.tsv, auditoria_android_activity_handoff_request.tsv, auditoria_android_activity_handoff_task.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/handoff/finish.rs` — `#113:19#below`, `#121:8#finish_with`, `#131:29#finish_affinity`, `#153:19#finish_token`, `#231:8#leave`, `#26:19#sweep`, `#272:8#destroy_last`, `#281:29#finish_paused`, `#292:29#stop_covered`, `#314:29#stopped`, `#355:8#deliver_queued`, `#373:19#pop_activity`, `#436:29#paused`, `#497:29#resumed`, `#4:19#finish_covered`, `#533:8#restore_caller`, `#546:29#destroyed`, `#62:29#finish_activity`
- `subsystems/android/activity/authority/handoff/mod.rs` — `#158:19#name`, `#172:19#node`, `#183:4#root`, `#192:4#class`, `#198:15#denied`
- `subsystems/android/activity/authority/handoff/request.rs` — `#189:8#launch_caller`, `#203:29#open_pending`, `#226:29#chooser_sender`, `#245:29#keep_extras`, `#249:29#keep_bundle`, `#273:29#strange_extras`, `#278:19#destination`, `#28:29#start_activity`, `#296:8#find_destination`, `#4:15#elsewhere`, `#531:8#matching_activity`, `#565:19#own_destination`
- `subsystems/android/activity/authority/handoff/task.rs` — `#119:29#opened`, `#140:8#deliver_to_top`, `#158:8#deliver_below`, `#182:8#settled`, `#196:29#takes_another`, `#201:29#arriving`, `#209:29#own_screen_launch`, `#222:19#leave_undrawn`, `#231:29#visit`, `#242:8#visit_resolved`, `#287:19#push_above`, `#314:29#settle`, `#333:29#lives`, `#338:19#issued`, `#346:29#leaves`, `#354:29#covered`, `#362:29#closing`, `#368:29#window_leaves`, `#373:19#leaves_no_history`, `#377:19#free_token`, `#385:8#top_leaves`, `#403:29#task_member`, `#416:29#live_activity`, `#430:29#request_orientation`, `#446:29#requested_orientation`, `#464:29#is_root`, `#478:8#moves_to_back`, `#493:29#back_pressed`, `#50:19#live`, `#518:29#will_be_visible`, `#523:29#result_caller`, `#5:29#open`, `#63:19#reuse`
- `subsystems/android/activity/authority/handoff/transfer.rs` — `#108:8#covering`, `#114:8#push_change`, `#127:19#push_activity`, `#168:29#close_if_asked`, `#179:29#in_between`, `#189:29#cover`, `#196:19#cover_now`, `#24:19#transfer`, `#59:19#next_takes_over`, `#5:19#replace_without_window`

## Parecer de Shared sobre memória e supervisão de processos

Os 68 itens de LMKD preservam a separação entre vínculo de processos admitidos, contabilidade e supervisão do Android. As remoções de adaptadores sem instâncias permanecem atribuídas às identidades históricas. A conferência de 68 IDs cruzou auditoria_android_shared_2.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/lmkd/clients.rs` — `#141:19#reply`, `#149:8#prioritize`, `#179:8#set_targets`, `#29:19#accept`, `#65:19#drop_client`, `#71:19#command`
- `subsystems/android/lmkd/deadline.rs` — `#7:15#next`
- `subsystems/android/lmkd/mod.rs` — `#101:8#property`, `#117:8#booted`, `#124:8#load_settings`, `#128:8#set_property`, `#95:8#shared`
- `subsystems/android/lmkd/policy.rs` — `#23:12#of_host`, `#41:19#pressure`, `#53:15#min_adj`
- `subsystems/android/lmkd/pressure.rs` — `#113:8#choose`, `#127:8#announce`, `#153:8#notify`, `#23:8#usage`, `#27:8#kill`, `#31:8#is_alive`, `#37:8#level`, `#41:8#pressure`, `#47:19#bite`, `#59:19#follow`, `#71:19#next_look`, `#84:19#relieve`
- `subsystems/android/lmkd/protocol.rs` — `#107:4#response`, `#114:15#kill_count`, `#118:15#properties_updated`, `#129:15#boot_completed`, `#133:15#killed`, `#153:19#encode`, `#40:19#is_valid`, `#64:19#parse`
- `subsystems/android/lmkd/registry.rs` — `#122:19#register`, `#136:19#remove`, `#146:19#purge`, `#151:19#release_claims`, `#160:19#retain`, `#165:19#processes`, `#170:19#footprint`, `#179:8#victim`, `#206:19#kill`, `#241:19#kill_count`, `#24:8#usage`, `#28:8#kill`, `#32:8#is_alive`, `#69:8#default`, `#81:8#claim`, `#87:8#tick`, `#92:19#is_empty`, `#98:19#update`
- `subsystems/android/lmkd/settings.rs` — `#20:4#integer`, `#43:19#load`
- `subsystems/android/lmkd/supervision.rs` — `#193:8#forget_the_dead`, `#26:8#serve`, `#79:8#as_fd`, `#87:4#gone`, `#91:4#pending`, `#96:8#run`
- `subsystems/android/lmkd/watchdog.rs` — `#31:19#start`, `#35:8#with_timeout`, `#49:19#watch`, `#56:8#drop`, `#64:8#set`, `#71:8#expired`, `#97:8#drop`

## Parecer de Interfaces sobre instalação pelo gerenciador de pacotes

As cinco emissões de texto em write_info usam o Writer. O auxiliar separado de teste preserva os nove usos no gerador independente. A revisão também distinguiu as duas alternativas de verificação de splits sob a configuração keystore. A conferência de 55 IDs cruzou auditoria_android_activity_installer.tsv, auditoria_android_activity_installer_protocol.tsv, auditoria_android_activity_installer_staging.tsv com requirements-9d1142ba-graph/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/package_installer.rs` — `#1014:19,1080:19#confirm_install`, `#1049:19,1115:19#source_answered`, `#1069:8,1135:8#hand_to_installer`, `#1098:8,1164:8#end_session`, `#1110:8,1176:8#deliver_question`, `#1128:8,1194:8#deliver_status`, `#1139:8,1205:8#send_status`, `#159:4,165:4#now_millis`, `#200:8,206:8#create`, `#246:8,252:8#staged_path`, `#292:8,298:8#delivery`, `#298:8,304:8#write_info`, `#358:8,408:8#read_only`, `#370:8,431:8#drop`, `#37:15#is_session_write`, `#388:8,450:8#report`, `#417:19,479:19#owns`, `#422:19,484:19#known`, `#467:19,532:19#awaited`, `#476:8,541:8#answer_session`, `#824:8,894:8#commit_session`, `#891:8,957:8#reject_commit`, `#914:8,980:8#install_staged`, `#997:19,1063:19#confirmation_of`
- `subsystems/android/activity/authority/package_installer/completion.rs` — `#28:4#quiet`, `#35:29#finish_installs`, `#9:4#stage_empty`
- `subsystems/android/activity/authority/package_installer/eligibility.rs` — `#6:25#silent_update_eligible`
- `subsystems/android/activity/authority/package_installer/installer.rs` — `#4:29#package_installer_call`, `#54:8#answer_installer`
- `subsystems/android/activity/authority/package_installer/protocol.rs` — `#153:4#no_gainmap`, `#162:15#skip_bitmap`, `#189:15#read_preapproval_details`, `#217:8#read`, `#231:19#write`, `#242:4#read_string_list`, `#257:15#write_nullable_string`, `#49:15#question_fill_intent`, `#5:25#status_fill_intent`, `#71:19#read`
- `subsystems/android/activity/authority/package_installer/registry.rs` — `#11:19#notify`, `#20:19#write_session_slice`, `#5:19#session_id_for_node`
- `subsystems/android/activity/authority/package_installer/session.rs` — `#10:4#unknown`, `#16:4#owned`, `#27:19#own_session`, `#35:19#own_session_mut`, `#43:19#abandon_session`, `#4:19#belongs_to`
- `subsystems/android/activity/authority/package_installer/staging.rs` — `#105:4#split_signers`, `#113:4#split_signers`, `#119:25#write_source_metadata`, `#23:15#is_zip_archive`, `#35:15#validate_split_set`, `#5:25#validate_split_name`

## Vínculos diretos de testes da Activity

O cruzamento das tabelas externas cross_activity_7e151757.tsv, cross_activity_session_ae677be0.tsv e cross_activity_more_b9c8d29b.tsv com a origem, a função do teste e a linha que contém a chamada confirmou 76 vínculos diretos. Foram preenchidos 74 campos sem teste indicado. As outras duas origens já tinham referência. O vínculo é inspeção de fonte, sem nova execução. A revisão complementar de broadcasts posicionou a emissão do resultado em receiver_parcel:60 e 72. As chamadas de invalid em filters.rs ficam restritas a strings:37 e broadcast_call:175 após a delegação dos marcadores ao Reader.

O Context Mode informou banco ocupado durante a sincronização e falta de espaço temporária ao ler uma tabela. O trabalho foi interrompido nesses pontos e retomado por consultas menores após liberação da coordenação. Uma resposta incompleta de contas exigiu nova conferência por ID, com validação do trecho restante antes de marcar o parecer. Não houve alteração do banco ou limpeza pela frente de Subsystems.

## Parecer de Shared sobre permissões

O parecer confirma a separação entre a persistência das decisões e a aplicação de permissões nos consumidores. A conferência de 50 IDs cruzou auditoria_android_shared_3.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/permissions/decisions.rs` — `#106:19#load`, `#129:19#get`, `#136:19#update`, `#164:8#fields`, `#172:8#encode`, `#178:8#parse`, `#40:12#name`, `#50:12#answer`, `#57:8#parse`, `#67:4#permission_name`, `#81:8#take`, `#90:4#waited`
- `subsystems/android/permissions/mod.rs` — `#114:19#new`, `#130:19#register_image`, `#141:19#definitions`, `#145:19#definition`, `#150:19#permission_trees`, `#158:8#register`, `#170:8#register_trees`, `#181:19#install`, `#280:19#requested`, `#295:19#refresh_requested`, `#312:19#installed_for`, `#319:19#declares`, `#328:19#runtime_requests`, `#348:19#check`, `#64:4#unsupported`, `#69:4#isolated`
- `subsystems/android/permissions/requests.rs` — `#107:8#group`, `#115:8#members`, `#121:8#group_granted`, `#135:19#plan`, `#204:19#answer`, `#228:19#rationale`, `#235:19#undecided`, `#242:19#exact_alarms`, `#247:19#install_packages`, `#252:19#store`, `#258:19#may_offer_installs`, `#267:19#battery_optimization`, `#272:19#all_files`, `#277:19#may_open_all_files`, `#283:19#open_all_files`, `#293:19#apply`, `#31:19#delivered`, `#37:4#group`, `#84:4#background`, `#96:4#partial`
- `subsystems/android/permissions/tests.rs` — `#13:4#platform`, `#33:4#field`

## Parecer de Shared sobre áudio

A revisão preserva os contratos de sessão, política e transporte de áudio e seus consumidores. A conferência de 48 IDs cruzou auditoria_android_shared_4.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/audio/attributes.rs` — `#121:15#query`, `#15:15#write_volume_groups`, `#41:15#write_strategies`, `#4:4#write_attributes`, `#59:19#parse`, `#78:15#playback_stream`
- `subsystems/android/audio/dose.rs` — `#13:15#callback`, `#36:19#attach`, `#49:8#node`, `#53:19#died`, `#60:19#transact`
- `subsystems/android/audio/events.rs` — `#123:8#answer`, `#14:15#remove_clients_by_handle`, `#200:8#reply_flags`, `#20:15#notice`, `#216:8#released`, `#225:8#active`, `#229:8#died`, `#6:4#has_parameter_clients`, `#77:8#oneway`
- `subsystems/android/audio/identity.rs` — `#101:8#release`, `#114:19#clear`, `#126:4#request`, `#159:15#revoke_node`, `#169:15#answer`, `#24:8#parse`, `#36:15#handles`, `#46:19#new`, `#59:8#allocate`, `#81:8#acquire`
- `subsystems/android/audio/mod.rs` — `#156:15#serve_silent`, `#168:8#serve`, `#172:4#serve_policy`, `#225:8#observe`
- `subsystems/android/audio/parameters.rs` — `#20:15#without_hal`, `#78:15#configure_memory`
- `subsystems/android/audio/player.rs` — `#107:15#serve`, `#42:8#answer`, `#84:8#reply_flags`
- `subsystems/android/audio/protocol.rs` — `#15:15#request`, `#215:19#child`, `#244:19#transact`, `#4:15#system_server`, `#9:15#app`
- `subsystems/android/audio/volume.rs` — `#19:15#stream_group`, `#31:15#init_volume`, `#52:15#stream_db`, `#6:15#set_index`

## Parecer de Shared sobre saúde

A revisão separa o envio de notificações dos consumidores dos dados de saúde. A conferência de 45 IDs cruzou auditoria_android_shared_6.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/health/info.rs` — `#16:15#status`, `#28:15#write_battery_data`, `#39:15#write_info`
- `subsystems/android/health/inspection.rs` — `#13:8#sample`, `#24:15#serve_observed`, `#39:19#new`, `#50:19#snapshot`, `#54:8#update`, `#75:8#answer`, `#85:8#died`, `#90:8#event_source`
- `subsystems/android/health/mod.rs` — `#100:4#register`, `#112:8#observe`, `#125:8#answer`, `#147:8#died`, `#162:8#event_source`, `#185:8#new`, `#197:8#trim`, `#210:8#refresh`, `#221:8#dispatch`, `#299:8#source`, `#306:8#publish`, `#322:8#notification`, `#329:8#tell`, `#336:8#release`, `#59:8#acknowledge_late`, `#67:8#watch`, `#71:8#forget`, `#75:8#acknowledge_late`, `#79:8#changed`, `#95:8#serve`
- `subsystems/android/health/reconstrucao_health.rs` — `#176:15#exercise_notifications`, `#17:8#watch`, `#242:4#open_slots`, `#25:8#forget`, `#30:8#acknowledge_late`, `#35:8#changed`, `#41:4#observed`, `#47:4#state`, `#55:15#call`, `#76:4#descriptor`, `#85:4#empty`
- `subsystems/android/health/reconstrucao_trim.rs` — `#13:4#callback`, `#17:4#check_idle`, `#7:4#service`

## Parecer de Shared sobre netd

As sete correções distinguem o cliente de transporte, o receptor, Reporter::answer e as chamadas em Linux de criação, abertura e consulta de endereços. A conferência de 45 IDs cruzou auditoria_android_shared_5.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/netd/apps/resolver.rs` — `#24:8#drop`, `#30:15#resolver`, `#49:4#answer_query`, `#76:4#resolve`
- `subsystems/android/netd/apps/server.rs` — `#22:4#addresses`, `#31:15#serve`, `#35:15#serve_where`, `#56:4#reply`, `#68:4#refusal`, `#98:4#open`
- `subsystems/android/netd/apps/wire.rs` — `#104:19#addresses`, `#132:15#write_address`, `#33:19#encode`, `#63:19#decode`, `#86:19#new`, `#92:19#open`
- `subsystems/android/netd/certificates.rs` — `#16:15#roots`, `#20:4#named`, `#37:4#decode`, `#63:4#value`, `#82:4#subject`
- `subsystems/android/netd/control.rs` — `#128:19#decode`, `#179:4#next_key`, `#200:19#apply`, `#83:19#encode`
- `subsystems/android/netd/mod.rs` — `#115:4#authorize`, `#125:4#tether_stats`, `#143:4#global_alert`, `#161:4#listener`, `#178:4#confirm_initial_firewall`, `#194:8#update`, `#214:8#answer`, `#216:4#reject`, `#260:8#released`, `#264:8#active`, `#268:8#died`, `#40:8#serve`, `#75:8#visible`
- `subsystems/android/netd/permissions.rs` — `#21:4#default_access`, `#35:19#update`
- `subsystems/android/netd/resolver.rs` — `#22:19#publish`, `#29:19#released`, `#35:8#dispatch`, `#64:15#answer`, `#80:15#observe`

## Parecer de Shared sobre admissão

A revisão conferiu os pontos de entrada, as condições de admissão e os contratos do pacote. A conferência de 38 IDs cruzou auditoria_android_shared_7.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/admission/digest.rs` — `#11:15#split_file`, `#16:15#set_digest`, `#32:15#split_name`, `#42:8#short_component`, `#49:15#hex`, `#59:4#java_name`, `#6:12#file`, `#71:15#package_name`, `#75:15#class_name`, `#81:15#file_name`
- `subsystems/android/admission/mod.rs` — `#110:19#declares_process`, `#117:19#has_declared_processes`, `#122:19#external`, `#127:12#for_process_digest`, `#135:19#visual_package`, `#143:12#all`, `#147:12#from_digest`, `#154:19#registered_launch`, `#160:8#registered`, `#164:8#row`, `#172:12#package`, `#176:12#digest`, `#181:12#splits`, `#185:12#signer`, `#189:12#version`, `#194:12#target_sdk`, `#199:12#launcher`, `#204:12#file`, `#209:12#stem`, `#214:12#fixture`, `#218:12#is`, `#224:19#tag`, `#230:12#app`, `#67:19#bind_session`
- `subsystems/android/admission/registry.rs` — `#11:4#decimal`, `#21:4#row`, `#56:15#parse`, `#5:15#registry`

## Parecer de Shared sobre keystore e vold

Os pareceres preservam as responsabilidades de armazenamento de chaves e gestão de volumes. A conferência de 49 IDs cruzou auditoria_android_shared_8.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/keystore/import.rs` — `#103:4#parameter`, `#109:15#metadata`, `#30:4#require`, `#35:15#validate_alias`, `#49:15#descriptor`, `#61:15#decode`
- `subsystems/android/keystore/mod.rs` — `#153:8#released`, `#159:8#answer`, `#176:8#serve`, `#26:4#error`, `#34:4#malformed`, `#42:4#level`, `#47:8#dispatch`
- `subsystems/android/keystore/operation.rs` — `#100:19#complete`, `#25:4#decode`, `#79:19#begin`
- `subsystems/android/keystore/store.rs` — `#104:19#require_owner`, `#123:8#user_record`, `#129:12#initialize_user`, `#150:8#binding`, `#160:12#read`, `#177:19#open_message`, `#198:12#install`, `#226:12#delete`, `#29:12#open`
- `subsystems/android/vold/endpoint.rs` — `#113:8#volume`, `#151:8#dispatch`, `#15:8#serve`, `#276:8#answer`, `#296:8#active`, `#300:8#died`, `#34:8#observe`, `#43:15#matches_storage_request`, `#55:15#request`
- `subsystems/android/vold/mod.rs` — `#63:15#storage_request`
- `subsystems/android/vold/session.rs` — `#108:19#prepare`, `#119:19#revoke`, `#127:19#prepare`, `#138:19#acquire`, `#14:12#with_media_directory`, `#161:19#signal`, `#165:19#check`, `#30:12#with_prepared_ce`, `#37:12#with_launch_storage`, `#43:12#with_internal_storage`, `#51:12#admit`, `#7:15#needs_checkpoint`, `#87:19#registered`, `#98:19#reset`

## Parecer de Shared sobre intent, web e zygote

A revisão conferiu os vínculos de cada fluxo sem fundir os protocolos de entrada. A conferência de 42 IDs cruzou auditoria_android_shared_9.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/intent/actions.rs` — `#111:19#host_request`, `#12:4#content_uri`, `#24:19#asks_own_settings`, `#56:19#chosen_callback`, `#5:4#only_shown`, `#83:19#install_apk_uri`
- `subsystems/android/intent/codec.rs` — `#131:8#read_parts`, `#16:19#read`, `#180:19#write`, `#186:19#write_to`, `#190:8#named_component`, `#194:19#write_with_objects`, `#204:8#write_inner`, `#25:19#read_activity`, `#4:4#unsupported`, `#51:19#read_pending`, `#67:19#filled`, `#86:19#read_fields`, `#8:15#none`, `#92:8#read_tail`, `#97:8#read_clip`
- `subsystems/android/web/mod.rs` — `#117:8#drop`, `#123:19#new`, `#133:19#signal`, `#137:19#app`, `#142:19#attach`, `#170:19#send`, `#177:8#write`, `#207:19#receive`, `#238:19#end`, `#57:8#encode`, `#73:8#decode`
- `subsystems/android/web/provider.rs` — `#14:15#trusted`
- `subsystems/android/zygote/channel.rs` — `#115:8#drop`, `#15:4#exchange`, `#32:4#serve`, `#80:19#open`
- `subsystems/android/zygote/profile.rs` — `#166:15#without_disabled_changes`, `#197:15#system_ui`, `#7:15#command`, `#88:4#sequence`, `#96:15#probe`

## Parecer de Shared sobre preferências, XML binário e metadados

Os pareceres distinguem as leituras de preferências, as operações de XML binário e o reconhecimento e a validação de metadados. A conferência de 35 IDs cruzou auditoria_android_shared_10.tsv com requirements-e6334a11-review380/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/binary_xml.rs` — `#13:8#take`, `#18:8#size`, `#21:8#text`, `#224:15#intern`, `#254:15#without_true_fields`, `#25:8#intern`, `#310:15#domain_ids`, `#36:8#value`, `#51:15#named_records`, `#62:15#records_with_flat_entry`, `#79:15#settings_records`, `#89:4#read_records`
- `subsystems/android/inode.rs` — `#12:15#has_guest_metadata`, `#14:15#deleted_pattern`, `#28:8#encode`, `#43:19#decode`, `#57:8#recorded`, `#59:8#fields`, `#63:19#of`, `#67:19#of_entry`, `#71:19#record`, `#75:19#record_entry`, `#79:19#verify`, `#82:15#is_deleted_name`, `#86:15#deleted_name`
- `subsystems/android/user_settings.rs` — `#101:4#validate_default`, `#127:4#provision`, `#190:19#capture`, `#194:19#verify`, `#20:4#shown`, `#33:4#refused`, `#39:4#changed_names`, `#60:4#field`, `#64:15#audio`, `#93:4#secure`

## Parecer de Interfaces sobre entrega e processos companheiros

Após a migração dos marcadores, strings e broadcast_call são os consumidores de invalid. Results::write é chamado em receiver_parcel nas linhas 60 e 72. O grafo 6d561eb2 reconhece write → nullable_string. A fonte confirma as duas chamadas em receiver_parcel que o grafo não identificou. A conferência de 45 IDs cruzou auditoria_android_activity_broadcasts.tsv, reconciliacao_android_activity_writer_6d561eb2.tsv, auditoria_android_activity_companions.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/broadcasts/delivery.rs` — `#102:19#send_broadcast`, `#157:29#receiver_finished`, `#16:8#references`, `#206:29#receivers_ended`, `#216:29#attend_broadcasts`, `#22:19#write`, `#242:8#advance_broadcasts`, `#300:8#next_receiver`, `#333:8#receivers_of`, `#369:29#deliver_broadcast`, `#42:19#schedule_receiver`, `#4:19#read`, `#54:8#receiver_parcel`, `#89:8#host_of`
- `subsystems/android/activity/authority/broadcasts/filters.rs` — `#103:19#accepts`, `#119:29#listens`, `#124:29#died`, `#134:29#broadcast_call`, `#34:15#strings`, `#44:4#optional`, `#54:19#read`, `#5:4#battery`
- `subsystems/android/activity/authority/broadcasts/mod.rs` — `#31:15#answers`, `#91:4#invalid`
- `subsystems/android/activity/authority/companions/members.rs` — `#107:29#send_in`, `#12:29#name`, `#131:29#companion_call`, `#18:29#of_thread`, `#207:29#companion_died`, `#24:29#processes`, `#29:29#close`, `#39:29#thread_of`, `#47:29#is_main`, `#4:19#of`, `#52:29#ensure_process`, `#61:19#secondary`, `#8:29#contains`
- `subsystems/android/activity/authority/companions/mod.rs` — `#59:4#unavailable`
- `subsystems/android/activity/authority/companions/providers.rs` — `#149:29#provider_for_other`, `#185:29#forget_waiting`, `#199:29#others_wait`, `#23:4#local_holder`, `#32:15#notify_waiting`, `#5:4#sibling_holder`, `#69:29#sibling_provider`

## Parecer de Interfaces sobre serviços

Os vínculos de conexão e as operações de registro dos serviços foram conferidos por responsabilidade. A conferência de 49 IDs cruzou auditoria_android_activity_services_binding.tsv, auditoria_android_activity_services_registry.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/services/binding.rs` — `#131:19#publish_service`, `#167:29#unbind_service`, `#185:8#after_disconnect`, `#195:8#discard_idle`, `#216:8#locate`, `#228:19#unbind`, `#246:19#unbind_finished`, `#273:29#service_binder_died`, `#34:19#connected`, `#4:19#request_binding`, `#55:29#bind_own`, `#79:8#bind_service`
- `subsystems/android/activity/authority/services/dispatch.rs` — `#159:8#service_caller`, `#167:8#own_name`, `#176:8#own_user`, `#186:19#service_token`, `#192:8#service_name`, `#201:29#intent`, `#216:8#service_intent`, `#222:29#service_info`, `#4:29#service_call`
- `subsystems/android/activity/authority/services/foreground.rs` — `#114:29#service_done`, `#6:19#set_foreground`, `#71:19#post_service`, `#99:19#end_service`
- `subsystems/android/activity/authority/services/mod.rs` — `#143:4#denied`, `#148:4#same_filter`, `#159:15#put_intent`, `#164:4#put_intent_with_objects`, `#59:15#answers`
- `subsystems/android/activity/authority/services/registry.rs` — `#12:29#hold`, `#23:19#hold_connection`, `#34:19#release_connection`, `#40:29#release`, `#4:19#find`, `#54:29#close`, `#64:19#retrieve`, `#8:29#in_use`
- `subsystems/android/activity/authority/services/start.rs` — `#119:19#stop_token`, `#144:19#bring_down_if_unused`, `#18:19#process_of`, `#190:29#process_ended`, `#24:19#reach_process`, `#261:8#drop_service`, `#271:29#restart_services`, `#37:8#start_service`, `#52:19#bring_up`, `#5:29#start_own_service`, `#85:8#send_arguments`

## Parecer de Interfaces sobre acesso e arquivos compartilhados

O parecer distingue a concessão de acesso e a aquisição de referências da abertura de arquivos pelos consumidores. A conferência de 55 IDs cruzou auditoria_android_activity_grants_choices.tsv, auditoria_android_activity_grants_acquisition.tsv, auditoria_android_activity_shared_files.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/grants/choices.rs` — `#108:19#conclude`, `#134:29#advance_requests`, `#192:29#permission_answered`, `#19:19#take_offer`, `#215:19#record`, `#225:19#refresh_choices`, `#244:8#open_all_files`, `#262:29#refresh_all_files`, `#271:29#app_op_choices`, `#290:29#settings_left`, `#309:29#refresh_for`, `#315:29#notifications_allowed`, `#321:29#exact_alarms_allowed`, `#335:8#revocable`, `#347:29#install_packages_allowed`, `#351:29#installs_offered`, `#355:29#battery_optimization_allowed`, `#36:29#conclude_choice`, `#3:4#failed`, `#60:29#drop_choices`, `#71:19#request_result`, `#8:29#choice_answered`
- `subsystems/android/activity/authority/grants/prompt.rs` — `#108:29#permission_manager`, `#11:29#request_permissions`, `#134:8#permission_info`, `#166:8#own_permission`, `#3:15#known`, `#43:29#request_consent`, `#72:29#request_choice`, `#84:29#choose_again`
- `subsystems/android/activity/authority/shared_files/acquisition.rs` — `#105:29#receive_apk`, `#114:8#open_shared`, `#22:15#visible`, `#43:4#open_request`, `#5:15#last_segment`, `#62:4#asks_reading`, `#80:29#receive_files`, `#84:29#receive_files_in`
- `subsystems/android/activity/authority/shared_files/staging.rs` — `#101:8#drop`, `#22:19#add`, `#26:19#add_buffered`, `#4:19#create`, `#72:19#add_apk`, `#83:29#path`, `#88:29#read_only`, `#95:29#keep`
- `subsystems/android/activity/authority/shared_files/tests.rs` — `#14:8#watch`, `#17:8#forget`, `#20:8#send`, `#23:8#ask`, `#35:4#scratch`, `#45:4#question`, `#55:4#verdict`, `#75:4#descriptor`, `#85:4#owner`

## Parecer de Interfaces sobre contas e provedores dos vizinhos

A revisão separou chamadas de vinculação, resolução de provedores e intercâmbio com as contas de outros aplicativos. A conferência de 70 IDs cruzou auditoria_android_activity_neighbors_accounts.tsv, auditoria_android_activity_neighbors_links.tsv, auditoria_android_activity_neighbors_providers.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/neighbors/accounts.rs` — `#129:29#forget_adding`, `#141:29#forget_asked`, `#43:19#send_account`, `#57:19#account_asked`, `#6:29#ask_other_authenticator`, `#82:29#answer_other_account`, `#91:19#account_done`
- `subsystems/android/activity/authority/neighbors/catalog.rs` — `#16:8#activity`, `#25:8#sees`, `#37:8#occupied`, `#42:8#web_provider`, `#47:8#visible_packages`, `#53:8#silent_update`, `#63:8#changed_packages`, `#70:8#packages_signal`, `#74:8#has_apk`, `#79:8#authenticators`, `#83:8#uid_of_any`, `#87:8#shares_signature`
- `subsystems/android/activity/authority/neighbors/changes.rs` — `#124:29#tell_neighbors`, `#135:8#tell_change`, `#172:19#told_of_change`, `#17:19#announce`, `#26:19#visited`, `#39:8#tell_if_it_stays`, `#47:19#told_if_it_stays`, `#67:19#ends`, `#72:19#take_leave`, `#82:8#owns`, `#96:29#find_observed`
- `subsystems/android/activity/authority/neighbors/identity.rs` — `#110:8#package_of_another`, `#121:8#check_chain`, `#16:4#chain`, `#49:29#identity_call`, `#66:29#find_packages`
- `subsystems/android/activity/authority/neighbors/links.rs` — `#117:8#lost`, `#153:19#ask`, `#16:19#neighbor`, `#170:29#unbind_other`, `#174:8#drop_links`, `#208:19#leave_neighbor`, `#228:29#neighbor_call`, `#288:8#forget_early`, `#297:8#arrived`, `#327:8#bind_for_other`, `#359:29#admit_neighbors`, `#381:29#neighbor_died`, `#404:29#attend_neighbors`, `#42:29#bind_other`, `#432:8#leave_when_unused`, `#439:19#leave_if_idle`, `#5:29#close`, `#94:19#reach`
- `subsystems/android/activity/authority/neighbors/mod.rs` — `#135:15#other_package`, `#143:4#holds`
- `subsystems/android/activity/authority/neighbors/providers/acquisition.rs` — `#120:29#published`, `#136:19#leave_provider`, `#165:29#lose_providers`, `#181:29#provider_died`, `#188:29#provide`, `#213:29#provide_now`, `#243:36#settle_provider`, `#265:29#unprovide`, `#284:19#count`, `#294:19#write`, `#6:36#other_provider`, `#74:29#ask_provider`, `#89:29#provided`
- `subsystems/android/activity/authority/neighbors/providers/dispatch.rs` — `#5:36#provider_call`, `#98:8#link`

## Parecer de Interfaces sobre caminhos e telas dos vizinhos

A conferência dos vínculos do contrato Others inclui os chamadores em paths.rs e screens.rs. A conferência de 39 IDs cruzou auditoria_android_activity_neighbors_paths.tsv, auditoria_android_activity_neighbors_screens.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/neighbors/providers/dispatch.rs` — `#111:4#nullable_uri`
- `subsystems/android/activity/authority/neighbors/providers/mod.rs` — `#78:25#answers`, `#86:25#is_link`
- `subsystems/android/activity/authority/neighbors/providers/paths.rs` — `#100:19#grant`, `#13:4#may_open`, `#174:19#revoke`, `#185:19#granted`, `#3:25#authority_of`, `#44:4#path_of`, `#50:32#names`, `#56:8#covers`, `#62:8#matches_uri`, `#74:19#lets_in`
- `subsystems/android/activity/authority/neighbors/screens.rs` — `#103:8#open_there`, `#172:19#ask_screen`, `#193:19#screen_opened`, `#215:19#lose_screens`, `#226:19#screen_done`, `#265:19#screen_left`, `#286:19#screen_asked`, `#317:8#asked_screen`, `#371:29#show_screens`, `#415:8#tell_open`, `#426:29#waiting_screen`, `#432:29#waiting_screen_opens`, `#446:29#close_late_window`, `#461:8#show_first`, `#472:8#leave_screens`, `#486:8#end_screen`, `#494:29#screen_finished`, `#511:8#tell_screen`, `#528:29#screen_is_root`, `#533:29#screen_caller`, `#66:19#is_empty`, `#71:19#over`, `#75:8#of`, `#79:19#forget`, `#86:29#open_other`, `#95:29#open_for_adding`

## Parecer de Interfaces sobre provas de contas e telas dos vizinhos

A revisão distinguiu os auxiliares de cenário e os consumidores dos métodos dos dublês. A conferência de 50 IDs cruzou auditoria_android_activity_neighbors_tests_accounts.tsv, auditoria_android_activity_neighbors_tests_screens.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/neighbors/tests.rs` — `#458:4#provider`, `#474:4#request`, `#559:4#raw`, `#578:4#get`, `#597:4#notice`, `#606:4#answer_provider`, `#712:4#offers`, `#732:4#asks_provider`
- `subsystems/android/activity/authority/neighbors/tests/accounts.rs` — `#1000:4#needs_screen`, `#110:4#options`, `#114:4#text`, `#118:4#get_token`, `#1251:4#unanswered`, `#1257:4#adds`, `#125:4#publish`, `#1294:4#told`, `#1301:4#result_of`, `#1308:4#put_new`, `#138:4#answer`, `#1535:4#caller_node`, `#159:4#heard`, `#188:4#pair`, `#31:8#drop`, `#323:4#put_account`, `#331:4#screen_of`, `#368:4#start`, `#36:4#scratch`, `#45:4#world`, `#570:4#put_three`, `#579:4#windowed`, `#598:4#shown`, `#607:4#chosen`, `#62:4#open`, `#635:4#chooser`, `#78:4#call`, `#813:4#carried`, `#822:4#received`, `#898:4#stays`
- `subsystems/android/activity/authority/neighbors/tests/screens.rs` — `#16:4#holder`, `#28:4#exported`, `#36:4#carried`, `#422:4#resting`, `#45:4#request`, `#55:4#request_again`, `#65:4#items`, `#73:4#told`, `#86:4#answer`, `#98:4#results`, `#9:4#asker`
- `subsystems/android/activity/authority/neighbors/tests/web.rs` — `#11:4#call`

## Parecer de Interfaces sobre mundo de teste dos vizinhos

O grafo 6d561eb2 registra parte dos usos de codes. O Context Mode contou 52 chamadas nos quatro arquivos de teste. Os métodos do trait Others distinguem os consumidores do contrato dos caminhos exercitados pelo dublê World. A conferência de 24 IDs cruzou auditoria_android_activity_neighbors_tests_world.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/neighbors/tests.rs` — `#106:8#installed`, `#116:8#changed_packages`, `#123:8#sees`, `#126:8#occupied`, `#135:8#web_provider`, `#141:8#package`, `#144:8#reach`, `#151:8#activity`, `#164:8#ready`, `#165:8#admits`, `#170:4#session`, `#180:4#intent`, `#189:4#ask`, `#211:4#bind`, `#222:4#link`, `#234:4#arrive`, `#28:8#watch`, `#34:8#forget`, `#40:8#send`, `#47:8#codes`, `#71:8#authenticators`, `#74:8#uid`, `#77:8#service`, `#90:8#provider`

## Parecer de Interfaces sobre documentos e agendamento

A conferência corrigiu os chamadores de abertura e autorização dos arquivos e localizou a emissão de namespace em parameters:93 e job_request:179. O grafo 6d561eb2 liga job_call a job_request e as duas emissões a nullable_string. A fonte em execution.rs:29/261 complementa os chamadores de parameters. A conferência de 64 IDs cruzou auditoria_android_activity_documents.tsv, auditoria_android_activity_documents_jobs.tsv, auditoria_android_activity_jobs.tsv, reconciliacao_android_activity_writer_6d561eb2.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/documents/permissions.rs` — `#104:8#index_of`, `#109:19#find`, `#114:19#granted`, `#11:19#new`, `#126:29#shared`, `#131:19#open`, `#150:8#grants`, `#240:29#answer_grants`, `#256:4#denied_grant`, `#3:4#millis`, `#40:8#persist`, `#59:19#grant`
- `subsystems/android/activity/authority/documents/picker.rs` — `#111:29#install_apk`, `#133:29#document_chosen`, `#156:29#accepts_host_result`, `#166:8#hand_over`, `#192:29#deliver`, `#208:29#deliver_result`, `#6:29#ask_host`, `#71:8#share_files`, `#90:8#view_file`
- `subsystems/android/activity/authority/documents/protocol.rs` — `#110:29#answer`, `#130:29#name`, `#135:29#kind`, `#42:8#serve`, `#5:8#row`
- `subsystems/android/activity/authority/documents/tests.rs` — `#12:8#new`, `#20:8#file`, `#28:8#drop`, `#35:4#documents`, `#45:4#call`, `#57:4#provider`, `#64:4#ask`
- `subsystems/android/activity/authority/jobs/constraints.rs` — `#15:19#new`, `#33:19#is`, `#38:19#cancelled`, `#43:19#expired`, `#49:19#waits`, `#4:19#reasons`, `#69:19#retry`, `#87:19#next_period`
- `subsystems/android/activity/authority/jobs/execution.rs` — `#119:29#attend_jobs`, `#17:8#stop_job`, `#213:8#bind_job`, `#241:8#start_bound_jobs`, `#37:8#end_job`, `#44:8#end_running_job`, `#5:19#cancel_jobs`, `#65:29#job_callback`
- `subsystems/android/activity/authority/jobs/mod.rs` — `#136:15#owns`, `#140:15#known`, `#145:19#tell`, `#150:8#pending`, `#154:8#running`, `#160:4#denied`, `#164:4#elapsed`
- `subsystems/android/activity/authority/jobs/protocol.rs` — `#114:4#write_optional`, `#122:4#write_jobs`, `#133:29#job_call`, `#147:8#job_request`, `#235:8#schedule_job`, `#299:8#job_permission`, `#6:19#read`, `#89:19#parameters`

## Parecer de Interfaces sobre mídia

A consulta de nome em tests.rs:225 e :226 passa por Media::name. Apenas o caminho com item presente alcança Item::name. O único chamador direto de Folder::new é with. A conferência de 49 IDs cruzou auditoria_android_activity_media_inventory.tsv, auditoria_android_activity_media_query.tsv com requirements-6d561eb2-review352/phases.json na campanha 241-migration.IH2ZUnMu. Cada linha apresentava apenas a pendência de revisão. A inspeção não reexecutou os casos.

- `subsystems/android/activity/authority/media/cursor.rs` — `#176:29#answer`, `#68:4#read_columns`, `#7:15#row`, `#89:8#serve`
- `subsystems/android/activity/authority/media/inventory.rs` — `#122:15#downloaded`, `#128:19#items`, `#144:19#item`, `#152:8#parent`, `#161:29#open`, `#168:29#open_named`, `#16:19#name`, `#176:19#open_item`, `#208:19#delete`, `#20:19#folder`, `#248:19#update`, `#24:19#kind`, `#276:29#kind`, `#285:19#scanned`, `#28:19#uri`, `#39:4#media_type`, `#4:8#sees`, `#52:15#scan`, `#60:4#visit`
- `subsystems/android/activity/authority/media/mod.rs` — `#168:4#failed`, `#173:4#missing`
- `subsystems/android/activity/authority/media/observed.rs` — `#27:4#expand`, `#49:4#difference`, `#82:29#new`, `#93:29#signal`, `#98:29#news`
- `subsystems/android/activity/authority/media/query.rs` — `#108:19#read`, `#157:8#sql`, `#15:19#kind`, `#187:4#declared`, `#196:19#select`, `#26:8#extras`, `#4:19#holds`, `#60:15#target`
- `subsystems/android/activity/authority/media/tests.rs` — `#14:8#new`, `#23:8#with`, `#292:4#call`, `#304:4#text`, `#309:4#window`, `#33:8#media`, `#42:8#drop`, `#47:4#names`, `#60:4#id`, `#66:4#chosen`, `#76:4#code`
