# AET-247/248 · Fatos já verificados em uma abertura

Contagem por leitura de `aether open <pacote> --regime quickcore`, app externo instalado, sem sessão aberta. O recibo do container é lido e analisado cerca de nove vezes, cada uma com a raiz (cinco aberturas de diretório) e `locate`.

| Leitor | Leituras | Situação |
|---|---|---|
| `open_or_show` e `launch_installed` → seleção | de 2 para 1, com SHA-256 de base e splits | a primeira tentativa leva a seleção. Depois de esperar outra sessão, a seleção é refeita |
| `open_or_show` e `launch_installed` → `installed` | 2 | a segunda ocorre sob a posse, mantida |
| `session_choices` → `launcher_name` e `checked_directory` | 2 | handoff e mantida |
| `install_source`, `kept_window_size`, `launcher_name` do presenter | 3 | handoff, container.rs tem alterações locais |

Base e splits em container, `runtime` e volume são arquivos distintos. `ComponentUse::commit`, `Lease::binding.checked` e `verify_dispatch_target` revalidam após espera ou entrega e foram mantidos. A gravação de `session_choices` precisa de abertura própria do diretório: `Decisions::update` usa `flock`, e um descritor duplicado soltaria a posse da sessão.

**Alterações.**
- `resolve_visual`: app externo por nome autenticava e relia o APK. De 2 leituras para 1. Pasta `.aet` e app registrado continuam conferidos.
- `subject` (`--env`, `--ephemeral`): de 2 leituras para 1, copiando o mapeamento autenticado.
- `binding::prepare` sem inventário prévio: de 1 hash para 0. `Entry::resolve` já comparou esses bytes com `app.digest()`. O contrato está em `quickcore`.
- `launch_installed`: com a posse em mãos, `has_container` não é consultado de novo. De 1 consulta para 0.
- `open_or_show`: entrega a seleção autenticada à primeira tentativa por `launch_request`. A posse, o recibo (`checked_directory`), a instalação e o digest do APK de `runtime` continuam conferidos depois. Se o app for trocado entre a seleção e a posse, o recibo recusa a abertura com PermissionDenied, como já ocorria na janela interna de `launch_installed`. A alternativa de guardar a seleção em cache foi rejeitada, pois sobreviveria a uma troca de versão.
- `base_file` usa `located` e `apk_parent`. `has_external_by_name` delega a `has_app`, que era idêntico.

| Controle | Red | Green |
|---|---|---|
| R248-OPR1 test_resolve | 101448.4EVkdQEX | 101501.I6fo5isx, 101527.4kA6sNpJ |
| R248-OPR2 test_digest | 101441.hGs7tx3K | 101502.x5iMtT56, 101528.ZGQdnQcw |
| R248-OPR3 test_lease | 101441.Nub2MZmV | 101502.ZMhE3SPS, 101543.qWx6iDu3 |
| R247-OPR4 test_base_file | 101501.RiIXwTWC, estrutural após o comportamento passar | 101502.qN4v2kKR |
| R248-OPR5 test_subject | 101526.jSP7SsJS | 101527.81Fnenbf |
| R248-OPR6 test_show | 150650.YhFni1Pl, 2 autenticações | 150720.VleNE4BZ |

As montagens de `profile_veto`, `profile_gate`, `open_reservation` e `package_admission` receberam o parâmetro novo, sem mudança de expectativa, e seguem verdes (150720 a 150728).

`package_admission.test_visual` congelava 56 corpos da mudança de arquivos de d2642f2a. Doze deles foram revistos com casos próprios e dois são novos. O controle passa a nomear os revistos e a congelar os 43 restantes, com digest igual ao dos mesmos corpos em be2f97b1 (150720.vFGBWTmq). A mesma regra vale para `test_data`, `test_catalog`, `test_daemon` e `test_cache`. Os três primeiros já falhavam em be2f97b1 por revisões anteriores com caso próprio, sem que a mudança tivesse sido registrada (151104.seQYQNs9, aNPUNfGs, l2XgFZWo e tzkT5ZpI).

**Limites.** Contagens de chamadas, sem medição de tempo ou memória. **Reversão.** Cada item é independente.
