# AET-250 — rodada do apresentador Rust

Base de leitura 40648878. Ver [revisão por método e exclusão de W6](revisao_window_packet.md). Alterar apenas Shell::turn para um evento local, com fila auxiliar a partir do segundo pendente. Antes de executar ações reservar a cabeça anterior para não permitir ultrapassagem por eventos recém-produzidos. Amostrar now uma vez por evento consumido, tomar uptime no fim somente ao armar prazo novo e preservar follow e tick.

O [piloto](../../../tests/reconstrucao/window_packet.py) extrai o método real, usa um relógio discreto e fronteiras sintéticas. W4 usa State e pacing reais, mede alocações frescas em Sight sem ação e verifica prazo inicial, quadro com resposta imediata, revogação e ausência de envio tardio. W5 usa ramificações roteirizadas para distinguir FIFO de pilha, mede amostras e confere o relógio após a última ação, cancelamento e nova rodada. Não representa o custo de AppKit, GPU, Dispatch ou protocolo de transporte.

| ID | Seletor após python3 -B -m unittest |
|---|---|
| R250-W4 | tests.reconstrucao.window_packet.WindowPacket.test_turn_work |
| R250-W5 | tests.reconstrucao.window_packet.WindowPacket.test_turn_order |

## Evidência focal

Base 40648878 em macOS 27.0 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6. Cada linha teve uma invocação isolada por fase, com o nome qualificado da tabela em SELETOR.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest "$SELETOR"
```

| ID | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R250-W4 | run-20261228-231047.cB4yTQQz | run-20261228-231058.s4Rv7X9u | run-20261228-231106.NhDqqmYG |
| R250-W5 | run-20261228-231050.QSoCqSPd | run-20261228-231059.Kc6aADem | run-20261228-231107.7EvkCc4b |

Os dois Reds falharam nas contagens finais após satisfazer a sequência de ações e os prazos. Green e Refactor concluíram um caso por execução sem falhas fatais.

* W4 comparou 10 rodadas com 12 eventos incluindo dois Drawn imediatos. Amostras completas passaram de 22 a 12. Cada um dos dois Sight iniciais passou de uma alocação fresca a zero. Nas mesmas duas rodadas o relógio foi consultado três vezes em vez de quatro, pois o primeiro Sight arma o prazo. Ao revogar, o quadro em voo ainda produziu Shown e End na ordem, sem recibo enviado ao Core.
* W5 simulou sete eventos encadeados e uma nova rodada para cancelar o prazo. Ambos os descendentes diretos do primeiro foram consumidos antes dos netos. O segundo evento criou mais dois eventos mesmo havendo outro à frente. A última ação não produziu evento, mas avançou o relógio de 7 para 8. O prazo 40 foi armado uma vez com referência 8. As amostras completas caíram de 10 para 8 e as leituras do relógio de 10 para 9. O contador mede a fronteira do método, sem medir o sistema gráfico.

Apenas [Shell::turn L165](../../../src/platforms/macos/window/shell.rs#L165) mudou. A refatoração explicitou a cabeça local da fila e usou saída antecipada por ação sem consequência. Os métodos seguintes a partir de follow avançaram dez linhas. O bloco de testes de shell.rs manteve SHA-256 a233e12d259a23de8b1d6a54a39c7776b69edf9e691d1140f217419d88ce8029. packet.rs e o piloto W1 não foram editados. Reversão local possível no método sem mudança de formato ou configuração. Sem Cargo, legado ou benchmark. O comportamento no backend real fica para a etapa de validação integrada.
