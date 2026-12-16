# AET-133 — Correlação causal do Counter instalado

**Em andamento** · pós-M06 · QuickCore e apresentação · depende de AET-032/033 e dos marcos de AET-043/132. Alimenta 119/125/130.

O mapa manual identifica o caminho provável. A contagem de quadros não distingue uma repintura do efeito do clique. Relacionar a entrada pública, a sessão, PID, gesto e drawable sem modificar o APK ou expor dados de outras janelas. AET-043 mantém o profiling geral, AET-119 mantém a autoridade de janelas. Aqui o produto é uma prova reproduzível por gesto e um quadro navegável.

## Matriz preparada antes da execução

- [ ] Build release comum e variante opt-in. Revisar seleção por digest instalado, diagnóstico completo e duração limitada. Recusar escopo inválido. Sem injeção global ou captura de tela do usuário.
- [ ] Unitários offline do correlacionador. Recusar eventos ausentes, duplicados, trocados, evidência adulterada e sessão incompleta.
- [ ] Integração em série, Counter AET-069 instalado. Verificar autorização, primeiro quadro, foco, dois pares down/up, Count 0 → 1 → 2, fechamento, revogação e coleta completa. Manter referência Android independente.
- [ ] Medir entrada até apresentação e recibo em relógio comum. Separar efeito do OCR, esperas e CPU do encaminhamento. Indicar lacunas JNI, Binder e escalonamento. Comparar coleta ligada/desligada com a mesma retenção.
- [ ] Confrontar mapas navegáveis com arquivos brutos, conferir agregações, ligações e limites. Regressões M00/05/06 no ponto de consolidação.

## Execução e reversão

Compilar com keystore e, em separado, counter-audit. O build.rs isola a fixture Swift. launch_visual_with_logs inicia o relógio, supervise_preview limita e encaminha o pacote validado. CounterClicks lê somente a faixa do drawable próprio e dispara NSEvent local após recibo. Rejeitar clique externo, perda de foco ou timeout como prova. Captura global e alteração do listener mudariam o escopo. OCR pode errar e impor custo, preservar recortes e comparar com controle. Para reverter, recompilar somente com keystore. Preservar as evidências anteriores e invalidar medições se mudar APK, ambiente, relógio ou apresentador.

**Experimento gráfico H1.** Custo de preparação de janela no caminho do quadro. Em variantes diagnósticas idênticas A (tardia) e B (prévia oculta), alternar ABBA, manter autorização prévia, renderer, verificador e retenção. Comparar ms de bloqueio, primeiro quadro, total CLI, eventos, descartes, CPU parcial, wakeups e footprint. Rejeitar exposição antes do pacote, perda de foco, falha de revogação ou alteração de geometria. Amostra exploratória sem promoção automática.
