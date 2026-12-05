# AET-019 — Provar o contrato de uma syscall direta necessária

**Estado** — Concluída para `clock_gettime(CLOCK_PROCESS_CPUTIME_ID)` no perfil interpretado.

**Dependências** — [AET-018](018-dependencias-de-syscall.md).

## Entrega

Avaliar uma operação observada que o componente convidado realmente necessite.

## Critérios de conclusão

- [x] Comparar retorno, erro, escrita do `timespec` e retomada após um sinal síncrono entre consultas, usando o mesmo ELF nos dois ambientes.
- [x] Documentar a rota escolhida e seus limites. [ADR 014](../docs/decisions/decisoes.md#adr-014--mediação-localizada-de-syscalls-linux)

## Resultado

O DEX Probe original executou no Android de referência e retornou `42`. O `strace` capturou duas chamadas a `clock_gettime(CLOCK_PROCESS_CPUTIME_ID)`. A leitura do `/proc/<tid>/maps` no mesmo trace atribuiu ambos os PCs, descontados quatro bytes, a `[vdso]+0x418`. A fixture conferiu nessa posição o opcode `0xd4000001` (`svc #0`) no vDSO do kernel fixado. A instrução está no vDSO. A chamada exposta ao ART continua passando pela libc original. [AET-018](018-dependencias-de-syscall.md) · [Fallback ARM64 no Linux](https://github.com/torvalds/linux/blob/v6.6/arch/arm64/include/asm/vdso/gettimeofday.h#L36)

| Observação na fixture | Android 15 de 16 KiB | Aether no macOS ARM64 |
| --- | --- | --- |
| Rota | `AT_SYSINFO_EHDR`, vDSO e `svc #0` | Auxv sem `AT_SYSINFO_EHDR`, `__clock_gettime` da libc em `+0xbec04` mediado pela ponte existente |
| Retorno e efeito | `0`, `timespec` de 16 bytes, nanosegundos válidos e avanço após trabalho de CPU. Sentinelas intactas. | Mesmo resultado |
| Ponteiro inválido `1` | `-1`, `errno = EFAULT` | Ponte devolveu `-14`. Bionic devolveu `-1` e `errno = EFAULT`. |
| Sinal entre consultas | `SIGSEGV` síncrono, handler confirmou endereço nulo e avançou PC. A próxima leitura teve sucesso. | Mesmo resultado |

A estratégia do ADR 014 aproveita o fallback já oferecido pelo Bionic. Ela evita mapear a vDSO do Android, sintetizar seu ABI ou ampliar a interceptação. A prova cobre somente a consulta de CPU do processo, as escritas e o erro observados, e a retomada entre as chamadas. Entrega assíncrona enquanto a ponte executa continua fora do escopo, assim como outros relógios e consumidores diretos de `AT_SYSINFO_EHDR`. Se a APEX de heap alto introduzir outro site direto, auditar seu ELF e medir o contrato separadamente. [Bionic pinado](https://android.googlesource.com/platform/bionic/+/361ba86734fb2821a6adcfdf775db8abd04e0de0/libc/bionic/vdso.cpp#42)

```sh
tests/differential/art-clock.sh
```

[Evidência](evidencias/019-clock-cpu.txt)
