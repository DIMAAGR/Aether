# Consultas Mach, cópias e custos do ART

Medições de 7 de dezembro de 2026 no M3 com macOS 27.0 (26A428), páginas de 16 KiB e ART interpretado da APEX 0004 com SemiSpace. O emulador ficou encerrado durante as séries. A referência histórica do Galaxy S21 permanece registrada. O aparelho estava indisponível nesta rodada. [Decomposição anterior](fronteira-mediacao-art.md) · [Referência física](referencia-fisica-s21.md) · [Evidência](../../tasks/evidencias/096-097-memoria.tsv)

## Serviços Linux

| Caminho | Chamadas e operações |
| --- | --- |
| Arquivos e descritores | `openat`, `faccessat`, `statfs`, `newfstatat` e `readlinkat` leem caminhos. `statfs`, `fstatfs`, `newfstatat`, `fstat`, `readlinkat`, `read`, `pread64` e `ioctl(FIONREAD)` escrevem resultados. `read` e `pread64` também podem consultar o mapa ao materializar ProcFS. |
| Saída | `write` lê o buffer. `writev` lê os vetores e seus buffers. |
| Identidade e recursos | `getcwd`, `uname`, `getrlimit`, `getrandom` e `sched_getaffinity` escrevem buffers. `prctl(PR_GET_NAME)` escreve o nome da thread. `PR_SET_NAME` e `PR_SET_VMA_ANON_NAME` leem nomes. |
| Tempo | `clock_gettime` e `gettimeofday` validam e escrevem estruturas de tempo. |
| Sinais | `sigaltstack`, `rt_sigaction` e `rt_sigprocmask` leem entradas e escrevem saídas. `rt_sigtimedwait` lê a máscara. `sigaltstack` ainda consulta a região de pilha. |
| Threads | `futex` consulta a palavra e pode copiar o timeout. O gate de `clone` consulta pilha, TLS e palavras TID. O encerramento volta à pilha Darwin antes de remover a reserva e consultar a palavra de limpeza. Os acessos atômicos a TID e futex seguem o contrato de pinning. |
| Espaço de endereços | `mmap`, `mprotect`, `munmap`, `madvise` e `mremap` podem consultar regiões, conforme argumento e estado do mapa. `mremap` também verifica as proteções do clone Mach. Esses caminhos podem consultar limites e proteção mesmo sem copiar um buffer fornecido pelo convidado. |

A captura conta chamadas a `mach_vm_region`, `mach_vm_read_overwrite` e `mach_vm_write` por serviço no worker. O tamanho solicitado da cópia é contado mesmo se Mach recusar. A primeira operação e uma a cada 64 chamadas por serviço e operação são cronometradas. A projeção por processo multiplica o custo médio amostrado pela contagem real. Chamadas pouco frequentes têm, por vezes, uma única medição. A projeção inclui a leitura do relógio do host e possíveis interrupções. A soma é custo agregado e pode incluir trabalho simultâneo. Carga inicial do host e limpeza assíncrona não recebem atribuição por syscall. A segunda série também cobre o gate especializado de `clone`. [Pontos de entrada](../../src/subsystems/linux/dispatch.rs) · [Contadores](../../src/platforms/macos/memory/diagnostics.rs)

### Onde o custo aparece

Oito processos por fixture, em cada build. Os três valores são medianas da projeção dos tempos Mach por processo.

| Fixture | Consulta de região | Leitura Mach | Escrita Mach |
| --- | ---: | ---: | ---: |
| Referências | 12,96 ms | 2,06 ms | 8,77 ms |
| Barreiras | 13,47 ms | 2,04 ms | 8,98 ms |
| Memória | 14,83 ms | 2,53 ms | 9,22 ms |
| Throughput | 14,39 ms | 2,10 ms | 9,39 ms |

Em throughput, `clock_gettime` gerou medianas de 18.109 consultas e 18.105 escritas de 16 bytes, com 10,88 e 9,05 ms projetados. `prctl` fez 3.422 consultas e leituras individuais de um byte associadas à leitura de nomes, projetadas em cerca de 3,68 ms juntas. `read` fez cerca de 1.016 consultas, projetadas em 0,63 ms. As leituras Mach de caminho em `newfstatat` somaram uma mediana de 326.399 bytes solicitados em 108 leituras, com blocos de até 4 KiB. `mach-summary.tsv` contém contagem, bytes, maior cópia, distribuição por tamanho, amostras e dispersão por serviço. [Harness e agregador](../../tests/differential/host/art-runner-diagnostics.py)

### Metadados e acesso direto

Os registros de mapeamento identificam posse, backing e finalidade da página. A proteção efetiva não é mantida de forma autoritativa para todas as regiões. A operação experimental agrupa consultas Mach dos intervalos que atravessam páginas e verifica cobertura completa, posse de cada página e proteção efetiva. Validação com overflow, validação escalar de referência e cópia Mach permanecem em uso. Erros na consulta agrupada devolvem a decisão ao caminho escalar. A feature é opcional. [Implementação](../../src/subsystems/linux/memory/mod.rs)

O lock `SPACE` protege a sequência de validação e cópia contra mudanças mediadas por `mmap(MAP_FIXED)`, `munmap`, `mprotect`, `madvise` e `mremap`. Uma consulta bem-sucedida ou uma geração de mapa não cobre por si só a troca de backing, mudanças pelo host ou a truncagem de arquivo mapeado. Um cache de permissões exigiria propriedade exclusiva da faixa e cobertura de cada transição, inclusive publicação e RELRO, arenas, pilhas, remapeamentos e teardown. A leitura e a escrita no convidado podem concorrer com código convidado mesmo com `SPACE`, que protege o mapa. Cópias Rust diretas precisam de um contrato de memória independente, inclusive em relação a aliasing, acessos concorrentes e falhas assíncronas. A remontagem do contexto do convidado não torna recuperável uma falha originada no PC do host em uma cópia arbitrária.

O uso direto existente em futex e TID é restrito a palavras atômicas alinhadas, com vida útil assegurada pelo lock ou pin e backing elegível. A possibilidade de acesso mais direto fica limitada a uma classe de memória cuja exclusividade e tratamento de falhas possam ser demonstrados. O caminho Mach permanece a referência para buffers arbitrários, incluindo destinos fora de limites, páginas de guarda, backing de arquivo e código. [Pinning](../../src/subsystems/linux/memory/pins.rs) · [Cópia Mach](../../src/platforms/macos/memory/copy.rs) · [Retomada de sinais](../../src/subsystems/linux/signals/mod.rs)

### Resultado da consulta agrupada

Seis rodadas intercalaram baseline sem instrumentação, diagnóstico escalar e diagnóstico agrupado. As contagens incluem as consultas Mach de todas as syscalls observadas.

| Fixture | Consultas escalares | Consultas agrupadas | Variação de tempo convidado, mediana pareada (mín–máx) |
| --- | ---: | ---: | ---: |
| Referências | 22.733 | 22.673 | +5,88 ms (−10,66 a +128,96) |
| Barreiras | 23.075 | 23.017 | +2,11 ms (−1,89 a +84,29) |
| Memória | 23.263 | 23.185 | +7,80 ms (−37,91 a +23,63) |
| Throughput | 23.836 | 23.780 | −7,61 ms (−60,46 a +267,18) |

A prova de contrato repetida no backend agrupado confirmou `EFAULT` ao cruzar para a página somente de leitura ou desmapeada, com retomada de sinal e sentinelas preservadas, com e sem trace. A redução de consultas ficou abaixo de 0,4% nas quatro fixtures. Os intervalos pareados cruzaram zero. O agrupamento não beneficia diretamente a grande massa de saídas de 16 bytes que cabe em uma página. O custo de consultar e copiar nomes byte a byte em `prctl` justifica um controle futuro específico, incluindo a terminação no primeiro NUL e os mesmos erros em fronteiras. O backend escalar e a cópia Mach seguem como caminho padrão.

## AET-096 · rotas de relógio

As três builds release mantiveram a amostragem comum de diagnóstico e o trace desligado na medição. Cada rota executou 21 pares por relógio, em três processos intercalados, com 4.096 consultas de aquecimento e 200 mil operações por laço. O ELF histórico manteve o SHA-256 `3221fabf…`. A adaptação localizada troca apenas o destino do sítio verificado de `__clock_gettime` da libc pinada. O vDSO diagnóstico é um ELF RX anunciado via `AT_SYSINFO_EHDR`. O Bionic encontra `__kernel_clock_gettime`, que encaminha o pedido à mediação existente, sem página de dados de tempo compartilhada. A marca de trace confirmou a rota em um processo separado. O protótipo cobre o contrato de relógio da fixture e a descoberta pelo Bionic pinado. O ABI vDSO geral do Linux, símbolos versionados e outros provedores permanecem fora da validação. [Harness](../../tests/differential/host/clock-options.py)

| Clock ID | Mediado, ns | Bionic localizado, ns | vDSO diagnóstico, ns |
| ---: | ---: | ---: | ---: |
| 0 | 1.073 | 1.083 | 1.074 |
| 1 | 1.075 | 1.088 | 1.071 |
| 2 | 1.303 | 1.235 | 1.228 |
| 3 | 1.211 | 1.161 | 1.153 |
| 6 | 1.102 | 1.087 | 1.069 |
| 7 | 1.082 | 1.074 | 1.068 |

A fixture de contrato separada validou o retorno Bionic de `EINVAL` com saída inválida, `EFAULT`, sentinelas, avanço do relógio CPU e retomada entre consultas. A saída de 16 bytes cruzando páginas passou com as duas páginas RW e devolveu `EFAULT` com a segunda página somente para leitura ou desmapeada. A syscall 1023 manteve diagnóstico de pendência e status 3. Cada rota foi exercitada com e sem trace. O primeiro ELF vDSO falhou na inicialização, antes da entrada na fixture. O ELF final inclui `DT_HASH` e `DT_SONAME`, consumidos pelo linker Bionic, e passou com a rota confirmada. O intervalo do monotônico mediado foi 1.063–1.268 ns. O localizado ficou entre 1.058 e 2.532 ns, e o vDSO entre 1.059 e 1.141 ns. As diferenças de mediana nos relógios de CPU exigem repetição sob carga controlada antes de atribuição. O ADR 014 permanece vigente. [Fixture](../../tests/fixtures/dex-probe/clock_contract.c) · [ADR 014](../decisions/decisoes.md#adr-014--mediação-localizada-de-syscalls-linux)

Seis rodadas adicionais intercalaram quatro builds no ART com os DEX históricos. O controle mediado instrumentado, o Bionic localizado e o vDSO usaram os mesmos oráculos. Em referências, as diferenças pareadas contra o controle foram +0,92 ms (−184,71 a +27,17) e −0,80 ms (−178,98 a +94,29), respectivamente. No throughput, foram +13,87 ms (−113,38 a +136,64) e +10,12 ms (−179,53 a +682,84). A baseline sem instrumentação também variou. Os seis checksums coincidiram em todos os processos. Essas séries não sustentam adoção de nenhuma rota experimental.

## AET-097 · controles de carga dentro do ART

O DEX de diagnóstico é separado do histórico. Cada par executou 100 mil operações e produziu o checksum histórico da fase. A ordem foi alternada, com dois aquecimentos por par em cada processo e 42 pares medidos por fase. As comparações internas alteram o trabalho do bytecode de forma explícita.

| Fase e controle | Original, ms | Controle, ms | Diferença pareada, mediana (mín–máx), ms |
| --- | ---: | ---: | ---: |
| Strings com dígito pré-construído | 200,963 | 14,473 | 186,172 (127,815–252,971) |
| Alocação com reuso da posição no ring | 10,119 | 6,304 | 3,784 (3,245–55,772) |
| Monitor com loop equivalente sem `synchronized` | 4,652 | 2,481 | 2,171 (2,023–2,255) |

O maior custo absoluto está em formatação, objetos e trabalho interpretado da fase strings. O controle reduz conjuntamente esses custos e altera o conjunto de objetos acessados. Em alocação, o reuso preserva o checksum, e a diferença mede o conjunto de alocar, zerar, alterar o heap e coletar em vez de reusar. A fixture histórica contou 14 futex, 502 relógios, 14 `mprotect` e 42 `madvise` na janela de alocação em todos os oito processos. Em strings, contou 2–4 futex, 82–87 relógios, 2 `mprotect` e 6 `madvise`.

A fase sem disputa teve zero chamadas futex em todas as oito janelas, 12 relógios e nenhuma chamada `mmap`, `mprotect` ou `madvise` nessas janelas. O controle de monitor mede em conjunto `monitor-enter/exit` no interpretador, acesso à thread e ao cabeçalho do objeto, e operações atômicas do monitor. Custos separados de interpretação, codec de referências, TLS, atomics internos e pausas de GC por fase ainda exigem perfil com símbolos e comparação com a mesma APEX no Android. O controle no M3 não atribui a diferença observada entre ambientes. A AET-102 permanece condicional. [DEX diagnóstico](../../tests/fixtures/dex-probe/art_high_heap/ArtPhaseControls.java) · [AET-097](../../tasks/097-throughput-art.md) · [AET-102](../../tasks/102-sincronizacao-e-codec.md)

### O que ainda precisa de perfilamento

No código ART local fixado pela variante, os handlers interpretados `MONITOR_ENTER` e `MONITOR_EXIT` em `runtime/interpreter/interpreter_switch_impl-inl.h` encaminham a operação ao monitor. `Monitor::MonitorEnter`, em `runtime/monitor.cc`, usa o ID da thread e CAS de aquisição na palavra do objeto no caminho de thin lock. `runtime/mirror/object_reference.h` concentra compressor e descompressor de referências, e `runtime/gc/heap-inl.h` reúne caminhos inline e lentos de alocação. Esses pontos dão candidatos para um perfil amostrado da APEX atual. A captura atual distingue tempo da carga Java e tráfego pelos serviços Linux. Uma amostra no frame ARM64 mede a ponte, e os marcadores de inicialização do processo incluem trabalho adicional do carregador e do supervisor. Nenhuma dessas medidas isola o custo instrução a instrução de TLS, codec ou CAS. [Origem da variante](baseline-heap-art.md)

## Ambiente e leitura da dispersão

| Série | Bateria | Memória livre reportada por `memory_pressure -Q` | Swap usado | Carga média de 1 min |
| --- | ---: | ---: | ---: | ---: |
| Inventário Mach | 73–74% | 34–39% | 4.533–4.573 MiB | 4,23–5,22 |
| Rotas no ELF de relógios | 68–70% | 30–40% | 4.281–4.478 MiB | 4,08–4,69 |
| Controles Java | 68% | 28–34% | 4.440–4.585 MiB | 5,14–5,33 |
| Consulta agrupada final | 64–65% | 28–32% | 4.850–5.116 MiB | 3,83–5,78 |
| Rotas no ART | 62–63% | 29–37% | 4.614–5.143 MiB | 5,07–6,80 |

O Mac estava na bateria em todas essas capturas, com 8 GiB de RAM. O `pmset -g therm` não registrou avisos térmicos ou de desempenho. Isso não fornece frequência sustentada ou temperatura por núcleo. `vm_stat` registrou atividade de compressão, descompressão e swap. No inventário Mach houve cerca de 484 mil descompressões e 2.553 swap-ins entre o primeiro e o último snapshot. Os snapshots de CPU e RSS também registraram processos concorrentes do sistema e aplicativos gráficos. Nos primeiros registros, a coluna de processo veio truncada pelo `ps`. A série final das rotas no ART já registrou nomes completos, incluindo WindowServer, Firefox e Visual Studio Code. Os snapshots delimitam as condições das séries e não identificam qual evento causou um pico individual.

No inventário Mach, a execução convidada do throughput sem instrumentação variou de 2.231 a 2.488 ms. A preparação do host da fixture de referências no build diagnóstico variou de 44,86 a 226,41 ms. A dispersão persistiu em builds com e sem instrumentação. Todas as amostras medidas permanecem nos JSONL e logs. A primeira série da consulta agrupada foi guardada à parte porque o protótipo ainda executava duas consultas agrupadas. Ela registra uma versão distinta do código. [Dados e tentativas](../../tasks/evidencias/096-097-memoria.tsv)

## Proposta de tarefa para o backend de memória

A AET-096 cobre relógios e a AET-097 mede custos agregados. A AET-102 cobre sincronização, pausas de GC e codec se a diferença persistir. AET-100 e AET-101 tratam da preparação de ELF e de segmentos do carregador. A AET-116 coordena essas trilhas a partir de evidências. O trabalho transversal de consultas e cópias dos serviços Linux não tem um critério próprio no quadro. [Trilha de desempenho](../../tasks/README.md#desempenho-do-runner-e-do-art) · [Coordenação](../../tasks/116-coordenacao-otimizacoes.md)

Proposta para o quadro, sujeita a evidência e aprovação:

- Fixar baselines intercaladas com e sem instrumentação e publicar custo, volume e contagem de operações por syscall, distinguindo destinos de uma página, limites de página, mapeamentos anônimos e backing de arquivo.
- Medir ao menos 30 pares por cenário de relógios, arquivos, sinais e ART sob condições registradas. Reportar p50, p95 e o intervalo de confiança pareado, além de RSS e memória privada.
- Para mudança de produção, demonstrar redução de pelo menos 10% em consultas Mach no cenário-alvo e ganho pareado com intervalo de 95% acima de zero, sem regressão superior a 5% no p95 dos controles. Esses limiares são critérios propostos.
- Preservar M00, oráculos, checksums e diferencial de erros. Acrescentar provas de overflow, regiões parciais, permissões, W^X, guardas, corridas com mudanças de mapeamento, retomada de sinal e truncagem de backing. Documentar a autoridade do mapa, a duração do lock ou pin e o fallback antes de priorizar acesso direto.

## Reprodução no Mac

Com o snapshot APEX 0004 e o ELF da AET-096 já preparados, execute as séries em sequência com o emulador encerrado. Os diretórios de saída contêm os dados por amostra e o manifesto conserva a localização dos logs brutos.

```sh
python3 tests/differential/host/clock-options.py
python3 tests/differential/host/art-phase-controls.py
python3 tests/differential/host/art-runner-diagnostics.py --guest-memory --rounds 8 --output target/differential/mach-operations
python3 tests/differential/host/art-runner-diagnostics.py --coalesced-memory --rounds 6 --output target/differential/mach-coalesced-final
python3 tests/differential/host/art-runner-diagnostics.py --clock-routes --case references --case throughput --rounds 6 --output target/differential/art-clock-routes
```
