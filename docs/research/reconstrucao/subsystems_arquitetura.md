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
