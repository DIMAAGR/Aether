# AET-254 · Suíte nova da reconstrução

Planejada em 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Engenharia de testes. Dependências — AET-253.

## Fronteira e execução

O inventário histórico não comprova os novos contratos. Manifesto exclusivo de testes novos e registros TDD de 242–253. [Análise do recorte](../docs/research/reconstrucao/matriz.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Executar a suíte nova completa na ordem da matriz e auditar asserções, lacunas, mutações e logs. Preparar correções agrupadas.

## Contraprova e recuperação

R254 · Usar os controles novos de caso ausente, duplicado, fatal inesperado com saída zero e dependência bloqueada. Conferir também o controle fatal declarado.

Uma invocação sem filtro misturaria legado. Invalidar o resultado do executor defeituoso e repetir os casos afetados após fechamento do lote.

## Critérios de aceite

- Todos os IDs elegíveis executados sem falhas inexplicadas. Bloqueio e skip não contam. Conservar prova de Red, Green e Refactor para cada comportamento.
- Bateria reservada para depois da reconstrução completa. O controle indicado abaixo pertence ao executor preparado até a AET-253. Preservar os resultados brutos mesmo em caso de falha. Seguir os limites de autorização da matriz.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.
