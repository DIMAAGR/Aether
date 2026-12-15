# AET-130 · Segundo ciclo de consolidação

15 de dezembro de 2026 · macOS Apple Silicon, Darwin 27 · Android 15 ARM64, 16 KiB. Mesmo Mac e Activity Probe assinado, SHA-256 `6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826`. [Reprodução](../../../tests/differential/README.md) · [apksim](../../../docs/research/apksim.md) · [controle anterior](../119-ab.md).

## Volume provisionado do Aether

[Primeira série](aether.jsonl) 173216.YWa2Cydi com saída 1, seguida de [outro par](repeat.jsonl) 173430.C7dV22dl com saída 0. Ordem janela, original, original, janela, janela, original. Mesmo volume persistente em série, sem restauração integral entre execuções. Hash de configurações protegido pelo ensaio. Cada comando recria workers, inclusive o ART. Sem papel de parede, com preparação de áudio, métricas de mídia sem destino desativadas e contadores ligados. O comando inclui o driver diferencial. O ponto spawn é o marcador do supervisor e os callbacks são observações do coletor. A janela do teste é da HOME. Não há primeiro frame do APK headless.

[Estatística](host.tsv) com mediana, desvio absoluto mediano e percentis por posto superior. Para n menor que dez, p90 e p95 são o máximo. São amostras exploratórias, sem estimativa confiável da cauda. O denominador de falhas inclui a execução com recompilação. As latências excluem recompilação, divergência de relógio e reprovação.

| Mediana | HOME original, 3/3 | Janela mínima, 2/3 |
|---|---:|---:|
| Comando até spawn do APK, ms | 27621 | 18838 |
| Spawn até Application, ms | 2088 | 2087 |
| Comando até Application, ms | 29709 | 20924 |
| Desvio absoluto mediano, ms | 159 | 190 |
| Retirada de prontidão após pedido de parada, ms | 562 | 558 |
| CPU parcial, ms | 17622 | 16555 |
| Footprint parcial, bytes | 416689384 | 431123712 |
| Threads parciais | 198 | 199 |
| Wakeups idle / interrupção | 267 / 16220 | 114 / 9414 |
| Workers iniciados | 44 | 45 |

Os contadores de [home_results](../../../tests/differential/home_results.py) cobrem servidor, autoridade, HOME, alocador, APK, manager, health, lmkd e netd quando ambos os marcadores existem. CPU e wakeups são diferenças. Threads e footprint são somas de observações finais em instantes distintos. Faltam pico simultâneo, memória residual e consumo ocioso após retirada. A janela dispensa android:ui, conserva um processo HOME próprio e o alocador. Nenhum timeout de 30 s. A diferença de 8,785 s entre medianas mede as variantes neste perfil. Não isola o ganho da mudança de classpath ou do reaproveitamento de canais.

## Ordem de investigação

[Intervalos consecutivos](detail-timeline.tsv) reconstituem a origem com precisão de microssegundos a partir do tempo até spawn. [Árvore interna](detail-spans.tsv) por PID e TID mostra spans a partir de 100 ms, com duração e saldo exclusivo de filhos rastreados. Tempo exclusivo inclui bloqueios. O trabalho paralelo não se soma à parede. Medianas independentes não precisam fechar o total.

1. **HOME original até boot_completed** ocupa 12,050 s contra 2,688 s. A janela mínima reduz a espera por idle, mantendo desenho e autorização. ATMS e WMS ainda conduzem a primeira Activity até o idle. AMS termina o boot, a fase 1000 permite o avanço do UserController e o PM só então expõe o componente dependente de CE. Sem HOME, o controle anterior a9176a64 permaneceu bloqueado. Para retirar as duas HOMEs, separar essa notificação da disponibilidade real de identidade, chaves e volume. Não declarar boot ou unlock antecipado.
2. **Servidor até preparação do cliente** ocupa 8,422 s na janela. Em 60f04c0b o TID principal 88694 gasta 951 ms antes dos serviços e 5815 ms em StartServices. Dentro deles, 2183 ms no PM, incluindo 1885 ms de criação, com 1456 ms exclusivos. Preservar resolução, dados por usuário e grants. Medir leituras e escritas antes de reutilizar índices por versão. Fontes e prepareAppData já rodam em paralelo. Separar provedores, conectividade e notificações somente após verificar acessos por outros serviços e callbacks de fase.
3. **Shell até autorização da HOME** ocupa 3,050 s. O cliente de reabertura dispensa a publicação do DEX de diagnóstico e de services.jar. O instalador conserva o receptor do PM e o servidor mantém seu classpath. Repetir instalação hospedada e isolar o efeito em pares com o cliente anterior. Não atribuir o intervalo inteiro à resolução de classes.
4. **Preparação da sessão até servidor** ocupa 2,852 s. A requisição incompleta de propriedades é um controle diferencial concorrente. Preservar erro e EOF no teste. Não transportar a injeção de falha para o caminho de produto. O custo anterior à preparação é 1,261 s e inclui o harness.
5. **Processo do APK até Application** ocupa 2,087 s. Em 60f04c0b foram 1831 ms de CPU em 2003 ms de parede, 63 pageins, 20 transações Java observadas e 26438 chamadas Unix. [Detalhes](detail.tsv) distinguem preload, ponte e primeira chamada. A diferença de CPU agregada e parede não identifica o tempo bloqueado de cada thread. Medir stacks e escalonamento antes de reter ART ou compartilhar dados entre identidades.

## Falha que impede a promoção

Em 232bd020 os sete eventos ocorreram. A recompilação impediu a comparação de latência. A reprovação funcional independente foi a chamada 8 de IVold com erro -7. O reset chegou 283 ms depois de unlocking. Nos cinco outros casos chegou 124 a 178 ms antes. A descoberta de codecs esperou de 5006 a 5044 ms em paralelo. StorageManagerService consulta HEVC em configureTranscoding, passa por MediaCodecList e pela espera de media.player e chega à reposição de usuários desbloqueados. O perfil de diretório ainda não implementa o volume emulado, listener e contabilização de storaged para essa restauração. Eliminar a consulta exige provar que nenhum consumidor depende da decisão de transcodificação. Mesmo sem ela, a ordem inversa precisa funcionar. [Análise de armazenamento](../../130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento).

Persistem por rodada dez recusas gráficas, oito por chamador, uma por proprietário e uma operação sem suporte. Preservar as negativas de autorização. Separar o sink ainda sem suporte das negativas esperadas. Os dois avisos de KeyStoreAuthorization por sessão não comprovam autorização. Verificar entrega e revogação efetivas. Conservar as 47 recusas de áudio e 56 erros JNI por execução nos JSONL. Exigir o diferencial do ciclo, prontidão legítima, integridade de armazenamento, autorização e saída supervisionada separadamente.

## Validação local

Em 15/12, evidence-run 173525.TfRNNFVQ passou 305 testes da biblioteca com keystore, 173534.J7XNQ72n passou Clippy de todos os alvos com avisos como erros, 173536.1Rqp2qEV compilou o diferencial release e 173536.x3S14wcF passou tests/verify.sh (M00). Os três testes offline do laboratório passaram em 173808.6gOgW9jJ. Extração dos seis perfis em 173814.LQFcekor. O extrator requer os logs locais. Os relatórios de mediana podem ser regenerados diretamente dos JSONL.

## Android de referência

AVD dedicado Aether_API35_16K, sem snapshot. macOS 27.0 26A428, Python 3.11.6 e Rust 1.100.1. O tempo de boot observado inclui descoberta e a sondagem de reference.sh. A instalação vem em seguida. Depois, cada par começa por force-stop e lançamento explícito, com sete eventos, seguido da recriação da Activity no mesmo PID com seis eventos e sem segundo Application. Os intervalos de logcat usam o relógio do convidado. Os comandos usam o relógio monotônico do Mac. am start -W inclui ADB e o retorno do sistema. Não subtrair esses relógios nem comparar esse retorno com o marcador Application do Aether.

| Série | Boot observado | Instalação | Resultado |
|---|---:|---:|---|
| [avd1](avd1.jsonl) 172645.Wcxxs5Nk | 37,02 s | 5,09 s | A coleta por sondagem capturou cinco eventos no terceiro processo novo. Falhou após dois pares. |
| [avd2](avd2.jsonl) 172915.NV4ZVj2r | 33,20 s | 3,92 s | Cinco pares completos com leitura contínua do logcat. [Distribuição](avd.tsv) |
| [avd3](avd3.jsonl) 173824.SNRhieJ5 | 30,35 s | 18,97 s | Um par completo. No segundo processo novo, am retornou timeout com WaitTime de 14304 ms. [Distribuição](avd3.tsv) |

Na série completa, a mediana de am_proc_start até Application foi 385,282 ms e o desvio absoluto mediano foi 182,430 ms. De Activity.onCreate a onResume foram 72,377 ms em processo novo e 7,295 ms em PID preservado. O tempo de instalação e a latência variaram fortemente na repetição. Não atribuir a falha a um serviço ou ao coletor sem trace. Não agregar os três protocolos. O retorno de stop mede o comando e não a liberação física da VM. O serial dedicado estava ausente após avd3. A versão seguinte do coletor exige confirmação explícita de stop, verificada offline nos quatro testes de 174104.Gt09AsfF. Ainda não foi repetida no AVD.

Faltam Quick Boot em AVD separado, custos de CPU, memória e wakeups do emulador, tempos externos de criação do processo Android e Aether com capacidades compartilhadas vivas. A série hospedada não substitui uma campanha de dez pares por configuração nem o perfil hierárquico de CPU e esperas com e sem instrumentação.

## Perfil direto

AET-030, 031, 043, 119, 125, 126 e 130 · 15 dez. · Mesmo Mac, APK e volume privado já provisionado, sem HOME instalada. Processos novos a cada comando, estado persistente em série. O perfil executado pelo diferencial inclui o supervisor e os controles negativos. Comparar com o histórico das HOME apenas como contexto. Os volumes diferem e os números não isolam o efeito da HOME.

**Abertura e retirada.** Em d48304c a shell 2000 consulta a assinatura, confirma que o componente está indisponível antes de CE e solicita uma avaliação de ociosidade. A fila de StorageManagerService já processou H_SYSTEM_READY. Na fase 600, sob a trava de ATMS, o adaptador exige boot em curso, nenhuma Activity retomada e tarefas ociosas. Invoca checkFinishBootingLocked do supervisor upstream. WMS e AMS mantêm o restante da sequência, inclusive a fase 1000. A shell confirma o desbloqueio em AMS, reconsulta a Activity exportada no PMS e envia o Intent explícito. O UID 10009 executa os sete eventos. O supervisor valida o estado dos arquivos e a retirada dos processos. [Sequência](direct-activation.jsonl) · [intervalos](direct-stages-timeline.tsv) · [tempos inclusivos e exclusivos por thread](direct-stages-spans.tsv) · [armazenamento e recursos](direct-stages.tsv).

[Com observador](direct.jsonl) até Application em 20,61 e 20,54 s. [Sem observador Binder](direct-plain.jsonl) em 20,17 s. Três sessões válidas sem android:ui ou worker de alocação gráfica. O reset antecedeu o início do desbloqueio em 157 a 166 ms. A primeira tentativa 6542c725, anterior à barreira de armazenamento, reproduziu os sete eventos e falhou com IVold 8, exceção -7. O controle com janela 48d7d013 também falhou. Não aceitamos onUserStarted sem restaurar o volume e notificar os ouvintes. A ordem direta evita essa recuperação no caso medido. Não garante a ordem de qualquer execução futura. A validação falha se observar repetição, inversão ou rejeição.

**Uso de serviços.** Em cada uma das duas [amostras Binder](direct-first-use.tsv), 183 nomes oferecidos, 23 com despacho observado e 13 pelo Probe. As colunas de primeiro uso são microssegundos desde a oferta, cuja coluna usa a origem da autoridade. O traço indica ausência de observação. Os nomes acessados pelo Probe foram activity, activity_task, window, package, display, input_method, SurfaceFlinger, SurfaceFlingerAIDL, graphicsstats, accessibility, connectivity, network_management e voiceinteraction. A medição não enxerga LocalServices, chamadas no mesmo processo nem todas as referências em cache. Remover os outros 160 nomes só com esse dado seria incorreto.

**Descoberta de codecs.** StorageManagerService.configureTranscoding consulta MediaCodecList no handler que também processa o reset. A fábrica original espera por media.player ausente por cerca de 5,1 s antes de usar a fábrica local. A variante de 68cd6bd resolve somente essa importação da JNI do servidor. Em ambas as variantes as listas regular e completa tinham zero entradas. A variante continua executando a descoberta OMX local. O produto não declara suporte a codecs ou reprodução. Uma mudança do inventário reprova o ensaio.

| Ordem dos arquivos JSONL | Referência, válidas e mediana | Local, válidas e mediana |
|---|---:|---:|
| [local1](local1.jsonl), [remote1](remote1.jsonl), [local2](local2.jsonl), [remote2](remote2.jsonl) | 3/3 · 19,43 s | 2/3 · 17,40 s |
| [local3](local3.jsonl), [remote3](remote3.jsonl), [local4](local4.jsonl) após guarda de persistência | 2/2 · 19,47 s | 3/3 · 17,02 s |

Só o rótulo de modo de local1 e local2 foi corrigido depois da coleta conforme a opção da execução. Em 8080c8cc, 15,92 s e sete callbacks, o encerramento interrompeu uma gravação. packages-backup.xml tinha 90745 bytes, principal e reserva estavam vazios. fe5fbc64 leu o backup. A guarda 8bd0dac espera por principal e reserva selados com objeto e modo idênticos e ausência de backups para pacotes e restrições. A verificação final continua obrigatória. O instantâneo não impede o início de outra gravação concorrente.

Na segunda série a diferença até Application foi 2,45 s. Parte da espera anterior coincidia com outros serviços. A mediana de CPU observada passou de 21,71 a 22,14 s. A redução de latência não demonstrou redução de CPU. Em [uma](coupled.jsonl) e [duas](coupled2.jsonl) execuções adicionais, iniciar o ART da shell durante a preparação do servidor deu 17,73, 17,49 e 15,05 s. Retiramos o experimento por falta de melhora da mediana. O classpath direto voltou aos hashes de 68cd6bd.

**Produto do host em 79213a4.** A configuração do produto dispensa a migração OTA e a atualização de hora de rede. As duas etapas desaparecem do SystemServer e StartTimeDetectorService continua. [Local](hosted.jsonl), [duas referências](host-control.jsonl), [duas locais](host-local.jsonl) e [uma local sem observador](host-plain.jsonl). [Distribuições instrumentadas](host-direct-stats.tsv) · [intervalos](host-direct-timeline.tsv) · [pilhas por thread](host-direct-spans.tsv) · [contratos e contadores](host-direct.tsv).

| Mediana com observador | Fábrica original, 2/2 | Fábrica local, 3/3 |
|---|---:|---:|
| Comando até Application, ms | 22607 | 17347 |
| Desvio absoluto mediano, ms | 1774 | 113 |
| Comando até destroy, ms | 28197 | 22506 |
| CPU, ms | 22242 | 21689 |
| Footprint, bytes | 255976064 | 249635648 |
| Threads | 182 | 184 |
| Wakeups de repouso / interrupções | 119,5 / 10977,5 | 72 / 8809 |

O reset precedeu unlocking em 162 a 350 ms nas seis sessões. Em 497644c0, 4,02 s até criar o servidor, mais 9,21 s até preparar a shell, mais 1,88 s até criar o processo do APK e mais 2,23 s até Application. Em 1862a88f, sem observador Binder, a abertura levou 26,09 s, dos quais 14,83 s entre servidor e preparação da shell. Não é possível estimar o custo do observador ou atribuir toda a diferença à fábrica. Os seis resultados passaram nos critérios de sessão da suíte, com 42 workers, sem retry do IVold, android:ui ou alocador separado. Restam recusas gráficas, falhas JNI de áudio e avisos de KeyStoreAuthorization.

A falha de transição em 54550a1e inclui uma rejeição de 0x8, morte de android.anim em SurfaceControl.nativeApplyTransaction, timeout de AppTransition e tentativa posterior de alterar a prioridade da thread já morta. A espera afeta destroy. Não descontar esse tempo da abertura.

### Reavaliação de janelas

**Resultado corrigido para integração.** Os campos ok acima são os veredictos originais do laboratório. O [replay](window-replay.txt) 185714.rfQ0hrG2 da verificação adicional sobre managed.stderr reprova todas as seis amostras de 79213a4 e 46fd7019 por morte do WindowAnimator. Conservar as medições até Application apenas como diagnóstico. Nenhuma dessas sete sessões comprova o fechamento do M05. O novo veredicto acumula a falha e continua a limpeza do domínio.

[Cadência fixa](cadence.jsonl) e [forma da janela](window-probe.jsonl) isolaram duas operações distintas. A [tentativa 928e07d1](passive.jsonl) recompilou, encontrou política de oclusão USE_OPACITY durante a transição e excedeu o prazo de callbacks. [46fd7019](passive2.jsonl) preservou a política e recebeu confirmação de update 4 para a camada 50, PID 9339, configuração 29, oculta e com região de toque vazia. Sete eventos, retirada de prontidão, 56,21 s até Application sob forte pressão de memória. O avanço da transação expôs outra recusa, máscara 0x1000020000008, envolvendo alpha, callbacks e brilho de faixa estendida conforme LayerState.h. Não reconhecer apresentação ou conclusão sem a semântica do compositor. Ver [AET-119](../../119-substituicao-seletiva-componentes.md#janela-sem-canal-de-entrada-no-recorte-direto).

### Correção do callback e SyncFence

O perfil 24ba060 passou três vezes depois de 38821d5 e 8c593a2. A [sequência de falhas](../../119-substituicao-seletiva-componentes.md#conclusão-sem-buffer) distingue a morte do animador de uma queda subsequente no receptor Java. Cada execução abaixo abriu o Activity Probe já instalado, verificou a indisponibilidade antes de CE e a autorização depois, apresentou os sete callbacks no processo do aplicativo, recebeu ACK de janela passiva e enviou ON_COMPLETE sem latch ou apresentação. Sem morte observada de android.anim, falha de layout ou perda do receptor. O supervisor retirou a prontidão. Sem HOME, android:ui, worker de alocação gráfica ou espera por media.player. O WMS ainda tentou resolver uma HOME ausente. A ausência da Activity HOME não implica independência de ATMS ou do boot global.

| Execução | Observador Binder | Até Application | Até destroy | CPU | Threads | Footprint em MB | Wakeups de repouso / interrupção |
|---|---|---:|---:|---:|---:|---:|---:|
| [d4bd3fd8](sync.jsonl) | sim | 59,27 s | 60,36 s | 40,68 s | 184 | 244,31 | 45 / 4850 |
| [32a1af7e](sync-plain.jsonl) | não | 47,35 s | 48,56 s | 38,64 s | 183 | 240,18 | 34 / 4548 |
| [f330c010](sync-repeat.jsonl) | sim | 49,67 s | 50,93 s | 39,56 s | 183 | 248,80 | 28 / 4501 |

[Intervalos consecutivos](sync-stages-timeline.tsv) · [tempos aninhados](sync-stages-spans.tsv) · [contadores e reset](sync-stages.tsv). O servidor levou de 25,67 a 34,57 s entre criação e preparação da shell. Em f330c010, 28,16 s nesse trecho incluem 21,75 s de StartServices, com 6,45 s de StartPackageManagerService. Os 177 ms exclusivos dessa última medida excluem apenas filhos instrumentados na mesma thread. A abertura do processo do APK até Application levou mais 6,51 s. Estes são tempos de parede. A amostra é pequena e houve forte variação de carga no Mac. Não atribuir a diferença em relação às séries anteriores a uma mudança isolada nem extrapolar overhead do observador.

Nos três casos o reset precedeu unlocking por 457 a 533 ms, sem repetição ou solicitação de onUserStarted. Permanecem 47 recusas de áudio, 56 erros JNI de áudio, dois avisos de KeyStoreAuthorization e cinco a seis recusas de transação de camada por chamador ou posse por sessão. Preservar os controles até classificar cada operação. A prova ainda usa o harness, SystemServer global e WMS Java. Faltam CLI pública, instalação seguida da abertura no novo perfil, ordem inversa de IVold, controle com HOME atualizado, dois aplicativos independentes, subgates internos e eliminação dos demais custos. M05 e AET-130 continuam abertos.

### Condições do host

O shell do agente apareceu com PRI 4 após a série lenta. Uma tentativa de setar a precedência de outra thread mediu 4 → 4 e o teste de trabalho curto do watchdog também falhou. Não há amostra de prioridade de cada worker durante essas sessões. Não atribuir todo o custo à prioridade. A execução repetida em série corrigiu apenas parte das falhas. Em 192020.M42mklYW, 312 testes Rust com Keystore passaram. Clippy com todos os alvos 192021.k6ca7xKs, compilação diferencial release 192022.KarHRSJ4 e M00 192053.uw7CqfdY passaram. A baseline inclui 310 testes de biblioteca sem a feature e 30 verificações Python da receita. Nenhum limite de teste alterado.

Para separar o contexto do host, um processo temporário local iniciado com LaunchServices executou os comandos do laboratório, com NSProcessInfo.beginActivity e NSActivityUserInitiatedAllowingIdleSystemSleep durante a vida do filho. A prioridade observada pelo ps no shell lançador foi 31. Não houve mudança na política global do host. A primeira tentativa herdou RLIMIT_NOFILE soft 256 e hard ilimitado. As [seis chamadas iniciais](limits.jsonl) falharam no Service Manager com EMFILE antes do APK. A série final usa o limite soft original do shell de desenvolvimento, 1048575, somente na árvore de testes. Não instalar esse valor como política do Aether.

Em b3cbdc2d o manifesto tinha 83 diretórios, 152 arquivos, seis aliases e 157 registros de sistema de arquivos. publish_binder_session_snapshot e publish_snapshot_except abrem arquivos e diretórios antecipadamente. Isolar o conjunto mínimo por consumidor, preservar digest, propriedade, proteção contra troca de caminho e revogação. Medir o pico real antes de fixar limites. O perfil não está pronto para o ambiente padrão de um aplicativo macOS.

### Comparação final sem HOME

Em 2c92b97, o mesmo Mac executou o mesmo Activity Probe assinado, no mesmo volume provisionado sem nenhuma HOME instalada, com processos novos e sem restaurar a imagem entre comandos. Fábrica original e local intercaladas no mesmo produto, controle de hora pelo host, sem OTA, sem observador de primeiro uso. A referência espera pela ausência de media.player e cai na descoberta local. A candidata chama a fábrica local diretamente. A [amostra extra com observador](std-trace1.jsonl) chegou a Application em 10,10 s, fora das duas distribuições. Não misturar com as séries anteriores ou atribuir o ganho à retirada da HOME.

[Amostras em ordem](direct-ab.jsonl) · [medianas, MAD e percentis](direct-ab.tsv) · [linha do tempo](direct-final-timeline.tsv) · [tempos por thread](direct-final-spans.tsv) · [reset, processo e janelas](direct-final.tsv). A coleta mantém os marcadores do laboratório e os contadores dos processos observados. CPU, footprint, threads e wakeups são somas das amostras disponíveis por papel, sem garantia de pico simultâneo ou cobertura de todos os workers.

| Indicador | JNI original | Descoberta local |
|---|---:|---:|
| Sessões aprovadas | 10/10 | 10/10 |
| Comando até Application, mediana | 16,882 s | 14,233 s |
| Desvio absoluto mediano | 0,886 s | 2,321 s |
| Mínimo | 13,888 s | 10,325 s |
| p95 por posto superior | 19,185 s | 19,143 s |
| Até destroy, mediana | 17,075 s | 14,553 s |
| CPU, mediana | 12,243 s | 12,211 s |
| Footprint, mediana | 372,38 MB | 356,67 MB |
| Threads, mediana | 184 | 184 |
| Wakeups de repouso / interrupção, medianas | 70,5 / 8109,5 | 24,5 / 6396,5 |

A mediana caiu 2,649 s (15,7%). A espera de 5,059 s por media.player desapareceu. Entre direct.request e a notificação do Zygote passaram 3,246 s e 0,015 s respectivamente. A maior etapa restante é a criação do servidor até a preparação do cliente, 7,119 s na variante local. Em 64ef6e21 esse trecho levou 9,932 s, contra 5,393 s em b3cbdc2d. As medianas de intervalos diferentes não são aditivas. A cauda não melhorou de forma demonstrável. As metas de 5 s e 500 ms continuam abertas.

Cada uma das 20 sessões teve sete eventos, janela passiva confirmada, envio de conclusão sem buffer, reset de IVold antes de unlocking por 96 a 283 ms, zero repetições e retirada de prontidão. Nenhum worker de HOME, android:ui ou alocador gráfico. Mantemos as recusas de autorização e as lacunas de áudio e Keystore. Preferir a variante local apenas no recorte direto verificado sem player. A variável AETHER_TEST_LOCAL_CODECS=1 seleciona essa variante explicitamente. Sem a opção, o laboratório usa o JNI original.
