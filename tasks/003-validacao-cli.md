# AET-003 — Validar diagnósticos e contenção de falhas

**Estado** — Concluída.

**Dependências** — [AET-002](002-execucao-elf-minima.md).

## Entrega

Evidência reproduzível de que a CLI distingue entradas fora do recorte de falhas durante a execução e relata os resultados pelo terminal.

## Critérios de conclusão

- [x] Confirmar que ELF truncado, ABI errada e ELF compatível somente com 4 KiB são rejeitados antes da execução, com diagnósticos distintos.
- [x] Confirmar que uma falha controlada encerra somente o filho e que a CLI reporta o encerramento.
- [x] Repetir o caso válido e registrar resultados, limitações e referência na matriz de compatibilidade.

## Evidência

No macOS 27.0 (26A428) ARM64, com Rust e Cargo 1.100.1 e Android NDK r28c, `cargo test --all-targets` passou os 14 testes. O teste de entradas inválidas cria cópias da fixture com truncamento, `e_machine` de x86-64 e `p_align` de 4 KiB, e verifica os diagnósticos `formato`, `abi` e `alinhamento`, todos com saída 3 antes do mapeamento. Na [AET-065](065-native-probe-42.md), o caso de 4 KiB passou a usar `libaether_fixture_4k.so`, a mesma fonte linkada pelo NDK com páginas de 4 KiB, que também é rejeitado por alinhamento.

`libaether_fault.so` contém uma função que gera um trap ARM64. O filho terminou por `SIGTRAP` e a CLI reportou a falha com saída 5. A chamada válida seguinte com `2 5` retornou `2005` com saída 0 e regiões `r--`, `r-x` e `rw-`.

```sh
tests/fixtures/elf-minimal/build.sh
cargo test --all-targets
cargo run -- call tests/fixtures/elf-minimal/build/libaether_fault.so aether_fixture_trap
cargo run -- call tests/fixtures/elf-minimal/build/libaether_fixture.so aether_fixture_combine 2 5
```

A prova verifica contenção de uma falha por sinal. Isolamento de acesso a recursos depende da [AET-037](037-perfil-runner-macos.md). Timeout, falhas de recolhimento e pipes herdados continuam no [registro técnico](../docs/engineering/revisao-execucao.md#riscos-e-defeitos-fora-da-refatoração).

[Plano de validação](../docs/engineering/validacao.md) · [Matriz de compatibilidade](../docs/compatibility/matriz.md)
