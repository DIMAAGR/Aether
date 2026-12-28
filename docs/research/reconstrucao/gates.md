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
