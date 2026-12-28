# AET-165 · Decisão de instrumentação na composição

Base f843702d, macOS 27.0 arm64, rustc 1.100.1. [Custos por camada](revisao_gate_overhead.md). [Autorização do worker](tdd_gate_trace.md). Rodar somente os casos novos individuais pelo seletor de unittest com evidence-run.

## Plano antes do produto

Em activity.rs 569–584 e 619–622 a seleção de Full filtra flags de laboratório, configura o adaptador e atribui Decisions.trace. A mesma decisão chega por Evaluator::prepare a Domain::prepare. O domínio percorre o ambiente para compor o comando e outra vez para descobrir trace. Supervisor::new de artd faz o mesmo e cinco preparações de Service fazem uma pesquisa adicional para stop_sample. Com Health solicitado há outra pesquisa em Session::configure na concessão do arquivo ao comando final. Com uma decisão tipada já disponível, conservar a última conferência apenas para o worker efetivamente observado e evitar que uma variável isolada conceda um arquivo.

- R165-PLAN1. Contar procuras extras em domínio, artd e nos cinco serviços com cópia obrigatória do ambiente fora da conta. Verificar o caminho tipado do supervisor até o destino. Exigir zero consultas de seleção quando a observação foi recusada. O transporte de variáveis ainda precisa manter inclusões e remoções.
- R165-PLAN2. Exercitar a chamada de configure para Health com autorização e flag independentes. Nem uma flag isolada nem uma autorização sem a flag do comando final podem conceder acesso. Na dupla confirmação abrir exatamente uma vez. Falha de diagnóstico não pode impedir o worker de operar.
- R165-PLAN3. Um serviço pendente não guarda uma cópia adicional do caminho da amostra de saída. Só transferir a posse depois de validar o marcador, obter os recursos, criar o processo e publicar o PID. Os cinco papéis anteriores permanecem os únicos elegíveis. Conferir a saída e a amostra de uma instância ativada e a rejeição de um pedido de outro papel. Sem nova configuração do Settings. Reversão no domínio e nas concessões sem alterar o protocolo de controle ou o diário.

## Resultado e decisões

A decisão única do pedido de logs completos segue em Domain, Session e Supervisor::with_trace. A cópia explícita das variáveis para cada comando permanece. Em Health a autorização tipada precede qualquer leitura de ambiente. Se o comando final não tiver a flag exata, ele não recebe o diário mesmo com a sessão autorizada. A saída de erro também é consultiva se o diário não abre. A contraprova com flag isolada foi uma inconsistência injetada localmente, sem demonstração de que o convidado pudesse criá-la em sessão real.

Service::profile mantém a associação estática entre papel, comando, flags e marcador. Service::command aplica variáveis e remoções apenas ao filho correto, seleciona APEX no provedor e configura o Manager isolado. Em prepare, manter o caminho já possuído pelo estado Pending. O dado de amostragem só é transferido em advance após sucesso, reutilizando o PathBuf. manager_grants continua rejeitando papéis diferentes do Manager antes de manager_endpoints transferir notificação, endereço e propriedades. O monitor consome resultados de trás para frente para não aplicar o mesmo evento a um participante trocado por swap_remove. Drop do Broker coleta os serviços antes da autoridade. Em supervise os três canais têm threads distintas, com join e precedência do resultado do monitor. [Supervisores](revisao_managed.md). Não alterar o prazo do controle em nome da otimização.

Reprodução com prefixo run-20261228-, Python 3.11.6, [seletor](../../../tests/reconstrucao/trace_decision.py) exato por caso. A fixture extrai prepare, advance e o ramo de concessão, com substitutos de transporte, arquivo, emissão de amostra e filho /usr/bin/true. As contagens de domínio e artd contam expressões de seleção no fonte. A das buscas dos cinco serviços e da concessão Health instrumenta a execução. Nenhuma duração da sessão foi inferida.

| Caso | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R165-PLAN1 | test_plan | 200739.D8xDEZze | 200804.FDWshhsl | 200916.WK8agHF2 |
| R165-PLAN2 | test_grant | 200742.vFYM4p24 | 200805.C725Mygs | 200918.SwMniw46 |
| R165-PLAN3 | test_activation | 200715.tugWqBRP | 200806.Cyvbldvy | 200919.0sulPYUG |

O primeiro piloto abortou antes da medição em 200714.vfmvyJUL porque o par do socket havia caído antes da configuração do prazo. Corrigido o ciclo de vida da fixture. O primeiro Red de PLAN2 em 200715.HRGBb5if parou na primeira ausência de autorização. A versão completa recolhe as 16 combinações antes da asserção. PLAN1 passou de 1+1 buscas sintáticas e 5 dinâmicas para zero, PLAN2 não abre o arquivo fora da combinação admitida e PLAN3 mede 12 ativações com recusa inicial, caminho ausente na dormência e consumo da amostra exatamente uma vez para os cinco papéis observados. R165-WORKER 200919.G2X0Oo8P, saída zero. Rustfmt 200915.n9T1sC15 alterou formatação no bloco legado de binder_grants, reposto byte por byte da base antes do controle de integridade.
