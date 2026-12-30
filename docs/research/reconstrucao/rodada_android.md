# AET-241 · Android após a posição 66 de pacotes

## Escopo e plano

Continuação de [criação](rodada_installd.md) em `7f4b1b22`. Preservar a
[divisão](frentes_onda2.md) e os números físicos do TSV, inclusive o cabeçalho
na primeira linha. A leitura de `wave2/pacotes.queue.tsv` conferiu o SHA-256
dos bytes descompactados. O grafo nessa revisão conta 490 arquivos sob
`src/subsystems/android`. Essa contagem não mede métodos revisados.

### Pacotes 67–72 · installd/app_data/migration.rs

GitNexus context e impact upstream com testes e profundidade 3 para cada
método. A contagem é a de símbolos alcançados, sem inferir frequência.
O grafo não resolve as três entradas de protocolo. A fonte
[protocol.rs](../../../src/subsystems/android/installd/protocol.rs)
mostra os consumidores nas linhas 192, 180 e 185 respectivamente.
O custo abaixo é estático, por solicitação.

| Posição e método | Impacto | Decisão e condição a preservar |
|---|---|---|
| 67 migrate_app_data | 0, indeterminado | Valida usuário, volume e pacote nessa ordem antes de formar CE/DE. Manter o diagnóstico de erro de migração e os testes diretos em app_data/mod.rs. |
| 68 migrate | 1 | inspect verifica marca e descritor. A segunda inspeção de DE protege contra troca antes da primeira marca em CE. verify_transfer repete a verificação de identidade e marca em torno da remoção. Conservar as cinco autorizações e o erro de transferência após remoção. |
| 69 cleanup_invalid_package_dirs | 0, indeterminado | Até quatro raízes, custo proporcional às entradas e aos subdiretórios excluídos. Eliminar a coleção intermediária de caminhos e a cópia no erro de enumeração. Preservar ordem, diretório ausente tolerado, falha de enumeração fatal e aviso sem nome bruto para erro de exclusão. |
| 70 fixup_app_data | 0, indeterminado | Duas raízes do usuário 0. Interromper no primeiro erro, com caminho da raiz. Não paralelizar. |
| 71 fixup_user | 1 | Por pacote lê dono e os dois inodes anotados uma vez. Nome canônico evita ler inode do filho. Manter ambas as formas de identificar cache. |
| 72 fixup_group | 2 | Recursão pós-ordem, pilha proporcional à altura. FORCE pode exigir descendentes mesmo sem mudança local. Preservar grupos alheios, autorização SETATTR e modo de cache. |

Plano focal da posição 69 antes da edição. Extrair o método real em fixture
Rust isolada, observar ordem e falhas com diretórios simulados e comparar
alocações de caminhos com o percurso de referência sem coleção. Cobrir
zero, CE, DE e ambos. Reversão local ao laço anterior. A hipótese é de
alocação por chamada, sem estimativa de latência, disco ou RSS. Sem nova
configuração, coordenação no Core, roteamento QGK ou capacidade do Settings.
Revisão independente e reconciliação incremental permanecem abertas.

### Resultado focal 69

Na [fixture](../../../tests/reconstrucao/installd_diagnostics.py), o contador
local de chamadas a `format!` observa a construção de caminhos para usuário 7.
Mede formatações, sem interceptar o alocador. Nas quatro combinações de CE/DE,
os percursos completos ficaram na ordem prevista. Diante de falha ao enumerar
a primeira raiz com ambas as opções, a versão anterior formatava quatro
caminhos. O piloto inicial `PrDS7l0D` mostrou saída 101 em duas execuções.
Acrescentar stderr à asserção revelou 4 em vez de 1 em `bIE2fc3X`.
[cleanup_invalid_package_dirs](../../../src/subsystems/android/installd/app_data/migration.rs)
agora encadeia os caminhos sob demanda e move o caminho para o erro.
`evidence-run python3 -B -m unittest tests.reconstrucao.installd_diagnostics tests.reconstrucao.installd_paths tests.reconstrucao.installd`
passou 14/14 em `m6JpBzDy`. Rustfmt 2024 acusou disposição do laço
em `Nu7rCYqQ`, ajustada em `tV2icV6E` e conferida em `NPB8lKSE`.
Diagnósticos após a formatação passaram 3/3 em `qnFWvnK9`, inclusive
stderr fechado. O coletor restaurou a máscara do chamador no subprocesso.
O parâmetro file recusou o caminho externo do log. O processamento usou
ctx_execute com a fixture local e os recibos pelo identificador.

### Pacotes 73–86 · app_data/mod.rs e paths.rs

Mesma revisão e parâmetros do grafo. A busca por chamadas na fonte, excluindo
testes, completa o impacto ausente dos helpers importados. São sítios
estáticos. Não inferir contagem de solicitações.

| Posição e método | Consumidores e custo | Decisão |
|---|---|---|
| 73 require | 22 símbolos upstream, médio. Criação, exclusão, migração, reparo e perfis | Uma chamada de política por decisão com classe DIRECTORY. Não memorizar entre mudanças de identidade. |
| 74 valid_package | check_package, decode e limpeza, linear nos bytes | Preservar segmentos ASCII e sufixo depois do primeiro hífen. A limpeza também trata nomes de exclusão. |
| 75 check_package | criação e migração | Compartilha 74, só formata erro quando inválido. |
| 76 check_user | protocolo, criação, migração e limpeza, cinco pontos | Limite constante de multiplicação. A conversão rejeita negativos pelo limite superior. |
| 77 check_volume | criação, migração, limpeza e reparo | Distinguir ausência, UUID malformado e volume fora da sessão. Busca de barra linear. |
| 78 uid | criação e perfis | Composição aritmética após validação. Não incluir métodos homônimos do endpoint. |
| 79 cache_gid | cinco pontos entre criação e reparo | Conserva o usuário e o UID fora da faixa de aplicações. Repetição aritmética sem acesso a disco. |
| 80 shared_gid | preparação de perfil | Grupo compartilhado, identidade de sistema ou ausência. Não unificar com cache_gid. |
| 81 home_mode | dois pontos de criação | Regra única por SDK, custo constante. |
| 82 ce_path | criação, migração, limpeza, reparo | Caminho especial data para 0. Uma String por chamada. |
| 83 de_path | mesmos quatro fluxos | Formata user_de inclusive para 0. Manter separado de CE. |
| 84 sandbox_paths | criação e limpeza | Até duas formatações sob demanda, preservadas em 69. |
| 85 open_optional | criação e migração, cinco pontos | Uma abertura. Apenas NotFound permite ausência, erros de permissão continuam fatais. |
| 86 subdirectories | seis pontos entre criação e reparo | Varredura linear e vetor de nomes. Coleta completa antes de qualquer alteração dos filhos impede reparo parcial se existir arquivo não diretório. Manter a barreira. |

Sem estado novo ou nova instrumentação em produção. As decisões de
autorização, erros e marcas de disco continuam observáveis pelos contratos
existentes. O piloto não demonstra paridade Android nem fecha a revisão.

### Plano 112 e 120 · diagnóstico do installd

O grafo não resolve create a partir das duas chamadas em dispatch.
O [piloto de prova](../../../tests/reconstrucao/create_proof.py) consome a forma
textual de CreateArgs. Manter os bytes do diagnóstico, inclusive em sucesso.
Testar stderr ligado à outra ponta já fechada de um socket em processo filho,
sem alterar os descritores do executor. Exigir que create retorne mesmo se
APP1 falhar, que a ponta continue consumida e que as duas transações de
usuário e inventário conservem o status. Substituir somente as escritas
que podem abortar a operação por erro do canal de diagnóstico. Reverter
localmente se o retorno, recibo ou formato observado mudar.

### Pacotes 87–112 · contexto, transporte, sessão e layout

Confronto com a [leitura anterior](revisao_installd.md) e o
[plano](package_fila_08e4.md) em 7f4b1b22. GitNexus context e impact
upstream por símbolo seguem a convenção anterior. O despacho por trait e
as reexportações exigiram leitura dos consumidores. Os três pontos de M03
estão em m03.rs nas linhas 582, 629 e 713. O registro de volume passa por
Grant::register e a preparação privada passa por volume.rs. Leituras e
escritas em sockets podem exigir várias operações por chamada.

| Posição e método | Impacto | Consumidor, frequência e decisão |
|---|---:|---|
| 87 session_contexts | 6 | Configuração, grants, direct e 104 escolhem arquivo pelo perfil de build. Um join por uso, sem cache global. |
| 88 verify_contexts | 3 | Grants, 93 e 104 validam os bytes recebidos localmente. Custo linear no arquivo. Não confiar em validação de outro processo. |
| 89 prepare_empty | 5 | stage_application prepara a árvore e valida CE. Manter a verificação posterior à escrita. |
| 90 Installed::answer | 4 | Uma resposta por Call via Service com proof ausente. A ponta privada fica reservada ao evento. |
| 91 event_source | 0 | Service observa um byte por demanda. Repetir Interrupted, devolver descritor em WouldBlock, consumir a ponta uma vez após O e só então calcular inodes para OPN1. |
| 92 serve | 0 | Adaptador público para criação, move pacote e stream uma vez. Sem prova de desuso a partir do grafo. |
| 93 serve_with_receipt | 5 | M03 registra o serviço depois de validar contexto e layout. Três write_all de ICE1 por registro com prova. Consolidação do formato com Grant::register coordenada separadamente. |
| 94 observe | 0 | M03 testa invalidateMounts por cliente remoto. Conservar distinção entre ausência, status e falha de leitura. |
| 95 configure | 6 | Cliente e servidor instalam os dois prazos de 5 s antes do tráfego. |
| 96 receive | 6 | Cada ponta lê até 64 KiB mais um byte para distinguir excesso. Preservar EOF. |
| 97 send | 6 | Valida tamanho e envia antes de fechar só a escrita. Não antecipar EOF. |
| 98 header | 8 | Uma construção por mensagem ICD1, valida contagem positiva representável e vincula volume. |
| 99 encode | 3 | 102 escreve os itens na ordem de entrada, custo linear nos campos. |
| 100 decode | 4 | 103 valida lote antes dos efeitos, inclusive unicidade O(n log n). Trocar a cópia de nome por segundo percurso mudaria a ordem de recusa. |
| 101 response | 2 | 102 confere prefixo, ordem, UID e inodes positivos distintos, sem cauda. Manter validação incremental antes de reservar por contagem externa. |
| 102 request_data | 1 | initial_data em volume.rs usa uma troca por lote. Não repetir envio depois de falha parcial. |
| 103 create_all | 4 | 104 enumera seis raízes antes das criações sequenciais. Falha intermediária não implica reversão. Preservar mensagens de erro por caminho. |
| 104 serve_initial_data | 4 | M03 exige thread inicial, política, contexto e volume reaberto antes da criação. |
| 105 prepared_ce | 8 | 89, 93 e dispatch verificam 14 linhas CE mais 21 de pais, além de mídia vazia. |
| 106 identity | 12 | Materializa uma identidade com rótulo próprio por linha. Comparação e criação têm requisitos distintos de propriedade. |
| 107 reopen | 3 | 93, 104 e piloto de dados verificam raiz, pais e app opcional sem criar. |
| 108 prepare | 2 | 89 e 93 criam 21 diretórios, app e 14 CE em ordem após validar raiz vazia. Preservar recusa de ocupação. |
| 109 valid_identity | 16 | 100 e 110 compartilham verificação constante de UID e SDK. |
| 110 DataRequest::new | 11 | Publicação de pacotes adquire nome e seinfo completo uma vez por pedido. |
| 111 receipt | 1 | 91 e 112 preparam um quadro por sucesso. Preservar cabeçalho e nome em bytes. Formato em coordenação com Core. |
| 112 create | 0 | dispatch cria uma vez por item e consome a ponta do pacote escolhido mesmo em falha. APP1 exige sucesso e dois inodes positivos. Diagnóstico tratado abaixo. |

Reconciliados ainda reopened_ce (5), internal_ce (8) e check_initial_data
(1, teste condicionado). A reabertura reaproveita a verificação dos pais
por reopen, sem dispensar CE e mídia. A prova de pacote confere cada linha,
identidades e inodes em árvore própria. Suas buscas repetidas na tabela não
pertencem ao caminho de produção.

### Pacotes 113–122 · protocol.rs

| Posição e método | Impacto | Consumidor, custo e decisão |
|---|---:|---|
| 113 exception | 9 | Erro de despacho ou de argumento possui mensagem e código inicial zero. |
| 114 argument | 5 | Validação de criação, remoção e caminhos usa EX_ILLEGAL_ARGUMENT. |
| 115 service | 9 | 116 e 120 preservam código de serviço separado da exceção. |
| 116 io | 6 | Traduz por falha, distinguindo EPERM de EACCES e ELOOP de EIO. |
| 117 write | 0 | 119 serializa mensagem, pilha vazia e código só para erro de serviço. |
| 118 transaction | 0 | 94 busca índice entre 52 métodos conhecidos. Sem tabela auxiliar por consulta. |
| 119 answer | 0 | 90 e 93 tratam PING, interface e despacho por índice. A cópia de corpo descrita antes da divisão já não existe. Preservar aviso sem falha de stderr. |
| 120 dispatch | 1 | 119 valida token, método e UID nessa ordem. Validação de usuários de todo o lote antecede criação. Verificações de usuário e inventário produzem erros distintos mesmo com prefixos parecidos. |
| 121 create_args | 0 | 100 e 120 decodificam os oito campos. O contrato privado valida o restante em 100. |
| 122 write_created | 2 | 120 escreve dois inodes e status por item, emprestando a mensagem, inclusive em lote parcial. |

Resultado 112 e 120. [Piloto](../../../tests/reconstrucao/installd_stderr.py)
com quatro filhos e leitura do socket encerrada. Criação, entrega em ponta
fechada, criação de usuário e inventário vazio encerraram com 101 antes
da mudança em `bM6B2zJ0`. Após tratar escritas com writeln! em stderr,
`evidence-run python3 -B -m unittest tests.reconstrucao.installd_stderr tests.reconstrucao.installd tests.reconstrucao.create_proof`
passou 16/16 em `JGb5Xl1g`. Rustfmt 2024 dos dois arquivos com skip_children
passou em `HRr1OgFS`. Sem prova diferencial. A integração do formato de
recibo requer nova execução. Para a posição 69 o coordenador confirmou
40 testes nativos de installd em `rDcOzSFx`, commit `e11c9fe2`.

### Pacotes 123–131 · seapp.rs

O grafo juntou chamadas de parse que a fonte separa. Após a consulta
por UID, Entry::parse, SeInfo::parse e SeappContexts::parse têm impacto
3, 0 e 5 respectivamente. A fonte decide o fluxo abaixo.

| Posição e método | Impacto | Custo, consumidor e condição |
|---|---:|---|
| 123 invalid | 6 | 130 e 131 materializam mensagem só no ramo de erro. |
| 124 Level::label | 0 | 131 emite a string uma vez por correspondência. O trabalho dispensável de Level::range apontado na revisão anterior já foi removido. |
| 125 rank | 5 | 130 classifica padrão ausente, prefixo por tamanho e exato antes da seleção. Não trocar ordenação estável por instável. |
| 126 matches | 5 | 131 compara ASCII ignorando caixa. get evita corte UTF-8 inválido na fronteira do prefixo. |
| 127 Entry::parse | 3 | 130 percorre tokens, normaliza chaves e valores e recusa combinação de nome insegura. Estudar alocações de normalização e do domínio descartado. |
| 128 once | 4 | 127 recusa vazio e repetição em campos únicos. String própria necessária somente se o valor sobreviver à análise. |
| 129 SeInfo::parse | 0 | 131 empresta campos com menos de 256 bytes, para em complete e distingue partition de SDK. |
| 130 SeappContexts::parse | 5 | 93 e 104 analisam uma tabela por sessão. Comparação de duplicados O(n²), depois ordenação estável. A primeira linha incorreta deve continuar identificável. Medir antes de criar índice adicional. |
| 131 data_label | 5 | create_data_directory e installed_inodes buscam até n regras por consulta. Preservar usuário, aplicação, isolamento, privilégio, SDK e retorno APP_DATA sem regra. Sem cache por nome. |

Plano de prova isolada durante a geração da release. Medir a tabela local
inteira com o contador de alocações do piloto, separando a construção da
tabela das consultas. Comparar com uma variante temporária que evita copiar
chaves já minúsculas e valores booleanos. Conferir seletores, erros com
linha, maiúsculas e rótulos. Não alterar o runtime durante o build.

### Pacotes 132–150 · storage.rs

O grafo confunde símbolos de teste com operações do diretório. Consulta
por UID para open, create e identity. As operações de host continuam em
private_files. Repetir verificação após efeito ou possível troca de nome
é parte do contrato, sem presumir exclusão mútua.

| Posição e método | Impacto | Custo, consumidor e condição |
|---|---:|---|
| 132 root | 3 | 108 valida diretório vazio antes de gravar identidade. A segunda verificação em 108 observa a árvore após escrita. |
| 133 private | 4 | 107 e 132 exigem diretório 0700 do host antes da identidade Android. Uma consulta de metadados. |
| 134 require_empty | 0 | 108 e 132 enumeram o diretório. Parar na primeira entrada poderia mascarar nome inválido posterior. |
| 135 open | 53 | 136, publicação, migração e retirada abrem um componente relativo ao descritor. Não substituir por caminho do host. |
| 136 walk | 40 | Uma abertura por componente, sem conservar descritor entre pedidos de criação, reparo e migração. |
| 137 create | 3 | 108 e criação de dados publicam nome temporário após gravar identidade. Em falha tentam remover o temporário sem substituir o erro original. |
| 138 identity | 0 | Layout, criação e reparo leem identidade corrente. Não compartilhar dados desatualizados com operações posteriores. |
| 139 set_identity | 1 | 132, 137 e reparo delegam gravação a Identity::record. |
| 140 inode | 0 | Criação, reparo e retirada consultam metadados do descritor. |
| 141 noted_inode | 0 | 71 e criação interpretam oito bytes little endian. Ausente ou tamanho incorreto não fornece inode. |
| 142 note_inode | 0 | Criação grava oito bytes por cache. Não confundir com marca vazia. |
| 143 has_mark | 0 | 68 verifica presença de atributo, inclusive sem conteúdo. |
| 144 mark | 0 | 68 grava valor vazio só após conferir identidade e política. |
| 145 hand_over | 0 | 68 reabre e confere antes e depois do rename sem substituição. Erro posterior não prova reversão. |
| 146 single_file | 0 | Retirada de estágio exige arquivo regular de link único e identidade da entrada. |
| 147 remove_stage | 0 | remove_stage_locked confere inode do estágio antes e depois da retirada opcional de base.apk. |
| 148 entries | 4 | Enumera n nomes, reutiliza os bytes para UTF-8 e propaga InvalidData. Não aplicar conversão com perdas. |
| 149 remove | 5 | Agora exclusivo de teste. Encaminha a remove_pinned com diretório aberto. Arestas de remoção de arquivo em produção referem-se a private_files::remove. |
| 150 remove_tree | 3 | finish_removal percorre nomes em bytes, recursão proporcional à altura e visita de cada entrada. Revalida a raiz antes da retirada final. |

Adições reconciliadas por context e impact. verify_identity (1) compara
identidade antes de efeitos. named_inode (4) confronta dev e ino por
descritor e nome. verify_same (0) confronta dois descritores. remove_pinned
(5) renomeia sem sobrescrever após conferir o diretório. finish_removal (5)
tenta restaurar o nome se a primeira conferência falhar. check_retired (4)
converte o nome e valida o diretório em ambas as extremidades da remoção.
Preservar esses limites também diante de troca concorrente de entrada.

Resultado isolado 127. A [variante](../../../tests/reconstrucao/installd_seapp.py)
evita copiar chaves que já estão em minúsculas e usa eq_ignore_ascii_case
em booleanos. O recorte literal do piloto divergiu na indentação em
`CmJ6RilY`, corrigida antes da medição. Em `QzsaVcWO`,
`evidence-run python3 -B -m unittest tests.reconstrucao.installd_seapp`
passou 1/1. Para as 47 regras locais o contador de alocações caiu de 465
para 275. A ordem e o conteúdo da tabela foram comparados via Debug.
Foram confrontadas também sete entradas adicionais e 18 consultas de rótulo.
O arquivo da fixture não estava no índice. Foi incluído diretamente pelo
compilador no piloto privado. A variante não está no runtime e não mede
latência ou RSS. Pendente integração após a release, com substituição da
variante temporária pelo teste do parser definitivo.

Integração posterior à release. A prova com o parser efetivo contou 465
alocações antes e falhou em `89oHxvHS` porque chaves minúsculas e mistas
tinham o mesmo custo. Após integrar a comparação ASCII e o empréstimo de
chaves minúsculas, `ryKUtv3Q` passou 2/2 com 275 alocações da tabela.
Rustfmt apontou uma disposição preexistente em Level::label na linha 47
em `I0oSio8J`, ajustada em `ohymgypM` e conferida em `9R9fT8Hz`.
A prova final exige limites de três e seis alocações para uma regra de
três chaves minúsculas e mistas respectivamente, sem exigir alocação se
uma implementação futura puder dispensá-la.
`evidence-run python3 -B -m unittest tests.reconstrucao.installd_seapp tests.reconstrucao.installd.Installd.test_label`
passou 2/2 em `2ZmRIsYt` e confirmou as 275 alocações. Nenhum cache novo.

### Pacotes 151–174 · componentes e atributos

Context e impact dos 24 símbolos em 7f4b1b22, mais complete e string.
Os acessos por Element exigiram busca na fonte, inclusive seis chamadas de
tristate em app_info.rs, linhas 446–451. Não confundir ausência no grafo
com código morto. Os dados são da declaração ou projeção local, sem
mutações concorrentes de estado global. Os erros sobem pela consulta.

| Posição e método | Impacto | Contrato, custo e ação |
|---|---:|---|
| 151 classes | 5 | complete resolve toda a lista antes de projetar serviços e receivers. Evitar trocar ordem de falha para eliminar o vetor. |
| 152 some | 6 | complete e 156 movem o vetor não vazio sem cópia. Vazio significa ausência. |
| 153 check_attrs | 7 | 154 e 155 confrontam cada atributo com 4 ou 5 permitidos. ID tem precedência sobre namespace e nome. |
| 154 parse_configuration | 5 | complete combina teclado e navegação com bits independentes. Número fixo de leituras por configuração. |
| 155 parse_feature | 6 | complete e 156 distinguem nome e GL ES, ignoram entrada sem ambos. Força de grupo tem precedência. |
| 156 parse_feature_group | 5 | complete recusa filho desconhecido antes da projeção linear das features. |
| 157 requests_signing | 6 | reported_signing e complete testam duas máscaras, evitando leitura se nenhuma for solicitada. |
| 158 value | 7 | Delega busca de atributo a find. Vários getters no mesmo elemento repetem a busca. Medir antes de indexar. |
| 159 reference | 6 | 160, 161 e 163 formatam tag e atributo somente em erro. |
| 160 bool | 0 | Componentes, serviços e declarações distinguem ausência de inteiro diferente de zero. |
| 161 int | 1 | Configurações, projeção e 165 preservam verdadeiro como -1. |
| 162 resource | 0 | Providers e serviços aceitam ID ou zero por ausência. Literal não é ID. |
| 163 text | 2 | 164 e string emprestam texto. Cópia necessária apenas para string própria. |
| 164 is_class | 0 | Provider e estado de componente comparam forma relativa, simples ou qualificada sem formatar novo nome. |
| 165 tristate | 0 | Telas usam ausência para 1, verdadeiro para negativo e falso nos demais casos. |
| 166 class_name | 1 | 151 e projeções resolvem nome relativo ou simples, movendo o qualificado. Não alterar propriedade dos demais consumidores sem medi-los. |
| 167 valid_name | 9 | 171 e 173 percorrem segmentos ASCII. Preservar comportamento atual para segmentos vazios até decisão de compatibilidade. |
| 168 component_process | 0 | Provider, serviço e launcher passam String temporária para 173. Candidato a text emprestado, preservando herança, erro e vazio. |
| 169 has_other_process | 2 | arrivals para na primeira diferença. Resolução pode alocar por processo. Não confundir erro convertido para ausência com recusa explícita. |
| 170 reserved_global_process | 5 | 171 copia nome em minúsculas para comparar quatro nomes e três prefixos. Estudar comparação ASCII emprestada, preservando exceção do próprio pacote. |
| 171 valid_process_name | 8 | 172 aceita privado qualificado ou global válido fora das reservas. Recusar vazio e preservar motivo. |
| 172 declared_processes | 16 | check_visual, bind e declares_process preservam pacote inicial e ordem da primeira ocorrência. Busca linear repetida O(n²). Medir cardinalidade antes de introduzir conjunto auxiliar. |
| 173 compound_name | 4 | 168 e 169 permitem system e aplicam regra de nome privado. Não substituir 171 por esse contrato. |
| 174 sdk_level | 1 | parse_base e projeção usam padrão só por ausência e recusam codinome com diagnóstico. |

complete (4) concentra a projeção pelas máscaras. A clonagem de ApplicationInfo
por serviço e receiver precisa ser confrontada com o consumidor final.
string (0) converte o empréstimo de 163 em valor próprio. Não remover a
interface de quem armazena o valor. Plano para 168 e 170 em prova isolada
com ausência, nome simples, privado, global, reservado em caixa mista,
fronteira não ASCII e atributo de tipo errado. Preservar ordem de recusa,
nomes e erros. Medir alocações por chamada sem tocar o runtime da release.

### Pacotes 175–190 · criação e projeção de ApplicationInfo

Mesmo grafo e consulta individual. A fonte acrescentou consumidores de
parse_declarations, base64_url e bundle. O trabalho é por leitura de
manifesto ou resposta, sem carga medida em dispositivo.

| Posição e método | Impacto | Custo e decisão |
|---|---:|---|
| 175 parse_with_libraries | 19 | Consultas de aplicação e pacote recusam sharedUserId fora de android antes de chamar 177. |
| 176 parse_declarations | 0 | settings_provider chama 177 sem resolução de bibliotecas. Não aplicar implicitamente a mesma guarda de 175. |
| 177 parse_declarations_with_libraries | 10 | Valida dependências, propriedades, migração e processos antes de projetar a declaração. Afinidade e processo temporários podem usar text como 168. Não mover validações. A cópia de metadata ocorre mesmo sem GET_META_DATA. |
| 178 code_path | 37 | Gera caminho a partir de dois identificadores de 16 bytes. Duas strings intermediárias em 179 são elimináveis por escrita no destino, preservando padding e separadores. |
| 179 base64_url | 0 | 178 e o teste em app_info.rs utilizam alfabeto URL com preenchimento e capacidade calculada, custo linear. |
| 180 default_se_info | 12 | Instalação, lista e publicação formatam SDK por registro. Manter ausência de :complete até o consumidor específico. |
| 181 image_info | 2 | image_entry obtém flags, SDK e versão de parse_base com keystore. Evita montar ApplicationInfo completo. |
| 182 scan_info_with_libraries | 9 | start_package e verificação de bibliotecas consomem apenas info de 175. scan_info (3) é auxiliar de teste. |
| 183 debuggable | 14 | Instalação e autorização consultam somente DEBUGGABLE. Ausência dá false, tipo incorreto é erro. |
| 184 target_sdk | 22 | Fluxos de admissão, visibilidade e instalação usam SDK mínimo com padrão 1 antes do alvo. Não substituir por constante. |
| 185 check_flags | 19 | Consultas da aplicação e pacote recusam a máscara não atendida. Formatação apenas em erro. |
| 186 apply_shared_libraries | 10 | serve_visual e 187 projetam duas listas lineares, caminhos e descrições. Vazio deixa o objeto intacto. |
| 187 application | 19 | Valida caminho antes da cópia de info e condiciona metadata e bibliotecas às flags. Splits possuem listas próprias de nomes e diretórios. |
| 188 split_names | 11 | 187 e resposta de pacote preservam a ordem dos splits. Cada campo possui os nomes. |
| 189 install | 9 | 187 materializa diretórios CE e DE, fonte pública e privada, ABI e timestamp. A seleção padrão não dispensa os dois campos. |
| 190 bundle | 1 | Aplicação, provider, serviço e launcher preservam tipos e última ocorrência de cada chave. retain a cada item custa O(n²) até o limite de entradas distintas. Preservar a posição da última ocorrência e recusa no primeiro excesso. |

Resultado 168, 170 e 177. Após a release, o
[piloto de processos](../../../tests/reconstrucao/package_process_names.py)
usou os métodos de validação e as expressões de projeção reais com
atributos em memória. Na primeira execução `e2RjymvJ`, a presença de
nome privado ou global custou duas alocações por componente e quatro
por par processo e afinidade. Houve 12 alocações em 12 consultas de
reserva. O piloto ajustou a visibilidade dos tipos sintéticos. Os dois
consumidores agora emprestam os valores via text até produzir o resultado.
A reserva considera o nome completo ou o prefixo com ponto, compara
ASCII sem copiar e preserva a exceção exata do próprio pacote e a
regra separada de system. O conjunto
`evidence-run python3 -B -m unittest tests.reconstrucao.package_process_names tests.reconstrucao.component_projection tests.reconstrucao.package_snapshots`
passou 10/10 em `pNLmzNaL`, com uma, duas e zero alocações respectivamente.
Ausência e vazio mantiveram seus resultados e custos. Incluídos os
controles de erro de tipo, nome inválido, fronteira UTF-8, caixa e
prefixo não reservado. Rustfmt passou em `TJx9S3hF`. Reversão local
dos dois arquivos. Sem nova política de processo ou estado de sessão.

### Plano 191 · nomes repetidos de providers

O grafo retorna zero chamadores de Manifest::provider_infos, mas complete
o usa com o vetor de provider_classes. Cada posição percorre todas as
classes, inclusive posições anteriores já comprovadamente únicas.
Testar a hipótese de comparar apenas com o sufixo, sem coleção auxiliar.
Instrumentar a igualdade no piloto com 32 nomes e verificar a posição do
primeiro erro, inclusive quando a duplicata está no fim. Cada classe anterior
já teve todo o seu sufixo conferido. Evitar pré-validação global que mude a
precedência de erros de projeção. Reversão ao laço original.

Resultado. O [contador de igualdade](../../../tests/reconstrucao/provider_comparisons.py)
observou 1.024 comparações antes, em `gzYdgqtN`, e 496 depois para 32
classes distintas, ainda O(n²). A duplicata final das posições 30, 2 e 0
interrompeu antes de projetar a primeira ocorrência, como antes.
`evidence-run python3 -B -m unittest tests.reconstrucao.provider_comparisons tests.reconstrucao.component_projection tests.reconstrucao.package_visibility`
passou 12/12 em `npLcN8cR`, rustfmt em `htY43moR`.

### Reintegração dos recibos e retorno nativo

Depois do levantamento inicial, o coordenador migrou a codificação para
[core/contracts/install_receipt.rs](../../../src/core/contracts/install_receipt.rs).
Nas posições 91, 93, 111 e 112 vale esse contrato compartilhado de OPN1,
ICE1 e APP1. A função local da posição 111 e as três escritas da posição
93 identificam o estado anterior. A escolha do evento, a validação do
volume e a decisão de entregar o recibo continuam sob installd. O
coordenador confirmou em `8mMAH4IV` os 40 testes de installd, incluindo
três de seapp, 17 de package::app_info e um de recibo do Core. Essa
evidência não substitui o controle específico da posição 191.

### Plano 219 · listagem de pacotes com stderr interrompido

Preservar a representação serializada, os avisos e os erros do próprio
pacote. Diante de uma entrada adicional inválida ou de MATCH_APEX, um
erro do canal de diagnóstico não deve impedir a resposta. Reutilizar a
matriz do piloto de listagem em um filho com o outro extremo de stderr
fechado. Verificar bytes e a vida útil das projeções. Alterar apenas as
três escritas e reverter localmente se houver mudança de contrato.

### Pacotes 192–204 · providers e authenticators

Context e impact individuais com consumidores complementados na fonte.
O método attr de 201 saiu do módulo. O grafo confirmou os quatro nomes
de atributos específicos e o construtor em constants/android/manifest.rs.

| Posição e método | Impacto | Consumidor e decisão |
|---|---:|---|
| 192 provider_classes | 1 | own_providers e complete validam o vetor inteiro de nomes antes da projeção. Manter precedência de erro. |
| 193 binding_providers | 6 | Preparação e provas selecionam o processo de app para 194. |
| 194 process_providers | 7 | providers_in e 193 projetam antes de recusar nomes e autoridades repetidos, inclusive entre processos. Filtro precede duas ordenações estáveis, por hash e depois prioridade. Avaliar comparação por prioridade e hash sob demanda, sem perder empates. |
| 195 offered_provider_with_libraries | 1 | provider procura classe antes de materializar aplicação externa e bibliotecas. Ausência dispensa a cópia. |
| 196 shares | 15 | 194 e provider_class comparam listas separadas por ponto e vírgula sem alocar. Produto das cardinalidades no pior caso. |
| 197 declarations | 20 | Entradas de consulta e projeção verificam tamanho do inventário antes de emprestar a fatia. |
| 198 declared_name | 10 | 192 e provider_class resolvem classe apenas para a declaração relevante. Preservar distinção entre nome ausente e inventário incompleto. |
| 199 pattern | 11 | project e 200 aceitam um único padrão. A concatenação de atributos permitidos aloca por padrão. Avaliar após verificar check_attributes e consumidores. |
| 200 path_permission | 10 | project respeita precedência da permissão de leitura e escrita sobre a comum. Sem ambas, mantém erro explícito. |
| 201 attr | 23 no construtor central | A posição antiga não tem símbolo local. Usar a tabela central de atributos, sem reintroduzir definição. |
| 202 declared | 0 | discovery.rs usa serviços descritos, evita abrir recursos se não há serviço e lê XML limitado por serviço. |
| 203 parse | 2 | 202 valida raiz, preserva IDs e aceita tipo literal ou referência. Tipo ausente ou vazio não entra no inventário. |
| 204 text | 3 | 203 exige recurso string único sem configuração específica. Não substituir pela primeira tradução. |

Adições em app_provider.rs. provider_info (5) exige exatamente uma
declaração da classe antes da projeção. provider_class (7) faz busca
linear por autoridade. project (14) verifica perfil, atributos e
habilitação antes de projetar permissões, caminho e metadata. A cópia
de ApplicationInfo anterior ao filtro pode ser dispensável para entradas
descartadas, mas os consumidores que já transferem propriedade não devem
pagar uma cópia nova. Pendente prova focal por cenário.

### Pacotes 205–226 · autoridade de pacotes

O acesso mutável ao serviço serializa o estado desta instância. A descoberta
de vizinhos passa por identity.rs e pages.rs. As referências da tabela
incluem chamadas não resolvidas pelo grafo, especialmente métodos de
trait e chamadas entre módulos. As contagens seguem a revisão inicial.

| Posição e método | Impacto | Consumidor e decisão |
|---|---:|---|
| 205 own_user_only | 0 | info e 219 retiram MATCH_ANY_USER para loja ou ausência da máscara. Os demais recebem EX_SECURITY. |
| 206 malformed | 0 | Conversão uniforme de erro de leitura para EX_BAD_PARCELABLE. |
| 207 unanswered | 0 | Despacho e projeção distinguem operação não suportada de pedido malformado. |
| 208 finish | 0 | Verificação constante de cauda após os campos em cada leitor. |
| 209 answer | 35 | Service consulta 211 antes de despachar e conserva erro de transporte separado de exceção. |
| 210 oneway | 1 | NOTIFY_DEX_LOAD verifica token, demais códigos geram aviso sem resposta. |
| 211 reply_flags | 36 | Busca em listas fixas de códigos mais verificação de nó. Sem registro adicional. |
| 212 unknown | 0 | identity.rs resolve sujeitos por nome, UID ou autoridade com todos os pacotes. Custo cresce com pacotes e providers. Subject::All continua explícito. |
| 213 admit | 0 | identity.rs e pages.rs substituem pacote no lugar ou acrescentam ao fim. Manter ordem e unicidade por nome. |
| 214 everyone | 2 | 212 e 218 encadeiam pacotes locais e outros por empréstimo. |
| 215 other | 2 | 216 só retorna o vizinho se o UID consta nos pacotes locais. Duas buscas lineares. |
| 216 seen | 1 | 217 e 225 usam vizinho admitido ou verificação de propriedade. Não unificar ausência e recusa. |
| 217 named_app | 0 | others.rs trata ausência e plataforma antes de resolver por 216. |
| 218 app_of | 0 | others.rs trata UID de sistema à parte e restringe chamador na busca dos demais. |
| 219 installed_list | 0 | dispatch valida usuário, opções e dono antes do percurso. Erro do pacote próprio interrompe. Erro de vizinho é avisado e o percurso continua. Não repetir projeções para contar registros. |
| 220 bound | 1 | direct_activity valida UID convertível, nome e propriedade antes de retornar manifesto. |
| 221 declared | 4 | 222, 225 e query_property verificam todas as declarações. Último valor prevalece, sem omitir erro posterior. |
| 222 check | 1 | 177 chama check_properties sem nome procurado para validar o conjunto. |
| 223 write | 3 | 225 e query_property codificam o tipo, inclusive distinção entre recurso e inteiro. |
| 224 required | 2 | Leitores de propriedades rejeitam valor nulo com EX_NULL_POINTER. Não confundir com string vazia. |
| 225 property | 0 | dispatch consome cauda antes de exigir nome e pacote. Verifica usuário, visibilidade e escopo antes da busca. |
| 226 component_setting | 1 | dispatch autoriza apenas o proprietário, valida estado e classe, evita gravação idempotente e só sinaliza encerramento depois de salvar. |

Resultado 219. O [piloto](../../../tests/reconstrucao/installed_lists.py)
com erro em pacote vizinho, APEX e stderr fechado encerrou o filho com
101 em `oCPpK3mz`. Com escritas falíveis,
`evidence-run python3 -B -m unittest tests.reconstrucao.installed_lists`
passou 3/3 em `s9yes58l`, incluindo comparação dos bytes esperados.
Zero consultas dispensáveis de assinatura e pico de uma projeção viva
no modelo. Rustfmt passou em `YVqefeOL`. Nenhuma mudança de autorização.

Outros consumidores da mesma pasta. dispatch (0) separa leituras nomeadas,
estado, propriedades e inventários. query_property (0) recusa inventário
incompleto antes de listar. Em projection.rs, placed (2) aplica os ajustes
de plataforma e themed (3) conserva o overlay. reported_signing (0) evita
consultas sem as máscaras. application_info (0) e package_info (0) respeitam
as bibliotecas resolvidas. direct_activity (0) exige bound, own (2) vincula
nome e UID e absent (2) restringe a inferência de ausência à imagem
admitida. named (0) e info (0) distinguem respostas nulas, autorização e
recusa por método. Não criar cache por nome compartilhado entre chamadores.

### Plano 260 · publicação de cores

app_snapshot.rs consome files uma vez por preparação, enquanto a projeção
usa apenas o caminho OVERLAY. A reserva de idmap cobre as duas seções
principais e deixa configuração e pool para crescimento posterior.
Medir alocações da construção e comparar os bytes completos das duas
saídas contra a disposição de referência. Reservar o destino contando
cabeçalhos, textos alinhados, entradas, configuração e pool, sem novo
cache ou segunda conversão dos valores. Reverter se os bytes mudarem.

### Pacotes 227–263 · XML, estado, inspeção e cores

Mesmo grafo de referência. Duas funções parse de AXML desambiguadas por
UID. O grafo não resolveu o chamador de files. A pesquisa na fonte
identificou app_snapshot.rs e separou o uso do caminho em projection.rs.
As contagens são de impacto upstream, inclusive testes, não de frequência.

| Posição e método | Impacto | Consumidores, custo e decisão |
|---|---:|---|
| 227 parse | 2 | Autenticador, locale, parser e produto passam XML à implementação compartilhada. Não importar orçamentos exclusivos de drawable. |
| 228 drawable | 0 | Metadados de ícone limitam a 512 eventos e 512 KiB de orçamento. |
| 229 chunk_header | 7 | parse_xml e leitura de chunks conferem limites, alinhamento e tamanho antes de fatiar. |
| 230 spend | 5 | element debita inclusive namespace reutilizado. Não equiparar bytes lógicos a alocações. |
| 231 StringPool::parse | 0 | AXML e tabela de recursos mantêm fatia emprestada e calculam limites dos offsets com aritmética verificada. |
| 232 get | 3 | element decodifica somente índice usado. Não pré-materializar strings não referenciadas. |
| 233 utf8_length | 3 | 234 lê comprimento de um ou dois bytes, falha em truncamento. |
| 234 utf8_string | 3 | 232 usa o primeiro comprimento para localizar o segundo, valida o intervalo UTF-8 e cria o valor próprio. |
| 235 for_target | 6 | compat_changes e changes validam configurações e aplicam limite do dispositivo. BTreeMap preserva ordem e detecta IDs repetidos. O(n log n). |
| 236 parse | 1 | 238 valida nome, estados não padrão e unicidade antes de publicar o mapa. |
| 237 record | 0 | 241 intercala alteração na ordem do mapa sem cloná-lo e omite DEFAULT. Percurso linear. |
| 238 restore_component_states | 0 | binding e módulo restauram somente após parse integral. |
| 239 component_state | 1 | 226 e 240 consultam classe com padrão zero em O(log n). |
| 240 component_enabled | 0 | Projeções usam valor declarado apenas no padrão. |
| 241 set_component_state | 0 | 226 valida novamente existência e faixa, limita registro a 64 KiB, chama save antes de mudar memória. Duplicação de validação protege a entrada direta. |
| 242 digest | 1 | Avaliação constante sobre fontes de inspeção para versionar regras. Não é medição de execução. |
| 243 name | 8 | 246 e 248 formatam nome local pelo identificador. |
| 244 verdict | 8 | Mesmo valor textual de regras na leitura e na publicação. Preservar formato. |
| 245 examined | 9 | admission_check exige identificador válido e registro privado correspondente. Falta leva à inspeção. |
| 246 kept | 11 | 245 e 247 leem objeto limitado e comparam bytes. Não memorizar resultado entre acessos. |
| 247 remember | 14 | admission_check grava só se o registro válido faltar. A nova leitura observa outra publicação concorrente. |
| 248 keep | 9 | 247 publica por private_files. Falha permite reexame futuro. |
| 249 DexStream::new | 1 | Inventário inicializa acumulador e cabeçalho fixo uma vez por entrada. |
| 250 push | 1 | Inventário alimenta blocos sem guardar corpo. Conserva exclusão dos 12 bytes iniciais mesmo divididos entre leituras. |
| 251 finish | 0 | Valida comprimento, campos e checksum antes de retornar. Conservar erros distintos. |
| 252 parse_header_fields | 2 | 251 e parser de teste exigem assinatura, dígitos da versão, ordem de bytes e tamanhos compatíveis. |
| 253 is_dex_entry | 10 | inspect_internal distingue classes.dex de multidex decimal, recusa 1 explícito e zero inicial. |
| 254 label | 0 | fmt apresenta categoria estática de erro, sem alocação. |
| 255 new | 2 | read e from materializam mensagem apenas em falha. |
| 256 fmt | 0 | Display escreve categoria e detalhe no destino do chamador. |
| 257 from | 0 | Conversão de erro ZIP mantém categoria Archive e detalhe específico. |
| 258 colors | 4 | 260 converte cada linha da tabela fixada uma vez para dois inteiros hexadecimais. |
| 259 overlay | 1 | 263 serializa cabeçalho FRRO de 16 bytes. |
| 260 idmap | 2 | 263 gera chaves e valores em seções distintas. Reserva integral medida abaixo. |
| 261 word | 4 | 260 e 262 escrevem u32 little endian no mesmo vetor. |
| 262 text | 3 | 260 prefixa tamanho e alinha a quatro bytes. |
| 263 files | 0 | A preparação da sessão publica os dois arquivos em caminhos fixos. Sem cache ou alteração da projeção. |

Reconciliação adicional. parse_xml (2) é comum às duas entradas, element
(3) separa fim e início antes da leitura de atributos e compartilha namespace
via Arc. utf16_string (3) verifica o intervalo e decodifica pares sem vetor
intermediário. declares_component (1) consulta atividades e declarações
no manifesto antes da gravação. O método de erro read delega a new.

Resultado 260. O [piloto](../../../tests/reconstrucao/dynamic_colors.py)
comparou as 142 linhas da tabela em posições conhecidas, inclusive
alinhamentos, configuração e pool, totalizando 3.672 bytes do IDMAP
e 16 do FRRO. `2ZD1yuFD` comprovou igualdade mas contou apenas alocações.
Conferir o medidor em wire_text.py revelou o contador de realocações
separado. Em `rfjWmzrL` a asserção completa encontrou uma alocação e
sete realocações. Após reserva integral e rustfmt `B6AHpC9X`,
`evidence-run python3 -B -m unittest tests.reconstrucao.dynamic_colors`
passou 1/1 em `FA3uiS9u`, com uma alocação e zero realocações.
Rustfmt check passou em `x2GGVwqW`. Sem inferência de tempo ou RSS.

### Plano 275 e 298 · leitura do inventário

Item::read reserva 64 KiB a cada entrada. inspect percorre um componente
de forma síncrona e sequencial. Comparar 32 leituras independentes de
arquivos não APK, conservando tamanho consumido, interrupção recuperável,
falha de leitura e controles com e sem marca. Reutilizar só o espaço de
leitura no escopo de inspect. O hash e o reconhecimento do APK pertencem
a cada item. Preservar inspeções concorrentes independentes e evitar
reserva se walk falhar antes da primeira entrada. Reversão nos dois
arquivos privados do módulo.

### Pacotes 264–315 · inventário GApps e entrada de ícones

GitNexus context e impact por método, com leitura dos consumidores reais.
O custo de descompressão depende do conteúdo. O inventário e a cópia são
operações distintas. Inspeção de metadados não demonstra execução de APK
ou verificação de assinatura. O piloto de leitura usa um contador de bytes
como digest simulado.

| Posição e método | Consumidor, trabalho e condição de revisão |
|---|---|
| 264 Stamp::of | open e unchanged capturam identidade, tamanho e tempo de modificação pelo descritor. Não reabrir o caminho para validar. |
| 265 open | Confere tipo, índice ZIP, nomes, ausência de manifesto de APK e formato reconhecido antes de expor o inventário. Não abre componentes por antecipação. |
| 266 properties | Empréstimo constante das propriedades reconhecidas. |
| 267 components | Empréstimo da lista na ordem de descoberta. |
| 268 outside | Empréstimo separado de entradas externas aos grupos. |
| 269 walk | inspect e copy percorrem TAR/Lzip sob limites, validam prefixo, controle e tamanho e revalidam o arquivo após a visita. |
| 270 unchanged | 269 e 301 atualizam metadados e confrontam com o carimbo inicial. Não eliminar por já ter havido leitura. |
| 271 unproven | 265 identifica distribuições conhecidas sem suporte. Busca prefixos e limita leitura do atualizador. |
| 272 Kind::of | 275 classifica por pasta e extensão. Caminhos de overlay não se tornam APK candidato. |
| 273 group | count e saída textual agrupam por categoria sem alterar itens. |
| 274 reason | Texto agrupa motivos estáticos e os compara para ordenar. |
| 275 read | 298 lê conteúdo em blocos, retoma Interrupted e propaga demais erros. Hash e reconhecimento são locais ao item. Prova abaixo. |
| 276 place | 281 ignora a pasta inicial de densidade, devolvendo fatia sem cópia. |
| 277 push | 275 mantém sobreposição entre blocos e limita posições candidatas a 64. Não alimentar para overlay ou arquivo sem APK. |
| 278 finish | 275 confronta o diretório com as posições observadas no final da leitura. É indício estrutural. |
| 279 opened | 296 e 297 somam tamanhos do inventário consolidado por percurso linear. |
| 280 count | Consulta percorre os itens por grupo, sem contador global atualizado a cada mutação. |
| 281 alternatives | 296 usa BTreeMap de referências por destino. Preservar ordenação e candidatos alternativos. |
| 282 merge | 300 confronta chave componente e caminho por hash, rejeita conteúdo divergente e preserva primeira ocorrência na ordem de origem. |
| 283 new | Centraliza categoria e mensagem do erro sem novo registro. |
| 284 within | 269 e 298 acrescentam nome do componente no ramo de erro. |
| 285 fmt | Display escreve a mensagem no destino sem string adicional. |
| 286 from | Traduz erro de entrada e saída, distinguindo corrupção, caminho inválido, limite e operação não suportada. |
| 287 recognize | 265 exige instalador e propriedades de tamanho limitado antes de chamar 288. |
| 288 parse | Verifica UTF-8, chaves obrigatórias e unicidade, alfabeto e até 32 bytes por valor. |
| 289 components | 265 separa grupos e entradas externas, recusa nome vazio ou aninhado e exige quantidade suportada. |
| 290 Group::id | Identificador estático para saída estruturada. |
| 291 title | 297 usa título do grupo sem formatar por item. |
| 292 Kind::id | 296 distingue identificador do tipo da classificação por grupo. |
| 293 properties | 296 serializa propriedades da distribuição, preservando escape. |
| 294 component | 296 produz um objeto por componente. A string intermediária é candidata a escrita direta. |
| 295 amount | 297 mostra tamanhos em formato humano separado de valores numéricos do JSON. |
| 296 to_json | Percorre componentes, itens, alternativas e entradas externas. Preservar ordem e escapes. O piloto registrou 263 alocações novas no cenário de lista externa. |
| 297 to_text | Agrupa itens uma vez e ordena por motivo no grupo. Manter estabilidade e evitar novo percurso por categoria. |
| 298 inspect | 300 e consumidor avulso abrem apenas o componente pedido, recusam vazio e agora compartilham espaço entre leituras desse componente. |
| 299 copy | Visita até o fim mesmo após copiar. Segunda ocorrência ou falha posterior invalida a saída provisória. |
| 300 inventory | Hash do pacote, progresso e inspeção sequencial. Soma saturada até 16 GiB antes de merge. Não descontar duplicatas do limite. |
| 301 sha256 | Leitura por posição em blocos de 1 MiB, seguida de conferência de metadados. Não compartilhar obrigação com hash de cada item. |
| 302 Package::new | Fixture própria usa PID e contador atômico para distinguir amostras. |
| 303 Package::open | Encaminha descritor à mesma entrada 265. |
| 304 drop | Retira somente o arquivo do teste no fim da vida útil. |
| 305 component | Testes geram TAR próprio e comprimem no formato esperado. |
| 306 package | Combina os marcadores da distribuição com as entradas sintéticas. |
| 307 apk | Testa presença e ausência do marcador estrutural sem validar assinatura. |
| 308 failure | Abre fixture própria e exige falha de reconhecimento. |
| 309 failure_of | Projeta categoria de erro de 308 para casos negativos. |
| 310 launcher_metadata | Instalação e prévia analisam ZIP e manifesto sob limites e mantêm falha de ícone separada do rótulo. |
| 311 launcher_fields | 310 e inspect_permissions dispensam tabela se não há ícone pedido nem referência de rótulo. Reaproveitam a tabela para camadas. |
| 312 check_png | 311 e layer validam prefixo, IHDR e dimensões entre 1 e 2.048. Não é decodificação completa. |
| 313 reference | Requer referência de recurso para ícone e camadas. Preservar recusa de literal. |
| 314 resolve | 311 segue até oito referências com seleção por densidade e SDK e restrições de configuração. Manter limite e recusa de tipo. |
| 315 attr | Busca linear da primeira ocorrência por nome no elemento, sem mapa adicional. |

Resultado 275 e 298. O [piloto de catálogo](../../../tests/reconstrucao/catalog_calls.py)
não incluía a constante KIB real em `IuLC5fXO`. Reposta a origem das
constantes, `YdHpsd0b` mediu 128 alocações novas para 32 itens. A mudança
em inspect mantém um vetor local, preenchido sob demanda por read. Só
os n bytes lidos entram no processamento. Em `h8cz8m5q` os cinco casos
GApps passaram e duas fixtures de configuração falharam por falta de MIB.
Incluído o mesmo módulo real de constantes nessas fixtures. Rustfmt
indicou quebra de linha em `IUkYHjo2`, corrigida em `jMSTRhbc` e
conferida em `tifwBuXA`. O conjunto
`evidence-run python3 -B -m unittest tests.reconstrucao.catalog_calls`
passou 7/7 em `n8hBAnJo` com 97 alocações novas. Contagem de chamadas
de análise [0, 2, 0, 0, 0, 0, 0] para overlay, app e cinco outros tipos.
Sem extrapolar a economia para RSS ou tempo da distribuição real.

### Plano 340 · ABIs do resumo de inspeção

outline hoje copia cada ABI antes de ordenar e deduplicar. Comparar
listas sem biblioteca, uma ABI, arquiteturas desconhecidas, duplicatas
intercaladas e caminhos inválidos. Medir separadamente os nomes das ABIs,
sem atribuir custo de abertura do ZIP ao algoritmo. Ordenar referências e
transferir somente nomes distintos para o resultado se o ganho justificar
o vetor intermediário. Sem alterar a inspeção completa nem reutilizar
um resumo como validação. A inclusão de inspection/inventory.rs em RULES
invalida resultados persistentes de inspeção ao mudar o arquivo.

### Pacotes 316–366 · vetor, inspeção e inventários

Context e impact individuais em 7f4b1b22 com os homônimos de Declares
conferidos por UID e impl. O grafo resolve 20, 28 e 10 símbolos upstream
pelos métodos do trait e zero pelos métodos concretos. Não inferir desuso
ou remover implementações. As contagens de custo abaixo são por entrada
ou consulta, salvo a medição isolada de 340.

| Posição e método | Consumidor e decisão |
|---|---|
| 316 color | gradient resolve cor literal ou referenciada. Preservar erro de tipo. |
| 317 number | Gradientes, viewport e paths exigem valor finito com módulo até 65.536. |
| 318 path_data | 325 verifica início, tamanho e alfabeto antes de incluir dados no SVG. |
| 319 viewport | 320 exige vetor completo e dimensões iguais de pelo menos uma unidade. |
| 320 vector | launcher_fields compõe camadas em uma string. Manter recusa de fundo de cor não opaca. |
| 321 draw | 320 distingue cor, PNG e caminhos vetoriais e aplica escala por camada. |
| 322 base64 | 321 codifica PNG diretamente no texto por grupos de três bytes com padding. Não confundir com alfabeto URL de 179. |
| 323 paint | 325 resolve preenchimento ou contorno, recusa tipo não suportado e evita cor invisível. |
| 324 gradient | 323 limita a 16 paradas e dá precedência a itens explícitos. |
| 325 paths | 321 percorre eventos, limita grupos aninhados a oito e controla bytes gerados. |
| 326 inspect_file | Encadeia leitura limitada e inspeção integral, sem modo implícito de confiança. |
| 327 read_file | Abre o arquivo uma vez, entrega o descritor a read_stream. |
| 328 peek_manifest | 329 e 335 abrem apenas o manifesto limitado, com parser escolhido explicitamente. |
| 329 unverified_manifest_light | Visibilidade e bibliotecas podem dispensar tabela de recursos. Não autoriza execução. |
| 330 with_peeked_entry | 331 e 332 usam entrada armazenada com intervalo, comprimento e CRC validados ou leitura limitada. Revalidar comprimento após uso. |
| 331 unverified_manifest_for_providers | owner_of consulta recursos somente se providers têm referências. |
| 332 resolve_manifest_components | 333 consulta tabela apenas sob demanda do manifesto. |
| 333 unverified_manifest | Consumidor de aplicação compõe 329 e 332. Sem promoção do resultado a inventário verificado. |
| 334 provided_libraries_from_file | resolve_optional_libraries_cached seleciona parser de plataforma ou leve e recusa auto_verify. |
| 335 platform_manifest_from_file | 334 seleciona parse_platform na leitura parcial. |
| 336 platform_manifest | Leitura em memória do XML para contrato específico da plataforma. |
| 337 manifest_xml | 336 e revisão de produto extraem manifesto com orçamento limitado. |
| 338 read_manifest | 337 e 339 exigem entrada de manifesto e compartilham o orçamento recebido. |
| 339 whole_manifest | 340, 344 e manifest_from_bytes resolvem recursos sem reiniciar orçamento. |
| 340 outline | prepare, bind_installed_worker e authorize precisam das ABIs distintas, sem materializar todas as bibliotecas. Prova abaixo. |
| 341 inspect | check recebe inventário integral, incluindo DEX e bibliotecas. |
| 342 inspect_with_arm64_native_compat_and_digest | Autorização e análise de permissões podem fornecer digest e observador da compatibilidade por biblioteca. |
| 343 inspect_permissions | Reaproveita arquivo analisado de 344 para launcher_fields. Evitar nova análise do ZIP. |
| 344 inspect_internal | Lê entradas por fluxo e desconta orçamento. O caminho ARM64 que exige conteúdo completo pode reler a entrada. Manter a distinção até medir a frequência. |
| 345 Budget::read | Verifica saldo antes de leitura e desconta dados obtidos. Orçamento local por inspeção. |
| 346 extract_native_library | write_code e probe_apk validam caminho nativo e procuram a entrada pedida. Relação de ABIs alternativas só no erro. |
| 347 loadable_library | Criação e abertura vizinha usam cópia alinhada apenas quando elegível. Preservar retorno original se indisponível. |
| 348 built_for_4k | Lê até 4 KiB iniciais do arquivo antes de classificar. Não é comprovação de compatibilidade de execução. |
| 349 native_code_images | Encaminha bytes a 352 sem alegar verificação prévia. |
| 350 check | Compara digest esperado antes de criar a representação conferida, custo linear no APK. |
| 351 images | Consome a representação de 350 ao fornecer digest para 352. |
| 352 collect_images | Percorre ARM64 com orçamento, distingue intervalos do APK e de bibliotecas e preserva ausência de faixa executável quando necessário. Não alterar W^X. |
| 353 add_data | Agrega tipos e esquemas de atributos da declaração. Manter indicador de elementos não representados. |
| 354 accepts | Exige ação e categorias, incluindo DEFAULT, antes de aceitar dados. |
| 355 accepts_data | Respeita filtros sem dados e esquemas implícitos para MIME. Busca linear nos tipos e esquemas. |
| 356 same_type | Igualdade ou curingas sem alocação. Comparar tipo e subtipo após separador. |
| 357 page_aligned | Exige armazenamento direto e alinhamento do deslocamento, sem inferir alinhamento ELF. |
| 358 Inventory::sha256 | Empréstimo do identificador integral pelo trait. |
| 359 Inventory::manifest | Empréstimo do manifesto integral pelo trait. |
| 360 Inventory::has_native | Percorre bibliotecas até localizar ABI ou qualquer biblioteca pedida. |
| 361 Outline::sha256 | Empréstimo do digest fornecido a 340, sem novo cálculo. |
| 362 Outline::manifest | Empréstimo do manifesto de 339. |
| 363 Outline::has_native | Percorre apenas ABIs distintas. Não substitui a inspeção de ELF. |
| 364 abis | Ordena e deduplica referências para apresentação. Custo O(n log n) sem copiar nomes. |
| 365 native_abi | 340, 344, 346 e 352 reconhecem exatamente lib, ABI e arquivo .so em três segmentos. |
| 366 dex_order | 344 ordena numericamente as entradas multidex já selecionadas. |

Adições. read_stream (12) limita a leitura ao máximo mais um byte e
check_apk_size (13) distingue excesso de leitura válida. manifest_from_bytes
(0) usa 339. A lista de ABIs em 340, ao contrário da resposta de 364,
precisa sobreviver à destruição do arquivo.

Resultado 340. O [modelo](../../../tests/reconstrucao/outline_abis.py)
extrai a projeção e native_abi. Em `XaRp1k64`, para 97 bibliotecas e
três nomes distintos, houve 98 alocações e cinco realocações, com 128
posições no vetor retido. Após mover a cópia para depois da ordenação e
deduplicação de referências, foram cinco alocações e cinco realocações,
com três posições retidas. Para uma única biblioteca o custo aumentou
de duas para três alocações, sem realocação. O vetor temporário é o custo
da mudança. Rever se predominarem arquivos sem repetição.
`evidence-run python3 -B -m unittest tests.reconstrucao.outline_abis tests.reconstrucao.permission_query`
passou 4/4 em `voKDl5Gb` e rustfmt em `FwSOAEIm`. O modelo não mede o
ZIP, a latência ou o consumo de memória do processo.

### Plano 380–383 · bibliotecas Java

requested_java_libraries aloca o nome antes de detectar duplicata e
consulta REQUIRED duas vezes. Medir as duas operações com sequência
alternada de dois nomes, obrigatoriedade opcional promovida, ausência
de atributo, campo estranho, tipo incorreto e nome inválido. Preservar
ordem de primeira ocorrência e saída própria de provided_java_library_names.
O empréstimo deve terminar no limite do leitor do manifesto. Reversão
local em manifest/libraries.rs.

### Pacotes 367–390 · seleção e manifesto

| Posição e método | Consumidor, custo e critério |
|---|---|
| 367 label | Providers e componentes separam referência de recurso e literal próprio. Não resolver o rótulo na validação do atributo. |
| 368 known | validate consulta atributos por ID ou nome qualificado. Não substituir por comparação apenas de nome. |
| 369 validate | 370–372 rastreiam IDs vistos, aceitam apenas a política definida pelo chamador. Busca linear nas listas pequenas. |
| 370 check_attributes | Listas exatas em providers e serviços. Recusa desconhecido ou repetido. |
| 371 check_activity | project encadeia atributos da atividade e flags, sem concatenar vetores. |
| 372 check_asked | Alias usa listas separadas de campos pedidos e recusados. |
| 373 languages | prepare evita abrir ZIP sem recurso e limita XML a 64 KiB. |
| 374 parse | Valida raiz, pares e fim, deduplica tags sem distinção de caixa preservando a grafia da primeira ocorrência e confere padrão. |
| 375 valid_tag | 374 verifica idioma, script e região na ordem. Custo linear nos bytes. |
| 376 xml_path | 373 e autenticador exigem recurso XML sob res/. |
| 377 new | Constrói filtro de serviço, separando prioridade e ordem de campos não representados. |
| 378 accepts | Consulta encaminhada à verificação compartilhada por filtro. |
| 379 accepted | Exige ausência de dados nessa via e verifica ação e inclusão de categorias. |
| 380 library_name | 382 e 383 validam nome literal até 255 bytes antes de devolver fatia emprestada. |
| 381 has_requested_java_libraries | 177 detecta em tempo constante quando falta resolução. |
| 382 requested_java_libraries | Unifica duplicatas mantendo primeira posição e promovendo opcional a obrigatória. A busca linear continua quadrática no pior caso de nomes distintos. |
| 383 provided_java_library_names | 177 e 334 exigem uma única propriedade e produzem nomes próprios. |
| 384 parse | Parser comum sem privilégios de plataforma nem captura de provider. |
| 385 parse_platform | 335 e 336 exigem nome android além do modo específico de análise. |
| 386 with_provider | settings_provider requer um único provider. Preservar essa restrição na captura de atributos. |
| 387 alias_pair | parse_as procura destino entre atividades precedentes. Qualificação repetida por alvo é candidata a prova com aliases. |
| 388 settings_path | Resolve caminho da preferência sob HOME informado. |
| 389 load_enabled | Preparação, provedor e CLI retornam falso em ausência, conteúdo divergente ou erro. |
| 390 save_enabled | CLI grava arquivo temporário e renomeia. O nome temporário é fixo, portanto a leitura do código não comprova serialização de escritores concorrentes. Persistência do host exige coordenação com platforms. Sem nova opção do Settings. |

Resultado 380–383. O [piloto](../../../tests/reconstrucao/manifest_libraries.py)
contou 64 consultas de REQUIRED e 33 alocações para 32 linhas alternando
dois nomes em `d7Ljjlr7`. Após consultar o campo uma vez e copiar o nome
somente na inserção, contou 32 consultas e três alocações, sem realocações.
`evidence-run python3 -B -m unittest tests.reconstrucao.manifest_libraries tests.reconstrucao.catalog_calls`
passou 8/8 em `yXjNJdPO` e rustfmt em `6oErz6QZ`. O modelo usa
atributos sintéticos e o leitor real de bibliotecas.

### Plano 431 · categorias de filtros

write_filter materializa vetor de referências só para conhecer a contagem
de categorias distintas. Usar Writer::counted já disponível no Binder
com iterador da primeira ocorrência na ordem original. Medir alocações
de escrita com destino pré-reservado para zero, uma e 32 categorias
com repetições e não ASCII. Exigir os mesmos bytes. Manter lista de ações
independente e sem deduplicação. Reversão local ao vetor anterior.

### Pacotes 391–440 · Parcel e resolução

Símbolos write, write_to, write_squashed e primitivas distinguidos por
UID, tipo e posição no original. Os leitores de teste não substituem os
escritores da fila. Não reutilizar deslocamentos entre Writers ou respostas.
O custo por resposta é proporcional aos campos, conteúdo e listas, salvo
as buscas de categorias e padrões. A codificação não registra dados do
aplicativo no log.

| Posição e método | Consumidor, custo e decisão |
|---|---|
| 391 SharedLibraryInfo::builtin | 186 projeta nome e caminho da biblioteca interna. Manter classificação e versão. |
| 392 SharedLibraryInfo::write | 394 serializa campos da biblioteca, omissões e valores padrão em ordem fixa. |
| 393 ApplicationInfo::write_to | 219 escreve uma aplicação independente no destino. |
| 394 ApplicationInfo::write | 393, 395 e 426 iniciam a primeira aplicação com marcador zero e escrevem os campos completos. |
| 395 ComponentInfo::write_squashed | 397, 400 e 438 preservam a posição da primeira aplicação. As seguintes gravam deslocamento relativo. |
| 396 ActivityInfo::write | Entrada individual inicia sem posição anterior. |
| 397 ActivityInfo::write_squashed | 411 compartilha a posição, mantendo tema, modo de lançamento e demais campos da atividade. |
| 398 ActivityInfo::write_to | 428 escreve a atividade no Writer da resolução. |
| 399 ServiceInfo::write | 424 inicia posição independente para o serviço. |
| 400 ServiceInfo::write_squashed | 411 mantém permissão, flags e tipo do serviço após componente. |
| 401 ServiceInfo::write_to | 429 encaminha ao escritor de serviço individual. |
| 402 ConfigurationInfo::write | 411 codifica configuração e capacidades de entrada já projetadas. |
| 403 FeatureInfo::write_to | Destino externo recebe a mesma codificação de 404. |
| 404 FeatureInfo::write | 405 e 411 distinguem nome e versão de requisito gráfico. |
| 405 FeatureGroupInfo::write | 411 usa lista tipada de recursos e preserva ausência. |
| 406 PermissionInfo::of | complete move a descrição da definição e mantém informação do proprietário. |
| 407 PermissionInfo::write_to | Saída individual reutiliza os campos de 408. |
| 408 PermissionInfo::write_fields | 407 e 411 mantêm descrição e classificação da permissão. |
| 409 SigningInfo::oldest | complete seleciona primeiro certificado histórico ou atual, sem copiar até projetar. |
| 410 PackageInfo::write_to | 219 escreve cada pacote com posição inicial própria. |
| 411 PackageInfo::write | 410 e 427 compartilham aplicação entre componentes da mesma resposta. Manter cardinalidade, flags e assinaturas independentes. |
| 412 Out::int | Encaminha inteiro de 32 bits ao Binder. |
| 413 long | Preserva 64 bits inclusive timestamps. |
| 414 flag | Booleano no campo inteiro do Parcel, sem reduzir a byte. |
| 415 s8 | Encaminha Option ao Writer de string8. |
| 416 s8_array | Distingue ausência de vetor vazio, depois escreve itens em ordem. |
| 417 int_array | Comprimento e inteiros sem materializar bytes em vetor auxiliar. |
| 418 s16 | String por Writer::string ou marcador negativo. |
| 419 absent | Centraliza -1 usado em campos ausentes. |
| 420 byte_array | Grava comprimento, conteúdo e preenchimento a múltiplo de quatro. |
| 421 typed | Lista nula distinta da vazia e marcador presente para cada item não nulo. |
| 422 ItemInfo::write | Serializa campos comuns e delega metadata para 423. |
| 423 write_metadata | Conta bytes de texto e intervalos antes de codificar UTF-16. Unidades ficam vivas até o Bundle concluir ordenação. |
| 424 service_reply | info escolhe presença e 399 no envelope de 425. |
| 425 reply_with | Um Writer por resposta, sem copiar o vetor final. |
| 426 application_reply | info escolhe presença e 394 no mesmo envelope. |
| 427 package_reply | info escolhe presença e 411 no mesmo envelope. |
| 428 ActivityInfo::resolve_info | 433 recebe discriminante e escritor de atividade. |
| 429 ServiceInfo::resolve_info | 433 recebe discriminante e escritor de serviço. |
| 430 Matched::new | Conserva filtro emprestado, código de correspondência e pedido de conteúdo integral. |
| 431 write_filter | 433 preserva ordem e multiplicidade de ações e primeira ocorrência de categorias. Resultado abaixo. |
| 432 list | Auxiliar local antigo reaplicava o prefixo de tamanho em ações e categorias. Removido ao especializar ações de tamanho conhecido e usar counted em categorias. |
| 433 resolve_info | 428 e 429 compartilham codificação de filtro, prioridade, rótulo e ícone. Só inclui filtro completo sob demanda. |
| 434 PathPattern::accepts | Literal e prefixo dispensam vetores. Glob converte caracteres de ambos os lados. |
| 435 PathPattern::write | 438 mantém padrão e tipo juntos. |
| 436 glob | 434 delega combinações com escapes e repetição. A busca recursiva pode revisitar sufixos. Pendente prova de custo com casos de equivalência. |
| 437 ProviderInfo::write | Inicializa posição antes de 438 na resposta individual. |
| 438 ProviderInfo::write_squashed | Preserva autoridade, permissões e padrões após 395. |
| 439 write_list | 421 e 438 usam uma posição local para todos os providers da lista. |
| 440 write_to | Holder individual usa 437 e não compartilha posição com lista anterior. |

Resultado 431. Writer::counted tem impacto 9, foi reutilizado sem alteração.
Com Writer pré-reservado o [piloto](../../../tests/reconstrucao/parcel_info.py)
mediu 0, 1 e 1 alocações para zero, uma e 32 categorias distintas seguidas
das repetições em ordem inversa, em `X13nzTdq`. Após usar o prefixo já
percorrido como referência, houve zero alocações e zero realocações e os
bytes coincidiram nas três entradas. Comparar o prefixo original pode
exigir mais comparações quando há blocos longos de repetições antes de
outra categoria. A pior ordem continua quadrática. Não declarar ganho
de tempo. O conjunto `evidence-run python3 -B -m unittest tests.reconstrucao.parcel_info tests.reconstrucao.icon_parcel`
passou 10/10 em `0nuyMvcs`. Rustfmt indicou quebra de linha em
`4MNmqk9y`, ajustada em `54jrH0LY` e conferida em `eC1lh1Nk`.
ParcelInfo.test_filter passou novamente em `VNbbJhHP`.

Reconferência do grafo 0ff4ee7a. Context e impacto de 16 símbolos
atingidos até 383, incluindo Entry::parse desambiguado, mantiveram
os impactos anteriores e lacunas de chamadas cruzadas. Reavaliação
incremental no grafo posterior à integração permanece necessária.

### Plano 452 · permissões solicitadas

binding_check e o registro de permissões consultam requested. A leitura
clona nome e features antes de decidir se a linha entra na saída.
Validar cada tipo na mesma ordem e usar literal até a inclusão efetiva.
Medir nomes repetidos e exclusão por SDK. Cobrir feature existente,
ausente, inventário não fornecido, flags conflitantes e permissão implícita
de split. Não alterar concessões, chamadores ou consultas de autorização.

### Pacotes 441–471 · declaração, busca e registros

| Posição e método | Consumidor, custo e condição |
|---|---|
| 441 unsupported | Literais e números não modelados conservam Unsupported. Mensagem criada no erro. |
| 442 invalid | Falha estrutural das definições, árvores e pedidos conserva InvalidData. |
| 443 string | 451 pede nome próprio. 452 pode usar empréstimo antes de aceitar a declaração. |
| 444 literal | 443, 450 e agora 452 consultam texto sem conversão implícita de referências. |
| 445 int | 446, 451 e 452 exigem valor inteiro para campos numéricos. |
| 446 Described::read | 451 distingue atributo literal, referência e contexto de plataforma, inclusive flags de permissões perigosas. |
| 447 base | Extrai a parte base do nível de proteção sem remover os bits necessários à representação original. |
| 448 fix_protection_level | 451 normaliza a forma legada e elimina privilégio de fornecedor sem o bit exigido. |
| 449 permission_trees | Registro materializa árvore validada sem conceder permissão. |
| 450 visit_trees | 449 e 451 validam todas as árvores. Callback evita criar coleção quando só há validação. |
| 451 definitions | Admissão, registro e projeção observam árvores antes de definições. Conservar erro por declaração malformada. |
| 452 requested | Filtra por SDK e features, verifica flags divergentes e acrescenta compatibilidade e splits na ordem. Resultado abaixo. |
| 453 unique | 455 lê até detectar segunda ocorrência, sem materializar lista de atributos. |
| 454 empty | Parser cria estado inicial por atividade. Não compartilhar com o fallback da aplicação. |
| 455 observe | parse_as lê metadata de busca distinguindo valor local, ausência e informação ambígua. |
| 456 activity_index | 457 exige componente único e alvo direto, anterior e único para alias. Busca linear, no máximo mais um percurso para o alvo. |
| 457 lookup | Resolve metadado local antes do padrão e preserva a distinção entre componente ausente e resultado desconhecido. |
| 458 state_hash | 459 combina identificador, nome e autoVerify segundo ordem de publicação. |
| 459 add | document rejeita colisões por nome, hash e ID. Percurso linear por inclusão. Avaliar cardinalidade real antes de propor índices adicionais. |
| 460 write | document publica ativos e legados na ordem estabelecida. APEX não entra na coleção legada. |
| 461 emit | 463 e 464 emitem tipo e tamanho aplicável, continuando no mesmo documento. |
| 462 start_package | 498 cruza resultado do scan, identidade, caminho e ABI antes de emitir a entrada do aplicativo. |
| 463 write_header | Preservar timestamps, caminho, UID de aplicação e campos específicos do sistema na ordem esperada. |
| 464 permissions | 498 organiza definições e árvores em mapas ordenados, recusa colisões em vez de sobrescrever sem aviso. |
| 465 framework_time | Extrai registros de pacote e exige caminho do framework. Ausência não equivale a formato inválido. |
| 466 core_shell | 469 confronta UID e identidade compartilhada de shell nas duas tabelas. |
| 467 recorded | Lê versão e SDK tipados, delega vínculo da instalação a 469. |
| 468 validate_code_path | 469 valida bucket, pacote e dois segmentos com padding. Não confundir com o teste de prefixo da projeção. |
| 469 from_records | 467 e 471 conferem UID, código e dados do aplicativo mantendo empréstimo dos registros de entrada. |
| 470 PackageRecords::read | 495 constrói índice de registros uma vez e passa a 471. |
| 471 from_rows | Reaproveita linhas já disponíveis e valida a identidade antes de expor a projeção. |

Resultado 452. O [leitor isolado](../../../tests/reconstrucao/requested_permissions.py)
viu 32 alocações para 32 linhas filtradas e 65 para 32 repetições de
nome e feature em `H0GBsGoQ`. Com empréstimo até a inserção houve
respectivamente zero e duas, sem realocações.
`evidence-run python3 -B -m unittest tests.reconstrucao.requested_permissions tests.reconstrucao.package_visibility tests.reconstrucao.parcel_info`
passou 13/13 em `xV7KPBZv` e rustfmt em `s0VYgA9G`. A fixture simula
atributos e presença de recurso. Não comprova concessão no Android.

### Pacotes 472–501 · publicação inicial

| Posição e método | Consumidor, custo e condição |
|---|---|
| 472 certificate_metadata | Vinculação e recibos leem metadados de assinatura no ZIP. Não tratar como verificação de autenticidade. |
| 473 check_external_certificate | 474 confronta certificado externo com os já presentes na imagem. |
| 474 new | Exige correspondência do pacote e inventário admitido antes de 476. |
| 475 authenticated | Verifica se o inventário pertence aos bytes já autenticados antes de consumir o resultado. |
| 476 with_signing | Entradas de instalação compartilham geração dos dois identificadores de caminho. Não reutilizar identificadores entre instalações. |
| 477 ImageApk::parse | Diferencia recurso do framework e APK de imagem. Recusa autoVerify não suportado. |
| 478 provided_java_library_names | Encaminha a 383 sem novo parser. |
| 479 name | Empréstimo do nome do manifesto, usado na publicação e indexação. |
| 480 image_entry | 483 valida caminho, versão, SDK e relação entre UID compartilhado e plataforma antes de montar campos. |
| 481 allocate | 483 exige android primeiro e nomes únicos, aloca IDs segundo pacote e UID compartilhado. |
| 482 image_permissions | 483 vincula o registro à aplicação, imagem e splits. Preservar chamada única à origem de splits. |
| 483 scan | 495 e 496 sequenciam alocação, permissões e análise de cada entrada na ordem da imagem. |
| 484 guest_abi | 488 diferencia ausência de código, presença ARM64 e ABI não suportada. |
| 485 select_libraries | 491 e testes separam extração, entrada armazenada e cópia por alinhamento. Não alterar restrições do host. |
| 486 with_splits | Exige sequência exata de splits admitidos antes de associar referências. |
| 487 splits | Empréstimo da fatia já vinculada, sem recriar inventário. |
| 488 abi | 491 percorre biblioteca base e splits sem concatenar listas. |
| 489 inventory | Devolve a referência ao inventário associado. |
| 490 apk | Devolve os bytes associados, sem abrir caminho novamente. |
| 491 extracted_libraries | Sem ABI evita scan adicional. Quando há bibliotecas, segue flags da aplicação e 485. |
| 492 code_path | Reutiliza o caminho da identidade já criada. |
| 493 stamp | 498 distingue aplicação e imagem. Na atualização consulta os registros anteriores antes de preservar ou alterar tempos. |
| 494 restrictions | 495 valida presença da plataforma, unicidade de nomes e inodes CE/DE e grava a aplicação inicialmente parada. |
| 495 files | Valida cardinalidade da resposta de criação de dados antes de associar pares, cruza registros e restrições antes da lista. |
| 496 updated | Reanalisa imagem e recupera registros e domínios anteriores. Não reaplicar caminho de instalação limpa. |
| 497 fresh_document | Encaminha o estado inicial a 498 sem depender de registros anteriores. |
| 498 document | Ordena entradas, controla colisões, coordena horários e tabelas de assinatura por documento. Não manter estado entre publicações. |
| 499 list | Confronta versão, SDK, UID, caminho e regras da aplicação. Recusa colisão na ordenação e confere o inventário da imagem. |
| 500 system_se_info | 495 e 501 formam o contexto da imagem a partir do mesmo contrato. |
| 501 system_row | 499 valida campos tipados, diferencia linha da aplicação, exige pacote de sistema e campos sem espaços antes da emissão. |

Nenhum novo serviço, opção administrativa ou interface de IPC neste
recorte. Despacho entre módulos e estruturas geradas exigem a conferência
incremental dos consumidores após atualização do grafo.

Retorno do coordenador. O filtro package::permission_decl passou 5/5 em
`W9sswxRU`. A seleção e o registro foram confirmados em `r0pVpOIK`.

### Plano 583 · consulta repetida

once recebe ação, tipo e esquema. Uma repetição idêntica é permitida,
mas substitui a String pelo mesmo texto. Verificar uma sequência de 32
valores e uma divergência. Reter o primeiro valor sem alterar a recusa
nem a representação das consultas. Reversão local em visibility.rs.

### Pacotes 502–563 · restrições, assinaturas e cache

Consulta de relações e impacto por método. Sem mudança nos contratos
de assinatura, verificador, autenticação ou autorização. As leituras
estáticas abaixo não comprovam validação de APK.

| Posição e método | Consumidor, custo e condição |
|---|---|
| 502 on_component_use | commit_component_use altera apenas stopped e nl do pacote consultado, preservando os demais bytes. |
| 503 data_inodes | 505 valida o par CE/DE positivo e distinto, sem aceitar par parcial. |
| 504 package_state | Leitura e recuperação montam o registro de instalação antes da projeção de usuário. |
| 505 state | Cruza pacote, usuário, instalador e inodes. Não decidir somente pela presença de uma linha. |
| 506 time | 508 exige tipo de timestamp e milissegundos positivos. |
| 507 shell_installed | 505 confronta a presença de shell nos dados de usuário com a imagem. |
| 508 user_state | 502 e 505 compartilham leitura de primeiro uso e estado parado. |
| 509 info | Projeta certificado, esquema e histórico para saída própria. Distinguir custo de projeção de verificação. |
| 510 check | Compara resultados autenticados com metadados, inclusive a ordem do histórico. |
| 511 admitted | Entrada para bytes de artefato conhecido encaminha a 512. |
| 512 admitted_with_digest | 511 e 513 verificam tamanho, identidade e assinatura admitida antes de devolver metadados. |
| 513 signing_info_with_digest | prepare projeta informação de pacote admitido sem promover origem desconhecida. |
| 514 platform_signing_info | platform_package lê metadados da imagem própria, preservando origem distinta. |
| 515 verified_signing_info_with_digest | Usa a verificação externa e os mesmos bytes para construir a resposta. |
| 516 verified_signing_info_from_file | Arquivo com tamanho limitado, confirma identidade antes de expor a projeção. |
| 517 authenticated | 475 associa o inventário à verificação de bytes e delega a 518. |
| 518 authenticated_with_digest | Confronta digest e dados de assinatura por 510. Não dispensar a correspondência. |
| 519 install | Tabela por documento valida e deduplica chaves públicas. Busca linear por identidade. |
| 520 package | Resolve o índice da chave e encaminha a sequência de certificados. |
| 521 signatures | 520 escreve atual e histórico com permissões associadas. |
| 522 certificate | 521 valida comprimento e emite bytes só na primeira ocorrência do índice. |
| 523 finish | Conclui tabelas de chaves do documento. Nunca reutilizar índices entre documentos. |
| 524 take | Retira campo fixo com falha por truncamento. |
| 525 word | Lê inteiro do campo já delimitado. |
| 526 prefix | Separa fatia e restante apenas dentro do limite. |
| 527 field | Combina tamanho e prefixo sem copiar a carga. |
| 528 metadata | Identifica blocos e distingue versões sem equivaler a autenticação. |
| 529 single | Caminho de registro único encaminha à leitura delimitada. |
| 530 for_device | Escolhe o registro aplicável ao dispositivo, preservando validações de formato. |
| 531 one | Leitura de dados de um assinante e metadados associados. |
| 532 proof_of_rotation | 531 interpreta histórico em ordem para confronto posterior. |
| 533 start | Documento usa propriedades e identificação de build, recusa caracteres que alteram a estrutura. |
| 534 settings_provider | Exige imagem esperada e único provider antes de 535. |
| 535 derive | Confere pacote, UID compartilhado, classe, perfil e autoridade antes de montar a resposta. |
| 536 cache_dir | Resolve raiz absoluta de HOME. Cache ausente não equivale a verificação anterior. |
| 537 open_cache_dir | Percorre componentes, proprietário e modo privado, criando apenas sob pedido. |
| 538 format_cache_entry | Registra versão do verificador, identidade e tipo de resultado. |
| 539 read_cached | Valida objeto privado e distingue prova para armazenamento de verificação integral. |
| 540 write_cached | Publicação local do resultado tipado, sem alterar o retorno do verificador. |
| 541 from | Traduz status do processo para estado do verificador. |
| 542 installed | Projeta os assinantes da instalação para comparação. |
| 543 fmt | Diagnóstico textual de estado, sem novo acesso ao arquivo. |
| 544 same | Ordenação das listas próprias conserva multiplicidade. Comparação O(n log n) e cópias, sem alterar o contrato. |
| 545 has | Considera assinante atual e permissões históricas conforme pedido. |
| 546 allow | Compartilhado por atualização e atendimento. Manter direção da comparação. |
| 547 may_update | Avalia atualização e rollback separadamente. |
| 548 shares | Distingue caso de múltiplos assinantes e relação histórica. |
| 549 serves | Confronta provedor e cliente preservando as permissões solicitadas. |
| 550 who | Projeção por empréstimo do resultado verificado. |
| 551 fmt | Formata erro do verificador no destino. |
| 552 from | Traduz erro de entrada e saída sem simular sucesso. |
| 553 drop | Remove a área privada pertencente ao verificador. Não compartilhar diretório entre chamadas. |
| 554 verifier | Seleciona verificador compatível com o perfil e confere o artefato local antes de usá-lo. |
| 555 diagnose_file | CLI observa estado do arquivo, distinto da admissão de bytes. |
| 556 verify_bytes | Entrada direta encaminha a 557. |
| 557 verify_bytes_with_digest | Usa o digest conhecido na verificação integral. |
| 558 verify_file_with_digest | Origem por descritor, mesma autoridade de verificação. |
| 559 verify_for_storage | Entrada para armazenamento encaminha a 560. |
| 560 verify_for_storage_with_digest | Mantém escopo do resultado de armazenamento ao chamar 561. |
| 561 verify_snapshot_cached | Coordena consulta de cache e chamada externa conforme a origem. Não alterar distinção de modos. |
| 562 hex_digest | Símbolo local ausente. Alias de admission::hex vindo de core/foundation/identity.rs, confirmado no grafo com impacto 10. |
| 563 parse_verified | 539 e 561 validam resultado ligado ao identificador esperado. |

### Pacotes 564–605 · configuração do sistema e visibilidade

| Posição e método | Consumidor, custo e condição |
|---|---|
| 564 unsupported | 568 produz erro de configuração não modelada. |
| 565 check | 177 liga bibliotecas à requisição exata do manifesto. |
| 566 resolved | Retorna empréstimo da resolução já autorizada. |
| 567 resolve_absent_optional_libraries | 568 sem lista de JARs preparados não promete suporte a biblioteca presente. |
| 568 resolve_java_libraries | Cruza configuração, imagem e JARs preparados. Distingue ausência opcional de obrigatória ou inventário incompleto. |
| 569 new | Collector recebe política de pouca memória por leitura. |
| 570 add | Acumula versão de recurso por nome. Evitar estado compartilhado entre perfis. |
| 571 read | Percorre tokens com raiz, limites de profundidade, partição e flags. Coleta bibliotecas, permissões e recursos. |
| 572 splits | Empresta a lista para consulta sem movê-la. |
| 573 take_splits | 495 e 496 transferem conteúdo na construção do registro. |
| 574 package_list_gids | 499 valida grupos apenas quando a projeção depende deles. |
| 575 finish | Consolida recursos com estado do dispositivo e exclusões. |
| 576 has | 452 usa versão mínima por nome. |
| 577 iter | Projeta recursos sem construir segunda lista. |
| 578 invalid | Erros de XML são explícitos e locais à configuração. |
| 579 unescape | 581 decodifica entidades válidas e recusa formato desconhecido. |
| 580 is_name | 581 valida identificadores de tag e atributos. |
| 581 tag | Lê atributos e detecta repetição, com conjunto auxiliar acima do limite local. |
| 582 tokens | 571 e 235 compartilham a tokenização, sem unificar semântica das raízes. |
| 583 once | read e 585 preservam a primeira ação, tipo e esquema. Resultado abaixo. |
| 584 text | Distingue nome literal, valor ausente e referência em consulta. |
| 585 add_data | Reconstitui subtipo aberto, registra restrições não modeladas e delega unicidade a 583. |
| 586 has_data | 588 detecta esquema ou MIME sem materializar cópia. |
| 587 reaches | 588 avalia ação e categorias antes do teste de dados. |
| 588 matches | Mantém correspondência, ausência e incerteza distintas quando o inventário não cobre o filtro. |
| 589 in_sight | owner_of e visible_packages só recebem lista explícita quando suficiente. |
| 590 offers | 592 só trata como prova uma autoridade de provider exportado e modelado. |
| 591 seen_by_all | 592 observa política aplicável e estado do provedor, sem ampliar escopo do chamador. |
| 592 sees | Combina pedido, destino e filtros. Incerteza não concede acesso. |
| 593 shown | Diagnóstico limita formato e tamanho do nome da configuração. |
| 594 refused | Informa o campo sem registrar valor privado. |
| 595 changed_names | Compara imagens secure e ordena nomes para diagnóstico. |
| 596 field | Acesso por chave ao registro tipado sem serialização. |
| 597 audio | Valida perfis previstos de volume e presença de volume_music. |
| 598 secure | Exige registro android_id antes da comparação. |
| 599 validate_default | Confere origem, tipo e valor padrão, incluindo campos adicionais admitidos. |
| 600 provision | Valida remoções, valores e evidência da programação durante configuração. |
| 601 capture | Mantém bytes originais para verificação de reabertura. |
| 602 verify | Distingue primeira configuração e reabertura. Não aceitar identidade regenerada nem equivalência parcial. |
| 603 random_v4 | Formata uma identidade por pedido a 604. |
| 604 random_bytes | Entropia vem da plataforma. Preservar versão e variante antes do retorno. |
| 605 label | Emite hexadecimal e separadores em vetor fixo de 36 bytes. |

Resultado 583. Antes da mudança, o [piloto](../../../tests/reconstrucao/package_visibility.py)
observou 32 alocações em 32 ações idênticas em `tDkZWA5S`. A versão atual
aloca uma vez em cada sequência de ações, tipos ou esquemas. A entrada
divergente continua falhando sem substituir o valor anterior.
`evidence-run python3 -B -m unittest tests.reconstrucao.package_visibility`
passou 8/8 em `ocKDv0kn` e rustfmt em `49RUZemP`. O contador isola once,
não a formatação prévia do subtipo aberto em 585.

Posições 606–625 preservadas para environment conforme frentes_onda2.tsv.

### Plano 640 · busca de classe em serviços e receivers

declared, impacto 9, é chamado por receiver_info e service_info. Qualifica
cada nome criando strings temporárias mesmo sem correspondência. Usar a
comparação emprestada de Element::is_class, distinguindo nome ausente ou
vazio de classe diferente. Manter rejeição de referência e detecção de
duplicata mesmo depois de encontrar a classe. Testar lista de 32 com
formas relativas, simples e qualificadas, erro posterior e ausência.
Reversão local nos dois arquivos se a ordem de recusa mudar.

### Plano 684 · validação do nome do pacote

is_package_name forma vetor de segmentos só para confirmar a presença
do separador e verificar cada trecho. Testar equivalência com o predicado
anterior em entradas geradas, inclusive vazios, pontos repetidos, início
numérico, sublinhados e caracteres não ASCII. Exigir zero alocações.
Preservar as exceções do chamador para a plataforma. Não alterar
valid_package do installd, que aceita outra gramática.

### Pacotes 626–698 · aplicação e recursos

GitNexus context e impact por posição, complementados pela origem dos
atributos, despacho de consultas e consumidores das projeções. A resolução
de referências não muda o contrato de admissão de pacotes. O mecanismo de
compatibilidade de assinatura existente não foi alterado.

| Posição e método | Consumidor, custo e condição |
|---|---|
| 626 attr | A definição local não está mais em app_info. A tabela e o construtor de atributos ficam em constants/android/manifest.rs. |
| 627 package_list_row | 499 confronta pacote, UID, diretório e contexto. GIDs exigem representação válida antes de formar a linha. |
| 628 supports_native_display | Avalia SDK, limites de largura e flags cumulativas sem consultar estado externo. |
| 629 is_test_only | Verificação de bit. Não dispensar controles de instalação pelo tipo de pacote. |
| 630 is_system_or_platform_signed | Distingue indicador de sistema e condição da plataforma. Não substituir por prefixo de nome. |
| 631 needs_legacy_build_serial | Aplica limiar de SDK e exceção de aplicação instantânea. |
| 632 unsupported | Classe de erro de campo não representado. |
| 633 invalid | Classe de erro estrutural, distinta da anterior. |
| 634 set | Atualiza flags durante a projeção sem registro global. |
| 635 version | Combina os dois componentes da versão longa. |
| 636 parse_base | 177 e 181 conferem declaração, SDK e defaults antes de montar projeções. Evitar executar parser completo para obter somente um campo. |
| 637 application_info_with_libraries | Valida flags e dependências antes de 187. |
| 638 package_info | Entrada para o caso sem bibliotecas adicionais. |
| 639 package_info_with_libraries | Compartilha o parser de declaração e a projeção de aplicação. Informações condicionais ficam em complete. |
| 640 declared | 642 e 643 verificam toda a lista em ordem. Comparar sem materializar nomes não solicitados. |
| 641 matches | Combina estado habilitado e máscaras de direct boot. |
| 642 receiver_info | Resolve declaração, estado, flags, processo e metadata condicional. Não publicar componente filtrado. |
| 643 service_info | Verifica também a completude da lista e usa flags específicas de serviço. |
| 644 foreign_with_libraries | 195, 645 e 646 montam a aplicação estrangeira com bibliotecas resolvidas. |
| 645 offered_with_libraries | Encaminha a projeção de serviço externo só após construir identidade apropriada. |
| 646 offered_activity | Confere presença antes de criar aplicação e consultar a atividade. |
| 647 accepting | Seleciona filtros por declaração, rejeita atributo não modelado e preserva ordem de prioridade. |
| 648 matching_services | Confere lista de serviços antes de delegar a 647. |
| 649 matching_receivers | Mesma operação para receivers, com inventário próprio. |
| 650 accepting_services | Projeta nomes de 648, sem devolver o filtro ao chamador que não o pede. |
| 651 accepting_receivers | Projeta nomes de 649. |
| 652 described_services | 202 consulta classe e recurso de metadata para a ação do autenticador. |
| 653 named | 212 lê sujeitos do Parcel segundo o código, incluindo UID, componente, autoridade ou conjunto. Não substitui validação de despacho. |
| 654 identity | Consultas Binder distinguem nome, UID e identidade comprovada. Preservar recusas de assinatura não lida. |
| 655 real_signing | 654 exige a identidade real disponível no registro. |
| 656 check_alias | 659 distingue suporte a permissão conforme o alias. Duas listas temporárias por chamada são candidatas a medição. |
| 657 launcher_info | Usa 659 no modo de atividade principal. |
| 658 activity_info | Usa 659 para classe específica e filtra direct boot. |
| 659 project | Garante unicidade e habilitação, verifica alvo direto anterior e defaults por SDK. Não buscar alvo em outra aplicação. |
| 660 alias_info | Aplica os campos do alias, preservando o escopo da atividade original. |
| 661 values | Seleciona valores mutáveis da metadata para a resolução. |
| 662 last_of | Parser associa filho à declaração mais recente do tipo correto. |
| 663 component_references | Iteração mutável compartilhada por detecção e resolução sem inventário global de referências. |
| 664 own_themes | Identifica temas aplicáveis no próprio manifesto. |
| 665 is_see_through | Consulta os temas resolvidos antes de decidir transparência. |
| 666 needs_resources | 332 e 339 evitam leitura da tabela sem referência necessária. |
| 667 has_component_references | Procura primeira referência processável antes da resolução completa. |
| 668 has_provider_references | 331 restringe o trabalho à necessidade dos providers. |
| 669 resolve_components | Cruza recursos de componente e tema. Conservar referências ambíguas em vez de escolher configuração arbitrária. |
| 670 unknown_feature_flag | 450, 451 e 452 tratam explicitamente declarações condicionadas. |
| 671 plain | Seleciona valor de atributo simples, sem confundir com identidade Android. |
| 672 find | Busca por ID ou nome no namespace aplicável. Usado também por atributos de componente e permissão. |
| 673 needs_splits | Lê a exigência de partes adicionais. |
| 674 isolates_splits | Distingue isolamento de exigência de splits. |
| 675 split_types | Projeta tipos fornecidos e exigidos em coleções separadas. |
| 676 revision | Mantém revisão de split separada da versão longa do pacote. |
| 677 has_components | Testa presença de componentes declarados sem projetá-los. |
| 678 declared_permission_names | Obtém apenas nomes de permissões declaradas, sem indicar concessão. |
| 679 string | Retorna literal próprio para consumidores que o preservam. |
| 680 process | Extrai processo declarado sem decidir autorização de processo global. |
| 681 int | Extrai inteiro tipado. |
| 682 sdk | Conserva valor numérico ou literal até decisão de compatibilidade do SDK. |
| 683 qualify | Resolve nome simples e relativo em relação ao pacote. Não fundir com 166 sem comprovar equivalência de vazio. |
| 684 is_package_name | 627, 459 e absent verificam separador e segmentos. Eliminar vetor intermediário sem alterar a gramática. |
| 685 is_official_microg | 688 exige identidade e pacote correspondentes. |
| 686 is_official_microg_companion | Regras de instalação e 688 usam a identidade específica do companion. |
| 687 is_play_store | Perfil e instalação verificam a combinação admitida, não o nome isolado. |
| 688 may_report_google_signature | Identidade, visibilidade e 689 consultam a opção explícita sem modificar a verificação real. |
| 689 effective_signing | reported_signing projeta resultado somente para consulta habilitada e aplicável. |
| 690 chunk | Separa fatia após conferência de cabeçalho e tamanho. |
| 691 lookup | 314, 376 e 669 consultam configurações e pool sem converter a tabela inteira em objetos. |
| 692 complex_entries | 698 valida estrutura de mapas e entrega entradas complexas. |
| 693 types | Encaminha somente o pacote e tipos aplicáveis após validar estrutura e pool. |
| 694 entry | Confere índice e intervalo antes de devolver a entrada. |
| 695 entry_value | Distingue ausência de erro e projeta tipo e dados. |
| 696 version | 697 e 698 distinguem configurações simples com versão das qualificadas. |
| 697 boolean | Segue até oito referências com seleção compatível de SDK. |
| 698 see_through | Resolve estilo e ascendentes com profundidade limitada, conservando precedência de janela flutuante e translúcida. |

Resultado 640. A [fixture](../../../tests/reconstrucao/component_projection.py)
encontrou 64 alocações na busca da última classe relativa de 32 em
`5pPI5t5s`. O novo class_match permite a 164 continuar tratando ausência
como falso e a 640 exigir nome válido. Serviços e receivers tiveram zero
alocações para a busca válida. Nome ausente, vazio, referência e duplicata
posterior mantiveram a classe de erro. Os quatro módulos component_projection,
package_snapshots, provider_comparisons e package_process_names passaram
12/12 em `Q47HdxoE`, rustfmt em `AgcSwkhs`.

Resultado 684. O primeiro gerador repetia entradas de um e dois segmentos
em `6rtn2cwB`. Após remover as repetições, `cpdIqeEZ` confirmou 819
alocações para 819 candidatos distintos. O novo predicado teve zero
alocações e coincidiu com o anterior em cada entrada.
`evidence-run python3 -B -m unittest tests.reconstrucao.component_projection tests.reconstrucao.package_snapshots tests.reconstrucao.package_visibility tests.reconstrucao.manifest_libraries`
passou 20/20 em `IzYXyBpj`. Rustfmt da fachada sem recursão passou em
`PVQl1DEy`. Reabrir os consumidores de class_match após indexação.

A leitura 67–605 e 626–698 cobre 612 posições da fila preservada. É um
checkpoint, sem encerrar a revisão de métodos adicionados, oportunidades,
relatório incremental ou revisão independente. Próxima fila activity 2.

## Activity · seleção de contas

Retomada em `fbf40be9`, GitNexus `0ff4ee7a`. Recibos nativos comunicados
pelo coordenador para pacotes incluem `W9sswxRU` (5 permission_decl),
`U9ccGQNK` (visibility) e `KMxm4LyO` (22 no conjunto app_service,
app_info e permission_decl). Não somar casos repetidos.

Plano para 18, `accounts/choice.rs::account_choices`. O grafo omite
o consumidor de `handoff/request.rs` e os exercícios de `accounts.rs`.
A cada tela, após filtrar tipos, a autoridade lê todas as listas visíveis,
clona um tipo por nome, retém permitidos, ordena por seleção e corta
em 64. Comparar, no piloto de contas sintéticas, 64 e 4096 nomes com
selecionados tardios repetidos, erro ao fim e o mesmo limite separado de
adições. Preservar leitura, ordem estável e multiplicidade, limitando as
cópias aos candidatos que ainda podem entrar. Contar alocações com
listas pré-construídas. Reversão local à ordenação sem mudar a fachada,
o protocolo ou o consentimento. Nenhuma opção nova de Settings.

O piloto `tests.reconstrucao.account_choice.AccountChoice.test_bounded_choices`
falhou em `EHpFdbFj`, com 80 alocações e 1 realocação para 64 nomes,
4113 e 1 para 4096. Dois grupos de até 64, selecionados e demais, agora
preservam a ordem de chegada. Mantêm a seleção repetida no fim, as três
leituras e o erro da última. `evidence-run python3 -B -m unittest tests.reconstrucao.account_choice`
passou 8/8 em `XPsn6ojQ` e, com contagem impressa, `HL8BPYnX`.
Ambos os tamanhos deram 81 e 5. Custa uma alocação e quatro realocações
a mais no cenário curto. Nem as listas devolvidas pela fachada nem a
lista de tipos são limitadas por essa mudança. O filtro linear continua
no pior caso por candidato. Rustfmt pediu quebra em `l4keXd0d` e passou
em `JB05PjO4`. Teste nativo solicitado ao coordenador.

### Activity 2–83 · contas na autoridade

As posições abaixo usam a ordem da fila. Leitura de custo por chamada,
sem estimativa de frequência de uso. A autoridade avança por mensagens
e mantém as listas locais sob empréstimo exclusivo. GitNexus context e
impact complementados pelos despachos em fonte, inclusive para nomes
homônimos e consumidores indiretos.

- 2–12. `screen_in` lê entradas e objetos só para o Intent. `names_of`
  materializa o instantâneo antes de `add_chosen` entregar o pedido.
  `adding` busca pelo id limitado, `adding_told` e `adding_reply`
  conferem a fase e o destino. `adding_left` evita reler com resposta
  explícita. A inferência compara dois conjuntos por busca linear por nome,
  potencialmente quadrática. Medir cardinalidade antes de pagar um índice
  por tela. `show_adding` e `adding_finished` dependem da ordem dos
  eventos, `added` retira uma vez e `adding_failed` distingue falha de
  entrega. Manter diagnóstico de erro sem expor nomes.
- 13–23. `account` verifica a classe, `read` valida as listas antes de
  oferecer, `is_screen` separa o Intent, `label` projeta e `chosen`
  serializa a chave. 18 acima. `account_chosen` persiste a visibilidade
  só após decisão. `tell_choice` libera a referência após responder,
  `result` e `failure` convergem em `answer` com resultados distintos.
- 24–36. `retry` distingue negação, `line` limita caracteres exibidos,
  `bundle_of` desloca objetos e `screen` monta a tela. `id`, `consent`
  e `consent_of` correlacionam nó e componente. `token_allowed` consulta
  o dono. `ask_consent` limita pendentes, `consent_purpose` projeta
  texto. `end_consent` remove antes de persistir e responder,
  `drop_consents` pode deslocar várias vezes mas libera por vínculo e
  preserva a ordem de expiração. `consent_result` reflete o valor salvo.
- 37–45. `account_list` serializa a lista, `search_outcome` decide
  lista, seleção ou resposta direta. `find_authenticators` consulta
  registros externos, `authenticator` clona para atravessar mutações.
  `account_call` decodifica e registra recusa por código. `ask_account`
  e `account_for_other` exigem contextos diferentes do chamador.
  `rename_account` limita unidades UTF-16, `tell_account_news` envia
  notificações por intenção. Evitar cache entre pedidos e usuários.
- 46–64. `text` e `has` varrem entradas, `now_ms` consulta relógio.
  `answers`, `about_type`, `searches` e `owns` classificam códigos e
  nós sem armazenar estado. `put_text`, `put_strings`, `strings` e
  `bundle` preservam opcionais. `read` separa argumentos por código,
  os dois pares `write/receive` separam pedido e resultado com objetos,
  `account` materializa chave, `continues` orienta resposta e `handle`
  transfere referência. Não fundir codificações por semelhança nominal.
- 65–83. O primeiro `tell` enfileira avisos. `offered`, `handed_over`,
  `passes` e `waits` distinguem entrega recente de espera viva por
  varreduras limitadas. `open_account_session` prepara opções e reserva,
  `attend_accounts` drena avisos e `run_account` agenda chamada.
  `account_answered` confere resposta, `account_result` correlaciona,
  `searched` progride por nome, `account_outcome` interpreta e
  `own_screen` verifica o destino. `end_account` remove e desvincula.
  `tell_asker`, `release_asker`, segundo `tell`, `account_response`
  e `account_asker_died` separam encaminhamento, liberação e morte.
  Manter callbacks tardios distinguíveis de respostas em curso.

Plano 148, `documents/permissions.rs::grants`, chamado por
`answer_grants`. Para GET_PERMISSIONS, substituir o vetor de referências
e o enquadramento manual pelo `Writer::inline_list` já usado no Binder,
com uma única área de texto local para os identificadores de tamanho
fixo. Conferir bytes contra o formato atual com 0, 1 e 128 registros,
entrada e saída, persistidos e temporários. Medir alocações separando
realocações da resposta. Manter recusa antes da listagem e gravação
transacional fora da alteração. Reversão restrita ao braço de leitura.

### Activity 84–198 · anexação, entregas e escolhas

Na atualização GitNexus `d17e3660`, `class_match` de pacotes
(`app_info/attributes.rs`) tem impacto direto em `is_class`. A fonte
também confirma `app_service.rs`. O grafo continua omitindo o consumidor
de 18. Em 148 confirma `answer_grants` e em `inline_list` confirma o
uso prévio em sessões e pacotes. Reabrir o novo elo depois da integração.

- 84–90. `attach` valida estado, sequência e thread antes de bind.
  `launch_items` agrupa duas operações. `launch` separa extras antes
  de clonar e enviar. `window_drawn` correlaciona o PID. `launch_info`,
  `scope_affinity` e `initial_launch` fixam identidade, afinidade e
  configuração por abertura. Clones mantêm o modelo para outra entrega.
- 91–99. `read`, `references` e `write` delimitam resultado e objetos,
  `host_of` resolve processo. `send_broadcast` reserva confirmações
  limitadas. `receiver_finished` procura processo atrasado antes de
  consumir espera ativa e avisa sobre perda de objetos. `receivers_ended`
  limpa todas as esperas do processo. `attend_broadcasts` e
  `advance_broadcasts` reavaliam prazos e destinatários por passagem.
  Evitar fundir eventos concorrentes por nome de processo.
- 100–109. `battery` monta extras de consulta, com vetor UTF-16 curto
  para tecnologia. `strings` limita contagem, `optional` distingue
  ausência, `read` forma filtro. `accepts` compara ações, esquema e
  categorias por listas. `listens` procura interesse sem dados. `died`
  retira por receptor, `broadcast_call` registra ou libera por vínculo.
  `answers` e `invalid` delimitam serviço e recusa. Sem frequência
  medida que justifique indexar filtros ou reter Intent entre entregas.
- 110–123. `of`, `contains`, `name`, `of_thread` e `processes`
  percorrem a lista limitada por PID ou thread. `close` drena vínculos.
  `thread_of` e `is_main` distinguem processo principal. `ensure_process`
  procura vivo antes de criar, `secondary` separa o bind. `send_in`
  entrega ou enfileira com limite. `companion_call` valida a anexação,
  `companion_died` retira o processo e `unavailable` propaga recusa.
  Preservar ordem da fila e diagnóstico de falha de envio.
- 124–130. `sibling_holder` e `local_holder` representam relações
  diferentes. `notify_waiting` drena e retém terceiros. `sibling_provider`
  e `provider_for_other` varrem declarações e publicações com esperas
  limitadas. `forget_waiting` cancela por vínculo, `others_wait` observa
  dependentes. Não compartilhar respostas com objetos de outro processo.
- 131–138. `room` soma campos, `measure` delimita linhas, `push_window`
  copia textos e offsets. `describe` só retém linhas quando a janela
  parcial exige continuação. `owns` e `known` delimitam nós e códigos,
  `answer` atende avanço ou fechamento e `refuse_cursor` reporta erro.
  O segundo percurso permite reservar exatamente a janela.
- 139–150. `millis` marca persistência, `new` lê registros validados e
  limitados. `persist` emite só persistidos. `grant` reutiliza caminho
  ou descarta temporário, `index_of` e `find` buscam identificador.
  `granted`, `shared` e `open` distinguem direito, compartilhamento e
  abertura. `grants` conserva mutações com reversão, `answer_grants` e
  `denied_grant` separam diagnóstico e recusa sem caminho privado.
  Em leitura, `inline_list` conta durante a escrita. O texto de URI é
  local a uma resposta e só aloca no primeiro item.

`tests.reconstrucao.document_grants.DocumentGrants.test_inline_permissions`
exigiu atualizar o piloto para as constantes reais do Core (`qvDjjyuw`).
Em `jsKEfkMD`, 1 e 128 itens exigiam respectivamente 4 e 131 alocações,
6 e 145 realocações. `evidence-run python3 -B -m unittest tests.reconstrucao.document_grants`
passou 7/7 em `pREf04EB`, incluindo as 12 comparações de bytes. Foram
3 alocações por resposta medida, 5 e 12 realocações. Rustfmt `Y8mkoU9n`.

- 151–159. `ask_host` agenda escolha. `share_files`, `view_file` e
  `install_apk` mantêm ações distintas. `document_chosen` consome uma
  espera, `accepts_host_result` considera drenagem. `hand_over` entrega
  a concessão, `deliver` monta o retorno e `deliver_result` agenda pela
  vida do destino. Manter tratamento de falha e cancelamento por evento.
- 160–171. `row` projeta só as colunas pedidas. `serve` decodifica a
  operação, `answer` compõe resposta e `name` e `kind` consultam a
  entrada. Na prova, `new`, `file` e `drop` isolam a fixture,
  `documents` prepara estado, `call`, `provider` e `ask` exercitam
  modos, descritores, offsets e janela com nome Unicode. Custo de teste.
- 172–181. `failed` relata recusa. `choice_answered` toma a espera,
  `take_offer` mantém o conjunto para voltar de adição. A clonagem da
  oferta escolhida evita remover a opção no retorno. `conclude_choice`
  conclui por destinatário e `drop_choices` descarta inativos.
  `request_result` projeta estados, `conclude` entrega,
  `advance_requests` filtra por vida, topo e prazo. `permission_answered`
  trata a decisão e `record` persiste segundo o responsável.
- 182–190. `refresh_choices`, `open_all_files`, `refresh_all_files`,
  `app_op_choices` e `settings_left` reconciliam retorno de Settings.
  `exact_alarms_allowed`, `install_packages_allowed`, `installs_offered`
  e `battery_optimization_allowed` dependem da operação. Não manter
  cópia de autorizações entre mudanças administrativas.
- 191–198. `known` filtra operação. `request_permissions`,
  `request_consent` e `request_choice` limitam a fila com respostas
  distintas. `choose_again` restaura a oferta. `permission_manager`
  valida interface, `permission_info` projeta uma definição e
  `own_permission` resolve o pacote. Sem nova política ou roteador.

Plano 301 e 303. `write_jobs` e `job_request` copiam referências para
um vetor por consulta, reaproveitado entre grupos, para escrever o
comprimento antes do conteúdo. GitNexus liga o primeiro ao segundo e a
`job_call`. Usar o mesmo `inline_list` de 148 com iterador emprestado,
mantendo a primeira ocorrência de cada namespace, ordens internas, lista
vazia e exclusão de cancelados. Medir com o piloto `test_pending`.
Reverter apenas a projeção de listas se o Parcel divergir.

### Activity 199–312 · pilha, jobs e configuração

As buscas na pilha são por evento do ciclo de vida. As filas de
transições dependem de confirmações da aplicação. As de jobs recebem
avisos de conexão além da passagem periódica da autoridade. Nenhuma
migração a gerenciador QGK adicional ou cache persistente.

- 199–205. `finish_covered` evita duplicar token em encerramento,
  `sweep` retira pendências pela fase, `finish_activity` valida objetos
  e destino. `below` busca ancestral, `finish_with` decide resultado,
  `finish_affinity` avalia a afinidade e `finish_token` marca um alvo.
  Varreduras lineares se compõem ao encerrar vários, com profundidade
  condicionada pelas janelas. Preservar o resultado antes de retirar.
- 206–216. `leave`, `destroy_last`, `finish_paused` e `stop_covered`
  emitem transições em fases distintas. `stopped` observa retorno,
  `deliver_queued` encaminha pendentes e `pop_activity` restaura a
  pilha. `paused` e `resumed` progridem conforme confirmação.
  `restore_caller` recupera o chamador e `destroyed` encerra vínculo.
  Não colapsar chamadas que separam envio de confirmação.
- 217–221. `name`, `node`, `root` e `class` projetam identidade
  e token para transições. `denied` distingue recusa pela regra, sem
  serializar o Intent no diagnóstico.
- 222–231. `elsewhere` encaminha ações externas. `start_activity`
  verifica posições e separa objetos carregados. `launch_caller`,
  `open_pending` e `chooser_sender` discriminam quem pode abrir.
  `keep_extras` e `strange_extras` tratam posse e quantidade de objetos.
  `destination`, `find_destination` e `matching_activity` resolvem
  alvo por consulta. Evitar memorizar resolução além da instalação.
- 232–240. `open` limita adiamentos. `live` itera sem os encerrados,
  `reuse` procura classe, `opened` trata abertura. `deliver_to_top` e
  `deliver_below` distinguem entrega direta e fila. `settled`,
  `takes_another` e `arriving` consultam transição. A busca inversa
  precisa conservar a preferência pelo alvo mais próximo.
- 241–250. `own_screen_launch` define abertura própria,
  `leave_undrawn` abandona tela sem desenho, `visit` resolve antes de
  `visit_resolved`. `push_above` preserva o pai, `settle` consolida
  fase. `lives`, `issued`, `leaves` e `covered` distinguem vida,
  emissão, saída e cobertura. Não inferir vida só pela emissão.
- 251–264. `closing`, `window_leaves` e `leaves_no_history` observam
  saída. `free_token` verifica reutilização. `top_leaves`,
  `task_member` e `live_activity` consultam posição ou token.
  `request_orientation` e `requested_orientation` distinguem comando
  e consulta. `is_root`, `moves_to_back`, `back_pressed`,
  `will_be_visible` e `result_caller` dependem de estado transitório.
- 265–274. `replace_without_window` evita janela dispensável,
  `transfer` muda o topo, `next_takes_over` e `covering` avaliam o
  sucessor. `push_change` e `push_activity` constroem mudanças a partir
  dos tokens vivos. `close_if_asked`, `in_between`, `cover` e
  `cover_now` separam saída solicitada, intervalo e cobertura efetiva.
  O vetor de tokens sobrevive à mutação da pilha.
- 275–282. `reasons` calcula impedimentos por observação, `new`
  inicializa prazos, `is` distingue namespace e id. `cancelled`,
  `expired` e `waits` separam decisões temporais. `retry` calcula
  recuo e `next_period` novo intervalo. Custo aritmético local.
- 283–290. `cancel_jobs` retira inativos e solicita parada dos ativos,
  `stop_job` envia a solicitação. `end_job` e `end_running_job`
  distinguem remoção e reagendamento. `job_callback` trata o retorno,
  `attend_jobs` avalia rede e expiração antes de novas admissões.
  `bind_job` e `start_bound_jobs` dependem da conexão. Varreduras
  repetidas até 16 ativos, 150 pedidos pendentes. Manter diagnóstico
  de timeout separado de erro de desvinculação.
- 291–297. `owns` e `known` classificam nó e código. `tell` enfileira
  o aviso. `pending` exclui cancelados, `running` procura execução.
  `denied` identifica recusa e `elapsed` calcula tempo do agendador.
- 298–304. `read` valida limites e guarda o Parcel próprio.
  `parameters` compõe a execução e `write_optional` mantém nulos.
  `write_jobs` agora escreve diretamente os emprestados. `job_call`
  molda a exceção, `job_request` mantém o vetor de namespaces por ordem
  e ainda percorre pendentes por grupo. `schedule_job` distingue
  substituição de admissão. A nova escrita não altera o pior caso da
  busca dos grupos. `test_pending` falhou em `VVfXkMis` com 3 alocações
  e 13 realocações. `evidence-run python3 -B -m unittest tests.reconstrucao.jobs_broadcasts`
  passou 9/9 em `4xrU3Uqs` com 2 e 13 para 33 namespaces. Aviso sobre
  visibilidade de App na fixture. Rustfmt `7r7PVrH4`.
- 305–312. `changes` detecta alterações, `answer_locales` enquadra
  a resposta e `locales` atende a consulta. `choose_locales` escolhe a
  primeira opção conhecida. `apply_language` e `change_language`
  distinguem salvar e aplicar. `deliver_configuration` e `reconfigure`
  propagam cópias por alvo. Preservar a nova configuração para a
  próxima abertura se a aplicação imediata falhar.

Plano 343. `declared` normaliza o prefixo inteiro antes de comparar
com sete agregações ASCII em cada projeção calculada de `select`.
Comparar por empréstimo e validar maiúsculas, espaços, texto não ASCII,
nome longo e ausência de parêntese com zero alocações de normalização.
Manter o SQL e o erro prévio à consulta. Reversão local ao predicado.

### Activity 313–359 · mídia

- 313–315. `row` reserva pelas colunas e preenche ausências, `read_columns`
  confere quantidade e limite, `answer` distingue operações por chamada.
  A projeção usa a janela da autoridade. Não transportar estado entre UIDs.
- 316–321. `sees` restringe por tipo. `folder`, `uri` e `media_type`
  projetam metadados por item. `scan` parte da raiz, `visit` ordena,
  trata diretórios ocultos e limita profundidade e linhas. Ordenar por
  diretório custa até O(n log n), além da E/S. Erro parcial de leitura
  tem aviso próprio. Cache exigiria demonstrar invalidação e isolamento.
- 322–329. `downloaded` distingue a pasta, `items` restringe o inventário,
  `item` localiza o alvo, `parent` preserva a raiz. `open_named` e
  `open_item` validam arquivo na abertura. `update` limita colunas
  mutáveis e `scanned` resolve caminho para resultado visível. Preservar
  diferenças entre tentativa parcial e ausência de linha.
- 330–336. `failed` gera diagnóstico e `missing` distingue ausência.
  `expand` emite endereços por coleção. `difference` compara por id em
  mapa temporário e preserva ordem das remoções. `new` inicia observação,
  `signal` expõe o aviso, `news` consome mudanças antes da nova leitura.
  O custo do mapa acompanha o inventário anterior, não cada consulta.
- 337–344. `holds` avalia coleção, `kind` classifica, `extras` fornece
  colunas, `target` interpreta caminho. `read` transforma argumentos,
  `sql` dimensiona a projeção, `declared` verifica nomes e agregações
  antes de `select` montar linhas. O grafo confirma o chamador direto
  de 343. O piloto precisava do import de EMULATED_ROOT (`HCPWoetJ`) e
  da remoção do import de pai só na fixture plana (`WZeYL3DK`).
  `test_projection` falhou com quatro alocações em `1J26MBUT`.
  `evidence-run python3 -B -m unittest tests.reconstrucao.activity_media`
  passou 6/6 em `t2NvG3cV` com zero alocações nos cinco predicados.
  Rustfmt pediu quebra em `YchF3eNL`, passou em `eVKdDOAw`. Nova
  execução de projeção em `4bjRoxEQ`.
- 345–355. Helpers de prova `new`, `with`, `media` e `drop` preparam
  e descartam árvores sintéticas. `names`, `id`, `chosen` selecionam
  linhas. `code`, `call`, `text` e `window` conferem resposta e
  offsets incluindo paginação. Não contar a leitura como execução.
- 356–359. `change_activity`, `change_language`, `change_size` e `ask`
  são pontos de integração de implementadores da autoridade. Reavaliar
  junto aos concretos de configuração e janela. Arestas incompletas
  em métodos de trait não justificam remoção.

### Activity 360–540 · aplicativos vizinhos

Eventos de conexão, chegada, morte, resposta e retorno de tela são
serializados na autoridade. O outro processo pode terminar entre dois
eventos. Varreduras abaixo são proporcionais aos vínculos relevantes,
sem contagem temporal inferida do grafo. Há homônimos nos testes.

- 360–366. `ask_other_authenticator` reserva a solicitação,
  `send_account` envia ao dono e `account_asked` limita as antecipadas.
  `answer_other_account` devolve objetos ao solicitante, `account_done`
  busca id e vizinho, `forget_adding` e `forget_asked` removem pedidos
  por razão de saída. Preservar tratamento de falha de envio.
- 367–378. No catálogo, `activity`, `sees`, `occupied`, `web_provider`
  e `visible_packages` dão respostas conservadoras sem implementação.
  `silent_update` mantém a ação humana. `changed_packages` e
  `packages_signal` separam conteúdo e notificação. `has_apk`,
  `authenticators`, `uid_of_any` e `shares_signature` têm escopos
  distintos. Não substituir visibilidade por existência no catálogo.
- 379–389. `announce` notifica visita, `visited` limita e evita repetição.
  `tell_if_it_stays` e `told_if_it_stays` trocam estado de permanência.
  `ends` e `take_leave` encerram a visita. `owns` e `find_observed`
  conferem autoridade, `tell_neighbors` evita repetir UID entre grupos,
  `tell_change` envia e `told_of_change` restringe o que aceita.
  A deduplicação linear acumula comparações por aviso, limitada pelos
  grupos. Medir cardinalidade antes de manter outro índice de visitantes.
- 390–393. `chain` examina atribuição, `identity_call` escolhe a consulta,
  `find_packages` resolve visíveis e `package_of_another` distingue
  o outro UID. Não propagar nomes indiscriminadamente entre chamadores.
- 394–402. `close` drena registros, `neighbor` localiza ou cria até o
  limite, `bind_other` verifica visibilidade e conta links,
  `reach` estabelece contato, `lost` registra perda e `ask` envia
  bind. `unbind_other`, `drop_links` e `leave_neighbor` removem vínculos
  e observação. Manter liberação por conexão e avisos de falha.
- 403–412. `neighbor_call` despacha mensagens, `forget_early` limpa
  antecipadas e `arrived` instala observação e encaminha pendências.
  `bind_for_other` recebe o pedido, `admit_neighbors` libera a fila,
  `neighbor_died` limpa por morte e `attend_neighbors` avança eventos.
  `leave_when_unused` e `leave_if_idle` distinguem intenção e ausência
  de uso. `other_package` extrai destino alheio por empréstimo.
- 413–420. `other_provider` agrega interessados sob limite,
  `ask_provider` envia consulta e `provided` correlaciona por UID e id.
  `published` acorda threads, `leave_provider` e `lose_providers`
  liberam referências. `provider_died` retira as do objeto perdido,
  `provide` recebe a solicitação. Não unificar espera e posse ativa.
- 421–430. `provide_now` tenta publicação, `settle_provider` consolida,
  `unprovide` encerra ou cancela espera, `count` conta vínculos e
  `write` projeta a resposta. `provider_call` e `link` resolvem a
  conexão. `nullable_uri` preserva ausência, `answers` e `is_link`
  restringem códigos e nós.
- 431–440. `authority_of` separa autoridade, `may_open` avalia o modo e
  regras de caminho, `path_of` extrai caminho, `names` aceita aliases.
  `covers`, `matches_uri` e `lets_in` distinguem padrões e escopo.
  `grant` atualiza ou admite até o limite, `revoke` retira direitos,
  `granted` observa a lista atual. Preservar prioridade e reavaliação
  por operação. Sem cache de autorizações.
- 441–451. `is_empty`, `over`, `of` e `forget` consultam e retiram
  telas por token ou sessão. `open_other` e `open_for_adding` convergem
  em `open_there` com destinatários distintos. `ask_screen` envia,
  `screen_opened` confirma, `lose_screens` cancela e `screen_done`
  correlaciona o retorno. Manter o limite total antes de reservar.
- 452–466. `screen_left` entrega o resultado, `screen_asked` e
  `asked_screen` verificam o que chega. `show_screens`, `tell_open`,
  `waiting_screen` e `waiting_screen_opens` controlam abertura seriada.
  `close_late_window` e `show_first` tratam janela tardia e inicial.
  `leave_screens`, `end_screen`, `screen_finished` e `tell_screen`
  retiram e avisam. `screen_is_root` e `screen_caller` consultam vínculo.
- 467–498. Na prova, `watch`, `forget`, `send`, `codes` registram
  observação e chamadas. `authenticators`, `uid`, `service`, primeiro
  `provider`, `installed`, `changed_packages`, `sees`, `occupied`,
  `web_provider` e `package` modelam o catálogo. `reach`, `activity`,
  `ready`, `admits`, `session`, `intent`, `ask`, `bind`, `link` e
  `arrive` montam os eventos. Segundo `provider`, `request`, `raw`,
  `get`, `notice`, `answer_provider`, `offers` e `asks_provider`
  conduzem chamadas e observam respostas.
- 499–528. Prova de contas. `drop`, `scratch`, `world` e `open`
  isolam estado. `call`, `options`, `text`, `get_token`, `publish`,
  `answer`, `heard`, `pair` e `put_account` compõem e observam a troca.
  `screen_of`, `start`, `put_three`, `windowed`, `shown`, `chosen`,
  `chooser`, `carried`, `received`, `stays`, `needs_screen` e
  `unanswered` distinguem os caminhos de tela. `adds`, `told`,
  `result_of`, `put_new` e `caller_node` correlacionam adição e retorno.
- 529–540. Prova de telas. `asker`, `holder`, `exported` e `carried`
  definem as partes. `request` e `request_again` distinguem repetição.
  `items`, `told`, `answer`, `results` e `resting` inspecionam eventos
  e término. Em web, `call` encapsula o Parcel de teste. Custos de
  fixtures separados da execução real. Sem novo resultado nativo inferido.

Plano 680. `send_arguments` drena itens pendentes para o histórico de
entrega e repete o enquadramento de lista. GitNexus aponta `bring_up`
e quatro impactos a montante. Comparar 64 itens com e sem reserva
prévia do histórico, verificando bytes do bloco, ordem, redelivery e
retenção. Reservar a quantidade conhecida, escrever via `inline_list`
e manter o retorno antecipado sem itens. Reversão local ao envio.

### Activity 541–685 · abertura, instalação e serviços

- 541–548. `prepare`, `check` e `configuration` estabelecem o início
  e a configuração, `reserve` impede duas reservas, `check_visual` e
  `visual` conferem a solicitação. `host_principal` distingue o
  principal admitido e `check_window_start` a abertura de janela.
  Validação da sequência sob coordenação do Core.
- 549–556. `bind_windows` liga janelas, `check_display` confere o
  display, `wait_for_compositor` depende da recepção única integrada
  pelo coordenador. `serve_visual` atende o ciclo, `register` instala
  serviços, `holds`, `valid_target` e `valid_application` restringem
  identidade. Custo por início. Não relaxar admissão no modo headless.
- 557–562. `intent` determina extras de alteração, `attend_packages`
  acompanha sinal e anuncia. `stage_empty` consulta arquivos, `quiet`
  verifica prontidão e `finish_installs` concilia o catálogo antes de
  concluir ou cancelar. `silent_update_eligible` conjuga os requisitos
  de atualização. Um sinal isolado não prova sucesso da instalação.
- 563–574. `package_installer_call` controla sessões e callbacks
  limitados, `answer_installer` entrega resposta. `status_fill_intent`
  e `question_fill_intent` distinguem estado final de confirmação.
  Primeiro `read`, `no_gainmap`, `skip_bitmap` e
  `read_preapproval_details` tratam opcionais e avanços verificados.
  Segundo `read` e `write` tratam o outro formato, `read_string_list`
  limita itens e `write_nullable_string` preserva ausência.
- 575–583. `session_id_for_node` converte nó por subtração verificada,
  `notify` envia uma mensagem por callback e `write_session_slice`
  projeta sessões. Falha de envio não propaga em notify. Avaliar
  diagnóstico agregado com uma prova de desconexão antes de gerar log
  por destinatário. `belongs_to`, `unknown`, `owned`, `own_session`
  e `own_session_mut` preservam titular e distinção entre acesso e
  mutação. `abandon_session` retira a entrada e entrega limpeza ao dono.
- 584–588. `validate_split_name` restringe nomes,
  `is_zip_archive` lê o cabeçalho sem mover cursor. Preservar as duas
  variantes de `split_signers` por configuração de build e a verificação
  já estabelecida. `write_source_metadata` registra procedência por
  instalação. Não inferir cobertura de ambas as variantes do grafo.
- 589–599. `known`, `web_call` e `web_update` despacham chamadas,
  `web_package` resolve provedor e `web_attach` anexa o cliente.
  `web_message` valida mensagens e `attend_pages` entrega os fragmentos
  em ordem. `end_pages` toma o canal uma vez, `web_app_died` observa
  morte, `has_web_feature` consulta disponibilidade e `message`
  serializa fragmento. Conservar diagnóstico de recusa e falha parcial.
- 600–613. `answers`, `write_state` e `process_call` projetam processo.
  `mime` usa buffer local para extensão, `open_mode` limita modos,
  `read_uri` interpreta endereço, `skip_attribution` verifica tamanho,
  `read_projection` limita a 64, `typed` confere o tipo e `opened`
  transfere descritor. `greet` e `known` classificam protocolo.
  `type_question` identifica retorno, `type_answer` materializa UTF-16
  para o Bundle. Uma API comum exigiria confirmar custo em outros tipos.
- 614–624. `published_providers` verifica lista, offsets e unicidade
  de handles, com busca linear por entrada. `mime_type` responde ao
  callback, `content_provider` resolve autoridade, `publish_providers`
  consolida publicação. `tell_mac` comunica interface, `malformed`,
  `unanswered` e `out_of_order` separam recusas. `finish` cobra o fim
  do pedido, `activity` e `dispatch` roteiam por código. Cruzar
  homônimos com os despachos concretos, sobretudo em tráfego Binder.
- 625–638. `wake_or_rest`, `asleep`, `bound` e `wake` controlam
  suspensão. `hold` limita retenção a 256 e `rested` retoma em ordem.
  `illegal` distingue erro, `owns` verifica vivo, `cancel` retira,
  `describe` consulta e `issued` distingue intervalo emitido.
  `send_sender`, `notice_answered` e `send_pending` diferenciam
  origem e redirecionamento. Varredura até 512 remetentes.
- 639–650. `request_binding` agenda e `connected` notifica.
  `bind_own` conta conexões, procura filtro e mantém referência,
  `bind_service` decide encaminhamento e `publish_service` associa o
  objeto. `unbind_service`, `after_disconnect` e `discard_idle`
  separam saída e descarte. `locate` busca vínculo, `unbind` solicita,
  `unbind_finished` confirma e `service_binder_died` limpa por morte.
  Limites de 64 serviços e 512 conexões. Preservar primeira e última
  referência mesmo quando há várias conexões do mesmo titular.
- 651–661. `service_call` e `service_caller` distinguem despacho e
  origem, `own_name` e `own_user` conferem escopo. `service_token`,
  `service_name`, `intent` e `service_intent` decodificam argumentos
  de formatos distintos. `post_service` gerencia aviso, `end_service`
  evita retirar aviso compartilhado e `service_done` decide retenção e
  reinício conforme a última entrega.
- 662–674. `answers` e `denied` definem códigos e negativa.
  `same_filter` compara categorias por inclusão, potencial quadrático.
  `put_intent` e `put_intent_with_objects` preservam referências.
  `find` e `in_use` consultam registro, `hold` e `hold_connection`
  adquirem, `release_connection` e `release` baixam contagem, `close`
  encerra e `retrieve` procura antes de criar. Não duplicar contagens
  em outro registro.
- 675–685. `start_own_service` cria pedido, `process_of` resolve nome,
  `reach_process` garante destino, `start_service` inicia,
  `bring_up` agenda e `send_arguments` transfere os pendentes.
  `stop_token` considera último id, `bring_down_if_unused` considera
  vínculos, `process_ended` trata perda, `drop_service` limpa,
  `restart_services` observa prazo e limites de reentrega.

Em 680 a fixture precisou das constantes reais e de KIB (`2rsiOard`).
Em `WRt9BFeo`, 64 itens sem Intent exigiram 4 alocações e 12 realocações
contra 3 e 8 com reserva externa. O histórico agora reserva apenas
quando há pendentes. `evidence-run python3 -B -m unittest tests.reconstrucao.authority_services`
passou 6/6 em `XGfl1lIN` com 4 e 8 contra 3 e 8. A reserva externa não
entra no contador. Conferidos bytes, offsets, ordem e número de entregas.
Aviso de visibilidade de Record no piloto. Rustfmt `odimiSoa`.

### Activity 686–849 · sessão, arquivos e transações

- 686–695. `change_activity`, `change_language`, `change_size`
  encaminham configuração. `watch`, `forget`, `send` e `ask`
  adaptam o transporte, com observação e liberação pareadas.
  `matches` verifica correlação da drenagem, sob revisão do coordenador.
  `request` solicita saída e `run_until_destroyed` dirige o ciclo.
- 696–704. `publish_window` oferece uma janela, `new` cria estado
  local e `arm_finish` arma a espera uma vez. `own_process`,
  `session_client` e `session_notification` distinguem principal,
  auxiliares e avisos. `release_thread` toma a referência, `ends_app`
  avalia fim e `drained` entrega estado de drenagem.
- 705–712. Segundo `send` exige thread pronta. `set_process_state`
  comunica estado e `schedule` agenda itens. `token` identifica alvo,
  `let_go` libera vínculos. `finish`, `pause` e `pause_for` distinguem
  saída, suspensão e motivo. Decisões por evento, com falha de envio
  observável por código. Não armazenar handles após liberação.
- 713–725. `last_segment` decodifica nome, `visible` filtra e limita
  preservando fronteiras UTF-8. `open_request` e `asks_reading`
  distinguem pedido e direito. `receive_files` limita quantidade e soma
  de bytes, verifica provedor e destinatário. `create` abre área local,
  `add`, `add_buffered` e `add_apk` copiam com limites próprios.
  `path` empresta o caminho, `read_only` fixa acesso, `keep` transfere
  retenção e `drop` limpa em falhas. Não compartilhar diretório entre
  pedidos para economizar criação.
- 726–734. Na prova, `watch`, `forget`, `send` e `ask` registram as
  interações. `scratch`, `question`, `verdict`, `descriptor` e
  `owner` preparam origem e resposta. Manter controles de negação,
  excesso de arquivos e nome longo separados.
- 735–743. `read` limita faixas, `filter` testa cruzamento e
  `changes` busca token. `size_buckets` substitui limites,
  `window_sized` recebe aviso e `apply_size` agrupa solicitações.
  `with_process` intercala configuração, `process` retém a desejada
  e `change_size` incrementa sequência verificada. O estado entre
  eventos evita repetir configuração idêntica.
- 744–758. `answers` classifica armazenamento, `allocatable` e
  `allocatable_bytes` distinguem valor e consulta. `storage_call`
  despacha, `own_directory` valida todos os segmentos e `make_all`
  materializa. Em estatísticas, `write` e `write_cause` separam valor
  e causa, `answers` e `storage_stats_call` restringem volume e código,
  `no_statistics` preserva indisponibilidade. `occupied_by` resolve
  pacote, `check_user` restringe escopo, `rounded` e `total` projetam
  capacidade. Não reaproveitar medição entre pacotes ou volumes.
- 759–774. Gravador de teste. `change_activity`, `change_language`
  e `change_size` capturam transições. `watch`, `forget` e `send`
  registram interação. `field`, `hex` e `objects` leem campos da
  captura. `conversation` correlaciona respostas por id e pode varrer a
  captura por pedido. `received`, `received_for` e `node` selecionam
  destino. `captured_start`, `start` e `start_without_font_map`
  constroem inícios de referência. Custo isolado da fixture.
- 775–784. `shift` ajusta posições, `refused_before_watch` verifica
  ordem da recusa. `captured_settings`, `captured_drain` e
  `calculator_plan` modelam sessões. `control`, `manage`, `result`,
  `given` e `without_token` exercitam controle, retorno e ausência de
  token. Não promover as capturas a teste diferencial executado.
- 785–798. `report_failure` considera a drenagem. `notice`,
  `service_reply`, `tell_media_observers` e `fire_alarms` encaminham
  eventos. `event_source` reúne fontes e menor prazo, `active` verifica
  atividade e `died` encaminha perda ao titular. `answer`, `oneway` e
  `reply_flags` separam resposta e entrega sem retorno. Em modo visual,
  `known`, `answer_ui_mode` e `ui_mode` verificam código e modo.
- 799–803. `long_array` escreve tamanho e valores, `common_services`
  confere nomes e duplicatas por serviço. `parcel` e `write`
  serializam o bind e offsets por anexação. `read` na prova confere
  ordem e nulidade. Medir cardinalidade antes de criar índice por bind.
- 804–815. `bad` sinaliza dados inválidos, `put_float` escreve bits,
  `read` e os dois primeiros `write` tratam geometria e janela.
  `locale_overlay` reserva texto, `for_app` restringe UID,
  `low_ram` projeta perfil e `apply_locales` valida idioma e região.
  `apply_visual_policy` aplica a política recebida e os dois últimos
  `write` distinguem configuração e compatibilidade.
- 816–825. `inherit_reset` e `launcher` constroem intenções,
  `schedule` enquadra a lista de itens. Na codificação, `write` de
  token, `flag`, `write_rect` e `class` são primitivas distintas.
  Os três `write` seguintes representam item, abertura e informação de
  janela. Preservar ordem dos objetos por transação.
- 826–837. `is_session_write` identifica escrita, `now_millis` marca
  tempo, `create` prepara estágio e `staged_path` seleciona arquivos.
  `delivery` projeta resultado e `write_info` serializa sessão.
  `read_only` fixa acesso, `drop` limpa e `report` registra falha.
  `owns`, `known` e `awaited` delimitam nós, códigos e estágios em espera.
- 838–849. `answer_session` valida operação. `commit_session` e
  `reject_commit` separam admissão de recusa, `install_staged` consome
  o estágio. `confirmation_of`, `confirm_install` e `source_answered`
  distinguem intenção, escolha e autorização de origem.
  `hand_to_installer` transfere a instalação, `end_session` finaliza,
  `deliver_question` e `deliver_status` convergem em `send_status`.
  Não reduzir a espera por escrita a uma consulta ao catálogo.

Checkpoint de 848 posições preservadas de Activity. Ainda reconciliar
os métodos atuais fora da fila, inclusive `offer_display`, `app_metadata`,
`seal`, `open_write`, `write_descriptor` e `validate_split_set`. Integrar
os comprovantes do coordenador e o relatório incremental antes do aceite.

## Display · composição e entrega de eventos

Plano 290, `scene/channels.rs::input_windows`. GitNexus não devolve
chamadores. A fonte mostra dois usos pelo produtor e um ao aplicar a
transação. Cada passagem constrói um vetor por caminho de ancestrais,
mesmo se a janela ficar fora da tela. Agrupar os caminhos em um vetor
local e ordenar por fatias disjuntas. Medir 32 janelas anexas e fora
da tela, conferir z, recorte restrito aos próprios ancestrais, limite,
ordem e rejeição sem publicação. Não reter estado entre frames.
Reverter a vetores separados se houver diferença de ordem ou posse.

### Display 210–353 · configuração, entrada e cena

- 210–215. `device_density` procura a primeira escala ativa e
  `for_device` aplica o perfil por configuração. No gerenciador, `new`
  inicia a lista, `release` drena observações, `resize` notifica
  interessados e transfere o último buffer sem outra cópia. `register`
  procura PID e limita a 32 callbacks. Distinguir falha de observação e
  falha de envio mesmo quando o processo termina durante a atualização.
- 216–223. `malformed`, `unanswered` e `finish` distinguem formato,
  operação e fim do pedido. `answer` enquadra, `died` busca por cookie,
  `reply_flags` preserva a resposta. `write_display_info` projeta o
  display atual e `dispatch` separa códigos. Não guardar uma projeção
  sem invalidá-la no redimensionamento.
- 224–230. Gravador de prova. `watch`, `forget` e `send` observam
  callbacks. `conversation` casa linhas por id, `received` seleciona a
  captura, `call` reproduz a interação e `exception` inspeciona recusa.
  Varreduras do material de teste não entram no custo por frame.
- 231–241. `matches`, `window_info` e `screen_layout` relacionam área
  e configuração. `activity_within`, `task_configuration`,
  `standard_activity` e `process_configuration` separam cópias por
  destino. `initial_layout` define a abertura, `bounds`, `fullscreen`
  e `configure_bounds` definem os retângulos. Preservar as sequências de
  cada destinatário na reconfiguração.
- 242–247. `finish` consome estado pendente sob exclusão,
  `desktop` limita e escala dimensões, `desktop_extent` consulta
  extensão, `opening` deriva o tamanho, `density_dpi` fornece densidade
  e `new` rejeita extremos fora dos limites.
- 248–253. Provas de despacho. `focus` e `finished` geram mensagens,
  `connected` fornece o par de comunicação, `read` recebe,
  `motion` e `action` projetam movimento e ação. Manter os controles
  de confirmação fora de ordem e fila cheia.
- 254–265. `bad` e `bit` delimitam eixos, `set` respeita quantidade e
  posição. No codificador, `new` reserva, `put` escreve no offset,
  `i32`, `i64` e `f32` fixam tipos, `origin` grava origem.
  `encode` percorre ponteiros e eixos limitados. `field` e `decode`
  validam os campos de retorno por tamanho. Custo por evento de entrada.
- 266–274. Na prova, `origin`, `at`, `i32_at`, `i64_at`, `f32_at`
  e `assert_origin` conferem representação. `touch` e `motion` cobrem
  ponteiros inclusive no limite. `pixels` é projeção do display.
- 275–284. `channel` e `handles` emprestam o canal e seus objetos.
  Primeiro `historical_probe`, `historical_probe_passive` e
  `requires_channel_retirement` distinguem quando retirar canal.
  `managed_parent_of` verifica parentesco, `retires_channel` e
  `reactivates_home_channel` comparam estado anterior e próximo.
  Segundo `historical_probe` e `is_overlay` projetam o destino.
- 285–290. `overlays` filtra em ordem, `dialog` escolhe um,
  `dialogs` materializa todos sobre `dialog_stack`. `input_panel`
  procura painel visível. `input_windows` verifica cada cadeia e ordena
  as admitidas por z e camada. Continua O(soma das profundidades) antes
  da ordenação lexicográfica e da busca de pais entre até 32 destinos.
  A lista compartilhada guarda uma faixa por janela anexada. Truncar
  a parte temporária preserva as anteriores. Não há nova sincronização.

`9j2YDBE9` usava uma suposição de duas alocações por cópia de sink.
O piloto agora mede a cópia isolada, três nesta compilação. Em
`diSEaxA3` falhou com 129 alocações visíveis e 32 fora da tela.
`evidence-run python3 -B -m unittest tests.reconstrucao.display_scene`
passou 5/5 em `HjlG0h0F` com 98 e 1. `PNxNiWmA` acrescentou o caso
misto com duas faixas retidas, ordem inversa e rejeição do ancestral
alheio. Rustfmt `ASGFjKTn`. Contador de alocações novas, sem medição
de realocações, tempo ou memória máxima da cena profunda.

- 291–297. `from_binder`, `binder` e `sequence` convertem identidade.
  `callbacks` limita e rejeita ids repetidos. `state` valida máscaras
  antes de aceitar a camada. `blob_with_size` desconta o cabeçalho
  com verificação e `display_state` confere extensão e destino.
- 298–305. `expect` identifica divergência por posição, `rect`
  decodifica limites, `configure` verifica dimensão e `control` o
  objeto. `synchronous` trata retorno, `drawing_fields`,
  `frame_rects` e `frame` leem as partes de desenho mantendo limites
  por lista. Custo por transação e volume de campos.
- 306–313. `drawing_target` escolhe alvo, `layer_header` verifica
  cabeçalho, `rate_preferences` restringe frequência e `layer`
  correlaciona ouvintes e superfícies. `parcel` prepara retorno,
  `focus_request` confere tamanho e nome, `fixed_schedule` verifica
  flags e `transaction` combina as partes. Manter recusa prévia à
  mudança de cena e o contexto do campo inválido.
- 314–324. `invalid` e `unsupported` distinguem causas. `empty`,
  `blob` e `float` leem valores. `surface`, `related` e `no_binder`
  tratam relações entre objetos. `input_sink` confere dimensões,
  identidade e limites de entrada, `null_binder` verifica ausência,
  `visual_flags` delimita máscara. Não fundir formatos pela aparência.
- 325–341. `new`, `collect_vsync_on_drop`, `with_preview` e
  `with_iosurface_hub` configuram a sessão. `revocation` e `view`
  distribuem direitos distintos. `active`, `disconnection` e
  `connect_vsync` acompanham o ciclo. `refresh_hz`, `descriptor` e
  `owns` consultam a sessão. `drop` recolhe workers quando solicitado,
  `revoke` encerra o escritor. `disconnect_reader`, `alive` e
  `configuration` consultam a vista. Preservar o bloqueio do estado
  compartilhado e observar erros de término separadamente.
- 342–349. `change` verifica crédito, tamanho, cor e limites do cache e
  fila. `new` inicia a composição, `opening_result` interpreta
  abertura e `mix` consome a preparação. `suspend` conserva superfícies
  em saída, `mixed_in_memory` mede a alternativa e `rest_at` e `rest`
  controlam repouso por prazo. Evitar devolver superfície ainda em uso.
- 350–353. `on_gpu` examina fontes, `new` cria o misturador,
  `texture` procura slot por identidade e `mix` retira entradas mortas,
  conserva superfícies de tamanho correspondente e materializa texturas
  e retângulos. Os retângulos emprestam as texturas até concluir o frame.
  Reuso de buffers exigiria prova de duração, erro e retenção na GPU.

### Display 354–505 · apresentação, sincronização e foco

- 354–360. Provas do misturador. `id`, `drawn`, `image` e `show`
  criam e submetem uma cena, `read` compara pixels, `noise` fornece
  dados e `hub` disponibiliza o recurso. A comparação GPU e memória
  depende de ambiente e não foi executada nesta leitura.
- 361–368. `picture` determina a área do quadro, `items` seleciona
  camadas e `mix_with` define misturador. `rest_at` e `rest` coordenam
  repouso. `next_is_picture` e `whole` distinguem caminho de quadro
  inteiro antes de `compose`. Evitar duplicar trabalho ao já haver
  cobertura integral.
- 369–373. `render` usa a composição disponível e registra falha da
  GPU. `refresh`, `latched` e `upcoming` distinguem quadro atualizado,
  retido e seguinte, `item` projeta uma camada. Reservar medições de
  custo por frame à matriz com o mesmo conjunto de entradas.
- 374–385. `new` mantém slot do frame, `readable` fornece leitura,
  `rows` seleciona faixas não vazias. `widened`, `bytes`, `covers` e
  `alone` avaliam extensão, acesso e cobertura. `blend`, `cover`,
  `sample`, `paint` e `place` tratam combinação por pixel, recorte e
  geometria. Custo dominante possível proporcional à área e à sobreposição,
  sem inferência temporal. Preservar arredondamento e transparência.
- 386–390. `scene` enquadra camadas remotas limitadas, conferindo
  faixa dos valores. `event_call` administra canal de eventos,
  `dispatch` identifica cliente e operação, `remove` libera e
  `update_tunnel_listener` atualiza interessados. Não transportar
  listeners entre sessões.
- 391–397. `serve` inicia o compositor da sessão, `watch_once` observa
  vínculo, `authorizes_focus` valida origem, `current` projeta estado,
  `drop` libera, `read` decodifica e `drawing` recebe desenho. Conferir
  foco ao receber em vez de confiar na última consulta.
- 398–405. `answer` despacha e `reply_flags` preserva semântica do
  retorno. `released` e `died` separam liberação e perda.
  `active`, `retry_pending`, `event_source` e `idle` coordenam
  tentativas e prazos sem fazer da consulta uma nova composição.
- 406–415. `video` compara proporções conhecidas, `left`, `due` e
  `next` calculam prazo. `now` e os dois `timing` distinguem instante
  e projeções. `stats`, `readable` e `answer` produzem e entregam
  métricas. Separar falha de callback de falha de composição.
- 416–422. `show_whole` e `show` distinguem apresentação completa,
  `offer_iosurface` empacota referência e cena. `write_panel` escreve
  painel, `update_overlays` procura posições livres e remove ausentes,
  `update` valida formato, passo e bytes. `modal_base` identifica base.
  Slots têm estado de saída e não devem ser reutilizados antes da hora.
- 423–431. `pose` e `dialog` consultam geometria. `holds_dialog`,
  `idle_for_switch` e `uses_base` distinguem ocupação e transição,
  `modal` e `anchor` selecionam camada. `accepts_input` e
  `accepts_managed_pose` vinculam entrega ao estado apresentado.
- 432–438. `displayed_modal`, `busy` e `absent` verificam visibilidade.
  `abandon`, `take_receipt` e `confirm` distinguem descarte,
  consumo e confirmação. `withdraw_offer` retira apresentação pendente.
  Preservar a ordem diante de confirmação tardia.
- 439–447. `phase`, `deadline`, `period` e `hz` relacionam frequência
  e prazo. `max_acquired_buffers` e `acquired_limit` distinguem limite
  anunciado e aplicado. `monotonic_ns`, `event` e `latest` obtêm
  instante, montam evento e localizam o mais recente. Aritmética por
  pulso, sem inferir taxa efetiva de apresentação.
- 448–454. `new` e `headless` criam contextos distintos. `connect`
  recusa revogação, PID inválido, reaproveitamento de nó e excesso de
  clientes. `owns` confere titular, `disconnect` remove vínculo.
  Primeiro `matches` e `current` consultam a cena de foco.
- 455–465. Segundo `matches` compara o pedido,
  `mark_coalesced_historical_retirement` verifica troca entre camadas.
  `stage` prepara a mudança, `local` identifica origem, `release`
  e `withdraw` retiram referências. `reconcile` cruza atualização e
  janelas, `deliver` entrega, `take_acknowledged` consome confirmação,
  `submitted` registra submissão. A fila também inclui `permits`
  na verificação de autorização. Não colapsar confirmação e submissão.
- 466–476. `dispatch` interpreta os campos, `answer` enquadra e
  `control` confere referências. `released`, `forget_last`,
  `revoke` e `died` distinguem última sessão e morte.
  `reply_flags`, `malformed`, `unanswered` e `finish` separam
  protocolo e recusa do gerenciador de janelas.
- 477–488. `publish` e `prepare` preparam publicação, `new`,
  `offer` e `admit` constroem e consomem a oferta. `shown_connections`,
  `target_connection` e `opacity` projetam o alvo. `has_session`,
  `owns`, `session` e `open_session` procuram por identidade e nó,
  mantendo limite de 16 sessões e observação de callback.
- 489–496. `replacing_base`, `waits` e `covered_dialog` distinguem
  troca e cobertura. `immersive` informa o modo, `unannounced` filtra
  pendências, `announce`, `sized` e `reveal_waiting` propagam
  disponibilidade e área. Preservar o aviso só após a condição de exibição.
- 497–505. Gravador `watch`, `forget`, `send` e `manager` simulam
  o interlocutor. `objects` decodifica offsets, `conversation`
  correlaciona registros, `received`, `call` e `exception` verificam
  pedido, resposta e código. Repetição com testes do DisplayManager
  depende do formato de objetos, sem custo em produção.
