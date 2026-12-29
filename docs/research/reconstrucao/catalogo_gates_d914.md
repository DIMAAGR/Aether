# AET-165 · catálogo por dono em d914a80a

Investigação de fase 3. Universo fechado pelos 19 identificadores de `interfaces/admin/src/gates.rs` e candidatos adicionais do grafo da [AET-125](../../../tasks/125-qgk-servicos-sob-demanda.md). Não é inventário de todo recurso alocado no sistema. As sete colunas de prova abaixo são propostas ou remissões aos controles existentes, sem alegação de aprovação em lote. [Critérios](../../../tasks/165-contrato-gates.md) e [provas existentes](gates.md).

## Origem e limites

Na tabela, S designa `tools/android_session/session.py`, A designa `src/subsystems/android`, C designa `src/core/app/activity` e B designa C/`binder_domain`. A coluna de retenção identifica o intervalo que a prova precisa delimitar. Só Health e Suspend têm geração de aquisição e contagens emitidas pelo dono. Nas demais linhas o escopo é uma chave proposta para discriminar instâncias da prova, sem geração numérica demonstrada pelo evento. Nunca substituí-la por PID, tempo de abertura, posição na lista ou quantidade de vezes que o Inspector foi aberto.

S:107–190,799–818 condiciona marcos e amostras ao rastreamento de ativação ou perfil do laboratório. B/services.rs:107–213 seleciona demanda e grants antes de spawn, conserva o processo ativo e trata parada e prazo. B/grants.rs:93–144 condiciona a concessão de escrita ao serviço específico. B/direct/mod.rs:43–155 e direct/participants.rs:28–72 compõem percurso diferente do SystemServer de S. Ausência de um processo naquela rota não prova que outra rota o carregue sob demanda. Arestas de exibição no Inspector não são autorizações de chamada.

Em Admin `Gate::observe/finish` (373–425), o worker W fornece started como In se não há In específico, before_cleanup como Out se não há Out específico e reaped como Free. A amostra por PID pode ser posterior à aquisição. Sem In resta NotObserved. Após In, coleta global pode suprir Free ausente, término sem prova de liberação fica Unknown. Sessão viva com saída visual pode sugerir Retained até em outro ramo. Portanto W e as marcas específicas abaixo são evidências do processo ou do roteiro. Para cada uma das 17 projeções históricas falta instrumentar o dono se for necessário provar geração, consumidor e retenção reais. `project` (439–499) separa snapshots em `gates/{owner,suspend}.rs`. Studio `pages/qgk.rs` consome a projeção histórica, não invoca o serviço. O detalhe Services de ofertas não substitui o diário de posse. A queda de referências fortes de uma oferta não confirma revogação no ServiceManager.

## Escopos, consumidores e evidências

| Gate e escopo | Dono e demanda elegível | O que permanece e como sai | Instrumento atual e limite |
|---|---|---|---|
| session.environment · ambiente | QuickCore, reserva exclusiva para abertura admitida, C/visual/reservation.rs:4,80,93 e C/session/adapter.rs:80,325 | Lease até saída da composição. Persistência do volume é distinta | S:3340,530,4430,4924 prepare, admitted, stop, withdrawal. Readiness não mede o lock |
| binder.authority · sessão | Broker, endpoints da sessão privada em C/session_broker.rs:43 e B/broker.rs | Domínio e referências até desconexão e coleta | W authority, S:821,835,935,3797,4199,4397. manager.ready é barreira compartilhada |
| binder.names · sessão | ServiceManager, publicação e lookup autorizados pelos participantes | Diretório e nós até revogação e fim do manager | W manager, S:3750,3779–3797,4392–96. Readiness não prova uso |
| storage.volume · ambiente e usuário | vold em A/vold/session.rs:51,87,98–119, B/grants.rs:112,149. Preparação do serial admitido | Acesso preparado após reset, revogação fecha concessão, dados persistem | W vold e S:362,447,531,3125. Byte de preparação único, duplicação ou EOF inválidos |
| package.catalog · ambiente | installd A/installd/endpoint.rs:49 atende usuário autorizado, descoberta A/binder/offers.rs:101–111 e domain/request.rs:327–331 | Oferta, referência e dados instalados têm durações distintas. Drenar referências ao sair | W installd e S:1750–95,1912,3170,4124. Observação da oferta antecede aquisição |
| keystore.custody · ambiente e nó | A/keystore/mod.rs:47,124,136,153,176. Operação do cliente autorizado | Operação acaba em finish ou última liberação, chaves têm persistência própria | W keystore, S:1281–89. Excluir material secreto e credenciais de todos os recibos |
| keystore.gatekeeper · ambiente | A/gatekeeper.rs:42, B/grants.rs:409. Requisição de verificação no endpoint separado | Estado de verificação separado da operação Keystore. Encerrar concessão no fim do trabalhador | W gatekeeper, S:1335–48. Parentesco visual não demonstra consulta |
| runtime.managed · sessão | ART e SystemServer na rota gerenciada, B/managed.rs:23–35,235,256,352 | Heap e serviços até parada e coleta do processo, mesmo depois de idle | W managed e S:3968,4063,3269,4430. Abertura direta distinta |
| power.health · sessão | Serviço Battery HAL, A/health/mod.rs:95, cliente da sessão | Processo pode sobreviver à saída do último callback | W health, S:1813,4392–96. Não atribuir sua memória à inscrição |
| power.health.notifications · conjunto do dono | A/health/inspection.rs:12,39,54,75–90 e mod.rs. Primeiro callback válido abre a observação | Uma Notification compartilhada. Último cancelamento ou morte desarma e libera capacidade. ACK tardio não remove nova inscrição | C/gate_trace.rs:45,67 snapshot v1, geração no primeiro de cada ciclo. Não ler energia ao inspecionar. HREG, HREL, TRIM |
| power.suspend.blockers · lançamento e endpoint | C/session_broker.rs:11,28,43 e A/suspend_blocker.rs:14,61,90,101,116,129. Nomes únicos do endpoint autenticado | Até 64 chaves, uma assertion, nome vazio reservado. Falha de release mantém a última chave. Sucesso aplica Trim. Drop encerra endpoint | C/broker_trace.rs:79 v2 com sequência e geração. Buraco ou perda de Closed requer estado parcial. SUSP, ST, WIRE |
| memory.pressure · sessão e registro | A/lmkd/supervision.rs:26,96,193, registry.rs:81–165 e pressure.rs:84. Cliente registra processo identificado | Conservar entradas até remoção, morte ou desligamento. Monitor nativo tem vida distinta | W lmkd, S:1844,3951,4081,4392. PID reciclado exige nova identidade |
| network.control · sessão e concessão | A/netd/mod.rs:40 e control.rs:200. Ativação pelo canal Netd com autorização e geração | Lease fraco vinculado ao endpoint, expira na revogação. DNS e listeners separados | W netd, S:1573,4392. Prontidão não atesta conectividade |
| content.provider · sessão | Host de provider APEX em S:2305,3955–65,4903. Separar o consumidor de Settings em A/settings/retained.rs:11,26,31,94 e generation.rs:53 | Vida do host difere de referência e invalidação de dados de Settings | W provider. Nome da página não prova acesso a fonts ou qualquer outra autoridade |
| audio.policy · cliente lógico | A/audio/mod.rs:122,156–219 e identity.rs:81,101, aquisição lógica por ID | Liberar ID na saída prevista, serviço pode continuar, sem inferir dispositivo físico | W audio, S:1474–88,1559,4138. In explícito audio.prepare não é preenchido por audio.delayed |
| display.authority · app | Shell com janela autorizada, B/installer.rs:101 e A/display/window_authority.rs:63,145–190 | Autoridade da cena, foco e entrada até finish e destroyed, distinguir perda do canal | S:341–56,3540,3284, planejado, despacho e ACK A/F/D. Sem worker próprio |
| display.buffers · app e buffer | A/graphics_allocator.rs:11,59,131–155, pedido visual dentro da quota | Contabilização alinhada, EOF pode ser reconciliado só na próxima alocação. IOSurface tem posse própria | W graphics-allocator e S:552,556,4390. Prontidão e attach não comprovam devolução |
| display.presenter · janela | Preview AppKit, S:2832,2870,2966 e B/direct/presenter | Janela até fechamento e coleta. Manter apresentação separada do envio | W preview. Recibo em A/display/surface_flinger/presentation/receipts.rs:66 pertence a outro passo |
| app.process · app | ART do app após autorização e spawn S:534,654 | Processo pode reter heap após encerrar Activity. Saída exige coleta | W activity-probe, core.visual.attached e S:4274. home.authorized e activity.authorized distintos, preview.closed não confirma morte |

## Matriz de sete provas por instância

D é dormência sem consumidor, A é primeira demanda válida com controle negado, C é compartilhamento ou exclusão justificada, U é saída do último consumidor, R é reativação, Z é prova independente de saldo, L é leitura sem ativação. Nas linhas W, testar D antes da fase proprietária e medir explicitamente se há custo antecipado antes da demanda. Uma carga imposta pela fase não passa por dormência do serviço. R em instância descartável exige nova composição. Em cada L reler histórico duas vezes, inclusive truncado, exigir contador de aquisições inalterado e nenhum grant, canal ou efeito novo. Comparar com o dono por instrumentação de prova independente. Ausência de observação não equivale a zero.

| Identificador | D | A | C | U | R | Z | L |
|---|---|---|---|---|---|---|---|
| session.environment | sem lease | app admitido | negar concorrente exclusivo | soltar reserva | readmitir | lock livre | sem abrir ambiente |
| binder.authority | sem domínio | criar privado | dois endpoints isolados | desconectar ambos | nova sessão | nós e FDs | sem bind |
| binder.names | sem manager | registrar | dois lookups | retirar oferta | nova publicação | refs e reap | sem lookup |
| storage.volume | acesso fechado | preparar serial | dois leitores válidos | revogar | reset e novo serial válido | grants, FDs | sem montar |
| package.catalog | sem referência | pacote admitido | dois clientes | drenar | reofertar | referências fortes | sem getService |
| keystore.custody | sem operação | cliente válido | isolar nós | finish ou morte | novo nó | handles | sem chave |
| keystore.gatekeeper | sem pedido | verificação autorizada | isolar usuários | finalizar | nova sessão | recursos temporários | sem autenticar |
| runtime.managed | rota direta | fase gerenciada | dois serviços | encerrar runtime | nova sessão | reap e memória | sem boot |
| power.health | sem serviço | fase HAL | dois clientes | parar serviço | nova sessão | reap e FDs | sem consulta |
| power.health.notifications | v1 zero | callback | dois e uma fonte | unregister ou morte | geração seguinte | token, FD, capacidade | sem sample |
| power.suspend.blockers | v2 zero | chave válida | distintas e repetida | release confirmado | nova geração | assertion e árvore | sem IOKit |
| memory.pressure | registro vazio | admitir alvo | dois alvos | remover último | novo nascimento | tabela e monitor | sem registrar |
| network.control | sem lease | aceitar Netd | dois acessos | revogar endpoint | nova geração | lease inválido | sem ativar rede |
| content.provider | sem host | autoridade correta | dois leitores | soltar retenção | nova versão | refs e host | sem query |
| audio.policy | sem ID | acquire | dois IDs | release | novo ID | mapa e handles | sem áudio |
| display.authority | headless | primeiro attach | janelas com foco exclusivo | destruir | nova cena | writer e canais | sem foco |
| display.buffers | sem carga | quota válida | dois buffers | EOF | nova alocação | bytes antes e após conciliação | sem alocar |
| display.presenter | sem janela | preview | isolar janelas | fechar | reabrir | superfícies e reap | sem AppKit |
| app.process | sem spawn | admissão | atividades no escopo permitido | stop e coleta | nova identidade | processo e FDs | sem iniciar |
| artd | sem pedido | canal válido | busy no concorrente | retirar worker | geração seguinte | reap | sem comando |
| DNS | nó ausente | publicar | dois clientes | soltar nó | republicar | refs | sem resolver |
| eventos netd | zero ouvintes | UID e SID válidos | dois handles | morte ou remoção | novo handle | registro e watch | sem inscrição |
| VSync | zero reserva | display vivo | duas conexões | revogar e juntar | novo dono | saldo local | sem connect |

## Ramos adicionais e exclusões

* B/artd.rs:38,63,68,107,164,180 e S:660. O supervisor incrementa geração antes de spawn, logo uma tentativa falha pode consumir o número. Resposta busy 2 exclui segunda aquisição. Coleta do filho e evento ChildEvent opcional não são um snapshot de estado.
* A/netd/resolver.rs:22. A habilitação de DNS depende de publicação bem-sucedida em serve. Liberação do nó 2 não deve apagar ouvintes. A/netd/mod.rs:115,161,194,214,260,268 trata Reporter e handles distintos, morte e falha em forget. Não confundir com o controle da rede. Sem geração pública por ouvinte. Usar dados locais e callbacks sintéticos antes de qualquer proposta de emissão.
* A/display/vsync/subscriptions.rs:5,18,45,49,57,115. Events recebe vista e BitTube, steal transfere uma vez, request não adquire outra reserva. A rota de A/binder/context_transport/endpoint.rs:231, client.rs:128 e domain/connection.rs:134 alcança o mesmo dono pelo display privado. Uma reserva acompanha o worker até Drop de Connection. O limite de 16 alcança reservas e, na coleta direta, completions retidas. Não há geração de evento publicada. Identificar o escopo pelo display, nunca pela quantidade de pulsos. O recibo de coleta em A/display/geometry.rs:5 não comprova entrega.
* B/installer.rs:30–121 DispatchGate é entrega única de acesso fraco ao shell com verificação de vida. Não há aquisição compartilhada adicional. InitGate em Zephyr lifecycle.rs:140,161,195,217 é guarda de inicialização, sem ciclo independente demonstrado em produção. Travas de ofertas Binder são sincronização. Entradas de syscall e thread pointer, gates de ABI ou de versão, políticas booleanas e o nome Gatekeeper não representam inscrições monitoráveis. Aplicar D/A/C/U/R/Z/L a esses nomes duplicaria o proprietário ou inventaria um recurso. Validar a decisão no fluxo chamador.
* Prioridade para [VSB1–3](tdd_vsync_balance.md). O display supervisionado já possui contador e barreira de término. Negar recibo limpo diante de reserva residual após limpeza permite provar uma invariante com uma leitura final, sem canal extra. Resta provar integração, observação de cada geração e custo com e sem observador em R165-09. Trim local de Health e Suspend não autoriza um comando remoto. Nada neste mapa concede nova interface administrativa, amplia escopo de Settings ou introduz um registro genérico.
