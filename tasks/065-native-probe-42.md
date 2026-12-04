# AET-065 — Executar o Native Probe com retorno 42

**Estado** — Concluída em 4 de dezembro de 2026.

**Dependências** — [AET-002](002-execucao-elf-minima.md) e [AET-003](003-validacao-cli.md).

## Entrega

Uma fixture ELF Android ARM64 de 16 KiB com `int aether_probe(void)`, sem dependências externas. Ela complementa os casos da biblioteca com argumentos usada na AET-002.

## Critérios de conclusão

- [x] Registrar fonte, comando de build NDK, hash, símbolo e verificação dos segmentos do ELF.
- [x] Executar as instruções desse ELF no runner e registrar o retorno `42`, o hash carregado e a liberação dos recursos.
- [x] Executar pelo mesmo caminho um segundo build controlado da mesma assinatura que retorne outro valor e conferir o resultado correspondente.

## Resultado

A fixture fica em [tests/fixtures/native-probe](../tests/fixtures/native-probe/README.md). A mesma fonte gera `libprobe.so`, com retorno `42`, e `libprobe_control.so`, com retorno `7`. O valor é definido por `-DAETHER_PROBE_RESULT` no build. Os dois passam pela verificação de admissão com as ferramentas do NDK: ELF64 AArch64 `ET_DYN`, três `PT_LOAD` de 16 KiB sem W+E, sem dependências, TLS, inicializadores, relocações ou syscalls, e `aether_probe` como único símbolo exportado.

A CLI ganhou `aether probe <biblioteca.so>`, que chama `int32_t aether_probe(void)` pelo mesmo runner de `aether call`. O retorno de 32 bits é lido de `w0`. O relatório agora inclui, para os dois comandos:

- o SHA-256 dos bytes lidos uma única vez, que são os mesmos validados e copiados para os mapeamentos;
- a assinatura usada na chamada;
- a liberação explícita dos mapeamentos, seguida de uma consulta `mach_vm_region` que confirma que nenhuma região restou no intervalo.

```text
$ ./target/debug/aether probe tests/fixtures/native-probe/build/libprobe.so
arquivo: …/tests/fixtures/native-probe/build/libprobe.so (1960 bytes)
sha256: b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20
ELF: ELF64 AArch64 ET_DYN, SONAME libprobe.so
PT_LOAD 0x00000..0x0025a r-- offset 0x0 align 0x4000
PT_LOAD 0x0425c..0x04264 r-x offset 0x25c align 0x4000
PT_LOAD 0x08268..0x082f8 rw- offset 0x268 align 0x4000
símbolo: aether_probe em 0x425c (8 bytes)
assinatura: int32_t aether_probe(void)
mapeamento: 49152 bytes em 0x1041f4000
  +0x00000..+0x04000 r--
  +0x04000..+0x08000 r-x
  +0x08000..+0x0c000 rw-
W^X: nenhuma região gravável e executável
chamada: aether_probe()
retorno: 42
mapeamentos liberados: 49152 bytes, nenhuma região restante no intervalo
filho 87492: saída 0
```

| Biblioteca | SHA-256 relatado pelo runner | Esperado | Observado |
| --- | --- | --- | --- |
| `libprobe.so` | `b3e0f52e…df20` | `42` | `42` |
| `libprobe_control.so` | `bb125e4c…00b8` | `7` | `7` |

O hash relatado coincide com o do arquivo em cada execução, e os dois builds produzem hashes e retornos distintos pelo mesmo caminho. Os testes em [tests/probe.rs](../tests/probe.rs) conferem isso a cada execução, calculando o SHA-256 do arquivo de forma independente. Eles também cobrem uma biblioteca sem `aether_probe`, que é rejeitada com código 3, e o uso incorreto do comando.

### Configuração

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), Apple Silicon, página de 16.384 bytes |
| Toolchain | Rust e Cargo 1.100.1, perfil `dev`. Dependências `libc` 0.2.191 e `sha2` 0.11.0 |
| NDK | r28c (`28.2.13676358`), `aarch64-linux-android35` |
| Assinatura do executável | Ad-hoc gerada pelo linker, sem hardened runtime |
| Verificação | `cargo fmt --check`, `cargo clippy --all-targets` sem avisos e `cargo test --all-targets` com 20 testes. Os testes regeneram as fixtures por `tests/fixtures/build-all.sh` quando o diretório `build/` não existe |

### Mudanças de apoio

- [`tests/fixtures/ndk.sh`](../tests/fixtures/ndk.sh) concentra a verificação do NDK e as opções de build, e [`verify-elf.sh`](../tests/fixtures/verify-elf.sh) generaliza o verificador. Os hashes das fixtures da AET-001 e da AET-003 não mudaram.
- `elf-minimal` passou a gerar `libaether_fixture_4k.so`, linkado de fato com páginas de 4 KiB. Ele substitui a cópia com `p_align` alterado no teste de rejeição. O hash de `libaether_fault.so` foi registrado.
- Os testes de integração compartilham utilitários em [tests/common](../tests/common/mod.rs).

### Limitações

- A prova liga o retorno ao binário pelo hash e pelo build de controle. A comparação com o Android de referência fica com a [AET-005](005-suite-diferencial.md).
- A confirmação da liberação consulta o intervalo logo após o `munmap`. Ela vale para o runner, que tem uma única thread. Em um processo com outras threads mapeando memória, o mesmo intervalo poderia ser reaproveitado entre as duas operações.

[Native Probe](../docs/engineering/aether-probe.md#native-probe)
