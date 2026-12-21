# AET-147 — Integrar evidências dos marcos ao painel e à CLI

**Marco de aceite** · [M11](../docs/roadmap/roadmap.md#provas-incrementais)

**Em andamento** · M11 · AET-133, resultados de AET-146 para aceite.

## Critérios de aceite

- Manter docs/research/counter_execution_audit.html e os 14 diagramas históricos. Adicionar navegação para fluxos atual e proposto de dependências, frio, quente, segundo app, processos, subgates, buffers e cópias, entrada, apresentação, encerramento e recuperação. Marcar separadamente leitura, medição, hipótese e decisão. Cada nó aponta a fonte, revisão, linha, função, processo, thread, relógio e evidência quando disponíveis.
- Em tests/support/dashboard/src/{journal,state,views,widgets}.rs mapear registros por lote e cenário. Preservar JSONL e saída CI. Não acionar o runtime ao consultar. Exibir abertura, custo incremental e comum, memória por classe, workers, serviços, threads, entrada por trecho, cadência e perdas, cópias, IPC, Binder, ART, CPU, GPU, I/O e evolução histórica. Exigir origem, unidade, intervalo e população para comparação.
- Fixtures com campo ausente, zero observado, lote interrompido, troca de geração, versões antigas, métricas parciais ou pressões incompatíveis. Verificar modo textual, terminal estreito, histórico e troca de lote sem associação incorreta. Nenhuma ausência vira zero ou aprovação. Não mostrar credenciais ou caminhos pessoais. Reversão pela leitura do diário original.

### Leitura do Counter por lote

Investigar em conjunto com 134, 135 e 146. State::index reconstrói séries históricas na troca ou saída, mas sources::performance não lê public.json e temporary.json. m06_suite.py grava sessões e métricas de visual_metrics.py. O relatório Rust counter_cost associa stdout aos diretórios de cada geração. Reaproveitar o mesmo leitor no painel sem disparar comando ou varrer managed.stderr na interface. Priorizar o lote selecionado sobre séries históricas, sem misturar cenários. A ausência de recibo não permite inferir o primeiro quadro a partir da conexão.

Plano de entrega em tests/support/dashboard. Conferir nome de sessão e ordem com stdout, exit do caso, encerramento do lote, arquivos locais regulares e limites de leitura. Exibir tempo monotônico de preparação até a conexão visual, esperas, primeiro recibo Metal separado, workers amostrados e encerrados, footprint máximo por worker, threads, CPU amostrada, apresentações e descartes. CLI textual via dashboard --run ID --tab Performance. Métricas no lote corrente com n=1, sem comparação de pressão. Impedir associação de geração errada e estado residual em troca. Testar ausente, zero real, parcial, interrupção, falha, versões anteriores, reaproveitamento dos relatórios antigos, PTY e tela estreita. Manter os diagramas históricos e os relatórios originais. Reversão pela retirada do leitor da aba.

### Resultado do build 18

0.6.3+18 · macOS 27 ARM64, rustc 1.100.1. Leitor compartilhado entre o relatório e a aba Performance. O painel usa somente os arquivos compactos do lote selecionado. Sem cálculo de ganho entre cargas diferentes. A coluna de tempo corresponde ao primeiro recibo Metal desde o primeiro session.prepare. O temporário inclui a instalação e os preparos do usuário. Medição separada de core.visual.attached. O resumo de memória representa o maior footprint individual amostrado. Os tempos de CPU incluem apenas pares observados. A versão do cabeçalho identifica o leitor atual.

Reproduzir com `target/release/aether dashboard --run 74e1313094 --tab Performance`. Sem terminal, o comando imprime os detalhes. Transcrições abaixo com espaços finais removidos. Logs originais em 133311.EvfTSAtY, 133312.Az8ro2U6 e 133312.sTljkaYm.

- [74e1313094](evidencias/147/74e1313094.txt) · instalado 28016,456 ms até conexão e 37061,971 ms até Metal. Temporário 137297,273 e 142374,605 ms.
- [5bad193de5](evidencias/147/5bad193de5.txt) · instalado 21456,281 e 30629,648 ms. Temporário 53682,405 e 59078,915 ms.
- [2bd48e055d](evidencias/147/2bd48e055d.txt) · áudio ausente marcado com travessão. Temporário reprovado sem atribuição de tempo.

Primeira compilação dos testes recusou literal de nanossegundos fora de i32 (133201.4zGWrrEw e 133202.1OEfFObL). Corrigido para u64. 9 testes da biblioteca e 16 da interface aprovados, Clippy, formatação e PTY normal, compacto, inline e troca ao vivo aprovados (133302.K0atIwSS a 133321.TnqAkr1c). Relatório de de336470b0 idêntico byte a byte. Pendentes os fluxos gráficos, métricas das demais classes e a comparação controlada da AET-146.

[Build 19 proposto](146-escala.md#atribuição-por-processo) · expor por papel os intervalos observados no Counter selecionado, sem somar RSS ou máximos individuais. Evitar leitura por quadro, cruzamento de geração e divulgação de caminhos. Validar saída textual e navegação em terminal estreito.

[Build 19 · 96 processos](146-escala.md#resultado-do-build-19) em seis sessões. Dez dos 16 filhos por sessão com pares observados. Próximo passo é ampliar a cobertura dos processos vivos antes da retirada.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados acima. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 1/4 concluídas.

- [x] S1. Leitura do Counter por lote no painel e no relatório (build 18).
- [x] S2. Navegação de fluxos atual e proposto em counter_execution_audit.html, marcando leitura, medição, hipótese e decisão. [Implementação e verificação offline](evidencias/147/plano-dashboard-pos-m06.md).
- [ ] S3. Mapear por lote e cenário memória, workers, serviços, threads, entrada, cadência, cópias, IPC, Binder, ART, CPU, GPU e I/O.
- [ ] S4. Fixtures com campo ausente, zero observado, lote interrompido, troca de geração e métricas parciais. Nenhuma ausência vira zero.
  - Recorte de 20/12: leitor de evidências ligado a lote, caso, geração e PID, com dados ausentes explícitos; 31 testes do dashboard e três controles do gerador aprovados. S3/S4 permanecem abertos para os campos e lotes ainda pendentes, incluindo AET-146, comparação dos três regimes e resultados D–G.
  - Recorte de 21/12, pelas AET-160 a AET-162: comparação dos três regimes a partir do `--bench`, com tempos por fase, memória, processos e threads, e serviços, Binder, falhas e quadros por sessão. As fixtures cobrem campo ausente, zero observado, log cortado, troca de geração, regime sem amostras e medida parcial. S3 aguarda os lotes ainda não medidos, e os regimes sem SystemServer não publicam I/O por processo nem o Core publica GPU ([lacunas](165-contrato-gates.md#telemetria-pedida-ao-core--20122026)).
  - Recorte de 21/12: [Counter Q dirigido](evidencias/147/plano-dashboard-pos-m06.md#recorte-independente-de-2112--counter-q-dirigido), 32 testes locais, replay 1/1 do lote fixado e Clippy aprovados. 40 cliques, 41 contagens e vida da Activity, com população e origem explícitas.
  - [Replay AET-145](evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--replay-de-transporte-q-aet-145): 33 testes, replay 1/1 e Clippy. Lote fonte/geração/PID ligados, 558 ack broker e 1 host-only, extent lógico e contagens explicitamente atribuídos.

  - [Benchmark dirigido build92](evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--benchmark-dirigido-individual-do-build-92-planejamento): 35 testes, replay real 1/1, Clippy e leitura textual de 43 métricas, condições e exit1 do lote fonte. FD/host ausentes explícitos; série G pendente.

### Energia por processo AET-146 (21/12, plano C)

[Prova ABI e plano](evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--contador-de-energia-por-processo-darwin): consumir `energy_nj` de transições autenticadas somente quando o V6 do Darwin respondeu; mostrar delta observado no intervalo por processo e quantidade de pares, conservar ausência em fontes V2 e zero observado. Não extrapolar consumo total.

Resultado C: dashboard22+15, Clippy, replay Rust de ausência/zero/regressão/cobertura/overflow e golden legado. R5 próprio `20261221-082848-a1415fe019` 9/42 pares com energia, total observado por intervalo 29717586267 nJ; antigo 0 pares, valor ausente. A série G permanece pendente.

### E4, R6c e G7.5b por lote (21/12)

[Resultado](evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--sessões-próprias-e4-r6c-e-g75b-no-painel-planejamento). Três casos próprios completos, 1508/1495/1489 chamadas Binder e 219,223/260,182/213,358 ms de shutdown até drain, pares wire ausente/6/8, 42 recolhidos por caso. Parâmetros e origem por lote/trace, recursos por processo; suíte 25+15 (3 ignorados), Clippy/release/textual/PTY 55×25 exit0, Counter Q anterior preservado. S3/S4 ainda abertos às demais classes e à validação comparativa.
