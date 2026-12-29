# Pacotes · Projeção e visibilidade sob demanda

Plano por método em [revisao_package_visibility.md](revisao_package_visibility.md), base 1ad2897c. Controles independentes e sintéticos, sem APK real ou sessão Android. Preservar a decisão sobre cada pacote, cada credencial, cada ordem de erro e cada byte visível.

| ID | Seletor | Controle |
|---|---|---|
| PV1 | test_providers | Conferir aliases, classe repetida, processo diferente e ordem estável sem clones de autoridades na comparação |
| PV2 | test_visibility | Pular provedores só se a visibilidade já foi provada. Manter dúvida, biblioteca e recusa |
| PV3 | test_trees | Verificar todas as árvores antes das definições sem materializar registros descartados |
| PV4 | test_utf8 | Rejeitar UTF-8 inválido sem cópia, manter comprimentos, NUL interno e caracteres não BMP |
| PV5 | test_dispatch | Não iniciar resposta descartada antes das rotas info e named. Conferir token, presença de objetos e exceções |
| PV6 | test_signing | Projeção condicional por flags em consulta singular, duas flags juntas, factory, ausência, erros e precedência |
| PV7 | test_parts | Evitar cópia inicial de ApplicationInfo e preservar posse das cópias de componentes e recusa da ausência |

## Execução focal

macOS 27.0 Apple Silicon, Python 3.11.6 e rustc 1.100.1, edição 2024. Cada seletor extrai o trecho do produto em diretório temporário privado e o executa com colaboradores sintéticos. Reprodução sequencial substituindo o último nome pelo seletor da linha.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.package_visibility.PackageVisibility.test_providers'
```

IDs sob `~/.local/share/aether-context-tools/logs/run-20261229-`. Em cada linha, Red saiu com 1 pela divergência medida, Green e Refactor com 0, um teste por processo.

| ID | Red | Green | Refactor | Resultado na fixture |
|---|---|---|---|---|
| PV1 | 013920.cDj0zCe3 | 014033.mk2BBPQV | 014107.kvOrnZPr | 12 → 0 alocações em seis pares de quatro provedores já projetados |
| PV2 | 013922.xM46ORXI | 014033.woIsWcML | 014111.XraWGDuN | 6 → 0 consultas dispensáveis a provedores em 24 combinações |
| PV3 | 013922.40XD26WG | 014034.N4NrTlVD | 014111.KYWZhOPn | 5 → 0 alocações de árvores descartadas em definitions |
| PV4 | 013923.d1yAB4Kt | 014034.Q450IXKa | 014112.DHm1nBm2 | 2 → 0 alocações em UTF-8 inválido |
| PV5 | 014004.aVaU3zM5 | 014035.wqpdiLYq | 014112.Ekfqg217 | 14 → 0 alocações no prefixo das seis rotas info e oito named com respostas sintéticas vazias |
| PV6 | 014008.cTo6Xmiz | 014044.MU1eRXuZ | 014113.BBEymjIq | 22 → 0 chamadas excedentes ao dublê de effective_signing em 80 combinações |
| PV7 | 014008.ij8gROvP | 014035.YtTXuPPP | 014113.DAKaNwkR | 1 → 0 alocações do conteúdo da aplicação na consulta simples |

PV1 inclui aliases entre processos, classe repetida e ordem. PV2 combina intenção e autoridade incertas com concessão ou ausência de biblioteca. PV3 conserva as duas árvores materializadas em ordem, recurso desconhecido e a precedência de literal inválido, nome de árvore ausente e permissão ausente. PV4 inclui emoji, NUL, tamanho em dois bytes e truncamento. PV5 mantém rejeição de objetos e credencial antes da resposta. PV6 cruza habilitação, cinco máscaras, factory, sistema e presença, incluindo dois campos compartilhados, ausência e diagnóstico. PV7 verifica aplicação obrigatória, inventário incompleto e independência dos componentes após mutação da origem.

Dois erros de montagem ficam separados dos resultados comportamentais. Em 013923.hJAt2rcu (PV5, E0433), o extrato colou constantes com visibilidade relativa na raiz. Em 014035.eKciq90Q (PV6, E0603), o dublê não reexportava PackageInfo. Correções apenas no piloto, sem mudar as asserções. Na refatoração, a decisão de concessão em PV2 passou para uma operação local de curto-circuito. Os demais ajustes explicitaram empréstimos e razões de posse.

Comparação por bytes desde o primeiro `#[cfg(test)]` de cada fonte que o contém confirmou preservação em relação a 1ad2897c. Inventory permaneceu integralmente igual. RTK nos resumos Git, buscas por fonte no índice da árvore e processamento local com Context Mode para comparar revisões e conferir os métodos. Nenhuma estimativa de latência, prova diferencial, assinatura real, Cargo ou execução do legado. Reversão por método deve manter em conjunto a máscara compartilhada de PV6 e seus dois usos.
