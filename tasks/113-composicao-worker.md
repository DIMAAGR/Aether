# AET-113 — Compor o bootstrap do worker no QuickCore

**Estado** — Autorizada na sequência AET-109 a AET-114, após aceite de AET-108 em `de3b2a4`.

**Dependências** — [AET-108](108-entrada-processo-offset.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 10

Após 5a, 6a e as fachadas exigidas. 10a. `execution/process` devolve um agregado privado com PIE, intérprete, pilha, entry e SP. 10b. `core/app/worker` coordena recursos Linux, sessão TLV, publicação e salto. `lib.rs` recompõe entradas públicas. Usar adaptador estático de 9 quando disponível.

## Critérios de conclusão e validação

A–F, especialmente Bionic, high heap e AET-094. Provar posse e saída para retorno cooperativo, recusa antes e depois de inscrição e término por sinal/timeout. Conservar a ordem de mensagens e fases. Nenhum caminho de recuperação novo após autorização. Reverter a composição antes de retirar o agregado.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter primeiro o coordenador e sua fachada e depois o agregado de reservas.
