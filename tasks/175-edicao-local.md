# AET-175 — Edição local e área de transferência

**Estado** · Planejada para M10. Parte da [decomposição da AET-169](../docs/roadmap/decomposicao-169.md). O aceite global continua na [AET-169](169-quickcore-autoridade.md).

**Origem** · G8, G9, G10.2 clipboard, font, search e uimode, G10.3. Consultar [evidências de partida](evidencias/169/clipboard-g10.md), [matriz diferencial](evidencias/169/matriz-validacao-d.md) (K2–4, K6–9) e [coorte M10](../docs/roadmap/coortes-pos-m06.md).

**Contratos relacionados** · [AET-119](119-substituicao-seletiva-componentes.md), [AET-125](125-qgk-servicos-sob-demanda.md), [AET-138](138-wal.md), [AET-141](141-reuso.md), [AET-142](142-janelas.md), [AET-154](154-catalogo-de-compatibilidade.md), [AET-170](170-configuracao-de-compatibilidade.md). Aplicar somente as dependências da operação observada conforme o [mapa de execução](../docs/roadmap/decomposicao-169.md).

## Subtarefas

- [ ] Correlacionar foco, seleção, fonte, pesquisa e mudança de tema ou idioma com as chamadas reais. Diferenciar edição privada da troca autorizada de conteúdo com o host.
- [ ] Conectar somente as operações observadas aos donos de entrada, conteúdo e configuração. Limitar ouvintes ao consumidor ativo. Usar área de transferência de teste isolada.
- [ ] Em documento descartável, editar texto com acentos, copiar, colar, pesquisar, salvar e reabrir. Conferir seleção, conteúdo e apresentação após alternar foco e configuração.
- [ ] Revogar foco antes da leitura e confirmar o contrato de recusa. Provar que cancelamento não altera o documento nem a área de transferência pessoal.
- [ ] Medir entrega de tecla até quadro com a alteração e contar consultas repetidas por edição. Registrar a carga residual sem foco.

## Evidência para aceite

Vincular os casos por pacote, versão, regime e operação no [catálogo](154-catalogo-de-compatibilidade.md). Registrar a primeira divergência, os controles negativos e a medição antes e depois. Aplicar os [critérios comuns](../docs/roadmap/decomposicao-169.md#critérios-comuns) no lote de M10. A prova desta tarefa cobre somente seus contratos.
