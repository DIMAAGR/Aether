# Espera ociosa do artd e a pausa na instalação (21/12/2026)

[AET-130](../../130-consolidacao-qgk.md) · Extensão do [ADR 051](../../../docs/decisions/decisoes.md#adr-051--entrada-da-janela-da-home-e-espera-binder) · Origem: `v6-temporary` no M06 da build 96

## Sintoma

No lote `m06/20261221-121026-7c524a3a82`, a instalação do Counter passou de 60 s e foi encerrada. O sistema não estava sobrecarregado: o processo gerenciado gastou cerca de 1,7 s de CPU nesses 60 s, e o `artd` gastou 0,57 s em toda a vida.

A pausa fica entre `Clear ephemeral installer activity` e a primeira linha do `ArtService` da thread PackageManager.

| Sessões arquivadas com instalação | Pausa |
|---|---|
| 22 sessões, de 18/12 a 21/12 | mínimo 0,78 s, mediana 4,4 s, máximo 32,4 s |
| Acima de 4 s | 12 de 22, no M06 e na AET-169, na bateria e na tomada |

Portanto não é um caso isolado, nem depende de repouso ou de fonte de energia.

## Causa

- **Fato, por log:** na sessão `activity-74f3c64d…` (18/12), que registra cada chamada Binder, a thread PackageManager espera por um único destino, o `artd`. Cada chamada leva de 0,9 s a 3,4 s.
- **Fato, por código:** `Domain::receive_or_wait` só pedia a espera por evento para `SystemServer`, `SystemUi`, `ActivityProbe`, `HomeProbe` e `VisualProbe`. O `artd` usava a consulta antiga. Nela, a thread ociosa mantém o mutex do canal do processo enquanto o broker espera até 5 ms, e volta a pedir logo em seguida.
- **Fato, por medida:** a thread que precisa responder disputa o mesmo mutex, que não garante ordem.
- **Fato, por contador:** no `artd` da sessão reprovada, as chamadas ao sistema cresceram cerca de 550 por segundo durante a pausa, compatível com esse laço.

O ADR 051 descreveu o mesmo defeito para o SystemServer e a HOME. A lista por processo deixou o `artd` de fora.

## Correção

`receive_or_wait` pede sempre a espera por evento. A lista saiu. Os serviços do host seguem por `receive_native` e `receive_parcel`, sem mudança. A autorização, a elegibilidade e a posse das mensagens não mudam.

Teste novo: `idle_linux_readers_of_every_process_wait_outside_the_channel`, com `artd`, `servicemanager`, `apexd`, shell e SystemServer. Antes da correção falha em `artd: idle reader kept the channel`.

Medida descartável, build de teste, três leitores ociosos e 400 chamadas independentes no mesmo canal:

| Processo | Antes, p50 / p95 / máximo | Depois, p50 / p95 / máximo |
|---|---|---|
| `artd` | 16,4 / 53,8 / 178 ms | 0,059 / 0,143 / 0,61 ms |
| SystemServer (controle) | 0,057 / 0,112 / 0,85 ms | 0,059 / 0,106 / 0,45 ms |

Biblioteca com as três mudanças abaixo e a linha `63bce49f`: 726 aprovados e nenhum ignorado no perfil padrão, 895 e 16 com keystore. Clippy e fmt limpos.

## Consequência: a corrida que a lentidão escondia

O `UserManagerService` grava o registro do usuário 0 dois segundos depois de o usuário iniciar. A sessão de instalação encerrava o servidor assim que o pacote era confirmado, sem esperar essa gravação.

- Nas 21 instalações arquivadas com registro, o encerramento veio depois dela: `0.xml` com 290 bytes.
- Com a correção do `artd`, a sessão `activity-06b9c7ab…` encerrou no meio dela: sobrou `0.xml.backup`, sem `0.xml`, e a verificação reprovou. A `activity-c463d23a…` encerrou antes dela, com o registro de 270 bytes.

A sessão agora lê `lastEnteredForeground` antes de iniciar o servidor e espera o registro selado com outro valor, com cópia de reserva igual e sem `.backup`. As sessões de abertura já esperavam pelo aviso de boot. Seis controles negativos no teste `test_installation_waits_for_the_foreground_write_of_the_user`.

## Achado separado: laço de futex em página privada de arquivo

Nas 15 sessões da AET-169 com rastreamento, o `artd` gasta de 25 s a 54 s de CPU. Nas três cujas chamadas contei, faz de 1,6 a 3,1 milhões de `futex`. Na sessão de 18,9 s, 2.103.996 delas voltam `EFAULT`.

- **Causa, por código:** o linker mapeia o `.data` de cada biblioteca como arquivo privado. O futex só aceitava memória anônima e páginas do executável. Um mutex disputado ali recebia `EFAULT`, e a Bionic tentava de novo em laço, em vez de dormir. No Linux essa espera é válida.
- **Correção:** o futex aceita página privada de arquivo que o convidado pode escrever. A vista só de leitura continua recusada. A palavra é lida pelo Mach, portanto um arquivo truncado dá `EFAULT`, e não `SIGBUS`.
- **Teste:** `a_contended_word_in_a_library_data_page_sleeps_until_its_wake` falha antes (`-14` no lugar de `-11`) e passa depois.
- **Confirmação em sessão rastreada (21/12/2026):** a etapa de provisionamento do `services_activity.py hosted`, sem janela, repetida na branch corrigida já com a build 97. O "antes" é o lote arquivado `aet-169/20261221-080034-1e6db2b5b3`, do mesmo caso. Evidence-run `run-20261221-110551.wXWZJrtu`, registros fixados em `suites/aet-130/20261221-140551-artd-futex`.

| `artd` no provisionamento | Antes | Depois |
|---|---|---|
| Chamadas `futex` | 1.775.372 | 48 |
| Retornos `EFAULT` | 1.775.327 | 0 |
| CPU | 35,06 s | 0,28 s |
| Vida do processo | 49,2 s | 14,8 s |

- O provisionamento terminou com 0 e sem falha fatal nos logs. É uma execução de cada lado, e a queda da vida do processo também inclui a correção da espera do `artd`.
- **Limite:** o rastreamento não identifica qual palavra girava. No M06, sem rastreamento, essa CPU não aparecia.

## Sessão real, antes e depois

Cinco pares alternados, antes e depois, em 21/12/2026. `aether run counter.apk -l --hold 1`, instalação temporária em janela, regime padrão, Mac na bateria e sem uso há pelo menos 90 s. Lote fixado `suites/aet-130/20261221-140000-artd-ab`, com os binários por SHA-256.

| Tempo (s) | Antes: mediana (mín–máx) | Depois: mediana (mín–máx) |
|---|---|---|
| Pausa antes do dexopt | 3,757 (1,019–7,462) | 0,073 (0,062–0,101) |
| Dexopt | 0,896 (0,321–2,500) | 0,029 (0,023–0,044) |
| Instalação completa (shell) | 7,75 (2,73–10,19) | 0,81 (0,78–0,95) |
| CPU do `artd` | 0,282 (0,254–0,305) | 0,209 (0,200–0,212) |

- As dez sessões saíram com 0, confirmaram a instalação e não têm falha fatal nos logs (ADR 084).
- Nos cinco pares a versão corrigida foi mais rápida. A pausa mais longa depois (0,101 s) é menor que a mais curta antes (1,019 s).
- "Antes" e "depois" usam o mesmo script da sessão, já com a espera pela gravação do usuário. A diferença vem das duas correções do runtime, e o ensaio não separa uma da outra.
- Um par anterior, só com a correção da espera do `artd`, deu 1,401 s antes e 0,065 s depois.
- Limites: cinco repetições de um app, com a ordem sempre antes e depois. A falha de 60 s não apareceu em nenhuma sessão deste ensaio, portanto a prova é da causa das pausas, não da frequência dessa falha. O `v6-temporary` ainda precisa passar no M06.

## Limites

- A sessão reprovada parou outras threads do SystemServer ao mesmo tempo (`BroadcastQueue`, `ActivityManager`, `AudioSystem`). O log não mostra qual trava as unia. A espera pelo `artd` com travas do PackageManager é hipótese.
- A worktree do ensaio usa clones APFS dos insumos do checkout principal.
