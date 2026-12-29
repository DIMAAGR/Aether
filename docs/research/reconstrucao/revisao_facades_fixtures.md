# AET-241 · Revisão das fixtures de fachadas Android

Inspeção estática em `fce20bf4` sob `src/subsystems/android/`. Os sete arquivos coincidem byte a byte com `6a5059db`. São 5.122 linhas e 163 funções, sendo 96 marcadas com `#[test]`, 62 auxiliares no inventário e cinco auxiliares internos aos casos (query, play, words, feedback e request). Todos os casos, auxiliares e expectativas permanecem congelados. Nenhum foi executado. As comparações com capturas descrevem oráculos locais, sem novo diferencial Android.

As linhas indicam o início de cada função. A última coluna registra lacunas ou propostas para testes novos, sem concluir que o produto falha nesses cenários. Preservar verificações por pedido, inclusive em duplicações aparentes. Uma segunda chamada pode atravessar mudança de dono, autorização, geração ou estado do objeto.

## Facades, 47 casos

`facades/tests.rs` → `facades.rs` em `offers` 204, `supports` 242, `answer` 1004, `answer_with_toast` 1013 e `oneway` 1047. A composição em `new` 477 e os ajustes de permissões antecedem `dispatch` 775. Separar o custo de consultar do de registrar um objeto ou iniciar um efeito. Acompanhar também `reply_flags` 1135, `died` 1085 e `release` 629. Não atribuir passagem pelo despachante aos controles que chamam diretamente o codec.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `watch` 23, `forget` 31, `send` 36 | Registram retenção, liberação com indicação de morte e envio. A vigília pode falhar por desconexão. | Injetar falha no segundo objeto e contar compensações, inclusive após nova morte. |
| `objects` 51, `node` 58, `conversation` 70, `received` 99, `call<'a>` 131, `exception` 204 | Montam conversa, isolam nós, traduzem objetos para handles sintéticos e leem a exceção. | O primeiro inteiro não valida o restante da resposta. Conferir bytes, offsets e consumo total de forma independente. |
| `the_focus_stroke_width_follows_the_density` 144 | Arredondamento do traço por densidade, inclusive mínimo positivo. | Adicionar fronteiras imediatamente antes e depois de meio pixel. |
| `the_captured_answers_are_reproduced` 154 | Reprodução de nove respostas síncronas, quatro chamadas sem resposta e um retorno observado com vigílias. | Captura finita. Variar a ordem de morte e remoção. |
| `what_the_facades_cannot_answer_is_refused` 209 | Negativas de transação, duplicação, identidade, morte e flags de resposta. | Conferir que um erro não muda a próxima chamada válida. |
| `captured_ui_feedback_matches_the_query_and_four_oneway_requests` 310, `ui_feedback_exposes_only_the_read_and_the_one_way_effect` 349, `query` 360, `play` 382 | Consulta de feedback e quatro efeitos capturados. Os auxiliares separam leitura de operação unidirecional e exercitam pedido inválido. | Contar efeitos nos dois sentidos com código válido enviado na direção errada. |
| `velocity_strategy_requires_an_exact_query_and_a_session_snapshot` 405 | Estratégia de velocidade da sessão com token e tamanho exatos, recusa código desconhecido e sobra. | Comparar duas sessões com perfis distintos. |
| `input_devices_listener_is_held_once_until_death_or_drain` 474 | Retém um ouvinte de dispositivos até morte ou drenagem, rejeita repetição e forma inválida. | Reutilizar o mesmo número de handle após morte e conferir nova vigília. |
| `device_config_observers_are_released_on_unregister_death_or_drain` 525, `config_observation_cannot_authorize_other_content_or_notify_writes` 584 | Observadores de configuração liberados em remoção, morte e drenagem. Observar não autoriza outros conteúdos nem escrita. | Falhar a vigília e procurar registro residual. |
| `an_app_observes_the_settings_tables` 683 | Registra observação nas três tabelas. | Conferir soltura individual e final. |
| `tracker_absence_is_scoped_to_the_no_ime_profile` 714 | Ausência específica do rastreador no perfil sem IME. | Controlar perfil com IME e recusa de transação desconhecida. |
| `virtual_keyboard_is_the_only_input_device_and_preserves_key_behaviors` 765, `words<const N: usize>` 791, `querying_input_devices_cannot_acquire_a_host_device_or_change_the_set` 850, `captured_virtual_keyboard_differs_only_in_its_session_generation` 903, `an_app_learns_which_keys_the_window_sends` 930 | Teclado virtual único, leitura de palavras e amostras de teclas, rejeição de consultas alheias. A captura admite diferença na geração e a consulta de teclas distingue fonte e comprimento. | Comparar cada entrada, controlar alteração fora da geração e contar acessos ao host. |
| `virtual_key_feedback_is_scoped_to_the_session_without_an_actuator` 959, `feedback<'a>` 974, `captured_virtual_key_feedback` 1010 | Feedback de tecla sem atuador. Exercita truncamentos, pacote divergente e quatro capturas. | Contar tentativas de adquirir atuador em rejeições e sucesso. |
| `enabled_accessibility_list_respects_the_profile_and_user` 1039 | Lista de acessibilidade vazia limitada por perfil e usuário. | Trocar usuário sem renovar o solicitante e observar recusa. |
| `clipboard_reads_return_the_empty_session_without_acquiring_content` 1093, `clipboard_does_not_accept_another_identity_or_malformed_request` 1133, `a_copied_clip_can_be_pasted_described_and_cleared` 2642 | Leitura vazia sem conteúdo, rejeição de identidade e forma, cópia de item, descrição, aviso, limpeza repetida e máscara temporal. | Duas sessões com mesma identidade devem demonstrar isolamento de conteúdo e avisos. |
| `only_a_known_readable_key_can_be_observed_in_global_settings` 1234, `request` 1238 | Monta pedido de observação de chave global conhecida e legível e testa remoção. | Revogar acesso entre registro e entrega. |
| `media_observers_hear_what_r1_would_tell_them` 1308, `a_provider_is_observed_and_announced_only_where_it_is_known` 1356 | Escopo de URI, descendentes, usuário e autoridade conhecida no aviso. | Contar entregas com observadores sobrepostos e morte de um deles. |
| `android_reference_ui_mode_and_search_read_parcels_match_wire_codec` 1404, `android_reference_ui_mode_callback_matches_translated_wire_codec` 1454 | Confere codificação de leitura e tradução de callback com offsets e flags. Parte do material é montada diretamente no codec. | Cruzar também o despacho completo e contagem de referências. |
| `enqueue` 1510, `toast_call` 1534, `toast_callbacks_follow_receipts_and_expire_without_polling` 1545 | Pedido de toast sintético, confirmação de exibição, expiração e ocultação. | Relógio controlado no instante de expiração e recibo tardio. |
| `refused_or_dead_toast_never_reports_a_false_receipt` 1595, `toast_cancel_requires_the_active_token` 1622, `malformed_toasts_and_other_session_identities_never_reach_the_window` 1648, `toast_releases_the_two_exported_objects_on_drain_or_lost_receipt` 1691 | Recusa ou morte não confirma exibição. Cancelamento por token, forma inválida e perda de recibo cobrem liberação dos dois objetos. | Forçar falha só na segunda retenção e verificar o primeiro objeto. |
| `channel` 1715, `ask` 1734, `status` 1749, `channels_follow_the_r1_rules_and_belong_to_the_package` 1754 | Montagem de canal, chamada, status, criação, importância, exclusão e recriação pelo pacote. | Repetir identificador em outra sessão e testar independência. |
| `full_screen_intents_follow_the_installed_permission_of_the_caller` 1846, `app_active_notifications_and_notification_delegates_match_r1_contracts` 1873 | Intenção de tela cheia condicionada à instalação, notificações e delegação restritas ao chamador. | Revogar permissão após consulta e antes do próximo pedido. |
| `post` 1914, `own_sender` 1936, `timer` 1943, `timer_with` 1948 | Geram postagem, remetente e temporizador com objetos e campos variáveis. | Validar contra captura independente, pois escritor e leitor podem compartilhar premissa. |
| `a_notification_reaches_the_mac_once_and_leaves_with_its_cancel` 2018, `a_version_for_the_locked_screen_does_not_hide_the_channel` 2098, `the_notification_of_a_service_leaves_with_the_service` 2120 | Entrega simulada, desabilitação, toque, descarte, ação, texto, cancelamento e encerramento de serviço, inclusive variante de tela bloqueada. | Nenhuma confirmação do cliente nativo. Repetir retorno de ação após remoção. |
| `a_notification_is_bounded_and_an_unknown_form_does_not_reach_the_app` 2176 | Recusa identidade e objeto nulo. Nos cortes alinhados de quatro em quatro bytes exige apenas código zero em 2214. | Separar tolerância do transporte de elegibilidade de exibição. Verificar contadores por classe de corte. |
| `channel_groups_carry_their_live_channels` 2219, `channel_requests_are_bounded_and_stay_in_the_session` 2270 | Canais vivos por grupo, erros de pacote e pedidos truncados. | Verificar ausência de mutação e enumeração após falha intermediária. |
| `app_ops_answer_the_initial_modes_of_the_caller_only` 2307 | Modos iniciais de AppOps ligados ao chamador, inclusive operações e identidades inválidas. | Não generalizar para mutação ou persistência. |
| `alarms_pass_the_r1_checks` 2363, `an_alarm_is_replaced_removed_and_shown_as_the_next_clock` 2713 | Admissão de alarmes, permissões, flags e formas inválidas. Substituição, remoção e próximo alarme com drenagem de ouvinte. | Separar consulta de disparo, testar igualdade do prazo e cancelamento. |
| `services_of_absent_features_answer_what_r1_gives_without_them` 2443, `text_services_have_no_spell_checker` 2538 | Respostas específicas de capacidades ausentes e corretor inexistente por usuário. | Contar tentativas de ativação e separar ausência conhecida de código desconhecido. |
| `power_reports_an_interactive_session_and_checks_wake_locks` 2570 | Sessão interativa, estado térmico, isenção e admissão de wake lock por pacote, permissão e display. | Sem prova de aquisição física. Usar contador do provedor sintético. |
| `a_provider_has_no_widget_and_answers_only_for_itself` 2775 | IDs de widget vazios, pin recusado e restrição ao próprio pacote. | Verificar troca de usuário e inexistência de retenção. |

## Contas, 10 casos

`facades/accounts/tests.rs` → `facades/accounts.rs`, `answer` 533, `read_account` 446, `check_visibility` 514 e `write_filtered` 431. Separar exposição da conta em `show_account` 242 de autorização de token em `allow_account_token` 267 e notificação em `account_news` 360. A mesma conta pode ter consumidores diferentes.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `new` 14, `vault` 22, `drop` 28, `account` 33, `invoke` 38, `seen` 80, `add` 168, `password` 177, `set` 183 | Pasta e cofre temporários, limpeza, codificação, invocação, leitura e modificação de conta sintética. | Separar montagem de dados, escrita e falha de limpeza. Nunca usar material de instalação pessoal. |
| `empty_store_returns_empty_lists_without_touching_disk` 88, `only_the_authenticator_has_the_type_even_without_the_account` 102, `authenticators_are_told_to_the_apps_that_see_them` 150 | Vazio e remoção sem armazenamento, controle do tipo pelo autenticador e visibilidade da lista. | Instrumentar abertura de arquivo mesmo sem criação e consultar com UID reutilizado. |
| `accounts_persist_encrypted_enforce_visibility_and_clean_up_on_owner_uninstall` 193 | Persistência, visibilidade, remoção pelo dono, invalidação e eventos. Verifica ausência de substrings em claro. | A amostragem não certifica proteção de segredos. |
| `two_sessions_do_not_undo_each_other` 262 | Atualizações intercaladas entre duas sessões. | Intercalação sequencial não prova simultaneidade. Usar barreira controlada antes da publicação. |
| `secrets_that_cannot_be_read_are_told_and_never_erased` 278, `an_account_is_added_with_who_sees_it` 300 | Estado ilegível preservado e controle de visibilidade inicial com recusa atômica. | Comparar bytes e eventos em falha de gravação. |
| `what_the_user_allows_survives_any_text_and_goes_with_the_app_or_the_account` 343, `the_user_shows_and_hides_an_account_but_not_against_its_authenticator` 401, `a_long_token_type_is_kept_and_one_without_end_is_refused` 436 | Concessão e revogação, limites da autoridade sobre visibilidade, tipos extensos aceitos e texto inválido recusado. | Consultar de outra sessão após revogar e conferir ausência de token residual. |

## Áudio, 3 casos

`facades/audio/tests.rs` → `facades/audio.rs`, `answer` 364, `rescale` 177, `set` 217 e `adjust` 224 para volume. No foco, `request_focus` 282 e `dispatch` 133 implicam verificar a vida das referências em `remove` 261, `drop_unused` 253, `died` 471 e `release` 483.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `watch` 16, `forget` 20, `send` 24, `send<'a>` 34, `focus` 58 | O dublê registra referências e envios. Os construtores montam transações e foco. | Permitir erro de retenção e de callback independentemente. |
| `a_volume_is_kept_and_stays_in_the_range_of_its_stream` 71, `a_volume_of_another_package_is_refused` 101 | Volume limitado, alias e silêncio, fluxo inválido e pacote estrangeiro. | Comparar estado antes e depois de cada recusa. |
| `a_short_sound_borrows_the_focus_and_gives_it_back` 111 | Foco transitório, retomada, sinais, abandono e morte do objeto. | Falha na segunda retenção não deve remover o dono anterior nem duplicar a retomada. Sem dispositivo real. |

## Sessão de mídia, 5 casos

`facades/media_session/tests.rs` → `facades/media_session.rs`, `answer` 696 e `answer_session` 660. Seguir `controlled` 471, `enqueue` 436, `write_queue` 232 e `tell_queue` 248. A fronteira de publicação é a fila completa. `end` 295, `died` 767 e `release` 787 exercem responsabilidades distintas.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `watch` 16, `forget` 19, `send` 23, `new` 34, `send` 40, `create` 66, `listen` 77, `node` 86, `state` 94 | Aplicativo substituto, nós, controlador, assinatura, envio e leitura de estado. | Distinguir falha de transporte de erro retornado pelo serviço. |
| `a_controller_follows_the_player_and_asks_it` 101 | Nós distintos, reprodução, pausa, posição em intervalo e pedido de busca restrito. | Fixar o relógio e provar o instante exato de pausa. |
| `a_queue_comes_in_parts_and_is_read_at_once` 157 | Fila parcial invisível até montagem completa, com leitura sem sobra. | Recusar parte inválida e conservar fila anterior. Medir objetos e bytes por fragmento. |
| `metadata_loses_only_its_pictures` 186 | Metadados preservados ao retirar imagens. | Combinar imagem no início e fim com campo repetido. |
| `an_ended_session_says_so_and_lets_everyone_go` 217, `an_app_sees_only_its_own_sessions` 244 | Encerramento, retorno tardio, morte, drenagem, visibilidade própria e código desconhecido. | Reutilizar nó após encerramento e conferir que o retorno antigo não atinge o novo dono. |

## Settings, 12 casos

`settings/tests.rs` → `settings/mod.rs`, `for_application` 279, `answer` 515, `call` 365, `identify` 310, `keys` 316 e `enforce_readable` 325. Separar o caminho de valor em `value_reply` 461 e a montagem de `reply` 492 da decisão de observação em `can_observe_global` 302.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `field<'a>` 10, `hex` 15, `exchanges` 23, `caller` 53, `authority` 61, `call<'a>` 69, `request` 81, `get` 94, `reply_entries` 100, `status` 132, `captured_provider` 488 | Decodificam capturas, constroem solicitante, autoridade, pedido e provedor. Leem mapa simplificado e status. | Status e entradas não demonstram ausência de bytes extras. |
| `captured_requests_get_the_captured_replies` 137 | Três respostas comparadas à captura, objeto em 196 e bytes variáveis do descritor em 204..212. | Verificar a região referida e seu descarte separadamente. |
| `system_and_secure_answer_only_proven_initial_values` 156, `only_a_store_keeps_names_that_android_does_not_have` 209, `fresh_user_reads_the_provider_defaults_and_unset_names` 259 | Valores iniciais de tabelas, nomes desconhecidos no armazenamento próprio, ausência, limites e recusas de escrita. | Confirmar ausência de contaminação entre tabelas e reinicialização de sessão. |
| `generation_indices_follow_the_registry` 309, `untracked_and_untrackable_reads_carry_only_the_value` 332 | Índices da geração por registro e agrupamento de ausências. Leituras sem rastreamento não levam região. | Comparar duas chaves ausentes após inclusão de uma delas. |
| `readability_follows_enforce_setting_readable` 356, `what_cannot_be_answered_is_refused` 395 | Acesso conforme SDK e chave, método, segurança, excesso de dados, objetos e erro de banco. | Instrumentar ordem das recusas antes da consulta ao armazenamento. |
| `installed_settings_caller_is_bound_to_the_exact_uid_and_lazy_key_table` 428, `only_an_authorized_tracked_read_acquires_the_region` 457 | UID exato, tabela preguiçosa, região apenas para leitura rastreada autorizada e retenção pelo último dono. | Contar alocações em leituras repetidas e falhas intercaladas. |
| `config_reads_are_scoped_and_generation_is_optional` 493, `the_device_identity_lasts_as_long_as_the_data` 568 | Configuração por prefixo, UID, valores ausentes e geração opcional. Identidade hexadecimal vinculada aos dados e pacote. | Trocar a sessão mantendo a semente e depois substituir os dados para verificar invalidação. |

## Permissões, 12 casos

`permissions/tests.rs` → `permissions/mod.rs`, `register_image` 130, `install` 181, `requested` 280, `installed_for` 293, `runtime_requests` 309 e `check` 329. A distinção entre declaração, concessão e decisão especial é consumida pelas fachadas. Não substituir uma consulta pela outra.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `platform` 13, `field<'a>` 33, `the_counter_checks_get_the_reference_answers` 39 | Montagem da plataforma, campos e quatro respostas de referência. | Ampliar combinação de UID e chamador mantendo a mesma consulta. |
| `install_grants_follow_the_protection_level` 90, `identities_and_unanswerable_questions` 136, `failed_install_publishes_neither_definitions_nor_grants` 190 | Proteção na instalação, identidades especiais, casos sem resposta e rollback de definições e concessões. | Reinstalar após falha e testar preservação da versão anterior. |
| `only_an_allowed_runtime_request_becomes_a_grant` 227, `a_request_asks_once_per_group_and_the_second_refusal_is_final` 272 | Concessão permitida, forma inválida, agrupamento, recusas sucessivas, justificativa, mídia antiga e localização parcial. | Revogar entre solicitação e resposta e contar consultas por grupo. |
| `exact_alarms_follow_the_user_and_never_become_a_permission` 402, `all_files_change_only_when_the_process_can_reach_them` 450 | Alarmes exatos e acesso a todos os arquivos separados da concessão comum e do alcance efetivo. | Revalidar processo após mudança para acesso mais restrito. |
| `the_store_role_is_the_users_to_give` 494, `install_packages_changes_only_when_user_allows_this_source` 523, `battery_optimization_exemption_stays_separate_from_normal_permission` 565 | Papel de loja, permissão por origem de instalação e isenção de bateria independentes. | Alterar uma dimensão por vez e confrontar as demais também depois da revogação. |
| `a_package_sees_its_requests_as_they_stand_now` 596 | Ordem e flags atuais do que o pacote pediu. | Garantir que uma consulta anterior não seja reutilizada após troca de titular. |

## Pacotes GApps, 7 casos

`package/gapps/tests.rs` → `package/gapps/mod.rs`, `open` 138 e `components` 180 precedem as operações sobre conteúdo em `walk` 193, `inspect` 252, `copy` 266 e `inventory` 296. Preservar o ponto de observação de `unchanged` 342 mesmo quando duas entradas têm nomes iguais.

| Função e linha | Garantia exercitada ou papel do auxiliar | Limite ou controle complementar |
|---|---|---|
| `new` 15, `open` 24, `drop` 30, `component` 35, `package` 44, `apk` 53 | Arquivo temporário, abertura, limpeza e montagem de componente, pacote e APK sintético. | O marcador não demonstra assinatura, admissão ou execução. |
| `failure` 65, `failure_of` 74, `a_package_is_listed_and_opened_on_demand` 79 | Auxiliares aceitam falha na abertura ou inventário. Caso positivo cobre listagem, inspeção e cópia sob demanda, ausência, totais e saídas. | Fixar etapa de falha e contar leituras por componente. |
| `other_archives_are_refused_with_the_reason` 145, `unsafe_content_is_refused` 186 | Classificação de arquivos incompatíveis e recusa de travessia, caminhos absolutos, links e controles. | Observar zero escritas para destinos recusados. |
| `damage_is_noticed_in_every_layer` 203, `the_same_file_twice_must_be_the_same` 225 | Dano nas camadas e igualdade ou conflito de duplicatas internas e cruzadas. | Contar trabalho sem suprimir a validação da segunda ocorrência. |
| `a_file_that_changes_while_open_is_noticed` 243, `an_abusive_size_is_refused` 254 | Mudança enquanto aberto e limite de tamanho declarado. | Separar mudança no descritor de substituição do nome. Medir bytes antes da recusa no limite e logo acima. |

## Ordem de provas propostas

1. **Referências e recusa parcial.** Dublê de aplicativo com falha na enésima retenção e histórico por objeto. Começar por foco e toast, depois observação. Registrar retenções bem-sucedidas, envios, mortes e esquecimentos por geração. Exigir nenhum envio ao registro recusado, preservação dos anteriores e saldo zero após drenagem, sem soltar duas vezes. Repetir com morte antes e depois do retorno.
2. **Efeitos após leitura parcial.** Alimentar uma fila completa A e uma B fragmentada. Antes da conclusão de B exigir leitura de A, sem publicação intermediária. Em notificações preservar o sucesso tolerante dos cortes de 2176 e classificar separadamente os prefixos ainda exibíveis. Exigir zero efeito para identidade rejeitada e zero ação com objeto ausente. Usar coletor local de eventos sem cliente nativo.
3. **Autorização e aquisição tardia.** Contar aberturas do cofre, criação da região de geração, consultas e liberações. Começar com consulta recusada, leitura simples, leitura rastreada repetida, troca de titular e revogação. Comparar respostas e contagens por identidade. Não impor cache de autorização. Medir o custo de construir a região separadamente do custo de entregar cada referência.
4. **Artefatos e falhas.** Arquivos sintéticos privados com contador de leitura e destino em memória. Distinguir abertura, enumeração e cópia. Exigir erro na etapa contratada, ausência de publicação indevida e preservação dos controles de identidade. Testar alteração no arquivo aberto separadamente da troca de seu nome.

Cada piloto futuro requer seletor próprio, falha observável antes da mudança, passagem após a correção e repetição após refatorar. Se o controle já passar, conservar como caracterização e não alegar correção. Sem capacidade configurável nova ou mudança de Settings. Não há medição de tempo de execução nesta revisão.

## Rastreabilidade

RTK via `daily` para revisão e estado dos sete caminhos. Context Mode local com retomada, busca por fonte no escopo `aether-v1/d96463b6f8f59c6b/` e processamento das definições, asserções, linhas de produção e igualdade com a base em `ctx_execute`. Recortes originais usados para distinguir o comentário dos cortes da asserção efetiva em 2214. Nenhum índice novo, nenhum log de usuário publicado. Não se estima economia a partir do volume indexado.
