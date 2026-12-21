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

## Experimento e revisão técnica anterior à entrega

A estrutura Linux Attached passou a possuir a requisição não copiável, enquanto Scheduling conserva nice/grupo do SystemServer. O domínio Binder autenticado de sessão visual é a condição de aquisição; o TID deve ser zero ou o TID chamador vivo. O backend usa pthread_set_qos_class_self_np apenas na própria pthread, exige DEFAULT/relativo zero, confere o snapshot integral e restaura a condição anterior em erro. O getpriority de concessão ativa confirma o perfil antes de publicar 22. Revogação explícita e Drop retiram o pedido; falha irreversível encerra o worker. O clone transporta somente a exigência de DEFAULT independente, verificada antes da publicação do novo TID. Nenhuma propagação de nice pelo Scheduling. A negativa de grupos/cpuset e o caminho anterior do shell e SystemServer permanecem. A diferença de herança de nice da pthread r1 continua registrada.

Revisão: o único handle do host é o pthread da entrada viva, confrontado com o pthread atual; nenhum identificador nativo vem do convidado. Mutex existente serializa a alteração. Classe, relativo, precedência, disco e latência são lidos depois da operação, o processo é observado nos controles. RESTORE em caso de readback divergente faz nova leitura integral; a falha de rollback não é tratada como sucesso. O valor −2/0 é o recorte observado, todos os outros pedidos explícitos seguem a recusa. A regra de autorização por domínio não depende do pacote ou do nome da thread.

| Controle | Evidence-run | Resultado |
|---|---|---|
| Backend nativo: aquisição, recusa em peer, restauração e readback divergente | 230638.Jh6AUKlA | 2/2 |
| Registro Linux: domínio ausente/shell, faixa, TID alheio/retirado, grupo/cpuset, filho independente e revogação em Drop | 230937.w1YSqqyZ | 2/2, filtro total 4/4 |
| Unitários C combinados com AET-062 3A/3B | 231028.GUkzdHdC | 817 passaram, 25 ignorados |
| Clippy com e sem keystore | 231031.UbUlzZD3 / 231042.wsLmKU0G | zero ambos |
| Fixture existente AET-030, duas sessões sobrepostas | 231126.hmK0N3D8, lote 20261221-021126-f3f58b7854 | APPROVED, shell unprivileged thread unchanged nas duas, 54 perfis e 24 divergências esperadas por sessão |

A revisão técnica e negativos locais permitem disponibilizar o recorte C experimental nos três regimes que usam as mesmas threads de aplicativo. A prova da aplicação real e equivalência física permanecem pendentes. Para a comparação dirigida, cópia imutável do executável auditado build91 em target/differential/references/pos-m06/priority-build91/aether, SHA256 989d542185cc3a8890a0010018d13d28db41b03aa2f002ebf5b2010c05e766dd. Tela ocupada em 230426 e verificações até 23h11; coletar --bench -l antes/depois quando o host ficar ocioso. Não executar séries G até a etapa prevista. O ADR084 permanece exigido.

## Diagnóstico dirigido antes/depois (20/12, revisões 91 e 92)

Quando a tela ficou ociosa, evidence-run 232731.tLxXMKC5 executou uma vez cada o caminho de produção da CLI auditada, run org.fossify.math --regime quickcore --bench -l, sem script de input e sem aquecimento. Lote 20261221-022731-1429cf12cc, fixado como insumo de reprodução causal, conserva logs, hashes de binário, versões, saída/erro e status por amostra. O executor continuou o caso 92 após a reprovação de 91; lote exit 1, sem transformar o caso negativo em positivo.

| Caso | Build/PID | Causa e resultado |
|---|---|---|
| priority-before | 91 / 18828 | activity-539081e0c7785fea810c06a77c22f949, linha 421 exceção Java não capturada queued-work-looper, SecurityException, prioridade TID 11 recusada. Primeiro quadro e repouso observados, CLI 3, nenhuma amostra válida. |
| priority-after | 92 / 18861 | activity-556cc878a764c64a364cc36366bf9ca5, linha 421 scheduler: activity self QoS acquired tid=11 nice=-2. Primeiro quadro Metal confirmado, 10 s repouso, reaped, revogado, CLI 0, sem fatal ADR084. Verificador do proprietário e do regime passou. |

Build 92: CLI→Metal 2387,091 ms, encerramento após coleta 50,302 ms. Preparação 302,215 ms, serviços até spawn 329,402, criação 0,975, ART até attach 986,342, attach até bind 0,277, vínculo até finishAttach 416,509, despacho Activity 0,135, Activity até quadro 277,032, quadro até Metal 74,203. Repouso 10516,104 ms, 126 amostras periódicas; pico físico observado 289,52 MiB (7 processos, 42 threads), repouso físico 148,62 MiB (7 processos, 36 threads), compartilhada estimada 42,58 MiB separada do físico, breakdown individual preservado. Pressão inicial Normal, lowpowermode=0 ao fim. Um positivo dirigido, sem estimativa estatística nem comparação G. A reprodução confirma a causa de uma nova execução anterior à correção, a mesma observada nas quatro navegações do build 91. Continua impossível confirmar individualmente as cinco execuções históricas sem os logs que a CLI compacta descartou. A remoção da exceção foi demonstrada no caso dirigido, sem mascará-la e sem fallback. Aceite integrado D/F/G e equivalência de herança ainda pendentes.

## Proposta de ampliação: nice 10 na própria thread (21/12/2026)

**Aguarda autorização do mantenedor.** O ADR 021 limita a revisão experimental ao delta entre 0 e −2.

Fato: no lote M06 `20261221-121026-7c524a3a82`, `v6-input` reprovou por exceção não capturada em `AsyncTask #2` (`activity-probe.stderr`, sessão 635468983e2a…, linhas 213 a 230). `AsyncTask.java:392` pede `THREAD_PRIORITY_BACKGROUND` (10) para a própria thread, e o `own_priority` recusa com `EACCES`. O 11 da mensagem é o TID, não a prioridade. Dois casos ficaram bloqueados por este.

Proposta: aceitar também 10, só para a própria thread, com a mesma concessão reversível e o mesmo readback. É uma redução de prioridade, sem ganho de recurso sobre outras threads. A classe do host a usar (`QOS_CLASS_UTILITY` ou `QOS_CLASS_BACKGROUND`) é hipótese: medir a volta a DEFAULT, a política de disco e a latência antes de escolher. Referência necessária: a fixture da G10.3ag no Android 15 com 0 → 10 → 0, e a transição 10 → −2. Controles: 1, 9, 11, 19 e TID alheio continuam recusados, filha sem herança e retirada no `Drop`. Aceite dirigido: `v6-input` sem exceção não capturada.

### Levantamento de 21/12/2026 (outra sessão do projeto, ainda sem prova na referência)

- **Contrato, por leitura do r1:** `init.rc` define `setrlimit nice 40 40` e `androidSetThreadPriority` só chama `setpriority`. O app pode pedir qualquer valor para a própria thread. As prioridades Java 1 a 4 viram 19, 16, 13 e 10. Portanto aceitar só o 10 deixaria a mesma exceção para 9, 13, 16 e 19.
- **Medida relatada, sonda descartável neste Mac, na bateria:** `BACKGROUND` rende cerca de 27% de `DEFAULT` com o Mac livre. `UTILITY` rende igual a `DEFAULT` com o Mac livre e cerca de 10% sob 8 threads `DEFAULT` ocupadas, com paradas de até 388 ms. No Linux, o peso do nice 10 é 110 contra 1024.
- **Proposta ampliada:** aceitar 1 a 19 só na própria thread. De 1 a 9, `DEFAULT` com prioridade relativa −n. De 10 a 19, `UTILITY` com −(n−10). `getpriority` devolve o nice pedido. Continuam recusados −1, abaixo de −2 e TID alheio.
- **Risco:** o futex do convidado não propaga prioridade para quem segura uma trava. Uma thread `UTILITY` com a trava pode atrasar uma thread de interface.
- **Falta:** a autorização do mantenedor para ampliar o ADR 021. A fixture no Android 15 foi feita, na seção seguinte.

### Prova na referência (21/12/2026)

`PriorityProbe` ganhou as mudanças da própria thread e o validador compara a amostra inteira: UID, TID, nice, prioridade Java e grupos. AVD `Aether_API35_16K`, sem janela, com os hashes da imagem conferidos. Lote `20261221-134039-acc7c77d29` (fixado), 1/1, APK alinhado SHA-256 `e0cd694c4fe220a9541b031871828cc9a47fc775156bb0dad594b5b2c9960d6d`, evidence-run `run-20261221-104039.OBYdCl3H`.

| Pedido na própria thread (`HandlerThread`, UID 10207) | Nice lido | Volta a 0 | Filha Bionic |
|---|---|---|---|
| `Process.setThreadPriority` 1, 9, 10, 13, 16, 19 | igual ao pedido, nos seis | exata, nos seis | herda o nice, nos seis |
| 10 e depois −2 | −2 | exata | não observada |
| `Thread.setPriority` 1, 2, 3, 4 | 19, 16, 13, 10 | exata | não observada |

- Nenhum pedido mudou `cpuset`, `cpu` nem outro grupo da thread.
- **Fato:** no Android 15, qualquer valor de 1 a 19 pedido pelo app para a própria thread é aceito e reversível. A recusa do Aether diverge nesses valores, e não só no 10.
- **Divergência que a proposta mantém:** a filha Bionic herda o nice na referência. No Aether ela nasce em `DEFAULT`.
- A prova é da leitura do nice, não do tempo de CPU que cada valor recebe.

Reprodução: `sh tests/differential/reference.sh start` e `python3 -B tasks/evidencias/169/priority_reference.py`.
