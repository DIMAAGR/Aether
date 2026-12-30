# AET-244 · Coleta hierárquica sob demanda

30/12/2026 · [Aether Traces local](../docs/research/reconstrucao/core_onda2.md#aether-traces-local). Leitura de etapas reais e de eventos e agregados sintéticos v2. O app não liga o produtor. Ativação e custo de coleta ainda dependem de prova.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Serviço de telemetria do Core. Dependências — AET-242.

## Fronteira e execução

timed e macos/stages já observam etapas. O perfil histórico contém perdas e soma sobreposta. Revisar alloc_profile e caminhos quentes. [Análise do recorte](../docs/research/reconstrucao/plano_perfil.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Introduzir eventos estáticos, contador de perdas, escopo encerrável e agregação por thread com exportação limitada. Catalogar cada função e exclusão.

## Contraprova e recuperação

R244 · Relógio controlado com dois filhos sobrepostos, retorno antecipado, fila cheia e thread encerrada. Repetir sem ativação.

Cronometrar cada chamada sempre distorce o controle. Cortar a ativação e retirar os adaptadores preservando o esquema anterior.

## Critérios de aceite

- Tempo próprio igual ao intervalo pai menos a união dos filhos locais, perda contável, nenhuma espera por exportador no produtor. Desligado sem leitura de relógio, escrita ou alocação de coleta.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [TDD do produtor, árvore e JSON](../docs/research/reconstrucao/tdd_perfil.md). Seis contratos verificados em casos próprios, incluindo recusa de tempo próprio em lote fragmentado. Emissão, escopo e exportação são internos e opcionais. Pendentes ativação, ligação aos consumidores, agregação entre lotes, custo e validação completa. Fila limitada compartilhada nesta revisão, ainda sem demonstração de custo de anéis por thread.

28/12/2026 · [Sessão com limites e drenagem](../docs/research/reconstrucao/tdd_sessao_perfil.md), cinco casos novos aprovados também na biblioteca. Resta compor os consumidores, preservar as etapas v1 e medir custo.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_ponte.md). A composição observa os pontos de medição existentes por thread sem alterar os testes v1. Confirmar o custo, a projeção v1 e a cobertura restante no lote.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_custo_perfil.md). Relatório detalhado formata os seis campos opcionais diretamente no buffer.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_child_sample.md). CS1 e CS2 aprovados com dados controlados. A última sonda de child_usage define a amostra viva. Falha ainda exige distinguir morte de erro do host.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_capture_cost.md). Retirado o contador usado apenas para sincronizar testes da captura. Paridade de JSON verificada em dois modos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_telemetry_aggregate.md). R244-INDEX1 e INDEX2 verdes. Índice transitório ordenado por pai e início. Ordem de entrega mantida no relatório.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_stages_limit.md). CAP1 a CAP3 verdes. O gravador v1 só formata após admitir a linha. Sem mudança no número de leituras dos relógios ou no limite.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_profile_gate.md). Perfil direto e concessão do diário independentes. Com relógio controlado, o escopo filho separou sete unidades e o ponto isolado não as mediu.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_darwin_alloc.md). DAR1–3 verdes com uma consulta por operação ativa. Em falha a realocação preserva o ID e a história anterior. Reuso simulado e encerramento cobertos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_session_usage.md). VM1–2 verdes. Erro de enumeração não vira folha sem filhos. A redução dos máximos por objeto usa a ordem existente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_stages_off.md). OFF1–2 e seis controles passaram. O modo v2 ativo acrescenta uma leitura atômica por evento. Latência pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_alloc_split.md). Os três destinos do alocador foram compostos. Medição real ainda pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/plano_catalogo_sites.md). Plano de vínculo de sites por raiz e variante, com limites da amostra.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_site_catalog.md). Scanner e vínculo de decisões por variante. 203 lacunas de resolução permanecem nos dois recibos. Ver também a triagem CAT11.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_site_globs.md). Vínculo por operação em OP1 a OP3. GL1 a GL3 mantiveram incerteza nos dois globs externos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_site_macros.md). MA1 a MA3 preservam a pendência de macro opaca e verificam guardas, sombra e vínculo de operação.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_edb8dc45.md). O scanner distingue o iterador do corpo e registra encaminhamento local sem inferir cobertura.

29/12/2026 · [Árvore](../docs/research/reconstrucao/tdd_profile_tree.md) e [seleção](../docs/research/reconstrucao/tdd_profile_selection.md). Pai causal entre threads da mesma abertura, tempo próprio, caminho crítico e comparação. `--trace` com limites declarados. CPU, espera, alocações e propagação entre processos seguem pendentes.
