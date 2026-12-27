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
- `last_owner_releases_lock_across_exec` falhou uma vez em quatro suítes com `WouldBlock`. Causa não investigada.
