# AET-248 · Close diante de uma FIFO saturada

Base 50dad60e, O22 da [matriz](matriz.md). A [revisão dos eventos](revisao_fd_events.md) já distinguia o despertar de uma fila cheia da entrega de Close. SIG1 observa os sinais. A prova antiga de session_control.rs:313 intercala Show e Close sem encher o canal. S4–S9 observam término e respostas dos filhos. Nenhuma dessas observações prova entrega de Close quando a fila só contém Show.

## Plano antes do corte

- src/platforms/macos/session_control.rs:275–305. connect diferencia ausência e erro. write usa fd_events.rs:100, uma única chamada ao sistema. Hoje conta qualquer Ok e WouldBlock como sucesso. request (186–249) prioriza Close apenas quando o byte c chegou ou quando há sinal. Um despertar por Show não sintetiza Close.
- R248-CL1 test_full_foreground. Encher control só com Show no diretório temporário privado, conferir duas tentativas de Close sem leitor drenando, drenar os bytes, repetir depois da drenagem e conferir a identidade do canal. Show pode coalescer, Close requer entrega de um byte ou erro explícito. Não trocar de canal. R248-CL2 test_full_background usa a FIFO background com bytes c já presentes para assegurar que nenhum pedido novo receba sucesso baseado só na ocupação. R248-CL3 test_zero_write simula escrita de zero bytes, com WriteZero para ambas as operações. Ausência e leitor encerrado permanecem false.
- Não propagar saturação como WouldBlock de reserva. Em src/core/app/activity/visual.rs:788–803 open_or_show interpreta WouldBlock da primeira launch_in como corrida por abertura, tenta Show e depois encerramento de fundo por até dez segundos. Usar ResourceBusy na falha de entrega de Close. O caminho stop (826–832) usa ? antes de escolher o fundo e antes de wait_closed (848, 40 s). end_background (841) usa ? antes da espera. Em launch_installed (891), open_or_show (797), visual/administration.rs:235 e visual/container.rs:746 a falha também deve interromper antes de abertura, reset ou remoção. Preservar falso em ausência de leitor e BrokenPipe, nomes, permissões e coalescência de Show. Sem novos sinais, retries ou mutação de fila alheia.
- Comando focal por nome, usando o diretório privado de selecao.pilot e rustc 2024 isolado. `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.session_close.SessionClose.test_full_foreground`. Sem Cargo, sinais, sessão externa ou teste antigo.

## Resultados em 29/12/2026

macOS 27.0, rustc 1.100.1 edição 2024, Python 3.11.6. [ResourceBusy](https://doc.rust-lang.org/std/io/enum.ErrorKind.html#variant.ResourceBusy) estável desde Rust 1.83.0, anterior ao mínimo declarado de 1.85 em Cargo.toml. Não houve compilação em 1.85. Controle CL3 acrescentado antes do primeiro Red. Cada recibo abaixo usa prefixo run-20261229-. Saídas 1 no Red por divergência de resultado, 0 em Green e Refactor.

| ID | Red | Green | Refactor |
| --- | --- | --- | --- |
| R248-CL1 | 024021.XEsvBdnu | 024034.2zUDQI74 | 024042.fyTGtQb5 |
| R248-CL2 | 024024.tH4SlIc8 | 024034.equduz87 | 024042.gsWPZcne |
| R248-CL3 | 024025.rD2lzjE3 | 024035.9ilj0pYy | 024043.ofhMzPuM |

As duas FIFOs aceitaram 8192 bytes neste host, sem fixar esse número no teste. CL1 drenou exclusivamente s, CL2 exclusivamente c. Ambos receberam dois Ok(true) no Red, apesar de nenhum novo byte aceito. Depois da alteração, duas recusas ResourceBusy em cada canal. Com espaço, o byte c chegou antes e depois da saturação. Os pilotos conferem leitor ausente, isolamento do outro canal, coalescência de Show na janela e saldo de descritores por /dev/fd no processo privado. CL3 substitui somente a chamada de escrita por retorno zero. Antes as três consultas davam true, agora retornam WriteZero. Esse retorno simulado avalia a convenção de escrita de um byte e não demonstra ocorrência de escrita zero em Darwin.

O piloto usa os corpos de ask, end_background, connect, write, checked, Request, private_files::{component,open,open_with} e fd_events::write_pipe, com declarações FFI isoladas e flags obtidas no host. Não instala handlers de sinal nem usa o diretório de uma sessão. A prova de saturação observa bytes reais, não invoca o leitor por kqueue ou o fluxo externo de abertura.

Green restringiu sucesso de escrita a um byte e conservou a coalescência apenas para Show. Refactor explicou a escolha em write e no contrato de ask e adicionou mensagem de fila cheia. O contrato de Close passa a distinguir canal ausente e pedido recusado. CL2 aplica a mesma regra ao fundo mesmo quando outra ordem de encerramento já espera leitura. Nenhuma nova espera, varredura, alocação por entrega bem sucedida ou configuração. Há construção de erro no caminho de recusa. O supervisor e os clientes usam a mesma assinatura. O trecho congelado após cfg(test) permaneceu idêntico ao índice. A revisão central avançou para 1100ef62 durante o registro.

A prova não equivale à quiescência da sessão nem à entrega a uma geração específica. Permanecem o cenário composto de O22, falha de leitor entre conexão e escrita, prazos de encerramento, liberação de locks e filhos e validação com clientes reais. Reverter apenas a decisão em write e a documentação correspondente reintroduziria a confirmação falsa sob pressão. Em regressão preservar a evidência e interromper a rota afetada.
