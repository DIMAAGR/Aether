# AET-209 — Zephyr Z01: fundação e integração mínima com o Core

**Estado:** Planejada (bloqueada até conclusão da [AET-208](208-zephyr-auditoria-baseline.md)).  
**Trilha:** Zephyr (`Z01`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Criar a fundação mínima funcional do Zephyr sem regressão mensurável de desempenho, encapsulando os caminhos atuais de `angle.rs`, `presenter.rs` e `display/`:

- `src/core/contracts/graphics/` — contratos mínimos (`GraphicsSession`, `GraphicsCapabilities`, `PresentationTarget`, `ResourceBudget`, etc.) com despacho estático/enums (sem `Box<dyn Trait>` nem locks no caminho quente).
- `src/core/app/graphics/` — coordenação de sessão gráfica e políticas globais pelo Core.
- `src/subsystems/zephyr/` — apenas módulos com código real (sem arquivos vazios).

## Critérios de conclusão

- [ ] Organização compatível com `RULES.md` e sem ciclos de dependência.
- [ ] Comportamento funcional preservado (testes unitários + regressão nos apps da baseline).
- [ ] Benchmark `Z11` antes/depois comprovando ausência de regressão em `T0→T8` e `phys_footprint`.
