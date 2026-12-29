# Continuidade do Aether · M07 a M16

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 3, branch `marco/m07.5`. Mantenedor integrou [AET-165](../../tasks/165-contrato-gates.md) à reconstrução e pediu ondas de subagentes por dependência. A coordenação distribui arquivos exclusivos, integra os índices e serializa os builds no Mac de 8 GiB. A revisão de um método inclui os chamadores indiretos, laços, condições e a distinção entre contagem de texto e execução. Continuam suspensas funcionalidades do M07.5. Suíte nova integral só após a implementação, legado após aprovação da nova suíte, integração e M00 com aprovação específica.

- Sobre 69f44fd0, [texto Binder](reconstrucao/tdd_wire_text.md) e [revisão do codec](reconstrucao/revisao_binder_wire.md). WIRE1–3 verdes, comparação de interface sem String e sem Vec intermediário na leitura ou escrita. O extrator OBS original perdia a visita emprestada, movido para nullable_utf16 sem alterar asserções. Dez controles individuais OBS, DOM e END passaram. CLI com keystore,telemetry,rust-window 221657.6qCRmQ3E e sem defaults 221709.fs6tBTFG em offline locked -j1 com avisos. Nenhum caso congelado executado.
- Recibos run-20261228-. Src 221447.E9uKpAD0, macros 221458.VyV7WWt7, verificação de congelamento 221510.32TfdPs9 e revisão 221537.r8zAYETe. Context Mode processou 1166 decisões de 6688 e 12889 de 75660 pontos. 385 métodos pendentes com laço sem repetição sintática. Reuso dos levantamentos de Admin e Studio para os arquivos da revisão. Total 1399 de 7469, 6070 pendentes e 410 seletores no corte. RTK global 48,3% em 2788 comandos, ctx_stats 463 chamadas sem economia mensurada nesta sessão. Não confundir com o volume processado pelos clientes locais. Sync sobre 69f44fd0 encontrou 4040 fontes, todas vigentes. Conferências exatas do diff e das falhas. Próximos cortes em curso por dono, em especial marcador terminal do broker, apresentação por fonte e posições de objetos em PrivateExtras. Seguem reservadas as baterias finais.

- Sobre 5fed4a97, [confirmação de liberação no fim do broker](reconstrucao/tdd_binder_release.md), [Services](reconstrucao/tdd_service_lines.md), [sessões temporárias](reconstrucao/tdd_scratch_privacy.md), [origem dos tempos](reconstrucao/tdd_frame_timing.md), [coleta de quadros](reconstrucao/tdd_frame_source.md), [amostras de laboratório](reconstrucao/tdd_lab_binder.md) e [relatório em Node](reconstrucao/tdd_lab_timeline.md). 26 novos pilotos, com os Reds e verdes documentados. A confirmação de ausência de referências fortes é um limite superior, ainda sem consumo no Inspector. SC3 preserva o caso inicial sem worker nem conflito identificado. O [painel](reconstrucao/revisao_dashboard_frames.md) ainda controla o próprio cache. Sem alteração de código do painel, boot, GUI ou benchmark.
- Recibos run-20261228-. Studio falhou em 220357.UbA06nsK por um consumidor indireto de View.frames. FS4 ampliado em 220423.N9Glz9vd, 220435.opEDXNBM e 220445.1uQp1smC. Studio 220500.FmnesLsA e 221022.C8m5bsSi verdes, CLI com e sem features 221007.i0IQh6a0 e 221015.eUDfKm2b. SVC3 220914.IP1FFyuZ, FT1–3 220915.BruvOUAV, 220916.p9CwY0Wi e 220916.Uq06VsCh. PATH1–6 220916.7LMOGrsP, 220917.dfkgl21g, 220921.9fJipufi, 220926.xfXrcQ9K, 220931.tI9FLS8l e 220935.6UVLndnK. SEL1–4 220938.TXIJi7nR, 220940.I8Sc5Nz7, 220941.0soduscE, 220941.vqpUYDsA. LOG1–3 220942.CVpvIMpG, 220942.s7Wn5kU1, 220943.dzLMrHUP. FOC1–5 220944.tmQLglab, 220948.28NP5oWt, 220951.a7M2p7by, 220953.UFg3T9GZ e 220956.Wi7pTNdQ. LAB1–7 e 11 repetidos em 220832.Z7BBo7RK, 220832.flbYFiIr, 220833.u7ahqgWU, 220833.DzVn29px, 220833.R0uylA00, 220834.oFVxDSu6, 220834.hvJiuGdl e 220834.DbO4TFfd.
- Auditorias 220909.RkMotcPJ, 220919.GSM16pQF, 220933.So3e1q6b e 220933.YJs5y3RB, legado congelado sem execução 220935.bsXffdhV. Revisões 221051.FPhtBz3y, 221051.HXARFc4n e 221051.FtgpQcPx. Src 1131 de 6686 e 12679 de 75641 pontos. Admin 167 de 401 e Studio 66 de 380. Árvore ativa medida antes do corte UTF-16 com 1364 de 7467 e 6103 pendentes. Preservadas 18 alterações locais. Estimativa sem os 11 métodos locais em 1364 de 7456.
- Context Mode consultou os rótulos locais e processou inventários, revisões e 407 IDs sem repetição, com 26 seletores resolvidos. Sync e verify 221205.XBtlRU2s com 4040 de 4040, duas alterações posteriores concorrentes no stats. Conferências diretas para exatidão e edição. Sem proporção confiável. RTK global 2788 comandos e 48,3% de economia estimada, ctx_stats 463 chamadas e 0 B poupados na sessão. Seguem a leitura e escrita UTF-16 e estudo de correlação da retirada por fonte. Uma compilação de cada vez. Sem legado, regressão integral ou M00.

- Sobre f6f38697, [observação de Binder](reconstrucao/tdd_binder_observation.md), [argumentos](reconstrucao/tdd_profile_parse.md), [anexos de sessões](reconstrucao/tdd_session_metadata.md), [escopo de Logs](reconstrucao/tdd_studio_scope.md), análises de [retirada](reconstrucao/revisao_retirada_binder.md) e [Logs](reconstrucao/revisao_logs_studio.md). Todos os 14 pilotos novos passaram em seletores separados. OBS1–3 reduzem leitura de strings de 5 para 2 com dois observadores, sem usar consulta como autorização. As três tentativas que falharam na instrumentação do let-else foram corrigidas no extrator. AET-165 ainda demanda prova de retirada por instância, custo integrado e Trim externo autorizado.
- Evidências run-20261228-. Studio 214835.3o25cXbx, CLI com keystore,telemetry,rust-window 215845.LHObJbM0 e sem features 215855.Z5RNKPMj, todos check offline locked com um job. CLI ainda com 38 e 110 avisos. Rustfmt 215035.kgndObkg apontou divergências, inclusive preexistentes. Corrigidos trechos novos sem formatar o legado em massa. Diff staged 215721.shNK1hff. Repetições focais PARSE 215247.fP7fICFz, 215249.kksTXueZ, VERB 215250.yPt3FhpH, 215250.5dDk9tRL, ARGV 215251.uVn2PD97, 215251.eCK3tck9. BR3 215252.kKDeQ7Tu, KEY 215305.si6VTroG, PUMP 215305.daHEqDLY, SC1–4 215305.59bn8lrD, 215307.Opg8TFLC, 215308.di1lkRcT, 215309.Emufnmrb, LOG1 215310.F9wqwmVr, PATH1/6 215311.vYZbhi32 e 215312.gSXIsfyk, SEL3/4 215313.8E8aYCW1 e 215313.EcKLsSvB. Sem GUI ou boot Android.
- Scans src 215055.LeSGEWO7, macros 215110.e9w6iuMQ, Admin 215123.KsWrfrwu e Studio 215124.dfiicP5Z. Congelamento 215126.68XYB1rh sem execução. Revisões 215246.97BhLbRs, 215247.jYZSgogU e 215247.9nxpB6X9. Src 1120 de 6683, 12568 de 75602 pontos, 386 métodos pendentes com laço sem grupo repetido. Admin 146 de 391 e Studio 57 de 378. Árvore no instante da medição com 1323 de 7452 e 6129 pendentes. Os 11 métodos de diferença para a base limpa foram descontados por projeção. Sem incluir neste corte os vizinhos em revisão.
- Context Mode processou inventários, decisões e 381 seletores distintos, 14 novos resolvidos. Conferência direta dos arquivos para edição e dos resultados exatos. RTK global 2751 comandos, 48,5% estimados. ctx_stats 454 chamadas, 0 B poupados nesta sessão. Sync 4025 de 4025, verify 215524.wqffpTXp detectou quatro fontes alteradas em paralelo, sincronizar de novo. Não há denominador de leituras. Seguem em implementação a proveniência dos intervalos, coleta de Frames, amostras independentes do laboratório e leitura de serviços. Serializar builds, espaço abaixo de 2 GiB durante check. Não iniciar legado, regressão integral ou M00.

- Sobre d83f6cd5, [argumentos da CLI](reconstrucao/tdd_bench_argv.md), [validade do laboratório](reconstrucao/tdd_lab_evidence.md), [versão de Focus](reconstrucao/tdd_focus_version.md), revisões de [operações](reconstrucao/revisao_perfil_operacao.md), [dados de sessão](reconstrucao/revisao_focus.md) e [bibliotecas vizinhas](reconstrucao/revisao_bibliotecas_vizinhas.md). A revisão automática interrompeu a frente de cache de bibliotecas antes de executar NL1–3. Nenhuma mudança de produto nem execução desse painel. Manter pendente. Próximas frentes independentes em controles de perfil, consistência dos dados auxiliares de sessões encerradas, Frames, redução de releituras de Focus e atribuição da captura ao processo. Lab detecta saída fatal nas saídas disponíveis, separa artefatos por tentativa e falha após persistir um lote parcial. Não iniciar medições integradas nesta fase.
- Recibos run-20261228-. Studio 213515.H0BcUeSH. PATH1–6 213532.Kk77Gbws, 213534.TiAAUEns, 213537.3G481M7y, 213540.tJNHrxc9, 213543.h6CyMoE5, 213546.Qj5Qhzeu. SEL1–4 213546.d1cLfrsu, 213547.M5RBoAPG, 213547.VdBFKrIN, 213547.cRJbPTFs. SC1–4 213548.P0QVsAxe, 213553.L5vnTqXj, 213554.SMMLN7JL, 213555.irzVXtxX. WIN1–4 213556.N63jQB3A, 213557.X5lOocR8, 213558.g3shXPw7, 213558.vr61Vlji. Todos com saída 0. Checks CLI offline -j1 com keystore,telemetry,rust-window 213606.t5iGvPHW e sem defaults 213608.cT0hbUmZ, 38 e 110 avisos na biblioteca. Integridade legada 213619.kuqLNsy9 sem executar testes antigos. Limpeza exclusiva da árvore Studio 213735.8Z1BzvWb liberou 429,8 MiB. Conferência 213736.p1yNwS6K preservou 512 objetos ativos. 3,3 GiB livres. Manter compilação serial.
- Scans src 213608.9N6BVjIX, macros 213613.u50AyMZK, Admin 213618.hZMMuAUa e Studio 213619.EOsVbWdt. Revisões 213705.22e5mRIN, 213706.IGJc1M6R e 213706.9aOy943n. Src 1095 de 6679, 75593 pontos, 12294 com decisão, 386 métodos pendentes com laço sem grupo repetido. Admin 141 de 386 e Studio 56 de 378. Total 1292 de 7443, 6151 pendentes na árvore ativa. Diferença de 11 métodos da árvore publicada verificada na onda anterior, arquivos locais inalterados. Os pontos de scripts Python ficam registrados na documentação, fora desses totais Rust.
- Context Mode processou inventários, decisões e 367 seletores distintos, 14 novos resolvidos. Verify 213625.VDoqqSRT e 213831.piaHMbna após sincronização, 4009 de 4009 e pesquisa por sentinela. Acesso direto para verificar edições, trechos exatos e resultados. Sem denominador confiável de leituras. ctx_stats do principal 449 chamadas, 0 B de economia local. RTK em resumos e listagens, 2724 comandos e 48,5% estimados globalmente.

- Sobre 493f1283, [identidade de APKs vizinhos](reconstrucao/tdd_neighbor_identity.md), [conclusão do instalador](reconstrucao/tdd_installer_completion.md), [cobertura do Studio](reconstrucao/tdd_collector_paths.md) e [controle de custos](reconstrucao/tdd_observation_controls.md). A dica de provedor não fornece mais o manifesto ao cache verificado. Um evento ainda pendente adia os negativos terminais, sem retirar o sinal. Novas frentes em dados derivados de sessão, telemetria por operação e invalidação do catálogo, UID e bibliotecas. Sem prova de GUI ou tempo de resposta.
- Recibos run-20261228-. Studio isolado 212406.2G8fImhK. SEL1–4 212436.hNYuP7By, 212437.nHsHq53j, 212437.FkovpEyB, 212437.PiQvpHrC. W1 212438.eordQOnr, SEL 212438.9UNPRqCq. C1–3 212438.XRLWBhw5, 212439.sH1z5UIl, 212439.V5UHlQIH. AR1–6 212440.zuB5Wwdy, 212440.NHmHiIZ7, 212445.xkrJCjzw, 212449.EC6EqF5U, 212454.M9aBJWZO, 212454.BROyosP0. SET3–4 212456.3kvBvCmJ, 212457.X4MAQBY3. PW1–4 212457.KSWn3OoC, 212458.jTNjKhSr, 212459.Zxf3sxyy, 212459.tK8nNRDY. Todos com saída 0. CLI offline -j1 keystore,telemetry,rust-window 212504.vZzZfaGt, lib sem defaults 212514.9DfIa2mp, integridade do legado 212529.IyYNqkUk. Nova compilação isolada dos fontes do índice Git bd541640 sem 18 edições locais, CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0. Arquivo temporário inicial incompleto em 212614.cqIY4Kbc. Incluídos tests/fixtures e tests/differential do mesmo índice para as inclusões estáticas. CLI passou em 212650.lJ7suvb4 com 38 avisos. Diretório temporário removido.
- Scans src 212518.yHdcV64j, macros 212523.MQiHcBTf, Admin 212528.xLSSRcxt e Studio 212528.G1m677fQ. Revisões 212638.wnSZjvqW, 212638.wD05mOLP, 212638.YD6sq8ms. 1076 de 6679 em src, 114 de 377 no Admin e 55 de 378 no Studio. Total 1245 de 7434 e 6189 pendentes na árvore ativa. Src com 75585 pontos, 12099 revisados e 387 funções pendentes com laço sem repetição agrupada. Na cópia do índice, scan 212710.BYHnr2U0 e revisão 212731.lXmEddMd encontraram os mesmos 1076 métodos e 12099 pontos com decisão, 11 métodos a menos na fila. As alterações do mantenedor permanecem fora da publicação. Atualizar as duas bases separadamente.
- Context Mode processou scans, revisões e 353 seletores distintos com 17 novos resolvidos. Verify 212708.oXyCjNrY após sincronização, busca exata de inscrições em tdd_collector_paths. Escritas concorrentes podem deixar novos documentos pendentes. Consultas diretas para decisões de edição, código exato, diffs e resultados, sem denominador. ctx_stats da sessão principal 446 chamadas, 0 B poupados. RTK em resumos e listagens, 2707 comandos e 48,3% estimados globalmente. Não atribuir essa economia à onda.

- Sobre 8e9f9066, [Trim e liberação](reconstrucao/tdd_trim.md), [janela dos Traces](reconstrucao/tdd_session_window.md), [kqueue do Studio](reconstrucao/tdd_studio_watch.md), [observação do catálogo](reconstrucao/tdd_package_watch.md). Último callback libera capacidade. Quatro candidatos passam de seis leituras de recibo para quatro, ao custo de manter dois diretórios incompletos observados no piloto. Próximos cortes em [identidade de vizinhos](reconstrucao/revisao_visibilidade_vizinhos.md), interesses do Collector, [controles de custo](reconstrucao/revisao_custo_observacao.md) e confirmação de retirada. Arquivos de uso compartilhado ficam com um único editor até a coordenação receber a versão. Não abrir canal administrativo de Trim pelo journal.
- Recibos run-20261228-. CLI offline -j1 keystore,telemetry,rust-window 211316.SFTaB9NB e 211349.vlozu24O, lib sem defaults 211354.BQalXZh3, Studio isolado 211220.vCp3DhDA. Integridade legada 211409.gtPDXsZB e após consolidação do instrumento 211605.y1jBLmJb. Objetos frios removidos após compilação 211357.fnPKPquZ e 211555.9GVTms3k, 362 e 6, 512 ativos preservados. Scans src 211359.QBhbVpeB, macros 211404.NN7YVPBR, Admin 211408.6WCmQVWj e Studio 211408.QbxB1exe. Scans atualizados do src e macros 211556.AGdlSk4T e 211601.d8DLQzxE. Revisões 211633.hHsoJXfe, 211633.ZsQOkm0i, 211633.6RREqFg4. Total 1193 de 7424, 6231 pendentes. Src 1038 de 6676, 75579 pontos, 11683 com decisão, 392 funções pendentes com laço sem grupo repetido. Admin 114 de 377 e Studio 41 de 371. 336 seletores distintos, 16 novos resolvidos.
- RTK em resumos e listagens, 2680 comandos e economia global estimada em 48,5%. Context Mode na busca por caminho, processamento dos quatro inventários, revisões e seletores, busca exata de publicação no piloto do catálogo. Leituras diretas para decisões de edição, verificação de código e resultados exatos. Sem denominador de leituras. ctx_stats do principal 444 chamadas e 0 B poupados na sessão. Verify 211356.448slNYu e 211711.nX1enqbA após sincronização, 3994 de 3994 no último. A cobertura muda durante escritas simultâneas.

- Sobre 0289235d, [verificação de APKs](reconstrucao/tdd_apk_set.md), [cache de sessões](reconstrucao/tdd_session_cache.md), [projeção sem lista](reconstrucao/tdd_gate_projection.md) e [escolha por origem](reconstrucao/tdd_session_selection.md). A alocação do comparador caiu de 129 a zero em 64 partes. A sessão retida deixou de duplicar o vetor com 4096 eventos. Sem conclusão sobre tempo ou RSS. Próximas frentes independentes em [ingestão](reconstrucao/revisao_ingestao.md), [vizinhos](reconstrucao/revisao_vizinhos.md) e Trim privado no Health. Instrumentar antes de alterar. Nenhum controle remoto para o observador. Sessão integral, Android, GUI e R165-09 abertos.
- Recibos run-20261228-. CLI offline -j1 keystore,telemetry,rust-window 210426.QJNSHeXZ, lib sem defaults 210436.vX0icAS2, 38 e 110 avisos. Studio 210207.unl8sqpe com os mesmos parâmetros da onda anterior. Admin via focused.py R165-ADM8 210437.ruVf0PoZ. WIRE5 210457.GYeSWkSL e BR4 210502.6TuTbVDy. TREE1–2 210503.8ESbyhVm, 210504.iHueV0Ld. BVIEW1–3 210504.fkkS47qa, 210505.Wte1lXgX, 210505.w4Fz8YGX. VIEW1–2 210505.R7DfDIdA, 210505.0UYMbosn. SEL 210506.nA2LXeGB. Todos os pilotos de controle com saída 0. Inventário do legado intacto 210526.1P9CB0LV. Nenhuma execução do legado.
- Scans src 210514.xfo6GDMa, macros 210519.avIB7vyg, Admin 210525.oIyhLB4u e Studio 210525.v3EebKeX. Revisões 210628.fgpzmEwu, 210628.MqF6lXGt, 210628.8OrRcaqF. 995 de 6671 em src, 104 de 375 no Admin, 41 de 371 no Studio. Total 1140 de 7417, 6277 pendentes. Src com 75562 pontos, 11374 com decisão e 395 funções pendentes com laço sem grupo repetido. MCP processou índices, decisões e 320 seletores distintos fora o cabeçalho, 14 novos resolvidos. Busca exata JournalVersion. Verify 210641.4XZ6sLVQ detectou duas fontes defasadas durante edições. Após sincronização 210758.n2gkP5nG, 3982 de 3982. Leitura direta para edição, exatidão dos diffs e evidências, sem denominador. ctx_stats principal 441 chamadas, 0 B poupados nessa sessão. RTK em resumos e listagens, 2646 comandos e 47,3% de economia global estimada. Sem extrapolação para o lote.

- Sobre ed262133, [segundo Gate e sete controles](reconstrucao/gates.md), [broker](reconstrucao/tdd_broker_wire.md), [reserva](reconstrucao/tdd_open_reservation.md), [um manifesto por operação](reconstrucao/tdd_admitted_read.md), [arquivos](reconstrucao/tdd_private_objects.md), [envio de frames](reconstrucao/tdd_packet_cost.md) e [ppoll de referência](reconstrucao/revisao_ppoll_reference.md). Três subagentes com propriedade exclusiva de arquivos e revisão cruzada. A coordenação integrou o Core, contratos e índices. Autorização do broker por lançamento, vínculo de endpoint por posição, sequência desde um. Sem novo worker para observar. WIRE5 cruzou nove linhas reais com Admin. O último relato não é uma garantia de posse corrente. [Riscos](reconstrucao/revisao_broker_wire.md) e [cache e projeções](reconstrucao/revisao_suspensao_leitura.md). Próximos cortes em cache e seleção de sessão, custo sem detalhe, [validação na instalação](reconstrucao/revisao_container_fluxos.md), registro anterior à enumeração de vizinhos e proteção da confirmação em atualização silenciosa. Não tocar nas alterações do usuário em install_with_options. Pendente validar o processo completo, interface gráfica, Trim, R165-09 e referência Android.
- Prefixo run-20261228-. CLI -j1 com keystore,telemetry,rust-window 204124.JT0obn7w e 205049.T6SAzG5K, lib sem defaults 205054.6QucXqnf, 38 e 110 avisos. Studio verificado com CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo check --offline --locked -j 1 --target-dir target/reconstrucao-studio-check --manifest-path interfaces/studio/Cargo.toml em 204516.vvBHd1pL e 205100.e0MCTBr3. Emissão TRACE3 205305.LMq1bNju, TRACE1 205410.tGEtrYHS, P245-DIRECT 205411.A9mN90cW e P245-CLAIM 205411.wfm9yoZF. Cada piloto Rust pelo seletor exato de focused.py. Integridade do legado 204617.HLCTUU35 e 205133.oC3qQm7j. Limpeza após verificação, 205250.Vq4cytbG 429,8 MiB da árvore isolada, 205415.bgCLf0RL nove caches incrementais antigos, 205416.6PTaDHEl 205 objetos obsoletos e 512 ativos preservados.
- Scans src 205124.kIFMzWXU, macros 205129.2BTTLM8z, Admin 204613.enuy8GG2 renovado 205133.MUamOGkf, Studio 204614.sEaGhb5k. Revisões em 205232.nUOPHpZ1, 205233.ytgTALv8 e 205233.2tlk8v6G. 989 de 6668 no src (324 mudanças e 665 preservações), 94 de 365 no Admin e 27 de 365 no Studio. Total 1110 de 7398, 6288 pendentes. No src 75555 pontos, 11357 com decisão, 395 funções pendentes com laço sem grupo repetido. Context Mode processou inventários, filas e seletores. 306 nomes e IDs exclusivos, 37 novos resolvidos. Verify 205236.m7FUZf6z 3970 de 3970. Busca exata Segundo dono após reconciliação das escritas simultâneas. Leituras diretas para verificar código, ausências no índice, diffs e resultados exatos. Sem denominador de leituras. ctx_stats da sessão principal 436 chamadas, 0 B economizados. RTK em resumos e listagens, 2616 comandos e 47,4% de economia global estimada. Não confundir cobertura ou estatísticas globais com economia local.

- Sobre f843702d, [decisão de trace](reconstrucao/tdd_trace_decision.md), [custo no dono](reconstrucao/tdd_health_cost.md), [IOKit](reconstrucao/tdd_suspend_owner.md), [drenagem](reconstrucao/tdd_managed_drain.md), [LMKD](reconstrucao/tdd_lmkd_poll.md), [ppoll convidado](reconstrucao/tdd_guest_poll.md) e [espera Darwin](reconstrucao/tdd_native_poll.md). Falha real de eventos com descritor repetido corrigida sem nova chamada nativa. Próximos cortes independentes em [reservas](reconstrucao/revisao_reserva_abertura.md), fixture ppoll de referência e autorização de observação no broker. Não identificar um endpoint somente por PID. A entrada do produto ainda delega a m03.rs congelado. Nenhuma prova de pressão, do broker integrado, dispositivo ou overhead em tempo.
- Recibos run-20261228-. Checks offline -j1 CLI keystore,telemetry,rust-window 202102.9UpC6Fom e lib sem defaults 202115.5jWAde5R, 38 e 110 avisos. Novas provas focais após integrar a espera, R248-MD1 e MD2 202140.1QMPDt8a e 202142.kz4QoPbw, R249-LMK3 202142.BotnRAOm, R251-POLL1 202143.tGWe4PfW, R165-HEALTH8 202144.MDNOPPB6, um teste executado por comando. Integridade do legado 202107.d93yJOaF, sem execução. A limpeza 202320.JKfG1iU1 após Cargo removeu 207 objetos antigos e preservou os 512 ativos.
- Inventário 202057.EJxEkeqM, argumentos de macro 202102.K1mD3lBB, revisão 202208.Qw4lj7Pn. Em src, 855 de 6643 métodos, 284 mudanças, 571 preservações, 75386 pontos, 9804 com decisão, 400 funções pendentes com laços sem repetição agrupada. Admin 76 de 357 e Studio 26 de 364. Total 957 de 7364, 6407 pendentes. Context Mode processou o inventário e a fila, validou 269 seletores distintos e resolveu os 21 novos. Verify 202235.G4dfY8Vc 3940 de 3940. Novo sync com 3947 fontes e busca exata de alocações em tdd_native_poll. Leituras diretas para código, conferência de diffs e saídas exatas, sem denominador de acesso. ctx_stats principal 433 chamadas e 0 B poupados na sessão. RTK em resumos e listagens com 2543 comandos e 46,9% de economia global estimada, sem atribuição ao lote.

- Sobre d83a14e6, [reservas e permissões](reconstrucao/tdd_profile_lock.md), [catálogo](reconstrucao/tdd_admission_cost.md), [índice dos filhos](reconstrucao/tdd_telemetry_aggregate.md), [gravador v1](reconstrucao/tdd_stages_limit.md), [despacho Android](reconstrucao/tdd_binder_domain.md), [leitura finita](reconstrucao/tdd_guest_budget.md) e [retenção](reconstrucao/tdd_retention.md). Revisão central das ações indiretas e [decisões por método](reconstrucao/indices/revisoes.tsv). Não considerar o caso de links estáticos como prova contra a troca simultânea do diretório. Em paralelo prosseguir com a ativação autorizada da próxima abertura, a seleção de outro dono de Gate e o instrumento de R165-09. Preservar a separação entre o broker e o worker Health e entre consumidores que compartilham PID. Não iniciar benchmark.
- Evidências run-20261228-. Checks offline da CLI com keystore,telemetry,rust-window 195723.lWhHBRby e 195818.6iwMT8tz após ajuste de escopo (42 para 38 avisos), lib sem defaults 195730.iPs8AqOM (110 avisos). Seletores Python rejeitados por focused.py, exclusivo para Rust, em 195733.EAJ7R1so, 195733.UsNavFTB e 195733.dqOD1SIW. Executar via python3 -B -m unittest com o nome completo de cases.tsv. DIAG1 195759.WpTX4mtC, DIAG3 195801.bZyd1IaY e P244-JSON 195802.zTKe3e0p verdes. Rust via python3 -B tools/architecture/focused.py com CARGO_NET_OFFLINE=true e CARGO_BUILD_JOBS=1. P245-02A 195822.z34iZDCc (compilação de 80 s, 11 avisos), B 195944.H3aNzlGa, C 195945.4m0Efojb, D 195945.XTM2Gm8Z, BOOT 195945.zvqtQeAA, CLAIM 195945.omYd6s09, P244-03 195945.z6f5Z9Xt, ROUTE 195945.wMk0U3Vp e P244-14 195945.kpLNYVxf verdes. Integridade do legado 200005.NySKoIfg, sem execução. Descarte de 184 objetos frios e preservação de 512 ativos em 195954.8hQBZudi. 2,6 GiB livres. Manter compilação única.
- Scanner 195955.IUv3m9SA, macros 200000.5JCPumzB, revisão 200014.oH3KgeTc. Em src, 772 de 6637 métodos, 255 mudanças, 517 preservações, 75378 pontos, 8504 com decisão, 408 métodos pendentes com laço sem grupo repetido. Admin 76 de 357 e Studio 26 de 364. Total 874 de 7358, 6484 pendentes. 18 novos pilotos, 248 entradas com seletores e IDs únicos. Context Mode consultou por árvore, processou inventário, revisão e resolução dos 18 seletores. Consulta exata R245-L4 após sync de 3922 fontes. ctx_stats da sessão principal com 425 chamadas e 0 B poupados. RTK via daily e listagens, 2497 comandos e estimativa de 46,2% global. Leitura direta após busca para conferir contratos, editar e validar trechos exatos. Sem denominador de leituras. Não confundir cobertura do índice e economia.
- Após d8e5d2d2, [observação de filhos](reconstrucao/tdd_posix_watch.md), [posse](reconstrucao/tdd_posix_cleanup.md), [erros do presenter](reconstrucao/tdd_supervision_text.md), [fila Binder](reconstrucao/tdd_parcel_queue.md), [HostService](reconstrucao/revisao_host_service.md), [captura](reconstrucao/tdd_capture_cost.md). Prefixo run-20261228-. Check CLI 194005.Ds2QHgbQ e lib sem defaults 194015.vfGOHbNU, 38 e 110 avisos. Controle de captura P244-07 194024.YXexMeNR, P244-10 194201.AxzW0LFm, P244-13 194201.5ptCzvjg. Término R248-S7 194201.T40Vs4vY, S8 194202.pq8ert9B, VIEW5 194202.diyRYahL. Saídas zero, libtest com 11 avisos. Integridade do legado 194223.002Jc4lZ. Sem execução legada ou benchmark. Próximos cortes incluem a leitura de log sob produção contínua VIEW6, a revisão de sessões autorizadas e o custo da drenagem. Permanecem as obrigações de AET-165 em sessão privada e medição integrada na fase 4.
- Scanner 194207.gYOK9CGU, macros 194214.IBMd8cst e revisão 194247.6ghqSBtA. Em src, 599 de 6631, 227 mudanças, 372 preservações, 75358 pontos, 413 métodos pendentes com laço sem repetição agrupada. Em Admin 76 de 357, Studio 26 de 364. Total 701 de 7352, 6651 pendentes. 230 casos novos registrados com nomes e IDs exclusivos. A fila de métodos inclui decisões de preservação e não significa aprovação de uma suíte. Context Mode consultou fontes e processou inventários e filas. A verificação 193215.PKXl8TQ9 encontrou uma fonte alterada durante escrita. Refeito sync e verify em 193254.eikvc9I5 com 3892 fontes e 194302.iQwJONbR com 3905, zero antigas. 412 chamadas na sessão e 0 B poupados em ctx_stats. RTK via daily e listagens, 2463 comandos globais, estimativa global de 44,6%. Consultas exatas fora do filtro para edição, verificação de assinaturas e registros. Sem proporção calculável das leituras diretas.
- Desde 6cf2f2a7, [falha do diário e distribuição](reconstrucao/tdd_health_delivery.md), [árvore do Inspector](reconstrucao/tdd_admin_tree.md), [proteção de texto](reconstrucao/tdd_session_redaction.md), [codec Binder](reconstrucao/tdd_parcel_plan.md) e [acesso compartilhado](reconstrucao/tdd_shared_access.md). Prefixo run-20261228-. Em src, scanner 193007.qtglPp4g, macros 193015.NUilydA5 e revisão 193052.Exa0z4at. 448 de 6626 métodos, 207 mudanças e 241 preservações. 75383 pontos. Admin 193143.7QiWAl0I e 193206.5qLv6i7a, 76 de 357. Studio permanece em 26 de 364. Total 550 de 7347, 6797 pendentes. Removido somente o alvo temporário do Studio, cerca de 3 GiB livres. Próxima unidade de coordenação em AET-248/250/251 é a espera dos filhos posix_spawn de ANGLE e presenter, incluindo perda de posse, ESRCH no registro e sondagem de 5 ms. Manter os caminhos de sinal e coleta separados.
- Auditoria desta onda. Context Mode 408 chamadas de sessão e zero bytes poupados pelo medidor. Busca por arquivo, processamento dos TSV de inventário, revisão e casos. Leituras diretas de fonte para interfaces, diff, edição e conferência de recibos. Sem fração de leituras confiável. 3891 fontes sincronizadas. RTK via daily e listagens, 2444 comandos globais e 44,7% de redução estimada global. Saídas dos testes preservadas sem RTK.
- Após 22f91173, [diagnósticos](reconstrucao/tdd_diagnostic.md), [buffers Binder](reconstrucao/tdd_transport_buffer.md) e [Inspector](reconstrucao/tdd_inspector_cost.md). Diário local run-20261228-. Nove casos novos. Controles Inspector 191704.LmMWppEv e 191705.ed2zfjtv. Studio 191705.MHW5NjI1, CLI 191746.JteiHUzO, lib sem defaults 191757.DbXvSPQ6 e análise estática dos alvos de teste 191913.hQ7oOsNq, saída zero com avisos. Sem execução do legado. Continuar centralização do codec no [plano Binder](reconstrucao/revisao_context_transport.md), [custo da árvore](reconstrucao/revisao_inspection_cost.md), [recuperação](reconstrucao/revisao_recovery.md) e [materialização](reconstrucao/revisao_materialize.md). Na ponte SVC falha de proteção encerra o worker. Não extrapolar para a API Rust direta nem alegar vazamento entre processos.
- Scanner src 191818.V23J325y, macros 191826.oqpyr2lW e revisão 192017.Gt1wbcfn. 435 de 6621, 195 mudanças e 240 preservações, 75380 pontos. Studio 191841.jtyvmRuo e 192017.jS6wjEBx, 26 de 364. Admin em revisão separada. RTK com daily e rtk ls, Context Mode para busca e processamento de recibos e TSV. Leituras diretas de blocos exatos para migração, provas e auditoria. Inventário não indica ganho de desempenho.
- Após 96e3a26f, [cancelamento](reconstrucao/tdd_cancel.md), [volume](reconstrucao/tdd_volume_scope.md), [energia](reconstrucao/tdd_power_source.md) e [filtro de logs](reconstrucao/tdd_record_filter.md). Nove casos novos focais, controles de coleta, raízes, navegação e chave aprovados. PUMP 190949.YWCQhyJB e KEY 190950.SzdJVfOE. Check Studio isolado 191004.encWrUA4, CLI keystore,telemetry,rust-window 191350.di2LHuOK e lib sem defaults 191401.nTFEeX73, saídas zero, 39 e 110 avisos nos dois últimos. Hashes do legado 191155.l99x1wKN. Sem regressão executada.
- Atualização do inventário, prefixo run-20261228-. Scanner 191034.sXiZPzFP e revisão 191150.hnG3yuB4 em src, 338 de 6620 decisões, 180 mudanças e 158 preservações, 75387 pontos, 428 pendências em laço sem repetição agrupada. Macros 191040.PomtuP43. Studio 191044.pwNbE4s1 e 191154.1ZV68Z1B, 22 de 364. Admin inalterado. Próximas revisões em diagnóstico de primeira exceção, buffers Binder, recuperação e árvore do Inspector.
- Uso local nesta etapa. RTK via daily para Git e rtk para listagem, 2402 comandos globais e 44,9% de redução estimada global. Context Mode em consultas agrupadas e processamento dos TSV de chamadas e revisão. 3869 fontes sincronizadas, 398 chamadas de sessão e zero bytes poupados pelo medidor de sessão. Leituras diretas para diff, contratos completos, edição e recibos exatos. Corrigidas consultas de arquivo sem termo com nova busca agrupada. Sem denominador para fração das leituras diretas.
- Desde dc9d0c96, [volumes](reconstrucao/tdd_volumes.md) em 29688f39, [direitos](reconstrucao/tdd_rights_cost.md), [APEX](reconstrucao/tdd_apex_cost.md) e [ícones](reconstrucao/tdd_icon_cost.md) em 9455e429, [parada](reconstrucao/tdd_stop.md) em 82ffa653, [amostras de filhos](reconstrucao/tdd_child_sample.md) em 38441d5b, [macros](reconstrucao/tdd_macro_arguments.md) em b5363e63, [JSON](reconstrucao/tdd_permissions_json.md) em 596fe964, [consulta do APK](reconstrucao/tdd_permission_query.md) em e0801c84, [manifesto](reconstrucao/tdd_manifest_cost.md) e [saída textual](reconstrucao/tdd_permissions_text.md) em 19d73da1. Preservadas as 18 modificações locais iniciais, 446 inserções e 92 exclusões. Antigravity isolado em `tools/antigravity` 8343751b. Não incluir arquivos de usuário ou alterar a [dependência da GUI](reconstrucao/README.md#evidência-local-e-continuação) após a limpeza de target.
- [AET-165 e Aether Traces](reconstrucao/tdd_gate_trace.md). Primeiro recurso de power.health.notifications com 7 transições e 2 gerações. As oito provas do dono incluem comparação do conjunto de descritores em filho isolado. [Origem no log](reconstrucao/revisao_traces.md), [leitor](reconstrucao/tdd_gate_admin.md) e [Inspector](reconstrucao/tdd_inspector.md). Sem ativar o recurso por leitura. Sem boot ou observação visual. Próximo trabalho inclui separar as épocas de outros donos e verificar o ciclo integrado em sessão privada. O controle administrativo de Trim e o custo observado e desligado ainda exigem provas. Não promover o estado dos outros Gates por analogia.
- [AET-250](reconstrucao/tdd_switch_cost.md) transferiu a troca de Activity para switching com empréstimo do índice do processo e uma passagem nos diálogos. [AET-251](reconstrucao/tdd_volume_roots.md) empresta a raiz e o diretório do APK mantendo as verificações. Próxima unidade em 251 é [retirar duplicações de descritor no escopo](reconstrucao/revisao_volume_scope.md). Em 248 preservar a posse e a coleta em falha permanente de sinal, tratar ECHILD sem sinalizar outra identidade. Em 244/245 continuar sessão multiprocesso e Settings. Em 250 manter prioridades de criação, layout, desenho e retirada. Demais frentes em andamento conforme plano.
- [Fila por projeto](reconstrucao/tdd_review_scope.md). Prefixo local `run-20261228-`. Em `src`, 185751.WbAsHekE e 185849.X4yBP3gU, 6.618 corpos e 75.379 pontos. 327 decisões, 175 mudanças e 152 preservações, 6.291 pendentes. 429 pendentes com laço sem grupo de repetição. Macroargumentos em 185757.8t2YHM2G são evidência suplementar. Em Admin 190039.GcSqSEUB e 190103.mWKPWQ9Y, 15 de 351. Em Studio 190039.LNj6tDKP e 190103.hF13XFQL, 16 de 359. [Reprodução](../../tools/architecture/README.md). Executar no diretório de cada projeto e selecionar o mesmo escopo na revisão. Verificar hashes e renovar as decisões afetadas. Integridade do legado em 190103.73Ytb6Sw sem executá-lo.
- Ferramentas. `aether-context verify` em 190146.DJmBaDGR, 3.858 de 3.858 elegíveis na verificação intermediária. Buscas locais específicas por dono e prova. Processamento dos inventários e filas com Context Mode, com cópias locais inspecionadas de stdout bruto. Leituras diretas delimitadas para edição, conferência de símbolos, recibos e correções. O MCP informou 392 chamadas, 0 B poupados nesta sessão. RTK estimou 44,9% globais em 2.374 comandos. Nenhuma atribuição dessas economias globais ao lote nem proporção de leituras sem denominador. Uma compilação pesada por vez. O controle de limpeza recusou três tentativas com compilador ativo. Confirmar inatividade antes de remover artefatos. Nunca remover fontes, perfis de usuário ou insumos das provas.

28/12/2026 · Fase 3 em `dc9d0c96` na `marco/m07.5`, publicada e sem execução de legado. Preservadas as 18 alterações rastreadas iniciais, 446 inserções e 92 exclusões. Antigravity ficou separado em `tools/antigravity` (`8343751b`). Não incluir as outras alterações, a árvore website ou imagens. Respeitar a [dependência da GUI local](reconstrucao/README.md#evidência-local-e-continuação) após a limpeza. A pasta target/release/build permanece ausente.

- Pedido adicional do mantenedor em 28/12. Conferir por método e por chamada se há trabalho evitável, incluindo chamadas indiretas e laços. [Fila, TDD e limites](reconstrucao/tdd_chamadas.md) · [decisões explícitas](reconstrucao/indices/revisoes.tsv) · [imagem e volumes](reconstrucao/tdd_custo_imagem.md). Em 174315.6odSgR26 e 174533.yC4F1h8r, 6.582 corpos com 121 decisões, 6.461 sem registro e 436 com ponto em laço sem grupo repetido entre os pendentes. Executar novamente --calls e review.py sobre o stdout original após mudar src, seguindo [o guia](../../tools/architecture/README.md). Conferir hashes e reavaliar os consumidores antes de atualizar decisões. Contagem sintática não prova frequência, custo nem autorização.
- Implementações parciais e controles novos em 242 a 252. [Perfil da abertura](reconstrucao/tdd_cli_perfil.md), [custos de leitura](reconstrucao/tdd_metadados.md), [supervisão](reconstrucao/tdd_supervisao.md), [Binder](reconstrucao/tdd_papeis_binder.md), [janela](reconstrucao/tdd_eventos_janela.md), [locks](reconstrucao/tdd_locks.md) e [CLI](reconstrucao/tdd_quoted.md). Planos e tarefas em andamento. Próximos alvos em 247 são a leitura antecipada de Area::check, a aquisição de Room, Entry::resolve_with_digest e record. Preservar recusa antes de alterar o volume e revalidar no uso. Em 248 a 253, tratar geração, prazo, revogação, sinal e controle de entrada, sem trocar proteção por economia aparente. Em 244 e 245 faltam integração multiprocesso, ativação por sessão, Settings e provas reais. Verificar ainda os recortes restantes das tarefas anteriores. Não iniciar suíte nova completa, legado, M00 ou funcionalidade M07.5.
- Sem lote longo ativo na conferência das 17h46. Verificação do índice 174600.HWBc1ba9, 3.814 de 3.814 fontes elegíveis. Consulta exata de permission_source confirmada. Context Mode local para consultas de origem e processamento dos inventários de chamadas e da fila. Leituras diretas para edição e exatidão. Um log privado fora da área do MCP foi processado a partir de cópia temporária local filtrada quanto a conteúdo sensível. Corrigidas a consulta com campo não suportado e a seleção de prefixo sem caminho. ctx_stats da sessão marcou 374 chamadas e 0 B poupados. O RTK global informou 42,8% estimados em 2.253 comandos. Sem fração de uso por leitura direta nem economia atribuída a partir da cobertura.

28/12/2026 · Fase 3 sobre 90578167. [Coleta opcional](reconstrucao/tdd_perfil.md), [ELF](reconstrucao/tdd_elf.md), [sockets](reconstrucao/tdd_sockets.md) e [proteção](reconstrucao/tdd_protecao.md). Aplicar as próximas mudanças do grafo e a composição das sessões de perfil. Mantidas as restrições do plano. A primeira verificação do índice 164105.n51Rm937 viu três edições sem sincronização. Após sincronizar, 164207.rUMRTzF0 verificou 3.746 fontes. Consultas por caminho e processamento local dos métodos por ctx_execute precederam a conferência direta dos intervalos para edição. RTK via daily e listagens, economia global de 42,4% para 2.060 comandos, sem atribuição ao recorte. ctx_stats da sessão indicou 349 chamadas e 0 B poupado. Cobertura não mede economia.

28/12/2026 · Fase 3 sobre 859660e8. Ferramentas de 242, correção do perfil sem keystore e [recorte de ABI com TDD](reconstrucao/tdd_paginas.md). Continua 243 em ELF, memória e sockets e 244 em perfil. Mesmas restrições de execução. Não restaurar cegamente o hash inicial de manifest.rs, a mudança de sete linhas de disponibilidade foi registrada à parte preservando os trechos do mantenedor. As integrações Antigravity ficam em tools/antigravity.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) sobre 0ef394ce. Mantenedor aprovou a fase 3 e pediu comentários úteis sobre motivo e consumidores. Início da [AET-242](../../tasks/242-governanca-arquitetural.md) com testes focais. Conservar os 18 arquivos de abertura, não rodar baterias ou legado. A aprovação substitui a pendência de fase 2 abaixo.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) sobre c60647e5. Fase 2 submetida. [Plano, árvore e tarefas](reconstrucao/plano.md) · [TDD, matriz e reversão](reconstrucao/matriz.md). ADRs 122–125 propostos. Aguardar autorização do mantenedor antes da implementação. Nenhum processo de prova iniciado, M07.5 funcional suspenso. Na retomada conferir HEAD, status, processos, último evento e hashes de abertura, preservando as 18 alterações locais. Se aprovada a fase 3, começar por [AET-242](../../tasks/242-governanca-arquitetural.md) e registrar o Red do inventário e da regra de fronteira em prova própria. Não iniciar suíte completa, legado ou M00. Antes de abrir a GUI local, observar a [dependência de dois recursos após a limpeza](reconstrucao/README.md#evidência-local-e-continuação).

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) sobre 9d4aa120. [Diagnóstico transversal](reconstrucao/diagnostico.md), [grafo](reconstrucao/dependencias.md), [15 garantias](reconstrucao/invariantes.md), [custos](reconstrucao/custos.md) e trajetos [Core](reconstrucao/fluxos_core.md) e [Android](reconstrucao/fluxos_android.md). Fase 1 registrada com os limites do método. Próxima etapa é o planejamento integral. Nenhuma permissão de implementação ou execução do legado.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) sobre aa6dfe92. [3.642 de 3.642 arquivos da base](reconstrucao/README.md) com os doze campos. [Duplicações](reconstrucao/duplicacoes.md) com 62 grupos e 17 mecanismos candidatos. Fase 1, fechar os cruzamentos de caminho, segurança, fronteiras e custos. Nenhuma execução de suíte, refatoração ou permissão para implementar. Os resultados históricos não são uma nova baseline.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) sobre 999f4fa7. [3.556 arquivos, 86 pendências](reconstrucao/README.md). Fase 1. Concluída a leitura das tarefas da base e dos testes de integração de raiz. [Tempos](reconstrucao/artefatos.md) não podem usar a hierarquia reconstruída apenas pelo fim textual. [Varredura física](reconstrucao/auxiliares.md) não autoriza exclusões. Continuar pelos 86 documentos restantes, análises transversais e plano integral antes de solicitar autorização. Nenhuma mudança de runtime.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 725c09e3. [3.280 análises e 362 pendências](reconstrucao/README.md). Na reconstrução exigir conservação das amostras entre threads, contagem única das linhas compartilhadas de serviços e vínculo por ID entre tentativa e exibição. Continuar pelas assinaturas, painéis, testes de raiz, interfaces, tarefas e documentos. Cache removido por solicitação do mantenedor. Não refazer builds ou acionar a suíte antiga.

28/12/2026 · Atualização da [AET-241](../../tasks/241-reconstrucao-core.md). Bloqueio de espaço resolvido após limpeza autorizada dos caches de compilação. Sync e verify voltaram a passar. Mantidos os arquivos de laboratório, a baseline, os artefatos de distribuição e os dois experimentos com IR. Prosseguir na fase 1.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre ded6edd7. [2.971 análises, 671 pendências](reconstrucao/README.md). Incluídos 226 arquivos diferenciais, 72 instrumentos, 66 imagens e 32 registros. Duas mudanças externas de metadados .DS_Store em website, originais preservados. Espaço inferior a 1 GiB impediu nova sincronização. Conferir espaço, status, sync e verify antes de confiar nas entradas novas ou alteradas. Para as demais, verificar a assinatura da fonte e a base. Prosseguir com evidências em texto, instrumentos restantes, documentação, tarefas e recursos. Não executar baterias.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 98329ff1. [2.575 análises, 1.067 pendentes](reconstrucao/README.md). [O pool de boot](reconstrucao/ativacao_servicos.md) aparece nas cinco operações. Preservar a barreira de dados e fontes. A [revisão da distribuição](reconstrucao/distribuicao.md) prevê falta de biblioteca no teste de restauração. Próximos recortes incluem suíte diferencial, imagens, registros, material tabular complementar e ferramentas de laboratório. Sem implementação ou nova coleta no runtime.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre e4ef3cea. [2.253 análises, 1.389 pendentes](reconstrucao/README.md). Preservar o trabalho inicial. [Roteiros](reconstrucao/roteiros.md) registra o conflito entre o passo 8 atual e o G10, além da exclusão de dados do dispositivo em AET-070. Não iniciar esses coletores. Próximos recortes incluem fixtures restantes, infraestrutura de testes, recursos do Studio e recomposição das séries tabulares. Sem avanço funcional ou bateria.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 9d540e8a. [1.841 arquivos analisados](reconstrucao/README.md). Cobertura individual dos 588 arquivos de src na base, incluindo alterações locais originais. [AET-130](reconstrucao/laboratorio.md) identifica falhas elegíveis para estatística e controles contados em duas séries. Manter a revisão aberta para consumidores, fixtures, scripts, ferramentas, evidência e documentação. Prosseguir com roteiros do presenter e oráculos independentes. Nada de avanço funcional ou bateria.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 142f3363. [1.451 arquivos analisados](reconstrucao/README.md). Os [registros de clique](reconstrucao/medicoes.md) misturam definições do início da latência e mostram intervalos negativos entre relógios. Preservar os dados, separar callback e momento visível e investigar em TDD após aprovação. Continuar saldo de Android, fixtures, TSV históricos e consumidores. Sem alteração de produto, execução de testes ou encerramento.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre b1282601. [1.290 análises](reconstrucao/README.md). Saldo de src/core e src/shared coberto. [AET-206](reconstrucao/coleta.md) exige conferir atribuição de folhas além da soma de amostras. Arquivos pessoais e históricos intocados. O limite de 1 GiB interrompeu sync. Após a recuperação de espaço pelo host, sync e verify voltaram a passar. Usar consultas seriadas. Continuar em resultados diferenciais, serviços Android, subsistemas Linux e autoridade sobre recursos. Não iniciar bateria ou implementação.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 42d77137. [1.244 análises](reconstrucao/README.md), incluindo [AET-169](reconstrucao/cruzamento.md), Studio, Darwin e Package. Prioridade na revisão de propriedade do staging do instalador. Não provocar remoção. Verificar as relações ausentes em outros consumidores e preservar tanto as 18 alterações locais quanto os arquivos b55 intactos. Avançar no saldo de Core/shared, Linux, display e evidências de compatibilidade. Índice lento sob concorrência, trabalhar por caminho e limitar memória. Sem testes novos ou autorização de reconstrução.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre e1c024e5. [1.094 análises](reconstrucao/README.md). [Correlacionados](reconstrucao/tempos.md) instrumentos, sessões e versões de Tethering. Examinar coletores offline, tabelas e resultados diferenciais, completar Studio, host e pacotes Android. Investigar interseção parcial de permissões URI, fila de apresentação, diagnóstico em falha e escrita pelo completador. Conferir primeiro as 18 edições preservadas. Sem bateria nova ou alteração funcional.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) em investigação sobre 1ccb58cc. [984 análises](reconstrucao/README.md), incluindo 647 séries JSONL processadas integralmente. [Dez perguntas do QGK](reconstrucao/governo.md) respondidas no escopo já lido. Continuar em correlação e cobertura de timed, rotas da CLI e Settings, autoridade de Activity e Zephyr. Cruzar custos com versão, operação, perfil e geração antes de escolher otimizações. Não substituir a análise dos produtores por leitura dos seus resultados.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre c5d52599. [277 arquivos analisados](reconstrucao/README.md). m03 e o adaptador de sessão foram lidos integralmente. Examinar cobertura e integridade das medições JSONL, autoridades reais do QGK, execução nativa e identidade. A [ordem de travas](reconstrucao/concorrencia.md) e a [vinculação da autorização à atualização](reconstrucao/confianca.md) exigem provas futuras. Nenhuma bateria ativa ou mudança funcional autorizada por este registro.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 6ba92a7b. [179 arquivos analisados](reconstrucao/README.md). Prosseguir em armazenamento, encerramento, autorizações, catálogos e seleção de perfis em m03. Distinguir o aceite de Q da persistência observada depois de S ou T. Reconstituir garantia de entrega de Dead em fila cheia e último fechamento após duplicação recusada. M07.5 funcional e reconstrução aguardam os marcos de aprovação registrados na tarefa.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md), fase 1 sobre 00cfe39e. [104 análises únicas](reconstrucao/README.md). Completar investigação de Binder, workers, encerramento de sockets e da dependência de produção em tests/differential/m03.rs. O [contrato ELF](reconstrucao/elf.md) inclui as inspeções das duas bibliotecas próprias, sem execução. Aguardar aprovação do plano integral para a reconstrução.

28/12/2026 · [AET-241](../../tasks/241-reconstrucao-core.md) tem prioridade sobre as instruções de retomada abaixo. M07.5 funcional suspenso em marco/m07.5. Base 977a6640 com 18 alterações locais preservadas. [Retomar a investigação pelo inventário e pelas lacunas](reconstrucao/README.md). Não iniciar reconstrução antes do diagnóstico e planejamento integrais aprovados pelo mantenedor.

27/12/2026 · M07.5 / [AET-200](../../tasks/200-servicos-entre-apps.md) e [AET-201](../../tasks/201-contas-locais.md) · **`0.23.51+209`. Telas e contas entre apps iguais ao Android 15**, com a tela desbloqueada: 31 de 31, 91 de 91 e 105 de 105. [Evidência](../../tasks/evidencias/200/README.md).

- **Ensaios com janela.** Usar um build `--features counter-audit`, que abre a janela de lado e sem foco. O build comum abre no centro e toma o foco.
- **Cuidado com os apps instalados.** `target/release/aether` só abre app se o `aether-window` da pasta `out` que ele cita for idêntico ao embutido. Conferir depois de cada build.
- **Próximo.** [Janela em Rust](../../tasks/211-zephyr-apresentador-rust.md): estado e ações. Depois, login pelo microG, que espera o APK.

27/12/2026 · M07.5 / [AET-200](../../tasks/200-servicos-entre-apps.md#parte-7-tela-de-outro-app-plano-de-27122026) · **`0.23.44+202`. Um app abre a tela de outro.** 18 de 31 respostas iguais ao Android com a tela do Mac bloqueada. [Evidência](../../tasks/evidencias/200/README.md).

- **Próximo, com a tela desbloqueada.** Repetir `python3 tests/differential/screens.py APKS --aether BINÁRIO --home LABORATÓRIO --out PASTA`. Conferir a tela de conta, a janela fechada sem resposta e o dono que cai.
- **Consentimento do token pronto em `0.23.45+203`.** 105 de 105 respostas de contas iguais. A pergunta na janela só foi vista em teste. [Evidência](../../tasks/evidencias/201/README.md#consentimento-do-token-02345203).
- **Escolha de conta escrita em `0.23.46+204`.** Falta ver a folha com a tela desbloqueada: `python3 tests/differential/account_choice.py APKS --aether BINÁRIO --home LAB --out PASTA`. [Evidência](../../tasks/evidencias/201/README.md#escolha-de-conta-02346204).
- **"Adicionar conta" escrito em `0.23.47+205`.** A tela de login de outro app abre e devolve a conta. Faltam 10 de 91 respostas, com a tela desbloqueada: o mesmo comando acima. [Evidência](../../tasks/evidencias/201/README.md#adicionar-conta-02347205).
- **Contas no Aether Settings prontas em `0.23.48+206`.** Mostra quem tem acesso e retira. Prova: `python3 interfaces/settings/tests/accounts.py BINÁRIO PASTA`, sem janela visível.

27/12/2026 · M07.5 / [AET-204](../../tasks/204-rede-dos-apps.md) · **`0.23.43+201`. Soquetes não se perdem mais ao passar de um processo para outro.** [Evidência](../../tasks/evidencias/204/README.md#soquetes-em-trânsito-02343201).

- **Próximo.** [Tela de outro app](../../tasks/200-servicos-entre-apps.md#parte-7-tela-de-outro-app-plano-de-27122026). Primeiro as quatro perguntas do plano.
- **Com a tela desbloqueada.** Abrir Uptodown, Gallery, Notes, VLC e McSweepy na `201`.

26/12/2026 · M07.5 / [AET-204](../../tasks/204-rede-dos-apps.md) · **`0.23.42+200`. Rede dos apps igual ao Android em 116 de 117 respostas.** [Evidências](../../tasks/evidencias/204/README.md).

- **Repetir a prova.** Como a de contas, com `network-probe` e `network.py`.
- **Em aberto.** Derrubar a rede com um app aberto. Servidor local e UDP num app de terceiros.
- **Testes intermitentes resolvidos em `0.23.49+207`.** 60 voltas sem falha. Duas causas eram defeitos do runtime no `fork`. [Evidência](../../tasks/evidencias/200/README.md).

26/12/2026 · M07.5 / [AET-201](../../tasks/201-contas-locais.md) · **`0.23.41+199`. Contas iguais ao Android em 104 de 105 respostas.** [Evidências](../../tasks/evidencias/201/README.md).

- **Repetir a prova.** `sh tests/fixtures/accounts-probe/build.sh PASTA`, depois `python3 tests/differential/accounts.py PASTA --aether BINÁRIO --home LABORATÓRIO --out SAÍDA` e `--compare tests/differential/accounts.expected SAÍDA/aether.txt`.
- **Próximo.** Abrir a tela do autenticador de outro app, necessária para o login do microG.

26/12/2026 · Zephyr / [AET-213](../../tasks/213-zephyr-compositor.md) · **`0.23.39+197`. Mistura no processo da janela, desligada por padrão.** [Medidas](../../tasks/evidencias/213/README.md#mistura-no-processo-da-janela-02339197).

- **Decisão do mantenedor.** Zephyr e M07.5 andam juntos. O que já funciona vira o Zephyr 0.1 ([AET-225](../../tasks/225-zephyr-0-1.md)).
- **Próximo.** Matriz de apps em Legacy e Zephyr, encerramento de contas ([AET-201](../../tasks/201-contas-locais.md)) e até onde a Play Store abre ([AET-187](../../tasks/187-ecossistema-google.md)). A Play Store original exige mudar o ADR 104, com aprovação.
- **Em aberto.** Por que a tela ficou em 20 a 30 quadros por segundo nas medições desta noite, nos três caminhos.
- **Armadilha.** `target/release/aether` é o comando dos apps instalados e do Settings. Depois de uma build de laboratório, repor a build com `keystore`.
- **Achado.** A janela usa computação. Um desenho comum no mesmo processo reservaria mais 46 MB, por isso a mistura é um kernel.

26/12/2026 · Zephyr / [AET-213](../../tasks/213-zephyr-compositor.md) e [AET-214](../../tasks/214-zephyr-frame-scheduler.md) · **`0.23.38+196`. Mistura na GPU sob demanda, ainda desligada, e janela que aprende o repouso.** [Mistura](../../tasks/evidencias/213/README.md#custo-da-mistura-na-gpu) · [Toque](../../tasks/evidencias/214/README.md#do-fim-do-desenho-à-tela-02338196).

- **Achado.** Cerca de 47 MB são reserva do driver por processo. Misturar no Core cria um processo a mais com GPU.
- **Decidido por medida.** A mistura segue desligada: 11,5 pontos a menos de processador por 52 MB a mais.
- **Próximo passo.** Misturar e apresentar no processo da janela ([AET-211](../../tasks/211-zephyr-apresentador-rust.md)), e medir com 1, 2, 4 e 8 apps reais. Processo gráfico único fica como estudo, com ADR própria ([AET-221](../../tasks/221-zephyr-nucleo-metal.md#topologia-dos-processos-gráficos)).
- **Em aberto.** Toque após 2 s de repouso, ainda perto de 90 ms.
- **Armadilha.** Os roteiros do Flutter precisam esperar uns 41 s pelo fim das cenas antes de medir a tela parada.
- **Armadilha.** `pgrep -f` dentro de um script pode achar o próprio comando. Isso pausou uma série como se houvesse jogo aberto. Usar `[s]teamapps`.

26/12/2026 · Zephyr / [AET-213](../../tasks/213-zephyr-compositor.md) · **`0.23.37+195`. Camadas misturadas na GPU, com a feature `zephyr-core`, desligada por padrão.** [Evidências](../../tasks/evidencias/213/README.md#camadas-misturadas-na-gpu-02337195-feature-zephyr-core).

- **Troca medida.** Processador do Core de 14,4% para 5,5%. Memória de 14 para 63 MB. Mesmos quadros por segundo.
- **Corrigido junto, na build padrão.** Queda ao fechar um app OpenGL no meio da animação. O driver agora segura o buffer durante a troca.
- **Decidido por medida.** Os quadros adiantados ficam: não pioram o toque durante a animação do Flutter.
- **Próximo passo.** Achar a origem dos 42 MB de memória gráfica com um teste isolado e preparar o núcleo antes do primeiro diálogo. Depois, diálogo de um app real e os 35 ms entre o desenho do Flutter e a tela.
- **Armadilha.** Trocar `libGLES.so` exige a linha nova em `art-images.tsv` e o hash em `m03.rs`. Binários antigos recusam o driver novo.
- **Armadilha.** Um passo `wait` do roteiro da janela aceita até 9 s. Acima disso a sessão termina com `malformed`.

26/12/2026 · Zephyr / [AET-221](../../tasks/221-zephyr-nucleo-metal.md) · **Núcleo Metal 4 em Rust desenhando fora da tela, sem app ligado.** [Evidências](../../tasks/evidencias/221/README.md).

- **Decidido por medida.** `objc2-metal`, Metal 4, textura ligada a cada desenho e espera por evento.
- **Próximo passo.** Alvo macOS 26 na build, que muda a janela e precisa ser conferido nela. Faltam memória em repouso e erro da GPU no meio de um quadro. Depois, o compositor da [AET-213](../../tasks/213-zephyr-compositor.md) usa o núcleo para misturar camadas sem ler pixels na CPU.
- **Bloqueio.** Shaders compilados na build dependem do compilador `metal`, que as Command Line Tools não trazem.

26/12/2026 · Zephyr / [AET-213](../../tasks/213-zephyr-compositor.md) · **`0.23.36+194`. A camada do Flutter sai da GPU sem cópia, e vários quadros seguem a caminho quando a tela está lenta.** [Evidências](../../tasks/evidencias/213/README.md).

- **Troca medida.** Intervalo mediano de 25,4 para 16,7 ms. Chegada até a tela, p95, de 47,7 para 58,1 ms.
- **Armadilha.** Medir da chegada até a tela. O tempo só do envio esconde a espera na fila.
- **Na árvore e no commit.** A taxa de quadros em fonte única entrou junto. As rodadas acima já a usaram.
- **Armadilha.** `cargo fmt` reformata 77 arquivos que não estão no padrão. Usar `rustfmt` só nos arquivos alterados.

26/12/2026 · Zephyr / [AET-220](../../tasks/220-graphics-lab.md) · **Método novo, por determinação do mantenedor: entender e medir antes de otimizar.** Sem mudança no runtime.

- **Entregue.** [Estudo do caminho de um quadro](caminho-grafico.md), [método](../engineering/metodo-grafico.md) e a primeira versão do Graphics Lab, conferida só no Android de referência.
- **Achado principal.** O HWUI redesenha a janela inteira porque o driver não informa a idade do buffer. É a primeira hipótese da [ordem de prova](caminho-grafico.md#7-arquitetura-proposta-em-ordem-de-prova).
- **Próximo passo.** Rodar o laboratório no Aether nos dois motores, por `request.txt`, e a bancada sem janela. Os dois ocupam a GPU, e o primeiro abre janela. Esperar o Mac livre. A idade do buffer entra na [AET-213](../../tasks/213-zephyr-compositor.md), etapa 2.
- **Direção aprovada em 26/12/2026.** O Zephyr é um motor próprio em Rust. [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) e [plano](../architecture/zephyr-motor-proprio.md#7-plano-reestruturado) atualizados. Etapa atual: 0, medir. Em seguida, [AET-221](../../tasks/221-zephyr-nucleo-metal.md). Não otimizar por dentro de HWUI, Skia ou ANGLE.
- **Frente do Flutter ([AET-223](../../tasks/223-zephyr-flutter.md)).** Uma engine substituta da mesma versão funciona com o app sem recompilar. Falta medir se há ganho, no Aether e com o Impeller avulso. As demais tecnologias estão na [AET-224](../../tasks/224-zephyr-integracao-por-tecnologia.md). macOS mínimo: 26.

26/12/2026 · Zephyr `Z06` / [AET-214](../../tasks/214-zephyr-frame-scheduler.md) · **`0.23.35+193` sobre `55bfcf73`, na `marco/m07.5`.** Lotes 1 e 2 entregues sem aceite ([evidências](../../tasks/evidencias/214/README.md)).

- **Achado.** A tela alterna sozinha entre responder em um pulso e em dois ou três. A grade do VSync não é a causa (varredura refutada). Quadros adiantados dobram o ritmo no estado lento, mas o prolongam. Registrar envio→recibo em toda medição de ritmo.
- **Próximo passo.** Rodar a [bancada sem janela](../../tasks/219-zephyr-benchmarks.md#bancada-sem-janela-26122026) com o Mac livre e escolher a próxima otimização pelos números. A taxa racional em fonte única está escrita e testada na árvore, e falta conferir na tela antes do commit. Depois, a `Z03`. Um quadro adiantado em vez de dois foi medido e descartado.
- **Armadilhas.** Com a tela bloqueada ou apagada a rodada não vale, mesmo com saída 0. Conferir `pmset -g log`. Com `HOME` de laboratório é preciso definir `ANDROID_HOME`, senão a ANGLE não é achada e o app aborta no HWUI.
- **Não verificado.** Suíte completa e M00, que dependem de aprovação. Imagens não comparadas na `193`. Taxas acima de 60 Hz exigem outro monitor.

25/12/2026 · Zephyr `Z04` / [AET-212](../../tasks/212-zephyr-memoria-zero-copy.md) · **`0.23.33+191` sobre `83265a66`, na `marco/m07.5`.** O caminho IOSurface está em uso com Zephyr, conferido por `frames shared=N memory=0 refused=0` em `preview.stdout`. Legacy segue como padrão e o perfil pessoal não mudou.

- **Fase.** Z04 em validação. [Evidências](../../tasks/evidencias/212/README.md) com contrato, imagem e medição ABBA.
- **Próximo passo.** [AET-214](../../tasks/214-zephyr-frame-scheduler.md): as animações ficam em 30 quadros por segundo nos dois motores ([medição](../../tasks/evidencias/212/README.md#ritmo-das-animações-02333191)). Da Z04 restam a fence assíncrona, sem suporte nesta ANGLE, a Uptodown depois do pedido de acesso, aberturas frias e a `TextureView` do GIF Gallery.
- **Disco.** Cada sessão com `-l` roda a retenção de dez sessões ao terminar. Os logs de texto das sessões citadas que saíram em 25/12 estão em `target/session-logs/citadas-20261225.tar.gz`, só neste Mac.
- **Depois.** Counter, Uptodown e Gallery no Zephyr. Material Files, VLC, Clock e Flutter já [conferem com o Legacy](../../tasks/evidencias/212/README.md#mais-apps-02332190) na tela inicial. Então a Z06 ([AET-214](../../tasks/214-zephyr-frame-scheduler.md)).
- **Pendente.** Fence assíncrona, que depende da ANGLE. Aberturas frias. Pressão aplicada durante a sessão, e não só na abertura. M00 e regressão de encerramento, que dependem de aprovação.
- **Achados fora da Z04.** Janela que não cresce depois de encolher ([AET-197](../../tasks/197-janela-que-cresce.md)). `cargo test --lib` oscila em paralelo e passa com `--test-threads=1`.
- **Reproduzir.** `sh tests/differential/host/angle_display.sh shared` para o contrato. Para dirigir um app sem foco, build com `counter-audit`, `AETHER_APP_SCRIPT` e `AETHER_SCRIPT_ASIDE=1`, com `HOME` em `target/launchers.noindex/z04-187-lab`.
- **Não commitado, de outra autoria.** `MARCOS.md`, `.agents/`, `.gitnexusignore`, `tools/context/antigravity_agent.py` e `website/`.

25/12/2026 · Zephyr `Z02` (fechamento QGK/buffers) / [AET-210](../../tasks/210-zephyr-qgk-ciclo-vida.md) · **Entrega `0.23.28+186` concluída sobre `de45afa1` (pressão `Normal`, disco `6,0 GiB` livres).** Fonte única `RetentionPolicy` (`2500/1500/250 ms`, `shrink_streak=8`, `64 KiB`) enviada uma vez no spawn via `--zephyr=N,W,C,STREAK,THRESH` (controles negativos `rc=7`), `shrink_streak` corrigido para ignorar respostas pequenas intercaladas (`OP_glGetError`), integridade integral no reuso (`out_zeroed`/`out_reserve_full` + `memset` em falha de `image_read`), `AETHER_TRACE_DAMAGE=1` e marcas `surfaceflinger: startup_first_frame` (`sf_own_us=0,92 ms` Notes / `1,35 ms` Math; `Notes` emite `46× [0,0,600,1334]` por falta de `EGL_KHR_partial_update`/`EGL_KHR_swap_buffers_with_damage` em `display.c`). Suítes: `1292/0/20`, `6/0/3` `natural::`, `check --no-default-features` (`run-20261225-182238.Lf2HOpjV`). Evidências: `run-20261225-182500.1725aFGr` (isolamento 5-way + `malloc`/`mmap` + `Editor.Blink` `500 ms` + byte-a-byte), `run-20261225-182629.PmQw2a9n` (`Legacy` 12 s), `run-20261225-183038.dmln2b6o` (`Zephyr` lab `HOME`: Notes `reuses=42`/`idle_releases=0`, Math `reuses=7`/`idle_releases=1`), `run-20261225-183130.2rEZRNM5` (simultâneo: Notes `79,97 MiB`, Math **`31,64 MiB`, `ml=0`, `-41,5%` vs Z00 `54,1 MiB`**; `HOME` pessoal intacto em `legacy`). Todas as instruções complementares do Zephyr foram consolidadas em `AET-209..AET-219`, incluindo damage tracking ponta a ponta (`Z05`). **Próximo passo:** **`Z04` (`AET-212`)** — `IOSurface` zero-copy (`EGL_ANGLE_iosurface_client_buffer`) e fences assíncronas reais, depois `Z06 → Z03 → Z05 → Z07 → Z08 → Z09`, e retomada do M07.5. Nota: `MARCOS.md` tem alterações locais externas — mantido intacto.

25/12/2026 · Zephyr `Z02` / [AET-210](../../tasks/210-zephyr-qgk-ciclo-vida.md) · **Entrega `0.23.27+185` concluída sobre `8b020ee4`.** Seletor `GraphicsEngine::{Legacy, Zephyr}` em Core (`display.rs`/`graphics.rs`), CLI (`aether display graphics`), Natural CLI (`show/set graphics engine`) e **Aether Settings → Display** redesenhado no estilo macOS System Settings (`NSSegmentedControl` + prévia de monitor + `Legacy | Zephyr`). Revisão QGK em `angle_display.c --zephyr` trocou liberação imediata por **reuso ativo + liberação adaptativa via `poll()` (`2000/500/100 ms` por pressão `kern.memorystatus_vm_pressure_level`) + shrink (`8×` `cap > 2×need`) + `mmap`/`munmap` (`> 64 KiB`)** (`run-20261225-181345.7c7g1gzQ`): `eager` refutado (`120` allocs, `75.267 minflt`, `+60%` kernel CPU, `70,4 FPS`); **`adaptativo`** **`7/113` (`94,2%` reuso), `6.328 minflt (-91,6%)`, `658/146 ms` CPU, `75,1 FPS (p99 16,76 ms)`, `VIDEO30 68,6 FPS`, `idle 30,45 MiB (ml=0, -22,39 MiB / -42,4% vs Legacy 52,84 MiB)`**. `notes-angle.sample` provou `Notes` executando `GL_ReadPixels → waitUntilCompleted → getBytes → convertTiles2D<true>` em repouso (vs `math` `1609/1609` em `main`). `Gallery`/`F-Droid` `0/5` diagnosticados (`run-20261225-181512.f6hDlMHd`: prompt de permissão em `Gallery` após `235,8 ms`, `127` quadros em `F-Droid`, zero fatais). Suítes: `1292/0/20`, `6/6`, `55/0/3`, `15/0`. Próximo passo: **`Z04` (`AET-212`)** — `IOSurface` zero-copy (`EGL_ANGLE_iosurface_client_buffer`) e fences reais. Nota: `MARCOS.md` tem alterações locais externas — mantido intacto.

25/12/2026 · Zephyr `Z02` (parte 1) / [AET-210](../../tasks/210-zephyr-qgk-ciclo-vida.md) · **Entrega `0.23.26+184` concluída sobre `97493cfb` (`1291/0/20`, `55/0/3`, `check --no-default-features`, `run-20261225-175900.dBo63Gvx`).** Adicionados `MemoryPressure`, `GraphicsComponent`, `PressureAction`, `ComponentTable`, `InitGate`, `effective_budget` e mapeamento real de `PressureLevel` em `core/app/graphics.rs` + `activity/angle.rs` (sob `Critical`, omite `argv[2]`/`graphics-programs` com Seatbelt mais estrito). **Ordem revisada (`ADR 113`):** `Z02 → Z04 → Z06 → Z03 → Z05 → Z07 → Z08 → Z09`. **Causa do `Notes` `+84,4 MiB` confirmada em `footprint`/`vmmap`:** `45,8 MiB` unmapped graphics em `angle_display` + `35,7 MiB` em `aether-window` + `4 IOSurfaces = 31,4 MiB`. **Próximo passo (`0.23.27+185`):** (1) liberação física real do buffer `out_reserve` (`~9,89 MiB`) em `angle_display.c` sob modo `zephyr`; (2) seletor `Legacy` / `Zephyr` em `core/app/display.rs`, CLI (`aether display graphics`), Natural CLI e **Aether Settings → Display** redesenhado no estilo macOS System Settings; (3) investigar `Gallery`/`F-Droid` `0/5` em `HOME` lab e baseline em pressão `Normal`.

25/12/2026 · Zephyr `Z01` / [AET-209](../../tasks/209-zephyr-fundacao-core.md) · **Entrega `0.23.25+183` concluída sobre `3a25e676` (disco `6,6 GiB` livres; host com carga externa `loadavg 15,33–15,69`).** Criados `src/core/contracts/graphics.rs`, `src/subsystems/zephyr/{mod,lifecycle,runtime}.rs` e `src/core/app/graphics.rs`, ligados em `activity/angle.rs` e `activity/presenter.rs` (`Copy`, despacho estático, zero locks/heap, `zephyr` desacoplado de `android`). Suíte: `run-20261225-174754.tMNXyOw3` (**1288/0/20** `--lib --features keystore`, **55/0/3** dashboard, `check --no-default-features`, `aether`/`aether-dashboard` `0.23.25 (build 183)`). `Z11` (`run-20261225-175214.XuY5yW0n`): repouso sem regressão vs `Z00` (`counter 197,4`, `math 201,2`, `uptodown 299,7 MiB`); `T0→T8` das amostras tranquilas igual à `Z00` (`counter 2092,0 ms`, `math 2405,9 ms`), medianas posteriores não comparáveis por carga externa (`loadavg 15,7`). Nota: `MARCOS.md` tem alterações locais externas — mantido intacto. Próximo passo headless (sem roubar foco do usuário): **`Z02` (`AET-210`)** — ciclo de vida QGK real dos componentes gráficos e orçamento/pressão de memória (também zera warnings de itens ainda não conectados).

25/12/2026 · Zephyr `Z00` / [AET-208](../../tasks/208-zephyr-auditoria-baseline.md) · **`Z00` concluída sobre `d677fc68` (`0.23.24+182`; só docs e coletor, sem mudança no runtime nem bump de versão).** Criados [ADR 113](../decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental), [docs/architecture/zephyr.md](../architecture/zephyr.md), tarefas [AET-208](../../tasks/208-zephyr-auditoria-baseline.md)..[AET-219](../../tasks/219-zephyr-benchmarks.md) e [tools/profile/zephyr_z00.py](../../tools/profile/zephyr_z00.py) (`target/profile/zephyr-z00-map.html` + `z00-bundle.json`). Coleta `run-20261225-172308.WuvMZsq0` (`rc=0`, `AC 100%`, `lp=0`, `Warning`): **`angle_display` + `aether-window`** somam `45,3%` (`counter`), `46,2%` (`math`, `2512,5 ms` vs `2134,6–2159,7 ms` pré-ANGLE `b100/101`), **`60,1%` (`notes`, `angle=96,5 MiB`, `window=74,8 MiB` com `35,65 MiB` unmapped graphics + `4 IOSurfaces`)**, `41,6%` (`files`, `4/5`, 1 `invalid data`), `33,9%` (`vlc`, `5500,5 ms`), `40,5%` (`uptodown`, `4015,1 ms`, `CLI=10,4 MiB`), **`62,6%` (`flutter` Mcsweepy, `11010,1 ms` frio → `3450,8 ms` quente com `0→59` shaders, `angle=172,7 / pico 264,8 MiB`)**, `22,8%` (`microg`, `18,8 s` frio / `30,1 s` quente, `9` procs). Falhas honestas: `gallery` `0/5` e `fdroid` `0/5` em `HOME` lab limpo. GLES selftest `94,98 ms` (`rc=0`, `Apple M3, EGL 1.5`); Vulkan `UNAVAILABLE`. **`alloc-profile` pendente do VLC (`0.23.24+182`) concluído** (`target/profile/aet206-02324-vlc/bundle.json`): **`36,64 MiB`** (`273.128` allocs, `-97,1%` vs `156`), `peak_live = 2,59 MiB`, `0,00 MiB >= 1 MiB`. Nota: `MARCOS.md` tem alterações locais externas — mantido intacto. Próximo passo: **`Z01` (`AET-209`)** — fundação mínima `src/core/contracts/graphics`, `src/core/app/graphics`, `src/subsystems/zephyr` (despacho estático, sem regressão), mantendo frentes `M07.5` (`code=23 fd=146` ES File Explorer, `AET-205` UI, `AET-204` VLC, `AET-199`, `M00`).

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.24+182` concluída (sobre `89c3e151`; disco `7,4 GiB` livres; tela bloqueada `CGSSessionScreenIsLocked=true`).** Diagnóstico `AETHER_ALLOC_BT_MIN=384` (`run-20261225-165639.PcI3gJuz`) revelou `27,48 MiB` (`63.200` `BTreeMap`s) em tags descartadas de `binary_xml::read_records` (`src/subsystems/android/binary_xml.rs`). Trocado por `EntryAttrs::{Kept, Skip}` com pilha reutilizável `seen_attrs` (e overflow `BTreeSet` acima de 32 atributos) + teste `skipped_elements_still_reject_duplicate_attributes`. GitNexus `detect_changes`: `low` (`0` processos). Suíte: `run-20261225-165801.91aSjuIz` (**1284/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether`/`aether-dashboard`/`profile-build` `0.23.24 (build 182)`). `alloc-profile` **Uptodown** (`target/profile/aet206-02324/bundle.json`; etapa VLC cancelada porque a tela bloqueou no meio) vs `0.23.23+181`: **`257B..1K` `39,11 → 10,40 MiB` (-73,4%; `84.294 → 18.357` allocs)**, **`total_alloc` `96,25 → 67,35 MiB` (-30,0%; -91,8% vs `0.22.17+156` `817,5 MiB`!)**, `peak_live = 3,95 MiB`, `survivors = 0 B`, `startup = 3809,8 ms`, `shutdown = 111,1 ms`. Nota: `MARCOS.md` tem alterações locais externas — mantido intacto. Ao desbloquear a tela: (1) coletar `alloc-profile` do VLC + `T0→T8` ocioso (`0.23.24+182`); (2) capturar `kind=...` de `code=23 fd=146` no ES File Explorer (`aether-audit-176`); (3) validar instalação/atualização real em `F-Droid 2.0.3` / `Uptodown` (`AET-205`); (4) `AET-204` (`VLC` `setServiceForeground`; IPv6 ausente neste Mac) e `AET-199` tela cheia. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.23+181` concluída (sobre `a79c937b`; disco `7,4 GiB` livres).** `Permissions::{registry, trees}` passaram a `Arc<BTreeMap<...>>` (`Arc::make_mut` + retorno antecipado quando vazio em `permissions/mod.rs`), e `snapshot::read_area` (`snapshot.rs:10`) passou a pré-alocar `vec![0u8; SIZE as usize]` com `read_exact` e verificação antes/depois. GitNexus `detect_changes`: `low` (`0` processos). Suíte: `run-20261225-165113.iy9Opwnp` (**1283/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether`/`aether-dashboard`/`profile-build` `0.23.23 (build 181)`). `alloc-profile` (`run-20261225-165422.lLb3sSmC`, `target/profile/aet206-02323/bundle.json`) vs `0.23.22+180`: **Uptodown** abaixo de `100 MiB` (**`101,97 → 96,25 MiB`**, `-5,6%`, **`-88,2%` vs `156`!**; `650.806 → 615.156` allocs; `peak_live = 3,95 MiB`; `startup=4201 ms`); **VLC 3.7.2** (**`42,24 → 39,15 MiB`**, `-7,3%`, **`-96,9%` vs `156`!**; `peak_live = 2,59 MiB`; `idle_mib = 292,5 MiB`; `startup=5335 ms`). Nota: `MARCOS.md` tem alterações locais externas — mantido intacto. Próximos passos: quando o Mac estiver livre, capturar `kind=...` de `code=23 fd=146` no ES File Explorer (`aether-audit-176`), validar instalação/atualização real em `F-Droid 2.0.3` / `Uptodown` (`AET-205`), `AET-204` (`VLC` `setServiceForeground` vídeo rede; IPv6 ausente neste Mac), menus em tela cheia (`AET-199`) e `T0→T8` ocioso; opcionalmente investigar `257B..1K` (`39,11 MiB` em `Uptodown`) e `multi-split` `.aet` (`AET-205`). M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.22+180` concluída (sobre `a6e311a3`; disco `7,4 GiB` livres).** Eliminados os dois últimos picos `>= 1 MiB` em todos os apps: `system_profile::settings_provider` via `ReadOnlyMap` (`2,98 MiB` zerados) e `binder_grants::directory_boot` via `file_contains` streaming em buffer fixo `[0u8; 16384]` (`2,84 MiB` zerados; teste `file_contains_detects_key_across_chunk_boundary`). GitNexus `detect_changes`: `low` (`0` processos). Suíte: `run-20261225-164350.2noN2Qr5` (**1283/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether`/`aether-dashboard`/`profile-build` `0.23.22 (build 180)`). `alloc-profile` (`run-20261225-164729.76vwNJtN`, `target/profile/aet206-02322/bundle.json`): **`1M..4M` e `4M..16M` agora em `0,00 MiB (0x)` em VLC e Uptodown**, `survivors = 0 B`: **VLC** `peak_live` **`4,34 → 2,59 MiB` (-40,3%; -97,1% vs `157`!)**, `idle_mib` `338,9 → 294,6 MiB` (nota: `total_alloc` `37,07 → 42,24 MiB`, `+108K` allocs pequenas — inspecionar se veio de `Permissions::clone`!); **Uptodown** `total_alloc` **`104,31 → 101,97 MiB` (-87,5% vs `156`!)**, `peak_live` **`4,37 → 3,95 MiB` (-77,4% vs `175`!)**. Próximo passo headless: checar origem das `+108K` allocs pequenas em `aet206-02322` (VLC) e `read_versioned_object` (`7,32 MiB`) em Uptodown; avançar `AET-204` (`UDP`/`IPv6`/DNS) e, quando o Mac estiver livre, capturar `kind=...` de `code=23 fd=146` no ES File Explorer, validação visual `AET-205` (`F-Droid 2.0.3`/`Uptodown`), `AET-199` e `T0→T8` ocioso. M00 pendente.

25/12/2026 · M07.5 / [AET-205](../../tasks/205-instalacao-por-terceiros.md) · **Entrega `0.23.21+179` concluída (sobre `95e2b418`; disco `7,4 GiB` livres).** Implementado `IPackageInstallerSession.write(fd)` sem ampliar `parcel.shared` genericamente: `Service::answer_with_file` (`host_service.rs`, só `parcel.shared`), `allows_shared_request` (`domain.rs`, restrito a `is_session_write(node, code)` síncrono para `HostedActivity(_)`, com controles negativos) e cópia em streaming de `64 KiB` em `package_installer.rs` (limites `MAX_SPLIT_BYTES`/`MAX_SPLITS`, rejeição de diretório e sessão selada/commitada). Novo teste `session_write_fd_copies_regular_file_and_enforces_limits_and_seal`. GitNexus `detect_changes`: `low` (`0` processos). Suíte: `run-20261225-164025.aMNNXLR6` (**1282/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.21 (build 179)`). Nota: `MARCOS.md` possui alterações locais externas — mantido intacto. Próximos passos headless: investigar `read_versioned_object` (`7,32 MiB`, `84×` em `package_cache::state_of_another`) e `settings_provider` (`2,98 MiB`), `AET-204` (`UDP`/`IPv6`/DNS/VLC), `multi-split` `.aet` (`AET-205`), e, quando o Mac estiver livre, capturar `kind=...` de `code=23 fd=146` no ES File Explorer, validação visual de instalação em `F-Droid 2.0.3`/`Uptodown`, `AET-199` e `T0→T8` ocioso. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.20+178` concluída (sobre `9c91b695`; disco `7,4 GiB` livres).** Caches `OnceLock` estritamente imutáveis: `Collector` (`system_config.rs`) e `AppState`/`Permissions` (`permissions/mod.rs`) com `Clone`; `RULES_NORMAL`/`RULES_LOW_RAM` em `system_profile::platform_rules` e `(provided, rules)` em `resolve_optional_libraries_cached`; `BASE` + `SPLITS` em `neighbors::permissions`. Estado mutável (`state_of_another`/`Decisions`) mantido sem cache. Suíte: `run-20261225-163141.vV5UoyWb` (**1281/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether`/`aether-dashboard`/`profile-build` `0.23.20 (build 178)`). `alloc-profile` **Uptodown** (`run-20261225-163732.BxroUIHe`, `target/profile/aet206-02320/bundle.json`) vs `0.23.19+177` (mesma carga `84×` `read_versioned_object`): **`145,30 → 104,31 MiB` (-40,99 MiB, -28,2%; -87,2% vs `0.22.17+156`!)**, **`1.070.021 → 621.360` allocs (-41,9%)**, `peak_live = 4,37 MiB`, `survivors = 0 B`, `peak_mib = 441,2 MiB`, `idle_mib = 295,9 MiB` (`verified_xml`, `permission_decl::definitions` e `check_library_config` zerados; `T0→T8` segue pendente de host ocioso). Próximo passo (`0.23.21+179`, [AET-205](../../tasks/205-instalacao-por-terceiros.md)): implementar `IPackageInstallerSession.write(fd)` via `Service::answer_with_file` + permissão restrita de `parcel.shared` em `domain.rs` + testes unitários positivos e negativos; depois `AET-204` (`UDP`/`IPv6`/DNS/VLC) e validações visuais (`code=23 fd=146`, F-Droid/Uptodown, `AET-199`, `T0→T8` ocioso). M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.19+177` concluída (sobre `066a38f6`; disco `7,4 GiB` livres após podar 4 `activity-*` antigos sem referência e `target/debug/incremental`).** `ZipArchive::peek_location` + `peek_stored_span` (`src/shared/codecs/zip/directory.rs`) eliminam a segunda cópia (`.into_owned()`) em entradas `STORED`, e `inspection::with_peeked_entry` (`ReadOnlyMap` com checagem de CRC-32 e tamanho estável) mapeia `resources.arsc` sem heap (`38/38` APKs em `target/compat` são `STORED`). Teste `peek_stored_span_and_peek_match_for_stored_entry`. GitNexus `detect_changes`: `low` (`2` símbolos, `0` processos). Suíte: `run-20261225-162349.AgIY86pz` (**1281/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.19 (build 177)`). `alloc-profile` **Uptodown** (`run-20261225-162848.9kM0jKFS`, `target/profile/aet206-02319/bundle.json`) vs `0.23.17+175`: **`37,6 MiB` de `resources.arsc` eliminados** (`4M..16M` **`26,26 → 0,00 MiB`**, `1M..4M` **`14,32 → 2,98 MiB`**), **`peak_live_bytes` `17,51 → 4,37 MiB` (-75,0%)**, `peak_mib` `524,4 → 455,1 MiB`, `idle_mib` `394,3 → 307,0 MiB`, `survivors = 0 B`. Esta execução (`11,71 s`) revelou o próximo gargalo dominante de `neighbors`: `4×` mais chamadas repetidas a `package_cache::verified_store` (`84×`, `7,32 MiB`), `system_profile::verified_xml` (`104×`, `4,88 MiB`) e `permission_decl::definitions` (`40×`, `2,19 MiB`). Próximo passo: cachear leitura estática de `platform_rules` / `definitions` e `verified_store` em `neighbors`, depois `IPackageInstallerSession.write(fd)` (`AET-205`), `AET-204` e `code=23 fd=146` / `AET-199` / `T0→T8` ocioso. M00 pendente.

25/12/2026 · M07.5 · **Entrega `0.23.18+176` concluída (sobre `94a615c0`; disco `3,5 GiB` livres — atenção, `4` `activity-*` antigos sem referência somam ~1,3 GiB).** Corrigido o timeout de 12 s no fechamento do ES File Explorer (`exit=3`, `queued=3`, `presentation failed or revoked at 1932` em `activity-8b156bc6f1cc8e4b59eca1b6f8dbacfd`): `Queue::release_queued` e `released_closing` em `src/subsystems/android/display/surface_flinger/presentation.rs` devolvem quadros pendentes (`release` + `stats`) sem marcar `withdrawn` (`draws_while(false)` intacto, monotonicidade mantida) e impedem novos quadros base após `queue.closing`. Adicionados `a_closing_queue_releases_pending_frames_and_becomes_ready_to_finish` (`presentation.rs`), `has_provider_references_ignores_service_and_metadata_refs` (`package/manifest.rs`) e rótulo estático `Descriptors::shareable_refusal` no log de recusa de `binder.rs:621` (sem relaxar política). Suíte: `run-20261225-161110.kIgxJOXX` (**1280/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.18 (build 176)`). Ao vivo **ES File Explorer** (`aether-audit-176`, `run-20261225-162025.siS9vCwF`, `activity-1197a3ecf3ee91ddee69092c3ca90b87`): embora o jogo `Desert Cleaner` estivesse em foco (`script failure=focus step=3`), o fechamento após `close sent` funcionou imediatamente (`released closing layer=4 frame=81/82/83/85/86` → `displayed=81` → **`revoked`**, `rc=0`, sem `supervision.stderr`). Próximos passos headless (sem roubar foco do jogo): avançar `AET-205` (`IPackageInstallerSession.write(fd)`, `multi-split` `.aet`, `EXTRA_RETURN_RESULT`), `AET-204` (`UDP`/`IPv6`/DNS inexistente/VLC headless), `AET-206` (`resources.arsc` em streaming) e, quando o Mac estiver livre, capturar `kind=...` de `code=23 fd=146` na aba `APP` do ES File Explorer, validação visual de instalação em `F-Droid 2.0.3`/`Uptodown`, `AET-199` e `T0→T8` ocioso. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.17+175` concluída (sobre `9d34589c`; disco `8,1 GiB` livres).** (1) `has_provider_references()` (`package/manifest.rs`), `unverified_manifest_for_providers()` e `resolve_manifest_components()` (`package/inspection.rs`): `neighbors::Shared::owner_of` só lê `resources.arsc` se um `<provider>` tiver `@` em `authorities`/`enabled`; resolução completa fica sob demanda apenas em `Shared::app`. (2) `container::stored_mapped_with_digest` (`visual/container.rs`, reusando `base_mapped_with_digest`) aplicado em `neighbors.rs` (`!has_runtime`). Suíte: `run-20261225-155500.zhTlzpdB` (**1278/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.17 (build 175)`). `alloc-profile` **Uptodown** (`run-20261225-155920.BDKjZwnY`, `target/profile/aet206-02317/bundle.json`): **`121,10 → 113,63 MiB` (-6,2%; -86,1% vs `0.22.17+156`!)**, eliminando `7,61 MiB` de `read_versioned_object` (`directory.rs:189` remanescente `3,6–7,7 MiB` são vizinhos com `<provider>` usando referências de recurso). Próximos passos: avançar `AET-205` (instalação/atualização real via **F-Droid 2.0.3** / **Uptodown**), `AET-204` (**VLC** `setServiceForeground` vídeo rede modo música), `AET-154` (fechamento `exit=3` / `code=23` do ES File Explorer), menus em tela cheia dos demais apps M07 (`AET-199`) e remedir `T0→T8` quando o Mac estiver ocioso. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.16+174` concluída (sobre `e9421f5d`; disco `8,1 GiB` livres).** `ZipArchive::peek` (`src/shared/codecs/zip/directory.rs`) passou a varrer o diretório central em janela fixa `<= 64 KiB` via `read_exact_at`, eliminando alocações multi-megabyte a cada consulta de manifesto vizinho (+ teste `peek_streams_central_directory_across_64k_window` em `zip/mod.rs`). GitNexus `detect_changes`: `low` (`3` símbolos, `0` processos). Suíte: `run-20261225-154315.JdFDxsL5` (**1278/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.16 (build 174)`). `alloc-profile` (`run-20261225-154600.gAf1S51i`, `target/profile/aet206-02316/bundle.json`) vs `0.23.15+173`: **VLC 3.7.2** alloc total **`89,20 → 37,07 MiB` (-58,4%; -97,1% vs `156`!)**, pico vivo **`17,37 → 4,34 MiB` (-75,0%)**, CLI `phys_footprint_peak` **`41,4 → 10,4 MiB` (-74,9%)**, CLI repouso **`41,3 → 6,8 MiB`**; **Uptodown** alloc total **`196,52 → 121,10 MiB` (-38,4%)**, CLI repouso **`38,3 → 10,5 MiB`** (`directory.rs:189` restante `3,6–7,7 MiB` é leitura de `resources.arsc` em `inspection.rs:163`). `T0→T8` de `155000.Vbi4Uf7V` afetado por carga externa (`load avg 3,99–5,08`, jogo Steam/Firefox); remedir em host ocioso. Próximos passos: otimizar leitura de `resources.arsc` em `inspection.rs:163` (`ReadOnlyMap` + streaming/cache de rótulo), investigar `exit=3` no encerramento + `refused descriptor code=23` do ES File Explorer, validação de instalação/atualização via UI em **F-Droid 2.0.3** e **Uptodown** (`AET-205`), **VLC** `setServiceForeground` (`AET-204`) e menus em tela cheia dos demais apps M07 (`AET-199`). M00 pendente.

25/12/2026 · M07.5 / [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) / [AET-199](../../tasks/199-menu-em-tela-cheia.md) / [AET-205](../../tasks/205-instalacao-por-terceiros.md) / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Validação visual e perfilamento concluídos em `b01e4b54` (`0.23.15+173`; só documentação, sem novo build; disco `6,9 GiB` livres).** (1) **ES File Explorer 4.4.2.2.1** (`run-20261225-144026.X9JWh9Vf`, `activity-8b156bc6f1cc8e4b59eca1b6f8dbacfd`): **`26/26` passos** (`input_ms p50=93,7 / p95=190,7 ms`), `APP` com ícone real, `Clean` achou `Download: 13.00 B`, `Home` em `600×900`, zero crash `com.hjq.toast`/`dup`/`dialog policy change`/`unknown`/`FATAL`/`SIGABRT` (residuais não fatais: `refused descriptor code=23 fd=146` e `exit=3` no encerramento). (2) **F-Droid 2.0.3 visual** (`run-20261225-144141.QIlWk1qA`, `activity-75737ce45fb1baf3c5ae6691981de3b7`): **`1304` quadros Metal**, zero `unknown`/`unanswered`/`FATAL`/`BadParcelable`, `2112/5169` em `--hold 25`. (3) **`AET-199` Fossify Notes** (`run-20261225-144408.YxoYxtUH`, `activity-e4e010a3a03ea6e2383e7edc214cf428`): menu aberto em `600×1334`, recortado em `600×400`, tela cheia nativa (`points=2048x1286`) e retorno (`300x240`) com menu aberto (`exit=0`, `fatal: []`, `refused: []`, `p50=75,8 ms`). (4) **`AET-206` `--bench` & `alloc-profile`** (`run-20261225-144457.CaZWsx2C`, `144828.xbWGu7ko`, `target/profile/aet206-02315/bundle.json`, `Normal`): vs `0.22.18+157`, `T0→T8` Notes `2075 ms` (-7,4%), Math `2086 ms` (-9,4%), Counter `2215 ms`, Material Files `3078 ms` (-22,3%), Uptodown `3355 ms` (-8,8%), VLC **`4957 ms`** (-5,3%); Rust heap total / pico vivo: **VLC** `229,49 → 89,20 MiB` (**-61,1%**) / **`89,18 → 17,37 MiB` (-80,5%)** / CLI `phys_footprint_peak` **`139,6 → 41,4 MiB` (-70,3%)**; **Uptodown** `308,20 → 196,52 MiB` (**-36,2%**) / `17,96 → 17,34 MiB`; **Counter** `33,56 → 28,13 MiB` (-16,2%). Próximos passos: investigar `exit=3` no encerramento + `refused descriptor code=23` do ES File Explorer (e `binder` para fechar selo), instalar/atualizar app real via UI em **F-Droid 2.0.3** e **Uptodown** (`AET-205`), **VLC** `setServiceForeground` vídeo rede modo música (`AET-204`), otimizar `apk_sig_block_from_file` (`5,6–7,7 MiB`, `directory.rs:154`) e demais apps do M07 em tela cheia (`AET-199`). M00 pendente.

25/12/2026 · M07.5 / [AET-205](../../tasks/205-instalacao-por-terceiros.md) · **Entrega `0.23.15+173` concluída (sobre `b2ef1d5c`; disco `8,3 GiB` livres; tela bloqueada `CGSSessionScreenIsLocked=true`).** Implementados `INotificationManager` `143` (`getAppActiveNotifications` → `ParceledListSlice` vazio consistente com `ACTIVE=64`), `144` (`setNotificationDelegate`: aceita `null`, recusa delegação entre pacotes com `EX_SECURITY`) e `145` (`getNotificationDelegate` → `null`) em `src/subsystems/android/facades/channels.rs` (conferidos via `dexdump` no `framework.jar`), com teste `app_active_notifications_and_notification_delegates_match_r1_contracts` em `facades/tests.rs`. GitNexus `detect_changes`: `low` (`2` símbolos, `0` processos). Suíte: `run-20261225-141645.2CEsbweX` (**1277/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.15 (build 173)`). **F-Droid 2.0.3** headless (`run-20261225-141858.oIvkqsQN`, `activity-138ecbd246f09db03a58b08e03ec76cb`): **`unknown node=4294967306` eliminado**, `0` `unknown`/`unanswered`, `5169/5169` gravados (`RepoUpdateWorker` `SUCCESS`), ícones HTTPS iniciados, `0` `FATAL`/`SIGABRT`/`BadParcelable` (timeout de 100 s ocorreu só porque a tela bloqueada manteve `presented=0` sem armar `--hold 25`). Atualizadas também caixas já entregues em `tasks/205-instalacao-por-terceiros.md`. Ao desbloquear a tela: (1) reexecutar bateria ES File Explorer com `target/release/aether-audit-172` (ou recompilar audit de `0.23.15+173`); (2) prova visual/instalação real em **F-Droid 2.0.3** e **Uptodown** (`AET-205`); (3) **VLC** `setServiceForeground` vídeo rede em modo música (`AET-204`); (4) menu tela cheia **Fossify Notes** (`AET-199`); (5) `alloc-profile` (`AET-206`). M00 pendente.

25/12/2026 · M07.5 / [AET-187](../../tasks/187-ecossistema-google.md) / [AET-205](../../tasks/205-instalacao-por-terceiros.md) · **Entrega `0.23.14+172` concluída (sobre `17effc0a`; disco `7,9 GiB` livres após podar 9 `activity-*` não referenciadas; tela bloqueada ao final `screen_locked=1`).** (1) **Janelas `TYPE_APPLICATION` inertes** (`window_session/{dialog.rs,window_session.rs}`): corrige crash `com.hjq.toast.CustomToast.show` no ES File Explorer (`type=2`, `gravity=0x50`, `flags=0x1000098`, `surface_insets={60,60,60,60}`, `activity-390271ec3fa9246fbdf30f7f16385485`) via `is_inert_app` (`gravity_axis`, `overlay: Some(...)`, `leaving` protegido, `subwindow_overlay` separado, recusas de segurança preservadas) + teste `inert_application_toast_window_places_with_gravity_without_stealing_focus`. (2) **`dup`/`F_DUPFD_CLOEXEC` em exports regulares somente leitura** (`linux/descriptors/protected.rs`): corrige `nr=25 args=[91, 406, ...]` em `PackageManager.getPackageArchiveInfo` (`activity-012c497905a40e365db3e56d7eca8d96`, onde o ES File Explorer já abriu `/storage/emulated/0` e menu!) + teste `dup_allows_readonly_regular_export_only`. (3) **`session_meeting.rs:144`**: `shutdown(SHUT_RDWR)` antes de `close`. (4) **Provas reais**: `AET-187` **`DynamiteModule`** com ADR 104 opt-in só em lab isolado (`run-20261225-135539.lmu9dGCa`, `activity-a4ea3e741a7ba83b34c69234fec62abb`; pessoal `desativado (padrão)`): `IDynamiteLoader` carregou de `gms/base.apk`, resolveu `measurement.dynamite:186` e `providerinstaller.dynamite:1`, criou `ClassLoader: 33052283` (`147` quadros Metal, `rc=0`); `AET-205` **F-Droid 2.0.3** headless (`run-20261225-141325.VBzVrOtT`, `activity-a0b4f851c7f59ef7a67c9ba741d1d670`): zero `node=12` desconhecidos, baixou `79,5 MB` `index-v2.json` em `2,6 s`, gravou **`5169/5169`** apps (`RepoUpdateWorker` `SUCCESS`), iniciou download de ícones HTTPS, zero `FATAL`/`SIGABRT`/`BadParcelable`. Identificado `node=4294967306` = `NOTIFICATION_NODE` (`INotificationManager` `143=getAppActiveNotifications`, `144=setNotificationDelegate`, `145=getNotificationDelegate`). Suíte: **1276/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, release limpo `0.23.14 (build 172)` (`run-20261225-140908.ySc7SU93`, `141215.XxhLdc7R`). Próximos passos: implementar `INotificationManager` `143`/`144`/`145` (`0.23.15+173`), reexecutar `aether-audit-172` no ES File Explorer ao desbloquear a tela, avançar validação real de instalação/atualização em `AET-205` (`F-Droid`/`Uptodown`), `AET-204` (`setServiceForeground`), `AET-199` tela cheia e `alloc-profile`. M00 pendente.

25/12/2026 · M07.5 / [AET-187](../../tasks/187-ecossistema-google.md) · **Entrega `0.23.13+171` concluída (sobre `d5dbf5ba`; disco `11 GiB` livres).** (1) Corrigido bug de `0.23.4+162` em `src/core/app/activity/visual/neighbors.rs`: `open_visible_neighbor_code` recalculava `code_path` por SHA-256 em vez de reutilizar `recorded(other)?.package.code_path` (saltado em `packages.xml`), deixava o FD em EOF após `sha256_stream_hex` e silenciava erros; extraído `neighbor_code_dir` compartilhado com `installed()`, `seek(Start(0))` e log em `Err`. (2) Implementado `IPackageManager.getPermissionControllerPackageName` (`code=144`, `ANSWERED` `23 → 24`, conferido via `dexdump` no `framework.jar`) via `SystemPackages.permission_controller` (`"com.android.permissioncontroller"`, recusa `EX_UNSUPPORTED_OPERATION` se ausente) + teste `get_permission_controller_package_name_follows_system_inventory`. Suíte: `run-20261225-134923.ZUdvQMyn` (**1274/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.13 (build 171)`). Prova ao vivo **Uptodown + microG** em `HOME` isolado (`activity-2395a0950ed67eaa6920287ef303fe5f`, ADR 104 `desativado (padrão)`, `23` quadros Metal, `exit 0`): **`Failed to open APK` `3 → 0`**, **`failed to add asset path` `3 → 0`**, **`Failure retrieving resources` `1 → 0`**, zero erros `neighbors:` e zero `node=12 code=144` (`unknown node=4294967306 code=143/144/145` é facade distinta, a investigar). Próximos passos: avançar `AET-205` (lojas: `F-Droid` / `Uptodown`), testar `Uptodown + microG` em lab com opt-in ADR 104 (`DynamiteModule`), bateria interativa do **ES File Explorer** (observar `dialog policy change`), `session_meeting.rs:144`, `AET-204` (`setServiceForeground`) e `alloc-profile`. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.12+170` concluída (sobre `6879851e`; disco `11 GiB` livres).** Extraídos `doctor::with_apk_bytes` e `doctor::inspect_file` (`src/core/app/doctor.rs`, `ReadOnlyMap` com checagem de tamanho estável, preservando `RULES.md`) e migrados `src/core/app/probe.rs::probe_apk` e `src/interfaces/cli/inspect.rs::run`. Suíte: `run-20261225-133837.hjXZztks` (**1273/0/20** `--lib`, **55/0/3** dashboard, `check --no-default-features`, `aether` e `aether-dashboard` `0.23.12 (build 170)`). `/usr/bin/time -l` `peak memory footprint` de `aether inspect` vs baseline `133756.DTd6Wqu4`: **VLC 3.7.2** **`52,14 → 3,17 MiB` (-93,9%, `1,03 → 1,38 s`)**; **microG GmsCore** **`109,42 → 4,42 MiB` (-96,0%, `2,29 → 2,91 s`)**. GitNexus `detect_changes`: `low` (`1` símbolo, `0` processos). Próximos passos: avançar `AET-205` (lojas: `F-Droid` / `Uptodown`), `AET-187` (`DynamiteModule` live / `code=144`), bateria interativa do **ES File Explorer** (observar `dialog policy change`), `session_meeting.rs:144`, `AET-204` (`setServiceForeground`) e `alloc-profile`. M00 pendente.

25/12/2026 · M07.5 · **Entrega `0.23.11+169` concluída (sobre `fd03d255`; disco `11 GiB` livres após remover 142 diretórios antigos `>30m` em `target/debug/build/aether/`).** Dois bugs estruturais corrigidos a partir do **ES File Explorer** (`com.estrongs.android.pop`, `targetSdk=30`): (1) `wire.h` `REPLY_LIMIT = (64 << 20) + 4` (elimina `ANGLE: rejected request 9, EGL 0x3000` em `4096×4096`), `angle_display.c:783` `REPLY_LIMIT - 4`, `gles_stream.c` `addchdir_np` + teste `4096×4096`, `essentials/graphics/{angle_display,libGLES.so}` recompilados e novo SHA-256 `8a320df0…` (`f6e0 127e0 20000 24000`) fixado em `art-images.tsv` e `m03.rs:3115`; (2) `window_session.rs` passou a enviar `window_global` (limites da tarefa com `seq`, `activity_type` e `max_bounds = 4096×4096` preservados, ADR 108 intacto) em `Relayout.configurations[0]`, impedindo `ESResources.updateConfiguration` (e equivalentes) de acionar `relayoutAsync` `diff == 0` em `ViewRootImpl.relayoutWindow` e realocar `BLASTBufferQueue` para `4096×4096` (`3 × 64 MiB`). Diagnósticos adicionados em `presentation.rs:510` e `window_session.rs:1598` (`dialog policy change`), e teste `relayout_reports_task_bounds_as_merged_global_config`. Evidências: `gles_stream` 4/4 (`run-20261225-122448.KVmqUzTq`), **1272/0/20** existentes (`133004.h5IhbOGe`) + **1/0** novo (`133627.4yn9kgJB`) = **1273/0/20** `--lib`, **55/0/3** dashboard + `check --no-default-features` (`133313.IcdC8Kzg`), GitNexus `low` (`3` símbolos, `0` processos). Ao vivo **ES File Explorer**: **298 quadros Metal** `600×1334` (`mean_map_ms=0,060 ms`, `exit 0`, zero erros, `activity-71e9d7efe66a5bc76feb8d5142d432ee`) e tela `Home` capturada (`activity-53fce939f6ee764a08e69e036ddc7848`); smoke **VLC** (`4` quadros) e **Fossify Notes** (`21` quadros) `exit 0` (`133408.vGOVBC9h`). Pendências: investigar o diálogo `FileExplorerActivity#3` (`dialog policy change`, visto em `131526.neS4SzxN`) durante bateria interativa do ES File Explorer; `ReadOnlyMap` em `aether probe`/`inspect` (`AET-206`); `AET-205` (instalação por lojas: Uptodown/F-Droid), `AET-187` (`DynamiteModule` / `code=144`), `AET-204` e `session_meeting.rs:144`. M00 pendente.

25/12/2026 · M07.5 · **Entrega `0.23.10+168` concluída (sobre `b330ab30`; disco `1,1 GiB` livres — atenção antes de novos builds!).** `Descriptors::sync_private_file` (`src/subsystems/linux/descriptors/private_directory.rs`) passou a aceitar `fsync`/`fdatasync` no diretório `cache/` pertencente ao próprio app via `owned_cache_dir(uid, resource)` (`uid >= 10000`, `owner == (uid, uid + 10000)`, `system_mode == 0o42771`), mantendo recusa em `/data/system`, outros donos, modo ausente e UIDs fora de app. Novo teste `fsync_allows_owned_app_cache_directory_only`. Suíte: `run-20261225-121623.0cMI6Dq4` (**1272/0/20** `--lib`, **55/0/3** dashboard; `aether` e `aether-dashboard` `0.23.10 (build 168)`). GitNexus `detect_changes`: `low`. **ES File Explorer** ao vivo (`activity-518f98e6c3dfcd5a0b769c0b5f48c5a1`): `fsync count: 0`, 3 quadros `600×1334` apresentados, e próximo bloqueio exato identificado: **`ANGLE: rejected request 9, EGL 0x3000`** (`OP_SWAP` logo após `IAllocator` alocar `4096×4096` = `67.108.864` B em `tests/fixtures/egl_probe/wire.h` onde `REPLY_LIMIT = 64 << 20`). Próximo passo (`0.23.11+169`): corrigir `OP_SWAP` / `REPLY_LIMIT` em `angle_display.c` e `wire.h` com teste de `4096×4096` e revalidar ES File Explorer; liberar espaço antes de recompilar. M00 pendente.

25/12/2026 · M07.5 / [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · **VLC 3.7.2 (`org.videolan.vlc`, `e748c3e0…`) fechado como `Perfect` (limites M08)!** `out-14b` (`run-20261225-111811.hPPZv7d6`, sobre `5acd49f2` / `0.23.9+167` com `counter-audit`) selecionou `Español` (`activity-de14c396b74ce94aaf11225f05bdab82`) e reabriu com interface persistida em espanhol (`activity-c0f416f8fc74274cd5356d06a1de91fd`: `PREFERENCIAS`, `ACERCA DE`, `Flujos`, `Nuevo flujo`, `Vídeo`, `Audio`, `Explorar`, `Más`, `fatal: []`, `exit: 0`, `complete: true`). Somado a `out-02-165`, `out-05`, `out-06b`, `out-07`, `out-08`, `out-11`, `out-12` e `--bench` (`5,43 s`, `shutdown=97,8 ms`), **8/8 itens verificados** em [154-catalogo-de-compatibilidade.md](../../tasks/154-catalogo-de-compatibilidade.md) (limites M08 explícitos: som `AET-173` e `ThumbnailUtils` `AET-153`).

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.9+167` concluída (sobre `e2d3ad02`; disco `3,0 GiB` livres).** `doctor::check` (`src/core/app/doctor.rs`) passou a usar `ReadOnlyMap` (`memory/file.rs` liberado sem `keystore`, `ApkError::new` `pub(crate)` preservando `RULES.md`), validando `is_file`, `0 < len <= MAX_APK_SIZE` e estabilidade de `len` antes/depois. Suíte: `run-20261225-110812.AT9mxrbG` (`check --no-default-features`, **1271/0/20** `--lib`, **55/0/3** dashboard; `aether` e `aether-dashboard` `0.23.9 (build 167)`). `/usr/bin/time -l` `peak memory footprint`: **VLC 3.7.2** (`47 MiB` APK) **`52,1 → 3,08 MiB` (-94,1%, `0,67 s`)**; **microG GmsCore** (`103,6 MiB` APK) **`109,4 → 4,47 MiB` (-95,9%, `1,97 s`)**. GitNexus `detect_changes`: `low` (`2` símbolos, `0` processos). Confirmado também que F-Droid `--hold 10` aguardou apenas o sheet modal `permission prompt shown` (comportamento legítimo de consentimento). Próximos passos: estender `ReadOnlyMap` a `package::inspect_file` (se aplicável sem acoplar camadas), decidir contrato `code=144` (`getPermissionControllerPackageName`), confirmar reabertura em `Español` do VLC + `setServiceForeground` (`AET-204`) quando o Mac estiver livre, `ES File Explorer`, `Uptodown` (`DynamiteModule`), `alloc-profile` e auditoria `fork()` em `session_meeting.rs:144`. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.8+166` concluída (sobre `b69490d2`; tela desbloqueada; disco `3,0 GiB` livres).** (1) Streaming `O(1)` de compatibilidade `arm64-v8a` em passe único (`elf/headers.rs::ScsScanner`, `elf/mod.rs::LibraryCompatStream`, `package/inspection.rs::inspect_with_arm64_native_compat_and_digest`, `core/app/doctor.rs`): valida `SHA-256`, `4/16 KiB`, `W^X`, `PT_GNU_RELRO` e `ShadowCallStack` (inclusive entre chunks!) sem alocar `.so` inteiros na heap (~50 MiB VLC, ~40 MiB microG). (2) `IPackageManager.getSystemAvailableFeatures` (`code=103`, `package/{authority.rs,parcel_info.rs,system_config.rs}`): `ParceledListSlice<FeatureInfo>` fiel ao mesmo inventário `SystemFeatures` de `hasSystemFeature` (`104`), recusando com `EX_UNSUPPORTED_OPERATION` se ausente. Suíte: `run-20261225-105402.w7FvnUsl` (**1271/0/20** `--lib`, **55/0/3** dashboard; `aether` e `aether-dashboard` `0.23.8 (build 166)`). `doctor` VLC (`run-20261225-105554.ltffCtnF`): `0,54 s`, `peak=52,1 MiB` (APK 47 MiB); microG: `1,80 s`, `peak=109,4 MiB` (APK 103,6 MiB). VLC `--bench --json` (`run-20261225-105613.gvQwEG6v`): `startup=5,43 s` (`Normal`), `shutdown=97,8 ms`, `0` erros fatais. F-Droid 2.0.3 (`activity-aa4e112c1b4737d4aa74ea0e5dc93cc0`): `code=103` respondido (`authority.stderr` sem `unknown`/`unanswered`), `1451` quadros Metal, `FATAL=0`, `BadParcelable=0`, índice `2297/5169` aos 45 s. Próximos passos: trocar `package::read_file` por `ReadOnlyMap` em `doctor::check`, investigar por que F-Droid `--hold 10` permanece aberto após 10 s, decidir contrato `code=144` (`getPermissionControllerPackageName`), confirmar reabertura em `Español` do VLC + `setServiceForeground` (`AET-204`), `ES File Explorer`, `Uptodown` (`DynamiteModule`) e `alloc-profile`. M00 pendente.

25/12/2026 · M07.5 / [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · **Entrega `0.23.7+165` concluída (sobre `ee2e043e`; tela desbloqueada; disco `3,0 GiB` livres após limpar 56 `activity-*` não referenciadas + `target/debug/incremental`).** Corrigido bug de wire format em `src/subsystems/android/activity/transaction.rs` (`Item::NoResults` gravava `Token::Null` extra de 28 bytes após `count = 0`, causando `BadParcelableException: unread size: 28` em `IApplicationThread$Stub.onTransact(1136)` ao voltar de Settings via `grants.rs:296`, confirmado por `dexdump` no `framework.jar` Android 15 r1). Novo teste `empty_activity_result_item_omits_trailing_caller_token`. Suíte: `run-20261225-092926.SxuYaXBT` (**1269/0/20** `--lib`, **55/0/3** dashboard; `aether` e `aether-dashboard` `0.23.7 (build 165)`). Revalidação VLC `out-02-165` (`run-20261225-093212.uFnetqmH`, `activity-748287c33fc6080370dda7253f1c925e`): `BadParcelable=0`, `enforceNoDataAvail=0`, `unread size=0`. GitNexus `detect_changes`: `low` (`2` símbolos, `0` processos). **Bateria VLC 3.7.2 (`target/compat/org.videolan.vlc.apk`, `e748c3e0…`)** executada em `HOME` descartável: `--bench --json` (`run-20261225-091348.PviLlc1s`: `startup=6,49 s`, `idle=295,2 MiB`, `peak=577,2 MiB`, `shared=37,2 MiB`, `8 procs`, `70 threads`, `Warning`), abertura/reabertura/redimensionamento/tela cheia rail/foco/Settings/About (`out-05`), capa de álbum MP3 (`out-06b`), vídeo MKV avançando 68 quadros em 2,5 s + controles + seek `0:14/1:18` (`out-07`), menu, `Browse`, busca com acento `vídeo` + `Cmd+A/C/Delete/V` byte-idêntico + rolagem em Settings (`out-08`), diálogos `DayNight`/`Set locale` (`out-11`), `Black theme` persistido ao reabrir (`out-12`), `Español` selecionado com diálogo `Restart VLC` (`out-13b`; reabertura em `Español` pendente porque o Mac ficou em uso em `patience=180`). Limites M08 anotados: som ausente (`libaudioeffect_jni.so`/`libOpenSLES`) e `ThumbnailUtils` `NumberFormatException` capturado no scan inicial (`media.player`). Próximos passos: confirmar reabertura em `Español` + `setServiceForeground` (`AET-204`) para selo `Perfect` do VLC, depois ES File Explorer, Uptodown (`DynamiteModule`), `alloc-profile` de `0.23.3+161` e `144`/`103` do `IPackageManager`. M00 pendente.

25/12/2026 · M07.5 · **Entrega `0.23.6+164` concluída (sobre `bf5dfc4e`; tela **desbloqueada** `CGSSessionScreenIsLocked` ausente; disco `4,0 GiB` livres).** Corrigida a preservação de offsets `TYPE_BINDER` autorizados em `PrivateExtras` (`wire.rs::local_binders_in`, `bundle.rs::PrivateExtras::write_with_objects`, `intent.rs::Intent::write_with_objects`, `services.rs` com `|node| self.senders.issued(node)`), eliminando `BadParcelableException: Bitmap_createFromParcel unknown colortype: 0` / offset `448` em `SystemForegroundService` (`WorkManager`). Apenas binders nulos e nós emitidos pela própria autoridade passam; nós estranhos, pares `binder != cookie` e `TYPE_FD` continuam descartados. Suíte: `run-20261225-090525.mCQ67FHx` (**1268/0/20** `--lib`, `--release`, `aether` e `aether-dashboard` `0.23.6 (build 164)`). Prova ao vivo **F-Droid 2.0.3** (`run-20261225-090955.SZx5dgeU`, `activity-a08893f9c53f9253439992d38c46a851`): `Bitmap_createFromParcel=0`, `offset 448=0`, `FATAL=0`, `SIGABRT=0`, **1149 quadros Metal**, `SystemForegroundService` iniciado e índice real `https://f-droid.org/repo` baixado/sendo gravado (**3766/5169** antes do encerramento pelo cancelamento da janela, `rc=3`). Restam códigos `144`/`103` no `IPackageManager` e um `ZipException` inicial às `09:09:59.202` a investigar. Próximo passo imediato (tela desbloqueada!): bateria completa **`AET-154` de 8 itens do VLC (`org.videolan.vlc`)** até `Perfect`, `--bench`, `setServiceForeground`, diálogo de certificado e `AET-199` tela cheia; depois ES File Explorer, Uptodown (`DynamiteModule`) e `alloc-profile` de `0.23.3+161`. M00 pendente.

25/12/2026 · M07.5 / [AET-205](../../tasks/205-instalacao-por-terceiros.md) · **Entrega `0.23.5+163` concluída em modo headless/log (sobre `9738673f`; tela bloqueada `CGSSessionScreenIsLocked=Yes`).** Corrigidos dois bugs de roteamento em `activity/authority.rs` que bloqueavam `IPackageInstaller` em todos os apps: (1) `reply_flags` passou a liberar `PACKAGE_NODE` código `137` (`GET_PACKAGE_INSTALLER`); (2) `answer()`/`oneway()` passaram a checar `PackageInstaller::owns(call.node)` (`1 << 36`) **antes** de `FIRST_FACADE_NODE` (`1 << 32`). Novo teste `get_package_installer_and_my_sessions_route_through_activity_authority` (`package_installer.rs`). Suíte: `run-20261225-015901.kcoGkFe3` (**113/0/1** `activity::`; `aether` e `aether-dashboard` `0.23.5 (build 163)`). **F-Droid** isolado (`run-20261225-020011.HLaeG81J`, `activity-28e0d975156d87e1e11926227ce5b085`): eliminou `installer cannot be null` e `facades: unknown node=68719476736 code=8`, apresentou **3 quadros** (`visible package=org.fdroid.fdroid`, Metal não verificado por tela bloqueada) e revelou o próximo bloqueio genérico: `BadParcelableException: Bitmap_createFromParcel unknown colortype: 0` em `SystemForegroundService` (`ACTION_START_FOREGROUND`). Códigos Android 15 conferidos via `dexdump`: `144 = getPermissionControllerPackageName`, `103 = getSystemAvailableFeatures`, `27 = resolveIntent`. Próximo passo (`0.23.6+164`): investigar e corrigir `Bitmap_createFromParcel unknown colortype: 0` (afeta WorkManager/F-Droid/apps com `SystemForegroundService`)! M00 pendente.

25/12/2026 · M07.5 / [AET-187](../../tasks/187-ecossistema-google.md) · **Entrega `0.23.4+162` concluída em modo headless/log (sobre `133b8d2f`; disco `6,3 GiB` livres; tela bloqueada `CGSSessionScreenIsLocked=Yes`).** Exportação **sob demanda e somente leitura** de `base.apk` de vizinhos visíveis (`AETHER_APP_PACKAGES_FD`): `CodeServer`/`parse_neighbor_code_path`/`open_visible_neighbor_code` (`neighbors.rs`), `fetch_neighbor_code` (`descriptors/mod.rs`, `file_syscalls.rs`), `grant_neighbor_code` (`linux/mod.rs`, `m03.rs`, `app_worker.rs`). Valida `package::sees`/callers, `code_path` exato, `nlink == 1`, `O_RDONLY` e SHA-256 em streaming, com cache negativo (64). Suíte: `run-20261225-015002.XTnAuQm5` (**1266/0/20** `--lib`, **55/0/3** dashboard; `aether` e `aether-dashboard` `0.23.4 (build 162)`). Provas isoladas: `me.zhanghai.android.files` (`run-20261225-015211.Ht1VgKSJ`) abriu sem acionar `DynamiteModule` nos 14 s com tela bloqueada; **F-Droid** (`run-20261225-015252.fack7oRi`, `activity-b20ffda5dd8734b9efa94d377d285ded`) instalou (`rc=0`) e expôs seu bloqueio exato: `NullPointerException: installer cannot be null` em `ApplicationPackageManager.getPackageInstaller` (`package` códigos `103`, `137`, `144`, `27`). Próximo passo imediato (`0.23.5+163`, [AET-205](../../tasks/205-instalacao-por-terceiros.md)): inspecionar `IPackageManager` `103`/`137`/`144`/`27` e `IPackageInstaller` no `framework.jar` Android 15 e implementar `getPackageInstaller()` estrutural (sem mocks!) para desbloquear F-Droid e lojas. Ao desbloquear a tela: confirmar `DynamiteModule` no Uptodown real, `alloc-profile`/`--bench` de `0.23.3+161`, bateria `AET-154` de 8 itens do VLC (`Perfect`) e `AET-199` tela cheia. M00 pendente.

25/12/2026 · M07.5 / [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.23.3+161` concluída em modo headless/log (sobre `bd017c7d`; disco `8,2 GiB` livres após limpar `4,4 GiB` de `target/debug/incremental`; tela bloqueada `CGSSessionScreenIsLocked=Yes`).** Eliminados três pontos quentes medidos em `target/profile/aet206-02218b/bundle.json` (nova coleta `alloc-profile` pendente desbloqueio): (1) `ReadOnlyMap` (`file.rs`) + `map_versioned_object` (`private_files.rs`) + `ApkBytes` (`visual.rs`/`container.rs`/`regime.rs`) eliminam a cópia de `base.apk` no heap Rust (`103,6 MiB` microG, `47,6 MiB` VLC, `15,1 MiB` Uptodown); (2) buffer stack `[0u8; 65536]` em `sha256_matches_any` (`digest.rs`, `-3,50 MiB` em `56` allocs/abertura); (3) `unverified_manifest_light` (`inspection.rs`) e reuso de `state.listed` (`neighbors.rs`). Suíte: `run-20261225-014129.Nb8c2l1i` (**1265/0/20** `--lib`, **55/0/3** dashboard; `aether` e `aether-dashboard` `0.23.3 (build 161)`). Smoke test `run-20261225-014312.Vvbdutao` em Uptodown, VLC e ES File Explorer: zero `FATAL`/`SIGABRT`/`SIGBUS`/`SIGSEGV`/erros de mapa. Próximos passos: validar `microG` Self-Check em lab isolado (conferir remoção do NPE de `crossprofileapps`), investigar exportação somente-leitura sob demanda de `base.apk` de vizinhos visíveis (`AET-187`: `ResourcesManager: failed to add asset path` / `DynamiteModule`), e auditar corrida `session_meeting` com `fork()`. Ao desbloquear a tela: coleta `alloc-profile` / `--bench` de `0.23.3+161`, bateria `AET-154` de 8 itens do VLC (`Perfect`), e `AET-199` em tela cheia. M00 pendente.

25/12/2026 · M07.5 · **Entrega `0.23.2+160` concluída em modo headless/log (sobre `7f90bf50`; tela do Mac bloqueada `CGSSessionScreenIsLocked=Yes`).** Implementado `PackageManager.GET_CONFIGURATIONS` (`0x4000`) fiel ao Android 15 r1 (`manifest.rs`, `parcel_info.rs`, `app_components.rs`): `<uses-configuration>`, `<uses-feature>`, `<feature-group>` com IDs conferidos no `android-35/android.jar` e wire format conferido via `dexdump` no `framework.jar` fixado; `FLAG_REQUIRED` forçado em `<feature-group>` e recusa de atributos/filhos fora do modelo. Suíte: `run-20261225-013050.XxQlJ9Pi` (`132/0/4` `package::` + release) e `run-20261225-013251.SRtdTuwX` (`1264/0/20` `--lib`, `8/0/0` `cli`, `55/0/3` dashboard; `aether 0.23.2 (build 160)` e `tests/support/dashboard/target/release/aether-dashboard 0.23.2 (build 160)`). Sonda **ES File Explorer** (`activity-a69275716bb72ced449f8049aeb82636`, `run-20261225-013223.e7PzjGee`): `0x4000=0`, `get version name error=0`, `UnsupportedOperationException=0`, `FATAL=0`. Próximos passos: exportar `base.apk` somente-leitura de vizinhos visíveis sob demanda (`AET-187`: `ResourcesManager: failed to add asset path` / `DynamiteModule`), investigar `surfaceflinger: probe node=1 code=8 rejected -1`, `notification: id=43 not shown`, corrida de `session_meeting` com `confinement.rs:381` (`libc::fork()`), e `AET-206` P1-B/Gate OUT; ao desbloquear a tela, bateria `AET-154` de 8 itens do VLC (`Perfect`), `AET-199` tela cheia e `--bench`. M00 pendente.

25/12/2026 · M07.5 · **Entrega `0.23.1+159` concluída em modo headless/log (sobre `b238086d`; tela do Mac bloqueada `CGSSessionScreenIsLocked=Yes`, validação visual/Metal pendente).** Correções estruturais verificadas: (1) `src/platforms/macos/inet.rs` filtra `PF_ROUTE` via `is_route_change` e elimina o loop de ~98,7% de CPU por `RTM_MISS` (`type=7`) em Macs IPv4-only; (2) `src/subsystems/android/facades/absent.rs` adiciona `crossprofileapps` (`ICrossProfileApps`: 3, 4, 5, 7, 8) e `telephony.registry` (`ITelephonyRegistry`: 1–4), conferidos via `dexdump` no `framework.jar` Android 15 fixado (`table.rs`: `44 → 46`); (3) `package/{manifest.rs,launcher.rs}` aplica `exported = true` implícito em `<activity>` com `<intent-filter>` sem `android:exported` para `targetSdk < 31` (`ComponentParseUtils`); (4) `linux/descriptors/mod.rs` aceita `O_NONBLOCK` (`0o4000`) em exportações somente leitura (`/system/etc/fonts.xml`). Suíte: `1433/0/23` (`115/0/0` em `AIyFAJKC` + `1263/0/20` `--lib` e `55/0/3` dashboard em `Gaw9JEG7`; corrida pontual de `session_meeting` em `--test-threads=2` passou isolada 2× e na reexecução — auditar). Sondas ao vivo sem tela: ES File Explorer (`activity-98abf1716763e734ed83bed12ca01947`) abriu `NewSplashActivity` até quadro 1 sem crash (0,0–0,3% CPU) e revelou `GET_CONFIGURATIONS` (`0x4000`), `PUT_system` e `_AWP activity transfer: resource busy`; VLC (`activity-165656ffa3bde08931e7df1a1308d6eb`) confirmou `0x80800=0`, `syscall pendente=0`, `FATAL=0`, supervisor `0,0%` CPU em 8 s e 12 s (app `0,0%/0,3%`), zero Binder tardio. Próximos passos: investigar `_AWP activity transfer: resource busy`, `GET_CONFIGURATIONS` (`0x4000`), `surfaceflinger: probe node=1 code=8 rejected -1`, `notification: id=43 not shown`, `ResourcesManager: failed to add asset path` (microG/DynamiteModule) e corrida de `session_meeting`; quando a tela desbloquear, executar bateria `AET-154` de 8 itens do VLC (`Perfect`), `AET-199` em tela cheia e `--bench`. M00 pendente.

25/12/2026 · [AET-207](../../tasks/207-natural-cli.md) · **Entrega `0.23.0+158` concluída (`ADR 112`, sobre `31aea5d3`).** Aether Natural CLI determinística (`src/interfaces/cli/natural/`), integração `--profile` / `aether profile` (`src/interfaces/cli/profile/`), autocomplete contextual (`zsh 5.9`, `bash 3.2.57`; `fish` ausente no host; `3,88–4,60 ms` mediana, máx `5,22 ms`), `aether explain`, sugestões Damerau-Levenshtein, `permissions --package` e `bench --json`. `34/34` testes CLI `keystore` + `9/9` `--no-default-features` + `13/13` smoke end-to-end (`run-20261225-010205.Rxf9Nwuf`). Bugs corrigidos na prova ao vivo: `${words[@]:1}` no Zsh e uso de `eval` no Bash 3.2. M00 pendente no fechamento do marco.

25/12/2026 · [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Entrega `0.22.18+157` concluída e validada (`ADR 111`, commit na `marco/m07.5`, suíte `1424/0/23` em `run-20261225-005459.EjZVwdNE`; M00 pendente no fechamento do marco).** Streaming ZIP (`read_stream`, `Crc32`/`Adler32` incrementais, `DexStream`, `sha256_stream_hex`), `apk_sig_block_from_file` (≤1 MiB), `verify_file_with_digest`, `provided_libraries_from_file`, `platform_manifest_from_file`, `settings_provider` pré-alocado, e passe único (`has_selection` → `selection_with_data` → `resolve_locked_with_preverified` → `signing_info_with_digest`). Perfilamento `run-20261225-005031.I7X5FYH9` (7/7 apps `rc=0/0`, `drop=0/0`, `Warning`, mapa comparativo `target/profile/aet206-map.html` `9,7 MiB`): alocações Rust da CLI caíram **-54,2% a -89,9%** frente a `0.22.17+156` (`microG`: `2358,7 → 238,4 MiB`, `T0→T8`: `13192 → 10934 ms`; `VLC`: `1277,5 → 229,5 MiB`, `6223 → 5232 ms`; `Uptodown`: `817,5 → 308,2 MiB`, `4126 → 3680 ms`, CLI `11,3 MiB` repouso). Próxima frente: [AET-207](../../tasks/207-natural-cli.md) (Aether Natural CLI, Profiler CLI e autocomplete contextual, versão alvo `0.23.0+158`).

25/12/2026 · [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Fase de perfilamento concluída em `0.22.17+156` (sobre `06e84e2e`, sem commit ainda; suíte completa/M00 pendentes).** Disco liberado: `target/debug/incremental` (~11 GiB) + 4 `activity-*` não referenciados → **13 GiB livres**. `0.22.16+155` (P0-A/B/C+P1-A, `30/30` testes direcionados) + `0.22.17+156` (`OnceLock` `platform_manifest`/`resolve_optional_libraries_cached`, `with_capacity` em `platform_apk`, `drop(bytes)` em `regime::quickcore`) levaram Uptodown de `13493 ms / CLI 1595 MiB / MallocLargeEmpty 1,9 GiB (153 reg.)` → **`4126 ms / CLI pico 206,4 MiB / CLI repouso 10,4–44,7 MiB / MallocLargeEmpty 0,0 MiB (0)`**. Instrumentos permanentes criados: `--features alloc-profile` (`src/platforms/macos/alloc_profile.rs`), `tools/profile/collect.py`, `tools/profile/build_report.py` → `target/profile/aet206-map.html` (4,89 MiB, 7 apps, `sample` 1 ms em CLI/ART/ANGLE + `vmmap`/`footprint`/`heap` + `atos`+`c++filt` + Binder/QGK, `run-20261225-002332.HoMtzWeC`). Próximos passos (antes de retomar M07.5): dedup de `ZipArchive::read` (`microG` `2,36 GiB` alocados, `VLC` `1,28 GiB`), cache de `provided_java_library_names`/`platform_manifest` entre execuções, avaliar Gate OUT de `check-policy`/`vold` e redução/compartilhamento de `angle_display` (`49–99 MiB` repouso).

24/12/2026 · [AET-206](../../tasks/206-recuperacao-desempenho.md) · **Pausa da expansão M07.5 — campanha de desempenho.** Fases 1–3 concluídas sobre `06e84e2e` (`0.22.15+154`). Instrumento válido: `aether run --bench` (`T0→T8`); `bench_microg_02215.py` somava `--hold 3` + encerramento + `stderr` herdado. Counter (`1722–2136 ms`, `Normal`) e Calculator quente (`2204 ms`, `Warning`) mantêm `T0→T8` próximo aos builds 100/101, mas com `+141–158 MiB` no pico por `angle_display` (AET-194). Causa #1 em apps externos: `signature::verify_snapshot` spawna JVM `/usr/bin/java -Xmx768m` a cada abertura e para cada um dos 11 apps em `visible_packages()` (`Uptodown` `finA=7308 ms`, `CLI pico=1469,9 MiB`, `13,49 s`; `microG` `prep=5,76 s`, `CLI pico=607,8 MiB`, `13,90 s`), mais `neighbors::permissions()` descartando `Vec<u8>` de `container::stored()`. Memória 4/16 KiB (`probe.apk`): `+0,05 MiB` `peak_fp` real sobre `aether --version` (`6,14 MiB` RSS por 18 dylibs). Iniciando `0.22.16+155` (P0-A, P0-B, P0-C, P1-A).

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#emenda-ao-adr-104-binder-entre-apps-qgk-self-check-visual-e-auditoria-416-kib-02215154) · M07.5 sobre `41815c0d`, `0.22.15+154` compilado e validado (`run-20261224-232449.RdtFiVOu`, **1434/0/23**: 1364 root keystore, 55 dashboard, 15 Settings; lab isolado removido, `HOME` pessoal intacto em `desativado (padrão)`). Emenda ao ADR 104 aprovada/implementada para `com.android.vending`, Self-Check validado visualmente (inclusive `Battery optimizations ignored`), IPC Binder real `com.uptodown` → `gms` headless comprovado (`activity-6a60702551adaa8c4c853f4aa0f8a89d`), QGK encerra vizinho ocioso sob `Warning`, microbenchmark completo (`bench-0.22.15.json`) e auditoria 4/16 KiB concluídos, `stderr` de vizinho detached desacoplado, e Uptodown confirmado no `HOME` pessoal (73 quadros, zero prompts). Próximos passos: repetir `bench_microg_02215.py` com `stderr` desacoplado e `MANAGE_EXTERNAL_STORAGE` pré-concedido no lab (sem janelas abrindo Settings pessoal), investigar `ResourcesManager: failed to add asset path` do `gms` remoto e `CrossProfileApps` NPE no Self-Check, F-Droid (não instalado) e `REPLY_LIMIT` 4 B do ES File Explorer (`wire.h`). M00 pendente.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#contratos-android-15-otimização-de-bateria-e-companion-02214153) · M07.5 sobre `e0ab9f6e`, `0.22.14+153` compilado e validado (`run-20261224-221858.RWsbsECk`, 1254/0 lib, 105/0 bins/int, 55/0 dashboard, 15/0 Settings; lab `HOME` removido, pessoal em `desativado (padrão)`). Próximos passos: clique visual no Self-Check e na tela de bateria, aprovação da emenda ao ADR 104 para reporte de assinatura de `com.android.vending`, prova ao vivo de visibilidade cruzada `gms`↔`vending`↔consumidor, F-Droid (não instalado) e `REPLY_LIMIT` 4 B do ES File Explorer (`wire.h`). M00 pendente.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#navegação-no-processo-da-interface) · M07.5 sobre e0ab9f6e, 152 compilado. Repetir Self-Check em modo efêmero. Conferir startActivity e a primeira exceção. Repetir 65 testes de Activity com shm_open disponível. M00 pendente.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#exclusão-por-inode-do-wal) · M07.5 sobre e0ab9f6e. Abertura efêmera do microG 252432038 confirmada no build 151. Conferir Self-Check e investigar o cursor nulo de device_profile. A mesma base em múltiplos escritores, o diferencial, a integração e M00 permanecem pendentes.

24/12/2026 · [AET-187](../../tasks/187-ecossistema-google.md#sqlite-wal-entre-processos-do-mesmo-aplicativo) · M07.5 sobre e0ab9f6e. A UI chegou ao SQLite no 149. No 150 comparar app-wal nos dois processos antes de mudar a exclusão do escritor. Manter proteção contra truncamento, controles Binder e M00 pendentes.

**24/12, M07.5 · [AET-187](../../tasks/187-ecossistema-google.md#provedor-do-mesmo-apk-em-outro-processo).** Árvore sobre e0ab9f6e com trabalho paralelo. Build 149 compilado. Repetir a execução efêmera do microG e conferir a primeira causa Java e a publicação do SettingsProvider. O executor negou a sandbox antes do início. Preservar o controle Binder com oito falhas, a prova integrada e a M00 pendentes.

Ao retomar, consultar [quadro](../../tasks/README.md), [dependências e saída](consolidacao-pos-m06.md), AGENTS.md e o estado local do Git. Última revisão em 21/12/2026, Mac ARM64, Android 15, 8 GB. M07 em andamento. O nome do arquivo preserva os links históricos.


## AET-197 · 24 dez. 2026

[Validação parcial](../../tasks/197-janela-que-cresce.md) do perfil interativo QuickCore sobre ba975b80, build 147. Testar conexão de monitor em sessão aberta e zoom global de 100 a 200% no Settings local. Retomar a admissão e os controles de transporte no Mac com shm disponível. Verificar o worker v10, medir query_us em sessão gráfica e repetir no Material Files a transição de 2044×2028 para 2256×2078 pixels e tela cheia antes de declarar suporte. Não encerrar M07.5 nem rodar M00 sem a aprovação do lote.

## Determinações permanentes do mantenedor · 22 dez. 2026

Valem para o agente principal e os subagentes, também depois de compactação. Texto completo no [AGENTS.md](../../AGENTS.md#uso-obrigatório-de-rtk-e-context-mode).

1. **RTK e Context Mode são obrigatórios.** Falha se conserta antes de seguir. Cada lote termina com a utilização efetiva das duas ferramentas.
2. **Ordem do M07.** Primeiro a infraestrutura elegível das tarefas do marco, com fixtures próprias. Depois a campanha dos 14 aplicativos. M00 e regressão integral só no encerramento, com aprovação específica.
3. **Janelas, tela e avisos.** Provar redimensionamento, tela cheia nativa, resoluções, proporções e Retina. Toast fica dentro da janela. Notificação Android vai para a Central de Notificações do macOS. Fixtures próprias para os três.
4. **Settings acompanha o runtime.** Auditar telas, matriz completa na [AET-182](../../tasks/182-configuracoes-android.md), desinstalar, redefinir e gerenciar aplicativos ainda no M07, sobre o mesmo Core da CLI. Developer Mode conforme a [AET-083](../../tasks/083-politica-de-modos.md).

**Context Mode consertado.** A troca de um arquivo varria o índice inteiro com o banco travado, e hooks e `ctx_stats` falhavam com `database is locked`. Três arquivos levaram 708 s. Um arquivo leva 1,2 s depois do índice por fonte ([ferramentas](../../tools/context/README.md)).

## Retomada dos aplicativos · 23 dez. 2026

**Encerramento do M07 (23/12/2026).** M00 e [matriz](../../tasks/149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026) aprovadas, 23 tarefas concluídas. O adaptador em Python do regime SystemServer passou para o M08 ([AET-203](../../tasks/203-sessao-sem-python.md)), por decisão do mantenedor. AET-185 encerrada por decisão do mantenedor, sem conferir a recusa no Settings com o launcher atualizado. **M07 concluído, 34 de 34.** No M07.5 há [levantamento](ecossistema-google.md), ADR 104 proposto e AET-200, 201 e 202 planejadas. Próximo: disponibilidade dos apps do Google, termos de uso e linha de base com 1, 2, 5 e 10 apps.

**File Manager sem o acesso (23/12/2026).** Corrigido na [AET-188](../../tasks/188-armazenamento-compartilhado.md#permissão-pedida-pelo-app-e-pasta-sem-dono--23122026). O clique físico no app instalado passou.

**Conferido pelo mantenedor (23/12/2026).** File Manager até os ajustes e de volta, foto no Preview, nome e ícone do Clock no Dock e no aviso, avisos negados e permitidos, e escala 2×. No M07 restam a AET-185 (conferir a recusa do macOS no Settings com o launcher atualizado), a AET-149 (matriz) e o encerramento com a M00, que pede cerca de 10 GB livres.

**Queda conhecida.** O menu do Fossify Notes derruba o app depois de maximizar ([AET-199](../../tasks/199-menu-em-tela-cheia.md)). O mantenedor marcou a investigação para o fim do M07.5.

O espelho das pastas do Mac está planejado na [AET-198](../../tasks/198-pastas-do-mac.md) e espera a decisão do mantenedor.

**Último ponto.** Catorze de 14 em Perfect. Tabelas na [AET-154](../../tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore).

**Para retomar.** AET-043, 062, 070, 118 e 172 com os critérios demonstrados em 23/12. Continuam abertas as listadas no parágrafo anterior. AET-183 e AET-192 só esperam a M00. O toque no aviso travava a janela do Fossify Clock, corrigido na [AET-192](../../tasks/192-reabrir-telas-da-tarefa.md#tela-que-termina-sem-desenhar--23122026). Redimensionar sem parar também travava, corrigido na [AET-172](../../tasks/172-navegacao-local.md#redimensionar-sem-travar-nem-piscar--23122026). Depois, a M00 e a regressão integral.

**Decisões do mantenedor (23/12/2026).** Som dos relógios (M08), impressão em Calendar e Notes (M16) e prévia do Markor (M16) ficam anotados e não impedem o Perfect do M07. A M00 e a regressão integral estão aprovadas para o encerramento do M07. Cada commit vai para o GitHub. A AET-152 e a AET-154 passaram para o M08. Depois do M07 vem o M07.5, a campanha Google ([AET-187](../../tasks/187-ecossistema-google.md)). Publicar o site espera autorização. `target/ab` e `target/lab062.Q8ZGPL` foram apagados em 23/12/2026 com autorização.

## Infraestrutura do M07 · 22 dez. 2026

**Último ponto.** [AET-190](../../tasks/190-servicos-pedidos-por-apps.md) e [AET-191](../../tasks/191-informacoes-do-proprio-pacote.md) concluídas. [AET-192](../../tasks/192-reabrir-telas-da-tarefa.md) implementada, com a prova na janela e o toque na notificação esperando a tela do Mac desbloqueada. Com ela, na ordem: Task Probe da AET-192, toque na notificação (AET-185), interruptor de todos os arquivos (AET-188), baterias do McSweepy e do Converter NOW e, depois, os demais apps. Sem janela, resta o custo de abertura da [AET-043](../../tasks/043-bench-sessao.md).

Insumos agora em [`essentials/`](../../essentials/README.md) ([AET-186](../../tasks/186-pasta-essentials.md)). A CLI de `target/release` foi recompilada e os launchers instalados abrem. Prontos: consulta do seletor com objetos e app que encerra o próprio processo ([AET-172](../../tasks/172-navegacao-local.md)). AET-135 com os critérios demonstrados, espera a M00. Fixture Flutter própria aprovada, com correção do estêncil no provedor gráfico ([AET-050](../../tasks/050-flutter-apk-release.md)). Espera o mantenedor: o toque e a permissão do banner ([AET-185](../../tasks/185-notificacoes-macos.md)). Prova da janela coberta aprovada com controle ([AET-149](../../tasks/149-confinamento-hospedado.md)) e perfil de admissão documentado ([AET-062](../../tasks/062-admissao-apks-terceiros.md#perfil-admitido)). Cliques e abertura medidos com o Mac parado ([AET-137](../../tasks/137-gestos.md), [AET-043](../../tasks/043-bench-sessao.md)). Clique depois de repouso e conferência paralela dos arquivos entregues. Buffers mapeados entre quadros, com menos CPU e a mesma latência. Pendente: `graphics-mapper.sh` no Android de referência. Mapa de fontes compartilhado e fontes conferidas no primeiro uso, com a abertura cerca de 110 ms mais rápida. Próximo: DEX do classpath e inicialização estática do framework até o attach e o ícone no Finder da 062. Depois, os 14 aplicativos. Com o M07 encerrado, começa a campanha Google ([AET-187](../../tasks/187-ecossistema-google.md)), pelo levantamento e pelo plano.

## Retomada da AET-172 · lote 9, build 118 · 22 dez. 2026

M07 com 4 de 14 aplicativos em Perfect. Salvar arquivo voltou a funcionar nos apps que abrem só para escrita, o gráfico do Calculator++ desenha e o temporizador do Fossify Clock publica a notificação para o launcher. Próximo: ver o banner no Mac pelo launcher instalado ([AET-185](../../tasks/185-notificacoes-macos.md)), registrar `Process.sendSignal`, repetir a exportação do Converter NOW, completar as baterias de Converter NOW, McSweepy, Fossify Clock, Clock You, Calendar e Calculator++, e planejar o armazenamento compartilhado de Markor, Gallery e File Manager. O instalador espera o runtime relocável ([AET-184](../../tasks/184-instalador-publico.md)). Detalhes na [sétima parte da AET-172](../../tasks/172-navegacao-local.md#sétima-parte--build-118).

## Retomada da AET-172 · lote 9, build 117 · 22 dez. 2026

M07 exige agora 14 aplicativos com Perfect, 4 prontos. Currencies vai para o M11 e Music Player para o M08. Converter NOW e McSweepy passam nos percursos e faltam os demais itens da bateria. Em aberto: ver o gráfico do Calculator++ no app, [notificações no Mac](../../tasks/185-notificacoes-macos.md) (Fossify Clock, Clock You, Calendar), impressão (Notes) e armazenamento compartilhado (Markor, Gallery, File Manager). File Manager encerra ao pedir `MANAGE_ALL_FILES_ACCESS_PERMISSION` (activity-2c7a42f68ceac164c3b33bacd7e92d38). O [instalador público](../../tasks/184-instalador-publico.md) espera o runtime relocável. Detalhes na [sexta parte da AET-172](../../tasks/172-navegacao-local.md#sexta-parte--build-117).

## Retomada da AET-172 · lote 9, build 116 · 22 dez. 2026

Quatro aplicativos com Perfect no QuickCore: Calculator, CalcYou, Unitto e OpenCalculator ([selos](../../tasks/154-catalogo-de-compatibilidade.md#selos-no-quickcore)). Faltam 14 dos 18. O que cada um dos outros espera está na [quinta parte da AET-172](../../tasks/172-navegacao-local.md#quinta-parte--build-116). Quase tudo depende de juntar na main as branches da AET-182 (permissões) e da AET-183 (Flutter e superfícies), decisão do mantenedor. As duas ainda não foram testadas em conjunto com este build. Próximo sem depender delas: planejar o armazenamento compartilhado de Markor, File Manager e Gallery. Refazer `libaether_runtime_visual.so` com `src/subsystems/android/runtime/native/build.sh visual` em cada worktree que receber o build 115 ou posterior. Reproduzir com `python3 tasks/evidencias/172/app_flow.py <aether de auditoria> <apk> <roteiro> <saída>`.

## Ponto de retomada

21/12 · [AET-043](../../tasks/043-bench-sessao.md) sobre a82fdd26. O supervisor preserva a exceção completa já gravada quando a janela desconecta. Teste negativo para linha parcial. As séries anteriores separam 18 recusas de domínio, uma queda do Notes após entrada de teclado e duas ocorrências de prioridade em outras sessões. Retomar por causa e por execução, sem alterar a autorização de threads. Investigar os 39 ms de serviços no Markor na próxima série controlada.

21/12 · [AET-043](../../tasks/043-bench-sessao.md) em paralelo à AET-172, build 109 local. Diagnóstico de causa Java no bench coberto em testes unitários. Na série exploratória anterior, separar a exceção do Notes 109 das recusas de domínio também vistas no CalcYou. Reproduzir com evidência completa em instalação descartável, sem sobreposição com os testes da AET-172. Nenhum selo alterado.

22/12 · [AET-172](../../tasks/172-navegacao-local.md#lote-8--tamanho-da-janela-e-bateria-do-notes--build-112), build 112. Bateria do Notes completa, menos imprimir (WebView). `app_flow.py` agora mede a latência de entrada e aceita `blur MS` e `stretch W H`. Próximo: `com.android.sdkext` para o OpenCalculator, armazenamento compartilhado, provedor de mídia, INTERNET do Currencies e a bateria dos demais apps.

22/12 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-7--build-111), build 111. Compartilhar texto, abrir e salvar documentos, diálogos empilhados e atalhos sem launcher. Próximo: bateria completa do Notes, depois `com.android.sdkext` para o OpenCalculator, armazenamento compartilhado, provedor de mídia e INTERNET do Currencies. Reproduzir com `app_flow.py --open --save --again` e os roteiros de `tasks/evidencias/172/`.

22/12 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-6--build-110), build 110. Edição de texto, copiar e colar e rolagem no Notes. Arrastar um marcador ainda derruba o app. Próximo: superfícies filhas de apps (lupa e `SurfaceView`), em conjunto com a ponte GLES da AET-183, e o restante da bateria do Notes. Reproduzir com `app_flow.py` e os roteiros de `tasks/evidencias/172/`.

21/12 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-5--build-109), build 109. Gallery, Calendar, Clock You e File Manager também abrem. A tecla física e a prioridade reduzida do host não derrubam mais os apps. Esta frente cuida de todos os apps do M07 até Perfect, com a [bateria completa](../../tasks/154-catalogo-de-compatibilidade.md). Uma sessão paralela, em worktree próprio, cuida das demais tarefas do marco, e outra, do app de configurações. Próximo: baterias de Notes, Currencies e calculadoras, armazenamento compartilhado do File Manager, provedor de mídia do Gallery, `com.android.sdkext` para o OpenCalculator e a ponte gráfica do Flutter. Reproduzir com `python3 tasks/evidencias/172/cohort_open.py <aether> <apk>...` e `app_flow.py`.

21/12 · [AET-172](../../tasks/172-navegacao-local.md#resultado-do-lote-3--build-107), build 107. Idioma ao vivo, diálogos antecipados, metadados tipados, ServiceInfo e GET_system/GET_secure. Meta autorizada: os dez da coorte e os sete extras até Perfect. Próximos contratos, por alcance: `jobscheduler` (Unitto, Calendar), canais de notificação (Clock You), `libandroid.so` e extração de bibliotecas (Flutter), handoff do Markor, negação do Calculator++, prioridade do Gallery e SdkExtensions no boot classpath, que 14 APKs citam. Depois, fluxos por app com `tasks/evidencias/172/app_flow.py`. Os testes esperam o Mac ficar sem uso.

**21/12/2026 · Critério adicional do M07 sobre 09d2f411.** Exigir [18 pacotes distintos com Perfect no QuickCore](../roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local) além das tarefas e validações. A lista de trabalho da AET-172 soma 16 se Clock for o Fossify Clock da vaga 7. Aos dez da coorte somam-se Markor, Gallery, File Manager, OpenCalculator, Calendar e Music Player. Confirmar os IDs e completar a lista antes do lote. Candidaturas não contam como aceites. Preservar o trabalho em curso da AET-172.

21/12 · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md). Dez trocas aprovadas e aplicadas às [coortes](../roadmap/coortes-pos-m06.md). Notes é o cliente de edição do M07 e AnySoftKeyboard entra no M10. Manter os [controles](../roadmap/controles-regressao-coortes.md) separados. As métricas do build 106 são estáticas. A seleção não concede autorização nem aceite funcional.

21/12 · [AET-172](../../tasks/172-navegacao-local.md#resultado-de-21122026), sobre o build 106. Providers múltiplos, prova de bibliotecas opcionais, filtros do launcher e encerramento imediato na queda do app. Próximos contratos, por alcance: metadados de Application em getApplicationInfo (Markor, Gallery), GET_system no provider de Settings (File Manager, Clock), SdkExtensions no boot classpath (OpenCalculator) e a causa do NullPointerException do Calendar. Obter os APKs da coorte do M07 que faltam. Reproduzir com `python3 tasks/evidencias/172/cohort_open.py target/release/aether <apk>...`.

Build 106 · [AET-077](../../tasks/077-tipos-e-instalador-macos.md) antecipou a abertura de APK no Aether Installer independente. Associação confirmada. Restam arraste manual e validação do fluxo completo. A associação .aet permanece no M09.

21/12 · [AET-172](../../tasks/172-navegacao-local.md#fechamento-com-a-janela-coberta--plano-de-21122026), sobre o build 105. A perda de conexão ao fechar o Notes vinha da janela coberta por outra. Corrigida e reproduzida antes e depois. `list apps` dá precedência à pasta .aet. Próximos: ações do painel Aether Crash com falha real, clique físico no Dock, fechamento coberto com painel modal e troca de Activity, e as duas falhas intermitentes da suíte local em paralelo (package_cache e authority). Reproduzir com `python3 tasks/evidencias/172/covered_session.py target/release/aether target/compat/org.fossify.notes.apk`.

Build 104 · QuickCore abriu Notes 13 fora do catálogo. Uma sessão apresentou 34 quadros e encerrou normalmente. Outras perderam a conexão no encerramento. Abertura demonstrada, estabilidade pendente. Investigar encerramento do apresentador com quadros pendentes em activity-53421747f514e682e479b824f451f90d (41 apresentados, três em fila, EOF). Conferir também a precedência do inventário antigo sobre .aet em list apps e validar ações do painel Aether Crash. Launchers assinados do Notes e Calculator atualizados sem substituir dados. M00 reservada ao encerramento.

21/12 · [AET-062](../../tasks/062-admissao-apks-terceiros.md) · Notes passou no vínculo inicial pelo alias singleTask. 8/8 controles inativos. Seguir com a identidade do volume na instalação comum e o transporte ao worker. Não confundir a verificação inativa com execução.

21/12 · **M07, build 103**. [Inventário](../../tasks/074-instalacao-aet.md) tolera recibos incompletos e [consulta dirigida](../../tasks/076-execucao-instalada.md) separa manifesto inválido de admissão pendente. O Notes possui registro anterior no workspace mesmo com HOME temporário. Conservar esse estado nas provas da AET-062. [LaunchServices](../../tasks/079-launcher-macos.md) restaurou a mesma janela de teste pelo launcher e confirmou encerramento diferido. Seguem pendentes o clique físico na Calculator atualizada e a prova operacional de identidade.

21/12 · **M07, build 102**. [AET-079](../../tasks/079-launcher-macos.md) trata reabertura e encerramento via pipe da sessão. O launcher instalado da Calculator foi trocado atomicamente após comparar o anterior com o original gerado, sem encerrar o processo do mantenedor. O processo antigo mantém seu código até sair. Provar o ciclo real com cálculo quando a sessão pessoal estiver livre. [AET-076](../../tasks/076-execucao-instalada.md) resolve e abre a pasta gerenciada. [AET-172](../../tasks/172-navegacao-local.md) iniciou pelo Notes, bloqueado antes do vínculo por admissão. Prosseguir pelo contrato de primeira utilização na AET-062, sem ampliar autorização. Não excluir runtime com dados de usuário. Sob carga baixa de bateria evitar bateria funcional longa.

21/12 · **M07 é o marco atual**. O [ADR 092](../decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) distribui integralmente as 22 tarefas da antiga base pelos [dez marcos](../roadmap/decomposicao-169.md#distribuição-da-infraestrutura). Consultar [MARCOS](../../MARCOS.md). Priorizar restauração e encerramento do Dock na AET-079, admissão na AET-062 e navegação na AET-172. AET-169 continua em C, com integração incremental e aceite final no M16. As referências abaixo à campanha separada documentam o histórico.

## Histórico de retomadas

21/12 · **main, build 101**. [AET-062](../../tasks/evidencias/062/cli-isolada-e-launcher.md) antecipa o volume privado para pacotes admitidos e recupera a ausência na abertura. Cinco ícones e bundles verificados. Executável de launcher da Calculator e revogação exercitados. Restam a confirmação visual do Dock, Finder, atualização de bundles antigos e troca de regime. Em Mac de 8 GB, monitorar disco, bateria e swap antes de builds, um build por vez e sem incremental sob pressão. AET-169 continua em C.

21/12 · **main, M07 e base compartilhada, build 100**. A [prova de origem](../../tasks/evidencias/062/cli-isolada-e-launcher.md) corrigiu o primeiro run QuickCore. Instalação e abertura distintas, cinco APKs armazenados em laboratório. Calculator abriu e reabriu. Política do Dock confirmada no processo, ativação pelo Finder ainda pendente. AET-062 não concede execução geral. Priorizar validação do launcher, perfis e mudança de regime sem misturar Settings. AET-169 continua em C. Portal publicado, issues, marcos e quadro reconciliados. Context Mode recuperado após falta de espaço, 2725/2725 arquivos elegíveis na revisão 92bb1fae.

21/12 · **ADR 092 e 093, build 99**. Base compartilhada e M07 em paralelo. [Decomposição](../roadmap/decomposicao-169.md) e [coortes](../roadmap/coortes-pos-m06.md). [Instalação](../../tasks/evidencias/062/cli-isolada-e-launcher.md) independente de Android 5/5. Próximo controle em ambiente isolado, primeiro run admitido pelo launcher e encerramento do Dock. Sem trocar o volume pessoal do mantenedor. [Calculator](../../tasks/evidencias/169/controles-calculator.md) mais 5/5 retornos. Entrega externa manual, idioma persistente e demais preferências seguem sem aceite. AET-169 C segue aberta. Preservar a política de execução e avançar Gate 10 por consumidor. Acompanhar espaço livre antes de compilar.

21/12 · **AET-169 C, build 98**. [Idioma](../../tasks/evidencias/169/idiomas-calculator.md) integrado para a próxima abertura. [Controles](../../tasks/evidencias/169/controles-calculator.md) GitHub e Contributors voltaram a 15. Agora 13 retornos duplos mais o retorno de GitHub. Com desktop livre por 60 s coletar --back language issues reddit telegram privacy e inspecionar cada recibo. Não interferir com a digitação do mantenedor. Persistência somente em volume de teste. Pendentes entrega web manual, preferências, compartilhamento, contatos e equivalência.

21/12 · **C, build 98**. [G12.4bn](../../tasks/evidencias/169/vinculo-g12.md). Doze voltas duplas com 15, widget aberto, aviso nativo e resolução do GitHub no Mac. Falta entrega externa manual, Idioma por aplicativo, controles internos e equivalência. Ligar o parser de localeConfig à autoridade e repetir Clippy com keystore. Preservar o bloqueio de abertura externa na automação.

21/12 · **Falhas do Core no M06 da build 96** (branch `quickcore/aet-169-fmt`). Hash revisado dos pacotes renovado com releitura dos APKs. Testes ignorados do perfil padrão em zero. `v6-temporary`: [três defeitos corrigidos](../../tasks/evidencias/130/espera-artd.md), a espera ociosa do `artd`, o futex em página privada de arquivo e o encerramento da instalação no meio da gravação do usuário. Cinco pares reais: pausa mediana de 3,76 s para 0,073 s e instalação de 7,75 s para 0,81 s, sem falha fatal. Em sessão rastreada, os `futex` do `artd` caíram de 1.775.372 para 48. Aberto: M00 e M06. Decisão do mantenedor pendente: [nice 10 na própria thread](../../tasks/evidencias/169/prioridade-thread.md), que mantém `v6-input` reprovado. A referência Android 15 já confirmou 1, 9, 10, 13, 16 e 19 com volta a 0, e 10 → −2. As provas diretas do ART (`managed-probes.py` e as demais que usam `driver()`) deixaram de recompilar `target/release/aether` sem `keystore`. **Integrado à main em 22/12**, pela auditoria do M07.


21/12 · **G12.4 e G10.3**. [Navegação 3/3 e GitHub 0/2](../../tasks/evidencias/169/vinculo-g12.md#g124--calculator-navegação-e-github-2112). Confirmados VIEW com StringUri recusado por vaga privada e NPE em Toast.show. Próximos contratos independentes são resolução de abertura externa sob autorização e INotificationManager.enqueueTextToast sob demanda. Não confundir o binário de auditoria com o release 97. [Prompt portátil](prompt-continuacao.md).

21/12 · **AET-169 C, após o bench**. [Resultado](../../tasks/evidencias/043/cli.md#comparação-intercalada-da-calculator-no-quickcore). Dez aberturas válidas, +7,4% na mediana sob Warning, repetir sob Normal. Diagnósticos de URI e callbacks testados localmente após o release 97. Próxima coleta com build de auditoria atualizado, sem concorrer com digitação. Separar consulta de resolução, startActivity e ação interna ao clicar GitHub. Em S registrar campo de completion que recusou a transação. [Prompt portátil](prompt-continuacao.md).

21/12 · **AET-169 C, build 97**. [Prompt portátil](prompt-continuacao.md). [G11.18](../../tasks/evidencias/169/hibrido-g11.md#g1118--descritores-do-worker-art-sob-launchd-2112) removeu EMFILE nos casos observados com soft 256. Counter H/Q e Calculator Q apresentados. Em S repetir Counter (descarte Metal) e investigar Calculator (scene_wire.rs, read_completion, rejeição antes do timeout). Preservar o lote com falhas. Próximos passos em [G12.4, navegação interna](../../tasks/evidencias/169/vinculo-g12.md#navegação-interna-e-links-externos-2112). Não há aceite Perfect.

21/12 · **Build 96, Studio e dashboard integrados (09:10)**. A branch `interfaces/studio` entra na `quickcore/aet-169` como 0.11.0+96, sem mudança de comportamento no runtime. Decisão do mantenedor: integrar aqui, e não na `main`, porque o ADR 085 exige as validações antes. M00 **não aprovada**: 776 de 776 executados passaram, com 20 ignorados entre os 796 planejados. M06 **não aprovado**, 41 de 46: hash do inventário desatualizado desde `1e6d8645`, nice 10 recusado no Input e instalação temporária intermitente. Próximo no Core: essas três falhas. Os testes ignorados do perfil padrão chegaram a zero, sem ADR, e falta repetir a M00. [M00](../../tasks/161-aether-studio.md#m00-de-21122026) · [M06](../../tasks/161-aether-studio.md#m06-de-21122026) · [Entrega](../../tasks/evidencias/043/cli.md#build-96)

21/12 · **AET146/157 cinco pares C aprovados (08:08)**. 080559.BoZNapFw lote fixado 20261221-110559-4c22d3a817 1/1, app30210 42/fatal0/drain/Binder1509, JNI/Debug/EntropyMixer iguais. Import hosted2 080558. Replay 080731.hbQJhkDE antigo 9/42, 3ihnRDYX novo14/42 CPU e energia, cinco before_stop (installd/vold/provider/gatekeeper/keystore), negativo djRNpqbp antigo sem par. Provider APEX CPU214,954ms/footprint máximo observado17,122MB, demais menores, sem causalidade. Disco ~2.1M KiB; avaliar liberação somente de caches rustc incrementais gerados nesta campanha para desbloquear prova Android AVD, não tocar insumos/lotes/binários/volume.

21/12 · **AET146/157 cobertura cinco workers planejada (08:06)**. [Plano](../../tasks/evidencias/146/memoria-build90.md#recorte-c-de-2112--cobertura-no-término-explícito-de-cinco-workers-planejamento) 080508.bmRxIarP own normal 42/9 pares, installd/vold/provider/gatekeeper/keystore só start antes de terminate explícito. Reusar activation_event antes dos cinco terminate, marcas role.before_stop já aceitas; repetir próprio JNI com Debug/entropia, verificar 14 pares e PID/encarnação/status sem inferir CPU de auxiliares. Python só, não novo volume, disco ~2GiB abaixo reserva AVD/G.

21/12 · **G11.17a storaged C dirigido concluído (08:04)**. 080238.ULLk7AGa AET170 restored lote fixado 20261221-110238-47750081a5 1/1 app29655, 43/fatal0/custódia e oráculo restore, storaged29633/managed29643 offer806907us/first code1 após7965708us. 080333.psUpJorw par vivo8094763666ns/CPU3438333ns/energia11745565nJ/0 wakeups/1 pagein/leitura16KiB/footprint máximo observado1819080B/1 thread, vida8120970625ns; 080332 replay antigo delta ausente, negativos080347 exit1 para falta de par e FAILED. Primeiro marcador incompatível 110142… e replay group080314 preservados, produtor corrigido para `storaged.before_stop` e replay limitado aos registros worker, CHECK intacto. AET146/170 docs. Disco2,103,432 KiB, AVD abaixo reserva, escala/visual indisponíveis. Próximo mapa de cobertura das amostras 42/43 workers e pontos de retirada elegíveis em AET146/157, sem criar executor ou alterar ciclo.

21/12 · **G11.17a primeira captura FAILED (08:03)**. 080142.fdZdPKhX lote 20261221-110142-ee2ef48cbf runtime exit0/own reset restaurado, storaged PID29489, offer1145143us e first code1 pelo managed29499 após10279783us, start e before_stop pares vivos. Oráculo `activation-report.py:86` recusou `worker.storaged.before_stop` (só aceita started/before_cleanup/reaped), lote preservado reprovado. Corrigir marca no produtor para `storaged.before_stop` como `manager.before_stop` já usado, `worker_inventory.group` liga sample por PID dentro da vida; não alterar CHECK. Repetir mesma fixture restored --first-use.

21/12 · **G11.17a/AET146 storaged existente planejado (08:02)**. [Plano](../../tasks/evidencias/169/hibrido-g11.md#g1117a--medida-do-storaged-existente-no-restore-planejamento-2112) inspeção AET170 restored 20261221-072949-b22a6b141a: apenas start sample, saída já ocorrida no cleanup; CPU/delta indisponíveis, vida ~7.512 s, footprint inicial81992B. Adicionar amostra antes terminate só restore (flag trace existente); repetir `historical_worker --case restored --first-use` own m05-close-b, analisar 43 vidas e oferta/primeiro onUserStarted, custo observado do worker. Sem mudar oferta, autorização, novo volume ou AVD/D/M00.

21/12 · **AET169 G11.17 entropia C concluído (08:00)**. [Resultado](../../tasks/evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano) own 075737.AoqUiVAx lote fixado 20261221-105738-9971818b80 1/1, managed28762/app28774, EntropyMixer 0 erro leitura/2 seed updates/write EACCES, 42/fatal0/drain/Binder1500, JNI5537/5478/app2644 e Debug false preservados. Unit1/1 075602, novo caso local 075843.9ryl9nkZ, entropy.txt original075639, runner NDK3915cea… compilado, AVD não executado. Clippy ambos/release e locks3/40/hosted2 075846–075915 exit0. Auditoria IStoraged código1/2/3 source075917, oferta normal exige stop/perf/medida. Disco2,330,900 KiB, AVD e escala bloqueados. Próximo recorte independente investigar medida real do storaged existente (restore próprio) e fase de vida, sem ofertar novas capacidades.

21/12 · **AET169 G11.17/AET168 planejado (07:53)**. [Auditoria](../../tasks/evidencias/169/hibrido-g11.md#g1117--reconectores-e-metadados-dos-dispositivos-virtuais-2112-investigação-e-plano) 074916 5 own completos/fatal0: storaged5–8 por segundo, câmera67–71 ausências, restore1 start/0 retry sem contador. R1 074851 confirma retry e contratos adicionais storaged/CameraManager; propriedade camera existente Visual, não mudar referência. EntropyMixer erro real de fstat EBADF após open do virtual urandom, IoBridge r1 075226 e Linux v6.6 metadata/major1 minor3/9 075226/075243. Implementar metadata de dois dispositivos virtuais read-only em descriptors/fstat/fstatat/access/readlink, novo caso diferencial sem alterar entropy.txt, controle local e own R6b zero erro leitura/recusa escrita preservada. Não iniciar AVD/M00/D.

21/12 · **AET-147 ordem/Debug painel concluído (07:47)**. [Resultado](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--ordem-process-e-resultado-debug-próprio-no-painel-planejamento) 28+15/3 ignorados 074648, Clippy074650/release074651, cinco reais 074653/074654 exit0. Candidato54dbdb6785: Process7, Debug8388608 KiB/own false/PSS ausente/comparação1, baseline Debug e I4 e JNI original distinguem ausências, E4 preservado. Primeiro Clippy 074615 FAILED if aninhado corrigido após lote. Próximo recorte independente AET169/AET168: auditoria atual de retry storaged/camera e EntropyMixer a partir de logs próprios, fonte r1 e política, não oferecer capacidades sem prova. Disco ~3GB abaixo reserva AVD, visual bloqueado.

21/12 · **AET-156 Debug C concluído (07:44)**. [Resultado](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--debuggetmeminfo-e-getmemoryinfo-originais-planejamento) 074227.BlJJfQRd lote 20261221-104228-54dbdb6785 aprovado 1/1, 5537/5478/59 repetidas, 2118 removidas, app2644/0, Process7 ordem preservada, Debug array26/8388608 KiB/short control e getMemoryInfo false/zeros não preenchidos igual baseline 20057fefd4; 42/fatal0/drain/Binder1510. ELF80ac12b6… 775288 bytes RX3d370/3fb20 RELRO7c000..84000, static24/0/0/56 fracos, legacy dcba… byte-exato, parser6/6. Clippy/release e locks3/40/hosted2 074313–074347 exit0. AET146 limitação smaps registrada. AET147 opcional ordem/Debug planejado antes do trabalho, próximo implementar sem boot. Visual/D–G/M00 e escala seguem bloqueados.

21/12 · **AET-156 Debug candidato positivo (07:43)**. 074227.BlJJfQRd lote fixado 20261221-104228-54dbdb6785 1/1, managed26822/app26836, 5537/5478/59, 2118 removidas/1076 contextos, 7 Process na ordem, Debug total8388608/26/array curto rejeitado/own_ok false e zeros não preenchidos idênticos à baseline, 42/fatal0/drain/8 SDK e Binder1510. Static24 0/0/56 fracos, legacy dcba… reproduzido, Clippy diagnóstico/default passaram. Aguardar release/locks finais. AET147 [novo plano](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--ordem-process-e-resultado-debug-próprio-no-painel-planejamento) campos novos com ausência explícita, sem tratar PSS false como medida.

21/12 · **AET-156 Debug remoção em validação (07:42)**. Baseline own 20261221-103901-20057fefd4 aprovada e fixada. Removidas duas TUs e registrars exatos só canonical_runtime, preservado BatteryStats/LowMemDetector/OomConnection e Debug BPF override. Parser6/6 074104.0oGa67NZ, pin zero recusado 074104.dR1WQj0Y, pin candidato 80ac12b6… reproduzido 074123.kOQDGNM1, ELF readelf 074131.IHuprO22 775288 bytes RX3d370+3fb20 RELRO7c000..84000 e libmeminfo/libmemtrack retidos, loja/catálogo 074202. Aguardar static/legacy/Clippy/own JNI, compara Debug próprio com baseline e ausência dos dois contextos servers. Limitação smaps na AET146. Sem D/M00/AVD.

21/12 · **AET-156 Debug baseline própria aprovada (07:39)**. 073901.K4sCpYsq lote fixado 20261221-103901-20057fefd4 1/1, managed25666/app25684, 5539/5478/61, 42/fatal0/drain/Binder1519; Debug.getMemInfo26 total8388608 KiB e short rejeitado, getMemoryInfo PID próprio false/zeros (não medição de PSS). R1 libmeminfo 073934.Kg8eqo9p:25–27 usa /proc/PID/smaps não implementado no próprio alias, registrar limitação AET146. DEX885eabb… direct/visual e demais idênticos, parser5/5/Clippy. Agora implementar retirada só das duas cópias/registrars Debug e comparar contra baseline fixada, preservar getGpuTotalUsageKb. Disco3,070,752 KiB.

21/12 · **AET-156 Debug originais planejados (07:37)**. [Plano](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--debuggetmeminfo-e-getmemoryinfo-originais-planejamento) r1 Debug.cpp 073559/Java073713, tar 073648 dois trechos byte-exatos e mesmo libmeminfo/libmemtrack pin/import 073600/073614. getGpuTotalUsageKb é adaptação real e fica. Preparar instrumentação apenas própria JNI LAB, medir baseline getMemInfo26/array curto e getMemoryInfo PID próprio antes do drain, depois remover exatamente duas unidades/registrars canônicos após evidência. Disco ~3.07M KiB, não iniciar visual/AVD/M00.

21/12 · **AET-156 I4 launcher explícito C concluído (07:34)**. [Resultado](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--i4-ordem-explícita-do-launcher-e-namespaces-planejamento) 073201.Aar4KzRT lote fixado 20261221-103201-ee2bb67d63 1/1: managed24791/app24803, system ns/caller boot confirmados no log, sete Process dentro/depois OnLoad mesmo thread, 5539/5478/61 repetições/56 multi (2116 removidas, −7 vs último), app2644 idêntico, 42/fatal0/drain/8 SDK/Binder1515. Legacy 073323.YBfujBlX 20261221-103323-15bccb4a55 3/3 queue/Binder/resources, fixado. Clippy/release default/keystore e locks3/40/hosted2 073357–073418 exit0. Visual, negativos integrados, I4 restantes Debug/adaptações e I5–I6 abertos. Disco 3,075,584 KiB, não reiniciar AVD/M00. Próximo recorte independente: investigar cópias internas Debug/HWUI e funções ainda compiladas, distinguir adaptações necessárias e código não chamado, consolidar sem novo boot indiscriminado.

21/12 · **AET-156 I4 launcher em validação (07:32)**. Pins anteriores no store 072826.p9OKnUrK, runtime 890d4424… (RX9b8+2c8 RELRO0..4000 072944), launcher canônico ca1fec28… (ARM64 PIE/16KiB 073115.IE184RQ9), process normal9a517… e launcher antigo e709300b… reproduzidos byte-exato 073024. DEX generic99d04b… direct/visual d83cfc… (client/worker/app antigos idênticos), novos store073136.Y7drPFgq. Parser4/4 073115, Clippy diagnóstico/default 073115/073119, static 073136.dKjhFwPO, perfil3/3 073141.Qld5FQsZ. `--jni-startreg-control` agora exige sete Process originais dentro do OnLoad e override depois do retorno no mesmo fio; lote próprio 073201.Aar4KzRT 20261221-103201-ee2bb67d63 em andamento. Primeira tentativa de chamar scripts sem sh teve exit126 072925.*, repetidos com sh sem mudar permissões. Aguardar final, agrupar falhas; disco 3,091,204 KiB. Não iniciar AVD/D/M00.

21/12 · **AET-156 I4 ordem launcher planejada (07:28)**. [Plano](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--i4-ordem-explícita-do-launcher-e-namespaces-planejamento) relectura libcore r1 072711.DK7egq8R, load0 exige fromClass; preflight por método Java da mesma classe boot antes de Process, launcher canônico separado, retirar resolvedor manual só AETHER_START_REG, manter Debug dentro runtime. Guardar pins anteriores, validar ABI/NDK/DEX/Clippy e own JNI. Sem mudança de namespaces/política; visual/M00 pendentes.

21/12 · **AET-147 painel JNI dirigido concluído (07:25)**. [Resultado](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--tentativas-de-registro-jni-no-painel-planejamento) 27+15 testes/3 ignorados 072453, Clippy072456/release072457; baseline 072459, candidato final 072500.3tgSbY3S 5546/5478, 2109 a menos/1074 contextos; candidato anterior m4hChtpY 5557/2098 retiradas e lote exit1, captura FAILED 1ufhM5cL sem métrica, E4 CkkPHQW6 preservado. S3/S4 restantes aguardam D–G e demais recursos. Disco 3,259,904 KiB, AVD abaixo reserva; visual sem host desbloqueado. Próximo investigar frentes independentes por contrato, sem remover adaptações JNI sem prova.

21/12 · **AET-156 recorte residual C concluído (07:22)**. [Resultado](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--registrars-process-e-overlayproperties-restantes-planejamento) 072042.wMNH6mtg lote fixado 20261221-102042-ad8c15c849 1/1, managed5546/5478/68 repetidas/56 multi-contextos, app2644/0 repetidas, 2109 tentativas e 1074 contextos servers retirados, diferença exata de 11 em relação ao candidato anterior. 42/fatal0/drain/8 SDK/Binder1514. Primeira coleta malformed FAILED preservada. Clippy keystore072110, release keystore/default072115/072134; locks3/40 e hosted2 072221, exit0. Ainda 58 métodos repetidos em 68 tentativas, adaptar finalizadores/overlays só com prova visual. AET147 independente leitura JNI em implementação; não iniciar AVD/M00/D.

21/12 · **AET-147 leitura JNI independente planejada (07:21)**. [Plano](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--tentativas-de-registro-jni-no-painel-planejamento) baseline/candidatos AET-156 no painel, reutilizar E4, validar inventário e comparação aprovada, identificar tentativa/contexto e fonte, sem inferir dono/tempo. Implementar enquanto a coleta residual AET-156 repete; validar localmente sem boot adicional.

21/12 · **AET-156 registro residual em validação (07:20)**. Artefato a7ab937f… fixado e reproduzido, readelf 071654.T91FhkZw RX3eef0+417d0 RELRO80000..88000, store 071720.zhPMcmwi, Clippy diagnóstico/default 071720/071724, oráculo estático 071727.S1eXlj0G, legacy audio-policy 071733.p5bccxrI, todos exit0. Próprio 071936.TFT0DTV4 lote 20261221-101936-f698368ed4 FAILED: oito SDK/42/drain/fatal0 e Binder1512, mas activity-probe.stderr:2262 juntou prefixo scheduler e timestamp ART de retorno JNI_OnLoad. Preservar falha e repetir captura com o parser estrito, sem aceitar linha corrompida.

21/12 · **AET-156 11 originais residuais em implementação (07:16)**. [Plano](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--registrars-process-e-overlayproperties-restantes-planejamento) somente Process cinco funções originais e seis OverlayProperties numa chamada, fonte android_util_Process.cpp r1 e nm 071525.ZhzT7qwP prova símbolos importados/definidos; manter 7 Process de adaptação reaplicados após startReg e demais overrides/display. Alterados register_audio_policy.cpp/display_device.cpp apenas macro canonical e comparação exige retirada dos 11 e preserva getFreeMemory/getTotalMemory/Zygote/Pullers. Parser3/3 071627, primeira recusa pin zero 071627.30TGqKo7 gerou a7ab937f… lock novo nome canonical-owners atualizado, reprodução 071646.Z29XPqJt em andamento. Depois readelf, catálogo novo (sem remover anterior), store, clippy/static/legacy áudio byte-a-byte e prova própria --jni-startreg-control. Baseline 7655/5478, última 5557/5478, alvo onze tentativas a menos se mesma dinâmica. Não reiniciar AVD nem M00.

21/12 · **AET-156 recorte C final consolidado (07:12)**. [Resultado](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento) canonical b56c42c… original images mantidas, own 20261221-100719-6de1441a80 approved jni-startreg + binder, resources FAILED serial e retry próprio 20261221-101119-8975f7f7e7 1/1 com projeção exata do store, fonte b8bc intacta; queue anterior aprovado. 2098 tentativas repetidas removidas, 7655→5557, únicos5478/2644, 79 repetidas/67 múltiplos contextos, 15 OnLoad/42/fatal0/drain. Clippy keystore071200, release default071204.HGg7ik8w/keystore071204.MrLCYGtP; locks3/40/hosted2 071204/071223, artefatos finais store071223.bdmee9hz. Próximo recorte investigação das 69 tentativas repetidas por método/contexto, distinguir overrides e candidatos redundantes antes de implementar. Disco 3,290,036 KiB, visual/D/M00 aguardam disponibilidade/aprovação.

21/12 · **AET-156 retirada canônica e controles locais aprovados (07:12)**. Lote 20261221-100719-6de1441a80 070719 2/3: jni-startreg próprio app19639/managed19616, 7655→5557 tentativas (2098 removidas), métodos managed5478/app2644 idênticos, 79 repetições/67 múltiplos contextos/15 OnLoad, 1063 removidos do contexto servers, overrides retidos, 42/fatal0/drain/Binder1498; Binder legado pin 2979… passou. Asset-manager-hosted falhou antes do Java por serial b8bc8a73… vs c1a111f9…; store continha pin exato. Novo lock framework_properties em src e projeção clone apenas legado no runner, testes2/2 071106, Clippy diagnóstico/default 071106/071108; retry 071119.Ld9L9n9C 1/1 lote 20261221-101119-8975f7f7e7, XmlBlock/Resources aprovados, fonte serial b8bc… intacta. Queue anterior aprovado, legacy binder/asset ambos finalmente aprovados com evidências FAILED preservadas. Resto 69 métodos repetidos (60 binder/servers, 7 binder/fora; 25 SurfaceControl, 14 Process etc. 070812). Em andamento 071200 release/clippy keystore, lock dep-info e importação; aguardar, consolidar e commit. Próxima investigação residual por fonte/contexto, preservar overrides e etapa visual/M00 pendente.

21/12 · **AET-156 retirada canônica segunda iteração em validação (07:07)**. Primeira redução 070113.bSP4Oo9o 1/1 lote 20261221-100114-4c30a56e3d, métodos únicos managed5478/app2644 e overrides idênticos, 1180 repetições retiradas (7655→6475), contextos múltiplos1245→983 e OnLoad18→15; parser corrigido 070215 3/3 e replay. Legacy 070228 lote 20261221-100228-3b7eaef193 1/3 queue passou, binder/asset-manager recusados antes de executar (2979… vs 60cc…). Rebuild 8c5… 070350, causa __FILE__ scratch aleatório 070458, prefix-map binder apenas reproduziu 2979… exato em dois builds 070547/070550 e RX/RELRO igual ao pin histórico, pins novos e catálogo antigo preservado; artefatos anteriores no store. Tar fixado 070401 mostrou chamada adicional register_android_graphics_classes no registrador archived:192, removida só canonical_runtime; native b56c42c… fixado e reproduzido 070615, readelf 070629 RX3f3c0/41820/RELRO80000..88000. Clippy ambos 070654/070658, static070700, parser070705. Lote final 070719.cKiACl17 em andamento, espera jni-startreg e dois legacy afetados; comparar métodos únicos e overrides, redução total, 42/fatal0/drain e dois controles. Não executar M00/D/G/AVD.

21/12 · **AET-156 retirada canônica em validação dirigida (07:01)**. Native 75cc0dce… reproduzido 065725, ELF RX3f420 size41860 RELRO80000..88000 065742, store 065758.Iw9IfWmI; generic DEX 2dcab669… 065758, direct/visual be914adb… 065800/065844, client/worker/app specialization bytes iguais, antigos preservados 065617. m03 e framework-probe pins atualizados, Java modos canonical, roles estático 24 linhas 0/0 79 fracos 070036.BdVXM506, Clippy diagnóstico/default e visual-protocol 065916–065923, legacy native dcba4833… reproduzido 065933. Parser novo controle sintético 070113.R6UdKxz8 falhou KeyError ao simular contexto ausente; corrigir após lote. Prova own comparativa 070113.bSP4Oo9o, lote 20261221-100114-4c30a56e3d em andamento; aguardar. Critérios: mesmos métodos únicos managed/app que 20261221-094927-8e4e2faa11, três loaders retirados, overrides mantidos, redução repetição, oito SDK/42/fatal0/drain. Depois agrupar falhas, controle legacy queue/binder/assets próprio e docs. Sem D/M00/AVD.

21/12 · **AET-156 retirada canônica em implementação (06:57)**. [Plano](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--retirar-registros-originais-redundantes-no-perfil-canônico-planejamento) antigo ELF e DEXs colocados no store e conferidos 065617.fHADxIRB. Removidos 16 registrar calls via macro apenas canonical, três carregamentos Java e publicações m03 apenas canonical_server, role estático atualizado. Native candidato inicial 065705.EE248Bkp recusa pin zero planejada, observado 75cc0dce…, lock novo nome canonical-startreg já atualizado, reprodução 065725.prT7aaWE em andamento. Aguardar; acrescentar RX/RELRO ao catálogo sem retirar anterior; rebuild genérico/direct/visual, atualizar pins em m03, framework-probe.py e build-direct, preservar client/worker/app-specialization, validação local e lote próprio JNI --jni-inventory comparado ao 20261221-094927-8e4e2faa11 (mesmo conjunto de métodos e overrides, menos repetições e nenhum load helper canonical), static oracle/legacy form. Mudanças uncommitted, não iniciar D/AVD/M00.

21/12 · **AET-156 inventário JNI próprio aprovado (06:54)**. [Resultado](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--inventário-observado-de-tentativas-registernatives-no-art-próprio) 064927.UBPY53P5 1/1 lote fixado 20261221-094927-8e4e2faa11, app15823 2644 únicos/0 repetidos, managed7655/5478 únicos/2177 repetições/1245 métodos em múltiplos contextos; 42/fatal0/drain. Primeiro FAILED 20261221-094637-75a4d8fa2d por flag não repassada ao app, corrigido LAB próprio. Replay 065415.vQa8j7p4, parser2 e controles R6 4/shutdown6, Clippy ambos. R1 fontes 064346, contextos 064919: binder/servers1123, assets108, queue6, classloader1. 16 registrars originais em register_audio_policy além de startReg: 14 runtime + 2 libhwui @LIBHWUI (065333/065344). Próximo recorte planejar/implementar retirada de duplicação canônica preservando legado, overrides, artefatos e DEX; disco 3,338,940 KiB, AVD/visual bloqueados.

21/12 · **AET-156 oráculo estático reforçado (06:43)**. [Resultado](../../tasks/156-binder-jni-canonico.md#recorte-c-de-2112--oráculo-estático-entre-integrações-do-mesmo-papel) 4/4 controles ELF próprios 064245.WbXVrK6g, real 064246.2HIG5Fbk exit0, 28 linhas cmp idêntico 064301.cFVxYwsj, três papéis 0/0 e 79 fracos. Detecta candidatos duplicados fortes entre integrações, nome-base versionado e exclusão de outra role no resolve, insumos inválidos/ausentes. Sem alteração de runtime. Próxima frente investigar registro real JNI em roteiros próprios se houver instrumento upstream apropriado; visual/M00 pendentes.

21/12 · **AET-147 painel E4/R6c/G7.5b (06:38)**. [Resultado](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--sessões-próprias-e4-r6c-e-g75b-no-painel-planejamento) casos dirigidos por lote/geração, trace e custódia conferidos, worker metrics comum, Binder total 1508/1495/1489, 42 cada, drain219,223/260,182/213,358 ms, wire —/6/8. Suíte25+15 (3 ignorados) 063753, Clippy063755/release063707; textual real três e Q anterior 063718–063719, PTY compacta55×25 063818. Próxima frente revisar contratos AET-125/LMKD e oportunidades ainda independentes, visual e AVD aguardam pré-requisitos.

21/12 · **AET-157 importação runtime medida (06:32)**. [Resultado](../../tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--entradas-runtime-na-inicialização-do-adaptador-planejamento-2112) execução real runpy com hook apenas no teste, hosted dois locks (signed2/verified1), LAB12 caminhos, controles2/2 e ambos exit0 063214. Instrumento de exceções, boot/direção/Q3a após D. Próximo recorte independente revisar AET-125/AET-062 controles de ciclo/primeiro consumidor; disco AVD abaixo reserva e visual aguarda sessão host disponível.

21/12 · **AET-169 G7.5b próprio aprovado (06:30)**. [Resultado](../../tasks/evidencias/169/permissoes-g7.md#g75b--consulta-appops-própria-antesdepois-das-recusas-planejamento-2112) 062946.tUldTHBn 1/1 lote fixado 20261221-092946-06c426b6af, app11781, UID10009 confirmado, dois IAppOpsService1 op43/UID/pacote próprio, reply0/3, seis pares R6c e oito SDK, 42/fatal0/drain, Binder1489. Parser4/4 062941.DpBIKtqA. Fonte AppOpInfo e app_enums pinados 062817/062856, listagem recuperou nome correto após 404. Sem nova oferta. Próxima frente inventário efetivo dos caminhos runtime produção/LAB, com foco em função de origem e rota autorizada.

21/12 · **AET-144 backing anônimo interprocesso + AET-157 insumos (06:27)**. [Resultado S4/S6](../../tasks/evidencias/144/projecao-vm.md#quinto-recorte-de-2112--objeto-ro-anônimo-de-8-mib-entre-processos-planejamento) 062646.cu3wJRkt/n9oLISkM exit0, 8 MiB/16 KiB, 512 páginas compartilhadas por vista, objeto igual sobrevivente/terceiro, três recolhidos, writer retirado, sem nome. 1,158 ms cópia/0,892 ms duas aquisições, uma amostra. Cinco casos anteriores preservados. AET-157 release default/keystore 062507–062520 exit0, lock 3/40, parser2/2 (062520.Yd52859m). Ainda disco ~3,375,732 KiB abaixo AVD. Próxima frente independente inventário de caminhos runtime produção/LAB e controles locais elegíveis.

21/12 · **AET-169 R6c wire histórico aprovado (06:24)**. [Resultado](../../tasks/evidencias/169/consumidores-g10.md#r6c--parcel-das-recusas-próprias-planejamento-2112) 062349.x0f2oVWy 1/1 lote fixado 20261221-092349-07dd574dd4, PID11103, seis pares sem objetos, EX_SECURITY/EX_SECURITY/typed null, oito consultas/sete eventos, 42/fatal0, drain, Binder1495. Fontes r1 062210.gGpQ8jZ0, parser3/3 062417.Rq8qlDcr e replay 062418.eBqv70Kz. Volume próprio E4 reaberto com duas gerações documentadas, sem novo provision. G10 oferta catálogo pendente. Próxima frente independente verificar insumos produção atuais e revisar controles AET-144.

21/12 · **AET-157 E4 aprovado C dirigido (06:20)**. [Resultado](../../tasks/evidencias/157/power-denial.md#e4--drenagem-com-contador-binder-e-estado-do-app-planejamento-2112) 062005.z9HzvIJr 1/1 lote 20261221-092006-ef3c6accff, R6b reaberto já próprio, PID10700 oito consultas/sete eventos, 42/fatal0, inventory/drain/custódia, authority0 e report completo 1508 chamadas/198 chaves, app→SystemServer100/7 callbacks. Parsers 062024 ambos exit0, batch16/16. E2/E7 visual e E8 pendentes. Sem novo volume, disco 3,163,164 KiB. Próxima frente independente auditoria de dependências de produção e direção (AET-157), ou controles locais AET-144.

21/12 · **AET-157 E6 aprovado no LAB (06:15)**. [Resultado](../../tasks/evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112) repetição 061205.ClWUM50Z 1/1 lote fixado 20261221-091205-a70e6c9076, managed10160 -9 na fase AppOps, área powerctl igual, 42 recolhidos com apenas SIGKILL esperado; reabertura mesmo volume managed10221/app10242, oito consultas e sete eventos, commit/custódia, 42 recolhidos/fatal0/drain. Primeiro FAILED preservado por LMKD, nenhuma correção de causa inferida. Parser ordem 5/5 061529.NJAFigqr, replay 061530.3LVuS4OF, shutdown6/6. Próximo E4 independente com volume próprio já reaberto do lote 20261221-090948-abc82c2103 e contador Binder completo, sem novo provision; disco 3,168,932 KiB abaixo de reserva AVD.

21/12 · **AET-157 E6 interrupção seletiva/repetição (06:14)**. [Evidência](../../tasks/evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112). Primeiro lote `20261221-090615-e8cb76405d` FAILED por conexão LMKD extra anterior ao S, managed9096 morto fase AppOps e sem powerctl, cleanup adicional por erro. Reabertura do mesmo volume próprio separada `060948.bFoXC6Ty` 1/1 lote `20261221-090948-abc82c2103`, PID9288, oito consultas e drain completo, custody igual, origem FAILED preservada. Diagnóstico fonte LmkdConnection `061023.LAOPvgL7`, mensagens de erro seqpacket/LMKD em runner-diagnostics, Clippy ambos `061141`–`061152`. Repetição `061205.ClWUM50Z` lote `20261221-091205-a70e6c9076` em andamento, prepare0–2 completos, negativo compilando driver diagnostic. Aguardar e confirmar reabertura normal. Próximo E4 contador Binder completo em warm own volume, se possível aproveitar sem novo provision; seis traces históricos com contagem/drenagem falham por fatal, não aproveitar.

21/12 · **AET-157 E6 interrupção própria em validação (06:07)**. [Planejamento](../../tasks/evidencias/157/power-denial.md#e6--interrupção-viva-e-reabertura-planejamento-2112). Fontes r1 AppOps/ShutdownThread `060344.ou52CBW5`, marcador AppOps real anterior a powerctl. LAB explícito own R6b novo, S, marcador, SIGKILL no managed próprio, área powerctl comparada, sessão negativa exit1, recolhimento esperado, reabertura normal. Parser shutdown6/6 `060607.DPTXpp4P`, serviços4/4 `060608.VACn3Y6q`. Lote `060615.NcMNu1jc` `20261221-090615-e8cb76405d` em andamento; aguardar provision/prepares, negativo e replay positivo. Sem executar G/AVD (disco abaixo reserva). Próximo recorte E4 contador Binder próprio e verificação independente de drain.

21/12 · **AET-157 E6 Shell aprovado (06:02)**. [Resultado](../../tasks/evidencias/157/power-denial.md) `060106.2RYcga4Q` lote fixado `20261221-090106-37907189d4` 1/1, status0x24, área byte-idêntica, manager/authority recolhidos. ELF diagnóstico runner-diagnostics d1890ac5…, original f2cd267b… reproduzido. Lote FAILED de pin preservado, Clippy dois/perf shutdown parser. Próxima frente E6 interromper ShutdownThread próprio LAB durante fase real, sem powerctl, preservar/reabrir mesma custódia; E4 contador ainda pendente.

21/12 · **AET-125/149 recovery histórico e cache C (05:55)**. [Evidência](../../tasks/evidencias/149/recuperacao-pm.md) `054643.vnz8CxRm` 1/1 lot fixado `20261221-084643-8001520e06`, PM6653/Activity6670, backup-only autêntico → leitura original/pares confirmados, retirada42/fatal0. Implementado cache frio estrito para abertura original com ABX/codePath autenticados, Setup/QuickCore pares estritos. Testes 8/6, archived Counter leitura e status frio `055447.B6jgUgdO` 1/1, head igual e recusa sem código de abertura; Clippy/release passaram. Visual/M00 pendentes. Disco ~3.7M KiB, não iniciar AVD abaixo de reserva. Próxima frente independente AET-157 E6 propriedade sys.powerctl negativa (prova local do domínio próprio) ou revisão de E4 com traces históricos existentes.

21/12 · **AET-125/149 recovery controle próprio em execução (05:47)**. [Investigação e plano](../../tasks/evidencias/149/recuperacao-pm.md), fonte ResilientAtomicFile/Settings r1 `054238.Y0a2Ezo2`, arquivo original preservado: restrictions backup-only. Teste ignorado restrito ao lote LAB novo e APK 0c4a65d1… simula somente rename/retire dos dois registros, verifica selos, lock e packages estável. Compilação inicial `054601.xIbHLw0k` E0433 corrigida import Path. Unitários recuperação/interrupt/recusa 3/3 e Clippy ambos `054621`–`054636`. Lote own `054643.vnz8CxRm` `20261221-084643-8001520e06` em andamento, provision+prepare, stage/boot original ainda pendentes. Preservar check_replicas até resultado; se sucesso, planejar recuperação original por cache frio sem autorizar QuickCore, se falha investigar. Disk 4.1M KiB, AVD abaixo reserva, avançar local.

21/12 · **AET-169 R6b histórico SDK aprovado (05:39)**. [Resultado](../../tasks/evidencias/169/consumidores-g10.md#r6b--planejamento-de-comparação-histórica-com-o-mesmo-apk-2112) lotes fixados `20261221-083734-0c9ca5a2e1` e `20261221-083742-3622511d17`, AVD PID2150/histórico5591, 1/1 cada, oito observações iguais, retirada42/fatal0. Pinos R5 preservados, controles4+3. Próxima frente AET-125/149 recovery: manifesto preservado do Counter `053916.rNXTlTAG` mostra packages par íntegro, restrictions backup-only (1365 bytes, mode660), sem alterar artefato. Investigar fonte e matriz do store antes de qualquer recuperação.

21/12 · **AET-169 R6 SDK referência (05:34)**. [Resultado](../../tasks/evidencias/169/consumidores-g10.md#r6--fronteiras-de-consultas-sem-permissão-locationdropboxusagestats-planejamento-2112) `053343.CbBDeAQT` 1/1 lote fixado `20261221-083344-5588b4593c`, UID10207 PID2514, Location/DropBox recusas, UsageStats vazio, cinco permissões negadas e app-op3 repetidos, fatal0, AVD stop `053355.rviVVhJ6`. Próxima investigação: reaproveitar fixture histórica própria para observar a mesma fronteira no SystemServer, sem alterar as permissões/contratos e sem publicação QuickCore.

21/12 · **AET-146/147 energia V6 aprovada C (05:31)**. [Resultado](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--contador-de-energia-por-processo-darwin) R5 próprio `20261221-082848-a1415fe019` 1/1, PID3737, 42 recolhidos/fatal0; 65 amostras energy_nj e 9/42 pares, 29717586267 nJ nos intervalos. Rust3, Python5/21, dashboard22+15, Clippy três perfis, release e legacy replay. G pendente. Antes de AVD R6, reserva abaixo de 4 GiB, removidos só dois caches incrementais Rust antigos 19/12 `aether-1rzl3qqnv4dhz`/`aether-119kkzhi3t113` `053110.UCb2Wvxi`, sem volumes/lotes/artefatos de usuário. Próximo R6 SDK recusas Location/DropBox/UsageStats, fontes pinadas `053009.zXA7vh6Y`.

21/12 · **AET-146/147 energia V6 em validação C (05:30)**. [Plano](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--contador-de-energia-por-processo-darwin) C `052456.SEWyp57W` V6 tamanho464/offset336, idle delta0 e busy 116732298 nJ, child recolhido. Implementação Rust/Python transições somente, fallback V2, delta/coverage dashboard. Rust3/3, Python5/21, dashboard21+15, Clippy três perfis exit0 `052745`–`052817`; controle extra do agregado preparado e precisa rodar após lote. Legacy replay `052858.g0CJHQ7k` sem energia. Release `052830.OqLfE6Qh` exit0, R5 próprio `052847.0GRyYMLI` em andamento, lote `20261221-082848-a1415fe019`. Aguardar conclusão, replay de energia real, testar dashboard extra e consolidar. Fontes r1 para próximo R6 SDK de recusas Location/DropBox/UsageStats em coleta `053009.zXA7vh6Y`.

21/12 · **AET-169 G11.8g JNI**. [Investigação](../../tasks/evidencias/169/hibrido-g11.md#g118g--registro-jni-dependências-de-build-e-fronteira-de-kernel-2112-investigação) seis arquivos AOSP r1 pinados `052220.x5NuLVum`, build Apache-2.0, quatro métodos/4 classes JNI e operações Linux fora do perfil. Execução condicionada a identidade/grupo/isolamento AET-149. Próxima frente independente AET-146 S4, disponibilidade do contador de energia por processo Darwin V6, prova própria.

21/12 · **AET-169 G11.8f símbolos**. [Resultado](../../tasks/evidencias/169/hibrido-g11.md#g118f--candidatos-de-símbolos-dinâmicos-na-projeção-android-2112-planejamento) `052115.d8rQ74NO` exit0, parser2/2, quatro tabelas JNI/helper, 149 fortes e 3 fracos com candidato. Nenhum carregamento. Próxima investigação fontes r1 JNI/build/licença e fronteira de kernel; identidade AET-149 pendente.

21/12 · **AET-169 R5 aprovado (05:18)**. [Resultado](../../tasks/evidencias/169/consumidores-g10.md#r5--consumidor-próprio-histórico-de-consultas-sdk-sem-janela-host-planejamento-2112) `051526.imykEpjf` 1/1, lote fixado `20261221-081526-9e7a059f03`, PID1786, cinco grupos iguais ao AVD, id15/16 confirmados (textclassifier/ e overrides, tracker), resposta normal 332/obj196, 42 recolhidos, fatal0. Testes/Clippy/release, replay dez pares `051805.7YNc4dv4` e parser3/3. Nenhuma oferta QuickCore nova. Próxima investigação G11.8e dependências nativas e limites, frente independente; M07 e integração D–G pendentes.

21/12 · **AET-169 R5 correção C (05:17)**. Captura id15 confirmou LIST_config textclassifier/ com tracker; fonte DeviceConfig r1 exige também device_config_overrides/. Implementado reconhecimento estrito dos dois para ActivityProbe histórico, preservados donos e regras FD. Testes domínio1/Settings9, Clippy ambos e release keystore `051442.rraT8Nyv`–`051507.hwYBDYh8` exit0. Novo lote `051526.imykEpjf` em andamento (provision + prepares). Checker wire dez pares sem objeto, negativos `051657.ewyOEtba` 3/3; replay do lote FAILED confirma apenas quatro grupos de wire. Aguardar resultado integral; não publicar QuickCore.

21/12 · **AET-144 COW regular RO**. [Resultado](../../tasks/evidencias/144/projecao-vm.md#quarto-recorte-de-2112--cow-de-artefato-regular-somente-leitura-planejamento) `051111.UdTCGnNo` 5/5, shared-mmap/mprotect RW EACCES13, private-pages 0→2 e fonte/vizinho íntegros. R5 diagnóstico terminou com request próprio id15 LIST_config textclassifier/ e tracker, fatal reproduzido. Próxima correção delimitada conforme contrato.

21/12 · **AET-169 R5 em validação C (05:09)**. [Planejamento/erros](../../tasks/evidencias/169/consumidores-g10.md#r5--consumidor-próprio-histórico-de-consultas-sdk-sem-janela-host-planejamento-2112): APK próprio d98d77f2… AVD 1/1 `050025.Dd7NJU4h`; primeira provisão ENOENT por DEX ausente corrigida (insumo pinado), segundo lote `20261221-080248-2938bd3e9c` teve 4 grupos iguais e fatal IPCThreadState na resposta após Power, suspeita DeviceConfig LIST_config. Filtro captura ActivityProbe implementado, E0369 corrigido com matches!, testes/Clippy/release passaram; novo lote diagnóstico `050817.zZ1hE3BF` em andamento. Não alterar autorização até conferir Parcel. AET-144 quarto recorte COW próprio preparado, executar depois do lote Android.

21/12 · **AET-062 fronteira commit/handoff**. [Controle](../../tasks/evidencias/062/prova-instalada-plano.md#recorte-c--fronteira-entre-commit-de-uso-e-handoff-2112) `045450.DQZugOzs` e dois testes existentes 3/3, Clippy ambos. Recusa pré-commit mantém stopped; commit selado e BrokenPipe real mantém active, reabertura e replay recusado. Child próprio recolhido. AET-149/operacional pendentes.

21/12 · **AET-146 consumidor repeat**. [Resultado](../../tasks/evidencias/146/memoria-build90.md#recorte-c--consumo-da-nova-observação-em-repeat-2112) 7/8 CLI/Python, Clippy ambos. Par host validado, cobertura independente e deltas host-global. G pendente. Próximo recorte AET-062 falha após commit da primeira utilização com Child próprio.

21/12 · **AET-170 1b(b) Tethering XML**. [Evidência](../../tasks/evidencias/170/tethering-compat.md) APEX 437dbb6e… 18 vs17 arquivos, APK byte-idêntico. Checker 7 negativas, model 1/2/1, Clippy ambos, release. LAB primeira tentativa recusou pinos duplicados, corrigida leitura do lock no Python e worker; direct `044823.Agti93fE` 1/1 lote fixado `20261221-074823-f16776a72d`, 289→296 mudanças, target35 dez pedidos 69 IDs, 42 recolhidos. Target36 visual pendente, G11 falhas de rede preservadas. Próximo recorte independente após balanço de continuidade.

21/12 · **AET-153 MediaCodec SDK**. [Evidência](../../tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-sdk-mediacodec--planejamento-2112) `043758.Opa4o09q` 1/1 sete arquivos, lote fixado `20261221-073758-5d22a7df33`, PID2514, 163 pacotes e 129326 frames, EOS/flush hash idêntico em dois lotes. Max1 LSB em intervalos comuns, Android 0/128 frames além do FFmpeg. Parser/replay `043903`. AVD stop `043812`; liberação apenas de 4 caches incrementais antigos para reserva. M5/integração pendentes. Próxima investigação independente AET-170 1b tethering XML e cadeia derivada, sem alterar permissões.

21/12 · **AET-170 armazenamento autenticado**. [Resultado](../../tasks/evidencias/170/api-oculta.md#recorte-de-armazenamento-autenticado-existente-2112-planejamento) `042949.gRuhOXjh` 3/3, lote fixado `20261221-072949-b22a6b141a`, reset-denied/restored/direct PIDs94433/94514/94618 e 42/43/42 recolhidos, emulado desmontado só no restore, custódia e especialização aprovadas. Window ainda em contrato HOME separado. Próximo recorte AET-153 MediaCodec SDK sem saída física, comparar PCM/frames da referência.

21/12 · **AET-147 benchmark dirigido**. [Replay](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--benchmark-dirigido-individual-do-build-92-planejamento) `042338.9fEL0tMX` 1/1 lote fixado `20261221-072339-078f47bb29`, fonte exit1/positive priority-after, 35 testes e real 1/1, Clippy. Texto `042712.cLe50nTP` 43 métricas, 2387,091 ms startup/50,302 retirada, FD/host indisponíveis. G pendente. Próxima investigação independente AET-062/AET-170 de media autenticado, sem concessão antecipada.

21/12 · **AET-169 Notification R1**. [Evidência](../../tasks/evidencias/169/consumidores-g10.md#notification--r1-consulta-do-próprio-pacote-planejamento-2112) `042021.fmCgPYET` 1/1 AVD, PID2361/UID10207, permissão negada, enabled=false/importance0/canal ausente/lista vazia duas vezes; removida fixture e stop `042032.xJuQzgzc`. Consumidor admitido e wire pendentes. Próximo recorte AET-147: benchmark dirigido build92 no painel.

21/12 · **AET-146 memória Darwin**. [Evidência](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--revisões-e-unidades-de-memória-darwin) `041310.OrkdtAaf` 24/38/104 words, page16KiB, swap32B. HostMemory confere count/page/direito, coleta dois endpoints `--bench`; 3/4/6 Rust, 8/6 Python, Clippy dois perfis. Controle com 78.036.992 B livres não especulativos, abaixo da proposta de reserva. G e monitor contínuo pendentes. Avançar contrato de Notification próprio em referência, sem efeito externo.

21/12 · **AET-169 G11.8e**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g118e--abi-original-dos-membros-nativos-2112-planejamento) `041139.W69o8nDk` 4/4 ELF64 ARM64, LOAD 16 KiB, W^X/stack e helper idêntico. Kernel/JNI/namespace dependem de estudo e decisão AET-149. Avançar medição pontual de memória AET-146 em C sem alterar pressão.

21/12 · **AET-169 G11.8d**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g118d--terceiro-membro-do-grupo-e-dependências-da-imagem-2112) `040816.i5YcpVFc` exit0, 3/3 APKs com assinatura igual, dois ELFs ARM64 por APK de rede e zero no CellBroadcastService. Próximo inventário ABI, sem execução ou concessão.

21/12 · **AET-144 terceiro recorte**. [Vista anônima RO](../../tasks/evidencias/144/projecao-vm.md#terceiro-recorte-de-2112--vista-ro-de-backing-anônimo) 2/2 `040735.DhwykoC6`, Clippy nos dois perfis. Writer/mapa retirados, resize e MAP_SHARED RW negados, sobrevivente e reaquisição preservados; nenhum custo ou projeção de produção alterado.

21/12 · **AET-169 G11.8c**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g118c--fronteira-de-identidade-e-ativação-dos-módulos-de-rede-2112-investigação) `040316.BLRRodcw` 1/1 AVD dedicado e stop `040320.QVYUNJXe`; UID1073, dois componentes corretos, PID865/SID network_stack, terceiro membro CellBroadcastService. Fontes r1 e fronteiras Zigote/Package/SELinux mapeadas; próximo inventário do terceiro membro e plano de domínio sem novas concessões.

21/12 · **AET-169 UiMode R4**. [Referência](../../tasks/evidencias/169/uimode-g10.md#r4--objeto-binder-de-callback-e-parcel-oneway-real-planejamento-2112) `035828.Yw84hhTG` 1/1, lote fixado `20261221-065828-ad4d8cb74b`, own Binder callback code1 flags0x11 UID1000, bits 0,5 uma vez, object span28 e restore. R3/R4 codec 2/2, Clippy, AVD stop `035847.i0dXmR5v`. Captura inicial falhou por flag 17 em vez de 1, mantida. Oferta e consumidor QuickCore ainda pendentes. Próximo recorte G11.8b dependências de NetworkStack/Tethering sem concessão, outras frentes independentes.

21/12 · **AET-169 G11.13ab/G11.14c, TextClassification R1**. [Manutenção](../../tasks/evidencias/169/hibrido-g11.md#g1114c--contrato-de-ausência-da-manutenção-na-imagem-fixada-2112): referência API35 `034922.58tTxkX7` ausência/job desconhecido e causa idêntica; 12/4/5, Clippy e replay `035224.bvKHtkYf`, cinco negativos. Manifesto declara somente componente ausente; demais falhas G11 preservadas. [TextClassifier SDK](../../tasks/evidencias/169/consumidores-g10.md#textclassification--r1-sdk-de-fallback-local-planejamento-2112) `034925.RGzAha5X` 1/1 override NO_OP e sessões, sem classificador externo, fallback QuickCore pendente. AVD stop `034934.KLhsl2We`. Próximo recorte UiMode callback objeto e wire, mantendo R2.

21/12 · **AET-169 G11.7a/AET-168**. [Resultado](../../tasks/evidencias/169/hibrido-g11.md#g117a--paridade-da-declaração-de-altitude-na-referência-lab-2112-planejamento) `034322.z3ZTpg2C` 1/1 XML, direct `034347.q0cZ6fTI` 1/1 lote fixado `20261221-064347-b4be23ab8e`, altitude offer único PID88243 e ausência de falha de declaração. Replay 187 ofertas/169 servidor, 134 componentes/127 inícios, 13 ofertas com primeiro despacho app; três falhas capturadas restantes. Próximo recorte: consultar manutenção AppSearch no Android de referência e continuar contratos G10.

21/12 · **AET-157 insumos de compilação**. [Recorte](../../tasks/evidencias/157/qualidade-c.md#recorte-c-de-instrumentação--insumos-de-compilação-da-produção), dep-info real default 3/keystore 40, lock por dono, 2/2 e dois perfis conferidos `034205.v1G11cmV`/`034205.NEJZazHQ`/`034205.uNpnzX94`, keystore restaurado. Caminho runtime e direção de dependências ainda pendentes, Q3a após D.

21/12 · **AET-169 G11.13aa/G11.16i**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g1116i--retirada-coalescida-com-pedido-de-foco-obsoleto-2112), 147/10 display, três replays, Clippy e release. Diagnóstico `032848.in3K9edD` falhou na phase1 por foco obsoleto; novo lote fixado `20261221-063736-1e86f6114d` `033735.OPtEexmc` 1/1, PIDs 87709/87762/87821, status 0 do mesmo Parcel coalescido phase1 id18, 42 recolhidos cada. CRC divergente nas preparações, válido em todas as três fases próprias. G11.7a planeja paridade declaração altitude do LAB; manutenção/visual pendentes.

21/12 · **AET-168/AET-169 G11.14b**. [Saúde AppSearch](../../tasks/evidencias/169/hibrido-g11.md#g1114b--falha-assíncrona-de-manutenção-no-verificador-2112) 11/11 e replay `033005.d4F0OwC2` dos três PIDs, 4 falhas capturadas por fase: Altitude, NetworkStack, Tethering e manutenção. Sem invalidar o contrato local CRUD. Próximas provas: diagnóstico URI em curso, referência de componente/declaração altitude LAB.

21/12 · **AET-146/AET-147 coleta FD em C**. [Resultado](../../tasks/evidencias/146/memoria-build90.md#recorte-c--coleta-de-fds-na-árvore-de-benchmark), 3/4/5 Rust `032437.aIgBD3jZ`, `032452.aXWj7Exj`, `032452.3axHJ1gi`, 7/6 Python e Clippy nos dois perfis. LISTFDS limitado, encarnação e ausência, máximo independente, cobertura e histórico de máquina preservados. G e painel pendentes.

21/12 · **AET-169 G11.13y/z, G11.16g/h em C**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g1116h--retirada-do-canal-histórico-headless-2112) 18 index, 147/9 display, dois replays reais, Clippy dois perfis. Lote fixado `20261221-062003-9db61e3ba4`, `032003.DwhOqNAf` 1/1, PIDs 84724/84777/84860, schema/documento/busca/usage, reabertura/remoção e ausência, sem fatal, 42 retirados por fase. AppSearch próprio SystemServer comprovado, URI mapper regenerado inicialmente e manutenção ausente; visual, G11 e oferta QuickCore pendentes. Próximo recorte de investigação: validade inicial URI mapper e manutenção conforme imagem, sem nova concessão.

21/12 · **AET-146 semântica de FDs**. [Controle próprio](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--semântica-de-descritores-darwin) `031930.UxbMqzta` cinco estados, pbi_nfiles capacidade 25/128, abertos 5/8/7/8/5 e lista truncada quando buffer cheio. Próximo recorte de coleta limitada por identidade.

21/12 · **AET-144 aquisição RO**. [Evidência](../../tasks/evidencias/144/projecao-vm.md#segundo-recorte-de-2112--aquisição-da-mesma-versão-pelo-dono) 4/4 Artifact `030608.DXCAcvey`, dois FDs mesmo inode, cursores separados, escrita negada, versão nova exige SHA, sobrevivente e hardlink conferidos. Custódia imutável pós-aquisição e revogação ainda pendentes.

21/12 · **AET-147 replay de transporte Q**. [Evidência](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-2112--replay-de-transporte-q-aet-145), 33 testes `030358.ZMIsWcTa`, 1/1 replay e Clippy. Lote fonte, geração, PID e TSV ligados; 558 ack e 1 host após revoke, ausência de cópias/GPU explícita.

21/12 · **AET-169 G11.13y ActivityProbe AppSearch própria**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g1113y--consumidor-próprio-histórico-de-appsearch-planejamento-2112). Variante LAB pinada, original intacto, 2/2 teste; SDK 3 PIDs 1/1 `025652.o7bQtc3K`. Mac `025938.ybSdL27d` provision/prepare aprovados, phase0 FAILED put prop.0 e android.anim kind1 do ActivityProbe. Fases 1/2 bloqueadas, volumes/lotes fixados. Novo recorte prop.0 e captura real de cena antes de mudar permissão.

21/12 · **AET-145 S4, Counter Q transporte offline**. [Evidência](../../tasks/evidencias/145/counter-q-transporte.md), lote fixado `20261221-055016-3c1d56e59e`, 5/5 controles e replay 1/1 `025016.NZraUYKu`, 559 quadros, 558 broker ack, final 559 host após revoke sem ack, 3 alocações. Cópias/VRAM e demais variantes pendentes.

21/12 · **AET-146 identidade da amostra C**. [Resultado](../../tasks/evidencias/146/memoria-build90.md#recorte-c-independente-de-2112--identidade-na-amostragem), 4/4 startup `024601.pEOdbN35`, 2/2 session_usage `024620.SODpCIFw`, Clippy dois perfis. PID/start do Child e revalidação da amostra Darwin. G e outros campos abertos.

21/12 · **AET-169 R3 UiMode/Search**. [Wire](../../tasks/evidencias/169/uimode-g10.md#r3--planejamento-de-captura-de-leituras-2112) 1/1 API35, cinco Parcels efetivos e codec 1/1 `024420.8Ibx6woC`. Mesma UID da fixture, sem alteração de ART, AVD encerrado. Callback objeto/admissão pendentes. AppSearch direct `023951.f7y7fIix` sem EBADF, reabertura ainda dirty/URI .b inválido, contrato de persistência e lifecycle na AET-157/062.

21/12 · **AET-144 S3/S4, prova host**. [Evidência](../../tasks/evidencias/144/projecao-vm.md), `023813.EwUIiuM0` 4/4 e `023813.3uhmGVX9` inventário Q. Mesmo inode com obj_id comum e 512 páginas por vista, clone APFS objeto distinto, 67 caminhos públicos Q com inodes distintos (73.301.314 bytes). Próximo contrato de aquisição de objeto imutável por papel/versão/digest, controles de reposição e revogação. Sem inferência de footprint.

21/12 · **AET-169 G11.13v–x**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g1113w--vista-somente-leitura-do-log-2112). Direct `023156.H4sfEbkv` fixado com 18/18 index, log privado RO 628 bytes mapeado, EBADF solucionado naquele lote; recuperação/dirty de volume antigo e manutenção ainda não comprovadas. SDK CRUD/reopen `023507.1orkSFTf` lote fixado `20261221-053507-1950465db9`, 3 PIDs, 2/2/0 documentos, AVD encerrado. Continuar prova de persistência hospedada sem inferir sucesso por Activity, preparar inventário AET-144.

21/12 · **AET-169 G11.13q–u/G11.16f em C**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md#g1113r--documentassociatedscoredata-2112), 17/17 index `022417.Ru8HiIv2`, lib 858/30 `022630.TvMU3WzD`, Clippy audit e produção. Replays HOME reais 25/21 e 34/29. Lote fixado `20261221-052457-589f82e60c` direct aprovado, AppSearch mapeou score/filter/usage e prop.2; Icing recuperou magic inválido anterior. EBADF sem nome em managed.stderr:9686/9717. Próximo diagnóstico opt-in na recuperação de mapa, sem mudar autorização. Job maintenance ausente separado. 66/86, D–G e M00 pendentes; tela bloqueada.

21/12 · **AET-157 controle host visual corrigido**. [Tarefa](../../tasks/157-qualidade-arquitetural.md#subtarefas), `022529.hOrbCDeJ` exit0, 62 controles de framing da assinatura atual. Efeito Android e E2/E4/E6 pendentes.

21/12 · **AET-147 S3/S4, Counter Q dirigido**. [Replay](../../tasks/evidencias/147/plano-dashboard-pos-m06.md#recorte-independente-de-2112--counter-q-dirigido): 32 testes, 1/1 lote real e Clippy. Painel por lote expõe 40 cliques/41 contagens e vida Activity, campos sem amostra permanecem indisponíveis. AET-146 e séries de regimes ainda pendentes.

21/12 · **AET-170 passo 6, direct/event e HOME transient aprovados**. [Evidência](../../tasks/evidencias/170/api-oculta.md#resultado-após-projeção-dos-xml-no-lab), `021132.sf5oZPVM` 2/3 e `021552.RtyeDgZm` 1/1 transient. Window ainda depende de IVold onUserStarted com media autenticado, recusa preservada. Tela bloqueada adia os roteiros visuais.

21/12 · **AET-153 decoder por pacotes offline 7/7**. [AudioConverter](../../tasks/evidencias/153/extracao-pacotes.md#fronteira-do-decoder-audioconverter--planejamento-2112), lote `20261221-050715-34da677a0e`, `020715.K6Mztq7g`, 163/163 pacotes em cada pass, reset idêntico, PCM alinhado com FFmpeg até 1 LSB. Excesso final por amostra igual ao remainder. Próxima fronteira IMediaExtractor/IMediaSource, MediaCodec e ResourceManager; M5 segue dependente de decisão do mantenedor.

21/12 · **G11.13o/p e G11.16e em C**. [Evidências](../../tasks/evidencias/169/hibrido-g11.md#g1113o--schematypemapper-temporário-2112). Headless `015000.jWawurhN` direct reaprovado, schema.pb/mapper real materializados, novo EBADF DocumentIdMapper. 13/13 index `020002.w5bP5btL`, 146/6 display `015838.5uLs2CBD`, dois Parcels HOME 25/21 no replay `015853.E6M2Eeio`. Retirada config157 vinculada ao canal anterior, sem input. Nova referência conjunta headless após build. AET-153 R1/2 extractor completo, AET170 direct verificado e event/window pendentes.

21/12 · **AET-153 G11.10d referência SDK**. [Evidência](../../tasks/evidencias/153/extracao-pacotes.md#próximo-recorte--referência-sdk-por-fd-2112) `015624.fonEa3mB`, lote fixado `20261221-045624-01de1f370e`: 7 Ogg, 163/163 pacotes, timestamps/i32, 14 CSDs, 21 seeks e EOF aprovados. Quatro bytes Magic retornam 0 pistas, três IOException, falha inicial preservada. APK removido e AVD encerrado. Próximo recorte contratos IMediaExtractor/IMediaSource e decoder host, sem serviço novo até plano.

21/12 · **AET-170 passo 6 C, 1/3 headless após XML LAB**. [Evidência](../../tasks/evidencias/170/api-oculta.md#resultado-após-projeção-dos-xml-no-lab), `014327.3TjrVHex`, lote fixado `20261221-044327-8071929525`. Direct Activity Probe aprovado, 42 processos retirados; event e window chegam à especialização target35/166236554 e falham na cena `android.anim`, config157 em HOME. [G11.16e/G11.13o](../../tasks/evidencias/169/hibrido-g11.md#g1113o--schematypemapper-temporário-2112). AppSearch confirma embedding metadata 1024 e expõe mapper schema temp. Capturar cena `historical_worker.py --case event --case window --capture-scene`.

21/12 · **AET-169 UiMode R2 referência SDK 1/1**. [Evidência](../../tasks/evidencias/169/uimode-g10.md#r2--resultado-no-android-de-referência-2112) `014250.vxc2gzto` em lote fixado `20261221-044250-a628947e6e`. Listener 1/0, contraste 0→0,5, repetição 0,089553 s, restore e reabertura 0, AVD encerrado. 4/4 validação do oráculo. Próximo bytes Binder e consumidor de UiMode; tela continua sendo dependência visual.

21/12 · **AET-170 passo 6, segundo recorte em C**. [Plano e evidência](../../tasks/evidencias/170/api-oculta.md#segundo-recorte-do-passo-6--planejamento-de-2112). Novo entrypoint histórico pinado `5643b9f1…`, sem modificar bytes comuns. Build release sem audit falhou no guard de `counter_load`, corrigido e `013816.2nbvvxu5` exit 0. Lote headless `20261221-043959-33e20d130d` 0/3, bloqueado antes do worker por flags e target de seinfo legados. LAB passa a projetar os nove XML fixados pelo Core (stage_aosp_profile); executar novo lote `historical_worker.py`, conferir papéis/encerramento. R2 da AET-169 [UiMode](../../tasks/evidencias/169/uimode-g10.md) em implementação e prova de ciclo exclusiva no AVD. Primeira tentativa `014205.lUkB54vI` não encontrou AVD após encerramento do supervisor; repetir start/runner/stop no mesmo comando, preservar saídas e restaurar contraste.

21/12 · **AET-062 3E.2 C verificada**. [Projeção de metadata](../../tasks/evidencias/062/prova-instalada-plano.md#recorte-independente-proposto-3e2--prova-da-metadata-nas-consultas-de-pacote) 82/4 package, Clippy e build audit95 debug. Oito instalações paradas/controles CLI (`013152.M3ZAx3dn`) aprovados, lote fixado `20261221-043153-2e852d6148`, prova/estado originais preservados. Transporte operacional e confinamento integrado ainda pendentes. Continuar AET-170 passo 6, compatibilidade headless.

21/12 · **AET-169 G11.13m/n e G11.16c/d em C**. [Evidências](../../tasks/evidencias/169/hibrido-g11.md#g1113n--metadata-do-embedding-index-2112). Referência `20261221-040902-8c55890ecc` falhou no segundo toque e ANR, retirada passiva e cache RGBA restrito implementados, 145/5 display, 3/3 replays, 16 batch e 1 menu aprovados. Recaptura `20261221-042454-66abc30dc0` bloqueada pela tela, porém metadata do mapper qualificado agora 32 bytes e embedding metadata vazia. Contrato r1 deste último 1024 bytes, 11/11 index locais. Binário 034604c0… e lote anterior preservados; não executar a próxima prova visual enquanto a tela estiver bloqueada. Avançar frentes independentes. 66/86, M00 e integração no encerramento.

21/12 · **AET-062 3E.1 C verificada**. [Seleção de perfil](../../tasks/evidencias/062/prova-instalada-plano.md#recorte-independente-3e1--seleção-de-perfil-no-driver) 1/1 no binário, Clippy e Python exit 0. A edição do driver herdada está íntegra após checkpoint `969a69ae` da AET-169, liberando o segundo recorte do passo 6 da AET-170. Identidade operacional segue aberta; próximo recorte local 3E.2.

21/12 · **G11.13l e G11.16b C implementadas**. [IntegerIndex e leash](../../tasks/evidencias/169/hibrido-g11.md). O premap de 24 bytes e materialização por append foram verificados (9/9 index `005656.abOnVjb0`). A pose da leash separada da escala de compatibilidade aceita a sequência r1 no replay real, com atualização geométrica sem novo buffer e input condicionado ao recibo atual. 144 testes display, dois replays reais, probe C/Metal aprovados. A coleta anterior `20261221-035155-008af9c400` permanece FAILED; novo build audit após lote local combinado. Não confundir nome da effect layer do Task com a leash imediatamente acima do contêiner modal. AET-169 segue 66/86, demais frentes e M00 no encerramento.

21/12 · **G11.13k C implementada**. [Recoleta](../../tasks/evidencias/169/hibrido-g11.md#g1113k--bitmap-do-trie-principal-nova-referência-2112) `004607.YYdNCpWT`, lote fixado `20261221-034607-5e51ec6f46`, confirmou as vistas privadas main e faltou o mapa de `main-lexicon.deleted`; `android.anim` ainda fatal. Limite 135.168 bytes do bitmap compartilhado implementado com o mesmo dono e 8/8 controles index `004843.oLk7OTl9`, nova referência pendente. G11.16a levantamento dos Parcels 43/49/50/52/55/57: transação 50 configura a leash com escala 0,9 e x fracionário, incompatíveis com a mistura atual de compatibilidade e animação. Fontes r1 SurfaceAnimator, WindowAnimationSpec e LocalAnimationAdapter em `target/g11-popup-src-TvmZzZ`. Próximo: replay isolado de hierarquia e modo de projeção; não mascarar a falha de apresentação.

21/12 · **G11.13j C implementada**. [Main lexicon privado e flush explícito](../../tasks/evidencias/169/hibrido-g11.md#g1113j--trie-principal-e-flush-explícito-investigação-e-plano-2112). 7/7 controles index, Clippy audit e release separado `target/audit-169-main-trie/release/aether` (340ecfd3…); a coleta anterior do build95 continua fixada. Primeira tentativa de referência 004436.rwxfd7fX bloqueada antes de iniciar, tela ocupada. Próxima investigação G11.16a: Parcels 49/50 distinguem política de frame rate da leash animada. Avançar sem alterar o SystemServer de referência ou inferir autorização pela presença do buffer.

21/12 · **AET-169 C, Counter Q e executor ADR 084** sobre `00226da6`. [Coleta dirigida](../../tasks/evidencias/169/matriz-validacao-d.md#implementação-c-e-coleta-dirigida-do-counter-2112) 003356.ClAAwLbc, lote fixado `20261221-033356-290d2b539d`, 40/40 cliques, 41 recibos de conteúdo e dono/retirada confirmados em build95 debug. 1 Rust, 26 Python, check sem feature, Clippy counter-audit e build debug aprovados. O executor prioriza fatal mesmo com revogação/tela bloqueada; `app-script` mantém seu oráculo próprio. A referência gerenciada `20261221-032046-b25c9d7d91` ficou FAILED, AppSearch avançou no hit buffer mas recusou o header seguinte, e `android.anim` apresentou exceção após negações de dono. [G11.13i/G11.16a](../../tasks/evidencias/169/hibrido-g11.md#g1113ig1116a--recoleta-do-build-95-2112). Investigar G11.13j e a hierarquia real do modal. AET-062/AET-170 têm alterações locais em `m03.rs`, `session.py` e prova instalada; preservar. O trabalho segue em C, 66/86, sem aceite D–G ou M00.

21/12 · **AET-170 passo 6, controle positivo** [evidência](../../tasks/evidencias/170/api-oculta.md). `managed-probes.py hidden-api`, 4 casos iguais ao Android e `target-36` como divergência conhecida do laboratório. Próximo no passo 6: segundo recorte (Home e Activity Probe) e o controle do `android:ui`. A sessão com janela aguarda a tela livre. AET-170 não está em nenhuma frente do quadro paralelo. A lista de mudanças pedida ao zygote foi conferida: 68 ids no target 36, como projetado. O segundo recorte mexe em `m03.rs`, no trecho do Activity Probe que outra frente está editando (`probe_code`, par em `session.py`). Esperar o commit dela.

21/12 · [Preparação de interação G](../../tasks/evidencias/169/matriz-validacao-d.md). Encontrada ausência de seleção do asset CounterClicks em Q e ausência de sequência reproduzível entre regimes. Plano C: composição comum do instrumento restrito e atrasos explícitos, preservar caminhos de produção; comparador depois da coleta real de Q. Tela ocupada adia modalidade visual, avanço independente.

21/12 · **G10.3b UiMode R1** [referência SDK](../../tasks/evidencias/169/uimode-g10.md) 1/1 headless, configuração 0x11, tipo 1, night 1, contraste 0, listeners locais sem eventos no perfil fixo. AVD removido/encerrado; 3 controles offline. R2/bytes/demanda real pendentes. Coleta gerenciada build95 adiada 001117.lauQRS4k por tela ocupada; avançar instrumentos independentes. AET062 3D 8/8 CLI (001103.iZfNlMrs).

21/12 · [Build 95](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.18. Etapa C, 66/86. G11.13i aguarda nova referência gerenciada, G11.16a permanece dependente. AET062 3D aguarda prova CLI seletiva de identidade instalada. 842 testes e Clippy aprovados.

21/12 · **G11.13i implementada em C**. [Duas vistas delimitadas do hit buffer](../../tasks/evidencias/169/hibrido-g11.md). 6/6 controles locais e 842/26 no lote com AET062 3D, Clippy ambos. Próxima referência gerenciada no build95. G11.16a ainda aguardando apresentação; não inferir equivalência. AET062 referência API35 6/6 para bibliotecas opcionais, identidade parada física conferida em 3D.

21/12 · **G10.2 verificada, releitura fatal de 19/12** [evidência](../../tasks/evidencias/169/operacoes-g10.md#verificação-da-descoberta-com-roteiro-21122026). A recontagem do lote b195eeb885 é idêntica. Entre as 12 fachadas, a calculadora com roteiro só chama audio 182 e 51. As 17 sessões citadas nos registros de 19/12 têm 7 ou 8 exceções não capturadas: AET-171 passo 3 reaberto e registros da AET-170 corrigidos. G10.2 segue aberta, à espera de um app que chame as outras 11.

21/12 · **G11.13i** [nova referência](../../tasks/evidencias/169/hibrido-g11.md) 000218.zBTBTkkd. Build94 mapeia lite.lexicon.deleted, depois mmap de header do lite.hb recusado, SIGSEGV do PID38101, installer DeadObject; G11.16a ainda bloqueada antes da Activity. Plano de duas vistas (header24/dados offset PAGE) e limite raiz r1. Próximo recorte local. AET062 prova biblioteca opcional: fixture positiva e negativos seletivos, OpenCalc instalado inativo, launcher recusa. Agente executa referência Android própria.

21/12 · [G9.8 observação positiva](../../tasks/evidencias/169/encerramento-g9.md). Benchmark build92 e cinco navegações build93 coletados, exit0, revogação; o supervisor exige também o recibo de vsync. Controles completos de morte e negativo continuam D/F.

21/12 · [Build 94](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.17. Etapa C, 66/86. G11.16a/G11.13h aguardam coleta real gerenciada; AET062 biblioteca opcional aguarda prova CLI/OpenCalc e referência própria. Search permanece sem oferta até demanda. Manter os controles positivos QuickCore 5/5 e benchmark dirigido build92.

20/12 · **Search G10.3b** [referência e modelo](../../tasks/evidencias/169/search-g10.md). AVD próprio 1/1 aprovado e retirado; modelo do dono Package integrado, tri-state de metadata, alias/default e identidade, nove controles locais no lote 840/26 + Clippy. Sem oferta até consumidor admitido, sem alterar GET_META_DATA. Manifesto compartilhado com recorte AET062 anterior; este commit completa a revisão verificada.

20/12 · **AET-062** [bibliotecas opcionais](../../tasks/evidencias/062/bibliotecas-opcionais-plano.md). Build93 3C fixture 8/8; Notes instalado inativo, launcher singleTask pendente; OpenCalc recusado por uses-library. Prova tipada por inventário pinado de biblioteca opcional ausente implementada, negativos locais e lote 840/26/Clippy. Próxima CLI build94 e referência Android headless própria. Propriedades lockscreen/turnScreenOn não foram concedidas.

20/12 · **G11.13h/G11.16a**. [Bitmap e modal gerenciado implementados em C](../../tasks/evidencias/169/hibrido-g11.md). 5 controles índice, Scene/Focus e replay id45 aprovados, lote 840/26 e Clippy ambos. O dono da cena resolve vínculo, region/input transform e recibo, mantendo InputDispatcher r1 nos regimes gerenciados. Build94 em preparação, recoleta necessária sem aceite D–G. Serviços Search modelo puro verificado localmente, AET-062 biblioteca opcional em composição C.

20/12 · [AET-153 G11.10c/d](../../tasks/evidencias/153/extracao-pacotes.md). Build93 35/36 capturados com IDs/refcount reais, sem 37. Extrator nativo offline 7 Ogg/163 pacotes e CSD0/1 iguais, diferenças de timestamp, trimming e truncamento documentadas. Instrumentos locais; próximos recortes r1 de pacote/página e fronteira Binder. Sem publicação ou saída.

20/12 · [G11.13h/G11.16 build93](../../tasks/evidencias/169/hibrido-g11.md), referência explícita 233704.u0k2iaF0 rejeitada. Mapas lite h/n/x/s confirmados, próxima falta bitmap .deleted; áudio 35/36 reais confirmados. Captura id45 decodificada, modal WMS tipo1002/inset21/região local. Implementar limite bitmap e investigar autorização/composição gerenciada. AVD Search em prova isolada, AET062 3C 8/8 e catálogo Notes instalado inativo, OpenCalc recusa optional uses-library em investigação.

20/12 · **G12.4bm build93**. [Cinco controles dirigidos](../../tasks/evidencias/169/vinculo-g12.md) 233446.A6KOkKW0, 5/5 exit0 e replay de dono 233555.kbq1v6i3. Resize 1080×1640 e menu retirado com imagem idêntica, menu/conversor/Settings/About preservaram o cálculo. Nenhum fatal. AET-154 investigação de janelas secundárias marcada; aceite integrado D/F/G ainda pendente. Continuar coleta gerenciada para AppSearch, SoundPool e entrada modal do WMS original; AET-062 3C segue CLI.

20/12 · [Build 93](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.16. Etapa C, 66/86. G12.4bm em coleta dirigida, G11.13g/G11.10c aguardam referência explícita, AET062 3C aguarda fixture CLI. Search aguarda AVD exclusivo. Prioridade build92 já tem diagnóstico válido antes/depois.

20/12 · [Search G10.3b](../../tasks/evidencias/169/search-g10.md), fixture própria assinada e alinhada, build host 231721.B2w4vLLO e 8 controles offline (231905.flgOOeUN). AVD de referência aguarda janela exclusiva após prova CLI e resize; não publicar fachada por análise estática. [Frentes](frentes-pos-m06.md) atualizadas.

20/12 · **AET-062 3B/3C**. Provas CLI build92 9/9, regressão instalação 7/7, matriz atualizada. [Contratos de vínculo](../../tasks/evidencias/062/contratos-vinculo-c.md) em C, diagnóstico launcher/provider/SDK e comparação das definições/grants entre registro próprio de instalação e QuickCore atual. Unitários/Clippy aprovados. Prova CLI build93 pendente, depois catálogo Notes/OpenCalc inativo. [3D](../../tasks/evidencias/062/prova-instalada-plano.md) plano de identidade possuída sob lease, sem admissão.

20/12 · **G11.10c** [identidade lógica AudioFlinger](../../tasks/evidencias/153/identidade-logica.md) C implementada e seis controles aprovados. Reusar referência gerenciada para confirmar operações 35/36/37, sem criar rota ou mixer e sem publicar media.extractor pela dependência estática. MIDI estático sem consumidor comprovado.

20/12 · **G12.4bm** [correção](../../tasks/evidencias/169/vinculo-g12.md) implementada, usa frame real do pai redimensionado. Dois controles locais aprovados, lote combinado 827/25 e Clippy após ajuste independente. Roteiro de resize real preparado na instrumentação audit, executar no build93 quando tela ociosa.

20/12 · **G10.3ak prova dirigida**. [Build91/92](../../tasks/evidencias/169/prioridade-thread.md) cotejo 232731.tLxXMKC5, lote fixado. 91 reproduz fatal da prioridade linha421, 92 grant próprio, 10 s repouso e coleta confirmados, exit0, CLI–Metal 2387,091 ms. Uma amostra válida dirigida, série G não iniciada. Histórico das cinco amostras sem logs individuais continua indeterminado. Implementação G12.4bm após resize e frentes AET062/AET153 em verificação local.

20/12 · **G12.4bm** [nova falha após resize](../../tasks/evidencias/169/vinculo-g12.md). Três sessões manuais build92 confirmaram grant QoS da thread. Em 60a644e7, após resize a 1080×1640, PopupWindow recusada em add. Geometria zero inicial já válida; hipótese igualdade com extent completo da base. Priorizar controle dirigido e correção do frame pai sem relaxar token/foco/sessão. Recoleta de benchmark e referência segue condicionada a GUI livre.

20/12 · **G11.13g** [lite lexicon](../../tasks/evidencias/169/hibrido-g11.md), C implementada e cinco controles, lote 818/25 e Clippy aprovados. Recoleta gerenciada pendente enquanto mantenedor usa build92. Próximo recorte em investigação: input de TYPE_APPLICATION_SUB_PANEL na referência (surfaceInset não zero, configuração e região originadas do WMS) em android.anim; não alargar allowlist antes de reproduzir a autorização e transformação upstream.

20/12 · [Build 92](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.15. Etapa C, 66/86. G10.3ak disponível experimentalmente, AET030 aprovado, AET062 3B aguardando prova CLI dirigida. A coleta do benchmark antes/depois está pendente por tela ocupada; continuar G11 e 3C.

20/12 · **AET-062 3A/3B**. [Identidade](../../tasks/evidencias/062/identidade-instalacao-c.md), [plano de contratos](../../tasks/evidencias/062/contratos-vinculo-plano.md). Recibo AETP2 vincula identidade, origem fresh-r1; --verify reautentica instalação parada e projeta Settings sem worker. Recibo AETP1 permanece legível e sem nova origem autenticada. Lote combinado e Clippy aprovados. Prova CLI build92 pendente; 3C segue preparação de contratos de vínculo e divergência de registro de permissões da imagem.

20/12 · **G10.3ak implementada em C**. [Prova e revisão](../../tasks/evidencias/169/prioridade-thread.md). Backend nativo 2/2, registro 2/2, lote 817/25, Clippy ambos, controle AET030 duas sessões aprovado. Build92 em preparação. Tela ocupada bloqueia apenas diagnóstico antes/depois; binário auditado build91 preservado para coleta dirigida. Nenhuma atribuição retroativa das cinco amostras e nenhum aceite D–G.

20/12 · **Áudio G11.10b** [evidência](../../tasks/evidencias/153/referencia-soundpool.md). Seis efeitos reais autenticados (38.850 bytes) e seis decodificações offline, CAS idempotente e negativos; MediaExtractor/MediaCodec e IDs 35/36/37 em investigação, sem projeção no runtime. [UiMode](../../tasks/evidencias/169/uimode-g10.md) plano por consumidor e autorização do callback. Services prepara coleta própria Search da QueueActivity de Fossify Music.

20/12 · [G11.13g e G11.10b](../../tasks/evidencias/169/hibrido-g11.md). Referência explícita build 91 comprova carregamento SoundPool e avanço AppSearch ao lite lexicon; falha em assets e mapa, NetworkStack/Tethering e android.anim. Áudio separadamente; próxima implementação do mapa depende da conclusão do recorte de prioridade. Preservar falha do caso.

20/12 · **G10.3ak**. [Plano de prioridade por thread](../../tasks/evidencias/169/prioridade-thread.md), autorização experimental expressa. Revisão ADR021 aberta; implementação e controles locais antes da integração. As cinco amostras manuais (PID 96588, 96737, 96827, 96887, 97001) não foram localizadas em activation.jsonl do histórico preservado. Não imputar a cada uma a exceção observada nos quatro controles de navegação. Diagnóstico dirigido do benchmark build91 pendente de ociosidade do host. Prosseguir frentes independentes.

20/12 · [G10.3b por consumidor](../../tasks/evidencias/169/consumidores-g10.md). C, nove APKs, 101 contratos, 210 operações/APK, 61 consultas; sem despacho observado na baseline b55 dos seis candidatos sob demanda. Próximo recorte UiMode em investigação dirigida. [AET-154](../../tasks/evidencias/154/plano-catalogo.md) plano de recortes, precedência e oráculos; AET-062 autenticação e instalação inativa validadas em sete casos do build 91, resta identidade e admissão.

20/12 · [Build 91](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.14. Etapa C, 66/86. Os quatro roteiros de navegação e os sete controles de instalação inativa foram coletados. Nenhuma admissão de execução nova e nenhuma amostra G válida. Prosseguir G10/G11 e identidade AET-062.

20/12 · **G12.4bk · Quatro controles dirigidos build 91**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C. Build 91, destinos e cálculo preservados nos quatro roteiros; a exceção de prioridade continua a reprovar todos pelo ADR084. Referências dos títulos restritas ao laboratório, replay offline verificado. AET-155 mantém a otimização de transições para depois da correção contratual.

20/12 · [AET-157 qualidade](../../tasks/evidencias/157/qualidade-c.md). Recorte dirigido da fase 1, onze oportunidades e sete capacidades. Priorizar identidade AET-062 e coerência de fachadas AET-169, demais refatorações após os controles de ABI e evidências previstos.

20/12 · [AET-146 memória](../../tasks/evidencias/146/memoria-build90.md). Investigação e seis controles offline. A heurística atual de compartilhamento não fornece limite garantido da memória compartilhada; S2–S7 seguem pendentes de recortes e lotes. Acordado envelope com AET-147, sem coeficientes inventados.

20/12 · **G12.4bl · Diagnóstico de série recusada**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C. Nenhuma série G válida. Aguardando decisão sobre planejamento de concessão limitada de prioridade por thread; continuar frentes independentes.

20/12 · **G10.2g · Observer de duração de animação**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). C. Build 91 em preparação. Testar novamente as telas com apresentação e retorno; recorte G12.4bl informa falha fatal com categoria.

20/12 · [Dashboard AET-147](../../tasks/evidencias/147/plano-dashboard-pos-m06.md). S2 verificada, S3/S4 parciais. Leitura offline e histórico preservado, 31 Rust e 3 controles do gerador. Memory prepara o envelope com métricas observáveis. Ainda incluir as fontes D–G quando houver lotes completos. AET-169 C prossegue.

20/12 · [Fluidez de Activities](../../tasks/evidencias/152/atividade-fluida.md). A frente Latency registrou lacunas de timestamps de painel e correlação com o caminho direto. A medição offline de quatro logs antigos não constitui baseline funcional. Otimização posterior na AET-155, depois dos contratos de ida/volta.

20/12 · [Matriz D–G](../../tasks/evidencias/169/matriz-validacao-d.md) preparada pela frente Matrix, quatro controles locais aprovados. Usar o replay após a coleta dirigida. D–G e M00 pendentes. O mantenedor relatou abertura funcional mais recente no build 90. Uma execução preservada de Settings ainda registrou ContentObserver fora da sessão; a correção G10.2g segue em C.

20/12 · O mantenedor pediu registrar a fluidez da troca entre Activities para otimização posterior, na [AET-155](../../tasks/155-latencia-continua.md). Agente Latency Sol Medium investiga instrumentos e intervalos sem executar baterias gráficas. Primeiro estabilizar ida/volta, depois comparar a apresentação e custos. AET-155 continua fora dos critérios de saída atuais.

20/12 · [Build 90](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.13. Etapa C, 66/86. Conferir Settings e About, expressão 7+8 e retorno. AET-062 Sol Medium prossegue com instalação persistente; Matrix e Dashboard ativos.

20/12 · **G12.4bk · Identidade da sessão de teste**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C. Build 90 disponível, usar diagnóstico dirigido --case settings --case about quando sessão livre.

20/12 · **G11.15b · Oferta de Clipboard na série G**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). C. Compilar build 90 e testar reparos dirigidos quando houver disponibilidade gráfica.

20/12 · **G9.8i · Recibo de coleta do vsync**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C. G9.8i recorte implementado; encerramento funcional e recursos em D.

20/12 · **G12.4bi–bk · Retirada modal e duas seleções do menu**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C. Construir build 90, depois testar Settings e About separadamente após os cliques e voltar ao valor 15, mantendo ADR084.

20/12 · **G10.2e–f · Consumidores da SettingsActivity**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). C, build 90 em preparação. Clipboard e acessibilidade agora têm contrato inicial; confirmar Settings e About com testes dirigidos.

20/12 · [AET-062 C](../../tasks/evidencias/062/preflight-c.md). Build 89 provou o preflight estático de APK autenticado de terceiros, sem admissão. Dez controles no lote inicial e um após corrigir o controle de integridade, preservando a primeira saída. Próximos recortes 2/3 de instalação e identidade da sessão seguem a fila da frente Instalação. A AET-169 C continua com G12.4bi, Clipboard, acessibilidade e G9.8i.

20/12 · [Build 89](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.12. Etapa C, 66/86. G12.4bi em correção, G9.8i em implementação. AET-062 prova CLI estática em andamento. Continuar fila de frentes e G11.8b em C.

20/12 · **G11.8b · Identidade dos módulos NetworkStack e Tethering**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). C. G11.8b identifica a fonte dos módulos, sem novo principal nem projeção. G12.4bi permanece prioritária.

20/12 · [AET-062 preflight](../../tasks/evidencias/062/preflight-c.md) implementado em C. --preflight autentica e inspeciona APKs do perfil estático, indica registro revisado e motivos de recusa. Pós-M06 preserva a admissão por identidade compilada para install/run até integração da instalação autenticada e identidade da sessão. Lote agrupado local passou. Prova estática da CLI no próximo build. Principal continua AET-169; G12.4bi corrigir corrida do popup.

20/12 · **G11.10a · Biblioteca original para a referência gerenciada**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Etapa C. Próxima coleta gerenciada deve comprovar SoundPool. Sem alteração na autoridade QuickCore.

20/12 · **G12.4bi · Visitas consecutivas e transferência após fechar menu**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C. Corrida do popup para Settings prioritária. Teste local de duas visitas aprovado, sem aceite visual. Correção em investigação pelo agente Menu.

20/12 · **G7.5a · Descoberta por consumidor de AppOps**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Etapa C. AppOps continua indisponível até operação comprovada.

20/12 · **Organização paralela solicitada pelo mantenedor.** Principal GPT-6.2 Sol, com AET-169 e integração central. Agentes ativos Menu, Áudio/MIDI e Instalação em Sol High. A sessão limita a execução simultânea a quatro agentes incluindo o principal. Fila Sol Medium por dependência da AET-169: Shutdown (G9.8), Services (G10.2/3), Matrix (D–G), Dashboard (AET-147 S2–S4), Memory (AET-146, coordenar dados com dashboard), Quality (AET-157), Latency (AET-137/152), Catálogo (AET-154). [Matriz de trabalho](frentes-pos-m06.md). Preservar as responsabilidades dos agentes anteriores e rodar os controles locais em lote coordenado. A reativação de cada frente segue disponibilidade e dependências, sem iniciar D, benchmarks ou M00 antes das etapas previstas.

20/12 · **G11.15a · Perfil de fachadas por build**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). C. Verificador de G11.15 compatível com build 88. Sem série G executada. Aguardar tela livre para coleta de referência de Calculator.

20/12 · [Build 88](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.11. Etapa C, 66/86. Settings e About aguardam coleta dos destinos. Retomar G7.5 por consumidor. AET-062 preflight genérico em frente independente.

20/12 · [Fossify Music Player](../../tasks/evidencias/153/fossify.md). A arquitetura de reprodução usa Media3 e AudioTrack. O serviço de referência media.player por si só não cobre esse consumidor. Conferir o plano de operações; AET-153 M5 pendente. AET-169 prossegue em C.

20/12 · **G12.4bg–bh · Settings e About**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). C, 66/86. Build 88 em preparação. Após tela livre, coletar separadamente Settings e About e conferir retorno. G12.4 precisa revisar visitas adicionais.

20/12 · [AET-154](../../tasks/evidencias/154/catalogo.md), 3/8. Cinco APKs inspecionados, A6 ampliada para nove, 54 nomes citados. Preservada B2 histórica. O cliente F-Droid tem target 37; Music.apk da referência é stub com AudioPreview; Fossify Music Player usa Media3 e AudioTrack. Admitir e validar progressivamente por operação após os controles de confinamento, com prioridade para Calculator.

20/12 · [Sonda de mídia](../../tasks/evidencias/153/leitura_host.md). O próprio host leu Vorbis nos insumos de M4. MIDI medido por eventos. M5 pendente de decisão e medidas de saída. Distinguir consumidores de Media3 e do MediaPlayer no catálogo. AET-169 C, Settings e About prioritários.

20/12 · [AET-153 M4](../../tasks/evidencias/153/amostras.md) 4/14. Sete arquivos reproduzíveis sem AMR-NB. Sem aceite do player. M5 continua com o mantenedor. Retomar na AET-169 C, G7.5 por operação, comparar consultas de AppOps da Calculator com o despacho efetivo.

20/12 · **G10.3aj · Resposta tátil de tecla virtual**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Etapa C, 66/86. Sem aceite físico ou funcional. Acompanhar D da Calculator e preparar os insumos de mídia próprios M4 da AET-153.

20/12 · **G12.4bf · Dois controles da Calculator no executor**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). D preparada, não executada. Menu e conversor observados em C continuam sem aceite. Prosseguir por operação nas fachadas G10.2 sem demanda artificial.

20/12 · **G11.13f · Crescimento dos índices de namespaces e corpus**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Etapa C. 787 unitários, 22 ignorados. Confirmar o AppSearch em D. Próxima atividade independente é acoplar os controles separados de menu e retorno da Calculator ao executor.

20/12 · [Build 87](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.10. Etapa C, 66/86. Coletas da Calculator distintas de D. Próximo recorte G11.13f no índice de namespaces do servidor de referência. Manter a restrição de prioridade.

20/12 · **G10.2d · Contrato de áudio dos toques**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Referência 82a10749 fixada. Prosseguir com namespace_mapper na G11.13. Áudio efetivo ainda depende da cadeia AET-153.

20/12 · **G12.4be · Últimas referências do painel**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Menu be7a04ff e retorno c2aa0b13 sem recusas gráficas. Continuar G10.2 e manter avaliação final e tratamento da falha fatal para a matriz.

20/12 · **G12.4bd · Listener sem superfície**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Sem recusas de camada no retorno. Separar devolução tardia de buffer e abertura de fila na remoção do menu.

20/12 · **G12.4bc · Opacidade e referências de saída**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Próximo consumidor ON_COMPLETE sem camada. Verificar a origem do listener antes de traduzir o handle e não sintetizar fence. Investigar retirada separadamente.

20/12 · **G12.4bb · Destino inicial sem BufferData**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). G12.4bb confirmou a configuração da fila. Separar opacidade, ON_COMPLETE sem camada e expulsão ao retirar a superfície. Continuam pendentes o erro de prioridade e D.

20/12 · **G12.4ba · Transação síncrona sem alterações**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Identificar as transações na próxima coleta do retorno. Confirmar a ordem dos quadros e o pacote opcional sem alterar os bloqueios de escalonamento.

20/12 · **G12.4az · Ordem de apresentação pedida pelo produtor**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Confirmar recepção de BLAST e consulta opcional antes de atribuir efeitos à mudança. Repetir os dois roteiros separados em D com tela livre e desbloqueada.

20/12 · **G6.7aa · Consulta opcional de pacote**. [Evidência](../../tasks/evidencias/169/pacotes-g6.md). A consulta de pacote é independente do menu e da troca de Activity. Verificar flags em D. Investigar a combinação de flags e destino do BLAST antes do primeiro buffer.

20/12 · [Build 86](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.9. Etapa C, 66/86. Investigar a consulta de pacote da Calculator e os serviços por operação. Menu e troca de Activity seguem separados para D.

20/12 · **G12.4ay · Expressão preservada no retorno**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Navegação observada com expressão preservada em df7b5e2b. Em D repetir separadamente menu e conversor com avaliação final e isolamento. Retomar os serviços por consumidor, mantendo a restrição de prioridade.

20/12 · **G12.4ax · Primeira apresentação do conversor**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Primeira imagem real de Unit converter. Coletar retorno à origem com expressão sem resultado.

20/12 · **G12.4aw · Último layout antes de INVISIBLE**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Investigar ciclo do último buffer da janela em segundo plano. Sem liberar acesso a cache de outra camada.

20/12 · **G12.4av · Drenagem e primeira imagem do menu**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Rever a política de último relayout da origem com WindowManagerService r1 2579–2601. Preservar a falha de prioridade independente.

20/12 · **G12.4au · Primeiras divergências no QuickCore**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Drenar o quadro em trânsito ao trocar a base, sem entrada na antiga. Conferir composição estável do menu contra a imagem anterior ao toque.

20/12 · [Build 85](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.8. Etapa C, 66/86. Build experimental com uma origem retida. Separar as coletas de diagnóstico do aceite em D.

20/12 · **G12.4at · Navegação de uma Activity privada**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Avanço e retorno compostos. Coletar o primeiro bloqueio das duas ações isoladamente, sem inferir a volta da ausência de erro.

20/12 · **G12.4as · Retomada após perda da superfície**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Conectar avanço e retorno ao ciclo da Activity. Respeitar activityStopped e evitar nova criação da origem.

20/12 · **G12.4ar · Recibos do compositor entre Activities**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). O Android destrói a superfície em setWindowStopped. Recriar o produtor no retorno e manter o canal.

20/12 · **G12.4aq · Foco e custódia de duas janelas**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Conservar a ordem de recibos por apresentação sem confundir números de quadro de produtores independentes. Não reaproveitar entrada pendente.

20/12 · **G12.4ap · Recibo do menu no laboratório**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Coletor atualizado. O quadro 1 de 7a8b03b9 não comprova menu. Prosseguir com parada e retorno da origem.

20/12 · [Build 84](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.7. Etapa C, 66/86. Distinguir painel apresentado de snapshot base e implementar retorno com a instância retida.

20/12 · **G12.4ao · Destino privado após o desenho**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Projeção do conversor confirmada. Preservar o cliente e o token da origem na parada e no retorno.

20/12 · **G12.4am–an · Menu da Calculator e destino do conversor**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Menu em modelo, falta apresentação e interação em D. Usar 5f85033f 37/42 para a próxima transição. Manter a falha de android.anim e ausência de parada no diagnóstico.

20/12 · **G12.4al · Retorno à instância já desenhada**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Referência de ciclo de vida independente confirmada. Separar retorno da Activity do desmonte da sessão e da troca inicial que destrói Splash.

20/12 · **G11.8a · Origem dos callbacks de tethering**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Manter falha de resolução de G11.8 visível. Duas operações identificadas no r1. G12.4al independe da captura interativa.

20/12 · [Build 83](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.6. Etapa C, 66/86. Em curso G11.8a, callbacks de rede no servidor gerenciado. Não acrescentar pré-requisitos de rede ao QuickCore.

20/12 · **G12.2am · Repouso observado e fechamento automático**. [Evidência](../../tasks/evidencias/043/cli.md). Aguardar D para janela real e G para comparação. G12.4ai ainda depende do desbloqueio da tela.

20/12 · **G10.3ai · Pthread criada sem vínculo com o ART**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). A herança Bionic depende do nice efetivo, enquanto ART reaplica a prioridade Java. Não há equivalência do escalonamento nem autorização transitiva. AVD encerrado.

20/12 · **G9.8h · PID direto da admissão à coleta**. [Evidência](../../tasks/evidencias/169/encerramento-g9.md). Registros completos posteriores ao build 82 exigem o mesmo PID até a retirada em G. Falta execução real de D.

20/12 · **G10.2c · Interesse por consumidor**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). QuickCore 683ed266 só emite coleta no fluxo de ativação. Cruzar identidade e ordem da saída no supervisor direto.

20/12 · [Build 82](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.5. Etapa C, 66/86. G10.2c em curso. Mantida comparação integrada para G.

20/12 · **G10.2b · Integridade da contagem**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Não calcular médias sobre sessões incompletas. Prosseguir com a observação das consultas das doze fachadas.

20/12 · **G12.2al · Distribuição por fase**. [Evidência](../../tasks/evidencias/043/cli.md). Comparador G requer a nova linha de fases. Coletar os três regimes com o mesmo build após integração.

20/12 · **G12.2ak · Diagnóstico antes do descarte**. [Evidência](../../tasks/evidencias/043/cli.md). Falha ou ausência dos fluxos obrigatórios invalida a amostra mesmo sem retenção. Pendente validação D/G.

20/12 · **G11.15 · Vínculo do processo nas séries**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Série G agora depende de confirmação de despacho. G11 continua parcial. Tela ainda bloqueada para G10.2 e G12.4ai.

20/12 · **G10.2a · Despacho de áudio durante interação**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Capturar os Parcels 182 e 51 quando o host estiver disponível. Não usar os digests antigos como aceite de estabilidade.

20/12 · **G12.2aj · Séries intercaladas do laboratório**. [Evidência](../../tasks/evidencias/043/cli.md). O instrumento de G está pronto para a matriz posterior. Sem medição da série. Retomar C sem mudar a contagem.

20/12 · [Build 81](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.4. Etapa C, 66/86. G9.8g e G11.13e na entrega. Comparação intercalada da CLI em preparação, apenas com dados sintéticos em C.

20/12 · **G11.13e · Escrita no final do volume**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). 195051.ykd5ixhr no Android e 194827.ADfimC1U local. Conferir no próximo build.

20/12 · **G11.13d · Crescimento e reabertura do índice**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). O Icing usa SEEK_END explícito. Investigar separadamente o limite do volume para descritores O_APPEND.

20/12 · **G9.8g · Identidade na retirada**. [Evidência](../../tasks/evidencias/169/encerramento-g9.md). G9.8 em C. Confirmação após revogação já não vale. Alteração posterior ao build 80, sem aceite de saída real.

20/12 · **G12.4ak · Retorno de parada do chamador**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Coleta interativa pendente. Não habilitar pilha por inferência. Em paralelo revisar G11 e G10 por consumidor.

20/12 · [Build 80](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.3. Etapa C, 66/86. Retomar o ciclo de vida de G12.4ai. A captura depende de tela desbloqueada e ociosa. Faltam lotes de D e seguintes.

20/12 · **G12.4aj · Retenção das próximas coletas locais**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Repetir G12.4ai apenas com sessão desbloqueada e ociosa. Usar o diretório impresso pelo executor.

20/12 · **G12.2ai · Concorrência por sessão**. [Evidência](../../tasks/evidencias/043/cli.md). Máximos independentes nas séries. A medição dos três regimes segue em D.

20/12 · **G10.3ah · Herança Java e prioridade da thread**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Sem concessão nova para prioridade. A referência G10.3ah separa o campo Java do nice. Próximo recorte independente de instrumentação G12.2ah.

20/12 · **G10.3ag · Prioridade da própria HandlerThread**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Confrontar G10.3ag com G10.3x sem equiparar QoS solicitada e nice. Manter recusa no Aether e comparar o caminho ART da filha.

20/12 · **G11.14 · Oferta, limpeza e falha de thread**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). G11.14 não transfere serviços. Ofertas não demonstram prontidão. Reter 220708 para D, preservar restrição de prioridade e preparar a referência por thread.

20/12 · **G10.3af · Consultas repetidas ao display**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). G10.3af não concede propriedades. Preservar a coleta G12.4ai para host disponível e o seguimento de G11.13.

20/12 · **G11.13c · Cabeçalho sob demanda**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Manter em aberto o boot e a recuperação completa do Icing. G12.4ai aguarda tela disponível. Retomar as operações observadas de G10.2 e G10.3.

20/12 · **G11.13b · Índices materializados do Icing**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). G11.13c tratar persistent_hash_map.m vazio antes do primeiro append. Não liberar leitura antecipada. Testar guarda, crescimento, identidade e descarte antes de escrever.

20/12 · **G12.4ai · Referência após o desenho**. [Evidência](../../tasks/evidencias/169/vinculo-g12.md). Aguardar oportunidade visual para G12.4ai. Não inferir a pilha a partir da inspeção do DEX.

20/12 · [Build 79](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.2. Etapa C, 66/86. Referência visual G12.4ai bloqueada pela tela. Prosseguir com G11.13b, mmap de Icing no volume CE, sem liberar índices arbitrários.

20/12 · **G11.13a · Montagem do AppSearch**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Não repetir o toque enquanto o host estiver bloqueado. Investigar mmap e MS_SYNC em G11.13b, mantendo os limites dos índices SQLite.

20/12 · **G11.12c · Estatísticas sem upstream**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Fase 600 alcançada. Localizar o descritor de fstatfs em G11 e retomar a referência G12.4ai. Preparar 79 após desbloqueio.

20/12 · [Build 78](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.1. Etapa C, 66/86. Investigar o consumidor onMenuItemClick em e71a9734 e a transferência após o desenho, sem supor o alvo. G11 preserva pendências NetworkStack, tethering e áudio.

20/12 · **G11.13 · Namespace nativo do AppSearch**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Preparar build 78. Retomar G12.4 na solicitação de nova Activity depois do desenho de e71a9734. A coleta manual 683ed266 do Counter termina com 53 apresentações e revogação. ZipException no DEX cru segue na AET-141.

20/12 · **G11.12b · Leitores nativos de estatísticas**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Próxima investigação independente G11, duas exceções de AppSearch com origem comum em libicing.so. SoundPool depende da cadeia da AET-153. Sem novo boot.

20/12 · **G11.12a · Seletor de contabilidade e sincronização**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Continuar G11.12b no consumidor nativo de libnetworkstats. Conferir BpfMapRO da configuração e de interfaces sem permitir escrita ou duplicar estado.

20/12 · **G11.11 · Assinatura de eventos de dispositivos**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). G11.11 no fonte. Em C investigar a recusa 95 do seletor de estatísticas em MobileDataStatsHandler, preservando o isolamento da rede.

20/12 · **G12.5ad.3b · Diálogo da Activity e devolução do foco**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Etapa C, 66/86. Perfil modal implementado no fonte após o build 77. Comparar Fossify em D. Prosseguir G11 com a falha de UEventObserver da referência 205710.

20/12 · **G12.5ad.3a · Reutilização local do buffer de diálogo**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Etapa C. Prosseguir com admissão, relayout e retirada de um diálogo da Activity.

20/12 · [Build 77](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.10.0. Etapa C, 66/86. Comparação de memória pendente em lote. Prosseguir G12.5ad.3 com reutilização de buffers RGBA e admissão modal.

20/12 · **G12.2ah · Memória do processo e da sessão**. [Evidência](../../tasks/evidencias/043/cli.md). Métricas de memória em --bench nos três regimes, sem execução integrada em C. Preparar build 77 e prosseguir G12.5ad.3.

20/12 · **G12.5ad.2 · Foco e entrada da camada apresentada**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Foco e tradução com cancelamento exercitados isoladamente. Próxima demanda do mantenedor inclui memória no bench. Retomar ad.3, admissão e retirada de diálogo, depois.

20/12 · **G12.5ad.1 · Confirmações de dois canais**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Dois canais no poll. Prosseguir foco, cancelamento de gesto, transformação local e ciclo de vida.

20/12 · **G12.5ac.2 · Envio e posse do quadro**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Emissor protegido por identidade, camada e última apresentação. Prosseguir ad com dois canais monitorados no mesmo poll, transferência de foco, entrada e ciclo de vida antes de admitir a segunda janela.

20/12 · **G12.5ac.1 · Leitor e kernel Metal**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Leitor e kernel prontos para dois direitos só na primeira composição modal. Em ac.2 ligar o envio ao último recibo e à camada autorizada. Admissão de segunda janela continua fechada.

20/12 · **G12.5ab · Geometria da janela centralizada**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Modelo de geometria com medidas independentes. Tipo ainda recusado. Em G12.5ac preservar o teto de bytes do leitor e os recibos da base. Depois ad, foco e canais.

20/12 · **G11.10 · Observador de captura externa**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Cliente e transação 95 implementados, sem dispositivo de captura. Confirmar ciclo em D. A carga obrigatória de SoundPool pertence à AET-153. Prosseguir G12.5ab.

20/12 · **G11.9 · Fim da leitura de despertares**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). JNI canônico recompilado e auditado. Confirmar na etapa D. Próxima exceção gerenciada em ExternalCaptureStateTracker.connect. G12.5ab independente.

20/12 · **G10.3ae · Tecla local e comparação do Parcel**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Duas referências de teclado reprovadas. Tecla e 6744 bytes coletados na segunda, diferença de geração registrada. Três falhas gerenciadas anteriores ausentes nesta amostra, duas de rede e sete exceções continuam. Primeiro erro em BatteryStatsService.nativeWaitWakeup. G12.5ab permanece independente.

20/12 · **G12.5aa · Admissão anterior à política de janela**. [Evidência](../../tasks/evidencias/169/janelas-g12.md). Abertura de diálogo continua bloqueada até G12.5ab–ad. Em paralelo a referência de teclado 205532 ficou incompleta antes da tecla. Tratar aquisição de OCR no laboratório.

20/12 · **G11.8 · Resolução dos módulos de rede**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Quatro ações sem candidato nos APKs autenticados. O framework sonda a cada 200 ms mesmo com ausência declarada. Manter reprovação em D. Seguir na composição e no despacho de janelas secundárias com o painel existente.

20/12 · [Build 76](../../tasks/evidencias/043/cli.md) disponível. CLI e dashboard 0.9.3. Etapa C, 66/86. Sobre bc305a08. Teclado e G11.5–7 incluídos. Seguir na resolução dos módulos de rede e preservar os controles de entrada, janela e Activity.

20/12 · **G11.7 · Declaração de altitude**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Inventário VINTF gerenciado agora declara altitude v2. Permanecem Network Stack e tethering, ambos com falha de resolução de módulo. Conferir pacotes antes de mudar o perfil.

20/12 · **G11.6 · Propriedades sem HAL térmica**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). JNI canônico atualizado sem substituir o artefato de A0. Conferir a oferta em D. Próximo ponto é o fragmento VINTF de altitude r1.

20/12 · **G11.5 · Conversão HDR na prontidão de display**. [Evidência](../../tasks/evidencias/169/hibrido-g11.md). Depois do build 75. Adaptação JNI do perfil SDR nos dois regimes gerenciados. A0 intacta. Próximo bloqueio é a inicialização de HardwarePropertiesManagerService em perfil sem HAL térmica.

20/12 · **G10.3ad · Identidade do dispositivo de entrada**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Após o build 75, teclado implementado no modelo. Coleta condicionada a 60 s ociosos, sem sessão concorrente. Avançar em G11 e nas janelas sem alterar a referência.

20/12 · [Build 75](../../tasks/evidencias/043/cli.md) disponível sobre 2e48643b. CLI e dashboard 0.9.2. Etapa C, 66/86. Próximo contrato de entrada é a identidade do teclado virtual emitida no despachante local. Confrontar 3 e 2 com o mapa AOSP e a captura isolada. Preservar as restrições de janelas, Activity e prioridade.

20/12 · **G10.3ac · Consulta do rastreador de IME**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Consulta 36 implementada, diferença de telemetria registrada para D. Continuam pendentes o diálogo, a transição posterior e o encerramento integrado.

20/12 · **G10.3ab · Observadores de DeviceConfig**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Após o build 74, content 1 e 2 implementados para o snapshot. Seguir com input_method 36, janela de diálogo e transição após desenho. Restrições de prioridade mantidas. Sem aceite funcional.

20/12 · **G10.3aa · Teclado virtual e observador de dispositivos**. [Evidência](../../tasks/evidencias/169/operacoes-g10.md). Registro 24 implementado após build 74. Pendentes 3 e 2. Três novos casos Fossify em 24ffdcba, 9876ac69 e e71a9734, priorizar observadores de configuração, janelas secundárias e lançamento depois de desenhar.

20/12 · **Build 74** sobre d187c4b7. [Entrega experimental](../../tasks/evidencias/043/cli.md) inclui input 1. Prosseguir em C pela sequência de input 24, 3 e 2 do Counter 76bd65b4, separada da estratégia do Fossify. Não inferir resposta do código de transação.

20/12 · **G11.4** sobre 4f19eda4. [Cinco falhas gerenciadas](../../tasks/evidencias/169/hibrido-g11.md) isoladas de consumer_ir ausente por recurso. Verificador de D recusa falhas mesmo com ofertas. Preservar a referência do build 55. Preparar entrega da consulta input e avançar a matriz de C.

20/12 · **G3.2** sobre b5a07542. [Transporte](../../tasks/evidencias/169/transporte-g3.md) verificado localmente com um fio por autoridade e dois endpoints. 735 aprovados, 17 ignorados. 66/86 na AET-169. Seguir com condições de oferta no perfil visual G10 e G11. Não atribuir ganho a falhas de inicialização.

20/12 · **G10.3z e G11.3** sobre 71c58117. [Fossify](../../tasks/evidencias/169/operacoes-g10.md) exige input 1 no primeiro toque. Implementado após build 73. [Doze donos no recorte gerenciado](../../tasks/evidencias/169/hibrido-g11.md). 731 aprovados, 17 ignorados. Seguir em C com testes locais do broker G3. Em D provar toque, rolagem, encerramento e ausência de falhas fatais.

20/12 · **Build 73** sobre 20ea55c4. [CLI e dashboard](../../tasks/evidencias/043/cli.md) 0.9.0 experimentais verificados em C. Prosseguir com transporte, consumidores de G10 e donos de G11. Lançamento temporário e equivalência pendentes em D e etapas seguintes.

20/12 · **G6.7z** sobre `90c20a4f`. [Composição do APK temporário no QuickCore](../../tasks/evidencias/169/pacotes-g6.md), 729 aprovados e dezessete ignorados. Preparar entrega experimental da CLI e dashboard. G10.2 e G10.3 seguem por consumidor, G11 ainda pendente.

20/12 · **G6.7y** sobre `517d375a`. [Código e dados na mesma concessão](../../tasks/evidencias/169/pacotes-g6.md), 728 aprovados e dezessete ignorados. Resolver a projeção de configurações do usuário temporário por consumidor e compor a abertura com o canal privado.

20/12 · **G6.7x** sobre `da80b25e`. [Primeira geração de réplicas do volume](../../tasks/evidencias/169/pacotes-g6.md), 728 aprovados e dezessete ignorados. Preparar o layout privado novo e o caminho aleatório do APK a partir do inventário admitido, mantendo os leitores e a autorização existentes.

20/12 · **G6.7w** sobre `2b586c27`. [Canal privado de criação no installd](../../tasks/evidencias/169/pacotes-g6.md), 727 aprovados e dezessete ignorados. Publicar as réplicas iniciais de ambos os registros de uma vez, com identidade final exclusiva e lista privada separada.

20/12 · **G6.7v** sobre `3e0daff8`. [Pedidos de criação dos dados de usuário](../../tasks/evidencias/169/pacotes-g6.md), 726 aprovados e dezessete ignorados. Conectar a criação isolada via canal privado de installd, com identidade do volume e autorização por operação, antes de publicar.

20/12 · **G6.7u** sobre `05122186`. [Três arquivos da mesma instalação](../../tasks/evidencias/169/pacotes-g6.md), 726 aprovados e dezessete ignorados. Obter CE/DE pelo dono installd com a política de sessão e preservar a validação OPN1 da abertura.

20/12 · **G6.7t** sobre `6513efd5`. [Inventário sob demanda para a instalação](../../tasks/evidencias/169/pacotes-g6.md), 726 aprovados e dezessete ignorados. Compor o registro, a lista e as restrições a partir de uma instalação nova, conferindo os inodes recebidos do proprietário dos dados.

20/12 · **G6.7s** sobre `65bd366e`. [Documento ABX completo da instalação inicial](../../tasks/evidencias/169/pacotes-g6.md), 726 aprovados e dezessete ignorados. Unir o inventário autenticado e os arquivos de pacote da instalação temporária antes de publicar no volume.

20/12 · **G6.7r** sobre `ec4f3f8e`. [Exclusão de réplicas no primeiro uso](../../tasks/evidencias/169/pacotes-g6.md), 724 aprovados e dezessete ignorados. Gerar o documento de pacotes completo com chaves compartilhadas e registros de domínio, comparar com a captura em memória.

20/12 · **G6.7q** sobre `2594bbd0`. [Campos de varredura da imagem](../../tasks/evidencias/169/pacotes-g6.md), 724 aprovados e dezessete ignorados. Investigar a janela de exclusão no teste de réplicas e compor a escrita de pacote, domínios e usuários compartilhados.

20/12 · **G6.7p** sobre `a86b6774`. [Identificação de build e partições](../../tasks/evidencias/169/pacotes-g6.md), 724 aprovados e dezessete ignorados. Derivar caminhos, flags e metadados dos APKs verificados do sistema e emitir os registros de pacote.

20/12 · **G6.7o** sobre `2aef8686`. [Ordem da imagem e IDs da instalação limpa](../../tasks/evidencias/169/pacotes-g6.md), 723 aprovados e dezessete ignorados. Compor cabeçalho de versão a partir das propriedades do produto e conferir as duas entradas de volume.

20/12 · **G6.7n** sobre `0c8c599e`. [Declarações efetivas e precedência da imagem](../../tasks/evidencias/169/pacotes-g6.md), 722 aprovados e dezessete ignorados. Derivar os metadados da imagem verificada por pacote e a alocação dos IDs da instalação inicial.

20/12 · **G6.7m** sobre `1bab9c69`. [Índices de certificados e conjuntos de chaves](../../tasks/evidencias/169/pacotes-g6.md), 720 aprovados e dezessete ignorados. Derivar as declarações de permissões do inventário revisado, sem alterar concessões.

20/12 · **G6.7l** sobre `b6a2dc87`. [Identidade de assinatura para instalação temporária](../../tasks/evidencias/169/pacotes-g6.md), 719 aprovados e dezesseis ignorados. Compor índices de certificados na ordem de escrita e identificadores de chave na ordem de instalação.

20/12 · **G6.7k** sobre `6194f125`. [Atributos de instalação e Direct Boot](../../tasks/evidencias/169/pacotes-g6.md), 717 aprovados e quinze ignorados. Prosseguir com os dados de assinatura do pacote admitido e a tabela compartilhada do documento.

20/12 · [Revisão da etapa C](../../tasks/evidencias/169/cobertura-c.md) sobre ff6bc743. 62/86. Continuar G6.7k com os atributos de package. G9.8 aguarda prova de saída.

20/12 · **G6.7j** sobre `9c10d11b`. [Conferência de dados selados antes de OPN1](../../tasks/evidencias/169/pacotes-g6.md), 715 aprovados e quatorze ignorados. Revisar cobertura efetiva dos contratos G5 e da composição G12 com as capturas locais.

20/12 · [Acompanhamento do Counter](../../tasks/evidencias/169/janelas-g12.md) no build 72. Operações 182 e 51, dois recibos de resize e revogação. Sem verificação dos pixels. Prosseguir com G6.7j a partir de 52e9d2e1.

20/12 · **G6.7i** sobre `d16ebeb8`. [Estado inicial do usuário zero](../../tasks/evidencias/169/pacotes-g6.md), 715 aprovados e treze ignorados. Registrar o acompanhamento do clique no build 72 e conferir a origem dos dados CE e DE antes de publicar.

20/12 · **G12.5z** sobre `2d161603`. [Identificação de camada no caminho de descarte](../../tasks/evidencias/169/janelas-g12.md), 714 aprovados e doze ignorados. Retomar G6.7, com a representação dos registros iniciais de usuário em ABX.

20/12 · **Build 72** sobre 936ce7fb. [CLI e dashboard](../../tasks/evidencias/043/cli.md), 713 passaram e 12 ignorados. G10.3y integrado no código. Confirmar incremento em D. Agora G12.5z e depois G6.7.

20/12 · **G12.5y** sobre `426cba18`. [Notificações da sessão e efeito de clique](../../tasks/evidencias/169/janelas-g12.md), 713 aprovados e doze ignorados. Build 72. G12.5z, rastrear o campo da primeira transação gráfica recusada antes do primeiro quadro.

20/12 · **G12.5x** sobre `1feaaf71`. [Primeira falha causal no clique do Counter](../../tasks/evidencias/169/janelas-g12.md), 711 aprovados e doze ignorados. G10.3y para IAudioService. G12.5y para separar as recusas anteriores ao gesto.

20/12 · **Build 71** sobre 1127a436. [CLI e dashboard](../../tasks/evidencias/043/cli.md), 711 passaram e 12 ignorados. Prioridade do mantenedor para o clique do Counter. Retomar G6.7 após o diagnóstico.

20/12 · **G12.5w** sobre `35ab50f5`. [Extensão explícita no transporte interativo](../../tasks/evidencias/169/janelas-g12.md), 711 aprovados e doze ignorados. Empacotar o build 71 e conferir o consumidor da lista de pacotes em G6.7.

20/12 · **G12.5v** sobre `325c82ac`. [Geometria da janela em relayout assíncrono](../../tasks/evidencias/169/janelas-g12.md), 711 aprovados e doze ignorados. Verificar o transporte explícito de dimensões ao apresentador e os controles da AET-170.

20/12 · **G12.5u** sobre `9d8f8ac5`. [Recorte do painel e integridade do relayout](../../tasks/evidencias/169/janelas-g12.md), 710 aprovados e doze ignorados. G12.5v, conferir IWindowSession 7 e coordenadas do recibo de redimensionamento.

20/12 · **G11.1** sobre `af92f3cc`. [Perfil visual administrado e controle G11.2](../../tasks/evidencias/169/hibrido-g11.md), 710 aprovados e doze ignorados. G11, revisar oportunidades de transferência com desligamento limpo. Preservar os três regimes.

20/12 · **G3.1** sobre `d7d581b6`. [Reentrada durante chamada síncrona](../../tasks/evidencias/169/transporte-g3.md), 709 aprovados e doze ignorados. Investigar G11 por propriedade de estado e operação, sem substituir o núcleo SystemServer no Hybrid.

20/12 · **Build 70** sobre 80dd0b03. [CLI e dashboard](../../tasks/evidencias/043/cli.md), 708 passaram e 12 ignorados. [QoS não propagada na amostra](../../tasks/evidencias/169/operacoes-g10.md), sem autorização nova. G3 agora tem consumidor síncrono em G12.4ah. Tratar a reentrada com o slot existente antes da etapa D.

20/12 · **G12.4ag** sobre `50daa76d`. [Troca de Activity no mesmo processo, incluindo G12.4ah](../../tasks/evidencias/169/vinculo-g12.md), 707 aprovados e doze ignorados. Investigar herança de QoS nos descendentes criados pelo worker. Sem mudar concessões.

20/12 · **G12.4af** sobre `ee576349`. [Substituição do token sem janela ativa](../../tasks/evidencias/169/vinculo-g12.md), 706 aprovados e onze ignorados. G12.4ag e ah, autorizar pedidos e ligar a substituição ao ciclo de vida.

20/12 · **G12.4ae** sobre `bb663084`. [Activity privada do próprio pacote](../../tasks/evidencias/169/vinculo-g12.md), 706 aprovados e onze ignorados. Seguir com autorização de startActivity e identidade do segundo lançamento.

20/12 · **Build 69** sobre 2821ae67. [Worker e CLI](../../tasks/evidencias/043/cli.md) com diagnóstico ART separado. Sem nova sessão. Seguir G12.4ae e manter a recusa de prioridade.

20/12 · **G12.4ad** sobre c75278e5. [Referência Fossify](../../tasks/evidencias/169/vinculo-g12.md) falhou. Corrigir prefixo no worker AET-170, preservar restrição de prioridade, seguir G12.4ae.

20/12 · **G12.2ag** sobre `67e51d44`. [Armazenamento externo ausente no cache de vínculo](../../tasks/evidencias/169/vinculo-g12.md), 705 aprovados e onze ignorados. G9.8 e G12.4, investigar a transição da Activity de entrada para uma classe privada no mesmo processo.

20/12 · **G6.5d** sobre `e7820b65`. [Pesquisa implícita de provedor](../../tasks/evidencias/169/pacotes-g6.md), 704 aprovados e onze ignorados. Mapear IStorageManager 30 e 35 e o estado sem volume externo.

20/12 · **G6.5c** sobre `9dc6d5f0`. [Ausência de serviço no pacote admitido](../../tasks/evidencias/169/pacotes-g6.md), 703 aprovados e onze ignorados. Conferir filtros de provedores da imagem e do pacote para IPM 35. Confirmar os argumentos reais em D.

20/12 · **G12.2af** sobre `e89ce1fa`. [Vínculo e publicação do provedor privado](../../tasks/evidencias/169/vinculo-g12.md), 701 aprovados e onze ignorados. Investigar IPM 14 e 35 antes de assumir criação de serviços. Em D comparar lista, holder e pedido real com a referência.

20/12 · **G10.3s** sobre d3c95521. [QoS nativa](../../tasks/evidencias/169/operacoes-g10.md) restaurada em pthread descartável. Precedência Mach perdeu a classe. Escalonamento do app continua restrito por decisão do mantenedor. Prosseguir G12.2af.

20/12 · **Build 68** sobre 6b52271c. [Retenção da CLI](../../tasks/evidencias/043/cli.md) nos três regimes. 697 testes de biblioteca passaram, onze ignorados. Mantenedor confirmou preservar a restrição de escalonamento. Investigar precedência e QoS na thread isolada, prosseguir com G12.2af. Sem aceite integrado.

20/12 · **G6.5b** sobre `d603186a`. [Consulta de provedor privado](../../tasks/evidencias/169/pacotes-g6.md), 696 aprovados e onze ignorados. G12.2af com AMS 31 antes da lista. Manter a restrição de nice até decisão do mantenedor sobre ADR 021 e AET-030.

20/12 · **G6.5a** sobre `e95a1e5a`. [Consulta de Activity pelo proprietário](../../tasks/evidencias/169/pacotes-g6.md), 695 aprovados e dez ignorados. Investigar os consumidores de 14, 15 e 35 e distinguir as consultas da publicação por AMS 31.

20/12 · **G12.4ac sobre fc861363**. [Quatro logs do Counter](../../tasks/evidencias/170/geometria.md). Geometria igual após AET-170, sem atribuição de causa para qualidade ou resize. Cinco controles locais. Prosseguir G6.7 e manter os controles visuais para D.

20/12 · **G6.7h** sobre `300073d0`. [Lista completa do produto fixado](../../tasks/evidencias/169/pacotes-g6.md), 694 aprovados e dez ignorados. Mapear o consumidor e o ponto de publicação antes de escrever a lista. Aprofundar evidência visual do Counter.

20/12 · **G6.6a e G10.3p sobre 7fd0c7f0**. [user 77](../../tasks/evidencias/169/pacotes-g6.md) no domínio visual após o build 67. 694 unitários passaram e nove ignorados. Exceção de prioridade da Fossify em Hybrid separada da aquisição de preferências. Retomar G6.7h, sem antecipar validação funcional.

20/12 · **G12.2ae sobre f239a758**. [CLI e dashboard 0.7.0+67](../../tasks/evidencias/043/cli.md) com --bench, --repeat e correção de LIST_config. Sem bateria Android. Investigar agora SharedPreferences e UserManager na Fossify, depois prioridade da thread e G6.7h. Manter a distinção entre apresentação, toque, resize e qualidade.

20/12 · **G12.2ad** sobre `e6c2f38f`. [Leitura pública de DeviceConfig](../../tasks/evidencias/169/vinculo-g12.md), 691 aprovados e nove ignorados. Seguir com a instrumentação de AET-043 nos três regimes e retomar G6.7h.

20/12 · **G6.7g** sobre `4f86b50b`. [Grupos suplementares da lista por operação](../../tasks/evidencias/169/pacotes-g6.md), 690 aprovados e nove ignorados. Derivar registros de sistema do inventário verificado e comparar a lista completa de G10, sem instalação ou boot.

20/12 · **G6.7f** sobre `505cd43f`. [Primeiro uso na liberação do worker](../../tasks/evidencias/169/pacotes-g6.md), 689 aprovados e nove ignorados. Revisar a origem dos GIDs de packages.list sem confundir os grupos de processo e os derivados de permissões. Execuções de apps continuam para D.

20/12 · **G6.7e** sobre `a132b2f3`. [Publicação conjunta de réplicas](../../tasks/evidencias/169/pacotes-g6.md), 688 aprovados e nove ignorados. Conectar a transição apenas a uma instalação parada no ponto de uso e conferir os campos observáveis antes de liberar o worker.

20/12 · **G6.7d** sobre `abc6e02c`. [Primeiro uso no ABX do usuário](../../tasks/evidencias/169/pacotes-g6.md), 686 aprovados e nove ignorados. G6.7e · validar a substituição de primário e reserva na mesma geração do armazém, sem alterar transações existentes.

20/12 · **G12.2ac** sobre `bf79d73e`. [Build 66 e evidências manuais do build 65](../../tasks/evidencias/169/regimes.md#build-66). Falha comum anterior ao handshake por statfs sem exportação. Preservar os diretórios e conferir a prontidão no lote D. Seguir em C pelo ABX do usuário 0 no G6.7. Nenhum serviço adicional ou alteração nos regimes de referência.

20/12 · **G6.7c** sobre `163ac1b3`. [Registro da instalação comum](../../tasks/evidencias/169/pacotes-g6.md), 684 aprovados e nove ignorados. Seguir a transição de stopped e nl no ABX do usuário, com preservação de outros registros, antes de publicar réplicas.

20/12 · **G12.4ab / G10.3m** sobre `5fb9dc4d`. [Fontes do worker](../../tasks/evidencias/169/vinculo-g12.md) inspecionadas sem nova dependência de início. Prosseguir G6.7 pelo escritor e pela propriedade da vista privada. Sem boot em C.

20/12 · **G12.5t** sobre `950bc550`. [Modo de toque do display por solicitação](../../tasks/evidencias/169/janelas-g12.md), 682 aprovados e nove ignorados. Conferir no G12.4 os ativos de fonte efetivamente acessíveis ao worker e a inicialização sem região de outro domínio.

20/12 · **Etapa C** sobre `5f4f878d`. [Build 65](../../tasks/evidencias/169/regimes.md#build-65) com 680 testes de biblioteca aprovados, nove ignorados, dois controles privados avulsos e 29 testes do painel. Seguir G12.5 com o produtor de modo de toque e G10.3 por consumidor. Sem execução Android.

20/12 · **G12.2ab** sobre `c40f1135`. [Observação privada do Binder direto](../../tasks/evidencias/169/vinculo-g12.md), 680 aprovados e nove ignorados. Reunir a composição posterior ao build 64 no próximo executável experimental. Sem lançamento Android na etapa C.

20/12 · **G12.2aa** sobre `f7cb4cc6`. [Leitores diferenciais fora do executável](../../tasks/evidencias/169/vinculo-g12.md), 679 aprovados e nove ignorados. A8 · manter contagem explícita e primeiro uso no domínio direto. Conferir término e privacidade do relatório.

20/12 · **G12.2z** sobre `ebc5c8e8`. [Fachadas no endpoint visual](../../tasks/evidencias/169/vinculo-g12.md), 679 aprovados e nove ignorados. G12.2 · separar leitores diferenciais e conferir os caminhos ainda sem consumidor no produto. Depois A8 no domínio direto.

20/12 · **G12.2y** sobre `12e3fcb6`. [Papel SDK e propriedades dos pacotes](../../tasks/evidencias/169/vinculo-g12.md), 678 aprovados e nove ignorados. G12.2z · oferecer as fachadas G10.1 conforme o estado do perfil e manter cada cliente limitado à sessão.

20/12 · **G12.2x** sobre `3cc8a79b`. [PackageManager da instalação admitida](../../tasks/evidencias/169/vinculo-g12.md), 677 aprovados e nove ignorados. G12.2y · inventariar propriedades e papel SDK pelos manifestos fixados. Expandir o controle da fronteira por consumidor.

20/12 · **G12.2w** sobre `44b1f030`. [Oferta local de display](../../tasks/evidencias/169/vinculo-g12.md), 676 aprovados e nove ignorados. G12.2x · derivar dependências por operação do PackageManager e manter as consultas fora do perfil explícitas.

20/12 · **G12.2v** sobre `07da1d0f`. [Build 64](../../tasks/evidencias/169/regimes.md#build-64). CLI ligada ao supervisor de instalações. 675 aprovados e nove ignorados, imagem privada separada e 29 testes do painel. Seguir G12.2 com a auditoria do que ainda não tem consumidor, depois A8 e G10.3 por operação. Execução real em D.

20/12 · **G9.8f** sobre `36c35975`. [Supervisão da janela AppKit](../../tasks/evidencias/169/encerramento-g9.md), 673 aprovados e nove ignorados. G12.2v · conectar a sessão instalada à CLI experimental, preservando o isolamento e o diagnóstico de falhas.

20/12 · **G12.5s** sobre `754e2012`. [Toque e teclado na sessão focada](../../tasks/evidencias/169/janelas-g12.md), 671 aprovados e nove ignorados. G12 · supervisionar apresentação e encerramento, incluindo perda do apresentador, PID e consumo do último recibo.

20/12 · **G12.5r** sobre `8fac354e`. [Coordenadas de gesto no display ativo](../../tasks/evidencias/169/janelas-g12.md), 669 aprovados e nove ignorados. G12.5s · rotear tecla e toque à conexão da janela local focada. Preservar a confirmação de cena remota nos demais regimes.

20/12 · **G12.5q** sobre `9e246cfa`. [Retorno do canal de entrada no compositor](../../tasks/evidencias/169/janelas-g12.md), 668 aprovados e nove ignorados. G12.5r · corrigir geometria de gestos e conectar entrada local por janela, sem impor listener remoto.

20/12 · **G12.5p** sobre `a9b17065`. [Foco no primeiro desenho local](../../tasks/evidencias/169/janelas-g12.md), 666 aprovados e nove ignorados. G12.5q · integrar respostas do canal e prazo do evento mais antigo à espera existente do compositor.

20/12 · **G12.2u** sobre `104e4d59`. [Arquivos privados da sessão instalada](../../tasks/evidencias/169/vinculo-g12.md), 663 aprovados e nove ignorados. G12 · ligar apresentação, entrada, cancelamento e encerramento à sessão privada. A CLI ainda interrompe antes do convidado.

20/12 · **G12.2t** sobre `b706523c`. [Aquisição EGL por demanda da atividade](../../tasks/evidencias/169/vinculo-g12.md), 662 aprovados e oito ignorados. G12.2u · recortar a preparação de arquivos e propriedades da sessão direta por consumidor.

20/12 · **G12.2s** sobre `c671fa26`. [Registro do alocador no consumo visual](../../tasks/evidencias/169/vinculo-g12.md), 660 aprovados e oito ignorados. G12.2t · aquisição EGL por primeira requisição e retirada por EOF.

20/12 · **G12.2r** sobre `8c569e11`. [Supervisão do registro privado](../../tasks/evidencias/169/vinculo-g12.md), 659 aprovados e oito ignorados. G12.2s · ativar alocador somente ao adquirir os canais gráficos do app.

20/12 · **G12.2q** sobre `f7568f19`. [Domínio Binder de uma reserva visual](../../tasks/evidencias/169/vinculo-g12.md), 658 aprovados e oito ignorados. G12.2r · supervisionar o registro até a retirada dos consumidores.

20/12 · **G12.2p** sobre `0129d1d3`. [Prontidão do registro no domínio direto](../../tasks/evidencias/169/vinculo-g12.md), 657 aprovados e oito ignorados. G12.2q · compor domínio privado e papéis, vincular o consumidor de prontidão à abertura.

20/12 · **G12.2o** sobre `18bdaf15`. [Ciclo de vida dos dois filhos de armazenamento](../../tasks/evidencias/169/vinculo-g12.md), 656 aprovados e oito ignorados. G12 · conectar os participantes do domínio privado sem canal gerenciado e verificar posse de propriedades e cancelamento.

20/12 · **G12.2n** sobre `7a6c6231`. [Revogação de CE na espera da atividade](../../tasks/evidencias/169/vinculo-g12.md), 655 aprovados e oito ignorados. G10.3g e G12.2o · delimitar o uso de installd por operação com as contagens existentes e compor os filhos sob demanda.

20/12 · **G12.2m** sobre `075ffb07`. [Concessão de CE e endpoint únicos](../../tasks/evidencias/169/vinculo-g12.md), 654 aprovados e oito ignorados. G12.2n · incorporar revogação à espera existente e preparar vold pelo inventário de diretório.

20/12 · **G12.2l** sobre `117de358`. [Confirmação de armazenamento por sessão](../../tasks/evidencias/169/vinculo-g12.md), 654 aprovados e oito ignorados. G12.2m · transferir o endpoint e a concessão de CE da preparação à atividade. Reusar o inventário de diretório do supervisor.

20/12 · **G12.2k** sobre `27ee424d`. [Escopo da preparação de armazenamento interno](../../tasks/evidencias/169/vinculo-g12.md), 652 aprovados e oito ignorados. G12.2l · enviar a sequência e verificar a concessão privada da mesma sessão.

20/12 · **G12.2j** sobre `1d018dbf`. [Produtor ligado à reserva instalada](../../tasks/evidencias/169/vinculo-g12.md), 650 aprovados e oito ignorados. G12.2k · preservar a autorização do domínio e a ordem entre ICE1, preparação CE por IVold e abertura.

20/12 · **G12.2i** sobre `1201bcb2`. [Comprovante de abertura sob demanda](../../tasks/evidencias/169/vinculo-g12.md), 650 aprovados e oito ignorados. G12.2j · prender a ponta emissora e o descritor do volume à reserva de abertura.

20/12 · **G12.2h** sobre `ac2ce3f9`. [Inspeção de dados instalados sem reconciliação](../../tasks/evidencias/169/vinculo-g12.md), 649 aprovados e oito ignorados. G12.2i · exigir pedido privado na abertura, sem confundir com criação. O desbloqueio continua sob responsabilidade de IVold.

20/12 · **G12.2g** sobre `178df6dc`. [Liberação após publicação](../../tasks/evidencias/169/vinculo-g12.md), 648 aprovados e oito ignorados. G12.2h · derivar createAppData do vínculo instalado e preservar o testemunho independente de installd.

20/12 · **G9.8e** sobre `ec154c7d`. [Saída antes da associação Binder](../../tasks/evidencias/169/encerramento-g9.md), 647 aprovados e oito ignorados. G12.2g · impedir execução convidada antes da publicação e da transferência do controle de encerramento.

20/12 · **G9.8d** sobre `a2dd7120`. [Posse do processo até a drenagem](../../tasks/evidencias/169/encerramento-g9.md), 646 aprovados e oito ignorados. G9.8 · cobrir perda do canal do worker antes de attach no domínio privado. G12 · ligar broker e admissão.

20/12 · **G12.5o** sobre `7871133b`. [Reserva consumida pela abertura direta](../../tasks/evidencias/169/janelas-g12.md), 645 aprovados e oito ignorados. G9.8 · integrar o ciclo do processo com o atendimento da atividade, preservando a recusa de saída prematura. Ligar o broker com reserva em G12.

20/12 · **G12.5n** sobre `93d660d0`. [Reserva de janela antes do PID](../../tasks/evidencias/169/janelas-g12.md), 645 aprovados e oito ignorados. G12.5o · consumir a reserva e o plano juntos na abertura direta.

20/12 · **G12.2f** sobre `e3f3d7d8`. [Plano direto e aquisição dos canais](../../tasks/evidencias/169/vinculo-g12.md), 644 aprovados e oito ignorados. G12.5n · desfazer a dependência circular entre o registro de installd, a prontidão do broker e o PID da janela. Adiar a entrega da projeção até o token da autoridade.

20/12 · **G12.2e** sobre `bd2c8201`. [Identidade antes da criação do processo](../../tasks/evidencias/169/vinculo-g12.md), 644 aprovados e oito ignorados. G12.2f · consumir o plano com a admissão de dados e compor os endpoints privados sob demanda.

20/12 · **G12.2d** sobre `418aba30`. [Admissão direta de armazenamento](../../tasks/evidencias/169/vinculo-g12.md), 644 aprovados e oito ignorados. G12.2e · conferir a identidade completa antes do spawn e compor admissão, projeção e canais do worker.

20/12 · **G12.4aa** sobre e4e13afa, [build 63](../../tasks/evidencias/169/regimes.md#build-63). Counter e Calculadora chegam ao plano sem processo. 643 testes de biblioteca, oito ignorados, mais um perfil e 29 do painel. Segue G12.2d para reaproveitar o testemunho de installd e as verificações de dados do app no caminho direto.

20/12 · **G12.4z** sobre 0bef0390, [build 62](../../tasks/evidencias/169/regimes.md#build-62). Counter chega à preparação do lançamento, Calculadora recusa alias. 642 testes de biblioteca, oito ignorados, mais um perfil e 29 do painel. Segue G12.4aa para ActivityInfo do alias e depois a composição do processo sem SystemServer.

20/12 · **G12.4y** sobre `940059ab`. [Visibilidade da origem no registro do lançamento](../../tasks/evidencias/169/vinculo-g12.md), 642 aprovados e oito ignorados. G12.4z · compor a preparação da CLI com InitialActivity e conferir o ponto de parada anterior ao processo.

20/12 · **G12.4x** sobre `e451d15e`. [Memória reduzida por consumidor](../../tasks/evidencias/169/vinculo-g12.md), 641 aprovados e oito ignorados. G12.4y · determinar visibilidade do shell no registro ABX já verificado.

20/12 · **G12.4w** sobre `57a7720e`. [Configuração inicial da sessão visual](../../tasks/evidencias/169/vinculo-g12.md), 640 aprovados e oito ignorados. G12.4x · resolver propriedades do lançamento por consumidor e determinar a origem visível do shell no registro de pacotes.

20/12 · **G12.4v** sobre `1bf6a169`. [Idioma e direção do layout](../../tasks/evidencias/169/vinculo-g12.md), 640 aprovados e oito ignorados. G12.4w · construir a configuração inicial sem importar a estrutura da referência.

20/12 · **G12.4u** sobre `03cc2d51`. [Entrada e modo de interface do produto](../../tasks/evidencias/169/vinculo-g12.md), 638 aprovados e oito ignorados. G12.4v · resolver idioma e direção do layout do usuário visual.

20/12 · **G12.4t** sobre `ae277e0a`. [Densidade estável da imagem](../../tasks/evidencias/169/vinculo-g12.md), 636 aprovados e oito ignorados. G12.4 · compor campos de entrada e cor segundo o perfil de dispositivos, além de localizar preferências de idioma e modo de interface.

20/12 · **G12.4s** sobre `497b4736`. [Perfil lógico do produto](../../tasks/evidencias/169/vinculo-g12.md), 634 aprovados e oito ignorados. G12.4t · obter a densidade do dispositivo das propriedades efetivas do produto com precedência r1.

20/12 · **G12.2c** sobre `2dba2e0e`. [Produto visual sem adaptador](../../tasks/evidencias/169/vinculo-g12.md), 633 aprovados e oito ignorados. G12.4 · unificar a origem do display da sessão e compor o perfil de configuração sem copiar a captura de referência.

20/12 · **G12.2b** sobre `661c64ad`. [Atendimento visual e controle de encerramento](../../tasks/evidencias/169/vinculo-g12.md), 632 aprovados e oito ignorados. G12.2c · selecionar as propriedades do produto visual na composição sem canal de lançamento gerenciado e conferir o dono do display antes da alteração das propriedades.

20/12 · **G12.2a** sobre `27396aa2`. [Permissões no endpoint de atividades](../../tasks/evidencias/169/vinculo-g12.md), 631 aprovados e oito ignorados. G12.2b · reunir publicação de activity, activity_task e window no atendimento com encerramento conduzido pelo dono da sessão.

20/12 · **G12.3c** sobre `574fde27`. [Oferta de Settings na sessão visual](../../tasks/evidencias/169/settings-g12.md), 630 aprovados e oito ignorados. G12.2 · conectar a autoridade de permissões à operação 257 com identidade autenticada e recusas explícitas.

20/12 · **G12.3b** sobre `245f850f`. [Aquisição explícita do provedor](../../tasks/evidencias/169/settings-g12.md), 629 aprovados e oito ignorados. G12.3c · compor a oferta da imagem antes do atendimento, mantendo a aquisição no pedido 30.

20/12 · **G12.4r** sobre `a079c934`. [Preferências de fonte da sessão](../../tasks/evidencias/169/vinculo-g12.md), 629 aprovados e oito ignorados. Encaminhamento corrigido na G12.3b. O pedido Binder não abre arquivos.

20/12 · **G10.3f** sobre `21ae4af6`. [Gênero gramatical por consumidor](../../tasks/evidencias/169/operacoes-g10.md), 628 aprovados e oito ignorados. G12.4 · derivar escala e peso de fonte das tabelas da sessão sob a mesma prova de imagem.

20/12 · **G10.3e** sobre `21a261ca`. [Escala de animação por consumidor](../../tasks/evidencias/169/operacoes-g10.md), 627 aprovados e oito ignorados. Projetar a configuração gramatical por aplicativo antes do vínculo e do lançamento.

20/12 · **G12.4q** sobre `81df0867`. [Vínculo do processo visual](../../tasks/evidencias/169/vinculo-g12.md), 625 aprovados e oito ignorados. G10.3 · mapear consumidores da configuração por operação e permissão antes de compor o perfil visual.

20/12 · **G12.4p** sobre `8b787201`. [Processo e controlador do adaptador](../../tasks/evidencias/169/vinculo-g12.md), 624 aprovados e oito ignorados. Compor os modelos de vínculo e lançamento com os relógios de processo da G12.4 e associá-los ao filho admitido.

20/12 · **G12.4o** sobre `b27bbfc6`. [Fontes pré-instaladas do worker visual](../../tasks/evidencias/169/vinculo-g12.md), 623 aprovados e oito ignorados. Compor o vínculo antes da partida do worker, com relógios do processo, configuração e lançamento derivados dos dados da sessão.

20/12 · **G12.4n** sobre `341a4daf`. [Build 61](../../tasks/evidencias/169/regimes.md#build-61). Counter e calculadora chegam a 20 entradas de coreSettings e encerram com 3 antes do processo. Biblioteca 622 aprovados e oito ignorados, painel 29 aprovados. Investigar a inicialização de fontes no vínculo visual e a composição do lançamento. Seguem 56/86 e 212/407.

20/12 · **G12.4m** sobre `af73c5fc`. [Leitor admitido e índice sob demanda](../../tasks/evidencias/169/vinculo-g12.md), 621 aprovados e oito ignorados. Preparar a projeção na CLI instalada em G12.4n, ainda sem iniciar um worker.

20/12 · **G12.4l** sobre `299110dc`. [Estrutura ABX de SettingsState](../../tasks/evidencias/169/vinculo-g12.md), 620 aprovados e oito ignorados. Vincular a leitura das quatro tabelas à instância instalada e ao diretório do usuário 0. Tratar apenas a ausência comprovada de Config como tabela vazia.

20/12 · **G12.4k** sobre `ec71dc82`. [Precedência de DeviceConfig](../../tasks/evidencias/169/vinculo-g12.md), 619 aprovados e oito ignorados. Tratar o segundo elemento namespaceHashes do SettingsState nos ABX instalados e conferir a ausência de settings_config.xml antes de ligar as tabelas.

20/12 · **G12.5m** sobre `ef4af0d1`. [Confirmação de registro do compositor](../../tasks/evidencias/169/janelas-g12.md), 618 aprovados e oito ignorados. Compor os insumos de settings para o vínculo em G12.4, mantendo DeviceConfig separado das tabelas diretamente legíveis.

20/12 · **G12.5l** sobre `6ac6b3ec`. [Plano do display no supervisor](../../tasks/evidencias/169/janelas-g12.md), 617 aprovados e oito ignorados. Ordenar a aquisição de SurfaceFlingerAIDL pelo publicador. A composição do processo permanece pendente.

20/12 · **G12.5k** sobre `323ee1df`. [Canais locais e PID do supervisor](../../tasks/evidencias/169/janelas-g12.md), 616 aprovados e oito ignorados. Vincular o plano de janelas ao display concedido, conferir política e passar a projeção ao compositor no supervisor.

20/12 · **G12.4j** sobre `0192cade`. [Mapa de fontes no broker](../../tasks/evidencias/169/vinculo-g12.md), 615 aprovados e oito ignorados. Seguir com a identidade local no supervisor da G12.5 e a entrega do plano ao compositor.

20/12 · **G12.1d** sobre `67794584`. [Entrega de geração ao leitor](../../tasks/evidencias/169/settings-g12.md), 614 aprovados e oito ignorados. G12.1 implementada no broker. AET-169 com 56/86 e Pós-M06 com 212/407 (52%). Seguir com o mapa de fontes no vínculo. A integração da sessão segue pendente.

20/12 · **G10.3d** sobre `86917e8e`. [Primeiro uso por dono e consumidor](../../tasks/evidencias/169/operacoes-g10.md), 613 aprovados e oito ignorados. Provar a transferência da geração na G12.1d. As 89 responsabilidades seguem em análise.

20/12 · **G12.1c** sobre `2c6751f5`. [Identidade e região no broker](../../tasks/evidencias/169/settings-g12.md), 612 aprovados e oito ignorados. Separar ofertas por endpoint na G10.3 e provar a entrega de geração no broker.

20/12 · **G12.1b** sobre `9ea76b68`. [Provedor no endpoint de atividades](../../tasks/evidencias/169/settings-g12.md), 610 aprovados e oito ignorados. Delimitar o novo papel interno no broker pelo app, operação e nó sem ampliar as permissões de outros participantes.

20/12 · **G12.1a** sobre `0aa0b0a1`. [Aquisição da região por operação](../../tasks/evidencias/169/settings-g12.md), 609 aprovados e oito ignorados. Compor o nó anônimo do provedor no endpoint da atividade e restringir a região no broker sem ampliar as operações permitidas.

20/12 · **G9.8c** sobre `017353fb`. [Confirmação consumida pelo worker](../../tasks/evidencias/169/encerramento-g9.md), 607 aprovados e oito ignorados. Seguir com a composição de settings na G12.1, com escopo de leitura por consumidor, nó e operação. G9.8 aguarda a ligação ao processo Android.

19/12 · **G9.8b** sobre `9c9fe2eb`. [Pedido de encerramento do proprietário](../../tasks/evidencias/169/encerramento-g9.md), 606 aprovados e oito ignorados. Vincular a confirmação de destruição ao PID e à sequência do worker e coletar o status com a infraestrutura existente.

19/12 · **G9.8a** sobre `a29e6c67`. [Drenagem da atividade](../../tasks/evidencias/169/encerramento-g9.md), 605 aprovados e oito ignorados. Levar o pedido de encerramento ao laço Binder sem thread de espera adicional e limitar o prazo da drenagem.

19/12 · **G12.5j** sobre `8fdf2b5d`. [Posse do plano de janela](../../tasks/evidencias/169/janelas-g12.md), 604 aprovados e oito ignorados. G9.8, verificar a morte do processo e a drenagem de referências no encerramento, preservando a distinção entre destruição e saída efetiva.

19/12 · **G12.5i** sobre `fd33fcf2`. [Primeiro desenho pelo token](../../tasks/evidencias/169/janelas-g12.md), 604 aprovados e oito ignorados. Retirar o empréstimo prolongado de Start no compositor. Manter somente os dados da janela enquanto a autoridade de atividades consome o plano.

19/12 · **G12.5h** sobre `99555d6a`. [Publicação da referência remota](../../tasks/evidencias/169/janelas-g12.md), 603 aprovados e oito ignorados. Usar o próprio token como destino da notificação de desenho, com identidade do compositor e sem fila paralela.

19/12 · **G12.5g** sobre `c97706b3`. [Roteamento no compositor](../../tasks/evidencias/169/janelas-g12.md), 601 aprovados e oito ignorados. Implementar a ponta de publicação e a retenção de window no vínculo, sem depender de consulta pelo app.

19/12 · **G12.5f** sobre `14d634fb`. [Janela derivada do lançamento](../../tasks/evidencias/169/janelas-g12.md), 599 aprovados e oito ignorados. Compor window no serviço do compositor somente com admissão explícita e separar os cookies de morte.

19/12 · **G12.5e** sobre `48c810ed`. [Canal de entrada no domínio Binder](../../tasks/evidencias/169/janelas-g12.md), 598 aprovados e oito ignorados. Derivar a janela do plano de atividade e verificar o PID no primeiro desenho.

19/12 · **G12.5d** sobre `5650db94`. [Identidade do token da atividade](../../tasks/evidencias/169/janelas-g12.md), 597 aprovados e oito ignorados. Próximo passo delimitar a resposta com canal de entrada no broker por autoridade e consumidor.

19/12 · **G12.5c** sobre `6b51aa39`. [Roteamento no modelo](../../tasks/evidencias/169/janelas-g12.md), 596 aprovados e oito ignorados. Próximo passo tratar a identidade do token da atividade visto pelo compositor, sem aceitar um número de nó como handle.

19/12 · **G12.5b** sobre `eb024c99`. [Liberação de referências](../../tasks/evidencias/169/janelas-g12.md), 595 aprovados e oito ignorados. Seguir com o roteamento por sessão e o contador do compositor.

19/12 · **G12.5a** sobre `cfeee997`. [Identidade](../../tasks/evidencias/169/janelas-g12.md#identidade-da-sessão) conferida no modelo, 595 aprovados e oito ignorados. Próximo passo equilibrar watch e forget dos callbacks e janelas. Depois compartilhar o contador do compositor, rotear sessões e resolver o token da atividade no domínio receptor.

19/12 · **G12.4i** sobre `12287a84`. [Densidades](../../tasks/evidencias/169/vinculo-g12.md#densidade-do-dispositivo) do dispositivo e display separadas. 594 aprovados, oito ignorados. G12.4 aberto para composição de sessão. Avançar na fronteira entre janela e compositor G12.5, UID/PID nas chamadas síncronas e contador de nós compartilhado.

19/12 · **Build 60** sobre `464f281a`. [G7.3b](../../tasks/evidencias/169/regimes.md#build-60) projetou permissões nos dois volumes instalados. 593 aprovados, oito ignorados. Controle dos arquivos fixados aprovado separadamente. Seguir com CompatibilityInfo do vínculo e a escala do G9.9, mantendo o display parametrizado.

19/12 · **G7.3a** sobre `bf7da36d`. [Permissões](../../tasks/evidencias/169/regimes.md#permissões-por-operação) com publicação só no sucesso. 593 aprovados e sete ignorados. Compor com o framework-res e as duas fontes de regras de divisão do perfil.

19/12 · **Build 59** sobre `2e262ffb`. [G12.4h](../../tasks/evidencias/169/regimes.md#build-59) preparou ApplicationInfo e compatibilidade para o Counter e a Calculadora. 592 aprovados, sete ignorados. Seguir com a aplicação do G7 ao pacote instalado, sem inferir features desconhecidas. Alias da Calculadora segue fora do launcher G12.4d.

19/12 · **G12.4g** sobre `c48804c0`. [Compatibilidade](../../tasks/evidencias/169/vinculo-g12.md#mudanças-de-compatibilidade) calculada no modelo, 590 aprovados, sete ignorados, controle da imagem aprovado separadamente. Seguir com o ApplicationInfo do vínculo e o relógio de createTimestamp. Conferir a preparação no caminho local antes de abrir o processo.

19/12 · **G12.4f** sobre `6b0ae00c`. [Transação inicial](../../tasks/evidencias/169/vinculo-g12.md#transação-inicial) derivada no modelo. 588 aprovados, seis ignorados. Seguir com os conjuntos disabled e loggable de bindApplication a partir dos XML efetivos de AET-170.

19/12 · **G12.4e** sobre `86084d54`. [Intent visual](../../tasks/evidencias/169/vinculo-g12.md#intent-visual) conferido com #22 e controles locais. 587 aprovados, seis ignorados. Compor LaunchActivityItem usando o vínculo, a geometria e o referrer filtrado. Identidade dinâmica vem da sessão.

19/12 · **G12.4d** sobre `ef705ad5`. [ActivityInfo](../../tasks/evidencias/169/vinculo-g12.md#atividade-inicial) coincide com a captura G9. 585 aprovados, seis ignorados. Próximo passo projetar Intent e os campos da transação de lançamento, sem inventar identidade ou handles.

19/12 · **Build 58** sobre `b109dc14`. [G6.7b](../../tasks/evidencias/169/regimes.md#build-58) recuperou PackageState do Counter sob lease. 582 unitários aprovados, seis ignorados. Seguir com ActivityInfo de G12.4d. Ainda faltam o escritor, o vínculo e o processo.

19/12 · **Build 57** sobre `3a999b0a`. [G6.7a](../../tasks/evidencias/169/regimes.md#build-57) confere o UID e o APK instalados do Counter. Seguir com as restrições do usuário 0 no mesmo volume e ActivityInfo em G12.4d. Sem escritor temporário nem abertura QuickCore.

19/12 · **Build 56 experimental** sobre `3dacd5e0`. [Uso e limites](../../tasks/evidencias/169/regimes.md). SystemServer padrão. Hybrid compartilha a periferia já hospedada. QuickCore chega ao registro da plataforma sem iniciar Android. Próximo passo G6.7/G12, recuperar o UID da instalação sob lease e conferir o vínculo com o APK. Manter a recusa em vez de conceder identidade presumida.

19/12 · **G12.4c** sobre `bf12d73d`. [Geometria do display](../../tasks/evidencias/169/vinculo-g12.md#geometria-do-display). 580 aprovados, seis ignorados. Pendente derivar ActivityInfo do lançamento a partir do G6 e integrar o modelo. Prioridade do mantenedor para a CLI experimental dos três regimes.

19/12 · **G12.4b** sobre `f441aaf1`. [Cópia inicial de coreSettings](../../tasks/evidencias/169/vinculo-g12.md#configurações-iniciais) conferida no modelo, 577 aprovados e seis ignorados. Faltam insumos da sessão e composição. Próximo passo G12.4c, derivar a configuração do display compartilhada entre vínculo, atividade e janela, sem fixar geometria.

19/12 · **G12.4a** sobre `4367da77`. [Vínculo do processo](../../tasks/evidencias/169/vinculo-g12.md). Projeção de serviços e transporte de fontes no modelo, 574 aprovados e seis ignorados. Próximo recorte independente de janela é o snapshot de coreSettings com o dono G8. Distinguir Secure, System e Global persistidos, DeviceConfig e padrões do produto.

19/12 · **G12.3 implementada** sobre `d893002d`. [Modelo da imagem e reprodução](../../tasks/evidencias/169/settings-g12.md). 55/86 na AET-169, 211/407 no Pós-M06. A comparação explícita do APK com a captura passou. G12.4 deve compor serviços já disponíveis, configuração, coreSettings e fontes sem duplicar estado ou adquirir por especulação. Sem boot de validação.

19/12 · **AET-169 C, G10.3b–c** sobre `b78ed680`. [43 relações, 59 consultas, cinco ausências e vínculo](../../tasks/evidencias/169/operacoes-g10.md). Testes locais 570 aprovados, cinco ignorados. G10.3 segue aberta para composição sob demanda. Próximo recorte independente de tela é G12.3, comparar a imagem e a captura do SettingsProvider antes de admitir metadados privilegiados. Não ampliar a admissão de APK de usuário. G9.8 depende de G12 e G10.2 exige referências. O painel acompanha eventos de suítes, sem eventos artificiais para a etapa C.

19/12 · **AET-169 etapa C, G10.3a** sobre `30632fe8`. [Inspeção e reprodução](../../tasks/evidencias/169/ofertas-g10.md). As 89 responsabilidades têm 92 nomes identificados. Nas seis aberturas do build 55 houve 87 ofertas por sessão para esse grupo e nenhum primeiro despacho observado. A2 preserva nomes com ponto. G10.3 segue aberta. O cruzamento com A4 em seguida a `6d0930c7` vinculou 43 arestas a 21 classes. Próximo recorte independente de janela é conferir as condições dos cinco ausentes e revisar `deviceidle`, `jobscheduler`, `device_identifiers` e `uri_grants` no fluxo de atividades antes de compor as ofertas. Não confundir tentativa de publicação com autorização ou prontidão.

AET-170 em `b9f4fc45` e `30632fe8`. Parâmetros de largura e altura preservados no broker, 16/16 unitários de identidade visual. Geometrias calibradas do Counter restritas à instrumentação. G10.2 aguarda chamadas observadas. Permanecem as pendências da retomada abaixo.

19/12 · **AET-169 etapa C, AET-170 passo 3 implementado** em `quickcore/aet-169`, base `dba0317a`. O último commit anterior corrigiu a espera da concessão do volume na AET-149. A investigação parou na escolha de `--visual-preview`. Sem alterações rastreadas na retomada, `website/` local preservado. Última sessão fixada `20261219-231814-art-specialization`, exit 3 por tela bloqueada.

- O preview usa `live.swift`. A geometria vem do segmento autorizado. Corrigidos também Layout, Input, Counter e comparador. [Comandos e resultados](../../tasks/evidencias/170/geometria.md). Sem bateria funcional. Pós-M06 em 210/407, 2/29 tarefas encerradas. AET-169 em 54/86.
- Seguir com G10.3, distinguindo classes da B2, nomes publicados e aquisição real na AET-125. G10.2 requer chamadas observadas. G9.8 depende de G12. Híbrido e QuickCore ainda recusados até a composição G11/G12. Não iniciar D por serviço.
- AET-170 mantém 1b(b) em lote próprio, passo 6 parcial, controles com override e nova captura pendentes. O total de IDs depende dos APEX ativos. Comparar os IDs, não só a quantidade. M00 somente no encerramento autorizado.

**Regra do mantenedor (18/12):** a campanha segue sem parar, inclusive sem supervisão. Ao concluir a admissão da calculadora (AET-149, builds 38–41, com bateria funcional), voltar imediatamente às otimizações estruturais do Pós-M06, mantendo a cadência da bateria de APKs externos.

19/12 · **AET-170 passo 1b (a): compatconfig do APEX do ART** (branch `quickcore/aet-169`).

- **Feito:**
  - O XML do ART fica fixado e publicado em `/apex/com.android.art/etc/compatconfig`. O system_server o lê e registra 289 mudanças, antes 273 (lote `aet-170/20261219-231045-apex-compatconfig`, fixado).
  - O passo 6 ganhou a classificação da reflexão do probe. Lista pública de flags do Android 15 (sha256 40134e20…): `sRendererEnabled` é `blocked`, e as 4 chamadas posteriores são `unsupported`.
- **Pendente:**
  - Passo 1b (b): o XML do tethering, pelo laboratório.
  - Conferir a lista do pedido ao zygote (69 ids para target 35).
  - Passo 6, primeiro recorte (commit b4d92ccc): o app admitido parte com a política de API oculta ligada, e o probe aplica o target e as mudanças do ART (`visual: art target=36 disabled=[166236554]`). Falta a validação com janela (calculadora 10/10 e 9/9, Counter) e o controle positivo de um membro `blocked` negado. Home e a Activity Probe ficam para o segundo recorte.
  - Repetir as sessões com janela quando a tela estiver desbloqueada.
- **Reprodução:** `sh tests/fixtures/aosp-profile/compat_config.sh` e, depois, `target/release/aether run org.fossify.math -l --hold 30` com `grep CompatConfig <sessão>/managed.stderr`.

19/12 · **AET-149 recolhimento do domínio Binder e AET-170 roteiros em 1080×2400** (branch `quickcore/aet-169`).

- **Feito:**
  - Roteiros da calculadora na escala 1,0: entrada 10/10 (15) e reabertura 9/9 (72). Os três controles foram recusados pelos motivos declarados (lotes `20261219-220302-calculator-snapshot` e `20261219-220756-calculator-controls`, fixados).
  - AET-149: o `Broker` recolhe os serviços antes da autoridade. Isso elimina o SIGABRT do apexd no caminho de falha. O teste `broker_reaps_services_before_the_authority` falha sem a correção. Com o binário corrigido, 0 de 4 sessões abortaram (lote `20261219-225815-broker-reap`, fixado).
  - Lib: 566 testes aprovados e 5 ignorados. A intermitência de volume foi registrada na AET-149.
- **Bloqueio:** a tela bloqueou por inatividade (`screen_locked=1`). O caminho em ordem com o binário corrigido espera uma sessão desbloqueada.
- **Pendente:**
  - Quando a tela estiver desbloqueada: `sh tasks/evidencias/118/script_controls.sh target/audit-bin/aether` e o roteiro de entrada; depois, a descoberta G10.2 com o roteiro.
  - AET-170 passos 4 e 5. Passo 6, novo, em investigação: o worker do app inicia o ART com target `kUnset`, política de API oculta `kDisabled` e nenhuma mudança desabilitada. No r1, um app de usuário recebe o próprio target, a política 2 e a lista do `applicationInit`. Antes de escolher a alternativa, mapear a reflexão do `FrameworkProbe` e o caminho da lista do zygote até o worker.
  - M00 no encerramento.
- **Reprodução:** `env AETHER_APP_SCRIPT=$PWD/tasks/evidencias/118/calculator-input-1080x2400.script target/audit-bin/aether run org.fossify.math -l --hold 120` (binário `cargo build --release --locked --features counter-audit`, copiado para `target/audit-bin/`).

19/12 · **AET-171 e AET-170 passo 4a** (branch `quickcore/aet-169`).

- **Feito:**
  - AET-171: as instalações voltam a abrir depois da reinicialização, que renumerou o volume.
  - AET-170 4a: os perfis do zygote, o `packages.list` e o `session.py` seguem a configuração de compatibilidade, e o zygote aceita o `--disabled-compat-changes`. Calculadora e Counter abriram em 1080×2400 (lote `20261219-215927-discover-g10`, fixado). [Releitura de 21/12](../../tasks/evidencias/169/operacoes-g10.md#verificação-da-descoberta-com-roteiro-21122026): 8 e 7 exceções não capturadas, sem aprovação pelo ADR 084.
  - G10.2, descoberta: na abertura, a calculadora não chama nenhuma das 12 fachadas. A contagem está em `tasks/evidencias/169/binder-count-discover-g10.tsv`.
- **Pendente:**
  - G10.2: uma sessão com interação, pelo build `counter-audit` e o roteiro da calculadora, para achar chamadas às fachadas.
  - AET-170: a lista de mudanças desabilitadas no ART, o passo 4 (overrides) e o passo 5.
  - A M00 das AET-170 e 171 no encerramento do lote.
- **Reprodução:** `python3 tasks/evidencias/169/capture_g10.py $PWD/target/release/aether target/differential/suites/aet-169/<UTC>-discover-g10 discover`.

19/12 · **AET-169 G9.9.3b.2–4: janela de app, despachante e sessão de janelas** (branch `quickcore/aet-169`).

- **Feito:**
  - G9.9.3b.2: camada da janela de app na autoridade de janelas (`display/window_authority.rs`).
  - G9.9.3b.3: conexão de entrada por janela (`display/input_dispatcher.rs`).
  - G9.9.3b.4: sessão de janelas (`display/window_session.rs`), com `addToDisplayAsUser`, `relayout`, `finishDrawing`, callback de voltar e `remove`. Os codecs novos são a `Transaction` pós-desenho e o `OnBackInvokedCallbackInfo`. O `SurfaceControl` passa a levar nós locais. Com isso, G9.9 está completo na etapa C.
  - Roadmap: o Pós-M06 conta as tarefas de otimização da campanha (150–152, 156, 157, 168–170). O MARCOS mostra as subtarefas marcadas.
  - Lib: 564 testes aprovados e 5 ignorados. Clippy limpo nas duas configurações.
- **Pendente:**
  - G12.5: compor a sessão no serviço hospedeiro do SurfaceFlinger. Isso inclui o contador de nós comum, o `window_drawn` e a regra do domínio para o `input_channel`.
  - G9.8, G10.2–G12 e as etapas D–G.
  - AET-170 passos 4 e 5, que são validação em lote.
- **Reprodução:** `CARGO_INCREMENTAL=0 cargo test --release --features keystore --lib window_session`.

19/12 · **AET-169 G9.9.3b.1 e AET-170 passos 1–3** (branch `quickcore/aet-169`).

- **Feito:**
  - G9.9.3b decidido como aplicação da ordem do ADR 085, sem ADR novo: camada e cena na autoridade de display, entrada por despachante Rust. A condição de revisão está na tarefa.
  - G9.9.3b.1: codec r1 do `InputMessage` (`display/input_message.rs`), com 8 testes que repetem o `StructLayout_test.cpp`.
  - AET-170 passo 1: os 8 XML de `compatconfig` da imagem de `reference.lock` (`src/core/app/activity/compat_config.lock`, `tests/fixtures/aosp-profile/compat_config.sh`), no armazém. A publicação espera o passo 3.
  - Lib: 549 testes aprovados e 5 ignorados. Clippy limpo nas duas configurações.
- **Pendente:**
  - AET-170: passos 1, 2 e 3a–3d feitos. Os XML são publicados, e cena, apresentação, presenter, broker e harnesses visuais tiram a extensão da escala. Faltam o passo 4 (controles com override) e o 5 (nova captura de referência e M00), que são validação em lote. A tarefa registra a conferência do caminho não interativo para a etapa D. **O build deste branch roda o Counter em escala 1,0**, então capturas e matrizes antigas em 0,9 deixam de ser a referência.
  - G9.9.3b.2–4: camada da janela no estado da cena, despachante e sessão.
- **Reprodução:** `tests/fixtures/aosp-profile/compat_config.sh` e `CARGO_INCREMENTAL=0 cargo test --release --features keystore --lib`.

19/12 · **AET-169 etapa C: G9.9 (janelas e display) no branch `quickcore/aet-169`** (último commit eb086568).

- **Feito:**
  - G9.9.1: `display` 1/5/41/55 (`display/display_manager.rs`), 17 respostas byte a byte.
  - G9.9.2: `window` 4/41/73 (`display/window_manager.rs`), com sessões por processo iniciado.
  - G9.9.3a: codecs r1 da sessão (`display/window_parcels.rs`), com `addToDisplayAsUser` e os dois `relayout` byte a byte.
  - G9.9.4: `window_drawn()` na autoridade de atividades, com os dois `scheduleEnterAnimationComplete`.
  - Lib: 540 testes aprovados e 5 ignorados. Clippy limpo.
- **Descoberta:** [AET-170](../../tasks/170-configuracao-de-compatibilidade.md). A sessão não tem `etc/compatconfig`, e o r1 habilita mudanças desconhecidas. Toda mudança `@Disabled` fica ativa, e o Counter roda com escala 0,9. Os codecs tomam a escala como entrada. A correção é um build próprio, com nova captura de referência.
- **Pendente:**
  - G9.9.3b: dono da camada e do canal de entrada sem `system_server`, com ADR antes de implementar. As opções estão na tarefa.
  - G9.8, G10.2 (captura com app do catálogo), G10.3, G11 e G12.
- **Próximo:** propor o ADR do G9.9.3b. Antes, medir na referência a ordem `addToDisplay` → `setInputWindows` → `finishDrawing` e o formato `InputMessage` r1.

19/12 · **AET-169 etapa C: G9 e G10.1 no branch `quickcore/aet-169`** (último commit 18b5f07c).

- **Feito:**
  - G9.1: captura de referência `20261219-160644-capture-g9` (fixada com `.keep`), na fixture `tests/fixtures/quickcore/r1-counter-captures-g9.txt`.
  - G9.2–G9.7: codificadores de `bindApplication` e `ClientTransaction` (`activity/`), autoridade de atividades (`activity/authority.rs`) e `getContentProvider("settings")`. A reencenação dá as 13 respostas e as 7 chamadas ao app, byte a byte.
  - G8.5: o holder do provedor de settings.
  - G10.1: as cinco fachadas observadas (`facades.rs`), com as 9 respostas e o `onStartInputResult` byte a byte.
  - Lib: 530 testes aprovados e 5 ignorados. Clippy limpo nas duas configurações.
- **Pendente:**
  - G9.8: saída do processo, com o G12.
  - G9.9: acoplamento de janelas (`window` 4/41/73, `IWindowSession` 2/4/6/10/40, `display` 1/5/41/55, `IApplicationThread` 44).
  - G10.2: 12 fachadas da B2 sem chamada no Counter, que precisam de captura com um app do catálogo.
  - G10.3: ofertas pela AET-125.
  - G11, G12.1–G12.4, G6.6/G6.7 e G7.5/G7.6.
- **Próximo:** G9.9. Primeiro, ler o r1 de `IWindowSession.addToDisplayAsUser`/`relayout` e de `IDisplayManager.getDisplayInfo`, e o que a autoridade gráfica Rust (`subsystems/android/display`) já responde. Depois decidir com a captura o que fica com ela e o que fica com a autoridade de atividades.

19/12, 23h30 · **AET-169 etapa C: G5 a G8 no branch `quickcore/aet-169`** (último commit 3c90ed15).

- **Feito:**
  - G5 parcial: `ApplicationInfo` e `PackageInfo` r1 (`package/parcel_info.rs`) e o `Bundle` de settings (`settings/bundle.rs`), byte a byte contra a captura.
  - G6.1–G6.5: manifesto com padrões r1, estado de instalação, derivação de `ApplicationInfo`/`PackageInfo`, recursos do sistema e a autoridade de pacotes (`package/authority.rs`). Os 12 pedidos capturados recebem as 12 respostas capturadas.
  - G7.1–G7.4: definições de `framework-res`, permissões pedidas e divididas, concessões de instalação e `checkPermission` (`permissions/`).
  - G8.1–G8.4 e G8.6: autoridade de settings somente leitura (`settings/`), `GET_global` com `enforceSettingReadable`, tabela r1 de chaves gerada por `tests/differential/settings_tables.py` e `MemoryIntArray` criado pelo hospedeiro.
- **Pendente:** G6.6 e G6.7 (usuários e escritor único, com G9/G12), G7.5 e G7.6 (AppOps, URI e permissões em tempo de execução), G8.5 (com o G9), G9, G10, G11 e G12. O G12.1 admite a região de settings do principal da autoridade no broker.
- **Próximo:** G9 atividades. A captura do G5 só selecionou códigos nomeados. O G9 precisa de uma nova captura de referência com `IActivityClientController`, `IApplicationThread` 41/44/54 e `IActivityTaskManager` 17 (`AETHER_TEST_BINDER_CAPTURE`).
- **Verificações:** só `cargo check`, clippy e testes unitários. A lib tem 520 aprovados e 5 ignorados.
- **Módulos novos:** todos levam `expect(dead_code)` até a composição do G12.

19/12, 21h00 · **AET-169 etapa C em andamento no branch `quickcore/aet-169`** (último commit df9c80b0; a `main` fica em 7ed14ac4).

- **Feito:**
  - G1, instrumentos:
    - I-169-1 no apresentador (a6b33635);
    - contador Binder `AETHER_BINDER_COUNT=1` e `contrato ausente`, com `tests/differential/binder_count.py` (a0692b2d);
    - manifesto `regime.json`.
  - G2 parcial (da291425): `aether run --regime systemserver|hybrid|quickcore`, com recusa explícita de `hybrid` e `quickcore` até o G11 e o G12.
  - G4 (df9c80b0): `tests/differential/aidl_tables.py` e `aidl/r1-transactions.tsv`, com 1316 métodos de 15 interfaces. Os códigos do Counter resolvem para o fluxo esperado.
- **G3:** a chamada síncrona de dentro de `answer` está em `tasks/evidencias/169/patches/g3-host-service-call.patch`. Ela entra com o primeiro consumidor (critério 1 do QGK §18).
- **Próximo:** G5 e G6 juntos, porque o codificador de Parcelables só tem consumidor com a autoridade de pacotes.
  - O layout r1 de `ApplicationInfo` e `ActivityInfo` já está decodificado em `src/subsystems/android/binder/host_service/launch/info.rs`. Ele serve de referência e de teste de ida e volta.
  - O limite de parcel é 28 KiB (`MAX_PARCEL`).
  - Os códigos a atender primeiro são os do Counter: `package` 3, 9, 20, 104, 110, 145 e 209.
- **Verificações da C:** só `cargo check`, clippy e testes unitários. As 483 da lib e as 10 do bin passam.
- **Reprodução das tabelas AIDL:** baixe as 15 fontes de android-15.0.0_r1 listadas no cabeçalho do TSV, com os digests, e rode `python3 -I tests/differential/aidl_tables.py <arquivos>`.

19/12, 18h00 · **AET-169 etapa B concluída: arquitetura, matriz, apresentação, regimes, plano, reavaliação e validação.** Base 034c08f7.

- **Documento:** [docs/architecture/quickcore.md](../architecture/quickcore.md), revisão 2. Incorpora as nove correções da revisão externa aprovada pelo mantenedor:
  - o QuickCore compõe, e a semântica fica nos subsistemas;
  - o Service Manager só resolve nomes;
  - transação oneway sem PID;
  - operações do QGK completas;
  - resolução genérica de capacidades;
  - dono do SettingsProvider;
  - indisponibilidade separada de contrato não implementado;
  - vários consumidores;
  - manifesto do regime.

  A questão aberta do ADR 085 ficou registrada como decidida: `host_service`.
- **Evidências:**
  - `tasks/evidencias/169/matriz_b2.py` e `matriz-b2.tsv`. Reprodução: `python3 matriz_b2.py target/differential/suites/aet-169/20261219-084249-baseline-b55 <Context.java r1>`. O `Context.java` r1 tem sha256 3142929d…; baixe-o do gitiles em android-15.0.0_r1, `core/java/android/content/Context.java`.
  - Notas "Reavaliação pela AET-169" nas tarefas 125, 146, 148, 149, 153, 154, 156, 157 e 168.
- **Fato novo:** o SettingsProvider roda dentro do system_server. A decisão sobre o dono de `settings` e de `content` depende de prova no início do G8, e o G9 espera por ela.
- **Próximo:** etapa C no branch `quickcore/aet-169`, com o regime padrão SystemServer. Os grupos seguem esta ordem:
  - G1: instrumentos, com I-169-1, o contador Binder, `contrato ausente` e o manifesto;
  - G2: `enum Regime`;
  - G3: transporte do `host_service`;
  - G4 e G5: AIDL e Parcelables;
  - G6 a G12: as autoridades.

  Durante a C, só `cargo check`, clippy e testes unitários. Nenhuma bateria antes do fim da C.

19/12, 15h00 · **AET-169 etapa A: inventário, dependências, estado, revisão e contratos.** Base 583ce2da.

- **Concluídas:** A1–A7 e A9. Evidências em `tasks/evidencias/169/`:
  - A2: `responsabilidades-a2.tsv`;
  - A3: `iniciados-a3.tsv`;
  - A4: `dependencias-a4.tsv`;
  - A5: `revisao-a5.md`;
  - A6: `contratos-a6.tsv`;
  - A7: `estado-a7.tsv`;
  - A9: `host-native-a9.md` e `dominios-a9.tsv`.

  As fontes r1 baixadas ficam no scratchpad da sessão. Para reproduzir, use os arquivos gitiles citados em cada script: `services.tar.gz` d62ed5cf, `apex.tar.gz` bb449ffd, `SystemServer.java` 9c258419, `SystemServiceRegistry.java` 753ccf26 e os 15 serviços Mainline.
- **Parciais, dependentes de instrumento (C3):**
  - A0, cliques: corrida de fim de sessão do apresentador de auditoria (I-169-1);
  - A8: contador Binder sob demanda.
- **Achados que pesam na B:**
  - 28 das 90 classes "sob demanda" têm dependentes no boot;
  - 7 estados com dois donos em potencial;
  - lacuna de contrato no volume de áudio (EINVAL);
  - recusas sem contrato limpo (fs-verity com EACCES, `storaged` em laço, zygote, NetworkStats, `dropbox` antes de existir);
  - a decisão de permissão em tempo de execução está em aberto;
  - os recursos declarados precisam concordar com os serviços de cada regime;
  - o PackageManager responde por 43% do boot por classe.
- **Próximo:** etapa B (B1–B7), começando pela arquitetura e pela matriz de responsabilidades. Nenhuma implementação antes do fim da B. A implementação vai num branch dedicado.

19/12, 12h00 · **AET-169 etapa A: baseline b55, auditoria das otimizações e A3.** Base 8819ac34.

- **Checklists.** As 16 tarefas do Pós-M06 que só tinham texto (116, 131, 132, 134–142, 144–147) ganharam a seção Subtarefas, derivada dos próprios critérios. Ficaram 46/121 marcadas, só com evidência no arquivo (8819ac34).
- **A0, parcial.**
  - Tag `baseline/b55` (93032cec).
  - Manifestos `tasks/evidencias/169/baseline-b55*.tsv` e cópia em `target/baselines/b55*`, feita por clones APFS, somente leitura e com `.keep`.
  - Conferência: `python3 tasks/evidencias/169/baseline.py check b55`.
  - Lote `suites/aet-169/20261219-084249-baseline-b55`, fixado, com seis aberturas (primeiro quadro em 10,9 s de mediana desde `session.prepare`).
  - Cliques bloqueados pela corrida de fim de sessão do instrumento (I-169-1, para a C3).
- **A1.** [otimizacoes-a1.md](../../tasks/evidencias/169/otimizacoes-a1.md): 30 itens, sendo 18 R, 6 A, 7 S e 2 D.
- **A3.** [iniciados-a3.tsv](../../tasks/evidencias/169/iniciados-a3.tsv): 136 de 146 classes iniciadas, 7 componentes internos, 1 base abstrata e 2 desligados pelo perfil (câmera e classificador de texto).
- **Disco.** 5,1 GiB livres de 228 GiB. `target` soma 99 GiB, dos quais 51 GiB estão em `suites`. Liberar espaço antes de lotes grandes.
- **Próximo.** A2 e A4, com as dependências invisíveis (JNI, reflexão, Binder, callbacks, broadcasts, jobs) a partir do r1, e a A8 com a contagem Binder. A A5, a A6, a A7 e a A9 vêm em seguida. Nenhuma implementação antes do fim das etapas A e B.

19/12, 08h30 · **ADR 085: QuickCore como autoridade fundamental do ambiente hospedado.** Base cbda7753.

- **Decisão do mantenedor.** Cada responsabilidade do SystemServer vai para um destino: Aether (QuickCore ou subsistema), hospedeiro, sob demanda pelo QGK, ou omissão por contrato. Um dono por estado. O SystemServer original fica como referência diferencial. A produção final dispensa o original.
- **Registro.**
  - ADR 085 revisa o destino do ADR 077 e amplia o papel do QuickCore no QGK §3.
  - A tarefa [AET-169](../../tasks/169-quickcore-autoridade.md) abre na fase 1 (Q1–Q7), com o `closure.tsv` da AET-116/125 e as medições da AET-168 como insumos.
  - A categoria `exceção não capturada` foi acrescentada à lista do ADR 084.
- **Próximo:**
  - Q1–Q2 (mapa de responsabilidades e de estado), junto com o A1 da AET-168, que é o mesmo inventário;
  - os itens "a ler" do A3.

19/12, 08h00 · **Build 55: contratos de CPU por thread e custo do SystemServer ocioso.** Base 6fa5e3ca.

- **Entregue.** `tgkill` de sinal RT sem equivalente → `EAGAIN` (o despejo SIGQUIT do ART derrubava o SystemServer) e `/proc/self/task/<tid>/stat` com CPU do hospedeiro. Unitários 478/5, clippy limpo. `host` 3/8, só pelas mesmas sete threads da AET-168.
- **AET-168, medição A2** ([tarefa](../../tasks/168-auditoria-servicos-system-server.md)). Instrumento `tasks/evidencias/168/steady_state.py`; lotes fixados em `suites/aet-168/`.
  - SystemServer ocioso: cerca de 2% de um núcleo e cerca de 160 wakeups/s.
  - Atribuição: 45% vai para o `socket_writer_queue` do `libstatssocket`, que repete um atom a cada 5 ms sem `statsd`. 25% vai para a sondagem do `TetheringManager`.
  - Proposta: destino Rust do `statsdw`, que descarta como um `statsd` sem configuração. Implementação só depois de A1 e A3.
- **Próximo:**
  - AET-168 A1 (inventário completo) e A3 (classificação das sete threads e dos reconectores);
  - contagem Binder sob demanda;
  - plano integral e implementação;
  - E2 vivo e E6.

19/12, 01h15 · **Build 54: encerramento ordenado e varredura fatal ampliada.** Base 227aadf6.

- **Entregue (AET-157 E1, E3 e E5; E2, E4 e E6 parciais).**
  - A sessão LAB direta pede `S` ao controlador.
  - O controlador executa os passos originais do `ShutdownThread`, sem o diálogo (desvio a revisar).
  - O `sys.powerctl` é aceito só do `system_server`.
  - O supervisor verifica o inventário antes do Free.
  - Gate OUT → drenagem: 223–435 ms.
- **Causas corrigidas no caminho:**
  - `batterystats-handler` morto no boot: JNI r1 `CpuPowerStatsCollector`, sem biblioteca nova;
  - carregador do `PackageManagerInternal`;
  - área `powerctl_prop`;
  - contratos de `fchownat` e de `chmod` relativo.
- **Achado.** A varredura do ADR 084 não lia o `managed.stderr` das sessões LAB e não conhecia `Exception in thread`. Corrigida, ela mostra sete threads do SystemServer mortas desde antes do build 52. A bateria `host` ficou 3/8 por essa categoria. Pedido do mantenedor (19/12): auditar esses serviços sem ampliar o build 54. Tarefa [AET-168](../../tasks/168-auditoria-servicos-system-server.md) aberta na fase 1.
- **Instrumentos de entrega tardia e spawn do pool:** nenhuma ocorrência na bateria `host`. Validar no A/B do desbloqueio.
- **Próximo:**
  - AET-168 A1–A2 (inventário e medição), que também alimenta H2 da regressão do desbloqueio;
  - E2 vivo no Counter visual (usuário ocioso);
  - E6 ao vivo;
  - M1 da mídia;
  - I4–I6.
- **Reprodução:** `./target/release/aether test host`. Para varrer um caso: `batch.fatal(<pasta do caso>)`, com `tests/support` no `sys.path`.

19/12, 00h40 · **Build 53: consultas de escalonamento e investigação do desbloqueio.** Base 734fb794.

- **Pedido do mantenedor (19/12).** Aprovados:
  - encerramento ordenado (AET-157 e AET-148);
  - contabilização sob demanda (AET-146);
  - início da multimídia (AET-153 e AET-154);
  - investigação da regressão antes de qualquer otimização.
- **Entregue.** As syscalls 120, 121 e 270 do ART. Unitários 473/5, clippy limpo. `host` 7/8: o `parallel` falhou pela corrida conhecida do encerramento abrupto e depois passou 3/3 sozinho. Nenhuma assinatura fatal.
- **Regressão do desbloqueio** ([AET-156](../../tasks/156-binder-jni-canonico.md#investigação-causal-1912-antes-de-qualquer-otimização-pedido-do-mantenedor)):
  - o intervalo é bimodal nos dois builds;
  - o modo lento é a transação do shell esperando uma thread livre do pool Binder do SystemServer;
  - descartados: os `onUnlockedUser` dos serviços (cerca de 30 ms) e os leitores do BatteryStats (ablação X1);
  - H1 (crescimento atrasado do pool) e H2 (trabalho do BOOT_COMPLETED para componentes que o app não usa) ficam abertas.
  - Próximo instrumento: registro do pool Binder sob demanda.
- **Encerramento ordenado.** Plano aprovado, com matriz, na [AET-157](../../tasks/157-qualidade-arquitetural.md#plano-aprovado-do-encerramento-ordenado-1912): o `IPowerManager.shutdown` original e o `sys.powerctl` como aviso, com verificação independente e Free pelo supervisor (E1–E8). A implementação começa no build 54.
- **Multimídia.** A investigação está na [AET-153](../../tasks/153-mediaplayer-system-server.md#início-autorizado-e-investigação-da-multimídia-1912):
  - o JNI de mídia só chega ao SystemServer por `AETHER_TEST_MEDIA_JNI`;
  - o catálogo se divide em C1 (`MediaPlayer`, `Ringtone`) e C2 (`MediaCodec` e `AudioTrack` via Media3);
  - o Fossify Music Player usa C2.
- **Próximo:**
  - E1–E8 do encerramento;
  - M1 do JNI de mídia por papel;
  - registro do pool Binder;
  - I4–I6.

18/12, 23h55 · **Build 52 (AET-156, I2b): SystemServer canônico validado.** Base bc6bcf2e.

- **SystemServer.** O launcher roda o `AndroidRuntime::startReg` original. Os natives hospedados de `Process` e `Debug.getGpuTotalUsageKb` são registrados depois. O `libandroid_servers` foi religado sem as 48 cópias (lock `audio-policy-canonical-jni.lock`, aced254d…).
- **Contratos Linux novos, genéricos:**
  - `NETLINK_KOBJECT_UEVENT` responde `EAFNOSUPPORT`;
  - `kill` entre workers que não são apps responde `EPERM`;
  - `/proc/config.gz` existe para o `system_server`.
- **Matriz.**
  - Oráculo: saída 0.
  - Biblioteca: 471 aprovados e 5 ignorados. Clippy sem avisos.
  - `host`: 8/8 em 3 baterias com a varredura fatal.
  - M06 com janela: 16/16.
  - Os detalhes estão na [AET-156](../../tasks/156-binder-jni-canonico.md#matriz-do-build-52).
- **ADR 084 (mantenedor).** Uma falha fatal nos logs reprova o caso positivo, e o executor de lotes agora aplica isso. A série anterior aprovava um `reset-restored` com abort mascarado pelo SIGTERM.
- **A/B contra o build 50 (10 + 10).**
  - `InitBeforeStartServices` caiu 252 ms, e o app ocupa 15 MiB a menos.
  - Há uma **regressão aberta** de cerca de +380 ms na mediana entre o desbloqueio e o despacho: as respostas Binder do SystemServer ao shell ficam mais lentas.
  - Próximo instrumento: perfil por thread nessa janela.
- **Oportunidades registradas fora do escopo:**
  - Gate OUT, drenagem e Free da sessão na AET-157 (com a AET-148);
  - contabilização de memória e gráficos pelas autoridades existentes na AET-146.
- **Próximo:**
  - atribuir a regressão do desbloqueio;
  - I4–I6;
  - bateria de APKs externos (vencida);
  - Fossify Calculator até Perfect.

18/12, 22h · **Build 51 (AET-156, lote B) validado sem janela, restrito aos processos de app.** Base d3f62a77.

- Nativos de produção em `src/subsystems/android/runtime/native/` e `android::runtime::{Role, integrações}`.
- Bateria `aether test host`:
  - a primeira deu 3/8, com três causas independentes;
  - **causa 1:** a ponte `binderFrameworkEnv` faltava para os `libandroid_servers` fixados. Ela agora repassa ao `AndroidRuntime::getJNIEnv()`;
  - **causa 2:** o instalador não carrega o `libandroid_runtime`. Ele volta ao pool autocontido;
  - **causa 3:** dois donos no SystemServer, com `InputWindowHandle` e `fid == null`. O SystemServer volta às bibliotecas do build 50 até o I2b;
  - o bundle do `sandbox` não clonava `target/android-runtime`, o que foi corrigido;
  - depois disso: **8/8** em `suites/m05/20261218-220507-dec36b8d31`, fixado;
  - biblioteca 468/0/5, clippy aprovado.
- `single_owner.py` agora fecha imports por papel, com controle negativo. Resultados:
  - `app` e `visual_app`: 0 duplicados e 0 imports pendentes;
  - SystemServer: igual ao build 50.
- **Mudança de plano:** o SystemServer canônico depende do I2b. A queda de mídia da AET-153 no SystemServer continua aberta até lá.
- Pendentes do lote B, com o Mac ocioso:
  - `aether test m06 --only v6-public --only v6-temporary --only v6-buffer --only v6-focus`;
  - `media`;
  - calculadora;
  - A/B contra `target/ab/aether-b50`.
- Próximo: I2b, com religação dos `libandroid_servers*` sem as cópias e retirada da ponte, e o SystemServer canônico. Depois, AET-157 fase 1.
- Tarefas novas da mesma tarde:
  - AET-157, qualidade arquitetural, com os ADRs 082 e 083 e coordenação com a AET-165 do branch do Studio;
  - o branch do Studio reserva AET-160 a 167.

18/12, 20h · **AET-156: fase 1 refeita sobre a arquitetura real** (pedido do mantenedor). Base 540a16aa.

- Leituras integrais: RULES, QGK, arquitetura, proposta e migração, AET-125, 130 e 148, ADRs 001, 002, 007, 008, 039, 077, 079 e 080.
- Achados:
  - a composição de produção dos workers vive em `tests/differential/m03.rs`, incluído por `src/hosted.rs` sob `allow(dead_code)`;
  - o SystemServer público é o modo de prova `server-bootstrap`, ligado por 13 variáveis `AETHER_TEST_*`;
  - seis variantes compiladas do JNI de Binder, mais um órfão (`libaether_visual_server.so`).
- Regras permanentes no [ADR 081](../decisions/decisoes.md#adr-081--regras-permanentes-de-consolidação-e-de-dono-único).
- Proposta da estrutura `android::runtime::{profile, artifacts}`:
  - `bootstrap` não é criado, porque a composição já pertence a `core/app`;
  - `jni/` não é criado em Rust, porque o estado JNI é do código convidado.
- **Decisão do mantenedor:** os nativos de produção ficam em `src/subsystems/android/runtime/native/`, junto do dono.
- Trabalho em andamento fora de commit: `register_runtime.cpp`, modos `runtime-*` do `build-queue.sh` e o guarda em `register_assets.cpp`. As linhas do `art-images.tsv` estão no rascunho da sessão.
- Próximo: lote A (verificador de dono único, inventário de mapas, medidas de base e remoção do órfão). Ele não depende da decisão.

18/12, 18h40 · **Build 50 e nova decisão do mantenedor ([ADR 080](../decisions/decisoes.md#adr-080--uma-implementação-canônica-de-jni-do-framework-por-processo)):** uma implementação canônica de JNI do framework por processo, a do `libandroid_runtime` original. Frente nova: [AET-156](../../tasks/156-binder-jni-canonico.md), em fase 1.

- **Inventário:** Binder e Parcel, MessageQueue, AssetManager e ClassLoaderFactory são cópias exportadas que coexistem com o original. Debug, FileObserver e a política do HWUI são cópias internas. Os substitutos de `libandroid_servers` e `libalarm_jni` vêm depois.
- **Build 50:** sexta fixture `media` (AET-153 P3). No app, o `libmedia_jni` não existe no perfil.
- **Próximo:**
  1. Concluir a fase 1 da AET-156: registros por classe em execução, custo do `libandroid_runtime` nas provas da M03 e `startReg` contra o registro seletivo.
  2. Plano final e I0 (verificador e linha de base).
  3. AET-154: janelas secundárias da calculadora, só leitura, em paralelo.

18/12, 18h10 · **[AET-153](../../tasks/153-mediaplayer-system-server.md#investigação-18122026-só-leitura), investigação concluída.** O gatilho foi o carregador do Mac, ligado às 16:25:23 (`pmset`). O `Notifier` toca o som de carga pela `BackgroundThread`, passando por `Ringtone` e `MediaPlayer`. Hipótese principal (H4): o `libmedia_jni` liga `parcelForJavaObject` à cópia do `libandroid_runtime` fixado, cujos offsets nunca foram inicializados, porque o Aether registra `Parcel` e `Binder` a partir da própria cópia compilada. Se for isso, apps de mídia também caem. Plano P1–P5 na tarefa. **Próximo:** P1 e P3 (instrumento `dladdr` e fixture `media`), depois P2 (gatilho de carregador em auditoria).

**AET-154:** o arquivo da Uptodown era a própria loja e foi descartado. O Fossify Music Player 1.8.6 veio da F-Droid, com o mesmo assinante da calculadora. A variante do AOSP Music fica com o mantenedor: a da imagem é um stub.

18/12, 17h40 · **Decisão do mantenedor:** a AET-152 fica pausada com o resultado do build 49. I2 de digitação, I4, C3–C6 e a proposta C12 passam para a [AET-155](../../tasks/155-latencia-continua.md), futura. Frentes ativas: [AET-153](../../tasks/153-mediaplayer-system-server.md) (MediaPlayer, com AOSP Music e Fossify Music Player), o catálogo da AET-154 (calculadora até Perfect) e as demais otimizações do Pós-M06. As próximas ações do build 49 listadas abaixo ficam substituídas por estas.

18/12, 17h20 · **Nova frente paralela: [AET-154](../../tasks/154-catalogo-de-compatibilidade.md)**, um catálogo de 20 apps reais.

- **Escopo:** não é critério de saída do Pós-M06 e não antecipa o M07.
- **Regras:** um app novo a cada três builds, sem exceções por app.
- **Prioridade:** Fossify Calculator até Perfect (janelas secundárias e `packages.xml`), depois Fossify Notes, AOSP Music e OpenCalc. A fixture de `MediaPlayer` acompanha a AET-153.
- **Alternância:** as otimizações estruturais (AET-152) continuam junto.

18/12, 17h05 · **Build 49** ([AET-152](../../tasks/152-latencia-de-interacao.md#build-49--lote-1-apresentação)): C11 adotado, com vsync da layer desligado em janela e religado em tela cheia. O toque até a tela caiu de 91 para 44,5 ms na mediana, e a parte do Aether para 36,6 ms. O C2a (devolver o buffer na conclusão da cópia da GPU) foi medido sem ganho e revertido.

**I3:** o ART não domina. O app espera o contrato de dois quadros do Android, com o clique postado depois do quadro do estado pressionado.

**Validação:** matriz 49a 52/52, com a subsequência da calculadora repetida depois de uma perda de foco causada pelo uso do Mac. Auditorias 11/11. Cliques padrão 4/4.

**Achado:** [AET-153](../../tasks/153-mediaplayer-system-server.md), queda esporádica do SystemServer em `MediaPlayer.native_setup`.

**Próximas ações:**

1. I2 de digitação no Input Probe.
2. I4 (atrace) para a cauda de cerca de 36 ms no p95 de `onDraw` → SF.
3. C6 (`CAMetalDisplayLink`) para a cauda do macOS.
4. C4 e C5 para a injeção.
5. Proposta ao mantenedor, sem implementar:
   - um período de vsync do convidado menor que o do painel encurtaria os dois quadros do app, de cerca de 25 ms;
   - isso muda a taxa reportada aos apps e o custo de CPU.
6. Bateria de APKs externos entre os builds 50 e 52.

18/12, 16h15 · **Build 48, instrumentos da [AET-152](../../tasks/152-latencia-de-interacao.md#decomposição-medida-build-48-cliques)** (só na auditoria). I1 e I2 de cliques prontos: linha do tempo única com calibração interpolada, N cliques com intervalos aleatórios, linhas `timing` do SF e `timeline.py`.

**Medido em 160 cliques:**

- **Total mediano:** 106 ms.
- **Parte do Aether:** 57 ms.
- **App, da injeção ao enfileiramento:** 46 ms. Composição:
  - clique postado atrás do quadro em curso, cerca de 14 ms;
  - vsync, cerca de 11 ms;
  - desenho com contrapressão, cerca de 20 ms.
- **macOS do `commit` à apresentação:** 32 ou 49 ms, conforme o estado do sistema.
- **SystemServer:** 3 a 4 ms.
- **Relay, Binder e socket:** menos de 0,5 ms (C10 refutado).

**A/B intercalado:** `displaySyncEnabled = false` leva o macOS a cerca de 10 ms na mediana e o total a 56–60 ms. A contagem de drawables não tem efeito.

**Retenção:** os lotes brutos da linha de base saíram pela retenção global antes do `.keep`, mas os pontos estão em `b48/clicks.json`. Fixar cada lote de medida assim que ele terminar.

**Próximas ações:**

1. I2 de digitação no Input Probe.
2. I3: perfil do app e do SystemServer, para separar ART, Skia e espera.
3. I4: atrace.
4. Plano do lote:
   - C11: sem vsync em janela, com vsync em tela cheia;
   - C2: liberar na conclusão da GPU, com duas remessas;
   - C4 e C5;
   - C3.

18/12, 15h48 · Base 9460779 (build 47 e a bateria estática b47 enviados). O mantenedor corrigiu o escopo: as taxas de 30, 60 e 120 fps são só referências, e o seletor de taxa (build 48) foi revertido antes do commit. Nova tarefa, a [AET-152](../../tasks/152-latencia-de-interacao.md):

- latência interna abaixo de 16 ms, de preferência abaixo de 8;
- perfil separado de ART, InputManager, Binder, SurfaceFlinger e Metal;
- cliques e digitação com mediana, p95 e p99;
- a pesquisa do mantenedor integrada ao plano (C1 a C9).

O histórico não tem medida de 30 a 60 ms: a fonte foi perguntada ao mantenedor.

**Próximas ações:**

1. I1: linha do tempo única. O `CLOCK_MONOTONIC` do convidado é o do host, e só o apresentador precisa de calibração.
2. I2: carga estatística de cliques e digitação, com linha de base no build 47.
3. I3: perfil amostrado do app e do SystemServer.
4. I4: ponte de atrace no diagnóstico.
5. Só então os candidatos, como um lote.

18/12, 15h34 · Base a80680f (build 46 enviado). **Build 47** ([AET-143](../../tasks/143-quadros.md#resultado-do-build-47)): o `previous` passa a ser liberado na trava do sucessor. Clique de 84 a 98 ms em 8 de 8 medidas, com a parte do Aether em 52 a 65 ms. Matriz 47a 52/52 e auditorias 11/11.

**Pedido do mantenedor (18/12):** metas por taxa de quadros (30, 60 e 120 fps), registradas na AET-143. A meta de 30 fps está cumprida.

**Próximas ações:**

1. Taxa do convidado configurável (30, 60 ou 120 Hz) e medição por condição.
2. Etapa do macOS de 2 para 1 período e vazão de 60 fps.
3. Frente estrutural do ART, para o app caber no orçamento.
4. Observações abertas da AET-151.
5. Bateria de APKs externos a partir do build 47 (até o 49).

18/12, 14h26 · Base 1bdb49f (build 45 enviado). **Build 46** ([AET-143](../../tasks/143-quadros.md#resultado-do-build-46)): travar o mais recente com `onReleaseBuffer`. Matriz 46a 52/52 e auditorias 11/11. O clique sem quadros em fluxo caiu para 102–107 ms. Com quadros em fluxo continua em 188–202 ms. Causa medida: o BBQ fica com `previous` e o quadro em voo adquiridos (`max_acquired = 1`), então os quadros novos esperam na fila FIFO do BBQ.

**Próximas ações:**

1. Build 47: liberar o `previous` na trava do sucessor (`onReleaseBuffer`, NO_FENCE e `INVALID_ID` nas estatísticas), como o `releasePendingBuffer` do AOSP em `postComposition`. Repetir o protocolo de cliques e a matriz.
2. Só depois, se ainda for preciso, duas remessas em voo.
3. Observações abertas da AET-151.
4. Bateria de APKs externos entre os builds 47 e 49.

Lotes fixados com `.keep`: m06 `20261218-171435-15e6009121` e `-171358-326f00eb6f` (auditorias), além dos quatro aet118 de cliques.

18/12, 13h35 · Base 60be23b (build 44 em 12fc0ed e a bateria estática b44 enviados). **Build 45** na árvore: `outside` por janela (AET-150), [AET-151](../../tasks/151-leitura-antecipada-classpath.md) encerrada sem ganho (código retirado) e análise da latência do clique pedida pelo mantenedor ([AET-137](../../tasks/137-gestos.md#clique-até-a-tela-no-build-45--18122026)). Matriz 45a 52/52, auditorias 11/11, repetição seletiva 11/11.

**Clique.** Leva de 182 a 198 ms até a tela. Cerca de 150 ms são fila FIFO esvaziada a 30 quadros por segundo: um quadro em voo até o recibo de apresentação, que chega uns 32 ms depois do commit. O plano está na [AET-143](../../tasks/143-quadros.md#próximo-lote--vazão-do-apresentador-e-latência-do-clique-18122026).

**Regra do mantenedor (18/12, 13h):** depois da análise do clique, voltar às otimizações. A correção da vazão do apresentador é a próxima otimização, a de maior efeito visível.

Lições do dia:

- Fixar com `.keep` os lotes de medição antes de rodar a matriz, porque a retenção de 10 lotes recolheu os lotes do build 44 (os dados derivados estavam commitados).
- Sessões avulsas pelo executor, nunca `aether run` direto na raiz.

**Próximas ações:**

1. Lote da AET-143, item 1: duas remessas em voo, com o instrumento de cliques antes e depois.
2. Observações em aberto da AET-151: pageins das APEX e chamadas Mach.
3. Bateria de APKs externos entre os builds 47 e 49.

18/12, 12h08 · Base dfe2ec6 (builds 42 e 43 commitados e enviados). **Build 44 da [AET-150](../../tasks/150-camada-linux.md#resultado-do-build-44) concluído**, a primeira otimização da camada Linux depois da calculadora, conforme a regra do mantenedor. Busca binária em `AddressSpace::mapping_at` e `remove` por janela. Equivalência pseudoaleatória contra a varredura linear e controles negativos. Matriz 44a 52/52 e auditorias 11/11.

- Medição intercalada ABBA com [interleave.py](../../tasks/evidencias/150/interleave.py): binário `mem43` (memória do dfe2ec6) contra `mem44`, mesma versão. Lote limpo `aet118/20261218-145910-62e129e4f5`, com StartServices de 4926 para 4127 ms e abertura de 9299 para 8216 ms nas medianas, e p95 menor.
- Perfil: `accessible` de 7,3% para 0,1% e categoria aether-memory de 9,6% para 1,1%.
- Instrumentos corrigidos: `services_tree.py` (etapa interna sem fechamento), `guest_profile.py` (cópia somente leitura do objcopy) e `interleave.py` (um caso por coorte, porque o executor roda a coorte em paralelo e o bloqueio exclusivo recusa a segunda abertura).
- Sono do host: o Mac em bateria entra em sono ocioso. As medições longas rodam sob `caffeinate -di`. O relatório exclui sessões com sono, quando o BOOTTIME do convidado passa da duração monotônica do caso.

**Próximas ações:**

1. Bateria estática de APKs externos neste build (`tasks/evidencias/118/external_battery.sh`).
2. `AddressSpace::outside`, ainda linear (0,4%).
3. Investigação das frentes estruturais do ART (vdex, imagem de boot e Nterp sob o heap alto), maiores do perfil: interpretador 23,7%, abertura de DEX 13% (`adler32_simd_` cerca de 12%) e verificação 7,9%.
4. Pendências da AET-149: janelas secundárias e rótulo real.

Reprodução:

```
python3 -I tasks/evidencias/150/interleave.py run 10 mem43=<bin> mem44=<bin>
python3 -I tasks/evidencias/150/interleave.py profile 9 mem43=<bin> mem44=<bin>
python3 -I tasks/evidencias/150/interleave.py report <lote>...
```

18/12, 10h50 · Base ddd54b3, builds 42 e 43 na árvore, sem commit. **Calculadora com bateria funcional** ([build 42](../../tasks/149-confinamento-hospedado.md#build-42--roteiro-funcional-genérico)): entrada 7 + 8 = 15, segunda sessão 9 × 8 = 72, histórico persistido e conferido por inspeção somente leitura. Peças novas: índice WAL do SQLite do próprio app (`*-shm`) mapeado de forma compartilhada, reaproveitando a concessão do índice de recuperação (descriptors/volume/recovery.rs, `IndexPin`), e o passo `match` por digest de pixels no instrumento, porque o OCR preciso do Vision falha no host. [Build 43](../../tasks/149-confinamento-hospedado.md#build-43--lista-de-aplicativos): `aether list apps [--json]`, pedido do mantenedor. O Studio não mostra a calculadora porque lê só `verified.lock`. A troca pela lista fica no branch `interfaces/studio`. Lacunas registradas: janelas secundárias (diálogos) não são compostas pelo apresentador, launchers `.app` no M09. Disco: o host encheu às 10h27. Foram removidas as sessões avulsas não citadas e as saídas antigas de build script (17 GiB livres). Matriz 43a: 52/52, e auditorias 11/11 (confinamento entre 11,2 e 14,0 ms, acima da 41a, em observação). Commit e push dos builds 42 e 43. Próximo: a volta às otimizações (o SystemServer leva de 5,1 a 5,5 s em StartServices, com StartPackageManagerService de 1,35 a 1,5 s e InitBeforeStartServices de cerca de 1 s nas sessões da calculadora). Bateria estática de APKs externos: próxima entre os builds 44 e 46.

18/12, 09h10 · Base ddd54b3 (builds 39, 40 e 41 commitados e enviados: bf438e7, 431837a e ddd54b3). Build 42 em andamento, sem commit. Feitos: roteiro funcional genérico (app_script.swift, AETHER_APP_SCRIPT no Core, validação em hosted.py e session.py) e F_SETLKW sem conflito. A calculadora já **digita e calcula** 7 + 8 = 15 no worker confinado. Em andamento: JNI de SQLite no worker visual (register_thread_pool.cpp, binário 13ed7ff1…), para a persistência do histórico. **Bloqueio:** a tela bloqueou às 09:03, e as sessões com janela param no primeiro quadro. Ao desbloquear: repetir `AETHER_APP_SCRIPT=$PWD/tasks/evidencias/118/calculator-input.script target/release/aether run org.fossify.math -l --hold 120` e depois `calculator-reopen.script`, com o build `--features counter-audit`. Em seguida, matriz 42a e auditorias, commit e push. O binário anterior do worker visual (b8a2d907) está no scratchpad da sessão. O volume instalado da calculadora pode ter sessões revogadas sob bloqueio (ver a hipótese do settings_secure na 41a). Enquanto isso, frentes independentes do Pós-M06 sem janela.

18/12, 09h · Base 8e5b51d, builds 39–41 na mesma árvore, sem commit (instantâneos em refs/aether/wip-b39 e wip-b40). **A calculadora abriu** no build 41 (tela desbloqueada às 08h): janela do APK, primeiro quadro em 115 ms, teclado completo, fechamento limpo ([build 41](../../tasks/149-confinamento-hospedado.md#build-41--calculadora)). Peças: coluna targetSdkVersion no registro (admission.rs, catalog::admit, install_receipt::consume, zygote::probe e session.py), `INIT_ENVIRON` do init.environ.rc da imagem API 35 no perfil do SystemServer (m03.rs), mkdirat sob armazenamento externo ausente com ENOENT e `/` com EEXIST (descriptors/volume.rs::external_storage) e cadeia de instalação até 16 MiB. Matriz 41a: 45/49. Passaram v6, lease, volume-off, isolation-pair e calculator. Falharam lib-native e lib-keystore, porque o teste ignorado do catálogo percorria a calculadora (corrigido: só fixtures), e native-counter e isolation, com "SettingsProvider changed secure settings". Essas duas foram a primeira sessão de cada volume depois das sessões revogadas sob bloqueio na 40a, e a sessão seguinte do mesmo volume passou. A causa não está nomeada. A recusa agora cita os nomes das linhas alteradas (user_settings::changed_names, nunca valores). A experiência com e sem INIT_ENVIRON passou nas duas. Repetição seletiva 41b: lib-native, lib-keystore, fmt, clippy, native-counter, isolation, isolation-pair e calculator. Depois, commits separados 39/40/41 e o [build 42](../../tasks/149-confinamento-hospedado.md#build-42--roteiro-funcional-genérico-plano) (roteiro funcional genérico no apresentador instrumentado, bateria funcional da calculadora). Em seguida, volta às otimizações do Pós-M06.

18/12 · Base 8e5b51d. Build 39 da AET-149 implementado, sem commit: artd confinado (app_worker::hosted_base, artd.rs::confinement, Profile::open_entry e transient_entries, raiz com O_SEARCH no m03), auditoria de confinamento do artd e diagnóstico de tela bloqueada (android_window.swift, diagnostics.rs, batch.py, isolation.py). **Bloqueio ambiental:** a tela do Mac está bloqueada desde 01:46:13, e toda sessão com janela revoga a prévia. Matriz 39a, primeira passada (02:08–02:12): 39/45, e os seis restantes são as sessões com janela, todas com `screen_locked=1`. O lote passou a classificá-las como BLOCKED, seguindo as linhas `evidência` e o stderr da CLI. Antes do commit, repetir com a tela desbloqueada as sessões com janela (native-counter, v6, lease, volume-off, isolation e isolation-pair) e as auditorias. Reproduzir: CARGO_INCREMENTAL=0 sh tasks/evidencias/148/matrix.sh <tsv> 39a e audit.sh sobre os lotes v6 e nativo. [Plano do build 40](../../tasks/149-confinamento-hospedado.md#build-40--admissão-genérica) (admissão genérica: registro apps.lock, `AdmittedApp` no lugar de `VisualFixture`, perfil da AET-062). A implementação começa na mesma árvore e entra no mesmo lote de validação quando a tela for desbloqueada. Os commits separam os dois builds.

18/12 · Base 2ee5d5c. [Build 38](../../tasks/149-confinamento-hospedado.md#resultado-do-build-38) concluído. O código nativo do APK roda no worker confinado. A sonda dev.aether.probes.isolation devolve `hosts=-2 users=-2 null=0 socket=-13 connect=-13 parent=-1 data=ok darwin=refused`, sozinha e ao lado do counter. Peças: volume com escopo de app (descriptors/volume.rs::grant_app_data, Credentials e Scope), EACCES de inet para app, getppid, kill de app, /dev/null virtual e recusa do código de pacote com SVC estrangeiro em thread_pointer::inspect_fixed_code. Matriz 38a 44/44, auditorias 11/11, admissão nativa de 95 a 166 µs. As cópias anteriores dos JNI, da360e20 e b367f6eb, ficaram no scratchpad da sessão e não são mais necessárias. Próximo: bateria estática da calculadora (devida desde o 35). Depois, o build 39 com o artd confinado: o artd recebe hoje o volume inteiro em modo apk_reader (artd.rs, AETHER_TEST_ARTD_DATA) e não executa dex2oat, então o perfil SBPL lê os artefatos verificados e o APK publicado, sem escrita. Em seguida, o build 40 com a admissão genérica (VisualFixture aparece em 23 arquivos e o principal VisualProbe fixa UID 10009 e c9) e o build 41 com a calculadora. Intermitência anotada: com duas sessões simultâneas, uma validação de áudio recebeu um `screen_state=on` a menos sob contenção. Reproduzir: python3 tasks/evidencias/149/isolation.py target/release/aether [--with counter].

18/12 · Base 08efe78. [Build 37](../../tasks/149-confinamento-hospedado.md#resultado-do-build-37). Identidade visual vinda do registro do Core, com seletores 5 e 9 e quadros de pacote e launcher em catalog.rs::Entry::identity e managed.rs. HeadlessServer e InstallActivityProbe ficaram genéricos, e a tag do Zygote é derivada de signed.lock. Novos pinos de DEX em build-direct.sh e m03.rs. Matriz 37a 41/42, com volume-off revogado uma vez e aprovado 3/3 isolado (intermitência de janela aberta, grupo do 35a). Auditorias 11/11. Próximo: build 38, com o quinto APK dev.aether.probes.isolation já gerado e assinado (unsigned e0aff93a…, signed 291ce375…, assinante a038bf7f…, autoridade em .git/aether-visual-isolation-authority-v1, APK em target/differential/visual-probes/ref-m05-close4). Falta acrescentar as linhas em sha256.lock, signed.lock e verified.lock, a variante VisualFixture::Isolation (readiness.rs tem match exaustivo) e os casos visual-install para a quinta fixture. Depois, provar o carregamento de .so do APK hospedado e os controles do convidado com o resultado `isolation:` no log do app. Matrizes com CARGO_INCREMENTAL=0. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 36

17/12 · Base f7aedea. [Build 36](../../tasks/149-confinamento-hospedado.md#resultado-do-build-36). Worker visual confinado em produção pelo perfil do Core (platforms/macos/confinement.rs, app_worker.rs::profile, m03::child). Matriz 41/42 com formatação repetida e aprovada, CLI 7dbcc98411 3/3, nativo d766902eef, 11,8 a 14,8 ms por abertura. Próximo: build 37 da AET-149, com controles negativos originados no código nativo de um APK de teste próprio (open externo, symlink, connect, fork e svc direto), repetidos com dois apps e duas sessões. Depois, artd e dex2oat (38), admissão genérica (39) e calculadora (40). Estreitar a leitura de target ao conjunto observado quando os controles do convidado existirem. Bateria estática da calculadora entre os builds 38 e 40. Aberto: causa da configuração recusada na 35b. Matrizes com CARGO_INCREMENTAL=0. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 35

17/12 · Base 3903033. [Build 35](../../tasks/148-sessao-rust.md#resultado-do-build-35). packages.list conferido pelo Core, apresentador tolerante a janela coberta, recusa nomeada das configurações do usuário. Matriz final 41/42 com formatação repetida e aprovada, CLI 82a0706ff7 3/3, nativo d6a3bc95a7. Nova frente aprovada pelo mantenedor: [AET-149](../../tasks/149-confinamento-hospedado.md), confinamento genérico do worker hospedado antes de qualquer APK de terceiros ([ADR 079](../decisions/decisoes.md#adr-079--confinamento-do-worker-hospedado-antes-de-apks-de-terceiros), [levantamento](isolamento-hospedado.md)). Próximo: build 36, com inventário das concessões pelo errno da camada Linux, módulo de plataforma com sandbox_init e perfil SBPL composto pelo Core, aplicação antes do linker, falha fechada e custo de abertura medido com e sem o perfil. A bateria estática da calculadora volta entre os builds 38 e 40. Aberto: causa da configuração recusada na 35b. Rodar matrizes com CARGO_INCREMENTAL=0. Espaço livre em torno de 3 GiB. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 34

17/12 · Base 44ff8a4. [Build 34](../../tasks/148-sessao-rust.md#resultado-do-build-34). A instalação hospedada recebe o registro do Core e não executa mais apksigner no adaptador. Matriz 42/42, CLI 15df253a7f 3/3, nativo 3ffde3a150. Lotes anteriores saem pela retenção de dez. Os números ficam em tasks/evidencias/148. Espaço livre em torno de 4 GiB, target/debug cresce com o watch do mantenedor. Próximo lote AET-148: com o nome do pacote e a verificação no Core, mapear o restante da instalação no adaptador, complete_installer e as expectativas de PackageManager em session.py:1955 e 2094, e a supervisão de setup em supervise_setup. Avaliar qual etapa pode migrar para Rust sem perder o oráculo LAB. Preservar o controle negativo do WAL. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 33

17/12 · Base 42077bf. [Build 33](../../tasks/148-sessao-rust.md#resultado-do-build-33). Preparo e abertura hospedados usam o pacote fixado do registro do Core. Matriz 42/42 na primeira execução, CLI 68277ffb00 3/3, nativo b37746f98a. Roteiros versionados em tasks/evidencias/148/matrix.sh e audit.sh. O watch de M05 do mantenedor reage a alterações e compila em paralelo, sem remover caches durante sua execução. Próximo lote AET-148: a instalação inicial ainda verifica o APK em Python com apksigner em verify_activity e deriva o pacote. Mapear catalog.rs::Entry::resolve, visual.rs e o caminho de instalação para que o Core envie o registro também na instalação, com recuperação interrompida, sem antecipar a publicação do catálogo antes do commit do PackageInstaller. Preservar LAB e o controle negativo do WAL. Oito diretórios órfãos do build 32 seguem em target/differential. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 32

17/12 · Base f66714c. [Build 32](../../tasks/148-sessao-rust.md#resultado-do-build-32). O Core emite o canal de installd e consome ICE1 e APP1, sem transcrição pelo adaptador. Mudanças só de ctime sem autor identificado levaram à verificação por identidade estrita e conteúdo integral no preparo e no manifesto. Em falha o Core registra session.core.collected e a coleta do lote move a sessão. Repetição integral 42/42, CLI 04d15c1110 3/3, nativo 8d9d73e7da, concorrência e sem logs aprovados. CLI padrão restaurada. Próximo lote AET-148 com AET-141 e AET-138. Mapear installed_package em session.py:2357 e seus usos em 472, 1955, 2094 e 2941, read_catalog e prepared_catalog contra catalog.rs::Entry::send, para que o pacote venha só do registro do Core fora do LAB. Incluir recuperação interrompida e a sequência de instalação antes de mover a responsabilidade. Preservar LAB e o controle negativo do WAL. Avaliar a remoção dos oito diretórios órfãos de target/differential após registrar seus identificadores. Conferir espaço antes de compilar. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 31

17/12 · Base 3ed0ca0. [Build 31](../../tasks/148-sessao-rust.md#resultado-do-build-31). A CLI mantém a trava do volume em Rust até a coleta. Repetição db42dfba65 aprovada, PTY e concorrência conferidos. Usar o executor também nas provas avulsas e manter dez lotes concluídos no total. Referências privadas em target/differential/references/m05. Próximo passo em AET-148 com AET-141 e AET-138 é mapear InstallReceipt, installed_package e o catálogo Rust, incluindo recuperação interrompida, antes de mover a responsabilidade de instalação. Preservar LAB e o controle negativo do WAL. Demais frentes e encerramento continuam pendentes.

## Histórico do build 30

17/12 · Base fda30d2. [Build 30](../../tasks/141-reuso.md#resultado-do-build-30). Omissão dos quatro DEX de laboratório confirmada em 17 publicações. CLI e5de2a9b87 e nativa 935e2dbd aprovadas, PTY ao vivo, CLI padrão restaurada. Preservar libGLES e reaberturas de JAR. Abertura instalada lenta, PM terminou antes das recusas WAL esperadas. Próximo lote AET-148 com AET-141 e AET-138. Investigar posse do lock do volume em tools/android_session/session.py:3517, visual.rs::reserve, activity.rs::session e admissão do cache. Evitar lacuna entre resolução e escrita, preservar exclusão de clientes antigos, encerramento e controle LAB. Revisar critérios do WAL sem promover a concessão instalada antecipadamente. Conferir espaço antes de compilar. Acompanhar Binder 48727d3d, áudio d3dc6c12f0 e apresentação 8678b4e4. M06/M05/M00 integrais apenas no encerramento.

## Histórico do build 29

17/12 · Base 6aa4871. [Build 29](../../tasks/141-reuso.md#resultado-do-build-29). Catálogo visual indexado. CLI 988d18dee8 e nativa 22697b50 aprovadas, PTY ao vivo, CLI padrão restaurada. Todos os 195 arquivos HWUI e 34 JARs foram mapeados. Tempo até Metal maior nas três rotas, sem atribuição causal. Próxima investigação AET-141 com AET-148. Identificar arquivos por origem, incluindo quatro DEX de provas M03 do snapshot e uma DSO sem acesso, comparar consumidores e custo das aberturas duplicadas de JAR. Manter SHA na publicação RX, RELRO e W^X. Conferir espaço antes de builds. Acompanhar Binder 48727d3d, áudio d3dc6c12f0 e apresentação 8678b4e4. M06/M05/M00 integrais reservados ao encerramento.

## Histórico do build 28

17/12 · Base 8d0e30d. [Build 28](../../tasks/141-reuso.md#resultado-do-build-28). Leitura por blocos e publicação do mesmo descritor. Após falta de espaço, falha no quinto quadro de 8678b4e4 e lacuna de diagnóstico, seletiva aprovada e matriz repetida com sucesso em d1395216fd e fac2b7fb. CLI padrão restaurada. AET-141 e AET-148 abertas. Investigar as 217 bibliotecas e 23 entradas de classes do app em m03.rs e activity-hwui.lock. Comparar aberturas, leituras e mapas por consumidor em sessões frias e quentes, preservando DT_NEEDED, JNI e RELRO. Conferir espaço antes dos builds. Acompanhar Binder 48727d3d, áudio d3dc6c12f0 e apresentação 8678b4e4. Reservar M06/M05/M00 para encerramento.

## Histórico do build 27

17/12 · Base 279d189. [Build 27](../../tasks/141-reuso.md#resultado-do-build-27). Projeções nativas por consumidor, recusa de alteração de cópia durante a validação. CLI padrão restaurada. Primeira execução 7e37dbe46a 3/3, falha da auditoria por assumir provider antes da decisão. Seletiva da auditoria passou após conferir a ordem real. Repetição 8d932b37c1 3/3, cliente nativo 89839034 e terminal virtual aprovados. Cada leitor omitiu 19 JARs e 20 DSOs. AET-141 aberta. Investigar agora leitura integral e materialização dos contêineres em m03::publish_projected_art_apex e publish_role_apexes por provider e SystemServer. Manter autenticação do descritor publicado, orçamento de memória, controles de truncamento e troca de versão, amostras de CPU e faltas por processo. Conferir bateria e espaço. Binder e áudio em observação. Não avançar M07 nem iniciar M06/M05/M00 integrais antes dos pré-requisitos.

## Histórico do build 26

17/12 · Base 3ae77c3. [Build 26](../../tasks/141-reuso.md#resultado-do-build-26). CLI padrão restaurada. AET-141 e 148 em andamento. O primeiro lote b270e9f572 revelou abertura antecipada dos APKs em bionic_resources::publish_snapshot_except pelo manager. Corrigido com manifesto em duas fases. Seletiva 95bc1f6bb2 e repetição 9356214bee aprovadas. Série inicial 20/25 com repouso, seletiva 4/5 e falha de Binder em 48727d3d sem causa isolada. Repetição isolada 3fc7470d passou. Matriz repetida 9317699a29 3/3, nativo, PTY e blocos j–n 25/25. Menos 13.014.500 bytes de SHA na reabertura com cache. Sem aceite de latência. Prosseguir na AET-141 pelo custo de leitura de JARs e DSOs por consumidor e pelo controle de substituição durante a publicação. Conferir bateria e espaço antes de medições visuais. Em Binder distinguir falhas em Receiver::publish sem registrar conteúdo de parcelas. AET-140 mantém áudio em observação. M06/M05/M00 autorizados no encerramento após os pré-requisitos. M07 bloqueado.

## Histórico do build 25

17/12 · Base 27b925a. [AET-141, build 25](../../tasks/141-reuso.md#resultado-do-build-25). CLI padrão restaurada, cache de preparo verificado e confirmação de saída do shell no Core. Primeira bateria 7220ecfd89, seletiva 35fa211a0c, segunda d8f1c58a6b, fixture corrigida e repetida nos dois perfis. Intermitência de áudio em d3dc6c12f0, seletiva 72db322c1b aprovada, matriz completa da tarefa com c004765ed8 3/3 e PTY aprovados. Cinco blocos com 25 aberturas aprovadas, 36 contra 110 leituras de APK no PM. Ainda há 13.365.440 bytes de SHA no cache. AET-141 aberta. Retomar pela duplicação entre system_profile::stage e package_cache::preserve. Não eliminar validação de integridade nem antecipar a próxima tarefa. AET-140 mantém áudio em observação. Medir a fronteira do snapshot e testar troca concorrente, remoção e update. Revisar espaço disponível antes de novos lotes. M06/M05/M00 autorizados exclusivamente no encerramento. M07 bloqueado.


17/12 · Base ff8def2. [Build 24](../../tasks/134-prontidao.md#resultado-do-build-24) 0.6.4+24. Lote seletivo 58fd7a577c 3/3, prontidão e sinais de usuário em Rust, três preparos ainda necessários. Controle padrão restaurado. Próximo lote AET-134/135/141/148, medir do spawn do SystemServer à oferta e à disponibilidade do armazenamento nas fases de preparo, investigar reuso do cache de framework durante reabertura e a espera do cliente de pacote ainda no adaptador. Preservar validação pós-saída e oráculo JNI. Sem promoção de latência, sem autorização para antecipar regressões finais. M06/M05/M00 autorizados no encerramento, M07 bloqueado.

17/12 · Base f9d9a07. [Build 23](../../tasks/148-sessao-rust.md#resultado-do-build-23) 0.6.4+23, despacho direto e resolução em Rust. Lote seletivo b9708032b5 encerrado 3/3, sem melhoria global demonstrada. Controle restaurado, Studio presente. Próxima frente AET-134/135/148, estudar a espera de storage, idle e USER_UNLOCKED do servidor e o custo dos três preparos temporários. Preservar o oráculo LAB e recusar ausência, saída antecipada e troca de geração. M06/M05/M00 integrais só no encerramento. M07 bloqueado.

17/12 · Base ba95318. [Build 22](../../tasks/135-cliente.md#resultado-do-build-22) 0.6.4+22. Decisão direta do Core para D nos dois clientes, controle restaurado, medições reprocessadas com launch_cost em Rust. 2/2 aberturas funcionais, compilação concorrente no controle. Próximo lote AET-135/148, negativas de resolução em sessão supervisionada e redução dos sinais retransmitidos pelo adaptador. Manter o oráculo JNI separado. Verificar espaço e carga antes da série. M06/M05/M00 autorizados no encerramento, M07 bloqueado.

17/12 · Base a9a31e5. [Consulta imediata](../../tasks/135-cliente.md#consulta-imediata-verificada) validada em Counter. Próximo lote AET-135/136/148, verificar negativas no limite entre cliente e supervisor e automatizar a leitura das tentativas sem alterar o oráculo JNI. Espaço livre oscilando com builds externos. Conferir df antes de sessões. Nenhuma suíte de encerramento iniciada.

17/12 · Base 501755e. [Build 21](../../tasks/135-cliente.md#resultado-do-build-21) experimental, controle padrão restaurado. 4/4 Counter, 64/64 filhos recolhidos. Studio só nos controles. Sem aceite de latência. Próximo lote AET-135/136/148, investigar getService versus checkService em host_service.rs, artd.rs e launch/mod.rs, espera sem sondagem, recusas de PM e AMS sem lançamento, ciclo de vida e oráculo independente. Não substituir a verificação JNI. M06, M05 e M00 autorizados no encerramento. M07 bloqueado.

17/12 · Base 48875ad. [Build 20](../../tasks/146-escala.md#resultado-do-build-20) com 16/16 pares na CLI instalada e 96 testes locais, sem promoção a M07. Próxima frente AET-135/136/146, tempos do cliente no desbloqueio e despacho. installer.rs em Client recebe U e D antes de escrever ao filho. Cruzar com as ofertas do SystemServer, sem antecipar sinal nem usar o dado para autorizar. Examinar custo de ART e serviços antes da primeira oferta. M06, M05, M00 autorizados só ao cumprir pré-requisitos de encerramento.

17/12 · Base 39f2702. [Build 19](../../tasks/146-escala.md#resultado-do-build-19) com 96 processos, 27 testes e seis resumos reconciliados. Dez de 16 filhos com pares por sessão. Falta segunda amostra de seis papéis, inclusive preview. Investigar a coleta em Rust em uma transição existente antes do encerramento, sem polling. Campanha aberta e M07 bloqueado.

17/12 · Base 9b8a29d. [Build 18](../../tasks/147-painel.md#resultado-do-build-18), Performance por lote e rota na CLI e TUI. 25 testes locais e PTY aprovados, histórico preservado. Restam 2,9 GiB. M06, M05 e M00 autorizados no encerramento. Campanha em andamento, nenhuma promoção a M07. Próxima frente transversal 136/144/146, atribuição de memória por geração, trabalhadores e amostras nos fluxos preservados. Avaliar disponibilidade de pares e controle Android antes de ampliar carga.

17/12 · Base 0ffa96e. [Build 17](../../tasks/141-reuso.md#verificação-de-artefatos-em-blocos), 80 resumos conferidos e CLI seletiva 3/3 sob carga. 3,3 GiB livres. Priorizar reanálise offline de 74e1313094 e de336470b0 para AET-146/147. Evitar atribuição causal ao Studio. Preservar os controles antes da rotação de dez lotes.

17/12 · Base 9dadce6 publicada. [Build 16](../../tasks/135-cliente.md#notificação-do-produtor), 3/3, mais de 99% do trecho até as ofertas precedeu o primeiro registro. Investigar inicialização e custo de memória das verificações. Aprovação específica recebida do mantenedor para M06, M05 e M00 no encerramento quando atendidos os pré-requisitos. Campanha aberta.

17/12 · Base 53f10f0, análise Rust offline do build 15. [25 sessões](../../tasks/134-prontidao.md#decomposição-do-preparo) e [durações de serviços](../../tasks/135-cliente.md#durações-do-systemserver). O novo SystemServer até armazenamento ocupa 69,21–77,88% do preparo final. Próxima investigação conjunta sobre observação monotônica na autoridade antes da notificação e confirmação de estabilidade antes da apresentação. Preservar reabertura, política e canal Binder. Sem alteração do runtime.

17/12 · 5be65da com alterações locais, 0.6.2+15. Lote seletivo consolidado, campanha aberta. [AET-141](../../tasks/141-reuso.md#resultado-do-build-15) com busca em Rust, 82 testes seletivos e economia local de 1,12 ms por par. [AET-135](../../tasks/135-cliente.md#resultado-do-build-15) com comandos e 3/3 em 5bad193de5. Studio presente em 34/93 amostras, sem atribuição causal. Próxima investigação em conjunto, separar publicação e observação das ofertas PM/AMS (13,610 s desde managed.spawn no instalado), áudio e fase 550, e localizar custo do terceiro preparo temporário (8,300 s, zero alterações). Preservar validação de persistência. AET-148 incremental. M00 e regressões integrais reservadas ao fechamento.

17/12 · Desempenho retomado por prioridade do mantenedor, AET-148 incremental. 5be65da com alterações locais, build 14 mantido, lote seletivo sem alterar runtime. [Concorrência SQLite](../../tasks/138-wal.md#concorrência-e-custo-de-abertura) com 40 testes aprovados, sem promoção ao perfil instalado. [Sete lotes](../../tasks/134-prontidao.md#resultado-dos-sete-lotes) com seis falhas preservadas. No temporário investigar estabilidade e reserva no terceiro preparo, sem dispensar a prova de persistência. No instalado separar o instante da oferta de PM/AMS e do callback 550 da leitura no supervisor. Avaliar custos do alarme e da espera de armazenamento. AET-139 continua bloqueada por autorização ausente. Manter AET-140 e o controle de dois eventos de áudio. Reproduzir com os comandos nas tarefas. M00 e regressões integrais reservadas ao fechamento conforme ADR 075.

[AET-131 · lista interna](../../tasks/131-dashboard.md#lista-de-testes-internos-em-detalhes) · Verificados 390 resultados do caso 28 de 6bc88f927a e 380 eventos do caso 45 de fc594ea453, em PTY. O cabeçalho inclui apenas casos, os eventos ficam em Detalhes.

[AET-148 · build 14](../../tasks/148-sessao-rust.md#registro-de-saída-no-darwin) · 5be65da com mudanças locais, macOS 27.0 arm64, Rust 1.100.1. Builds 9 e 10 aprovados 3/3 após repetição. Build 11 falhou no encerramento temporário. [Build 12](../../tasks/evidencias/148/2712b125ce.jsonl) passou 3/3. O build 13 prepara propriedades, VINTF, IFW e montagens em Rust. [Falhas no áudio e no encerramento](../../tasks/evidencias/148/5fdb6591bc.jsonl). O build 14 registra NOTE_EXIT antes de enviar SIGTERM. Reproduzir com `target/release/aether test m06 --only v6-public --only v6-temporary`. Preservar os controles do laboratório. A migração continua em tools/android_session/session.py, com a trava do volume, protocolo de boot, janela, entrada e encerramento. O despacho das cinco campanhas ainda usa Python em src/interfaces/cli/mod.rs. Conferir processos e PATH vazio antes do aceite. [Instalado aprovado e reconexão ao lmkd no temporário](../../tasks/evidencias/148/2bd48e055d.jsonl). [Repetição seletiva](../../tasks/evidencias/148/1bb8f1fc4f.jsonl) 2/2 com os cinco manifestos equivalentes ao build 12. Intermitência ainda em investigação.

Em 17/12 às 12h33, só 2 GiB livres no host. Verificar capacidade antes de novos lotes. Evidências e controle LAB preservados. Não fechar sem [aceite sem Python](../../tasks/148-sessao-rust.md#aceite-ainda-pendente).

[AET-131 · 0.6.1+3](../../tasks/131-dashboard.md#atualização-dos-testes-ao-vivo) · Dashboard acompanhou a troca de cf36516bab para d7bc26930e sem entrada de teclado. Seleção local panel e runner 2/2. CLI e dashboard recompilados.

[AET-148 · build 2](../../tasks/148-sessao-rust.md#resultado-em-0602) · [CLI cf36516bab](../../tasks/evidencias/148/cf36516bab.jsonl) 3/3 com avaliador Binder supervisionado pelo Core. Próximo recorte em domain e process do adaptador. Manter caminhos do laboratório e provas de retenção.

**17/12 · árvore local sobre 5be65da, validação seletiva.** [AET-138](../../tasks/138-wal.md#resultado-da-interrupção-no-android) recuperou a escrita Android interrompida no laboratório c0aea7555f. Próximos controles de concorrência SQLite e revogação. [AET-139](../../tasks/139-chaves.md#chamadores-em-sessões-completas) segue com referência nula em dois chamadores por preparação. Rastrear a publicação de IKeystoreAuthorization, sem substituir a autorização pelo estado CE. [AET-140](../../tasks/140-servicos.md) mediu o início e callback do Health Connect, manter o serviço. CLI d7dbdc0b51 aprovada 3/3.

[AET-148](../../tasks/148-sessao-rust.md#resultado-em-0601) · 0.6.0+1, versão e build sincronizados no dashboard e na CLI (ADR 078). [CLI a00a1597e5](../../tasks/evidencias/148/a00a1597e5.jsonl) 3/3 após corrigir EINVAL do primeiro transporte. Validados em Rust os marcadores de prontidão, leitura do inode por FD, leitura de packages.xml e cache das quatro projeções. AET-148 continua prioritária. Sem python3 no PATH, iniciar o Counter instalado ou temporário ainda falha. Prosseguir pelo ciclo de vida dos workers, Binder, projeções, serviços, configurações e remoção dos canais de transição. A tarefa lista métodos e controles. [Retenção filtrada](../../tasks/148-sessao-rust.md#controles-adicionais-de-retenção) ainda tem falhas intermitentes de áudio e apresentação. M05/M06 integrais e M00 reservadas à consolidação autorizada. Não iniciar M07.

### Histórico de 17/12

**17/12 · 09bf01f, validação seletiva concluída.** [Preparação visual](../../tasks/125-qgk-servicos-sob-demanda.md#resultado-do-perfil-de-preparação) sem processo autorizado nem endpoint de app. Persistem três passagens ABX com 9, 3 e 0 mudanças, mediana das três durações de 7,31 s. AET-125 continua aberta. M00 3c8cb4ccab e CLI 49b8b17b0f passaram. AET-138 e AET-139 em investigação conjunta. Em v6-public de 49b8b17b0f, managed.stderr:5660 mantém EBADF em mmap do índice, antes de CleanupManager.verifyKnownUsers. Estudar concessão por volume, inode, duração dos mapas e truncamento. Não liberar mmap genérico. Validar o caso reproduzido e seus controles antes das regressões integrais.

### Etapa anterior

**17/12 · Consolidação seletiva e próxima investigação.** [AET-140](../../tasks/140-servicos.md#instalação-visual-e-áudio-lógico) em 43c6bbc e 107d35e. Instalação visual sem busca do coletor ausente e encerramento com retorno da fila de escrita. CLI 1a7ed01bf7 aprovada 3/3, M00 3558b89399 aprovada. Recompilar o DEX visual com sh tests/fixtures/framework-probe/build-direct.sh visual antes de reproduzir em outro checkout. A regressão integral M05/M06 ainda é necessária no próximo ponto transversal.

Investigar agora as três passagens de provision em src/core/app/activity.rs. Somaram 29,15 s de 52,42 s no temporário. Comparar as chaves ABX modificadas, seus escritores e o momento do primeiro desbloqueio com a evidência da AET-125. Uma passagem só pode sair com identidade, autorização, IME, confiança e persistência equivalentes em reabertura. A rota instalada continua dependendo do SystemServer. Uma amostra de 8,56 s não estabelece ganho nessa rota.

## Levantamento anterior

**Fase 1, investigação transversal.** O último lote já estava em validação seletiva ao chegar a instrução permanente. Não iniciar novas implementações até concluir o levantamento e planejar o conjunto. A próxima passagem deve cobrir abertura e autorização, recursos compartilháveis, memória e transporte gráfico em conjunto. Conservar a CLI e o caminho headless. Não pressupor daemon, UID comum ou confiança entre ambientes.

- Concluído com evidência histórica, AET-133. Manter [auditoria](counter_execution_audit.html) e o painel original. AET-030/031 e M06 não foram reabertos.
- Em andamento, AET-043/116/119/125/130/132 e os recortes de 134–143 descritos no quadro. Ainda falta fechar o grafo das dependências obrigatórias, retirar o ART auxiliar, separar a disponibilidade legítima de CE da prontidão global, comprovar WAL e Keystore e comparar as alternativas de apresentação e compartilhamento.
- A [série do Counter](../../tasks/137-gestos.md) separa janelas estabilizadas dos primeiros cliques. 89–114 ms com espera anterior não demonstram redução do custo do listener. A [reanálise e validação ao vivo](../../tasks/142-janelas.md) preserva a primeira recusa de resize, confirmação por geração e correção de foco.
- Controles completos anteriores à última alteração de descritores e JNI, M05 com M00 [42/42](../../tasks/evidencias/142/m05-c2a4d72a18.jsonl), M06 [44/44](../../tasks/evidencias/142/m06-fee3d7114d.jsonl). A bateria [2d86c3908b](../../tasks/evidencias/135/slice-2d86c3908b.jsonl) é seletiva, 361 Rust aprovados e 2 ignorados, foco, buffers, build e Counter público aprovados. Não extrapolar aos demais APKs.
- O histórico de mudanças inclui 46b78e8 (ANGLE), 5743342 (classificação de texto), 70dcfd4 (APEX), b7f888a (oráculo de recuperação), fce59c5 e 242072b (resize), 54b682c (foco da automação), 76f4b8b (replay). Preservar edições locais do autor no README, AET-132, materiais de pesquisa e site.

## Descobertas que determinam os próximos passos

1. Rastrear o chamador dos dois [pedidos ao Gatekeeper](../../tasks/evidencias/135/interest-2d86c3908b.log) pelo SystemServer. Há procura com códigos 2 e 1. Uma oferta sem despacho não permite retirar descoberta, morte nem autorização. Verificar a diferença entre transação enfileirada, resposta e uso. Cruzar com LockSettings, IVold e Keystore.
2. Seguir prepare_installer e complete_installer até onIdle e o despacho real em InstallActivityProbe. O shell conserva UID 2000, verifica PM e AMS novamente e exige autorização do Core. O cliente visual deixou de carregar a fila JNI. ART e a transição checkFinishBootingLocked permanecem. Separar os efeitos da fase 600 de diagnóstico, identidade e disponibilidade. Não pular controles de firewall para ganhar tempo.
3. Cruzar os PIDs dos pares v6-same e v6-distinct com o inventário público. Atribuir páginas por objeto e geração, incluindo compressão e swap. Não tratar RSS somado como memória exclusiva. Diferenciar workers do laboratório e da CLI.
4. Seguir o RGBX desde a fila Rust até Metal. A fila e o cache compartilham uma única referência de arquivo por alocação. O envio de direito, novo mapa no apresentador e shader ainda existem. A alternativa IOSurface e o compartilhamento entre aplicativos continuam hipóteses.
5. Registrar fontes, lacunas e matriz no quadro antes de passar à fase 3. Reproduzir primeiro com dados arquivados. Não iniciar regressões para cada frente.

## Reprodução

Executar da raiz conforme as fases e o roteamento de evidências. Os diretórios locais das suítes estão sujeitos à retenção. Usar os resumos versionados quando os traços brutos expirarem.

```sh
python3 tests/differential/visual_replay.py --only layout
python3 tests/differential/visual_replay.py --jobs 2
sh tests/fixtures/framework-probe/build-direct.sh visual
./target/release/aether test m06 --only v6-buffer --only v6-focus --only v6-public
./target/release/aether test m06
./target/release/aether test
```

Os dois últimos comandos são de consolidação, em sequência. O último inclui M00. Para reconstituir o lote 2d86c3908b usar target/differential/suites/m06/20261217-003100-2d86c3908b e o registro local de evidence-run 20261216-213059.7HzLfFhG. Nenhum trabalho em segundo plano é necessário à retomada.

## Última passagem de investigação

A revisão 0828d3f contém o recorte seletivo iniciado antes da instrução permanente. O [inventário de pares](../../tasks/144-compartilhamento.md) identifica 368 vidas supervisionadas em nove sessões. Os dois PIDs com 133 e 135 threads em Counter + Layout pertencem a managed. A captura não mede o custo marginal das páginas. AET-144 a 147 ampliam o quadro de 15 para 19 entregas. AET-133 permanece a única entrega integralmente encerrada desse conjunto.

**Sequência da leitura pendente.** Completar os arquivos e respectivos chamadores antes de declarar a investigação encerrada. Manter os apontamentos de versão das [auditorias de serviços](auditoria-servicos.md), [workers](auditoria-workers.md) e [entrada](auditoria-entrada.md).

| Frente | Ponto de partida no código | Prova ainda ausente |
|---|---|---|
| 134, 139, 140 | session.py:2514 complete_installer, HeadlessServer.java:93 onIdle, Android 15 UserController.java:721–854 | Isolar o efeito de cada transição e diferenciar retirada CE de simples demora de broadcast |
| 135, 132 | session.py:2481 prepare_installer, InstallActivityProbe.java launch e start, visual_request.rs:115 check_dispatch | Comparar todas as chamadas e erros do cliente UID 2000 com AIDL e Parcelable da revisão, inclusive troca de assinatura durante espera |
| 136, 144 | session.py:2581 exercise_readiness, binder/domain.rs, worker_inventory.py:20 group | Obter composição pública do segundo app e custo por página. Rastrear áudio lógico, Gatekeeper, saúde, netd, lmkd e linguagem de cada callback |
| 138, 139 | descriptors/volume.rs, descriptors/mod.rs mapping_source, memory/syscalls.rs map, IVold e Keystore | Identidade do inode, concorrência dos locks, truncamento, checkpoint e revogação sem liberar MAP_SHARED genericamente |
| 141 | session.py:692 stage_role_apex, m03.rs, PackageManagerService, libcore ClassPathURLStreamHandler | Diferenciar falta de recurso e erro estrutural de arquivo. Medir delta semântico de settings com e sem mudança de pacote |
| 119, 137, 142, 143, 145 | presentation.rs present_next, frame_reader.h aether_packet, android_window.swift receive e draw, HeadlessServer.visualInput | Correlacionar gesto, listener, invalidação, desenho, quadros, mapa, GPU, escala e encerramento. Comparar variantes A–D |
| 146, 147, 130 | visual_cohort.py pair, graphics_profile.py, tests/support/dashboard/src, counter_board.py | Escala sob pressão, fontes e relógios comparáveis, representação de indisponibilidade, atualização dos diagramas gerados sem perder os 14 anteriores |

No Android 15 de referência, UserController.finishUserUnlocked exige CE já disponível e estado corrente do usuário antes de mudar para RUNNING_UNLOCKED. Atualiza UserManagerInternal, termina o progresso, inicia persistentes e instala provedores antes do broadcast. Observar USER_UNLOCKED é distinto de conceder CE. A substituição do gatilho precisa preservar esses efeitos para consumidores que os exijam. O preflight de InstallActivityProbe exige o componente bloqueado no primeiro acesso. Isso também precisa de um caso legítimo para ambiente já autorizado antes de compartilhar infraestrutura. Não eliminar a segunda verificação de identidade.

### Próxima leitura após 988a761

[Dois chamadores da autorização](../../tasks/139-chaves.md#separar-descoberta-credencial-e-disponibilidade-de-ce) e [WAL](../../tasks/138-wal.md) reproduzidos nos logs de 2d86c3908b. Fontes Android 15 r1 lidas nos trechos relevantes em target/bench/post-m06/identity, links na AET-139. Continuar a revisão completa de armazenamento, política, flags Binder e ciclo de vida de credenciais. Prosseguir independentemente com a composição dos workers por domínio, rastreio de subgates e variantes gráficas. Fase 1 permanece aberta. Nenhuma bateria nova foi iniciada para o levantamento.

### Apresentação e clique

[Comparação visual e dados](../../tasks/137-gestos.md#onde-estão-os-190-ms) extraídos de quatro gravações. Cinco apresentações intermediárias por clique imediato e uma por clique estabilizado. [Cadência](../../tasks/145-transporte.md#cadência-nas-gravações-existentes) de 33,33 ms em 90/94 intervalos do Counter de laboratório e 7/7 de cada controle público curto. Hipótese a investigar com os relógios separados de produção, in_flight, submissão e apresentação. Verificar por que o primeiro drawable cai em dez das onze sessões, preservando o controle de teclado. Não há prova de ganho da remoção de um estágio da GPU.

### Workers e serviços lógicos

[Mapa por PID](../../tasks/136-workers.md#atribuição-pública-na-revisão-0828d3f) atualizado. [Áudio](../../tasks/140-servicos.md#áudio-e-conectividade-no-counter-público) ainda acionado pelo sistema. Correlacionar duração efetivamente amostrada e duração até coleta antes de estimar qualquer economia. Priorizar o caminho de managed, a transição do usuário, os 5 quadros intermediários e a composição repetida no segundo APK. No levantamento restante, identificar no código o acionador de cada uma das 146 entradas do inventário, completar leitura dos componentes e classificar os vínculos ainda inferidos. Não fechar por contagem de testes.

### Demanda observada em 2d86c3908b

[Fronteira estática e Binder](../../tasks/140-servicos.md#ativação-e-demanda-do-counter-instalado-em-2d86c3908b) cruzada com 146 locais ou classes de composição e 37 chaves do APK. O grafo omite inclusive NetworkManagementService. Revisar os objetos Binder retornados, chamadas locais e JNI antes de reduzir o conjunto. [Recuperação de instalações](../../tasks/141-reuso.md#instalador-em-reabertura) e [identidade do produtor](../../tasks/144-compartilhamento.md#limite-de-confiança-do-alocador) limitam reuso. A fase 1 continua aberta. A seguir rastrear controle de propriedade entre domínio, autoridade de janelas, compositor e apresentação, e dependências da autorização do lançamento. Não promover mudanças com base em ausência de eventos.

[183 intervalos do Counter](../../tasks/143-quadros.md#intervalos-consecutivos-do-counter) reconstruídos com as gravações da AET-137. A janela mantém uma submissão pendente até conclusão e apresentação. Investigar idade antes do envio e relógios de cada tentativa. O tempo após commit ainda inclui espera por apresentação. Sem evidência para antecipar recibos ou trocar o backend.

### Abertura pública e serviços sem consumidor

Após 0948494, [proxies do shell](../../tasks/135-cliente.md#fronteira-de-substituição-do-shell), [efeitos do despacho](../../tasks/134-prontidao.md#três-provas-distintas-na-abertura), [controles da CLI](../../tasks/132-caminho-run.md#controles-de-laboratório-ainda-presentes-na-cli) e [falhas anteriores ao processo](../../tasks/140-servicos.md#trabalho-disparado-pelo-modelo-de-dispositivo) investigados por leitura de fontes, dexdump e quatro logs existentes. As 40 falhas de criação Android não representam 40 processos adicionais. Rastrear origens de binding e broadcasts, consumidores de storaged e fronteira da política efetiva de IntentFirewall. A fase 1 continua aberta. Não há novo resultado de execução nem promoção. Comandos locais de derivação em target/bench/stage2/launch135, formatos, fontes e critérios de reprodução nas tarefas respectivas.

### Após a97593b

A [sequência privada e externa](../../tasks/139-chaves.md#prontidão-privada-e-falha-do-armazenamento-externo) revela uma exceção antes das notificações de usuário de IVold e storaged, inclusive no controle antes do segundo reset. Não remover proteção ou simular MediaStore. [Autoridade e logs](../../tasks/132-caminho-run.md#autoridade-e-mensagens-diagnósticas) e [leituras do APK](../../tasks/141-reuso.md#leituras-de-apk-com-donos-distintos) delimitam onde a integridade deve ser preservada. Próximo levantamento de fase 1 inclui a entrega de identidade a partir de installd, invalidação de concessões e autorização sensível de Keystore. Os resultados continuam derivados das execuções arquivadas.

### WAL após 9f4855a

[Trinta logs distintos](../../tasks/138-wal.md#verificação-de-usuários-interrompida) com falha de reconciliação de seriais no construtor do gerenciador de chaves recuperáveis. AET-138 em investigação, requisito de aceite integrado da prontidão, independente do desenvolvimento da AET-139. Verificar o ciclo de locks na plataforma e o limite de redução do arquivo com páginas vivas. A duração do construtor não indica ganho de segundos. O principal custo continua na composição do servidor antes de package e activity.

### Servidor e VM auxiliar após e4860b1

[CPU do servidor](../../tasks/136-workers.md#trabalho-do-servidor-até-o-retorno-do-cliente) e [sobreposição do shell](../../tasks/135-cliente.md#quanto-custa-a-espera-da-vm-auxiliar). Em af42 o shell permaneceu com cerca de 101 MiB de footprint e quase sem CPU durante parte do boot enquanto managed acumulou 5.398 ms de CPU. Não equiparar duração de espera a economia. As amostras atuais do servidor já somam mais de um milhão de chamadas Mach por abertura. Investigar a distribuição por etapa antes de atribuir a uma primitiva. O levantamento não mudou os perfis nem disparou uma bateria.

### Lote de prontidão privada · AET-132, 134, 139 e 141

Levantamento fechado para a entrega de estado de installd. [Acionadores de serviços](../../tasks/140-servicos.md#origem-das-tentativas) permanecem fora da migração até provar equivalência. A prova anterior dependia de stdout, stderr e leitura integral de CreateArgs. Planejamento do lote sob ADR 077, sem alterar AIDL ou fabricar CE.

1. Producer Rust installd/mod.rs serve após registro e layout real, create individual e em lote após status Ok. Um canal exclusivo por geração, sem novo worker, log, arquivo persistente ou singleton. Vincular dispositivo e inode do volume, pacote do catálogo, usuário, flags, SDK, UID e inodes CE/DE. Não aceitar campos de intenção do APK.
2. m03::installd transfere apenas no reopen público. Rejeitar alias de fd. session.py start_installd substitui espera por texto e leitura de layout. supervise_ui consome uma vez antes da admissão, preserva flock, contexto, assinatura, hash, IVold e Core. Sem fallback em erro. Controle LAB permanece no contrato anterior.
3. Matriz antes da bateria: produtor individual/batch, erro e flags parciais, canal alheio, morte, silêncio, duplicação, truncamento, troca de diretório, replay e log forjado. Exigir zero admissão indevida e zero leitura dos dois logs para as decisões migradas em qualquer filtro. Executar em paralelo casos offline independentes, depois Counter público isolado com registro de custo até processo e apresentação, comparar com 2d86c3908b. Repetir apenas falhas antes da consolidação M05/M06/M00. Não inferir ganho de startup por eliminação de leituras. Reverter produtor e consumidor juntos se houver divergência. WAL, Keystore, ART auxiliar, HOME e WMS continuam abertos.

### Confirmação privada entregue · próxima investigação

[Produtor, supervisor e resultados](../../tasks/139-chaves.md#confirmação-privada-de-installd). 18 testes Python, 27 Rust, Clippy, Counter público 2/2 e M00 aprovados. Sem ganho demonstrado. Investigar no mesmo relógio os 598 ms adicionais entre spawn e Metal em ebf7e99a99, comparando 2d86c3908b e demais amostras. Separar VM, buffers e apresentação. Não atribuir a uma mudança por uma única abertura. A aprovação transversal de M05/M06 permanece pendente. As obrigações de 134–147 continuam no Pós-M06.

[Cinco sessões após spawn](../../tasks/145-transporte.md#do-processo-à-primeira-apresentação) localizam a variação antes da recepção do primeiro buffer. A marca core.visual.attached é de posse do PID. Investigar o intervalo até o attach Android, sem misturar instantes de relógios diferentes. Detalhes de reprodução na AET-145. A hipótese de gargalo de GPU para a variação entre essas duas sessões perdeu força.

### Após 0b8535a · AET-135 e abertura temporária

[Provas do cliente e provisionamento](../../tasks/135-cliente.md#verificação-da-rota-pública). Seis chamadas Java Binder do shell na abertura pelo catálogo, antes oito. As amostras até Metal de 9,088 e 8,605 s não isolam desempenho do navegador nem da mudança. Corrigida a chamada órfã de um experimento retirado. 2f49410cd9 validou CLI por nome e caminho. M00 8cb588d1a5 passou. O novo v6-temporary é sequencial, usa as mesmas fixtures e soma uma cobertura ao plano M06. Preservar o lote anterior de 44 casos como histórico. Próximo levantamento inclui o corte de 3 sessões de preparação, o ART auxiliar e a prontidão protegida. Não dispensar as regressões integrais M05/M06 no ponto de consolidação transversal.
