# AET-249 · Filas de Jobs e broadcasts

Plano em 45693345. [Revisão](revisao_jobs_broadcasts.md). Comando por caso `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.jobs_broadcasts.JobsBroadcasts.test_NOME`. Pilotos isolados, rustc edition 2024, sem Cargo. Usar métodos reais de consulta, fechamento, transporte de broadcast, serialização de Intent, confirmação e expiração. Dublês de agendamento, envio, posse e estado do processo. Contadores de System fora da criação dos dados sintéticos. Reverter o trecho se falhar identidade do callback, autorização, precedência de erro ou ordem da fila.

| ID | Método | Controle |
| --- | --- | --- |
| R249-JBR1 | test_pending | 33 espaços, ordem por primeira aparição, namespace nulo, cancelado ausente, em execução presente, consulta filtrada vazia e positiva. Teto de três alocações iniciais no conjunto. |
| R249-JBR2 | test_callback | Uma localização por callback emitido, sem reviver cancelado, sem liberar sucessor por aviso atrasado. Manter segurança para run nunca emitido e outro job. |
| R249-JBR3 | test_confirmed | Custo de preparação equivalente ao envio direto mais fila pré-reservada. Bytes e offsets idênticos, espera, confirmação inválida, entrega seguinte, resultado final e liberação. |
| R249-JBR4 | test_timeout | Mover o nome vencido para late já reservado, sem alocações. Preservar mínimo, crédito de resposta atrasada e remoção por morte. |
| R249-JBR5 | test_network | Apenas montagem diagnóstica. Usar a ordem do ciclo em authority.rs, follow e tell reais, descritor privado em lugar de RouteChanges. Sem executar ou alterar inscrição nesta etapa. |

## Resultado em 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171). Prefixo dos diretórios privados `run-20261228-`. Todos os Red da tabela saíram com 1 por asserção e os Green e Refactor saíram com 0, um teste por execução.

| Caso | Red | Green | Refactor | Evidência |
| --- | --- | --- | --- | --- |
| JBR1 | 233338.z9UNPWll | 233416.NsmfmxFl | 233458.6LwvjWe9 | 35 alocações iniciais na consulta de 33 namespaces, depois no máximo três. Não inclui realocações no teto. |
| JBR2 | 233340.RSEfN2Kd | 233419.iwlFrwVk | 233500.sqGKkl9e | Oito buscas de run para quatro confirmações, depois quatro. Cancelamento, reprogramação por falha, fim sem trabalho e mensagem tardia. |
| JBR3 | 233329.YmYtZXpt | 233420.XYWbZsZv | 233502.g3VG7RYX | Nove alocações e cinco realocações contra quatro e cinco no envio direto. Depois igualdade de custo, bytes, offsets e ordem dos confirmados no cenário registrado. |
| JBR4 | 233341.kS9HQ3F7 | 233430.KINjqlAe | 233502.Z0UEWdPU | Três alocações iniciais, incluindo inicialização de stderr. Depois nenhuma alocação na região com stderr inicializado e espaço de late reservado. |

A primeira montagem de Jobs em `233328.oHARIyRP` falhou por colisão de nome do construtor do dublê e da entrada run. Renomeado apenas o construtor. No primeiro Green de JBR4, `233420.t7SdCE9v`, restou uma alocação na primeira escrita em stderr. Uma mensagem antes de measured isolou a inicialização. Não contar a diferença de três como economia integral de produto. A mudança elimina a lista temporária e o clone do nome. Mantida a asserção de custo zero na região e os controles de conteúdo. Sem medição de tempo ou dos descritores reais de produção.

Alterados job_request, end_job e job_callback com end_running_job para a posição validada. Alterados schedule_receiver, advance_broadcasts e attend_broadcasts com receiver_parcel para escrita emprestada. Removida a derivação Clone de Results. Sem edição de attend_jobs neste corte. O diagnóstico JBR5 foi entregue ao coordenador antes de qualquer execução. Sem Cargo, diferencial, legado, bateria ou alteração de casos centrais.

RTK via daily para revisão, status e dimensões da mudança. Context Mode para buscar a árvore, enumerar métodos e dependências. Conferência direta de corpos completos, saídas focais curtas e tag oficial do Android. A sincronização do índice é central, sem projetar economia de uma sessão sobre leituras ou medições locais.

Continuação na mesma onda. [JBR5 a JBR11](tdd_network_follow.md) concluíram a prova e a correção de attend_jobs e da fonte de eventos compartilhada.
