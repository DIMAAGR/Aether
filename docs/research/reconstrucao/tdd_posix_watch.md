# AET-248 · Espera comum para janela e ANGLE

Base d8e5d2d2. Continuação da [revisão do presenter](revisao_presenter.md), da [parada do Binder](tdd_stop.md) e da [coleta do runner](tdd_cancel.md). Integra AET-250 e AET-251. Não altera opções de usuário ou administrativo.

## Quem possui o quê

`presenter::observe` montava um kevent em Core e tratava ESRCH como registro válido para a janela iniciada com a porta Mach. O processo podia ainda não ter status disponível. A consulta seguinte não garantia que a fila receberia um evento futuro. O caminho Std já usava o tratamento da plataforma. `SpawnedProc::wait_success`, usado também em `angle::Provider`, acordava a cada 5 ms mesmo sem nenhum fato novo.

`platforms/macos/process::WaitChild` descreve apenas id, try_wait e wait. Dois donos concretos usam a mesma fila, sem transferência de direitos por PID. `Child` e `SpawnedProc` conservam seus modos de criação, cache, descarte e sinais. O Core já não configura EVFILT_PROC para a janela. A inscrição segue [kqueue do Darwin](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/kqueue.2.html) e o [filtro de processo do XNU](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_event.c). O estado definitivo é do waitpid do dono.

- `ViewProc::try_wait` evita inscrever um filho já recolhido. `watch_child` consulta o dono quando a inscrição falha. ESRCH com status ausente tem recuo limitado a 1 ms e o mesmo prazo. Registro válido ainda pede a verificação posterior para cobrir saída concorrente. Agora Std também confere os dois lados da inscrição em observe. Isso adiciona consultas no caminho de abertura Std e preserva o diagnóstico anterior ao recebimento do app. Não adicionar consulta por iteração.
- `wait_for_exit` e `watch_and_wait` preservam o tratamento dos pipes da CLI, interrupção, evento errado e prazo. A operação `terminate_observed` continua vinculada a Child. O novo contrato não autoriza desligar uma janela como se fosse um serviço Binder.
- `SpawnedProc::wait_success` devolve o status já coletado ou espera NOTE_EXIT em uma fila privada. O sinal de término e a coleta após timeout continuam com o último dono. `id` devolve o PID original. `try_wait` e `wait` usam o mesmo `collect` com WNOHANG ou espera bloqueante. Ambos toleram EINTR. `drop` só sinaliza após confirmação. A remoção de kill separado elimina uma segunda interpretação de ESRCH cujo resultado era descartado. Preservada a espera final mesmo se o sinal falhar. [Sete sequências do descarte](tdd_posix_cleanup.md). O descarte não tem prazo para recusa permanente.

## Pilotos e contraprovas

macOS 27.0 arm64, rustc 1.100.1. IDs após run-20261228-. Um `evidence-run python3 -B -m unittest tests.reconstrucao.posix_watch.Posix.test_NOME` por vez. `tests/reconstrucao/posix_watch.py` extrai os corpos de produção de espera, inscrição e abertura, com fila, processos e relógio da sondagem observados no adaptador. Não mede tempo real.

| Caso | Red | Green | Refactor | Observado |
|---|---|---|---|---|
| R248-VIEW1 registration_race | 193456.FEWIz891 | 193537.ni14MUmq | 193617.gSoTT19A | Uma tentativa sem sucesso passou a duas com a segunda aceita. Persistência até status disponível reprova a abertura |
| R248-VIEW3 one_event | 193455.Kze2SWAL | 193537.5Xo6RblN | 193616.p6Lgg2fD | Cinco sleeps de 5 ms passaram a zero. Um registro e um evento |

193528.Qnwt2oaA e 193528.ijGzpLvl falharam na montagem do piloto. Adicionada a referência ao módulo irmão process na estrutura sintética. Mesmas asserções. A refatoração reuniu o laço de waitpid e colocou SIGKILL no único local de uso.

R248-VIEW5 em 193645.TGZdqNyF com `CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=1 evidence-run python3 -B tools/architecture/focused.py R248-VIEW5`, 1 aprovado, 1541 filtrados. `reconstrucao_posix::wait_collects_once` transfere a coleta de filhos próprios para SpawnedProc. Usa kqueue e waitpid reais para true, false, sleep curto, cache de status e timeout zero com filho ainda vivo, confirmando ECHILD após o descarte. Não cria porta Mach ou janela. A prova de orçamento de drenagem ficou em VIEW6, ainda pendente.

Repetidos os controles novos `stop.Stop` de pré-verificação, sinal alheio e prazo zero, 193805.75pIJqMA, 193807.vRCqLqGA e 193807.YJI9hxoj. `host.Host` de unwind e timeout em 193808.y1TnOaIw e 193809.45ytS19G. Saída zero em todos. Reversão por conjunto de plataforma e janela, preservando as condições de posse.
