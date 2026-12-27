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

## Repetir

```bash
tests/fixtures/network-probe/build.sh PASTA
python3 tests/differential/network.py PASTA --serial emulator-5580 --out SAIDA
python3 tests/differential/network.py PASTA --aether BINARIO --home HOME_DE_TESTE --out SAIDA
python3 tests/differential/network.py --compare tests/differential/network.expected SAIDA/aether.txt
```
