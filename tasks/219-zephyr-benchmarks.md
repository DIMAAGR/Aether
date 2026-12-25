# AET-219 — Zephyr Z11: benchmarks contínuos antes/depois por estágio

**Estado:** Planejada (acompanha `Z01–Z10`) · **Depende de:** [AET-208](208-zephyr-auditoria-baseline.md).  
**Trilha:** Zephyr (`Z11`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Manter comparação reproduzível antes/depois para cada estágio do Zephyr, separando inicialização fria e quente, séries intercaladas quando houver dúvida de dispersão, `phys_footprint` por processo (`aether`, `angle_display`, `aether-window`, `graphics-allocator`, `aether (app)`), `T0→T8`, `frame_time p50/p95/p99`, bytes copiados, pressão de memória, alimentação e carga do host.

## Critérios de conclusão

- [ ] Comparativo publicado em `docs/architecture/zephyr.md` e `docs/progress/engineering-log.md` para cada entrega `Z01–Z10`.
- [ ] Regressão de desempenho ou memória bloqueia promoção do novo caminho padrão (mantendo fallback A/B).
- [ ] Nenhum resultado apresentado sem amostras individuais, mediana, dispersão e condições do Mac M3 8 GB.
