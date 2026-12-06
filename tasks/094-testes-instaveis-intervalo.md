# AET-094 — Estabilizar os testes unitários dependentes de intervalo

**Estado** — Concluída. Os testes que conferem intervalos liberados ou endereços livres passaram a rodar em processo próprio com uma única thread, sem alterar comportamento de produção nem relaxar verificação.

**Dependências** — Nenhuma. Independente da AET-093.

## Contexto

Alguns testes unitários conferem que um intervalo de endereços foi liberado, ou que um `mmap` anônimo caiu num endereço livre, logo após `munmap`. No processo compartilhado do `libtest`, com testes em paralelo, outra thread pode mapear memória no mesmo intervalo virtual entre a liberação e a verificação, o que faz o teste falhar de forma intermitente.

O módulo `src/shared/testing.rs` já oferece `isolated(...)`, que reexecuta o teste num processo próprio com uma única thread, e vários testes o usam por esse motivo. Os testes afetados abaixo ainda não o usavam.

## Observação

Numa cópia limpa de `main` (sem as mudanças da AET-093), `cargo test --all-targets` falhou de forma intermitente em cerca de 3 de 25 execuções, com mensagens como:

- `platform::macos::memory::anonymous::tests::fixed_map_replaces_with_zeroed_pages_and_never_executes`: `assertion failed: is_free(at, 2 * page)`.
- `subsystems::linux::memory::image_tests::protects_guest_image_by_purpose_and_seal`: `N região(ões) continuam mapeadas após munmap`.
- `subsystems::linux::memory::...`: `Pending("mremap fora do espaço do convidado")`.

A causa é a corrida descrita acima, não uma falha de contrato: cada teste passa quando executado isolado ou com `--test-threads=1`.

## Causa investigada por teste

A reprodução local (5 falhas em 30 execuções) e a leitura do código confirmaram, caso a caso, a corrida — e não uma falha real do gerenciamento de memória:

- `platform::macos::memory::anonymous::tests::fixed_map_replaces_with_zeroed_pages_and_never_executes` — `is_free(at, 2 * page)` logo após `unmap`; outra thread reaproveita o intervalo liberado.
- `platform::macos::memory::anonymous::tests::moved_pages_keep_content_and_protection` — `is_free(from, page)` logo após `move_pages`; mesma corrida.
- `subsystems::linux::memory::tests::guest_ranges_track_mapping_protection_and_release` — após `munmap`, o `mprotect` seguinte consulta `outside(...)` → `is_free` sobre o buraco liberado; se outra thread mapeou ali, o host vira `Outside::Host` e a syscall devolve `Pending` em vez de `-ENOMEM`.
- `subsystems::linux::memory::tests::mremap_moves_guest_pages_and_checks_the_source_first` — o `mremap` move a origem e depois confere que ela ficou desmapeada (`outside(...)` → `is_free`); outra thread pode ocupar a origem liberada e transformar `-EFAULT` em `Pending("mremap fora do espaço do convidado")`.
- `subsystems::linux::memory::image_tests::protects_guest_image_by_purpose_and_seal` — `image.release()` confirma `"nenhuma região restante"`; outra thread pode mapear o intervalo recém-liberado da reserva.
- `tests/abi.rs` (`full_width_callback_roundtrip` e `independent_stack_slots_and_narrow_return`) — os dois chamam `aether::runner::call` no mesmo processo; a liberação de um confunde a conferência `"nenhuma região restante"` do outro.

A suíte completa passou verde em `cargo test --all-targets -- --test-threads=1`, o que confirma que nenhuma dessas falhas é de contrato.

## Implementação

- `src/platform/macos/memory/anonymous.rs`: os dois testes passaram a `crate::shared::testing::isolated(...)`.
- `src/subsystems/linux/memory.rs`: os três testes (dois em `tests`, um em `image_tests`) passaram a `isolated(...)`.
- `tests/common/mod.rs`: novo auxiliar `isolated(name, body)`, análogo ao de `src/shared/testing.rs`, para os testes de integração (que ficam na raiz do crate e não têm prefixo de módulo no nome do libtest).
- `tests/abi.rs`: os dois testes passaram a `common::isolated(...)`.

Nenhuma verificação foi relaxada e nenhum comportamento de produção mudou; o paralelismo global do libtest permanece o padrão.

## Critérios de conclusão

- [x] Identificar os testes que conferem intervalos liberados ou endereços livres sem isolamento.
- [x] Reexecutá-los por `isolated(...)` ou por outro mecanismo que garanta ausência de corrida, sem reduzir a cobertura.
- [x] Demonstrar estabilidade em muitas execuções repetidas de `cargo test --all-targets`.
- [x] Preservar a baseline do M00 e os contratos verificados por esses testes.

## Resultado

- `cargo test --all-targets` (paralelismo padrão): **100/100 execuções consecutivas, 0 falhas**.
- `cargo test --all-targets --features jit-publication`: **100/100, 0 falhas** (a instabilidade independe do recurso).
- `cargo fmt --check`: ok.
- `cargo clippy --all-targets`: ok, com e sem `jit-publication`.
- `tests/verify.sh --android`: ok — 131/131 testes convencionais e 72/72 classificações diferenciais coincidem com o esperado; ponteiro de thread e relógio de CPU do ART conferidos.

[Evidência consolidada](evidencias/094-testes-instaveis.txt)

## Fronteira da prova

A tarefa trata apenas do determinismo da execução paralela dos testes. Não altera o comportamento de produção nem relaxa nenhuma verificação de contrato.
