# AET-251 · Espera de descritores Darwin

Base f843702d, fase 3. O lado do host decide representação nativa, prazo e flags. Linux interpreta ppoll com as suas regras de ABI. Android mantém o estado do compositor, LMKD e Binder. Sem nova opção no Settings. Não mudar status, número de chamadas a poll, prazo, política de repetição de EINTR ou titularidade.

## Plano e matriz antes da edição

O caminho em `src/platforms/macos/fd_events.rs` 129 materializa um Vec de pollfd e um de Ready mesmo para um único descritor. Três classes de cliente.

- Espera unitária. `unix_rights::marked` após WouldBlock e `PacketStream::send_record` aguardam escrita. `window/packet::fill` lê o cabeçalho e corpo da janela, por vezes em várias tentativas. `install_receipt::expect` precisa reconhecer invalid, com prazo refeito pelo dono. `managed` reconhece desconexão por quatro estados. `input_dispatcher::monitor` distingue resposta de canal perdido e `web::receive` verifica novamente após cada lote. Sockets Unix, local e inet mantêm errno e timeout próprios. Usar um resultado simples sem vetor.
- Grupos. `binder/domain::host_ready` mistura sinais, fontes, revogação e até 8 janelas. `binder_domain::Broker::monitor` percorre controles em ordem inversa. `lmkd::Service::run` separa pressão, clientes e mortes. Linux `fd_events::wait` preserva a ordem dos pedidos traduzidos. Até 16 entradas usar espaço nativo fixo na pilha, sem nova restrição de tamanho. Para grupos maiores conservar alocação proporcional. O vetor de resultados do contrato dinâmico é mantido.
- R251-NATIVE1. Medir 128 consultas unitárias em par de sockets privado, zero alocações e crescimento. Comparar cada flag com a chamada dinâmica, alternando escrita e leitura. Incluir EOF e canal com hangup sem interesse de leitura.
- R251-NATIVE2. Grupos de 0, 2, 11, 16, 17 e 65, contagem, ordem, misturas de interesses, fronteira da pilha, prazo inválido antes de alocar e compatibilidade com espera sem prazo. O descritor permanece sob posse do cliente. Ativar somente o piloto exato. Reverter por chamada e depois no adaptador se surgir diferença.
- R251-NATIVE3. Confirmar adoção pelos dez consumidores de espera unitária em produção, sem alterar os chamadores de grupos ou os testes legados.

## Divergência no Red e mudança de plano

201443.r5o1MPiG e 201452.RLxPQEhJ. No grupo de 11 posições repetindo um trio de descritores, a posição 1 perdeu POLLOUT. Em vez de remover esse controle, adicionar R251-NATIVE4 com o mesmo socket de dados pronto em máscaras diferentes e em posições repetidas. Comparar com consultas unitárias sem alterar a fila. R251-NATIVE5 separa o custo do grupo com descritores distintos, em ordem diferente da numeração do host. Manter em ambos os limites originais de alocação de NATIVE2. Uma espera nativa, nenhum novo descritor. Unir somente números de descritor idênticos ainda emprestados, sem identificar por inode. Entregar leitura e escrita solicitadas em cada posição, incluindo as repetidas. HUP, ERR e NVAL são independentes da máscara. Manter o erro de timeout antes de montar o vetor.

Fontes lidas em 28/12/2026. XNU bsd/kern/sys_generic.c, ramo main, linhas 1640–1671, 1750–1798 registra os filtros sobre ident=fd e retorna por udata com o índice. Android Common Kernel fs/select.c, android-mainline, do_pollfd e laço de do_poll 864–925 calculam revents por posição. Referências de comportamento, sem alegação de execução Android ou de identidade com a revisão do XNU instalada. O controle diferencial novo deve ficar independente do legado. A compatibilidade do resultado precisa de prova no dispositivo na fase 4.

## Resultado e decisões

macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. Prefixo run-20261228-. Executar um seletor por vez com `python3 -B -m unittest tests.reconstrucao.native_poll.NativePoll.test_one` e substituir o nome conforme a tabela. O [piloto](../../../tests/reconstrucao/native_poll.py) usa o módulo real e o alocador instrumentado do teste de direitos Unix. Adoção nos dez métodos verificada no código. O ensaio funcional usa descritores de processo próprio. Não executa os dez serviços.

| Caso | Seletor | Red | Green | Refactor |
|---|---|---|---|---|
| R251-NATIVE1 | test_one | 201439.t7wXVPpF | 201709.rrY7VXFU | 202052.T6Y8smai |
| R251-NATIVE2 | test_many | 201443.r5o1MPiG e 201452.RLxPQEhJ | 201710.095UcD2A | 202056.EnyXPlPN |
| R251-NATIVE3 | test_single_consumers | 201332.OHBI3Zwh | 201729.tgMyFrCi | 202058.4XgBldRz |
| R251-NATIVE4 | test_aliases | 201622.qbptixqk | 201712.ZzuTry7C | 202058.Il9xveyi |
| R251-NATIVE5 | test_distinct | 201625.yMdMFlTu | 201713.1MBm3KKB | 202100.gN3Cw7ua |

Primeira compilação do recorte falhou por conversão ausente de ErrorKind em delay, E0308 em 201657.ewCfpTtX, 201659.mUBv476n, 201700.MrS4j3H4 e 201701.s9bCUUM5. Corrigida antes do Green. Em 128 esperas unitárias, 256 alocações novas antes e zero depois. Vetor vazio sem alocação, grupos não vazios de até 16 com uma alocação de saída, acima disso duas e nenhum crescimento observado. O adaptador espera uma vez, distribui a resposta na ordem original e aplica a máscara de cada linha. O teste com 1.024 posições manteve os dados disponíveis no socket. Em arquivo, fechar, revogar e interromper permanecem decisões do chamador. A validação das máscaras do convidado é [separada](tdd_guest_poll.md).

No Refactor, a montagem de até 16 entradas identifica descritores distintos pelos seis bits baixos. Uma colisão leva à comparação dos números completos. Não há identidade baseada em hash. Para grupos maiores, a ordem estritamente crescente também prova unicidade. Quando necessário, ordenar o vetor temporário e buscar cada posição custa O(n log n). Isso evita uma tabela adicional ou varredura quadrática no pior caso. A fase de medição deve comparar com o caso sem repetição fora de ordem, incluindo colisões. Nenhum ganho de tempo foi inferido da contagem de alocações. Referências consultadas no [XNU](https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/kern/sys_generic.c) e no [Android Common Kernel](https://android.googlesource.com/kernel/common/+/refs/heads/android-mainline/fs/select.c).
