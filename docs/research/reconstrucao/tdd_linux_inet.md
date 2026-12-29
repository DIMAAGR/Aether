# LI1–4 · Transferências de sockets em memória

Plano anterior à edição, [grafo e métodos](revisao_linux_inet.md). Base 9d74936e. Um rustc isolado por seletor em diretório privado. Extrair buffer_of, message_of, destination, address_bytes e Socket::netlink reais. Dublês de mapeamento, cópia, abertura, fila local e transporte sem tráfego. Verificar SPACE solto ao transferir. Contar alocações do caminho medido com alocador do piloto, excluindo fixture. Não inferir latência.

1. R241-LI1 netlink_prefix. O [manual de recvmsg](https://man7.org/linux/man-pages/man2/recvmsg.2.html) distingue PEEK e MSG_TRUNC. Em [Linux 6.12, netlink_recvmsg](https://github.com/torvalds/linux/blob/v6.12/net/netlink/af_netlink.c#L1824-L1849) a capacidade limita a cópia, a saída marca truncamento, o pedido de MSG_TRUNC decide o retorno lógico. Medir curto, zero, cheio e maior, PEEK e consumo, fila vazia, sentinelas e dispersão. Não alterar o transporte IP.
2. R241-LI2 stream_parts. Uma alocação de payload por escrita bloqueante comprida, zero no EMSGSIZE. Verificar partes e cauda, leitura de guest por parte, envio parcial, falha tardia, prioridade de flags e destino.
3. R241-LI3 address_scratch. Endereço em área do chamador, sem heap. Exercitar zero, limite, excesso, EFAULT, Pending e destino ignorado. Em set_option conservar extensão de byte IP com zero, limites de timeout e precedência da recusa.
4. R241-LI4 iovec_snapshot. Em mensagens pequenas alocar só payload, nas maiores limitar o trabalho auxiliar. Uma única leitura da tabela, inclusive quando a saída se sobrepõe a ela. Conferir limite, soma saturada, ordem, EFAULT e pré-validação do cabeçalho.

Diferencial proposto para a fase de validação, sem executar ou alterar legados. Fixture ARM64 própria sob identidade app com NETLINK_ROUTE admitido em ambos os lados. Pedir RTM_GETADDR local sem grupo multicast. Obter N da primeira resposta via MSG_PEEK | MSG_TRUNC sem capacidade. Comparar dentro de cada execução o retorno N para tamanho lógico e min(capacidade,N) sem essa flag, prefixos invariantes sob PEEK, sentinelas, msg_flags e consumo final em recvfrom e recvmsg com uma e duas faixas. Comparar relações entre ambientes, nunca IP, quantidade de interfaces ou N absolutos. Se política negar ou não houver mensagem não vazia, registrar bloqueio. Reverter cada mudança no consumidor se variar ordem das recusas ou autoridade.

## Execução local

macOS 27.0 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6 da campanha. Em `tests/reconstrucao/linux_inet.py` foram extraídos também allowed, read_u64, known e set_option. O piloto injeta bytes diretamente na fila de respostas de netlink e mapeia os endereços fictícios em memória própria. Sem abrir sockets. Para cada nome da tabela isoladamente, substituir NOME pelo sufixo exato.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.linux_inet.LinuxInet.test_NOME
```

Identificadores sob o prefixo local `run-20261229-`. Red terminou em 1 por divergência intencional de asserção ou pânico da versão anterior. Green e Refactor terminaram em 0 com um caso OK cada.

| ID | Nome | Red | Green | Refactor |
|---|---|---|---|---|
| R241-LI1 | netlink_prefix | 010058.dWkJYyry, 010106.RxFPUMC2 | 010127.4OG7uL2V | 010257.x1Lu3Tta |
| R241-LI2 | stream_parts | 010107.EdCkmip1, 010116.IXjQpjGl | 010137.nbHubl0W | 010259.dmuRfnu4 |
| R241-LI3 | address_scratch | 010108.Zn83cgib, 010205.ga2jH21k | 010206.Hjqils8N | 010259.UCT3sDnx |
| R241-LI4 | iovec_snapshot | 010108.F1t9G5Pq, 010116.2C5GdEzW | 010219.ZxrPLJ6O | 010300.nh46AF3T |

LI1 apresentou primeiro msg_flags 0 em vez de 32. Adicionado controle anterior de cópia vazia, que encontrou fatia de comprimento 4 sobre zero. Em `inet/messages.rs`, buffer_of (42) limita o prefixo. message_of (149) solicita comprimento inteiro internamente só a netlink, distingue truncamento de retorno e preserva o resultado semântico para datagrama comum. LI2 em buffer_of retira EMSGSIZE do laço sem antecipar a recusa sobre o destino e usa a mesma área inteira ou o prefixo final. LI3 em destination (116), buffer_of, message_of, `inet/mod.rs` address_bytes (566), connect (583), bind (599) e `inet/options.rs` set_option (114) mantém buffers locais de 128 ou 16 bytes, com capacidade explícita. O piloto usa os consumidores de mensagem e opção, não executa connect ou bind. LI4 em message_of reserva quatro entradas e quatro pares na pilha (128 bytes combinados), com fallback exato no heap após limitar o contador. O cabeçalho e a tabela continuam sendo lidos uma só vez. Nenhuma referência guest sobrevive ao lock. Refactor nomeou ADDRESS_SIZE, explicitou motivo da extensão, lifetime das faixas e sobrescrita do prefixo e alinhou saída MSG_TRUNC à convenção de packets.

O primeiro uso dos mutexes contaminou a contagem em chamadas frias. LI2 observou (4,1) e LI4 4. Repeti o Red depois de inicializar o mesmo caminho antes do contador. LI3 ainda apresentou (2,0) na primeira tentativa de Green `010153.Lk8a8qHr`. Acrescentei uma leitura de destino antes da contagem e repeti o Red com DIR do piloto apontando para cópias privadas de mod.rs, inet/mod.rs, inet/messages.rs e inet/options.rs obtidas via git show na base 9d74936e. Mesmos limites e oráculos. No caminho aquecido, as contagens de alocações do piloto foram LI2 (3,1) → (1,0) para stream em três partes e oversized, LI3 (3,2) → (0,0) para a sequência de endereços e uma opção IP de um byte, LI4 3 → 1 para duas faixas, com teto de 3 para 17. Não são medidas do binário de produção ou tempo.

A cauda após o marcador de reconstrucao_rede em inet/mod.rs coincide com a base, SHA-256 `1e67ff32fad5c4c5fadecc1f6f60545fdc2523c79c437d65187b763b41eba741`. Sem Cargo, validação integrada ou diferencial. O índice local forneceu as consultas por caminho e o processamento de stderr, revisão, diferenças e hash. O Git curto passou por daily, as leituras diretas conferiram código e pontos de edição. A contagem de fontes elegíveis não estima economia de leitura.
