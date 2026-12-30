# AET-241 · Shared nas filas Arquivos e Host

## Cruzamento da pasta em `7f4b1b22`

Nos originais descompactados e conferidos com os hashes do catálogo, 114 registros de `wave1/host.queue.tsv` (37–50, 200–223 e 826–901) e 109 de `wave2/arquivos.queue.tsv` (51–159) pertencem a `src/shared`. Os 109 reaparecem em Host. A chave histórica combina arquivo, método e posição. Os itens 462–468 de Arquivos pertencem a `subsystems/linux/descriptors/volume/shared`. Os 18 arquivos de shared têm 179 declarações fn, das quais 36 marcadas com test. Quatro fachadas não declaram funções. O GitNexus contou 198 símbolos Function, incluindo funções locais atribuídas a closures.

Nos itens 51–67 abaixo, a sequência de IDs Host é 826–830, 200, 831–837, 202, 838–840. Em nova consulta, G mudou de 42 para 43 em 58 e de 3 para 2 em 59. Não transportar a lista antiga de consumidores sem reconciliação. G conta funções chamadoras distintas, incluindo testes. Zero não prova desuso. O custo descreve o trabalho por chamada, sem estimar duração ou volume observado. O recibo focal `cMbaqKHD` de `cargo test --features keystore,telemetry --lib shared::` teve saída 0 segundo o coordenador. Não demonstra cobertura de cada método.

## 68–83 · Caminhos e JSON

[entry_path.rs](../../../src/shared/codecs/entry_path.rs) e [json.rs](../../../src/shared/codecs/json.rs). N mede bytes do trecho e K conta os elementos do contêiner atual. Manter o cursor sequencial e as regras do formato em shared. Não há política do Core ou exposição ao Settings nos leitores. Evitar logs e relógios por token. Medir por documento no consumidor se o custo de alocação justificar uma prova. O impacto ascendente de 68 foi 2, 2, 4 e o de 69 foi 1, 1, 1 nas três profundidades.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| 68 / 203 | `unsafe_reason` 5 | 2 | Por caminho, O(N). Manter um único contrato de componentes para TAR e ZIP, incluindo barra final. |
| 69 / 841 | `distinct` 10 | 1 | Por objeto, constante até INLINE_NAMES. Acima disso ordena K referências, O(K log K) comparações e O(K) espaço. Preservar a ordem dos campos originais. |
| 70 / 842 | `parse` 31 | 1 | Por documento, valida UTF-8 e consumo integral. O(N) mais custo dos objetos. Não aceitar sufixos durante uma simplificação. |
| 71 / 843 | `text` 39 | 0 | Por acesso, devolve referência em O(1) somente para string. Evitar cópia. |
| 72 / 844 | `peek` 53 | 4 | Por inspeção, O(1) sem avançar. Necessário para decidir o próximo token. |
| 73 / 845 | `space` 57 | 3 | Por separação, O(N) nos espaços percorridos. Cursor compartilhado evita reler prefixos. |
| 74 / 846 | `take` 63 | 4 | Por delimitador, O(1). Manter avanço condicionado à correspondência. |
| 75 / 37 | `value` 67 | 1 | Por nó, despacho limitado pela profundidade. Para objetos pequenos compara os primeiros nomes durante a leitura. Para maiores, 69 verifica o conjunto completo. |
| 76 / 38 | `list` 116 | 1 | Por lista ou objeto, O(K) mais leitura dos elementos. Compartilhar a sintaxe de separadores e fechamento. |
| 77 / 847 | `digits` 137 | 1 | Por sequência de dígitos, O(N). Manter a exigência de ao menos um dígito. |
| 78 / 204 | `number` 145 | 1 | Por número, O(N) com cópia textual. Preservar expoente, fração e regra de zeros iniciais sem converter em float. |
| 79 / 205 | `string` 165 | 1 | Por string, O(N). Copiar trechos literais contíguos e interpretar escapes separadamente. |
| 80 / 206 | `unit` 200 | 1 | Por unidade escapada, quatro dígitos hexadecimais. Custo constante e cursor único. |
| 81 / 207 | `unicode` 212 | 1 | Por escape Unicode, uma ou duas unidades. Preservar a combinação de substitutos válidos. |
| 82 / 208 | `write_array` 232 | 2 | Por sequência emitida, O(K) mais callback. Reusar a saída do chamador e manter ordem. |
| 83 / 39 | `quoted` 250 | 3 | Por texto emitido, O(N) e espaço proporcional à saída. Escapes podem exceder a reserva inicial. Medir antes de adicionar uma passagem de contagem. |

Controles locais em entry_path:30 e json:273,302 verificam componentes, escapes, aninhamento e recusa de documentos ambíguos. O leitor trabalha sobre UTF-8 válido. A substituição de sequências inválidas de `utf8.rs` atende a outro contrato.

## Plano focal · Host 50, ZIP em memória

Em [extraction.rs](../../../src/shared/codecs/zip/extraction.rs), `ZipArchive::read` chama `admitted` antes de reservar a saída Deflate. No retorno de sucesso, o tamanho declarado é no máximo o limite. Para inteiros u64 sem sinal, triplicar com saturação nunca diminui o valor. Consequentemente, o máximo com o valor original e o mínimo final com o limite não mudam a capacidade calculada. A redução afeta somente essa expressão. Não alterar admissão, crescimento, leitura Stored, descompressão, verificação de tamanho, CRC ou diagnóstico. Nenhum ganho de tempo é presumido.

Provar em Rust a igualdade entre a expressão extraída da fonte e a referência anterior sobre combinações admitidas, incluindo 0, limites de bloco, transição de saturação e u64::MAX. Exigir a simplificação estrutural separadamente. Depois rodar os controles nativos ZIP com keystore e telemetry, inclusive recusa por tamanho, CRC e fluxo. Reversão local pela reposição da expressão original. GitNexus informa zero chamadores resolvidos e 82 locais com receptor de `read` indeterminado no índice. A chamada em directory.rs:308 é um consumidor confirmado na fonte.

## 84–106 · LZIP

[lzip.rs](../../../src/shared/codecs/lzip.rs) mantém entrada, modelos e janela por leitor. N representa bytes, B bits do campo e M o custo de preparar modelos. A ordem dos símbolos depende do estado anterior. Concorrência entre leitores independentes precisa considerar cada dicionário. Sem despacho do Core, opção administrativa, relógio ou log por símbolo. Se houver uma medição, separar bytes de entrada, saída, tamanho da janela e tempo por membro.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| 84 / 848 | `corrupt` 41 | 5 | Somente em falha, custo da mensagem. Manter diagnóstico de formato. |
| 85 / 849 | `truncated` 45 | 1 | Somente em fim inesperado, mensagem fixa. Distinguir da conclusão de um membro. |
| 86 / 850 | `over` 49 | 2 | Por recusa de limite, custo da mensagem. Não fundir com uma falha de leitura. |
| 87 / 851 | `new` 65 | 0 | Input por origem, inicialização do buffer fixo e cursores. Reusar durante o fluxo. |
| 88 / 209 | `fill` 77 | 3 | Quando esgota o buffer, O(N) por recarga mais eventuais interrupções. Preservar repetição de Interrupted. |
| 89 / 852 | `byte` 90 | 4 | Por byte, O(1) no buffer. Isolar o caminho de recarga de 90. |
| 90 / 853 | `slow_byte` 101 | 1 | Por falta de byte, recarga ou falha pendente. Preservar a primeira falha até 91. |
| 91 / 854 | `check` 118 | 3 | Em ponto de controle, O(1) para consumir o erro pendente. |
| 92 / 855 | `array` 122 | 0 | Por campo de tamanho fixo, O(N) no campo. Reusar o cursor da entrada. |
| 93 / 856 | `new` 135 | 7 | RangeDecoder por membro, inicialização de tamanho constante sobre a entrada. |
| 94 / 857 | `normalize` 147 | 2 | Por renormalização, atualização de registradores e eventual byte. Reuso por 95 e 96. |
| 95 / 858 | `bit` 155 | 3 | Por bit modelado, custo constante amortizado com atualização de probabilidade. |
| 96 / 210 | `direct` 171 | 0 | Por sequência direta, O(B). Preservar a ausência de modelo nesse caminho. |
| 97 / 211 | `tree` 187 | 1 | Por árvore, O(B) em ordem direta. O índice depende do bit anterior. |
| 98 / 212 | `reverse` 200 | 0 | Por árvore invertida, O(B). A ordem do resultado difere de 97. |
| 99 / 859 | `decode` 226 | 0 | Por comprimento, número de níveis limitado pelo formato. Compartilhar os leitores de árvore. |
| 100 / 40 | `symbol` 301 | 0 | Por símbolo, custo dos campos lidos. Manter o estado do membro e a distinção entre literal e cópia. |
| 101 / 860 | `new` 408 | 2 | LzipReader por origem, preparar limites e estado inicial. Adiar abertura a 102. |
| 102 / 213 | `open_member` 423 | 1 | Por membro, cabeçalho e O(M) de modelos. Aproveitar os modelos disponíveis e respeitar o limite de dicionário. |
| 103 / 214 | `close_member` 477 | 1 | Por fim de membro, trailer fixo e verificações do estado acumulado. Não reler a saída. |
| 104 / 41 | `produce` 506 | 1 | Por lote de saída, O(N) mais eventual ampliação da janela. Preservar cópias sobrepostas e cursor circular. |
| 105 / 215 | `advance` 592 | 1 | Por solicitação, custo de 104 e possíveis transições de membro. Conservar a sondagem do byte excedente e o limite de razão. |
| 106 / 861 | `read` 623 | 1 | Por chamada Read, delegar o progresso a 105. Evitar uma segunda implementação da máquina de estados. |

Funções de fixture em 662, 677, 694 e 703 geram bits, árvore e comprimento do codificador de teste. Em 724, 795, 803 e 813 montam sequências, membros e leitor. Em 826 fornecem a referência. Manter esses auxiliares sob cfg(test), separados do custo de produção. Controles 848, 861, 871, 895 e 908 cobrem fragmentação, janela, cortes e alterações, ruído e limites.

## 107–125 · TAR

[tar.rs](../../../src/shared/codecs/tar.rs) processa o fluxo sequencial por entrada. N mede os bytes do campo ou da parte consumida. Manter o estado no leitor, sem roteamento no Core, configuração no Settings ou concorrência sobre o cursor. Não há log nem relógio por bloco. Uma medição no consumidor deve distinguir conteúdo solicitado, conteúdo descartado e metadados.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| 107 / 862 | `malformed` 14 | 8 | Por erro de formato, custo da mensagem. Manter classificação local. |
| 108 / 863 | `refused` 18 | 3 | Por recurso recusado, custo da mensagem. Preservar distinção em relação a 107. |
| 109 / 864 | `escapes` 23 | 2 | Por caminho recusado, custo da mensagem. Reusar 68 para componentes. |
| 110 / 865 | `truncated` 27 | 2 | Em fim antecipado, mensagem fixa e custo constante. |
| 111 / 866 | `new` 52 | 8 | Por origem, O(1). Inicializar limite de entradas e estado sem ler tudo. |
| 112 / 42 | `next_entry` 66 | 3 | Por entrada, custo de descarte, cabeçalhos e metadados até o próximo conteúdo. Manter precedência dos nomes. |
| 113 / 216 | `entry` 124 | 1 | Por entrada efetiva, O(N) no nome. Manter classificação do tipo e preparação da leitura. |
| 114 / 867 | `content` 161 | 2 | Por conteúdo, O(1) para tamanho restante e alinhamento. Não materializar os dados. |
| 115 / 868 | `metadata` 166 | 1 | Por metadado aceito, O(N) de leitura e memória. Conservar o limite anterior à leitura. |
| 116 / 43 | `skip` 176 | 1 | Quando há conteúdo ou alinhamento pendente, O(N) com buffer limitado. Necessário para a posição do próximo cabeçalho. |
| 117 / 44 | `header` 192 | 1 | Por cabeçalho de bloco fixo e O(N) na cauda final. Não interromper a verificação na primeira sequência de zeros. |
| 118 / 869 | `read` 221 | 1 | Por leitura, até o menor valor entre espaço e saldo. Manter o contrato Read. |
| 119 / 870 | `fill` 235 | 2 | Por intervalo exato, O(N). Traduzir truncamento sem perder demais erros de E/S. |
| 120 / 871 | `cut` 246 | 3 | Por campo, O(N) até o terminador. Devolver fatia. |
| 121 / 872 | `text` 250 | 2 | Por campo textual, O(N) para validar UTF-8 sem cópia. Manter rejeição em vez de substituição. |
| 122 / 873 | `check_sum` 254 | 1 | Por cabeçalho fixo, uma soma com tratamento especial do próprio campo. Preservar regra TAR. |
| 123 / 874 | `header_name` 266 | 1 | Por nome básico, O(N) para reunir prefixo e nome. Separar extensões de 112. |
| 124 / 217 | `number` 286 | 2 | Por campo numérico, O(N). Representações octal e binária exigem caminhos distintos. |
| 125 / 45 | `parse` 316 | 1 | Por extensão PAX, O(N) nos registros e armazenamento dos valores necessários. Conservar a distinção entre ausência e repetição. |

As fixtures em 363, 374 e 380 preparam cabeçalho, soma e registro PAX. Em 388, 397 e 409 montam arquivos, enumeram resultados e classificam erros. Controles 414, 438, 457, 476, 493 e 525 exercitam descarte, nomes longos, tipos, componentes, truncamento e tamanhos. Não transportar construção de arquivos de teste para o leitor.

### Piloto e resultado local

O primeiro piloto compilou a expressão real sobre u64. Recibo `3hKj8RZe`, saída 1, com 1.470 igualdades e três chamadas min/max. A falha foi exclusivamente a contagem estrutural. Após remover os dois limites redundantes, `dAA2LbAW`, saída 0, repetiu as 1.470 igualdades e contou uma chamada. O [piloto persistido](../../../tests/reconstrucao/shared_zip_reservation.py) passou em `4Fjp5gxq` com `python3 -B -m unittest tests.reconstrucao.shared_zip_reservation.SharedZipReservation.test_initial_capacity`. O teste mede a expressão sem alocar os tamanhos simulados. As amostras cobrem a fronteira da multiplicação saturada. A equivalência geral decorre das duas desigualdades acima. Não há conclusão sobre instruções geradas ou desempenho. GitNexus detect_changes reconheceu a alteração em ZipArchive. O teste de mod.rs:125 também usa a leitura completa e a incremental.

## 126–141 · Diretório ZIP

[directory.rs](../../../src/shared/codecs/zip/directory.rs). D representa bytes do diretório, K entradas, N bytes do campo ou da entrada. A busca pontual lê uma janela e a leitura completa produz um índice de entradas na ordem original. Manter as duas rotas. O custo de E/S depende do arquivo e do número de cabeçalhos. Evitar log e relógio por entrada, medir no consumidor por arquivo. A ordem é necessária para o cursor e para os diagnósticos.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| 126 / 875 | `parse` 37 | 0 | Por fatia ZIP, localiza o fim e reusa 138 com acesso local à memória. Manter empréstimo dos bytes. |
| 127 / 46 | `preview` 56 | 2 | Por consulta pontual, até O(D) com janela limitada e leitura local da entrada. Não montar o diretório inteiro. |
| 128 / 876 | `peek_stored_span` 182 | 1 | Por consulta Stored, custo de 127 e 134. Evitar materializar os bytes quando basta um intervalo. |
| 129 / 877 | `peek` 193 | 0 | Por consulta com conteúdo, custo de 127 e 135. Distinguir ausência e erro. |
| 130 / 218 | `apk_sig_block_from_file` 206 | 2 | Por consulta ao bloco APK, varrer cauda limitada e ler o bloco indicado. Preservar limites antes da leitura. |
| 131 / 878 | `trailing_data` 240 | 0 | Por consulta de cauda, O(K) para obter o fim dos dados. Não guardar outro índice sem frequência observada. |
| 132 / 879 | `entries` 250 | 0 | Por enumeração, fatia emprestada em O(1). |
| 133 / 880 | `find` 254 | 0 | Por nome, até K comparações. Manter busca linear até demonstrar procura repetida no mesmo arquivo. |
| 134 / 881 | `stored_span` 263 | 0 | Por prévia, O(1) para testar o método e os tamanhos. Devolver posição sem E/S adicional. |
| 135 / 882 | `read` 282 | 0 | Por entrada, ler conteúdo comprimido e produzir a saída. Manter CRC de Stored e reuso da extração em memória. |
| 136 / 219 | `find_eocd` 316 | 5 | Por arquivo, varrer em sentido reverso a cauda limitada pelo comentário. Reusar em disco e memória. |
| 137 / 883 | `read` 344 | 0 | End por registro final, campos fixos em O(1). Manter posição absoluta para ambas as origens. |
| 138 / 47 | `read_directory` 377 | 0 | Por diretório, O(D) esperado na leitura e no conjunto de nomes, mais 141. Manter callbacks de acesso local. A chamada genérica em file.rs:61 não aparece em G. |
| 139 / 220 | `parse_central` 408 | 1 | Por entrada, custo do nome e do cabeçalho local. Manter uma única interpretação para disco e memória. |
| 140 / 884 | `validate_name` 524 | 1 | Por nome, O(N) para UTF-8 e componentes. Reusar 68 e preservar o índice no diagnóstico. |
| 141 / 48 | `check_overlaps` 541 | 1 | Por diretório ordenado, O(K) sem vetor auxiliar. Caso contrário, ordenar intervalos em O(K log K) e espaço O(K). Manter a ordem original das entradas. |

## Leituras exclusivas da fila Host e auxiliares atuais

Apenas Host inclui 201, 49, 50, 890 e 893. Os dois métodos de extração mudaram de linha, e os auxiliares abaixo discriminam o que passou a ser compartilhado. Nos fluxos com callback, preservar o momento da entrega e do erro final. A entrada integral usa Cow ou Vec conforme a origem.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| — / 201 | `append_hex` digest.rs 35 → 44 | 3 | Por fatia de D bytes, anexa 2D dígitos ao buffer do consumidor. Manter a reutilização em 61. |
| — / 49 | `read_stream` extraction.rs 13 → 79 | 0 | Por entrada, O(N) na saída mais custo da inflação. Manter callback e buffer de 64 KiB para Deflate sem exigir vetor integral. |
| — / 50 | `read` extraction.rs 114 → 122 | 0 | Por entrada em memória, Stored empresta e Deflate materializa. Ver piloto da capacidade inicial. Manter validação integral. |
| — / 890 | `read` file.rs 93 | 3 | Por entrada em disco, O(N) de saída e memória. Delegar a EntryReader após conferir o limite. |
| — / 893 | `read` file.rs 190 | 0 | Por trecho lido, O(N) para contar e atualizar CRC. Conferir tamanho final e soma ao chegar ao fim. Despacho por Read. |

[extraction.rs](../../../src/shared/codecs/zip/extraction.rs) contém mais seis funções. Em 9, `corrupt` formata o nome somente em falha. Em 14, `within` verifica cada lote produzido em O(1). Em 21, `whole` exige igualdade no final. Em 32, `intact` compara o CRC acumulado em O(1). Em 45, `ended` classifica cada passo e exige progresso ou conclusão. Em 62, `admitted` confere o limite e devolve fatia sem cópia. Preservar essas verificações comuns a 49 e 50, evitando uma segunda interpretação dos erros.

## 142–155 · Arquivo ZIP e diagnósticos

[file.rs](../../../src/shared/codecs/zip/file.rs) usa posições explícitas e estado por leitor. [mod.rs](../../../src/shared/codecs/zip/mod.rs) fornece o tipo de erro e sua apresentação. Manter a extração sequencial de uma entrada comprimida. Não introduzir trabalho concorrente ou um registro de serviços no Core. Se necessário, medir por entrada as leituras posicionais e o tempo de descompressão. Evitar instrumentação por passo.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| 142 / 885 | `from` 19 | 0 | Por erro, adaptar ZipError a io::Error. Preservar a classe observável pelo leitor. |
| 143 / 886 | `open` 41 | 1 | Por arquivo, ler cauda limitada e diretório de D bytes, mais 138. Manter o limite anterior à alocação. |
| 144 / 887 | `entries` 65 | 2 | Por consulta, O(1) para emprestar a fatia. A estrutura em disco tem dono próprio. |
| 145 / 888 | `find` 69 | 3 | Por busca, até K comparações, como 133. A expressão iter().find é local a cada proprietário. Não criar índice sem medição. |
| 146 / 889 | `reader` 75 | 2 | Por entrada, iniciar cursor e CRC locais e preparar o estado de inflação quando aplicável. Não carregar toda a saída. |
| 147 / 891 | `corrupt` 132 | 2 | Por falha, formatar o nome e a causa no tipo de erro de E/S. Manter distinto do erro ZIP em memória. |
| 148 / 892 | `raw` 141 | 1 | Por trecho, leitura posicional limitada ao saldo. Atualizar posição e bytes restantes sem cursor global. |
| 149 / 221 | `advance` 159 | 1 | Por lote de saída, usar leitura direta ou etapas de inflação até progresso. Manter buffer persistente no leitor. |
| 150 / 894 | `directory_offset` 214 | 0 | Por cauda fornecida, custo de 136 e interpretação do deslocamento. Reusar o localizador comum. |
| 151 / 895 | `new` 45 | 7 | Por erro, receber mensagem convertível em String. Preservar a possibilidade de mover texto pronto. |
| 152 / 896 | `fmt` 54 | 0 | Por apresentação, O(N) no texto. Escrever diretamente no formatador. |
| 153 / 897 | `truncated` 59 | 4 | Em truncamento, encaminhar a 151 com classe específica. Sem log interno. |
| 154 / 898 | `malformed` 63 | 0 | Em formato inválido, encaminhar a 151 com classe distinta. Preservar os diagnósticos existentes. |
| 155 / 899 | `unsupported` 67 | 0 | Em recurso sem suporte, encaminhar a 151. Não equiparar a truncamento. |

Fixtures em file.rs:225 e mod.rs:147,197 preparam o arquivo, constroem ZIP e classificam erros. Em file.rs:237,253 os controles exercitam fragmentação, somas, alterações e corte. Em mod.rs:108,125,202,218,226,232,250,261,286,302,316,350,379 exercitam leitura pontual e integral, fluxo, limites, caminhos, duplicação, sobreposição, bloco APK e mudança de janela. Os casos em 316 e 379 dependem de keystore.

## 156–159 · Apresentação e suporte de testes

[protection_display.rs](../../../src/shared/protection_display.rs) e [testing.rs](../../../src/shared/testing.rs) separam apresentação de política e execução isolada de testes. O impacto ascendente de 159 foi de 13 e 1 nós nas duas primeiras profundidades. A espera observa um recurso externo. Não remover a pausa ou assumir que o fechamento é instantâneo.

| Arquivos / Host | Método e linha atual | G | Frequência, custo e decisão |
|---|---|---:|---|
| 156 / 900 | `text` 7 | 2 | Por apresentação, O(1) para escolher entre oito rótulos estáticos. Manter como texto puro sem política de memória ou log. |
| 157 / 901 | `isolated` 11 | 33 | Por teste isolado, delegar a captura a 158 e avaliar o resultado. Preservar a saída para diagnóstico de falhas. |
| 158 / 222 | `isolated_output` 29 | 2 | Por caso pai, custo de formar o nome, executar o processo e capturar sua saída. No filho executar o corpo uma vez. Não duplicar o lançamento nos consumidores. |
| 159 / 223 | `eventually` 53 | 13 | Por espera, testar até sucesso ou prazo de cinco segundos com pausas de um milissegundo. Custo depende do predicado e do escalonamento. Manter Instant e evitar log por tentativa. |

## Diferença entre a pasta e as filas

Das 179 declarações, 114 correspondem a itens de Host. As 65 restantes se distribuem em 36 testes, 20 auxiliares de testes, seis auxiliares de extração descritos acima e três funções adicionais. As funções locais de teste `read` em digest.rs:127,199 simulam respostas da origem a cada chamada, sem custo no runtime. Somadas às nove fixtures LZIP, seis TAR e três ZIP, totalizam os 20 auxiliares. Testes de acumuladores em checksum.rs:103,113 e de resumo em digest.rs:106,124,156,176 completam os controles desses contratos.

| Função adicional | G | Frequência, custo e decisão |
|---|---:|---|
| `adler32` checksum.rs:92 | 2 | Exclusiva de teste, uma passagem por fatia via 55–57. Manter conveniência restrita a testes. |
| `parse_digest_hex` digest.rs:23 | 3 | Em teste ou keystore, ler exatamente 64 dígitos para 32 bytes ou recusar. Custo limitado. Manter distinta da emissão de texto. |
| `decode_lossy` [utf8.rs:2](../../../src/shared/codecs/utf8.rs) | 3 | Por vetor, O(N). Em UTF-8 válido reusa a alocação. Caso contrário aplica a política padrão de substituição. Manter controle em utf8.rs:12. Impacto de 3, 6 e 5 nós. |

As quatro fachadas sem fn são os módulos raiz, algorithms, codecs e binary. Não há capacidade configurável nova para Settings. Nenhuma rota justifica migração ao Core nesta rodada. O recibo incremental, a confirmação dos consumidores na revisão entregue e a revisão independente continuam separados do cruzamento de nomes e dos testes focais.

## Conferência funcional e validação

O cruzamento por nome e posição atual no Context Mode confirmou 114 linhas Host e 109 Arquivos, sem faltantes nas duas filas. Uma primeira correspondência de 141 apontou para a closure local da linha 525. A correção para `check_overlaps` na linha 541 foi conferida na fonte. As 65 declarações adicionais incluem 36 testes considerando também o atributo condicional entre test e fn em zip/mod.rs:379. Aos 18 arquivos Rust soma-se a fixture `codecs/lzip_reference.lzma1`, de 5.253 bytes. Seu hash coincide com [o registro anterior](restantes_core.md). A conferência do hash confirma o insumo. A execução do leitor aparece separadamente no teste LZIP.

| Recibo | Resultado focal | Limite |
|---|---|---|
| `cMbaqKHD` | Antes da edição, 36 casos de shared aprovados, incluindo 5 LZIP. O seletor retornou também 12 de subsystems. | Não contar os 48 como casos da pasta. |
| `k5u3D5su` | Sete pilotos aprovados no conjunto do coordenador. O de reserva verificou 1.470 combinações. | Uma prova desta frente, sem medição de latência. |
| `rDcOzSFx` | Após a alteração, os 15 testes de shared no recorte ZIP passaram. Os outros 47 são de platforms e subsystems. | Reexecução focal. Não somar ao total de testes únicos. |

O [estudo anterior](restantes_core.md) mantém questões de fronteira que a simplificação da reserva não resolve. Em TAR e ZIP, política do destino, colisões de nomes no hospedeiro, orçamento agregado e descarte de resultados parciais em erro tardio cabem ao consumidor. O leitor incremental pode entregar bytes antes da verificação final. Preservar o controle do consumidor ao comparar esse caminho com a leitura integral. O reuso dos modelos LZIP já tem [pilotos próprios](tdd_shared_codecs.md). A leitura por callback e a leitura integral de ZIP agora compartilham as funções de admissão, avanço e conclusão de etapas em extraction.rs, preservando estratégias distintas de saída.

**Proposta transversal pendente para 130.** O grafo apontou dois chamadores diretos e mais um por nível nas duas profundidades seguintes. A fonte confirmou o único consumidor de produção em [authentication.rs:97](../../../src/subsystems/android/package/settings/signing/authentication.rs#L97) e o teste em zip/mod.rs:316. Mover a interpretação específica do bloco APK para package exigiria alterar o consumidor, a exposição da localização do diretório e os testes. Antes de uma mudança conjunta, preservar os controles de ausência, tamanho máximo, leituras posicionais e propagação de erro. A responsabilidade de interpretar o pacote é do subsistema Android. Não criar uma autoridade do Core para esse formato. Nenhuma alteração foi feita nesse contrato.

**Dependências do lote.** Reconciliar o recibo de relações na revisão atualizada, os consumidores históricos e as perguntas do relatório incremental. Submeter as decisões à revisão independente. A validação integrada e a regressão M00 continuam reservadas ao lote autorizado. As evidências focais não fecham a AET-241.

## Reavaliação dos consumidores anteriores

Para 59, a fonte atual confirma os dois consumidores de produção mostrados pelo grafo, `digest_open_apk` em apk_input.rs:59 e `commit_session` em package_installer.rs:954. O teste de digest.rs:183 é um terceiro local explícito. O registro de 51–64 abaixo descreve o recorte histórico anterior, inclusive os nomes que deixaram de chamar diretamente o método. Em 102 o impacto ascendente foi de um nó por nível até a terceira profundidade. Em 112, três diretos e dois indiretos. Em 138 não houve chamador resolvido apesar da chamada genérica confirmada na fonte. Não inferir ausência de uso a partir do grafo.

## 65–67 · Leitores little-endian

Base `31ba87f8`. A fila `wave2/arquivos.queue.tsv` (SHA-256 conferido, prefixo `07df94128cbf`) coincide com [little_endian.rs](../../../src/shared/codecs/binary/little_endian.rs) nas três linhas. O item 68 já pertence a outro arquivo. O grafo `fb786bdd` está dois commits atrás. Nenhum dos cinco arquivos Rust alterados cita esses leitores ou o módulo e o diff Rust não contém os identificadores. Reconfirmar as relações no recibo atualizado antes do fechamento.

Cada ocorrência textual em `src` conta uma expressão de chamada explícita, exceto as definições. Inclui testes e não mede frequência dinâmica. O impacto apresenta os nós por profundidade ascendente no GitNexus com testes, iniciando nos chamadores diretos. Um chamador pode ler vários campos.

| ID | Método e linha | Expressões / arquivos | Impacto 1 / 2 / 3 | Frequência, custo e decisão |
|---|---|---|---|---|
| 65 | u16_at 4 | 46 / 8 | 20 / 21 / 25 | Uma leitura de 2 bytes por campo, O(1). Em ZIP, directory.rs:107 lê comprimentos por deslocamento. Manter a largura e deixar a conversão para usize no consumidor. |
| 66 | u32_at 8 | 67 / 10 | 34 / 26 / 24 | Uma leitura de 4 bytes por campo, O(1). Em directory.rs:72 os dois acessos recuperam tamanho e início em posições diferentes. Preservar ambos e reutilizar o leitor em AXML (axml.rs:143). |
| 67 | u64_at 12 | 31 / 5 | 10 / 11 / 12 | Uma leitura de 8 bytes por campo, O(1). Em aligned.rs:38 e 43 há um deslocamento da tabela ELF e uma leitura de alinhamento por segmento elegível visitado. Manter a política de iteração no leitor ELF. |

Os três métodos trabalham em fatias previamente verificadas pelo chamador. Cada um converte uma largura fixa sem alocação de heap. A estrutura repetida seleciona tipos de retorno diferentes. Manter as funções em shared, sem despacho, estado compartilhado, serviço no Core ou configuração no Settings. Não há trabalho independente suficiente dentro de uma leitura para introduzir paralelismo. Nenhuma delas emite logs ou mede tempo. Caso surja uma hipótese de custo, medir o parser por documento e contar campos fora da leitura individual.

Não foi identificada mudança funcional para TDD nesta etapa. Qualquer consolidação futura deve primeiro provar a leitura em deslocamento não nulo, bytes assimétricos e campo encerrado no último byte, além de preservar nos consumidores a recusa de entradas truncadas antes da leitura. Não há resultado de execução ou revisão independente atribuído a esta seção.

## 51–64 · Acumuladores e representação de resumos

Revisão funcional em `0838045c`. A fila local `wave2/arquivos.queue.tsv` foi lida após conferir o conteúdo descompactado com o hash do catálogo. Os IDs seguem a ordem original. Em [checksum.rs](../../../src/shared/algorithms/checksum.rs) as linhas coincidem. Em [digest.rs](../../../src/shared/algorithms/digest.rs), os itens 60–64 passaram de 20, 27, 46, 54 e 67 para 17, 36, 55, 63 e 76. O vínculo usa arquivo, tipo e nome.

## Frequência e custo por operação

G conta chamadores distintos por arestas CALLS do GitNexus, incluindo testes. A frequência é condicional ao uso pelo consumidor. N representa bytes processados, D bytes a representar e K textos candidatos. Tempos e frequências em produção permanecem sem medição.

| ID | Método e linha atual | G | Frequência e custo | Reuso e decisão |
|---|---|---:|---|---|
| 51 | Crc32::new 28 | 4 | Uma vez por acumulador, constante | Manter inicialização local inclusive nos fluxos ZIP e LZIP |
| 52 | Crc32::update 31 | 6 | Por trecho, N consultas à tabela constante de 256 entradas | O estado anterior alimenta o próximo byte. Reusar o mesmo acumulador |
| 53 | Crc32::finish 36 | 5 | Ao obter o resultado, complemento constante | Sem segunda varredura |
| 54 | crc32 42 | 4 | Uma passagem por fatia, O(N) | Reúne 51–53. Preservar a entrada por fatia dos leitores ZIP |
| 55 | Adler32::new 60 | 0 | Uma vez por acumulador, três campos constantes | Estado próprio usado em DEX. Corrigir a interpretação de G abaixo |
| 56 | Adler32::update 67 | 3 | Por trecho, O(N), redução a cada 5.552 bytes acumulados | Preservar a contagem entre chamadas |
| 57 | Adler32::finish 83 | 2 | Duas reduções e composição por resultado, constante | Inclui o trecho residual sem reler a entrada |
| 58 | sha256_hex 6 | 42 | Uma passagem por fatia e 64 caracteres, O(N + 1) | Reusa sha2 e 61. A entrada já está em memória |
| 59 | sha256_stream_hex 11 | 3 | Uma leitura sequencial via 60 e conversão só no sucesso | Manter para commit_session, resolve_locked_with_preverified e stream_base |
| 60 | sha256_stream 17 | 3 | Uma chamada a 64, retorna 32 bytes | verified_code recebe bytes diretamente. Preservar InvalidData para excesso |
| 61 | digest_hex 36 | 9 | Por conversão, reserva 2D bytes, escreve via append_hex e valida UTF-8, O(D) | Buffer reaproveitado na String. Manter a representação textual |
| 62 | sha256_matches 55 | 1 | Por verificação com keystore, um candidato | Encaminha a 63 por fatia unitária sem copiar texto |
| 63 | sha256_matches_any 63 | 4 | Por fluxo, uma passagem e, para tamanho válido, uma conversão e até K comparações de até 64 bytes | Sem releitura por candidato. Manter a comparação textual exata e a propagação de erro |
| 64 | bounded_digest 76 | 2 | Por fluxo, buffer de 64 KiB, até limite + 1 bytes lidos. Leituras curtas e interrupções afetam o número de chamadas | Centraliza a leitura de 60 e 63. Preservar EOF, intervalo inclusivo, nova tentativa em Interrupted e demais erros |

## Consumidores e divergências

O impacto ascendente de `crc32` alcançou 4, 21 e 8 nós nas três profundidades. O de `bounded_digest` alcançou 2, 6 e 6. São relações estáticas. Os dois caminhos de 64 diferenciam retorno booleano de erro de tamanho. Fundi-los eliminaria essa distinção.

Na consulta de construtores, G atribuiu `adler32` e `adler32_matches_reference_values` a 51. A fonte de checksum nas linhas 93 e 119 chama 55. Em `src`, a conferência textual encontrou sete chamadas explícitas de 51 e três de 55, incluindo testes. Para 51, há três em lzip.rs (471, 738, 850), uma em extraction.rs (86), uma em file.rs (88) e duas em checksum.rs (43, 106). Para 55, soma-se dex.rs (27). Manter em aberto a reconciliação de consumidores do grafo e do recibo anterior.

O original local `wave2/arquivos.handoffs.tsv` (SHA-256 conferido, prefixo `0a35aa54a01d`) não contém linhas com `shared/algorithms/`. Isso não comprova ausência de consumidores anteriores. Os caminhos externos ao arquivo dos acumuladores são relativos a `src/shared/codecs` para lzip.rs e zip/{extraction,file}.rs e a `src/subsystems/android/package` para dex.rs.

## Plano e controles

Para todos os IDs, manter em shared. São operações sobre bytes, estado local ou Read. A seleção de artefatos, intervalos e valores esperados cabe ao consumidor. Nenhum método exige política ou ciclo de vida no Core, novo serviço QGK ou configuração no Settings. Manter a ordem dentro de cada fluxo. Somente o consumidor pode decidir sobre concorrência entre artefatos independentes considerando memória e E/S.

Não há log nem cronômetro nesses métodos. Se houver hipótese de custo no consumidor, medir tempo total por artefato, bytes, chamadas de leitura e resultado, separando entrada em memória e fluxo. Evitar registro por byte ou bloco. Não há medição que justifique cache, paralelismo interno ou troca de implementação nesta rodada.

Preservar controles de referência e fragmentação para ambos os acumuladores, igualdade entre bytes e texto, limite exato, excesso de um byte, tamanho mínimo, último byte alterado, interrupções e erro de leitura. Distinguir casos condicionados a keystore. A execução focal, o relatório incremental dos [requisitos](requisitos.md), o confronto histórico e a revisão independente precisam de recibos próprios antes do encerramento. Esta análise não altera runtime, fila ou critérios.
