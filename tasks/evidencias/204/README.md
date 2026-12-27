# Evidências da AET-204 · rede dos apps

## Comparação com o Android 15, `0.23.42+200`

26/12/2026 · macOS 27, regime `quickcore`, `HOME` de laboratório, tela bloqueada. Referência: `Aether_API35_16K`. Mesmos dois APKs dos dois lados (`tests/fixtures/network-probe`, resumos em `sha256.lock`).

| Lado | Execução | Resultado |
| --- | --- | --- |
| Aether antes, `0.23.41+199` | `-225848.LgbB9DIX` | O app foi encerrado depois de 16 respostas |
| Aether, só com as recusas corrigidas | `-230350.2s9fSgeq` | 92 de 104 iguais |
| Android 15 | `-231913.CaNzhTmm` | 117 respostas |
| Aether | `-234028.WDuNpzjd` | **116 de 117 iguais**, sem falha fatal |

A diferença é `online.socket_ping`: o Android cria soquete de ping sem privilégio e o Aether o recusa.

O que passou a funcionar em qualquer app: `DatagramSocket`, fechar um `SocketChannel` com seletor, `NetworkInterface`, `ServerSocket` e `ServerSocketChannel` em `127.0.0.1` ou `::1`, `LocalServerSocket`, e escrever em `/dev/null`.

**Isolamento.** O servidor local não abre porta no Mac: a conexão é um par de soquetes privados do processo. Um teste confirma que `TcpStream::connect` do Mac para a mesma porta falha.

**Mutações.** Nove alterações propositais, uma por vez. Oito pegas. A que tirava a recusa sem `INTERNET` sobreviveu e ganhou o teste `netd_refuses_last_and_without_internet`.

**Não verificado.** App de terceiros usando servidor local ou UDP, rede que cai com o app aberto e IPv6 externo, que este Mac não tem.

## Soquetes em trânsito, `0.23.43+201`

27/12/2026 · [Causa e desenho](../../204-rede-dos-apps.md#soquetes-perdidos-em-trânsito-27122026).

- **Vermelho e verde.** O teste novo perde 271 de 10.000 soquetes sem a correção e nenhum com ela.
- **Suíte inteira, 30 voltas.** 28 sem falha, com 1.343 testes. Antes, um soquete cortado reprovava `a_reader_stops_at_its_time…` e `a_stream_connects…` de vez em quando. Nenhum dos dois falhou.
- **As duas voltas com falha.** `truncated_pid_retires_the_activation_channel` passou de 2 s sem resposta. `a_watched_directory_reports…` não viu a reabertura de um arquivo. Causas não verificadas.
- **Mutações.** Seis, uma por vez, todas pegas. Três delas travam o teste em vez de reprovar.
- **Comparações repetidas.** Rede 116 de 117 (`-011337.GaBQilU6`) e contas 104 de 105 (`-011642.bp60XqWX`), sem falha fatal.
- **Saída das sessões.** Com a tela desbloqueada, as três primeiras saíram com código 0. A tela bloqueou durante a rodada, e as duas últimas saíram com 3 por não apresentar quadro.
- **Falta.** Abrir apps reais com a tela desbloqueada. O Uptodown carregou sem falha fatal, mas não apresentou quadro com a tela bloqueada.

O programa isolado: `cc -O1 -o /tmp/transito socket_in_transit.c && /tmp/transito 0 4 200000` (o primeiro argumento 1 mantém a cópia).

## Repetir

```bash
tests/fixtures/network-probe/build.sh PASTA
python3 tests/differential/network.py PASTA --serial emulator-5580 --out SAIDA
python3 tests/differential/network.py PASTA --aether BINARIO --home HOME_DE_TESTE --out SAIDA
python3 tests/differential/network.py --compare tests/differential/network.expected SAIDA/aether.txt
```
