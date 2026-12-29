# AET-253 · Preservação do isolamento e fechamento da migração

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Revisão transversal por dono. Dependências — AET-249, AET-250, AET-251, AET-252.

## Fronteira e execução

A fronteira atravessa build.rs, assets de tests, manifestos, admissões, volume, Binder, memória, FFI, processos e logs. [Análise do recorte](../docs/research/reconstrucao/invariantes.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Concluir controles novos de segurança, concorrência, integração e custo. Identificar entradas de produção em includes e preservar hashes. Fechar ledger por consumidor e por operação antes das baterias.

## Contraprova e recuperação

R253 · Negar pacote trocado, caminho alheio, escrita executável e capability revogada em todos os modos. Controlar acesso permitido, cancelamento e recuperação.

Não criar novo mecanismo de segurança. Suspender a rota afetada, preservar evidência e reverter a última unidade de posse consistente.

## Critérios de aceite

- Zero autorização extra, efeito parcial, vazamento ou origem sem dono. Cobrir 100% da lista de migração e justificar cada exclusão. Manter legacy e fixtures intactos.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_migration.md). M1–5 passaram. As 3642 origens estão contabilizadas. Ainda existem diferenças físicas e lacunas de integração.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_manual_evidence.md). Dois controles da comparação e oito de mensuração sintética. Coleta real pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_web_page.md). Resposta de outra página recusada em WP3. Desenho Android real ainda pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_consumer_links.md). Sete controles e verificação estática do índice. Entradas geradas e mutáveis são informativas.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_bench_capture.md). BEN9 a BEN16 com dados sintéticos. A aquisição nativa depende de coordenação e cobertura dos donos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/triagem_ben17.md). BEN17 coteja a sequência de Health com o encerramento e recusa erros tardios.

29/12/2026 · [Evidências](../docs/research/reconstrucao/prontidao_bench_ea1c.md). BEN18 e BEN19 alinham a intenção e o verificador e cobrem a agenda de Gate. Sem medição.

29/12/2026 · [Evidências](../docs/research/reconstrucao/plano_coleta_health.md). Montagens e contratos para O1 a O3 em Health, incluindo saldo de descritores. Ainda sem custo medido.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_health_audit.md). Capacidade e reprocessamento de série sintética conferidos. Não houve medição.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_traces_reference.md). Conferência das duas montagens por IR e binário otimizado. Medição continua pendente.
