# Android físico complementar · Galaxy S21 Ultra

Em 7 dez. 2026, o SM-G998U1 foi medido como referência física adicional. O Android Emulator de 16 KiB e seu `reference.lock` seguem como referência funcional. O emulador ficou encerrado durante as séries físicas. A comparação abaixo reutiliza as séries AET-095 a AET-097 já registradas no Apple M3 e no Android Emulator. Os quatro ambientes foram medidos em sessões distintas. [Séries anteriores](../../tasks/evidencias/095-097-medicoes.tsv)

## Identidade e ambiente

| Item | Observação |
| --- | --- |
| Dispositivo | Samsung Galaxy S21 Ultra SM-G998U1, ADB `R5CR91TC1MX`, SoC SM8350 |
| Android | 15, API 35, `samsung/p3quew/p3q:15/AP3A.240905.015.A2/G998U1UESJHZB1:user/release-keys` |
| Kernel e ABI | Linux `5.4.274-qgki-30957850-abG998U1UESJHZB1`, páginas de 4.096 bytes, `arm64-v8a,armeabi-v7a,armeabi` |
| CPU | Oito CPUs em três políticas `schedutil`. CPUs 0–3 de 300 a 1.804,8 MHz, CPUs 4–6 de 710,4 a 2.419,2 MHz e CPU 7 de 844,8 a 2.841,6 MHz. Amostras pontuais da frequência variaram durante as séries. |
| ART | APEX ativa `com.google.android.art`, versão 371000140, montada somente para leitura em `/apex/com.android.art` |
| Execução | Usuário ADB `shell` e SELinux enforcing. O processo próprio `dalvikvm64` usou `-Xint -Xusejit:false -Xnoimage-dex2oat`. O log confirmou fallback sem imagem de boot e GC Concurrent Copying geracional (`CollectorTypeCC`). |
| Baseline emulada | APEX 0004 com SemiSpace e ART original com CMC. Mesmo perfil interpretado sem imagem de boot. |

| Componente físico | SHA-256 |
| --- | --- |
| `dalvikvm64` | `76164788eb347fd47c126d8b9906520277552658375f1992b10c9289999c2617` |
| `libart.so` | `4166f04af3a71286ed0c8c760f0555a7edf213495f9b32ddc842783287aa91fa` |
| `linker64` | `becf6ce9e8e1f12f41f22ddbd6f614d5de0aca898fb1bd3fe40975babb5e6094` |
| `libc.so` | `077872e14829d2a4c35e45eb5cd46f4308e3336a1001778874de88e3f0c37d77` |
| `core-oj.jar` | `be82060feb7fc052c094fc8f2203403f05f490772a45fe6e16e9cc736af2f3ba` |
| `core-libart.jar` | `981354781d1bd379cebc6036f8ebe404f852da36d9484a2b1672a8f5e857bf3b` |
| `core-icu4j.jar` | `d2520f8f6cb2a9e0b73580f854ecf7f3d5336fd3d8658444eb9ef7f4823043b0` |

Os laços nativos de relógio e ARM64 foram medidos com bateria a 67%, temperatura de bateria a 37,4 °C e estado térmico Android 2, com o serviço de bateria reportando alimentação AC. Na série ART principal, o aparelho começou a 37,2 °C, estado 2, com alimentação reportada como AC. Terminou a 38,6 °C, estado 3, com alimentação reportada como USB. As frequências amostradas das políticas 4 e 7 caíram de 1.996,8 e 1.900,8 MHz para 1.209,6 e 1.190,4 MHz. A repetição de futex registrou 39,0 °C, USB e estado 3. Temperatura ambiente e frequência por amostra não foram medidas. Uma primeira série ART foi interrompida na quinta rodada pela perda de autorização ADB e fica fora das medianas.

## AET-095 e AET-097 · ART original

Dez processos por caso. O arquivo DEX de cada caso coincide em SHA-256 com o da baseline, e o throughput repete dois aquecimentos descartados e sete amostras de 100.000 operações por fase, com os mesmos seis checksums. `memory` conserva a espera de 400 ms e o passo de escrita de 16 KiB. Esse passo toca uma de cada quatro páginas físicas de 4 KiB no S21, antes de possíveis escritas feitas pelo próprio ART.

| Tempo de parede em ms, mediana | Aether M3 sem trace | Emulador APEX 0004 SS | Emulador ART original CMC | S21 ART original CC (mín–máx) |
| --- | ---: | ---: | ---: | ---: |
| Referências | 160 | 50,80 | 50,07 | 212 (163–270) |
| Barreiras | 170 | 56,00 | 55,62 | 220 (193–285) |
| Memória | 665 | 465,74 | 464,80 | 613 (558–649) |
| Throughput | 2.480 | 2.096 | 2.059 | 5.573 (5.043–6.519) |
| Dentro de `main` | 2.294 | 2.038 | 1.997 | 5.395 (4.795–6.299) |

| Fase em Mops/s, mediana | Aether M3 sem trace | Emulador APEX 0004 SS | Emulador ART original CMC | S21 ART original CC |
| --- | ---: | ---: | ---: | ---: |
| Aritmética | 15,32 | 17,34 | 17,01 | 7,12 |
| Campos e arrays | 22,61 | 24,96 | 25,31 | 14,54 |
| Chamadas virtuais e de interface | 5,56 | 6,32 | 6,49 | 2,82 |
| Strings | 0,502 | 0,539 | 0,561 | 0,209 |
| Alocação | 11,15 | 13,70 | 13,51 | 4,02 |
| `synchronized` | 22,83 | 28,78 | 26,30 | 9,48 |

O S21 manteve uma coleta em referências, cinco em barreiras e duas em memória. O throughput registrou 15 a 17 coletas. RSS máximo do processo, medianas em KiB nas quatro cargas, foi 43.208, 43.150, 59.434 e 69.644. Na fase `live` da fixture de memória, o PSS foi 35.130 KiB e `Private_Dirty` foi 28.398 KiB. Após a coleta, `Private_Dirty` caiu para 11.498 KiB. RSS máximo do processo e instantâneos de ProcFS têm janelas distintas. PSS e memória privada têm interpretações específicas do kernel.

## AET-042 e AET-096 · execução nativa e relógios

O ELF AET-042 do S21 foi ligado com alinhamento de 16 KiB e executou em páginas de 4 KiB. Usa o mesmo `payload.S`, sementes, checksums e contagens da AET-042, em um executável Android nativo com um laço de chamada em C. Quatro aquecimentos foram descartados e as 40 amostras de cada cenário foram verificadas contra a primeira sessão do Mac. A entrada mediu 1,059 ns por chamada (0,883–1,298) e o corpo 1,293 ns por iteração (0,971–1,522). Os hashes dos 4 bytes de entrada e dos 52 bytes do corpo coincidem com os da AET-042. No M3, as medianas das 160 amostras ELF anteriores foram 1,240 e 1,241 ns. Nas 80 amostras do M3 com o emulador desligado, foram 1,396 e 1,448 ns. O laço externo, a CPU e o sistema operacional diferem entre as plataformas. [AET-042](../../tasks/042-bench-arm64.md)

O ELF da AET-096 é byte a byte o mesmo da prova de 16 KiB. As sete amostras por relógio usam os mesmos pares de 200.000 operações e o mesmo laço de controle. O S21 passou os oráculos de valores, monotonicidade onde aplicável, sentinelas e `EFAULT`. O caso inválido retornou `EINVAL`.

| ID Linux e relógio | Aether M3, ns | Android Emulator com Bionic de referência, ns | S21, ns (mín–máx) |
| --- | ---: | ---: | ---: |
| 0 Realtime | 1.074,35 | 13,52 | 42,41 (41,85–47,39) |
| 1 Monotonic | 1.071,27 | 13,50 | 41,84 (41,80–42,18) |
| 2 Process CPU | 1.222,93 | 168,45 | 461,44 (440,02–472,06) |
| 3 Thread CPU | 1.149,82 | 160,69 | 492,21 (444,27–548,73) |
| 6 Monotonic coarse | 1.091,79 | 2,34 | 10,12 (10,06–10,36) |
| 7 Boottime | 1.066,61 | 13,40 | 46,56 (46,33–56,48) |

A fixture de futex da AET-016 conferiu erros, TIDs distintos, wake, limpeza de `child_tid` e término em 10/10 execuções. A mediana de parede foi 61,55 ms (48,94–71,54). A duração cobre o runner, a espera programada e a supervisão do filho. O cenário `synchronized` mede monitores Java dentro do ART. [AET-016](../../tasks/016-sincronizacao-e-identidade.md)

A comparação nativa de relógios trata da chamada ponta a ponta. No Aether ela inclui a mediação Linux, e os Androids usam sua própria implementação Bionic e kernel. A diferença de throughput do ART também reúne hardware, temperatura, frequências, páginas, geração do ART e coletor. Os números sustentam comparações absolutas para as cargas medidas.

## Inicialização e encerramento

Em dez processos adicionais, um ELF auxiliar marcou `CLOCK_MONOTONIC` antes de criar o filho e após recolhê-lo. O DEX marcou o primeiro ponto instrumentado da classe e o fim de `main` na mesma escala. A janela de inicialização foi de 175,25 ms (133,32–258,52). Inclui criação do filho, carga, inicialização do ART e entrada na fixture. Do último marcador até o recolhimento foram 15,81 ms (9,87–22,20), incluindo a saída da fixture, o encerramento do ART e a espera do pai. Essa série ficou em estado térmico 3 e alimentação reportada como USB, com bateria de 39,0 a 39,2 °C. A mediana do processo nessa sessão foi 7.465 ms e a de `main` foi 7.234 ms. A baseline dos outros três ambientes contém apenas o tempo do processo e a janela Java, sem esses dois limites isolados.

## APEX 0004 em espaço de usuário

Uma prova separada copiou o launcher pinado, bibliotecas e JARs existentes para um diretório temporário do namespace `unrestricted`. O SHA-256 da `libart.so` carregada era `77b129f6262e42d0ff567f81fd32cb1bb9ce8971058d8a15f3bfbb6e27ed83ba`. A trilha do abort confirmou que o processo carregou a biblioteca copiada e chegou a `art::MemMap::Init`. A execução terminou com status 134 em `ReserveAetherHeap()`, antes do DEX. O patch retorna `EINVAL` quando `sysconf(_SC_PAGESIZE)` difere dos 16 KiB exigidos pela arena. A observação em 4 KiB é consistente com essa guarda. Os ELFs de teste alinhados a 16 KiB que rodaram no mesmo aparelho mostram que o carregamento ELF é uma questão distinta. A cópia temporária foi removida. [Guarda da arena](../../tests/fixtures/dex-probe/art_high_heap/0002-owned-arena.patch)

## Reprodução e evidência

Use `--serial R5CR91TC1MX` em `tests/differential/art-high-heap-bench.py` e `tests/differential/clock-bench.sh` para selecionar apenas o aparelho. Os harnesses em `tests/differential/host` executam o controle ARM64, futex e a tentativa APEX com o mesmo parâmetro. Para separar as fases do throughput físico, o harness ART aceita `--case throughput --phase-clock CAMINHO_DO_ELF`. A fonte `phase_clock.c` é compilada como PIE com o NDK r28c e alinhamento de 16 KiB. [Fixture de fases](../../tests/fixtures/dex-probe/art_high_heap/phase_clock.c) · [Manifesto dos logs e amostras](../../tasks/evidencias/referencia-fisica-s21.tsv)

A baseline M00 passou com 134 testes Rust e 30 testes da receita ART, com o emulador encerrado.
