# AET-241 · consultas de rede e fechamento no Darwin

Leitura em 45693345 de [inet](../../../src/platforms/macos/inet.rs) e [unix_stream](../../../src/platforms/macos/unix_stream.rs). Números de chamadas inferidos do fluxo, sem tráfego, benchmark ou captura de dados de rede.

## Origem e efeito das consultas

Em src/core/app/activity/app_worker.rs 436–453, 513, 537–542 e 971, a permissão INTERNET chega ao preparo do processo. grant_network mantém um canal privado por processo. Em src/subsystems/android/netd/apps.rs 165–194, serve e serve_where atendem o canal até EOF, reply transmite o descritor somente quando open tiver êxito. open 229–244 separa resolução e apresentação das conexões. refusal 199–227 exclui faixas especiais antes de is_own, recusa o IP da máquina com ECONNREFUSED e falha fechada com ENETUNREACH sem a lista. Não compartilhar lista entre tentativas, processos ou sessões. Também não inferir concessão de uma resolução DNS. A mudança de interface entre recusa e connect continua uma questão de concorrência independente.

NET1. is_own 149–166 chama getifaddrs uma vez e freeifaddrs uma vez por sucesso. A atribuição com OR avalia read_address em todos os N nós, inclusive depois de confirmar um endereço local. Para o primeiro acerto em k basta ler k endereços e liberar a cabeça da lista integral. Sem acerto permanecem N, inclusive para o caminho permitido. O custo de obter e liberar a lista continua existindo. O ganho possível é restrito a destinos recusados por essa comparação.

NET2, somente diagnóstico. outgoing 344–362 resolve a rota de cada família via datagrama sem transmitir, chama name para o endereço local e consulta prefix 364–399 para cada resultado útil. De zero a duas listas, uma por família útil. prefix já interrompe na primeira máscara do IP, ignora máscaras ausentes, interpreta a família pelo endereço e permite fallback 32 ou 128. Adiar a primeira consulta ou reutilizar uma lista para a segunda família muda a observação em transições ou falhas. Conservar ordem, tentativas independentes e audit offline.

- Em netd/apps.rs 123–161 cada item escrito e lido tem 17 bytes. Em src/subsystems/linux/sockets/inet/mod.rs 480–498 e sockets/netlink.rs 85, 129, 189–224, o prefixo afeta o payload e o cálculo de máscara e broadcast em ioctl. Em src/subsystems/android/facades/connectivity.rs 92–104, 180–193 e 365–433 alimenta LinkProperties e a comparação do estado entregue aos callbacks. Não participa da decisão de autorização de open. Preservar inclusive mudanças de prefixo sem mudança de IP.

## Decisões por método de inet

| Método e linha | Trabalho e propriedade |
|---|---|
| check 17, with_address 24, read_address 65 | Manter errno imediatamente após a operação, sockaddr na pilha válido durante o callback, porta em ordem de rede, escopo IPv6 e leitura desalinhada apenas das famílias suportadas. Endereço nulo é ausência. |
| unplugged 95, connect 101 | A verificação de auditoria também existe no ponto direto de conexão. Manter OwnedFd desde socket válido, CLOEXEC, modo não bloqueante e SO_NOSIGPIPE. O Drop cobre os erros. EINPROGRESS depende de prontidão e leitura posterior do erro. |
| pair 135, set_option 242 | Duas pontas, opções por descritor e buffers independentes. Uma falha descarta as duas. Não confundir com unix_stream::Connected::pair que valida streams do protocolo local. |
| is_own 149 | NET1, interromper só no acerto. Sem alteração na recusa ou em connect. |
| resolve 186 | Manter conversões com NUL validado e ordem da lista. Cópia do nome canônico pertence à resposta após freeaddrinfo. netd/apps.rs 284–352 move a CString para bytes com terminador. Evitar cache de nomes e perda da política corrente da VPN. |
| take_error 266, name 282 | SO_ERROR consome o estado. sockets/inet/mod.rs 363 e inet/options.rs 98 leem em operações distintas. name 732–769 do convidado já evita consulta de endereço local quando fixo e usa o peer do estado. Não antecipar nem repetir leitura destrutiva. |
| receive 297, send 311, available 317, shutdown 325 | Uma chamada sobre fd emprestado por operação. Preservar peek, envio parcial e FIONREAD. Em sockets/inet/mod.rs 205–222 o shutdown também acorda leitores do destino substituído, que podem reter um Arc. |
| outgoing 344, prefix 364 | Manter por NET2. |
| RouteChanges::watch 405, news 419, is_route_change 437, as_fd 481 | Manter fd sob demanda, descarte em Networks::tell sem interessados, empréstimo ao polling e drenagem com buffer de pilha. Sair no primeiro evento útil deixaria mensagens para outro despertar. Preservar descarte de ruído de lookup. route_filter_ignores_miss_and_keeps_state_changes 455 congelado. |

## Decisões por método de unix_stream

| Método e linha | Trabalho e propriedade |
|---|---|
| Interruptible::read 17, first_byte 34 | zygote.rs 239 envolve o primeiro com BufReader. Poll antes de read protege o despertar após shutdown em AET-240. angle.rs 23 usa peek de leitor único para transferir o protocolo intacto e repete em EINTR. Não unificar tratamentos de interrupção. |
| Listener::as_fd 67, new 73, accept 87, integer_option 97 | Em linux/mod.rs 958 a admissão recebe listener nomeado e PID positivo. Manter tipo, tamanho de socklen, flags e LOCAL_PEERPID por conexão. Em sockets/endpoints.rs 592–603 falha de identidade impede publicação. Socket rejeitado cai por Drop. |
| Connected::as_fd 120, pair 133, new 138, has_unnamed_peer 172 | Manter tipo, família, conectividade e flags por ponta, inclusive para fd recebido de terceiros por sockets/rights.rs 31–38. Consultar peer ao projetar o nome em sockets/endpoints.rs 606–634 impede expor um caminho do host e observa falhas posteriores. |
| send 176, send_files 252 | Sem direitos, send direto. Com direitos, unix_rights::send 137 preserva o vínculo entre dados e descritores emprestados. |
| shutdown 196 | Encerrar escrita antes de consultar FIONREAD para leitura. Preservar bytes recebidos e tolerância a NotConnected. Evitar cache da disponibilidade e troca por SHUT_RDWR. ending_a_stream_follows_linux 341 congelado. |
| set_buffer 211, set_send_low_water 234 | Em packet_stream.rs 69 e 112 capacidade e limiar de escrita servem contratos distintos. Manter valores do kernel por endpoint. |
| receive_property_status 260 | sockets/mod.rs 321–347 exige até quatro bytes. Manter EOF parcial, prazo único de dois segundos e nova tentativa após poll. O poll local já usa pilha. Migrar ao helper geral exigiria confrontar arredondamento e interrupção. |
| receive 289 | Preservar recvmsg, MSG_DONTWAIT, peek e flags de truncamento. Sem direitos, Vec vazio não aloca e o controle fica nulo. Com direitos, buffer de pilha de unix_rights.rs 195–204 e conversão dos arquivos após sucesso. packet_stream.rs 238–255 distingue inspeção e consumo. Evitar captura dupla de direitos. |

Nenhum recorte Unix demonstrou consulta redundante suficiente para remover proteção ou alterar o fechamento. Nenhum novo parâmetro público. [Plano NET1](tdd_inet_stream.md).

## Empréstimo e janela de observação de RouteChanges

O único dono da fonte PF_ROUTE é Networks::changes. Em facades/connectivity.rs 393–395 signal toma emprestado o fd, facades.rs 562 o devolve sob o mesmo empréstimo e activity/authority.rs 2064–2082 só o inclui na variante Activity com drain e display. Em binder/domain.rs 30–112, 643–653, host_ready coloca network em extra[5], compacta as opções e aguarda sobre os descritores vivos. A posição de revogação de armazenamento permanece prioritária. Não há dup, transferência ao convidado ou retenção do número após a espera. A autoridade pode drenar news no ciclo seguinte. Networks::release 448–454 descarta a fonte mesmo se a remoção de callback falhar.

Há uma questão separada de demanda, identificada por leitura. Em activity/authority.rs 2039 tell_network_callbacks avalia a demanda anterior de jobs. Em 2045 attend_jobs pode criar a primeira demanda somente depois dessa avaliação. Em activity/authority/jobs.rs 645–649, follow_network(true) chama Networks::follow 378–383, que consulta a rede e marca followed. A instalação da fonte depende de outra passagem por tell 398–411. Para um job já elegível bloqueado só pela falta de rede, sem outro callback nem prazo futuro, jobs.rs 698–705 pode retornar None e o evento da mesma volta sair sem sinal de rota. Outro evento Binder pode mascarar o atraso. No sentido contrário, jobs.rs 636–639 retorna quando a fila está vazia antes de comunicar demanda falsa. Os caminhos de retirada em 537, 572 e 575 podem deixar followed ativo enquanto a sessão vive. Isso não demonstra retenção após destruição do dono.

Próxima prova proposta, separada de NET1. Observar instalação antes da primeira espera sem depender de outro tráfego, cancelamento e término do último job, manutenção enquanto ainda há callback elegível, tratamento da falha do watch, revogação concorrente, teardown e contagem de refresh e news por volta. Preservar ordem de notificações, horizonte do job, filtros de rota e variante sem display. Não mudar a política ou adotar polling periódico por causa deste diagnóstico.
