# AET-165 · Leituras comuns e falha do observador

Base 24b45efe. A [matriz de inspeção](gates.md) distingue observar do pedido elegível. Em `android/health/mod.rs`, `HostService::run` entrega um Parcel a `Health::answer` ou `Observed::answer`. `Health::dispatch` monta outro Writer e copia o resultado para o primeiro, inclusive para uma palavra de versão. Apenas a resposta final é enviada. `info::{write_info,write_battery_data}` escrevem tamanhos relativos ao início de cada parcelable. É possível compor status e valor diretamente desde que nenhuma exceção receba prefixo de sucesso nem resto de dados. Manter PING e INTERFACE independentes da gramática de chamadas ordinárias. O tamanho do prefixo é múltiplo de quatro. Nem registrar callback nem consumir `event_source` para consultar a versão.

`Observed::update` amostra a conclusão da operação, nunca o caminho de leitura. A soma não verificada de geração permite que um limite diagnóstico cause pânico ou reutilize a época zero. Improvável no mundo físico. Testar por injeção local no limite de u64, sem esperar 2⁶⁴ aberturas. A interrupção deve atingir apenas novas publicações, como no dono de suspensão. `snapshot` conserva o último relato representável. A autoridade do Trim permanece nos campos reais do dono mesmo após essa perda.

## Plano antes da alteração

- R165-COST5. Contar alocações na resposta de serviço por código, sem contar preparo de entrada nem asserções. Uma alocação inicial por resposta não vazia. Controlar sucesso, presença, tamanho relativo, interface, versão, bateria ausente, carga, exceção e token inválido. Mesmos bytes e contagens com e sem observador. Nenhum recurso de notificação ou relato novo.
- R165-COST6. Exercitar a última geração válida e transição seguinte com callbacks reais do serviço e pares simulados. Duas aquisições e dois descartes. Nenhuma geração voltando a zero, publicação adicional ou falha do serviço. Confirmar Trim recusado durante uso e ausência de memória retida após a saída.

Pilotos derivados de health_cost com Binder e codec efetivos e dublês de energia e callbacks. Nenhuma mudança de ABI, política, configuração ou concessão de log. Reverter se houver alteração de bytes ou perda de chamada. As contagens não estimam latência. O custo integrado permanece na matriz R165-09.
## Evidência

29/12/2026, macOS 27 arm64, rustc 1.100.1. Um seletor por `python3 -B -m unittest tests.reconstrucao.health_reply.HealthReply.test_reply`, repetir com `test_exhaustion`. Prefixo run-20261229-.

| Caso | Red 1 | Green 0 | Refactor 0 |
| --- | --- | --- | --- |
| COST5 | 003533.fllBEOe4 | 003612.VvsKRlCL | 003624.8GSdwAjZ |
| COST6 | 003551.PG3ZB5tc | 003614.WEodjLYu | 003629.Ldogn8u0 |

A sequência de alocações iniciais caiu de 0, 1, 2, 2, 1, 1, 2, 2, 2, 2, 1, 1, 1 para zero em PING e uma por resposta restante. São seis alocações e cópias evitadas nos 13 cenários de cada modo. A contagem não mede realocações internas. Nenhuma chamada abriu uma notificação. Os dois modos produziram os mesmos bytes. O controle de esgotamento primeiro reproduziu o pânico em 003537.tM2T84Iq. O Red da tabela incluiu também compartilhamento após o limite. Ao final ambas as notificações foram descartadas, três clientes saíram e o histórico terminou na geração máxima liberada, sem publicar informações de geração inválida. O relato não é uma medida em tempo real após perda de observação.

Controles anteriores da campanha repetidos. COST1 003630.gf3MOhK1, COST2 003631.JLaTjwkj, COST3 003632.PxmqMQSi e PUBLISH 003633.m4oT7qmn passaram. Sem executar legado ou bateria.
