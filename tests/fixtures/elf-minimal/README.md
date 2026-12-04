# Fixture `elf-minimal` (AET-001)

Biblioteca ELF Android ARM64 própria usada nos casos com argumentos do primeiro marco da [família Aether Probe](../../../docs/engineering/aether-probe.md). Ela exporta uma função pura sem dependências externas, TLS, inicializadores, relocações ou syscalls. [Tarefa AET-001](../../../tasks/001-fixture-elf-arm64.md)

## Contrato

| Item | Valor |
| --- | --- |
| Arquivo | `build/libaether_fixture.so` (gerado, fora do git) |
| SONAME | `libaether_fixture.so` |
| Símbolo exportado | `aether_fixture_combine` · `FUNC GLOBAL DEFAULT` |
| Assinatura C | `int64_t aether_fixture_combine(int64_t a, int64_t b)` |
| ABI | AAPCS64: `a` em `x0`, `b` em `x1`, retorno em `x0` |
| Semântica | `a * 1000 + b` |
| Código gerado | `mov w8, #1000` · `madd x0, x0, x8, x1` · `ret` |

| Argumentos | Retorno esperado | O que exercita |
| --- | --- | --- |
| `(2, 5)` | `2005` | Caso base |
| `(5, 2)` | `5002` | Ordem dos registradores de argumento |
| `(-7, 42)` | `-6958` | Valor negativo em 64 bits |

Os retornos esperados vêm da fonte e da desmontagem e foram conferidos compilando `fixture.c` no host. A execução do ELF no Mac pertence à [AET-002](../../../tasks/002-execucao-elf-minima.md), e a comparação com Android à [AET-005](../../../tasks/005-suite-diferencial.md).

## Build e verificação

```sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./build.sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./verify.sh
```

`build.sh` gera as três bibliotecas desta pasta com o build comum de [`../ndk.sh`](../ndk.sh), que recusa outra revisão do NDK. `verify.sh` aplica [`../verify-elf.sh`](../verify-elf.sh) a cada uma. O verificador confere cabeçalho, segmentos, seção dinâmica, relocações, símbolos e desmontagem com `llvm-readelf` e `llvm-objdump` do NDK e compara o SHA-256 registrado. Para outra biblioteca, use `../verify-elf.sh <lib.so> <símbolo> [sha256]`. [`../build-all.sh`](../build-all.sh) gera e confere todas as fixtures.

| Biblioteca | Fonte | SHA-256 | Papel |
| --- | --- | --- | --- |
| `libaether_fixture.so` | `fixture.c` | `cc9e37d908297713649098d02bd8c30c5f7086dcc3e709a56f3bb0a3ab235517` | Casos com argumentos ([AET-001](../../../tasks/001-fixture-elf-arm64.md), [AET-002](../../../tasks/002-execucao-elf-minima.md)) |
| `libaether_fault.so` | `fault.c` | `72c7dca9193a5d6b8510e9b198f7582941a17ad4a5249aa505ea863e22aef149` | Falha controlada no filho ([AET-003](../../../tasks/003-validacao-cli.md)) |
| `libaether_fixture_4k.so` | `fixture.c` com `-z max-page-size=4096` | `6ff50dd400135a979f1b43f7c17279bfab2d28c52a2f100cc84a570b126b93ba` | ELF exclusivo de 4 KiB. A verificação precisa falhar em `PT_LOAD`, e a CLI o rejeita com diagnóstico de alinhamento |

Opções relevantes do build:

| Opção | Motivo |
| --- | --- |
| `--target=aarch64-linux-android35` | `arm64-v8a`, API do Android 15, referência do contrato de 16 KiB |
| `-nostdlib -ffreestanding` | Sem libc, CRT, `DT_NEEDED` nem inicializadores |
| `-fno-stack-protector` | O canário da Bionic lê TLS |
| `-fvisibility=hidden` + `exports.map` | Um único símbolo exportado |
| `-Wl,-z,max-page-size=16384` | `PT_LOAD` alinhado a 16 KiB |
| `-Wl,-z,norelro` | RELRO fica para a [AET-007](../../../tasks/007-relocacao-e-relro.md). Sem a opção, o lld gera `PT_GNU_RELRO` e `.relro_padding` |
| `-Wl,-z,defs` | Falha no link se houver símbolo indefinido |
| `-ffile-prefix-map` | Build independente do diretório |

## Evidência registrada

Registrado em 4 de dezembro de 2026.

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), `arm64` |
| NDK | r28c, `28.2.13676358`, clang 19.0.1 (Android 13624864, base r530567e) |
| Rust e Cargo | 1.100.1, `stable-aarch64-apple-darwin` via rustup. Compilação e execução de um programa Mach-O de controle verificadas |
| SHA-256 | `cc9e37d908297713649098d02bd8c30c5f7086dcc3e709a56f3bb0a3ab235517` |
| Tamanho | 1.992 bytes |
| Reprodutibilidade | Mesmo hash em builds repetidas e a partir de outro diretório |

Cabeçalho: `ELF64`, little endian, `AArch64`, `ET_DYN`, entrada `0x0`.

```text
Type      Offset   VirtAddr  FileSiz  MemSiz   Flg  Align
PHDR      0x000040 0x000040  0x000188 0x000188 R    0x8
LOAD      0x000000 0x000000  0x00026d 0x00026d R    0x4000
LOAD      0x000270 0x004270  0x00000c 0x00000c R E  0x4000
LOAD      0x000280 0x008280  0x000090 0x000090 RW   0x4000
DYNAMIC   0x000280 0x008280  0x000090 0x000090 RW   0x8
GNU_STACK 0x000000 0x000000  0x000000 0x000000 RW   0x0
NOTE      0x0001c8 0x0001c8  0x000024 0x000024 R    0x4
```

- Três `PT_LOAD` com `p_align` 16 KiB e `p_offset ≡ p_vaddr (mod 16384)`. Nenhum segmento é gravável e executável.
- `.dynamic`: `SONAME`, `FLAGS BIND_NOW`, `FLAGS_1 NOW`, `SYMTAB`, `SYMENT`, `STRTAB`, `STRSZ`, `GNU_HASH`. Sem `DT_NEEDED`, `DT_INIT*`, `DT_FINI*` ou `DT_PREINIT_ARRAY`.
- Sem `PT_TLS`, `PT_INTERP`, `PT_GNU_RELRO` e seções de relocação. Sem `svc`, `hvc` ou `smc` na desmontagem.
- O segmento RW contém apenas `.dynamic`, com `FileSiz` igual a `MemSiz` (sem BSS).

Para o carregador da AET-002: os offsets dos segmentos não são múltiplos de 16 KiB. O lld empacota o arquivo e mantém apenas a congruência, então o mapeamento começa no offset arredondado para baixo, e páginas vizinhas do arquivo aparecem em mais de um segmento.

## Fixture de falha controlada

O mesmo `build.sh` gera `build/libaether_fault.so` a partir de `fault.c`, sem script de versão: a visibilidade oculta por padrão deixa só `aether_fixture_trap` exportado. A função `int64_t aether_fixture_trap(void)` dispara um trap ARM64 (`brk`) no processo filho. A CLI reporta `SIGTRAP` e sai com código 5. A biblioteca passa nos mesmos critérios de admissão da fixture principal, com o SHA-256 registrado acima. [AET-003](../../../tasks/003-validacao-cli.md)
