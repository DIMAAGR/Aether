# Fixture `elf-data` (AET-006)

Biblioteca ELF Android ARM64 própria com dados inicializados, BSS, dados somente leitura e código, usada para verificar a inicialização da memória e a proteção efetiva de cada segmento. Ela continua sem dependências, TLS, inicializadores, relocações ou syscalls: todo acesso a dados é estático e relativo ao PC. [Tarefa AET-006](../../../tasks/006-segmentos-e-protecoes.md)

## Layout

| PT_LOAD | Endereços | `p_filesz` | `p_memsz` | Conteúdo |
| --- | --- | --- | --- | --- |
| `R` | `0x0..0x3c0` | `0x3c0` | `0x3c0` | Cabeçalhos, tabelas dinâmicas e `.rodata` (`constant = 0x5a5a`) |
| `R E` | `0x43c0..0x44b4` | `0xf4` | `0xf4` | `.text` |
| `RW` | `0x84b8..0x18570` | `0xb8` | `0x100b8` | `.data` (`counter = 40`, `table = {1, 2, 3, 4}`), `.dynamic` e `.bss` de 64 KiB |

O BSS ocupa quatro páginas de 16 KiB além da página que contém o fim do arquivo. Isso exercita páginas sem nenhum byte vindo do arquivo.

## Funções exportadas

| Símbolo | Assinatura | Resultado esperado |
| --- | --- | --- |
| `aether_data_sum` | `int64_t (void)` | `50`: valores iniciais de `.data` |
| `aether_data_add` | `int64_t (int64_t n)` | `40 + n`: escrita e releitura em `.data` |
| `aether_bss_nonzero` | `int64_t (void)` | `0`: palavras não nulas no BSS antes de qualquer escrita |
| `aether_bss_fill` | `int64_t (int64_t v)` | `v * 8192`: escrita em todo o BSS e soma relida |
| `aether_rodata_read` | `int64_t (void)` | `23130` (`0x5a5a`) |
| `aether_rodata_write` | `int64_t (void)` | Falta de acesso: escrita em `r--` |
| `aether_text_write` | `int64_t (void)` | Falta de acesso: escrita em `r-x` |
| `aether_data_execute` | `int64_t (void)` | Falta de acesso: execução em `rw-` |

## Build e verificação

```sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./build.sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./verify.sh
```

| Artefato | SHA-256 |
| --- | --- |
| `build/libaether_data.so` (3344 bytes) | `9e03ad35208bd6f94e2fc2287794686d8051f9aa93a1cc712917f780fc1288e8` |

O `verify.sh` aplica os critérios de admissão comuns ([verify-elf.sh](../verify-elf.sh)), confere os oito símbolos exportados e o hash, e verifica o layout: três `PT_LOAD` (`R`, `R E` e `RW`), BSS apenas no `RW` e ocupando páginas além do arquivo. O build é reproduzível com o NDK r28c (`-ffile-prefix-map`, `--build-id=sha1`).
