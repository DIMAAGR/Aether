# AET-241 — exclusividade e custo de ações da janela

## Plano anterior à alteração do produto

A [revisão dos 30 métodos](revisao_window_actions.md) identifica cinco atribuições capazes de limpar um painel por recusa de um segundo pedido. Preservar o dono até resposta, erro de leitura ou abandono explícito de Settings via close. Centralizar apenas o vínculo entre pedido aceito e Sheet, sem nova fila ou reserva. Manter request como único responsável por validação e revogação do transporte. As recusas de conteúdo, ocupação, falta de janela, ponta ausente e recibo negativo jamais criam uma pendência. Um erro local ao preparar o segundo pedido conserva o primeiro. Se um pedido chega à troca e o recibo é malformado, a ponta permanece revogada.

Na entrega de notificações, adiar a construção de texto de notify e withdraw até tell saber se há launcher. Não alterar a codificação de notice_line nem a política de channels.rs. Não mudar selection, modos de descritor, AppKit, Settings, fragmentação ou o conteúdo de saída. As duas mudanças são reversíveis separadamente nos métodos identificados.

| Caso | Seletor após python3 -B -m unittest | Critério |
|---|---|---|
| R241-WA1 | tests.reconstrucao.window_actions.WindowActions.test_sheet_owner | Seis entradas de painel contra as mesmas seis. O primeiro FD permanece pendente, o segundo pedido não escreve, uma resposta conclui somente o primeiro, a próxima ação volta a funcionar. Incluir recusas, erro anterior ao envio e revogação após recibo inválido. |
| R241-WA2 | tests.reconstrucao.window_actions.WindowActions.test_notice_work | Sem launcher, zero novas alocações e zero botões visitados. Com launcher, manter bytes e flush inclusive Unicode e nova linha no texto, propagar erro de escrita. |

O [instrumento](../../../tests/reconstrucao/window_actions.py) extrai o módulo até os testes existentes e habilita localmente os construtores do host. Não roda os blocos congelados. Usa selecao.pilot, par real de datagramas e respostas previamente enfileiradas. Não mede interleaving de AppKit, autorização do Android, vazão ou tempo de UI. FIONREAD é substituído para simular janela tardia sem dados. Para WA2 somente o destino de stdout é trocado por coletor em memória. FRESH_COUNTER exclui realocações e o denominador é uma chamada por operação sem destinatário.

## Evidência focal

Base executada 40648878. macOS 27.0 arm64, rustc 1.100.1 edição 2024, Python 3.11.6. Reproduzir individualmente com SELETOR definido para uma linha da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 12 python3 -B -m unittest "$SELETOR"
```

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R241-WA1 | run-20261228-230141.MMv7OsGZ | run-20261228-230202.bztQ9zQU | run-20261228-230214.6dgLQfX3 |
| R241-WA2 | run-20261228-230143.3vjGICOM | run-20261228-230205.J8oJOWLl | run-20261228-230215.x04VDI9d |

Os dois Reds foram falhas das asserções planejadas. WA1 registrou perda do dono nos 36 pares. Nos dois ciclos seguintes a contagem foi zero. A resposta já enfileirada permaneceu ligada ao painel de origem e a operação seguinte obteve recibo próprio. Foram mantidos a saída explícita de Settings com revogação por recibo inválido de close e o erro local de caminho antes do envio com painel preservado. A revogação por falha do sistema em send ou recv continua no código original. Não houve injeção desses erros de sistema no canal de ações.

WA2 passou de uma alocação de notify, uma de withdraw e duas visitas aos botões para zero nas três contagens sem launcher. Com launcher, verificou bytes exatos dos dois avisos e dois flushes. A falha de escrita injetada propagou BrokenPipe sem terceiro flush. Refactor explicitou o nome do construtor sob demanda e documentou ordem e titularidade. Cada resultado positivo corresponde a um único caso, sem falha fatal.

Em [window_actions.rs](../../../src/platforms/macos/window_actions.rs), WA1 alterou choose_language 225, choose_document 312, ask_permission 321, choose_account 339, open_settings_for 355 e acrescentou request_sheet 369. WA2 alterou notify 176, withdraw 187 e tell 191. Os outros 22 métodos foram mantidos pelos motivos da revisão, inclusive notice_line 459, request 424 e selection 387. O SHA-256 do bloco congelado a partir de cfg(all(test, feature = "keystore")) permaneceu e779571748b50f69bab211cac14c7dad961cea4069424a1a8b9e56c3eb335f75. Sem Cargo, suíte legada ou validação integrada.
