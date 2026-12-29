# AET-247 · Código admitido e autorização de uma janela

Leitura em 40648878, linhas de src/core/app/activity/visual_request.rs antes de VR. Estado por RTK, consultas no índice da árvore e extração de sítios, inventários e dependências por Context Mode. Filtro pending com 33 funções, 363 sítios de chamada, 26 grupos repetidos e 62 ocorrências nesses grupos, 33 sítios de laço e quatro marcados como espera. As operações de I/O e efeitos indiretos são mais numerosas do que as esperas reconhecidas sintaticamente. Não há medição de desempenho nesta revisão.

## O que o chamador retém

O catálogo entregue pelo Core determina o app, nome de pacote, launcher e digests. Em subsystems/android/admission.rs:23–38,98–138,205–207 cada split tem nome próprio, a ordem é estrita e a lista de uma sessão não muda no percurso. O adaptador não escolhe caminhos ou perfis. A posse tem três durações distintas.

* Leitura da base via verified_code. package_cache::Setup::new:110–119 guarda base e versão. app_languages.rs:33–47 consulta só quando há recurso de idioma, lê posicionalmente e reconfere a versão. visual.rs:365,1144,1269 conferem resolução, restauração e provisionamento. Esses consumidores não usam a coleção de descritores dos splits após cada verificação.
* Aplicativo parado. package_cache.rs:753–775 requer estado de instalação única, stopped, data, UID e tempos de instalação coerentes. visual/pending.rs:159–178 volta a comparar recibo, conteúdo, identidade e descritores no momento da decisão. O código físico desse fluxo não carrega permissão de despacho.
* Lançamento. regime.rs:180–185,604–616, visual.rs:1331–1334 e VisualRequest::acquire conservam InstalledCode, inclusive pares de split. O worker depende de arquivo e versão ainda vivos. Na transferência direta app_worker.rs:837–858 deixa o endpoint de produção apenas com o instalador desta abertura. No preparo de projeção app_worker.rs:895–914 e visual_request.rs:587–595 clonam os arquivos verificados. A verificação independente do worker está documentada em [revisao_app_snapshot.md](revisao_app_snapshot.md).

## Inventário e decisão por função

| Linha e função | Responsabilidade, custo e decisão |
| --- | --- |
| 17 Decisions::bind_packages | Uma reserva sob Mutex. Recusa slot ocupado ou decisão já publicada. activity.rs:715–734 liga a projeção ao Pending antes de criar os consumidores. Preservar ordem. |
| 26 Decisions::cache_decision | Confere identidade antes de retirar Pending. Mutex liberado antes de prepare. reuse::measure delimita cache, variável de auditoria só com trace. Publica uma vez em OnceLock. A retirada seguida de erro não autoriza nova tentativa implícita. Preservar a ligação prévia. |
| 85 installed_directory | Enumera data/app e cada bucket com prefixo ~~. Retém o primeiro diretório válido e percorre o restante para detectar duplicata. Recusa entrada de tipo errado. Erros DENIED são ramos distintos. Não retornar cedo nem transportar resultado entre etapas. |
| 111 installed_file | Resolve de novo e abre só base.apk pela pasta. visual/update.rs:47–58 lê bytes, deriva digest e chama verified_package separadamente. A segunda busca pode observar substituição. Não compartilhar entre leituras. |
| 118 installed_libraries | A ausência de lib ou arm64 é permitida. Para cada arquivo exige tipo, um link, device, UID e rótulo próprio. O volume é consultado uma vez. Preservar a abertura pelo descritor e a comparação posterior pelo worker. |
| 150 verify_apk | Exige regular, tamanho máximo, um link, device, UID, modo e atributo. A primeira metadata determina os limites exatos. A segunda sucede o hash e detecta mudanças. len é acesso ao mesmo valor em memória. Preservar inclusive ordem e retorno de erros. |
| 172 verified_code | Candidato VR1. Antes da base, valida os splits e destrói todo o vetor. O chamador não recebe a coleção. Pode entregar cada par validado ao descarte imediatamente, mantendo a verificação integral e a nova seleção da base. |
| 178 verified_splits | Candidato VR1 e VR2. Uma enumeração por grupo se não vazio, um nome, abertura, hash e versão por split. Tomar a fatia de uma vez e permitir entrega imediata em ordem, sem alterar hash ou compartilhar versões. |
| 194 verified_package | Verifica a base por nova resolução, inclusive depois dos splits. Preservar. Também compara a gravação em package_cache.rs:579–584. |
| 212 VerifiedPackage::acquire | Guarda apenas o par físico da instalação parada verificada, sem usar o tipo de lançamento. Preservar. |
| 217 VerifiedPackage::check_path | Exige o nome vinculado à instalação parada. Delegação para regra comum. |
| 221 VerifiedPackage::data_inodes | Consulta CE e DE do pacote explicitamente fornecido usando a identidade retida. Não autoriza outro usuário. Preservar. |
| 228 VerifiedPackage::check_current | Compara a versão anterior com uma nova aquisição e com cada FD vivo. Uma comparação isolada não detecta mudança posterior em uma das aquisições. |
| 235 checked_package_path | Resolve code_path/base.apk por app_snapshot::source e verifica a versão nomeada e a retida. A regularidade de source consulta metadata antes da consulta seguinte. Só consolidar futuramente se o auxiliar devolver a versão e houver prova específica. |
| 246 package_data_inodes | Abre data, user_de, data/data e user_de/0 e um filho do pacote em cada. Exige dispositivo, UID e rótulo de dados fixado pelo perfil. Inodes devem ser positivos e distintos. Preservar a diferença entre CE e DE e a propagação de NotFound. |
| 275 revalidate_setup | Fixa o digest da aplicação para o controle de transição do setup. Não aceitar digest recebido do adaptador. |
| 284 revalidate_code | O primeiro hash já consumiu o cursor. Reabre independentemente e compara com o FD retido antes e depois de verificar conteúdo e rótulo. Compara mtime, tamanho e gid da versão anterior e reabre pelo nome no fim. A consulta contígua de metadata em verify_apk fica preservada nesta onda. |
| 311 InstalledCode::acquire | Candidato VR2. Retém todos os pares na ordem do catálogo, depois a base e sua versão. Manter os descritores até saída do plano, inclusive durante esperas. |
| 322 InstalledCode::check_path | Mesma checagem do caminho selado, aplicada ao código admitido. Usada ainda na recuperação em package_cache.rs:938–944. |
| 326 inherit_external_code | Só para app externo. Duplicação com transferência real a outro processo. Não substituir por empréstimo nem expor caminho. |
| 334 app | Acesso por valor ao identificador estável. Preservar. |
| 338 verify_dispatch_target | Revalida proprietário, abre a base atual, compara versão e identidade do FD retido. Com splits, resolve diretório de novo e compara a versão de cada nome e de cada FD. O segundo percurso pode observar uma instalação duplicada. Não eliminar a segunda resolução sem prova de concorrência. |
| 363 installed | Referência à base mantida viva por InstalledCode. Preservar. |
| 368 splits | zip depende da cardinalidade e ordem exatas da coleção. Nome é construído por item para app_snapshot::create. Uma coleta parcial truncaria silenciosamente o resultado. Cobrir cardinalidade em VR2. |
| 372 direct_roots | Reobtém raízes com a versão do código instalado. Preservar. |
| 376 InstalledCode::data_inodes | Delega ao verificador comum com o pacote da aquisição. Mesma regra para prova do adaptador e abertura direta. |
| 382 admit_direct | Três pares de verificações de código e raízes separados pela espera do instalador e pelo callback de preparo. Cada falha evita uma ação distinta. Descartar o resultado preparado automaticamente quando a última falha ocorrer. |
| 415 VisualRequest::acquire | Resolve o digest admitido, guarda código, modo e geração, sem abrir CE. activity.rs:668–689 cria canal privado com timeout de leitura de 240 s. |
| 430 selector | Autentica geração, digest e modo na mensagem de 81 bytes e deriva 5 ou 9. A conversão repetida de booleano não representa I/O. |
| 444 check_dispatch | A cada recibo de 17 bytes exige geração, seletor de etapa e FD instalado com um link. Não substitui verificação do destino de despacho. |
| 454 check_storage | Revalida quadro de 56 bytes, geração, sequência em 1 até 2⁶³ exclusivo, tag, inode do APK, link e raízes reais distintas. Os dois grupos de erro separam prova inválida da divergência observada no volume. |
| 477 supervise_finish | Sequência A, F e D com PID positivo, estável e, quando fornecido, o filho real. Perda L só após A. Revalida titular, geração e link por mensagem. Sem timeout interativo após A, com 15 s após F. Só mede repouso em F. Quadro parcial ou EOF não são saída limpa. |
| 528 authorize | Orquestra canal, cache, instalador, despacho, armazenamento, projeção, confirmação e supervisão. Manter leituras, respostas, limites e erros por etapa. Ver sequência abaixo. |

## Efeitos e fronteiras de autorização

* A rota gerenciada obtém Decisions antes de conceder endpoints. binder_domain.rs:105–110 compartilha a decisão com managed e liga o canal ao plano de instalador. No setup, binder_grants.rs:93–102 chama Setup::decide, que revalida em package_cache.rs:122–143 antes e depois da decisão. O fato de existir um Mutex não concede segurança a uma religação concorrente durante prepare. Hoje a composição liga uma vez antes de iniciar o consumidor. Reavaliar se a composição mudar.
* Em authorize, o seletor vem da geração da sessão. Cada read_exact no mesmo buffer recebe uma mensagem nova. Em hosted, C permite calcular cache, I registra a testemunha e a próxima resposta deve coincidir com o seletor. A verificação do dono em activity.rs:53–62 compara diretório, device, inode e objeto de identidade. Pode ser seguida por uma consulta interna de identidade na decisão do cache ou por verificação posterior dentro do gate. A etapa de installer.rs:100–127 adquire Mutex, verifica o filho e chama a validação antes de sinalizar despacho. O titular pode mudar durante a espera. Não transportar um resultado positivo anterior.
* install_receipt.rs:26–146 usa um leitor privado com orçamento compartilhado por fragmentos, registro ICE1 de até 12 s, mensagem final OPN1 direta ou APP1 gerenciada com 1 s e EOF obrigatório. Faz nova consulta de data. A validação da prova de armazenamento ocorre antes de consumir a testemunha. Em seguida activity.rs:38–50 revalida a identidade recebida e o dono atual antes de responder.
* No caminho hosted, J permite apenas projetar o app. O retorno da geração ainda deve chegar em 4 s antes de +. Reconfere o armazenamento e o proprietário antes de ManagedWorker::start. A sequência é lida novamente da prova em memória para inicializar o worker. app_worker.rs:1100–1158 monta os canais, cria o filho e comunica PID. A thread scoped supervisiona o processo em paralelo à conclusão interativa. Em erro do protocolo fecha o canal, aguarda join e não transforma falha de coleta em sucesso. Sem hosted, segue a fiscalização interativa sem PID fornecido ou retorna Complete no modo sem janela.
* Na via direta app_worker.rs:880–949 já testa o destino antes de preparar canais e host. O teste seguinte em admit_direct ocorre depois dessas operações. A espera por installd e a projeção podem permitir troca de CE, DE, titular ou código. Preservar as três observações e a limpeza em falha. Na função verify_apk, reuse.rs:17–41 conserva a medição do leitor e seus bytes quando ativa. A otimização proposta não contorna a função de digest.

## Decisão e limites

[Plano VR1–2](tdd_visual_request.md). O único trabalho eleito para o corte é reter a coleção completa em uma consulta que só devolve a base. A abertura de um split já validado não é consumida de novo nessa consulta e não há bloqueio adquirido no arquivo por essas funções. A proteção do volume pertence ao chamador. Não introduzir armazenamento persistente ou cache de nome. Um fechamento antecipado não deve ser interpretado como prova de imutabilidade da instalação futura.

A revisão cobriu os blocos de teste preexistentes nas linhas 645–1195 por leitura, inclusive recepção fragmentada, geração, troca de APK e dados, ordem de encerramento e cancelamento. Permanecem congelados e não executados. As provas focais devem controlar separadamente o descarte transitório e a retenção de despacho. Sem novo modo, informação persistida ou parâmetro de Settings.
