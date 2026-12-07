# AET-109 — Organizar posse, autorização e observação da memória

**Estado** — Concluída.

**Dependências** — [AET-104](104-contratos-origem-worker.md)

## Entrega do lote 6

6a. `linux/memory` agrupa backing, imagem e pins em commits distintos, com `AddressSpace` único. 6b. Destacar syscalls mantendo validação e o lock existentes. 6c. Mover o produtor da descrição de faixas para `memory/observation`, com `procfs` consumidor. Após 1 e, para 6c, a definição de backing de 6a.

## Critérios de conclusão e validação

A, B, C, E e F no caminho RX. Comparar errno, falha fechada, divisão de mapas, pins de pilha/TLS, selamento, offsets, pico de RSS e bytes de `maps`, `stat`, `status` e `smaps_rollup`. Medir custo e alocações da observação para evitar um novo vetor por página. Reverter o último grupo, mantendo um único dono para dados e guarda.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter cada grupo do mapa ou a observação junto de seu consumidor ProcFS.

## Resultado verificado

Controle imediato `de3b2a4`. A fachada retém `AddressSpace`, suas coleções e a decisão sobre acesso a intervalos. O mutex continua em `linux::SPACE`. Os métodos inerentes que dividem os mapeamentos conservam as referências de arquivo e as reservas dos stubs. O publicador de imagens retém o estado de RELRO e a ordem de inscrição das faixas. ProcFS recebe a projeção de faixas produzida por memória e formata os mesmos quatro arquivos.

| Subpasso | Commit local | M00 |
| --- | --- | --- |
| backing | `22c1012` | `run-20261206-234056.twPkFh0v` |
| image | `55f4883` | `run-20261206-234157.lJ8ybEgm` |
| pins | `d128d67` | `run-20261206-234351.Hjb6DQAN` |
| syscalls | `7f0a375` | `run-20261206-234531.tdCkByOm` |
| observation | `9aad9cc` | `run-20261207-000801.nQBnF1uR` |

Os inventários nos dois perfis coincidiram nome a nome com os 134 e 140 casos de origem. A receita ART passou 30 testes. As 20 definições ARM64 e as instruções dos cinco frames passaram nos drivers release de cada subpasso. A validação incluiu as assinaturas públicas usadas pelos consumidores, os hashes das fixtures e as proteções da matriz RX. [Execuções, incluindo tentativas interrompidas](evidencias/109-validacoes.tsv)

### Observação de memória

O ensaio de diagnóstico compilou, em cópias locais dos fontes da origem e do candidato, o mesmo teste release com contador de chamadas ao alocador. Cada processo publicou uma pilha contígua, escrita antes da leitura. Foram oito pares alternados por tamanho. Para cada arquivo, o ensaio comparou integralmente as saídas após substituir PID, SP e extremos conhecidos da reserva. A duração por renderização divide o tempo de um lote de 64 leituras por 64. O contador inclui realocações. O ensaio diferencial separado executou as fixtures ProcFS e ProcFS de memória no Android e no macOS. [Amostras e logs por processo](evidencias/109-observacao.tsv)

| Arquivo | Páginas | Alocações por leitura em ambas | Controle p50 / p95 (ns) | Candidato p50 / p95 (ns) |
| --- | ---: | ---: | ---: | ---: |
| maps | 1 | 10 | 1 285 / 1 602 | 1 296 / 2 282 |
| stat | 1 | 6 | 995 / 1 176 | 990 / 1 768 |
| status | 1 | 8 | 1 804 / 2 057 | 1 830 / 3 230 |
| smaps_rollup | 1 | 8 | 1 710 / 1 982 | 1 697 / 2 979 |
| maps | 64 | 10 | 1 231 / 1 406 | 1 151 / 1 978 |
| stat | 64 | 6 | 923 / 1 065 | 901 / 1 612 |
| status | 64 | 8 | 19 146 / 22 372 | 19 310 / 32 270 |
| smaps_rollup | 64 | 8 | 19 042 / 22 119 | 19 097 / 28 923 |
| maps | 1024 | 10 | 2 340 / 2 660 | 2 340 / 3 161 |
| stat | 1024 | 6 | 890 / 999 | 897 / 1 206 |
| status | 1024 | 8 | 290 863 / 303 163 | 286 403 / 339 454 |
| smaps_rollup | 1024 | 8 | 288 611 / 305 642 | 284 387 / 684 877 |

### ART e estabilidade

Android API 35/16 KiB preservou as 72 classificações e 11 controles nos dois perfis. Bionic retornou 40. APEX 0004 reproduziu retorno, exceção, referências, barreiras, verificação do heap e recuperação do objeto de 64 MiB. A comparação gerenciada incluiu 90 execuções, com SemiSpace nos dois ambientes e controle CMC no Android. As oito rodadas pareadas abaixo comparam os drivers macOS no mesmo host.

| Caso | Tempo convidado p50 / p95 (ms), controle → candidato | GC por execução | VmRSS depois de GC p50 / p95 (KiB), controle → candidato |
| --- | --- | ---: | --- |
| references | 316 / 385 → 314 / 392 | 1 | — |
| barriers | 326 / 341 → 326 / 339 | 5 | — |
| memory | 813 / 848 → 818 / 855 | 3 | 71 360 / 71 376 → 71 344 / 71 392 |

A série completou 100/100 rodadas convencionais e 100/100 com jit-publication, com o paralelismo padrão do libtest e logs individuais. O rustdoc preservou 62 páginas públicas e 491 declarações em cada variante. A série passou pelo caso de munmap e pelo teste MAP_JIT sem ocorrência nesses 200 processos Cargo. O coletor cria logs privados e o subprocesso restaura a máscara original do chamador. As tabelas referenciam os diretórios em `~/.local/share/aether-context-tools/logs/`.

### Ocorrência de munmap

Na rodada 10 da série convencional da AET-106, o teste `dontneed_zeroes_mixed_runs_and_keeps_their_protection` recebeu `Pending("munmap fora do espaço do convidado")`, em `run-20261206-223614.QHxrM2HB`. O teste abre uma lacuna ao liberar a segunda das quatro páginas e depois pede a liberação das quatro. A implementação consulta o host ao encontrar lacunas e recusa a operação quando encontra ocupação externa. O teste compartilha o espaço virtual com outras threads do libtest. Uma reocupação nesse intervalo é compatível com o resultado registrado. O log histórico não identifica o ocupante nem captura a transição. As verificações de posse, as asserções do teste e a política de falha fechada foram preservadas. [Ocorrência de origem](106-contratos-supervisao-diagnostico.md) · [Ocorrência MAP_JIT independente](117-diagnostico-teste-map-jit.md)

### Publicação e referências de desempenho

Na matriz assinada, os 162 resultados satisfizeram os oráculos. O macOS omitiu 30 relatórios de término por sinal. O coletor preservou os status dos filhos. A AET-103 produziu 14.477 amostras com as mesmas combinações e checksums do controle histórico. Para liberação em lote de 16 KiB pela cópia RW→RX, o p95 das 30 amostras quentes foi 3,458 µs. As leituras históricas 3,875 e 6,417 µs continuam registradas na AET-105. O ensaio de publicação usa como controle histórico uma revisão diferente do controle imediato dos pares ART e ProcFS. [Variação anterior](105-pilares-fisicos.md) · [Resumo do desempenho](evidencias/109-desempenho.tsv)

O harness AET-042 observou p50/p95 de 99,89% / 100,62% na vazão ELF sobre Mach-O. Na AET-090 local, a janela completa TLV com callback marcou 16,9 ns, o acesso dependente marcou 2,251 ns e o preparo/carga marcou 1,493 ms. A medição histórica de 13,8 ns corresponde à janela completa. A decisão sobre equivalência temporal considera o cenário e a dispersão.

Na série de confirmação de 32 pares com 1.024 páginas, smaps_rollup registrou p50 / p95 de 252 118 / 261 279 ns no controle e 251 846 / 257 723 ns no candidato. [Série de confirmação](evidencias/109-observacao-32.tsv)

Na série de confirmação de 32 pares com 1.024 páginas, status registrou p50 / p95 de 251 344 / 259 053 ns no controle e 251 554 / 259 874 ns no candidato. [Série de confirmação](evidencias/109-observacao-32.tsv)

### Reproduzir o ensaio de observação

Em cópias do controle e do candidato, incluir o [teste de medição](evidencias/109-observacao.rs) como `src/subsystems/linux/observation_probe.rs` e declarar `#[cfg(test)] mod observation_probe;` na fachada Linux. Compilar cada biblioteca com `cargo test --locked --release --lib --no-run`. Alternar os executáveis usando `subsystems::linux::observation_probe::snapshot --exact --nocapture --test-threads=1`. Cada linha SNAP registra tamanho em páginas, arquivo, base, PID, alocações, tempo total em ns, repetições e bytes hexadecimais. A comparação substitui somente base e fim da reserva, PID e SP nos campos que os representam. A contagem pertence ao executável instrumentado.
