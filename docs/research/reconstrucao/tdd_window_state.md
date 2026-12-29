# AET-250 — recibo sem vetor temporário

Base 40648878. Conforme a [revisão de estado](revisao_window_state.md), alterar apenas presented para consumir com take os nomes anteriores e enviar o número atual no fim da mesma sequência sem o inserir em um Vec auxiliar. Não manter capacidade da fila entre lotes, não enviar após revogação. Preservar Shown e encerramento mesmo nesse caso.

Os [pilotos](../../../tests/reconstrucao/window_state.py) usam a máquina pura e pacing extraídos sem blocos congelados em selecao.pilot, com FRESH_COUNTER apenas em torno do último step. Hipótese de uma alocação fresca para o resultado não vazio, sem alocação adicional de números. O contador exclui realocações. Verificar ações completas, duas instâncias intercaladas, FIFO quando um quadro posterior já completou, ultrapassagens, painel, encerramento por revogação e erro fatal de estado. Sem executar AppKit, GPU ou medir latência.

| ID | Seletor após python3 -B -m unittest |
|---|---|
| R250-W2 | tests.reconstrucao.window_state.WindowState.test_receipt_allocations |
| R250-W3 | tests.reconstrucao.window_state.WindowState.test_revoked_allocations |

## Resultados

macOS 27.0 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6. Uma execução por seletor completo da tabela em SELETOR.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R250-W2 | run-20261228-230606.dvhMyM3y | run-20261228-230616.5TvxSwuZ | run-20261228-230622.GReABlDR |
| R250-W3 | run-20261228-230609.TlxFJhaD | run-20261228-230617.muDKaTqV | run-20261228-230623.5JhSfAXC |

Em ambos os Reds o comportamento passou e a asserção final de contagem falhou. W2 passou de [2,1,3,2] alocações frescas a [1,1,1,1] no quadro simples de memória, oito imagens ultrapassadas antes de um recibo, dois recibos liberados em conjunto e painel modal. W3 passou de [2,1] a [1,1] em revogação com quadro simples e com oito ultrapassagens. Com lista prévia, a contagem de novas alocações ficou igual. Nenhum resultado quantifica realocações da lista ou de out. Cada ciclo positivo teve um caso executado por invocação e nenhuma falha fatal.

Apenas [presented L608](../../../src/platforms/macos/window/state.rs#L608) mudou. A lista deixa o estado inclusive em revogação, e o número atual entra no iterador se a conexão ainda recebe respostas. Shown continua posterior aos recibos e anterior ao encerramento. A capacidade residual de overtaken verificada após cada passo medido foi zero. A etapa de refatoração explicitou esse motivo no código. A partir de refresh as linhas avançaram uma unidade, inclusive learn antes revisado por W1. O arquivo de testes legado state/tests.rs permaneceu intacto. Nenhum teste legado, Cargo ou benchmark foi executado.
