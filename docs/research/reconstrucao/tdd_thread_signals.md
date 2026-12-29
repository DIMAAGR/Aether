# AET-241 · custo local de sinais

Plano anterior à edição de produção. [Grafo, invariantes e métodos preservados](revisao_thread_signals.md). Provas isoladas de Rust pelo piloto Python, sem libc real, entrega, handlers, encerramento de worker ou guest. Asserções de trabalho lógico, sem alegar ganho de tempo ou efeito em código otimizado.

- R241-TS1 · tests.reconstrucao.thread_signals.ThreadSignals.test_local_pid. Extrair kill, own_signal e slot reais. Dublê do processo conta pid e captura exit_worker(0). Erro de número deve anteceder toda consulta. Para o restante, validar sonda própria, visibilidade de alvo e grupo, signal 64, PID truncado para i32, ação ignorada, término voluntário e recusa de tratar handler próprio. Esperado Red por chamadas repetidas, Green com uma leitura da identidade após validar o número, sem cache entre chamadas.
- R241-TS2 · tests.reconstrucao.thread_signals.ThreadSignals.test_mask_constants. Extrair as expressões reais de combinação em deliver, sem compilar a função de entrega inteira. Usar a tradução real com números Darwin sintéticos distintos e posição ausente. Comparar a um oráculo bit a bit todas as posições Linux e host, conjuntos cheios, vazios e mistos, incluindo bits só de um lado. Contar traduções de conjunto nas expressões, inclusive onde um valor variável coincide com todos os bits. Red com quatro por par. Green com duas. Constantes derivadas somente de host_signal, sem índice mutável ou segundo catálogo.
- Reverter apenas a alteração correspondente se houver mudança de precedência, disponibilidade ou máscara. A prova não avalia entrega assíncrona, coerência entre gerações de ação, código de máquina ou desempenho temporal.

## Evidência focal

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1, edição 2024, diretório privado por processo. Substituir NOME por um seletor de cada vez.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.thread_signals.ThreadSignals.test_NOME
```

Prefixo local `run-20261229-`. Cada Red retornou 1 na asserção de custo após os controles funcionais. Green e Refactor retornaram 0 com um caso cada.

| Caso | NOME | Red | Green | Refactor |
|---|---|---|---|---|
| TS1 | local_pid | 013139.v6QDg3ZC | 013156.SPdmbkxJ | 013205.2KkbakSh |
| TS2 | mask_constants | 013142.YgEgvuOR | 013158.geGnHmRQ | 013206.xjZUJqNF |

TS1 reduziu 51 consultas a 22 para 22 decisões com sinal no intervalo e manteve zero nas quatro recusas iniciais. A mensagem de fim voluntário em stderr vem da chamada ao dublê de exit_worker, que interrompe só o fluxo do piloto com panic capturado e verificado. TS2 passou de 9.380 a 4.690 traduções nas 2.345 combinações. A tabela sintética inverte os números dos 29 sinais representáveis. O oráculo preserva bits ausentes e distingue posição de origem e de destino. O refactor nomeou as duas máscaras constantes. Produção final em signals/actions.rs:34,221 e signals/mod.rs:45–60,112. O diff das fontes de sinais passou na conferência de espaços.

Consultas agrupadas no índice local e processamento de grafo, fontes, logs e diff via Context Mode. Saída extensa truncada do processamento exigiu leitura direta dos trechos das três fontes sob revisão para completude. RTK via daily nos resumos Git. Sem novo sync pelo agente, sem Cargo, integração, baseline ou alegação de economia temporal.
