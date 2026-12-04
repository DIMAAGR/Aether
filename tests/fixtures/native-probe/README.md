# Fixture `native-probe` (AET-065)

Primeira fixture do [Native Probe](../../../docs/engineering/aether-probe.md#native-probe). Uma biblioteca ELF Android ARM64 de 16 KiB exporta `int aether_probe(void)`, que devolve uma constante definida no build. O build principal devolve `42`. O build de controle usa a mesma fonte e devolve `7`, para ligar o retorno observado ao binário carregado. [Tarefa AET-065](../../../tasks/065-native-probe-42.md)

## Contrato

| Item | Valor |
| --- | --- |
| Símbolo exportado | `aether_probe` · `FUNC GLOBAL DEFAULT` |
| Assinatura C | `int aether_probe(void)` (`int32_t`) |
| ABI | AAPCS64: sem argumentos, retorno em `w0`. Os bits altos de `x0` não fazem parte do contrato |
| Dependências | Nenhuma: sem libc, CRT, TLS, inicializadores, relocações ou syscalls |

| Biblioteca | Build | Retorno | Código gerado | Tamanho | SHA-256 |
| --- | --- | --- | --- | --- | --- |
| `libprobe.so` | `-DAETHER_PROBE_RESULT=42` | `42` | `mov w0, #42` · `ret` | 1.960 bytes | `b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20` |
| `libprobe_control.so` | `-DAETHER_PROBE_RESULT=7` | `7` | `mov w0, #7` · `ret` | 1.968 bytes | `bb125e4c6f0e96f5b44e538abce60470a6e3a3ad405561d6292211ae54e800b8` |

`libprobe.so` tem o nome e o SONAME que a [AET-066](../../../tasks/066-native-probe-apk.md) usa em `lib/arm64-v8a/libprobe.so`. O APK precisa conter exatamente este arquivo, com o mesmo hash. A fonte exige `AETHER_PROBE_RESULT`, então um build sem valor explícito falha na compilação.

## Build e verificação

```sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./build.sh
ANDROID_NDK_HOME=~/Library/Android/sdk/ndk/28.2.13676358 ./verify.sh
cargo run -- probe tests/fixtures/native-probe/build/libprobe.so
```

O build usa as mesmas opções de [`elf-minimal`](../elf-minimal/README.md#build-e-verificação), definidas em [`../ndk.sh`](../ndk.sh), com NDK r28c e `--target=aarch64-linux-android35`. Builds repetidas produzem os mesmos hashes. `verify.sh` aplica [`../verify-elf.sh`](../verify-elf.sh) às duas bibliotecas.

```text
Type      Offset   VirtAddr  FileSiz  MemSiz   Flg  Align      (libprobe.so)
LOAD      0x000000 0x000000  0x00025a 0x00025a R    0x4000
LOAD      0x00025c 0x00425c  0x000008 0x000008 R E  0x4000
LOAD      0x000268 0x008268  0x000090 0x000090 RW   0x4000
```
