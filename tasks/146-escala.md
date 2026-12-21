# AET-146 — Medir escala, responsividade e pressão de memória

**Em investigação** · Pós-M06 · Instrumentação e laboratório · referência AET-133. Consolidar após AET-144 e 145.

Reutilizar session.py (activation_event), worker_inventory.py, graphics_profile.py, visual_frames.py e visual_cohort.py (exercise e pair). Separar custo de provisionamento, CLI, Core, ART, IPC, Binder, JNI, ELF, syscalls, I/O, APK, CPU, GPU e espera. Correlacionar sequência, relógio monotônico, geração, PID, TID, sessão, janela, quadro e consumidor. Descontar união de filhos na mesma thread. Não somar intervalos concorrentes. Controles com e sem coleta, sem OCR ou automação no intervalo de resposta humana.

**21/12:** [revisões da memória Darwin e coleta pontual](evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--revisões-e-unidades-de-memória-darwin). REV0/REV1/latest 24/38/104 palavras, page 16 KiB; compressor físico/lógico, swap e contadores host-global antes/depois de `--bench`; 3/4/6 Rust, 8/6 Python e Clippy. Reserva proposta de 2 GiB indisponível no controle, 78.036.992 B livres não especulativos. Consumo `--repeat` 7/8 testes e Clippy, pares e cobertura host-global. Escala e monitoramento contínuo G pendentes.

**21/12:** [controle Darwin dos FDs](evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--semântica-de-descritores-darwin), cinco estados próprios. `pbi_nfiles` mede capacidade da tabela, não entradas ocupadas; LISTFDS distingue 5/8/7/8/5 e retorna prefixo se o buffer lotar. Coleta pontual implementada na árvore `--bench`, 3/4/5 testes Darwin/startup/CLI e controles Python; máxima FD e cobertura explícitas. Série G, overhead e uso pelo painel pendentes.

## Matriz comum

- Frio, quente comprovado, segundo app com infraestrutura ainda válida, abertura concorrente, atividade, 30 s sem dano e recuperação. Decompor criação do processo, primeira Activity, buffer, apresentação e saída. Distinguir cache de disco de uma VM viva. Exercitar Counter + Counter e Counter + Layout em ambas as ordens, saída e queda isolada, último consumidor e novo IN.
- Começar com 1 e 2, depois 4 e 8 apenas com capacidade demonstrada. Antes de subir, estimar pico pelo pior incremento observado e registrar pressão, compressão e variação de swap. Não prosseguir com pressão anormal ou sem reserva para o hospedeiro. Registrar impedimento sem aprovar o cenário. Recolher apenas os próprios processos.
- Identificar PID e encarnação pelo supervisor. Cruzar amostras com vmmap, footprint e Instruments quando disponíveis. Medir páginas compartilhadas por objeto, privada, footprint, residente, virtual, comprimida, buffers gráficos e pico transitório. Separar períodos comuns e incrementos estabilizados. Incluir FDs, threads, faltas, energia, wakeups e trocas de contexto. Indisponibilidade explícita.
- Usar o protocolo de [consolidação](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Pelo menos dez execuções intercaladas por regime comparável, mediana, dispersão, percentis com tamanho de amostra e falhas. Microbenchmarks só onde haja uma causa isolável. Conservar resultados negativos e preservar o controle anterior.

| Métrica | Meta inicial | Ambição |
|---|---:|---:|
| Fria até apresentação | 3 s | 1 s |
| Quente até apresentação | 500 ms | 100 ms |
| Clique até novo conteúdo apresentado | 50 ms | 16–33 ms |
| Apresentação em movimento | 60 FPS | 120 FPS onde disponível |
| Quadro a 60 Hz | 16,67 ms | baixa variação |
| Infraestrutura comum | 200 MB | 100 MB |
| Incremento do Counter | 100 MB | 50 MB |
| Cópias evitáveis e órfãos | 0 | 0 |
| CPU ociosa do APK | próxima de zero | próxima de zero |

Metas de investigação, sem aprovação presumida. Para cada desvio identificar causa, custo removível e limite observado. Reverter candidato que viole segurança ou piore o conjunto. Publicar evidência reproduzível e justificar viabilidade antes de solicitar fechamento da AET-130.

### Contabilização de memória e recursos gráficos pelas autoridades existentes (18/12)

Pedido do mantenedor depois da bateria de estabilidade do build 52. É uma oportunidade registrada, fora do escopo do build 52.

O objetivo é que Android, Aether Studio, QGK Inspector e Dashboard leiam números coerentes, cada um vindo do dono que conhece o recurso, sem uma segunda fonte de verdade e sem custo quando ninguém observa ([ADR 083](../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk), regras 7, 14 e 15).

**Estado atual (leitura de código e logs do build 52).**

| Recurso | Dono no Aether | Quem consome hoje | Lacuna |
|---|---|---|---|
| Residência e pico do processo convidado | `AddressSpace::residency` em [observation.rs](../src/subsystems/linux/memory/observation.rs) | `/proc/self/status` e `smaps_rollup` em [procfs.rs](../src/subsystems/linux/procfs.rs), lidos por `Debug.getPss` e pelo coletor hospedado de `Debug.getMemoryInfo` | Só o próprio processo, porque `/proc/<pid>` de outro processo é recusado. O `AppProfiler` não soma os outros workers |
| Memória do host | `HostMemory` em [memory_pressure.rs](../src/platforms/macos/memory_pressure.rs) | `/proc/meminfo` só para o `system_server` (`MemTotal`, `MemFree`, `Cached`, `SwapFree`) | Sem `MemAvailable` nem campos de kernel |
| Footprint, threads e faltas por worker | Amostras do supervisor em [child_sample.rs](../src/core/app/activity/child_sample.rs) | Dashboard e benchmarks, por `activation.jsonl` | Nenhum caminho até o Android, e o painel lê a evidência e não o dono vivo |
| Buffers gráficos | [graphics_allocator.rs](../src/subsystems/android/graphics_allocator.rs) (IAllocator v2) e a composição | Ninguém | `Debug.getGpuTotalUsageKb` responde `-1` (native hospedado do build 52). O memtrack HAL não existe, e `/sys/kernel/dmabuf` e o ION estão ausentes |

**Direção proposta.**

1. Cada dono expõe uma leitura somente leitura do próprio estado, como bytes por geração, processo e tipo, calculada sob demanda.
2. O Android lê esses dados pelos contratos dele:
   - o memtrack HAL (`IMemtrack.getMemory(pid, type)`) com o tipo `GRAPHICS` vindo do alocador;
   - `Debug.getGpuTotalUsageKb` vindo do mesmo registro, em vez de `-1`;
   - `/proc/<pid>` de outro worker só para o `system_server` e só com identidade confirmada pelo supervisor.
3. Studio, QGK Inspector (AET-165, no ramo `interfaces/studio`; contrato de inspeção na [AET-157](157-qualidade-arquitetural.md#coordenação-com-a-aet-165-e-dry-no-próprio-qgk-pedido-de-1812)) e Dashboard ([AET-147](147-painel.md)) leem a mesma leitura do dono, com a mesma unidade e a mesma geração.

| Campo | Valor |
|---|---|
| Dependências | Contrato de inspeção da AET-157/165. Sessão em Rust (AET-148) para o acesso entre workers |
| Controles negativos | Um app lendo `/proc/<pid>` de outro processo continua recusado. Sem observador, nenhum custo medido no caminho frequente |
| Riscos | Números do host apresentados como se fossem do kernel. Cada campo declara origem e unidade, e a ausência continua explícita (`-1`) |
| Decisão | Proposta. Entra num lote depois do contrato de inspeção |

### Atribuição por processo

17/12, base 39f2702. Lote conjunto 136/144/146/147. Reprocessar apenas activation.jsonl da geração visual confirmada por stdout e resumo da rota aprovada, sem nova execução Android. Em tests/support/dashboard/src usar o leitor do build 18. Respeitar vida, relógio Mach e start_ticks por PID. Medir máximos observados de footprint, residente e threads individualmente. Separar CPU, despertares, leitura e escrita entre amostras de cada processo. Relatar cobertura e duração amostrada. Sem estimativa de páginas compartilhadas ou uso depois do último registro. Confrontar contagens e máximos com visual_metrics.py. Invalidar reutilização de PID, nome duplicado, relógio regressivo, troca de geração, coleta ausente, amostra tardia, contador regressivo e denominador zero. Uma única amostra permite gauge, sem delta. Mostrar lacunas na CLI e no painel. Reverter retirando a decomposição, mantendo resumos e originais.

### Resultado do build 19

[96 processos](evidencias/146/workers19.jsonl) de seis sessões visuais aprovadas da CLI, sem relançamento, macOS 27 ARM64 e rustc 1.100.1. Os totais de criação, coleta, processos com pares, CPU, despertares, maior footprint e maior número de threads coincidiram com os resumos das seis sessões dentro do arredondamento de duas casas. Atribuição desde o preparo da sessão visual, inclusive no temporário. A leitura do resumo geral mede o primeiro quadro desde o começo de toda a rota.

| Lote | Rota | CPU observada do SystemServer (ms) | Maior footprint do SystemServer (MiB) | Maior footprint do app (MiB) |
|---|---|---:|---:|---:|
| 5bad193de5 | instalado | 13281 | 130,91 | 78,81 |
| 5bad193de5 | temporário | 6682 | 227,93 | 88,78 |
| de336470b0 | instalado | 14452 | 132,61 | 89,75 |
| de336470b0 | temporário | 10433 | 128,28 | 87,64 |
| 74e1313094 | instalado | 16865 | 132,47 | 83,91 |
| 74e1313094 | temporário | 11516 | 154,24 | 82,14 |

Cada sessão registrou 16 processos, todos recolhidos. Dez com intervalos amostrados. Só uma amostra de gatekeeper, installd, keystore, preview, provider e vold em cada uma. O cliente installer possui apenas amostras próximas do início. Esses intervalos incompletos impedem estimativa do consumo total. Sem evidência de páginas compartilhadas ou repouso por 30 s. Ainda não ampliar o número de consumidores.

Reprodução enquanto os lotes permanecerem no histórico, usando o stdout do exemplo como workers19.jsonl.

```sh
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example worker_cost -- target/differential/suites/m06/*{5bad193de5,de336470b0,74e1313094}
jq -se 'def close($a;$b): (($a-$b)|fabs)<0.0051; (.[0:6]|map(.metrics)) as $expected | (.[6:]|group_by(.batch,.case)) as $g | ($g|length)==6 and all(range(6); . as $i | $expected[$i] as $m | ($g[$i]|map(.worker)) as $w | ($w|length)==$m.started and ($w|length)==$m.reaped and ([$w[]|select(.cpu_ns!=null)]|length)==$m.sampled_workers and close(($w|map(.cpu_ns)|add/1000000);$m.sampled_cpu_ms) and ($w|map(.idle_wakeups)|add)==$m.sampled_idle_wakeups and close(($w|map(.footprint_bytes)|max/1048576);$m.largest_worker_mib) and ($w|map(.threads)|max)==$m.largest_worker_threads)' target/differential/suites/m06/*{5bad193de5,74e1313094,de336470b0}/v6-{public/public,temporary/temporary}.json tasks/evidencias/146/workers19.jsonl
```

Clippy inicialmente pediu simplificação de condição aninhada em 133603.ZpaDcKTX. Após correção, 27 testes, Clippy, versões, relatório idêntico, PTY, saída textual, formatação e reconciliação aprovados de 133648.T9nlCFlt a 133703.Qq21C8xA. Rótulos de origem e coleta conferidos na repetição 133720.mHhGjCUl a 133725.X2arIDoJ.

### Cobertura da retirada

17/12, base 48875ad. Build 20, [serviços hospedados](136-workers.md#observação-antes-da-retirada). Reprocessar os seis registros do build 19 e exigir relatório idêntico. Na CLI instalada, comparar os 16 iniciados com os recolhidos, verificar amostras antes da retirada de gatekeeper, keystore, provider, installd, vold e preview. Exigir 16 pares e zero encerramento forçado. Aumento de cobertura muda a população dos deltas. Não comparar diretamente os totais de CPU com versões anteriores. Prova seletiva para resolver a incerteza da ordem real de callbacks.

### Resultado do build 20

[4e8b2edfa1](evidencias/146/4e8b2edfa1.jsonl) · 2/2, macOS 27 ARM64 e Rust 1.100.1, Counter instalado Android 15. [Leitura por processo](evidencias/146/counter20.txt) sem espaços finais. Os 16 filhos tiveram pelo menos duas amostras, contra dez nas seis sessões anteriores. Todos recolhidos, zero forçados. Verificados seis PIDs distintos com start_ticks e footprint nos novos eventos. [Carga](evidencias/141/counter20-load.jsonl) sem compiladores e sem Studio nas 16 observações. 10778,245 ms de session.prepare ao primeiro recibo Metal. Um descarte de drawable. Os intervalos cobertos de CPU incluem 7007,010 ms do SystemServer, 1337,313 do app e 399,043 do apresentador. A cobertura ainda é parcial. O shell viveu cerca de 3340 ms mas os dois registros de CPU distam só 5,186 ms.

Logs locais de 133948.avOS0hEf a 134039.xFQGsAGT com 55 testes de Core, 14 de lançamento e 27 do painel, Clippy e replay anterior idêntico. CLI e reconciliação em 134053.lHgvCVoG e 134114.{gTRoPBW0,S9wVn2BO,MjFrwRMF}.

```sh
target/release/aether test m06 --only v6-public
jq -e '.metrics | .started==16 and .reaped==16 and .forced==0 and .unmatched==0 and .sampled_workers==16 and .withdrawn==true and .revoked==true' target/differential/suites/m06/*4e8b2edfa1/v6-public/public.json
jq -se '[.[]|select(.event|test("^worker\\.(vold|provider|installd|gatekeeper|keystore)\\.before_stop$|^worker\\.preview\\.before_close$"))] | length==6 and (map(.pid)|unique|length)==6 and all(.[]; .start_ticks>0 and .footprint_bytes>0)' target/differential/suites/m06/*4e8b2edfa1/v6-public/activity-*/activation.jsonl
target/release/aether dashboard --run 4e8b2edfa1 --tab Performance
```

[Cliente do build 21](135-cliente.md#candidato-isolado-para-a-abertura-instalada) · conferir os intervalos de CPU junto dos sinais do Core em processo separado. Manter registro do cliente ART como controle.

[Resultado do build 21](135-cliente.md#resultado-do-build-21) · 64 filhos recolhidos em quatro aberturas. Cliente experimental em Rust, supervisão do adaptador ainda em Python.

[Plano do build 22](135-cliente.md#vínculo-direto-do-despacho-no-build-22) · decisão do Core no supervisor e validação offline independente das duas rotas.

[Resultado do build 22](135-cliente.md#resultado-do-build-22) · decisão direta entre supervisores Rust, 32/32 processos recolhidos. O adaptador ainda transmite U e D.

[Plano do build 23](148-sessao-rust.md#resolução-e-despacho-sem-retransmissão-no-build-23) · espera de PM e envio direto do despacho no Core.

[Resultado do build 23](148-sessao-rust.md#resultado-do-build-23) · despacho direto em Rust, três aberturas verificadas. Ganho de latência global inconclusivo.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados acima. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 1/7 concluídas.

- [x] S1. Atribuição por processo (build 19) e cobertura da retirada (build 20).
- [ ] S2. Matriz comum: frio, quente, segundo app, concorrente, 30 s, recuperação.
  - Recorte C de 20/12: [investigação e protocolo de memória do build 90](evidencias/146/memoria-build90.md), com controles offline 6/6, identidade temporal dos processos, limites da heurística de páginas compartilhadas, custo comum/incremental e envelope da AET-147. Execução de escala e validação das condições permanecem pendentes.
- [ ] S3. Escala com 1 e 2 apps, depois 4 e 8 com capacidade demonstrada.
- [ ] S4. Memória por classe, FDs, threads, faltas, energia, wakeups e trocas de contexto.
  - [Identidade da amostra](evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--identidade-na-amostragem) (21/12): 6/6 controles locais e Clippy, app/reuso PID ligados por start do Child. Demais campos e custo na matriz G pendentes.
  - [Energia Darwin V6](evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--contador-de-energia-por-processo-darwin): fixture própria confirmou ABI e contador atribuído crescente; transições Rust/Python, fallback e leitores implementados, real R5 9/42 pares (65 observações), replay legado sem valor. G pendente.
  - [Debug por PID próprio](evidencias/146/memoria-build90.md#observação-do-contrato-debug-por-pid-próprio-2112): getMemoryInfo false, PSS/privateDirty não preenchidos; sem smaps detalhado próprio. AET-156 verificou preservação do retorno na troca para o original.
  - [Cobertura de cinco workers](evidencias/146/memoria-build90.md#recorte-c-de-2112--cobertura-no-término-explícito-de-cinco-workers-planejamento) own normal 9→14 pares CPU/energia de 42, com prova separada de storaged no restore. Custos por intervalo observado e indisponibilidade preservados.
- [ ] S5. Dez execuções intercaladas por regime comparável.
- [ ] S6. Contabilização sob demanda de memória e GPU pelas autoridades existentes.
- [ ] S7. Comparar com as metas da tabela, com causa e custo removível de cada desvio.

## Reavaliação pela AET-169 (19/12/2026)

As medidas passam a cobrir os três regimes na etapa G da AET-169. As medidas exclusivas do SystemServer param. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).
