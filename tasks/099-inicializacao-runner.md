# AET-099 — Otimizar a inicialização do runner

**Estado** — Condicional. Ativada se a [AET-097](097-throughput-art.md) mostrar que a preparação do runner pesa no tempo de processo depois de descontado o trace.  
**Dependências** — [AET-095](095-trace-configuravel.md), [AET-097](097-throughput-art.md).

Tarefa técnica de desempenho de prioridade posterior. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Atribuir por fase o tempo entre o início do processo do host e o início do bootstrap do convidado. As fases incluem:

- publicação do snapshot;
- leitura e hash dos ELF;
- admissão;
- adaptação de TLS, x18 e `svc`;
- mapeamento;
- publicação RX.

Reduzir só as fases dominantes.

## Contexto

Na AET-023, o tempo de parede de `references` foi 0,21 s e o trecho do convidado 165 ms. Cerca de 45 ms ficam fora do convidado, entre preparação e encerramento. O carregamento do intérprete mediu cerca de 3,5 ms, com 664 acessos TLS adaptados. [Evidência](evidencias/023-apex-0004.txt)

A [AET-043](043-bench-sessao.md) mede o startup da sessão e da janela. A [AET-044](044-ativacao-e-cache.md) avalia ativação sob demanda entre sessões. Esta tarefa trata só do processo de um convidado.

## Restrições

Verificação de hash, admissão por SHA-256, W^X e publicação única em RX continuam em toda carga. Um cache de resultados fica na [AET-100](100-cache-preparacao-elf.md).

## Critérios de conclusão

- [ ] Publicar o tempo de cada fase de preparação e de encerramento, com mediana e dispersão.
- [ ] Registrar as mudanças adotadas com o ganho medido acima da dispersão e as recusadas com o motivo.
- [ ] Verificar a baseline do M00 e as fixtures do ART.
