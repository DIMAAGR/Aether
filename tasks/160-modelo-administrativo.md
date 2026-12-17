# AET-160 — Compartilhar o modelo administrativo entre TUI e Studio

**Em andamento** · Interfaces administrativas · Independente do Pós-M06 · [ADR 090](../docs/decisions/decisoes.md#adr-090--modelo-administrativo-compartilhado)

## Critérios de aceite

- Um único leitor para sessões, lotes, quadro, séries, documentos, logs e uso de processos, sem dependência do runtime.
- Coleta por eventos de arquivo, com identidade do arquivo observada e sem timer em repouso.
- PID só é medido quando a hora de início confere com a publicada. PID reaproveitado é recusado.
- Estado de aplicativo, gate e teste deriva de evidência. Ausência não vira zero nem aprovação.
- Comandos montados com argumentos separados, sem shell, em processo independente da interface.
- Testes com arquivo ausente, parcial, trocado, longo e sessão interrompida.

## Entrega

[interfaces/admin](../interfaces/admin). `journal.rs` e `commands.rs` vieram da TUI com o histórico preservado. `examples/summary.rs` imprime o que o modelo lê de um checkout, `examples/cost.rs` cronometra cada leitura e `examples/usage.rs` mede um processo.
