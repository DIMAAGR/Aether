# AET-252 · Remoção das cópias em interfaces e ferramentas

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Shared, CLI, Admin e ferramentas. Dependências — AET-245, AET-246, AET-248, AET-251.

## Fronteira e execução

quoted, fmt de proteção, services e windows e os launch de android_session repetem T10, T17, E28 e E58. [Análise do recorte](../docs/research/reconstrucao/duplicacoes.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Migrar os chamadores para escape, formato de três bits, leitura limitada e entrega de FD por linguagem. Manter filtros, ABI e tipos de proteção distintos.

## Contraprova e recuperação

R252 · Gerar controles Unicode, oito combinações de proteção, arquivo rotacionado, link, linha parcial e falha de spawn com extremo aberto.

Uma biblioteca comum entre linguagens acrescentaria FFI. Restaurar cada grupo com seus chamadores e manter a evidência da divergência.

## Critérios de aceite

- Saída JSON e permissões idênticas, limites cumpridos, nenhum FD órfão. Recontar os 17 grupos e demonstrar uma implementação por contrato em todos os consumidores.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_quoted.md). T10 centralizado no codec compartilhado e consumido pela CLI. T17, E28 e E58 em aberto.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_permissions_json.md). PERM1 a PERM3 e VERB1 a VERB2 aprovados. Reuso do hexadecimal e da palavra inicial da CLI antes da tradução. Sem lançamento do Settings.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_permissions_text.md). R252-TXT1 a TXT3 passaram. Mantidos estados, erros e gramática, sem formatar em temporário por linha.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_limited_file.md). E28 e histórico do Admin. Pilotos de leitura, link, FIFO, troca e limite passaram.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_400d877a.md). CLI separada e T17 conferida em oito combinações nos dois tipos. Saída Lab histórica mantém argumentos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_android_session.md). E58 com posse do canal em erro e sucesso, pré-condições e gramática separadas e uma leitura de cada tabela na entrada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_copy_audit.md). Comparação por conteúdo mostrou seis grupos residuais incluindo o deslocamento de E34.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_157a0b7f.md). Sete pilotos, seis grupos. Preservadas políticas, efeitos e diagnósticos dos dois serviços.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_33b766c6.md). Sete novos grupos. Manter separados oráculos e rótulos distintos e conferir os dois mecanismos repetidos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_residual_groups.md). Escritores unificados e registro das alocações iniciais compartilhado. Cinco grupos estruturais novos com decisões de preservação.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_create_proof.md). O adaptador vivo exige a cobertura dos pacotes antes da conferência de atributos. Reabertura no convidado ainda pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_zip_checks.md). Verificações ZIP comuns às leituras de bytes e arquivo.
