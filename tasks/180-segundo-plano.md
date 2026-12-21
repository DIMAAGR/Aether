# AET-180 — Trabalho em segundo plano e notificações

**Estado** · Planejada para M15. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G9.8, G10.2 notification, power, dropbox, slice e usagestats, G10.3, G11. Consultar [evidências de partida](evidencias/169/toast.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2–5, K8–10) e [coorte M15](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-125](125-qgk-servicos-sob-demanda.md), [AET-136](136-workers.md), [AET-143](143-quadros.md), [AET-146](146-escala.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-168](168-auditoria-servicos-system-server.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Separar aviso de texto, canal de notificação, trabalho agendado e observação de uso. Distinguir os pedidos reais de consultas estáticas. Verificar DropBox, Slice e UsageStats apenas na fronteira demandada.
- [ ] Integrar entrega e cancelamento aos proprietários de sessão e notificação. Restringir tarefas e retenção de energia à autorização e ao prazo da operação.
- [ ] Com dois clientes de laboratório, programar, entregar, substituir e cancelar uma notificação local. Comparar retorno ao aplicativo, repetição e reinício sem envio a destinatário externo.
- [ ] Recusar observação do uso de outro pacote e cancelamento alheio. Exercitar permissão negada, expiração e morte do consumidor, preservando somente trabalho durável autorizado.
- [ ] Medir despertares, atrasos, CPU e memória após dez segundos de repouso. Distinguir cancelamento de suspensão e da entrega já concluída.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M15. A prova desta tarefa cobre somente seus contratos.
