# AET-012 — Validar Bionic e linker na primeira fixture dinâmica

**Estado** — Concluída. A fixture dinâmica terminou com 40 no M3 e no Android 15 de referência.

**Dependências para concluir** — [AET-011](011-entrada-processo-elf.md), [AET-015](015-contratos-linux-memoria.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md), [AET-067](067-system-probe-recursos.md) e [AET-091](091-x18-e-shadow-call-stack.md).

Os contratos avançam a partir do prefixo reproduzido. O fechamento integra memória (AET-015), identidade e sincronização (AET-016), sinais (AET-017), descritores (AET-067) e o gate de x18 (AET-091), na medida das exigências observadas.

## Entrega

Inicializar os componentes originais selecionados para o primeiro processo dinâmico.

## Critérios de conclusão

- [x] Registrar revisões e dependências de Bionic e do linker e comparar a saída da mesma fixture nos dois ambientes.
- [x] Separar a carga das bibliotecas da execução e registrar o primeiro contrato ausente se houver bloqueio.
- [x] Contar as execuções de cada sítio TLS (`mrs` e o `msr`) do linker auditado durante todo o bootstrap, com a estratégia `tlv` e a ponte de referência, e registrar a carga e o custo no caminho real. Esta medição é obrigatória e veio da [AET-090](090-otimizacao-tls.md#resultados). Até a primeira syscall, só o `msr` de 0xaa6ac executa, uma vez. Use `tests/differential/host/bionic-prefix.sh --contagem` como ponto de partida.

[Referência de escopo](../docs/research/art.md)

## Resultado da validação

O PIE próprio `bionic-entry` usa `/system/bin/linker64` como intérprete e importa `getpagesize@LIBC` e `_exit@LIBC`. No Android, o PIE verificou a pilha de entrada, obteve 16384 de `getpagesize()` e encerrou com 40. No Mac, o driver mapeou o PIE, o linker original e a pilha e confirmou a liberação das três reservas ao reportar o contrato pendente. Na revisão desta prova, o primeiro bloqueio era o TLS inicial. A [AET-014](014-tls-e-registros.md) registrou a retomada posterior. [Comparação da mesma fixture](../tests/differential/resultados/aet-012-android15-16k.json)

Uma segunda execução, em filho dedicado sob LLDB no M3, entregou ao linker o mesmo layout de entrada pelo SP e iniciou o PC no seu `e_entry`, em `+0x4c000`. O processador executou 364 instruções originais. A cada passo o observador conferiu os quatro bytes no PC com o arquivo fixado. A observação terminou em `__dl___set_tls+0`, em `+0xaa6ac`, antes de `msr TPIDR_EL0, x0`. O registrador x0 apontava para a pilha convidada. O depurador encerrou esse filho. A liberação explícita medida no driver pertence à execução normal. [Observador](../tests/differential/host/bionic_prefix.py) · [Evidência normalizada](../tests/differential/resultados/aet-012-bootstrap.json)

No Android, o trace completo do filho registrou, imediatamente após `execve`, `getpid`, `gettid`, `mmap` anônimo RW de 16384 bytes, `set_tid_address` e outro `gettid`. Mais tarde abriu as bibliotecas de sistema e chamou `exit_group(40)`. O trace mede syscalls. O uso anterior de TLS foi localizado no executável, no caminho de `__linker_init` para `__libc_init_main_thread_early`, e observado até a instrução de escrita no Mac. [Entrada AOSP](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/arch/arm64/begin.S) · [Inicialização do linker](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/linker_main.cpp) · [Thread principal](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/libc/bionic/__libc_init_main_thread.cpp)

Uma ponte de syscalls Linux leva o bootstrap adiante num filho dedicado (`differential linux-worker`). Cada `svc` do linker auditado desvia para `_aether_linux_svc_bridge`, que preserva o quadro de 688 bytes e entrega x0..x8 a `subsystems::linux`. No M3, o linker executou `getpid` (172) e `gettid` (178), com o pid do filho, e parou na primeira syscall ainda não atendida, um `mmap` (222) anônimo de 16384 bytes. É a mesma sequência do trace Android. O filho encerra com status 3 e não executa a syscall pendente. Com a memória anônima da [AET-015](015-contratos-linux-memoria.md#resultado-parcial), o `mmap` passa e o filho para em `set_tid_address` (96), a syscall seguinte do trace Android.

Na revisão 4d405a0, o prefixo executava mmap anônimo de 16 KiB, set_tid_address e o gettid seguinte. O worker encerrava ao alcançar faccessat (48). O diferencial exige tanto a observação LLDB do TLS quanto a execução separada do worker. [AET-015](015-contratos-linux-memoria.md) · [AET-016](016-sincronizacao-e-identidade.md)

Na consolidação anterior, o prefixo verificou o acesso à fonte de entropia, recebeu 40 bytes de getrandom, consultou a classe de escalonamento e instalou a guarda da pilha de sinal. O worker parava em sigaltstack (132), o mesmo ponto observado na sequência Android após a guarda. [Recursos](067-system-probe-recursos.md) · [Sinais](017-sinais-e-contexto.md)

## Componentes da referência

Imagem `google_apis_ps16k/arm64-v8a`, API 35, revisão 5, build 12960925. A imagem identifica `com.android.runtime` como APEX de fábrica ativo, versionCode 1. Os três arquivos vieram desse mesmo APEX. O driver confere hashes no dispositivo e na cópia local em `target/differential/bionic/`. Os links AOSP acima documentam o contrato na tag de plataforma. A identidade dos binários medidos é dada pelos hashes e build IDs. [Lock da imagem](../tests/differential/reference.lock) · [Caminhos e SHA-256 completos](../tests/differential/bionic.lock)

| Arquivo | GNU build ID | Dependências ELF e papel observado |
| --- | --- | --- |
| linker64 | `9b5c12da165ff94e136bf97c8ffd9cea` | SONAME `ld-android.so`. Sem DT_NEEDED. Contém RELA e RELR. O Aether carrega os segmentos iniciais e preserva a responsabilidade do linker por sua autorrelocação. |
| libc.so | `1b9fecf834d610f77e641f026ca7269b` | Requer `ld-android.so` e `libdl.so`, declara PT_TLS e STATIC_TLS. Aberta no Android. Inventariada no Mac. |
| libdl.so | `bb1360f0eae574e04d1e293e6681cea3` | Requer `ld-android.so`. Aberta no Android. Inventariada no Mac. |

O primeiro contrato a provar é a instalação e a preservação do ponteiro de thread do convidado. A medição identifica a necessidade de `TPIDR_EL0`. O uso de x18, a preservação do TLS Darwin nos callbacks e a identidade de duas threads têm critérios próprios na AET-014. As syscalls observadas são dependências posteriores à instalação de TLS. A AET-013 continua condicional a um caso de visibilidade de símbolos ou caminhos. [TLS e registradores](014-tls-e-registros.md) · [Namespaces](013-namespaces-linker.md)

## Regressão e indicadores

Na revisão `ac7d458`, `tests/verify.sh --android` aprovou 98/98 testes convencionais, 53/53 classificações da baseline e 9/9 políticas de segurança. A verificação convencional também passou em um checkout limpo. Houve equivalência em 35/39 casos do escopo suportado e em 44/53 do total. Os outros nove casos são oito diferenças conhecidas e a divergência de `elf_4k`. Os 48 casos da AET-010 conservaram os hashes de entrada, os resultados, as regiões e o estado de liberação. [Convencionais](../tests/differential/resultados/aet-012-correctness.json) · [Diferenciais](../tests/differential/resultados/aet-012-android15-16k.json)

## Reprodução

Na raiz do repositório, em macOS ARM64 com a toolchain da AET-010, rode os comandos abaixo. O segundo usa LLDB no próprio filho do driver e imprime o offset, o opcode e o número de instruções observadas.

```sh
tests/differential/run.sh --hashes entry_bionic
tests/differential/host/bionic-prefix.sh
```

Para repetir o trace Android após preparar o caso, execute no dispositivo de referência e examine o PID do segundo `execve`. O primeiro processo é o próprio runner.

```sh
adb -s "$(tests/differential/reference.sh serial)" shell \
  'cd /data/local/tmp/aether-diff && strace -f -o bionic.trace ./aether-ref process ./entry_bionic.so 1 AETHER_PROBE=5 && cat bionic.trace'
```

[Relatório diferencial do M02](../tests/differential/resultados/m02-contratos-android15-16k.json)

## Resultado do M02

O M3 entrou no `linker64` da referência, que carregou e relocou as bibliotecas da mesma build, selou o RELRO, transferiu o controle para `AT_ENTRY` e resolveu as chamadas a `getpagesize` e `_exit` da libc original. O driver conferiu o SHA-256 do PIE nos dois ambientes, manteve o controle LLDB de TLS e validou `exit_group(40)` pelo status real do filho. O caso conserva o ELF original em disco e adapta em memória apenas os sítios auditados de TLS, syscalls e x18. [Diferencial M02](../tests/differential/resultados/m02-bootstrap-android15-16k.json)

O diferencial verificou 71/71 classificações, com 60 equivalências e 11/11 políticas de segurança. Os 66 casos da baseline anterior que não incluem `entry_bionic` conservaram hashes, estados, liberações e classificações. O próprio `entry_bionic` conservou os hashes e mudou de rejeição observada para retorno 40. A suíte convencional aprovou 125/125. [Convencional](../tests/differential/resultados/m02-bootstrap-correctness.json)

### Medição de TLS no bootstrap completo

Em build debug, os 664 pontos identificados no linker receberam contadores LLDB até a saída 40. A execução TLV contabilizou 912 leituras e 2 escritas. A execução de referência pela ponte contabilizou 913 leituras e 2 escritas. Cada contagem vem de um processo independente. As medições incluem os pontos com contagem zero e cobrem o linker. [Contagens por PC](evidencias/012-tls-contagem.tsv)

Sem LLDB e com o trace desligado, 10 rodadas release após o aquecimento deram estas medianas.

| Estratégia | Carga do intérprete | Execução até exit_group | Leitura isolada |
| --- | ---: | ---: | ---: |
| TLV | 2,47 ms | 5,00 ms | 2,10 ns |
| Ponte | 2,50 ms | 5,04 ms | 12,49 ns |

A equivalência do retorno é específica da fixture. O perfil recusa a ativação de tagged addresses com `EINVAL`. O Android de referência aceita TBI nessa execução, e o Bionic usa seu fallback no Mac. O relógio de baixa resolução deriva do monotônico do host e a máscara de afinidade descreve as CPUs disponíveis no Mac. [Linux ARM64](https://github.com/torvalds/linux/blob/v6.6/arch/arm64/kernel/process.c) · [Inicialização de memória no Bionic](https://android.googlesource.com/platform/bionic/+/8880cab65/libc/bionic/libc_init_static.cpp)

A carga inclui preparação e publicação do intérprete. A execução inclui o restante da inicialização e a mediação de syscalls. A diferença de tempo total observada ficou abaixo da variação das rodadas. [Amostras](evidencias/012-tls-bootstrap.tsv) · [Janela isolada](../tests/differential/resultados/m02-bootstrap-thread-pointer.json)

```sh
tests/differential/run.sh --hashes entry_bionic
tests/differential/host/bionic-prefix.sh --completo-tlv
tests/differential/host/bionic-prefix.sh --completo-bridge
python3 tests/differential/host/bionic-bootstrap.py 11
```
