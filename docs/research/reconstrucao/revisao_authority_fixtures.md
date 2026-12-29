# AET-241 · Fixtures congeladas da autoridade Android

Revisão estática em 6a5059db. Foram examinadas as 9.960 linhas dos oito arquivos em src/subsystems/android/activity/authority, iguais à revisão de referência. As linhas abaixo identificam cada função pela declaração local. H indica auxiliar ou dublê, T um teste e M uma medição ignorada. São 129 auxiliares (incluindo funções locais), 130 testes e uma medição. Decisão comum de preservação integral. As lacunas propõem cenários em arquivos futuros. Nenhum caso, gerador, compilador ou produto foi executado ou alterado nesta unidade.

O percurso comum parte de uma sessão sintética e um dublê de App. authority.rs:1580,2128–2132 e 2369 separam dispatch, answer, answer_with_file e oneway. O caso pode saltar diretamente para uma rotina interna. event_source:1959 decide o trabalho seguinte, died:2096 reage ao fim e drained:1198 exige confirmação. O dublê não reproduz a disputa entre threads nem a entrega real do driver Binder. O saldo de handles nele é evidência local. O código dos casos indica a intenção das verificações, sem demonstrar resultado de execução.

O levantamento usou pesquisas por caminho na árvore aether-v1/d96463b6f8f59c6b/, processamento do texto completo no Context Mode, comparação com o objeto Git e conferência dos trechos críticos. As contagens são estáticas. Nenhuma repetição de método equivale por si só a custo medido em produção.

## neighbors/tests.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 28 | H | `watch` | Recusa watch repetido para o mesmo handle. A lista é o saldo simulado. |
| 34 | H | `forget` | Remove a posição observada. Uma segunda saída não é intercambiável com a primeira. |
| 40 | H | `send` | Retém o Parcel por destinatário e código, sem transporte. |
| 47 | H | `codes` | Drena envios. A próxima chamada mede outra fase e não deve reutilizar o resultado. |
| 71 | H | `authenticators` | Clona a lista de autenticadores do mundo sintético para entregar posse independente. |
| 74 | H | `uid` | Admite um único nome externo. Não modela concorrência de instalação. |
| 77 | H | `service` | Distingue classe aberta, privada, protegida e ausência via holds. |
| 90 | H | `provider` | Projeta ProviderInfo e recusa quando falta permissão. Não testa falha de leitura do catálogo. |
| 106 | H | `installed` | Reconstrói a captura e troca identidade mesmo no caso ausente. Evitar esse custo em novos dublês. |
| 116 | H | `changed_packages` | Consome alterações sob mutex só ao receber pastas. Vazia não implica falha de descoberta. |
| 123 | H | `sees` | Combina visibilidade global com nome exato. |
| 126 | H | `occupied` | Retorna contagens fixas, distingue pacote oculto sem acesso ao armazenamento. |
| 135 | H | `web_provider` | Reusa installed somente quando o provedor web está configurado. |
| 141 | H | `package` | Faz a volta UID para nome. Um único outro UID não testa colisão. |
| 144 | H | `reach` | Registra a tentativa inclusive quando responde NotFound. Necessário contar tentativas falhas. |
| 151 | H | `activity` | Assegura o pacote esperado, distingue classe privada e ausente. O parâmetro de permissão não é exercitado. |
| 164 | H | `ready` | Sem efeito. Não demonstra notificação de prontidão. |
| 165 | H | `admits` | Combina recusa, UID e ausência de permissão. A política real é externa. |
| 170 | H | `session` | Usa captured_start e dublê novo por cenário. Não compartilhar registros mutáveis entre sessões. |
| 180 | H | `intent` | Gera destino explícito. Resolução implícita está fora deste dublê. |
| 189 | H | `ask` | Emite pedido e exige status inicial. O segundo inteiro com default pode esconder truncamento. |
| 211 | H | `bind` | Codifica conexão e Intent para ask. Repetir com handle distinto muda posse. |
| 222 | H | `link` | Entrega o evento unidirecional, sem sincronismo do broker real. |
| 234 | H | `arrive` | Monta a apresentação de raiz e entra em link. |
| 241 | T | `a_receiver_of_the_package_scheme_hears_what_was_installed` | Confere alterações retidas antes de registrar, ação, esquema package e ordem após atendimentos sucessivos. |
| 316 | T | `an_app_learns_the_size_of_itself_alone` | Permite tamanho próprio por nome e UID. Recusa outro usuário e diferencia pacote oculto de segurança. |
| 374 | T | `another_app_is_asked_once_it_arrives_and_left_after_the_last_connection` | Vínculos simultâneos compartilham reach. Respostas erradas, unbind ausente e morte não deixam observações. |
| 419 | T | `an_app_that_ends_returns_while_somebody_is_connected` | Distingue período de espera, reinício, teto de tentativas e desistência. Há sono real e ajuste explícito de due. |
| 458 | H | `provider` | Configura serviço local com visibilidade variável. Distinguir do método de World na linha 90. |
| 474 | H | `request` | Descreve pedido de serviço remoto sem chamar a autorização local diretamente. |
| 484 | T | `a_session_without_a_window_serves_other_apps_and_ends_after_the_last` | Aguarda admissão, publica uma vez, atende dois vínculos e encerra após liberar o último e vencer a espera. |
| 544 | T | `a_service_behind_a_permission_or_not_exported_is_refused_here_too` | Serviço protegido ou privado não deve iniciar execução. Verificar também o saldo de watches em cenário novo. |
| 559 | H | `raw` | Conserva bytes integrais da resposta para casos de exceção. |
| 578 | H | `get` | Empacota consulta de autoridade com contexto. Repetições variam existência e referência. |
| 597 | H | `notice` | Remove o último aviso e lê indicador de vida. Conferir fila completa em novo controle de ordem. |
| 606 | H | `answer_provider` | Simula publicação com e sem provedor pelo mesmo vínculo. |
| 617 | T | `a_provider_of_another_app_is_announced_when_it_opens_and_given_back` | Examina recusa, aquisição dupla, devolução, morte, atraso e perda de raiz. Não inferir ausência de contadores saturados. |
| 712 | H | `offers` | Prepara publicidade e configuração dos provedores locais. |
| 732 | H | `asks_provider` | Solicita por usuário e handle de conexão via link. |
| 740 | T | `another_app_waits_for_the_process_that_declares_the_provider` | Aguarda processo declarante uma vez, rejeita chamadas indevidas e confere ausência de leases ao fim. |
| 806 | T | `a_provider_here_opens_to_whom_the_manifest_or_a_grant_lets_in` | Separa acesso de manifesto e concessão por URI, modos, prefixo por segmento e revogação entre titulares. |
| 886 | T | `a_provider_learns_whose_call_it_is_and_what_the_caller_may_do` | Distingue identidade de origem, permissão e pacote forjado. Não prova cadeia de atribuição arbitrariamente longa. |
| 891 | H | `source` | Auxiliar local da linha 886 constrói a cadeia e ajusta tamanho da representação. |
| 942 | T | `idle_background_neighbor_exits_immediately_under_memory_pressure` | Em pressão, sessão inativa sai sem espera. Lease ativo preserva a sessão e o controle normal conserva a espera. |

## neighbors/tests/accounts.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 31 | H | `drop` | Limpa a pasta no descarte. A limpeza não é uma asserção de ausência de falha. |
| 36 | H | `scratch` | Cria nome temporário sintético por caso, evitando cruzamento de contas. |
| 45 | H | `world` | Configura visibilidade e autenticador do mundo de teste. |
| 62 | H | `open` | Abre sessão e fachada no diretório da prova com serviço registrado. |
| 78 | H | `call` | Escreve a interface, objeto de resposta e campos conforme a operação antes de answer. |
| 110 | H | `options` | Converte opções em PrivateExtras sem substituir o parser real de entrada. |
| 114 | H | `text` | Empacota uma entrada textual tipada. |
| 118 | H | `get_token` | Reusa call para pedido de token e opções. |
| 125 | H | `publish` | Publica o vínculo do autenticador e avança pendências. |
| 138 | H | `answer` | Simula callback unidirecional com resultado ou erro. |
| 159 | H | `heard` | Consome envios, filtra respostas e ordena entradas. A ordenação não prova ordem de emissão. |
| 188 | H | `pair` | Produz o par usado nas respostas. |
| 193 | T | `the_authenticator_of_this_app_answers_and_is_left` | Valida pedido local, UID inserido, retorno único e desligamento. Ignora nova resposta já encerrada. |
| 246 | T | `a_call_that_android_refuses_never_reaches_the_authenticator` | Recusa pacote alheio, remoção e busca indevidas sem atingir autenticador. Distingue falha encaminhada. |
| 271 | T | `a_screen_must_belong_to_the_authenticator_and_the_session_ends_with_it` | Recusa tela de terceiro e libera sessão ao terminar ou morrer o solicitante. |
| 323 | H | `put_account` | Materializa conta sintética na raiz isolada. |
| 331 | H | `screen_of` | Extrai intenção e objeto da resposta, exige uma única referência e confere offsets. |
| 368 | H | `start` | Encaminha Intent com objetos como pedido de início, valida o status síncrono. |
| 393 | T | `the_user_allows_one_token_of_one_account_to_one_app` | Varia consentimento, troca de conta e recusa. O aceite está restrito a conta, tipo de token e aplicativo. |
| 482 | T | `a_consent_belongs_to_the_request_that_waits` | Compara solicitações concorrentes e telas trocadas, morte de solicitante e limite. Releituras confirmam titularidade. |
| 530 | T | `the_session_of_the_authenticator_does_not_trust_the_one_that_asks` | Forja pedido do outro lado inclusive com opção previamente autorizada e distingue encaminhar de recusar. |
| 570 | H | `put_three` | Preenche o catálogo com visibilidades distintas. Evitar compartilhamento entre casos que removem conta. |
| 579 | H | `windowed` | Arma o encerramento e cria o par para a tela. Não descartar o dreno antes da resposta. |
| 598 | H | `shown` | Lê uma exibição com prazo. Não cobre fragmentação real entre leituras do host. |
| 607 | H | `chosen` | Exige resultado único, nome e tipo ou erro. Confere conteúdo depois da entrega. |
| 635 | H | `chooser` | Cria seletor de conta, podendo incluir filtros. |
| 642 | T | `the_user_chooses_an_account_that_the_app_may_get` | Compara seleção, desistência e desaparecimento da conta. Confere quem passa a enxergá-la. |
| 687 | T | `an_app_only_narrows_the_list_of_accounts` | Filtros de tipo e nome só restringem visibilidade. Dados estranhos não devem revelar ocultas. |
| 757 | T | `a_search_that_finds_two_accounts_asks_in_the_app_that_searched` | Busca com duas candidatas abre escolha no solicitante, mantém uma observação e ignora retorno tardio. |
| 813 | H | `carried` | Retira um único Parcel do código desejado. Outros códigos podem ser descartados pelo filtro. |
| 822 | H | `received` | Simula a tradução de handle ao receber o objeto. |
| 833 | T | `the_authenticator_of_another_app_is_asked_in_the_session_of_that_app` | Duas sessões distinguem autenticador e solicitante, ignoram estranho e desfazem observação na falha. |
| 859 | T | `a_session_that_opens_keeps_the_request_and_its_end_is_told` | Pedido chega antes da admissão, só prossegue quando autorizado e informa o fim. Repetição usa outra sessão. |
| 898 | H | `stays` | Constrói o aviso de permanência, não exerce transporte. |
| 908 | T | `the_end_of_the_other_session_is_told_apart_from_its_fall` | Distingue término anunciado de queda. Compara bytes do pedido repetido quando há reenvio. |
| 961 | T | `a_session_that_ends_says_so_and_takes_no_account` | Confere anúncio de permanência e saída uma vez e recusa de conta após saída. |
| 1000 | H | `needs_screen` | Monta resposta de tela com extra e ajusta posições de objetos. Verificar deslocamento truncado separadamente. |
| 1041 | T | `a_screen_reaches_another_app_with_its_response_and_the_result_follows` | Tela entre aplicativos preserva resposta e offsets. A oferta fica vinculada ao UID e à tela e expira. |
| 1119 | T | `a_screen_that_the_app_opens_itself_carries_a_session_that_is_over` | Tela iniciada pelo próprio aplicativo carrega resposta encerrada. Nós vizinhos não herdam autorização. |
| 1170 | T | `a_search_asks_about_one_account_after_the_other_and_a_change_is_told` | Sob keystore percorre candidatas em série, testa renomeação recusada e notícia única no êxito. |
| 1251 | H | `unanswered` | Inspeciona ausência do código de resposta sem drenar o histórico completo. |
| 1257 | H | `adds` | Conduz as duas etapas de adicionar conta, valida espera antes de encaminhar. |
| 1294 | H | `told` | Serializa o aviso de término para o pedido identificado. |
| 1301 | H | `result_of` | Cria resposta explícita de nome e tipo. |
| 1308 | H | `put_new` | Acrescenta uma entrada após o snapshot inicial. Essa segunda leitura é necessária. |
| 1319 | T | `an_authenticator_without_a_screen_adds_for_nobody` | Cobre ausência de tela, falha, cancelamento e repetição de aviso sem manter o vizinho. |
| 1358 | T | `only_the_result_of_the_screen_tells_the_new_account` | Varia resultado explícito, inferência, falta de conta nova, tipo incorreto e ocultação. Não simula erro ao ler a lista inicial. |
| 1443 | T | `the_app_that_is_its_own_authenticator_opens_its_own_screen` | Autenticador local não aciona vizinho, aguarda a tela e associa o resultado ao chamador correto. |
| 1535 | H | `caller_node` | Exige um nó de atividade desta sessão ao extrair o destinatário. |

## neighbors/tests/screens.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 9 | H | `asker` | Cria solicitante com visibilidade sobre o outro aplicativo. |
| 16 | H | `holder` | Cria titular com plano da calculadora e configuração de recepção. |
| 28 | H | `exported` | Produz destino explícito exportado. |
| 36 | H | `carried` | Drena um único pedido pelo código. Comparar saldo completo em novas provas. |
| 45 | H | `request` | Codifica primeira solicitação com o identificador da volta. |
| 55 | H | `request_again` | Varia o indicador de encontro anterior. A diferença de campo é parte do teste. |
| 65 | H | `items` | Drena e decodifica transações lançadas. |
| 73 | H | `told` | Seleciona retornos e decodifica Intent. A filtragem não prova ausência de outras mensagens. |
| 86 | H | `answer` | Prepara resposta com turno e resultado. |
| 98 | H | `results` | Extrai resultados do agendamento e distingue presença de dados. |
| 110 | T | `the_app_that_asks_hears_the_result_of_its_own_request` | Recusa identidade ou turno incorreto, entrega uma vez e libera vizinho e watches. |
| 150 | T | `a_screen_that_android_refuses_opens_nothing` | Distingue classe privada de classe ausente ou oculta e exige ausência de efeitos. |
| 165 | T | `a_lost_screen_and_one_in_a_new_task_are_cancelled` | Morte ou NEW_TASK resultam em cancelamento sem segunda resposta. |
| 194 | T | `the_app_that_has_the_screen_opens_it_and_tells_the_result` | Confere lançamento, relação de chamador, resposta, pausa, destruição e retorno a Attached. |
| 274 | T | `a_screen_for_nobody_else_is_refused_by_the_app_that_has_it` | Testa a segunda fronteira do titular para tela privada, ausente e requisição inválida. |
| 327 | T | `a_second_screen_waits_for_the_first_and_the_rest_are_limited` | Controla teto de espera e bloqueio antes do primeiro desenho. Confere descarte após morte. |
| 360 | T | `a_private_screen_opens_for_the_app_that_the_authenticator_offered_it_to` | Oferta do autenticador admite tela privada só no caso atribuído. |
| 380 | T | `an_app_that_was_opened_before_is_named_in_a_new_session` | Histórico de abertura é transportado entre sessões. Palavra fora do domínio é recusada. |
| 422 | H | `resting` | Constrói sessão dormente com contador de despertar. Distingue componentes do mesmo processo. |
| 453 | T | `the_process_of_the_screen_starts_with_the_first_thing_that_needs_it` | Negação antes da demanda, um único despertar e emissão na ordem de espera depois de rested. |
| 486 | T | `a_process_that_holds_the_rest_of_the_app_does_not_wait` | Processo com outro trabalho não pode permanecer dormente. |
| 494 | T | `a_session_ends_without_the_process_that_nobody_needed` | Término sem uso não desperta o processo nem emite transação. |

## neighbors/tests/web.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 11 | H | `call` | Despacha pelo adaptador web_call com identidade de teste. A chamada não passa pelo loop inteiro. |
| 32 | T | `a_device_without_a_webview_says_so` | Confere ausência do provedor, recusa de anexo, presença no outro cenário e recurso alheio ausente. |
| 79 | T | `only_the_app_speaks_to_its_pages_and_the_end_is_told` | Rejeita anexo duplicado, rejeita impostores e confirma aviso e retirada uma vez ao fechar. Aceita ambos os valores de internet e qualquer erro de leitura não bloqueante. |

## tests.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 38 | H | `change_activity` | Registra transferência mesmo em falha, distingue permissão e janela ocupada. Verifica o par inicial salvo encadeamento. |
| 60 | H | `change_language` | Captura locale e sequências global e da atividade. A cópia congela o estado observado. |
| 73 | H | `change_size` | Captura dimensões e sequência. O argumento half não é verificado. |
| 85 | H | `watch` | Registra o pedido de watch. Aqui não há rejeição intrínseca de duplicidade. |
| 90 | H | `forget` | Anota handle e motivo sem remover a entrada de watched. Interpretar como histórico. |
| 95 | H | `send` | Injeta BrokenPipe por código antes de registrar, ou guarda o Parcel para conferência. |
| 114 | H | `field` | Busca prefixo em campos da captura. Escaneia a linha novamente a cada chave. |
| 119 | H | `hex` | Decodifica pares hexadecimais da fixture confiável. Não valida entrada de usuário. |
| 126 | H | `objects` | Converte a lista de offsets da captura na ordem registrada. |
| 133 | H | `conversation` | Lê as duas direções e seus objetos. As várias buscas de campo são custo de montagem da prova. |
| 159 | H | `received` | Fixa a identidade ordinária na tradução de recebimento. |
| 163 | H | `received_for` | Converte objetos para a identidade indicada e verifica o formato encontrado. Chamadores variam o handle. |
| 192 | H | `node` | Constrói o identificador de nó a partir da representação do teste. |
| 201 | H | `captured_start` | Carrega conversation e monta a partida padrão. Necessário estado mutável novo por caso. |
| 205 | H | `start` | Acrescenta mapa de fontes por memória compartilhada sobre o plano base. |
| 219 | H | `start_without_font_map` | Decodifica bind, agendamento, perfil e provedores capturados. A variante sem mapa permite isolar o contrato visual. |
| 274 | T | `a_reserved_display_needs_no_worker_until_the_activity_offer` | Reserva sem iniciar worker, rejeita duplicação e invalidade, testa revogação e desconexão. |
| 324 | T | `display_loss_before_attach_cancels_the_activity_wait` | Perda antes de attach altera a espera e não pode confirmar drenagem. |
| 352 | T | `only_window_publication_consumes_the_compositor_registration` | Somente a publicação consome o registro de composição. Controla timeout e canal fechado. |
| 395 | T | `visual_start_uses_the_workers_preinstalled_fonts_without_a_reference_fd` | Confere pré-condições visuais, ausência de referência de fonte na mensagem e recusa de entradas incompletas. |
| 464 | T | `the_captured_conversation_is_reproduced` | Reproduz trocas capturadas com agendamentos, avisos e região de fontes. O laço de eventos é simulado. |
| 614 | H | `shift` | Soma oito a cada offset ao incorporar a representação em outro envelope. Conferir os objetos além dos bytes. |
| 619 | T | `permission_lookup_distinguishes_the_binder_caller_from_the_target` | Compara permissão do chamador com a do alvo e verifica ausência de envio não autorizado. |
| 689 | T | `calls_from_elsewhere_or_out_of_order_are_refused` | Rejeita origem e ordem indevidas, distingue transação desconhecida e controla o total de envios. |
| 746 | T | `an_unavailable_legacy_serial_is_refused_before_watching_the_app` | Serial legado indisponível deve falhar antes do watch. Asserções delegadas à linha 770. |
| 754 | T | `the_ordinary_service_cache_is_bound_to_one_user_app` | Varia campos de identidade do cache de serviço e delega a confirmação negativa. |
| 770 | H | `refused_before_watch` | Confere exceção, ausência de watch e ausência de envio para cada montagem rejeitada. |
| 797 | H | `captured_settings` | Sob keystore fornece plano de configurações com a mesma origem de captura. |
| 802 | T | `bind_and_launch_use_the_same_fullscreen_display` | Verifica mesma geometria para bind e lançamento, incluindo informação da janela. |
| 823 | T | `launcher_matches_the_complete_captured_activity_info` | Compara ActivityInfo completa, recusa desvio e confere afinidade de tarefa. |
| 846 | T | `visual_intent_applies_the_document_mode_before_delivery` | Compara Intent completo e modos de documento válidos e inválidos antes da entrega. |
| 879 | T | `launch_identity_cannot_redirect_the_bound_application` | Casos de redirecionamento da identidade delegam a recusa à linha 770. |
| 902 | T | `a_hidden_shell_is_not_disclosed_in_the_initial_launch` | Preserva identidade pública de lançamento e recusa divulgação de shell oculto. |
| 928 | T | `compatibility_uses_device_density_independently_of_the_logical_display` | Varia configuração de densidade e entradas inválidas, distingue densidade física e lógica. |
| 956 | T | `premature_death_failed_bind_and_eof_never_confirm_destruction` | Morte prematura, falha de bind e EOF não confirmam destruição. Confere o motivo do forget. |
| 1000 | T | `cancellation_out_of_order_finish_and_expiry_do_not_drain_an_activity` | Cancelamento, sequência inválida e prazo expirado impedem dreno mesmo após pedido. |
| 1042 | H | `captured_drain` | Sob keystore reproduz a sequência necessária à confirmação em outro teste. |
| 1067 | T | `settings_generation_is_scoped_to_the_attached_activity_process` | Geração de Settings e protocolo de aquisição estão vinculados ao processo anexado. Verifica resposta de erro. |
| 1164 | T | `a_hosted_endpoint_is_bound_to_one_visual_app_before_registration` | Confere principal visual antes de registro e EOF no outro lado do canal recusado. |
| 1191 | T | `an_incomplete_visual_endpoint_never_notifies_the_supervisor` | Endpoint incompleto não anuncia prontidão. Testa timeout, fechamento e ausência de confirmação indevida. |
| 1249 | T | `display_offer_is_bound_to_the_reserved_screen_and_its_process` | Oferta de tela exige reserva e processo corretos. Confere reutilização e revogação. |
| 1347 | T | `user_unlock_query_requires_the_admitted_process_and_a_live_ce_grant` | Varia UID, usuário, dados extras e validade da concessão de armazenamento CE antes da resposta. |
| 1437 | T | `sibling_provider_waits_for_publication_and_forgets_dead_handles` | Provedor em processo irmão aguarda publicação, diferencia aquisição e morte e recusa handles inválidos. |
| 1552 | T | `private_publication_precedes_finish_attach_and_grants_no_remote_handle` | Publicação privada antes de finish attach não divulga um handle remoto. Verifica chamadas fora de fase. |
| 1704 | T | `removed_primary_storage_is_not_a_path_grant` | Armazenamento removido e consulta de volume não concedem caminho. Varia usuário, formato e criação de pasta. |
| 1912 | T | `only_the_live_visual_session_can_confirm_pause_and_destruction` | Só sessão visual válida confirma pausa e destruição. Revogação impede declarar sucesso. |
| 1988 | T | `activity_transfer_cannot_outlive_the_old_token_or_skip_finish` | Troca não pode sobreviver ao token antigo nem substituir a confirmação final. |
| 2031 | T | `private_extras_leave_the_authority_on_launch` | A primeira entrega transporta os extras privados na transação de lançamento. |
| 2055 | H | `calculator_plan` | Monta o plano sintético da calculadora com aplicação e lançamento coerentes. |
| 2078 | T | `private_extras_visit_only_the_same_app_after_draw` | Autoriza extras do mesmo app após desenho e recusa alteração de escopo ou objetos incompatíveis. |
| 2184 | T | `a_start_with_a_transition_opens_its_screen` | Varia presença de transição e consistência dos objetos para abrir a tela. |
| 2241 | T | `a_launch_carries_the_objects_of_its_extras_and_lets_them_go` | Confere observação e soltura dos objetos de extras. Rejeita objetos sem contrato. |
| 2370 | T | `a_start_without_an_activity_opens_in_a_task_and_has_no_result` | Pedido sem atividade de origem entra em tarefa própria e não produz resultado indevido. |
| 2426 | T | `a_start_without_user_action_pauses_without_the_leave_hint` | Compara pausa com e sem sinal de saída do usuário. |
| 2447 | T | `calculator_visits_restore_main_and_reject_late_callbacks_after_splash` | Percorre splash e principal, restaura token vivo e rejeita callbacks tardios na troca. |
| 2585 | T | `calculator_resolves_a_second_private_launch_without_retiring_the_caller` | Usa captura de segundo lançamento e assegura que o chamador continue vivo. |
| 2680 | T | `calculator_handoff_uses_original_requests_and_separate_tokens` | Reproduz pedidos da captura com tokens separados e respostas de controlador até o dreno. |
| 2714 | H | `rejected` | Auxiliar local da linha 2680 verifica o indicador da resposta recusada. |
| 2859 | T | `one_way_notifications_require_the_private_sender_not_a_synchronous_pid` | Notificação unidirecional exige emissor privado. PID de chamada síncrona não é equivalente. |
| 2891 | T | `additional_launch_requires_session_identity_before_lifecycle_policy` | Identidade é verificada antes da política de ciclo. Distingue falha de segurança, formato e estado. |
| 2940 | H | `control` | Codifica operações de controlador e distingue resposta síncrona de envio unidirecional. |
| 2978 | T | `a_visit_waits_for_stop_and_resumes_the_live_instance_without_relaunching_it` | Compara sequências de stop, desenho e retorno. Só a instância viva é retomada sem lançamento extra. |
| 3080 | T | `the_settings_answer_when_the_user_is_back_with_what_was_allowed` | Confere estado efetivo de acesso ao retornar das configurações. O segundo envio cobre nova decisão. |
| 3164 | T | `web_view_requires_the_active_token_and_never_pushes_a_private_activity` | Exige token ativo e destino de WebView autorizado sem empilhar atividade privada. |
| 3230 | T | `language_selection_is_bound_to_the_resumed_token_and_advertised_list` | Sob keystore associa escolha de idioma à lista oferecida e ao token retomado. |
| 3280 | T | `a_new_language_relaunches_the_activity_or_reaches_the_one_that_handles_it` | Varia capacidade de tratar locale e confere relançamento ou notificação, sequência e direção. |
| 3352 | T | `a_new_window_size_relaunches_only_past_a_size_the_resources_tell_apart` | Compara tamanhos em faixas do recurso, tratamento local e relançamento entre limites. |
| 3451 | T | `a_stopped_caller_reaches_the_new_language_when_it_returns` | Aplica locale pendente no retorno do chamador parado, sem repetir aplicação já consumida. |
| 3473 | T | `a_requested_result_reaches_the_caller_before_it_resumes` | Garante resultado antes de retomar o chamador, incluindo bytes e offsets. |
| 3555 | T | `an_undrawn_caller_is_covered_only_after_it_is_on_screen` | A cobertura espera a apresentação de quem ainda não desenhou. Mede registro da transferência. |
| 3619 | T | `an_activity_that_finishes_with_a_window_is_covered` | Mesmo terminando, atividade com janela requer cobertura antes de ceder. |
| 3649 | T | `equal_pending_intents_share_a_sender_that_cancel_retires` | Igualdade, consulta sem criação e cancelamento do sender são observados em sucessão. |
| 3764 | T | `a_permission_request_answers_the_current_state_and_grants_nothing` | Responde o estado corrente de permissão sem concedê-la, inclusive no caminho sem entrega. |
| 3858 | T | `an_activity_finishes_from_any_place_of_the_task` | Varia posição da atividade na tarefa e confere destruições sem envio duplicado. |
| 3953 | T | `a_task_is_removed_from_its_root_or_with_any_activity` | Distingue encerramento de membro, raiz e tarefa, incluindo token desconhecido. |
| 4001 | T | `back_asks_only_a_covering_activity_to_finish` | Voltar só pede fim da atividade de cobertura e preserva o vínculo com a tarefa. |
| 4073 | T | `a_chosen_document_reaches_only_the_activity_that_asked` | Sob keystore simula abrir, criar, cancelar e obter conteúdo. Confere sigilo do caminho e sufixo de resultado. |
| 4156 | H | `manage` | Empacota chamada de gerenciamento com identidade constante e fornece bytes da resposta. |
| 4180 | H | `result` | Lê status e usa zero quando falta o segundo inteiro. Novo teste de ABI deve exigir o campo quando obrigatório. |
| 4187 | T | `a_service_of_the_app_starts_binds_and_stops_like_active_services` | Alterna start, bind, publicação, primeiro plano, unbind e stop. Recusa vínculo estrangeiro. |
| 4333 | T | `a_registered_receiver_gets_only_what_its_filter_accepts` | Filtro de registro, bateria, permissão e retirada afetam envio e forget. |
| 4438 | T | `the_device_configuration_follows_the_global_one` | Compara resposta de configuração do dispositivo com a global e exige fim da leitura. |
| 4468 | H | `given` | Drena o envio e extrai receptor, dados e resultado anterior para a próxima etapa. |
| 4490 | T | `an_ordered_broadcast_carries_its_result_from_receiver_to_receiver` | Propaga resultado entre receptores ordenados, varia aborto e NO_ABORT e verifica fim da espera. |
| 4614 | T | `a_pending_intent_describes_its_creator_until_it_is_canceled` | Consulta o criador antes e depois de cancelar. Repetir a consulta é o controle de revogação. |
| 4650 | T | `a_pending_intent_reaches_the_receiver_or_service_it_names` | Distingue receiver e service, consumo único e envio não suportado sem efeito. |
| 4716 | T | `the_type_of_a_uri_without_a_provider_is_answered_as_unknown` | Retorna MIME desconhecido via callback para origem autorizada, em silêncio para origem inválida. |
| 4751 | T | `what_a_finishing_activity_opens_takes_its_place` | Confere substituição de atividade que termina, orientação, transferência de resultado e sequência. |
| 4843 | T | `an_activity_that_never_draws_gives_its_place_at_once` | Verifica liberação imediata quando não ocorre desenho e preservação da transição correta. |
| 4908 | T | `the_only_activity_may_leave_without_a_window` | Última atividade pode sair sem janela. Verifica o estado final e a solicitação de destruição. |
| 4945 | H | `without_token` | Mascara token variável em palavras do agendamento e torna a decodificar. O mascaramento não prova identidade. |
| 4958 | T | `a_launch_reuses_the_activities_of_the_task_as_the_reference_does` | Varia flags de reuso e compara sequência de agendamento normalizada. Default em erro de decode limita o oráculo. |
| 5065 | T | `only_a_cleared_task_gets_another_root` | Somente a combinação correta de limpeza de tarefa substitui a raiz. |
| 5089 | T | `a_chooser_may_carry_only_a_live_pending_intent_of_the_app` | Chooser aceita apenas sender vivo do app com chave e destino adequados. |
| 5170 | T | `a_pending_intent_opens_an_activity_of_the_app` | Compara abertura de PendingIntent próprio com alvo inválido, flags de reuso e entrega ao topo. |
| 5229 | T | `an_app_reads_and_changes_only_its_own_language` | Consulta e alteração de idioma ficam no próprio app. Varia usuário, configuração e formato. |
| 5381 | T | `a_permission_prompt_answers_the_activity_that_asked_and_the_live_session` | Sob keystore varia respostas do prompt e término da sessão. Confere resultado e estado de notificações. |
| 5557 | T | `a_service_in_another_process_starts_it_waits_and_returns_after_its_death` | Contador de processos, bind, attach, morte e retorno distinguem início único de reinício válido. |
| 5696 | T | `permission_info_and_exit_reasons_follow_android_15_contracts` | Distingue resposta de permissão, histórico de saídas e recusa de outro usuário. |
| 5786 | T | `a_scheduled_job_runs_with_the_app_open_and_ends_as_the_app_says` | Valida schedule e controles de processo antes de rodar, callbacks, estado e ausência de prazo após o fim. |

## shared_files/tests.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 14 | H | `watch` | Dublê sem saldo de watch. Não prova retenção de objeto remoto. |
| 17 | H | `forget` | Dublê sem saldo de forget. Não prova liberação de descriptor. |
| 20 | H | `send` | Dublê de envio sem transporte. O controle relevante usa ask. |
| 23 | H | `ask` | Registra pedido e executa a resposta injetada. Permite verificar a sequência de autorização. |
| 35 | H | `scratch` | Cria pasta isolada por entropia do host. A limpeza é explícita e depende da conclusão do caso. |
| 45 | H | `question` | Monta pergunta de leitura por URI com campos de origem. |
| 55 | H | `verdict` | Examina o pedido esperado e o código de resposta. Distingue pedido estranho de recusa de acesso. |
| 75 | H | `descriptor` | Produz a resposta de abertura com descriptor para o consumidor local. |
| 85 | H | `owner` | Configura autoridade a partir de captured_start e dublê de provedor. |
| 99 | T | `the_provider_of_the_app_opens_what_it_shares_after_asking_about_that_uri` | Distingue usuário e URI, valida uma pergunta antes de abrir, dados, cópia somente leitura e limpeza. |
| 157 | T | `nothing_else_is_shared` | Entradas recusadas não consultam o app. Falha posterior ou arquivo acima da cota não deixam cópia válida. |
| 192 | T | `a_shared_name_stays_inside_the_folder_and_visible` | Verifica nome visível, confinamento, truncamento UTF-8 e preservação da extensão. |
| 211 | T | `add_apk_stages_valid_zip_as_package_apk_and_rejects_non_zip` | Exclui entrada sem magic e estagia oito bytes de cabeçalho com nome fixo. Essa amostra não valida ZIP ou APK completo. |

## documents/tests.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 12 | H | `new` | Cria pasta privada e canoniza a raiz. |
| 20 | H | `file` | Materializa o conteúdo de teste na pasta. Variações posteriores exercitam nova identidade do arquivo. |
| 28 | H | `drop` | Remove a árvore no descarte sem confirmar o resultado do sistema. |
| 35 | H | `documents` | Compartilha o armazenamento de grants sob mutex para reconstruir sessão. |
| 45 | H | `call` | Fixa principal e prepara o envelope de chamada. |
| 57 | H | `provider` | Escreve interface do provedor e URI para consulta ou abertura. |
| 64 | H | `ask` | Entrega o Parcel e lê status antes do conteúdo. |
| 71 | T | `only_the_chosen_file_opens_and_only_with_the_granted_access` | Distingue URIs opacas, permissões e modos de acesso, recusa pasta e troca por symlink e verifica descriptor recebido. |
| 132 | T | `a_query_describes_the_file_in_an_inline_window` | Decodifica a janela inline, offsets, texto UTF-8, tamanho e coluna de caminho nula. Verifica fechamento. |
| 178 | T | `a_persisted_grant_survives_the_session_and_can_be_released` | Compara persistível com temporário, reconstrução, listagem, caller indevido, retirada e armazenamento corrompido. |

## media/tests.rs

| Linha | Papel | Método | Leitura e limite do controle |
| --- | --- | --- | --- |
| 14 | H | `new` | Abre diretório temporário de teste e conserva o descriptor base. |
| 23 | H | `with` | Cria árvore de arquivos por coleção. A montagem fica fora da parte cronometrada. |
| 33 | H | `media` | Duplica descriptor da raiz e define acesso por instância. |
| 42 | H | `drop` | Remove pasta após o cenário. Não mede saldo real de descriptors. |
| 47 | H | `names` | Projeta nomes via target e select, exigindo valor de texto. |
| 60 | H | `id` | Percorre itens em busca de nome. Repetições após rename confirmam a estabilidade do identificador. |
| 66 | H | `chosen` | Prepara seleção e argumentos tipados. |
| 76 | H | `code` | Extrai código de exceção. Não demonstra texto ou conteúdo integral da resposta. |
| 96 | T | `each_collection_holds_its_own_type` | Distingue coleções de imagem, vídeo, áudio, download e arquivos, exclui internos e ocultos. |
| 118 | T | `a_row_has_the_values_of_the_reference` | Compara colunas da linha com valores esperados, testa COUNT e projeção indevida. |
| 186 | T | `without_the_access_only_the_allowed_types_exist` | Restringe seleção, abertura, escrita e exclusão por tipo autorizado mesmo com predicado OR. |
| 212 | T | `a_file_is_opened_changed_and_deleted_through_its_row` | Confere abertura, escrita, renomeação, filtro antigo, atualização, exclusão e preservação do vizinho. |
| 262 | T | `a_link_is_never_followed` | Links para arquivo ou pasta não devem participar do inventário. |
| 275 | T | `urls_outside_the_contract_are_refused` | Rejeita formas de URI de fora do contrato sem forçar lookup válido. |
| 292 | H | `call` | Constrói chamada do cursor com nó e operação. |
| 304 | H | `text` | Lê campo de texto do protocolo. |
| 309 | H | `window` | Extrai início, quantidade e ID de controle do começo da faixa, localizado pelos slots finais do buffer. |
| 322 | T | `a_long_answer_arrives_in_windows` | Percorre 900 linhas em janelas, testa tamanho máximo da resposta, progresso e fechamento. Contagem e ID de início de cada faixa não provam todos os IDs intermediários. |
| 379 | M | `a_large_folder_is_queried_quickly` | Medição ignorada por padrão. Cinco iterações com 10 mil entradas, uma caminhada e uma consulta que volta a caminhar. Sem limiar temporal de aceite. |

## Caminhos indiretos e repetição

* Em tests.rs:114–219, conversation reconstrói o vetor de linhas da captura e procura cada resposta desde o começo. A procura por campos ainda percorre uma linha a cada chave. A contagem textual deste arquivo dá 16 ocorrências de conversation( além da declaração e 64 de captured_start( além da declaração. A segunda chama a primeira, logo não somar esses números como execuções independentes. Em novos pilotos, indexar por ID somente ao compartilhar a mesma captura imutável e preservar a primeira resposta da ordem original. Nunca compartilhar estado do owner, descritores, contadores, permissões ou relógio entre casos. As capturas do contador e da calculadora não são oráculos de atualização do Android atual.
* Para o visual, authority.rs:449–649 prepara reserva, valida o processo e publica janelas. handoff.rs:253,415,473,919–981,1364–1455,1614 e 1961–2005 decide destino, propriedade dos extras, reuso, pausa e cobertura. Assim control, received_for e os 17 pontos textuais de read_schedule não são chamadas intercambiáveis. A aplicação de um evento muda a validade do token. A comparação após mascarar identificadores exige prova paralela da identidade.
* Para vizinhos, neighbors.rs:285–398 e 550–810 cobre conexão, tentativa, perda e fim. providers.rs:151–277,370–525 e 544–621 separa aquisição, publicação, titularidade, devolução, concessão e revogação. screens.rs:86–226,286–371 e 446–533 distingue pedido, oferta, exibição e encerramento. Os Recorder das duas suítes diferem. O principal grava históricos separados de watch e forget. O de vizinhos mantém uma lista ativa e recusa duplicata. Descartar registros em codes, heard, items ou carried muda a janela de observação. Conferir uma lista vazia após drenar tem valor apenas para eventos subsequentes.
* Para contas, accounts.rs:497–594 e 690–913 admite, arma, executa e retorna. account_outcome:985, end_account:1088, release_asker:1110 e account_asker_died:1164 dependem da identidade corrente. neighbors.rs:416–537 encaminha a outra sessão. As consultas repetidas após consentimento, remoção e retorno da tela defendem contra dados obsoletos. Em pages.rs:40–220 separar anúncio do recurso, anexo, mensagem, atendimento e queda. A ausência de WebView não deve iniciar o serviço.
* O bloco de serviços em tests.rs:4187 e 5557 cobre services.rs:470–805,882–948 e 1082–1201. O segundo pedido após a morte é uma tentativa legítima. As esperas de tests.rs:5680 e neighbors/tests.rs:432 dependem de prazo real. Em novos controles usar vencimento observável e barreira, sem substituir evento por sono fixo. Para broadcasts.rs:415,466,525–682 o resultado da etapa anterior é insumo da próxima. Para jobs.rs:468,549,594,648 e 741–769 as oito chamadas estáticas a attend_jobs no caso de 5786 ocorrem em fases distintas, incluindo publicação, retry, cancelamento e fim.
* Para arquivos, shared_files.rs:55–128 e 181–253 prepara permissão, cópia e abertura. documents.rs:74–208,339–444 e 454–640 decide persistência, retorno e entrega à atividade. provider.rs:84–143 define o modo e a representação da abertura. O caminho em tests.rs:4073 cria um arquivo e o reabre em cenários subsequentes dentro do mesmo teste. Isolar cada variação nova exigirá preparar explicitamente a existência prévia. A prova atual compara apenas o sufixo de até 200 bytes do resultado. Para mídia, media.rs:109–189,309–376,574–746 e 762–848 separa enumeração, projeção, autorização, alteração e resposta. O auxiliar id volta a enumerar a coleção por janela e também após rename. Para conferir páginas estáveis, obter um oráculo independente e imutável. Para mutação, manter a nova consulta.

## Controles novos propostos

Os planos abaixo complementam os pilotos já existentes em tests/reconstrucao. Não são casos implementados ou validados. As lacunas referem-se ao recorte congelado e não afirmam ausência em todo o repositório.

| Prioridade | Limite do oráculo | Prova adicional observável |
| --- | --- | --- |
| Alta | result:4180 e ask:189 usam default para o segundo inteiro. O leitor de agendamentos em tests.rs:5004 pode normalizar falha para lista vazia. | Para operações que exigem dois inteiros, comparar status válido mais campo presente, campo ausente e cauda inesperada. Exigir erro do decodificador para truncamento e confirmar que nenhuma ação foi emitida. Manter separadas as respostas legítimas só com status. |
| Alta | Identidade do solicitante após destruição e nova exibição. | Complementar handoff.py e document_grants.py com duas atividades sucessivas de mesmo request, tokens distintos e resposta atrasada da primeira. Conferir destinatário, objetos, bytes integrais, concessões, retenções e resposta da segunda. Não pressupor que o contrato atual autorize descartar qualquer callback. |
| Alta | Concessões persistíveis e arquivos em trânsito. | Reusar o contraste de modos de document_grants.py no percurso Binder completo. Pedido de ambos os modos com só um outorgado não pode ampliar acesso nem alterar o registro ao reabrir. Para staging, separar aceitação de prefixo ZIP, estrutura íntegra e admissão do pacote. Simular interrupção na segunda cópia e contar arquivos e descritores do próprio processo. |
| Alta | Autoridade de vizinhos e páginas. | Complementar neighbor_authority.py e activity_session.py com falha real de registro e morte entre oferta e publicação, seguida de raiz nova. Conferir um forget por watch concluído, nenhum para tentativa recusada e nenhuma entrega ao ocupante seguinte. Para páginas testar internet permitido e negado de modo determinístico, distinguir WouldBlock de desconexão do canal. |
| Alta | Consentimento e identidade de conta. | account_choice.py já separa falha de snapshot e lista vazia. Percorrer também duas sessões com pedido intercalado, troca de visibilidade no retorno e identificador reutilizado. Verificar ausência de revelação à sessão errada, resposta explícita válida e saldo de observações após fechamento. |
| Média | Serviços, broadcast e jobs. | Combinar os limites já isolados em authority_services.py e jobs_broadcasts.py. Agendar dois trabalhos distintos, encerrar conexão compartilhada durante a publicação, injetar callback antigo após novo vínculo e conferir ordem, uma inicialização por processo e zero prazo residual quando a última demanda terminar. |
| Média | Paginação de mídia. | Complementar activity_media.py com oráculo de todos os IDs e colunas por página, sem repetir o próprio enumerador na montagem do esperado. Intercalar dois cursores, fechar um, negar a leitura dele e verificar continuidade do outro. Tratar eventual mudança da coleção em ensaio distinto com contrato de snapshot declarado. |
| Média | Custo das fixtures. | Separar preparo de captura, processamento e encerramento, ingressos estáticos e invocações medidas. O caso ignorado de mídia mede sequencialmente enumeração e outra consulta completa. Repetições aquecem caches e não estabelecem meta de desempenho. Não promovê-lo a regression gate nem dispará-lo nesta etapa. |

Conferência de cobertura nominal confrontou cada linha de declaração com o nome inventariado. As funções locais source e rejected estão explicitadas nas linhas 891 de neighbors/tests.rs e 2714 de tests.rs. Não ficaram métodos sem revisão neste recorte. Nenhum resultado de execução, custo temporal ou conclusão de compatibilidade foi inferido da inspeção.
