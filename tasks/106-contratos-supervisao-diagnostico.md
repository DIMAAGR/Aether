# AET-106 — Encapsular os contratos de supervisão e diagnóstico

**Estado** — Concluída.

**Dependências** — [AET-105](105-pilares-fisicos.md)

## Entrega do lote 3

Depois de 2a, mover `Outcome/Termination` para `core/contracts/supervision` e `Check/State` para `core/domain/diagnosis` em dois passos. Preservar a API via reexport em `supervisor` e `doctor`. Revisar a visibilidade de cada auxiliar separadamente, inclusive os `#[doc(hidden)]` usados por outros crates.

## Critérios de conclusão e validação

A, B, `cargo check --locked --all-targets --all-features` e compilação explícita do driver. Mesmas variantes, campos, classificação e apresentação no CLI, inclusive sinal e timeout. Desfazer cada movimento de tipo com seu reexport. O grupo de serviços permanece conceitual.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit por tipo público com seu reexport.

## Resultado

O supervisor reexporta `Outcome` e `Termination` de `core/contracts/supervision`. Conserva criação, captura, interpretação de saída nativa, timeout e recolhimento do filho. O doctor reexporta `Check` e `State` de `core/domain/diagnosis` e continua dono da inspeção. O construtor de `Check` está visível somente dentro de `core`. Os campos, derives, variantes, caminhos externos e entradas usadas pelos drivers continuam disponíveis. A composição usa tipos concretos.

Em cada subpasso passaram fmt, os dois Clippys, check de todos os alvos/features, testes nos dois perfis, a compilação explícita e a verificação de ABI do driver release. As integrações exercitaram estado de diagnóstico, classificação da CLI, sinal e timeout. A comparação dos inventários manteve os 133 nomes convencionais e os 139 experimentais. O M00 de cada subpasso inclui os 30 testes da receita ART. O primeiro fmt do construtor apontou uma quebra de linha, corrigida antes dos testes. [Manifesto das execuções](evidencias/106-validacoes.tsv)

### Ocorrências de estabilidade

- Na primeira série convencional, a repetição 10 falhou em `dontneed_zeroes_mixed_runs_and_keeps_their_protection` com `Pending("munmap fora do espaço do convidado")`. O teste abre um intervalo ao liberar uma página e posteriormente pede a liberação de todo o trecho. A consulta do host pode encontrar uma ocupação nesse intervalo no processo compartilhado. Esta é uma hipótese. A verificação e a implementação de memória têm os mesmos bytes da revisão aceita. Um controle separado executou a suíte da biblioteca convencional 100 vezes em `c1ff444`, com 100 aprovações. O erro observado no candidato permanece registrado para investigação na trilha de estabilidade da [AET-094](094-testes-instaveis-intervalo.md).
- A segunda série passou as 100 repetições convencionais. Na repetição JIT 10, o oráculo de proteção experimental observou 0 em lugar de SIGBUS. O teste e a implementação JIT têm os mesmos bytes da origem. A causa permanece aberta na [AET-117](117-diagnostico-teste-map-jit.md).

A série JIT independente seguinte completou 100/100. Os logs das três séries constam do manifesto, incluindo as duas execuções interrompidas. O M00 final passou 133/133 e a receita ART passou 30/30.
