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
