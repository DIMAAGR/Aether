# AET-244 · Produtor para o adaptador TLS

28/12/2026 · base da coleta `8cff94c0`, árvore conferida e execução em `d2e6c1cf`. macOS 27.0 26A428 arm64, SDK 27.0, rustc 1.100.1 20ddd0171. Alterações em [producer.rs](../../../src/core/services/telemetry/producer.rs) e [session.rs](../../../src/core/services/telemetry/session.rs) sobre o [ciclo de captura](tdd_sessao_perfil.md). Sem Cargo, bateria, legado ou benchmark.

## Contrato de posse

O adaptador pode guardar `Capture::owned_producer(thread, trace) -> Producer<'static>` no armazenamento local da thread. A duração estática permite que a referência à captura termine antes da destruição do produtor. A pilha continua local, sem Send, Sync ou unsafe novo. Cada thread registra o produtor uma vez. O código medido só toma um empréstimo imutável do slot para permitir escopos reentrantes. O adaptador precisa restaurar a associação anterior e liberar o vínculo ao encerrar a coleta, inclusive em unwind.

- Um único tipo interno Link representa desligado, empréstimo e Arc. O caminho desligado continua sem relógio. O produtor local preserva a restrição de vida vinculada à captura e não modifica contadores de referências. O produtor para TLS incrementa a contagem uma vez na criação. Cada evento usa uma referência à Session, sem clonar o Arc, realizar alocação explícita para o vínculo ou obter mutex do registro.
- Trocar todos os empréstimos por Arc também permitiria tomar apenas uma referência por evento se todo consumidor conservasse o produtor durante a sessão. Essa condição não é necessária para o consumidor de escopo curto. Unificar na forma proprietária cobraria duas operações de contagem por criação e retirada, além de perder a garantia estática de fechamento local. O empréstimo permanece disponível. A captura ativa agora mantém uma alocação Arc por sessão. Há seleção do vínculo e leitura atômica de revogação na emissão. O impacto temporal requer a bateria específica.
- Ao soltar o dono, nenhum empréstimo dele pode criar outro produtor. Os Arcs restantes só podem desaparecer. Sem eles o fechamento do emissor acorda o dreno normalmente. Se houver um vínculo retido, a captura o revoga. O dreno verifica esse estado a cada espera de até 25 ms, faz uma passagem limitada pela fila e rotula o JSON com `fragmented=true`. A espera de finish permanece limitada a 250 ms. Nenhuma emissão iniciada depois da revogação lê relógio ou entra em outra geração. Uma emissão já em andamento pode coincidir com o corte, por isso o tempo próprio parcial fica indisponível.
- Uma referência permanentemente vazada pode conservar a alocação de sessão e recursos do canal limitado até o fim do processo. Ela não conserva o consumidor nem a autoridade de coleta. Não há garantia de recuperar memória de handles deliberadamente esquecidos. A limpeza do slot é parte do contrato do adaptador.

## Evidência focal

Os sufixos abaixo pertencem a `~/.local/share/aether-context-tools/logs/run-20261228-`. Cada diretório preserva stdout.log, stderr.log e exit.txt. Em cada invocação foi selecionado exatamente um caso, zero ignorados, 17 filtrados. Tempos exibidos pelo libtest de 0,00 s são insuficientes para inferir sobrecarga.

| ID e caso | Red 101 | Green 0 | Refactor 0 |
|---|---|---|---|
| P244-12 owned_tls_preserves_tree | 165202.doAaKljq · controle desligado entregava zero dos dois intervalos | 165249.DKpirQPH · árvore com filho, pai, seis unidades próprias e fechamento completo | 165335.36lHNlEA |
| P244-13 finish_revokes_retained_producer | 165205.QWOwRGMo · perdeu o evento anterior ao corte | 165243.cgttFeGC · preservou uma marca, revogou chamadas seguintes e isolou a nova captura | 165337.XKC1jMgS |

A primeira tentativa de Green em P244-12, 165237.9JlFo2Uj, chegou aos dois eventos mas falhou no tempo próprio, status 101. A fixture dependia da limpeza TLS automática ao sair de [thread::scope](https://doc.rust-lang.org/std/thread/fn.scope.html). O Rust permite que os destrutores continuem depois do retorno. A prova passou a aguardar [ScopedJoinHandle::join](https://doc.rust-lang.org/std/thread/struct.ScopedJoinHandle.html#method.join), que espera os destrutores, e a imprimir o JSON sintético se o cálculo falhar. Os resultados esperados foram preservados. Esse contrato de sincronização explica por que o fechamento podia observar um vínculo ainda vivo. O log inicial não mediu o instante do destrutor. A refatoração unificou os três estados em Link. O controle anterior P244-07 com empréstimo e fila unitária foi repetido seletivamente em 165342.B1tZmcTy, status zero.

Harness temporário privado em `target/p244producer.URJ60pfd`. A primeira montagem usou o intervalo antigo de process.rs após deslocamento de duas linhas, 165148.POIo4mS0, falha de compilação sem Red. A [receita anterior](tdd_sessao_perfil.md#reprodução-isolada) continua válida usando o corpo completo de entropy nas linhas **468–476** de process.rs dessa revisão. Compilações com status zero em 165159.0gGcm6O6, 165234.HdkJKs8r, 165248.JGEPXkXo e 165332.ZzX8xSWO, com cinco avisos de imports e funções sem uso nos excertos do harness. Exemplo de reprodução com d apontando para a montagem privada.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal rustc --extern libc=target/debug/build/libc/355b5906a35eb1fc/out/liblibc-355b5906a35eb1fc.rlib --remap-path-prefix="$PWD/"= --edition 2024 --test --cfg 'feature="telemetry"' "$d/harness.rs" -o "$d/harness"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal "$d/harness" core::services::telemetry::session::reconstrucao_capture::owned_tls_preserves_tree --exact --nocapture
```

Para P244-13 substituir apenas o último componente por finish_revokes_retained_producer. Em reversão desconectar o adaptador TLS antes de remover a forma proprietária e manter o produtor local e os controles de autorização. Nenhuma opção de usuário ou configuração persistente foi introduzida.
