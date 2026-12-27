# AET-200 — Evidências

## Tela de outro app (`0.23.44+202`, 27/12/2026)

Hipótese: um app abre a tela de outro e recebe o resultado como no Android 15, sem que os dois dividam processo ou janela.

A [screens-probe](../../../tests/fixtures/screens-probe/) rodou na referência (quatro rodadas iguais) e no Aether com o motor Zephyr, no HOME de laboratório.

| Prova | Resultado | Evidência |
| --- | --- | --- |
| Sonda de telas | [18 de 31 iguais](screens-aether-202-locked.txt) | tela do Mac bloqueada |
| Contas | 104 de 105, como antes | `-030102.3UGBisnH` |
| Rede | 116 de 117, como antes | `-030624.BW2sDNoI` |
| Testes unitários | 1.354 aprovados, 21 ignorados | `-025252.dI8J82rl` |
| Memória da sessão sem janela | mediana de 102,5 MB (95,9 a 110,3) antes e 96,5 MB (95,5 a 112,2) agora, N=5, alternado | `-031012.2JLZnepU` |

**As 13 que faltam.** A janela só fecha depois do primeiro quadro apresentado, e o macOS não apresenta nada com a tela bloqueada. A segunda tela em diante espera por isso. É a explicação lida no código e nos logs. Só a repetição com a tela desbloqueada confirma.

Uma rodada da rede deu 115: `online.https_wrong` esgotou o tempo no servidor externo. A repetição deu 116.

## Falhas achadas ao rodar

- A autoridade pedia à janela que fechasse antes de ela existir. Esperava 3 s e perdia o canal para sempre. Agora um pedido a uma janela que não abriu responde na hora que não há janela.
- A referência da tela de conta era recusada ao voltar, com `dead service binder`. Ela era solta na mesma chamada que a trazia de novo. Agora é solta entre as chamadas.

## Controles negativos

Quinze alterações propositais no código, uma por vez, foram todas pegas: exportação, permissão, UID de quem responde, limite de telas, referrer da primeira vez, resultado repetido, recusa ignorada, `NEW_TASK`, sessão perdida, pedido de conta que continua, nó de resposta na ida e na volta, volta da sessão sem janela, objetos estranhos e referência nunca solta. As de permissão e de nó de resposta passaram na primeira vez e ganharam teste.

## Não verificado

- Resultado, alias, tarefa nova, tela de conta e queda do dono, na sonda completa.
- Fechar a janela sem responder.
- Objetos dos extras em um app com janela.

## Falhas intermitentes da suíte · 27/12/2026 · `0.23.49+207`

Antes, 3 de 40 voltas da suíte inteira falhavam (`-062151.KuIuYAFl`). Depois, nenhuma em 60 (`-063259.mVuonH1z`).

- **Defeito do runtime: processo novo morto pelo macOS.** A libnotify prepara o estado dela no primeiro uso, em qualquer thread. Um `fork` nesse instante deixa o filho com a preparação pela metade, e o macOS o mata com SIGKILL antes do programa começar. O relatório de falha diz `os_once_t is corrupt`, em `_notify_fork_child`. Havia 14 relatórios iguais desde 25/12. Abrir um app podia falhar por isso, embora nunca tenha sido visto fora dos testes. `process::sealed` agora faz o primeiro uso antes do `fork`. [Programa em C](fork_notify.c): 4 mortes em 3.000 sem a correção, nenhuma em 15.000 com ela.
- **Defeito do runtime: arquivo ocupado sem dono.** Cada truncagem segura uma trava, que só era solta ao fechar o arquivo. A cópia de um filho entre o `fork` e o `exec` a mantinha, e a truncagem seguinte recebia `EBUSY`. A trava agora é solta explicitamente. Teste: `a_dropped_inode_lease_is_free_while_a_copy_of_its_file_lives`, que falha sem a correção.
- **Só do teste.** `last_owner_releases_lock_across_exec` não esperava essa mesma janela. `compat_4k_relro_fixture…` conferia memória liberada em um processo onde outros testes mapeiam memória, e agora roda em processo próprio.
- **Sem explicação.** `truncated_pid_retires_the_activation_channel` passou de 2 s uma vez em 26/12. Não voltou nas 100 voltas.
