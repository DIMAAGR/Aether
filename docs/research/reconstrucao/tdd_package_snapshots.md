# AET-247 · Provas de caracterização em duas árvores

[Revisão e hashes](revisao_package_snapshots.md). Não há edição de produto nesta etapa. Antes de mudar qualquer uma das oito fontes, preservar a origem e exigir um Red novo do comportamento aprovado. Estes controles são diagnósticos, sem autorizar alteração de flags, identidade, autorização ou dos testes anteriores.

O comando de referência para a árvore presente é `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.package_snapshots.PackageSnapshots.test_flags`, trocando o seletor por vez. No controle H, sobrepor apenas a função de leitura do piloto com `/usr/bin/git show f2c73323:src/subsystems/android/package/<nome>.rs` para cada dependência. O piloto lê componentes por função, usa tipos de teste quando necessário e compila em diretório temporário privado sem fazer checkout ou editar os arquivos. Os requisitos comuns permanecem válidos no commit limpo. Os deltas locais específicos têm controle suplementar privado.

| ID | Método | Controles |
| --- | --- | --- |
| R247-SNP1 | test_flags | Flags permitidas comuns, desconhecidas baixas e altas e observação dos três bits novos isoladamente. |
| R247-SNP2 | test_service | Inventário completo e incompleto, duplicidade, habilitação, exposição, STOP_WITH_TASK, visibilidade instantânea e valor inválido em componente desativado. |
| R247-SNP3 | test_resources | Tabela simples e complexa, metadados, tema, truncamentos e tamanho inconsistente. Diagnóstico local de bag com valor de string. |
| R247-SNP4 | test_activity | check_activity e check_alias com e sem declaração e duplicação. Projeção local de literal, referência e duplicatas. |
| R247-SNP5 | test_identity | Pacote exato, signer público já fixado, identidade incompatível e isolamento da opção de compatibilidade. Nenhum certificado externo. |

## Evidência de 29/12/2026

macOS 27.0, rustc 1.100.1 edição 2024, Python 3.11.6. Um processo por vez com nice 15. Cada ID tem prefixo local `run-20261229-`. A primeira montagem L de SNP4 em `015826.eb0yXsO0` falhou antes da execução por E0428, constante UI_OPTIONS comum aos dois módulos no mesmo namespace do piloto. Mantida uma única declaração na montagem. Nenhum teste legado foi modificado.

| Caso | H em f2c73323 | L conforme hashes da revisão | Resultado observado |
| --- | --- | --- | --- |
| SNP1 | 015841.85weXFjP | 015822.g9HeiQXK | H recusa os três seletores adicionais, L admite os três. As combinações são coerentes e os bits desconhecidos de controle falham. |
| SNP2 | 015842.KF0wP8jU | 015825.NUS4YyVD | H devolve flag 0 no serviço instantâneo, recusa a combinação e rejeita o valor inválido mesmo desabilitado. L devolve 0x100000, aceita 0x40100000 e omite o serviço desabilitado sem erro. |
| SNP3 | 015843.g4upTZlv | 015825.0zVdkyES | Ambos resolvem texto simples e estilo translúcido e recusam truncamentos, contagem impossível e formas trocadas. |
| SNP4 | 015843.p9B1iWAn | 015834.fQXBFk3y | Atividade com atributo rejeitada em H e admitida em L. Alias explícito e duplicações rejeitados em ambos. |
| SNP5 | 015844.hmbFvj1w | 015826.rpe3NHfL | Identidade original aceita só no pacote esperado. O filtro de representação continua independente da regra de admissão. |

Cada uma das dez execuções da tabela terminou em 0 com um caso. H usou o mesmo módulo Python, substituindo source antes da execução de cada método via unittest.TextTestRunner. L usou os seletores diretos. As observações variáveis são registradas separadamente dos requisitos comuns, sem congelar a decisão de adotar as mudanças locais.

Três controles privados adicionais em L terminaram em 0. Em SNP3 `015900.HU8wQyUn`, uma consulta escalar e outra por mapa de texto resolveram a entrada, a contagem impossível falhou e um tamanho interno zero também resolveu texto. É evidência da lacuna na checagem de um item. Em SNP4 `015902.pHG2qPnX`, a projeção normalizou caixa, ordenou e eliminou duplicatas sintéticas, recusando literal vazio e referência desconhecida. Em SNP5 `015902.6XLQPMwv`, a identidade adicional foi aceita no nome exato da loja e recusada em outro nome e na regra de representação. Esses complementos usam somente a árvore L e entradas sintéticas, sem registrar corpos locais ou material de identidade. Não são pré-requisitos para o piloto publicado.

A prova cobre funções extraídas e controles locais. Não cobre o carregamento de APK completo, a instalação, a origem do certificado, o comportamento de um Android executado ou o custo de ponta a ponta. O [plano diferencial](revisao_package_snapshots.md#decisões-de-prova) segue pendente.
