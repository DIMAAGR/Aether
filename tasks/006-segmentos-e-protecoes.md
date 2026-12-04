# AET-006 — Validar dados, BSS e proteção de segmentos

**Estado** — Concluída em 4 de dezembro de 2026.  
**Dependências** — [AET-002](002-execucao-elf-minima.md).

## Entrega

Exercitar a inicialização de memória e as permissões de páginas no carregamento ELF.

## Critérios de conclusão

- [x] Confirmar conteúdo de dados inicializados e de BSS na fixture e verificar proteções efetivas de cada segmento.
- [x] Registrar liberação em sucesso e falha e rejeitar layouts com permissões incompatíveis.

## Resultado

A nova fixture [`elf-data`](../tests/fixtures/elf-data/README.md) tem três `PT_LOAD`:

- `R`, com `.rodata`;
- `R E`, com `.text`;
- `RW`, com `.data` vindo do arquivo e 64 KiB de BSS.

O segmento `RW` tem `p_filesz` `0xb8` e `p_memsz` `0x100b8`, então o BSS ocupa quatro páginas de 16 KiB sem nenhum byte do arquivo. A biblioteca não tem relocações, e cada chamada roda em um processo filho novo.

O loader não precisou mudar. Ele copia apenas `p_filesz` para páginas anônimas que já começam zeradas, e o resto do segmento é o BSS. Para que isso apareça no relatório, a linha de um `PT_LOAD` com `p_memsz > p_filesz` agora mostra a parte vinda do arquivo e a parte zerada. Segmentos sem BSS, como os das fixtures do M00, continuam com a mesma linha.

```text
$ aether call tests/fixtures/elf-data/build/libaether_data.so aether_bss_fill 3
PT_LOAD 0x00000..0x003c0 r-- offset 0x0 align 0x4000
PT_LOAD 0x043c0..0x044b4 r-x offset 0x3c0 align 0x4000
PT_LOAD 0x084b8..0x18570 rw- offset 0x4b8 align 0x4000, arquivo 0xb8, zerados 0x10000
mapeamento: 114688 bytes em 0x103120000
  +0x00000..+0x04000 r--
  +0x04000..+0x08000 r-x
  +0x08000..+0x1c000 rw-
W^X: nenhuma região gravável e executável
chamada: aether_bss_fill(3)
retorno: 24576
mapeamentos liberados: 114688 bytes, nenhuma região restante no intervalo
```

### Conteúdo e proteção observados

| Chamada | Esperado | Observado | O que demonstra |
| --- | --- | --- | --- |
| `aether_data_sum` | `50` | `50` | `.data` traz os valores do arquivo. |
| `aether_data_add 2`, `aether_data_add -40` | `42`, `0` | `42`, `0` | `.data` é gravável, e cada processo recomeça do valor do arquivo. |
| `aether_bss_nonzero` | `0` | `0` | As 8192 palavras do BSS começam zeradas, inclusive nas páginas sem conteúdo do arquivo. |
| `aether_bss_fill 3`, `aether_bss_fill -1` | `24576`, `-8192` | `24576`, `-8192` | O BSS é gravável até a última página. |
| `aether_rodata_read` | `23130` | `23130` | `.rodata` é legível. |
| `aether_rodata_write` | Falta de acesso | `SIGBUS`, saída 5 | `r--` recusa escrita. |
| `aether_text_write` | Falta de acesso | `SIGBUS`, saída 5 | `r-x` recusa escrita. |
| `aether_data_execute` | Falta de acesso | `SIGBUS`, saída 5 | `rw-` recusa execução. |

As proteções consultadas ao kernel com `mach_vm_region` coincidem com as pedidas: `r--`, `r-x` e `rw-`. O BSS inteiro fica em `rw-`. As três faltas confirmam essas proteções pelo lado do código convidado, além da consulta.

### Liberação

| Caso | Liberação | Evidência |
| --- | --- | --- |
| Sucesso | `release` desmapeia e confirma com o kernel que o intervalo de 114688 bytes ficou vazio. | Todos os casos com saída 0 em [tests/segments.rs](../tests/segments.rs) |
| Rejeição | Nada é mapeado: a rejeição acontece antes de `mapeamento:`. | `rejects_incompatible_segment_permissions_before_mapping` |
| Falha do host no meio da carga | O `Drop` de `Reservation` desmapeia a reserva parcialmente carregada. | Teste unitário `drop_releases_the_range_after_a_failed_load` |
| Falta do código convidado | O processo filho termina por sinal antes de qualquer `Drop`, e o kernel desfaz o espaço de endereços do processo. O Aether não executa limpeza nesse caso. | Saída 5 nos casos de falta. Limites registrados em [QGK no Aether](../docs/architecture/qgk.md#15-evidências-encontradas-no-código). |

O teste unitário de `Drop` roda em um processo de teste próprio, com uma única thread de teste, porque os demais testes da biblioteca rodam em paralelo e poderiam mapear memória no intervalo liberado. Depois do `Drop`, duas verificações independentes do kernel precisam passar: a consulta por `mach_vm_region` não encontra regiões, e uma alocação Mach em endereço fixo, que falha se qualquer página estiver em uso, ocupa o intervalo inteiro. Com a reserva viva, a mesma alocação falha, o que serve de controle. O teste pai confere que o filho executou exatamente um teste e passou.

### Permissões incompatíveis

Cópias da fixture com `p_flags` alterados são rejeitadas antes do mapeamento, com saída 3:

| Alteração | Diagnóstico |
| --- | --- |
| `PF_X` no `PT_LOAD` `RW` | `segmento gravável e executável viola W^X` |
| Sem `PF_R` no `PT_LOAD` `R E` | `segmento sem leitura` |
| `PF_X` no `PT_GNU_STACK` | `pilha executável (PT_GNU_STACK com PF_X)` |

### Comparação com o código-fonte do Android

Esta comparação vem da leitura do código-fonte do linker e não equivale a um teste diferencial. A execução da mesma fixture num Android de referência depende da [AET-004](004-referencia-android-16k.md) e da [AET-005](005-suite-diferencial.md). Fonte: `ElfReader::LoadSegments` em [linker_phdr.cpp, android-15.0.0_r1](https://android.googlesource.com/platform/bionic/+/refs/tags/android-15.0.0_r1/linker/linker_phdr.cpp).

| Aspecto | Android 15 | Aether |
| --- | --- | --- |
| Parte do arquivo | `mmap` do arquivo a partir da página que contém `p_offset`, com a proteção do segmento | Cópia de `p_filesz` bytes para memória anônima, depois `mprotect` com a proteção final |
| Bytes da página antes de `p_vaddr` | Vêm do arquivo | Zerados |
| Resto da última página do arquivo | Zerado só em segmento `PF_W`. Nos demais, vem do arquivo. | Sempre zerado |
| BSS além das páginas do arquivo | `mmap` anônimo com a proteção do segmento | Mesma reserva anônima, zerada |
| `W+E` | Rejeitado para `targetSdkVersion` ≥ 26. Abaixo disso, só um aviso. | Sempre rejeitado |
| Segmento sem `PF_R` | Nenhuma verificação em `LoadSegments` | Rejeitado |
| `p_filesz > p_memsz` e sobreposição | Nenhuma verificação em `LoadSegments` nem em `ReserveAddressSpace` | Rejeitados |

A [AET-005](005-suite-diferencial.md) executou depois as mesmas fixtures no Android 15 de referência. Os valores de `.data`, BSS e `.rodata`, as regiões `r--`, `r-x` e `rw-` e a liberação coincidiram. As faltas foram `SIGSEGV` com `SEGV_ACCERR`. O segmento sem `PF_R` foi mapeado como `--x` e executou, e o `PT_GNU_STACK` com `PF_X` foi aceito com a pilha mantida em `rw-`. A primeira diferença é uma escolha do recorte. A segunda ficou registrada como divergência ([Q10](../docs/research/registro.md#questões-abertas)).

Pela leitura do código-fonte, os conteúdos de dados e BSS acessados por um programa coincidem. A diferença está nos bytes fora dos limites do segmento dentro da mesma página, que um programa só observa lendo além do próprio segmento. A admissão do Aether é mais estrita por escolha do recorte.

O macOS entrega `SIGBUS` para acessos contra a proteção. O Linux, que é o kernel do Android, entrega `SIGSEGV` com `SEGV_ACCERR`. Quando houver tratamento de sinais do convidado (M02), essa tradução será necessária ([R01](../docs/research/registro.md)).

### Configuração

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), Apple Silicon, página de 16.384 bytes |
| Toolchain | Rust e Cargo 1.100.1. NDK r28c (28.2.13676358), API 35, `-z max-page-size=16384`, `-z norelro` |
| Fixture | `libaether_data.so`, 3344 bytes, SHA-256 `9e03ad35…88e8`, build reproduzível |
| Verificação | Fixtures regeneradas por `build-all.sh`. `cargo fmt --check`, `cargo clippy --all-targets` sem avisos e `cargo test --all-targets` com 60 testes (30 unitários, 7 `cli`, 8 `inspect`, 9 `probe`, 6 `segments`). [Baseline do M00](../docs/engineering/baseline-m00.md) verificada. |

### Limitações

- O RELRO continua rejeitado (`PT_GNU_RELRO`), e as fixtures são linkadas com `-z norelro`. A proteção final após relocação pertence à [AET-007](007-relocacao-e-relro.md), concluída depois desta tarefa.
- Os bytes de preenchimento das páginas diferem do Android, como mostrado acima. Nenhuma fixture depende deles.
- O tratamento de faltas é apenas a contenção no processo filho. O código convidado não pode tratar o sinal.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

A AET-015 ampliou a política para dados da imagem do convidado. As permissões dependem de posse, finalidade e estado do RELRO. [ADR 012](../docs/decisions/decisoes.md#adr-012--proteções-de-dados-e-relro-no-espaço-convidado)
