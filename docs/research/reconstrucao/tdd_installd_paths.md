# AET-247 · Abertura e criação de dados

## Migração entre CE e DE

30/12/2026 · AET-241, fase 3 sobre 9be7b0c4. Em src/subsystems/android/installd, protocol.rs despacha migrateAppData para app_data/migration.rs. migrate_app_data valida volume, pacote e usuário, seleciona a direção e traduz a falha. migrate mantém os descritores da decisão inicial até a transferência. Se nenhum lado estiver marcado, reconfere a ausência de seleção DE e a identidade CE após SETATTR. Um destino já padrão dispensa movimento.

Antes de mover, as cinco decisões MOVE, REMOVE_NAME na origem, ADD_NAME e REMOVE_NAME no destino e RMDIR se referem às mesmas quatro identidades. Após a última autorização, conferir pais a partir da raiz, identidades, marcas e nomes antes de remove_pinned. Depois da remoção, conferir novamente os participantes da transferência. Em storage.rs, verify_same compara dispositivo e inode dos descritores abertos com grafia exata. hand_over usa rename exclusivo e confere o objeto recebido. Nenhum descritor compartilhado entre transações, nova thread ou configuração no Settings.

Ainda há intervalos entre conferência e escrita. Uma falha depois da remoção pode deixar o destino ausente. A verificação final detecta troca, sem tentar desfazer um rename sobre um terceiro objeto. Não assumir exclusão entre processos ou atomicidade. A reversão do recorte restaura o comportamento anterior e suas divergências. Não altera a interface Android. Sem diferencial, integração ou M00 nesta etapa.

### Provas e custo

macOS 27.0 arm64, rustc 1.100.1, Sandbox privada e projeção do índice. Recibos locais run-20261230 em ~/.local/share/aether-context-tools/logs, indicados pelo sufixo. Reproduzir os quatro casos com cargo test --offline --locked -j 2 --features keystore --lib -- subsystems::android::installd::app_data::tests::migration_ e o piloto com python3 -B -m unittest tests.reconstrucao.package_admission.PackageAdmission.test_migration.

- IPT8 troca cada pai e cada home em RMDIR. IPT9 altera dono por outro descritor durante a autorização. IPT10 marca o destino durante RMDIR e cobre transferência e repetição nas duas direções. Aceitações indevidas em gH9ukaPU, três verdes em ygNinNXv.
- IPT11 ganhou uma segunda marca durante SETATTR em 34LLiK1p. Após reconferir DE, sete testes passaram em DWzYs6mW. ODE1tfXJ passou IPT3–11, com 1.518 filtrados. APX4 recusa cada decisão e mantém o erro de transferência depois da remoção. Os 13 controles passaram na árvore ativa e na projeção antes dos contadores (zhn6ckJo, BUIcgYtC) e depois (89LQa3ET, vWMxppxe). Catálogo com 1.599 IDs e seletores distintos.
- CuPUxnGm, compare_migration.py na projeção 241-migration.IH2ZUnMu. Na ordem walk, open, has_mark, identity e verify_identity, o piloto APX4 mede chamadas diretas de migrate. CE já marcado passou de 2/2/2/0/0 a 1/1/1/0/0. CE→DE até a tentativa de transferência passou de 4/4/2/3/0 a 6/3/5/4/7. A fronteira mudou com a remoção da chamada a delete. Os contadores excluem os internos de delete, remove_pinned e hand_over e não medem tempo, syscalls ou T0→T8.
- Cargo check --locked --offline --features keystore,telemetry -j 2 passou com 22 avisos em 9mIVVBhG. Rustfmt apontou apenas a assinatura congelada de fixup_app_data na base s95AnmDF e no resultado 9dmgZilT. Os 31 corpos restantes conferem com a base. Nenhum teste existente removido.
- Context Mode confirmou o despacho omitido pelo grafo. GitNexus resolveu migrate por UID e detectou 19 símbolos no recorte inicial. RTK pelo daily e binário local, fora do PATH. A opção --help do coletor foi interpretada como comando (127), corrigida pela sintaxe dos recibos com restauração de umask no subprocesso.

## Identidade e remoção

30/12/2026, fase 3 sobre e58fb2fc. Em app_data/creation.rs, create_locked → preparação CE ou DE → cache e code_cache → confirmação do diretório → relabel. O xattr inicial de um diretório existente ou a identidade usada para criá-lo alimenta a confirmação de uid, gid, modo e label. Identity::verify em android/inode.rs lê outro xattr e compara o texto por empréstimo. A leitura ainda aloca bytes. Reutilizar a primeira leitura sem confirmar permitia alterar o dono no intervalo. O flock de activity/volume.rs sobre a raiz do store e o de linux/descriptors/volume/mod.rs sobre dados não demonstram exclusão entre esses participantes.

Na remoção, delete → REMOVE_NAME e RMDIR → reconferência das identidades de pai e filho → remove_pinned → comparação de dispositivo e inode → rename exclusivo → finish_removal → conferência sem seguir links → percurso por descritores → conferência antes de rmdir. Se outro objeto chegou ao nome temporário, tenta devolvê-lo com RENAME_EXCL. Se o nome original já estiver ocupado, falha preservando o temporário para recuperação. Não há garantia de atomicidade entre a última consulta e a operação seguinte. A migração ainda precisa comprovar a estabilidade da origem antes de descartar o destino. Nenhuma thread, política configurável, mudança no Settings ou alteração no contrato Android.

### Evidências focais

Recibos locais em ~/.local/share/aether-context-tools/logs/run-* pelo sufixo. macOS 27.0 arm64, rustc 1.100.1. Só diretórios privados.

- R247-IPT2 rejeita a troca de cada campo ao abrir code_cache, em CE e DE, com nova tentativa limpa. Vermelhos 9ehrdJy3 e usLT2bbD. R247-IPT4 usa outro descritor Darwin, atributo ausente e restauração (2NGMc0iD → qikwOTCN).
- R247-IPT5 e R247-IPT6 reproduziram remoção do substituto e aceitação de rótulos trocados durante autorização (SpBJy9mN, SudrKh4V). R247-IPT7 constrói o estado após rename com origem livre e reocupada (SMpmNOgH sem o método). GgaSqK4p passou 11 testes nativos filtrados com keystore. Os testes modelam intercalações determinísticas, sem provar frequência ou escalonamento real.
- Atualizados os recortes e resumos de corpos revisados. 0RldlLW9 e HJSgMfxC expuseram dependência de comentário removido na fixture da raiz. Delimitação por cfg(test) corrigida. 22 controles em cada árvore passaram (xSXf2AIL ativa, b9qpFqpo projeção do índice). Catálogo com 1.595 IDs e seletores distintos. Rustfmt dos quatro arquivos lsF5lCYh e cargo check --locked --offline --features keystore,telemetry -j 2 na projeção 2hNkTOQ5 passaram com 22 avisos do Cargo.

### Custo observado

home_measure.py na pasta privada da campanha injeta measured_private_data_ops só na projeção. Compilação de teste com keystore sem otimização de release, base T8hV5MQu e versão final GOpCdfPH. Quatro pares alternando ordem, processos separados, 13 séries por processo, três descartadas. Cada série mede a média de 100 create_app_data no mesmo par CE/DE com inodes estáveis e de 40 delete de diretório vazio excluindo a criação. fUzToiui confirmou oito execuções e 40 médias por versão. Em µs por chamada, mediana e p95 por posto.

| Operação | Base | Alterada | Variação da mediana |
|---|---:|---:|---:|
| Preparar CE e DE | 405,65 / 433,20 | 426,27 / 439,28 | +5,1% |
| Remover | 214,87 / 232,80 | 227,53 / 244,29 | +5,9% |

Antes da extração de finish_removal, udg7GgQy mediu 387,56 → 405,12 e 204,74 → 208,88 µs. O custo aumentou nos quatro pares finais. Manter as verificações para proteger a identidade. Medir a contribuição em T0→T8 antes de otimizar. Sem inferência sobre o caminho crítico, diferencial Android ou regressão integral.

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
