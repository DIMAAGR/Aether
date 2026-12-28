# AET-244 · Observação de transições de filhos

Revisão sobre `82ffa653` de [record](../../../src/core/app/activity/child_sample.rs) e [child_usage](../../../src/platforms/macos/process.rs). A coleta acontece na transição solicitada pelos consumidores com rastreio. [Piloto](../../../tests/reconstrucao/child_sample.py) em macOS 27 arm64, Rust 1.100.1, Python 3.11.6. Reproduzir individualmente com evidence-run python3 -B -m unittest NOME e os nomes R244-CS1 e CS2 de [cases.tsv](../../../tests/reconstrucao/cases.tsv). Os dois recortes usam as implementações reais de record e child_usage, com Child, obtenção de contadores, tempo, conversão do status e destino em memória controlados. O teste da conversão está em [S9](tdd_stop.md).

## Decisões

- child_usage confere o estado antes e depois de usage_for. As chamadas cercam uma leitura de dados de processo por PID e não são intercambiáveis. O retorno bem-sucedido já confirma uma fotografia com o filho vivo. O estado pode mudar imediatamente depois. A fronteira da fotografia é a segunda consulta. sample_end_ns continua medindo o fim da composição dos campos. O log não é autorização futura.
- Em record uma terceira consulta imediata no sucesso saiu. Em erro ainda é necessário discriminar morte e falha de leitura. A recuperação de um status já coletado pode usar o valor que [Child::try_wait](https://doc.rust-lang.org/std/process/struct.Child.html#method.try_wait) conserva. Não atribuir uma syscall a cada chamada Rust. Uma saída logo após o retorno bem-sucedido agora preserva aquela fotografia em vez de substituí-la por um estado posterior.
- usage_for só tenta rusage_with_energy quando solicitado. rusage_for é o caminho V2 quando não há V6. current_usage não pede energia. A tarefa é opcional. mach_scale verifica o denominador. absolute_to_nanos usa multiplicação larga antes da divisão. Não foi demonstrada vantagem de guardar outro cache da base de tempo.
- O JSON usa uma String para o registro inteiro. A capacidade inicial de 512 bytes não é um limite. activity e mark emitem linhas menores de outros tipos. append ainda abre por nome com O_NOFOLLOW e O_NONBLOCK, verifica arquivo regular e exige uma escrita completa em O_APPEND. Reutilizar um descritor entre eventos mudaria a reação a substituição ou remoção do destino.

## Evidências locais

Em 181213.PFw64tDI e 181215.JZ9RFN8Q, a expectativa do piloto confundiu os números atribuídos aos campos de wakeups. Corrigida a associação de interrupt a 3 e idle a 4 sem alterar os dados. Em 181229.2RdiW7Qp e 181231.YKsne9wZ a amostra completa contou três consultas e cinco alocações novas. Após mudar o código, CS1 passou em 181250.83NUmddG. Em 181252.My8oBkMO ainda havia duas alocações na primeira chamada. Substituir o mutex do destino simulado por armazenamento local da única thread excluiu uma alocação inicial tanto na base quanto na versão atual. Repeti o Red com o piloto corrigido e somente o texto anterior de child_sample.rs lido por git show 82ffa653.

| Prova | Red corrigido, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| CS1 | 181313.yzSqCpn2 | 181316.C6IhpTVs | 181357.rCB4TSyc |
| CS2 | 181315.MJNL4t1u | 181317.obppbJqu | 181359.bpyZPxOx |

Prefixo run-20261228-. No sucesso com ou sem energia e tarefa, três sondas viraram duas. No caminho completo, quatro alocações novas viraram uma. Nos demais, duas viraram uma. Crescimento do buffer excluído. Os seis JSON sem as colunas de custo tiveram SHA-256 conjunto `cca2467b14d12b79ef08c5b1c5abe44097a82eaef406823246f0f0d7b49b1bc5` antes e depois. Incluem saída 17 prévia, sinal 15 durante a coleta, erro 13 com filho vivo e erro simultâneo à morte. Sem estimativa de latência ou contagem de chamadas Darwin reais.

Inventário legado sem execução 181359.ROxUbWny, cargo check offline locked binário com keystore,telemetry 181401.iOIRwbOp e com rust-window adicional 181405.sfrFLeNx aprovados, 40 e 39 avisos. Sem alteração de opções CLI ou Settings. A reversão é local a record.
