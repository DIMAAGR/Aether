# AET-249 · revisão de context_transport

Leitura na árvore de `96e3a26f` das 2.180 linhas de `src/subsystems/android/binder/context_transport.rs`, incluindo os controles locais, e dos trechos indicados dos vizinhos. O inventário filtrado atribui ao arquivo 52 corpos de produto e 900 registros `call-edge`. São sítios sintáticos, incluindo closures e chamadas aninhadas. Não medem frequência em execução nem tempo. Não houve alteração do produto, compilação ou execução de casos nesta revisão.

**Decisão proposta para o registro de métodos.** 41 corpos `kept`, um `changed` anterior (`supervise`, ver [R249-B1/B2](tdd_papeis_binder.md)) e dez pendentes. Não marcar as propostas como implementadas. As linhas distinguem os dois `new` e os dois `serve`.

## Caminho e proprietários

- O Core prepara o domínio em `core/app/activity/direct_domain.rs` 317. Há outras composições em `subsystems/linux/mod.rs` 202, 224, 254 e 448. O supervisor classifica o conjunto antes de distribuir sockets. `Authority` decide política, identidade, concessões e encaminhamento. O transporte enquadra cada operação e conserva a pilha do TID, os slots e a posse de cada participante.
- No worker, `subsystems/linux/binder.rs` 376, 518, 660 e 821, `binder/bridge.rs` 210, 470, 540 e `binder/host_service.rs` 200, 320, 599, 681, 700 estão entre os sítios de envio e espera. `Domain` 535–548, 617–674 seleciona o dono remoto. O mutex do socket delimita a escrita inteira, direitos e resposta correlata. Não há ID de correlação independente no protocolo. A espera externa por eventos do host ou EOF do pipe ocorre depois de devolver o canal e pode ter de repetir a consulta.
- O supervisor abre threads de escopo para endpoints, compositor, publicação de prontidão e participantes de propriedades. Chegadas tardias e início autorizado de artd geram seus próprios atendimentos. O thread de `serve_endpoint` lê sequencialmente os comandos daquele socket e não substitui o TID enviado pelo worker. A política Selinux e o destino de cada transação vivem fora da máquina de enquadramento.
- `parcel::Endpoint` controla inbox, notificações e objetos. `platforms/macos/unix_rights.rs` 28–33 e 95–108 cuida de SCM_RIGHTS, inclusive recibo extra para sockets em trânsito. O ACK de VSYNC é uma confirmação do protocolo de exibição. Não eliminar uma confirmação porque há outra na plataforma.

## Matriz por método

### RemoteContext

| Linha · método | Decisão | Chamadas e efeito |
|---|---|---|
| 72 `new` | kept | Verifica o peer, põe o canal em modo bloqueante, configura dois sentidos com 3 s e envia PID antes do ELF. Leituras e escritas têm opções independentes. |
| 86 `disconnect` | kept | Recupera posse mesmo com mutex envenenado para desligar ambos os sentidos. Pode esperar por uma operação que já possui o mutex. |
| 91 `install` | kept | Array de 21 bytes, flags e dois u64. A resposta decide aquisição, não a simples escrita. |
| 100 `release` | kept | Pede retirada do lease, sem reter resultado durante destruição. Diferente da desconexão final. |
| 104 `require_manager_policy` | kept | Consulta de autoridade do manager. Mesmo mapeamento de 169, autorização distinta. |
| 112 `compute_access` | pendente | Reserva 3+n e escreve 11+n. Falta o TID de oito bytes. As três consultas a len são constantes. Ver B3. |
| 129 `network_control` | kept | Quadro fixo e resultado aninhado. Erros completos preservam o canal e status desconhecido o revoga. |
| 158 `display_descriptor` | kept | Lê 32 bytes somente com status zero. Não armazenar a concessão como prova futura. |
| 169 `require_verity_policy` | kept | Um pedido de política de verity. Compartilhar a decisão com a do manager alteraria a autoridade. |
| 177 `watch_display` | kept | Recebe o descritor marcado apenas no sucesso. Negativa difere de enquadramento inválido. |
| 185 `connect_zygote` | kept | Usa o leitor comum e delega a autorização de processo ao broker. |
| 189 `connect_lmkd` | kept | Cliente sem posse do lado servidor. |
| 193 `connect_display_vsync` | kept | Usa o mesmo leitor, com ACK próprio antes de devolver o stream. |
| 197 `display_refresh_hz` | kept | Leitura de quatro bytes após status. O display pode ser revogado entre chamadas. |
| 208 `serve_lmkd` | kept | Solicita a extremidade servidora, cujo encerramento implica retirada do serviço. |
| 212 `receive_stream` | kept | Status 2, 6 e 7 têm semânticas distintas. Transfere a posse do arquivo uma vez e confirma só VSYNC. |
| 228 `admit_process` | kept | Resposta tem identidade fixa, tamanho, nome UTF-8 e aviso de saída. O vetor de nome passa para String sem duplicar bytes. |
| 251 `suspend_blocker` | pendente | Nome validado por u8, dois bytes fixos, quatro combinações. Vetor cresce para todo nome não vazio. Ver B3. |
| 270 `submit_parcel` | pendente | Prefixo, serialização, direitos e limpeza. O crescimento depois do payload merece prova específica. Ver B4. |
| 302 `thread_exit` | pendente | Nove bytes em Vec inicialmente de um byte. Ver B3. |
| 314 `receive_parcel` | pendente | Treze bytes fixos de pedido. Nos 32 bytes de metadados, `word(28)` é decodificado para o campo flags e para o leitor do parcel. Calcular uma vez é possível, mas o compilador pode já fazê-lo. Ver B3. |
| 385 `looper_entered` | kept | Um byte e aceitação estrita. |
| 392 `death_notification` | kept | 14 bytes em array. Criar aviso, limpar por handle e confirmar morte por cookie não são duplicatas. |
| 417 `acknowledge` | pendente | 18 bytes para tipo, binder e cookie. Ver B3. |
| 429 `retire` | pendente | Dez bytes, distinguir retirado, ainda em uso e proibido. Ver B3. |
| 440 `free_buffer` | kept | Liberação orientada pelo slot, separada do recebimento e da baixa da referência remota. |
| 447 `node_counts` | kept | Dois u32 diferentes, forte e fraco. O status protege o acesso a contagens. |
| 465 `change_reference` | kept | Array fixo. Operações podem ser contadas e não devem ser condensadas. |
| 477 `request` | kept | Traduz os estados de instalação e liberação, sem confundi-los com erros genéricos de rede. |
| 487 `exchange` | kept | Encaminha a operação sem parcel à mesma seção de serialização. |
| 495 `exchange_with_file` | pendente | Serializa escrita, anexos, primeiro byte e continuação da resposta. Conserva erros por tipo, incluindo WouldBlock. Avaliar enquadramento parcial e espera sob lock em B7. |


### Supervisor, servidor e entrega

| Linha · método | Decisão | Chamadas e efeito |
|---|---|---|
| 537 `read_access_frame` | kept | Decodifica u16 e limita a 768 antes da alocação. A resposta transfere o vetor ao chamador. |
| 549 `slot_frame` | kept | Array de cinco bytes, sem crescimento. |
| 556 `read_slot` | kept | Um u32 por comando, com limite de 32 slots de `binder/mod.rs` 62. |
| 566 `policy_error` | kept | Mapa local de erros. Nem todo opcode aceita todas as saídas. |
| 578 `request_artd` | kept | Dois timeouts de 2 s para sentidos diferentes, novo par e entrega de uma ponta. Status de processo já vivo descarta o par. Mover os timeouts para a criação do controle requer provar exclusividade do socket e preservar o momento de falha. |
| 681 `RevokeDisplay::drop` | kept | Revoga inclusive durante unwind. Cada guarda protege um prazo diferente. |
| 705 `ManagerChannel::new` | kept | Sem alocação de elementos enquanto a lista estiver vazia. |
| 713 `ManagerChannel::subscribe` | kept | Canal próprio por observador. Compartilhar um único receptor perderia o broadcast. |
| 719 `ManagerChannel::serve` | kept | Executa a publicação antes de avisar. Falha ou cancelamento desconectam os assinantes sem sinal positivo. |
| 785 `supervise` | changed anterior | Conservar classificação de R249-B1/B2. Três guardas de revogação pertencem a manager, compositor e cliente. As esperas usam assinatura no modo hospedado e verificação periódica de 10 ms no outro. `alive` e `manager_is_listening` são reavaliados depois da espera. Os joins pertencem a workers diferentes. |
| 1051 `serve` | kept | Primeiro byte diferencia cancelamento de PID truncado. Confere identidade Darwin após o handshake. Endpoints locais exigem PID próprio e não ganham membership. Nos demais, ausência de peer coincidente pode seguir sem membership, o que não equivale a autenticação. Chamadas a `serve_endpoint` são alternativas com e sem publicador. |
| 1143 `serve_endpoint` | pendente | Dono de pilhas, slots, referências assíncronas, lease, LMKD, zygote e bloqueadores no endpoint. Ver análise por operação e B3–B7. |
| 1749 `send_death` | kept | Nove bytes fixos. Códigos 11 e 12 distinguem morte e cancelamento confirmado. |
| 1756 `send_parcel_files` | kept | Arquivo, leitor gráfico, crédito e par de tube são posses distintas. Preservar ordem e cardinalidade em cada espécie. |
| 1774 `send_received` | pendente | Escreve cabeçalho antes do codec. Controlar falha local de validação após prefixo e avaliar redução de escritas sem duplicar payload. Ver B7. |
| 1798 `TransactionFrame::caller` | kept | Só Inbound é chamador disponível. Outbound identifica a espera por resposta. |
| 1806 `eligible_transaction` | kept | Verifica ticket e identidade de endpoint juntos. `Arc::as_ptr` em braços exclusivos. Profundidade limita callback reentrante, não recusa a resposta pendente no limite. |
| 1836 `notify_dead` | kept | Primeiro encerra frames, depois drena fila. O parâmetro closing altera o tratamento de controle. |
| 1847 `notify_undelivered` | kept | Somente chamadas síncronas ainda na fila precisam de Dead. |
| 1858 `notify_frames` | kept | Notifica Inbound já retirado da fila. Não duplicar notificação para Outbound. |
| 2014 `late_pickup` | kept | Lê `elapsed` para cada chamada. Somente o log exige espera de pelo menos 100 ms. O comentário de custo nulo não demonstra ausência de leitura do relógio. |

## Leitura da máquina do endpoint

| Linhas | Efeitos a preservar e custo |
|---|---|
| 1143–1207 | Um Netd Peer, conjunto de bloqueadores, pilhas por TID e slots por endpoint. Só sete comandos carregam TID positivo. THREAD_EXIT encerra frames, cancela mensagens e zera a associação do TID assíncrono sem liberar o slot antes de FREE_BUFFER. |
| 1208–1299 | Rede decodifica antes de exigir membership autenticada e chamar `network.apply`. Os retornos estendidos têm tradução própria. Consulta, vigia, frequência e VSYNC de display têm efeitos diferentes. O socket VSYNC retém dono até ACK, muda o timeout temporariamente e encerra ao receber marcador indevido. |
| 1300–1360 | Conectar zygote exige controle, autenticação e autorização. LMKD tem concessões e retirada separadas. ADMIT_PROCESS constrói outro Vec a partir de um byte. Conferir a garantia de nome representável por u8 antes de priorizar reserva. A validação do ID de exibição precede eventual `display.take()`. |
| 1361–1436 | Nome vazio só para autosuspend. Liberação pelo dono continua possível sem nova consulta de política. `SuspendBlockers::change` ainda valida NUL, tamanho e limite de chaves. INSTALL cria lease sob decisão de Authority. RELEASE remove lease, slots, delegação e frames com `closing=false`. |
| 1437–1525 | COMPUTE_ACCESS usa o chamador do topo ou delegação assíncrona do mesmo TID. `Authority::compute_access` 715 restringe a delegação. CALL e REPLY decodificam corpo antes de validar flags. Limite de cadeia 16. Uma resposta só retira o topo após envio aceito. `Authority::send_call` 1007 e `send_reply` 1331 decidem objeto, transferência, FDs e autorização. |
| 1526–1644 | Ocupação do slot é verificada antes de remover mensagem. Apenas o primeiro trabalho elegível sai. Um one-way ativo bloqueia o próximo até FREE_BUFFER. UID e SID são do principal, PID de one-way é 0. Os dois `send_received` atendem chamada e resposta, nunca duas vezes para a mesma entrega. WAIT_FOR_WORK só segue para quem pediu espera externa. |
| 1645–1729 | Liberar buffer larga referências antes de acordar leitores. ACK valida o tipo. Retirada de nó pertence ao bridge autorizado, contagens exigem dono do contexto. Watch, confirmação de morte e cancelamento usam estados diferentes. Status final passa por uma só escrita nos braços sem resposta própria. |
| 1730–1747 | Saída por EOF, retorno antecipado ou falha de resposta passa pela limpeza final. Mesmo após RELEASE, pode haver nova instalação ou mensagens de controle. `Endpoint::drain(false)` conserva trabalho de nó e morte, enquanto `drain(true)` termina a inbox. Não colapsar os dois caminhos. |

Em `domain.rs` o caminho remoto de `compute_access` consulta a política sob mutex. Em `send_call` o contexto e a política também são protegidos durante decisões e transferência. A exigência da [tarefa 249](../../../tasks/249-autoridades-android.md) sobre locks durante chamadas externas continua pendente de auditoria de escopo e ordem. Não confundir exclusão do escritor do protocolo com autorização para manter locks de estado através de callbacks.


## Propostas TDD, sem execução

Os identificadores B3–B7 organizam hipóteses posteriores a B1/B2. Registrar os seletores oficiais separadamente antes de executar. Preparar piloto de rustc temporário com um unittest Python por vez, corpos de produto e contador de alloc e realloc. Validar bytes e semântica antes de exigir menor custo. Cada Red precisa falhar na divergência prevista, e não por compilação da fixture.

### B3 · quadros de solicitação e resposta pequenos

- `compute_access` escreve opcode, TID i64, tamanho u16 e bytes. Reservar 11+n depois de validar 768. Red com contador de crescimento e comparação independente para 0, 1 e 768. Com 769, nenhuma troca ou alocação. Resposta com tamanho truncado ou excessivo deve manter o tratamento de erro.
- `thread_exit`, `receive_parcel`, `acknowledge` e `retire` usam tamanhos conhecidos de 9, 13, 18 e 10. Trocar os Vec temporários por arrays locais com offsets explícitos. Verificar ausência de alloc e realloc antes da troca, TID integral, prioridade de NODE_WORK sobre waitable, ambos os valores de force, status de recusa e números de borda.
- `suspend_blocker` admite até 255 bytes em nome. Avaliar array de 257 com fatia inicializada e envio apenas do comprimento efetivo. Conferir vazio e nome em ambos os sentidos, limite, excesso e fronteira com a decisão do dono. No servidor, o nome recebido e o frame de 19 bytes de NODE_WORK são candidatos separados. Não inferir ganho de latência ao trocar heap por inicialização de array.
- Recusar a alteração se algum opcode, byte, status ou momento da validação mudar. Reverter cada grupo sem tocar no leitor do outro lado.

### B4 · envelope de envio de Parcel

`submit_parcel` escreve 21 bytes fixos. O codec em `parcel.rs` 1248–1339 escreve dois bytes, 8 por offset, 4 de comprimento, n de corpo e eventual sufixo. O sufixo mede 8 em Fonts e Graphics, 12 em Drawing, 4 em Profile, 36 em Settings e zero sem região. A montagem em Vec iniciado com um byte precisa crescer. Crescer novamente depois de copiar payload sensível pode mudar a alocação antes da limpeza final. Não há medição de vazamento.

- Reservar uma capacidade limitada de antemão, cobrindo no máximo 256 KiB e 64 offsets, inclusive quando o valor informado for inválido. Evitar uma segunda classificação de espécie e manter todas as rejeições do codec de produção. Uma folga de até 36 bytes só para região presente é opção de menor acoplamento, fiscalizada com testes das cinco variantes. Não usar cache, buffers globais ou novo staging.
- Red com envio CALL e REPLY, tamanhos zero e limite, múltiplos offsets e as espécies de região. Contar alocações e realocações apenas durante a montagem. Verificar bytes independentes em ordem little-endian, nenhum envio para valor inválido, uma única entrega da mesma referência de parcel ao ponto de transferência. Preservar a chamada de `wipe` após troca inclusive em erro, nos dois motivos de limpeza, sem instrumentar conteúdo privado. Usar só bytes sintéticos.
- Nenhuma alteração de `parcel.rs`, política de FD, transferência de direitos ou momento de autorização. Manter os limites e a limpeza. Não atribuir ao piloto cobertura do domínio ou da troca real de descritores. Reverter a reserva se o contrato se afastar do codec.

### B5 · elegibilidade da fila, fora do transporte

Em `parcel::Endpoint::receive` 941–983, quando há espera externa e mensagem elegível sob o mesmo guard, `any` acha a primeira posição e `position` repete o percurso antes de remover. Hipótese de 2k → k visitas para a primeira elegível na posição k, contando a partir de 1. Medir com fila mista e predicado contado. Sem elegível, conservar a instalação do pipe sob o mesmo lock. No caminho condvar não carregar índice por cima de uma espera que solta o mutex. Testar morte, destino de callback, remoção da última mensagem e marca de notificação, wake simultâneo com evento do host, concorrência e timeout. Não alterar limites de `Inbox::admits` nem ordem da fila.

### B6 · pilhas e tickets

`stacks.entry(tid).or_default()` em receive materializa pilha antes de saber se haverá frame. Os braços que fazem continue, incluindo espera externa, pulam a remoção comum de pilhas vazias. Isso não prova crescimento ilimitado em produção, pois há THREAD_EXIT e operações posteriores. Medir pico e saldo por TID sob churn, com recepção sem mensagem, entrega assíncrona e conclusão de resposta. Provar que a remoção antecipada de uma pilha vazia não afeta o marcador assíncrono por slot ou o TID de retorno. Um CALL one-way também cria `Arc<()>` sem empilhar Outbound. Avaliar usar Weak vazio somente após garantir a ausência de todos os consumidores do ticket. `Message::destination` e `Authority::send_call` filtram retorno síncrono, mas auditar também tracing e cancelamento. Recusar se surgir resposta órfã, retorno para outro TID ou alteração na profundidade 16.

### B7 · enquadramento e concorrência

`exchange_with_file` desliga o canal quando falha o envio ou a primeira leitura. Após o primeiro status decide pelo ErrorKind. Um erro de leitura intermediária pode pertencer a uma classe também usada por uma negativa legítima. Testar separadamente status 2 completo, status inválido, prazo após parte do corpo e descritor sem marcador. Conferir resultado da operação seguinte e revogação do lease. A rede já separa erro de domínio de falha de transporte. Uma conversão global seria mudança de contrato, a decidir por opcode. `send_received` escreve 33 bytes antes da validação do parcel e depois direitos e contexto. Simular falha local e I/O parcial em cada fronteira. Avaliar pré-validação compartilhada com o codec apenas se a prova precisar dela. Não repetir transação de resultado ambíguo nem liberar o mutex entre pedido e resposta.

### Controles já existentes, não executados

Linhas 596–677 cobrem papéis e tela viva, 731–773 publicação condicionada, 1112–1141 posse local, 1872–1899 status de rede, 1901–2009 escopo de exibição e ACK abandonado. O peer de 2032–2087 preserva o slot externo enquanto recusa callback. O laboratório de 2094–2180 fornece autoridade permissiva, canal e guarda de encerramento. `context_transport/tests.rs` separa espera de one-way até free, callback aninhado, morte, host de um só runner e espera fora do canal. São referências para planejar contraprovas novas. Nenhum caso listado demonstra isoladamente integração real de SystemServer ou política de produção.

## Próxima unidade · tamanho e validação no dono do codec

Revisão de desenho em `22f91173`, com os resultados locais de [R249-BUF1 a BUF4](tdd_transport_buffer.md). Nenhuma implementação adicional nesta seção. O inventário de chamadas identifica dois usos de produto de `parcel::write_parcel`: `RemoteContext::submit_parcel` 296 monta um vetor antes do envio, enquanto `send_received` 1799 escreve diretamente no canal. O segundo uso também chama `write_payload` para o contexto de segurança após direitos de arquivo. As obrigações são diferentes.

### Problema confirmado

O pedido agora cresce zero vezes nos pilotos, mas `submit_parcel` 282–290 voltou a conhecer os limites de corpo e offsets já aplicados em `parcel.rs` 1248–1251. Reserva 36 bytes para qualquer região. O excedente solicitado é 28 para Graphics ou Fonts, 24 para Drawing, 32 para Profile e zero para Settings. Um corpo permitido com combinação inválida de espécie pode reservar o vetor completo antes de ser recusado. `write_payload` testa novamente MAX_PARCEL para o corpo depois da validação inicial. Ele também tem um consumidor independente, por isso remover sua verificação pública sem separá-los quebraria a fronteira.

### Alternativas

1. **Recomendada: preparação privada no codec.** Um valor de curta duração em `parcel.rs` empresta o Parcel imutável, valida uma vez e guarda a espécie, o comprimento u32 validado do corpo e a representação do sufixo. Usar um construtor privado ou campos privados e visibilidade `pub(super)` só para operações que o transporte precisa. Não clonar o Parcel, seus FDs ou o corpo. Manter as atuais prioridades de espécie, erros e ordem das validações, inclusive `check_tube`. Não revalidar no escritor de um plano já preparado.
2. **Auxiliar de tamanho separado.** Mover a fórmula para `encoded_len(&Parcel)` melhora a fronteira superficial, mas uma nova classificação na escrita repete checagens e permite divergência entre tamanho e bytes. Só serve se compartilhar a mesma preparação.
3. **Passagem de contagem com Write.** Um sumidouro contador reutiliza o escritor, mas valida e percorre offsets duas vezes. Com 64 offsets e corpo grande, não escolher sem medição de CPU e prova de que nenhuma etapa tem efeitos externos. Também não resolve por si só a duplicação da validação.
4. **Vetor completo também para entrega do servidor.** Evitaria a escrita de prefixo antes de detectar formato local inválido. Entretanto criaria cópia e retenção de até centenas de KiB para cada entrega, inclusive as marcadas para limpeza, sem garantir atomicidade de socket ou direitos. Preferir manter a escrita direta para o servidor.

### Forma exata sem tabela paralela

Atribuir os 21 bytes de CALL/REPLY ao transporte e os demais ao codec. Uma opção simples é materializar apenas o sufixo em um enum interno. A variante vazia ou Settings toma um slice emprestado, Profile possui os quatro bytes little-endian, Fonts/Graphics os oito, Drawing os oito e os quatro do produtor em duas partes. A enumeração de `SharedRegion` fica exaustiva no ponto que produz esses bytes. Uma projeção retorna até duas fatias. Somar seus comprimentos e emitir as mesmas fatias sem converter o conteúdo de novo. Não usar `size_of::<SharedRegion>()`, `size_of` de tupla, nem layout nativo com padding. O tamanho de Settings vem do próprio array. Tipos novos obrigam revisão na classificação e na projeção, sem constante de região no transporte.

O comprimento do parcel preparado soma os dois bytes de cabeçalho, oito por offset u64, quatro da extensão u32, o corpo e as fatias do sufixo. Os limites validados atuais provam que a soma cabe em usize. Se houver parâmetro de prefixo genérico, validar sua soma com `checked_add` antes da reserva. Para o payload, a rotina pública `write_payload` continua validando entradas diretas. Uma primitiva privada pode emitir comprimento e slice já validados, sem permitir que um chamador externo apresente um comprimento não conferido.

- **Vetor.** O transporte pede preparação antes de alocar. Cria um único Vec com a soma da extensão do prefixo e do tamanho preparado. Pode encapsular os 21 bytes em array próprio e usar seu comprimento. O escritor do codec só recebe a preparação validada. Uma prova de tamanho exato mede os bytes solicitados ao alocador ou a igualdade entre tamanho calculado e bytes efetivamente escritos. O contrato de Vec garante capacidade pelo menos igual à solicitada, não capacidade física exatamente igual. Não usar `shrink_to_fit` como correção.
- **Stream.** Preservar a assinatura de `write_parcel(impl Write, &Parcel)` usada pelos testes legados como entrada que prepara e escreve diretamente. Se `send_received` passar a consumir um plano preparado antes do cabeçalho, há mudança observável de erro local: anteriormente o peer podia ver 33 bytes e EOF, depois verá EOF sem prefixo. Tratar esse passo como unidade própria. A ordem de sucesso continua cabeçalho de 33, parcel, direitos, comprimento e contexto. Receber o contexto após SCM_RIGHTS é obrigatório. Não transformar erros de I/O parcialmente transmitidos em nova tentativa de transação.
- **Limpeza.** O `?` atual de `write_parcel` antecede o wipe do vetor. Hoje as validações de espécie ocorrem antes dos bytes do corpo, a validação de comprimento é repetida com o mesmo slice e a escrita em Vec não injeta erro de I/O. Isso não constitui garantia futura de limpeza em erro após cópia parcial. Manter `parcel.clear || flags & CLEAR_BUF != 0` como condição. Agrupar a montagem após a aquisição do buffer e a troca em um resultado, limpar a região inicializada antes de devolver esse resultado mesmo se o escritor falhar e não enviar quadro incompleto. Uma guarda local pode ampliar proteção para unwind caso essa propriedade seja exigida. Nunca limpar além de len nem tomar posse do buffer do chamador. O Drop de Parcel cuida só da cópia que ele possui quando clear está definido. Não usar um segundo Vec privado sem limpeza correspondente.

### Pilotos planejados, isolados e ainda não executados

- **Tamanho e custo.** Capturar tamanho do primeiro Layout de alloc e número de realloc até a entrada em exchange, separando a soma de 21 bytes do comprimento do codec. O Red deve mostrar reserva excessiva nas quatro regiões menores. Cobrir todas as regiões, sem região, zero e 64 offsets, corpo vazio e no teto, presença de crédito gráfico e ambos os sentidos. Atingir uma única alocação solicitada no tamanho exato e zero crescimento. Controlar validação uma vez e zero emissão em excesso de offsets, corpo ou combinação inválida. Uma combinação inválida de corpo grande e Graphics sem leitor deve revelar a reserva anterior à recusa.
- **Compatibilidade do escritor.** Comparar o mesmo vetor dourado do codec contra saída de Vec e de um Write de teste que aceita poucos bytes por chamada. Cobrir tags de arquivo, tube válido e inválido, ausência de região, crédito e sufixos. Registrar uma classificação por operação. Provar que o caminho de stream não cria outro buffer proporcional ao corpo. Tratar truncamento depois do cabeçalho, offsets, comprimento, corpo, sufixo e entre direitos como falhas distintas. Verificar política de desligamento e que nenhuma segunda emissão ou entrega parcial é considerada sucesso.
- **Dados sensíveis.** Injetar falha determinística do escritor depois de um prefixo de corpo sintético, antes da troca. Usar exclusivamente a cópia de teste para observar a extensão limpa e comprovar zeros após o wipe. Verificar os dois motivos de limpeza separados e combinados, erro de transporte, sucesso e controle não marcado. Preservar entrada e referências originais. Não registrar payload. O piloto atual substitui apenas a troca e não demonstra erro intermediário do escritor.
- **Migração das provas.** O piloto atual extrai `write_parcel` e `write_payload` como funções livres. Ao extrair a preparação, incluir seus corpos reais no piloto sem reproduzir as decisões em mocks. Primeiro manter os asserts de bytes, limites e custo atuais executáveis. Distinguir quebra de compilação do extrator de Red comportamental. As verificações de SCM_RIGHTS exigem prova posterior em processo isolado. Reversão conjunta do cliente e do codec para a versão BUF2 se mudar ordem, bytes, propriedade ou limpeza.
