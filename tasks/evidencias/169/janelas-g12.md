# G12.5 · Composição de janelas

Etapa C do [QuickCore](../../169-quickcore-autoridade.md), macOS ARM64, Android 15 r1. Conservar o principal do compositor e o proprietário da cena. Casos unitários usam a conversa G9 do Counter. A entrega do canal e o primeiro desenho em sessão continuam para a etapa D.

## Identidade da sessão

G12.5a sobre cfeee997. IWindowSession.aidl (bd811c681006db37) 69, 85 e 115 são síncronos, 161 e 372 são oneway. context_transport.rs 1200 entrega PID zero somente no segundo caso. O nó da chamada é a única chave da sessão. Conferir UID em todas, PID do dono no primeiro grupo e zero no segundo. O PID de drawn continua vindo do registro admitido.

Reprodução com PID zero nas chamadas 59, 64 e 79. Outro processo do mesmo UID não pode criar, redimensionar ou remover a janela na sessão. As recusas não avançam o contador ou o layout. Rustfmt dirigido 232712.4SFbYklo, biblioteca 232712.18NppX5x com 595 aprovados e oito ignorados, Clippy com e sem keystore 232756.A4OMiu8y e 232805.6Vl7pc8B. Na etapa D verificar os mesmos controles pelo broker real.
