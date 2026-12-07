# AET-114 — Organizar o codec ZIP e o pacote Android

**Estado** — Concluída.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 11

Pode seguir após 1. Extrair `zip/{directory,extraction}`, depois `package/{inventory,inspection}`. Em ambos os casos manter a fachada, os helpers de teste e os mesmos algoritmos.

## Critérios de conclusão e validação

A, B e APK em C. Comparar Stored/Deflate, CRC, limites de expansão, nomes/entradas sobrepostas, erros de manifesto e DEX, ordem do relatório e status do probe/doctor. Reverter um produtor e sua fachada por vez. A redução de leituras e retenção de bytes têm aceite próprio na AET-071.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter diretório e extração ZIP separadamente do inventário Android.

## Resultado

O diretório ZIP possui os limites do parsing e a verificação de nomes e sobreposições. A extração conserva Stored, Deflate e CRC. A inspeção APK conserva a ordem de leitura, os orçamentos, erros e diagnósticos. O inventário possui os tipos e a classificação. A leitura repetida fica na AET-071. Os testes da API, APK e ZIP, a M00 e a bateria consolidada passaram.

Foram registradas 100 rodadas consecutivas por perfil. [Execuções](evidencias/114-validacoes.tsv) · [Desempenho e memória](evidencias/114-desempenho.tsv)
