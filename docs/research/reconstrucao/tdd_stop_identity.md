# AET-248 · Encerramento ligado ao diretório que recebeu Close

Implementa OCL1–5 de [triagem_close_d914](triagem_close_d914.md) sobre be2f97b1. Um pedido só é declarado concluído para o mesmo diretório runtime que recebeu o byte. Um substituto é recusado antes de ser travado, sem segundo Close, nos canais `control` e `background`.

**Chamadores.** `stop` chama `wait_closed` uma vez. `end_background` chama uma vez quando o pedido foi aceito, e serve `stop`, `open_or_show`, `launch_installed` e `uninstall`. Antes, cada tentativa fazia `Room::open(dir)` pelo nome e aceitava qualquer inode livre.

**Decisão.** `wait_closed` recebe o descritor já aberto por quem pediu. Cada tentativa abre o nome uma vez, compara com `same_directory` e trava esse mesmo descritor (`reservation::hold`). `Room::reserved` acrescenta a posse do volume, como `Room::open`. Com as duas travas, o nome é conferido de novo, porque no layout separado o volume é achado por caminho. A diferença é `PermissionDenied`, nunca `WouldBlock`, que `open_or_show` repete. session_control.rs não precisou mudar.

**Descartadas.** Comparar só ao fim travaria o substituto. Geração no FIFO mudaria o protocolo. Comparar mtime recusaria a sessão que remove o próprio FIFO.

**Linha 15 de [triagem_shutdown_d914](triagem_shutdown_d914.md).** Em `visual_request/dispatch.rs`, o adaptador que fechou só a própria escrita fazia `shutdown(Both)` falhar e o `join` esperar por ele. O piloto com socket real reproduziu a espera. A saída usa `platforms::unix_stream::retire`. A montagem de visual_dispatch.py recebeu a função transferida, sem mudar oráculos.

| Controle | Red | Green |
|---|---|---|
| R248-OCL1 test_foreground_replaced | 101126.ZW3Xh0OC | 101152.ZdhfA9f5 |
| R248-OCL2 test_background_replaced | 101130.nSYd3rsY | 101154.7OZld82e |
| R248-OCL3 test_volume_release | controle, 101130.BxAEZsBL | 101155.PY4LjK9S |
| R248-OCL4 test_pressure_and_show | controle, 101131.o5e5DJUO | 101155.9yectUwW |
| R248-OCL5 test_generation | controle, 101131.Vs3gabAV | 101156.HYnf9CG8 |
| R248-OCL6 test_volume_replaced | 101209.xFFGC7FP, sem a segunda conferência | 101210.eksKd8Re |
| R248-SHR1 test_half_closed | 101231.wTs6tDMm | 101245.fV6SEzbH |

**Limites.** OCL5 confirma que a troca de dono no mesmo diretório não produz segundo pedido, mas o cliente ainda espera o novo dono sair ou os 40 s. Distinguir donos no mesmo inode exigiria geração no protocolo. Uma troca de ida e volta entre duas conferências não é observável. R246 test_visual fica vermelho por congelar os corpos de visual, ver handoff. Sem cargo, app ou medição de tempo. **Reversão.** Voltar `wait_closed(dir)` e juntar `hold` a `reserve` e `reserved` a `open`. Na linha 15, voltar o `shutdown(Both)`.
