# AET-249 · Ciclo e custo de serviços da aplicação

Plano antes da alteração em `40648878`. [Revisão, AOSP e limites](revisao_authority_services.md). Cada seletor novo de `tests.reconstrucao.authority_services.AuthorityServices` usa `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.authority_services.AuthorityServices.test_NOME`. rustc edition 2024, um piloto privado por vez. Extração da máquina real, Intent e Binder reais, dublês para catálogo, entrega, processo, avisos e callbacks. Contadores de alocações e realocações do processo de teste com System em uma thread, excluindo montagem.

| Caso | Alvo |
| --- | --- |
| R249-SRV1 test_schedule | Zero alocações nas guardas sem envio, CREATE e BIND únicos por demanda, outro filtro e liberação compartilhada. |
| R249-SRV2 test_publish | Zero temporários para titulares internos com capacidade já reservada. Ordem, recusa da watch, repetição, publicação nula e cliente App posterior. |
| R249-SRV3 test_refusal | Recusa da primeira watch e 513ª conexão sem nova ficha residual, preservar START preexistente, contagem e próximo token. |
| R249-SRV4 test_passive | Dois clientes passivos. Último sai ou morre, nenhum despertar ou STOP. Token novo no retorno e retenção enquanto iniciado. |
| R249-SRV5 test_restart | Zero alocações na saída não relacionada. Descartar publicação antiga, preservar token e reentrega, apenas uma recriação após prazo. |

Restauração pelo recorte de serviços se ordem, posse ou falhas divergirem. Não mudar referências do titular nem a política de envio.

## Resultado focal em 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171). Logs privados com prefixo `run-20261228-`. Cada Red retornou 1 pela asserção indicada. Cada Green e Refactor retornou 0, exatamente um caso por processo. No primeiro Red havia também avisos de visibilidade do dublê, corrigidos no piloto sem alterar as asserções.

| SRV | Red | Green | Refactor | Observado |
| --- | --- | --- | --- | --- |
| 1 | 230733.DCAII14M | 230824.ykG18Rfn | 230839.veVLIf17 | Quatro chamadas de guarda, cinco alocações para zero, sem realocações. A repetição já não enviava BIND adicional. |
| 2 | 230746.xai1cTiX | 230826.Be2mRpK6 | 230841.HHCHLqrV | Duas alocações para zero na publicação de três clientes internos. Nenhuma realocação. |
| 3 | 230748.PzSXM5qt | 230826.i8FbQ6BP | 230841.lAPegMPl | Após watch recusada, limite excedido e stop, a sequência de uso, quantidade e uso passou de (true,3,true) a (false,1,false). |
| 4 | 230749.z15P1i7D | 230827.KI77Y4Cq | 230842.JKXGArSX | Red falhou na saída explícita antes de alcançar morte. Green e Refactor cobriram as duas saídas, token seguinte e preservação de START. |
| 5 | 230750.GRcK7C7X | 230827.kOaxPOrz | 230844.UbWX3MEl | Duas alocações para zero no término alheio, sem realocações, recriação com mesmo token e segunda entrega. |

`process_of` empresta o nome. `reach_process` e `unbind` mantêm cópia antes da mutação da autoridade. `bring_up`, `send_arguments` e `request_binding` só copiam depois das guardas. `process_ended` verifica running antes de comparar sem alocar. `bring_down_if_unused` aproveita o nome do registro já removido e só clona o padrão quando precisa enviar STOP. `bind_service` e `publish_service` notificam com referências. Esta última procura o token uma vez e apenas hold altera a tabela separada antes da publicação.

`bind_own` distingue criação pelo índice de append de retrieve. `discard_idle` recusa retirar ficha com execução, START, prazo, trabalho, aviso ou qualquer filtro em uso ou publicado. `after_disconnect` centraliza a decisão após `unbind_service` e `service_binder_died`. Uma conexão já inserida antes de uma falha de envio continua pertencendo ao ciclo vigente. Não há rollback de envios incertos, antecipação do limite sobre ensure_process ou alteração de watch e forget. A ficha deixa de prender a sessão após a última saída passiva, a próxima solicitação recebe novo token e issued não retrocede. Nenhuma dedução de encerramento físico de processo a partir do dublê. Não foi medida latência real nem executado diferencial ou bateria.

RTK via daily para revisão, estado e tamanho do diff. Context Mode para retomada, consultas por caminho, enumeração dos métodos e recortes do diff. Leituras diretas conferiram os trechos exatos e resultados curtos. O índice estava em 40648878 e a tabela de casos apareceu desatualizada, conferida diretamente. Sincronização e registro centrais pelo coordenador. Sem atribuir a estatística cumulativa de compressão a estes pilotos.
