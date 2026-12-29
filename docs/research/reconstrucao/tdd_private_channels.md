# AET-251 · Retirada definitiva nos demais canais privados

29/12/2026, sobre be2f97b1. macOS 27.0, rustc 1.100.1. Continua [tdd_unix_retire.md](tdd_unix_retire.md) e fecha as linhas 3 a 9 e 12 a 14 da [triagem](triagem_shutdown_d914.md). Recibos run-20261229-.

## Contrato

Retirar um canal proíbe novas escritas por qualquer duplicata, mostra o fim ao par e acorda quem já dorme numa escrita. No Darwin `shutdown(Both)` falha com ENOTCONN quando o par já encerrou só a escrita, e nenhuma das três coisas acontece. `platforms::unix_stream::retire` encerra cada direção separadamente. Ele acorda e retira. Não prova que a thread terminou: isso continua com join, saldo do contador ou contagem de `Arc`.

## Decisão por canal

Cada prova usa par Unix real, a função de produção extraída, uma duplicata aberta e o par em meia saída.

| Linha | Canal | O que o Red mostrou | Decisão |
|---|---|---|---|
| 3 | endpoint.rs, prontidão | Nada. O canal atende um pedido, `revoke` e o publicador fecham suas cópias no mesmo escopo e o par vê o fim em até 2 s nos cinco estados | Mantido `Both` |
| 4 | Bridge::end | Escritor de um par continuou dormindo. `ended` impede uma segunda tentativa e o escopo não sairia | Migrado |
| 5 | Bridge, par `stop` | As duas pontas são deste objeto e nenhuma faz meia saída | Mantido `Both` |
| 6 | Policy::exchange | `usable` já impedia novo pedido, mas o par esperava o fim enquanto a política vivesse | Migrado |
| 7 | FileBridge, fim do trabalhador | O app esperava o fim enquanto a sessão guardasse o objeto | Migrado |
| 8 | FileBridge, Drop | Trabalhador preso na confirmação que ninguém lê sobreviveu ao dono, com o arquivo aberto | Migrado |
| 9 | Pages::end | `web-writer` ficou preso e a fila não voltou ao contador | Migrado |
| 12 | StopAudio | Escritor de cada lado continuou dormindo, e o join vem logo depois | Migrado |
| 13, 14 | Neighbors, leave e Drop | A duplicata ainda escrevia | Migrado |
| 15 | visual_request/dispatch.rs | Não alterado nesta frente. A frente core já trocou a chamada | Fora do recorte |

O produto não faz hoje meia saída em todos esses pares. Nas linhas 12 a 14 a prova é do contrato do primitivo sobre o canal, não de uma falha observada em sessão.

## Janela, web_pages.swift

`stop` tinha dois defeitos, ambos reproduzidos com os métodos reais num piloto Swift sem WebKit:

1. A fila `writer` guarda o número do descritor. O cancelamento fechava o número na fila principal. Com a escrita atrasada, um par novo recebeu o número e a mensagem enfileirada.
2. `SHUT_RDWR` após o fim da outra ponta falhava, e a escrita presa seguia presa.

Agora encerra escrita e depois leitura, e o cancelamento enfileira o `close` na própria `writer`. Depois de `source = nil` nenhuma escrita é admitida, então o fechamento é o último trabalho da fila. A principal nunca espera por ela. Isso depende de `send` e `stop` rodarem na principal, como hoje. Se uma escrita não acordasse, o descritor vazaria, mas nunca seria reciclado com trabalho pendente. Alternativa rejeitada: `dup` para o escritor, que soma um descritor e mantém o par vivo.

## Casos

| Caso | Red | Green |
|---|---|---|
| R251-CNP1 test_file_end | 101119.GXTAM29k | 101152.vzxEG7T2 |
| R251-CNP2 test_file_drop | 101122.KDxOO47O | 101154.dHvZRgek |
| R251-CNP3 test_pages | 101124.HLa4FpvE | 101155.b45jj1v6 |
| R251-CNP4 test_bridge | 101127.pezj0IK3 | 101156.8J9MKmHj |
| R251-CNP5 test_policy | 101129.NEdtxMQ3 | 101156.wEC1nfdM, repetido em 102005.2tSjo3Nj após ajustar a montagem ao `query_all` (101922.WMKd4Ivv não compilava) |
| R251-CNP6 test_audio | 101132.Hy1JjFIn | 101159.iBanBwof, repetido em 101716.4ZGawH2T |
| R251-CNP7 test_neighbors | 101135.Y2V9TDog | 101200.FjmT1LoR |
| R251-CNP8 test_readiness | controle de canal mantido | 101135.eDoak1xJ, 101201.zXfEZfW9 |
| R251-CNW1 test_recycled | 101254.nXFw4xaR | 101352.aUAkjgkx |
| R251-CNW2 test_blocked | 101320.K6YHzQbU | 101416.BXBRlRHG |

Casos anteriores repetidos depois de receberem o primitivo na montagem, sem mudar expectativa: AndroidEdges.test_bridge, AndroidInputs web_end e backlog, WorkerDomains cleanup e diagnostic, BinderBridge shutdown, BinderOwners principals e closing, ObservationControls nos dois.

## Limites

Não cobre AET-240: uma thread em `recv` sem prazo pode não acordar com nenhum `shutdown`. Continuam expostos `FileBridge::serve` e `Frame::read` da ponte. A marca `closed` do FileBridge também é ligada no erro e não prova CLOSE aceito. Sem Aether, app, compilação completa, latência ou M00. A reversão repõe as chamadas anteriores e reabre os casos acima.
