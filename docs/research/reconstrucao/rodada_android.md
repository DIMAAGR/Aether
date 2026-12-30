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
