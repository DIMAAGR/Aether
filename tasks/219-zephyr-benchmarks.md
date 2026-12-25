# AET-219 — Zephyr Z11: benchmarks contínuos antes/depois por estágio

**Estado:** Em andamento (contínua — acompanha `Z01–Z10`) · **Depende de:** [AET-208](208-zephyr-auditoria-baseline.md).  
**Trilha:** Zephyr (`Z11`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Garantir benchmark reproduzível **antes e depois de cada alteração** de desempenho do Zephyr, sem acumular mudanças não medidas individualmente.

## Metodologia obrigatória

- [ ] Mesmo hardware (MacBook M3 8 GB), mesmo APK/versão, mesmos dados, mesmo regime QuickCore, mesmo perfil/features, mesma resolução, escala e energia (quando possível).
- [ ] Registrar pressão de memória (`kern.memorystatus_vm_pressure_level`), `loadavg`, swap e alimentação.
- [ ] Separar execução fria e quente; usar séries intercaladas `ABBA` quando houver dúvida de dispersão.
- [ ] Mínimo de `5` execuções válidas por cenário viável, com mediana, dispersão e amostras individuais (percentis de cauda apenas com amostras suficientes).
- [ ] Separar benchmarks limpos de execuções instrumentadas; registrar falhas, timeouts e descartes com justificativa.
- [ ] Nunca somar indiscriminadamente memória compartilhada ou picos individuais de momentos diferentes.

## Grupos de métricas obrigatórias

- **Startup:** `T0→T8`, tempo até 1º frame recebido, 1º frame apresentado (`startup_first_frame`: `wait_app_us`, `sf_own_us`, `wait_presenter_us`), 1ª interação funcional, init Metal/ANGLE/apresentador, compilação de shaders e criação da 1ª superfície.
- **Memória:** `phys_footprint` por processo (`aether`, `angle_display`, `aether-window`, `graphics-allocator`, `aether (app)`), pico simultâneo, repouso `10/30/60 s`, privada vs compartilhada vs comprimida, recursos Metal, texturas, buffers, alocações acumuladas/vivas, memória liberada ao fechar e incremental por app adicional.
- **Renderização:** FPS, `frame_time p50/p95/p99`, frames perdidos/redundantes, draw calls, command buffers, render passes, pipeline switches, bytes copiados/transferidos por frame, pixels efetivamente processados (damage tracking), readbacks, uploads, esperas síncronas e CPU/GPU utilization.
- **Segurança e estabilidade:** crashes, deadlocks, vazamentos, recursos órfãos, handles inválidos, falhas de sincronização, corrupção visual, isolamento entre apps, encerramento abrupto e recuperação.

## Formato padrão de entrega por estágio

| Métrica | Antes | Depois | Diferença |
| --- | ---: | ---: | ---: |
| Startup (`T0→T8`) | | | |
| Primeiro frame | | | |
| Pico de memória | | | |
| Repouso (`10/30/60 s`) | | | |
| CPU idle | | | |
| GPU idle | | | |
| Frame time p95 | | | |
| Cópias por frame | | | |
| Alocações por frame | | | |
| Processos residentes | | | |

## Evidências já coletadas

- [x] `Z00` baseline (`0.23.24+182`, `run-20261225-172308.WuvMZsq0`, `Warning`): tabela completa em [zephyr.md](../docs/architecture/zephyr.md#5-baseline-dinâmica-z00-02324182-run-20261225-172308wuvmzsq0) e `target/profile/zephyr-z00-map.html`.
- [x] `Z01` (`0.23.25+183`, `run-20261225-175214.XuY5yW0n`): repouso sem regressão (`counter 197,4`, `math 201,2`, `uptodown 299,7 MiB`); medianas `T0→T8` comprometidas por `loadavg 15,33–15,69` e swap `6144 MiB`.
- [x] `Z02` (`0.23.27+185` `run-20261225-181345.7c7g1gzQ` + `0.23.28+186` `run-20261225-182500.1725aFGr` + `run-20261225-182629.PmQw2a9n`).
- [ ] **Baseline limpa sob pressão `Normal` e `loadavg` baixo** (pendente desde `Z00`/`Z01` para isolar ruído de sistema operacional e picos de `10–16 s`).
- [x] `Z04`: [Legacy × Zephyr em ordem ABBA](evidencias/212/README.md#medição), aberturas quentes de Calculadora e Notes. Faltam aberturas frias e p95/p99.
- [ ] Comparativo antes/depois para cada entrega `Z04` → `Z06` → `Z03` → `Z05` → `Z07` → `Z08` → `Z09`.
