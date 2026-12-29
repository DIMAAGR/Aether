# AET-248 · Transferência de stdin entre Core e worker

Plano anterior ao Red sobre 40648878. [Revisão e consumidores](revisao_app_worker.md). Alvo apenas Worker::release_activity e Worker::serve em app_worker.rs. Closures existentes de falha ignoram o argumento. Manter a chamada dos companions e o tipo File no protocolo do apresentador. Um empréstimo privado de FD deve durar só a execução síncrona do callback. Manter a posse do escritor original até retornar do callback e emitir R somente no sucesso.

Pilotos em tests.reconstrucao.app_worker.AppWorker. Cada caso compila os métodos reais extraídos em temporário privado. O escritor é um UnixStream local, com observação encaminhando a duplicação efetiva de BorrowedFd e contador por processo. A sonda de vida, o host, a autoridade e a parada são dublês. Nenhum processo de aplicativo, IPC Binder, volume ou janela gráfica. O controle de erro de duplicação é injetado.

* AW1 test_companion_release. Usar a própria chamada de Companions::start em um worker com stdin concedido. Observar zero duplicações, um único R, EOF e recusa de nova entrega. Rejeitar filho já encerrado e não entregar antes da verificação de vida.
* AW2 test_visual_handoff. Validar que o callback visual e o background ainda recebem um File independente. Conferir ausência de byte antes da autorização, um byte após o aceite e escrita posterior pelo descritor entregue. Falhar antes de chamar ready se a duplicação real for recusada. Uma recusa do callback sem uso do FD não deve duplicar nem liberar o processo, mesmo se o host não pudesse criar outro FD.

Não mudar espera de compositor, identidade e sequência, registro de componentes ou autorização, nem testes congelados. Se a posse do File, a precedência das falhas no caminho visual ou o protocolo de ativação mudarem, reverter a separação do empréstimo.

## Execução focal

Janela em 78652be7, macOS 27 arm64, rustc 1.100.1 e Python 3.11.6. Comandos executados separadamente e em sequência a cada fase, uma função unittest por invocação. Os IDs abaixo identificam os diretórios locais de evidence-run com stdout, stderr e código de saída.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.app_worker.AppWorker.test_companion_release'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.app_worker.AppWorker.test_visual_handoff'
```

| Fase | AW1 | AW2 | Resultado observado |
| --- | --- | --- | --- |
| Red | run-20261228-231337.4asSl5LM | run-20261228-231340.SJjEfeYx | Ambos 1. Uma cópia descartada no companion. No controle de recusa sem consumo, o erro Other injetado na cópia escondeu PermissionDenied. |
| Green | run-20261228-231347.K9ujxh8n | run-20261228-231349.j5lLmZN4 | Ambos 0. Worker::release_activity empresta BorrowedFd. Worker::serve duplica somente para o consumidor que retém File. |
| Refactor | run-20261228-231403.ffaEGeVg | run-20261228-231405.4j4rNZTG | Ambos 0. A conversão em presenter_input é comum aos dois ramos com os momentos originais de aquisição preservados. |

AW1 recebeu R seguido de EOF sem duplicação e recusou reentrada com BrokenPipe. Filho encerrado foi rejeitado antes de consumir stdin. AW2 observou exatamente uma duplicação por ramo visual, ausência de byte antes da autorização, sequência Rx e EOF, além de nenhuma liberação nas recusas. O x comprova que o escritor transferido continua válido depois da entrega. O contador mede chamadas de duplicação na fixture, sem extrapolação de tempo ou memória para o boot. A comparação byte a byte com 78652be7 desde o adaptador gerenciado até o fim do arquivo confirmou a preservação dos testes antigos, inclusive de EOF e erro. Nenhum teste legado, build Cargo ou bateria foi executado neste recorte.
