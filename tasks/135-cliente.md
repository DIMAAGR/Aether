# AET-135 — Retirar o ART auxiliar do lançamento

**Marco de aceite** · [M07](../docs/roadmap/roadmap.md#provas-incrementais)

**Concluída** em 23/12/2026 · M07 · QuickCore e Binder · depende de AET-133.

## Implementação

Inventariar as seis primeiras transações do shell. Confrontar catálogo assinado, versão instalada, usuário, componente e UID com PM. Portar o cliente usando contratos AIDL e identidade shell isolada. Medir primeiro sem VM, depois avaliar eliminação do processo sem transferir UID 2000 ao servidor.

## Matriz e aceite

Comparar chamadas e recusas em instalação, troca de certificado, remoção durante resolução, UID incorreto, usuário bloqueado e recusa de AMS. Exigir zero ART de lançamento adicional, nenhum start indevido e menos CPU por abertura. Reter isolamento se fusão exigir privilégio extra.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 8/9 concluídas.

- [x] S1. Inventariar as seis primeiras transações do shell (fronteira Binder e proxies).
- [x] S2. Medir o custo da espera da VM auxiliar.
- [x] S3. Resolução por operação no catálogo e cliente visual síncrono.
- [x] S4. Separar esperas de áudio e armazenamento, consulta imediata e vínculo direto do despacho (builds 15, 21 e 22).
- [x] S5. Confrontar catálogo assinado, versão, usuário, componente e UID com o PackageManager.
- [x] S6. Portar o cliente com contratos AIDL e identidade shell isolada.
- [x] S7. Avaliar a eliminação do processo sem transferir o UID 2000 ao servidor.
- [x] S8. Matriz de recusas: troca de certificado, remoção durante resolução, UID incorreto, usuário bloqueado, recusa de AMS.
- [x] S9. Aceite: zero ART de lançamento adicional, nenhum start indevido, menos CPU por abertura.

## Fronteira Binder em 16/12/2026

[Sete sessões](evidencias/140/pre-spawn.jsonl) e [cliente atual](../tests/fixtures/framework-probe/InstallActivityProbe.java). As seis chaves de primeiro despacho são as duas consultas de descritor 1598968902, package 169 e 11, activity 114 e 140. A leitura do cliente associa essas operações a hasSigningCertificate, getActivityInfo, isUserRunning e startActivityAsUserWithFeature. Não usar os números como ABI universal. A coleta de primeiro uso não contabiliza repetições. Conferir argumentos, respostas Parcelable, códigos gerados pelo AIDL da referência e repetição de identidade após desbloqueio.

Em da68e588 o shell nasceu em 3894,981 ms e possuía ambos os proxies em 4759,828 ms. A fila de armazenamento ficou disponível em 5527,225 ms. A solicitação veio só 0,350 ms depois. Em 8b8cb3f8 essa distância foi de aproximadamente 690 ms. Eliminar a VM economizaria trabalho concorrente. Atribuir toda sua vida ao caminho crítico superestimaria o ganho. A sessão nova deve continuar validando o usuário pelo AMS e o componente pelo PM, com admissão final por QuickCore. Proibido executar em nome do UID 1000.

## Cliente visual síncrono

Em 16/12, o caminho de lançamento das quatro fixtures assinadas passou a omitir publicação e carga de libaether_framework_queue.so e a construir apenas o Intent MAIN necessário. A instalação, o Activity Probe e o serviço conservam suas dependências próprias. O DEX foi recompilado com a toolchain fixada e o digest foi atualizado no build e no carregador. [Teste seletivo](evidencias/135/slice-2d86c3908b.jsonl) do Counter confirmou a carga Binder, ausência do adaptador da fila, apresentação e revogação. [Consultas](evidencias/135/interest-2d86c3908b.log) confirmam procura de package e activity pelo shell. Não foi eliminada a segunda VM. Validar os outros consumidores na próxima consolidação.

## O que o cliente realmente espera

[Quatro aberturas públicas](evidencias/135/overlap.jsonl) do Counter instalado, revisões distintas. Para reproduzir, nos quatro diretórios v6-public usar activation.jsonl, installer.stdout e managed.stdout da mesma geração. Cada interval_ms mede desde a chave anterior, começando em managed.spawn. O campo first só aparece preenchido se o inventário da revisão foi arquivado. Os valores null não indicam ausência de transação.

| Lote | Shell até wait.end | Proxies até observar armazenamento | Armazenamento até pedido | Sinal e consulta AMS | Unlock observado até despacho Core |
|---|---:|---:|---:|---:|---:|
| de553a3d8e | 2802,078 | 1091,566 | 0,624 | 1492,475 | 185,780 |
| eea5477955 | 2738,998 | 907,807 | 0,386 | 1082,503 | 292,685 |
| fee3d7114d | 2798,643 | 96,808 | 103,740 | 552,087 | 298,936 |
| 2d86c3908b | 2731,777 | 581,030 | 0,482 | 1043,368 | 263,987 |

Milissegundos. A coluna do sinal mede waitNs de InstallActivityProbe:149–167, incluindo a leitura bloqueante no pipe e uma consulta depois dela. As outras usam relógio do supervisor. A coleta sequencial em session.py:3294–3336 pode observar armazenamento já pronto. Não somar as colunas. Em dois casos o supervisor registrou o fim da espera pelo shell depois de activity.spawn. A espera final não governa o spawn. A janela de 186–299 ms inclui consulta AMS, nova resolução pelo PM, nova conferência de assinatura, observação e acoplamento. Separar esses trechos antes de atribuir custo à VM.

## Fronteira de substituição do shell

[Proxies e códigos extraídos](evidencias/135/shell-proxy.txt) pelo dexdump -d 36.1.0 do framework.jar com SHA-256 na primeira linha. Em cada Stub ler TRANSACTION_* e em Stub$Proxy reter as instruções invoke dos quatro métodos. [Fontes conferidas](evidencias/135/base-r1.sha256) do frameworks/base android-15.0.0_r1, core/java/android/{app,content,content/pm} e services/core/java/com/android/server/{wm,firewall}. As consultas de descritor não autenticam sozinhas o emissor.

| Interface e código | Entrada efetiva | Resposta obrigatória após readException |
|---|---|---|
| IPackageManager 169 | pacote, SHA-256 do certificado, CERT_INPUT_SHA256 | booleano verdadeiro antes e depois da espera |
| IPackageManager 11 | ComponentName tipado, flags long, usuário 0 | ActivityInfo anulável. Flags zero antes e depois. Consulta adicional com ambos os flags de Direct Boot só para diagnóstico e vínculo do UID |
| IActivityManager 114 | usuário 0, FLAG_AND_UNLOCKED | falso e depois verdadeiro no controle frio. Nenhum polling no visual |
| IActivityManager 140 | caller nulo, com.android.shell, feature nula, Intent tipado, tipo, resultTo e resultWho nulos, dois zeros, profiler e opções nulos, usuário 0 | inteiro. Zero requer confirmação independente da execução |

O Intent visual tem MAIN, LAUNCHER, componente explícito e flags 0x10080000. Intent.java:12158–12206 usa String8, URI, flags estendidos, categorias e campos opcionais. Uma projeção parcial de ActivityInfo por offsets seria insegura. Em ActivityInfo:2132,2259, ComponentInfo:234–257 e PackageItemInfo:460,492 há herança e campos variáveis. ApplicationInfo:2034,2132 permite referências compactadas no Parcel. Reutilizar os leitores upstream como controle. Avaliar separadamente uma projeção restrita no PM autenticando o chamador e uma leitura Rust limitada à ABI verificada. Recusar revisão, objeto, exceção, tamanho ou referência desconhecidos. Uma projeção no servidor precisa demonstrar os mesmos filtros de visibilidade e autorização do shell. Não executar o pedido dentro do principal de system_server.

A promoção exige igualdade de argumentos e efeitos em lançamento válido, certificado trocado, usuário parado ainda com CE disponível, componente substituído, assinatura expirada durante espera, geração revogada antes de 140 e recusa interna com retorno externo zero. Preservar o pacote do chamador e a identidade Binder de UID 2000, sem delegar credenciais ao APK. Comparar CPU e memória do shell e o delta real até spawn sob a mesma carga.

## Quanto custa a espera da VM auxiliar

[22 amostras de af42](evidencias/135/af42.jsonl), anterior às quatro execuções recentes. Primeira linha em ms relativos a shell.spawn. As demais cruzam memory.jsonl e activation.jsonl de [uma captura supervisionada](evidencias/043/133/memory-af42.json). Usar o PID de cada worker conferido por counter_memory.py e start_ticks da criação, subtrair user_ticks e system_ticks do respectivo spawn e aplicar numerador/denominador Mach. Os tempos de CPU de managed começam no spawn dele, anterior ao shell. A observação cobre até 47,538 ms antes de shell.wait.end, sem amostra final do processo.

| Faixa no relógio do shell | CPU adicional do cliente | CPU adicional do servidor | Footprint amostrado do cliente |
|---|---:|---:|---:|
| 1.688,198 até 5.294,301 ms | 7,682 ms | 5.398,224 ms | 100,689 MiB em todas as 15 amostras |
| 5.294,301 até 5.552,130 ms | 17,953 ms | 375,312 ms | 100,689 até 100,845 MiB |

A primeira faixa começa depois dos proxies e termina antes do aviso de desbloqueio. Até o início dela o cliente já consumiu 879,283 ms de CPU. Assim, retirar a VM pode poupar preparação e memória simultânea. Os 3.606,103 ms entre amostras não são economia atribuível ao shell. O servidor executa em múltiplas threads. Nem o footprint nem o tempo de parede devem ser somados entre processos. Repetir com o mesmo binário e isolar a coleta de pilhas no comparativo de promoção.

## Resolução por operação no catálogo

O rastro JavaBinder do shell de ebf7e99a99 mostra package 169, 11, 11, activity 114, 114, package 11, 169 e activity 140. O primeiro 11 com flags zero e o primeiro 114 exigem indisponibilidade inicial. Essa exigência existe para o controle de Direct Boot e prepara o usuário no perfil de dispositivo. Não autoriza um lançamento pelo catálogo. A assinatura e a declaração precisam ser verificadas antes da espera e confirmadas no estado corrente antes de iniciar.

Plano AET-134/135/140. No canal de prepare_installer, distinguir lançamento de preparação do usuário com comando privado vinculado ao componente do catálogo. Preservar alvo vazio e caminho anterior para o laboratório. No cliente InstallActivityProbe, consultar declaração com ambos os flags somente para identidade, nunca para iniciar. Exigir UID, nome, pacote, exportação, habilitação e perfil não Direct Boot. Após USER_UNLOCKED, reconsultar AMS 114 e PM 11 sem flags especiais, comparar identidade e certificado e ainda exigir ordem do Core. Nenhum sinal autoriza sem as demais provas. Não retirar controle de armazenamento, geração ou morte do consumidor.

Matriz de validação. Componente ausente ou inválido, confusão entre setup e abertura, sinal ausente, confirmação de desbloqueio negativa, cliente morto e revogação devem impedir despacho. Conservar consultas de controle na preparação e no laboratório. Verificar no Counter público sequência real 169,11,114,11,169,140 pelos dois proxies, sem chamadas excedentes, um único desbloqueio válido, foco, superfície, quadro e retirada. Comparar tempo até spawn e Metal com carga externa registrada em separado, sem usar a duração da espera como ganho. Reverter cliente, digest e supervisor juntos. Não alegar suporte ao ambiente já desbloqueado enquanto ainda se aguarda a notificação do servidor.

### Verificação da rota pública

Em 16/12 o cliente do catálogo passou a conhecer a operação antes de esperar por prontidão. O alvo UTF não vazio leva o byte de intenção de lançar ou preparar, independente do sinal posterior de desbloqueio e da concessão final de despacho. A preparação não aceita o sinal de lançamento. O alvo vazio continua exclusivo do protocolo de referência. As duas resoluções de identidade no catálogo verificam pacote e classe, dono da aplicação, UID 10009, exportação, habilitação e componente não Direct Boot. Continua obrigatório validar o certificado antes e depois, observar o broadcast, reconsultar o AMS e obter a autorização do Core. Nenhuma concessão é persistida. O cliente segue com ART próprio e o servidor ainda depende do estado global do usuário.

[Transações e tempos](evidencias/135/catalog.jsonl) · [Carga concorrente](evidencias/135/host.json). Cinco históricos mostram oito chamadas Java do shell cada. Em f35115b012 a CLI fez seis, inclusive os dois controles de assinatura e o despacho final. O teste verifica a ordem e a estabilidade dos proxies. Contagem restrita ao cliente de lançamento, sem extrapolar para todo o Binder. Reproduzir com sh tests/fixtures/framework-probe/build-direct.sh visual e target/release/aether test m06 --only v6-public. Extrair public_sample de graphics_profile.py e códigos de Java code calling transact em installer.stderr em cada pasta v6-public/activity-*. DEX aa6b67708d4382124f2a180f9112cceddb891332520c749c6785a22af8f4ce89 conferido com javac 25 e build-tools 36.1.0 (223938.YTMpnSnI), host_readiness_test.py 15/15 (223938.IC7N62NH), Clippy 223941.juB6opQ9, release 223948.fOHa7yD9 e CLI 2/2 (224008.GZSUguDN). Extração 224044.wcJrmYFE.

Abertura instrumentada de 9088,297 ms dentro do intervalo histórico 8277,469–9439,105 ms. Dos 14,326 s de toda a seleção com build reaproveitado e janela retida 3 s, a diferença acumulada de tempo de CPU do Firefox em 18 processos comuns às duas leituras de ps foi 8,76 s, cerca de 0,61 núcleo em média. Leitura antes e depois, sem URLs, títulos, conteúdo ou dados de navegação. A atividade do navegador durante a nova seleção não identifica a carga nas anteriores nem atribui causalidade ao vídeo. Nenhum controle foi executado interrompendo o uso do Mac. Os dois despachos a menos não comprovam redução de tempo total.

### Abertura temporária e instalada

Em 16/12, 224027.kzi3GiCI terminou com código 5 ao executar target/release/aether run target/differential/visual-probes/ref-m05-close4/counter.apk -l --hold 1. A chamada de reconcile_input_defaults ficou em session.py desde 365a87b após a retirada do [experimento com IME](125-qgk-servicos-sob-demanda.md#preparação-do-inventário-de-entrada-sem-reiniciar-o-ambiente). Foi removida. A validação provision_defaults de secure-settings.py permanece após a gravação. O Core em activity.rs::provision exige identidade invariável e arquivo estável em até três preparações. Nenhum ajuste manual de ABX ou reexecução artificial da política de notificações.

O primeiro v6-temporary em abb139fed6 executou a CLI com código zero, mas o avaliador falhou por Path ausente. Preservado como falha da suíte 224234.PJwpWVUP. O replay 224404.IOwxGmhi confirmou as cinco sessões. O avaliador agora pode usar as mesmas evidências após a coleta. A limpeza do diretório temporário é conferida ao vivo com a diferença do inventário antes e depois. Outra execução temporária concorrente no mesmo workspace pode causar falso positivo, por isso o caso é sequencial.

- target/release/aether test m06 --only v6-public --only v6-temporary passou 3/3 em 2f49410cd9 (224411.Nxn8A2gi). Baseline M00 integral 8cb588d1a5 aprovada (224523.g90rcrIV). Não equivale à M06 integral.
- [Amostras](evidencias/135/temporary.jsonl) de 224545.OJ8El97A. Aplicar verify_temporary ao stdout.log dentro da pasta v6-temporary de cada lote. Para cada sessão usar último menos primeiro monotonic_ns de activation.jsonl, na ordem indicada pela CLI. O total vai do primeiro evento da instalação ao último do lançamento, incluindo transições. Não é o tempo até o primeiro quadro. Em 2f49410cd9, 23,392 s de instalação, 8,081 + 7,939 + 7,326 s de preparação, 10,114 s de execução com janela retida por 1 s e encerramento. Total observado 57,488 s. Oito apresentações, 16/16 filhos recolhidos na sessão final, zero retirada forçada. No mesmo lote, Counter já instalado até Metal em 8,605 s via public_sample.
- Próxima frente com AET-125/134/139. Separar preparação de identidade e gravações de padrões dos efeitos de boot. Estudar como manter os provedores da instalação durante a preparação, sem autorizar despacho do APK nem reutilizar concessão após encerrar a geração. Verificar cópia de reserva, integridade e estabilidade em nova abertura. Não substituir a comprovação de persistência por tempo decorrido.

[Plano de provisionamento sem consumidor gráfico](125-qgk-servicos-sob-demanda.md#provisionamento-visual-sem-consumidor-gráfico) · dependências, controles e matriz compartilhados.

### Cronologia do cliente e armazenamento

Complemento ao [lote da AET-134](134-prontidao.md#resultado-dos-sete-lotes). Medir os subintervalos de package.offers.observed a shell.spawn, package.binder.acquired, storage.dispatch.available e direct.request. O terceiro inclui observação da fase 550 e validação do alarme. Não atribuir a duração inteira ao serviço nem tratar trabalho sobreposto como economia do ART. Exigir ordem e soma exata, sem alterar a barreira.

[Relatório por sessão](evidencias/134/counter-cost.jsonl) · nas quatro aberturas instaladas, após observar as ofertas, 7,96–37,40 ms até shell.spawn, 643,65–1824,19 ms até observar ambos os proxies, mais 1086,22–3416,89 ms até confirmar a disponibilidade do armazenamento e 0,61–10,10 ms até direct.request. Em todos os sete lançamentos aprovados, o intervalo após os proxies até a confirmação de armazenamento excedeu o intervalo entre spawn do shell e observação dos proxies. Investigar a publicação do serviço e a validação de alarme em await_storage_dispatch. A sequência de observação serial não demonstra que a fila ficou disponível nesse instante.

### Separação das esperas de áudio e armazenamento

17/12, build 15 proposto com AET-134/141. Em tools/android_session/session.py a rotina await_package_client observa ambos os proxies após ativar áudio e chaves. exercise_readiness ainda aguarda StartAudioService, relê managed.stderr e verifica a aquisição inicial. await_storage_dispatch aguarda o retorno do callback 550 e relê o arquivo para validar alarmes. Observar em ordem o fim da espera do áudio, o fim da validação, entrada da espera de armazenamento, retorno do marcador e disponibilidade validada. Preservar os prazos, a autoridade, a ordem e o controle LAB. São observações do supervisor. Nenhuma delas indica sozinha o instante de publicação no Android. Aceitar relatórios históricos sem os cinco marcos, recusar séries parciais, duplicadas e invertidas. Verificar soma exata, abrir Counter instalado e temporário, registrar amostras de carga do Studio e compilações sem gravar argumentos. Reverter retirando os eventos e mantendo os verificadores originais.

#### Resultado do build 15

[CLI seletiva 5bad193de5](evidencias/135/5bad193de5.jsonl), 3/3 em 97,876 s, macOS 27 ARM64, Android 15, Counter assinado. [Relatório em nanossegundos](evidencias/135/preflight15.jsonl). Os seis componentes somam exatamente storage_ns e os intervalos principais somam total_ns nas duas rotas. O relatório dos sete lotes anteriores permaneceu idêntico byte a byte. O leitor Rust rejeita marcos parciais, duplicados ou invertidos.

| Observação do supervisor em ms | Instalado | Temporário, sessão visual |
|---|---:|---:|
| Antes da espera de áudio | 0,351 | 0,197 |
| Espera por StartAudioService | 1341,005 | 397,552 |
| Validação do áudio | 3,700 | 0,861 |
| Antes da espera de armazenamento | 0,253 | 0,070 |
| Espera pelo retorno da fase 550 | 2638,174 | 736,498 |
| Validação de alarme | 25,017 | 1,313 |
| Total após aquisição dos proxies | 4008,501 | 1136,491 |

As duas esperas respondem por mais de 99% desse trecho. Incluem leitura, escalonamento e gravação dos eventos. A próxima investigação deve separar a produção dos marcos no SystemServer da observação no supervisor, começando pelas ofertas de PM e AMS, depois áudio e fase 550. Preservar aquisição Binder, validação de alarme e os dois eventos de áudio. A orquestração em Python ainda em uso recebeu somente os marcos de diagnóstico.

[Carga por segundo](evidencias/141/counter15-load.jsonl) com 93 amostras, 34 com aether-studio (pico 57,8% de CPU e 122496 KiB RSS) concentradas nas primeiras 39, duas com ferramentas de compilação (pico agregado 16,7%). O monitor identifica executáveis, sem associar builds a projetos. Uma execução por rota, com trabalho diferente e carga variável, não mede o efeito do Studio. Repetir o mesmo perfil em condições comparáveis antes de concluir ganho global.

Reprodução com release do build 15. Substituir o identificador pela nova execução. Evidências locais 125725.G8ZuXMJG, 125908.yrvgVo4H e 125923.FCQwOeli.

```sh
target/release/aether test m06 --only v6-public --only v6-temporary
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example counter_cost -- target/differential/suites/m06/*5bad193de5
jq -se 'length==2 and all(.[]; .status=="APPROVED" and (.intervals | ((.storage_detail|length)==6 and (.storage_detail|add)==.storage_ns and (del(.storage_detail,.total_ns)|add)==.total_ns)))' tasks/evidencias/135/preflight15.jsonl
```

A última verificação usa a cópia do relatório preservada nesta entrega.

### Durações do SystemServer

17/12, 53f10f0. Em binder/domain.rs e offers.rs a autoridade observa os registros de package e activity do mesmo SystemServer. A notificação única seguida de EOF em await_package_offers é uma indicação de fila. Não registra o instante de publicação. No log instalado de 5bad193de5 InitBeforeStartServices inicia às 12h57 e termina às 15h57 com duração explícita de 3712 ms. Em counter_cost.rs extrair apenas as durações explícitas de inicialização, AMS, PM e SetSystemProcess no mesmo passe de counts. Não somar tempos convidados aos do supervisor. Recusar duração inválida e duplicata, manter ausências sem estimativa. Verificar em conjunto com [preparo](134-prontidao.md#decomposição-do-preparo) sem alterar Binder, ABI ou versão distribuída.

[25 sessões](evidencias/134/setup-cost.jsonl) com as quatro durações presentes em android_ms. Nas cinco aberturas instaladas InitBeforeStartServices variou de 613 a 3712 ms, StartActivityManager de 227 a 1892 ms, StartPackageManagerService de 838 a 2349 ms e SetSystemProcess de 27 a 123 ms. Em 5bad193de5 foram 3712, 607, 1381 e 56 ms, respectivamente. Nenhum desses tempos mede a entrega da notificação. Próximo passo é avaliar uma observação monotônica no produtor, mantendo o protocolo de um byte e EOF.

### Notificação do produtor

17/12, base 9dadce6. Em domain.rs o post precede PackageOffers::observe. first_use.rs usa origem privada e registra depois do envio, impróprio para subtração com o supervisor. Medir apenas em diagnóstico de ativação, CLOCK_UPTIME_RAW em offers.rs para o último registro de cada nome aceito e imediatamente antes de escrever. Fechar o socket antes de emitir um único registro na saída da autoridade, sem PID, argumentos ou identificadores. Erro de diagnóstico não altera a transação. Manter byte único, EOF, cancelamento, proprietário comum e aquisição real pelo cliente. counter_cost deve reconciliar os intervalos entre managed.spawn e package.offers.observed em preparo e visual, aceitar históricos, rejeitar duplicata, parcial e inversão. Fixture Counter instalado e temporário, registrar carga. Reverter retirando instrumentação e campos. O evento mede enfileiramento, sem provar publicação.

[Build 16](evidencias/135/de336470b0.jsonl) · 3/3 em 145,653 s, macOS 27 ARM64, rustc 1.100.1, Counter Android 15. [Tempos](evidencias/135/offers16.jsonl) somados exatamente em cinco intervalos. A instalação não usa este canal. A primeira oferta na autoridade foi package nas cinco amostras, 7,036–12,609 s após managed.spawn. O intervalo até activity foi 47,181–95,125 ms, mais 41–250 ns até medir o sinal e 0,831–4,307 ms até observação no supervisor. Mais de 99% do tempo medido precedeu a primeira oferta. Manter o canal e investigar a inicialização de ART e do SystemServer. [Carga observada](evidencias/141/counter16-load.jsonl) com Studio em 129/136 amostras e zero compiladores detectados. Não estabelece causalidade.

52 testes Rust selecionados com keystore e dois de Binder sem a feature, 14 do painel e sete do relatório passaram. Clippy e versões conferidas. O relatório histórico de oito lotes permaneceu idêntico. Logs locais 131851.ifjQ5YYe a 132122.G4iUoxpo, 132128.wVKsqQOq, 132401.aWuHtFzI e 132409.6AnPepvt.

```sh
target/release/aether test m06 --only v6-public --only v6-temporary
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example counter_cost -- target/differential/suites/m06/*de336470b0
jq -se 'length==2 and all(.[];.status=="APPROVED" and ( ([.sessions[-1].offers | del(.first)[]]|add)==.intervals.offers_ns ) and all(.sessions[]|select(.phase=="setup"); (.offers|del(.first)|add)==.setup_ns["managed.spawn"]))' tasks/evidencias/135/offers16.jsonl
```

### Candidato isolado para a abertura instalada

17/12, base 501755e. AET-135/136/146/148. Em Client::serve o processo do shell só entrega a identidade após autorização do catálogo. O cliente DEX confirma os dois descritores e realiza 169, 11 (declaração com ambos os flags de Direct Boot), 114 após U, 11 sem flags, 169 novamente e 140 após D. A negociação preliminar não autoriza o acesso. O resultado zero ainda depende de criação, attach, apresentação e retirada sob supervisão do Core. [Contrato dos proxies](#fronteira-de-substituição-do-shell). Consultados os [backends AIDL](https://source.android.com/docs/core/architecture/aidl/aidl-backends), fontes conferidas de [frameworks/base r1](evidencias/135/base-r1.sha256) e [valores de Parcel](evidencias/135/parcel-r1.sha256), Apache 2.0. Usar o protocolo Java do framework da fixture, sem vincular libbinder privada ao macOS. No perfil ARM64 a representação é little endian, alinhamento de quatro bytes, String8 nas estruturas e UTF-16 para a interface e ComponentName. Não aceitar objetos, FDs, exceções ou referências compactadas na resposta de ActivityInfo.

Plano do build 21. Feature de laboratório native-launch-client desligada na entrega comum. Substituir somente Step::Launch do processo separado, manter instalação e preparo originais. Receber o mesmo único endpoint Binder do Core, credenciais de shell determinadas pela autoridade, digest e componente fixos pelo catálogo, pipe com U e D na ordem, sem volume, política ou segredo. Usar HostClient, manter ambos os handles até o fim e recusar descriptor divergente. Interpretar a estrutura inteira do perfil fixado e falhar fechado para variantes desconhecidas. Testar troca de assinatura e UID, componente, Direct Boot, recusa do usuário ou AMS, ordem, cancelamento, payload truncado, campos a mais e tamanho inválido. Marcar CPU do cliente após aceitar U e D antes de escrever, sob diagnóstico em ambos os perfis. Confrontar a cadeia com a mesma instalação do Counter por execução direta e com o diário da autoridade. A suíte pública ainda exige o controle JNI, não modificar esse oráculo para aprovar o experimento. Reversão pelo build normal sem a feature. Promoção depende da matriz completa, mesmas recusas, menos CPU, paridade em reabertura e ausência de processo órfão.

### Resultado do build 21

17/12/2026 · macOS 27 ARM64, Rust 1.100.1, Counter instalado, Android 15. [Quatro aberturas em ordem de execução](evidencias/135/client21.jsonl). CPU do PID desde worker.installer.started até antes de D, pelo relógio do host. Memória física atribuída no ponto D. Última coluna desde session.prepare até o primeiro recibo Metal.

| Cliente e carga | CPU ms | Bytes em D | Até spawn do cliente ms | Metal ms |
| --- | ---: | ---: | ---: | ---: |
| [Rust A](evidencias/141/native21a-load.jsonl) | 6,8131 | 1933720 | 3939,561 | 8766,066 |
| [ART A](evidencias/141/control21a-load.jsonl) | 495,4977 | 35505832 | 6618,543 | 17375,441 |
| [ART B](evidencias/141/control21b-load.jsonl) | 775,8678 | 36636232 | 6487,014 | 24384,415 |
| [Rust B](evidencias/141/native21b-load.jsonl) | 5,8400 | 1917336 | 4153,902 | 9716,506 |

Studio apareceu só nos controles, até 53,5% e 35% de CPU, e houve compilação no segundo. A diferença antes do spawn já supera dois segundos. Custo observado do cliente menor nas duas amostras Rust. Ganho de latência global inconclusivo. Cada tentativa exibiu sete ou oito quadros com um descarte, 16/16 processos recolhidos, nenhum forçado, término do preview com zero, retirada e revogação. SystemServer terminou por sinal 15 do supervisor, sem inferência de boot completo.

A autoridade confirmou por PID os dois descritores, 169, 11, 114 e 140. Os rastros de transação de cada cliente confirmaram a repetição de 11 e 169 nos mesmos proxies. A consulta inicial foi checkService (2) em Rust e getService (1) via waitForService em Java. Alinhar essa consulta e testar indisponibilidade antes de promover. Os testes locais cobrem negativas simuladas e truncamento em cada byte. Faltam negativas integradas, instalação e remoção, regimes completos e comparação Android. Manter o controle na CLI normal.

Logs locais run-20261217-135003.1fObX1Zl até 135022.etqbtjMA com 45 testes, um ignorado, Clippy e build experimental. Controle de 135103.PfDQJEtX a 135239.JOWy60Tb com 55 testes Rust, 14 do adaptador e 27 do painel. Sessões 135048.4RtQDukV, 135243.cV2EQePm, 135306.omc1l9UQ, 135339.P17qzCor. Conferência em 135410.Ef0Ih2uS com visual_metrics.summarize, verify_owner, require_cleanup, autoridade e pares de proxies.

```sh
cargo test --locked --features native-launch-client --lib -- host_service::launch core::app::activity
cargo build --release --locked --features native-launch-client
cp -n target/release/aether target/release/aether-native-21
cargo build --release --locked --features keystore
for cli in aether-native-21 aether aether aether-native-21; do
  target/release/"$cli" run dev.aether.probes.counter -l --hold 1
done
```

### Aquisição depois da oferta

Base a9a31e5. Em domain.rs:976–1028, somente após post bem sucedido para o ServiceManager, o broker sinaliza as duas ofertas de SystemServer. parcel.rs:729–771 enfileira no fim. session.py:3778 consome o aviso antes do spawn. O aviso não atesta publicação nem concede acesso. [Android 15 r1, frameworks/native, Apache 2.0](evidencias/135/service-r1.sha256), libs/binder/IServiceManager.cpp:135–141 e 377–448 faz getService primeiro e registra callback se ausente. cmds/servicemanager/ServiceManager.cpp:350–397 aplica canFind nos dois métodos, mas só getService pode solicitar início sob demanda. O perfil requer dois serviços já ofertados, sem inicialização tardia pelo cliente. O observador artd.rs:33–45 trata um serviço sob demanda e tem outro ciclo.

Plano AET-135/136/148. Usar o mesmo pedido inicial do controle para package e activity, sem repetir checkService a cada 10 ms. Restringir o candidato ao caso imediato. Encerrar diante de nulo, ausência, exceção, descritor trocado, handle zero ou dados sobrando. Não reivindicar waitForService geral. Validar resposta sintética, repetir Counter instalado e exigir dois binder-interest com código 1, mesma identidade em U e D, apresentação, retirada e nenhum órfão. Manter semântica de lookup para os outros consumidores. Reversão por compilação comum.

### Consulta imediata verificada

17/12 · [Counter instalado](evidencias/135/get21.jsonl) no mesmo host, toolchain e perfil do build 21. [Onze amostras de carga](evidencias/141/native21get-load.jsonl) sem Studio ou CPU de compilação. A autoridade registrou código 1 para package e activity pelo PID 15762. Os descritores e as seis operações foram confirmados. CPU até D de 5,9515 ms, 1900952 bytes atribuídos em D. Primeiro Metal em 8583,502 ms, oito quadros apresentados, um descarte. 16/16 recolhidos, zero forçados. Ensaio isolado da feature com a CLI comum restaurada, sem promoção.

Reprodução com os comandos anteriores, usando um novo nome aether-native-21-get para a cópia experimental e verificando binder-interest em authority.stderr. Logs locais run-20261217-135627.7VbA4v4b até 135751.xMQa4bUt, 49 testes com a feature, dois de ofertas no controle, Clippy e formatação. Compilação normal 135804.2AhXF2ag, CLI 135828.a8XKOShY, conferência 135845.NDLB6de8. Negativas de resposta exercitadas localmente, falta o ciclo de remoção e recusa em sessão.

### Vínculo direto do despacho no build 22

Base ba95318, AET-135/136/146/148. Em session.py:2948–2963 o adaptador espera a identidade após desbloqueio, pede couple e retransmite D. VisualRequest::authorize valida geração, seletor, titular e inode antes de responder 3. Client::serve valida U antes de D em Step, mas até aqui a associação entre D e a resposta 3 dependia do sequenciamento Python. O ciclo da aplicação ainda exige armazenamento, admissão e attach separados. Manter esses controles para ambos os clientes.

Plano. Em core/app/activity criar por sessão dois resultados distintos para o cache e para o despacho. Compartilhar a decisão de despacho entre authorize e installer por referência fraca de uso único, sem novo canal, processo ou FD herdado pelo cliente. A referência expira se o pedido termina. Após U e antes de enviar D verificar o titular e reencontrar o mesmo APK por diretório, dispositivo e inode. Um booleano persistiria após perda do dono. Um novo serviço duplicaria a admissão já no Core. Não substituir assinatura PM, nem considerar a verificação de caminho atômica com a execução. Reverter em conjunto caso o controle válido seja recusado.

Negativas em fixture privada com titular, remoção, troca de caminho, ausência de decisão, perda do dono e repetição. Testar pipe e encerramento com filho local sem APK. Reprocessar em Rust sessões completas do Counter a partir de activation.jsonl, authority.stderr, installer.stderr, managed.stdout e preview.stdout. Conferir os dois proxies, as seis operações, PID e encarnação, ordem dos marcadores, CPU antes de D, primeiro Metal e recolhimento. Rejeitar rastro incompleto ou divergente. Preservar o oráculo JNI do laboratório. Executar o mesmo Counter instalado em controle e candidato, com logs, além de testes do painel, Clippy, formatação e quadro. Reservar a série de desempenho e regressão geral para os critérios comuns.

### Resultado do build 22

17/12/2026, macOS 27 ARM64, Rust 1.100.1, Counter instalado Android 15. [Binários](evidencias/135/build22.sha256) 0.6.4+22. O Core compartilha uma referência fraca por sessão com o supervisor. A autorização dura até receber a prova de armazenamento ou sair com erro. Step consome a transição uma vez. Antes de enviar o byte, o supervisor confere a titularidade, o caminho e o inode fixado. A checagem não cobre alteração do conteúdo no mesmo inode nem substitui a admissão do processo. Nenhum descritor novo no filho. As fases de instalação e preparo continuam sem D.

[Leitor Rust](evidencias/135/launch22.jsonl) e [controle independente](evidencias/135/control22.jsonl) concordaram nas duas aberturas. Cada uma registrou getService para package e activity, dois descritores, seis operações, encerramento do app, revogação do preview e 16/16 processos recolhidos sem uso forçado de kill. [Controle ART](evidencias/141/control22-load.jsonl) com compilação simultânea até 30,3%, 720,049 ms de CPU do shell até D, 11361,810 ms até Metal e cinco quadros. [Candidato Rust](evidencias/141/native22-load.jsonl) com 5,122 ms de CPU até D, 8759,677 ms até Metal e oito quadros. Um descarte em cada. Par funcional, insuficiente para aprovar latência.

O leitor launch_cost do painel opera em diretórios de sessões instaladas, sem atribuir aprovação à suíte. [Cinco sessões anteriores](evidencias/135/replay22.jsonl) reproduzidas dentro do arredondamento dos totais originais, inclusive as duas com checkService. [Sete cópias incompletas recusadas](evidencias/135/negatives22.txt). Em fixture local a decisão ausente, perda da referência, remoção, troca de inode ou titular falharam antes da escrita. Segunda publicação recusada. No teste com /bin/dd e controle por socket, CD, CUD sem decisão, CUU e EOF após CU não enviaram 3. Esses testes não reproduzem remoção pelo PackageManager real.

Logs run-20261217-140347.rbk74ZgX até 140436.SUW51d81, 51 testes da seleção experimental e 57 do controle com sobreposição, 14 do adaptador e 29 do painel. Clippy, formatação, quadro e diff limpos. Comparação histórica 140451.O1ka1Nbi. Build comum e versões 140505.3ZT0m0aZ a 140557.XGAvzbPr. Sessões 140601.oNYTvzD4 e 140618.9wxjNTFB. Leitores 140638.aXM4OLku e 140645.YoWBiaim, comparação 140653.JuWEtKmA e negativas 140702.EvrzQatF.

```sh
cargo test --locked --features native-launch-client --lib -- --include-ignored host_service binder::offers core::app::activity
cargo build --release --locked --features native-launch-client
cp -n target/release/aether target/release/aether-native-22
cargo build --release --locked --features keystore
target/release/aether run dev.aether.probes.counter -l --hold 1
target/release/aether-native-22 run dev.aether.probes.counter -l --hold 1
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example launch_cost -- target/differential/activity-{e93a9607,fbadbdb0}*
```

Para novas tentativas, usar os dois diretórios emitidos pela CLI. Restam recusas integradas de PM e AMS, instalação e a matriz de desempenho.

[Plano do build 23](148-sessao-rust.md#resolução-e-despacho-sem-retransmissão-no-build-23) · espera de PM e envio direto do despacho no Core.

[Resultado do build 23](148-sessao-rust.md#resultado-do-build-23) · despacho direto em Rust, três aberturas verificadas. Ganho de latência global inconclusivo.

[Plano do build 24](134-prontidao.md#sequência-observada-no-build-24) · observação da prontidão do SystemServer pelo Core e confirmação de persistência após saída.

[Resultado do build 24](134-prontidao.md#resultado-do-build-24) · Core observa armazenamento, idle e desbloqueio e acorda o cliente. O adaptador conserva a coordenação geral.

## QuickCore · 22/12/2026

O regime padrão não tem o cliente que esta tarefa queria retirar. O caso `processes` da [campanha de container](../tests/differential/container_campaign.py) amostrou a abertura do Counter sem pausa (405 amostras, lote `20261222-125547-1f718ce6c1`): sete processos ao todo e um único com ART, o do próprio app. Instalar não executa nenhum.

| Item | Situação em QuickCore |
| --- | --- |
| S5 | Não há PackageManager para confrontar. A identidade vem do APK verificado em cada abertura |
| S6 | Sem objeto: não existe cliente nem identidade shell |
| S7 | Avaliada: o processo deixou de existir e o UID 2000 não passou a ninguém |
| S8 | Troca de certificado e APK alterado recusados ([AET-073](073-assinatura-apk.md), [AET-062](062-admissao-apks-terceiros.md)). Remoção com o app aberto coberta na [AET-074](074-instalacao-aet.md). UID incorreto e usuário bloqueado sem caso de sessão |
| S9 | Zero ART adicional e um só início comprovados. CPU por abertura não comparada |

**Decisão do mantenedor (22/12/2026):** S5, S6, S8 e S9 continuam valendo enquanto os regimes SystemServer e Hybrid forem suportados. Só é dispensado o que comprovadamente perdeu seu consumidor, sem retirar controle de segurança.

## Reavaliação por consumidor · 22/12/2026

Quem ainda usa o cliente de lançamento, por leitura do código: só `Phase::Preview` nos regimes SystemServer e Hybrid. O QuickCore não passa por `installer.rs`. APK externo é recusado nesses dois regimes (`check_regime`), então os únicos apps que chegam ao cliente são as fixtures próprias do registro.

| Item | QuickCore | SystemServer e Hybrid |
| --- | --- | --- |
| S5 | Dispensado: não há PackageManager na sessão | Mantido. O cliente confere assinatura, componente e UID com o PackageManager antes e depois do desbloqueio |
| S6 | Dispensado: não há cliente | Concluído. O cliente Rust é o padrão para abrir. O original em ART volta com `art-launch-client`. Instalar e preparar continuam no ART |
| S7 | Concluído | Concluído para a abertura: o papel shell continua num processo próprio, sem UID 2000 no servidor |
| S8 | Coberto por AET-062, 073 e 074 | Mantido. O teste `requires_both_authorizations_and_rechecks_before_dispatch` recusa cada uma das seis respostas (certificado, componente ou UID trocado, usuário bloqueado, AMS) e cada sinal fora de ordem, sempre sem despachar. [Quatro recusas em sessão real](#cliente-rust-como-padrão--22122026) |
| S9 | Um ART por abertura | Mantido e medido [abaixo](#cliente-rust-como-padrão--22122026) |

**Defeito corrigido.** Um app instalado tem o volume preparado pelo QuickCore, sem as tabelas de Settings que só o Android grava. Abrir com `--regime systemserver`, que é o padrão da CLI, iniciava a autoridade, o Service Manager e o SurfaceFlinger e caía com "No such file or directory". Agora a recusa vem antes de qualquer processo, diz o motivo e não toca nos dados. Teste `only_a_volume_with_android_settings_reaches_system_server` e caso `regime` da campanha de container.

**Preparo em SystemServer.** `run counter.apk --ephemeral --regime systemserver` instalou pelo PackageInstaller e concluiu três sessões. Em uma tentativa a terceira parou em "missing system audio policy configuration": o aviso de UIDs de acessibilidade do AudioService apareceu uma, duas e nenhuma vez nas três passadas (`activity-184ef063abdb446084568793d93eb5bf`), com o Mac em carga 13. Fica como intermitente, sem afrouxar a conferência: ali o aviso realmente não chegou.

**Conferência corrigida.** Outro preparo parou em "missing NSD address monitor refusal" com a recusa presente no log. `check_connectivity_registration` a exigia antes de um marco da thread principal, mas quem a escreve é a thread do `NsdService`. A mesma linha continua obrigatória, depois do início do ConnectivityService e em qualquer ordem entre as threads. [Teste](../tests/differential/connectivity_order_test.py) com as duas ordens, ausência, erro trocado e pilha incompleta. As duas sessões reais foram reprocessadas.

**Instrumento.** O amostrador de processos lia a saída só no fim. As linhas de política enchiam o cano, o avaliador parava de responder e o Service Manager recusava o serviço `user` após 2 s. As duas sessões com "SELinux denied" (`activity-18700a31…` e `activity-4f4cf2b1…`) são falha do instrumento, não do produto. A saída agora vai para arquivo.

## Cliente Rust como padrão · 22/12/2026

**Motivo.** Faltavam as recusas integradas que o build 21 pediu antes de promover. **Alternativas:** manter o ART (um processo com VM a mais por abertura) ou fundir o papel shell no servidor (transferiria o UID 2000, recusado na S7). **Consequência:** abrir em SystemServer e Hybrid não cria a VM auxiliar. O processo shell continua isolado, com as mesmas credenciais e os mesmos sinais do Core. **Reversão:** `--features art-launch-client`. **Rever** se o perfil do framework mudar, porque o cliente recusa qualquer campo desconhecido.

[launch_refusals.py](evidencias/135/launch_refusals.py) troca um pedido do cliente por sessão. O recurso só existe com `counter-audit`. Quem recusa são o PackageManager e o ActivityManager originais. Lote `launch-refusals-20261222-111655`, evidência `run-20261222-111655.3Fi4aTKq`:

| Mudança durante a espera | Última chamada respondida | App criado | Saída |
| --- | --- | --- | --- |
| Certificado trocado na segunda conferência | `hasSigningCertificate` | não | 3 |
| Componente removido na segunda resolução | `getActivityInfo` | não | 3 |
| Usuário parado | `isUserRunning` | não | 3 |
| Componente ausente no pedido final | `startActivityAsUserWithFeature` | não | 3 |
| Sem mudança, antes e depois das quatro | `startActivityAsUserWithFeature` | sim | 0 |

O UID trocado fica no teste unitário: o PackageManager real não devolve outro UID para o mesmo pacote. A mudança é no pedido, não uma remoção concorrente de verdade.

[fixtures.py](evidencias/135/fixtures.py) preparou e abriu Hello, Input e Layout em ambientes descartáveis de SystemServer (`client-fixtures-20261222-112126`). O Counter abriu nas demais provas.

**Processos e CPU.** Contagem por amostragem: 3 processos com ART no original, 2 com o cliente Rust, um único início do app em cada abertura. No build 21 o cliente ART gastou 495 a 776 ms de CPU até o despacho e o Rust, 5,8 a 6,8 ms.

**CPU da sessão inteira.** [client_pair.py](evidencias/135/client_pair.py), lote `client-pair-20261222-150555`, evidência `run-20261222-150555.uv1k1O1Q`. Counter em SystemServer, cinco pares em ordem alternada, com os dois binários compilados do mesmo código. Pares com compilação ao lado foram repetidos (dois).

| Cliente | CPU, mín. / mediana / máx. | Tempo, mín. / mediana / máx. |
| --- | --- | --- |
| ART original | 8,23 / 8,34 / 8,64 s | 8,43 / 8,95 / 10,47 s |
| Rust | 7,86 / 8,01 / 8,08 s | 8,28 / 8,99 / 9,52 s |

O cliente Rust gastou menos CPU nos cinco pares, de 0,16 a 0,69 s, e as faixas não se cruzam. O tempo de abertura não mudou de forma demonstrável. Os dois pares contaminados apontam o mesmo sentido. Três séries anteriores de 22/12 não contam: uma somava o `ps`, duas tiveram compilação ao lado sem marcação. Uma quarta parou no defeito de janela coberta corrigido na [AET-149](149-confinamento-hospedado.md). Só SystemServer foi medido nesse lote.

**Hybrid.** Mesmo script, cinco pares, Mac sem compilação ao lado (run-20261222-163933.YRiegH3L).

| Cliente | CPU, mín. / mediana / máx. | Tempo, mín. / mediana / máx. |
| --- | --- | --- |
| ART original | 7,73 / 7,88 / 7,94 s | 7,67 / 7,88 / 8,04 s |
| Rust | 7,42 / 7,55 / 7,59 s | 7,69 / 7,83 / 8,01 s |

O cliente Rust gastou menos CPU nos cinco pares, de 0,18 a 0,52 s, com um único início do app em cada abertura. O tempo não mudou de forma demonstrável.
