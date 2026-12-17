# AET-146 — Medir escala, responsividade e pressão de memória

**Planejada** · Pós-M06 · Instrumentação e laboratório · referência AET-133. Consolidar após AET-144 e 145.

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
