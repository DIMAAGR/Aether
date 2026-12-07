# AET-105 — Materializar interfaces e platforms

**Estado** — Concluída.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 2

2a. `src/cli` → `src/interfaces/cli`, `main.rs` → `interfaces::cli`. 2b. `src/platform` → `src/platforms`, ajustar `lib.rs`, imports internos, consumidores de caminho e taxonomia no passo que os move. Dependem do inventário de 1.

## Critérios de conclusão e validação

A, B, compilar driver e variantes, verificar AET-094 e os dois consumidores físicos conforme a tabela seguinte. Comprovar antes/depois a igualdade de argumentos, ajuda, stdout, stderr, status e caminho `__runner`. No backend, comparar também D e a identidade dos inputs de E/F. Reverter cada rename junto com sua declaração Rust, scripts e links.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Um commit para CLI e outro para backend. Reverter o movimento com a declaração Rust, documentação e consumidores físicos correspondentes.

## Movimento da CLI

A entrada do binário passou a `interfaces::cli::run`. O módulo de interface é privado ao executável. A visibilidade de `run` alcança `main`, e os outros cinco módulos da CLI mantêm seus bytes. A biblioteca fica fora desse movimento. Na origem e no candidato, `--help` e `--version` saíram com 0. Comando desconhecido, `call --timeout` incompleto e `__runner` sem argumentos saíram com 2. Para os cinco vetores, stdout e stderr foram comparados byte a byte entre execuções diretas, incluindo os fluxos vazios. As integrações cobriram os caminhos válidos, retorno 42/7, sinal e timeout. Os inventários com 133 e 139 testes mantiveram todos os nomes.

A reversão de 2a reúne o diretório da CLI, sua fachada, `main.rs` e links correspondentes. O movimento do backend tem sua própria unidade de reversão.

**Ocorrência no perfil experimental.** Na série de 2a, as 100 execuções convencionais passaram. A repetição 87 da primeira série JIT terminou com código 101. Em `published_code_is_not_writable_outside_the_window`, o helper retornou 0 onde se esperava SIGBUS (10). `signal_from_child` retorna 0 para qualquer status que não seja `WIFSIGNALED`, sem registrar o status bruto. Essa observação limita o diagnóstico da causa. O log integral está em `run-20261206-221328.0N8UcNLq`. Na origem e em 2a, o Cargo usou o mesmo executável de testes da biblioteca, SHA-256 `6601892065b82ff3bf91008247e804c3b340b1892396172ddadd93cd9333de2e`, com o mesmo caminho de artefato e sem recompilação da biblioteca no movimento da CLI. A autorização e a conclusão de segurança do MAP_JIT continuam as da AET-093. Os resultados de uma nova série são contados separadamente.

A segunda série JIT de 2a completou 100/100, sem alteração de código ou do oráculo (`run-20261206-221752.KoSTiaEW`). O M00 de 2a terminou com status 0 (`run-20261206-221319.wiYXNZeS`).

## Movimento do backend

A fachada privada da biblioteca seleciona `platforms::macos`. O caminho público de cada reexport de `lib.rs` continua idêntico. A comparação contra `577c10c` conferiu os 79 arquivos de origem, substituindo somente os prefixos de módulo autorizados, a entrada de `main` e a visibilidade interna de `cli::run`. O único arquivo adicional em `src` é `interfaces/mod.rs`. Os seis arquivos Assembly conservaram os bytes. A tabela que o Rust inclui e que o auditor da APEX lê é a mesma. O benchmark calcula a identidade do fonte Rust pela nova localização.

| Insumo ou fronteira | Resultado comparado à origem |
| --- | --- |
| Inventário de código ART em `thread_pointer/art-images.tsv` | SHA-256 `0af22dba4da50e907cba08c4bf3ae306a3b2bef85bea8b0db64a203519e47020`. |
| `memory/publication_benchmark.rs` | SHA-256 `bb984336b154d4400279faa0d12b118eb7c28b7f27d244cb893ba56c28c9ec72`. O harness Python mudou de hash ao atualizar o caminho. Os dois executáveis de teste recompilados também têm novas identidades. |
| Inventário libtest | 133 e 139 casos. O prefixo mudou em 26 nomes no convencional e 32 no JIT. Após normalizar somente `platform::` → `platforms::`, os dois inventários coincidem integralmente com os de origem. |
| ABI release | As cinco definições C, cinco chamadas diretas e os cinco digests de quadros coincidiram nos dois perfis. Logs `run-20261206-222017.ovZHQf05` e `run-20261206-222021.IJsXxwlu`. |
| API, entradas e testes | CLI, todos os alvos/features, ambos os Clippys e todas as integrações compilaram e passaram nas verificações aplicáveis. Os cinco vetores de CLI repetiram exatamente stdout, stderr e status da origem. M00 com APK original, 133/133 convencionais e receita ART 30/30. Variante JIT 139/139. |
| Android e Bionic | 72/72 classificações esperadas e 11/11 controles por perfil. Todos os campos dos casos antes/depois coincidiram ao normalizar as duas durações em ns de `entry_bionic` e o hash bruto com endereços ASLR. O digest `stubs_normalized`, os hashes de RX e inventário e o retorno 40 coincidiram. Logs `run-20261206-222039.HlkFJ8lo` e `run-20261206-222243.9Mgzzd1F`. |
| APEX high heap com patch 0004 | O auditor leu o inventário pelo caminho novo. O export canônico manteve as identidades. Retorno/exceção, roots, barreiras, verificações do heap e coleta do objeto grande de 64 MiB concordaram com os controles Android. Log `run-20261206-222139.JUgkygLf`. |
| Publicação AET-103 | Nas 14.477 observações por revisão, coincidiram a estratégia, tamanho, modo, operação, threads, rodada, checksum e identidades dos insumos de código. Os executáveis convencional e JIT selecionaram o benchmark opt-in. O controle de origem coincidiu parcialmente com outra execução Android. Os tempos dessa coleta de publicação não fundamentam uma inferência de desempenho. Log final `run-20261206-222204.eLotSmCi`. |

O protocolo AET-094 no backend completou duas séries consecutivas, 100/100 no perfil convencional e 100/100 no experimental, com o paralelismo padrão do libtest e status final 0 (`run-20261206-222424.VCd0bly9`). A ocorrência de 2a continua sem causa confirmada e tem acompanhamento próprio na [AET-117](117-diagnostico-teste-map-jit.md).

Os registros brutos ficam em `~/.local/share/aether-context-tools/logs/<execução>/`. Relatórios dos harnesses da origem e candidato foram preservados separadamente em `target/quickcore/{origem,backend}`. As tabelas e referências oficiais de regressão ficam nos arquivos versionados originais.

### Desempenho do caminho de execução

Em seis pares dos dois drivers release, alternando origem/candidato e candidato/origem no mesmo host, a mediana das razões ELF/Mach-O da AET-042 foi **100,02% → 99,95%**. As faixas das medianas das seis execuções se sobrepõem (99,95–100,08% na origem e 99,89–100,04% no candidato). Cada invocação mede 40 rodadas com o mesmo payload e o objetivo da AET-042 é 95%. Na estratégia TLV de produção, **13,8 → 13,8 ns** é o tempo por janela sintética completa com callback (cenário `janela`, 10.000 iterações por amostra). A AET-090 mediu 13,95 ns por essa janela. A cadeia de acessos dependentes registrou **1,907 → 1,904 ns por acesso**, contra 1,92 ns na AET-090. Esses números agregam as rodadas após o aquecimento. A carga adaptada mediana foi **1,290 → 1,300 ms**. O bootstrap retornou 40 nos dois drivers com TLV e com a ponte. São medidas desta máquina e dessas cargas. [Benchmark AET-042](042-bench-arm64.md) · [TLS AET-090](090-otimizacao-tls.md)

Os logs dos harnesses finais são TLS `run-20261206-222130.ZthN5HR1`, Bionic `run-20261206-222136.9a5r9h8f`, AET-042 `run-20261206-222136.l9SZW8uF`. A série intercalada dos dois drivers está em `run-20261206-222348.LKOFts1H`. Os logs preservam os tempos, a ordem e os checksums.

### Repetição isolada da publicação e fechamento

Após as séries AET-094, o mesmo AVD de 16 KiB atendeu em sequência a origem `f04daea` em checkout separado e o backend candidato. Cada revisão produziu 14.477 amostras nas quatro estratégias, com as mesmas chaves de medição, checksums e identidades do código nos sete tamanhos. Os relatórios incluem p50, p95, dispersão e o ambiente antes e depois. Logs `run-20261206-222901.2ekdjfWf` e `run-20261206-222943.vzyiMAFE`.

Na cópia convencional de 16 KiB, em lote e após o aquecimento, a publicação completa (`publish_pipeline_total`) registrou p50/p95 de 6,147/7,124 µs na origem e 6,042/6,874 µs no candidato. A liberação registrou 3,125/3,875 µs e 3,334/6,417 µs, respectivamente. Uma coleta sequencial por revisão permite conferir o trabalho executado. A diferença na cauda de liberação fica registrada, sem atribuição causal ao movimento de diretório.

O M00 de fechamento rodou após desligar o AVD dedicado. Os 133 testes Rust e os 30 testes da receita ART passaram. O APK reproduziu `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154` com a máscara original do chamador e as referências versionadas. Log `run-20261206-223023.NVzX6MEl`.
