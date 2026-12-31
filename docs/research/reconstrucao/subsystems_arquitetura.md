# AET-241 · Responsabilidades de Subsystems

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
