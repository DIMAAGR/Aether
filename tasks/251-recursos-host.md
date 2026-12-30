# AET-251 · Recursos do hospedeiro, sinais e concorrência

[Plataformas 2–50](../docs/research/reconstrucao/rodada_platforms.md) · validação compartilhada de componente para reabrir e desvincular o leitor. R251-PO3 verificou o clone de sete bytes, de três alocações Rust para uma. Quatro testes nativos de private_files em `D0zcvXp3` e três pilotos em `YtK8oBUR`.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — macOS e adaptadores Linux. Dependências — AET-243, AET-248.

## Fronteira e execução

signals, process, thread_policy, memory/file e procfs expõem aquisição parcial, locks e a ordem THREADS e SPACE. [Análise do recorte](../docs/research/reconstrucao/concorrencia.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Guardar registros por sucesso, desfazer em ordem inversa e separar instantâneo de threads do acesso à memória. Consolidar E60 sem apagar modo de lock.

## Contraprova e recuperação

R251 · Falhar no enésimo registro em filho isolado. Intercalar saída e leitura procfs com barreiras, dois leitores e escritor concorrente.

Um lock único aumentaria contenção. Isolar falha de restauração, encerrar filho e repor adaptadores em conjunto, sem reusar processo contaminado.

## Critérios de aceite

- Restaurar handlers e máscara originais. Zero espera circular e vazamento após repetição. Manter exclusão do escritor e convivência de leitores.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_locks.md). E60 conserva lock compartilhado e exclusivo, sem espera. Faltam sinais, procfs e concorrência entre processos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_rights_cost.md). FD1 a FD6 aprovados. Eliminação de dup de inspeção, F_SETFD repetido em empty_backing e vetores intermediários. Preservada posse do socket até recibo e proteção por descritor.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_volume_roots.md). R251-ROOT1 e ROOT2 aprovados. O empréstimo conserva validação de identidade, política e offsets separados. [Revisão dos próximos escopos](../docs/research/reconstrucao/revisao_volume_scope.md).

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_volume_scope.md). Quatro descritores persistentes em vez de sete na soma dos dois pilotos. Controles de percurso preservados. Locks simulados.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_shared_access.md). Dois pilotos focais, uma alocação por resolução de alias e zero por classificação. Integração de política pendente.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_native_poll.md). A repetição de um descritor perdia resultados no Darwin. Correção por índice e máscara. Dez consumidores unitários migrados. [Escrita Linux](../docs/research/reconstrucao/tdd_guest_poll.md) verificada em piloto com dublês. Pendente a referência Android.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_packet_cost.md). Envio de pacotes, [nomes e notas](../docs/research/reconstrucao/tdd_private_objects.md) e [comparador ppoll](../docs/research/reconstrucao/revisao_ppoll_reference.md) com controles focais. O diferencial efetivo fica para a fase autorizada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_host_owners.md). Seis origens e dezesseis controles, incluindo a escrita efetiva em temporário privado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_descriptor_owners.md). Abertura e leitura com variantes distintas. Investigar ordem de travas na saída de threads.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_procfs_locks.md). PL1–5 passaram. Confirmar progresso e custo integrados com worker real em fase 4.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_signal_restore.md). Posse conservada até entrega forçada. Falha irrecuperável de restauração impede nova aquisição.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_host_reads.md). Validador reaproveita a leitura dentro da chamada. Preservadas as falhas por digest, caminho e símbolos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_unix_retire.md). RTR1–3 verdes. Um só mecanismo de retirada definitiva de canal Unix privado, com cinco consumidores. Demais cancelamentos seguem na triagem.

29/12/2026 · [Host](../docs/research/reconstrucao/tdd_host_primitives.md) e [syscalls](../docs/research/reconstrucao/tdd_syscall_lookups.md). Uma consulta de descritor por operação e espera do futex privado sem a trava do espaço de endereços.
