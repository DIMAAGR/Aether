# AET-025 — Provar a primeira chamada JNI

**Estado** — Concluída em 7 dez. 2026.

**Dependências** — [AET-023](023-dex-interpretado.md), [AET-009](009-abi-arm64.md).

## Entrega

Executar uma chamada JNI da fixture DEX para uma biblioteca ARM64 de teste.

## Critérios de conclusão

- [x] Comparar retorno, erro de resolução e ciclo de vida de referências no mesmo caso.
- [x] Verificar o caminho de class loader e callback quando exigido pela fixture.

[Referência de escopo](../docs/research/art.md#ordem-das-provas)

## Evidência

O Aether e o Android 15 ARM64 de 16 KiB executaram a APEX 0004 interpretada com SemiSpace e o mesmo DEX (`cccb8d8686368990411b1f7fe7161a71c40bd5dc4e8e9efd0df6291c315af556`) e ELF (`fc32833e9c05e81cb9368e7ad4585c4a47a6938a90056f1a990b9ca2c9efa2d3`). O carregador de classes abriu o ELF em namespace isolado. O ART resolveu os dois símbolos JNI exportados. O símbolo ausente resultou em `UnsatisfiedLinkError`. A fixture chamou Java de volta e recebeu 22 e −2, testou identidade com uma referência local e promoveu, distinguiu e liberou a referência global em chamadas separadas. Os dois processos saíram com 0.

A primeira execução no Mac chegou ao `fstatfs` do Bionic e parou por falta de metadados. A prova final publicou os bytes de `statfs` coletados no mesmo caminho no Android de referência, pelo mecanismo existente de snapshot. A admissão do ELF ficou limitada ao hash auditado, com `PT_LOAD` RX verificado, páginas de 16 KiB e RELRO. Escopo desta entrega é JNI síncrono nesta fixture, sem cobertura de threads nativas anexadas ou `RegisterNatives`. [Prova](../tests/differential/managed-probes.py) · [Evidências e erros](evidencias/023-025-managed.tsv)
