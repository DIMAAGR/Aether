# Ativação, trabalho assíncrono e alcance de serviços

[Quatro consumidores](ativacao_servicos.tsv) complementam [o produtor de inventário](consumidores.md) e [as tabelas da AET-125](historico.md). Leitura estática e recálculo independente de evidências já coletadas. Não se executaram ensaios. Um rótulo de destino é uma hipótese, inclusive para SystemServerInitThreadPool.

## De onde vêm as cinco colunas

1. Em tests/differential/service_inventory.py, inventory exige limpeza e um PID de aplicativo e de managed. Lifecycle separa linha, thread e duração. Binder recompõe a oferta por nome e instante do envio menos atraso, independentemente da busca do cliente. A fonte passa pelo hash de Android 15 r1. A lista de posições cobre submit, mas não start nem o shutdown invocado de outra classe.
2. Em service_edges.py linhas 29–60 e 68–101, a raiz compreende serviços vistos e 19 nomes explícitos. Os SHA dos JARs e a precedência de quatro módulos da sessão importam. O parser de dexdump colapsa classes internas em externas. Dependências contam invocações entre raízes, sites guardam pares selecionados de classe e método sem multiplicidade. As sobrecargas que têm o mesmo nome ficam juntas. A presença de uma classe interna já pode marcar uma definição. Um auxiliar fora das raízes não entra no fecho. Não inferir ausência de chamadas mediadas, dinâmicas, Binder ou JNI.
3. Service_closure.py linhas 8–53 aplica conjuntos nominais distintos de route. Resolve o nome simples de cada raiz, recusa ambiguidade e percorre as dependências por classe. O destino proposto não altera o percurso. Service_inventory_test.py cobre geração, interesse, callbacks, classe interna e classificação com ciclos, mas só confere algumas células além do tamanho do grafo.

Recalculei o alcance com a união transitiva das linhas de uma matriz booleana reflexiva, tomando apenas as raízes literais da ferramenta. O resultado coincide nas 730 células da tabela closure e nos 146 conjuntos de operações em activation. As 223 arestas entre 146 classes produzem três grupos não triviais de alcance mútuo.

- SystemService e SystemServiceManager.
- InitAppsHelper, PackageInstallerService, PackageManagerService e UserManagerService.
- ActivityManagerService, ActivityTaskManagerService, ActivityTaskSupervisor, DisplayContent, RootWindowContainer, UserController e WindowManagerService.

Isso impede interpretar a tabela como ordem de inicialização. O colapso por classe permite ligar dois métodos sem que o primeiro chame o segundo. Também oculta trabalho real feito por um auxiliar ausente do grafo.

| Operação | Classes alcançadas | Caminho mínimo até SystemServerInitThreadPool, omitido o destino |
|---|---:|---|
| install | 11 | PackageInstallerService → SystemServiceManager |
| resolve | 9 | PackageManagerService → PackageInstallerService → SystemServiceManager |
| execute | 18 | ActivityManagerService → SystemServiceManager |
| present | 21 | InputMethodManagerService |
| close | 17 | ActivityManagerService → SystemServiceManager |

Das 15 classes classificadas como elimináveis, só o pool aparece no fecho e está nas cinco colunas. Oito classes fazem referência a ele. O [instalador, linha 325](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/PackageInstallerService.java#L325) usa startService. Já o [gerente, linhas 332–341](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/SystemServiceManager.java#L332-L341) encerra o pool ao concluir o boot. Arestas compatíveis por tipo não provam uma submissão em cada instalação. No [IME, linhas 1522–1536 e 2699–2703](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/inputmethod/InputMethodManagerService.java#L1522-L1536), existe submissão direta. O trabalho verifica o usuário atual sob ImfLock e o consumidor pode aguardar o Future. Isso tampouco prova que o IME participou do desenho de um Counter.

## Trabalho efetivamente observado

Em tasks/evidencias/125/inventory-*.jsonl, agrupar timing_threads por geração, manter os rótulos InitThreadPoolExec e separar as threads. Cada uma das 13 sessões registra seis rótulos em quatro threads, inclusive a geração 2d86c3908b. A coluna managed.start vazia no TSV é coerente com a ausência de um início via SystemServiceManager. O pool é criado diretamente no [SystemServer, linha 895](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#L895). A revisão conferida tem SHA-256 9c25841942a67ba8eb23cb2f34ed8ff3751c39aa5e84b3e3bb1d0a0faeeb675d. As chamadas submit nas linhas 1085, 1490, 1645, 1652 e 3054 não enumeram todas as tarefas dos auxiliares.

| Rótulo | N | Mínimo, mediana e máximo em ms | Thread e duração em 2d86c3908b |
|---|---:|---|---|
| ReadingSystemConfig | 13 | 36 / 41 / 116 | 18 · 37 |
| FontManagerService_create | 13 | 275 / 462 / 1695 | 18 · 283 |
| prepareAppData | 13 | 171 / 207 / 340 | 46 · 171 |
| StartNativeSensorService | 13 | 2 / 3 / 13 | 49 · 3 |
| SecondaryZygotePreload | 13 | 0 / 0 / 1 | 57 · 0 |
| UiModeManager.onStart | 13 | 0 / 1 / 6 | 57 · 1 |

A soma de 495 ms em 2d86c3908b mistura threads. Não mede CPU nem fração serial. O valor zero tem resolução de milissegundos. Os 37 registros de dispatch coincidem com os eventos app de offers por serviço, código, instante e atraso. A correspondência não valida de novo os nomes dos métodos. Não há base para atribuir toda a espera de um cliente ao serviço que apareceu no mesmo intervalo.

## Barreiras que uma eventual migração deve explicar

- [FontManagerService, linhas 149–177 e 249–268](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/graphics/fonts/FontManagerService.java#L149-L177) pode construir o mapa em paralelo ou no chamador. A publicação e a disponibilidade do mapa são distintas. O consumidor preguiçoso aguarda o mapa. Uma flag determina se a barreira ocorre na fase de locks ou na de ActivityManager. Companions-order.py exige sempre a marca assíncrona antes da entrada na fase 500. Esse oráculo é específico do perfil. Pode recusar um perfil síncrono legítimo. Confere 17 eventos até a entrada, 18 com retorno, 19 na entrada de 550 ou 20 com retorno. Usa a primeira ocorrência textual da fase para comparar a fonte. O acompanhamento posterior de 550 e o controle netd são mais fortes no lado hospedado.
- [AppDataHelper, linhas 500–550](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/AppDataHelper.java#L500-L550) seleciona armazenamento conforme criptografia, reconcilia sob o lock de instalação e agenda correção de GIDs e lote diferido. O [PackageManagerService, linhas 2395 e 4149–4154](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/PackageManagerService.java#L4149-L4154) guarda e aguarda o Future. O [SystemServer, linha 3167](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#L3167) aciona a espera. AppDataHelper ausente das 146 raízes explica por que contar referências diretas de PMS ao pool não mede essa obrigação.
- [SystemServerInitThreadPool, linhas 52–114 e 145–185](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/SystemServerInitThreadPool.java#L145-L185) dimensiona o executor conforme CPUs disponíveis e rejeita submissões tardias. Um erro de execução também encerra o trecho temporizado. O desligamento aguarda até 20 s e diferencia interrupção e tarefas não terminadas. Preservar desfecho por tarefa, fila, início, fim, consumo do resultado, espera real e limpeza.

Hipótese para o plano do Core. Um mesmo contrato de diagnóstico pode correlacionar tarefa e espera por geração, sem transferir a regra de fontes, armazenamento ou IME ao executor. Para justificar adiamento, observar o primeiro consumidor, a duração bloqueada, o cancelamento e o efeito da falta de dado. Incluir mudança de usuário, encerramento durante a fila, falha antes da publicação e entrega tardia de geração anterior. Não decidir sobre um registro global de serviços por esta contagem.

Fontes remotas preservadas em 145049.jWO9ccXt e 145203.xCW4POwt. Recontagem 145143.Q3cViFDj, 28/12/2026. Código upstream e medições históricas correspondem a evidências distintas.
