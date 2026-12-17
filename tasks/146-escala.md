# AET-146 — Medir escala, responsividade e pressão de memória

**Em investigação** · Pós-M06 · Instrumentação e laboratório · referência AET-133. Consolidar após AET-144 e 145.

Reutilizar session.py (activation_event), worker_inventory.py, graphics_profile.py, visual_frames.py e visual_cohort.py (exercise e pair). Separar custo de provisionamento, CLI, Core, ART, IPC, Binder, JNI, ELF, syscalls, I/O, APK, CPU, GPU e espera. Correlacionar sequência, relógio monotônico, geração, PID, TID, sessão, janela, quadro e consumidor. Descontar união de filhos na mesma thread. Não somar intervalos concorrentes. Controles com e sem coleta, sem OCR ou automação no intervalo de resposta humana.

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
