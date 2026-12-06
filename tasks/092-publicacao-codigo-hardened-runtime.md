# AET-092 — Investigar a publicação de código sob Hardened Runtime

**Estado** — Concluída como investigação experimental com fixtures próprias. A estratégia resultante é proposta. Produção, assinatura e entitlements do Aether permanecem inalterados.

**Dependências** — [AET-037](037-perfil-runner-macos.md). Não bloqueia a [AET-023](023-dex-interpretado.md), que segue no perfil ad hoc sem Hardened Runtime. Alimenta a [AET-026](026-jit-memoria-executavel.md) e a [AET-093](093-publicacao-jit-experimental.md), que implementou a candidata `MAP_JIT` atrás de recurso experimental.

## Entrega

Explicar a negação observada na AET-037 e medir, em fixtures pequenas e isoladas, os mecanismos públicos de publicação de código do macOS ARM64. Comparar com Wine, runtimes JIT e emuladores. Avaliar impactos sobre carga ELF, relocações, TLS, syscall gates, desempenho, memória e o JIT do ART. Recomendar uma estratégia sem ampliar permissões permanentemente.

## Critérios de conclusão

- [x] Reproduzir a negação da AET-037 com uma fixture mínima e atribuí-la ao mecanismo do host.
- [x] Medir `MAP_JIT` com `allow-jit`, Mach-O assinado e `allow-unsigned-executable-memory` como controle, com App Sandbox, SIP, W^X e pilha NX preservados.
- [x] Registrar resultados, limitações, implicações para notarização e a estratégia recomendada.
- [x] Terminar com a baseline do M00 verificada.

## Procedimento

Em 5 dez. 2026, no Apple M3 com macOS 27.0 (26A428), páginas de 16 KiB e SIP ativo. O roteiro reconstrói o Native Probe com o NDK r28c e compila a fixture `code_publication.c` com Apple Clang 21.0.0. A fixture recebe a página RX de `libprobe.so` (SHA-256 `b3e0f52e…df20`, `aether_probe` em `+0x25c`), publica a página por um mecanismo do host e chama a função. O mesmo roteiro gera um Mach-O portador com 64 cópias da página na seção `__TEXT,__aether` e o assina ad hoc.

```sh
python3 tests/differential/host/code_publication.py
```

Cada um dos nove perfis assina uma cópia temporária da fixture. São eles: ad hoc sem Hardened Runtime; Hardened Runtime sem exceções; com `allow-jit`; com `allow-jit` e `jit-write-allowlist`; com `disable-library-validation`; com `allow-unsigned-executable-memory` (controle); e três bundles com App Sandbox e Hardened Runtime (sem exceções, com `allow-jit` e com `disable-library-validation`). Cada perfil tem cópias próprias dos arquivos, porque uma assinatura registrada fica associada ao vnode. O roteiro confere a assinatura e os entitlements efetivos de cada cópia. Também correlaciona cada término por sinal com o relatório do macOS e compara os 162 resultados com o [registro esperado](../tests/differential/host/code_publication.tsv). O ReportCrash omite parte dos relatórios de um mesmo processo em sequência; a ausência é contada à parte e não muda o resultado comparado.

O controle usa cópias temporárias da CLI e do driver diferencial em três perfis. São eles: ad hoc, Hardened Runtime com `allow-jit` e Hardened Runtime com `allow-unsigned-executable-memory`. O controle executa o Native Probe, a fixture de trap e o bootstrap Bionic do M02 (`linux-worker`), que adapta 664 acessos TLS. O roteiro remove as cópias ao sair. [Saída completa](evidencias/092-publicacao-codigo.txt)

## Resultado

| Mecanismo | Ad hoc | HR | HR + `allow-jit` | HR + `allow-unsigned-executable-memory` | HR + `disable-library-validation` | App Sandbox + HR |
| --- | --- | --- | --- | --- | --- | --- |
| Cópia anônima RW → RX, caminho atual do runner | 42 | `SIGKILL`, `CODESIGNING 2 / Invalid Page` | `SIGKILL` | 42 | `SIGKILL` | `SIGKILL` nos três bundles |
| `MAP_JIT` com `pthread_jit_write_protect_np` | 42 | `mmap` `EINVAL` | 42 | 42 | `EINVAL` | 42 só com `allow-jit` |
| `MAP_JIT` com `pthread_jit_write_with_callback_np` | 42 | `EINVAL` | 42 | 42 | `EINVAL` | 42 só com `allow-jit` |
| Alias RW/RX por `mach_vm_remap` | 42 | `SIGKILL`, `CODESIGNING` | `SIGKILL` | 42 | `SIGKILL` | `SIGKILL` |
| Duas visões de memória POSIX compartilhada | `SIGBUS`: a visão pedida como RX ficou `r--` | `SIGBUS` | `SIGBUS` | `SIGBUS` | `SIGBUS` | `shm_open` `EPERM` |
| Arquivo comum sem assinatura em `mmap` RX | `EPERM` | `EPERM` | `EPERM` | `EPERM` | `EPERM` | `EPERM` |
| Mach-O ad hoc: `F_ADDFILESIGS_RETURN` e `mmap` RX com `MAP_FIXED` na reserva | 42 | `EPERM`, Team IDs diferentes | `EPERM` | `EPERM` | 42 | 42 só com `disable-library-validation` |
| O mesmo Mach-O sem registrar a assinatura | `EPERM` | `EPERM` | `EPERM` | `EPERM` | `EPERM` | `EPERM` |
| `dlopen` do mesmo Mach-O | 42 | recusa da validação de bibliotecas | recusa | recusa | 42 | 42 só com `disable-library-validation` |

Com `jit-write-allowlist`, a chamada direta a `pthread_jit_write_protect_np` encerrou o processo (`BUG IN CLIENT OF LIBPTHREAD: … disallowed by allowlist`). O callback autorizado publicou e retornou 42.

Propriedades de `MAP_JIT` observadas nos quatro perfis que o admitem:

- **Proteção.** O kernel relata a região como `rwx`, com máxima `rwx`. `mprotect` para RX, RW ou RWX devolve `EACCES`, e a proteção não muda. W^X passa a ser aplicado por thread. Escrever com a thread em modo de execução e executar com a thread em modo de escrita terminaram com `SIGBUS`.
- **Threads.** Outra thread chamou a função 100 000 vezes enquanto a thread publicadora estava em modo de escrita. Depois da troca da instrução para `mov w0, #43` e de `sys_icache_invalidate`, a outra thread observou 43.
- **Posição.** `MAP_JIT | MAP_FIXED` devolve `EINVAL` em todos os perfis. Um `MAP_JIT` com dica num furo da reserva caiu no endereço pedido. `MAP_FIXED` anônimo RW sobre páginas de uma região `MAP_JIT` foi aceito: os dados ficaram `rw-` e graváveis em modo de execução, e a página central continuou executável.
- **Alias.** Duas regiões no mesmo processo funcionaram. `mach_vm_remap` de uma região `MAP_JIT` devolve `KERN_PROTECTION_FAILURE`.

Com o Mach-O registrado, a página mapeada em `MAP_FIXED` dentro da reserva aparece `r-x`. A falha da validação de bibliotecas acontece em `F_CHECK_LV` e no `mmap`, antes de qualquer execução.

## Controle com o runtime atual

| Perfil | Native Probe | Trap da fixture | Bootstrap Bionic do M02 |
| --- | --- | --- | --- |
| Ad hoc | 42, W^X verificado | `SIGTRAP`, saída 5 | `exit_group=40`, 664 acessos TLS adaptados, W^X verificado no PIE, no intérprete e na pilha |
| HR + `allow-jit` | `SIGKILL`, saída 5 | `SIGKILL` antes do `brk`, saída 5 | Carga e adaptação concluídas, `SIGKILL` na execução |
| HR + `allow-unsigned-executable-memory` | 42, W^X verificado | `SIGTRAP`, saída 5 | `exit_group=40`, 664 acessos TLS adaptados, W^X verificado |

O entitlement de JIT sozinho não autoriza o caminho atual, que não usa `MAP_JIT`. Sob Hardened Runtime sem um mecanismo admitido, uma falha do convidado chega ao supervisor como `SIGKILL` de assinatura em vez do sinal original.

## Medições

64 páginas de 16 KiB por rodada, 31 rodadas, mesma fixture. Valores da execução arquivada. Duas execuções exploratórias anteriores, não arquivadas, mantiveram a mesma ordem entre os mecanismos.

| Mecanismo e perfil | Publicação por página (mediana) | Primeira execução por página (mediana / primeira rodada) | Footprint físico por 1 MiB de código | Chamada em regime | Alternância |
| --- | --- | --- | --- | --- | --- |
| Anônima RW → RX, ad hoc | 2.75 µs | 3.09 µs / 4.51 µs | +1024 KiB | 0.91 ns | `mprotect` RW → RX: 2.76 µs por par |
| Anônima RW → RX, HR + `allow-unsigned-executable-memory` | 2.62 µs | 2.39 µs / 2.43 µs | +1024 KiB | 0.87 ns | 2.31 µs por par |
| `MAP_JIT`, HR + `allow-jit` | 4.24 µs | 0.07 µs / 0.07 µs | +1024 KiB | 0.82 ns | `pthread_jit_write_protect_np`: 26.7 ns por par |
| Mach-O assinado, ad hoc | 0.11 µs | 0.58 µs / 105 µs | +0 KiB | 0.84 ns | Não se aplica. Registro da assinatura: 10.5 µs |
| Mach-O assinado, HR + `disable-library-validation` | 0.12 µs | 0.58 µs / 82 µs | +0 KiB | 0.83 ns | Registro da assinatura: 9.3 µs |

A chamada em regime fica entre 0.82 e 0.91 ns em todos os mecanismos: depois de publicado, o código executa diretamente na CPU. A primeira execução de cada página do Mach-O na primeira rodada inclui a leitura e a validação dos hashes da página. As rodadas seguintes reaproveitam as páginas validadas. As páginas do Mach-O ficam limpas e associadas ao arquivo, por isso não entram no footprint do processo.

A comparação posterior com Android 15/16 KiB, o caminho real de `Reservation::load` e uma fixture de geração dinâmica está na [AET-103](103-publicacao-codigo-arm64.md). Ela mede também o mapeamento do Mach-O estático, mas não o trata como publicação dinâmica equivalente.

## Análise e estratégia

A comparação com Wine, QEMU, OpenJDK, .NET, Chromium e o Android Emulator, os impactos sobre ELF, relocações, TLS, syscall gates, memória e ART, as implicações para notarização e a estratégia recomendada estão na [pesquisa de publicação de código](../docs/research/codigo-executavel-macos.md).

Resumo da proposta. A primeira candidata para o perfil distribuído é `MAP_JIT` com `allow-jit`, com W^X por thread e janela de escrita restrita ao publicador. O endurecimento visado é o `jit-write-allowlist`. O Mach-O assinado pela mesma equipe fica como otimização para componentes conhecidos no build, como Bionic e ART. `allow-unsigned-executable-memory` permanece como controle experimental. Nenhuma dessas permissões foi adicionada ao Aether.

## Limitações

- Assinatura apenas ad hoc. Não havia identidade Developer ID no Mac. A validação de bibliotecas com o mesmo Team ID, a notarização, o Gatekeeper com quarentena e a Mac App Store não foram testados.
- A fixture publica uma página própria e o roteiro não altera o loader. Carregar Bionic ou ART por `MAP_JIT` ou por Mach-O assinado exige uma prova de integração própria.
- `disable-executable-page-protection` não foi testado, por ampliar mais a superfície do que o controle pedido.
- As medições são microbenchmarks de publicação num único host e não representam o startup de uma aplicação.

## Fronteira da prova

A prova cobre a página de uma fixture própria e os perfis temporários listados. Ela não declara suporte a execução sob Hardened Runtime nem a APKs de terceiros. A AET-023 continua no perfil atual de desenvolvimento.

## Regressão

`tests/verify.sh --android` passou com a baseline M00, 131/131 testes convencionais, 72/72 classificações diferenciais esperadas (61 equivalentes, 10 diferenças conhecidas e 1 divergência registrada) e 11/11 verificações de segurança. As provas de TLS e de relógio de CPU também passaram. O roteiro da tarefa é uma prova do host, fora de `cargo test`, e não usa o Android de referência.
