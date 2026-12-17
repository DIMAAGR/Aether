# AET-147 — Integrar evidências do Pós-M06 ao painel e à CLI

**Planejada** · Pós-M06 · AET-133, resultados de AET-146 para aceite.

## Critérios de aceite

- Manter docs/research/counter_execution_audit.html e os 14 diagramas históricos. Adicionar navegação para fluxos atual e proposto de dependências, frio, quente, segundo app, processos, subgates, buffers e cópias, entrada, apresentação, encerramento e recuperação. Marcar separadamente leitura, medição, hipótese e decisão. Cada nó aponta a fonte, revisão, linha, função, processo, thread, relógio e evidência quando disponíveis.
- Em tests/support/dashboard/src/{journal,state,views,widgets}.rs mapear registros por lote e cenário. Preservar JSONL e saída CI. Não acionar o runtime ao consultar. Exibir abertura, custo incremental e comum, memória por classe, workers, serviços, threads, entrada por trecho, cadência e perdas, cópias, IPC, Binder, ART, CPU, GPU, I/O e evolução histórica. Exigir origem, unidade, intervalo e população para comparação.
- Fixtures com campo ausente, zero observado, lote interrompido, troca de geração, versões antigas, métricas parciais ou pressões incompatíveis. Verificar modo textual, terminal estreito, histórico e troca de lote sem associação incorreta. Nenhuma ausência vira zero ou aprovação. Não mostrar credenciais ou caminhos pessoais. Reversão pela leitura do diário original.
