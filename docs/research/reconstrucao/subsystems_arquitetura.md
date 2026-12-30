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

[Fila 606–625](rodada_environment.md). O leitor síncrono conserva a ordem dos erros, inclusive o tratamento diferente das chaves restantes em Manifest::parse e ManifestInstallSource::parse. A validação de publicação usa o mesmo leitor da inspeção. Confirmados em fonte os consumidores indiretos e os omitidos pelo grafo, inclusive a CLI em inspect/container.rs, a publicação em core/app/activity/visual/container/publication.rs:85 e as leituras em location.rs:105,321. O descritor local de read termina na leitura. validate detém os bytes para confrontar o hash e inspecionar o mesmo APK. Os dados do manifesto saem por valor e os acessores emprestam os detalhes ou produzem o caminho solicitado. O item 613 já usa hex de core/foundation/identity via android/admission/digest. Conciliar essa identidade no destino, sem nova migração.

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

Conferir [a fila original](rodada_zephyr.md) e [o levantamento de sessão](revisao_zephyr_session.md). Os 21 originais incluem duas projeções já consolidadas em runtime.rs:82. O GitNexus atual confirma dois consumidores de capabilities, criação e reaplicação. A tabela mantém uma linha por origem e preserva a convergência em um único destino. Os demais 26 registros suplementares cobrem transições e compositor. Os contratos de orçamento e ciclo vêm de core/contracts/graphics e a escolha da sessão de core/app/graphics. O nível de pressão é consultado no host por current_pressure e adaptado por callback. O mixer em android/display/surface_flinger/app_layers/mixer/composition.rs:43 consulta o nível durante a composição. Em core/app/activity/binder_domain/direct/angle.rs:75,154 a sessão valida transições por componente.

A sessão possui o descritor, o orçamento base e oito estados. A mutação da tabela e do histórico do compositor exige empréstimo exclusivo. O portão atômico trata um cenário distinto, em que a conclusão pode concorrer com a liberação. Os consumidores diretos de InitGate encontrados na árvore são testes. A ausência de chamadas produtivas exige confirmar a superfície pública antes de considerar remoção. A média ponderada em compositor.rs:70 e o recuo em choose pertencem à política de composição da instância. Avaliar futuramente o custo de consultar a pressão por quadro. Nenhuma medição ou migração nova neste recorte.

## Execução

Em fefb1b58, o delta com o grafo 678366da limita-se aos três arquivos de assinatura em Android. [Rodada Execution](rodada_execution.md), fila Linux 481–615 e onze métodos suplementares. O caminho de invocação preserva a validação antecipada no runner e a validação local da chamada nativa para outras entradas. A declaração, o relatório de valores e a ponte assembly possuem contratos distintos. O arquivo mapeado sobrevive às chamadas e aos finalizadores. No caminho cooperativo as reservas são liberadas no retorno. A entrada em Bionic troca a pilha e não usa o epílogo cooperativo. A propriedade do processo e o uso da memória permanecem no executor. A seleção e a composição do fluxo ficam no Core.

O grafo encontrou dez chamadas externas de art_file_relro, três de executable_ranges, duas de aligned_copy e uma da inspeção de biblioteca inteira. As origens incluem lançamento, publicação de bibliotecas, serviços, sondagem de APK, formação de imagens e entrada de processo. A fonte confirma delegação do adaptador de arquivo a ELF e chamadas por closures na resolução de inicializadores. Os wrappers measure_window, measure_window_threads e measure_load existem para provas TLS com contratos diferentes de concorrência ou trecho medido. Verificar a superfície reexportada antes de eliminar fachada sem aresta. Hipóteses de custo ficam em [Execution](rodada_execution.md), incluindo consulta de segmentos em read_vaddr, varreduras de relocação por slot e consulta atual de proteções. Não alterar ordenação, autorização ou W^X.

### Leituras limitadas

runner/input.rs:43 read_file usa um descritor aberto, tamanho como indicação de capacidade, teto e erro TooLarge com tamanho observado. read_provider exige arquivo regular sem seguir link final e sem abertura bloqueante. read_limited abre a imagem principal. environment/container.rs:115 read traduz limites e falhas para a regra AET. O mecanismo comum é std::io::Read::take. Parecer convergente de Subsystems, Shared, Core, Interfaces e Platforms para manter políticas locais. O Core apontou variantes em activity/package_cache e visual/selection. O leitor administrativo controla também identidade do arquivo. Traces lê UTF-8. Shared possui limites internos de arquivo compactado e cálculo de digest sem retorno dos bytes. Preservar controle de limite exato, crescimento após consulta e um byte excedente.

### Origem de instalação

Interfaces apontou a repetição de PACKAGE_SOURCES de cli/natural/validation.rs em environment/manifest.rs:461. O intervalo é i32 de zero a cinco em ambos. A validação JSON, o padrão zero e a primeira chave restante ficam no manifesto, com diagnóstico de CLI no adaptador. Avaliar um único proprietário da constante junto ao coordenador. Controles propostos para ausente, limites inclusivos, -1, 6 e formato inválido.
