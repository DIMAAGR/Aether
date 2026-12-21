# AET-178 — Permissões de captura e sensores

**Estado** · Planejada para M13. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G7.5–6, G10.2 serial, G10.3, G11, G12. Consultar [evidências de partida](evidencias/169/permissoes-g7.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2–5, K8, K9) e [coorte M13](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-083](083-politica-de-modos.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-136](136-workers.md), [AET-139](139-chaves.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-168](168-auditoria-servicos-system-server.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Separar a declaração no manifesto, o pedido Android em execução, AppOps e o consentimento do host. Identificar cada leitor de câmera, microfone ou sensor. Só examinar serial se houver um consumidor.
- [ ] Conectar decisões por pacote, usuário e operação ao ciclo de vida da sessão. Produzir a resposta Android de indisponibilidade quando não houver capacidade correspondente.
- [ ] Usar fontes sintéticas controladas no laboratório. Comparar pedido, concessão, primeiro dado, interrupção, retomada e retirada com a referência. Distinguir fixture de prova com dispositivo real.
- [ ] Negar e revogar durante o uso. Confirmar ausência de dados antes da autorização e após retirada, inclusive na troca de usuário e ao morrer o cliente.
- [ ] Registrar tempo de ativação, taxa solicitada e entregue e duração até cessarem amostras e trabalho após a retirada.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M13. A prova desta tarefa cobre somente seus contratos.
