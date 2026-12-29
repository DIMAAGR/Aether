# AET-165 · Inspeção real do ciclo de vida

Incluída na [AET-241](../../../tasks/241-reconstrucao-core.md) em 28/12/2026 por solicitação do mantenedor. Integra AET-244 (Aether Traces), AET-245 (sessão e autorização), AET-249 (autoridade Android), AET-252 (QGK Inspector) e AET-254/255 (controle independente e custo). AET-125 mantém os demais serviços e M11 a coordenação administrativa. O aceite deste contrato entra na reconstrução atual.

## Investigação e decisão

Em e0801c84, `interfaces/admin/src/gates.rs::derive` associava marcos e vida do processo ao serviço. Isso não informa quantos consumidores têm acesso ao recurso. Escolhemos o primeiro caso em que o dono já compartilha e revoga um recurso físico. Em `src/subsystems/android/health/mod.rs`, `Health::dispatch` registra callbacks Binder, `watch_power` cria uma `Notification` do macOS e `release` descarta a última notificação e a amostra. `event_source` pode consumir um sinal, portanto inspecionar por esse caminho interferiria no serviço. O [IHealth do AOSP](https://android.googlesource.com/platform/hardware/interfaces/+/refs/heads/main/health/aidl/android/hardware/health/IHealth.aidl) descreve registro, morte e cancelamento. Referência de interface, sem alteração da ABI Android nem prova diferencial. A implementação do host conserva a inscrição provisória antes da leitura da energia para não perder uma mudança concorrente. Uma inscrição recusada não pode ficar publicada.

Fluxo com observador autorizado por sessão, sem diretório escolhido pelo consumidor.

1. `activity` escolhe os logs completos. `binder_grants` entrega ao worker Health apenas a saída de append já aberta para o diário da sessão. Sem observação, manter o caminho anterior. A autoridade não muda se a saída falhar. Não conceder escrita a outros workers.
2. O dono lê `callbacks` e `changes` em uma transição concluída na thread de despacho. Geração local ao dono aumenta apenas na aquisição inicial de cada ciclo. Não consultar energia, drenar sinais, adquirir um callback, manter uma cópia do recurso ou acionar o Gate para inspecionar. Trim consulta os consumidores vivos no dono. Nenhum controle remoto criado.
3. O Core traduz a observação para `qgk.snapshot` v1 do Aether Traces em `activation.jsonl`. Uma escrita por transição, relógio monotônico, PID, geração, identificador estático `power.health.notifications`, estado, contagem de consumidores, política `last_consumer`, recurso `power_notification`, quantidade e motivo. Nenhum handle, identidade de callback, caminho ou leitura de bateria. O diário é evidência e nunca autoriza ação.
4. `sessions::parse` e `gates::tree` fornecem ao QGK Inspector a última observação válida do dono. Manter distinção entre o worker pai `power.health` e sua inscrição. Sinalizar histórico incompleto. Não deduzir a saída do consumidor pela janela ou o estado do recurso pelo PID. Outros serviços permanecem com origem histórica até a integração de cada dono. Settings não recebe novo comando de ativação.

## Matriz de prova

| Caso | Operação | Resultado obrigatório |
| --- | --- | --- |
| R165-01 | Abrir sessão sem pedir notificações | Dormant, geração 0, zero consumidores e recursos |
| R165-02 | Consulta comum, pedido inválido, recusa de watch e primeira demanda elegível | Só a demanda confirmada produz Active, geração 1 |
| R165-03 | Repetir o callback e registrar outro | Uma inicialização, mesmo descritor, dois consumidores distintos |
| R165-04 | Saída parcial, Trim e saída do último por remoção ou morte | Recusar Trim em uso, preservar o outro, liberar ao zerar |
| R165-05 | Solicitar novamente | Nova geração, uma nova aquisição, sem transportar inscrição antiga |
| R165-06 | Conferir após erro e após o ciclo | Saldo zero de inscrições, descritores e amostras retidas |
| R165-07 | Ler repetidamente, inclusive antes do primeiro pedido | Sem consulta adicional de energia, callback, ativação ou mudança de geração |
| R165-08 | Propagar produtor → diário → Admin → Studio | Mesmos campos, registros parciais ou inconsistentes não concedem posse. Worker iniciado não equivale a Gate ativo |
| R165-09 | Comparar disponível desligado, observado e referência | Contar eventos e bytes, medir CPU, alocações e tempo com a metodologia de [perfil](plano_perfil.md), sem bateria antes da fase 4 |

Reversão independente pela retirada da concessão do diário no Core. Preservar a via sem observador e o leitor de arquivos históricos. Falha em qualquer critério mantém a tarefa aberta. Serviços adicionais precisam de evidência do respectivo dono, sem criar um registro global paralelo.

## Segundo dono observado na fase 3 · 28/12/2026

O plano do Core agora atende também a power.suspend.blockers. Cada endpoint de SystemServer autorizado mantém as suas chaves e uma assertion IOKit enquanto o conjunto não está vazio. O observador não possui chaves ou assertion. A amostra inicial ocorre no handshake, sem pedido ao dono. Uma transição conta chaves distintas, sem divulgar nomes. A saída final só é informada depois do descarte local. Um erro terminal nunca equivale a uma liberação observada.

| Prova | Evidência focal e limite |
|---|---|
| 01 e 07 | [INS1 e WIRE5](tdd_broker_wire.md) incluem uma instância nunca acionada e leituras repetidas em processo separado. Nenhuma linha adicional ou aquisição pelo leitor. |
| 02 e 03 | [Elegibilidade e recusa](tdd_suspend_broker.md), [duplicação e falhas físicas](tdd_suspend_inspection.md). Somente SystemServer após o handshake recebe o observador. A política é conferida no pedido antes do efeito. |
| 04 e 05 | [Dono e gerações](tdd_suspend_inspection.md). Saída parcial mantém o recurso, saída final libera. Reaquisição incrementa a geração. Encerramento da conexão é distinto de liberação com canal aberto. Trim remoto segue pendente. |
| 06 | [IOKit](tdd_suspend_owner.md) com amostras externas por processo. [WIRE5](tdd_broker_wire.md) usa o mesmo dono e o emissor, incluindo encerramento ativo. Não há alegação sobre recursos de uma sessão Android inteira. |
| 08 | [Contrato de produção](tdd_broker_wire.md), [leitura e apresentação em Traces](tdd_broker_reader.md), [Studio](tdd_broker_studio.md). Duas conexões no mesmo PID são distintas. Leitura parcial resulta em estado incerto. Compilação e provas isoladas não cobrem abertura da GUI ou lançamento completo. |
| 09 | [Seleção](tdd_trace_decision.md), [sonda de Health](tdd_health_cost.md), [revisão dos custos](revisao_suspensao_leitura.md). Não há medição integrada de latência, CPU ou memória residente. |

O schema 1 permanece reservado a Health. O [schema 2](tdd_broker_wire.md) mantém identidade por lançamento e endpoint, sequência local, contagens, geração e razão de encerramento. O consumidor trabalha sobre o último relato válido. Não usar o histórico para autorizar uma operação. A perda final sem bytes, a troca do arquivo por outro do mesmo tamanho e a demora do append síncrono continuam como riscos de diagnóstico. Nenhuma nova opção administrativa ou mudança de autorização.

## Encerramento das ofertas e atribuição · 28/12/2026

[END5–6](tdd_binder_release.md) e [OR1–7](tdd_offer_report.md) ligam a saída da autoridade ao detalhe de serviços no QGK Inspector. A confirmação só estabelece a ausência de referências fortes até o instante observado para aquela oferta. Atestar uma revogação no ServiceManager exige outra fonte. A geração de um Gate continua no dono. O relatório não confere posse nem inicia o Gate. O [perfil direto](tdd_profile_gate.md) não concede os destinos de captura da sessão. Atribuição temporal por filho exige escopo de início e fim e orçamento de retenção disponível. A prova com relógio controlado não fornece o custo real de escrita de Traces.
## Retenção de memória após saída · 28/12/2026

[ST1–3](tdd_suspend_trim.md) acrescentam ao contrato de saída da última chave o saldo de memória solicitado ao alocador. A árvore vazia de SuspendBlockers retinha 280 bytes nesta ferramenta. Agora são zero, incluindo recuperação de falha e reativação. O Trim é local, recusado pelo dono durante uso, sem aquisição ao inspecionar. As provas SUSP, INS e WIRE5 foram repetidas. Seguem em aberto a solicitação administrativa autenticada e as medições integradas de R165-09.
## Falha isolada da instrumentação · 29/12/2026

[COST5 e COST6](tdd_health_reply.md) verificam paridade das respostas ordinárias e esgotamento do contador em Health. Uma geração irrepresentável interrompe os relatos no último estado liberado. A inspeção é histórica e não autoriza Trim. O dono continua atendendo clientes, inclusive nova aquisição e compartilhamento. As contagens de buffers não substituem a comparação integrada de R165-09.
