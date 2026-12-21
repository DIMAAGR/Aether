# AET-136 — Reduzir workers por consumidor

**Em andamento** · Pós-M06 · Supervisor e QGK · depende de AET-133.

## Implementação

Reconciliar os 17 filhos do inventário com primeiros pedidos, FDs, CPU e footprint. Separar workers de isolamento dos provedores ociosos. Ativar ANGLE só ao receber dados no canal privado. Verificar lookup, morte e autorização de Gatekeeper antes de alterar seu registro.

## Matriz e aceite

Comparar a mesma fixture, EGL real, EOF, protocolo inválido, retirada CE e perda do produtor. Exigir menos de 17 filhos para Counter Canvas, nenhum DSO ANGLE antecipado, nenhuma coleta forçada e zero recursos órfãos. Demonstrar aquisição e saída independentes em duas janelas.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 2/8 concluídas.

- [x] S1. Recorte ANGLE e atribuição pública (0828d3f).
- [x] S2. Atribuição no Counter e observação antes da retirada (build 20).
- [ ] S3. Reconciliar os 17 filhos com primeiros pedidos, FDs, CPU e footprint.
- [ ] S4. Separar workers de isolamento dos provedores ociosos.
- [ ] S5. Ativar ANGLE só ao receber dados no canal privado.
- [ ] S6. Verificar lookup, morte e autorização de Gatekeeper antes de alterar seu registro.
- [ ] S7. Matriz: mesma fixture, EGL real, EOF, protocolo inválido, retirada CE e perda do produtor.
- [ ] S8. Aceite: menos de 17 filhos, nenhum DSO ANGLE antecipado, zero órfãos, aquisição e saída independentes em duas janelas.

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

## Trabalho do servidor até o retorno do cliente

[Contadores de quatro controles](evidencias/135/managed.jsonl) e [amostra histórica concorrente](135-cliente.md#quanto-custa-a-espera-da-vm-auxiliar). A janela through_shell de activation.jsonl vai de managed.spawn a managed.after.shell, não exatamente até activity.spawn. Use a diferença para o instante real do APK. until_stop vai daí até session.stop.requested e inclui inicialização do aplicativo, interação e saída. Subtrair os contadores cumulativos conferindo PID, start_ticks e timebase iguais. RUSAGE_INFO_V2 fornece ticks e bytes. PROC_PIDTASKINFO fornece chamadas Mach e Unix, trocas e número de threads. Conferir o SDK em sys/proc_info.h e a coleta em session.py:39–85.

| Controle | Janela em ms | Desvio do spawn em ms | CPU do servidor em ms | Mach | Unix | Leitura em MiB | Footprint final em MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| de553a3d8e | 5998,180 | −0,138 | 6681,189 | 1092343 | 315659 | 436,5 | 156,7 |
| eea5477955 | 6376,714 | +4,190 | 6101,099 | 1070643 | 273727 | 368,6 | 187,3 |
| fee3d7114d | 5810,285 | +75,118 | 5862,443 | 1070180 | 281375 | 276,6 | 295,1 |
| 2d86c3908b | 5726,518 | −9,722 | 5897,672 | 1071018 | 275725 | 283,3 | 124,5 |

De 93,63% a 94,31% da CPU do servidor observada entre seu spawn e o pedido de término está na primeira janela. Ele já tinha 132 threads no fim dela. Isso não atribui o custo ao APK nem identifica cada syscall. As quatro revisões não constituem um A/B. O contador de bytes não identifica páginas únicas ou o arquivo responsável.

Antes de selecionar uma otimização do runner, reaproveitar as contagens por syscall e por operação de [memória convidada](../docs/engineering/backend-memoria-convidada.md) em managed separado do APK e do cliente. Verificar as contribuições de clock_gettime, validação de páginas, cópia, logs e IPC por fase. Não extrapolar a composição das microfixtures para o servidor. O vmmap -summary de af42 não conserva as bases ELF para simbolicar a captura. Coletar mapeamento por geração do próprio processo no instante das pilhas, sem acesso à memória de outros aplicativos.

[Plano de provisionamento sem consumidor gráfico](125-qgk-servicos-sob-demanda.md#provisionamento-visual-sem-consumidor-gráfico) · dependências, controles e matriz compartilhados.

### Atribuição no Counter

17/12 sobre 39f2702. A CLI preserva início e coleta de cada filho em activation.jsonl. O resumo visual_metrics.summarize agrupa por pid e start_ticks e soma somente o primeiro e último contador. worker_inventory.group exige PID e nome únicos, sem reutilização. Reproduzir em Rust sem consulta a processos vivos. Validar início e coleta antes de publicar por filho e conferir contagem com o resumo. [Matriz](146-escala.md#atribuição-por-processo).

[Build 19 · 96 processos](146-escala.md#resultado-do-build-19) em seis sessões. Dez dos 16 filhos por sessão com pares observados. Próximo passo é ampliar a cobertura dos processos vivos antes da retirada.

### Observação antes da retirada

17/12, 48875ad. AET-136/146/148. Em binder_services.rs o comando T de cada serviço hospedado pede terminate_and_wait ao dono do Child. O adaptador só emite before_cleanup depois de receber o status. Cinco serviços ficam sem segunda amostra. O apresentador ainda é filho do adaptador, que já recebeu a mensagem de fechamento em supervise_preview antes do término de observe_close. Registrar ali a amostra da prévia hospedada. Extrair do artd.rs a emissão Rust restrita aos filhos do Core e reutilizá-la em T depois de validar settings, somente no diagnóstico completo, sem alterar o sinal ou consumir concessão. Usar no máximo uma escrita por registro e garantir coleta mesmo em erro. Sem consulta periódica. Verificar nome fixo, PID, leitura antes de SIGTERM, diagnóstico desligado, serviço recusado, arquivo ausente, saída e coleta. Reverter os pontos de emissão se houver perda de controle. Matriz em [AET-146](146-escala.md#cobertura-da-retirada).

[Build 20](146-escala.md#resultado-do-build-20) · 16/16 pares, antes eram dez. O teste do arquivo ausente confirmou SIGTERM e coleta pelo Core mesmo com falha de escrita. Aguardar o controle de dois consumidores e custo residual antes de concluir.

[Cliente do build 21](135-cliente.md#candidato-isolado-para-a-abertura-instalada) · conferir os intervalos de CPU junto dos sinais do Core em processo separado. Manter registro do cliente ART como controle.

[Resultado do build 21](135-cliente.md#resultado-do-build-21) · 64 filhos recolhidos em quatro aberturas. Cliente experimental em Rust, supervisão do adaptador ainda em Python.

[Plano do build 22](135-cliente.md#vínculo-direto-do-despacho-no-build-22) · decisão do Core no supervisor e validação offline independente das duas rotas.

[Resultado do build 22](135-cliente.md#resultado-do-build-22) · decisão direta entre supervisores Rust, 32/32 processos recolhidos. O adaptador ainda transmite U e D.

[Plano do build 23](148-sessao-rust.md#resolução-e-despacho-sem-retransmissão-no-build-23) · espera de PM e envio direto do despacho no Core.

[Resultado do build 23](148-sessao-rust.md#resultado-do-build-23) · despacho direto em Rust, três aberturas verificadas. Ganho de latência global inconclusivo.
