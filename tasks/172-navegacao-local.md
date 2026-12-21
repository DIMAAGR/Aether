# AET-172 — Navegação local e ciclo da sessão

Build 104 · QuickCore abriu Notes 13 fora do catálogo. Uma sessão apresentou 34 quadros e encerrou normalmente. Outras perderam a conexão no encerramento. Abertura demonstrada, estabilidade pendente. Splash → MainActivity com filtros MIME e primeiro lançamento singleTask. Reuso de tarefa ainda sem prova.

**Estado** · Em andamento no M07. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G2, G9.8, G11.18, G12.4–5. Consultar [evidências de partida](evidencias/169/vinculo-g12.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2, K3, K5–7, K10) e [coorte M07](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-062](062-admissao-apks-terceiros.md), [AET-119](119-substituicao-seletiva-componentes.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-132](132-caminho-run.md), [AET-137](137-gestos.md), [AET-147](147-painel.md), [AET-149](149-confinamento-hospedado.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-170](170-configuracao-de-compatibilidade.md), [AET-171](171-volume-apos-reinicio.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Identificar a primeira operação que bloqueia instalar, resolver e iniciar o APK fora do catálogo. Separar identidade da instalação, autorização de execução e capacidade ausente no lançamento. Correlacionar PID, perfil, vínculo e primeiro quadro.
- [ ] Integrar as operações de navegação e encerramento que faltam nas autoridades existentes de Activity e janela. Registrar os serviços indispensáveis por regime, inclusive as divergências no Híbrido.
- [ ] Com Calculator, abrir menu, mudar o tipo de cálculo, visitar Configurações e Sobre, voltar à expressão e obter 15 em 7 + 8. Separar resolução web da entrega externa e verificar idioma em instalação descartável. Repetir redimensionamento e incremento no Counter.
- [ ] Recusar pacote alheio, token expirado e gesto reutilizado. Observar perda de foco, pausa, destruição, morte do cliente e liberação de janelas, processos e canais sem afetar outra sessão.
- [ ] Comparar entrada da CLI até apresentação Metal, latência de ida e volta e encerramento separado. Reusar a linha de base de cliques apenas se a captura A0 for válida.

## Investigação de 21/12/2026

A primeira barreira do Notes 13 com o SDK presente é a autorização de execução. O instalador publicou o pacote e o launcher. A resolução por nome devolvia erro de argumento (130233.gZIDSMtd), divergindo da resolução pela pasta. A consulta dirigida agora usa a instalação solicitada sem varrer outros pacotes. [Prova de recusa nos três regimes](076-execucao-instalada.md#evidência-dirigida-de-21122026). A sessão para antes de PID convidado, vínculo ou Metal. Não atribuir ao Notes uma ausência de serviços sem alcançar o consumidor. Prosseguir pela prova de identidade e primeira utilização da AET-062. No [Dock](079-launcher-macos.md), o fechamento do Counter preservou a sessão da Calculator.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M07. A prova desta tarefa cobre somente seus contratos.
