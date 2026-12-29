# AET-249 · Pilotos locais de MediaStore e companheiros

Plano anterior ao corte. [Métodos, chamadas indiretas e referências](revisao_activity_media.md). Pilotos em executáveis isolados de vida curta e dados artificiais, sem boot, Cargo, coleta da pasta de mídia real ou efeitos em outros processos. Rodar cada seletor por `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.activity_media.ActivityMedia.test_row` com o nome pertinente.

| Caso | Método | Medição e contrato |
| --- | --- | --- |
| R249-AMED1 | test_row | Diretório com zero cálculo de hash e sem strings destinadas a nulo. Tipos e posições de arquivo, pasta e extras. |
| R249-AMED2 | test_projection | Sem validação redundante nem cópia individual de nomes na projeção padrão. Texto exato e ordem. Projeção externa inválida antes da leitura. |
| R249-AMED3 | test_delete | Quantidade de comparações de Value na filtragem, duas leituras, permissão antes da seleção, renomeação, remoção de filhos primeiro e falha de item. |
| R249-AMED4 | test_observed | Não percorrer os itens antigos em busca de remoções quando o mapa está vazio. Não alterar expansão, nomes duplicados, grupos e ordem. |
| R249-AMED5 | test_companion | Uma busca do secundário por operação, spawn único e posição imediatamente consumida após o último efeito. Remoção anterior em chamada independente, nomes de autoridade internos e espera externa, ordem de entrega, cota e recusa sem criação. |
| R249-AMED6 | test_publish | Diagnóstico do saldo de watches depois da falha parcial e no encerramento da sessão. Sem correção de posse ou alteração de Binder neste passo. |

A instrumentação deve contar apenas operações sob estudo. Um diagnóstico positivo caracteriza a reprodução e não prova recuperação. Se uma mudança de custo alterar ordem, bytes ou autoridade, retirar o corte correspondente mantendo o controle.

## Evidências

Base 3cd33622, macOS 27.0 e rustc 1.100.1, edição 2024. IDs do diretório `run-20261229-` seguidos do identificador da coluna. Primeiras cinco sondas com Red por asserção e saída 1. Green e Refactor saíram 0 individualmente.

| Controle | Red | Green | Refactor | Medidas da fixture |
| --- | --- | --- | --- | --- |
| AMED1 | 012234.KDxZ1upV | 012322.DKyJ9pjZ | 012351.PeEqDA35 | Pasta de 54 colunas, hash 1 → 0, alocações e crescimentos (9,5) → (5,4) → (5,2). |
| AMED2 | 012237.inVvor34 | 012322.TM7Fg9eS | 012351.MSGYtQgx | 61 testes de nome padrão → zero. Alocações e crescimentos (65,2) → (2,7) → (2,1). |
| AMED3 | 012238.F6jtvUML | 012323.exVLcJh6 | 012352.gzsaWhBP | 561 comparações de Value → zero. Há consultas ao novo conjunto de ids. Mesma segunda leitura, 32 remoções solicitadas em ordem e 31 sucessos. |
| AMED4 | 012238.FLZPyzT4 | 012323.A4wB2ixP | 012352.8LMQyy3a | Após casar os dois ids, 2 consultas residuais no mapa de remoções → zero. |
| AMED5 | 012239.rGJqo9i0 | 012324.rKYFxpn0 | 012353.f4bJAySE | Comparações de nomes [3,4,4,4,2] → [1,2,2,2,1], alocação na espera externa com fila reservada 1 → 0. |

As primeiras montagens 012221.8X8k8boe, 012223.ZiNfcVNd, 012223.F0A4OTFz e 012223.xgygtsEN deixaram pub(super) na raiz do executável. Em 012223.7ObcsvZs e 012223.0Kivir4V a instrumentação também atingia o campo do processo principal e não emprestava uma String. Ajustados exclusivamente o escopo de visibilidade no recorte sintético e o medidor de comparações. Os erros de compilação não contam como Red.

## O que cada medida cobre

* `row` só calcula os campos não nulos de arquivos. A largura é conhecida antes de montar o vetor. Diretório com acento e arquivo com nome iniciado por ponto exercitam o preenchimento e a raiz. O classificador MIME é simulado. `Media::select` passa uma sequência emprestada a `Selection::sql`, usando diretamente o esquema para a projeção vazia. O primeiro Green mostrou mais crescimentos de capacidade. A versão final calcula a capacidade dos nomes antes de escrever. A chamada com projeção explícita ainda faz a verificação antes da leitura. O dublê no limite de table_query verifica texto, quantidade de scans e ordem de colunas. Não houve execução do SQLite ou alteração de suas políticas.
* `Media::delete` conserva a verificação de escrita e a segunda visão do diretório. A escolha do SQL é consumida em um HashSet de inteiros. Custo adicional de memória proporcional aos ids no lugar da busca aninhada. A ordem vem exclusivamente das linhas da segunda visão em sentido inverso. O simulador de árvore altera o caminho do id 2, adiciona um não escolhido e retorna falha ao remover 15. O resultado do SQL repete o id 2. O teste usa um descritor de diretório temporário e dublês das operações de remoção, sem alteração de arquivos reais. Não prova atomicidade contra substituição concorrente. O caso negativo intencional registra o erro de remoção e a contagem dos demais sucessos.
* `observed::difference` evita a última varredura apenas se nenhum id restou. A sonda cobre atualização de áudio para vídeo com mudança de Download, ordem dos dois volumes, diretório sem modificação visível, remoção com ids repetidos e inserção. Não cobre o agendamento do FSEvents.
* `ensure_process` mantém o caso principal e delega a `secondary`. `sibling_provider`, `provider_for_other` e `send_in` recebem o empréstimo mutável da própria entrada. Em processo existente position e indexação são adjacentes. Na criação a posição é o comprimento imediatamente após o retorno de spawn e antes de push. O vetor pode realocar sem invalidar o número lógico da entrada e o empréstimo nasce só depois da inserção. A posição não escapa, e nenhuma alteração da lista pode se interpor até o último uso da referência. Uma morte posterior desloca o outro processo, encontrado em nova pesquisa. A prova verifica dois processos iniciados, principal acordado, nome não declarado rejeitado, cota de fila, saída do primeiro, posição do segundo, nome na notificação e códigos 10,11,12 recebidos na ordem após FINISH. `ProviderRequest` guarda a authority apenas em `Waiter::Thread`. `notify_waiting` consome a string e `companion_died` ainda descarta todas as esperas daquela thread pelo handle.

## AMED6 · Diagnóstico sem alteração de retenção

012239.TmOJlPl1 e 012353.xxrpnfaQ, ambos saída 0 ao reproduzir o estado observado. A sonda substitui published_providers por dois handles já admitidos e falha no segundo watch. O primeiro permanece na coleção de observações e a publicação não foi confirmada. Nenhum solicitante recebe handle parcial. `Companions::close` chama forget para thread e primeiro handle, com saldo local final zero. Isso não comprova cancelamento físico em Binder nem cobre falha de forget. Antes de implementar compensação é preciso decidir reenvio, colisão de cookie, morte já pendente e posse durante uma recusa de cancelamento.

Context Mode para buscas, consumidores e comparação de testes. RTK para estado e diffs resumidos. Leitura direta para análise completa dos recortes e conferência dos logs focais curtos. Sem indexar URLs ou saída RTK. Preservados media/tests.rs e bloco de testes de media/observed.rs, prefixos SHA-256 2b24f26b50b7900b e 710bf6ccdf6700a0. Diff --check limpo. Sem integração, compilação Cargo, suíte legada, boot ou diferencial nesta unidade.
