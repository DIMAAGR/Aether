# AET-001 — Preparar a fixture ELF e a referência

**Estado** — Em andamento. Falta registrar a versão do Rust, que não está instalado no host de referência.  
**Dependências** — Nenhuma.

## Entrega

Uma biblioteca de teste própria, produzida pelo Android NDK para `arm64-v8a`, com uma função exportada de assinatura fixa e retorno determinístico. Registrar as ferramentas e as condições do Android usado como referência.

## Critérios de conclusão

- [ ] Registrar versões de Rust, NDK e macOS e um comando de build reproduzível para a fixture. NDK r28c e macOS 27.0 registrados, e o build é reproduzível. Rust pendente.
- [x] Conferir que o binário é ELF64 AArch64 `ET_DYN`, com segmentos `PT_LOAD` compatíveis com 16 KiB e sem dependências externas, TLS, inicializadores ou syscalls.
- [x] Registrar o símbolo exportado e o retorno esperado para pelo menos dois pares de argumentos.

## Resultado parcial

A fixture fica em [tests/fixtures/elf-minimal](../tests/fixtures/elf-minimal/README.md). `build.sh` gera `libaether_fixture.so` com o NDK r28c para `aarch64-linux-android35` e `verify.sh` confere os critérios com as ferramentas do NDK. Builds repetidas, inclusive a partir de outro diretório, produzem o SHA-256 `cc9e37d9…5517`.

- **Formato.** ELF64 AArch64 `ET_DYN`, três `PT_LOAD` com alinhamento de 16 KiB e offset congruente ao endereço, sem segmento W+E. Sem `DT_NEEDED`, `PT_TLS`, inicializadores, relocações ou instruções `svc`. RELRO foi desativado para ficar com a [AET-007](007-relocacao-e-relro.md).
- **Símbolo.** `aether_fixture_combine(int64_t a, int64_t b)` retorna `a * 1000 + b`. Retornos esperados: `(2, 5) → 2005`, `(5, 2) → 5002` e `(-7, 42) → -6958`.
- **Verificação negativa.** Uma build da mesma fonte com páginas de 4 KiB é rejeitada por `verify.sh`.

[Evidência completa](../tests/fixtures/elf-minimal/README.md#evidência-registrada) · [Recorte de páginas e critérios de admissão](../docs/research/viabilidade.md#android-15-arm64-com-páginas-de-16-kib)
