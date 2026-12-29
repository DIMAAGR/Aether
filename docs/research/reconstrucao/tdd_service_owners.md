# AET-248 e AET-249 · Supervisão, provedor e política de áudio

Planejamento em e8b1e115. O [plano comum](fila_servicos_e8b1.md) define ordem, origem, limites e evidência necessária. Os três mod.rs permanecem no mesmo caminho. O destino de cada método foi confrontado com o ledger e com as chamadas na árvore ativa. A coleta mede visitas e cópias nos dublês, sem inferir tempo de boot, ganho no dispositivo ou custo total.

## Áudio · SVO1–3

- Manter Strategy, Attribute, Client, Clients, Policy, Request, Output e Notice no pai, preservando o acesso aos campos privados. Em attributes.rs, write_attributes, write_volume_groups e write_strategies conservam ordem, cardinalidade e a distinção entre atributos de grupos e de estratégias. Output::parse, playback_stream e query validam classe da saída, conexão, flags, tag, fonte, tipo de consulta e conteúdo. Manter os quatro desvios de conteúdo para limites e as chaves implícitas de rota.
- Em volume.rs, set_index remove apenas o zero implícito de OUT_DEFAULT. stream_group, init_volume e stream_db continuam específicos ao stream e ambiente. Preservar estado anterior em limite negativo, clamp, NaN, mínimo e recusa quando mínimo supera máximo. Perfil compartilhado só até a primeira escrita. Em protocol.rs, system_server e app verificam PID, UID e contexto para cada request, também usados em identity, dose e parameters. child e transact não memorizam essas decisões. A chave de inscrição é (nó, UID, PID). Manter o primeiro binder de cada chave, a retenção única por handle e o teste completo de colisão de listener e dose.
- Em events.rs, notice exige PID zero e SID correto em notificação unidirecional. oneway não confunde essa via com child. answer e reply_flags continuam distinguindo STATUS_CODE em identidade/memória e os demais erros. released invalida IDs, nó, gerente e sessões. active observa failed. died testa captura e dose antes de remover todos os clientes do mesmo handle com remove_clients_by_handle, consumido também pelos testes de identity. A linha 554 do mapa associa o helper a volume por vizinhança textual. A remoção afeta referências Binder, portanto o dono proposto é events.
- Consultar clientes do nó de parâmetros por intervalo inclusivo das chaves ordenadas. O teste conta itens entregues pelo iterador, sem supor que a busca interna custe uma comparação. Sem gerente retido, a morte não precisa de outra consulta. Retain por handle continua percorrendo tudo. Preservar serve_silent, serve, serve_policy e observe na fachada com seus cfg e assinaturas, em particular a espera do worker mesmo após falha. O consumidor direct/mod.rs exige a variante silenciosa. Nenhum dispositivo é aberto nas provas.
- SVO1 verifica os símbolos e o hash integral do módulo inline. SVO2 compara ausência, extremos do nó e UID/PID, consulta repetida de systemReady e resolução única. SVO3 intercala clientes sobreviventes, cookies duplicados, morte do último dono, capture_listener, dose e falha de forget. O dublê controla ordem sequencial sob &mut, sem reproduzir concorrência real.

## Provedor de configurações do convidado · SVO4–6

- Manter Store, SettingsAuthority, Caller, Kept, Refusal, Table e constantes comuns na fachada. Em request.rs, Table::of, malformed e unanswered preservam classes de falha. public_namespace, config_request, tracked_config_request_for, tracked_config_request e tracked_textclassifier_request validam as combinações permitidas e exigem consumo integral. call usa UID da transação e rejeita usuário diferente de zero antes das operações. value_reply lê a linha uma vez e escolhe a chave de rastreamento. reply cria região e FD somente quando há tracker. answer, oneway e reply_flags distinguem status, exceção, banco e nó desconhecido. Manter a posição da verificação de escrita e o filtro dos overrides.
- Em retained.rs, new e keep_for_itself delimitam a vida de Kept. len soma os dois namespaces. kept_reply não toma posse de chave Android ou já armazenada, não publica geração e limita a 64 nomes entre as duas tabelas e 4096 unidades UTF-16. for_application recusa identidade não admitida e vincula facts ao UID. can_observe_global continua limitado a chaves cobertas e legíveis. identify usa a identidade do volume. keys usa inicialização preguiçosa por tabela e enforce_readable preserva faixa, privilégio, SDK e as exceções.
- A escrita abaixo da cota copia a chave até em atualização. Testar get_mut antes de alocar o nome. Em miss sob o teto, isso pode custar uma busca extra além de insert, em troca de remover a cópia no hit. Rejeitar nome novo em cheio antes de codificar o valor. Manter remoção por empréstimo e reaproveitar a representação antiga até validar o substituto. SVO4 verifica folhas e declarações congeladas. SVO5 conta cópias de chave e consultas, inclusive 4095, 4096 e 4097 unidades com emoji. settings_table complementa com contadores de geração, consulta, crescimento e alocação.
- SVO6 usa o gate real de activity/authority/transport.rs 404–419 e own_process de session.rs 279. Apenas o processo vinculado ou companheiro do mesmo UID recebe delegação, após aquisição e enquanto ativo. A retenção depende de permissions.store. Limite a acompanhar separadamente em ADR 117: grants/choices.rs 225–241 pode reaplicar decisões com a sessão aberta, permissions/requests.rs 325–326 recalcula store, mas a ausência da concessão na próxima delegação não desfaz uma habilitação anterior nesta instância. Não inferir revogação imediata pelo nome do método, nem alterar a política durante a separação. O teste sintético não comprova a vida do processo após decisão administrativa.

## Supervisão Linux · SVO7–10

- A fachada mantém SPACE, FILES, TRACE e BOOTSTRAP_START compartilhados. Sem duplicação de Pending, dispatch ou syscall. Permanecem publish_image, start_bootstrap_timer, set_trace, trace_enabled, inherit_streams, prepare_signals, set_guest_name, set_guest_cwd, check_art_address_space e signal_fixture. Os métodos admit_binder_* e attach_* e grant_binder_fixture_file mantêm a posse dos endpoints. De observe_visual_files a effective_protection, incluindo a cadeia admit_package_code, package_code, code_segment, neighbor_image, e todas as grant_*, publish_* e admit_log, as responsabilidades continuam em mod.rs. Não deslocar validação de alias, SELinux, leitura de arquivos ou concessão de memória. native_admission.py conserva suas âncoras.
- supervision.rs recebe supervise_binder_context_fixture, supervise_private_display, supervise_binder_readiness_fixture e supervise_session_properties_fixture, sem fundir abertura de propriedade com ativação de display. supervise_session_with_display delega a supervise_observed_session sem observador. O observador da variante de sessão continua emprestado e Sync. Revalidar hosted_visual_app na transferência. visual_product não dispensa a presença de display e provisioning_roles exige server e shell únicos sem app/allocator. Preservar create de áreas, Readiness, ManagerChannel, controle e transferência após validação. SVO7 confere destinos e hashes, SVO8 confronta papéis e conflitos com dados inertes.
- entry.rs conserva os símbolos, convenções e cfg das quatro entradas sem alteração de instruções. report_abort é exclusivo de falha, usa try_lock, verifica leitura e limita frames, sem manter índice extra para 24 buscas. aether_linux_svc deve liquidar threads antes do dispatch ou saída. aether_diagnostic_clock só abrevia a chamada 113 sem trace, aether_diagnostic_vdso_clock delega e aether_linux_clone mantém resume e instrumentação opcional. SVO9 observa a sequência com dublês em Rust seguro, simulando saída por sentinela capturada. SVO10 confere o hash de todo o trecho de ABI. Não lançar worker ou convidado e não chamar uma função FFI real.

## Limites das provas

As montagens de campanha que precisam acompanhar os destinos são audio_netd.py e settings_table.py, sem mexer nos oráculos ou instrumentação. A integração das três fachadas depende do catálogo e compilação coordenados. Nenhuma capacidade configurável nova, sem alteração à interface do Aether Settings. Uma falha na autorização, nos hashes, nas montagens ou na assinatura requer interromper a respectiva transferência e restaurar o agrupamento anterior.

## Execução em 08662da8

A comparação com e8b1e115 não indicou mudança nos três mod.rs nem nas duas montagens de origem. Após sincronização central, rótulo aether-v1/d96463b6f8f59c6b, 4834/4834 elegíveis. Consultas pelo MCP local delimitaram os três donos. A nota de fila nova ainda não aparecia no índice inicial, então sua cópia de trabalho foi conferida por ctx_execute. Foi usado daily para resumos Git, ctx_execute para inventário, indireções e recibos, e a leitura exata para preparar e conferir os cortes. A estatística do índice não é medida de economia.

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1. Um comando por vez, nice 15, diretórios privados, umask 077 restaurada, mais de 25% de memória livre e 2 GiB de disco. Os casos com Rust usam apenas os fragmentos e dublês de selecao.pilot, sem Cargo ou execução de convidado. Prefixo dos recibos run-20261229-. Reprodução por seletor individual substituindo o sufixo na última posição.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.service_owners.ServiceOwners.test_node
```

| ID | Sufixo | Red esperado | Green ou preservação | Refactor |
|---|---|---|---|---|
| R249-SVO1 | audio | 051920.qZ9mdX0R | 052005.c2ID0jSM | 052105.rdxqMdO5 |
| R249-SVO2 | node | 052035.VWTzxn0y | 052052.lP4tneas | 052105.hO5gC4yE |
| R249-SVO3 | death | 052037.d8jzzz1R | 052054.nY4bNK4Z | 052106.3sqezHEL |
| R249-SVO4 | settings | 051920.RsRc9XAo | 052005.zVf82MHo | 052105.ZJlhWypj |
| R249-SVO5 | retained | 052037.ZPb61W6n | 052054.U4YNExIE | 052106.jRZqVYvY |
| R249-SVO6 | binding | preservação | 052038.QwYBuyWL | 052107.m49l5Avd |
| R248-SVO7 | linux | 051921.oB0J8UP4 | 052005.HaAoPpRS | 052105.Om60vnaH |
| R248-SVO8 | roles | preservação | 052039.sT5rHAq6 | 052107.RUntthVQ |
| R248-SVO9 | shutdown | preservação | 052039.Ge5jvO1b | 052107.3C1jUiEt |
| R248-SVO10 | abi | 051921.U0xaQcct | 052005.jj862mvo | 052105.mmBQn4Hg |

Os primeiros quatro controles estruturais falharam na origem e passaram após as transferências. A fase seguinte demonstrou que o nó ausente examinava 257 chaves, contra zero itens entregues pelo intervalo. A presença exige um item por consulta e mantém uma única aquisição do gerente. Após a perda do gerente a próxima morte visitava um cliente vizinho para procurar o nó, agora zero. A remoção por handle continua integral. Na retenção, 64 inserções e duas atualizações (uma antes e outra depois de liberar espaço) copiavam 65 chaves, agora 64. O custo aceito foi uma consulta get_mut adicional em cada miss abaixo do teto, no conjunto de até 64 nomes. Não foi demonstrada melhora de latência do conjunto. Nenhum valor anterior se perde diante da recusa por tamanho. Os três controles de preservação passaram já na primeira execução e não receberam Red fictício.

As duas montagens alteram apenas a origem e a profundidade dos excertos. Repetições antes/depois da formatação das folhas, cada uma com um único teste aprovado.

| Seletor em tests.reconstrucao | Primeira | Final |
|---|---|---|
| audio_netd.AudioNetd.test_groups | 052055.RkL4CxYA | 052108.IWq9e6vd |
| settings_table.SettingsTable.test_lookup | 052056.FYvX4ans | 052109.Al4T4iK7 |
| settings_table.SettingsTable.test_reply | 052056.YXnoRMkQ | 052109.y55qjJkw |
| settings_table.SettingsTable.test_kept | 052057.tZ9Pr0xO | 052110.oNLhghEP |
| settings_table.SettingsTable.test_projection | 052058.QhjzFv3x | 052111.uWuYVg5G |

Os 33 recibos foram conferidos por código de saída e indicação de um seletor. A captura intencional de sentinela em SVO9 simula a saída fatal sem encerrar processo real. O hash da entrada Linux cobre as quatro funções externas sem mudanças desde o comentário de diagnóstico, e não garante ligação em todos os perfis. A concessão perdida durante a vida de um provedor permanece fora deste recorte. Não há conclusão de autorização além dos controles de delegação e das verificações anteriores de leitura.
