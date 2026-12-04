# Fixtures `elf-reloc` (AET-007)

Bibliotecas ELF Android ARM64 próprias para relocações relativas e RELRO. Elas continuam sem dependências, TLS, inicializadores ou syscalls. [Tarefa AET-007](../../../tasks/007-relocacao-e-relro.md)

## `libaether_reloc.so`

Ponteiros inicializados com endereços da própria biblioteca. Como os alvos são locais, o linker emite só `R_AARCH64_RELATIVE` em `DT_RELA` (com `DT_RELACOUNT` e `BIND_NOW`), sem resolução de símbolos. Esse é o padrão do NDK r28c para a API 35: não há RELR nem relocações empacotadas do Android.

| PT_LOAD | Endereços | Conteúdo |
| --- | --- | --- |
| `R` | `0x0..0x467` | Cabeçalhos, tabelas dinâmicas, `.rela.dyn` e `.rodata` (`greeting = "aether"`) |
| `R E` | `0x4468..0x4544` | `.text` |
| `RW` | `0x8548..0x9000` | `.data.rel.ro`, `.dynamic`, `.got` e preenchimento: coberto por `PT_GNU_RELRO` |
| `RW` | `0xc640..0xc650` | `.data` (`mutable_ptr`, `counter = 40`) |

O lld coloca o RELRO num `PT_LOAD` próprio. Com páginas de 16 KiB, as páginas `0x8000..0xc000` ficam somente leitura depois da relocação, e o `.data` fica em outra página, que continua gravável.

| Destino | Addend | Conteúdo |
| --- | --- | --- |
| `0x8548` | `0x453c` | `operations[0] = add_one` |
| `0x8550` | `0x4534` | `operations[1] = twice` |
| `0x8558` | `0x460` | `text = greeting` |
| `0x8560` | `0xc648` | `counter_ptr = &counter` |
| `0x8638` | `0x0` | Entrada do GOT para `__ehdr_start` |
| `0xc640` | `0xc648` | `mutable_ptr = &counter`, em `.data` |

| Símbolo | Assinatura | Resultado esperado |
| --- | --- | --- |
| `aether_reloc_apply` | `int64_t (int64_t i, int64_t v)` | `v + 1` para `i = 0`, `v * 2` para `i = 1`, pela tabela relocada |
| `aether_reloc_offset` | `int64_t (int64_t i)` | Ponteiro relocado menos a base de carga: `0x453c` (17724) e `0x4534` (17716), iguais aos addends |
| `aether_reloc_string` | `int64_t (void)` | `633`: soma dos bytes de `"aether"` por um ponteiro relocado |
| `aether_reloc_data` | `int64_t (void)` | `80`: `counter` lido pelo ponteiro em RELRO e pelo de `.data` |
| `aether_reloc_data_write` | `int64_t (int64_t v)` | `v`: escrita em `.data` depois do RELRO |
| `aether_relro_write` | `int64_t (void)` | Falta de acesso: escrita na tabela protegida por RELRO |

As leituras passam por `volatile`, para que o compilador não troque o valor relocado por uma constante.

## `libaether_reloc_abs.so`

Um ponteiro para uma função exportada (`aether_abs_target`). O símbolo pode ser interposto, então o linker emite `R_AARCH64_ABS64` em `0x8300`, uma relocação simbólica. A AET-007 recusava esta biblioteca. Na [AET-008](../../../tasks/008-importacao-elf.md), a mesma fixture resolve a definição local e retorna 7 com argumento 4 nos dois ambientes.

## Build e verificação

```sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./build.sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./verify.sh
```

| Artefato | SHA-256 |
| --- | --- |
| `build/libaether_reloc.so` (3864 bytes) | `145ef35aadd4937b3013b68b05c58e706275e58f091b08d8b89bbb571175e07f` |
| `build/libaether_reloc_abs.so` (2496 bytes) | `a1c815ca0813fb84ed733a30487f31ae8f3bbb4bad1746426cf85daa2ba0b2d1` |

As duas são linkadas com `-z relro`; as demais fixtures continuam com `-z norelro`. O `verify.sh` aplica os critérios comuns com `ELF_RELOCATIONS=relative`, que exige só `R_AARCH64_RELATIVE`. Ele também confere o layout do RELRO, a relocação simbólica da segunda biblioteca e os dois hashes. O build é reproduzível.
