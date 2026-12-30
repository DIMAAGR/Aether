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
