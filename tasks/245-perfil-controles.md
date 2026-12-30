# AET-245 · Controle do perfil e diagnóstico estruturado

[Leitura e filtragem](../docs/research/reconstrucao/rodada_traces.md) · piloto Swift e compilação otimizada aprovados. Medição com Instruments ativo pendente.

30/12/2026 · O Traces usa `AetherTraces.icon` e `interfaces/compile-icon.sh` como os demais apps (20cc5844). Instalação local, comparação de ICNS e assinatura estrita rJq1uGSZ, leitor N8rIxAUT. Variante clara validada. Escuro e vidro dependem de Xcode 26.

30/12/2026 · [Visualizador local do Aether Traces](../docs/research/reconstrucao/core_onda2.md#aether-traces-local) instalado e validado. A equivalência dos controles de produção, a medição de custo e a validação integrada permanecem abertas.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Core e interfaces. Dependências — AET-244.

## Fronteira e execução

CLI profile, .app, Settings e Studio observam fontes diferentes. Revisar options, report, model, collect e ações de lançamento. [Análise do recorte](../docs/research/reconstrucao/plano_perfil.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Centralizar decisão por sessão e próxima execução, serializar campos permitidos e apresentar a mesma captura nas interfaces. Integrar CLI natural e tradicional.

## Contraprova e recuperação

R245 · Dois lançadores disputam uma ativação. Injetar campos confidenciais sintéticos, versão desconhecida, disco cheio e comando inválido. Validar uma sessão legítima.

Flags globais contaminam processos. Revogar reservas e restaurar leitores e argumentos anteriores sem reativar captura.

## Critérios de aceite

- Só uma reserva elegível consome a ativação. Zero dado vedado em qualquer saída, inclusive erro e trace. Igualdade de decisão, resultado e destino headless, sem coletor persistente por acidente.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Reserva de ativação](../docs/research/reconstrucao/tdd_ativacao_perfil.md). Quatro casos isolados passaram também na biblioteca. Restam fonte de boot, composição com autoridade autenticada, exportação e paridade entre interfaces. Nenhum comando novo disponível ainda.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_boot.md). Expiração por boot e [consumo em uma abertura](../docs/research/reconstrucao/tdd_ponte.md). Credencial sintética no piloto. Faltam as integrações com instalação, canal e interfaces.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_cli_perfil.md). Pedido direto por CLI integrado ao fluxo instalado com keystore e telemetry. Controles de próxima abertura, Settings e sessão real seguem pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_profile_lock.md). R245-L1 a L4 verdes. Um openat por trava de perfil e permissões, codec v2 sem alocar, gramática única de permissões e validação dos nomes sem vetor. Sem expor controle de reserva pendente.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_open_reservation.md). Uma instância nula não autoriza captura direta nem reserva Next. Preservadas a abertura comum e a limpeza de intenções antigas.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_lab_evidence.md). Laboratório rejeita pares inválidos, separa tentativas e propaga falha depois de preservar o lote. Os dois testes de argv também passaram. Latência e comparação com o runtime seguem em aberto.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_profile_parse.md). PARSE1–2, VERB1–2 e ARGV1–2 verdes. Uma análise de extensões por argv original. Traduções revalidadas.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_lab_binder.md). LAB8–11 verdes. Amostras independentes e retirada de conteúdo bruto da ativação do relatório.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_lab_timeline.md). LAB12–14 verdes no Node. Nove fases, referência ausente e precisão de microssegundo.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_profile_next.md). Reserva por instalação, consumo e invalidação em andamento. Consultar CLI, Settings, eventos de filhos e limites do launcher no relatório da AET-241.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_6ffb8fe2.md). LVIEW1–3 e LAB15–17 passaram. Studio compilou. Medição nativa pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_performance_split.md). Comparação por empréstimo e exportação por demanda conferidas com pilotos e check GPUI.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_studio_collect.md). Coleta e atualizações separadas. Testes de seleção, turno e custo passaram com check GPUI.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_settings_split.md). Página de perfil compartilha uma identidade por desenho, mantendo o canal e a guarda de retorno tardio.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_settings_output.md). SO1–3 e STB1–5 passaram. Uma linha por recusa de escrita com auditoria.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_transport_reason.md). TR1–3 e RCL1–4. Leitor único para três rotas e uma saída comum para recusas de Activity. Preservação do Parcel e da reversão de concessão.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_writer.md). Escritor único no Binder e rótulos fechados de E/S para Activity e cinco consumidores adicionais.

29/12/2026 · [Evidências](../docs/research/reconstrucao/triagem_logs_ea1c.md). ZR1, LRJ1–2, ILDG1–3 e IPL1–3 passaram. Ver [recibos e decisões](../docs/research/reconstrucao/metodos_4dcc1f15.md). Restam as saídas com identidade e leitores acoplados.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_f8e8c0ad.md). No laboratório o aviso de staging indica a sessão e deixa de emitir o caminho absoluto. A guarda de criação recusa prova incompleta de propriedade.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_edb8dc45.md). BCC, RCLG e RTE preservaram os controles. Permanecem limites para dados sem sinalização explícita do produtor.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_first_use_log.md). FUL1–4 verdes. FirstUse e TransactionCount sobrevivem à perda do leitor de stderr. Contrapressão síncrona pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_profile_veto.md). VET1–4 e seis controles verdes. O descarte explícito conserva a reserva sem sondá-la. Diagnóstico obrigatório mantido.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_profile_selection.md). `--profile-scope package` e `--profile-min-duration` disponíveis em `run --profile`. O corte acontece na escrita. `profile-next arm` recusa as três opções até existir registro v3, por isso o Settings não muda.
