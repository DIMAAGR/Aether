# Fronteira de mediação e fases do ART

Medições de 7 dez. 2026 em Apple M3, macOS 27.0 (26A428), Rust 1.100.1 e ART da APEX 0004 (SHA-256 da `libart.so` `77b129f6…`). A referência física existente permanece disponível como evidência anterior. O emulador de 16 KiB foi usado para o diferencial da correção dos relógios e encerrado antes das medições de desempenho no Mac. [AET-096](../../tasks/096-clock-gettime.md) · [AET-097](../../tasks/097-throughput-art.md) · [Referência física](referencia-fisica-s21.md)

## Contrato do relógio

O Aether interpreta o argumento como `clockid_t` de 32 bits com sinal. No recorte do Android 15, os IDs 10, `INT32_MAX` e −1 com ponteiro de saída inválido retornaram `EINVAL` no Aether e no Android. A fixture repetiu os seis relógios admitidos e os controles de destino. A syscall 1023 produziu `ENOSYS` no Android e diagnóstico com status 3 no Aether, com e sem trace. IDs válidos ainda fora do perfil ficam no caminho de pendência. [Tabela de relógios do Android Common Kernel](https://android.googlesource.com/kernel/common/+/034b4b4f1ba6b6ae48cf39927514af394614d350/kernel/time/posix-timers.c) · [Detalhes do contrato](../../tasks/096-clock-gettime.md#contrato-do-identificador-inválido)

## Limites da medição

O harness executou o mesmo DEX em dois builds release intercalados, dez rodadas dos quatro casos, totalizando 80 processos. A feature opcional `runner-diagnostics` conta os serviços Linux por número de syscall e cronometra uma chamada a cada 64 por serviço. A janela começa dentro do handler Rust depois da entrada pela ponte, e termina após o despacho. As duas leituras de tempo, preempção, espera em locks e operações bloqueantes contam nessa janela. Os totais projetados por serviço multiplicam a média amostrada pelo número de chamadas em cada execução. Essa projeção separa candidatos para novas medidas, e a soma entre threads não representa a duração do processo. O trace de syscalls permaneceu desligado. Referências e barreiras passaram com a saída conhecida. O throughput manteve os seis checksums anteriores. [Harness](../../tests/differential/host/art-runner-diagnostics.py)

## Onde o trabalho aparece

| Medição em `references` | Chamadas medianas | Tempo de despacho estimado, mediana |
| --- | ---: | ---: |
| `clock_gettime` | 17.162 | 26,04 ms |
| `prctl` | 293 | 4,45 ms |
| `mmap` | 738 | 3,52 ms |
| `munmap` | 440 | 1,24 ms |
| `mprotect` | 877 | 1,22 ms |
| `fstatat` | 108 | 0,94 ms |
| `mremap` | 69 | 0,64 ms |

As medianas das projeções somam cerca de 40,79 ms em `references` ao retirar `rt_sigtimedwait`, ainda incluindo serviços que podem bloquear, como `futex`. A chamada a `rt_sigtimedwait` registrou 13,40 ms nesse caso, 537,21 ms no caso de memória e 3.119,96 ms no throughput. A espera se sobrepõe à execução de outras threads e fica fora da atribuição de custo ativo. A amostragem distingue serviços Linux, com o custo interno de cada lock, alocação, consulta Mach e validação ainda agregado. A execução de referência sem instrumentação projetava cerca de 18 ms para os relógios monotônicos. A nova amostragem inclui seu próprio cronômetro, concorrência e variação observada, por isso os 26,04 ms não substituem a projeção anterior.

A composição estática do QGK prepara a imagem, o intérprete e o contexto antes de entrar no convidado. A janela de preparação do host também inclui a criação do processo de teste, a verificação do snapshot e o trabalho de carregamento. A janela inteira não pode ser atribuída à composição. As pontes ARM64 chamam Linux diretamente. Busca de espaços mapeados, validação de permissões e cópia Mach pertencem aos serviços Linux e ao backend. Bytecode, alocação gerenciada, monitores Java e GC pertencem ao ART. [Separação da ponte](../../tasks/112-integracao-estatica-arm64.md)

## Fases no Aether

| Janela no throughput, build diagnóstico | Mediana em ms (mín–máx) |
| --- | ---: |
| Lançamento observado até a entrada no bootstrap | 57,93 (47,05–279,25) |
| Entrada no bootstrap até o primeiro marcador da classe | 106,82 (98,34–225,24) |
| Janela de `main` | 3.116,45 (2.145,01–5.224,48) |
| Último marcador Java até a entrada de `exit_group` | 3,67 (2,69–8,87) |
| Entrada de `exit_group` até recolhimento | 2,64 (2,06–4,09) |

A preparação da classe também está nas amostras. A janela de recolhimento inclui a escrita do relatório diagnóstico e a saída do processo. Para avaliar perturbação, a diferença pareada mediana de tempo convidado (diagnóstico menos convencional) foi de 2,15 ms em referências e 106,98 ms no throughput. A dispersão do throughput convencional foi de 2.272,64 a 5.174,75 ms. Os números separam fases no Aether e caracterizam a sessão, sem reivindicar um custo fixo da instrumentação. As séries anteriores de Android não têm as mesmas fronteiras de inicialização e encerramento.

## Strings, alocação e monitores

Nas seis repetições diagnósticas adicionais, o build capturou os contadores na escrita das linhas que a fixture existente já emite. A diferença entre a primeira e a última linha de cada fase cobre seis iterações medidas, a emissão dos resultados e atividade simultânea de outras threads. Os dados são do processo inteiro. O DEX permaneceu idêntico.

| Fase | Relógio | Futex | mmap / munmap | mprotect | madvise |
| --- | ---: | ---: | ---: | ---: | ---: |
| Aritmética, campos ou chamadas, cada uma | 12 | 0 | 0 / 0 | 0 | 0 |
| Strings | 82 | 2 | 0 / 0 | 2 | 6 |
| Alocação | 502 | 14 | 0 / 0 | 14 | 42 |
| `synchronized` | 12 | 0 | 0 / 0 | 0 | 0 |

As duas leituras de relógio por iteração explicam a base de 12. As consultas adicionais e operações de memória coincidem com alocação e GC na execução de strings e alocação. Em `synchronized` a fixture usa um único monitor sem concorrência e não houve futex nessas janelas. A diferença relativa de throughput frente ao Android com a mesma APEX (22,83 contra 28,78 Mops/s na série anterior) não aponta para custo de futex Linux. Em strings, `Integer.toString`, a consulta do caractere e as alocações dominam a janela. Na série anterior foram 0,502 contra 0,539 Mops/s, cerca de 14 ms de diferença por 100 mil operações, o maior impacto absoluto entre as fases. O diagnóstico ainda não separa interpretação, alocação e GC dentro do ART, nem testa monitores disputados. [Baseline por fase](../../tasks/097-throughput-art.md#primeira-baseline-sustentada)

## Controles nativos e alternativas da AET-096

Os controles release usam uma página do espaço convidado para medir o mesmo relógio monotônico. Cada mediana tem dez amostras de 200.000 iterações, com ordem rotativa. As linhas são controles separados sobre o mesmo host. Somá-las como etapas exatas ignora o contexto da chamada, a dispersão e a possibilidade de sobreposição.

| Controle do relógio | ns por chamada, mediana (mín–máx) |
| --- | ---: |
| Laço sem consulta | 0,80 (0,79–0,83) |
| Consulta Darwin com resultado em memória do host | 17,95 (17,80–18,30) |
| Lock sem validação | 4,65 (4,50–4,77) |
| Consulta de proteção Mach | 524,86 (515,36–534,65) |
| Lock e validação completa do destino convidado | 535,26 (528,38–547,07) |
| Cópia Mach de 16 bytes para a página da fixture | 456,72 (443,90–460,99) |
| Handler monotônico direto, com as verificações atuais | 1.033,76 (1.020,69–1.077,32) |
| Mesmo handler pelo despacho genérico | 1.040,97 (1.025,99–1.098,82) |

A diferença pareada entre despacho e handler direto foi 5,15 ns (−15,28 a 37,80). O controle Mach-O com o macro do frame ARM64 e destino C inerte acrescentou 9,15 ns (9,11–10,61) frente à chamada direta, em dez pares de um milhão de chamadas. Esse controle usa endereço PC-relativo Mach-O e não percorre o stub ELF, o carregador ou o despacho Linux. Os laços indicam que a consulta Mach e a cópia do resultado pesam mais que a seleção do handler e o frame no relógio medido. A rodada separada da fixture convidada com o emulador encerrado ficou mais dispersa, com 2.753 ns na mediana do monotônico (2.287–3.099). Esse número não deve ser subtraído dos controles nativos para estimar a ponte.

O ciclo anônimo de uma página, com mapeamento RW, passagem para R e liberação, levou 906 ns (748–1.137) via Darwin e 1.191 ns (1.017–1.681) pela entrada Rust de serviços Linux. A diferença pareada foi 279 ns (221–544) em dez pares de 2.000 ciclos. A rota Linux mantém validações e contabilidade do espaço convidado. O controle não mede mapeamentos de bibliotecas, RELRO nem contenção em locks.

O handler direto mede a retirada do despacho genérico com as mesmas verificações. A leitura Darwin com destino nativo mede um limite inferior para uma implementação localizada do Bionic ou um vDSO. Ela não cumpre o contrato de escrita convidada e não valida os comportamentos de erros e sinais dessas alternativas. As duas rotas precisavam de protótipos comparáveis naquele ensaio. A medição posterior cobre o Bionic e o vDSO diagnóstico com a validação Mach mantida. [Resultados posteriores](backend-memoria-convidada.md) O ADR 014 continua vigente. Nenhuma tarefa de otimização condicional foi iniciada.

[Manifesto de evidência](../../tasks/evidencias/096-097-fronteira.tsv) · [Controles nativos](../../src/subsystems/linux/diagnostics.rs)
