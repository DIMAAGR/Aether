# AET-155 — Latência em interação contínua (jogos, arrasto e digitação)

**Estado:** futura, sem início autorizado. Criada em 18/12/2026 por decisão do mantenedor ao pausar a [AET-152](152-latencia-de-interacao.md). Aceite previsto em M10.

## Origem

O mantenedor considerou suficiente, para cliques, o resultado do build 49 (toque até a tela de 91 para 44,5 ms na mediana, Aether 36,6 ms, macOS 7,6 ms). Os itens restantes da AET-152 passam para esta tarefa, voltada a cargas contínuas: jogos, arrasto, rolagem e digitação. O apêndice de método, instrumentos e medidas continua na AET-152.

## Itens herdados (hipóteses, sem implementação)

- **I2 de digitação:** tecla → quadro com o texto novo no Input Probe, com mediana, p95 e p99.
- **I4:** ponte de atrace no perfil de diagnóstico, para a cauda de cerca de 36 ms no p95 de `onDraw` → SF.
- **C6:** `CAMetalDisplayLink` para a cauda do macOS (cerca de 10% dos quadros entre 36 e 46 ms).
- **C3:** fase do vsync do convidado coordenada com as oportunidades do display do host.
- **C4 e C5:** injeção sem espera serial do DOWN e vínculo de reflexão único, com foco e geração revalidados por evento.
- **C7 a C9:** late latching, IOSurface e regiões sujas, e o caminho de desenho do ART se o I4 o apontar.
- **C12 (proposta ao mantenedor, sem decisão):** um período de vsync do convidado menor que o do painel encurtaria os dois quadros do app (cerca de 25 ms). Muda a taxa reportada aos apps e o custo de CPU, por isso exige autorização.

## Fixtures previstas

20/12 · O mantenedor pediu medir e otimizar a fluidez da passagem entre Activities depois de estabilizar a navegação. Usar Settings, About e conversor da Calculator, ida e volta à expressão 7+8, com os três regimes quando os respectivos contratos estiverem demonstrados. Correlacionar toque, despacho, retirada do popup, primeiro quadro do destino, recebimento e apresentação Metal, quadros intermediários e volta; medir congelamentos, intervalos, p95/p99 e ritmo do display com IDs e relógios existentes. A investigação de Latency da AET-169 prepara o instrumento; implementação e medições integradas entram após completar a estabilidade funcional. Manter os demais itens herdados como planejados.

- Input Probe para digitação.
- Uma fixture própria de animação contínua com entrada por arrasto, medida pela mesma linha do tempo (`tasks/evidencias/152/timeline.py`).
- Apps do catálogo da [AET-154](154-catalogo-de-compatibilidade.md) com rolagem longa ou jogo (Mindustry), só depois de admitidos.

## Critérios

Os mesmos da AET-152: antes e depois de cada candidato, mesmo APK, artefatos e perfil; controles de ordem, foco, integridade de buffers, matriz da AET-148 e auditorias. As taxas de 30, 60 e 120 fps continuam referências, não funcionalidades.

## Subtarefas

- [ ] Autorização do mantenedor para iniciar.
- [ ] I2 de digitação. Linha de base de 23/12/2026, com rolagem e arraste, na [AET-142](142-janelas.md#do-evento-à-tela--23122026).
- [ ] I4.
- [ ] Fixture de interação contínua.
- [ ] Decomposição e escolha do lote (C3, C4, C5, C6, C12 conforme a evidência).
- [ ] Medir e otimizar a fluidez de transições entre Activities da Calculator, preservando foco, cálculo, cadência e recibos. [Investigação e plano de 20/12](evidencias/152/atividade-fluida.md).
