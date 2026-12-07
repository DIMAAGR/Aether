# AET-095 — Tornar o trace do runner configurável e medir sem instrumentação

**Estado** — Planejada.  
**Dependências** — [AET-023](023-dex-interpretado.md).

Tarefa técnica de desempenho e prioridade imediata da trilha. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Tornar o trace de syscalls do runner uma escolha explícita do perfil de execução. Fazer o harness do ART medir as duas variantes e registrar o custo da instrumentação separado do custo do runtime.

## Fatos medidos

- `launch_worker` fixa `trace: true` em `Profile::LinuxWorker` ([`execution/process`](../src/subsystems/execution/process/mod.rs)). `bootstrap_worker` já recebe o valor do chamador.
- Uma execução de `references` emite cerca de 20,7 mil linhas `linux: nr=…`, cada uma um `write` não bufferizado em stderr.
- Numa build temporária e não versionada sem trace, o trecho do convidado caiu de cerca de 165 ms para 112–118 ms. O tempo de sistema caiu de 0,08 para 0,04 s, e as saídas ficaram iguais. [Evidência](evidencias/023-apex-0004.txt)
- Há oráculos que leem o trace: `process_entry.rs` confere as linhas de `getpid`, `gettid`, `mmap` e outras do bootstrap.

## Escopo

- Parâmetro explícito no ponto de entrada do perfil, sem variável de ambiente oculta. O padrão atual se mantém onde um oráculo lê o trace.
- Diagnósticos de falha continuam incondicionais, inclusive syscall pendente, `exit_group` e as linhas `medição:`.
- `art-high-heap-bench.py` mede com e sem trace e grava o modo em cada amostra.

## Fora de escopo

Exposição na CLI pública. Ela só entra quando um consumidor real precisar.

## Critérios de conclusão

- [ ] Selecionar o trace por parâmetro do perfil, com o padrão preservado nos oráculos que dependem dele.
- [ ] Mostrar que syscall pendente, término e medições aparecem nos dois modos.
- [ ] Registrar com o harness o custo do trace, com amostras intercaladas, e a nova baseline sem instrumentação do Aether, do `android-ss` e do `android-cmc`.
- [ ] Confirmar saídas e status idênticos das fixtures do ART nos dois modos e verificar a baseline do M00.
