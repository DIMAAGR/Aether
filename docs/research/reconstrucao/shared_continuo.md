# AET-241 · Fronteiras de Shared

Base de leitura `2312598f`, grafo GitNexus `678366da` e edição integrada com Android. O delta entre os dois commits era vazio em `src/shared`. Este registro acompanha a [revisão por operação](rodada_shared.md), os [requisitos](requisitos.md), a [distribuição original](frentes_onda2.md) e o [inventário de decisões](indices/fase_shared.tsv). A numeração abaixo usa as linhas de Arquivos, contando o cabeçalho. A coluna de testes indica controles relacionados, sem alegar que foram executados nesta leitura.

## Reconciliação

O catálogo local entregou as duas filas e os repasses de Arquivos. O SHA-256 de cada objeto descompactado correspondeu ao catálogo. As linhas 51–159 de Arquivos estão também em Host. Seus 109 IDs foram comparados em ordem com o TSV e as 109 posições atuais foram verificadas na fonte, incluindo arquivo, linha, coluna e identificador. Nenhuma diferença. A fila de repasses de Arquivos não trazia `shared/`. A conferência de consumidores usa o grafo e a fonte em conjunto.

| Pasta em src/shared | Arquivos Rust | Originais | Manter | Mover | Pendentes |
|---|---:|---:|---:|---:|---:|
| raiz | 3 | 4 | 2 | 0 | 2 |
| algorithms | 3 | 14 | 14 | 0 | 0 |
| codecs | 6 | 58 | 58 | 0 | 0 |
| codecs/binary | 2 | 3 | 3 | 0 | 0 |
| codecs/zip | 4 | 30 | 29 | 1 | 0 |
| Total | 18 | 109 | 106 | 1 | 2 |

As quatro fachadas sem declaração de função preservam a visibilidade local. A fixture binária LZIP permanece intacta. Os 199 nós Function do grafo incluem entradas sem declaração Rust independente. A fonte após a transferência contém 179 declarações de função em Shared, das quais 108 pertencem à fila de Arquivos e 71 estão no suplemento. A transferência de um teste para Android e a criação do leitor de offset têm identidades próprias. Nenhum dos dois incrementa o total da fila.

## Reconciliação com a governança

O total da tabela refere-se exclusivamente a Arquivos. O [registro original de revisões](indices/revisoes.tsv) cobre outros 11 IDs de Shared. Cinco estão em Host e seis são os validadores em extraction.rs. Os 11 permanecem em Shared. A governança recebe assim **120 originais**, com 117 mantidos, um movido e dois pendentes. Há ainda **uma criação suplementar** em directory.rs 206, distinta da identidade original na mesma linha. O leitor do deslocamento é a extração do trecho genérico de leitura de cauda. A única sucessora da interpretação de APK é a função em signing/file.rs 5. O teste transferido não é uma nova operação produtiva.

Os dois caminhos de extração em memória partilham a admissão e as verificações de limite, progresso, tamanho e soma em extraction.rs 85–116 e 123–164. A função de diagnóstico comum só é chamada nas falhas. O caminho de arquivo em file.rs 108 delega ao leitor incremental em 190. O formato do erro de E/S e o estado persistente por leitura justificam conservar a adaptação local. A emissão hexadecimal em digest.rs 44 recebe o buffer de 38 e da fachada pública.

## Contratos e ciclo de vida

Os grupos abaixo complementam a razão e os consumidores por ID do TSV. Os codecs operam sob demanda em qualquer regime que os invoque. Nenhum deles escolhe QuickCore, Hybrid ou SystemServer, registra serviço QGK ou conserva estado global do runtime. Autoridade, identidade e supervisão ficam com os consumidores. O armazenamento de cada leitor pertence à instância e termina no descarte. Fatias emprestadas conservam o tempo de vida da entrada. Os callbacks continuam sob controle do chamador.

* **51–64.** CRC32 e Adler32 mantêm acumuladores distintos. O grafo atribui chamadas de Adler32 ao construtor CRC32 e a fonte distingue os tipos. A leitura limitada usa o contrato de `Read` e o intervalo fornecido pelo consumidor. A observação de custo em `core/app/activity/reuse.rs` delega o cálculo. O chamador decide se um resumo é aceitável. A representação de bytes em hexadecimal é compartilhável.
* **65–68.** Os leitores de largura fixa recebem a posição do chamador. ELF, AXML e ZIP continuam donos dos limites e da política de iteração. TAR e ZIP usam uma regra de componentes de caminho e traduzem o erro para o próprio domínio.
* **69–83.** O cursor e a pilha de recursão são locais ao documento. O teste de duplicidade de nomes pertence à sintaxe aceita. A saída da lista pertence a quem fornece a função de emissão. Não se introduz cache de documentos nem política do runtime no parser.
* **84–106.** A entrada conserva o primeiro erro até o ponto de verificação. O decodificador e os modelos pertencem ao membro. O leitor conserva a janela e publica bytes por `Read`. A fonte confirma `Input::new`, `RangeDecoder::new`, as três leituras de `array`, as duas variantes de árvore, a chamada de `symbol` e a transição entre membros. Aplica-se a [revisão LZIP](revisao_shared_codecs.md) com seus [controles](tdd_shared_codecs.md).
* **107–125.** O leitor TAR conserva posição, saldo e alinhamento até a próxima entrada. Os limites precedem a materialização de metadados. Terminação, soma e extensão PAX dependem do formato. Não há equivalência com a leitura de diretório central ZIP.
* **126–155.** Memória e arquivo partilham a análise estrutural. `Read`, conversão `From`, `Display` e callbacks de acesso ao diretório cobrem despachos que o grafo pode omitir. `directory_offset` de file.rs recebe uma cauda e usa `End::read` com retorno opcional. A nova leitura por arquivo mantém o contrato de erro anterior e evita acrescentar validações de admissão ao acesso pontual.
* **156–159.** O formato de três bits serve a `ObservedProtection` e `SegmentFlags` sem conhecer a política de memória. A espera por predicado usa prazo local exclusivamente nos testes. A execução em filho tem a pendência separada abaixo.

## Transferência APK

A linha 130, também Host 218, pertencia a `ZipArchive` em directory.rs. GitNexus encontrou dois chamadores diretos e um indireto. O único uso produtivo é `verified_signing_info_from_file`, em [Android signing](../../../src/subsystems/android/package/settings/signing/authentication.rs). O coordenador, Android, Shared e Interfaces/Platforms concordaram em levar o rodapé e o controle de tamanho do bloco para [signing/file.rs](../../../src/subsystems/android/package/settings/signing/file.rs). A identificação de um bloco APK é convenção Android e não exige serviço global nem recurso específico do host. Nenhum outro dono apresentou implementação equivalente.

A [leitura do EOCD](../../../src/shared/codecs/zip/directory.rs) usa o arquivo emprestado, sem avançar o cursor. Obtém o comprimento, lê uma única cauda limitada, converte o erro de formato e recusa offset além do comprimento. O chamador Android ainda verifica o mínimo de 24 bytes antes de subtrair, o marcador, a soma verificada, o intervalo e o limite antes de ler o bloco. A guarda keystore permanece. Não houve mudança de verificação criptográfica.

O piloto `R241-ZIP6` extrai as funções reais e usa rustc isolado. O recibo vermelho foi `run-20261230-195134.d4AWNjYq`. Android corrigiu também a extração de derive de ZipErrorKind no piloto. O recibo verde conjunto foi `run-20261230-195212.JGAruTp3`. Controles de offset zero com comentário, offset além do arquivo, bloco esperado, limite insuficiente e ZIP válido sem bloco. A execução nativa e a reconciliação do teste migrado cabem à coordenação.

## Conferência do grafo publicado

Na atualização de GitNexus em `fefb1b58`, a consulta de CALLS para funções em `src/shared` passou de 526 para 519 relações. Comparando tuplas de arquivo, método e chamador sem fixar linhas deslocadas, saíram dez relações e entraram três, todas ligadas à separação do bloco APK e de sua fixture. As três novas ligam a operação Android ao leitor do offset e este a `find_eocd` e `u32_at`. Na pasta Android o grafo reencontra os dois chamadores da operação transferida. O delta posterior consultado estava vazio nas duas pastas afetadas.

O cruzamento por arquivo, linha e nome de função encontra chamadas diretas para 86 originais ainda em Shared e caminhos de dois saltos para 77. O grafo não resolve todos os usos e pode atribuir uma aresta ao homônimo errado. A relação abaixo registra a conferência complementar para os 22 remanescentes sem chamada direta no grafo de Shared. O 109º original é a linha 130 transferida.

| Arquivos | Evidência na fonte |
|---|---|
| 55 | checksum.rs 93 e 119 instanciam Adler32. |
| 71 | json.rs 301 consome o acesso textual no teste de ida e volta. |
| 87, 92 | lzip.rs 410 cria Input. Linhas 136, 428 e 486 leem arrays de tamanho conhecido no decodificador, cabeçalho e trailer. |
| 96, 98–100 | lzip.rs 355–372 seleciona o comprimento e os bits de distância. A produção de saída na linha 542 chama o decodificador de símbolo. |
| 126, 129 | locale_config.rs 21 abre um ZIP em memória. Core usa a leitura pontual em neighbors/code.rs 116 e discovery.rs 179. |
| 131–133 | signing/mod.rs 66 e 136 usam a cauda. image.rs 101 enumera entradas e locale_config.rs 23 e 29 buscam por nome. |
| 134–135 | directory.rs 188 extrai o intervalo e 199 entrega o conteúdo por referência de método em Option::map. |
| 137–138 | directory.rs 39 e 42 e file.rs 47 e 61 interpretam o final e usam a leitura genérica. file.rs 216 interpreta uma cauda recebida. |
| 142, 152 | A conversão From em file.rs 19 atende a propagação de ZipError para io::Error. A implementação Display em mod.rs 152 atende a formatação por trait. |
| 150 | gapps/inventory.rs 175 usa o deslocamento da cauda. |
| 154–155 | directory.rs 154 e 160 classificam cabeçalho inválido. Linhas 131, 337 e 340 distinguem método, ZIP64 e múltiplos discos sem suporte. |

## Isolamento

Em 157 e 158, [testing.rs](../../../src/shared/testing.rs) dispara o próprio executável com teste exato e marcador de filho. `isolated_output` usa `platforms::process::sealed`, que prepara o fork e instala o tratamento de descritores do macOS antes de exec. A dependência existe sob `cfg(test)`. A tabela de produção não autoriza Shared a depender de Platforms. Nenhuma exceção explícita foi encontrada nas ADRs ou em RULES. O grafo atribuiu impacto crítico, dois chamadores diretos e 33 no segundo nível, incluindo o teste de publicação JIT.

Shared, Android e Platforms propuseram manter a preparação do filho em Platforms. O coordenador decidiu congelar a transferência porque [inventory.py](../../../tools/architecture/inventory.py) protege o arquivo nominalmente. Reavaliar na auditoria o enquadramento de testes, o análogo de integração em `tests/common/mod.rs` e a migração conjunta de consumidores. Exigir antes e depois os controles de PID, ambiente e descritores selados, sucesso, falha, saída e propagação de diagnóstico. Preservar `eventually` como espera por predicado independente.

## Hexadecimal

A linha 61 e a função de mesmo nome em `src/hosted.rs` montavam um vetor, chamavam `append_hex` e convertiam para String. O dono do mecanismo é Shared. A coordenação assumiu a ponte de biblioteca e a comparação com o diferencial. Os pares concordaram em preservar a API pública existente. O formato de endereço `0x` de largura variável no perfil de alocação de macOS tem outro contrato. O adaptador Android em reference_capture foi encaminhado ao dono. A localização do método 61 permanece, mesmo durante a reconciliação dos consumidores.

## Suplemento fora da fila

As identidades abaixo são posições da árvore após a transferência. Host acrescenta cinco operações à fila de Arquivos. A coluna de decisão distingue mecanismos, fixtures e controles. Os testes unitários ficam no módulo do contrato que exercitam. Helpers de fixture são descartados com cada teste. O arquivo ZIP de entrada é emprestado e os buffers temporários pertencem ao leitor ou ao teste.

| Posição sob src | Decisão e uso |
|---|---|
| `shared/algorithms/checksum.rs#92:15#adler32` | Manter conveniência Adler32 por fatia restrita aos testes de soma. |
| `shared/algorithms/checksum.rs#103:8#crc32_matches_check_value` | Manter teste de valor CRC32 de referência. |
| `shared/algorithms/checksum.rs#113:8#adler32_matches_reference_values` | Manter teste de valores de referência Adler32. |
| `shared/algorithms/digest.rs#23:15#parse_digest_hex` | Manter conversão de 64 dígitos em 32 bytes com recusa de entrada inválida. |
| `shared/algorithms/digest.rs#44:15#append_hex` | Host 201. Manter emissão de dois dígitos por byte no vetor recebido de digest_hex e da fachada. |
| `shared/algorithms/digest.rs#106:8#checks_length_and_last_byte` | Manter teste de limite e último byte do resumo. |
| `shared/algorithms/digest.rs#124:8#short_reads_and_errors` | Manter teste de leituras parciais e propagação de erro. |
| `shared/algorithms/digest.rs#127:16#read` | Manter fonte simulada para testar leituras parciais e erro. |
| `shared/algorithms/digest.rs#156:8#exact_hex_digest_round_trip` | Manter teste de conversão reversível dos 64 dígitos. |
| `shared/algorithms/digest.rs#176:8#raw_stream_and_text_keep_distinct_limit_and_io_errors` | Manter teste de distinção entre limite excedido e erro da origem. |
| `shared/algorithms/digest.rs#199:16#read` | Manter fonte simulada para testar propagação de falha na origem. |
| `shared/codecs/entry_path.rs#30:8#only_plain_relative_paths_pass` | Manter teste de recusa de componentes inseguros de caminho. |
| `shared/codecs/json.rs#257:15#write_quoted` | Manter emissão de texto escapado no buffer de quoted e dos consumidores de JSON. |
| `shared/codecs/json.rs#278:8#values_escapes_and_nesting_are_read_exactly` | Manter teste de escapes e profundidade aceita no JSON. |
| `shared/codecs/json.rs#307:8#malformed_ambiguous_and_deep_documents_are_refused` | Manter teste de recusa de ambiguidade e profundidade excessiva no JSON. |
| `shared/codecs/lzip.rs#662:12#shift` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#677:12#bit` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#694:12#tree` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#703:12#length` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#724:19#compress_run` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#795:19#compress` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#803:8#member` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#813:8#open` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#826:8#reference` | Manter na fixture de codificação LZIP, separada do decodificador de produção. |
| `shared/codecs/lzip.rs#848:8#a_stream_of_another_encoder_is_read_whole_in_any_piece` | Manter teste de interoperabilidade do leitor com codificador independente. |
| `shared/codecs/lzip.rs#861:8#a_small_dictionary_wraps` | Manter teste de retorno ao início do dicionário circular. |
| `shared/codecs/lzip.rs#871:8#every_cut_and_every_changed_byte_fails` | Manter teste de recusa de cortes e alterações em cada posição. |
| `shared/codecs/lzip.rs#895:8#noise_never_panics` | Manter teste de ausência de pânico em entradas de ruído. |
| `shared/codecs/lzip.rs#908:8#what_a_file_may_cost_is_bounded` | Manter teste de limites de recursos por fluxo LZIP. |
| `shared/codecs/tar.rs#363:8#header` | Manter no construtor e avaliador de cabeçalhos TAR dos testes. |
| `shared/codecs/tar.rs#374:8#seal` | Manter no construtor e avaliador de cabeçalhos TAR dos testes. |
| `shared/codecs/tar.rs#380:8#record` | Manter no construtor e avaliador de cabeçalhos TAR dos testes. |
| `shared/codecs/tar.rs#388:19#build` | Manter no construtor e avaliador de cabeçalhos TAR dos testes. |
| `shared/codecs/tar.rs#397:8#list` | Manter no construtor e avaliador de cabeçalhos TAR dos testes. |
| `shared/codecs/tar.rs#409:8#kind` | Manter no construtor e avaliador de cabeçalhos TAR dos testes. |
| `shared/codecs/tar.rs#414:8#files_directories_and_unread_content` | Manter teste de diretórios e descarte do conteúdo TAR pendente. |
| `shared/codecs/tar.rs#438:8#long_names_come_from_the_prefix_gnu_and_pax` | Manter teste de nomes longos por prefixo, GNU e PAX. |
| `shared/codecs/tar.rs#457:8#links_devices_and_sparse_files_are_refused` | Manter teste de recusa de links, dispositivos e arquivos esparsos. |
| `shared/codecs/tar.rs#476:8#paths_that_leave_the_folder_are_refused_in_every_form` | Manter teste de recusa de caminhos que escapam do diretório. |
| `shared/codecs/tar.rs#493:8#cuts_changes_and_ambiguity_are_refused` | Manter teste de recusa de cortes, alterações e ambiguidades TAR. |
| `shared/codecs/tar.rs#525:8#sizes_are_bounded_and_read_in_both_forms` | Manter teste de limites em tamanhos octais e binários. |
| `shared/codecs/utf8.rs#2:15#decode_lossy` | Manter substituição de UTF-8 inválido em consumidores que aceitam perda. TAR rejeita os mesmos erros. |
| `shared/codecs/utf8.rs#12:8#decoding_matches_the_standard_replacement_policy` | Manter teste de conformidade com a substituição UTF-8 da biblioteca padrão. |
| `shared/codecs/zip/directory.rs#206:19#directory_offset_from_file` | Criado em fefb1b58 para leitura genérica da posição do diretório. Chamado por Android signing. |
| `shared/codecs/zip/extraction.rs#9:4#corrupt` | Manter diagnóstico associado à entrada em memória. |
| `shared/codecs/zip/extraction.rs#14:4#within` | Manter recusa imediata se a inflação ultrapassa a saída declarada. |
| `shared/codecs/zip/extraction.rs#21:4#whole` | Manter conferência do comprimento final produzido. |
| `shared/codecs/zip/extraction.rs#32:4#intact` | Manter comparação da soma da entrada antes de concluir extração. |
| `shared/codecs/zip/extraction.rs#45:4#ended` | Manter validação de término do fluxo de inflação. |
| `shared/codecs/zip/extraction.rs#62:8#admitted` | Manter admissão de fatia emprestada e limite antes da extração. |
| `shared/codecs/zip/extraction.rs#79:19#read_stream` | Host 49. Manter entrega por callback e buffer limitado ao descompactar. |
| `shared/codecs/zip/extraction.rs#122:19#read` | Host 50. Manter Cow com empréstimo Stored e materialização Deflate. |
| `shared/codecs/zip/file.rs#93:19#read` | Host 890. Manter delegação ao leitor de arquivo com limite de saída. |
| `shared/codecs/zip/file.rs#190:8#read` | Host 893. Manter Read de entrada com controle incremental de saldo e CRC. |
| `shared/codecs/zip/file.rs#225:8#on_disk` | Manter na preparação e leitura das fixtures ZIP. |
| `shared/codecs/zip/file.rs#237:8#entries_are_read_in_pieces_with_their_sums` | Manter teste de somas durante leitura ZIP fracionada. |
| `shared/codecs/zip/file.rs#253:8#a_changed_byte_and_a_cut_file_fail` | Manter teste de recusa de alteração e truncamento do ZIP em disco. |
| `shared/codecs/zip/mod.rs#108:8#one_entry_is_read_from_a_file_alone` | Manter teste de leitura de uma entrada em arquivo sem materializar as demais. |
| `shared/codecs/zip/mod.rs#125:8#read_stream_matches_read_and_rejects_bad_crc_and_limits` | Manter teste de equivalência da leitura em fluxo, recusa de soma inválida e limites. |
| `shared/codecs/zip/mod.rs#147:19#build` | Manter na preparação e leitura das fixtures ZIP. |
| `shared/codecs/zip/mod.rs#197:8#kind` | Manter na preparação e leitura das fixtures ZIP. |
| `shared/codecs/zip/mod.rs#202:8#reads_stored_and_deflated_entries` | Manter teste de entradas Stored e Deflate. |
| `shared/codecs/zip/mod.rs#218:8#rejects_truncation_anywhere` | Manter teste de recusa de truncamento em qualquer posição. |
| `shared/codecs/zip/mod.rs#226:8#rejects_duplicate_names` | Manter teste de recusa de nomes repetidos. |
| `shared/codecs/zip/mod.rs#232:8#rejects_unsafe_paths` | Manter teste de recusa de caminhos ZIP inseguros. |
| `shared/codecs/zip/mod.rs#250:8#rejects_overlapping_entries` | Manter teste de recusa de intervalos ZIP sobrepostos. |
| `shared/codecs/zip/mod.rs#261:8#enforces_extraction_limit_and_crc` | Manter teste de limite de extração e conferência de CRC. |
| `shared/codecs/zip/mod.rs#286:8#stops_inflating_past_the_declared_size` | Manter teste de interrupção da inflação após tamanho declarado. |
| `shared/codecs/zip/mod.rs#302:8#rejects_unsupported_features` | Manter teste de recusa de recursos ZIP sem suporte. |
| `shared/codecs/zip/mod.rs#315:8#peek_streams_central_directory_across_64k_window` | Manter teste de leitura do diretório atravessando janela de 64 KiB. |
| `shared/codecs/zip/mod.rs#344:8#peek_stored_span_and_peek_match_for_stored_entry` | Manter teste de equivalência entre intervalo Stored e leitura pontual. |

## Auditoria e continuidade

A transferência foi publicada em `fefb1b58`. O novo método de signing está na linha 5, coluna 15, contada a partir de um como em `crc32` na linha 42. As duas visibilidades têm a mesma largura. A atualização do grafo e a verificação incremental das relações pertencem ao coordenador. Os testes do TSV são referências de cobertura. Não se iniciou bateria nem otimização. As oportunidades são hipóteses de medição.

O catálogo do Context Mode demorou a responder. A leitura por prefixo de diretório não encontrou fonte e a consulta com o caminho completo localizou o método. O servidor local stdio permitiu processar catálogo, controles e originais por `ctx_execute` com arquivo. A entrada do mantenedor fora da árvore foi lida diretamente. Os demais acessos diretos foram recortes de edição e conferência de imports pelo roteador daily. O grafo forneceu relações, impacto e possíveis homônimos. A consulta por nomes não foi tratada como prova de equivalência. Nenhuma reindexação local concorrente.
