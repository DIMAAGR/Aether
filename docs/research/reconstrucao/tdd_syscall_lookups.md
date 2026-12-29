# AET-251 · Consultas repetidas dentro de uma chamada de sistema

Contrato preservado: errno, ordem das recusas, ordem SPACE → FILES, revalidação depois de soltar locks (`ptr_eq` de `sockets::message` continua) e W^X. Os números abaixo são contagens em dublês. Não são latência.

| Operação | Antes | Depois |
| --- | --- | --- |
| read de arquivo [consultas, SPACE, FILES] | 10, 1, 4 | 3, 1, 1 |
| read de par Unix stream | 4, 0, 3 | 5, 1, 1 |
| read de pipe | 5, 1, 4 | 7, 1, 1 |
| read de contador não bloqueante | 11, 1, 4 | 13, 1, 1 |
| read de socket IP / pacotes | 1, 0, 1 / 2, 0, 2 | 2, 1, 1 / 3, 1, 1 |
| sockets (endpoint, message, receive_from, send_to, pair_io), FILES | 2 a 4 | 1 |
| fstat de arquivo, consultas | 5 | 1 |
| poll: arquivo / pipe / IP / ausente | 4 / 6 / 6 / 6 | 1 / 2 / 2 / 2 |
| epoll_ctl | 5 ou 6 | 2 |
| readv / writev / write no stdout | 5 / 3 / 6 | 2 / 2 / 3 |
| BINDER_WRITE_READ, SPACE na admissão do cabeçalho | 2 | 1 |
| parcel sem objetos, FILES | 1 | 0 |
| futex wake privado, SPACE | 1 | 0 |
| PR_SET_VMA_ANON_NAME, validações para 13 / 79 bytes / 79 cruzando página | 14 / 80 / 80 | 1 / 1 / 2 |

## Decisões

* `sockets::Route` classifica o descritor sob um único FILES e o resultado segue para a cópia. `read` classifica sob SPACE → FILES. Não arquivos ganham uma ou duas consultas e, em alguns casos, uma tomada de SPACE; em troca FILES cai para uma. Um classificador único sobre a mesma entrada fica em handoff, porque `descriptors/{opening,io,status}.rs` tem recibo SHA em `descriptor_owners`.
* `read_whole` mantém sua consulta `is_file`. Tentei removê-la e `host_owners::test_read_offset` reprovou (150725.CEkAJ3MM). Foi restaurada. Uma leitura acima de 1 MiB conserva esse lock.
* Futex privado: o endereço é só chave da fila. Quem espera compara a palavra segurando WAITERS e quem acorda armazena antes de tomar WAITERS, portanto SPACE não participa da serialização. Alinhamento e contagem positiva são recusados na mesma ordem. O wake compartilhado continua sob SPACE.
* `overlapping` devolve a janela ordenada de `owned` por busca binária. munmap, mremap, madvise, mprotect, late_code e o nome de VMA deixam a varredura linear. Com 4096 mapeamentos são 21 visitas. O laço mutável que sela RELRO em mprotect continua linear.
* O nome de VMA é lido por fragmento de página e cada fragmento é julgado antes do seguinte. Assim o primeiro problema em ordem (byte inválido, página ausente, `Pending`) continua respondendo.
* `write_read` faz leitura e teste de escrita do cabeçalho no mesmo guard, na ordem original. A resposta continua validada de novo ao ser escrita.

Rejeitado: agrupar a escrita de `revents` em poll (os casos fixam recusa por entrada), mudar PR_SET_NAME (`linux_runtime` fixa validação de um byte) e dividir `private_directory/mod.rs` e `memory/mod.rs`: só cerca de 142 e 305 linhas são produção, o resto são testes congelados.

## Recibos

Casos em `tests/reconstrucao/syscall_lookups.py`. O Red usa `AETHER_LINUX_COPY` com uma cópia de src/subsystems/linux na revisão be2f97b1. Os casos de contrato também passam nessa cópia.

| Caso | Red | Green final |
| --- | --- | --- |
| read_contract | contrato, base 101645.olCjzOKT | 150734.XiNUi3Ua |
| read_looks_once | 101646.0MTOkdh7 | 150735.kMTSOkVP |
| socket_contract | contrato, base 101645.FDGnDO2P | 150652.CFd2eWmj |
| socket_looks_once | 101645.ik99NXlE | 150652.1323vtGh |
| poll_contract | contrato, base 101831.JzmtM67A | 150653.cUrg9nVP |
| poll_lookups | 101839.xMmLHym8 | 150653.pS9JJtQK |
| epoll_contract | contrato, base 101906.M8AuqtiX | 150653.XStnGGp9 |
| epoll_lookups | 101906.RfddneHV | 150654.5YU26egs |
| stat_contract | contrato, base 101840.gBYgHvrr | 150654.3gInY1kN |
| stat_lookups | 101841.NjqNSzed | 150654.JOUsY9BM |
| parts_contract | contrato, base 101905.qg4tkyIV | 150655.W58zOyKm |
| sink_contract | contrato, base 101905.is9HLUYh | 150655.ZftXIbD1 |
| vector_lookups | 101906.tmwkxGto | 150656.qXAKwJqu |
| header_guard | 102002.diTicGVo | 150656.fBSAn7aA |
| plain_parcel_skips_table | 102003.pZJ14e0C | 150657.q5xIZ7AO |
| wake_contract | contrato, base 102220.4MCLO9Wg | 102219.wllN6JOU |
| private_wake_leaves_space | 102221.4uXLNw8l | 102219.jtaCy0k7 |
| window | 150635.9fvPSk7h | 150635.UW2gzAVI |
| name_contract | contrato, base 150614.35RqFWDk | 150613.676ulE27 |
| name_asks_by_page | 150615.a1mBZyoc | 150613.3Otr0owb |

Limites. Nenhum corpo foi conferido pelo Cargo. `window` compara a janela com a varredura linear em todas as faixas de um mapa pequeno e confere estruturalmente os cinco chamadores. A semântica de munmap, mremap, madvise e mprotect depende dos testes inline já existentes, ainda não executados. Reversão por grupo: cada linha da primeira tabela é independente, exceto `read`, que depende de `sockets::Route`.
