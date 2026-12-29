# AET-241 · Diferencial preparado de MSG_TRUNC em NETLINK_ROUTE

Plano anterior à implementação de R241-LI5–7, continuidade de [LI1](tdd_linux_inet.md). A consulta deve partir de uma Activity de APK próprio ARM64 de páginas de 16 KiB, API 35, sem permissões declaradas. Em `linux/sockets/endpoints.rs:67–139` é a identidade app que seleciona netlink local. A condição de shell ou system_server não demonstra o mesmo contrato. Não trocar UID, usar outra aplicação, alterar autorização ou escolher target SDK inferior para contornar uma recusa.

O perfil `tests/differential/network.py` usa rede pública. Não executá-lo para esta prova. Herda-se a convenção de etiqueta e fase de accounts.Probe e a embalagem JNI de visual-probes. A coleta deve ser nova por lado. accounts.main colapsa linhas repetidas, e accounts.compare admite pares igualmente incorretos. Não reaproveitar esses resultados como recibo de LI1.

A fixture pede só RTM_GETADDR IPv4 sem multicast e sem tráfego externo. Confirmar resposta multipart com a sequência esperada. Antes de consumir, medir N e o prefixo do cabeçalho em capacidades 0 e 8, com e sem MSG_TRUNC, em recvfrom e recvmsg, inclusive dois iovecs. O ponteiro de endereço é nulo e o buffer nunca alcança o payload. Não imprimir cabeçalhos, portas, sequências, IPs ou interfaces. Distinguir prefixo íntegro, guardas e avanço após consumo. O N de um lado não define o de outro. Contrato de [recvmsg](https://man7.org/linux/man-pages/man2/recvmsg.2.html) e [netlink_recvmsg](https://github.com/torvalds/linux/blob/v6.12/net/netlink/af_netlink.c#L1824-L1849). Uma política negativa ou resposta incompleta bloqueia a prova positiva.

O comparador só recebe recibos locais saneados, separados e limitados. Confere lado, identidade de artefato declarada, conclusão e oráculo em cada lado antes de aceitar paridade. Não inicia processos convidados.

| ID | Seletor em tests.reconstrucao.netlink_compare.NetlinkCompare | Controle |
|---|---|---|
| R241-LI5 | test_different_sizes | N diferentes válidos, retorno lógico e cópia curta |
| R241-LI6 | test_invalid_receipts | lados repetidos, artefato, formato, tamanho, falha e duplicação |
| R241-LI7 | test_negative_controls | mesmo erro nos dois lados, flag, prefixo, sentinela, consumo e política |

O Red de instrumento usa deliberadamente comparação insuficiente. Não representa falha observada em Android. Nenhum resultado sintético equivale a execução da fixture.

## Separação e limites

`tests/fixtures/netlink-trunc/` contém AndroidManifest.xml, ProbeActivity.java, probe.c e build.sh. Método JNI measure confere a faixa ordinária do app ID antes de socket, não troca credenciais e fecha o único FD antes de retornar. observe usa NETLINK_ROUTE com destino kernel implícito, sem bind, grupo, DNS ou INTERNET. A [política Android sobre RTM_GETLINK](https://android.googlesource.com/platform/system/sepolicy/%2B/fa1b5c7fb258aec0c2e0792d83beb245406160a9%5E%21/) reforça a separação entre classes de mensagem. Não se pede RTM_GETLINK. Esta fonte não prova admissão de RTM_GETADDR em android-15.0.0_r1. A consulta da tag pelo navegador não retornou seu conteúdo e não houve cópia AOSP pertinente no índice. Admissão ainda depende do ambiente de referência.

A primeira observação é recvfrom com MSG_PEEK, MSG_TRUNC, MSG_DONTWAIT e limite de 16 bytes. Exige RTM_NEWADDR da sequência solicitada e dump não interrompido. N deve comportar nlmsghdr e ifaddrmsg, embora só se copie o cabeçalho. Os quatro retornos esperados por API são 0,N,8,N para capacidades 0,0,8,8 e pedidos alternados de comprimento real. Todos os recvmsg devem marcar truncamento, inclusive sem pedido do tamanho lógico. Os iovecs não contíguos têm guardas independentes. O consumo deve devolver N e o cabeçalho inicial. A leitura seguinte deve mostrar NLMSG_DONE da mesma sequência. Uma política impeditiva, EAGAIN inicial ou mais de um datagrama de dados bloqueia esta fixture limitada. Não é prova de erro de compatibilidade. A ausência de endereços no relatório decorre também do teto de cópia. A decisão não comprova a integridade do payload nem o status contido no corpo do DONE.

Na fase de validação, usar o mesmo APK assinado em Android e Aether, cada um em seu ambiente descartável, com a identidade `dev.aether.netlinktrunc/.ProbeActivity`. Preservar o resultado bruto com o executor autorizado do lote. Não usar diretório pessoal ou registros de outros apps. Aplicar ADR 084 à execução inteira, conferindo término, origem de log do processo e ausência de fatais. Só após essas verificações extrair, sem deduplicar, as mensagens da etiqueta NetlinkTrunc daquela execução em ordem original, uma fase local por arquivo, sem prefixo do logcat e com LF final. É o formato de `accounts.Probe` para fase local, sem o conjunto ordenado de accounts.main. Os campos são size, from, msg, prefix, guards, consume, advance e end. Não passar logs completos ao comparador.

```sh
python3 tests/differential/netlink_trunc.py --record android "$APK" "$ANDROID_PHASE" > "$ANDROID_RECEIPT"
python3 tests/differential/netlink_trunc.py --record aether "$APK" "$AETHER_PHASE" > "$AETHER_RECEIPT"
python3 tests/differential/netlink_trunc.py "$ANDROID_RECEIPT" "$AETHER_RECEIPT"
```

Na receita, preservar o stdout de cada invocação individual por evidence-run e usar o respectivo stdout.log como recibo. Cada operação precisa sair 0. O modo record calcula SHA-256 via Python 3.11 sobre o APK apontado. O hash vincula as declarações ao arquivo passado e não autentica por si só o processo emissor ou a instalação. bounded limita cada entrada textual a 2048 bytes. validate reconstrói o texto esperado de oracle a partir de um único N canônico entre 24 e INT_MAX. read exige lado e SHA válidos. verify exige os lados em ordem e artefato comum.

## Execuções realizadas

macOS arm64 27.0, Python 3.11.6. Na revisão 3cd33622 o espaço disponível foi de 4,2 GiB antes e após os builds. Registros sob `run-20261229-`. A primeira versão `011904.O1mvUA5r` e a final com conferência de app ID e flag de interrupção `011915.SSCQWzWr` saíram 0. O JDK emitiu avisos de acesso nativo via apksigner. SDK 35, build-tools 36.1.0, NDK 29.0.14033849. A assinatura descartável e o alinhamento do APK foram verificados. Três segmentos LOAD R, RX e RW com alinhamento 0x4000. O SHA-256 de `target/netlink-trunc-li1-final.noindex/netlink-trunc.apk` foi `b06cb4aa4fc108948911239425dd821f778a33abc946c24391801879fd04d83d`. Recompilar cria outra assinatura. Usar a mesma saída de um build nos dois ambientes.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 sh tests/fixtures/netlink-trunc/build.sh "$NOVO_DIRETORIO_EM_TARGET"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.netlink_compare.NetlinkCompare.test_NOME
```

| NOME | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| different_sizes | 011729.TVEUlO2M | 011743.tGVi9kXL | 012006.h1rqa453 |
| invalid_receipts | 011729.yuxurBTd | 011743.utOJxuA7 | 012007.F0IvEDWw |
| negative_controls | 011730.qt6Q0bwR | 011744.xkW4f80w | 012007.reh4mYYN |

A comparação ingênua falhou com tamanhos diferentes legítimos, aceitou a repetição de lado e aceitou o mesmo retorno errado dos dois lados. O novo formato de registro foi coberto antes da função existir, Red `011933.8FHNRoP9`, Green `011950.BarBz29q`. O reforço do tamanho mínimo encontrou aceitação indevida de 17, Red `011956.CC7pd9ua`, Green `012006.SIZCJHEs`. Refactor explicitou o mínimo e a comparação de relações. Apenas Python sintético e construção local. Nenhum teste diferencial real executado, instalação, boot, tráfego ou Cargo. RTK para resumos, Context Mode para consulta e recortes de evidência. A investigação da fonte AOSP local teve consulta corrigida por campo não aceito e retornou ausência de fonte.
