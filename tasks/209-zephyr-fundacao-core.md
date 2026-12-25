# AET-209 — Zephyr Z01: fundação e integração mínima com o Core

**Estado:** Concluída em `25/12/2026` (`0.23.25+183`, `run-20261225-174754.tMNXyOw3`, `run-20261225-175214.XuY5yW0n`; remedir `T0→T8` sob host ocioso/pressão `Normal` continua acompanhado em [AET-219](219-zephyr-benchmarks.md)).  
**Trilha:** Zephyr (`Z01`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Criar a fundação mínima funcional do Zephyr sem regressão mensurável de desempenho, encapsulando os caminhos atuais de `angle.rs`, `presenter.rs` e `display/`:

- `src/core/contracts/graphics.rs` — contratos mínimos (`GraphicsBackend`, `PresenterBackend`, `LifecycleState`, `TransitionError`, `GraphicsCapabilities`, `ResourceBudget`, `GraphicsSessionDescriptor`) com despacho estático/enums `Copy` (sem `Box<dyn Trait>`, locks ou heap no caminho quente).
- `src/core/app/graphics.rs` — coordenação de sessão gráfica (`presenter_backend`, `session_for_backend`, `backend_for_angle_request`), ligada a `activity/angle.rs` e `activity/presenter.rs`.
- `src/subsystems/zephyr/` — `mod.rs`, `lifecycle.rs` (`SessionLifecycle`) e `runtime.rs` (`DEFAULT_BUDGET`, `angle_metal_capabilities`, `software_capabilities`, `GraphicsSession`), somente módulos com código real.

## Checklist de implementação

- [x] Organização compatível com `RULES.md` e sem ciclos de dependência (`core/mod.rs` expõe `pub(crate) mod contracts;`, `zephyr` sem acoplamento a `android`).
- [x] Contratos mínimos com despacho estático/enums `Copy` (zero `Box<dyn Trait>`, locks ou alocações no caminho quente).
- [x] Nenhum arquivo vazio, abstração especulativa ou módulo sem código real criado em `src/subsystems/zephyr/`.
- [x] Caminhos existentes (`angle.rs`, `presenter.rs`, `display/`) encapsulados preservando comportamento integral.

## Checklist de validação

- [x] Suíte de testes e compilação (`run-20261225-174754.tMNXyOw3`): `1288/0/20` (`--lib --features keystore`), `55/0/3` (`dashboard`), `cargo check --no-default-features` limpo, binários `0.23.25 (build 183)`.
- [x] Benchmark `Z11` (`run-20261225-175214.XuY5yW0n`, `target/profile/zephyr-z01/z00-bundle.json`): memória em repouso sem regressão (`counter` `197,4 MiB` vs `192,7`, `math` `201,2` vs `204,6`, `uptodown` `299,7` vs `307,5`; `CLI` `6,3 / 6,4 / 10,6 MiB`). Melhores amostras `T0→T8` alinhadas à `Z00` (`counter 2092,0 ms`, `math 2405,9 ms`).
- [ ] Remedir medianas `T0→T8` em host ocioso com pressão `Normal` (na `Z01`, `loadavg` estava em `15,33–15,69`, swap `6144 MiB` e `uptodown` run 1/5 registrou `interação durante o repouso`) — consolidado na [AET-219](219-zephyr-benchmarks.md).
