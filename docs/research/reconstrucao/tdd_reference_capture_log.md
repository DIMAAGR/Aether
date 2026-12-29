# AET-245 · Falha de escrita na captura de referência

Base edb8dc45 com a guarda de privacidade BCC presente na árvore. Em 29/12/2026, macOS 27.0 e rustc 1.100.1, o piloto usa apenas o codec e o observador de produção com principais e bytes sintéticos em diretório temporário privado. A prova não abre sessão Android.

## Contrato e decisão

Em `src/subsystems/android/binder/reference_capture.rs`, `enabled` e `parse` mantêm captura opcional, recorte por remetente, descritor de plataforma e códigos selecionados. `request` consulta a cota antes de decodificar e reserva um ID entre 1 e 512 por CAS depois dos filtros. O caminho de `domain/request.rs` descarta a captura de entrada marcada para limpeza antes de construir a linha e só associa a resposta ao ID devolvido. A volta preserva ainda o veto da própria resposta marcada. A leitura de `parcel.clear` pertence à borda da transação e não depende da disponibilidade do log.

A [macro eprintln!](https://doc.rust-lang.org/std/macro.eprintln.html#panics) pode interromper a entrega sob as travas do domínio se a escrita falhar. Os dois métodos passam a escrever diretamente em [Stderr](https://doc.rust-lang.org/std/io/struct.Stderr.html) por `writeln!`. Em `request`, erro devolve `None` e consome a reserva porque um prefixo pode já estar visível. Sem a reserva confirmada o chamador não correlaciona a volta. Em `reply` o erro encerra somente a emissão. Não há repetição da linha após erro terminal, diagnóstico recursivo, restauração do contador, tabela nova ou buffer adicional de linha. A escrita padrão pode completar uma escrita curta ou repetir uma operação interrompida. Não há garantia de atomicidade ou de recuperação de fragmentos já enviados. Um destino lento ainda pode bloquear a thread.

`list` e `hex` continuam materializando os mesmos offsets e bytes para os leitores de `tasks/evidencias/169/capture_{g5,g9,g10,activity,menu,click}.py`. Uma amostra ausente ou truncada não prova equivalência. A captura explícita de laboratório continua reversível mesmo sem a marca de limpeza. Um descritor de plataforma não classifica o conteúdo, e o canal de stderr pode aparecer em logs de sessão. Conservar as restrições de [escopo](triagem_captura_binder_f8e8.md) e [privacidade](tdd_binder_clear_capture.md). Separar eventual destino privado de exportação geral exigiria revisar leitores e autorização. Nenhuma nova opção em Settings ou mudança no contrato Android.

## Evidências focais

Executar individualmente por `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.reference_capture_log.ReferenceCaptureLog.<método>`. Recibos locais com prefixo `run-20261229-`. Red saiu 1, Green e Refactor saíram 0 com um teste cada.

| ID | Método e instrumento | Red | Green | Refactor |
|---|---|---|---|---|
| R245-RCLG1 | `test_request_failure` subprocesso com stderr ligado a pipe real sem leitor, espera retorno sem ID e contador 2 | 072447.2MshVvdn | 072512.kDzKaO3S | 072524.FC5Xw6Mt |
| R245-RCLG2 | `test_reply_failure` mesmo fechamento, espera sobrevivência e contador inalterado | 072449.iE3NwayL | 072514.Mp8fEass | 072525.JxRuxSoI |
| R245-RCLG3 | `test_wire` destino parcial nos dois sentidos, continuidade no próximo ID, filtro e par completo com LF | 072500.JWPb9fTa | 072515.mCGQTqu1 | 072525.zTKYIG26 |

Nos dois primeiros Reds a falha observável foi o encerramento anormal do filho, sem depender de sua mensagem no pipe fechado. Na terceira prova, 072450.Il3BjXXz deixou a macro antiga escrever no stderr normal e, por isso, foi descartado como prova de falha parcial. A montagem corrigida para o Red injeta o mesmo destino na macro original reproduzindo a interrupção por erro. No produto novo troca apenas o destino na cópia. A primeira operação aceita um byte e a segunda devolve BrokenPipe. A contagem exata de duas operações veda repetição depois do erro. O teste compara também a linha válida seguinte e sua resposta completas, byte a byte. No Refactor ficaram documentadas a reserva irreversível e a independência da entrega, com a simulação anterior isolada no piloto.

Os dois pilotos da campanha passaram a interceptar a macro de escrita com retorno de sucesso, preservando as medições e expectativas. Em `binder_clear_capture.BinderClearCapture`, `test_private_call`, `test_private_reply`, `test_budget` passaram respectivamente em 072526.A4lxZMH1, 072526.QMJkeOih e 072527.lUo8602E. Em `binder_capture.BinderCapture`, `test_budget`, `test_output`, `test_filters` passaram em 072527.thwfzLL7, 072528.9BnsxPEe e 072528.RkAnKqx5. Sem execução de legado ou bateria. A prova integrada do fluxo de laboratório permanece na fase 4.
