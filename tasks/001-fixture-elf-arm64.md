# AET-001 — Preparar a fixture ELF e a referência

**Estado** — Planejada.  
**Dependências** — Nenhuma.

## Entrega

Uma biblioteca de teste própria, produzida pelo Android NDK para `arm64-v8a`, com uma função exportada de assinatura fixa e retorno determinístico. Registrar as ferramentas e as condições do Android usado como referência.

## Critérios de conclusão

- [ ] Registrar versões de Rust, NDK e macOS e um comando de build reproduzível para a fixture.
- [ ] Conferir que o binário é ELF64 AArch64 `ET_DYN`, com segmentos `PT_LOAD` compatíveis com 16 KiB e sem dependências externas, TLS, inicializadores ou syscalls.
- [ ] Registrar o símbolo exportado e o retorno esperado para pelo menos dois pares de argumentos.

[Recorte de páginas e critérios de admissão](../docs/research/viabilidade.md#android-15-arm64-com-páginas-de-16-kib)
