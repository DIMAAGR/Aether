# AET-165 e AET-249 · Falhas do diário e distribuição da mesma leitura

Base 6cf2f2a7. [Matriz do Gate](gates.md), [dono](tdd_health.md) e [Traces](tdd_gate_trace.md). Pilotos no macOS 27.0 arm64, rustc 1.100.1. Mantida a configuração do runtime e do Settings.

## Chamadas e invariantes

- `gate_trace::traced_health` prepara o PID uma vez. Em cada alteração o callback consulta o relógio, valida e tenta uma escrita por registro em `emit`. A primeira falha descarta o arquivo e o caminho passa a ignorar os eventos sem sequer consultar o relógio. A observação continua dentro de `Observed`, sem nova inscrição. O relato por [eprintln!](https://doc.rust-lang.org/std/macro.eprintln.html) podia entrar em pânico se o stderr também falhasse. A saída agora é falível, com erro ignorado só para esse aviso. Perda do diário invalida a prova do ciclo completo.
- O mesmo risco existe em `health::register`, `dispatch`, `source`, `tell` e `release`. A escrita de diagnóstico agora é independente do resultado de protocolo e do descarte. O erro de leitura continua retornando EX_SERVICE_SPECIFIC. Liberação continua removendo o handle, chamando `trim` e notificando o peer, mesmo com o canal de diagnóstico fechado. O teste de stderr não força uma falha na saída padrão do registro inicial.
- `refresh`, update e inclusão de um consumidor em amostra nova podem chamar `publish`. Se a lista estiver vazia, não há codificação nem amostra retida. `notification` prepara uma vez a interface e a estrutura HealthInfo. Os N envios em ordem continuam obrigatórios. Falha em um não interrompe os outros. A entrega individual no registro usa o mesmo construtor. A informação de morte continua sendo a autoridade para remoção.
- `Peers::changed` recebe Vec por valor. `HostService::notify` o transfere para `Parcel::new` e `notify_parcel` encaminha por `Domain::submit_parcel`. Enquanto o contrato for por valor há N−1 cópias dos bytes para N destinatários e uma transferência final. Não há alocação de outro vetor para o último. Investigar empréstimo síncrono sem compartilhar direitos de outros tipos de parcel, com prova própria antes de mudar o contrato. Nenhuma mudança na versão IHealth, no formato do callback ou na leitura da energia.

## Execução

Prefixo local run-20261228-. Um comando por ID sob evidence-run. Para Python usar `python3 -B -m unittest` e o nome em [cases.tsv](../../../tests/reconstrucao/cases.tsv). Para a biblioteca usar `python3 -B tools/architecture/focused.py R165-HEALTH9` com CARGO_BUILD_JOBS=1 e CARGO_NET_OFFLINE=true. O filtro exige exatamente um sucesso. Nenhum caso legado executado.

| Contrato | Red | Green | Refactor |
|---|---|---|---|
| R165-LOSS | 192309.of0SNg4w, filho 101 após escrita curta | 192321.aj2JSUAp | 192330.g07biTm8 |
| R165-HEALTH9 | 192520.0KdzcMaT, filho 101 com stderr fechado | 192827.P8jxGB0i | 192934.7tXWcNdO |
| R249-PUBLISH | 192802.vM0yjVi8, contagens 0,1,2,3,32,0 | 192822.NbTPSTqy | 192933.ZXvj9DxX, contagens 0,1,1,1,1,0 |

LOSS executa o entry point com falha simulada de relógio, escrita curta ou canal partido. Verifica o erro original do serviço simulado depois de sete eventos, uma liberação de arquivo e um aviso em stderr disponível. Repete com socket realmente fechado. HEALTH9 usa libtest com filho isolado e libnotify real, leitura e peers controlados. Provoca erro de leitura antes da primeira demanda, morte parcial e retirada final. PUBLISH invoca os escritores reais em memória, compara os bytes de cada entrega e injeta falha no handle 8. Não mede latência Binder ou a bateria do usuário.

Controles repetidos depois do ajuste. R165-MEM 192332.JiSwmbDJ, HEALTH3 192956.bRo51Euk, HEALTH4 192956.S6GJqR3R, HEALTH8 192957.7iO7XdCS e TRACE1 192957.giJ0K0I9 passaram. Reverter as mudanças de entrega e de diagnóstico separadamente mantendo os pilotos para detectar o retorno da falha.
