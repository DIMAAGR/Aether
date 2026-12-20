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

## Política da publicação e da descoberta

19/12, inspeção local de referência. Com os dois SHA-256 de tests/fixtures/binder-uapi/check-policy.sh conferidos, consultar authority e decide de tests/differential/binder-policy.py sobre precompiled_sepolicy e plat_service_contexts da AET-029. Os comandos Python completos estão nas evidências locais. A saída zero indica consulta concluída, inclusive as recusas.

- 234310.GI0kilxp. service_manager add, colunas window, SurfaceFlinger, activity, display. surfaceflinger recebe 0,1,0,0. system_server recebe 1,0,1,1. Rejeitada publicação direta pelo compositor. A primeira implementação local passou 600 unitários (234234.zJ1cWgLN), mas dependia dessa operação negada e foi substituída. Rustfmt 234234.Pnryhal6, Clippy 234221.X3xY9whh, 234315.THJWIbXc e 234315.ktzUitWH.
- 234533.H7zJPGNW. O SID de sistema pode consultar SurfaceFlingerAIDL, chamar o compositor e transferir referências nos dois sentidos. No SID do app visual 10009, find de window é negado. Chamada ao compositor, transferências Binder nos dois sentidos e fd use do app para o compositor permitidos. AMS r1 2890 já envia window no mapa comum. Conservar a referência autorizada até a entrega e deixar a política avaliar a transferência. Sem ampliar find.
- frameworks/native f7274fca, cmds/servicemanager/ServiceManager.cpp 415–488 confere o autor de add, aceita Binder remoto, observa morte e guarda a referência. Access.cpp canAdd consulta o contexto do nome. O SID de sistema exigido para publicação não autoriza atribuí-lo a participantes arbitrários. A identidade do publicador QuickCore deve vir da composição de confiança em sessão exclusiva. Falha de admissão ou publicação deve cancelar a composição. Sem alterar política, sem iniciar SystemServer, sem aceitar nova transação de um app.

## Roteamento no compositor (G12.5g)

O compositor pode atender a raiz e as sessões de janela com a mesma cena e contador mediante composição explícita. O modelo confere o publicador e a referência traduzida. A retirada do display libera sessões, callbacks e token uma vez. Cookies de listener separados. O supervisor ainda passa None. Nenhum registro novo ativo.

19/12/2026 · evidence-run run-20261219- na ordem rustfmt dos arquivos do recorte, cargo test --release --features keystore --lib (601 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 234505.KpKY8T9j, 234505.zm7JoR3a, 234544.DgeFiiZW e 234553.N2mDJOz6. Saídas zero. Sem boot ou aceite.

Na verificação de G12.5h, 234732.IUQs7qgn apontou a ausência de uso no alvo de testes. Clippy da biblioteca 234753.FWF6kPcL passou. Acrescentados controles na fronteira Binder, inclusive recusa de publicação duplicada ou identidade alterada antes de consultar o compositor. O teste de transferência usa endpoints em memória e a identidade de sistema como controle de representação. Não executa o Service Manager nem concede SID ao QuickCore.

## Publicação da referência remota (G12.5h)

A autoridade pode publicar a referência de janela e retê-la até o envio de bindApplication. O proprietário continua sendo o compositor. O teste de transferência confere o retorno ao nó original após passar pelo publicador e pelo manager, a negativa de transferência e a expiração após release. A composição real ainda deve chamar publish_window antes de attach e cancelar a sessão em falha.

19/12/2026 · evidence-run run-20261219- na ordem rustfmt dos arquivos do recorte, cargo test --release --features keystore --lib (603 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 234805.mlVNmBoT, 234805.Aosjk4Px, 234842.JdTkUpxY e 234850.rYgUenNj. Saídas zero. Sem boot ou aceite.

Inspeção local complementar 234835.hvV8AYcy, mesmo evaluator e hashes. A política permite binder call do compositor ao SID de sistema e binder transfer desse SID ao app 10009. No primeiro ensaio local de G12.5i, rustfmt 235000.RSaXTGbu passou. O gravador de testes tentou mover bytes de um Parcel que implementa Drop (235001.0kuxa2FA, 235008.8tFniVej, 235016.ywLZdIRD, código 101). O controle passou a ler o PID por empréstimo.

## Primeiro desenho pelo token (G12.5i)

O gerente usa o handle retido do token da atividade para um único aviso Binder oneway após mostrar a janela. Sem thread adicional. A autoridade confere o nó, a origem do compositor, PID zero do transporte e PID do app na mensagem antes de emitir os dois callbacks da captura G9. O teste cobre SID, UID, PID, forma e duplicação. Integração de processos pendente.

19/12/2026 · evidence-run run-20261219- na ordem rustfmt dos arquivos do recorte, cargo test --release --features keystore --lib (604 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 235029.L8CkmQ2H, 235029.bsroDRan, 235106.ZkPB6Gnm e 235113.lAByQI7v. Saídas zero. Sem boot ou aceite.

## Posse do plano de janela (G12.5j)

A preparação entrega ao compositor apenas a identidade do publicador e do processo, a escala do animador, o fator de compatibilidade e a geometria. A janela pendente ainda não tem token. A referência vem da oferta Binder autenticada antes da admissão. O controle exige dados transferíveis entre threads sem empréstimo de Start e recusa escala não finita. A composição do supervisor segue pendente.

19/12/2026 · evidence-run run-20261219- na ordem rustfmt dos arquivos do recorte, cargo test --release --features keystore --lib (604 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 235226.grIDbR8t, 235226.0mmAspgP, 235305.6zWnAqtB e 235315.Vd3XX5gu. Saídas zero. Sem boot ou aceite.

## Canais locais e PID do supervisor (G12.5k)

A saudação dos dois endpoints locais exige o PID atual e a confirmação do processo pelo kernel do macOS. Os canais do compositor e da atividade não criam pipes de saída nem ocupam entradas de processos Android. O teste com UnixStream, PID adulterado e membro prévio do mesmo PID preserva o registro após os dois encerramentos. Outros workers mantêm a regra existente de admissão.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (616 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 001719.cp8QhupH, 001719.RnA9TDyK, 001758.tmQ8X7vI e 001807.1Ahht6mp. Saídas zero. Sem boot ou aceite.

## Plano do display no supervisor (G12.5l)

Start prepara a projeção no display ativo antes de registrar a atividade e o supervisor só a move ao compositor após conferir o par e a política. A primeira versão exigia o publicador antes do supervisor, criando um ciclo. Mesmo com 617 testes e Clippy verdes (001909.2O2ds9wM, 001909.rp8TY7dw, 001947.3hIZTLT9, 001956.zFQfBRD0), a preparação passou para Start. O grant permanece único, com a configuração recebida. A concessão hospedada exige manager com prontidão, sem controlador de launch da referência ou segundo compositor. As consultas add, find e binder call de manage_display continuam obrigatórias. Controles de duplicidade, papel indevido, revogação, app e política simulada. Falta a composição em core/app e o ordenamento da publicação.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (617 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 002006.qoejefIG, 002006.H7UcuGze, 002044.UhlrPt0Z e 002053.HpHmjxvA. Saídas zero. Sem boot ou aceite.

## Confirmação de registro do compositor (G12.5m)

Apenas o publicador de window aguarda a conclusão dos dois registros do compositor e a confirmação de display ativo. O canal local de capacidade um nasce com a projeção, sem worker, sondagem ou bloqueio do produtor à espera de leitor. A recepção consome a tentativa e preserva o prazo indicado pelo chamador. A autorização continua no manager e no broker. Testes exercitam confirmação antecipada, segunda espera, prazo e abandono de cada ponta. Falta ligar o início do app à publicação bem-sucedida.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (618 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 002153.vghSCQtZ, 002153.ijFhV37p, 002236.uEU4uObC e 002245.XckUodBy. Saídas zero. Sem boot ou aceite.

## Reserva de janela antes do PID (G12.5n)

A composição reserva o display por aplicativo e só entrega a projeção do processo após a admissão, sem bloquear o compositor. O desenho anterior exigia PID para iniciar o broker que registra installd, enquanto o worker precisa da prova desse registro. A reserva não mantém o display vivo nem concede Binder. Há um único envio privado e não bloqueante da projeção, separado da confirmação de registro. O compositor só retira essa projeção na oferta, valida SID, UID, PID, token traduzido e display antes de criar o gerente e avançar o contador de nós. Revogação descarta a reserva. O modelo cobre registro anterior ao worker, outro app, perda do canal, duplicata, revogação e tentativas de oferta inválidas antes da válida. A ligação ao supervisor efetivo e a comparação com o regime original seguem pendentes.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (645 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 080511.cRHOADUg, 080511.yGHx9evY, 080540.VFxe6UMm e 080546.hm305Fpj. Saídas zero. Sem boot ou aceite.

## Reserva consumida pela abertura direta (G12.5o)

O plano direto cria o display com a mesma configuração lógica que gerou o vínculo e consome a abertura ao reservar a janela. ReservedLaunch verifica revogação antes dos dados, dos endpoints e do spawn. O processo vivo entrega a projeção pela reserva única. Se a entrega falhar, a guarda Running recolhe o filho. Os controles sem Android cobrem revogação prévia, recusa por CE e DE ausentes, endpoints não solicitados e desconexão nas duas direções. A CLI ainda termina antes de executar o supervisor.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (645 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 080631.W92G5Pfq, 080631.QmMvbH2I, 080655.HB8wqiRO e 080700.EiZHIeQx. Saídas zero. Sem boot ou aceite.

## Foco no primeiro desenho local (G12.5p)

O primeiro finishDrawing entrega o evento de foco pelo canal da janela local elegível antes de autorizar sua entrada. WindowFocus confere unicidade, camada, pacote, UID, PID, ausência de handles externos, visibilidade e conflito com solicitação remota. FLAG_NOT_FOCUSABLE conserva o desenho sem dar foco. Leitura r1 frameworks/native services/inputflinger/dispatcher/InputDispatcher.cpp 1689, 1713, 3843 e 6935–39, include/input/Input.h IdGenerator e libs/input/Input.cpp 151. Origem INPUT_DISPATCHER nos dois bits superiores e seq independente. A conversa G9 agora recebe o datagrama produzido pela sessão, sem publicação artificial. Após correções de posse do descritor na fixture (090728.9aLtKAal, 090801.RA9VJioP), 090826.UN3dgAcl expôs envio aceito após shutdown no Darwin. A conexão verifica retorno antes de publicar. Canal morto retira a janela e impede aviso de desenho. Faltam respostas, gestos, teclado e comprovação integrada.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (666 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 090931.pLoYVTB1, 090931.q8FgIzzX, 091009.QgnGgGBi e 091017.NW7QLS9q. Saídas zero. Sem boot ou aceite.

## Retorno do canal de entrada no compositor (G12.5q)

A espera Binder do compositor observa o canal da janela exibida e o prazo do evento mais antigo junto do display e da apresentação. A cada turno consome no máximo uma resposta sem bloquear, mantém timelines possíveis com fila vazia e desarma a ponta após EOF, retirando o foco. A resposta de entrada não é revogação CE. O guard do compositor direto revoga o display ao sair, inclusive por falha. Cobertura de finished fora de ordem, sequência desconhecida sem extensão do prazo, desligamento e espera com ou sem preview. O primeiro build 091133.bmaAyL6C apontou tentativa de mover o resultado de poll, corrigida por empréstimo. Medir o custo da sondagem no turno do compositor na fase de desempenho.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (668 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 091201.3lP4SKU3, 091201.OpXYxnPq, 091239.tTz65u9Y e 091248.KiMydEZg. Saídas zero. Sem boot ou aceite.

## Coordenadas de gesto no display ativo (G12.5r)

O compositor converte os eixos Q16 pela largura e altura do display admitido antes de verificar o recorte autorizado. O redimensionamento do drawable continua aplicado uma vez antes da conversão, como no caminho anterior. Os controles mantêm o centro do perfil de referência e cobrem 1360×768, 721×1281 e o teto de DisplayConfiguration, com centro fora da região recusado sem abrir gesto e último pixel aceito. A constante PRESENTER_DEFAULT continua reservada à interpretação do formato legado sem extensão explícita. Ver também AET-170 passo 3.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (669 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 091331.1O2ILGZl, 091331.BwGdPq22, 091410.ydN9Ysja e 091419.TdtDMzj1. Saídas zero. Sem boot ou aceite.

## Toque e teclado na sessão focada (G12.5s)

A cena com WindowManager local entrega eventos diretamente à única conexão exibida após o primeiro recibo, foco e conferência de superfície, recorte, PID, UID e pacote. Sem composição local continuam o listener confirmado, a máscara de teclas sem alocação e o pacote de 13 bytes. O produtor local usa tempos monotônicos por gesto e tecla, coordenadas brutas do display, transformação inversa da janela, dispositivo virtual e ID de origem OTHER. FLAG_NOT_TOUCHABLE recusa o toque. Testes cobrem discriminadores de canal, teclas simultâneas, modificadores, movimento e escala. Fontes lidas, sem prova diferencial, HeadlessServer.java 229–262, frameworks/native Android 15 r1 InputDispatcher.cpp 3742–3781 e 4798–4908, libs/input/Input.cpp 328, include/android/input.h 948–973, frameworks/base core/java/android/view/MotionEvent.java 2201–2226 e 2283 (037d29db2cb7c7c6), KeyEvent.java 1118, 1162 e 1689 (258c361954019ffe). O HMAC não é oferecido pelo perfil e a entrega real a ViewRootImpl permanece para validação.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (671 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 091814.R59zuwXH, 091814.38u86Brt, 091852.cKbngXkW e 091901.r63XuSuQ. Saídas zero. Sem boot ou aceite.

## Modo de toque do display por solicitação (G12.5t)

A janela com foco pode mudar o modo de toque no display admitido e a próxima janela herda o estado. IWindowManager r1 42 e 44, WindowManagerService.java 4047–4139 e InputDispatcher.cpp 1798–1820 e 5627–5648. Ver [consumidores](operacoes-g10.md). O primeiro add conserva a resposta 54. A mudança exige UID, PID e foco efetivo, envia InputMessage 7 na mesma fila com confirmação e só então altera o estado. Repetição, falta de foco, outro PID ou UID, leitura com cauda, canal morto e novo add cobertos. Outros displays, permissão privilegiada e histórico de foco ficam fora do recorte. Em D comparar leitura e sequência de eventos. Primeiro build de teste 095644.TdBoqpCv interrompido por E0509, corrigido o empréstimo do arquivo no teste.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (682 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 095704.xVLgXepl, 095704.aIDrLuys, 095744.P2iud3Xo e 095752.F75RJg39. Saídas zero. Sem boot ou aceite.

## Recorte do painel e integridade do relayout (G12.5u)

O painel de entrada compara o recorte de tela inteira com a geometria vinculada ao latch. Preserva as sentinelas sem recorte e recusa o recorte da tela anterior no controle quadrado. IWindowSession 6 lê as seis palavras finais antes de aceitar o relayout. A falta de uma a seis palavras mantém a janela inalterada. Na primeira passagem 132619.F1DG9MDV o teste de réplicas de pacote falhou com WouldBlock. O controle isolado 132656.edUtMEqW e a repetição integral unitária sem alterações passaram. Hipótese de descritor herdado antes de exec como na AET-149, sem atribuição definitiva ou relaxamento do lock.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (710 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 132619.YqJ6Whfr, 132656.uvjAsFVo, 132643.7TihKH92 e 132648.Yp1neqLP. Saídas zero. Sem boot ou aceite.

## Geometria da janela em relayout assíncrono (G12.5v)

No modelo local, os pedidos síncronos e assíncronos atualizam a região de entrada da mesma superfície sem reduzir o display lógico ou reenviar o foco. Um destino com a extensão anterior é recusado.

Android 15 r1 · IWindowSession.aidl:115–133, ViewRootImpl.java:9199–9268, WindowManagerService.java:2332–2349 e WindowLayout.java:178–265. A via 7 é unidirecional. Exige identidade da sessão, UID, PID Binder zero e layout anterior. Preserva o token, tipo, escala e origem. Ignora sequência antiga. Recorte explícito limitado ao pedido de FrameworkProbe.java:61–63, TOP LEFT dentro da área integral. O pacote 8 de android_window.swift passa pelo apresentador e pela fila do produtor. A fila distinguiu o pedido do recibo antes desta alteração e continua bloqueando o gesto até a resposta.

Parcelas r1 do Counter 54, 61, 64 e 70, com tamanhos e sequência sintéticos. Área 1200×2667 → quadrada → 1200×750 → integral sobre display 1080×2400. Controles para sessão, tamanho, sequência e destino antigo. Pendente na etapa D verificar pixels, gesto e recibo em ambas as escalas. Sem atribuir à mudança de tamanho o encerramento relatado no build 66.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (711 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 133116.VytKXrFh, 133116.1luP8qwd, 133140.jrSOdHQS e 133146.dXmofSyR. Saídas zero. Sem boot ou aceite.

## Extensão explícita no transporte interativo (G12.5w)

O emissor interativo envia a extensão no bit 61 para todos os tamanhos e mantém o número Android nos 32 bits baixos. Swift só dimensiona o drawable a partir do pacote validado. A janela oculta continua antecipando a preparação sem pedir layout antes de conhecer a área. O leitor C concentra a interpretação do pacote antigo, mantém teto, correspondência de memória, PID, modo e posse dos descritores. Preview e painéis preservados.

macOS ARM64 · clang 133323.pHuSVNpk e controle local 133323.Wh6kSxgM. 24 transferências incluindo a dimensão antiga explícita e implícita, memória incompatível e altura excessiva, delta de descritores zero. Swift typecheck da apresentação hospedada 133324.1s1mgaig e AETHER_DRAWABLE_EVIDENCE 133325.qqD1YcPX, todos zero. A comparação de pixels e o custo da primeira apresentação seguem para D.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (711 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 133327.uv5A7B2x, 133327.j6xbJywa, 133401.pEC6x13g e 133410.qigAQEMC. Saídas zero. Sem boot ou aceite.

## Primeira falha causal no clique do Counter (G12.5x)

No Counter, o clique chega a View.performClick e encontra IAudioService nulo antes de chamar o listener. A execução indicada pelo mantenedor, activity-3bd51ebda1acecdc4270d1e566817948, PID 65793 às 13h39, apresenta até o quadro 17. policy.stderr autoriza find para autofill e audio. activity-probe.stderr:444–451 registra ripple sem aceleração. Linhas 452–469 trazem InvocationTargetException com causa NullPointerException em AudioManager.java:3969 por ViewRootImpl:9153,9559 e View:28588,8027. A morte do compositor nas linhas 470–471 é posterior. Sem indicação de resize. As mensagens de imagem e ZIP precedem a apresentação.

Diagnóstico isolado solicitado · 20261220-164054-click/click/activity-a9126f8582c7d02b77651df823b34738, PID 66718. Build counter-audit separado 133829.QEPcRPLy e 133852.4zW1KA8f com marcador de leitura. A captura de um único evento local do AppKit via capture_click.py falhou como o relato (134054.aKoSMR52, exit 1). Sem eventos globais. stderr.log:81–84 confirma DOWN, UP e IContentProvider 21 com autofill/ e device_config_overrides/ para UID 10009. authority.stderr:69–79 e 137 registra retomada e idle, cinco chamadas ao provedor e uma busca audio ausente, nenhuma transação IAudioService. Exceção idêntica antes do fechamento planejado. EOF, revogação e saída do apresentador são efeitos do encerramento. As recusas anteriores de IPM 110, voz 51 e transações gráficas são independentes do clique. Separar em G12.5y. Lote fixado após session.core.collected. Clippy counter-audit 133955.yds2NbcN passou.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (711 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 133918.2VbTulZq, 133918.m90aMh5I, 133944.lx4Ghe0I e 133951.zhNjnHRH. Essas quatro verificações passaram. O diagnóstico falhou, sem aceite.

## Notificações da sessão e efeito de clique (G12.5y)

A sessão distingue o PID zero das notificações Binder do PID real das chamadas síncronas e verifica o UID, contexto visual do remetente e validade do display. context_transport.rs:1553–1570 entrega o SID do endpoint para nós 0x1000. G12.5x registrou recusas antecipadas em IPM 110 e voz 51. [G10.3y](operacoes-g10.md) usa o mesmo caminho para o pedido 51 de áudio. Nenhuma concessão de reprodução.

Controles para PID síncrono em notificação, UID, SID, revogação, código de escrita, argumentos, objetos e efeitos fora dos limites. Primeira versão do teste teve E0502 no teste e em dois Clippy (134333.VZEmYtPp, 134338.5vGjEb7V e 134343.pHLLlrRN, formato 134333.qjwvZ8dq). Corrigido o empréstimo no teste. Clippy counter-audit passou em 134347.mLrgaNLw e 134425.mqUG2NQW.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (713 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 134352.0Uk9lfUS, 134352.7UturGWv, 134416.STLx1uer e 134421.YEDcdfon. Saídas zero. Sem boot ou aceite.

## Identificação de camada no caminho de descarte (G12.5z)

O compositor distingue no prefixo da transação a alteração de uma camada da retirada de uma referência ao cache. Em 20261220-164054-click/click/stderr.log:8–16 o valor 1 em drawing.rs:47 é a contagem de ComposerState. ISurfaceComposer.cpp:71–92, SurfaceComposerClient.cpp:1055–1068 e LayerState.cpp:101–105,343–345 r1. Dois objetos não determinam a operação. A máscara não está na evidência original. O decodificador compartilhado só registra sequência e máscara de camada com Binder local traduzido e sequência conferida. A transação continua recusada. As três recusas síncronas posteriores ocorreram na fronteira de identidade, sem campos para inferir o conteúdo. Nenhuma delas impediu o primeiro quadro ou explica a exceção Java no clique.

Controle sintético de descarte, todos os truncamentos, transação mista, objeto sem tradução e sequência divergente. Sem concessão para alterações de cena. Inspecionar a máscara na próxima captura do lote antes de considerar suporte adicional.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (714 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 134707.eHb7VLiO, 134707.Pf9o4A4e, 134732.c9e5PLJv e 134738.HRt4EFKw. Saídas zero. Sem boot ou aceite.

## Acompanhamento manual do build 72

20/12 · activity-8096712ff558ebffcfa4183e55f95f02, Counter PID 70162 no QuickCore. A observação manual posterior à correção confirma a oferta de audio aos 133634 µs do observador Binder e sua procura pelo consumidor somente aos 4012785 µs. Despachos 182 e 51 aos 4017757 e 4018011 µs, respectivamente (authority.stderr:24,66–68). O SID lógico do publicador em policy.stderr:22 é o do domínio da autoridade hospedada. Sem SystemServer original. Consulta autorizada em policy.stderr:37. Sem a exceção anterior ou morte do compositor. O log de primeiro uso não conta todos os cliques e a ausência de leitura dos pixels impede afirmar o valor do contador.

activity-probe.stdout:11–12 e preview.stdout:515–561 registram layout, pedido e recibo de 1080×680 no quadro 514 e retorno a 1080×2400 no 585. Houve oclusão e retomada. preview.stdout:603–607 contém retorno do foco, pedido de fechar, 580 apresentações e revoked. activation.jsonl registra session.core.collected. Sem código de saída avulso, prova de destruição da Activity ou aceite diferencial.

activity-probe.stderr:443–1059 traz 611 avisos de desenho omitido de RippleDrawable.STYLE_PATTERNED. Agrupando mensagens separadas por até 250 ms apenas como descrição temporal, ocorreram cinco grupos com 162, 129, 210, 69 e 41 avisos. Não interpretar esses grupos como gestos individuais. Em r1 RippleDrawable.java:898–939 adiciona a sessão e instala invalidateSelf antes de pular o desenho em Canvas por software. RippleAnimationSession.java:113–142,207–220 mantém os animadores enquanto a sessão está ativa. Isso explica por que há trabalho mesmo sem a onda visível. Não mede CPU atribuível, nem demonstra que dois quadros são iguais. Em D confrontar o drawable e a sequência de entrada com as duas escalas. Não suprimir erros, trocar o tema ou alterar o relógio.

## G12.5aa · Admissão anterior à política de janela

20/12 · 24ffdcba, PID 96613, activity-probe.stderr:750–772. A main para em Dialog.show → addToDisplayAsUser → window type. AOSP r1 Dialog.java:218 e 352, PhoneWindow.java:2518,2709 e WindowManager.java:2127,2640 indicam gravidade central, dimensão pelo conteúdo e escurecimento possíveis. O pedido exato do aplicativo não foi capturado. A recusa agora exige primeiro token de aplicação válido e traz tipo, dimensões, gravidade, flags, formato, dim e insets sem título, pacote ou handles. O controle altera o tipo na mensagem 54 e exige nenhuma aquisição. A chamada de e71a9734 é outra operação. START_ACTIVITY depois do desenho e transferência já consumida passam a recusar por limite de operação só após a identidade e SID da sessão. PID ou SID alheio continua sem autorização. Nenhum lançamento ou pausa nessas recusas.

O painel atual serve a seleção sem foco. scene.rs:202, window_session.rs:414–450 e presentation.rs:633 dependem da janela base. Preservar o caminho principal e seus recibos. A janela adicional exige quadro medido, superfície com margens, dim, ordem e roteamento para o canal autorizado. Não liberar TYPE_APPLICATION antes desses contratos. Sem inferir o componente do menu ou mudar a restrição de prioridade.

Mac ARM64 release keystore, run-20261220-175519.SY18W3ky, 175519.NfqHOWzn, 175552.sZDkHT8Q e 175559.ky6qotzU. 744 aprovados, 17 ignorados, formatação e Clippy nos dois perfis limpos. Após o build 76.

## G12.5ab · Geometria da janela centralizada

20/12 · WindowLayout.java:179–265 e 300–340, Gravity.java:221–265 e 350–390, WindowState.java:1310 e 5395–5405 de r1. Cálculo preliminar sem medida e com medida posterior, área integral sem barras, gravidade central, margens, ajuste aos limites e dim condicionado à flag. O quadro no display e o quadro do consumidor têm arredondamentos distintos. Reusa Rect.scale para ambas as bordas e para o deslocamento da superfície. A extensão do buffer inclui os insets em pixels do consumidor. Sem nova aquisição. A recusa autenticada inclui a projeção preliminar, sem liberar o tipo.

Mac ARM64, run-20261220-180844.NHD0h15m expôs unwrap incompatível na preparação da fixture, corrigido pela leitura do marcador e LayoutParams da captura 54. 180857.511avLD3, 180857.6TyYO94a, 180931.sRtkZGmy e 180937.kRgFsTHY. Formatação, 747 unitários passaram, 18 ignorados, Clippy release com e sem keystore. Tela sintética 801×603, escala 0,75, medida 402×201, quadro [249,226,551,377], buffer 413×208. Controles de overflow, margem não finita, inset negativo, medida e escala inválidas. Sem equivalência medida. Conferir em D captura real, dimensões, cliques, escurecimento e retirada após ac/ad.

## G12.5ac.1 · Leitor e kernel Metal

20/12 · Na abertura, marcador 3 exclusivamente com dois direitos somente de leitura (RGBA e a base atual). Sequência da família painel com bit 61 adicional, pose original de 24 bytes seguida do quadro da base, dim e reservado zero. Atualizações trazem só RGBA e retirada não traz direitos. O presenter confere a última apresentação, dimensão, tamanho paginado e número de série. Sem cópia de pixels e sem manter mapeamento novo no caminho sem sobreposição. O painel Input conserva seu protocolo. O teto em bytes do leitor vale também com margens. Na GPU o escurecimento afeta só a base antes da composição de RGBA pré-multiplicado.

Mac ARM64. Evidências finais run-20261220-181319.ZXiT3FyE e 181319.SSOtvq0s, clang ASan/UBSan, casos de 0 a 47 bytes truncados, excesso e falta de direitos, descritor gravável em cada posição, troca de família, dimensão acima do orçamento, dim e retirada, saldo zero de descritores. Swift com warnings-as-errors 181319.qnQemuDU e 181320.RvtYqAwB. Recibos locais 181322.6t0BEQfT. Novo v6-composition, 181322.gRdqNyHO, kernel real sem janela sobre três pixels, centro ff32198c com dim 0,5, ff643299 sem dim e ffc86432 na retirada. Sintaxe da matriz 181322.Nyudy1FU. Ainda sem emissão pelo compositor, entrada ou evidência de drawable do APK.

## G12.5ac.2 · Envio e posse do quadro

20/12 · O compositor consulta a cena somente para o gerenciador local. Exige base latched, primeira camada visível acima, IDs de proprietário e pacote iguais, canais locais, mesma escala e dois produtores vivos. O WindowInfo remoto não preenche a relação modal. O painel Input conserva o caminho anterior. A fila fornece a referência de leitura já autenticada da base na abertura e apenas o número apresentado nas atualizações e na retirada. Rejeita base em voo, liberada, de outro produtor ou fora do cache na abertura. Nenhum novo mapeamento em repouso. O recibo exige a sequência completa, inclusive a família. A retirada não consome quadro Android.

Mac ARM64, run-20261220-181705.6YyVTO4A e 181705.ZhOUV74T, formatação e 750 aprovados, 18 ignorados. Clippy release 181735.4Se3ibDj e 181743.lceGILiS. Controles de ordem, morte, camada divergente, cache, posse, sequência de outra família e repetição. Ainda pendentes atribuição da relação pela janela, canais, entrada, retirada com foco e prova integrada em D.

## G12.5ad.1 · Confirmações de dois canais

20/12 · O HostEvent de display agrega até dois canais locais junto do socket de apresentação, do display e do sinal Binder. O poll inclui só descritores vivos sem criar outro laço ou thread. Preservados o prazo mais próximo e o índice da revogação de storage na atividade. A perda de foco não dispensa respostas finished e timeline. Observar o canal não autoriza despacho.

Mac ARM64, run-20261220-181931.KoDkFXMj, 181932.7DN26BOJ, 182006.Y96nDWQ3 e 182013.uPj76oiy. Formatação, 750 aprovados, 18 ignorados e Clippy release nos dois perfis. Controle com Binder simultaneamente legível e segundo canal ativo, com e sem preview e primeiro canal. Controle negativo com Binder isolado. Admissão de diálogo ainda fechada.

## G12.5ad.2 · Foco e entrada da camada apresentada

20/12 · O foco local identifica a camada da base e a do diálogo, mesmo com handles locais zerados. Exige pai ativo e primeira camada do mesmo dono e conserva o alvo se a publicação falha. Input continua sem foco. A primeira apresentação do diálogo e a retirada precisam de recibo antes de autorizar o destino. Repinturas do mesmo alvo preservam o despacho. Touch externo permanece no modal, com transformação pela origem do quadro sem sombra e coordenadas brutas do display. A conexão preserva o último Motion e envia ACTION_CANCEL antes da perda de foco. Troca de camada limpa gesto e teclas do produtor.

Mac ARM64, 182131.GQzBRrWA corrigido o padrão de array de PacketStream na fixture. run-20261220-182204.TcU2zecI e 182204.uQOpW7g0, formatação e 753 unitários aprovados, 18 ignorados. Clippy nos dois perfis 182231.km2bb2Su e 182236.mz6t7xcy. Casos de alvo estranho, falha de envio, remoção do pai, gesto em curso, recibos de abertura, atualização e retirada. Falta integrar a troca em finishDrawing, add, relayout e remove.

## G12.5ad.3a · Reutilização local do buffer de diálogo

20/12 · Queue preserva formato, dimensão, crédito e descritor. Desenho sem novo descritor só na base oferecida ou no diálogo local que a cena associa à base. Evicção exige proprietário único entre as duas filas, listener e produtor autorizados. Painel remoto RGBA continua com descritor por quadro. Controle de unidade cobre formato, geração, listener, evicção e retenção durante o uso. Mac ARM64 release, rustfmt 183733.QEoDqH3o, 757 unitários e 18 ignorados 183733.1jxxWZQd, Clippy com e sem keystore 183802.wDGpFvjs e 183808.4XYKFWmX. Sem boot.

## G12.5ad.3b · Diálogo da Activity e devolução do foco

20/12 · WindowSessions aceita TYPE_APPLICATION central, modal, alfa 1 e formato translúcido/RGBA apenas na mesma sessão, UID, PID, pacote e token de Activity da base com foco e recibo interativo. Rejeita política de entrada incompatível, blur, janela segura, mudança de formato ou alteração de geometria já exibida. Relayout separa quadro do cliente e tamanho do buffer com insets, dentro do limite vigente de frame_reader. FinishDrawing transfere foco uma vez, sem outra notificação de início de Activity. Remover a base retira a dependente, morte revoga todas as janelas do PID. A fila do diálogo permanece referenciada durante a abertura e até o recibo da retirada.

Controles sintéticos derivados das parcelas Counter 54, 61, 64 e 80. Recusa antes do latch e antes da confirmação, segundo add, foco exclusivo, canal quebrado, remoção, morte e política. Mac ARM64 release, run-20261220-184000.s54swKZU 758 passaram. 184111.gIJPu9RY detectou visibilidade privada ao consultar o painel. Substituído por consulta por camada. 184128.qdlT55aJ rustfmt, 184128.yej8MtC8 759 passaram e 18 ignorados, 184154.tLBmg8vm e 184200.nqge2aHx Clippy. Após incluir as asserções de retenção, 184212.LdBsfPCH, 184212.nSr2Yb4e controle seletivo e 184236.Nry04H3f, 184242.SKJ0SWOR Clippy. Em D observar os parâmetros reais da Fossify, gesto, recibos e retirada no Metal. Sem equivalência funcional declarada.
