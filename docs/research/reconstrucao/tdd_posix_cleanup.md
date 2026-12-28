# AET-248 · R248-VIEW2 · posse do filho no descarte Posix

[Revisão da supervisão](revisao_presenter.md). Em `d8e5d2d2`, `src/platforms/macos/iosurface_hub.rs` tinha SHA-256 `b7c61896ae7f92e03b80d0723020e7d8c606b07d802504f32dec891ffaf5ffa4`. O mesmo SpawnedProc serve à janela e ao provedor ANGLE. Antes de enviar SIGKILL no descarte, o supervisor precisa de uma consulta sem bloqueio que confirme o filho vivo. EINTR exige nova consulta. ECHILD não autoriza sinalizar um PID possivelmente reutilizado.

## Prova focal

macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 (20ddd0171 2026-11-25). Um unittest e um caso libtest exatos por execução, em série. Saídas integrais sob `~/.local/share/aether-context-tools/logs/` nos IDs abaixo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.posix_cleanup.PosixCleanup.test_drop_requires_live_child'
```

`tests/reconstrucao/posix_cleanup.py` extrai a estrutura SpawnedProc, os métodos de coleta anteriores a wait_success e o bloco Drop. O piloto compila em temporário com rustc e usa waitpid e kill simulados, com errno local da thread no Darwin. A lista de chamadas verifica a ordem completa, incluindo a ausência de chamadas nos estados terminais. Probe é waitpid com WNOHANG, Kill é SIGKILL e Wait é waitpid sem WNOHANG. Nenhum sinal chega a um processo real.

| Entrada de try_wait e sinal | Esperado | Red observado |
|---|---|---|
| ECHILD | Probe | Probe, Kill, Wait |
| EINTR, ECHILD | Probe, Probe | Probe, Kill, Wait |
| EINTR, vivo | Probe, Probe, Kill, Wait | Probe, Kill, Wait |
| status disponível | Probe | Probe |
| status em cache | nenhuma chamada | nenhuma chamada |
| vivo, sinal aceito | Probe, Kill, Wait | Probe, Kill, Wait |
| vivo, sinal recusado com EPERM | Probe, Kill, Wait | Probe, Kill, Wait |

* **Preparação.** `run-20261228-193410.UaXEC9fU`, saída 1. A conversão de fatia para VecDeque não compilou. O piloto passou a coletar o iterador copiado, mantendo todas as expectativas. Essa execução não conta como Red.
* **Red.** `run-20261228-193419.x8T4gxrz`, saída 1. O teste executou os sete roteiros e falhou nas três primeiras sequências. SHA-256 do piloto `878ee3dcd12f95f5d3d742325d52b65c5d749f9ca6eb13d1b268a254925295db`.
* **Green.** `run-20261228-193533.HOXP66EW`, saída 0. Os sete roteiros produziram exatamente a coluna esperada, com o mesmo piloto. SHA-256 do hub `8605e1be1d6a94206b638a642fdbe8cfc92fb0f244857b91943f1324e6513b72`.
* **Refactor.** `run-20261228-193629.bJkjtSGc`, saída 0. Os sete roteiros mantiveram a ordem esperada após centralizar waitpid em collect e mover o sinal para Drop. SHA-256 do hub `879edabe355593ba86e05c59ffd406c105ddc6f0f0afe58edd45081be61cae19`. O piloto permaneceu idêntico. O compilador indicou apenas a constante ESRCH sem uso no simulador, necessária para compilar a versão inicial do método kill.

O caso de recusa exige uma tentativa de coleta pelo último dono. O retorno simulado de Wait é imediato. A prova não garante um prazo máximo para saída natural de um filho real, nem avalia registro NOTE_EXIT, wait_success, sandbox ou integração do presenter.
