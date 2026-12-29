# AET-245 · Recusas em Activity sobre b3f0ac01

## Decisão anterior ao corte

A sessão de Activity chama `transport::answer_with_file`. As respostas de Locale e UI Mode passam por `service_reply`. `dispatch` retorna uma exceção ao transporte geral. Em `oneway`, `event_source` e `died`, o receptor pode observar somente o erro registrado. A razão pode carregar dados da operação ou texto de erro do host. A escrita em stderr é falível e não pode interromper a resposta, a fila ou a liberação. A orientação do [Android sobre exposição por logs](https://developer.android.com/privacy-and-security/risks/log-info-disclosure) favorece limitar os dados na origem.

* R245-TR1. Provar que `service_reply` recusa com o código e a string UTF-16 exatos inclusive controle e caracteres não BMP, sem espelhar o conteúdo em stderr. Falha de escrita deve preservar a mesma resposta. Usar o Writer real, dublê de destino e seleção de domínio estático, sem UID ou ponteiro. Registrar o domínio desconhecido como categoria fixa. Exercitar o mesmo caminho com e sem consumidor da saída.
* R245-TR2. Controlar registros específicos de erro e de recusa na notificação, na morte do cliente e na escolha de idioma. Não serializar dados de erro, mensagem livre, IDs de sessão ou carga do Binder. Conferir a ausência de uma segunda escrita em caso de erro. Não alterar o tratamento de PING, INTERFACE, reconhecimento de chamadas, validação ou ordem das entregas.
* R252-COPY2 é prova nova da campanha. A expectativa anterior misturava conteúdo do Parcel com diagnóstico. Substituir só a expectativa de stderr por bytes fechados e mais restritos. Manter as expectativas de resposta, descarte de carga parcial, capacidade, número de invocações e alocações. Nenhum teste legado muda.

O transporte possui a gramática de exceções Android. Seu auxiliar deve receber um escritor vazio, sem offsets, e nunca limpar o resultado de outra autoridade. O mecanismo de coleta de contadores de filhos pertence ao Core e não materializa erros de serviços. Preservar a fronteira entre as duas responsabilidades. A saída permanece em stderr, sem configuração e sem ativação de coleta. Reverter em conjunto com os consumidores se necessário, sem reabrir a emissão de dados livres.
## R245-TR3 · Leitor das notificações

Em `oneway` os opcodes SERVICE_DONE_EXECUTING (62), GET_MIME_TYPE_FILTER_ASYNC (112) e FROZEN_BINDER_TRANSACTION_DETECTED (258) são distintos. O leitor comum já existe antes da primeira seleção. Os dois últimos caminhos o constroem novamente mesmo sem nenhum consumo da primeira instância. A prova conta construções no corpo real do Reader, uma verificação de sessão por código reconhecido e o resultado das três rotas, com e sem bytes excedentes, objeto deslocado e token divergente. A estrutura contém fatias e posição, sem chamada ao kernel ou alocação. Trata-se de trabalho repetido no código, possivelmente já retirado pelo compilador.
## Evidência focal em 29/12/2026

Mac ARM64, macOS 27, rustc 1.100.1 e Python 3.11.6. Um método exato por `evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.transport_reason.TransportReason.<método>`, preservada a máscara original. Recibos run-20261229-.

| Caso | Método | Red | Green | Refactor |
|---|---|---|---|---|
| TR1 | test_reply | 062705.zHpkpXUo | 062837.XsR1vB7r | 063233.hS1ZEcMD |
| TR2 | test_sources | 062645.GwGtbfxg | 062839.RhSClJmG | 063235.BHbNFX5a |
| TR3 | test_reader | 063208.IoVJwklG | 063219.H4DZ6nz4 | 063235.E8pGdaRX |

O controle de bytes em TR1 detectou o diagnóstico anterior e verificou que a nova saída respeita a lista de domínios, inclusive quando o destino falha. TR2 encontrou 22 usos de `eprintln!`. Esse mecanismo [pode interromper o serviço quando falha a escrita](https://doc.rust-lang.org/std/macro.eprintln.html). A versão atual registra os tipos de erro de E/S e as operações da autoridade sem interpolar texto de erro. O recebimento de evento de congelamento ainda valida os quatro campos sem registrá-los. TR3 contou duas construções para o código 112 no Red. A única instância agora atende 10 combinações com validação de cursor, admissão, quatro campos e objetos. Não se mediu redução de tempo.

R252-COPY2 062839.hYT7M0u1 e 063235.eLk1rb2E preservam 12 alocações novas na montagem e a gramática das seis respostas. R249-SVO6 e JBR5 passaram em 063236.ycfpuxIh e 063236.qmn4qSZW. Ver [outros clientes](triagem_reason.md) e [próximos donos](triagem_recusas_binder.md). As chamadas de stderr ainda podem bloquear. Essa revisão trata erro de escrita e dados abertos. O encaminhamento externo e a latência continuam sujeitos a prova.
