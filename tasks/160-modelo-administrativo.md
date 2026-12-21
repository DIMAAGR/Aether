# AET-160 — Compartilhar o modelo administrativo entre TUI e Studio

**Em andamento** · Interfaces administrativas · Entrega administrativa em M10 · [ADR 090](../docs/decisions/decisoes.md#adr-090--modelo-administrativo-compartilhado)

## Critérios de aceite

- Um único leitor para sessões, lotes, quadro, séries, documentos, logs e uso de processos, sem dependência do runtime.
- Coleta por eventos de arquivo, com identidade do arquivo observada e sem timer em repouso.
- PID só é medido quando a hora de início confere com a publicada. PID reaproveitado é recusado.
- Estado de aplicativo, gate e teste deriva de evidência. Ausência não vira zero nem aprovação.
- Comandos montados com argumentos separados, sem shell, em processo independente da interface.
- Testes com arquivo ausente, parcial, trocado, longo e sessão interrompida.

## Entrega

[interfaces/admin](../interfaces/admin). `journal.rs` e `commands.rs` vieram da TUI com o histórico preservado. `examples/summary.rs` imprime o que o modelo lê de um checkout, `examples/cost.rs` cronometra cada leitura e `examples/usage.rs` mede um processo.

## Auditoria de 20/12/2026

Branch fundida com `quickcore/aet-169` no build 92. O modelo lia só o diário do SystemServer. Fatos medidos no checkout principal, com 45 sessões recentes:

| Sintoma | Causa |
| --- | --- |
| Sessão QuickCore aparece como "System only", "interrupted" e 0 B | O regime publica `activity.spawn`, `activity.reaped` e `session.core.collected`, sem `worker.*`. O estado e o pacote dependiam de `worker.*` e do lmkd. |
| Runtime "running" por até 120 s depois do fim | Sem worker conhecido, a idade do diário decidia que a sessão estava viva. |
| Execução sem `-l` invisível | A descoberta exigia `activation.jsonl`, que só existe com `-l`. |
| `0`, `0 B` e `0 µs` onde nada foi medido | A soma de amostras ausentes virava zero. |
| `--bench` sem histórico | O resultado só vai para o stdout. Nenhuma das 14485 execuções de evidence-run contém uma amostra completa. |
| Ofertas Binder, primeiros usos, recibos de painel e marcas de início ignorados | `authority.stderr` e `preview.stdout` não tinham leitor. |

## Subtarefas

- [x] S1. Sessões dos três regimes, com regime, pacote, resultado e ausência distinta de zero. (`sessions.rs`)
- [x] S2. Processos vivos pela árvore de `aether run`, sem depender do diário. Sessão `--no-evidence` aparece só como processo, sem alvo nem leitura de arquivo. (`runs.rs`, `host.rs`)
- [x] S3. Serviços Binder por sessão: publicado, consultado, usado, sem consumidor e procurado sem oferta. (`services.rs`)
- [x] S4. Resultados do `--bench`: leitura do texto, amostras inválidas com motivo, condições, percentis e comparação. (`bench.rs`)
- [x] S5. Falhas agrupadas por causa, com a primeira falha fatal da sessão. (`faults.rs`)
- [x] S6. Janelas, camadas, foco, quadros, painéis e transações recusadas. (`windows.rs`)
- [x] S7. Evolução por build: testes, subtarefas concluídas, commits e resumo. (`builds.rs`)
- [x] S8. Subtarefas com hierarquia, estado parcial e separação entre implementação, validação e aceite. (`board.rs`)
- [x] S9. Heap e coletas do ART por processo, a partir dos logs da sessão (`art.rs`).

### Correções encontradas na revisão

- **Falsa negação de política.** O Core registra toda decisão, inclusive as concessões, e o leitor contava todas como falha. Agora só conta a que tem bit pedido e não concedido. As sessões guardadas no checkout não têm nenhuma negação real.
- **Instalados.** O modelo contava diretórios de ambiente. Passou a consultar `aether list apps --json`, o registro do Core, e separa instalado de pendente de admissão.
- **Gates retidos depois do fim.** `session.core.collected` prova a liberação e agora encerra o estado.
- **Sessões vivas.** O runtime escreve em `activity-<id>.scratch/session` e renomeia no fim. As duas formas são lidas como a mesma sessão.

Validação em 21/12/2026, depois da fusão com o build 95: 69 testes, Clippy sem avisos e formatação. M00 pendente do encerramento.
