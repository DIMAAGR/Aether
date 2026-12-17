# AET-134 — Separar lançamento e boot global

**Em andamento** · Pós-M06 · QuickCore e sessão · depende de AET-133, AET-138, AET-139, AET-140.

## Implementação

Substituir as barreiras de fase 550, idle 600 e USER_UNLOCKED uma de cada vez por concessões reais para identidade, armazenamento, tarefa e display. Retirar a chamada a checkFinishBootingLocked da rota candidata somente após extrair seus efeitos necessários. Manter o controle original por sessão.

## Matriz e aceite

Atrasar cada callback não consumido, retirar uma concessão durante attach e repetir em dois ambientes. Exigir zero espera por eventos globais na rota independente, zero acesso após retirada e redução do p95 até spawn. Conferir os sete eventos do Probe e o término dos quatro visuais.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Decomposição da referência pública da68e588

[Marcos de ativação](evidencias/140/pre-spawn.jsonl) em ordem. Do preparo até managed.spawn, 948,482 ms. Até observar package e activity, mais 2939,595 ms. Até disponibilidade do handler de armazenamento, mais 1639,148 ms concorrentes com o shell. Até o pedido direto, 0,350 ms. Até USER_UNLOCKED, 584,060 ms. Até o despacho pelo Core, 352,322 ms. Até autorizar o produtor, 108,734 ms. Até spawn, 17,176 ms. Total de 6589,867 ms. São intervalos de parede, com trabalho concorrente. O primeiro corte deve atacar a preparação que antecede as duas ofertas e os efeitos da fase 550. Mover apenas o recibo de unlock não elimina esses custos.

## Dependências observadas em 2d86c3908b

[WMS, AMS e UserController](evidencias/139/authorization-2d86c3908b.log) ainda antecedem o acesso de LockSettings. Em [UserController:775](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/am/UserController.java#775) a transição exige CE já desbloqueado e a geração atual do usuário. A instalação de provedores e o broadcast vêm depois. Na investigação do segundo app, distinguir usuário já disponível e abertura bloqueada. A primeira consulta do cliente visual hoje rejeita um componente já disponível. Antes de alterar o caso, exigir vínculo de ambiente, PM e AMS atuais, elegibilidade da Activity, prova CE, confirmação de autorização quando exigida e token novo por consumidor. Exercitar retirada em cada intervalo. Não reaproveitar um broadcast, o estado de outro usuário ou a seleção anterior do Core.

## Três provas distintas na abertura

1. ActivityTaskSupervisor.java:1424–1435 altera o estado de boot e chama ActivityTaskManagerService:5236. A mensagem executa finishBooting e habilita a tela conforme o estado original. ActivityManagerService:5219–5350 publica propriedades, inicia monitoramento, notifica UserController e agenda perfis. O [traço](evidencias/140/device.jsonl) mostra FinishBooting de 109–126 ms e SystemUserUnlock de 67–85 ms inclusivos. Reconciliar dados e instalar provedores continuam efeitos obrigatórios quando consumidos. Não mover a chamada para antecipar boot.
2. ActivityManagerService:18266–18277 valida o chamador de isUserRunning. UserController:2982–3024 pode devolver verdadeiro para FLAG_AND_UNLOCKED durante STOPPING e SHUTDOWN se CE ainda estiver aberto. O Core precisa rejeitar uma sessão em retirada antes de acoplar e antes de publicar recursos, inclusive quando PM e AMS ainda respondem. Exercitar nova geração e acesso DE sem CE.
3. ActivityManagerService:3335 delega a ATMS. ActivityStarter.java:1118–1147 aplica permissão, firewall e política ao Intent real. O caminho abortado em 1221–1229 pode voltar como START_SUCCESS em 825 e 1396. Um recibo do shell não prova criação, attach ou autorização do produtor. Controle negativo obrigatório com aborto interno, resposta externa zero e nenhum frame, processo de APK ou concessão residual. Ver [fronteira Binder](135-cliente.md#fronteira-de-substituição-do-shell).
