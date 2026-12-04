# AET-007 — Validar relocações relativas e RELRO

**Estado** — Concluída em 4 de dezembro de 2026.  
**Dependências** — [AET-006](006-segmentos-e-protecoes.md).

## Entrega

Adicionar à prova um caso de relocação relativa e um segmento sujeito a RELRO.

## Critérios de conclusão

- [x] Demonstrar o endereço resolvido esperado e a proteção final aplicável.
- [x] Verificar diagnóstico para tipo de relocação fora do recorte e destino inválido.

## Resultado

O Aether admite relocações `R_AARCH64_RELATIVE` em `DT_RELA` e um `PT_GNU_RELRO`. A fixture [`elf-reloc`](../tests/fixtures/elf-reloc/README.md) é compilada pelo NDK r28c com `-z relro`, no padrão do NDK para a API 35. Ela tem seis relocações relativas: cinco em páginas cobertas pelo RELRO e uma em `.data`.

```text
$ aether call tests/fixtures/elf-reloc/build/libaether_reloc.so aether_reloc_offset 0
PT_LOAD 0x08540..0x09000 rw- offset 0x540 align 0x4000, arquivo 0xf8, zerados 0x9c8
PT_LOAD 0x0c638..0x0c648 rw- offset 0x638 align 0x4000
PT_GNU_RELRO 0x08540..0x09000, páginas 0x08000..0x0c000
relocações: 6 R_AARCH64_RELATIVE
mapeamento: 65536 bytes em 0x104e40000
  +0x08540 = base + 0x4538 = 0x104e44538
  +0x08548 = base + 0x4530 = 0x104e44530
  +0x08550 = base + 0x460 = 0x104e40460
  +0x08558 = base + 0xc640 = 0x104e4c640
  +0x08630 = base + 0x0 = 0x104e40000
  +0x0c638 = base + 0xc640 = 0x104e4c640
RELRO: +0x08000..+0x0c000 rw- durante a relocação, r-- depois
  +0x00000..+0x04000 r--
  +0x04000..+0x08000 r-x
  +0x08000..+0x0c000 r--
  +0x0c000..+0x10000 rw-
W^X: nenhuma região gravável e executável
chamada: aether_reloc_offset(0)
retorno: 17720
mapeamentos liberados: 65536 bytes, nenhuma região restante no intervalo
```

### Endereço resolvido e proteção final

| Chamada | Esperado | Observado | O que demonstra |
| --- | --- | --- | --- |
| `aether_reloc_offset 0` e `1` | `0x4538` e `0x4530` | `17720` e `17712` | O ponteiro relocado, lido pelo código convidado, menos a base de carga é o addend da relocação. |
| `aether_reloc_apply 0 5` e `1 5` | `6` e `10` | `6` e `10` | Os ponteiros de função relocados chamam `add_one` e `twice`. |
| `aether_reloc_string` | `633` | `633` | Ponteiro relocado para `.rodata`. |
| `aether_reloc_data` | `80` | `80` | Ponteiros relocados, em RELRO e em `.data`, para `counter`. |
| `aether_reloc_data_write 7` | `7` | `7` | `.data` continua gravável depois do RELRO, e os dois ponteiros apontam para o mesmo `counter`. |
| `aether_relro_write` | Falta de acesso | `SIGBUS`, saída 5 | A tabela protegida pelo RELRO recusa escrita, confirmando a proteção final pelo lado do convidado. |

As proteções efetivas foram consultadas ao kernel com `mach_vm_region` depois da relocação. As páginas `0x8000..0xc000` estão `r--`, e a página de `.data` continua `rw-`.

### Permissões temporárias e finais

| Etapa | Páginas do RELRO | Demais páginas | W^X |
| --- | --- | --- | --- |
| Carga de cada segmento | `RW` para copiar o arquivo e, em seguida, a proteção do ELF, que também é `RW` | `RW` só durante a cópia, depois a proteção do ELF (`R`, `RX` ou `RW`) | Nenhuma página gravável e executável |
| Relocação | `RW` (temporária) | Sem mudança. Escrita só em páginas `RW`. | Mantido |
| Depois do RELRO | `R` (final) | Sem mudança | Mantido |

A `Reservation` registra a proteção atual de cada intervalo carregado. Ela só escreve em páginas `RW` e só muda a proteção de `RW` para somente leitura. Nenhuma operação acrescenta escrita ou execução a uma página carregada. A escrita das relocações não precisa tornar gravável nenhuma página executável.

### Admissão

Tudo é validado na leitura do ELF, antes de qualquer mapeamento:

- tipo `R_AARCH64_RELATIVE` e símbolo 0;
- destino alinhado a 8 bytes, com a palavra inteira num `PT_LOAD` gravável, sem overflow de endereço;
- addend dentro da imagem;
- `DT_RELAENT` igual a 24, `DT_RELASZ` múltiplo de 24 e tabela dentro dos bytes de arquivo de um `PT_LOAD`;
- no máximo 65536 relocações;
- um único `PT_GNU_RELRO`, não vazio, dentro de um `PT_LOAD` gravável.

`DT_REL`, relocações de PLT, `DT_RELR` e relocações empacotadas do Android continuam fora do recorte, com diagnóstico próprio.

| Caso (mutação da fixture real) | Diagnóstico |
| --- | --- |
| Destino em `.text` | `formato: destino de relocação 0x4470 em PT_LOAD sem escrita (r-x)` |
| Destino fora dos segmentos, no fim de um segmento ou com overflow | `destino de relocação … fora dos PT_LOAD` ou `… inválido` |
| Destino desalinhado | `destino de relocação 0x8541 não alinhado a 8 bytes` |
| Addend fora da imagem | `relocação em 0x8540: addend 0x100000000 fora da imagem` |
| `R_AARCH64_ABS64`, tipo desconhecido e `RELATIVE` com símbolo | `fora do recorte: relocação R_AARCH64_ABS64 (tipo 257) …`, `relocação desconhecida (tipo 32767) …` e `… referencia o símbolo 1` |
| `DT_RELAENT`, `DT_RELASZ` e tabela fora do arquivo | `DT_RELAENT diferente de 24`, `DT_RELASZ não é múltiplo de 24` e `tabela DT_RELA fora dos bytes de arquivo de um PT_LOAD` |
| RELRO sobre `.text` ou além do segmento | `PT_GNU_RELRO … fora de um PT_LOAD gravável` |
| Biblioteca real com relocação simbólica (`libaether_reloc_abs.so`) | `fora do recorte: relocação R_AARCH64_ABS64 (tipo 257) em 0x8300` |

Todos terminam com saída 3, sem a linha `mapeamento:`. Os testes estão em [tests/relocations.rs](../tests/relocations.rs).

### Liberação em falhas parciais

A validação completa antes do mapeamento impede que uma entrada malformada falhe no meio da carga. Restam as falhas do host. Se a escrita de uma relocação ou a proteção do RELRO falhar, `LoadedImage::load` devolve o erro antes de existir uma imagem carregada, e o `Drop` da `Reservation` libera o intervalo inteiro. O teste unitário `drop_releases_the_range_after_a_failed_relocation` reproduz uma escrita recusada com a imagem carregada e parcialmente relocada. Ele confirma a liberação pelo kernel num processo de teste próprio, como o teste da AET-006.

### Comparação com o código-fonte do Android

Fonte: [linker_phdr.cpp](https://android.googlesource.com/platform/bionic/+/refs/tags/android-15.0.0_r1/linker/linker_phdr.cpp), [linker_relocate.cpp](https://android.googlesource.com/platform/bionic/+/refs/tags/android-15.0.0_r1/linker/linker_relocate.cpp) e [linker.cpp](https://android.googlesource.com/platform/bionic/+/refs/tags/android-15.0.0_r1/linker/linker.cpp), em android-15.0.0_r1. Esta comparação vem da leitura do código e não é um teste diferencial.

| Aspecto | Android 15 | Aether |
| --- | --- | --- |
| Valor de `R_AARCH64_RELATIVE` em RELA | `load_bias + r_addend` | Base de carga + addend |
| Destino da relocação | Nenhuma verificação de limites | Palavra alinhada inteira num `PT_LOAD` gravável |
| Addend | Sem verificação | Dentro da imagem |
| `DT_RELAENT` diferente de 24 | `invalid DT_RELAENT` | Rejeitado |
| `DT_RELACOUNT` | Ignorado | Ignorado |
| `DT_REL` em 64 bits | `unsupported DT_REL` | Fora do recorte |
| Tipo desconhecido | `unknown reloc type` | Fora do recorte |
| Ordem | `relocate()` e depois `protect_relro()` | Relocação e depois RELRO |
| Páginas do RELRO | `page_start(p_vaddr)..page_end(p_vaddr + p_memsz)`, `PROT_READ`, todas as páginas tocadas. Estende até o fim do `PT_LOAD` de mesmo `p_vaddr` quando o RELRO o cobre inteiro. | Mesmas páginas, todas as tocadas. A extensão não muda nada nos casos admitidos, porque o RELRO precisa caber no `PT_LOAD`. |
| RELRO fora de um segmento gravável | Sem verificação | Rejeitado |

### Comparação diferencial

A [suíte diferencial](../tests/differential/README.md) ganhou 13 casos da AET-007, executados no [Android de referência](004-referencia-android-16k.md) com o mesmo SHA-256. O resultado está em [`resultados/aet-007-android15-16k.json`](../tests/differential/resultados/aet-007-android15-16k.json).

| Casos | Classificação | Observado |
| --- | --- | --- |
| `reloc_apply_0`, `reloc_apply_1`, `reloc_offset_0`, `reloc_offset_1`, `reloc_string`, `reloc_data`, `reloc_data_write` | Equivalentes | Mesmos retornos, mesmas regiões (`r--`, `r-x`, `r--` no RELRO, `rw-` em `.data`) e mesma liberação |
| `reloc_type_unknown`, `reloc_relaent` | Equivalentes | Os dois recusam (`unknown reloc type 32767` e `invalid DT_RELAENT: 16` no Android) |
| `relro_write` | Conhecida (R01) | `SIGBUS` no Aether e `SIGSEGV`/`SEGV_ACCERR` em `+0x8540` no Android |
| `reloc_target_text` | Conhecida (AET-007) | O Android escreve no `.text` sem verificar e morre com `SIGSEGV` dentro do `dlopen`. O Aether recusa antes de mapear. |
| `relro_in_text` | Conhecida (AET-007) | O Android aplica o RELRO sobre o código, que fica `r--`, e a chamada falha com `SIGSEGV`. O Aether recusa. |
| `reloc_abs` | Conhecida (AET-008) | O Android resolve o símbolo e devolve `7`. Resolver símbolos fica para a AET-008. |

A suíte inteira tem agora 37 casos: 27 equivalentes, 8 diferenças conhecidas, 1 divergência (a do `PT_GNU_STACK`, da AET-005) e 1 não executado.

### Configuração

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), Apple Silicon, página de 16.384 bytes |
| Toolchain | Rust 1.100.1. NDK r28c (28.2.13676358), API 35, `-z max-page-size=16384`, `-z relro` |
| Fixtures | `libaether_reloc.so` (`59652242…75b5`) e `libaether_reloc_abs.so` (`a1c815ca…b2d1`), builds reproduzíveis |
| Verificação | Fixtures regeneradas por `build-all.sh`, com os hashes do M00 e da AET-006 inalterados. `cargo fmt --check` e `cargo clippy --all-targets` sem avisos. `cargo test --all-targets` com 71 testes: 34 unitários, 7 `cli`, 8 `inspect`, 9 `probe`, 7 `relocations` e 6 `segments`. Suíte diferencial com todos os casos na classificação esperada. [Baseline do M00](../docs/engineering/baseline-m00.md) verificada. |

### Limitações

- Só relocações relativas. Relocações simbólicas, PLT, RELR e relocações empacotadas do Android ficam para tarefas que precisarem delas, começando pela [AET-008](008-importacao-elf.md).
- A validação de destino e addend é mais estrita que a do Android, como os casos diferenciais mostram.
- O RELRO de um `PT_LOAD` que tenha dados fora do RELRO na mesma página seria protegido inteiro, como no Android. As fixtures não têm esse layout.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
