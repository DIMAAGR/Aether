# AET-204 — Conexão de rede dos apps

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-149 · **Relacionadas:** AET-176 (M11), AET-187

**Origem.** Antecipada do M11 pelo mantenedor em 24/12/2026. O catálogo, o download e a instalação de APK continuam na [AET-176](176-catalogos-rede.md). Desenho no [ADR 106](../docs/decisions/decisoes.md#adr-106--rede-dos-apps-por-conexões-entregues-pelo-supervisor).

## Comportamento

Antes, `socket(AF_INET)` devolvia `EAFNOSUPPORT` mesmo com `INTERNET`, e `ConnectivityManager` respondia que não havia rede. Agora o app vê um aparelho com uma rede cabeada validada, enquanto o Mac tiver rota padrão.

## Critérios de aceite

- [ ] App com `INTERNET` conecta por TCP e UDP, em IPv4 e IPv6, com e sem espera. TCP sobre IPv4 provado com app real. UDP, `AF_INET6` com destino IPv4 e uso sem espera provados na comparação. Mac de referência sem rota IPv6 em 25/12/2026 (`route -n get -inet6 2001:4860:4860::8888`: `not in table`), bloqueando prova IPv6 externa.
- [x] Nomes são resolvidos pelo DNS do Mac, provado com app real. Nome inexistente provado na comparação. **Atendido em 26/12/2026.**
- [x] App sem `INTERNET` recebe `EPERM`, como no Android 15, e não recebe canal.
- [x] O processo do app não abre conexão por conta própria. O perfil só é aceito se `connect` devolver `EPERM`.
- [x] Endereços do próprio Mac são recusados: loopback, não especificado e interfaces.
- [x] Recusa, tempo esgotado, fim da conexão e fechamento por outra thread chegam como no Linux.
- [ ] `ConnectivityManager` informa a rede, os recursos e os avisos de entrada e saída. Formato e ordem em teste unitário. Falta derrubar a rede com um app aberto.
- [x] `poll` e `epoll` avisam leitura, escrita e fim, por nível e por borda.
- [x] App sem `INTERNET` não ganha canal, certificados nem trabalho em segundo plano.
- [x] Um app real carrega conteúdo da internet.
- [x] Comparação diferencial dos soquetes com o Android de referência: 116 de 117 iguais ([evidência](evidencias/204/README.md)).

## Resultado de 24/12/2026

macOS 27, regime `quickcore`, `HOME` de teste. Suíte: 1311 aprovados, 0 falhas, 20 ignorados.

| App | Observado |
| --- | --- |
| VLC 3.7.2 | `https://media.w3.org/2010/05/sintel/trailer.mp4` toca. `test-videos.co.uk` responde HTTP/2 206 e o título do arquivo aparece na lista. 128 certificados lidos |
| Uptodown | Resolve nomes e o TLS do Conscrypt aceita o servidor. Para na tela de termos, que cabe ao usuário aceitar |

O primeiro quadro do trailer saiu com blocos cinza. O VLC abre o link como áudio e liga o vídeo no meio do arquivo, o que pode explicar. Não comparado com o Android.

O caminho até ali exigiu, todos por contrato:

| Sintoma | Causa | Correção |
| --- | --- | --- |
| Uptodown não abria | `priority` em um filtro de link invalidava a entrada do app | A prioridade só vale no próprio filtro |
| `shutdown` de par local encerrava o app | Só o sentido de escrita existia | Os dois sentidos, com as regras do Linux |
| `getSystemService("servicediscovery")` nulo | Serviço ausente | Publicado. Todo pedido falha pelo callback, porque não há mDNS |
| TLS sem âncora de confiança | Faltavam `/apex/com.android.conscrypt/cacerts` e `/system/etc/security/cacerts` | Raízes que a Apple instala com o macOS, com os nomes que o Android procura |
| `cacerts/` e `//` não abriam | Caminhos comparados ao pé da letra | Barras repetidas valem uma, barra final pede diretório |

## Comparação com o Android 15 (26/12/2026)

`tests/fixtures/network-probe` e `tests/differential/network.py`: 117 respostas de dois APKs próprios, um com `INTERNET` e um sem. Na primeira volta o app foi encerrado no meio. Causas e plano, por contrato:

| Diferença | Causa | Correção |
| --- | --- | --- |
| Família de soquete desconhecida encerra o app | Recusa tratada como chamada pendente | Ordem de recusas de `__sys_socket`, da política do app e de `inet_create` |
| Conectar a soquete local que não existe encerra o app | Idem | `ECONNREFUSED` ou `ENOENT` |
| Sem `INTERNET`, `EACCES` em vez de `EPERM` | Regra de kernels antigos | O netd do Android 15 recusa no fim de `inet_create` |
| `DatagramSocket` do Java não abre | Opção de multicast desconhecida | Opções aceitas como o Linux aceita |
| Servidor em `127.0.0.1` não abre | `listen` recusado | Servidor só para o próprio processo, sem abrir porta no Mac |
| `LocalServerSocket` não abre | `bind` recusado | Nomes abstratos só do próprio processo |
| `/dev/null` só abre para leitura | Causa real do canal que não fecha: o Java o abre para leitura e escrita e o põe no lugar do soquete | O nó aceita escrita e descarta |
| `accept` em descritor fechado por outra thread encerra o app | Recusa tratada como chamada pendente | `EBADF`, `EINVAL` ou `ENOTSOCK` |
| Leitor UDP que começa antes do primeiro envio recebe erro | Sem destino não havia o que esperar | Espera o destino ou o fechamento |
| `NetworkInterface` falha | Sem `NETLINK_ROUTE` | `RTM_GETADDR` com `lo` e a rede que o `ConnectivityManager` informa |

Controles negativos: porta ocupada, porta sem servidor, servidor fechado com outra thread em `accept`, endereço que não é do aparelho. Limites aceitos: outro processo do mesmo app e outros aparelhos não alcançam o servidor. Soquete de ping continua recusado. `bind` de UDP em porta fixa é recusado com aviso no log, porque nada chegaria a ela.

## Settings

`INTERNET` é concedida na instalação e o Android não oferece chave para ela. Não há opção nova a expor.

## Pendente fora da rede

- Atividade em formato de diálogo derruba o app com `unsupported window bounds`. Vista no aviso de certificado do VLC. Tratar com a [AET-199](199-menu-em-tela-cheia.md), que tem a mesma exceção.
- O broker nega `setServiceForeground` do VLC com vídeo da rede em modo música. **Corrigido na `0.21.2+138`**: `domain.rs` agora admite `parcel.withheld` (bitmap ashmem de notificação já removido com segurança pelo broker) em `ACTIVITY_MANAGER_NODE` código `75` (`SET_SERVICE_FOREGROUND`), com teste unitário positivo e negativo. Falta confirmar ao vivo com o VLC tocando vídeo de rede em modo música.

## Fora do recorte

Escutar conexões de fora do app, UDP com vários destinos ao mesmo tempo, multicast, VPN, proxy do Mac e pontos de Wi-Fi. O servidor FTP do Material Files depende de escutar.

## Risco

Um app com `INTERNET` alcança a rede local do usuário, como no Android. O supervisor passa a resolver nomes pedidos pelo app, com limite de pedidos simultâneos.

## Soquetes perdidos em trânsito (27/12/2026)

**Fato medido.** No macOS 27, um soquete enviado por `SCM_RIGHTS` pode chegar cortado se quem enviou fechar a própria cópia antes da entrega. Com [um programa em C sem nada do Aether](evidencias/204/socket_in_transit.c), 200.000 envios por linha:

| Outras threads criando e fechando soquetes | Cortados, cópia fechada antes | Cortados, cópia mantida até a entrega |
| ---: | ---: | ---: |
| 0 | 25 | 0 |
| 2 | 664 | 0 |
| 4 | 3.177 | 0 |

**Efeito no Aether.** A conexão TCP de um app, os canais do Binder e as sessões chegam ao processo por esse caminho. Uma conexão podia nascer encerrada. Três pontos já contornavam o defeito por conta própria: `properties/service.rs`, os pulsos em `context_transport.rs` e a apresentação entre sessões em `neighbors.rs`. Os outros não.

**Hipótese.** O coletor de soquetes em trânsito do kernel encerra o soquete cuja única referência está numa mensagem. Não verificada no código do kernel. A correção depende só da medida acima.

**Correção.** Em `unix_rights`, para todos os envios marcados de soquete:

1. A mensagem leva também a ponta de escrita de um pipe, o recibo.
2. Quem envia guarda uma cópia do soquete e a ponta de leitura.
3. Quem recebe fecha o recibo depois de `recvmsg`. Se morrer antes, o kernel fecha.
4. O fim do pipe solta a cópia. Uma thread por processo, criada no primeiro envio, espera esses fins.

**Alternativas descartadas.** Guardar por um tempo fixo depende da carga. Confirmar em cada protocolo muda cerca de 20 conversas. Esperar a entrega dentro do envio trava quem envia e recebe na mesma thread.

**Negativos.** Receptor que sai sem ler solta a cópia. Envio recusado não guarda nada. Arquivo comum não leva recibo. Segundo descritor que não seja recibo é recusado.

**Rollback.** Voltar `src/platforms/macos/unix_rights.rs`. Os dois lados são sempre da mesma build.

**Estado em 27/12/2026: entregue na `0.23.43+201`.** Sem a correção, o teste novo perde 271 de 10.000 soquetes. Com ela, nenhum. Custo no perfil release: 1,2 µs por envio antes e 6,0 µs depois, só ao entregar um soquete (`run-20261227-002413.ke2d2w5n`). Resultados na [evidência](evidencias/204/README.md#soquetes-em-trânsito-02343201).
