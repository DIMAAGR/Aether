# AET-094 — Estabilizar os testes unitários dependentes de intervalo

**Estado** — Planejada. Registra uma instabilidade preexistente, observada antes da AET-093, para não a confundir com regressão funcional. A baseline original não é enfraquecida enquanto a tarefa não for executada.

**Dependências** — Nenhuma. Independente da AET-093.

## Contexto

Alguns testes unitários conferem que um intervalo de endereços foi liberado, ou que um `mmap` anônimo caiu num endereço livre, logo após `munmap`. No processo compartilhado do `libtest`, com testes em paralelo, outra thread pode mapear memória no mesmo intervalo virtual entre a liberação e a verificação, o que faz o teste falhar de forma intermitente.

O módulo `src/shared/testing.rs` já oferece `isolated(...)`, que reexecuta o teste num processo próprio com uma única thread, e vários testes o usam por esse motivo. Os testes afetados abaixo ainda não o usam.

## Observação

Numa cópia limpa de `main` (sem as mudanças da AET-093), `cargo test --all-targets` falhou de forma intermitente em cerca de 3 de 25 execuções, com mensagens como:

- `platform::macos::memory::anonymous::tests::fixed_map_replaces_with_zeroed_pages_and_never_executes`: `assertion failed: is_free(at, 2 * page)`.
- `subsystems::linux::memory::image_tests::protects_guest_image_by_purpose_and_seal`: `N região(ões) continuam mapeadas após munmap`.
- `subsystems::linux::memory::...`: `Pending("mremap fora do espaço do convidado")`.

A causa é a corrida descrita acima, não uma falha de contrato: cada teste passa quando executado isolado ou com `--test-threads=1`.

## Critérios de conclusão

- [ ] Identificar os testes que conferem intervalos liberados ou endereços livres sem isolamento.
- [ ] Reexecutá-los por `isolated(...)` ou por outro mecanismo que garanta ausência de corrida, sem reduzir a cobertura.
- [ ] Demonstrar estabilidade em muitas execuções repetidas de `cargo test --all-targets`.
- [ ] Preservar a baseline do M00 e os contratos verificados por esses testes.

## Fronteira da prova

A tarefa trata apenas do determinismo da execução paralela dos testes. Não altera o comportamento de produção nem relaxa nenhuma verificação de contrato.
