# Frentes paralelas do Pós-M06

20/12/2026. Pedido do mantenedor. A sessão dispõe de três vagas de trabalho simultâneas além do principal. O principal coordena a AET-169, dependências, commits, pushes, versões, evidências, checklists e a reunião de alterações. GPT-6.2 Sol nos agentes, High para Menu e Áudio/MIDI e Medium nas demais frentes. Em 20/12 às 22h30 o mantenedor pediu prioridade contínua para Instalação AET-062 até a conclusão, em Sol Medium, após o preflight já entregue. A ordem da fila favorece dependências da AET-169 e pode ser ajustada conforme resultados e impedimentos.

| Frente | Escopo | Entrega e controles locais | Situação |
|---|---|---|---|
| Menu | AET-169 G12.4 | Visitas, retorno e tokens, plano de destinos aninhados. Dono dos testes de Activity coordenado com Shutdown. | G12.4bk percursos observados; G12.4bm pós-resize implementado em C, coleta dirigida pendente. |
| Áudio/MIDI | AET-153, G11.10 | Cadeia de mídia de referência, formatos, consumidores e instrumentos. M5 com o mantenedor. | G11.10b insumos e G11.10c identidade verificados em C; referência de Parcel/codec e MIDI pendentes. |
| Instalação | AET-062 | Preflight estático entregue. Instalação autenticada persistente, identidade de sessão, autorização de execução e validação dos critérios da tarefa. | Prioridade contínua Sol Medium, 3B CLI 9/9 + regressão 7/7; 3C testado localmente, 3D planejado. |
| Shutdown | G9.8 | Verificar PID/startSeq, morte Binder, activityDestroyed, drenagem, revogação, FDs, threads, buffers e superfícies. Coordenar Activity com Menu. | G9.8 recortes locais; dependências e aceite D/F pendentes. |
| Services | G10.2/3 | Cruzar A6 e Binder, 89 responsabilidades, operações observadas, controles e aquisição QGK. Permissões, áudio e instalação nas outras frentes. | 101 contratos inventariados, UiMode planejado, Search fixture assinada aguardando AVD. |
| Matrix | AET-169 D–G | Matriz de casos, dependências, regimes, estado na volta, entrada e encerramento, falhas e reexecução seletiva. | Matriz D–G e replay offline preparados; aguarda etapa D. |
| Dashboard | AET-147 S2–S4 | Integração de evidências históricas e métricas por lote, regime e cenário. Controles de valores ausentes, lotes interrompidos e gerações divergentes. | S2 verificada; integração S3/S4 parcial, aguarda lotes completos. |
| Memory | AET-146 | Memória física, privada, compartilhada, custos comum e incremental, FDs, CPU, GPU, threads, processos, wakeups e pressão. Planejar 1/2/4/8 apps pela capacidade disponível, contrato de dados com Dashboard. | Envelope e seis controles offline; medições comparáveis G pendentes. |
| Quality | AET-157 | Cinco pilares, oportunidades reproduzíveis, duplicação, acoplamento, complexidade, alocações e QGK. | Investigação e oportunidades Q1–Q6; tarefas de consolidação após contrato. |
| Latency | AET-137/152 | Entrada macOS até CAMetalLayer, relógios e IDs por evento, filas, sincronização, cliques e digitação. | AET-155 registra fluidez das transições; instrumentação AET-152 e otimização posteriores. |
| Catálogo | AET-154 | Análise progressiva, identidade dos APKs e contratos estáticos; preparar aceitação de novas capacidades. | Plano progressivo 19 operações e procedência conferida, depende da AET-062. |

Cada frente preserva a autorização e as fronteiras dos donos. Antes da edição, delimitar arquivos com o principal. Usar Context Mode nas consultas recorrentes e evidence-run bruto para os comandos verificáveis. Coordenar a memória do host (8 GB), compilação e uso da tela. D, E, F e G mantêm a ordem prevista. Nenhuma bateria completa por subtarefa. Entregar alterações, evidências, falhas, riscos e pendências ao principal. O estado detalhado permanece nos arquivos oficiais das tarefas e na continuidade.
