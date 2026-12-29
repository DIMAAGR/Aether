# AET-241 · R241-NET1 · lista de interfaces

[Revisão e limites](revisao_inet_stream.md). Plano anterior ao corte. Extrair is_own e o consumidor refusal em rustc isolado, com lista sintética de duração delimitada, contadores e erros injetados. Nenhuma biblioteca de resolução ou conexão será chamada. Medir endereços interpretados por tentativa, consultas e liberações da cabeça original. Garantir recusa antes da consulta em loopback, falha fechada ao faltar lista, zero entradas, endereço nulo, família não interpretada, acertos inicial e intermediário, ausência, repetição com mudança e duplicatas. Preservar uma consulta por tentativa elegível e uma liberação por sucesso.

Se comprovada leitura excedente, encerrar apenas a travessia no acerto. Reverter a condição do laço em caso de divergência. NET2 e unix_stream permanecem intocados. Sem alteração do escopo da sessão, permissões, erros públicos, tratamento de endereços ou política do supervisor.

Seletor `tests.reconstrucao.inet_stream.InetStream.test_own_stops_and_releases` com `selecao.pilot`. A prova mede chamadas da travessia em uma cópia da função. A decodificação binária de sockaddr, o custo do kernel, os direitos de acesso reais e a integração do supervisor ficam fora da prova.

## Prova focal

macOS 27.0 arm64, rustc 1.100.1 e Python 3.11.6. Execução sequencial, somente o seletor novo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.inet_stream.InetStream.test_own_stops_and_releases
```

| Etapa | Evidência | Saída | Visitas por tentativa |
|---|---|---|---|
| Red | run-20261228-233114.i035FSqH | 1 | 0,0,0,3,4,5,2,1 |
| Green | run-20261228-233122.QVHT8QjJ | 0 | 0,0,0,1,4,4,2,1 |
| Refactor | run-20261228-233128.03Qg8bJC | 0 | 0,0,0,1,4,4,2,1 |

Ordem das tentativas conforme o piloto. Loopback, erro da lista, lista vazia, IPv4 local repetido, ausência após mudança, IPv6 local após entradas sem endereço válido, acerto final e IPv6 ausente. As asserções de recusa, aquisição e liberação já passaram em Red. Green limitou a condição da travessia. Refactor interrompe no acerto antes de obter o próximo ponteiro, mantendo um único free na saída comum. A função recebe endereço já interpretado pelo supervisor e não mantém estado para a próxima tentativa.

Consulta ao índice local e conferência numerada dos arquivos, processamento de casos e resultados em Context Mode e resumos Git por daily. Integração, confirmação em compilação do produto e sincronização central separadas.
