# G10.3ak · Capacidade experimental de prioridade da própria thread

20/12/2026. Autorização explícita do mantenedor e revisão experimental do ADR 021. AET-169 etapa C.

## Investigação e recorte

O r1 usa QueuedWork.java e HandlerThread.java para solicitar nice −2 depois de criar e publicar Looper. Em G10.3ag–ai, APK próprio Android 15 r1 de 16 KiB confirmou a alteração da própria thread (0 → −2 → 0), sem mudar a criadora. Pthread nativa herda seu nice Linux; ART, ao anexar a filha Java, usa sua própria prioridade Java. A G10.3s e G10.3x observou no macOS ARM64 que uma mudança Mach eliminava a classe QoS solicitada, sem poder retornar ao mesmo perfil. A mudança pthread DEFAULT → USER_INITIATED → DEFAULT teve leitura integral reversível, testemunha e nice do processo inalterados. A filha criada no mesmo Builder não herdou a QoS alta. As amostras não estabeleceram equivalência da prioridade efetiva. Ver operações-g10.md para fontes, fixtures e resultados.

O build 91 comprovou quatro percursos de navegação, todos recusados pela exceção da queued-work-looper (linha 421 activity-probe.stderr). O anexo manual de cinco benchmarks SHA256 6c6cac6772951ba99168b3324cb5e58368b4ef4f64ed948a1216aea565cacb9e registra código 3 e mensagem fatal genérica nos PID 96588, 96737, 96827, 96887, 97001. Consulta a activation.jsonl dos lotes e sessões preservados achou zero correspondências. O caminho run sem -l usa diagnóstico compacto e os logs individuais do anexo não estão disponíveis. A classe de falha coincide, mas a causa específica das cinco tentativas históricas não pode ser confirmada. O build 91 passa a relatar categoria, linha e classe da primeira falha fatal.

## Plano e matriz

| Operação | Proprietário e condição | Controle |
|---|---|---|
| getpriority PRIO_PROCESS, 0 ou TID próprio | registro Linux, consulta da concessão ativa própria | valor bruto 20 sem alteração; 22 ao conceder −2; 20 após revogar |
| setpriority PRIO_PROCESS, 0 ou TID próprio, −2 | principal da sessão visual autenticado, registro vivo; classe inicial DEFAULT com relativo zero, nice do processo zero | pthread atual, leitura de volta USER_INITIATED, sem modificar peers ou processo |
| setpriority próprio 0 durante concessão | mesma thread, restaurar perfil nativo original antes de publicar valor | readback integral, repetição idempotente, detach também restaura |
| −1, <−2, >0, TID alheio/vencido, domínio shell/ausente, grupo/cpuset | escopo fora do recorte | recusa, sem mudança no registro ou prioridade |
| Clone Bionic antes/durante/depois | nova entrada no registro, sem transferência da concessão | nova thread começa sem grant, pedido independente; documentar diferença pthread Linux |
| Host recusa ou leitura diverge | backend verifica, restaura condição anterior | preservar erro; encerrar worker caso rollback falhe |

A faixa experimental cobre os dois valores observados; demais pedidos seguem recusados até referência e autorização. Evitar alterar Scheduling copiável ou as operações SystemServer. Em platforms/macos/thread_policy.rs aproveitar snapshot e Error, solicitar QoS somente à thread corrente, sem misturar Mach. Em threads/mod.rs o registro Attached possui a concessão não copiável, liberação em Drop; scheduling.rs mantém a autorização pelo domínio já autenticado. Não adicionar registro, broker ou thread. Testes locais com pthread descartável, testemunha, processo e filho; negativo real AET-030 permanece no fechamento. Revisar a solução antes do caminho de produção e executar coleta dirigida do benchmark, com -l, no build anterior e no novo. Nenhuma série G ou aceite D antecipado.

## Estado

Planejamento autorizado, implementação experimental pendente. Primeira tentativa de diagnóstico do build 91 (230426.T9lf34cK) bloqueada pela tela ocupada, exit 3 sem iniciar sessão.
