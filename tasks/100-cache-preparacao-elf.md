# AET-100 — Avaliar um cache da preparação dos ELF

**Estado** — Condicional. Ativada se a [AET-099](099-inicializacao-runner.md) mostrar que a análise repetida de cada ELF domina a preparação.  
**Dependências** — [AET-099](099-inicializacao-runner.md).

Tarefa técnica de desempenho de prioridade posterior. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Medir se reaproveitar entre execuções os resultados da preparação reduz o tempo de carga sem enfraquecer a admissão. Resultados candidatos:

- inventário de sítios TLS, x18 e `svc`;
- plano de relocação;
- geometria.

## Relação com outras tarefas

A [AET-086](086-deploy-incremental.md) reaproveita validação e extração de APK em implantações repetidas. A [AET-071](071-reuso-analise-apk.md) evita analisar o APK duas vezes. A [AET-044](044-ativacao-e-cache.md) trata de sessões e serviços. Aqui a unidade é o ELF admitido pelo runner, e a chave e a invalidação ficam compatíveis com essas tarefas.

## Restrições

- Chave por SHA-256 do ELF, revisão do runner e versão da política de admissão. Qualquer mudança invalida a entrada.
- O cache não substitui a verificação do binário em cada carga. Uma entrada corrompida ou adulterada é detectada e recusada.
- Nenhum dado compartilhado entre sessões sem a análise de isolamento da [AET-039](039-identidade-e-isolamento-ipc.md).

## Critérios de conclusão

- [ ] Medir a carga fria e a reaproveitada, com mediana e dispersão.
- [ ] Testar invalidação, corrupção, concorrência e limpeza antes de decidir a adoção.
- [ ] Registrar a decisão e verificar a baseline do M00.
