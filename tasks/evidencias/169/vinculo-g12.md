# G12.4 · Vínculo do processo

Etapa C, macOS 27 ARM64, Android 15 r1. [BindApplication](../../../src/subsystems/android/activity/bind.rs) e [ActivityAuthority](../../../src/subsystems/android/activity/authority.rs). Captura local de referência em tests/fixtures/quickcore/r1-counter-captures-g9.txt, mensagem 2.

## Serviços e fontes

Sobre `4367da77`, 19/12. ActivityManagerService.java 2870–2918 forma o mapa comum com até 21 entradas, somente quando a consulta retorna um serviço. Na captura do Counter há 20. O ausente é vibrator. O serviço vibrator_manager tem outro contrato. A lista do r1 para processos isolados é menor. O perfil implementado no G9 admite apenas o processo comum do usuário 0. Recusar os demais antes de observar a morte do Binder.

Algumas ofertas de G10.3 como jobscheduler entram no mapa sem despacho de operação. A composição deve fornecer referências autorizadas e retidas até a entrega. Projetar os handles visíveis por nome, sem lookup no codec, sem tomar a presença de um nome como autorização para iniciar seu dono. Omitir ausentes, recusar duplicata ou handle zero no conjunto comum. A ordem em fio segue o hash Java de ArrayMap e preserva a ordem do r1 em empate.

AMS 4790–4794 envia a região de fontes se disponível. A presença, o objeto FD e a região saem da mesma opção. Validar o descritor com a mesma regra de leitura do transporte Binder antes de registrar o observador. Na transferência, a autoridade solta sua referência ao mapa. Na recusa anterior ao vínculo a referência permanece no plano. O teste usa uma região de leitura real, sem conteúdo tipográfico. O fornecedor da região, a retenção dos handles e a entrega operacional ainda dependem da composição. Em D comparar os nomes e offsets por regime, os efeitos de oferta ausente e a liberação após morte.

`cargo test --release --features keystore --lib` em `223013.whTlyEXk`, 574 aprovados e seis ignorados, inclusive a comparação da imagem já executada à parte em G12.3. A reescrita aplica a máscara G9 de campos dinâmicos. Clippy release all-targets com e sem keystore em `222959.OcFVeB3n` e `223007.6k2B0ocS`, rustfmt dos arquivos tocados em `223051.Rh0gXQcY`, todos com saída zero.
