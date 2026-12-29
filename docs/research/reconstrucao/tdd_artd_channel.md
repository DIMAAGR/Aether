# AET-248 e AET-249 · Vida do controle de artd

Investigação de d914a80a. A proposição para o canal privado distingue três estados. Antes de um pedido efetivamente enviado não há resposta a consumir. Após o envio, só um byte de resposta definido como sucesso permite pedir nova geração. Em erro de leitura ou resposta terminal a posse local não deve permitir uma segunda transferência. O erro original e os códigos públicos permanecem.

## Caminho

* Em core/app/activity/binder_domain/participants.rs:96–99 a composição entrega uma ponta ao processo da autoridade e a outra ao Supervisor. Em session_broker.rs:77,110–123 o descritor entra em supervise_observed_session. Em binder/context_transport/mod.rs:382–411,549–599 a autoridade só o retira para ServiceManager. Exige canal, nome ctl.interface_start, valor aidl/artd, durable e authorize_artd_start. Em binder/domain/authorization.rs:127–145 a decisão depende do gerente ativo, contexto de propriedade e política. As guardas não atravessam a espera da resposta.
* Em properties/service.rs:462–526 o mesmo participante processa sequencialmente múltiplas conexões. A operação v2 executa a callback e responde com seu status. Uma falha de resposta encerra aquela transação sem replay, mas não encerra o serviço. O mesmo controle de artd era reutilizável depois de um erro. Não há reentrada da callback em serve nem invocação concorrente sobre a mesma posse.
* Em request_artd, dois prazos de 2 s protegem sentidos diferentes. A cada solicitação cria-se par novo, envia-se uma ponta e lê-se uma resposta de um byte. Em platforms/macos/unix_rights.rs:28–34,45–85 uma transferência de socket passa por in_transit::keep antes da tentativa de envio do marcador, com retenção temporária e recibo (in_transit.rs:18–27,40–61). Tentar enviar de novo custa recursos mesmo quando o SO recusa a escrita. Distinguir falha de preparação ou envio sem marcador confirmado de uma resposta perdida depois da entrega.
* Em binder_domain/broker.rs:16–38 o supervisor do compilador roda em thread própria. Em binder_domain/artd.rs:68–105, endpoint validado por binder_domain/mod.rs:39–44, a resposta 1 aceita a geração, 2 preserva a anterior viva e dispensa o novo endpoint. Ambos permitem outra solicitação. Na falha de start o supervisor tenta escrever 0 e sai. Byte desconhecido não é uma extensão admitida do protocolo. Não esperar confirmação adicional nem atribuir o erro ao próximo pedido. Handoff e queda do supervisor continuam sob o broker.
* O diagnóstico com eprintln! no ramo de erro do callback pode ele próprio falhar se o fluxo estiver indisponível. Registrar como unidade separada de falha de diagnóstico e resultado 0x20. Não misturar com a decisão de posse do controle nem alterar outros usos de shutdown em testes ou cancelamentos de leitura.

## Plano focal

R248-ACH1 test_terminal_read. EOF após meia desconexão e falha de leitura sem resposta. Confirmar erro original e que o mesmo proprietário não tenta outro envio. R248-ACH2 test_refusal. Recusa 0 e byte inesperado, sem aguardar outra resposta. Proteger duplicata do controle, ausência de segundo envio e descarte do servidor. R248-ACH3 test_reuse. Respostas 1 e 2 em ordem, geração seguinte, falha local antes de escrever, preservação de canal e de endpoint aceito. Diretório privado, UnixStream::pair real, marcador e direito representados por dublê em processo local com contador. Sem serviço Android ou subprocesso artd.

## Decisão e contrato

Em 4dd06fba mais a primitiva compartilhada, a referência mutável a Option<UnixStream> em request_artd preserva a posse exclusiva já transferida ao worker. O marcador enviado com sucesso delimita a transição. Erros em prazo, criação do par ou envio sem marcador confirmado propagam o erro sem invalidar o slot. Não há repetição automática. Falha de leitura conserva o io::Error e recusa terminal conserva a mensagem. Em ambos os casos retire desliga a escrita e a leitura separadamente, por melhor esforço, e a atribuição de None fecha o descritor local mesmo se a primitiva falhar. O endpoint provisório é descartado. Uma nova invocação direta encontra NotConnected antes de configurar prazos ou criar outro par.

O callback do ServiceManager testa primeiro a presença do supervisor e só então nome, valor, durabilidade e autorização, nessa ordem. A ausência devolve 0x20, sem novo par ou oferta. As aprovações anteriores não autorizam outra geração. A passagem por FnMut em properties/service.rs foi coordenada com a frente Android para reaproveitar o estado entre conexões, inclusive quando a resposta da transação anterior falha. O modelo síncrono, um proprietário por participante, dispensa RefCell, alocação ou trava adicional. A API de callback continua aceitando Fn. A unidade de propriedades prova a reutilização da closure em separado.

## Evidências de 29/12/2026

Em macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1, uma chamada por seletor exato na classe tests.reconstrucao.artd_channel.ArtdChannel, com os IDs do diretório privado run-20261229-. O comando usa a máscara anterior à coleta.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "$seletor"
```

| ID | Método | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- | --- |
| R248-ACH1 | test_terminal_read | 075038.5lvRwP7H | 075114.NSZpeMeX | 075134.W2aAIu8V |
| R248-ACH2 | test_refusal | 075041.RmTO9F85 | 075116.bV13pDx5 | 075135.yN7TojfP |
| R248-ACH3 | test_reuse | 075042.8GuSivGl | 075117.SWKj6W88 | 075136.3mYMoHpD |

No Red o primeiro controle contou duas tentativas de envio onde cabia uma. Nos outros dois um pedido indevido consumiu uma confirmação excedente enfileirada pela fixture depois de 0. Essa resposta extra é sintética e não afirma que o supervisor real a envie. No Green os três controles passaram, incluindo WouldBlock, byte 255, descarte do endpoint de 2 e escrita nos endpoints independentes aceitos em 1. O Refactor reuniu as recusas no callback mantendo o curto-circuito e documentou o limite do protocolo. Cada repetição executou exatamente um teste com sucesso.

A montagem usa unix_retire.host e a função real request_artd, com socket local duplicado. A instrumentação mede tentativas de transferência, bytes observados no par e sobrevivência dos endpoints. Não mede latência, custo da transferência real por SCM_RIGHTS, comportamento de um daemon ou resposta do serviço de propriedades no produto integrado. A recusa por ausência é proteção local mesmo quando um duplicado não pode ser desligado. Nenhuma execução de legado, Cargo ou bateria neste corte.
