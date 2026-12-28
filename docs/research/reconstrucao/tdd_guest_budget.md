# AET-248 · R248-VIEW6 · rodada finita do log do worker

## Plano anterior à intervenção

Revisão `d83a14e6`, [análise do presenter](revisao_presenter.md). Em `src/core/app/activity/diagnostics/guest.rs` (SHA-256 `77564547dd5c92b97cb90bb9d4f7408b30a5f806b4e4e04f9627796b9a714256`) o método read consome blocos de 16 KiB até EOF. Um escritor que publique bytes entre cada par de leituras pode impedir o retorno mesmo após uma exceção completa. A linha retida já tem teto de 4096 bytes. O risco está na espera por EOF e na impossibilidade de devolver controle à fila.

* Em `presenter.rs:342–353,413–430`, observe chama read se a fila detectar desconexão **ou** log legível. Ao desconectar pode ser a última chamada. Limitar cegamente a quatro blocos perderia uma exceção já gravada no quinto. Quando encontra a falha o chamador ainda observa o tamanho da pilha em passos de 100 ms por até 2 s nominais.
* Em `presenter.rs:765–776,815–850`, watch consome o log antes de parar ou promover a sessão. Transfere o mesmo leitor para present. Dados posteriores à fronteira continuam legíveis pelo offset do arquivo regular monitorado. A leitura de recibos em `diagnostics/receipt.rs:23–79,103–125` reabre os fluxos independentemente e verifica a condição fatal nos caminhos candidatos a sucesso.
* A proposta mantém o contrato de escrita por acréscimo. Após quatro leituras positivas por chamada, uma consulta de posição e uma de tamanho sobre o FD já aberto fixam quantos bytes faltam. Ler até essa fronteira, sem avançar sobre a próxima rodada. Até três leituras positivas e EOF dispensam essas consultas. No quarto bloco exato com zero restante, a leitura limitada deve devolver EOF lógico sem nova leitura do host. Preservar EINTR, primeira causa, conteúdo sanitizado e fragmento pendente. A fronteira inclui tudo já escrito quando a rodada começou, mesmo em desconexão. Bytes publicados depois dela não têm garantia de observação ao vivo se a janela já saiu. O prazo não é absoluto, pois o volume inicial pode ser grande.
* O piloto deve obter Red pela falta de retorno perante acréscimo contínuo, com sentinela que impede espera indefinida. Medir leituras, posição, consultas de tamanho, fila de bytes posterior, entrada sem trabalho, quatro blocos exatos, falha completa além deles e fragmento resolvido na rodada seguinte. Reproduzir a exigência de posição final após a primeira falha com 50.000 bytes posteriores, sem executar ou modificar `tests/reconstrucao/diagnostic.py:52–75`.

## Inventário da fonte inicial

| Posição | Método | Decisão e uso |
|---|---|---|
| 4:15 | fatal_kind | Preservar consumo sequencial de campos, famílias de marcadores e detecção do recibo. Os next sucessivos avançam tokens diferentes. |
| 52:29 | open | Manter worker_stream de diagnostics/mod.rs:24 com O_NOFOLLOW, O_NONBLOCK e arquivo regular. |
| 61:29 | file | Manter empréstimo para a fila e para estabilização da pilha. |
| 67:29 | read | Limitar apenas a rodada viva. Os clear do vetor em ramos distintos atendem linha normal ou primeira exceção seguida de break. |
| 105:15 | java_failure_context | Manter filtragem do nome da classe e thread e caso de prioridade. Consumido pelo monitor, pilha e recibo. |
| 136:15 | pending_syscall | Preservar extração restrita, sem copiar registradores. |
| 160:4 | trace_class | Preservar lista de caracteres e limite de nome. |
| 172:15 | stack_trace | Preservar limites de 32 MiB, 64 registros e 16 quadros por causa. Vetores distintos guardam bytes e relatório. Os testes de prefixo de quadro ocorrem em decisões diferentes ao consumir o sinal headless. |
| 229:4 | worker_trace | Preservar abertura com cursor próprio para análise posterior. |
| 235:25 | benchmark_failure | Preservar busca da causa aninhada apenas quando a primeira exceção coincide. |
| 254:25 | report_stack | Preservar gate do launcher e saída sanitizada. |

## Execução focal e resultados

macOS 27.0 arm64, rustc 1.100.1 (20ddd0171 2026-11-25), Python 3.11.6. Uma execução por etapa na janela reservada, sem Cargo ou bateria. Os IDs abaixo identificam os diretórios sob `~/.local/share/aether-context-tools/logs/`, com stdout, stderr e código originais.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.guest_budget.GuestBudget.test_finite_turn'
```

O [piloto](../../../tests/reconstrucao/guest_budget.py) extrai GuestLog e java_failure_context, compila em temporário privado e exige recibo de um único caso libtest `finite_turn`. Um adaptador de File usa duas aberturas independentes do mesmo arquivo regular. Acrescenta um byte após **cada** leitura positiva nos cenários de crescimento, inclusive no último bloco consumido. A ordem é determinística, sem uma thread concorrente dependente de temporização. O adaptador conta chamadas da interface Read, Seek e metadata. As verificações de posição e tamanho fora da janela usam diretamente o arquivo subjacente. A fila do macOS e o controle de abertura de worker_stream ficam fora desse instrumento.

* **Red** · `run-20261228-194836.xwC1FWSO`, saída 1. No cenário com escritor ativo o método pediu uma 25ª leitura, que disparou o erro sentinela em vez de aguardar para sempre. A exceção estava completa no quinto bloco. O compilador indicou a função de contagem de metadata sem uso no piloto inicial.
* **Green** · `run-20261228-194849.hyWhJBVa`, saída 0. Read::take sobre o próprio leitor passa a limitar o restante ao tamanho observado menos a posição. Não há cópia do arquivo, offset paralelo ou reabertura. A fronteira é fixada uma vez, mesmo com falha já reconhecida. Oito leituras de um byte bastaram para a origem com quatro bytes iniciais e acréscimos contínuos. SHA-256 de guest.rs nesta etapa `c2c3dac256f5179fdf12f9842f8e17d7bf7f0128bdfae3f2605ca34d9e5552e4`.
* **Refactor** · `run-20261228-194910.DxCJJoZa`, saída 0. O limiar local SNAPSHOT_AFTER explicita a política de quatro leituras com progresso. O código documenta por que contar leituras curtas e manter o mesmo descritor. Conferidos os mesmos contadores do Green e o mesmo piloto, SHA-256 `9748622abb6274c6d72931e3d8c401c3f34f12a15050430c63b25c4e0985aa85`.

| Primeira rodada | Read | Seek | metadata | posição / tamanho | Controle |
|---|---:|---:|---:|---|---|
| Exceção após quatro blocos e escrita contínua | 6 | 1 | 1 | 65587 / 65588 | Inclui EINTR inicial, identifica a primeira falha e deixa o acréscimo posterior para a próxima chamada. |
| Crescimento com leituras de um byte | 8 | 1 | 1 | 8 / 12 | Termina sem precisar de bloco cheio ou EOF físico. |
| Quatro blocos exatos | 4 | 1 | 1 | 65536 / 65536 | Limite restante zero dispensa a quinta leitura do arquivo. |
| Exceção sem newline | 5 | 1 | 1 | 65582 / 65582 | Só retorna causa depois da quebra de linha na rodada seguinte. |
| Vazio | 1 | 0 | 0 | 0 / 0 | Ausência de falha. |
| Linha comum | 2 | 0 | 0 | 4 / 4 | Sem consulta auxiliar. |
| Duas exceções e 50.000 bytes | 4 | 1 | 1 | 50093 / 50093 | Mantém a primeira causa sanitizada, drena até o fim e persiste a causa após nova escrita. |

O ganho demonstrado é o retorno em presença de acréscimos contínuos. O custo adicional na quarta leitura é uma consulta de posição e outra de tamanho, inclusive para o arquivo estável de 50.093 bytes. Uma falha nessas operações é propagada como erro de E/S. A fronteira cobre o log publicado em um arquivo regular que cresce por acréscimo, sujeito a I/O bem-sucedida. Truncamento concorrente, EINTR perpétuo, latência de armazenamento e tempo total até a saída do app não foram validados. O piloto não executou a desconexão real. A exceção tardia foi comprovada na chamada que esse caminho usa. `tests/reconstrucao/diagnostic.py` permaneceu sem execução e com o mesmo SHA-256 `69b79cb31eaf16016136fceb4fba1ad6719be6c134d65960617148351a5d5db5`.

## Posições finais

SHA-256 de guest.rs `0ac260453e112c77c3df839560166f5294da40ab25561ba7887ebe4c3ca78b5c`. Apenas read em 68:29 foi alterado neste recorte. Permaneceram fatal_kind 4:15, open 52:29, file 61:29, java_failure_context 123:15, pending_syscall 154:15, trace_class 178:4, stack_trace 190:15, worker_trace 247:4, benchmark_failure 253:25 e report_stack 272:25. Nenhuma opção nova para CLI ou Settings.
