# AET-189 — Descritores que passam para o processo errado

**Marco:** M07 · **Estado:** Concluída · **Depende de:** AET-149 · **Destrava:** suíte sem falhas intermitentes

## Problema

A suíte falhava às vezes, cada vez num teste diferente. Os testes esperavam o fim de um canal e recebiam `WouldBlock`.

## Causa

O macOS não tem `SOCK_CLOEXEC`. O socket nasce herdável e uma segunda chamada o protege. Um processo criado por outra thread nesse intervalo fica com o canal enquanto viver. Isso vale também para o runtime: um worker podia receber um canal que não era dele.

Há uma segunda janela, curta: entre `fork` e `exec`, o filho segura tudo do pai, inclusive travas de arquivo.

Medido fora do Aether, em 8 s por caso, fechando uma ponta e lendo a outra:

| Outras threads | Pares | Fim atrasado | Acima de 20 ms | Pior caso |
| --- | ---: | ---: | ---: | ---: |
| Não criam processo | 4.665.779 | 0 | 0 | 0 |
| Criam `sleep 0.05` | 2.975.923 | 85 | 14 | 61 ms |
| O mesmo, por `pre_exec` | 3.008.168 | 81 | 19 | 63 ms |

O pior caso acompanha a vida do filho.

## Correção

- `platforms::process::sealed` cria o processo. No filho, antes do `exec`, marca para fechar todo descritor acima de 2. Só o que passa por `inherit_private_fd` volta a ser herdável. Com 65.536 descritores ou mais, a criação falha.
- Todo processo criado em `src` usa `sealed`. Ficam de fora os comandos que a CLI executa no próprio lugar.
- A janela curta não some. Os testes que dependem dela esperam a condição com `shared::testing::eventually`, por no máximo 5 s. Um vazamento real dura a vida do filho e continua reprovando.
- Dois testes tinham outra causa. `a_change_is_reported_once` usava um nome de notificação comum a todo o Mac. `thread_cpu_reports_the_running_caller` exigia 10 ms de CPU em 20 ms de relógio.

## Critérios

- [x] Teste da causa, com controle negativo: `a_child_holds_only_what_it_was_given`. O filho comum fica com o canal alheio, o selado não, e os dois recebem o canal entregue.
- [x] 30 execuções limpas em paralelo. Passaram 48 de 48, quatro por vez. Antes, falhavam 3 de 8.
- [x] Clippy limpo com `keystore`.
- [x] Suíte completa: 1186 aprovados, 0 falhas, 19 ignorados (`run-20261222-193251.iZDBKZgl`).
- [x] Sessão real com a criação selada: Gallery e Markor sobem todos os processos e só param na tela bloqueada do Mac (`screen_locked=1`). Não conta como aprovação dos apps.
