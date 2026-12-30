# AET-249 · Autoridades Android e transporte Binder

30/12 · [R249-BC1](../docs/research/reconstrucao/core_onda2.md#resultado-compartilhado-entre-binder-e-core). Coleta dos resultados fixos mesmo após erro. Falta revisar chegadas tardias e artd sob demanda.

30/12/2026 · [STOP e PEEK](../docs/research/reconstrucao/concorrencia_abertura.md#encaminhamento-2--stop-e-peek). Seis controles verdes na árvore ativa e na projeção. Eliminada a cópia do nome. A projeção parcial de ServiceInfo ainda depende da preservação das recusas.

29/12/2026 · [AET-241 e AET-249 · escolhas por transação](../docs/research/reconstrucao/tdd_package_choices.md). Sete controles focais aprovados nas duas árvores. Onda 2 em curso.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Subsistemas Android e Linux. Dependências — AET-243, AET-247, AET-248.

## Fronteira e execução

grants, answer_locales, answer_ui_mode e context_transport repetem E34, E35 e E47. Nome publicado não prova prontidão. [Análise do recorte](../docs/research/reconstrucao/plano_android.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Separar política, despacho e codificação. Preservar transações, identidade, barreiras de SystemServer e decisão por operação da AET-169.

## Contraprova e recuperação

R249 · Reentrar durante resposta, revogar concessão após lookup e devolver opcode inesperado, status 2 ou Parcel incompleto. Controlar serviço pronto e permitido.

Substituir SystemServer por registro local quebraria observadores. Repor rota e barreira originais por operação após drenar chamadas.

## Critérios de aceite

- Zero resposta parcial ou privilégio adicional, mesmo status e offsets por opcode, um escritor por operação e nenhum lock mantido durante chamada externa.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_papeis_binder.md). Seleção em uma passagem sem reaproveitar autorização após espera. Hashes e blocos de casos legados conferidos sem execução.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_custo_imagem.md). Perfis de RAM mantidos separados, plataforma verificada compartilhada e decisões por app isoladas. Revisão acumulada de 121 corpos registrada.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_power_source.md). Evitadas consultas sem numerador ou sem carregamento. Preservados 120 bytes de HealthInfo em quinze entradas.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_transport_buffer.md). Quatro pilotos de quadros do cliente verdes. Pendentes consolidação do codec e integração do transporte.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_parcel_plan.md). O próprio codec calcula o tamanho a partir das fatias gravadas. Três pilotos e quatro controles verdes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_parcel_queue.md). Uma busca em espera externa. Falhas na leitura do marcador agora liberam a trava antes do descarte. Quatro controles verdes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_domain.md). DOM1 a DOM3 verdes. Filtrar pelo formato da chamada antes de consultar pares e decodificar strings. Preservadas as autorizações por objeto.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_lmkd_poll.md). R249-LMK1 a 3 verificaram rotação, retirada de referências e reaproveitamento de vetores entre esperas. Sem ensaio de pressão real.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_observation.md). OBS1–3 e DOM1–3 verdes. Consulta aos dois observadores com duas leituras de texto em vez de cinco. Revogação por instância ainda aberta.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_wire_text.md). WIRE1–3 verdes. Sem Vec intermediário de u16, equivalência dos erros e controles OBS, END e DOM preservados.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_wire_objects.md). WIRE4–5 verdes, uma classificação por posição. Entradas nulas não pedem autorização de nó.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_bundle.md). BND1–4 verdes. A leitura das opções de conta compartilha os intervalos validados e preserva a ordem dos erros. BND5 diagnóstico, sem criar índice.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_escolha_conta.md). ACC1–6 verdes. ACC2D e ACC6 distinguem indisponibilidade da lista e lista vazia na escolha por diferença. Resultado explícito preservado. Sem referência executada.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_kept.md). KPT1–3 verdes com devolução ao último consumidor, repetições e reversão na recusa. WIRE4–5 e BND1–4 repetidos após a integração.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_capture.md). CAP1–3 verdes. Limite concorrente respeitado, sem leitura de descritor depois do teto e resposta pendente preservada.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_authority_services.md). SRV1–5 e [AUTH1–3](../docs/research/reconstrucao/tdd_account_authority.md) passaram. Preservados START, reentrega, publicação, tokens e recusa de pedidos inválidos. ACC5 repetido. Sem execução diferencial.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_handoff.md). HOF1–4 passaram. Mantida reavaliação quando o pedido é adiado. HOF5 aguarda cruzamento com documentos e permissões.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_document_grants.md). DGR1–4 e 6–7 passaram. A consulta após falha mantém horário e modos. TAKE misto exige concessão completa. Compilação isolada da fixture sem assinatura, comparação real pendente. DGR5 e HOF5 dependem de revisão das entregas tardias.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_network_follow.md). JBR1–11 passaram com fonte controlada, serialização Binder e ciclos de cancelamento e reativação. [Filas e broadcasts](../docs/research/reconstrucao/tdd_jobs_broadcasts.md). Confirmar PF_ROUTE no host e executar o diferencial em lote.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_notifications.md). NTF1–6 passaram. Validar integralmente antes de remover. Grupos ainda percorrem os canais e o limite da resposta continua posterior à montagem.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_lmkd_state.md). LMK1–10 passaram com processos simulados. Despertar na saída libera a captura ociosa. Uma recuperação em andamento ainda pode concluir depois do retorno. Não houve sinal a processo do host.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_audio_alarm.md). AAM1–7 passaram. Metadados inválidos conservam a duração. AAM8 reproduziu retenção por entrega tardia após encerrar a sessão. Comportamento mantido até comparação diferencial, fora dos casos aprovados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_facades.md). FAC1–7 e FAC9 passaram. Manter FAC8 e FAC10 como diagnósticos de identidade e entrega tardia, sem extrapolar o modelo para uma sessão real.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_settings_table.md). STB1–5 passaram, com uma leitura da tabela no GET e preenchimento contíguo no registro do dono.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_properties_area.md). PRP1–6 passaram. Leitura mínima do serial e o mesmo plano para inserção antes e depois do mapeamento.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_facade_accounts.md). FACCT1–6 e [AMED1–6](../docs/research/reconstrucao/tdd_activity_media.md) cobrem conta obsoleta, mídia e processos secundários. AMED6 diagnóstico de watch, sem mudança.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_neighbor_authority.md). NBR1–6 reduziram consultas, preservando a decisão, e corrigiram a soma de referências saturadas. NBR7 diagnóstico pendente no broker.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_android_inputs.md). AIN1–8, [PV1–7](../docs/research/reconstrucao/tdd_package_visibility.md), [ASE1–6](../docs/research/reconstrucao/tdd_activity_session.md). Fila Web zerou na desconexão. ASE6 identificou falta de forget explícito na drenagem. Sem prova de retenção após término do endpoint.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_installed_lists.md). PV8–9 aprovados e PV6 repetido. Listas de pacotes e sessões compartilham o Writer. [INS1–5](../docs/research/reconstrucao/tdd_installer_snapshots.md), [ACX1–4](../docs/research/reconstrucao/tdd_authority_calls.md) e [VOLX1–3](../docs/research/reconstrucao/tdd_volume_calls.md) aprovados nos pilotos. Sem alegação de paginação, compatibilidade integrada ou alteração nas regras de identidade.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_delivery_frame.md). DF1–5 verificados. Recusa antes do cabeçalho e das referências, mesmas posições no fluxo e fechamento do canal após falha de continuação. Repetidos PLAN1–3, BUF2, BB1–2 e BB5. Supervisor integrado pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_submission.md). SUB1–3 passaram. Separação parcial, com publicação e entrega ainda em revisão.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_ioctl_scope.md). IOC1–4, SUB1–3 e FE4 passaram. Preservada a validação nas cópias.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_owners.md). Seis origens e doze controles de Binder. Autoridades e fachadas continuam em andamento.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_e8b1e115.md). Atividades e fachadas distribuídas. A reconstrução do provedor mudou o digest. Validação de desenho e diferencial pendentes.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_08662da8.md). Serviços e aplicações vizinhas com contagem focal e recusa de esgotamento. Avaliar fila tardia após encerramento.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_media_end.md). Fila terminal preservada. Divergência com leitura do Android 15 r1 exige diferencial.

29/12/2026 · [Evidências](../docs/research/reconstrucao/revisao_grants_74d1.md). Observador e entrega de escolhas protegidos antes dos efeitos. FAC10 continua em diagnóstico.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_zygote_dispatch.md). O socket drena antes do descarte do slot. Perfil compartilha sequência e preserva tupla, escolha do primeiro par pacote e SDK e exclusão da sessão externa.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_installer_result.md). Quatro recusas compartilham estado e entrega. Nomes prontos exigem uma alocação para o caminho e colisão não substitui split validado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_lmkd_context.md). As decisões são renovadas a cada chave. LCX1–4, LMK4, LMK10 e PRP2 passaram.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_channel_reuse.md). CHN1–5, DF4 e BUF1 verdes. Resposta truncada e status impossível retiram o canal antes de novo envio. Recusa legítima preserva o canal.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_property_channel.md). PCH1–7 verdes. Concessão perdida retira o controle, falha de um endpoint de dados o preserva e um status já entregue é lido após o fechamento do par.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_costs.md). BDC1–6 verdes. Handles do Binder por índice, resposta de política única por transação e projeções de componente sem cópia integral.
