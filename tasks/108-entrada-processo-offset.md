# AET-108 — Separar entrada de processo e tipar o offset da imagem

**Estado** — Planejada. Execução autorizada após os subpassos anteriores.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-107](107-estrutura-loader-runner.md)

## Entrega do lote 5

5a. Isolar `initial_stack` e primitiva de entrada ARM64 em `execution/process`. 5b. Tipar uma conversão `ElfVaddr → ImageOffset` em `loader` com o teste de base não zero e addends negativos. Dependem de 1, e 5b de 4a.

## Critérios de conclusão e validação

A–E. Preservar argv/envp/auxv, entropia segundo o contrato, alinhamento, guardas, SP e retorno cooperativo. Para 5b, conservar limites, valores módulo 2⁶⁴, ABI e instruções no uso crítico. Reversão independente para cada extração e para a conversão.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter pilha/entrada e conversão de endereço separadamente.
