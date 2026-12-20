# Transporte síncrono · AET-169

## Reentrada durante chamada síncrona (G3.1)

O transporte devolve INVALID_OPERATION (-38 em STATUS_CODE) ao pedido síncrono reentrante e segue aguardando a resposta original. O primeiro consumidor é a transferência de janela G12.4ah. host_service::run conserva SLOT 0 e call_void recebe em HELD_SLOT 1. A resposta reentrante usa o mesmo TID e libera antes apenas o buffer recebido. Não houve necessidade do terceiro slot do patch. domain::send_call só relaciona o retorno síncrono ao chamador e context_transport::eligible_transaction exige endpoint e ticket e adia mortes e oneway independentes. Nenhuma morte é descartada pelo novo ramo. O teste usa par UnixStream, duas reentradas sucessivas, verificação da ordem de liberação e resposta, depois sucesso ou DeadReply. Prova local do cliente com par simulado. Confirmar FIFO, mortes e chamadas aninhadas reais em D.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (709 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 131931.9zaTnagG, 131931.v4jHylwW, 131959.24w9UbJk e 132005.RyPsuvCX. Saídas zero. Sem boot ou aceite.
