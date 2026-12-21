# AET-181 — Integração web e validação entre regimes

**Estado** · Planejada para M16. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G2, G10.2–3, G11, G12 e D–G. Consultar [evidências de partida](evidencias/169/matriz-validacao-d.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (L1 e K1–10) e [coorte M16](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-070](070-compatibilidade-apps-reais.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-130](130-consolidacao-qgk.md), [AET-144](144-compartilhamento.md), [AET-146](146-escala.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-157](157-qualidade-arquitetural.md), [AET-168](168-auditoria-servicos-system-server.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Classificar os pedidos reais em VIEW, Custom Tabs e WebView incorporada. Inventariar navegação, callbacks, dados por origem e provedores exigidos. Não inferir suporte a um contrato pelo sucesso de outro.
- [ ] Integrar apenas os contratos demonstrados ao proprietário pertinente. Para conteúdo incorporado avaliar WebKit nativo sob demanda com dados separados por aplicativo. Registrar incompatibilidades em aberto.
- [ ] Usar conteúdo local controlado para confirmar navegação, volta, histórico, isolamento entre apps e revogação. Separar resolução de navegador, entrega externa real e composição dentro do aplicativo.
- [ ] Recusar esquema indevido, gesto consumido e acesso cruzado a dados. Auditar a matriz de responsabilidades dos três regimes, incluindo os itens que ficaram bloqueados nas coortes anteriores.
- [ ] Comparar inicialização, interação, memória e encerramento dos três regimes em ordem intercalada. Encaminhar resultados e pendências D–G à AET-169, que mantém o aceite global.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M16. A prova desta tarefa cobre somente seus contratos.
