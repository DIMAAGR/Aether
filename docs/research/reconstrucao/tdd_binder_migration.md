# AET-248 · Transferência da composição Binder

## Plano antes do corte

O [grafo](plano_binder_domain.md) e o [controle de rotas](tdd_module_identity.md) separam nome lógico, localização e custo. Em 3d393b00 as oito origens continuam no mesmo diretório. A fronteira de autorização, o mapa das funções, a posse e as chamadas indiretas permanecem os da revisão. Nenhum código convidado, socket real, processo de serviço ou teste antigo será acionado pelos pilotos.

Os seletores R248-BDM1 a 5 ficam em tests.reconstrucao.binder_migration.BinderMigration.

1. test_transfer exige fachadas únicas, impls segregados com visibilidade mínima, seis folhas preservadas durante o corte, sufixos originais íntegros incluindo auxiliares e bloqueio de uma segunda origem. Os números correspondem aos bytes antes da mudança. Para não congelar alterações futuras de produção, a comparação integral de folhas fica separada dos controles permanentes.
2. test_lists usa nomes históricos do TSV e um caso da campanha. compare_lists recebe quatro caminhos de stdout em ordem normal anterior, ignorados anteriores, normal novo e ignorados novos. Confrontar listas completas da biblioteca com keystore, dentro do prefixo inteiro, sem executar casos. Há uma função de presenter diretamente no módulo e seis sob tests. Os ignorados de artd e direct devem permanecer na lista separada. Recusar lista vazia, perda, nome diferente, duplicata, caso indevido e mudança de ignore. Identidade do binário e captura ficam com o responsável pelo Cargo.
3. test_launch exercita layout e transferência do impl Domain com endpoints contados e saída falsa. Observar exatamente um servidor por papel, ordem, LMKD reserva, concessão do gerente, tracer, spawn, soltura do comando, falha durante envio e ausência de PID antecipado.
4. test_monitor usa o impl do Broker com poll e tarefas simulados. Controlar interrupção, índice após remoção, pedido terminal com serviços pendentes, falha de monitor e junções, destruição dos serviços antes da autoridade.
5. test_direct controla oito participantes, dois pares adicionais para o gerente, notificações, silêncio, ausência de tela ou gerente e rejeição de falha intermediária. Testar a construção com dados inertes. Não alterar a supervisão do display ou a duração do avaliador.

Os controles novos de sequência requerem os novos módulos para detectar a falta da divisão antes de exercitar o conteúdo. A execução em lote e a baseline ficam fora deste corte. Em falha, reverter em conjunto as origens e a montagem das provas novas conforme o plano. Sem nova configuração ou operação de Settings.

## Corte e integridade

Na revisão d2043649 confirmei a paridade dos oito arquivos de produção com a revisão de planejamento. O índice local foi sincronizado pela coordenação após divergência de revisão. Refiz a consulta específica após o sync. Usei RTK para revisão e estado, Context Mode para pesquisa e processamento dos arquivos, hashes e recibos, conferência direta dos pontos de corte para editar e evidence-run para provas sem filtragem. As evidências abaixo têm prefixo run-20261229-. A nota anterior de mediação AET-249, de nome semelhante, foi restaurada integralmente após conferir os 14.077 bytes de HEAD e do índice. O registro desta intervenção está apenas aqui.

A fachada mantém os tipos e canais. Domain::prepare e Domain::launch passam a participants.rs. Broker::supervise, monitor e Drop ficam em broker.rs. Direct::prepare e Direct::supervise ficam em direct/participants.rs. Os três métodos chamados por activity usam pub(in super::super) e os dois métodos de Direct usam pub(super). O restante da visibilidade, os campos e a ordem de descarte permanecem nos limites anteriores. Nenhum método de produção ganhou trabalho ou perdeu verificações. As duas ocorrências LMKD têm semânticas diferentes. A segunda reserva um canal sem dar partida em outro serviço. Continuam distintas as entregas por participante e as validações adjacentes.

O controle de transferência 033853.zNh9gwhB comparou diretamente com d2043649 os bytes completos de artd, grants, services, child_sample, installer e managed, e os sufixos completos desde cfg(test) de binder_domain e direct_domain (2.218 e 9.523 bytes). Os três grupos de impls conferiram byte a byte normalizando só a visibilidade alterada. O verificador `python3 tools/architecture/inventory.py check tools/architecture/legacy.json` saiu 0 em 034003.34dDbxBO. Não houve recaptura do inventário. O controle BDM1 verifica as regiões históricas por tamanho e digest preservando a possibilidade de acrescentar casos depois.

## BD3 · Confirmação de identidade pelo compilador

A coordenação gerou o catálogo em ambas as árvores com `env CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 nice -n 15 cargo test --offline --locked --features keystore --lib --no-run -j1 --message-format=json`. Para cada binário confirmado, capturou o SHA-256 e os stdout de `--list --format terse` e `--ignored --list --format terse`.

| Estado | Compilação | SHA-256 do executável | Todas | Ignoradas |
| --- | --- | --- | --- | --- |
| Anterior | 033515.ipSBFBgv | 033613.ZCWAcFU6 · 99f52acfb1e6c1b8a261f191b3f1b587cf7353a1a10607557eb0cb24e12cff29 | 033613.fctQMdsH | 033614.XrvjAIx0 |
| Após corte | 034026.Hh3ePqvB | 034117.Wei5Q8fC · b390b4a7bc9e10733e5ae2c0b580b7842a78cfeb682ac22d39760f1ee3a338b0 | 034117.Xkdx0ebO | 034117.COIiIRqE |

A comparação 034124.CNT1xNOC aplicou compare_lists aos quatro stdout reais e obteve (40, 2). Todos os 29 nomes históricos da migração, dez de angle e presenter e o caso de reconstrucao_stop ocorreram uma vez. Os dois ignorados continuaram sendo os mesmos. A comparação adicional dos multiconjuntos da biblioteca inteira produziu 1.521 linhas por versão e 22 ignoradas por versão, sem remoções ou acréscimos. É evidência de compilação e seleção da biblioteca com keystore. Nenhum caso legado foi executado e não se infere equivalência de outros conjuntos de features.

## BD4 · Pilotos focais e limites

Em macOS 27.0, Python 3.11.6 e rustc 1.100.1, um seletor por chamada via `evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.binder_migration.BinderMigration.test_SUFFIX`, umask 077 restaurado, sem Cargo nos pilotos. Cada Red saiu 1. Cada Green e repetição saiu 0 com um teste reportado.

| ID | Sufixo | Red | Green | Refactor |
| --- | --- | --- | --- | --- |
| R248-BDM1 | transfer | 033558.zGm4v48E | 033836.Ei8idzgY | 033928.0QhJ7vPF |
| R248-BDM2 | lists | 033558.dacY2Vuc | 033608.ebhvX50z | 033929.angfW4PC |
| R248-BDM3 | launch | 033751.wcvmTpH9 | 033911.7MwSqaLI | 033929.1zglFbBQ |
| R248-BDM4 | monitor | 033751.rLvaXG3q | 033919.TKz5qobC | 033930.jfdGnbOb |
| R248-BDM5 | direct | 033751.vAyMdfV9 | 033912.BehYZiLx | 033931.xRlbAoux |

A primeira recusa foi a persistência da origem. A segunda foi a ausência do comparador. As outras três verificaram a ausência da separação antes de compilar. São Red de estrutura. A sequência do código antigo não foi classificada como falha. Em monitor o primeiro ensaio após o corte 033912.CmeUSdMr falhou E0433 porque o binário privado não tem dois pais. O extrator passou a retirar somente a visibilidade de supervise, conferida à parte por BDM1. A refatoração concentrou a localização dos três impls.

* launch usa o laço real desde a reserva dos clientes e a função roles. Com todos os perfis opcionais disponíveis no dublê, comprovou 13 e 15 servidores, 25 e 29 pares nessa região, uma concessão ao gerente, uma seleção de perfil LMKD, trace antes de spawn e PID após a última transferência. A falha no sexto envio preservou BrokenPipe e impediu o PID. Não simula a recepção inicial de descritores nem mede syscalls ou duração.
* monitor simulou interrupção, remoções inversas e reapresentação dos descritores restantes. Verificou a recusa com serviços pendentes e a limpeza antes da autoridade. O erro do monitor tem precedência sobre erros retornados pelas tarefas. Falha da junção de artd sai pelo operador de propagação antes daquela combinação. O escalonador determinístico prova ordenação do chamador, sem reproduzir concorrência nativa ou pânico de worker.
* direct recusou janela ausente e tela inativa antes dos pares, falhou no sétimo par e recusou gerente ausente após dez pares. Na via positiva conferiu os oito papéis, os dois pares dedicados ao gerente, a notificação, as posições dos cinco clientes de abertura e os dois silenciosos. O supervisor permanece protegido pela equivalência do impl e pela compilação. Não foi iniciado um gerente real.

## Repetições após ajustar os pontos de leitura

Uma chamada avulsa de unittest por nome com o prefixo tests.reconstrucao. Os 18 seletores abaixo reportaram um teste e saíram 0. A verificação adicional de caminhos interpolados identificou mais quatro arquivos além dos sete levantados originalmente. Em DiagnosticEvent.test_closed, 034020.WbOQJW4m mostrou o nome antigo interpolado de installer e managed. Em ProfileGate.test_separate_channels, 034117.YM1GJfze apontou E0432 na dependência profile_storage do adaptador de telemetria. A montagem passou a incluir o contrato original também no cenário de atribuição. TraceDecision mantém a abrangência da verificação antiga reunindo fachada, participants e broker. Preservadas as asserções. BrokerWire.test_handoff usa Cargo pelo auxiliar rights_cost e fica sob coordenação separada.

| Seletor | Recibo |
| --- | --- |
| supervision_text.SupervisionText.test_supervision_formats_once | 034016.H5uoLJQP |
| worker_domains.WorkerDomains.test_cleanup | 034017.HftoYzRm |
| worker_domains.WorkerDomains.test_diagnostic | 034018.Kmoxbg0s |
| worker_domains.WorkerDomains.test_mounts | 034018.WIm5iDTz |
| diagnostic_event.DiagnosticEvent.test_samples | 034019.g0jiIFC7 |
| diagnostic_event.DiagnosticEvent.test_closed | 034042.jwqpBPRs |
| gate_trace.Trace.test_worker_scope | 034023.qlqroFWI |
| managed_drain.ManagedDrain.test_shutdown_ack | 034023.R07ZFEbu |
| managed_drain.ManagedDrain.test_first_residue | 034024.tt39EPRl |
| child_sample.Sample.test_live_probes | 034024.mXOytAOk |
| child_sample.Sample.test_one_line_allocation | 034025.B9SrD4ft |
| trace_decision.TraceDecision.test_plan | 034114.6HC5sgfr |
| trace_decision.TraceDecision.test_grant | 034115.mznTkS0p |
| trace_decision.TraceDecision.test_activation | 034116.CPxPPRH7 |
| stop.Stop.test_one_return_code_per_reply | 034116.eIZ91qUh |
| profile_gate.ProfileGate.test_separate_channels | 034129.IK9cLC0M |
| native_poll.NativePoll.test_single_consumers | 034121.UmLBLb2s |
| profile_gate.ProfileGate.test_attribution | 034131.qYuU9mlk |
