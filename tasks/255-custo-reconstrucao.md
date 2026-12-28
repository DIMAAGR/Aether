# AET-255 · Custo e estabilidade da reconstrução

Planejada em 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Engenharia de desempenho. Dependências — AET-254.

## Fronteira e execução

As séries anteriores têm populações, perdas e relógios diferentes. custos.md e plano_perfil.md definem hipóteses e instrumentos. [Análise do recorte](../docs/research/reconstrucao/plano_perfil.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Comparar pares de builds isolados e cinco regimes de coleta. Agrupar falhas de toda a suíte nova, corrigir e repetir afetados e bloqueados antes de pedir aprovação.

## Contraprova e recuperação

R255 · Introduzir sobreposição conhecida, perda de eventos, métrica ausente e amostra abaixo da resolução. Confrontar com série de duração conhecida.

Média isolada oculta cauda. Invalidar pares contaminados, retornar à configuração controlada e medir de novo sem excluir outliers seletivamente.

## Critérios de aceite

- Publicar os 14 orçamentos, dispersão, custo incremental e casos inconclusivos. Cumprir tetos de 0,1%, 1% e 5% ou manter pendência sem relaxamento automático.
- Bateria reservada para depois da reconstrução completa. O controle indicado abaixo pertence ao executor preparado até a AET-253. Preservar os resultados brutos mesmo em caso de falha. Seguir os limites de autorização da matriz.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.
