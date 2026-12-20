# G12.5 · Composição de janelas

Etapa C do [QuickCore](../../169-quickcore-autoridade.md), macOS ARM64, Android 15 r1. Conservar o principal do compositor e o proprietário da cena. Casos unitários usam a conversa G9 do Counter. A entrega do canal e o primeiro desenho em sessão continuam para a etapa D.

## Identidade da sessão

G12.5a sobre cfeee997. IWindowSession.aidl (bd811c681006db37) 69, 85 e 115 são síncronos, 161 e 372 são oneway. context_transport.rs 1200 entrega PID zero somente no segundo caso. O nó da chamada é a única chave da sessão. Conferir UID em todas, PID do dono no primeiro grupo e zero no segundo. O PID de drawn continua vindo do registro admitido.

Reprodução com PID zero nas chamadas 59, 64 e 79. Outro processo do mesmo UID não pode criar, redimensionar ou remover a janela na sessão. As recusas não avançam o contador ou o layout. Rustfmt dirigido 232712.4SFbYklo, biblioteca 232712.18NppX5x com 595 aprovados e oito ignorados, Clippy com e sem keystore 232756.A4OMiu8y e 232805.6Vl7pc8B. Na etapa D verificar os mesmos controles pelo broker real.

## Liberação de referências

G12.5b sobre eb024c99. HostService.watch retém o handle e pede aviso de morte. A liberação correspondente usa HostService.forget, com reconhecimento de morte apenas quando chegou o aviso. O gerente compartilhando o mesmo callback do mesmo processo retém uma vez. A última liberação ou a morte o solta. IWindow é liberado ao remover, encerrar a sessão ou receber o aviso. O fechamento da cena e do canal precede a liberação da referência. Uma falha desta é registrada. Em D verificar os saldos no broker, inclusive encerramento do domínio e corrida entre último release e morte.

Rustfmt 232920.SIssfdru, biblioteca 232920.rd7v3Q31 com 595 aprovados e oito ignorados, Clippy com e sem keystore 233004.KJ8UB7E2 e 233013.hn3xE0Hu. Controles unitários conferem quantidades e distinguem morte, liberação parcial, remoção e notificações repetidas.

## Roteamento no modelo

G12.5c sobre 6b51aa39. WindowManager deixa de simular um host Binder separado. A raiz é atribuída pelo hospedeiro e as sessões usam o contador do compositor, inclusive com alocação intercalada. WindowSessions é o único inventário de processos. Os cinco códigos de sessão chegam ao dono da janela com a cena emprestada. A morte de callback ou cliente retira as sessões do processo e exige nova admissão.

A reprodução de openSession e das mensagens 54, 61 e 64 com o callback de voltar 59 conferiu o nó da sessão, a camada, drawn único e retirada após morte. Mantida a comparação das três respostas da raiz e a recusa de código desconhecido. O controle do código 2 agora exige o roteamento na sessão viva. Rustfmt 233114.RnPIddNj, biblioteca 233114.yatyDFX1 com 596 aprovados e oito ignorados, Clippy com e sem keystore 233157.7mls3o5t e 233206.mCDvJi70. Não há registro de window no compositor em execução ainda. Em D confrontar a sequência com a sessão e a entrega de drawn até a atividade.

## Identidade do token da atividade (G12.5d)

Na admissão pelo compositor, conservar a referência Binder traduzida no endpoint. Nó local e handle remoto com o mesmo número são distintos. O modelo retém o remoto, recusa duplicação de PID ou token, confere add e relayout e encerra a janela na morte. A conversa G9 com tradução simulada cobre colisão, troca e limpeza. Falta a transferência pelo canal autenticado da autoridade de atividades.

19/12/2026 · evidence-run run-20261219-233340.9bPmsmxG (rustfmt local), 233340.GeTriqdv (cargo test --release --features keystore --lib, 597 passaram, oito ignorados), 233430.0Awycmtj e 233441.SGSSLvdT (Clippy release all-targets com e sem keystore, -D warnings). Saídas zero. Sem boot ou aceite.

## Canal de entrada no domínio Binder (G12.5e)

O modelo de domínio admite a resposta de SurfaceFlinger apenas para o app escolhido pela composição e exclui SystemServer nesse caso. A mesma regra confere as duas pontas na ida e na volta. Mantidos código 2 síncrono de IWindowSession, formato do canal, autorização de arquivos e transferência pela política. Casos negativos incluem outro app, sentido invertido, interface inválida, código e oneway. Nenhum supervisor seleciona ainda o novo par. A política efetiva continua pendente de verificação na integração.

19/12/2026 · evidence-run run-20261219- na ordem rustfmt dos arquivos do recorte, cargo test --release --features keystore --lib (598 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 233732.x2vGMnel, 233732.s2MV3ijr, 233824.TwZWOJOU e 233838.gp4WhIzK. Saídas zero. Sem boot ou aceite.

## Janela derivada do lançamento (G12.5f)

O processo da janela usa a identidade validada também por attach, a escala de CompatibilityInfo e a configuração do lançamento. O teste usa o Start da captura r1 e recusa handle zero, UID alterado, outra tela, janela embutida e escala inversa divergente. A autoridade de atividades ignora desenho de outro PID e repetição. Falta entregar o token traduzido entre endpoints e ligar os dois donos na composição.

19/12/2026 · evidence-run run-20261219- na ordem rustfmt dos arquivos do recorte, cargo test --release --features keystore --lib (599 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 233949.YJHWzKwC, 233949.P3rh2vmB, 234043.ig6fjoyO e 234101.5LLSXTOs. Saídas zero. Sem boot ou aceite.
