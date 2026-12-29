# AET-249 · Espera de rede compartilhada

Base 93520ed5. Continuação do diagnóstico JBR5 em [jobs e broadcasts](tdd_jobs_broadcasts.md). O ciclo de `activity/authority.rs` executa `tell_network_callbacks` antes de `attend_jobs` e toma emprestado `network_signal` ao preparar a espera. A primeira demanda pode aparecer depois da única chance de abrir o descritor. O retorno com fila vazia não comunica a última saída. `RouteChanges::watch` é dono de um único socket não bloqueante e `news` drena eventos filtrados. `host_link` chega a `inet::outgoing` e ao resolvedor. Instalar antes de amostrar cobre a janela de perda. Não mover a entrega dos callbacks para depois dos jobs.

| Piloto em `tests.reconstrucao.jobs_broadcasts.JobsBroadcasts` | Critério |
| --- | --- |
| R249-JBR5 test_network | Nenhuma demanda ou latência futura não abre. Observar não abre. Primeiro turno pronto abre antes da consulta, partilha, último cancelamento fecha no mesmo turno. Reativar e drenar. |
| R249-JBR6 test_shared | Mensageiro elegível mantém a fonte após o job. Incompatível e sem mensageiro não a mantêm. Após release, nenhum resíduo nem reabertura. Uma atualização por notícia. |
| R249-JBR7 test_retry | Erro ao abrir, sem sinal falso. Uma nova tentativa no turno seguinte, ler depois da inscrição. Cancelamento após falha não deve criar uma fonte. |
| R249-JBR8 test_backoff | Job expira e a vinculação falha. Só resta latência futura. Liberar antes de aguardar. |

Métodos reais de Networks e Facades e ordem de ActivityAuthority, com relógio fixo, arquivo do piloto em lugar de PF_ROUTE e contadores locais de posse, abertura e consulta. Não equivale a uma prova Android ou a emitir snapshots de Gate. Reverter nas duas pontas se houver perda de callback, espera antecipada ou retenção. Sem mudança de concessão, protocolo ou política de agendamento. Sem configuração nova.
R249-JBR9 `test_register`. Executar também `Networks::register` com o leitor, escritor, capacidades e objetos Binder reais. Recusa por pacote e pedido sem mensageiro não precisam de rota. O primeiro callback deve receber o retrato depois de assinar sem consulta duplicada. Verificar uma única captura inicial, notícias repetidas sem notificação extra e perdas. Manter intacto o tratamento de consultas explícitas.
R249-JBR10 `test_payload` e JBR11 `test_addresses`. A entrega para N ouvintes da mesma rede prepara hoje propriedades e capacidades N vezes inclusive quando descarta os campos. `Current::link_properties` também aloca zeros por endereço. Medir a quantidade de montagens usando os serializadores originais com contadores no piloto. Esperar uma montagem por campo usado no turno e zero para perda e silêncio. Confirmar códigos, destino, id e conteúdo binário por destinatário em 8 solicitações e após troca de rede. Para endereços mistos, controlar tamanho, octetos e alocações iniciais, separando os crescimentos do Writer. Escopo local ao turno, sem reter bytes entre mudanças nem compartilhar identidade de pedido.
## Resultados em macOS 27.0 arm64, rustc 1.100.1

Comando por seletor `evidence-run /bin/sh -c 'umask "$1" && shift && exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.jobs_broadcasts.JobsBroadcasts.test_NOME`. Para 10 e 11 usar `network_payload.NetworkPayload` em lugar de `jobs_broadcasts.JobsBroadcasts`. IDs com prefixo local `run-20261228-`. [Grafo de chamadas, decisões e limites](revisao_network_follow.md).

| JBR | Red (1) | Green (0) | Refactor final (0) | Resultado observado |
| --- | --- | --- | --- | --- |
| 5 | 233705.2GEQLqH5 | 233752.NhAPTiHK | 234321.IP0wXdjK | Primeiro turno sem descritor e retenção após saída corrigidos. Uma abertura para dois jobs, segunda na reativação, saldo zero após drenagem. |
| 6 | 233708.lYIMZXSD | 233752.cBZOR3oi | 234321.8pxK9vUP | Abertura partilhada, uma consulta inicial e uma por notícia injetada. Morte do último mensageiro e encerramento explícito sem retenção. |
| 7 | 233708.JIE96SKq | 233753.E7HrSOfh | 234322.hDvKIIZe | Uma tentativa por ciclo interessado, inclusive após erro. Zero tentativas no cancelamento seguinte. |
| 8 | 233709.jPPHQrUk | 233753.QqgwAyxH | 234322.cRwfDhHA | Ao adiar o job, uma fonte viva caiu para zero antes de esperar. |
| 9 | 233907.OGCb1Olj | 233917.oyghz9hm | 234323.8nBNRTgx | Pedido sem mensageiro seguido de um elegível passou de três consultas a uma. Códigos 2, 7, 4. |
| 10 | 234223.6zR9LryC | 234254.BjBqIDyQ | 234324.3tW0gTfc | Oito ouvintes. Montagens de capacidades e propriedades caíram de (8,8) para (1,1) na chegada e volta, (0,1) na mudança e (0,0) na perda. Silêncio sem emissão. Mensagem de cada destino comparada com composição independente, usando os mesmos codecs. |
| 11 | 234225.uT8VkEl5 | 234255.bUrILLgK | 234324.P6ZNM7Rl | De 2 a 64 endereços mistos, 584 e 15836 bytes nos dois estados do código. Alocações iniciais de 3 e 65 para 1 e 1, fora crescimentos. |

Antes do Red de 9 houve falhas de montagem por escape de linha, colisão de constante e construção de Capabilities em 233847.GSOJGc3s, 233851.xXVCcH0N e 233900.vBZOmPzV. Corrigida a montagem. Rustfmt em 233759.rFGg1kQ7 apontou diferenças também preexistentes em jobs. Aplicado a connectivity em 234316.C2ic2bTE, sem reformatar o legado de jobs.

Primeira repetição após unificar a leitura de capacidades em JBR1–9, todos com saída 0 em ordem. 233959.kahfokGX, 234002.aqnsKYaY, 234002.fAIBg6kF, 234003.3ufUnqiW, 234004.IQfoj8GN, 234005.U3COPYk8, 234006.0hlx09qj, 234007.TWTGcpX6, 234007.GK9QyU0i. Última repetição de JBR1–4 após integrar o envio com campos locais em 234317.Tlzvaqsx, 234319.qQXQed9u, 234319.iegnxA5z e 234320.i8m291oO, todas com saída 0. Sem bateria global.
