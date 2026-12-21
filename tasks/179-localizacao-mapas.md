# AET-179 — Localização e sessões de mapas

**Estado** · Planejada para M14. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G7.5–6, G10.2 location, G10.3, G12. Consultar [evidências de partida](evidencias/169/consumidores-g10.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2, K4, K7–9) e [coorte M14](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-125](125-qgk-servicos-sob-demanda.md), [AET-136](136-workers.md), [AET-142](142-janelas.md), [AET-146](146-escala.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-168](168-auditoria-servicos-system-server.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Identificar consulta única, assinatura contínua, localização aproximada e precisa, mapa offline e necessidade de rede. Registrar quais consumidores dependem de um provedor externo.
- [ ] Ligar as consultas permitidas ao provedor nativo sob demanda. Manter precisão, autorização e duração por cliente. Preservar a navegação offline sem iniciar localização.
- [ ] Comparar uma rota sintética fixa em dois níveis de precisão. Conferir atualização do mapa, ordem dos eventos, perda de sinal e retomada sem usar localização pessoal.
- [ ] Revogar uma assinatura entre duas ativas e verificar isolamento. Recusar acesso em segundo plano sem autorização e confirmar que não há dados fabricados quando falta provedor.
- [ ] Medir tempo até a primeira atualização, eventos por minuto, memória de mapa e trabalho do provedor após a última assinatura.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M14. A prova desta tarefa cobre somente seus contratos.
