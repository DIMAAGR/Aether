# AET-243 · Escrita de controle: admissão integral e limite sem rollback

Contrato. `memory/access.rs::write_control` admite a faixa inteira sob SPACE antes do primeiro byte. Página recusada (`false`) ou `Pending` em qualquer posição deixa a memória do convidado intacta. Essa é a única garantia de saída intacta: iniciada a cópia Mach, não há rollback, e um `false` posterior à admissão pode deixar um prefixo escrito. Quem deve contagem parcial ao convidado (streams) não usa essa função. O limite ficou no comentário da função. Atomicidade depois da admissão exigiria decisão de contrato própria e não foi proposta.

Consolidação. `metadata.rs` tinha cinco cópias privadas de travar SPACE, validar, `unsafe copy::write` e traduzir para EFAULT (copy_attribute, write_filesystem, readlinkat, write_stat_bytes, statx_record). `streams::read_stdin` e `fd_events::read_pipe` tinham outras duas. As sete usam `write_control`. Quatro leituras de até 256 bytes (user_serial, lsetxattr, utimensat, enable_verity) usam `read_control`. A leitura de 16 bytes de `epoll::control` e `binder::write_bytes` ficaram como estavam: a primeira tem montagem própria nos casos, a segunda é extraída por `binder_ioctl`.

| Caso | Red | Green |
| --- | --- | --- |
| test_pending_before_write | mutante abaixo | 150706.USdUwUQB |
| test_eager_mutant_is_caught (escrita página a página compila e é reprovada) | é o próprio controle negativo | 150707.5kb0BFuu |
| test_denied_page | contrato | 150707.r34Mvf6X |
| test_native_failure_keeps_prefix | contrato | 150707.vwbO8II8 |
| test_one_writer | 102056.aTgmzHmO | 150706.1GUZUDxl |

Limites. Host sintético, sem Mach real nem compilação Cargo. O caso de escritor único também recusa `unsafe` em `metadata.rs`. Reversão: devolver as cópias locais aos chamadores; `write_control` não mudou de comportamento.
