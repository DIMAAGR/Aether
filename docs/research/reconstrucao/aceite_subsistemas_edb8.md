# Aceite dos subsistemas · edb8dc45

Levantamento de 29/12/2026 na árvore ativa, incluindo a guarda BCC e a escrita falível de captura RCLG ainda locais. [Matriz O01–O22](matriz.md), [suíte nova](prontidao_suite_ea1c.md), [instrumentação e orçamentos](prontidao_bench_4dcc.md). Esta leitura substitui a contagem física da [revisão anterior](prontidao_android.md). Não autoriza bateria. As evidências citadas foram lidas, sem executar casos, compilar ou alterar a árvore do produto neste levantamento.

## Escopo real

Conferência por Context Mode das sete tarefas completas, decisões da [migração](indices/migracao.tsv), [novos destinos](indices/novos.tsv), [catálogo](../../../tests/reconstrucao/cases.tsv), notas e fontes indicadas abaixo. RTK para revisão e alterações. Contagem de destinos distintos por tarefa, com coluna novos independente. R conta somente prefixo R da tarefa, inclusive diagnósticos, sem somar P252-01 a 03, casos de outros donos ou locais ainda fora do catálogo.

| Tarefa | Redistribuir | Revisar no local | Destinos em arquivo / previstos | Novos | R |
|---|---:|---:|---:|---:|---:|
| [243](../../../tasks/243-abi-convidada.md) | 8 | 7 | 33/33 | 4/4 | 28 |
| [247](../../../tasks/247-admissao-identidade.md) | 25 | 34 | 133/133 | 1/1 | 178 |
| [248](../../../tasks/248-ciclo-sessao.md) | 17 | 12 | 57/57 | 1/1 | 72 |
| [249](../../../tasks/249-autoridades-android.md) | 37 | 15 | 158/158 | 1/1 | 287 |
| [250](../../../tasks/250-apresentacao-controle.md) | 19 | 15 | 89/89 | 1/1 | 63 |
| [251](../../../tasks/251-recursos-host.md) | 7 | 11 | 34/34 | 1/1 | 64 |
| [252](../../../tasks/252-adaptadores-comuns.md) | 4 | 9 | 22/22 | 3/3 | 40 |

Todos os caminhos existem. Isso permite avançar da discussão de arquivos para a de efeitos. Não estabelece compilação nas duas variantes, equivalência, eliminação de duplicação ou resultado de um seletor. O número de caminhos soma por tarefa. Não mede a quantidade de módulos carregados.

## Decisão por cadeia

As pendências de F3 abaixo distinguem falha identificada, lacuna de prova e definição de alcance. Uma lacuna de prova pede primeiro localizar ou preparar o controle que discrimina a falha. A execução de cenários reais, comparações de custo e estresse cabe à F4.

### AET-243 · O14 e O15

* Linux ashmem e network_config passam por `memory/access.rs:12–39`. A guarda SPACE cobre admissão e cópia em 256 bytes de pilha. O destino só recebe os bytes após sucesso integral. T20-1/2 cobrem Pending, controle de limite e falha da cópia. [Rede N1–3](tdd_rede.md), ABI, NET, [IOV1–3](tdd_iovec.md), BINDER e PROT distinguem origem de endereço, perfil direto, IPv6, truncamento, revogação e ordem da proteção.
* F3, alcance. A garantia de saída intacta está demonstrada para leitura integral em buffer privado. `write_control:43–54` admite toda a faixa, mas documenta ausência de rollback após erro Mach. Não estender a garantia para escrita remota após falha nativa. Vincular no plano uma negativa de região Pending antes de qualquer escrita e o contraste com stream que pode devolver prefixo. Se o aceite exigir atomicidade após erro nativo de escrita, a decisão de contrato precede qualquer nova cópia. Nenhuma folha física pendente.
* F4. Resolver o grafo em cada perfil, observar EFAULT e progresso pelos consumidores reais, bytes e alocações por syscall em relação à abertura, proteção de página, TLS e retirada de imagem ELF própria sob W^X.

### AET-247 · O02–O08, O11 e O21

* Seleção e atualização passam por `visual/container/location.rs` (stored_checked e with_receipt), `package/inspection/file.rs` (peek_manifest), autoridade do instalador e `container/transaction.rs:76–157` (require, move_exclusive, release, install, hide, discard e recover). [E1 e controles](tdd_selecao.md), C1/2, AR3, NI1–5, [S1–4](tdd_staging.md), [COPY3](tdd_owner_access.md), [atualização](tdd_update_identity.md) e IDP1–5 cobrem trocas locais, seleção, posse, identidade, falha anterior à aquisição e preservação de material alheio.
* F3, prova composta. Exigir mapa de contagem por fronteira para base e dois splits na mesma tentativa, com leitura compartilhada só dentro de identidade e confiança constantes. Separar troca de recibo, split, UID ou geração depois da seleção e perda de reserva após a última escolha. Verificar bytes, hashes e ausência de publicação, incluindo retorno do instalador por callback. A comparação de identidade e o rename exclusivo são operações distintas. S2 cobre troca antes da revalidação, sem demonstrar atomicidade perante substituição posterior. Documentar a confiança no diretório pai ou exigir mitigação específica se a troca concorrente estiver no escopo. Não remover órfão sem nota por conveniência.
* F4. Finder em HOME privado, atualização via aplicativo, exclusão durante sessão, reabertura após queda em cada ponto de commit, ordem alternativa dos splits, recusa de assinatura incompatível e paridade das variantes. Comparar custo de resolução, hash e I/O frio e quente.

### AET-248 · O09, O11–14, O18, O20 e O22

* Preparação, coleta e canais em [ST1–7](tdd_session_transfer.md). [S1–3](tdd_supervisao.md), [S4–9](tdd_stop.md), CAN1–3, VIEW e [MD1/2](tdd_managed_drain.md) separam guarda do filho, pedido, status e ACK. `platforms/macos/session_control.rs:234–294,328–360` ordena Close antes de Show. [CL1–3](tdd_session_close.md) distinguem entrega de byte, fila cheia, coalescência de Show e WriteZero.
* F3, prova composta. Escrita aceita não confirma saída. Ligar o primeiro Close recusado, repetição após drenagem, leitor que morre, EOF antes da liberação e evento retido de geração anterior à troca do proprietário. Exigir erro ou ACK da solicitação correta, uma coleta por filho e nenhum efeito na sessão nova. A FIFO transporta um byte, sem geração codificada. A separação deve ser provada pela posse do canal e da reserva. Não acrescentar um campo ao protocolo por inferência.
* F4. Exercitar launcher concorrente e versões distintas, monitor real, sinal fatal, cancelamento, prazos sob pressão, reapertura, contagens de filhos, FDs e threads depois do join. A prova offline PUB não comprova quiescência.

### AET-249 · O06, O12–13, O16 e O17

* `binder/context_transport/client.rs:6–10,437–492` distingue recusa completa de resposta incompleta. O lock do canal protege o par pedido e resposta sem multiplexação. Status 2 pode significar PermissionDenied e preservar o canal. Erro lendo o corpo após sucesso e erro de recepção exigem retirada. O endpoint recusa operação desconhecida em `endpoint.rs:697`. B1, PLAN, [QUEUE](tdd_parcel_queue.md), BOW, AOW, [DOW e OUS](revisao_grants_74d1.md) e [COPY1/2/4](tdd_copy_audit.md) cobrem política, entrega, descarte, autorizações e mecanismos de resposta distintos. O documento de recontagem registra propostas, complementadas pelas notas dos cortes na tarefa.
* F3, risco concreto. `session/adapter.rs:187–190` ativa FIRST_USE em Full hospedado Preview sem exigir seleção de captura. `binder/domain/context.rs:97–117` instala o observador com stderr ou o substitui por arquivo. Em `domain/request.rs:15,31,335` o despacho ainda detém context e policy quando FirstUse::delivered adquire observed e pode escrever em `first_use.rs:52–60,221`. O arquivo registra a falha para o join. O ramo stderr usa eprintln!, sujeito a panic e envenenamento das guardas. `transaction_count.rs:115–120` tenta um segundo diagnóstico infalível no mesmo stderr após erro do relatório em Drop. Exigir pipe quebrado real, segunda operação, preservação da falha tardia do arquivo, saída íntegra no controle positivo e queda sem panic. [RCLG](tdd_reference_capture_log.md) trata outro produtor.
* F3, decisão sobre chamadas externas. Distinguir a trava do frame de transporte de uma trava de autoridade atravessando callback. A emissão síncrona de observação pode bloquear mesmo sem panic. Instrumentar reentrada no retorno, revogação entre lookup e uso e destino lento. Mover unilateralmente a emissão pode inverter a ordem dos eventos. Preparar controle por opcode com status 2, erro de corpo, offsets, FD, novo pedido e comprovação de que o canal permaneceu utilizável ou foi revogado conforme a rota.
* F4. Comparar com Android o conjunto aplicável, rota direta, SystemServer e Hybrid, publicação, primeira resposta, observador e revogação. Medir espera, cópias, saldo de descritores e reentrada real. Preservar negativos de divergência sem declarar suporte pelo nome anunciado.

### AET-250 · O19 e O20

* `iosurface_hub/publication.rs:204–241` resolve token, slot, geração e dimensões. IOS e DO, [W2–3](tdd_window_state.md), [W4–5](tdd_window_packet.md), [PQ1–3](tdd_presentation_queue.md) e POW3 cobrem partes distintas da fila, retirada e recibos. A janela Swift mantém pending, overtaken e fechamento adiado. Um registro de superfície não é uma fence. [ZS1–6](tdd_zephyr_session.md) documentam inclusive o limite do Gate interno sem consumidor.
* F3, lacuna de prova. Compor dois ciclos do mesmo slot em gerações distintas. Atrasar confirmação antiga, simular resize com Close e keyUp, retirar o foco, injetar recibo anterior e conferir as duas identidades. Exigir retenção até o último uso e uma entrega de cada evento terminal admitido ao destinatário correto. PUB recusa dimensão inválida antes de abrir display, o que não prova ausência de janela numa sessão headless válida. Preparar contador de entradas de janela e alocações no caminho sem tela.
* F4. Metal, IOSurface, Swift e Counter com frame isolado e sequência, headless, pausa, retorno, fechamento e pressão. Medir primeiro frame visível, tempo aquecido, bytes, esperas e saldo de slots. A evidência das duas variantes de apresentação deve permanecer separada.

### AET-251 · O15, O18, O21 e O22

* [SGN1–5](tdd_signal_restore.md) exercitam aquisição parcial, disposição, máscara do handler e falha na devolução em `session_control.rs:61–159`. A máscara bloqueada da thread não é a máscara do handler. [PL1–5](tdd_procfs_locks.md) tratam saída, snapshot, espaço e rollback. [E60](tdd_locks.md) demonstra dois leitores com aberturas distintas e exclusão até a última liberação no mesmo processo. FD, POLL e PACKET cobrem propriedade e I/O sob erros.
* F3, instrumentação. Preparar barreiras entre saída real, stat concorrente e escritor, prazo para detectar espera circular, máscara inicial/final da thread e contagem dos registros ainda ativos. Tornar explícito o controle de lock por processos independentes com FD duplicado atravessando spawn. Uma restauração que falhou não autoriza segundo proprietário. O ciclo contaminado deve terminar isolado.
* F4. Repetição em filhos descartáveis, sinal durante encerramento e coleta, progresso de leitores, aquisição pelo escritor só após saída dos dois, estabilidade dos saldos. A ausência de inversão na interleitura focal não equivale a ausência universal de deadlock.

### AET-252 · O01 e consumidores transversais

* P252-01–03 e [T10](tdd_quoted.md) usam o escape JSON compartilhado. T171–3 exercitam oito combinações em tipos distintos. [E28](tdd_limited_file.md) separa abertura regular e consumo limitado em `interfaces/admin/src/limited_file.rs:40–78`. [E58](tdd_android_session.md) usa `tools/android_session/transport.py:4–16` e fecha o extremo em finally mesmo quando enter_context falha. O registro de CPR verifica cobertura de pacotes antes de atributos. A existência do rótulo não comprova reabertura no convidado.
* F3, rastreabilidade. Fixar o vínculo dos 17 grupos à revisão final. T10, T17, T20, E28, E29, E55, E38, E39, E58, E59 e E60 tinham rota comum no [levantamento](tdd_copy_audit.md). E34, E35, E46, E47, E52 e E57 ganharam os controles COPY1–6. Registrar também consumidores fora da tarefa, variantes e diferenças de responsabilidade preservadas. A [triagem posterior](triagem_duplicacoes_4dcc.md) e [RES](tdd_residual_groups.md) têm universos diferentes. Evitar usar a queda líquida ou um nome de arquivo como oráculo.
* F4. Recontagem por conteúdo e chamada nas duas árvores congeladas, saída de CLI e permissões byte a byte incluindo caracteres de controle, arquivo parcial, rotação, link, teto e saldo de pares após spawn real com falha. Comparar frontend e headless sem alterar a gramática.

## Antes de passar à validação

Prioridade imediata para falha de observação Binder. Em seguida confirmar a presença dos controles compostos O16, O22, O19 e O06 nos executores, preparar os que não tiverem produtor e resolver a interpretação da garantia de escrita em O15. Os demais cenários exigem a integração consolidada. Nenhuma contagem de R autoriza fechar uma tarefa. Para cada comportamento vincular Red original, correção, repetição após refatoração, ambiente, fixture, controle negativo, custo e reversão. Distinguir perfis e diferenças locais. Registrar decisões de CLI e Settings, atualizar tarefa, quadro e diário pelo coordenador. Validar a prontidão de AET-253 antes de AET-254 e AET-255. A comparação com o legado e a M00 mantêm a autorização separada.
