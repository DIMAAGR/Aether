# AET-248 · Propriedade do filho e espera

Levantamento sobre 1ea33c51, índice local da árvore d96463b6f8f59c6b. Revisão do inventário sintático por corpo via Context Mode, conferência nos originais e resumos Git via RTK. Contagens abaixo são sítios estáticos antes do corte. Não medem custo temporal.

## Revisão por método

- `src/core/app/supervisor.rs` 23–49, `run` (23 chamadas). As duas configurações de pipe e os dois vetores representam canais separados. Preservados. O filho entra em `core/services/supervision.rs::Running` assim que nasce, antes de extrair os descritores. O dono único cobre retorno antecipado e desenrolamento da pilha. Em `finish` (53–60, 8), a leitura final preserva o limite por fluxo e aceita WouldBlock.
- `wait` (62–95, 16). Os pares kill/wait em 76–77 e 82–83 eram alternativos. Um único protocolo `cancel_and_wait` atende prazo, falha de observação e destructor. Tenta recolher mesmo após erro do sinal. A primeira falha prevalece. Timeout só é reportado após limpeza bem-sucedida. No erro do observador o erro original volta ao chamador, com classe da falha secundária em stderr. Drop tenta novamente se a coleta não for confirmada. Após coleta, try_wait usa o status guardado pelo Child. Não há economia alegada de syscalls por tentativa. Se a sinalização falhar com filho vivo, a espera final pode bloquear. A garantia de Drop depende de desenrolamento, sem cobertura para abort.
- `src/platforms/macos/process.rs` 176–289. `wait_for_exit` delega a `watch_and_wait`. Mantidas a drenagem não bloqueante de até 16 KiB por vez, a conta do tempo restante e a confirmação de saída pelo processo. EOF remove uma fonte de leitura. NOTE_EXIT requer confirmação. As duas verificações de vida em `Running::stop` e `terminate_and_wait` delimitam a precondição e a tentativa de sinalização. Mantidos 12 s e exigência de SIGTERM. `finish` e `wait_success` do avaliador exigem sucesso. O cancelamento forçado não satisfaz esses contratos.
- `src/core/app/activity/binder_policy.rs` 60–97. `direct` e `installation` (7 chamadas cada) compartilhavam limpeza do ambiente e redirecionamento. `logged_policy` centraliza a configuração e vincula arquivo e modo ao mesmo seletor. `policy_command` (10) fixa ferramenta e política. `start_policy` (7) preserva par privado por lançamento, transmissão do endpoint, guarda imediata e descarte do comando antes da aplicação da política.
- `Evaluator::prepare` (100–131, 12) conserva fases I/P/V e ambiente derivado do adaptador. `supervise` (133–156, 18) verifica fase antes de iniciar, entrega apenas o canal de gestão e lança o broker. A thread do monitor agora nasce com Builder::spawn_scoped, propagando falha de criação via io. O escopo possui filho e canal. Em fluxo normal serve prontidão, aguarda monitor, propaga falha do broker antes de erro de prontidão e exige sucesso do filho em 3 s. Join explícito converte pânico do monitor em erro. Ao desenrolar a pilha, o escopo evita destacar o monitor. Em `binder_domain.rs` 307–315 e 344–378, a retirada preserva serviços antes da autoridade. O poll pode esperar indefinidamente se outro par mantiver o canal. Os 5 s de `readiness.rs` 180–192 limitam uma solicitação, sem limitar o join.

## Controles próprios

macOS 27 arm64, rustc 1.100.1. Cada linha executada isoladamente em cada etapa com umask restaurado. Logs privados com prefixo `run-20261228-`. Red saiu 101. Green e Refactor saíram 0 com um teste executado e seis filtrados.

| Nome exato | Red | Green | Refactor |
|---|---|---|---|
| unwind_after_spawn_reaps_the_owned_child | 171948.fpxKs4Hl | 172029.xFCYKnYS | 172054.ueebrCSQ |
| timeout_and_failure_share_cleanup_without_losing_status | 171953.YIiBGKhX | 172030.YhVEVuPa | 172055.RtS5cRko |
| broker_monitor_is_fallible_and_scoped | 171955.ie92Ngwy | 172031.XIHCZyph | 172055.xGuXnQrz |

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; export CARGO_MANIFEST_DIR="$PWD"; d=$(mktemp -d); trap "rm -f \"$d/supervisao\"; rmdir \"$d\"" EXIT; rustc --edition 2024 --test tests/reconstrucao/supervisao.rs -o "$d/supervisao"; "$d/supervisao" --exact NOME --nocapture'
```

Substituir NOME pelo identificador da linha. O primeiro Red observou filho vivo (waitpid WNOHANG retornou 0) após desenrolamento injetado e aguardou o próprio sleep finito antes da asserção. Agora espera ECHILD. O segundo confirmou comportamento anterior e falhou pela ausência da guarda comum. Usa /bin/sleep 1 e /bin/sh com exit 17, injeta prazo de 1 ms, BrokenPipe com mensagem original e 18 blocos de 65536 bytes por fluxo, retendo 1 MiB independente. O terceiro falhou pela ausência de spawn_scoped. É controle estrutural de ordem e configuração. Após tornar obrigatória a presença de cada marco de ordem, repetição exata 172222.aiRPYd2f passou.

Green introduziu a guarda compartilhada e o monitor falível. Refactor consolidou a limpeza de Drop com a explícita. A prova compila o runner real com observador substituído. Permanecem pendentes kqueue, saturação física dos pipes, prazo real, Binder integrado, esgotamento de recursos da thread e sinais de parada. Nenhuma opção configurável nova para CLI ou Settings. Sem bateria, build do produto ou execução de caso legado.

## Referência externa

A documentação de [std::process::Child](https://doc.rust-lang.org/std/process/struct.Child.html) descreve a responsabilidade de coletar o processo mesmo após perder o handle. [std::thread::scope](https://doc.rust-lang.org/std/thread/fn.scope.html) aguarda as threads não recolhidas ao sair. Isso fundamenta a guarda e o join explícito que trata o erro do monitor. O contrato de escopo não fornece um prazo para o trabalho de uma thread. Consulta em 28/12/2026 à documentação de Rust 1.101.0, com prova local em 1.100.1. A compilação integrada de teste de biblioteca em 172435.lF9gNfxO incluiu a guarda, sem exercer o broker real.
