# AET-251 · Encerrar um canal privado ainda duplicado

Plano sobre 4dd06fba, 29/12/2026. [Falha do cliente Binder](tdd_channel_reuse.md) e [Zygote](tdd_zygote_dispatch.md) aplicam separadamente a mesma sequência. Em Zygote::Connection::open, o servidor conserva uma cópia para cancelamento. Quando o trabalhador termina, retire encerra escrita e leitura para permitir drenagem pelo cliente. Exchange também retira o controle após falha. Ao retirar o slot, Connection::drop ainda tenta Both no cancel antes do join. O transporte Binder mantém o lock durante cada frame, retira canais após falha de transporte e preserva recusa válida. Nenhuma saída aqui precisa do errno de shutdown. A falha original deve chegar ao chamador.

O dono natural da operação nativa é platforms/macos/unix_stream.rs, que já concentra Interruptible e Connected. Manter distinto o shutdown de Connected, que implementa as regras Linux sobre dados pendentes, retorna erro e respeita a direção pedida. Não alterar syscall, datagrama, listener ou socket de rede. No stream interno em retirada definitiva, interromper escrita primeiro, sempre tentar leitura depois. A operação não recebe posse nem fecha o FD. Não inferir que o worker foi coletado ou que um frame chegou só porque o canal foi desligado. Revisar a triagem de cada caminho antes de migrar.

R251-RTR1–3. Em par Unix local com FD duplicado, emitir prefixo, receber EOF do outro lado, encerrar e exigir ausência de novo byte via cópia, preservando o prefixo e EOF para o par. Exercitar sentido inverso já encerrado, chamada repetida e saldo da direção de leitura. Controle por destino físico nos dois consumidores. Antes da extração usar a operação atual de Drop no piloto, preservando o controle de erro. Conferir CHN, DF4 e Zygote, incluindo ausência de alocação, mesma recusa, leitura e entrega. Alterar somente montagem dos novos focais para fornecer a função transferida, preservando oráculos. A reversão recoloca os dois métodos locais e mantém risco nas demais saídas. Sem configuração, nova autoridade, instrumentação em produção, enumeração de descritores ou custo no tráfego válido.

## Resultado de 29/12/2026

`platforms::unix_stream::retire` é o único dono da retirada definitiva. Binder (disconnect e exchange_with_file), Zygote (saída do trabalhador, falha de exchange e cancelamento em Drop), artd e a concessão de propriedades usam a mesma função. As duas cópias locais foram removidas. Conferido em macOS 27.0, rustc 1.100.1, uma chamada por seletor, recibos run-20261229-.

| Controle | Recibo | Consumidores repetidos com saída zero |
|---|---|---|
| R251-RTR1 test_eof | 095413.71LEBY6M | CHN1–5 095417.aMumuhQd a 095418.r4kjS1BL |
| R251-RTR2 test_write_closed | 095415.DVRexIHd | DeliveryFrame, cinco casos, 095419.JKtQoxX6 a 095420.4oAgWdfr |
| R251-RTR3 test_owners | 095415.hF8RPFEw | Zygote 095416.CwGokyvj, 095416.I0tyrkOj, 095421.0BweEpct a 095422.5Arow8Rr, exchange 095415.M6Idtr2R |

Os pontos P1 e P2 restantes da [triagem](triagem_shutdown_d914.md) continuam com Both até terem a própria contraprova. Nenhuma medição de latência, convidado, legado ou M00.
