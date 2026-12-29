# AET-252 · Trabalho repetido nas primitivas do hospedeiro

Base be2f97b1. Contratos, errno e ordem dos eventos não mudam. Os números são contagens, não medidas de latência ou memória.

| Operação | Antes | Depois |
|---|---|---|
| `PacketStream::receive_record` | 1 alocação do quadro por recepção | 0 depois da primeira, na mesma trava |
| `inet::outgoing` | 1 `getifaddrs` por endereço utilizável | 1 por consulta, nenhum sem endereço |
| `Meeting::next` | 1 kqueue e 2 registros por sessão | `poll` dos dois descritores |
| `window::packet::read`, cena de 8 camadas | 155 esperas | 11 |
| O mesmo, superfície e diálogo | 7 e 11 esperas | 3 e 4 |

**Escrito uma vez.** `fd_events::register` (7 lugares), `fd_events::set_socket_option` (rights, stream e inet), `status_flags` e `process::entropy`, que já existiam, e `escaped` no plist do launcher.

**Decisões.** O leitor da janela só junta campos entre os quais não havia conferência. Produtor, número e contagem de camadas continuam recusados antes de esperar o resto. Em `Meeting::next`, `stop` mantém a prioridade. `register` recebe uma mudança. `trace.rs` usa várias e ficou como handoff.

**Descartadas.** Juntar os registros de `ReadQueue::watch` mudaria o estado em falha parcial. `set_nonblocking` precisa de todas as flags. A leitura com MSG_DONTWAIT para propriedades não tem consumidor nesta frente.

| Controle | Red | Green |
|---|---|---|
| R252-HPR1 test_receive_buffer | 101203.D4HXYUc2 | 101345.duf3azX9 |
| R252-HPR2 test_interface_list | 101136.wyzVp4oz | 101455.Pd7OPDRI |
| R252-HPR3 test_registrations | 101137.SdCAltJ7 | 101348.9DpgTDQo |
| R252-HPR4 test_socket_options | 101205.syrJHPfU | 101349.E7vhHcJD |
| R252-HPR5 test_meeting_turn | 101140.k6KOApZ0 | 101351.DMwuq5Pq |
| R252-HPR6 test_single_readers | 101142.pwH1X6u3 | 101352.QsUznluy |
| R252-HPR8 test_window_records | 101853.q6Up8bHv | 101936.VoEaj1Nz |
| R252-HPR9 test_launcher_text | 102317.CVJ8ditL | 102319.9rDeGEgW |

**Limites.** O lado que recebe mantém 4100 bytes depois do primeiro uso. A lista de interfaces é lida depois das duas conexões. `Meeting::next` aloca um `Vec` por volta. `iosurface_hub/publication.rs` não foi compilado por piloto e `memory/file.rs` só em parte. A janela em Rust ainda não é aberta pelo produto. O teste legado de vetores em `window/tests.rs` depende do cargo.

**Reversão.** Cada linha da tabela volta sozinha. `register` e `set_socket_option` voltam com seus consumidores.
