# AET-241 · launcher e perfis

Plano anterior a qualquer mudança em produto. [Revisão](revisao_launcher_host.md). Base 82643d44. Separar descoberta de launcher e composição de perfil. Executar exclusivamente por seletor em rustc isolado, com `selecao.pilot` em diretório privado. Todas as entradas de diretório e todos os arquivos do piloto são valores Rust em memória. Não invocar assinatura, sips, sandbox_init, extensão, rede, publicação, acesso a HOME ou remoção real.

- R241-LH1 `tests.reconstrucao.launcher_host.LauncherHost.test_inventory_cost`. Usar a descoberta e remoção do adaptador com dublês de arquivos e contadores de derivação do identificador, pico e duração das referências. Preservar seleção mínima por bytes incluindo grafia não UTF-8, ordem variável, diretório ausente, entrada desaparecida, staging, nome não diretório, cada metade ausente dos marcadores, limite de leitura e falha de enumeração. A leitura deve reter no máximo um diretório de candidato por vez. A remoção deve preservar todos os pinos antes de tentar remover e recusar a troca de identidade. Reutilização determinística só dentro da chamada.
- R241-LH2 `tests.reconstrucao.launcher_host.LauncherHost.test_profile_cost`. Testar o texto puro sem FFI, com contador de alocações e de validações do caminho. Exigir um único literal de entrada validado por regra, reutilização de memória auxiliar e os mesmos bytes de saída de uma sequência autoral de concessões e negações, com ancestrais já vistos e raiz. Recusar caminhos relativos, componentes especiais, escapes, limites, inválidos UTF-8 e sintaxes não normalizadas sem alterar o texto existente.

Manter a validação do caminho completo, a ordem e precedência de todas as regras, dois marcadores e leitura limitada do plist, e não converter o menor nome em prova de identidade. Reversão separada por arquivo. O piloto mede custo interno, sem afirmar validade de assinatura, eficácia do sistema de isolamento, latência de instalação ou segurança contra modificações simultâneas por terceiros.

## Execução em 29/12/2026

Base conferida novamente em 7beafa17, sem diferença nos dois arquivos de origem entre as revisões. macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024. Um SELETOR completo da matriz por invocação.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R241-LH1 | run-20261229-001306.dYAD79bb | run-20261229-001355.SmVbGlrF | run-20261229-001425.kM21ub40 |
| R241-LH2 | run-20261229-001309.FDaI6gcg | run-20261229-001357.YD2Ag95u | run-20261229-001426.7ix7uoBD |

LH1. Duas ordens da lista fictícia resultaram em seis derivações por busca e picos de quatro e três referências de candidatos em Red. Green e Refactor resultaram em uma derivação e um candidato vivo por vez. A remoção reduziu seis derivações a uma, mantendo os três pinos vivos antes da primeira alteração e propagando a recusa de identidade simulada. O contador mede chamadas ao derivador substituído, não tempo do SHA. A função bundles filtra após entries, calcula os dois marcadores uma vez quando encontra candidato aberto e entrega os pares por iterador. find extrai o mínimo em bytes. remove ainda coleta os pares antes de remover. Uma entrada desaparecida antes de open_directory continua ignorada. Uma troca posterior pode tornar a resposta de find obsoleta, como antes, pois o resultado é um caminho e não uma concessão. O consumidor de remoção continua usando remove_tree com o descritor fixado.

O procedimento publish mantém pacote e identificador exatos, derivando o último do digest já calculado. notices_blocked calcula o digest do pacote explicitamente antes de usar o mesmo formatador. O piloto exercita a associação de nomes e a derivação na varredura, sem executar publish ou a leitura de preferências reais. Refactor simplificou a expressão de derivação e documentou os pinos.

LH2. Para uma regra com quatro ancestrais além da raiz, o contador de literal passou de cinco para um e as alocações iniciais passaram de quinze para três, excluindo realloc e com o texto de destino pré-reservado fora do trecho. O perfil conserva a regra principal antes dos metadados, uma única linha por ancestral e os mesmos bytes após negações. O caminho completo permanece integralmente validado. Os ancestrais são prefixos em limites de componentes desse caminho Unix, sem interpolação de bytes novos. A busca por linha existente ainda custa uma varredura do texto acumulado por ancestral. Refactor documentou a condição de reuso.

Os blocos desde cfg(test) de app_launcher e confinement são idênticos aos da base. SHA-256 respectivos 074291cffe208870d42c124e143e7cf00b6fae4f65cd99fca94aad7a32370b6c e 871c8a7f0be341c30942f2e6891f5b8beff7ed0770132fc3baf004f0a03630f0. Consultas ao índice e processamento da comparação e dos logs por Context Mode, resumos via daily. Sem alterações em instalações locais ou perfis do host. Sincronização pela coordenação.
