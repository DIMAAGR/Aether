# AET-248 · A coleta de um status e a confirmação de parada

Revisão de 9455e429 no macOS 27 arm64, rustc 1.100.1 e Python 3.11.6. A [primeira leitura](tdd_supervisao.md) manteve duas sondas antes de abrir a fila. O rastreamento de Running::stop até terminate_and_wait mostrou que ambas consultavam o mesmo Child exclusivamente emprestado sem nenhum efeito intermediário. A segunda sonda útil fica em terminate_child, depois de registrar NOTE_EXIT. A separação dos dois momentos sobrevive à consolidação.

## Revisão por chamada

- [process](../../../src/platforms/macos/process.rs). terminate_observed assume a única consulta antes da fila, preserva saída anterior e evita criar a fila com prazo zero. terminate_child volta a consultar depois do registro. Filho já coletado ou ESRCH não representam sinal enviado. watch_child ainda trata ESRCH do registro, consulta após falha e repete depois de dormir com o mesmo orçamento. watch_and_wait confirma saída após o registro, respeita o prazo, drena cada pipe e confirma NOTE_EXIT no filho que detém. wait_for_exit não sinaliza. O antigo retorno de terminate_and_wait ainda atende o código dos testes históricos sob cfg(test).
- [binder_policy](../../../src/core/app/activity/binder_policy.rs). stop e stop_reporting compartilham 12 s, envio e confirmação. O sinal observado deve ser SIGTERM e o pedido deste supervisor precisa ter sido aceito. O sucesso de kill não prova causalidade quando outro emissor concorre. wait_success e finish exigem saída normal. policy_command prepara o executável e start_policy transfere um par exclusivo, sem reuso entre serviços.
- [binder_services](../../../src/core/app/activity/binder_services.rs) request e [app_worker](../../../src/core/app/activity/app_worker.rs) supervise preservam o status de quatro bytes little endian. T só é aceito pelo serviço elegível. O worker continua dono do repasse único de stdin em R. P continua sondando, W aguardando, K cancelando no canal que o admite. O valor i32::MAX indica espera. Após um SIGTERM anterior, os bytes ainda descrevem a morte do processo, mas a supervisão devolve NotConnected. A saída sem sinal vem de code e a sinalizada é negativa. Running::reported_code substitui quatro implementações, inclusive [child_sample](../../../src/core/app/activity/child_sample.rs) record e [installer](../../../src/core/app/activity/installer.rs) serve.
- DispatchGate::arm registra o proprietário uma vez. preflight, unlock e send atualizam etapas distintas. signal consome as transições. Não substituir conferências de vida e autorização que cruzam resolução, verificação ou trabalho de outro processo. Em serve a primeira leitura espera a conexão e as demais pertencem ao laço de comandos. A amostragem interna de record e a montagem do JSON merecem exame separado.

## Provas

Usar um ID por vez de [cases.tsv](../../../tests/reconstrucao/cases.tsv) via evidence-run, python3 -B -m unittest NOME para [stop.py](../../../tests/reconstrucao/stop.py) e python3 -B tools/architecture/focused.py ID para a biblioteca com keystore,telemetry. Os pilotos compilam trechos reais com relógio e status definidos pelo cenário, sem enviar sinais aos PIDs simulados. Registros run-20261228-, códigos Red 1 nos pilotos e 101 na biblioteca, zero nas demais colunas.

| Controle | Red | Green | Refactor | Observado |
|---|---|---|---|---|
| S4 | 180429.OWtUBKIp | 180455.K3DU1hDj | 180923.rJ7zzUkB | Duas consultas antes da fila passaram a uma, outra após inscrição. Sinal diferente e atraso recusados. |
| S5 | 180431.Icn9gEjT | 180456.s4A0B5bm | 180924.s8hxlbAC | SIGTERM entre sonda e sinal deixou de confirmar a parada. Exercita também ESRCH. |
| S6 | 180521.CLpmfaeB | 180646.BYYyxx3c | 180925.1VLjHOxh | Sem fila nem sinal com prazo zero. Primeiro piloto 180512.DGd0P9BC rejeitava o prazo no simulador antes de observar a fila. |
| S7 | 180648.KYz2uYtP | 180806.ySbyQycP | 180926.PFlhH7Ia | Worker real com par Unix e dois filhos finitos. |
| S8 | 180716.41Xi6xXS | 180824.ltmfDcLb | 180946.ccwCqpbH | Canal de serviço com o mesmo controle. |
| S9 | 180735.HDleq1c1 | 180805.xz5x8RNX | 180926.MaMZGj4q | Verificação de origem e recorte do codificador com 0, 17, −15 e −9. O Red acusou também ausência do método. |

S7 e S8 usam /bin/sleep 15 interrompido pelo supervisor e /bin/sh terminando a si mesmo previamente. Emitem exatamente um status −15 e EOF em ambos. Só o primeiro é aceito. Uma prova passou por comando, 1.527 filtradas e 11 avisos. Sem Android real ou daemon Binder. A prova isolada S9 inclui código auxiliar sem uso. A conferência de formato em 180846.XYe9oy96 identificou diferenças. Corrigidos os trechos novos sem reformatar trechos alheios de app_worker. Inventário legado sem execução 180846.SsTc0f6k e 180921.756ii8Rp aprovado. Cargo check offline locked do binário com keystore,telemetry 180946.6pcLghrX e biblioteca sem recursos padrão 180950.8DtXJzVj com 40 e 110 avisos.

Sem alteração de opção na CLI ou Settings. Reverter juntos o sinal, os três consumidores e a codificação. Em Running::cancel_and_wait a espera forçada após falha de kill ainda pode bloquear se o filho continuar vivo, inclusive com pipes cheios. Drop não distingue ECHILD de outras falhas de observação. Recuperação exige preservar posse e coleta do filho, com prazo e proteção contra reuso do PID. Não considerar essas condições cobertas pelas provas de SIGTERM.
