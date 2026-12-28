# AET-248 · Cancelamento com confirmação de posse

Base 96e3a26f em macOS 27.0 arm64, rustc 1.100.1. Continuação de [supervisão](tdd_supervisao.md) e [parada](tdd_stop.md).

## Fluxo e decisão

- `core/app/supervisor.rs::run` cria Running antes de retirar stdout e stderr. `wait` drena além do limite, separa tempo esgotado de erro do observador e preserva este último se falhar a coleta. `finish` só é atingido no sucesso. Mantida essa ordem. Nas duas saídas por erro, os leitores locais caem antes de Running. Esperar ali mesmo após recusa do sinal podia manter vivo o leitor de um pipe cheio sem quem o drenasse.
- `core/services/supervision.rs::still_running` repete a observação somente em interrupção. `cancel_and_wait` só sinaliza após confirmação positiva. Em recusa, devolve o erro ao chamador. `drop` confere a posse uma vez em cada descarte e só tenta sinal e coleta quando ainda há filho. Não duplica consulta para sinalizar na mesma tentativa. Depois da coleta o próprio Child retém o estado. As duas consultas do piloto nesse caso são chamadas de método, não uma contagem de syscalls.
- Sem registro global ou reaper novo. Mantida a responsabilidade exclusiva de cada Running, inclusive no Binder, worker, instalador e ART. Isto pressupõe que nenhum outro coletor disputa o mesmo filho. `try_wait` não é uma operação atômica com `kill`. Uma falha permanente de observação impede confirmar posse e também impede garantir a coleta. Uma recusa permanente de sinal com um filho vivo pode prolongar indefinidamente a espera final. Não há promessa de timeout para essa falha. Não confundir cancelamento forçado com o protocolo de parada ordenada.
- Referências de contrato [Child::try_wait](https://doc.rust-lang.org/std/process/struct.Child.html#method.try_wait) e [POSIX wait](https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html). Sem alteração do Android observado, configuração de Settings ou autoridade de Trim.

## Controle focal

`evidence-run python3 -B -m unittest tests.reconstrucao.cancel.Cancel.test_NOME`, um teste por comando em `tests/reconstrucao/cancel.py`. O corpo real de Running recebe um filho simulado. `?` observa, `k` tenta sinalizar, `w` espera, `|` marca a saída do chamador com leitores. Identificadores após `run-20261228-`.

| Caso | Red (1) | Green (0) | Refactor (0) | Primeira diferença e controle |
|---|---|---|---|---|
| R248-CAN1 lost_ownership | 190850.lRq76xU8 | 190927.UZTkgn0q | 190944.mmfb6kWh | `?kw` passou a `??` em interrupção seguida de ECHILD. Erro explícito preservado |
| R248-CAN2 collected_or_live | 190856.BmI5TjQ5 | 190929.ZzseCGlV | 190947.LEiishYN | `kw?` passou a `??` em filho recolhido. Um sinal e uma coleta para filho vivo |
| R248-CAN3 refused_with_pipes | 190858.4PFUK7F2 | 190929.XjsDhZZ2 | 190947.YqElLCtJ | Espera saiu da primeira tentativa. Reconfirma vivo, já recolhido ou desconhecido no descarte |

Comentários de contrato na terceira etapa. Controles novos já existentes `tests.reconstrucao.host.Host.test_unwind` e `test_timeout`, 190948.9qeZMsng e 190948.819oyx3A, saída zero com filhos reais e observador injetado. Recusa de sinal e perda de posse foram injetadas, sem induzir reutilização de PID no host. Reverter a unidade remove a guarda de posse e recoloca a espera antes do fechamento dos leitores.
