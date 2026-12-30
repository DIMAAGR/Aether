# AET-242 · Governança do código e inventário das provas

AET-241/248 · `133mkRxy` conferiu 3.830 linhas presentes e 1.268 exclusões pelas regras vigentes, nenhuma linha parcial, ausente ou sem vínculo após incluir o contrato QGK e a rodada por pastas. `CUUhz5tw` aprovou a conferência de consumidores. Controle independente de legado ainda aponta 16 caminhos.

[Partição por frente](../docs/research/reconstrucao/frentes_onda2.md) · verificados hashes das oito filas, unicidade de arquivo por bloco e cobertura integral dos pares fila e linha.

[Correção do catálogo focal](../docs/research/reconstrucao/core_onda2.md#seletor-da-segunda-onda-após-1f1dd986) · 84 nomes de biblioteca localizados, 17 casos movidos. Regras e inventário congelado preservados.

Plano de correção do seletor focal após `8gqN7c3M`. Reconciliar os 17 testes da campanha listados pelo Rust em `WUMsImuk` fora do namespace exigido. Manter IDs, features, corpos, controles negativos e nomes legados. Verificar o catálogo inteiro, a listagem de biblioteca e a execução exata desses 17 casos. Não alterar focused.py nem congelar nova baseline.

[Reconciliação dos destinos](../docs/research/reconstrucao/core_onda2.md#mapa-de-destinos-após-2f965ade) · migration.py aprovado e cinco testes aprovados. legacy.json preservado.

Reconciliação do mapa em `2f965ade`. Comparar origens e destinos com o índice Git, preservar a base original, registrar adições com sua procedência no suplemento e controlar arquivos sem vínculo sem ampliar exclusões. Para ativos sem tarefa explícita no commit, a AET-242 registra apenas a custódia do inventário. Revisão de métodos, consumo e execução exigem evidências independentes.

30/12 · [Governança incremental](../docs/research/reconstrucao/requisitos.md#piloto-de-governança). Catálogo de 34 requisitos. Duas provas determinísticas, 32 sem comprovação no piloto. Três permissões excedentes retiradas da política de arquitetura. As oito filas permanecem abertas.

30/12 · Fase 3, extensão [requisitos da AET-241](../tools/architecture/requirements.tsv). Reutilizar governance, inventário de chamadas, decisões e GitNexus. Antes da alteração do coletor, testar raiz adicional, permissões de camada excedentes, substituição ou retirada de critérios, laudo genérico e expiração por consumidor. Exercitar o caminho real sobre a recuperação de diretórios em f2d5629c. Relatório incremental independente da bateria do marco. Manter o comando anterior e as oito filas sem mutação. Ausência de prova e conflito entre política e regra bloqueiam o aceite. Reversão pela retirada da opção incremental.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Ferramentas de engenharia. Dependências — Aprovação do plano.

## Fronteira e execução

O índice de referências ignora aliases relativos, macros e parte das features. Iniciar em Cargo.toml, lib.rs, build.rs, tools/architecture e workflow dedicado. [Análise do recorte](../docs/research/reconstrucao/dependencias.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Fixar inventário e versões, resolver módulos e exportações por configuração e comparar arestas, APIs e cópias com a abertura. Isolar os casos novos antes do primeiro teste do produto.

## Contraprova e recuperação

R242 · Um crate mínimo introduz dependência indireta de shared para app por alias e ciclo com reexport. Um homônimo local e um teste condicionado não violam o produto.

Um grep perde reexports. Se a resolução divergir, preservar relatórios e bloquear a migração afetada, retornando ao manifesto congelado.

## Critérios de aceite

- Detectar ambas as violações com caminho e origem, manter zero falso positivo nos controles e recusar identificador de teste inexistente. Publicar todos os itens sem resolução, sem convertê-los em aprovação.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · Implementada a ferramenta isolada com [inventário](../docs/research/reconstrucao/tdd_inventario.md), [executor](../docs/research/reconstrucao/tdd_executor.md), [fronteiras](../docs/research/reconstrucao/tdd_fronteiras.md) e [métricas](../docs/research/reconstrucao/tdd_metricas.md). Quinze testes próprios com execuções individuais. Manifesto congelado antes do produto. Pendem a integração final com CI, validação de perfis e resolução de lacunas em macros, aliases e visibilidade efetiva. A verificação isolada permite iniciar os cortes 243 e 244, sem aprovação de bateria.

R242-HEADLESS isolou sete definições necessárias com e sem keystore. [Compilação sem a feature e TDD](../docs/research/reconstrucao/tdd_fronteiras.md#descoberta-durante-a-integração). O ajuste do manifesto ficou limitado às constantes, preservando os demais hunks locais.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_resolucao.md). Quatro controles novos de resolução e um do executor passaram isoladamente. Permanecem em aberto macros, reexportações convergentes, globs externos e a execução sobre o produto.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_chamadas.md). Varredura física disponível com --calls. Revisão semântica em andamento por contrato, incluindo laços e invalidações.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_chamadas.md). Fila por método com invalidação por alteração do arquivo e recibos de casos isolados do host. Acompanhar quem chama cada método e o custo de execução em laço.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_macro_arguments.md). MAC1 e MAC2 aprovados. Modo separado para argumentos sem expansão de macros. Conferência de bindings e condições por método permanece manual.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_review_scope.md). R242-Q4 passou. Inventários e decisões específicos de src, Admin e Studio. O recibo de cada execução conserva a origem.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_review_positions.md). Q1–6 verificaram o vínculo explícito entre posições e assinaturas. Conferidas as duas árvores sem absorver edições locais.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_settings_scope.md). Q4 ampliado para quatro raízes passou. A tabela da interface separa os 24 callbacks opacos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_governance.md). Relatório manual preparado, cinco controles focais aprovados. Execução integrada pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_target_catalog.md). Alvo manual, seleção exata e conferência do catálogo independente do legado.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_consumer_links.md). CI6 controla falha isolada do vínculo e independência da compilação.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_common_adapters.md). Ferramenta com histórico fixado e recontagem por gramática, sem eliminar a revisão de linhagem.

29/12/2026 · [Evidências](../docs/research/reconstrucao/prontidao_suite_ea1c.md). PF1–PF3 e SITES conferiram seleção e diagnóstico sem executar a suíte.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_4dcc1f15.md). Plano e adaptadores de caso isolado preparados. Vínculo aos artefatos reais e coordenação ainda pendentes.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_python_receipt.md). PYR1–4 verdes. Recibo de uma tentativa com identidade, saídas parciais e causas. Conferência independente da aprovação.
