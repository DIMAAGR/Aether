# AET-165 — Contrato de inspeção de gates

**Em andamento na [AET-241](241-reconstrucao-core.md) desde 28/12/2026** · Interfaces administrativas · Relacionada à [AET-125](125-qgk-servicos-sob-demanda.md) · Coordenação com os controles de M11

## Integração à reconstrução

[Contrato do dono, QGK Inspector, Aether Traces e matriz de validação](../docs/research/reconstrucao/gates.md). O aceite exige as sete provas de dormência, demanda elegível, compartilhamento, saída do último consumidor, reativação, ausência de resíduos e leitura sem ativação. Registrar o custo com e sem observador e a decisão de Trim no dono.

## Necessidade original

O QGK Inspector deriva os estados dos eventos da sessão. Contagem de consumidores, política de retenção e motivo de permanência só existem dentro do Core. Gates que não publicam etapas aparecem como não observados.

## Critérios de aceite

- Publicação por gate com estado, consumidores, política, recurso, geração e motivo da retenção, sem custo quando ninguém observa.
- Pedido de Trim decidido pelo dono do gate, recusado com consumidor ativo.
- Nenhuma leitura concede posse.
- Medir o caminho com e sem observador.

## Telemetria pedida ao Core · 20/12/2026

Lacunas encontradas ao ler as sessões dos três regimes. São pedidos ao dono do Core. O quadro abaixo registra o levantamento original de 20/12 e não certifica o estado atual.

| Dado | Onde publicar | Uso |
| --- | --- | --- |
| Versão, build, pacote e resultado | `regime.json` ou primeira e última linha de `activation.jsonl` | Hoje o build de uma sessão é estimado pela data. O pacote sai do papel no broker, que só aparece depois do primeiro uso. |
| Início e fim dos demais processos no QuickCore | `worker.<nome>.started` e `reaped`, como no SystemServer | Atribuir consumo por componente depois do fim. |
| Amostra de recursos no fim do processo do aplicativo | `activity.reaped` com os campos já usados pelo SystemServer | CPU, memória e threads de sessões QuickCore encerradas. |
| Liberação de cada oferta Binder | `binder-release us= pid= name=` ao lado de `binder-offer` | Provar revogação. Hoje só há oferta, interesse e primeiro uso. |
| Uso acumulado por transação | Contagem ao encerrar, no formato da contagem do G5 | Tráfego Binder. Hoje só existe a primeira chamada de cada código. |

| Estado do ART por período: heap, coletas e compilação | Linha própria ao encerrar e a pedido | As interfaces já leem o que o ART escreve em `heap.cc`: coletor, coletas registradas, pausas e heap após a última. O ART só registra coletas lentas ou pedidas. |
| Camadas, posição e escala no QuickCore | Mesmo formato das linhas do SurfaceFlinger ou evento próprio | Árvore de janelas. Hoje a página Graphics diz que o regime não publica camadas. |
| Relógio nos eventos da janela | Campo de tempo monotônico em `preview.stdout` | Ordenar foco, fechamento e falha. Hoje só se conhece o último quadro antes de cada evento. |

Todos cabem no caminho já ativado por `-l`, sem custo quando ninguém pede evidência.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_gate_trace.md). Primeiro dono integrado, power.health.notifications. [Saída física e TDD](../docs/research/reconstrucao/tdd_health.md), [leitor](../docs/research/reconstrucao/tdd_gate_admin.md) e [Inspector](../docs/research/reconstrucao/tdd_inspector.md). Medições completas, validação gráfica, demais proprietários e controle autorizado de Trim seguem abertos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_record_filter.md). Filtro sem cópia de Record. Base da pausa preservada. Dois pilotos e controles PUMP e KEY verdes. Studio compilado, sem inspeção visual.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_inspector_cost.md). Acesso a Services não monta árvores. Seleção continua independente da filtragem. Duas provas novas e dois controles verdes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_admin_tree.md). Duas passagens no diário, mantida a autoridade separada do dono. Cinco controles de integração do leitor verdes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_health_delivery.md). Perda da saída não interrompe Health. Descarte final, transições e entrega ordenada verificados. Mantida a posse individual dos buffers.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_session_redaction.md). Cinco pilotos de ocultação verdes, incluindo o corte no meio de um valor. Sem alegar proteção de campos desconhecidos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_trace_decision.md). A sessão decide trace uma vez. A concessão Health exige confirmação no comando final. [Contagem](../docs/research/reconstrucao/tdd_health_cost.md) de amostras e [asserções IOKit](../docs/research/reconstrucao/tdd_suspend_owner.md) validadas separadamente. Pendente a identidade de cada conexão no broker e sua integração nas interfaces.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_broker_wire.md). O [segundo dono](../docs/research/reconstrucao/gates.md) chegou a Traces e ao Inspector por endpoint. WIRE5 cruzou o produtor IOKit e o consumidor Admin em processos isolados. A prova da sessão completa, a GUI, o Trim e R165-09 seguem pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_gate_projection.md). Projeções de suspensão preservam o detalhe por endpoint e distinguem totais indisponíveis de zero confirmado. Integração gráfica continua pendente.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_trim.md). Sem reserva de callbacks após a última saída. A rejeição em uso permanece. Medir realocação na reativação e manter o comando remoto separado.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_observation_controls.md). Controles de amostragem e escrita detectaram o trabalho extra. Falta quantificar a latência com observador e sem observador.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_release.md). END1–4 e OBS1–3 verdes. Limite superior para a liberação por instância, com indicação de cobertura incompleta. Ainda falta correlacionar no leitor.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_offer_report.md). Ligação END6 e OR1–7 verificadas do broker controlado até o leitor. Studio em check. A ausência de referências fortes é um limite superior por oferta. Não comprova o instante de revogação.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_titular.md). OWN1–3 verdes, o PID da primeira oferta permanece numérico. A projeção preserva o ordinal mesmo após filtro e ordenação. Sem medição de desenho real.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_suspend_trim.md). ST1–3 passaram. Trim local recusado com consumidor ativo e saldo do alocador zerado depois da liberação, inclusive na reativação. SUSP1–3, INS1–3 e WIRE5 repetidos. Não há controle remoto de Trim nesta mudança.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_health_reply.md). COST5–6 e quatro controles passaram. Uma resposta sem cópia intermediária e esgotamento de geração isolado da operação do Gate.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_limited_file.md). LIM6 confirmou o limite inclusivo do selo e a recusa de confirmação com um byte extra. Prova no leitor Admin.

29/12/2026 · [Evidências](../docs/research/reconstrucao/inspecao_33b7.md). Amostragem por dono sob cota comum e apresentação de política e recurso. Compilações passaram, prova integrada pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_health_cleanup.md). Cancelamento macOS confirmado na montagem. O saldo de Health não prova o do Binder. Investigar separadamente a morte concorrente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/triagem_forget.md). Morte enfileirada antes da retirada confirmada sem RELEASE duplo. Saldo zero no Endpoint do piloto. R165-HEALTH6, TRACE1 e HEALTH9 aprovados individualmente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/plano_coleta_health.md). Controle disponível desligado e três regimes no mesmo corpo de Health, sem rodar coleta.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_vsync_balance.md). VSB1–3 passaram. O recibo supervisionado recusa saldo residual injetado. Catálogo de 19 identificadores e 4 subrecursos. Somente Health e Suspend têm snapshots do proprietário.
