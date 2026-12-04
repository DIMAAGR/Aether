# AET-065 — Executar o Native Probe com retorno 42

**Estado** — Planejada.

**Dependências** — [AET-002](002-execucao-elf-minima.md) e [AET-003](003-validacao-cli.md).

## Entrega

Uma fixture ELF Android ARM64 de 16 KiB com `int aether_probe(void)`, sem dependências externas. Ela complementa os casos da biblioteca com argumentos usada na AET-002.

## Critérios de conclusão

- [ ] Registrar fonte, comando de build NDK, hash, símbolo e verificação dos segmentos do ELF.
- [ ] Executar as instruções desse ELF no runner e registrar o retorno `42`, o hash carregado e a liberação dos recursos.
- [ ] Executar pelo mesmo caminho um segundo build controlado da mesma assinatura que retorne outro valor e conferir o resultado correspondente.

[Native Probe](../docs/engineering/aether-probe.md#native-probe)
