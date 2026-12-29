# AET-241 · vistas de socket, procfs e coleta visual

Base 1ad2897c, linhas prévias a SV1–4 em src/subsystems/linux. Análise estática de cinco arquivos de produção. Não há necessidade de interface no Settings, mudança de política Android ou consulta à rede para medir serialização.

## sockets/local.rs

- places (71), covers (76), Bound::{overlaps,port} (85,98). A tabela de nomes e portas é local ao processo e contém Weak. A interseção é simétrica em bind, direcional em listening, sensível a only_v6, transporte e wildcard. Não substituir por igualdade de chave.
- Bound::listen (106) recebe chamadas sob a trava de estado do socket (inet/mod.rs:145–174). Atualiza apenas backlog se existir listener. O par local é criado na primeira escuta. O limite é backlog mais um até 1024. ready (130) mantém FD vivo pelo Arc.
- Listener::queue (191) serializa offer (135), accept (150) e close (179). offer recusa fila cheia, fechada ou erro do marcador antes de publicar. accept consome marcador com a entrada e usa poll_one fora da trava, prazo absoluto inclusive após wake espúrio. close marca revogação, descarta pendências e acorda. Alterar a ordem pode deixar leitor dormindo ou publicar chegada após o fechamento.
- bind (197) recusa endereço externo ou privilegiado antes do registro. Retém entradas ativas e depois promove Weak em cada tentativa. next_port (242) escolhe semente quando necessário. Cycle::cycle_from (257–264) tenta o domínio uma vez. Repetir promoção tem custo com colisões, mas reter Arc para a busca toda prolongaria a posse. Reunir varreduras altera o instante de observação de close. Manter. listening (268) exige escuta publicada e aberta. Consumidores inet/mod.rs:112–156,203,323,701 e endpoints.rs:370.

## sockets/rights.rs

- Endpoint::{pair,received,pair_end} (30–48) criam pares e normalizam descritor recebido sem grants. new (50) retém um File por grant. authorizes (93) exige identidade e read_only_regular. O macOS verifica F_GETFL e volta a consultar metadata em platforms/macos/unix_rights.rs:19. Consolidar exigiria revisar a API do host e a prioridade dos erros. Preservar as duas verificações e o recurso vivo.
- property_service/is_property_service/send_property (76–91) e AsFd::as_fd (104) distinguem o canal específico e empréstimo do FD. Sem novos direitos.
- decode (111) valida uma única mensagem SCM_RIGHTS, cabeçalho de 16 bytes e padding até o próximo múltiplo de oito. encode (130) reserva o comprimento lógico mas acrescenta até quatro bytes em lista ímpar. SV2 reservar o tamanho com padding limitado, manter comprimento lógico no campo. Os caminhos sockets/mod.rs:259–292 e packets.rs:279–305 limitam slots, publicam autorizados e distinguem truncamento de controle e dados. Não interferir no rollback da cópia.

## sockets/netlink.rs

- all (17) aloca nova lista para dois loopbacks mais a lista dinâmica. message (29) copia payload e cabeçalho, attribute (40) acrescenta alinhamento de quatro bytes. answer (48) ainda cria octetos antes de filtrar a família, label IPv4 temporário e mensagem depois copiada no dump. SV1 produzir no destino, sem reter endereços entre pedidos. Manter sequência recebida, porta zero, ordem e separação entre dump e DONE, inclusive dump vazio. Erro carrega apenas cabeçalho original. GETLINK negado sem consulta.
- interface (111) reconhece ioctl 0x89, exige FD inet, captura a capacidade sob FILES, copia sob SPACE, consulta fora das travas e revalida na escrita. dispatch.rs:228 delega ao Binder somente fora da rota. ask (143) separa ENOTTY, ENODEV, EACCES e EADDRNOTAVAIL. Preservar uma leitura dinâmica se eth0 ou se consulta IPv4 mesmo para lo. Manter a primeira IPv4, inclusive quando há IPv6 anterior. Reusar iteração de all sem coletar.
- inet/mod.rs:478–504 enfileira respostas independentes. PEEK não consome a frente. LI1 mede comprimento integral para MSG_TRUNC e inet/messages.rs:223–261 limita o prefixo copiado e escreve a flag mesmo quando o chamador pediu só o prefixo. Não fundir datagramas nem alterar essas funções.

## procfs.rs

- Node::at (24) respeita exportação preexistente e domínio SystemServer em meminfo/config, PID decimal canônico somente do próprio processo e conjunto menor de nós numéricos. path (71) e metadata (92) conservam caminho sintético e inode, modo e tamanho próprios. file_syscalls.rs:457,521,536,645,677 consulta no contexto do pedido.
- Node::render (116) lê pressão, CPUs e residência ao materializar. render_memory (153) escapa nome, lê contagens e omite PSS se houver páginas externas. descriptors/mod.rs:1713,2122 e file_syscalls.rs:923 mantêm materialização por abertura e invalidam na volta a zero. Não guardar entre leituras independentes.
- gzip_stored (223) serializa configuração fixa com CRC e tamanho, cpu_list (242) trata até um processador como CPU 0. maps (305) usa views atuais, escreve nomes byte a byte e escapa LF. Não antecipar nomes ou cache de permissões.
- task_stat (271) aceita só dígitos e thread viva. task (282) consulta novamente CPU e estado sob a autoridade de THREADS (threads/mod.rs:60), necessária após saída concorrente. stat (249) exige pilha publicada. SV3 compartilhar somente o formatador dos 49 campos e nome binário de runtime/identity.rs:65, sem capturar PID, tempo ou nome entre consultas.

## scan_io/visual.rs

- index (22) e enable (51) constroem sob demanda o índice dos nomes exportados, com precedência da lista HWUI. start_open (58) evita relógio desligado. opened (62) observa primeira abertura e repetições de JAR. A decisão de medir antecede a resolução de nome (descriptors/mod.rs:296,1153,1240). record (77) alimenta Counts em scan_io.rs:41–59.
- totals (83), jar_summary (107) e unused_libraries (119) observam atômicos Relaxed em momentos diferentes. O último calcula digest exclusivamente para DSO ociosa ao destruir. Unificar percursos mudaria os momentos de leitura e poderia exigir retenção dos IDs.
- sample (131) responde apenas a dois prefixos de fd 1. É amostra, não barreira ou autorização. streams.rs:107 e scan_io.rs:65,85 descrevem a concorrência com logcat em outro descritor. SV4 manter formatação prévia e uma write_all por linha, reusar String local a uma amostra sem reter nomes, alterar a ordem ou propagar erros de diagnóstico.
