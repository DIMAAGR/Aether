# AET-251 · Posse dos sinais de encerramento no supervisor macOS

Plano anterior ao Red, revisão 74d13878. A intervenção proposta é local a platforms/macos/session_control.rs. A máscara de sinais bloqueados por thread e a máscara aplicada durante um handler são coisas diferentes. O supervisor não altera a primeira. Precisa repor a segunda juntamente com a disposição e as flags.

## Contrato e chamada

* Em core/app/activity/visual/reservation.rs:122–155 a abertura instalada fora de SystemServer entrega open_background ou open do controle da sessão a QuickCore. quickcore/mod.rs:72–112 e binding.rs:50,290 preservam o controle até presenter::show ou attend. Em binder_domain/direct/presenter/orders.rs:24–92 a sessão entra em Orders com o pipe da janela, watch registra a fila e relay encaminha Show ou Close. presenter/mod.rs:122–166,189–254,279–323 toma emprestadas as ordens numa thread com join. A thread que pede a entrega forçada pode não ser a que criou o controle.
* SessionControl::named em :137–183 exige o diretório trancado e o FIFO privado de nome fixo. checked (:115–124) verifica tipo, dono e modo. O kqueue recebe primeiro o FIFO, depois EVFILT_SIGNAL com EV_CLEAR para INT, HUP e TERM. A propriedade é por processo. Quem encontra a posse ocupada recebe uma sessão apenas com FIFO. Se try_clone do diretório falhar depois do registro, as variáveis locais também dispensam o guard. No Drop normal de SessionControl (:259–263) a remoção do nome antecede o descarte dos campos. O descritor da fila fecha antes do campo signals. Na falha durante named o próximo dono pode remover o FIFO residual sob a trava existente.
* request (:186–250) drena eventos sem bloquear, repete em EINTR, retém Close sobre Show. A primeira notificação pede encerramento. Só um sinal em uma chamada que já começou em fechamento força a saída. O último sinal do lote prevalece e dois sinais acumulados na primeira chamada continuam sendo um pedido. AsFd (:253–257) expõe a fila sem transferi-la. listening, serving, ask, end_background, connect e write (:265–315) observam ou escrevem no FIFO e não são proprietários dos sinais. Preservar a distinção entre uma fila cheia de Show e um Close recusado.
* Os testes inline (:317–358) usam inclusive dead.signals = None. Preservar Option e o bloco inteiro. O piloto da campanha fd_events.py:64–164 injeta erros de cada registro. Seu dublê precisa representar sigaction, com as expectativas intactas.

## Referência e escolha

A [especificação POSIX de sigaction](https://man7.org/linux/man-pages/man3/sigaction.3p.html) permite instalar e obter a ação anterior na mesma chamada e restaurá-la a partir do resultado completo. O [manual de Darwin](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/sigaction.2.html) descreve máscara, flags e herança no exec. O [signal da libc Apple](https://github.com/apple-oss-distributions/Libc/blob/main/gen/FreeBSD/signal.c#L53-L70) instala máscara vazia e SA_RESTART salvo exceção de siginterrupt, devolvendo só o ponteiro anterior. Por isso enviar esse ponteiro de volta por signal perde opções e pode perder o tipo de handler SA_SIGINFO. O [filtro de kqueue](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/kqueue.2.html) observa inclusive sinais ignorados. Manter SIG_IGN para INT e HUP nas filhas e o handler vazio para TERM, que exec repõe. Usar a convenção Darwin de reinício explicitamente para a sessão. Não há chamada do produto a siginterrupt para esses sinais. Um processo externo que o tenha personalizado pode observar diferença temporária.

Fazer a troca com sigaction por sinal após cada registro de fila. Guardar a ação retornada só em sucesso, desfazer em ordem inversa e continuar mesmo se uma das restaurações falhar. Capturar o erro original antes da limpeza. Uma falha de restauração impede outra aquisição segura, pois o novo guard receberia como estado original uma disposição provisória. Não transformar a falha de instalação recuperada em recusa permanente. A arbitragem se limita a participantes de Signals. Não há troca condicional POSIX que assegure propriedade contra bibliotecas que escrevam simultaneamente fora do protocolo. Não modificar a máscara de thread, nem substituir a política de entrega por um bloqueio geral ou worker de sinais.

A chamada forçada deve manter a posse ao instalar SIG_DFL e chamar [raise](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/raise.3.html). Se a entrega tiver sucesso e retornar por adiamento, não reinstalar o handler anterior daquele sinal ao liberar os demais. Em erro, recuperar o estado original e reportar a falha. Um retorno bem-sucedido não prova o encerramento. A entrega efetiva depende da máscara e da fila de sinais e pode ser posterior. O filtro não permite inferir ausência de coalescência.

## TDD isolado

Em tests.reconstrucao.signal_restore.SignalRestore usar somente fila, sinais, errno e ações de processo simulados no binário temporário. O único descritor real é inerte. Não enviar sinais nem registrar filtros do host. Planejam-se cinco casos exatos.

1. SGN1 test_full_disposition verifica posse concorrente, restauração de handler, sa_mask e sa_flags não triviais em ordem inversa e nova posse.
2. SGN2 test_partial_registration injeta erro de filtro ou troca em cada índice, confirma prefixo reverso, erro original e recuperação.
3. SGN3 test_restore_failure recusa uma restauração, observa as demais tentativas, preserva a primeira causa e recusa nova aquisição.
4. SGN4 test_escalation_owner verifica fechamento sem escalada no primeiro pedido e posse durante a tentativa seguinte. Diante da entrega adiada, mantém o sinal de término em default e restaura os outros.
5. SGN5 test_escalation_failure verifica falhas de default e de entrega com recuperação e nova posse.

### Red

Coleta em 29/12/2026 sob 74d13878, macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. As disposições sintéticas incluem flags distintas e máscaras não nulas. O dublê de signal reproduz a perda de campos por remapeamento observada na implementação Apple. A fixture usa /dev/null como descritor inerte da fila e o errno local da thread de teste. Todos os registros, mutações de sinais e pedidos de entrega consultam somente memória simulada. Os pilotos não acionam signal, sigaction, kevent ou raise do host.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "tests.reconstrucao.signal_restore.SignalRestore.$seletor"
```

Um caso e um compilador por comando em diretório temporário privado. Os IDs têm prefixo run-20261229-. Os cinco Red compilaram e saíram com 1 no unittest. SGN1 054848.6zDql13R devolveu todas as máscaras zero e flags 2. SGN2 054859.ubvrpzdT alterou a primeira máscara depois de erro parcial. SGN3 054859.Ww9VcWsJ permitiu nova posse com disposição provisória após falha na retirada. SGN4 054900.cBi2rzLK observou a posse liberada antes de default e entrega. SGN5 054901.PU7QJS12 recebeu Close em sucesso apesar da recusa de default.

### Green e Refactor

Todos os casos retornaram 0 e o unittest comprovou uma execução por comando. Custos observados de 0,331 a 1,463 s por caso incluem rustc e processo do piloto. Não medem custo de entrega Darwin. A repetição adicional é exclusivamente tests.reconstrucao.fd_events.FdEvents.test_signal_rollback, também nova da campanha. Só o seu dublê recebeu a ponte de sigaction para o modelo de contagem e injeção, sem trocar asserções.

| Seleção | Green | Refactor | Resultado |
| --- | --- | --- | --- |
| SGN1 | 055030.1vNb3WWe | 055044.pGSF7e64 | Dois ciclos, três filtros, três trocas e três restaurações por ciclo. Observador concorrente sem posse. |
| SGN2 | 055031.2phpiqF2 | 055046.qlcYUWLw | Seis pontos de falha com errno intacto, prefixo restaurado e nova posse possível. |
| SGN3 | 055032.YlrJLFfr | 055047.jByn8QRr | Erro primário preservado mesmo com falha posterior. Tentativa dos demais sinais e recusa antes do próximo registro. |
| SGN4 | 055032.bwgrCcsS | 055047.K2yMWHqM | Posse durante default e entrega. Sinal adiado em default, dois outros repostos. |
| SGN5 | 055033.XWjUBGV9 | 055048.cuoofICF | Erros distintos nas duas chamadas, sem entrega se default falhar, recuperação completa. |
| FdEvents | 055033.5MTRiYEz | 055048.fHHIRcwX | Mesma contagem de registros e desfazimentos de antes do corte. |

A versão final c7a7b7117226d94156461f68ee3f24c35770aea27090384c3e5ae2affbbee524 de session_control.rs instala e captura em Signals::take (:61), transfere a posse de request (:234) a Signals::force (:116) na insistência e restaura em Signals::drop (:144). O Refactor deriva o tamanho da reserva da lista ENDING e registra os critérios de posse e segurança junto à FFI. Nenhuma alocação por sinal nem consulta extra para obter a ação anterior. Os três slots fixos passam a guardar estruturas completas. O primeiro pedido de encerramento não inicia troca adicional. O conteúdo do bloco inline permanece intocado.

Uma restauração recusada mantém TAKEN ocupado e publica RESTORE_FAILED. Isso impede que uma abertura futura capture a configuração contaminada. A falha original tem precedência no rollback. Drop não propaga erro ao chamador que já terminou, logo o diagnóstico de falha de restauração isolada é observado na próxima tentativa. O bloqueio não cancela outro observador já criado apenas com FIFO. Nenhum bloqueio permanente ocorre por erro de registro ou entrega se o rollback teve sucesso. A alternativa de liberar mesmo assim perde a referência do estado original. Encerrar o processo dentro do Drop afetaria outros consumidores e destruiria o diagnóstico original.

O teste não demonstra comportamento efetivo de Darwin, exec, bloqueio da thread ou coalescência sob concorrência. A fase 4 deve usar filho descartável supervisionado que verifique disposições e máscara antes e depois e registre separadamente entrega efetiva e pedido de entrega. Um próximo participante que mude a disposição antes de um sinal pendente ser desbloqueado pode alterar o efeito da entrega. Não se instalou máscara adicional nem rotina para forçar o desbloqueio. Reversão conjunta do guard e do caminho de insistência se a integração detectar incompatibilidade. Sem alteração de CLI ou Settings.

RTK daily conferiu revisão, estado e resumo. Context Mode local localizou os consumidores, processou as fontes e extraiu causa e resultado dos recibos brutos. Leitura pontual para edição e hashes, sincronização coordenada no lote. Sem alegar economia isolada a partir dos totais da ferramenta.
