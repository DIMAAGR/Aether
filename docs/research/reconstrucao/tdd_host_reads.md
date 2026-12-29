# AET-251 · Reutilização da fachada de HostOwners

Plano em f8e8c0ad, a partir da [triagem](triagem_duplicacoes_4dcc.md#oportunidade-concreta-em-hostownersowners). O helper de verificação de propriedade da campanha deve ler a mesma fachada apenas uma vez por invocação, preservar a ordem de falhas e reabrir no próximo uso. Sem alteração de método de produto, identidade dos seletores ou bytes dos blocos legados.

* R251-HR1 test_counts. Fachada e filho privados, zero, um e dois marcadores. Contar chamadas reais de read e depois trocar o conteúdo para detectar retenção entre invocações.
* R251-HR2 test_refusals. Digest errado no segundo marcador com arquivo antigo presente, precedência sem marcadores, ausência de marcador, declaração e símbolo duplicados. A recusa mantém todas as asserções anteriores.

## Mudança e limites

[HostOwners.owners](../../../tests/reconstrucao/host_owners.py#L218) continua verificando o digest do intervalo exato em bytes após localizar o marcador. Nas seis chamadas diretas frozen sempre é uma lista. Com marcadores, read e encode ocorrem uma vez antes da recusa da origem antiga. Sem marcador a recusa precede qualquer leitura. A string de mod é reutilizada na tabela de símbolos e os demais arquivos continuam independentes. Nenhum valor sobrevive à chamada. O arquivo de teste requer uma árvore estável e não tem função de detectar alterações simultâneas. A leitura repetida de admission pelo controle independente de HO4 ficou fora deste recorte.

O [controle de custo](../../../tests/reconstrucao/host_reads.py) envolve read sem substituir o acesso ao disco. Em três configurações, as sequências anteriores tinham duas, três e quatro chamadas de mod, mais uma do filho. Agora cada configuração observa uma chamada de mod e uma do filho. Para os tamanhos e chamadas de HO1–6 levantados na triagem, isso corresponde a reduzir de 18 para seis leituras de fachada. Os 463.571 bytes lógicos evitáveis são cálculo por tamanho dos arquivos, sem estimativa de ganho de tempo ou de bytes físicos no dispositivo.

## Registros

Python 3.11.6 no macOS 27.0 arm64. Diretório TemporaryDirectory privado com Rust apenas textual e marcador com caractere multibyte. Nenhuma compilação. Um comando por seletor completo, recibos com prefixo run-20261229-.

```sh
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' focal "$mask" nice -n 15 python3 -B -m unittest "$seletor"
```

| ID | Seletor após tests.reconstrucao.host_reads.HostReads. | Red | Green | Refactor |
|---|---|---|---|---|
| R251-HR1 | test_counts | 070441.SdqWpDQj | 070452.6STu4srY | 070503.2CaRAfZC |
| R251-HR2 | test_refusals | 070446.EIbXRgcu | 070452.N0KtpfrP | 070503.gStcrnGT |

Em 070441.Ox9f2GjJ o novo HR2 esperava indevidamente o nome do marcador na mensagem de divergência. A asserção existente exibe os hashes. Corrigida apenas a nova fixture para exigir o digest esperado de cada bloco. O Red válido confirmou duas leituras em vez de uma na recusa do segundo bloco. HR1 falhou nas três configurações. Ambos os Reds saíram com 1. Green e Refactor saíram com 0, um teste cada. A refatoração separou a captura inicial da iteração de marcadores, preservando a precedência das falhas e a mesma asserção por intervalo.

Rechecagem individual dos seis consumidores da suíte nova, todos com saída 0 e um teste. Prefixo tests.reconstrucao.host_owners.HostOwners.

| ID | Método | Recibo |
|---|---|---|
| R251-HO1 | test_volume_owners | 070504.IKTKggah |
| R251-HO2 | test_grant_owners | 070504.wdoT9cJl |
| R251-HO3 | test_syscall_owners | 070505.o1LpShiB |
| R251-HO4 | test_worker_owners | 070505.DFfQmOex |
| R251-HO5 | test_process_owners | 070505.jnCHFCat |
| R251-HO6 | test_file_owners | 070506.zMIRyDrJ |

A investigação reaproveitou a consulta local de host_owners e conferiu o trecho corrente e recibos via Context Mode. Resumo Git por daily/RTK. O digest de módulo Python para planejamento futuro muda, as tabelas dos seletores existentes ficam intactas. Sem execução de provas congeladas ou validação em lote.
