# AET-095 — Tornar o trace do runner configurável e medir sem instrumentação

**Estado** — Seleção e baseline medidas em 7 dez. 2026.

**Dependências** — [AET-023](023-dex-interpretado.md).

Tarefa técnica de desempenho e prioridade imediata da trilha. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Tornar o trace de syscalls do runner uma escolha explícita do perfil de execução. Fazer o harness do ART medir as duas variantes e registrar o custo da instrumentação separado do custo do runtime.

## Fatos medidos

- Na baseline anterior, `launch_worker` fixava `trace: true` em `Profile::LinuxWorker`. `bootstrap_worker` já recebia a seleção do chamador.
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

- [x] Selecionar o trace por parâmetro do perfil, com o padrão preservado nos oráculos que dependem dele.
- [x] Mostrar que syscall pendente, término e medições aparecem nos dois modos.
- [x] Registrar com o harness o custo do trace, com amostras intercaladas, e a nova baseline sem instrumentação do Aether, do `android-ss` e do `android-cmc`.
- [x] Confirmar saídas e status idênticos das fixtures do ART nos dois modos e verificar a baseline do M00.


## Resultado

`launch_worker_with_trace` recebe a opção explícita. O ponto de entrada anterior mantém o trace ativo para os consumidores existentes. O driver interno aceita `--no-trace`. `return` e `throw` produziram os mesmos resultados Java, status 0 e 1 e diagnósticos de término nos dois modos. A captura preservou a intercalação entre o trace e o stderr do ART. O teste de relógio da AET-096 confirmou separadamente o diagnóstico de syscall pendente e status 3 nos dois modos. [Worker](../src/core/app/worker.rs) · [AET-096](096-clock-gettime.md)

Dez rodadas intercalaram os quatro perfis em cada fixture, com 120 amostras. Apple M3 (Mac15,12), macOS 27.0 (26A428), Rust 1.100.1, Android 15 de referência com 16 KiB. O snapshot da APEX 0004 tinha a `libart.so` ARM64 de hash `77b129f6…` e o emulador executou a variante byte a byte. O ART original do Android usou CMC. Todos os casos terminaram com status 0. `references` e `barriers` mantiveram a saída Java e 1 e 5 coletas no Aether. `memory` manteve 3 coletas e os mesmos três valores de heap Java nos dois modos, com os campos de memória do host analisados separadamente.

| Fixture | Aether convidado sem trace, mediana em ms (mín–máx) | Aether convidado com trace, mediana em ms (mín–máx) | Diferença pareada, mediana em ms (mín–máx) | Parede sem trace, Aether / Android SS / Android CMC, medianas em ms |
| --- | ---: | ---: | ---: | ---: |
| references | 113,39 (109,74–213,51) | 165,93 (161,04–171,09) | 51,65 (−42,42–58,56) | 160 / 50,80 / 50,07 |
| barriers | 121,22 (115,25–132,34) | 173,56 (166,85–264,42) | 52,63 (46,77–141,68) | 170 / 56,00 / 55,62 |
| memory | 620,23 (613,20–629,55) | 678,39 (657,44–691,37) | 59,48 (40,09–64,30) | 665 / 465,74 / 464,80 |

O tempo de `memory` inclui a espera de 400 ms da fixture. O Aether sem trace registrou zero linhas de syscall em todas as amostras. O par invertido em `references` permanece na dispersão. As amostras, saídas e validações constam no [manifesto das medições](evidencias/095-097-medicoes.tsv).

## Extensão pós-M06 aberta · atribuição por vida do worker

A seleção histórica de trace permanece validada. A [auditoria do Counter](../docs/research/auditoria-workers.md) encontrou cobertura parcial de CPU em 10/17 filhos. Sete têm só uma amostra e o installer cobre 0,61 ms. A AET-043 precisa do custo terminal sem ligar o trace de toda syscall.

- [x] Reproduzir sessões em [worker_inventory.py](../tests/differential/worker_inventory.py). Os quatro testes de identidade, relógio, Binder e projeção e os dois replays passaram.
- [ ] Em `src/core/app/activity/session.py` (a64bf45, activation_event 40 e process 84), medir criação, primeiro uso, resposta, último uso e saída por geração. Avaliar coleta final pelo único dono de wait contra amostragem externa. Evitar disputa com Popen, reaping duplo, PID reutilizado e polling periódico.
- [ ] Testar filho curto, saída por sinal, contador regressivo e permissão de observação recusada. Comparar Counter com e sem coleta em pares intercalados na AET-043. Manter o resultado do processo, identidade, isolamento, callbacks e diferencial Android. Não alterar regras de admissão ou despacho.
- [ ] Aceitar somente com cobertura final de todos os filhos suportados, lacunas explícitas nos demais, unidade e relógio por métrica e overhead medido com dispersão. Se mudar resultado, medição silenciosa ou ordem de encerramento, retirar a coleta nova e preservar o replay.

#### Amostragem independente do Counter

Usar os PIDs nascidos na própria sessão de run, confirmar start_ticks antes de observar cada um e descartar amostras em troca de geração. Conservar contadores por PID, monitorar as três instâncias ART e o apresentador sem identificar processos pessoais. Comparar footprint, residente, threads e regiões VM com o inventário. Reutilizar threads de home_campaign e sample para testar a hipótese de que parte substancial de managed ocorre em execução interpretada, sem inferir isso de RSS. Coletar fora das outras baterias. Não usar essa sessão para ranking de tempo de abertura.

Matriz anterior à coleta · testes de rejeição de geração errada, projeção das fases e taxas sem somar processos, execução única Counter instalado com primeiro recibo, retenção, retirada, resultado de cada ferramenta nativa e rechecagem dos PIDs ao final. Falha da ferramenta não valida a hipótese. Interromper a amostragem em troca de PID ou retirada. Não alterar o perfil do host.
