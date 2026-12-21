# Transporte síncrono · AET-169

## Reentrada durante chamada síncrona (G3.1)

O transporte devolve INVALID_OPERATION (-38 em STATUS_CODE) ao pedido síncrono reentrante e segue aguardando a resposta original. O primeiro consumidor é a transferência de janela G12.4ah. host_service::run conserva SLOT 0 e call_void recebe em HELD_SLOT 1. A resposta reentrante usa o mesmo TID e libera antes apenas o buffer recebido. Não houve necessidade do terceiro slot do patch. domain::send_call só relaciona o retorno síncrono ao chamador e context_transport::eligible_transaction exige endpoint e ticket e adia mortes e oneway independentes. Nenhuma morte é descartada pelo novo ramo. O teste usa par UnixStream, duas reentradas sucessivas, verificação da ordem de liberação e resposta, depois sucesso ou DeadReply. Prova local do cliente com par simulado. Confirmar FIFO, mortes e chamadas aninhadas reais em D.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (709 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 131931.9zaTnagG, 131931.v4jHylwW, 131959.24w9UbJk e 132005.RyPsuvCX. Saídas zero. Sem boot ou aceite.

## G3.2 · Dois participantes no broker local

20/12/2026 · macOS ARM64, Rust release com keystore. Em binder/context_transport/tests.rs dois pares UnixStream ligam Domain::remote a serve_endpoint e Authority. Identidades HostedActivity e VisualProbe da mesma fixture, com o mesmo número de nó em tabelas distintas. Transferência inicial simulada, vigilância de morte pelo HostService e política de teste com respostas finitas e conferência byte a byte das consultas binder call. Não prova a política de produção.

- Notificações 13, 4, 13 para o nó anônimo chegaram na ordem, com PID zero e UID de origem. Segundo TID e slot livre não receberam a próxima antes de free_buffer. A contenção existente vale para todo o endpoint.
- Na volta, HostService::run despachou 6, 2, 9 em um único fio com SID do app, sem resposta. Sem pool adicional. O teste de transporte não mede paralelismo entre nós.
- Chamadas síncronas 31 e 32 e retornos 33 e 34 obedeceram aos TIDs originais. O terceiro não recebeu a transação aninhada nem as respostas. O tratamento da reentrada na autoridade segue G3.1.
- EOF em cada direção com chamada em curso devolveu DeadReply antes de Death e DeathCleared uma vez após confirmação e liberação. Em D repetir com o ciclo real do app e em G medir o custo.

Evidence-run em 20/12, três primeiros casos 170620.GnkqfdyR. Formatação 170721.1q4LKYrD, biblioteca 170721.Kx0dRsTW (735 aprovados, 17 ignorados), Clippy all-targets com e sem keystore 170808.KyLugatD e 170818.N1xyHJgN. Saídas zero.
