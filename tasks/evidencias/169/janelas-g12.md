# G12.5 · Composição de janelas

Etapa C do [QuickCore](../../169-quickcore-autoridade.md), macOS ARM64, Android 15 r1. Conservar o principal do compositor e o proprietário da cena. Casos unitários usam a conversa G9 do Counter. A entrega do canal e o primeiro desenho em sessão continuam para a etapa D.

## Identidade da sessão

G12.5a sobre cfeee997. IWindowSession.aidl (bd811c681006db37) 69, 85 e 115 são síncronos, 161 e 372 são oneway. context_transport.rs 1200 entrega PID zero somente no segundo caso. O nó da chamada é a única chave da sessão. Conferir UID em todas, PID do dono no primeiro grupo e zero no segundo. O PID de drawn continua vindo do registro admitido.

Reprodução com PID zero nas chamadas 59, 64 e 79. Outro processo do mesmo UID não pode criar, redimensionar ou remover a janela na sessão. As recusas não avançam o contador ou o layout. Rustfmt dirigido 232712.4SFbYklo, biblioteca 232712.18NppX5x com 595 aprovados e oito ignorados, Clippy com e sem keystore 232756.A4OMiu8y e 232805.6Vl7pc8B. Na etapa D verificar os mesmos controles pelo broker real.

## Liberação de referências

G12.5b sobre eb024c99. HostService.watch retém o handle e pede aviso de morte. A liberação correspondente usa HostService.forget, com reconhecimento de morte apenas quando chegou o aviso. O gerente compartilhando o mesmo callback do mesmo processo retém uma vez. A última liberação ou a morte o solta. IWindow é liberado ao remover, encerrar a sessão ou receber o aviso. O fechamento da cena e do canal precede a liberação da referência. Uma falha desta é registrada. Em D verificar os saldos no broker, inclusive encerramento do domínio e corrida entre último release e morte.

Rustfmt 232920.SIssfdru, biblioteca 232920.rd7v3Q31 com 595 aprovados e oito ignorados, Clippy com e sem keystore 233004.KJ8UB7E2 e 233013.hn3xE0Hu. Controles unitários conferem quantidades e distinguem morte, liberação parcial, remoção e notificações repetidas.
