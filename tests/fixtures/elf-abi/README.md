# Fixture da fronteira de chamada ARM64

`libaether_abi.so` contém duas funções com o mesmo protótipo. O NDK r28c compila o consumidor C e a pequena rotina assembly que observa o estado. O ELF tem páginas de 16 KiB, dispensa dependências e não usa x18. O verificador fixa o SHA-256 e compara o assembly gerado pelo mesmo Clang para os alvos Android e Darwin.

```c
typedef int64_t (*callback)(int64_t);
int16_t aether_abi_mix(int8_t a, uint16_t b, int64_t c, int64_t d, int64_t e,
                       int64_t f, int64_t g, callback cb, int8_t i, uint16_t j);
```

- `aether_abi_mix` combina todos os argumentos com pesos diferentes e inclui os bits altos de `c`. Chama `cb` uma vez com o resultado de 64 bits. A rotina `checked_callback` salva x19, instala uma sentinela e verifica seu valor na volta. Uma falha produz `-30001`. O caminho normal devolve os 16 bits baixos do retorno do callback.
- `aether_abi_low16` mede o alinhamento de SP na entrada, antes do prólogo. Se estiver alinhado a 16 bytes, lê `j` no segundo slot da pilha e preenche parte dos bits superiores de x0 com dois padrões conhecidos. Só os 16 bits baixos especificam o retorno. Um SP desalinhado produz `-30002`. Esta função não invoca o callback.

```sh
tests/fixtures/elf-abi/build.sh
tests/fixtures/elf-abi/verify.sh
cargo test --test abi
tests/differential/run.sh abi_
```

O manifesto registra os nove argumentos numéricos, o retorno esperado e, quando aplicável, o valor que o callback deve receber. O driver instala o ponteiro do callback localmente em cada processo. O Android chama a função resolvida por `dlsym` usando o protótipo C do NDK. O driver no Mac entra pelo runner Rust e usa a assinatura `Invocation::Mixed`. [Manifesto](../../differential/cases.tsv) · [Prova e limites](../../../tasks/009-abi-arm64.md)
