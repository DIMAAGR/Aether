# AET-249 · custos e diagnóstico do Binder

Base `be2f97b1`. Frente pacotes, onda 1 da AET-241. Somente fatos contados em fixture.

**Contrato.** Handles, contagens de referência, ordem de emissão, recusas, kinds de erro e texto dos avisos não mudaram. A autorização continua sob o mesmo guarda de política que envia a parcela.

**Mudança.**

* `Objects.handles` associa o endereço do objeto ao handle importado. O endereço é único enquanto a referência guarda o `Arc`. `update` e `revoke_exports` removem o par junto da referência.
* `read_parcel` lê a tabela de offsets numa chamada, limitada por `MAX_OFFSETS` antes da leitura. `received_socket` é o dono da verificação de socket dos tipos 3, 5, 10, 11 e 17.
* `once` em `domain/request.rs` guarda a resposta de `binder_transfer` durante uma parcela. `Parcel::transfer` continua perguntando por objeto, porque um caso congelado fixa esse contrato.
* `Domain::connected` é o dono da recusa `NotConnected` em 18 métodos. `node_counts` responde `PermissionDenied` e ficou fora.
* Os avisos de `device`, `context`, `delivery`, `supervise_observed`, `HostClient` e `HostService::run` usam escrita infalível. Com stderr fechado `eprintln!` interrompia a thread, e em `revoke` isso ocorria com o lock do contexto preso.

Rejeitado: guardar a decisão de política entre parcelas, porque esconderia revogação. Rejeitado: unificar os mapas de status do cliente, porque cada opcode tem kinds próprios.

| Caso | Red | Green | Contagem |
|---|---|---|---|
| R249-BDC1 `test_known_object_found_without_a_scan` | 102159.kC0ZnczQ | 102231.8jw3iBGK | 512 para 0 comparações |
| R249-BDC2 `test_offsets_in_one_read` | 102201.MAShozf5 | 102231.oIwJYWaG | 67 para 4 leituras com 64 objetos |
| R249-BDC3 `test_socket_kinds` | 102202.GmipcU3v | 102233.pzo9E88E | 4 verificações para 1 dono |
| R249-BDC4 `test_one_transfer_decision` | 102143.B58OWq7O | 102233.LAymfC18 | 17 para 2 consultas |
| R249-BDC5 `test_closed_stderr_never_stops_the_broker` | 150644.6v88DkmA (saída 101 com stderr fechado) | 150711.0TTzERpb | mesmas seis linhas com leitor aberto |
| R249-BDC6 `test_one_remote_owner` | 150645.XdAVjCzY (17 cópias) | 150711.h5kBTVi4 | uma cópia em `connected` e a de `node_counts` |

Preservação com saída 0: `binder_owners` (test_parcel, test_domain, test_rights, test_transport), `binder_domain` (3), `binder_submission` (3), `binder_clear_capture` (3, montagem passou a extrair `once`), `transport_buffer` (test_access, test_submission), `binder_observation` test_budget e `binder_arena` test_loopers.

**Limites.** BDC5 executa `looper_command`, `late_pickup` e `revoke`. Nos laços de serviço e no supervisor a prova é estrutural, pela ausência de `eprintln!`. `binder_release` não roda na árvore atual porque abre `binder/domain.rs`, removido em `e8b1e115`, antes desta frente. Os serviços vold, netd, storaged e gatekeeper ainda usam `eprintln!`.

**Reversão.** Restaurar os arquivos de `binder` listados na evidência e o ajuste em `binder_clear_capture.py`.
