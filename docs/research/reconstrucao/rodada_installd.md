# AET-241 · Pacotes 52 a 66 · criação de dados e descarte da área temporária

## Plano antes da edição

Base observada `372f016a`. Inventário local preservado `wave2/pacotes.queue.tsv`, linhas físicas 52–66 com cabeçalho na primeira. Recorte em [creation.rs](../../../src/subsystems/android/installd/app_data/creation.rs). A fila cobre 15 métodos e o grafo também localiza as funções locais system, inspect e cache. Confrontar o [levantamento anterior](package_fila_08e4.md) e a [revisão de installd](revisao_installd.md) com os consumidores atuais.

Hipótese para 52. A confirmação de nome e caminho antes de qualquer efeito pode evitar duas formatações com a constante de caminho já usada em `package_cache/code.rs` e `visual/update.rs`. A gramática canônica de remoção pertence a installd. A classificação de rótulo Linux em `volume/publication.rs` admite uma sequência decimal com outro contrato. Não igualar as duas. O piloto focal deve chamar o método real com fronteira simulada, comparar nome e caminho com um oráculo independente, verificar contagem de chamadas e propagação de erro, medir alocações antes da fronteira com e sem keystore e preservar todos os controles reais. Reverter o consumidor e o atributo da constante juntos em caso de divergência.

As operações de disco, rótulos, permissões e inodes ficam com as autoridades atuais. Avaliar frequência pelo fluxo e custo operacional por método. Sem inferir frequência observada, RSS ou tempo sem medição. Os testes de volume real e o relatório incremental da rodada ficam com o coordenador.

## Revisão por método

Chamadas condicionadas a uma requisição, deduzidas da fonte. A coluna final identifica o que observar. Não há tempos individuais no piloto. Manter a ordem de validação e dos efeitos no proprietário e evitar paralelismo especulativo entre inspeção, autorização e publicação.

| Fila e método | Consumidor, custo e autoridade | Observação e decisão |
|---|---|---|
| 52 remove_stage | Uma vez por solicitação de descarte em `protocol.rs:174`. Só o nome canônico e o caminho exato chegam ao disco. | Medir alocações na entrada. Reutilizar APP_DIR_PREFIX e comparar fatias. |
| 53 remove_stage_locked | No máximo uma por 52. Confere sistema, tipo, rótulos e forma inclusive para APK único. Abre relativamente ao pai e aceita ausência só no ponto previsto. | Manter permissões por objeto e remoção vinculada ao descritor. Diferenciar ausência de falha de I/O. |
| 54 installed_inodes | Inspeção em `endpoint.rs:31`. Duas chamadas locais a inspect no sucesso, uma por raiz. Constrói a identidade esperada uma vez. | Exigir inodes distintos e não nulos. Preservar o primeiro erro e a ordem CE e DE. |
| 55 create_app_data | Uma vez por criação em `initial.rs:164` e pelo atendimento de installd. Inicializa duas sentinelas e delega a 56. | Preservar status e resultados parciais na resposta. |
| 56 create_locked | Uma passagem por solicitação. Valida usuário, volume, pacote e appId antes da mutação. Até duas raízes, dois caches em CE e perfis em DE. | Atributos de inode só mudam se preciso. Falha da sandbox continua aviso estruturado `installd.io`. Medir cada raiz separadamente antes de propor paralelismo. |
| 57 create_data_directory | Por raiz selecionada. Abre o pai, calcula rótulo e modo e prepara dois caches. Revalida identidade após ambos. | A árvore completa só é percorrida em criação ou mudança de rótulo. Caso contrário só caches novos. Preservar a barreira. |
| 58 prepare | Por nome de pacote, sandbox ou perfil corrente. Abre ou cria e devolve identidade e indicação de criação. | Distinguir existente de novo e manter erro de proprietário. O helper genérico de criação idempotente não entrega essas garantias. |
| 59 create_directory | Por criação exclusiva em 57, 58 ou 64. Deriva rótulo do pai e exige ADD_NAME e CREATE separadamente. | Medir criações efetivas. Nenhuma permissão é dispensável em razão da outra. |
| 60 repair_cache | Uma vez por cache existente. Retorna cedo quando grupo e modo coincidem, após conferir uid. | Contar reparos e saídas rápidas. Uma divergência requer visitar descendentes antes de alterar a raiz. |
| 61 force_cache_group | Uma vez por descendente no reparo. Percurso em pós-ordem, custo proporcional à árvore e pilha à profundidade. | Observar profundidade e escritas. Não suprimir SETATTR por analogia com 60. |
| 62 relabel_tree | Uma vez por diretório selecionado em 57, mesma ordem de travessia de 61. | Só há semelhança de percurso. Não fundir fases com regras de erro e autorização distintas. |
| 63 relabel | Uma por nó em 62 e uma por perfil corrente elegível em 64. Evita escrita no rótulo correto. | Separar consultas e alterações. Exigir RELABEL_FROM e RELABEL_TO quando há transição. |
| 64 prepare_profiles | Uma vez na via DE. Retorna cedo sem grupo compartilhado. Prepara perfil corrente e de referência com donos e modos diferentes. | Contar criação e reparo. O perfil de referência permite corrigir dono, ao contrário de 58. |
| 65 destroy | Por caminho de sandbox a retirar quando SDK não foi solicitado. Pai ou filho ausente admite retorno antecipado. | Distinguir ausência, recusa e erro. Reutilizar o descritor aberto para 66. |
| 66 delete | Uma vez por diretório presente em 65. Revalida identidades do pai e do alvo após REMOVE_NAME e RMDIR. | Remoção vinculada ao descritor. Preservar as verificações posteriores às chamadas de política. |

## Piloto do argumento de remoção

Executar via `evidence-run python3 -B -m unittest tests.reconstrucao.installd.Installd.test_stage_arguments`. O piloto compila com rustc o método real e as constantes reais, primeiro sem features e depois com keystore. A fronteira de disco é simulada. Três IDs válidos entre 16 entradas, incluindo o máximo de i32, com sinais, zeros à esquerda, Unicode, excesso de faixa e NUL entre os negativos. Fora da medição, seis caminhos divergentes, quatro nomes malformados e um erro de armazenamento. O contador garante que só argumentos válidos chegam à fronteira.

O recibo vermelho `6gb6sDd5` mediu 8 alocações e 2 realocações por lote em cada configuração. Verde `SwLcELzE` com 0 e 0. O primeiro dígito precisa ser ASCII entre 1 e 9 e o parser de i32 continua limitando o restante e a faixa. A remoção do atributo de feature em `core/constants/android/storage.rs` disponibiliza a mesma constante a installd, compilado sem keystore. O GitNexus não mostrou consumidores de APP_DIR_PREFIX ou de remove_stage. A fonte confirmou os dois consumidores anteriores e o pedido de descarte em protocol.rs.

Indicadores desta revisão. 15 posições inspecionadas, uma otimização medida, uma ocorrência do prefixo eliminada e um consumidor adicional da constante do Core. Nenhuma nova autoridade do QGK, serviço de concorrência, divisão do Core ou instrumentação de runtime. O piloto isolado não valida o disco, a política real, latência ou RSS.

## Controles complementares

`evidence-run python3 -B -m unittest tests.reconstrucao.installd tests.reconstrucao.installd_paths tests.reconstrucao.installd_diagnostics` encontrou duas falhas de compilação nas fixtures de caminhos em `H3MovJt6`. Os excertos dependiam de imports externos ao trecho compilado. Repus o módulo de constantes real e os aliases storage_paths e FIRST_APP em `installd_paths.py`. O helper com keystore passou em `a4Xc62lB`. A versão final preserva o piloto original sem essa feature, com os mesmos estímulos e asserções, 2/2 em `L2wObRQF` e 14/14 no conjunto em `gmsUUJxY`. Rustfmt dos dois arquivos Rust passou em `bTKfY2v1`. Sem build Cargo por este agente, regressão integral ou diferenciais.
