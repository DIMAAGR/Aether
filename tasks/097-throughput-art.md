# AET-097 — Medir o throughput sustentado do ART interpretado

**Estado** — Adiada. As fases foram separadas no Aether. A atribuição fina dos custos do ART e a equivalência das janelas no Android permanecem abertas.

**Dependências** — [AET-023](023-dex-interpretado.md), [AET-095](095-trace-configuravel.md).

Retomar após M06 conforme a causa atribuída pela [AET-116](116-coordenacao-otimizacoes.md) a partir dos cenários da AET-043. Ela fornece a baseline das tarefas posteriores. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Medir o ART interpretado separando a preparação do runner, a inicialização do runtime, a primeira execução de bytecode, o regime sustentado e o encerramento. Comparar com a mesma variante no emulador e com o ART original.

## Contexto

As fixtures da AET-023 duram de 50 a 200 ms. Nesse intervalo, a inicialização e o encerramento dominam, e a medição não mostra o custo por operação em regime. O harness `art-high-heap-bench.py` já alterna o `aether`, o `android-ss` e o `android-cmc` com os mesmos DEX e opções.

## Escopo

- Uma fixture DEX própria com cargas determinísticas e soma de verificação comum aos três ambientes:
  - alocação e coleta;
  - laço aritmético;
  - campos e arrays;
  - chamadas virtuais e de interface;
  - strings;
  - `synchronized`.
- Marcas de fase com poucas leituras de relógio. Elas não podem distorcer o caso medido na [AET-096](096-clock-gettime.md).
- Aquecimento descartado, iterações em regime e duração fixa ou contagem fixa registradas.
- Extensão do harness existente, sem script paralelo.

## Fora de escopo

JIT, imagem de boot e AOT, que ficam fora do perfil da AET-023 e na [AET-026](026-jit-memoria-executavel.md). Comparação entre runtimes diferentes do ART, que fica na [AET-064](064-bench-comparativo.md).

## Critérios de conclusão

- [x] Publicar por ambiente e por fase a mediana, a dispersão e as amostras brutas, com somas de verificação iguais.
- [ ] Separar o tempo do processo do host, o tempo do convidado e o tempo de cada fase. As métricas sem equivalência direta, como já feito na AET-023, ficam à parte.
- [x] Registrar o throughput em regime e as coletas por ambiente e indicar qual fase concentra a diferença.
- [x] Verificar a baseline do M00.


## Primeira baseline sustentada

O mesmo DEX de SHA-256 `6a3c40cbc44a052b7983f46186f55da2e36486ec734c63e64020863ad75e28ef` rodou em dez processos por perfil, com dois aquecimentos descartados e sete amostras de 100 mil operações por fase. Os três ambientes passaram com os mesmos checksums. O Aether usou a APEX 0004, SemiSpace e trace de syscalls desligado. O Android SS recebeu os mesmos binários da APEX. O Android CMC recebeu o ART original do emulador de referência. [Fixture](../tests/fixtures/dex-probe/art_high_heap/ArtThroughputProbe.java) · [Evidências](evidencias/095-097-medicoes.tsv)

| Fase | Aether, Mops/s mediana (mín–máx) | Android SS | Android CMC |
| --- | ---: | ---: | ---: |
| Aritmética | 15,32 (7,11–15,49) | 17,34 (16,32–17,66) | 17,01 (13,12–17,46) |
| Campos e arrays | 22,61 (21,50–23,00) | 24,96 (23,35–25,44) | 25,31 (23,05–25,68) |
| Chamadas virtuais e de interface | 5,56 (5,29–5,75) | 6,32 (5,93–6,50) | 6,49 (5,04–6,60) |
| Strings | 0,502 (0,457–0,509) | 0,539 (0,519–0,556) | 0,561 (0,448–0,592) |
| Alocação | 11,15 (9,78–11,44) | 13,70 (13,11–14,22) | 13,51 (5,99–15,57) |
| `synchronized` | 22,83 (21,57–23,16) | 28,78 (25,55–29,33) | 26,30 (20,59–27,27) |

As medianas do processo foram 2.480, 2.096 e 2.059 ms. Dentro de `main`, foram 2.294, 2.038 e 1.997 ms, com 12, 12 e 11 coletas por processo no total. O marcador de entrada do código de inicialização da classe antecede `main` em 0,046, 0,021 e 0,016 ms na mediana. O Aether mediu 2.410 ms dentro do bootstrap convidado, com 114 ms fora do intervalo Java marcado. Essa diferença agrega a preparação convidada antes do marcador e o encerramento posterior. A janela do processo também inclui preparação do runner.

O `main` representa a maior parte da diferença observada em tempo absoluto. A fase de strings tem a maior duração em regime e `synchronized` apresenta a maior diferença relativa frente ao Android SS. As medições mostram cargas a investigar, sem atribuição do custo a um lock, à ponte ou ao codec. A fase de inicialização do ART e a de encerramento continuam agregadas. As AET-098 a AET-102 seguem condicionais.


## Fases separadas no Aether

O build de diagnóstico registra o início do bootstrap e a entrada de `exit_group` na escala de tempo dos marcadores da fixture. O supervisor registra o lançamento e o retorno do processo. Com o DEX original, a decomposição distingue preparação do host, inicialização convidada, preparação da classe, a janela de `main`, encerramento convidado e recolhimento. Nas dez rodadas, as medianas foram 57,93 ms de preparação do host, 106,82 ms de inicialização convidada, 3.116,45 ms em `main`, 3,67 ms de encerramento convidado e 2,64 ms até o recolhimento. A dispersão foi alta nos builds diagnóstico e convencional. A comparação Android anterior contém apenas as janelas do processo e do Java. [Dados e limites](../docs/engineering/fronteira-mediacao-art.md)

## Controles das cargas interpretadas

A série no M3 de oito processos por build manteve os checksums e 12 coletas por processo. O build de diagnóstico separou a preparação do host (47,72 ms), a inicialização convidada (103,36 ms), `main` (2.139,48 ms), o encerramento convidado (2,81 ms) e o recolhimento (2,40 ms), pelas medianas por janela. O experimento em DEX separado isolou a diferença agregada entre formatar e reutilizar strings, alocar e reutilizar arrays e executar o monitor sem disputa. A fase histórica `synchronized` permaneceu sem futex em todas as oito janelas. Os custos internos de TLS, codec e GC por fase, bem como a decomposição equivalente com o Android SS, seguem abertos. [Controles, condições e amostras](../docs/engineering/backend-memoria-convidada.md)

## Extensão pós-M06 aberta · custo ART de cada papel

O [replay do Counter](../docs/research/auditoria-workers.md) confirma ART no managed, cliente shell e APK. A CPU parcial de 8.038,79 ms do managed inclui serviços, portanto ainda não isola o runtime. Depende da AET-095 e do cenário instalado AET-043.

- [ ] Segregar o mapa do intérprete em `src/subsystems/execution/process/mod.rs:61–135` das etapas de Bionic e ART de `tests/differential/m03.rs:1961–1964,2152–2159,2972`. Correlacionar por PID com Runtime::Init, DEX, classes, JNI, heap, GC e interpretação conforme a matriz da auditoria. Não introduzir JIT nem substituir o ART.
- [ ] Comparar atribuição por pilhas com marcas esparsas no mesmo perfil. Investigar retirar o cliente Java transitório somente após medir entrega e autorização. Caso um método domine, isolar seu custo com entradas do Counter e controle upstream antes de uma alteração. Medir distribuição e overhead pareados.
- [ ] Exercitar PID alheio e JNI recusado em worker_inventory_test, cliente negado, morte antes da entrega e relançamento. Exigir saída das fixtures references, barriers e memory, diferencial de lifecycle e apresentação Counter e ausência de perda de isolamento. Aceitar atribuição com janelas comparáveis e custo exclusivo sem somar concorrência. Retirar marcas invasivas e conservar cliente original se divergirem identidade, callback ou erro. Ganho de substituição permanece desconhecido.
