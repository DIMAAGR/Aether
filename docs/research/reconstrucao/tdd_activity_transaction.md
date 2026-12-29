# AET-241 · Trabalho repetido dentro de uma transação da autoridade de atividades

Onda 1, frente activity, sobre be2f97b1. Segunda leitura por método de `activity`, `facades`, `intent` e `permissions`. Só contagens observadas em pilotos com dados sintéticos. Nada aqui mede latência, memória ou comportamento com o Android em execução.

## O que mudou

| Grupo | Chamadores | Antes | Depois |
|---|---|---|---|
| Abertura tipada de mídia | `Media::serve`, OPEN_TYPED_ASSET_FILE | 2 varreduras da pasta compartilhada, uma para o tipo e outra para abrir | 1. `open_item` abre o item já encontrado |
| Tipo de uma URI | GET_TYPE, `mime_type`, pergunta oneway de tipo | `target` interpretado 2 vezes por item | 1 |
| Arquivos compartilhados | `receive_files_in`, `receive_apk` | 2 provedores `media()` por URI de mídia e 1 por URI de qualquer outra origem, e 2 varreduras por item de mídia | 1 provedor e 1 varredura, só para mídia. `open_shared` devolve o arquivo e o nome do mesmo item |
| Entrega de broadcast | `deliver_broadcast`, usado por pacote, contas, PendingIntent e envio direto | processo resolvido 2 vezes por alvo, Intent inteiro copiado por receiver declarado | 1 vez, sem cópia. `Intent::write_to` escreve o componente do receiver |
| Tabela de app ops | `op`, `mode` | TSV de 152 linhas relido em cada consulta, até 2 vezes por operação | lido 1 vez por processo |
| Escolhas de um app op | transporte, APP_OPS_NODE | registro lido 2 vezes quando o app declara todos os arquivos e instalação | 1 |
| Permissões declaradas | transporte, PACKAGE_NODE | lista inteira copiada em cada chamada de pacote | só os sinais são reescritos, sem alocação |
| Extras do PendingIntent | `Senders::get` | copiados e a primeira cópia descartada com a chave | movidos |
| Eventos de mídia | `Session::tell` | quadro composto por controlador | composto 1 vez, uma cópia de bytes por parcela |
| Permissão do próprio app | 6 closures iguais | `check(Some(nome), uid, 0, uid)` repetido | `Start::holds` |

## Contratos preservados

* Mídia: modo inválido é recusado antes da busca. O número do arquivo continua conferido em toda abertura, então um nome que passou a outro arquivo não abre. `delete` conserva a segunda varredura deliberada.
* O nome recebido pelo Mac é o do arquivo aberto. Antes, uma troca entre as duas varreduras podia dar nome diferente.
* Broadcast: receiver registrado de processo que já acabou continua ignorado. Falha de um registrado ou do processo principal volta ao chamador, e a de um declarado em outro processo só é registrada.
* `app_op_choices` relê o registro quando a abertura do armazenamento executou, com êxito ou falha, porque ela sai da autoridade. Sem essa execução não há intervalo entre as duas respostas.
* `refresh_requested` compara os nomes e refaz a lista se diferirem. As concessões são relidas em cada chamada.
* `holds` das vizinhas fica, pois recebe `Permissions` emprestado enquanto `others` está emprestado para escrita.

## Alternativas recusadas

* Guardar o resultado da varredura entre transações. A pasta é a única fonte e muda pelo Finder.
* Ler o registro de escolhas só para alguns códigos de pacote. As constantes pertencem à frente pacotes. Está no handoff.
* Um auxiliar comum para a recusa "interface" em cerca de 20 pontos. Trocaria uma linha por outra e mexeria em várias montagens sem reduzir trabalho.
* `write_refusal` nas quatro recusas montadas no transporte. Ele também registra no log, e hoje essas recusas não registram.

## Evidências

Caso em `tests/reconstrucao/activity_transaction.py`, classe `ActivityTransaction`.

| ID | Método | Red | Observado no Red | Green | Refactor |
|---|---|---|---|---|---|
| R249-ACT1 | test_typed_open | 100942.76GKxu6U | 2 varreduras | 101028.TQTPrlbg | 101251.MYiGdkrv |
| R249-ACT2 | test_kind_parse | 100945.oVSFKmPy | 2 interpretações | 101030.owJGOvwU | 101251.JcF3Lwgm |
| R249-ACT3 | test_shared_name | 100945.Urcz5Pa0 | 8 provedores, 5 buscas | 101031.wrsRNxfb | 101252.mHPWbi8Q |
| R249-ACT4 | test_broadcast_host | 100946.0NdRMZ8o | 12 resoluções para 6 alvos | 101031.yw4bQeJk | 101252.cHkhertT |
| R249-ACT5 | test_app_ops_table | 100925.DughC5jO | 23413 linhas lidas | 101059.vA8zKrBa | 101253.aBdC0ewx |
| R249-ACT6 | test_op_choices | 100927.L7yJ6aZw | 2 leituras | 101100.BQz00NUK | 101253.80ueMyhX |
| R249-ACT7 | test_requested_flags | 100927.LZyBbnhM | 13 alocações | 101032.hwKG5YaD | 101253.CURucKiS |
| R249-ACT8 | test_sender_extras | 100928.Bh09HgNR | 1 cópia | 101032.MGtpDcCb | 101254.qyqoDCbd |
| R249-ACT9 | test_controller_frame | 101220.XJwnJvNb | 6 alocações com 1 controlador, 30 com 5 | 101233.FBZcUhZJ | 101254.PS7ENhgw |
| R249-ACT10 | test_own_permission | 101222.WoOPZpLq | closure repetida em providers.rs | 101234.hLd24XSn | 101255.AFCTIwFZ |

ACT1 a ACT4 tiveram uma primeira execução descartada, em que a montagem não compilou. ACT5 e ACT6 também precisaram ajustar a montagem depois do Green, em 101032.1QdkZZ1K e 101032.BhXGLaqR, sem mudar o esperado. O Red de ACT10 foi obtido repondo por um instante só a closure de `providers.rs`, depois de as seis já estarem trocadas. Ele mostra que o controle acusa a repetição, não o estado original dos seis arquivos.

`open_shared` mudou de tipo, então o stub dela em `activity_owners.test_shared_failure` e `activity_session.test_buffers` devolve também o nome. As expectativas não mudaram. A primeira posição de `app_op_choices` quebrou a montagem de `document_grants.test_refresh` e `owner_access.test_refresh` (101114.BNV4Q7fQ, 101115.iJpewahb). O método foi movido para junto de `refresh_all_files` e os dois passaram sem tocar neles (101239.OXzUCPWf, 101133.KXbfuaJE).

## Limites e reversão

Cargo, integração, diferencial e M00 não foram executados. `Media::name` só tem uso no teste legado e ficou sob `cfg(test)`. Cada grupo reverte sozinho, exceto o de arquivos compartilhados, que depende de `open_named`.
