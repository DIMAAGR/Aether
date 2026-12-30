# AET-247 · Abertura e criação de dados

Onda 2 sobre cb439cd7. Caminhos relativos a src/subsystems/android/installd.

| Corpo | Trabalho e dependência |
|---|---|
| layout.rs 73, prepared_ce | Verificação integral para criação e nova consulta. Não guardar resultado entre transações. |
| 79, reopened_ce | Só depois de reopen bem-sucedido, sem código intermediário. Omite os pais já verificados. |
| 83, internal_ce | Percorre CE e os pais solicitados. Mantém erro de identidade e recusa de layout incompatível. |
| endpoint.rs 66, serve_with_receipt | Seleciona o verificador pela origem do diretório antes do registro do serviço. |
| initial.rs 178, serve_initial_data | Reabre, verifica CE e só então atende. Os pedidos de criação continuam em ordem, inclusive o primeiro erro. |
| app_data/creation.rs 102, create_locked | Chamado por create_app_data. Trata CE e DE conforme flags. Usa os descritores de cache para registrar os inodes em CE. DE dispensa os descritores após o preparo. |
| 175, create_data_directory | Por raiz, prepara home e os dois caches. Repara grupo ou cria. Novo home ou label alterado exige percorrer a árvore. Caso contrário percorre apenas caches criados. |
| 208, prepare | Confere identidade do diretório existente e a devolve com o descritor. No novo devolve None. Os consumidores de perfis e diretórios do sistema descartam a identidade. |

R247-IPT1 cobre reabertura, troca de pais antes da consulta seguinte e layout antigo. R247-IPT2 cobre criação, repetição, substituição e mudança de label em árvore sintética. Uma abertura por cache CE fora da caminhada de relabel e uma leitura de identidade por home inalterado. A comparação de corpos congelados em app_data encontrou mudanças em create_locked, create_data_directory e prepare. O primeiro já possuía prova própria. Os 33 corpos congelados continuam cobertos.

## Troca durante a preparação

30/12, sobre 48a2c7d1. O piloto original consultava o inode pelo caminho a cada leitura. Isso não representava um descritor que continua apontando ao objeto após uma renomeação. A injeção em R247-IPT2 troca a entrada no instante de obter o inode antigo. Vermelho 2c7AHODj com aceitação do cache destacado. O nome create_locked não prova exclusão.

Em creation.rs, create_locked entrega a storage::Directory::cache_inode o nome esperado e o descritor de cada cache CE. A operação compara o dispositivo e inode do diretório aberto com status_of_component sobre o pai e o nome, usando fstatat sem seguir links. Divergência ou remoção interrompe a operação antes do sucesso CE. Não há nova abertura. A observação vale no instante da consulta e não impede uma troca posterior. Não há alegação de atomicidade na publicação de dois atributos.

R247-IPT3 vermelho bxvU3Mta por método ausente, verde G9VUKVJB em diretório privado Darwin. Testou manutenção, remoção do nome, symlink para o objeto correto, substituição e reabertura. Um teste executado e 1.518 filtrados. CtnUd9I2 com 21 controles focais na projeção, fl8IgzJD com quatro na árvore ativa. Recibos locais run-20261230. Não houve modificação de uma instalação pessoal.

Microbenchmark local measure_cache.c, 2EEQqwQZ e vVoqhJCN. Ordem rotativa, 10 mil operações por variante, três voltas de aquecimento e 21 medidas. Mediana e p95 por cache em ns. Reabertura com fstat e close 9.161 e 9.352. Só fstat 255 e 264, mas aceita o nome destacado. Com verificação fstatat 890 e 917. A medição cobre as primitivas aquecidas no mesmo diretório, sem Binder, escrita de atributos ou abertura de aplicativo. O custo adicional de 635 ns na mediana preserva o controle do nome.

Segue aberta a mudança de label entre prepare e relabel. Verificar posse do volume entre processos e substituição depois da consulta. Não compartilhar descritores entre pedidos. [Recibos e limites](concorrencia_abertura.md#pacotes).
