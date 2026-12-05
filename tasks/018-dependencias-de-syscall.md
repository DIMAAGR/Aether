# AET-018 — Inventariar syscalls exigidas pela primeira carga real

**Estado** — Concluída para o DEX Probe no Android de referência. A entrega de cada contrato no macOS continua nas provas consumidoras.

**Dependências** — [AET-012](012-bionic-e-linker.md), [AET-016](016-sincronizacao-e-identidade.md), [AET-017](017-sinais-e-contexto.md) e [AET-022](022-artefatos-art.md).

## Entrega

Identificar os pontos em que o runtime exige semântica Linux além das importações resolvidas.

## Critérios de conclusão

- [x] Classificar chamadas por símbolo e instruções diretas observadas na fixture, com efeito e origem.
- [x] Registrar os casos necessários, as primitivas possíveis no host e o critério para prova adicional.

## Evidência do Android de referência

O `dalvikvm64` original da APEX ART 352090000 executou o DEX próprio com `-Xint`, `-Xusejit:false` e sem solicitar salvamento de perfis. O ART reportou o coletor CMC e o fallback sem imagem pré-compilada. O caso normal exibiu `dex: 42` e `exception: NumberFormatException` e terminou com status 0. O mesmo DEX com o argumento `throw` gerou `IllegalStateException: aether-dex-probe` na thread principal e terminou com status 1.

O ambiente é Android 15 arm64-v8a, kernel 6.6.30 e 16 KiB, com build `AE3A.240806.043/12960925`. DEX `6bd5cac9bc006c03436cbe4d7a8ddf89e5415b9233e8fd3fa52a93b6c2e88507`. O `ANDROID_ROOT` privado da fixture limita o pré-carregamento a cinco bibliotecas públicas. [Reprodução](../tests/fixtures/dex-probe/README.md) · [Referência](../tests/differential/reference.lock)

No caso normal foram observados 49 nomes de syscall e seis TIDs. O trace registrou 2.262 entradas atribuídas a instruções do linker e 1.497 a instruções da libc. No caso com exceção ficaram 48 nomes e seis TIDs, com 2.262 entradas no linker e 1.460 na libc. O `sched_yield` foi observado no primeiro caso desse par de execuções. A contagem reflete a execução amostrada e pode variar com o escalonamento. [Tabela por syscall, binário, PC e símbolo](evidencias/018-art-syscalls.tsv)

### Procedência das instruções

`strace -f -i -yy` registra o PC depois da instrução. O inventário correlaciona cada PC com o intervalo RX inicial do linker ou a janela de arquivo publicada por `mmap`. Para linker e libc conferidos pelo SHA-256, o bytecode nativo em `PC − 4` é comparado com `svc #0` e o símbolo é atribuído somente quando seu intervalo o contém. Símbolos internos ausentes na tabela ELF permanecem sem nome. Execuções concluídas por `strace`, incluindo chamadas que depois retornaram erro, contam uma vez pela entrada. [Gerador](../tests/differential/art-syscalls.py) · [Identidade do Bionic](../tests/differential/bionic.lock) · [Numeração Linux ARM64](https://github.com/torvalds/linux/blob/v6.6/include/uapi/asm-generic/unistd.h)

| Caminho | Observação e consequência |
| --- | --- |
| Wrapper específico do linker ou da libc | Por exemplo `mprotect` no linker em `+0xb9fa4`, `madvise` em libc `+0xbd8a4` e `uname` em libc `+0xbe7c4`. O efeito Linux continua pertencendo ao dispatcher Aether. |
| Função variádica `libc.so!syscall` | `futex`, `membarrier`, `userfaultfd` e parte de `gettid` e `getrandom` convergem ao mesmo `svc #0` em `+0x814ac`. O número chega pelo registrador x8. |
| Controle de thread da libc | Cinco `clone` passam por `+0x81094`. As flags observadas incluem compartilhamento de VM, arquivos e sinais, `CLONE_SETTLS`, `CLONE_PARENT_SETTID` e `CLONE_CHILD_CLEARTID`. O filho recebe SP e TLS próprios e entra no caminho ARM64 de início do Bionic. [Implementação AArch64 de clone do Bionic](https://android.googlesource.com/platform/bionic/+/2f25cf3/libc/arch-arm64/bionic/__bionic_clone.S) |
| PC fora dos mapeamentos de arquivo | `execve` é a entrada do trace. A AET-019 repetiu o caso normal, correlacionou os PCs do relógio de CPU com a leitura do `/proc/<tid>/maps` no mesmo trace e confirmou `[vdso]+0x418`. [AET-019](019-syscall-direta.md) |
| ELF `libart.so` | A inspeção estática das seções executáveis com `llvm-objdump -d` do NDK r28c encontrou zero instruções `svc` no artefato SHA-256 `a5012fc665ac8aaa42ddc0466be721bc1275370914e7d4b4c003dcb34bb03c0e`. Nenhum PC atribuído no trace aponta para `libart.so`. |

### Contratos e ordem de validação

As chamadas abaixo são requisitos observados da fixture e só entram no host quando o caminho demonstrar que precisa delas. A tabela distingue efeitos implementados no M02, candidatos ao M03 e diferenças que exigem uma prova.

| Grupo | Operações observadas e efeito exigido | Escopo e evidência de validação |
| --- | --- | --- |
| Loader, propriedades e arquivos | `openat`, `close`, `newfstatat`, `fstat`, `fstatfs`, `readlinkat`, `faccessat`, `read`, `pread64`, `fcntl`, `lseek`, `getcwd`. Dependências por caminho e namespaces, dados de propriedades, JARs e DEX, cursor de arquivo e erros de busca. | Reusar posse e aliases do M02. Publicar a árvore virtual comprovada da APEX com metadados coerentes. Verificar deslocamentos e ausência no Android e no worker, sem expor diretórios do host. |
| Arquivos virtuais e diagnóstico | `statfs` de `/sys/fs/selinux`, leituras de `/proc/self/{cmdline,stat,maps}`, `socket`, `connect`, `write`, `writev`. Consultas de ambiente da biblioteca nativa e mensagens do processo. | Representar somente a visão convidada dos dados necessários. A saída da fixture deve vir do descritor efetivo. Logd exige rota própria ou negativa com errno observável. |
| Memória do processo | `mmap`, `mprotect`, `munmap`, `mremap`, `prctl`, `madvise`. Reaplicar RELRO e guardas, reservar heap abaixo de 4 GiB, descartar páginas e preservar o conteúdo quando o contrato exigir. | A política da AET-015 permanece. Confirmar limites dos endereços de referências comprimidas e efeitos de `MADV_DONTNEED`; validar `EINVAL` no fallback `MADV_REMOVE`. [Arena do ART](https://android.googlesource.com/platform/art/+/dd018df8a00e841fe38fabe38520b7d297a885c1/runtime/base/arena_allocator.cc) |
| Coletor | Uma tentativa de `userfaultfd` seguida de `ioctl(UFFDIO_API)`, registro da variante privada expedita de `membarrier` e barreiras entre threads. | `userfaultfd` é específico do kernel Linux. A ausência deve produzir erro e o fallback CMC original deve ser confirmado em execução. Uma prova de `membarrier` deve confirmar ordenação entre todas as threads alvo antes de habilitar o comando. [Fallback CMC](https://android.googlesource.com/platform/art/+/25f75a799b1a877a8c9ec4ba11a8464ba847563b/runtime/gc/collector/mark_compact.cc) · [Contrato Linux](https://github.com/torvalds/linux/blob/v6.6/include/uapi/linux/membarrier.h) |
| Threads, identidade e término | `clone`, `getpid`, `gettid`, `getuid`, `set_tid_address`, `futex`, `exit`, `exit_group`. A identidade por thread é usada em criação, espera e saída. | Ampliar a AET-016 para criação requerida pelo ART. Comparar SP/TLS do filho, publicação de TID, retorno do pai, contraste entre exit da thread e do processo, clear-child-tid e despertar real. |
| Sinais | `rt_sigaction`, `rt_sigprocmask`, `sigaltstack`, `rt_sigtimedwait` e `tgkill`. A thread do Signal Catcher espera por `SIGQUIT`, `SIGUSR1` e `SIGRTMIN`, e é acordada na saída do ART. | Reusar disposição, contexto e pilha da AET-017. Provar máscara, espera, entrega dirigida ao TID e retomada da thread correta. |
| Relógios, política e limites | `getrandom`, `clock_gettime`, `getrlimit`, `sched_getaffinity`, `sched_getscheduler`, `sched_yield`, `getpriority`, `setpriority`, `uname`. CPU time, limites de stack e arquivos, topologia, prioridade e verificações da base de kernel. | Primitivas POSIX ou capacidades reportadas pela sessão. Comparar relógio de CPU, erro de prioridade e limites. Informar capacidades que o perfil realmente implementa quando o runtime usa a versão apresentada para selecionar caminhos de kernel. |

## Reprodução e limites

A execução de referência liberou um mapeamento alto devolvido ao pedir `0x14000000`, tentou `0x1a088000` e nomeou o mapeamento baixo como `dalvik-main space`. A prova isolada confirmou a restrição do espaço abaixo de 4 GiB no macOS ARM64. [Prova diferencial do endereço baixo](evidencias/024-low4g.txt) · [Admissão de Mach-O no XNU](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/kern/mach_loader.c#L895-L904) · [Representação de referência no ART](https://android.googlesource.com/platform/art/+/bebbc3cc49f2d9d5420197df0a336fbc3fcbea40/runtime/mirror/object_reference.h#99)

```sh
tests/differential/art-reference.sh
python3 tests/differential/art-syscalls.py \
  --nm "$ANDROID_HOME/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin/llvm-nm" \
  target/differential/art/reference/return.trace \
  target/differential/art/reference/throw.trace
```

A origem por PC localiza o ponto de entrada no kernel. Atribuir uma função chamadora do ART exige uma pilha correlacionada ou inspeção de um caminho de fonte. O ambiente observado usa CMC, interpretação e as disposições de sinais necessárias ao DEX Probe. O resultado no macOS e as diferenças por contrato estão no escopo das provas da AET-023. [Escopo ART](../docs/research/art.md)

A AET-023 validou diferencialmente a visão de `stat` e `maps` e a criação de threads do Bionic com TLS, futex e join. O encerramento do DEX confirma a entrega de SIGQUIT ao Signal Catcher e a desmontagem de pilha das threads destacadas. A fixture de memória revelou leituras adicionais de `status` e `smaps_rollup`. [Execução e limites](023-dex-interpretado.md#dex-real-com-procfs-e-threads)
