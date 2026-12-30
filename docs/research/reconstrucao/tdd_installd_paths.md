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

**Questão de concorrência em aberto.** O nome create_locked não demonstra exclusão. O piloto substitui entradas entre operações. Faltam substituições durante o preparo, inclusive troca de nome após abrir cache e mudança de label antes de relabel. Verificar posse do volume entre processos antes de aceitar equivalência. Não compartilhar descritores entre pedidos. [Recibos e limites](concorrencia_abertura.md#pacotes).
