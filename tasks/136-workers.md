# AET-136 — Reduzir workers por consumidor

**Em andamento** · Pós-M06 · Supervisor e QGK · depende de AET-133.

## Implementação

Reconciliar os 17 filhos do inventário com primeiros pedidos, FDs, CPU e footprint. Separar workers de isolamento dos provedores ociosos. Ativar ANGLE só ao receber dados no canal privado. Verificar lookup, morte e autorização de Gatekeeper antes de alterar seu registro.

## Matriz e aceite

Comparar a mesma fixture, EGL real, EOF, protocolo inválido, retirada CE e perda do produtor. Exigir menos de 17 filhos para Counter Canvas, nenhum DSO ANGLE antecipado, nenhuma coleta forçada e zero recursos órfãos. Demonstrar aquisição e saída independentes em duas janelas.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Recorte ANGLE em 16/12/2026

[Counter instalado](evidencias/136/counter-01a6.json) no Mac ARM64, Android 15, release counter-audit. O socket pertence ao produtor admitido. O supervisor aguarda dados no mesmo select de controle e revogação CE. MSG_PEEK mantém o protocolo intacto. Só depois do primeiro pedido valida as duas dylibs e cria o processo isolado. A pilha de saída encerra primeiro o consumidor. O laboratório mantém o controle antecipado.

13 testes em host_readiness_test.py, inclusive retirada, bytes preservados, pedido real D e coleta. Os sete cenários de host/angle_channel.py passaram. A janela do APK confirmou 0 → 1 → 2. Foram 16/16 recolhidos sem força ante 17/17 na AET-133. A oferta de Gatekeeper sem despacho não comprova ausência de consultas. A redução dos demais filhos segue aberta.

[Consultas observadas no Counter](evidencias/135/interest-2d86c3908b.log) por PID, papel, nome da lista fixa e código em 16/12. O SystemServer procurou Gatekeeper por checkService e getService. A observação ocorre depois de enfileirar e não comprova resposta positiva. A coleta limitada ao diagnóstico distingue interesse de primeiro despacho. Manter descoberta e isolamento enquanto não houver prova equivalente sob demanda.

## Atribuição pública na revisão 0828d3f

[Origem e amostras](evidencias/144/workers.jsonl) de 2d86c3908b. Supervisor em [session.py](../src/core/app/activity/session.py). IN é o instante observado do spawn em ms desde o preparo, não o tempo necessário à prontidão. Vida até coleta em ms. CPU é delta parcial em ms, sem imputar o intervalo ocioso. MiB e threads são máximos das amostras. N/D identifica dado ausente. A frequência total, o custo isolado de inicialização e a CPU em repouso requerem nova instrumentação.

| Papel e PID | Origem | IN | Vida | MiB | Threads | CPU | Classificação e limite |
|---|---|---:|---:|---:|---:|---:|---|
| authority 96569 | domain 549 | 347,19 | 11567,63 | 4,17 | 28 | 230,11 | Crítico por domínio. Binder, política e cena privados. Separar tabelas imutáveis dos direitos. |
| manager 96570 | exercise_readiness 3005 | 379,07 | 11535,63 | 12,28 | 1 | 270,92 | Crítico por domínio. Preservar descoberta e morte. Nenhum handle entre sessões. |
| installd 96571 | start_installd 1377 | 587,28 | 11327,26 | 0,08 | 1 | N/D | Obrigatório por operação. Isolar volume e selabel. Medir clientes na reabertura sem instalação. |
| vold 96572 | start_vold 1336 | 599,10 | 11315,33 | 0,20 | 1 | N/D | Crítico por ambiente. Acesso CE e DE. Revogação antes de trocar a geração. |
| netd 96573 | start_netd 1214 | 604,69 | 11309,63 | 1,70 | 1 | 3,92 | Investigar demanda. Separar autorização de sockets, consulta e transporte de rede. |
| lmkd 96574 | start_lmkd 1459 | 609,99 | 11304,22 | 2,02 | 2 | 4,55 | Substituição candidata. Comparar pressão nativa e importância AMS sem compartilhar PIDs de controle. |
| health 96575 | start_health 1425 | 614,90 | 11299,20 | 1,94 | 1 | 4,20 | Compartilhável sob condição. Uma fonte nativa de energia, callbacks privados. Último ouvinte desarma. |
| provider 96576 | exercise_readiness 3165 | 619,97 | 11294,04 | 0,09 | 1 | N/D | Compartilhável sob condição. Inventário APEX público por digest. Manter vínculo do consumidor. |
| managed 96577 | exercise_readiness 3244 | 838,08 | 11075,80 | 129,02 | 132 | 6298,04 | Crítico hoje, decompor. Preservar serviços referenciados no grafo e extrair autoridade por operação. |
| installer 96580 | prepare_installer 2481 | 3832,31 | 2732,24 | 0,20 | 1 | 0,16 | Temporário. Isolar shell. Retirar após a resposta definitiva de AMS. AET-135. |
| audio 96581 | start_audio_policy 1112 | 3833,67 | 8080,10 | 1,92 | 1 | 18,48 | Concorrente, dividir. Planejar por cliente. Descoberta e callbacks sem ativar hardware. |
| gatekeeper 96582 | start_gatekeeper 946 | 3839,27 | 8074,41 | 0,11 | 1 | N/D | Investigar demanda. Consultado pelo sistema. Preservar desafio, morte e política por ambiente. |
| keystore 96583 | start_keystore 893 | 3847,41 | 8066,14 | 0,08 | 1 | N/D | Obrigatório isolado. Custódia e operação por ambiente. Nunca compartilhar material secreto. |
| graphics-allocator 96596 | sessão 443 | 6556,01 | 5307,79 | 1,70 | 1 | 4,97 | Sob demanda. Manter isolado por produtor. Adquirir depois da autorização. |
| activity-probe 96597 | sessão 494 | 6573,95 | 5289,66 | 76,06 | 10 | 1284,91 | Obrigatório isolado. Heap, código, credenciais, Activity e dados privados até saída. |
| preview 96600 | present_visual 2236 | 6578,10 | 4949,96 | 0,17 | 1 | N/D | Sob demanda. Somente janela solicitada. Avaliar A–D sob perda de um consumidor. |
| angle-display | acquire_angle 281 | — | — | — | — | — | Sob demanda. Ausente na sessão atual. O controle histórico tinha 17 filhos. Manter o provedor separado em caso de uso de EGL. |

[Histórico dos 17 workers](../docs/research/auditoria-workers.md) e [consumidores do controle atual](evidencias/144/consumers.log). As amostras de processo muito próximas ao spawn subestimam o uso. Os intervalos se sobrepõem. Nenhuma economia de RAM pode ser inferida somando as linhas.
