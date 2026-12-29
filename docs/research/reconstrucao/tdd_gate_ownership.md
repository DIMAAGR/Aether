# AET-165 · Decisão de posse para os 17 Gates sem snapshot do dono

Base be2f97b1. Complementa o [catálogo](catalogo_gates_d914.md) e o [contrato de inspeção](gates.md). Nenhum código de produto mudou. Decisão por leitura do dono, sem prova de execução.

**Critério.** Um snapshot só se justifica quando a posse começa e termina dentro da vida do processo do dono e nenhuma outra fonte mostra essa transição. Compartilhar entre consumidores reforça o caso, pela contagem. Quando o recurso termina com o processo ou com o descritor, a coleta já é o fim e um snapshot repetiria o marco. PID, etapa e prontidão nunca viram posse. O leitor mostra "sem observação do dono" enquanto ela não existir.

Siglas: V `src/core/app/activity/visual`, A `src/subsystems/android`.

| Gate | Decisão | Motivo e, se houver, observação mínima no dono |
|---|---|---|
| session.environment | Excluir | `V/reservation.rs::hold` obtém um lock exclusivo de arquivo. Há zero ou um dono, sem contagem, e o segundo pedido recebe WouldBlock. O kernel solta o lock com o descritor. |
| binder.authority | Excluir | O domínio existe com a sessão do broker. O saldo por oferta já tem fonte própria em [END e OR](gates.md). Um total de nós não diria a quem pertencem. |
| binder.names | Excluir | Diretório de nomes, sem recurso físico por consumidor. Um lookup não retém a oferta. A referência resultante já é contada no domínio. |
| storage.volume | Observar | Concessão de uso único em `A/vold/session.rs`. Emitir em `prepare` aceito (ativo) e em `revoke` a partir de `Prepared` (liberado). `reset` só admite `Pending` e não adquire nada. No máximo um ciclo por sessão, então a geração é 0 ou 1. Sem caminho nem usuário. |
| package.catalog | Excluir | Os pacotes persistem e não são posse da sessão. A parte volátil é referência Binder, coberta por END e OR. |
| keystore.custody | Observar | `Store::operation` é a única posse temporária. Nasce em `A/keystore/operation.rs` e acaba ao concluir ali, em `dispatch` e `released` de `mod.rs` e na revogação em `store.rs`. Comparar antes e depois da transição na thread de despacho. Só estado e contagem 0 ou 1. Nunca alias, nó, tamanho ou resultado. |
| keystore.gatekeeper | Excluir | `A/gatekeeper.rs::query` responde na mesma chamada e nada conserva depois dela. Não há estado a observar. |
| runtime.managed | Excluir | O heap e os serviços acabam na coleta do processo, que o supervisor já registra. Contar serviços do SystemServer não indicaria consumidores. |
| power.health | Excluir | Trabalhador sem recurso próprio além das inscrições, já observadas em `power.health.notifications`. |
| memory.pressure | Observar | `A/lmkd/registry.rs::Registry`. Emitir na passagem de vazio para não vazio em `register` e na volta em `remove`, `purge`, `retain` e `update`. Contagem de registros. O PID é chave da tabela, não identidade no relato. |
| network.control | Observar | `A/netd/control.rs::Control::apply` já tem geração. Emitir em `Activate` aceito. A saída é a queda do `Arc<Mutex<Lease>>`, então o fim pertence a um `Drop` do `Lease`, nunca à próxima consulta. |
| content.provider | Excluir | O host é um processo com coleta. A retenção de Settings é uma tabela por chave cujo fim é o do dono, sem contagem de leitores que os aplicativos informem. |
| audio.policy | Observar | `A/audio/identity.rs::Sessions` conta referências por cliente autenticado. Emitir na primeira aquisição e na última saída em `acquire`, `release`, `clear` e na remoção do cliente. Contagem agregada, sem ID de sessão. Não afirma dispositivo físico. |
| display.authority | Excluir por ora | `A/display/window_authority.rs` tem conexões, cena e foco com fins distintos. Um único estado ativo seria falso. Sem recurso do host sob essa autoridade. Rever se houver uma pergunta concreta do Inspector. |
| display.buffers | Observar | `A/graphics_allocator.rs::Allocator::allocate`, onde `outstanding` e `remaining` mudam. Relatar quantidade e bytes no fim da alocação. O EOF só é visto na próxima, logo o relato deve dizer "conciliado na alocação" e não prometer saldo atual. Não ler sockets para inspecionar. |
| display.presenter | Excluir | Uma janela por processo de preview. O fim é a coleta. Os recibos de imagem são de outro passo e não indicam posse. |
| app.process | Excluir | O processo é o próprio recurso. Spawn e coleta são do supervisor. Fechar o preview não confirma a morte. |

Resultado: 11 exclusões e 6 observações mínimas, em storage.volume, keystore.custody, memory.pressure, network.control, audio.policy e display.buffers.

**Condições para implementar.** Reusar o destino de append já concedido pelo broker, como em Health, sem dar escrita a outro trabalhador por conveniência. A geração aumenta só na aquisição inicial de cada ciclo. Sem linha para leitura repetida. Relato que falha não altera a autoridade nem a resposta. Cada dono precisa dos casos R165-01 a R165-07. Isso exige mudar concessões do Core, fora desta frente, e está no handoff.

**Alternativas recusadas.** Um registro central de Gates, por duplicar a posse. Deduzir liberação pelo fim do processo quando o recurso pode acabar antes. Amostrar `outstanding` por tempo, porque leria os sockets do dono.

**Revisão.** Reabrir uma exclusão se o recurso ganhar um segundo consumidor ou passar a ser liberado antes da coleta.
