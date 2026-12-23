# AET-203 — Sessão do SystemServer e executor de testes sem Python

**Marco:** M08 · **Estado:** Planejada · **Depende de:** AET-148

**Origem.** Restante do aceite 3 da [AET-148](148-sessao-rust.md), movido do M07 para o M08 por decisão do mantenedor em 23/12/2026. O QuickCore, regime dos apps instalados e do pacote público, já não usa Python.

## O que resta

- `src/core/app/activity.rs` ainda inicia o adaptador em Python nos regimes com SystemServer.
- `src/interfaces/cli/mod.rs` inicia em Python o executor das campanhas de `aether test`.
- `tests/support/dashboard/request.py` alimenta o seletor do painel.

O detalhe por função está no [aceite pendente da AET-148](148-sessao-rust.md#aceite-ainda-pendente).

## Critérios de aceite

- [ ] Instalar, reabrir, executar temporário e headless sem Python no `PATH`, com os processos observados sem interpretador.
- [ ] `aether test` executa as campanhas pelo executor em Rust, com os mesmos casos, saídas e códigos.
- [ ] Os controles negativos atuais continuam reprovando, e o laboratório mantém oráculos independentes.
- [ ] Tempo de abertura e memória comparados com o adaptador atual, sem regressão.
- [ ] Matriz da AET-148 e M00 no encerramento do lote.
