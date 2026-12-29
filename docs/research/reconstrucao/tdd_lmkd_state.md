# AET-249 · Propriedades, mensagens e vida do LMKD

Base 82643d44. [Revisão anterior do laço](tdd_lmkd_poll.md). Nenhuma mudança de orçamento, prioridade, autenticação ou mecanismo de encerramento. Pilotos locais em `tests.reconstrucao.lmkd_state.LmkdState`, cada um em processo Rust separado. Usar contadores de alocações no intervalo e dados de processo exclusivamente simulados.

| Seletor | Critério sobre os módulos reais |
| --- | --- |
| R249-LMK4 test_settings | Sete leituras com seis overrides válidos, treze sem nenhum, fallback por valor ausente ou inválido. Zero alocações de nomes. Manter log_stats independente e releitura na atualização. |
| R249-LMK5 test_requests | Zero vetores intermediários nas mensagens de 52 bytes ou menos. Ignorar cauda de menos de uma palavra. Controles de sinal, evento, cardinalidade e campos inválidos. |
| R249-LMK6 test_responses | Respostas fixas sem alocar, estatística montada em uma reserva. Conferir big endian, tamanhos, truncamento e sentinelas. |
| R249-LMK7 test_registry | Evitar segunda busca em update/remove e não avançar relógio de desempate para cliente recusado. Uma checagem de vida por atualização existente. Preservar primeiro UID, reentrada após saída, ausência, remoção e recusa. |
| R249-LMK8 test_watchdog | Soltar a captura do registro após a saída do dono sem esperar o timeout ocioso. Usar sincronização com a entrada na espera, limite independente, callback sem processo real. Repetir timeout ocupado, cancelar e encerrar. |
| R249-LMK9 test_subscriptions | Não codificar estatística sem cliente interessado. Com clientes, montar uma vez por evento, reavaliar a lista após erro de envio. |

`Settings::load` chega a `Service::property` e pode envolver contexto, permissão pela autoridade e leitura das áreas. As respostas passam por reply e por drop_client, que altera os destinatários do próximo evento. Watchdog::with_timeout captura Arc de Shared e acorda a cada dois segundos mesmo ocioso. Planejar saída explícita sem manter o mutex durante o callback e sem bloquear a autoridade na função de recuperação. Reverter a unidade se mudar entrega, política, validade de processo ou ordem de recusa.
R249-LMK10 `test_initial`. A montagem de Service em `serve` calcula configurações sem fonte e as sobrescreve antes da primeira consulta. Instrumentar o carregador real. Exigir uma única carga com ou sem áreas, sem antecipar a leitura de boot e mantendo uma autorização por acesso. Recusar uma propriedade prioritária e observar fallback autorizado. Não compartilhar decisões com UPDATE_PROPERTIES.
## Resultados

macOS 27.0 arm64, rustc 1.100.1. `evidence-run /bin/sh -c 'umask "$1" && shift && exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.lmkd_state.LmkdState.test_NOME`. Primeiras rodadas com nice 12. Prefixo dos recibos `run-20261228-`. [Revisão nominal](revisao_lmkd_state.md).

| LMK | Red, saída 1 | Green, saída 0 | Refactor, saída 0 | Observado |
| --- | --- | --- | --- | --- |
| 4 | 235156.twXw5i0O | 235322.LUkQELjw | 235744.L16vTPL0 | Treze leituras caem para sete com precedência válida, onze no cenário misto. Sem valores continuam treze e a montagem de nomes passa de 12 alocações e 5 crescimentos a 0 e 0. |
| 5 | 235157.LSHrdKXj | 235324.F9DAE1Qy | 235746.KXBtsOxu | Consulta, prioridades e metas caíram de 1,2,2 para 0,1,1 alocações. |
| 6 | 235157.cXOfMLsr | 235324.02JpWVQH | 235747.0ao4tqjF | Quatro respostas fixas de quatro a zero alocações. Estatísticas de duas e seis crescimentos para uma sem crescimento. |
| 7 | 235158.U9ClgVbC | 235325.AJAV2919 | 235747.1cWUOGU6 | Cliente não autorizado não avança mais o relógio de 1 para 2. Três verificações de identidade nas três atualizações presentes. Uso de Entry comprovado por leitura. |
| 8 | 235233.Oe0vmq9Q | 235344.ob0PVml2 | 235748.9lBTCSZR | Captura retida por mais de 2 s com prazo artificial de 20 s. Após mudança, liberação dentro da janela. Dois avisos durante trabalho e repouso após saída. |
| 9 | 235237.tilV2TYR | 235325.Pp8mHVhu | 235749.OXe5grdw | Codificações de estatística sem clientes, inscrição só de término, ambas e desabilitada de 1,1,1,0 para 0,0,1,0. A falha de envio retira um destinatário antes do próximo evento. |
| 10 | 235605.bBVccozS | 235626.nGzioZzF | 235751.LRKkwoh3 | Duas aberturas com e sem áreas de 4 cargas a 2. Nove verificações, oito leituras permitidas, um boot. |

Falhas de montagem anteriores ao Red 4–7 por imports no escopo errado, 235143.LXfOkOvD, 235144.oqCqNejv, 235144.gxIK98mY e 235145.rUqWrymt. Em 10, delimitador de extração e comentário sem item, 235519.hXzT9SSK e 235538.fRLJAoRT. Sem contar como Red comportamental. Primeira repetição 1–9 passou em 235426.h0LyJTHh, 235428.pFSatbl4, 235429.uqoTMaKQ, 235430.wwkFlurx, 235430.Ai9X2ejW, 235431.wIi9HZsu, 235431.nKXsHS4d, 235432.o3w8ug36 e 235433.zQcY9frW. Rustfmt 235426.y4CPVEfj indicou duas diferenças, aplicadas em 235438.OwvZ2FCG. Ajuste final de mod.rs em 235651.YfBKzEFq. LMK1–3 repetidos em 235657.39iMxWFg, 235715.NMWh9ASP e 235738.9nnVLCpb, saída zero. Sem sinais reais, sem suíte diferencial e sem M00.
