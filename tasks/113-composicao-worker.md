# AET-113 — Compor o bootstrap do worker no QuickCore

**Estado** — Concluída.

**Dependências** — [AET-108](108-entrada-processo-offset.md), [AET-109](109-ownership-memoria-observacao.md)

## Entrega do lote 10

Após 5a, 6a e as fachadas exigidas. 10a. `execution/process` devolve um agregado privado com PIE, intérprete, pilha, entry e SP. 10b. `core/app/worker` coordena recursos Linux, sessão TLV, publicação e salto. `lib.rs` recompõe entradas públicas. Usar adaptador estático de 9 quando disponível.

## Critérios de conclusão e validação

A–F, especialmente Bionic, high heap e AET-094. Provar posse e saída para retorno cooperativo, recusa antes e depois de inscrição e término por sinal/timeout. Conservar a ordem de mensagens e fases. Nenhum caminho de recuperação novo após autorização. Reverter a composição antes de retirar o agregado.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter primeiro o coordenador e sua fachada e depois o agregado de reservas.

## Resultado

O agregado preparado controla a posse da pilha, do intérprete e do PIE. Em falha, os campos derrubam as reservas em ordem inversa à aquisição. No caminho de volta cooperativa, a liberação confirmada continua na ordem PIE, intérprete e pilha. A composição em `core/app/worker.rs` mantém o perfil, o acoplamento, a autorização Linux e a política do processo descartável. A biblioteca reexporta as entradas públicas. As provas Bionic e ART, a transferência de controle, o diferencial e os lados convencional e experimental passaram.

Foram registradas 100 rodadas consecutivas por perfil. [Execuções](evidencias/113-validacoes.tsv) · [Desempenho e memória](evidencias/113-desempenho.tsv)

### Ocorrências de estabilidade

- Perfil `jit`, rodada 68, status 101, log `run-20261207-085729.QEqSSll4`.
- Perfil `jit`, rodada 66, status 101, log `run-20261207-085910.iTjs3fnX`.

A série de aceite preserva as falhas desta tentativa. A ocorrência de proteção MAP_JIT com sinal 0 frente a SIGBUS segue na trilha independente da AET-117. A repetição mantém o mesmo oráculo.
