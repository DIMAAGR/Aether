# AET-002 — Carregar e chamar uma função ARM64 pela CLI

**Estado** — Concluída em 4 de dezembro de 2026.  
**Dependências** — [AET-001](001-fixture-elf-arm64.md).

## Entrega

A CLI em Rust carrega a fixture controlada no macOS ARM64, resolve seu símbolo exportado e chama a função em um processo filho.

## Critérios de conclusão

- [x] Validar formato, segmentos e alinhamento antes de criar mapeamentos.
- [x] Confirmar as proteções finais de memória e W^X durante a prova.
- [x] Executar a função no processo filho e obter pela CLI os dois retornos definidos na fixture.
- [x] Registrar o comando, a configuração do host e os resultados observados.

## Resultado

`aether call <biblioteca.so> <símbolo> [inteiro...]` inicia o próprio executável como runner em processo filho. O filho valida o ELF, mapeia os segmentos, consulta as proteções efetivas, chama a função como `int64_t f(int64_t...)` com até dois argumentos e libera os mapeamentos. O pai repassa o relatório, aplica timeout e informa como o filho terminou.

| Etapa | Implementação |
| --- | --- |
| Validação | [`execution::elf`](../src/subsystems/execution/elf/mod.rs), em Rust seguro, sobre o buffer lido uma única vez. Confere cabeçalho ELF64 AArch64 `ET_DYN`, cada `PT_LOAD` (limites no arquivo, `p_align ≥ 16 KiB`, congruência de offset e endereço, ordem, páginas não compartilhadas, sem W+X) e a seção dinâmica. Rejeita `DT_NEEDED`, inicializadores, relocações, TLS, RELRO, `PT_INTERP`, pilha executável e entradas desconhecidas. O símbolo é resolvido por `DT_GNU_HASH` e precisa ser `STT_FUNC` global, definido e contido em um segmento executável. |
| Mapeamento | [`execution::loader`](../src/subsystems/execution/loader/mod.rs) decide layout e permissões. [O backend macOS](../src/platforms/macos/memory/mod.rs) reserva a extensão com `PROT_NONE`, copia cada segmento com a página em `RW`, aplica a proteção final e invalida o cache de instruções nas páginas `RX`. O tipo `Protection` não tem variante gravável e executável. |
| Verificação | As proteções efetivas são lidas do kernel com `mach_vm_region`. O runner falha se encontrar uma região `W+X`. |
| Supervisão | [`supervisor`](../src/core/app/supervisor.rs): filho com ambiente vazio, stdin nulo, saída limitada a 1 MiB por fluxo e timeout padrão de 10 s. Os códigos de saída distinguem entrada rejeitada (3), falha do host (4), término anormal (5) e timeout (6). |

### Comando e resultados observados

```text
$ cargo build
$ ./target/debug/aether call tests/fixtures/elf-minimal/build/libaether_fixture.so aether_fixture_combine 2 5
arquivo: …/tests/fixtures/elf-minimal/build/libaether_fixture.so (1992 bytes)
ELF: ELF64 AArch64 ET_DYN, SONAME libaether_fixture.so
PT_LOAD 0x00000..0x0026d r-- offset 0x0 align 0x4000
PT_LOAD 0x04270..0x0427c r-x offset 0x270 align 0x4000
PT_LOAD 0x08280..0x08310 rw- offset 0x280 align 0x4000
símbolo: aether_fixture_combine em 0x4270 (12 bytes)
mapeamento: 49152 bytes em 0x104438000
  +0x00000..+0x04000 r--
  +0x04000..+0x08000 r-x
  +0x08000..+0x0c000 rw-
W^X: nenhuma região gravável e executável
chamada: aether_fixture_combine(2, 5)
retorno: 2005
mapeamentos liberados
filho 82705: saída 0
```

| Argumentos | Esperado | Observado |
| --- | --- | --- |
| `2 5` | `2005` | `2005` |
| `5 2` | `5002` | `5002` |
| `-7 42` | `-6958` | `-6958` |

Em verificações manuais, um ELF truncado, um `e_machine` x86-64, o build de 4 KiB da mesma fonte, um Mach-O e um símbolo inexistente foram rejeitados com código 3 e diagnóstico por categoria, sem mapeamento. A cobertura sistemática desses casos e da falha no filho fica com a [AET-003](003-validacao-cli.md).

### Configuração do host

| Item | Valor |
| --- | --- |
| Host | macOS 27.0 (26A428), Apple Silicon, página de 16.384 bytes |
| Toolchain | Rust e Cargo 1.100.1, `aarch64-apple-darwin`, perfil `dev`. Dependência `libc` 0.2.191 |
| Assinatura | Ad-hoc gerada pelo linker (`adhoc,linker-signed`), sem hardened runtime nem entitlements. `MAP_JIT` não foi necessário |
| Fixture | `libaether_fixture.so`, SHA-256 `cc9e37d9…5517`, NDK r28c ([AET-001](001-fixture-elf-arm64.md)) |
| Testes | `cargo test`: 7 testes de unidade (parser e memória) e 6 de integração da CLI em [tests/cli.rs](../tests/cli.rs) |

### Limitações

- A chamada assume a assinatura informada pela CLI. O ELF não descreve tipos, então outra assinatura é responsabilidade de quem escolhe o símbolo.
- As páginas antes do início de cada segmento ficam zeradas. O linker do Android mapeia o arquivo a partir do offset arredondado e expõe ali bytes vizinhos do arquivo. A fixture não depende deles.
- A convenção Darwin arm64 coincide com a AAPCS64 só para a assinatura exercitada. `x18`, argumentos na pilha e variádicos ficam com a [AET-009](009-abi-arm64.md).
- A prova cobre a assinatura ad-hoc local. Hardened runtime e o perfil de distribuição ficam com a [AET-037](037-perfil-runner-macos.md).
- O código executado no filho não está isolado do host além da separação de processos.

[Fronteira de memória](../docs/architecture/arquitetura.md#fronteira-de-memória) · [Decisões arquiteturais](../docs/decisions/decisoes.md)
