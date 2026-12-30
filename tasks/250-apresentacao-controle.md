# AET-250 · Ciclo gráfico, entrada e recursos compartilhados

[Zephyr 656–676](../docs/research/reconstrucao/rodada_zephyr.md) · capacidades compartilhadas entre os dois backends preservando tetos distintos. R250-ZEP1 em módulo focal. Sete pilotos em `k6UxXPsi`, repetidos em `HofvAgl4`. Sem transferência de política gráfica para o Core.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Zephyr, Android e macOS. Dependências — AET-248, AET-249.

## Fronteira e execução

presentation, input, window/state, iosurface_hub e Swift combinam publicação, frame, eventos e encerramento. [Análise do recorte](../docs/research/reconstrucao/apresentacao.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Distinguir propriedade do slot, sinalização, pacing, resize e retirada. Agregar somente eventos substituíveis e preservar caminho sem janela.

## Contraprova e recuperação

R250 · Atrasar fence, reutilizar slot com geração nova, intercalar resize com Close e tecla solta. Rodar controle headless e frame único.

Cópia defensiva por frame elevaria custo. Drenar fences e restaurar pares produtor e apresentador compatíveis.

## Critérios de aceite

- Nenhum slot reciclado antes de confirmação, zero entrada terminal perdida, zero janela no modo headless. Medir frame frio, quente, bytes copiados e esperas.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_eventos_janela.md). Uma busca por evento de GPU ou tela. Sinais distintos e retirada continuam separados.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_switch_cost.md). R250-SW1 a SW3 passaram. Submódulo switching preserva dono, sessão, ordem de validação e efeitos. Sem nova execução de janela.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_window_packet.md). W2–5 passaram, incluindo [recibos](../docs/research/reconstrucao/tdd_window_state.md). A proposta W6 não entrou no produto por poder mudar o momento de recusa de pacotes inválidos.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_window_inputs.md). W7–8 passaram na implementação Rust isolada. A divergência de autorização Swift e Rust para instalação segue registrada para prova própria.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_zephyr_session.md). ZS1–6 passaram. Retirada antes da demanda dispensa consulta de pressão e apresentador. Encerramento terminal e recuperação da abertura cobertos em isolamento, sem afirmar liberação física de Metal.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_metal_host.md). MT1–2 passaram. Recusar dimensões antes do mapeamento, consultar endereços do slot uma vez em cada lado por submissão com desenho.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_display_inputs.md). DI1–5 e [DA1–4](../docs/research/reconstrucao/tdd_display_authority.md). Pilotos de composição, troca e autoridade. Sem sessão Android.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_display_timing.md). DT1–5 verificaram geometria, callbacks, parser e corpo do painel em uma escrita lógica, preservando os marcadores e descritores.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_presentation_queue.md). PQ1–3 aprovados. A recusa do resolvedor deixou de promover e substituir entradas. Stats usa Writer::counted. Conferidos bytes e offsets de 48 combinações. Falta diferencial com produtor real.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_display_split.md). Quatro módulos redistribuídos. Inspeção de autoridade e inserção de filho com menos consultas na fixture.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_display_windows.md). DW1–8 com correção do endereço de dez capturas protegidas e quatro invariantes de capacidade.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_display_owners.md). Sete origens, nove controles e caminho relativo corrigido na compilação integrada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_presenter_routes.md). Rotas diretas conferidas com a declaração e o catálogo.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_presentation_owners.md). Separadas coordenação, ritmo e recibos. Composição gráfica integral pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_presentation_cycles.md). CYC, TURN e PRESS verdes. Corrigidas a publicação local sem movimento ativo e a tecla que ficava marcada quando o fim era recusado.
