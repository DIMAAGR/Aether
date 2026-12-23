# Roadmap técnico

[Provisionamento visual](../../tasks/125-qgk-servicos-sob-demanda.md#provisionamento-visual-sem-consumidor-gráfico) · AET-133 → AET-125 com AET-135, AET-136 e AET-140 → validação de reabertura.

[Plano vigente](../decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · O M07 é o marco atual. Cada entrega de infraestrutura tem um único marco de aceite na [distribuição M07–M16](decomposicao-169.md#distribuição-da-infraestrutura). A saída técnica da [consolidação](../research/consolidacao-pos-m06.md) continua obrigatória para o aceite final.

[Campanha do Counter após M06](../../tasks/116-coordenacao-otimizacoes.md#ordem-da-campanha-do-counter) · AET-133 fornece a prova por gesto. AET-119, 125 e 130 conservam a responsabilidade sobre autoridade gráfica, identidade e serviços antes da expansão.

[Validação integrada do M06](../../tasks/evidencias/118/lote-m06.md) · Evidências específicas, regressão gráfica, preservação do M05 e M00 em ordem.

[Áudio pelo ADR 071](../research/audio-nativo.md) · Controle lógico sem dispositivos no M05. Medir ativação e travessias na AET-125 após M06. A [AET-056](../../tasks/056-audio-dispositivos.md) seleciona o backend físico somente após o ensaio comparativo e uma necessidade real.

[ADR 070](../decisions/decisoes.md#adr-070--limites-das-provas-do-m05-e-do-m06) · [Grafo de aprovação](../research/fechamento-dependencias-m05-m06.md#grafo-vigente-em-15-de-dezembro). O isolamento headless precede a aprovação do M05. Preparar APKs Java e oráculos da AET-069 antes da AET-032. Exigir AET-036 se houver buffers entre processos. Validar os APKs hospedados e o isolamento gráfico após a AET-033.

**[Ordem vigente pelo ADR 072](../decisions/decisoes.md#adr-072--m06-com-autoridade-composta)** · [M05 aprovado](../../tasks/evidencias/030-lote.md). [M06 aprovado](../../tasks/evidencias/118/lote-m06.md) com Hello, Counter, Input e Layout. A próxima etapa é a segunda campanha de otimização.

Após M06, executar consolidação e compatibilidade por capacidade. Instalação, autorização de execução e aceite funcional são resultados distintos.

O primeiro alvo é macOS ARM64 pela CLI, em modo headless. O recorte de admissão é ELF Android ARM64 compatível com páginas de 16 KiB, contrato documentado no AOSP a partir do Android 15. Antes das provas, fixar as ferramentas, os artefatos e o ambiente externo usado para comparação. [Contrato de páginas de 16 KiB](../research/viabilidade.md#android-15-arm64-com-páginas-de-16-kib)

O [quadro de tarefas](../../tasks/README.md) detalha as entregas, os critérios de conclusão e as dependências de cada prova.

## Prioridade atual

**21/12/2026 · M07** · [Kanban](https://github.com/users/DIMAAGR/projects/1/views/2) · [Roadmap público](https://github.com/users/DIMAAGR/projects/1/views/3) · [Quadro de tarefas](../../tasks/README.md)

| Frente | Próxima entrega verificável |
| --- | --- |
| Abertura · AET-132, 134, 135, 140 e 141 | Reduzir a dependência de boot e retirar o cliente ART auxiliar com a mesma autorização Binder. Separar as três preparações do APK temporário da abertura instalada. Medir publicação e observação de PM e AMS separadamente após o [build 15](../../tasks/135-cliente.md#resultado-do-build-15). |
| Armazenamento · AET-138 e 139 | Após a queda do escritor Android, [validar concorrência e revogação do WAL](../../tasks/138-wal.md#concorrência-e-custo-de-abertura) e medir a abertura mantendo a autorização separada. |
| Serviços · AET-125, 136 e 144 | Medir os workers por consumidor. Demonstrar compartilhamento, cancelamento e retirada após o último consumidor. |
| Janelas · AET-119, 137, 142, 143 e 145 | Distinguir criação do processo, primeiro buffer e apresentação. Medir entrada, foco, redimensionamento, descarte e repouso com WMS como controle. |
| [Sessão Rust · AET-148](../../tasks/148-sessao-rust.md) | Integrar a migração gradualmente nas frentes de desempenho e preservar os controles da CLI. |
| Integração · AET-130, 146 e 147 | Validar escala e recuperação, publicar as evidências e executar M05, M06 e M00 na mesma revisão. |

[AET-133](../../tasks/133-correlacao-counter.md) concluiu a correlação do Counter. A [última validação da CLI](../../tasks/135-cliente.md#abertura-temporária-e-instalada) incluiu o pacote instalado e o APK temporário. A seleção passou 3/3 e a M00 passou. O caso temporário elevou o plano gráfico a 45 casos. A execução integral desse novo plano permanece pendente.

[ADR 077](../decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação) · [Inventário de serviços](../../tasks/evidencias/125/README.md). AET-116 identifica efeitos e dependências. AET-125 separa prontidão por operação e AET-119 transfere a decisão de janelas por contrato. AET-130 integra e mede as mudanças.

**M07 em andamento.** O marco começa pela instalação, navegação e estabilidade da Calculator. Flutter release exige a estabilização nativa do seu recorte. M12 aprofunda a apresentação gráfica e M14 traz o fluxo de depuração.

[Campanha de decoração headless](../../tasks/evidencias/130-wallpaper.md) · AET-130 mede a espera de 30 s no produto assinado sem WallpaperManagerService. Preservar a independência da HOME e a prontidão por consumidor no M06. Medir separadamente as esperas de teste, SystemServer, desenho, autorização do usuário e ART do aplicativo.

O [plano de coortes](coortes-pos-m06.md) lista cem candidatos após as dez trocas aprovadas, com [controles de regressão separados](controles-regressao-coortes.md). A [decomposição da AET-169](decomposicao-169.md) identifica os responsáveis por contrato. Cada marco mede custo, preservação dos fluxos anteriores e impacto no portal.

Após M06, AET-116 retoma a trilha do ART e do runner com AET-096 e 097 conforme a atribuição da AET-043. AET-095 permanece concluída. AET-098 a AET-102 permanecem condicionais. As baselines, a M00 e os testes de regressão pertinentes continuam em uso. O ADR 014 e o backend Mach permanecem vigentes, com MAP_JIT experimental e desativado por padrão. A proposta para o backend de memória fica registrada para a retomada da investigação. [Trilha de desempenho](../../tasks/README.md#desempenho-do-runner-e-do-art) · [Proposta futura](../engineering/backend-memoria-convidada.md#proposta-de-tarefa-para-o-backend-de-memória)

A AET-028 concluiu o inventário das interfaces observadas na janela da Activity. O bootstrap da AET-030 verificou a recarga de uma regra de Activity pelo IntentFirewall e mediu no macOS a aquisição dos dois bloqueios parciais iniciais do PowerManager e sua revogação no timeout. Após o bloqueio parcial de autosuspend, o bootstrap concluiu PowerManager e inicializou o DisplayManager, que leu a geometria privada da sessão e publicou seu serviço Binder. Na fase 100, o adaptador reconheceu o dispositivo privado e o mapper atribuiu o display 0 ao grupo 0. O SystemServer concluiu WaitForDisplay e iniciou os subcomponentes do PackageManager. O UserManager gravou e reabriu os cadastros protegidos. O PackageManager resolveu os papéis obrigatórios, gravou as próprias configurações e terminou de iniciar. O ActivityManager conectou ao `lmkd` em Rust. O HAL de bateria em Rust atende ao BatteryService. O SystemServer concluiu os serviços de bootstrap e os centrais. O SettingsProvider e o WindowManager originais iniciaram. O IVold em Rust respondeu ao StorageManagerService e a sessão chegou ao NetworkManagementService, que registrou seu listener no INetd privado. O classloader de service-connectivity.jar carregou o JNI original e o perfil seletivo de NetworkStats inicializou a configuração e abriu regras por UID e permissões por appId. O JNI abriu a visão das atribuições por cookie, ainda sem concessões IP. NetworkStats e NetworkPolicy concluíram a inicialização. ConnectivityService encontra [IDnsResolver](../../tasks/030-inicializacao-sessao.md#idnsresolver-no-netd-e-recursos-de-conectividade) e carrega o [APK de recursos r1](../../tasks/030-inicializacao-sessao.md#apex-seletivo-de-conectividade-e-descoberta-hospedada) pelo PackageManager. O adaptador observou a remoção do dispositivo por ordem do compositor com o worker vivo. A publicação de activity e a comparação dos callbacks na AET-031 seguem abertas. [Inventário](../../tasks/028-inventario-framework.md#janela-de-lançamento-e-encerramento)

No M05, o inventário parte do caminho real do Activity Probe e separa contrato Android de transporte, armazenamento e processo do host. No M06, o Visual Probe fornece o oráculo de pixels, callbacks e entrada para a apresentação nativa. Registrar a avaliação de reuso em cada tarefa antes de selecionar o backend. [Host Native First](../compatibility/host-native-first.md)

A autoridade experimental de fixtures AOSP foi exercitada com a plataforma e ExtShared. O M05 depende da resolução dos papéis privilegiados pelo PackageManager e do ciclo completo da Activity. [ADR 025](../decisions/decisoes.md#adr-025--autoridade-experimental-das-fixtures-aosp)

## Provas incrementais

O [Aether Probe](../engineering/aether-probe.md) fornece fixtures permanentes e controladas. As dependências abaixo são condições para validar cada marco. A preparação de fontes e a inspeção de artefatos podem avançar em paralelo quando houver evidência suficiente.

| Marco | Dependência | Evidência de conclusão | Tarefas |
| --- | --- | --- | --- |
| **M00 · Native Execution** | Toolchain e fixture ELF ARM64 de 16 KiB | Validar ELF64 AArch64, cabeçalhos, alinhamento e permissões de PT_LOAD. Mapear com W^X, resolver o símbolo, executar código do ELF no filho, capturar o retorno e liberar recursos. Preservar os casos com argumentos e demonstrar `aether_probe(void) → 42` com um caso de controle que devolve outro valor. Depois, extrair do APK o mesmo ELF e repetir o retorno. Rejeitar entradas inválidas e relatar falhas do filho. | [ELF isolado](../../tasks/002-execucao-elf-minima.md) · [Diagnóstico](../../tasks/003-validacao-cli.md) · [Probe 42](../../tasks/065-native-probe-42.md) · [Empacotamento](../../tasks/066-native-probe-apk.md) |
| **M01 · Native Compatibility** | Runner da prova ELF isolada e ambiente Android de referência | Usar fixtures pequenas para provar argumentos, retorno, variáveis globais, relocações, imports e dependências declaradas, incluindo `DT_NEEDED`. Testar inicializadores/finalizadores quando exigidos, ABI, alinhamento de pilha, registradores, TLS e proteção. Diagnosticar dependência ausente com erro explícito. | [Segmentos](../../tasks/006-segmentos-e-protecoes.md) · [Relocações](../../tasks/007-relocacao-e-relro.md) · [Imports](../../tasks/008-importacao-elf.md) · [ABI](../../tasks/009-abi-arm64.md) · [TLS](../../tasks/014-tls-e-registros.md) · [Inicializadores](../../tasks/068-ciclo-de-bibliotecas-elf.md) |
| **M02 · System Compatibility** | Contratos nativos exercitados em M01 | System Probe compara o subconjunto Bionic/Linux usado pela fixture. Exercitar mapeamento de memória, arquivos, descritores, ambiente, threads, sincronização, temporizadores e sinais conforme a necessidade. Verificar retorno, `errno`, concorrência, posse e liberação de recursos e negação de acessos fora do perfil. | [Bionic](../../tasks/012-bionic-e-linker.md) · [Memória Linux](../../tasks/015-contratos-linux-memoria.md) · [Sincronização](../../tasks/016-sincronizacao-e-identidade.md) · [Sinais](../../tasks/017-sinais-e-contexto.md) · [x18 e ShadowCallStack](../../tasks/091-x18-e-shadow-call-stack.md) · [System Probe](../../tasks/067-system-probe-recursos.md) |
| **M03 · Managed Runtime** | Contratos Bionic/Linux requeridos pelo runtime e conjunto coerente de artefatos | DEX Probe roda o bytecode original, primeiro com ART interpretado. Comparar saída, resultado, status, exceções e falhas de resolução. Expandir casos de aritmética, classes, inicialização estática, objetos, arrays, strings e memória por capacidade. Registrar os bloqueios antes de avaliar outra estratégia. | [Artefatos](../../tasks/022-artefatos-art.md) · [DEX interpretado](../../tasks/023-dex-interpretado.md) · [Alternativas](../../tasks/024-alternativas-art.md) |
| **M04 · JNI Integration** | DEX interpretado e ABI nativa | JNI Probe começa com Java chamando uma função C da biblioteca Android original. Comparar argumentos, retorno, registro/resolução e referências locais e globais. Exercitar exceção, callback e threads nas fixtures que precisarem desses caminhos. | [JNI](../../tasks/025-jni-minimo.md) |
| **M05 · Android Application Lifecycle** | DEX e contratos de JNI e serviços efetivamente usados pelo APK | Activity Probe resolve pacote, recursos e Activity do manifesto, inicializa Application/Context, entrega Intent e executa callbacks do app. Provar Binder quando o serviço exigir. Comparar ordem de eventos e finalizar a sessão em modo headless. | [Inventário](../../tasks/020-inventario-apk.md) · [Activity Probe](../../tasks/027-fixture-activity.md) · [Inventário de contratos](../../tasks/028-inventario-framework.md) · [Binder](../../tasks/029-binder-transacao.md) · [Sessão](../../tasks/030-inicializacao-sessao.md) · [installd](../../tasks/121-installd-rust.md) · [lmkd](../../tasks/122-lmkd-rust.md) · [HAL de bateria](../../tasks/124-hal-bateria-rust.md) · [IVold](../../tasks/126-vold-rust.md) · [INetd](../../tasks/127-netd-rust.md) · [Keystore2](../../tasks/128-keystore-locksettings.md) · [Activity headless](../../tasks/031-activity-headless.md) |
| **M06 · Graphical Application** | M05 aprovado, baseline preservada e contratos por capacidade do ADR 072 | Visual Probe exibe Activities Android com texto, contador, edição e layouts reais. A saída vem do app Android e passa pelo contrato de superfícies e composição. Um clique altera o contador, o novo frame aparece e fechar a janela desacopla seu consumidor e a última saída libera recursos comuns. Verificar foco, redimensionamento e execução simultânea do mesmo APK e de APKs distintos, com falhas e fechamento independentes. | [Superfície](../../tasks/032-superficie-2d-macos.md) · [Buffers](../../tasks/036-buffers-compartilhados.md) · [Entrada e foco](../../tasks/033-entrada-e-foco.md) · [Visual Probe](../../tasks/069-fixture-visual-probe.md) · [Isolamento](../../tasks/039-identidade-e-isolamento-ipc.md) |
| **M07 · Instalação e navegação local** | M06 e controles de admissão | Instalar, distinguir admissão de execução, abrir, calcular, navegar e voltar. Medir abertura e resposta a gestos. Preparar Flutter Probe release após estabilização nativa. Exigir também [Perfect em pelo menos 14 aplicativos distintos via QuickCore](coortes-pos-m06.md#m07--instalação-e-navegação-local). | [AET-172](../../tasks/172-navegacao-local.md) · [AET-045](../../tasks/045-expansao-apks-proprios.md) · [AET-062](../../tasks/062-admissao-apks-terceiros.md) · [AET-070](../../tasks/070-compatibilidade-apps-reais.md) · [AET-118](../../tasks/118-android-native-stabilization.md) · [AET-154](../../tasks/154-catalogo-de-compatibilidade.md) · [AET-137](../../tasks/137-gestos.md) · [AET-142](../../tasks/142-janelas.md) · [AET-152](../../tasks/152-latencia-de-interacao.md) · [AET-072](../../tasks/072-especificacao-aet.md) · [AET-073](../../tasks/073-assinatura-apk.md) · [AET-074](../../tasks/074-instalacao-aet.md) · [AET-082](../../tasks/082-ambientes-de-execucao.md) · [AET-083](../../tasks/083-politica-de-modos.md) · [AET-076](../../tasks/076-execucao-instalada.md) · [AET-163](../../tasks/163-contrato-instalacoes.md) · [AET-078](../../tasks/078-abertura-aet.md) · [AET-079](../../tasks/079-launcher-macos.md) · [AET-050](../../tasks/050-flutter-apk-release.md) · [AET-043](../../tasks/043-bench-sessao.md) · [AET-133](../../tasks/133-correlacao-counter.md) · [AET-135](../../tasks/135-cliente.md) · [AET-148](../../tasks/148-sessao-rust.md) · [AET-149](../../tasks/149-confinamento-hospedado.md) · [AET-171](../../tasks/171-volume-apos-reinicio.md) · [AET-182](../../tasks/182-configuracoes-android.md) · [AET-183](../../tasks/183-apps-flutter.md) · [AET-185](../../tasks/185-notificacoes-macos.md), [AET-186](../../tasks/186-pasta-essentials.md) |
| **M07.5 · Ecossistema Google** | M07 encerrado | Levantar e planejar antes de implementar: aplicativos do Google, Google Play e Play Protect. Sem falsificar certificação ou integridade. | [AET-187](../../tasks/187-ecossistema-google.md) |
| **M08 · Áudio e reprodução** | M07 e capacidades do fluxo | Reproduzir, pausar, recuperar foco e liberar áudio. Comparar custo ocioso e workers. | [AET-173](../../tasks/173-reproducao-audio.md) · [AET-056](../../tasks/056-audio-dispositivos.md) · [AET-153](../../tasks/153-mediaplayer-system-server.md) · [AET-136](../../tasks/136-workers.md) · [AET-143](../../tasks/143-quadros.md) · [AET-140](../../tasks/140-servicos.md) |
| **M09 · Arquivos e documentos** | M08 e capacidades do fluxo | Abrir, editar e revogar documentos. Verificar atualização sem perda de dados e reuso de leituras. | [AET-174](../../tasks/174-documentos-grants.md) · [AET-075](../../tasks/075-atualizacao-aet.md) · [AET-077](../../tasks/077-tipos-e-instalador-macos.md) · [AET-080](../../tasks/080-exportacao-importacao-aet.md) · [AET-141](../../tasks/141-reuso.md) · [AET-071](../../tasks/071-reuso-analise-apk.md) · [AET-138](../../tasks/138-wal.md) · [AET-139](../../tasks/139-chaves.md) |
| **M10 · Edição e produtividade** | M09 e capacidades do fluxo | Preservar texto, seleção e estado. Medir digitação e reabertura com e sem cache. | [AET-175](../../tasks/175-edicao-local.md) · [AET-044](../../tasks/044-ativacao-e-cache.md) · [AET-155](../../tasks/155-latencia-continua.md) · [AET-046](../../tasks/046-logs-reset-e-estados.md) · [AET-160](../../tasks/160-modelo-administrativo.md) · [AET-161](../../tasks/161-aether-studio.md) · [AET-162](../../tasks/162-evolucao-tui.md) · [AET-164](../../tasks/164-contrato-sessoes.md) · [AET-132](../../tasks/132-caminho-run.md) · [AET-134](../../tasks/134-prontidao.md) |
| **M11 · Conectividade e catálogos** | M10 e capacidades do fluxo | Navegar em catálogo, testar indisponibilidade e isolamento de conexões. Medir serviços ativados. | [AET-176](../../tasks/176-catalogos-rede.md) · [AET-144](../../tasks/144-compartilhamento.md) · [AET-165](../../tasks/165-contrato-gates.md) · [AET-147](../../tasks/147-painel.md) · [AET-150](../../tasks/150-camada-linux.md) · [AET-151](../../tasks/151-leitura-antecipada-classpath.md) |
| **M12 · Gráficos, vídeo e Flutter** | M11 e capacidades do fluxo | Apresentar Flutter release e comparar quadros, consumo de memória e transporte de buffers. | [AET-177](../../tasks/177-graficos-video.md) · [AET-145](../../tasks/145-transporte.md) · [AET-146](../../tasks/146-escala.md) · [AET-166](../../tasks/166-contrato-benchmarks.md) · [AET-119](../../tasks/119-substituicao-seletiva-componentes.md) · [AET-170](../../tasks/170-configuracao-de-compatibilidade.md) |
| **M13 · Captura e sensores** | M12 e capacidades do fluxo | Autorizar, recusar e revogar captura. Medir retirada e manter diagnóstico por sessão. | [AET-178](../../tasks/178-captura-sensores.md) · [AET-084](../../tasks/084-inventario-adb-flutter.md) · [AET-047](../../tasks/047-descoberta-adb.md) · [AET-085](../../tasks/085-comandos-de-shell.md) · [AET-048](../../tasks/048-instalacao-adb.md) · [AET-049](../../tasks/049-logcat-e-portas.md) · [AET-156](../../tasks/156-binder-jni-canonico.md) |
| **M14 · Mapas e localização** | M13 e capacidades do fluxo | Verificar localização ausente, concedida e revogada. Medir custo de atualização e instrumentação. | [AET-179](../../tasks/179-localizacao-mapas.md) · [AET-086](../../tasks/086-deploy-incremental.md) · [AET-051](../../tasks/051-flutter-debug.md) · [AET-087](../../tasks/087-ides.md) · [AET-157](../../tasks/157-qualidade-arquitetural.md) |
| **M15 · Comunicação e segundo plano** | M14 e capacidades do fluxo | Validar notificações, suspensão e cancelamento. Medir memória e energia em repouso. | [AET-180](../../tasks/180-segundo-plano.md) · [AET-054](../../tasks/054-perfis-e-automacao.md) · [AET-089](../../tasks/089-testes-flutter-e-ci.md) · [AET-088](../../tasks/088-bench-ciclo-dev.md) · [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md) · [AET-168](../../tasks/168-auditoria-servicos-system-server.md) |
| **M16 · Web e integração final** | M15 e capacidades do fluxo | Distinguir links, abas e conteúdo incorporado. Revalidar os fluxos acumulados nos três regimes, CLI e Studio. | [AET-181](../../tasks/181-web-integracao.md) · [AET-167](../../tasks/167-distribuicao-studio.md) · [AET-129](../../tasks/129-substituicoes-apos-m06.md) · [AET-116](../../tasks/116-coordenacao-otimizacoes.md) · [AET-130](../../tasks/130-consolidacao-qgk.md) · [AET-169](../../tasks/169-quickcore-autoridade.md) |

### Android Native Compatibility & Stabilization

A [AET-118](../../tasks/118-android-native-stabilization.md) começa após o M06 e acompanha as coortes. Cada expansão requer admissão pelo perfil aplicável.

### Substituição seletiva de componentes internos

Destino definido pelo [ADR 085](../decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado) (19/12/2026). O QuickCore é a autoridade do ambiente hospedado, e a produção final executa os aplicativos sem o SystemServer original, que fica como referência diferencial. A [AET-169](../../tasks/169-quickcore-autoridade.md) coordena a migração por operação. As substituições abaixo passam a ser etapas desse destino.

O M06 reutiliza controle upstream e autoridade Rust existente conforme o [mapa de contratos](../research/home-window-manager.md). AET-032, 036, 033 e 039 implementam as garantias do ADR 072 antes de usar cada capacidade. A retirada estrutural do WMS fica na AET-119.

AET-030 e AET-031 preservam o [ciclo do APK e os controles](../../tasks/evidencias/030-qgk.md) e corrigem acoplamentos com prova diferencial. AET-043 mede provisionamento, frio, reabertura e saída do último consumidor. AET-125 usa essa referência para estruturar ativação e liberação. AET-044 e AET-129 são experimentos condicionais posteriores. AET-119 usa os resultados gráficos para validar a transferência de autoridade após o M06. AET-116 retoma a coordenação do runner e ART no mesmo intervalo conforme o custo atribuído pela AET-043.

AET-118 abre os cenários do M06, AET-043 fixa a referência gráfica e AET-116 atribui causas. AET-125 decompõe o SystemServer e mede o compartilhamento dentro de um ambiente. AET-119 transfere autoridade por contrato em paralelo. Avaliar retenção na AET-044 e demais substituições na AET-129 por hipótese. AET-130 integra os recortes antes da repetição final da AET-118. No M06, exigir desde já a saída independente de cada execução.

### Ordem de entrega do M02

A AET-012 integra os contratos provados abaixo. Cada tarefa conserva sua própria referência e seus critérios, independentemente da última syscall que o linker atingiu.

| Ordem | Tarefa | Evidência exigida para fechar |
| --- | --- | --- |
| 1 | AET-067 · Descritores | Abertura e resolução por identidade e acesso, metadados, cursor, fechamento, isolamento do namespace e consumo pelo mmap. |
| 2 | AET-015 · Memória | Proteções efetivas da imagem no bootstrap, selamento de RELRO, dados R/RW, arquivo privado em endereço fixo e compartilhado. A execução de um ELF mapeado exige admissão do código e seus contratos de TLS, SVC e x18. |
| 3 | AET-016 · Threads | Identidade estável de duas threads, futex de espera e wake, erros, timeout e limpeza no término de uma thread. |
| 4 | AET-067 · Recursos | Completar os recursos consumidos pelo linker, com retorno, errno, concorrência, temporização ou ordenação quando exigidas e negação fora do perfil. |
| 4 | AET-017 · Sinais | Entrega, máscara, contexto, retorno e relato de falha sem handler pelo supervisor. |
| 4 | AET-091 · x18 | Fixture SCS e controle, execução diferencial e gate por preservação comprovada ou recusa. Se houver modo customizado, validar sinais, custo da fronteira e perfil do runner. |
| 5 | AET-012 · Bootstrap | A mesma fixture usa o linker e a libc originais e retorna 40 no Mac e na referência. Contar sítios TLS e medir carga e execução em TLV e na ponte de referência durante o bootstrap inteiro. |

O M02 encerrou no perfil de 16 KiB com retorno 40 da fixture dinâmica nos dois ambientes e com os contratos do System Probe verificados. As contagens de TLS, os limites de sinais e o gate SCS estão registrados no relatório de fechamento. [AET-012](../../tasks/012-bionic-e-linker.md#resultado-do-m02) · [Diferencial](../../tests/differential/resultados/m02-bootstrap-android15-16k.json)

A validação de proteção e execução no linker depende também da entrega de sinais e do gate de x18. Use as provas isoladas para integrar memória antes desse ponto e mantenha visível o critério de execução real da AET-015.


### Ordem de entrega do M03

O controle de namespaces usa a AET-012. O diagnóstico reaproveita a AET-020. Os artefatos fixados pela AET-022 alimentam o trace da AET-018 e a execução da AET-023. A APEX recompilada com a arena da AET-024 constrói o heap alto no runner macOS convencional. A visão de ProcFS e a criação de threads via Bionic passaram no diferencial. O primeiro DEX no Mac equivale à referência em retorno, exceção e saída. O ProcFS de memória passou na fixture nativa. A nova APEX, com a correção de origem do bitmap de objetos grandes, executou no Mac. Raízes, barreiras, GC móvel com heap verificado e recuperação equivalem ao Android, e coleta e desempenho gerenciado foram medidos. A rota provisionada de heap baixo é opcional. A AET-023 compara a execução de DEX real no Mac e no Android de referência. A AET-024 concluiu, com a decisão consolidada no ADR 015. O M03 foi fechado após o diferencial com o mesmo DEX para resolução de classe e de método, com exceções e status equivalentes. [Namespaces](../../tasks/013-namespaces-linker.md) · [Diagnóstico](../../tasks/021-diagnostico-doctor.md) · [AET-023](../../tasks/023-dex-interpretado.md) · [AET-024](../../tasks/024-alternativas-art.md)

As [interfaces administrativas](../architecture/interfaces.md) (AET-160 a AET-167) e o [instalador público](../../tasks/184-instalador-publico.md) (AET-184) formam uma trilha independente e seguem o marco de cada entrega.

Gestão de aplicativos e ferramentas avançam nos marcos que as consomem. Os critérios de M00 a M06 permanecem vigentes.

A [prova separada de JIT](../../tasks/026-jit-memoria-executavel.md) deve verificar publicação, execução em outra thread e invalidação de código conforme o perfil de assinatura e W^X do macOS. A [AET-092](../../tasks/092-publicacao-codigo-hardened-runtime.md) mediu os mecanismos do host sob Hardened Runtime e propôs `MAP_JIT` com `allow-jit` como primeira candidata. A [AET-093](../../tasks/093-publicacao-jit-experimental.md) implementou essa candidata atrás de um recurso experimental desligado por padrão: os contratos funcionais, inclusive o bootstrap Bionic, passaram, mas a validação de segurança do W^X por thread contra código não confiável ficou inconclusiva e o recurso não foi promovido. A [AET-103](../../tasks/103-publicacao-codigo-arm64.md) acrescentou resultados sintéticos de publicação sob AVD/HVF; não ativou o JIT do ART nem fecha os critérios da AET-026. M03 pode ser demonstrado com interpretação. A [integração de ferramentas](../research/ferramentas-android.md) segue como etapa posterior ao Flutter Probe em release.

A AET-025 validou carga pelo namespace isolado do carregador de classes, símbolos JNI presentes e ausente, referências e callback com a mesma fixture no Aether e no Android. [AET-025](../../tasks/025-jni-minimo.md)

## Critério para fechar um marco

Satisfazer os critérios do marco com evidência reproduzível, executar testes relevantes e regressões anteriores e registrar os contratos demonstrados, limitações e riscos conhecidos. Marcar claramente stubs, operações ausentes e testes condicionais. Um caso fora do recorte não herda a aprovação de outro. Ao fechar, atualizar o quadro, a [matriz](../compatibility/matriz.md), os [riscos](../research/registro.md) quando necessário e o [README](../../README.md) na mesma entrega.

## Prioridades que acompanham os marcos

| Momento | Critério adicional |
| --- | --- |
| Primeira prova ELF | Diagnosticar arquivo inválido, ABI errada, alinhamento incompatível e encerramento anormal. Registrar o retorno da fixture de referência e condições de execução. |
| Linking, runtime e serviços | Exercitar um contrato por vez em provas diferenciais. Comparar ART original e alternativas conforme os bloqueios observados. Registrar causa e etapa de cada falha. |
| Antes de APKs de terceiros | Validar isolamento de recursos e identidade no host com testes positivos e negativos, incluindo concorrência entre sessões e limpeza após falha. |
| Primeira Activity estável | Medir startup, CPU ociosa, memória e frame time. Usar a referência para decidir se lazy initialization, cache ou compartilhamento trazem ganho sem comprometer isolamento. |
| Desenvolvimento Android | Começar por CLI, logs, reset e testes repetíveis. Depois provar descoberta ADB, instalação, lançamento e depuração autorizada. Hot reload e DevTools exigem uma prova Flutter em debug. |

[Diagnóstico, conformance e metas](../engineering/validacao.md) · [Integração com ferramentas Android](../research/ferramentas-android.md)

## Depois do fluxo pela CLI

Expandir compatibilidade por operação demonstrada e registrar falhas reproduzíveis, custo e controles negativos por aplicativo.

[Campanha hospedada de 15 dez.](../../tasks/evidencias/119-ab.md) · O ensaio com janela mínima pertence à coleta do M05. Cada operação gráfica exige geração e revogação ordenada no M06.

[Identidade por ambiente](../research/identidade-ambiente.md) · No M05, AET-030, 031 e 128 separam identidade do ambiente, elegibilidade por pacote e armazenamento da prontidão gráfica. Preservar a referência e verificar revogação antes de transferir autoridade. AET-119 consolida a transferência depois do M06.

O [lote do M05](../../tasks/evidencias/030-lote.md) validou a recuperação de armazenamento. Preservar a independência da HOME.


## Ferramentas de validação independentes do M05

O [executor](../engineering/engenharia.md#terminal-do-vs-code) já oferece aether test, watch por seleção, repetição das falhas e painel de terminal. Evoluções abertas incluem filtros por subsistema, tarefa e marco, seleção persistente de falhas entre processos, histórico de regressões, exportação HTML e JUnit XML e integração ao VS Code Test Explorer.
