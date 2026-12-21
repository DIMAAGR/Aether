# G12.4 · Vínculo do processo

Etapa C, macOS 27 ARM64, Android 15 r1. [BindApplication](../../../src/subsystems/android/activity/bind.rs) e [ActivityAuthority](../../../src/subsystems/android/activity/authority.rs). Captura local de referência em tests/fixtures/quickcore/r1-counter-captures-g9.txt, mensagem 2.

## Serviços e fontes

Sobre `4367da77`, 19/12. ActivityManagerService.java 2870–2918 forma o mapa comum com até 21 entradas, somente quando a consulta retorna um serviço. Na captura do Counter há 20. O ausente é vibrator. O serviço vibrator_manager tem outro contrato. A lista do r1 para processos isolados é menor. O perfil implementado no G9 admite apenas o processo comum do usuário 0. Recusar os demais antes de observar a morte do Binder.

Algumas ofertas de G10.3 como jobscheduler entram no mapa sem despacho de operação. A composição deve fornecer referências autorizadas e retidas até a entrega. Projetar os handles visíveis por nome, sem lookup no codec, sem tomar a presença de um nome como autorização para iniciar seu dono. Omitir ausentes, recusar duplicata ou handle zero no conjunto comum. A ordem em fio segue o hash Java de ArrayMap e preserva a ordem do r1 em empate.

AMS 4790–4794 envia a região de fontes se disponível. A presença, o objeto FD e a região saem da mesma opção. Validar o descritor com a mesma regra de leitura do transporte Binder antes de registrar o observador. Na transferência, a autoridade solta sua referência ao mapa. Na recusa anterior ao vínculo a referência permanece no plano. O teste usa uma região de leitura real, sem conteúdo tipográfico. O fornecedor da região, a retenção dos handles e a entrega operacional ainda dependem da composição. Em D comparar os nomes e offsets por regime, os efeitos de oferta ausente e a liberação após morte.

`cargo test --release --features keystore --lib` em `223013.whTlyEXk`, 574 aprovados e seis ignorados, inclusive a comparação da imagem já executada à parte em G12.3. A reescrita aplica a máscara G9 de campos dinâmicos. Clippy release all-targets com e sem keystore em `222959.OcFVeB3n` e `223007.6k2B0ocS`, rustfmt dos arquivos tocados em `223051.Rh0gXQcY`, todos com saída zero.

## Configurações iniciais

G12.4b sobre `f441aaf1`. A [autoridade de configurações](../../../src/subsystems/android/settings/core_settings.rs) projeta os valores iniciais nas chaves de CoreSettingsObserver. Lê Global de seu próprio Store e toma emprestadas as vistas Secure, System e DeviceConfig efetiva. A cópia contém os valores observáveis, sem handles de acesso às tabelas. O codec de vínculo mantém o tipo do bundle e grava strings em UTF-16. Nenhuma permissão de leitura do app mudou.

Fontes android-15.0.0_r1, SHA-256 abreviado. Em frameworks/base, services/core/java/com/android/server/am/CoreSettingsObserver.java `84fd2fdd0706501a` linhas 79–212 e 265–325, core/java/android/provider/Settings.java `4820bf3f6e7599bb`, widget/WidgetFlags.java `ea3260cd170fdf4a`, text/TextFlags.java `22a8f1412b404330`. Em packages/modules/ConfigInfrastructure, framework/java/android/provider/DeviceConfig.java `6531240b708d02e8` para tipos e padrões.

AAPT2 e dexdump 36.1.0 em `223208.dcBMceos`. No framework-res.apk `3e20b77d0299136c`, o inteiro 0x010e004b vale 1. Em framework.jar `f3a7bca4fadf18b9` os seis getters de com.android.text.flags.FeatureFlagsImpl citados por TextFlags devolvem true. A fixture fornece esses sete padrões e os dois valores Secure vistos no Counter (long_press_timeout e multi_press_timeout). O produto em execução ainda deve fornecer seus próprios padrões. Os demais valores partem dos padrões r1 de WidgetFlags e TextFlags. A configuração efetiva pode substituí-los. A mensagem 2 reconstruída com as 20 entradas coincide com a captura sob a máscara G9.

Limites da implementação. O recorte é a cópia inicial para sessão imutável. A composição ainda deve garantir precedência de overrides, consistência das tabelas e geração. Sem ouvir atualizações em tempo real. Recusar float fora do recorte decimal finito, inclusive hexadecimais aceitos em Java, e inteiro não representado, sem devolver resposta parcial. Dados inválidos em DeviceConfig podem ter fallback no Android fora desse recorte. Em D comparar variações de produto, ausência, sobreposição e saída do processo.

`cargo test --release --features keystore --lib` em `224134.0UILGPq6` e `224237.afS9YvfH`, 577 aprovados e seis ignorados. Clippy sem keystore detectou dependência indevida no codec (`224129.qRCa01yl`). Mantido o tipo no vínculo, Clippy com e sem keystore e rustfmt dos arquivos tocados passaram (`224220.sDmNREEJ`, `224231.H1KbDsiJ`, `224314.aOum7p8I`).

## Geometria do display

G12.4c sobre `bf12d73d`. [Display lógico](../../../src/subsystems/android/display/fullscreen.rs), Android 15 r1 DisplayContent 2445–2467, 2571–2600 e 2644, Configuration 419–484 e CompatibilityInfo 702–734. A sessão fornece campos não geométricos e sequências. Tela cheia retangular sem decoração, orientação nativa. Com esse contrato, girar os eixos conserva a menor dimensão. dp arredondado, eixos legados truncados e menor largura de compatibilidade arredondada a partir de px. Escala do cliente aplicada depois aos frames pelo caminho existente. O override completo também é o merged nesta configuração.

Inspeção `224409.eqd1aH2g`, mensagens 2, 22 e 61. Referência do Counter 1080×2400 a 420 dpi, 411×914 dp, legado 319×710 e menor largura legada 320. O teste de janela deriva a configuração com o perfil do laboratório sem ler a resposta para montar o pedido. Controles com densidades e orientação distintas, direção RTL, limiares de tamanho e recusa de configuração obsoleta antes de criar camada e canal. `cargo test --release --features keystore --lib` em `224619.Bq0Lfue8`, 580 aprovados, seis ignorados. Clippy release com e sem keystore e rustfmt dos arquivos tocados aprovados em `224603.8CtUGh8z`, `224612.95AL5nF6` e `224657.th6kaXFH`. Faltam integração e validação com escalas distintas na etapa D.

## Atividade inicial

G12.4d sobre ef705ad5, 19/12/2026. O leitor do manifesto retém atributos só do launcher direto e inequívoco com filtro simples. Candidatos fora do recorte continuam no inventário. O dono de pacotes compõe ActivityInfo com o ApplicationInfo do vínculo. A autoridade de atividades aplica computeTaskAffinity na cópia de lançamento. O perfil de memória determina o limite de recentes. Sem leitura de serviço, fallback ou atribuição de autorização por estes campos.

Android 15 r1 em frameworks/base, SHA-256 abreviado. ParsedActivityUtils.java 129–181, 474–482, 539 e 652 (228779d62e8a6739), PackageInfoUtils.java 568 (f7faaa743733f0b6), ActivityTaskManager.java getDefaultAppRecentsLimitStatic (6bbf064f7be75059) e ActivityRecord.java 2253 (84266fe352c189be). Inspeção temporária local 230319.r6GuWs1r da captura G9. O ApplicationInfo do lançamento coincide com o do bind. A afinidade da atividade inclui o UID. Não copiar valores da captura para a implementação.

Primeira compilação 230510.LT4pV9eZ falhou por caminho de módulo. Após ajustar junto a settings_provider, comparação integral de ActivityInfo 230534.gPXm7qIL passou. Rustfmt dirigido 230612.m5wwXsZX. Biblioteca 230613.7EMjozlq com 585 aprovados e seis ignorados, incluindo alias, ambiguidade, filhos não modelados, atributos duplicados, exportação, memória reduzida e identidade divergente. Verificar em D a transação produzida no início real e a recusa sem processo em caso de identidade divergente.

Clippy release em todos os alvos com e sem keystore passou, 230654.LbsrN0Ry e 230702.xLLm6sYd.

## Intent visual

G12.4e sobre 86084d54. InstallActivityProbe.java 254–255 e o cliente nativo em binder/host_service/launch enviam MAIN/LAUNCHER explícito com NEW_TASK e NEW_DOCUMENT. ActivityStarter.java r1 (3e064bfc370c826e) 1712, 2507–2517 e 3071–3111 ajusta os bits antes de entregar. No perfil standard, os modos none e intoExisting conservam o pedido, always acrescenta MULTIPLE_TASK e never retira NEW_DOCUMENT. O Intent entregue em #22 tem 0x18080000. A autorização de despacho continua separada. Nenhuma resolução implícita, consulta ou concessão de URI.

Conferir antes do watch que a identidade da aplicação no lançamento e o componente explícito concordam com o vínculo. Na etapa D trocar UID, classe e pacote e verificar ausência de observação, serviço ou dados entregues à thread. Reversão local sem alteração do cliente de referência.

Rustfmt dirigido 230834.Rb3UPDDK, biblioteca 230835.6OPljtrJ com 587 aprovados e seis ignorados, Clippy com e sem keystore 230925.gsaLukJ8 e 230939.Bm1NImp1. Comparação do Intent inteiro e controles unitários dos quatro modos e da identidade passaram.

## Transação inicial

G12.4f sobre 6b0ae00c. ActivityTaskSupervisor.java r1 931–939 (6a7487644a6ccc79) entrega o processo ainda em CACHED_EMPTY, identidade do registro, configurações, informações de janela e origem filtrada por ActivityRecord.java 10538–10545. No perfil visual com uma janela no dispositivo padrão, a autoridade monta o item com o Intent e ActivityInfo derivados e só atribui os próprios nós ao agendar. A composição ainda deve decidir a visibilidade do shell. Testes cobrem origem oculta e pacote divergente.

A reprodução da conversa G9 agora fornece à autoridade o lançamento gerado, preservando a comparação das respostas e envios completos, bytes com referências Binder mascaradas e offsets. Permanecem entradas de laboratório o vínculo, a identidade efêmera do registro, sequência, visibilidade e perfil da tela. Rustfmt dirigido 231026.l6dj2vK6, biblioteca 231026.XYI8UjvQ com 588 aprovados e seis ignorados e Clippy com e sem keystore 231115.ueQwIOmO e 231124.CaxqJWJ4. Em D verificar os nós, o processo e a origem na sessão real.

## Mudanças de compatibilidade

G12.4g sobre c48804c0, em conjunto com [AET-170](../../170-configuracao-de-compatibilidade.md). Referência android-15.0.0_r1 em frameworks/base. CompatConfig.java (65a0d469cbed93dc) 139–186 ordena os IDs e seleciona logging pelo SDK do app. CompatibilityChangeInfo.java (d1aeb488f79a562d) normaliza after para since +1 sobre o limite inferior. CompatChange.java (88d14a5c7122fbbd) 238–258 limita a habilitação ao menor SDK entre app e plataforma. Sem overrides de pacote no perfil.

O leitor usa o XML de SystemConfig, os nove pinos da AET-170 e os inventários autenticados dos módulos ativos de role_apex. Lê os arquivos necessários sem clonar árvores ou iniciar serviços. O permission fornece o décimo XML, o tethering do produto atual continua sem XML (AET-170 1b). Dez arquivos, 289 IDs distintos. No vínculo, disabled e loggable seguem juntos até a escrita. Falta compor o vínculo real.

Inspeção independente com ElementTree 231246.Lk7m4zdP. Em 20261219-215726-discover-g10, authority.stderr de discover-00, a única sequência distinta de --disabled-compat-changes tinha 67 IDs. O SHA-256 da lista decimal separada por vírgulas, sem quebra final, é c5383001f5251532220b34a5e5b15b4304db605203a33fa41deb6cb14702dcbd. A reconstrução sem o XML ART coincide. O novo perfil inclui também 166236554. Para alvos 35 e 36 são 68 desativadas. Respectivamente 44 e zero loggable. Os totais novos são projeções locais. Em D recolher os dois vetores efetivamente entregues e o pedido ao zygote no mesmo perfil.

Rustfmt dirigido 231411.BLDRvpO4. Biblioteca 231411.ufhBBud0, 590 aprovados e sete ignorados. O teste local dependente dos arquivos fixados passou à parte em 231455.ClFcxvsC com cargo test --release --features keystore --lib compatibility_matches_the_pinned_profile -- --ignored.

Clippy com e sem keystore aprovado em 231456.SuTRCwOl e 231507.zbXNDEwz.

## Densidade do dispositivo

G12.4i sobre 12287a84. CompatModePackages.java r1 473–482 e 518–543 (d1005f88462ed29e) resolve a escala pelas mudanças do pacote. CompatibilityInfo.java 150–163 e 235–306 (56772a3e6bf08174) usa a densidade estável do dispositivo na inversão. DisplayMetrics.java 94, 265, 286, 295 e 506–512 (37bbe9758a14e9fc) obtém o valor de qemu.sf.lcd_density, depois ro.sf.lcd_density e por último DENSITY_DEFAULT. A densidade do display lógico é outra entrada.

O primeiro teste (232402.J4jw6dnb) calculou 467 ao usar os 420 dpi lógicos, contra 178 na captura. Rustfmt 232402.irwodWYP e Clippy 232444.QtaomW72 e 232454.CpU5fyua passaram naquela revisão. Corrigida a origem da entrada sem alterar a referência. Com a densidade padrão de 160 como hipótese da fixture e fator 0,9, os seis campos coincidem. A origem efetiva das propriedades deve ser conferida na sessão. O caso sem escala mantém a densidade recebida, inclusive no controle com 240. As 13 razões de escala são compartilhadas com a cena. O perfil não aceita TV, provedor de escala, modo legado ou transformação direta sem suporte no compositor. Faltam a ligação às propriedades e a verificação de entrega na etapa D.

Revisão corrigida. Rustfmt 232522.CyNBiZQB, biblioteca 594 aprovados e oito ignorados em 232522.BSIzmpUl, Clippy com e sem keystore 232606.D7vWc9rr e 232615.RKSnJ5dk.

## Mapa de fontes no broker (G12.4j)

O broker restringe a região de fontes do vínculo hospedado ao mesmo par de autoridade e app admitido usado pela geração. A chamada exige IApplicationThread, código 5, oneway e nome do processo destinatário. O controle usa o vínculo reconstituído da captura e troca remetente, destinatário, direção, operação e flags. Mantidos os filtros de tipo, aceitação de arquivos e fd use. A origem do mapa real na sessão segue pendente.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (615 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 001540.9HbKZw4z, 001540.uNI5YeSS, 001619.6ku3R8TG e 001628.lkdCcJqO. Saídas zero. Sem boot ou aceite.

## Precedência de DeviceConfig (G12.4k)

As 18 chaves de DeviceConfig do vínculo consultam apenas o override local correspondente antes do valor base e da conversão. Android 15 r1 DeviceConfig.java 1033–1036, 1114–1142 e 1302–1304 e Settings.java 20678–20685. O namespace device_config_overrides usa namespace:nome como chave. Nulo mantém a base, vazio a substitui. Local sem base, namespace vizinho, chave desconhecida e valor inválido têm controles próprios. Nenhuma criação de região ou abertura de serviço.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (619 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 002403.2sZcQOJz, 002403.Heho3rP5, 002443.fYwjEkmB e 002453.mzm595a6. Saídas zero. Sem boot ou aceite.

## Estrutura ABX de SettingsState (G12.4l)

O leitor de configurações aceita a seção opcional namespaceHashes após settings sem importar linhas dessa seção. SettingsState.java r1 f83b53273ea74240cba6554175b57d0daa515a1f980fb9d5b2accb10678f4cba, linhas 1379–1393, 1536–1539 e 1656–1659. A política de raízes dos pacotes permaneceu estrita. O controle cobre metadados vazios ou com namespaceHash, segunda seção repetida, truncamento e tentativa de inserir setting. Inspeção avulsa somente leitura com os dois módulos Rust e Store::read nas tabelas Global, Secure e System dos quatro volumes de target/differential/installed-* (002627.7jQI8sji e 002628.togU2xl2). As 12 leituras passaram sem registrar valores. Arquivo config ausente nos quatro volumes. Primeiro Clippy com keystore 002647.trQPPwnK passou e sem keystore 002656.nNb6p8H8 saiu 101 por named_records sem consumidor. Restrita a fachada a testes e keystore e repetidos rustfmt e ambos os Clippy.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (620 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 002607.EdGfMOGU e 002722.KLxvGWaS (formatação), 002607.5cgckj5d, 002722.ZsbEXXZv e 002730.n1TBsrvy. Saídas zero. Sem boot ou aceite.

## Leitor admitido e índice sob demanda (G12.4m)

A autoridade usa o UID exato, SDK e indicador testOnly do ApplicationInfo do pacote comum instalado. O perfil recusa app de sistema ou assinado pela plataforma. O pacote e a admissão de settings compartilham o intervalo de 10000 a 19999. Outro UID, usuário, faixa isolada e identidade de sistema foram recusados. A cópia de coreSettings não constrói o índice das 575 chaves nem a geração. A consulta sujeita à política constrói o índice uma vez. A série anterior à unificação do intervalo também passou (002858.MBFBuksi, 002858.Vd6fjhgS, 002937.EYP6uXLW e 002946.puvriv0i).

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (621 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 002957.AuF46ITU, 002957.m1JXlDYT, 003037.jv6bliT6 e 003046.sWYDyaJl. Saídas zero. Sem boot ou aceite.

## Fontes pré-instaladas do worker visual (G12.4o)

O plano visual sem atualizações de fontes usa o caminho r1 de fontes pré-instaladas no app e não importa handles ou FD da referência. Android 15 r1 ActivityManagerService.java 4790–4794 e 4850, ActivityThread.java 7286–7292 (3a6995ab5f30c750), Typeface.java 92, 1361–1382 e 1545–1551 (204c6bc4f56f8cbb), SystemFonts.java 56–63 e 339–348 (cf6309b19b193baa). Sem FontManagerInternal a referência admite mapa nulo. O worker visual já publica as 208 entradas de font-assets.lock em tests/differential/m03.rs 1106–1127 e 2955–2961. A captura Counter usa FD e segue coberta separadamente. A chamada de attach no modelo visual chega a Attached sem descritor, com marcador nulo antes dos relógios. Recusados PID e sequência inválidos, handles herdados, SDK, launcher e autoridade divergentes. Limite da hipótese de implementação em C. Typeface.getSystemFontMapSharedMemory (185–189) exige região em outros consumidores. Não presumir esse contrato, fontes atualizadas ou equivalência de renderização. Confrontar famílias, métricas, pixels e erros em D. Rever a opção se houver divergência e medir a reconstrução no app em G.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (623 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 003507.5ouqFzD1, 003507.q8Hxaccb, 003547.IF1fHC1Q e 003557.uATQpaV3. Saídas zero. Sem boot ou aceite.

## Processo e controlador do adaptador (G12.4p)

O comando do worker visual recebe os canais após conferir o caminho do APK e montar o perfil de confinamento. A criação e coleta do filho permanecem únicas em Worker e Running. Apenas ManagedWorker retém o canal de controle do adaptador e transfere stdin. Mantidas a prova dos dados CE e DE, a confirmação do instalador e a ordem de recebimento de Binder e EGL. Um filho local /bin/sleep exercita P seguido de T e o status real de SIGTERM. Outro controle verifica a prova de drenagem sem construir o canal do adaptador. Não foi aberta via de lançamento sem admissão. Em D conferir R interativo e os dois regimes que usam o adaptador.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (624 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 003805.x2KPY0cQ, 003805.1264b5vz, 003847.cpbSyaRS e 003856.2GvrRPkr. Saídas zero. Sem boot ou aceite.

## Vínculo do processo visual (G12.4q)

O plano de vínculo e lançamento usa o mesmo display e perfil e consome uma única preparação do processo vivo, conferindo aplicação e sequência antes de criar o filho. ProcessList.java r1 (f4ed9143138c6ef1, 1844–1845 e 2153), ProcessRecord.java (18ee0ea2575a7b74, 452–458) e ActivityManagerService.java (4851–4852) orientam uptime e elapsed. O host amostra Monotonic e BootTime como os relógios 1 e 7 do convidado. Controles locais com /bin/sleep variam geometria e verificam identidade, saída prematura e destruição. A composição com o supervisor e a admissão CE/DE continua pendente na G12.2.

A primeira versão (004016.aKZMoS1f, 004016.oU6hXHBp, 004058.8il1KZGs e 004108.XkcopOhN, 625/8 e verificações verdes) ainda permitia reutilizar o filho. Após tornar a preparação consumível, 004148.uAogzBQ1, 004229.251UT41M e 004238.n1732clm passaram, mas 004148.NSDe6mY8 saiu 101 (624/8 e uma falha). G12.4q1 · monitor_releases_its_pipe observou WouldBlock. O controle 004321.wfIAJOTE reproduziu retenção transitória do escritor CLOEXEC entre fork e exec e EOF posterior. A causa daquela ocorrência permanece hipótese. Apenas o teste agora exige WouldBlock com escritor vivo, hangup em até dois segundos e EOF real após o finalizador.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (625 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 004331.uWdtxPFS, 004332.aAuyHgFF, 004411.LLbZUkAj e 004420.5AI6E1ne. Saídas zero. Sem boot ou aceite.

## Preferências de fonte da sessão (G12.4r)

O perfil de vínculo obtém escala e peso de fonte das mesmas tabelas da sessão que produzem o Bundle, sem adicionar essas chaves ao Bundle. Settings.java r1 (4820bf3f6e7599bb, 4014–4015, 4605–4647, 5012, 5022 e 8746) usa System.font_scale se não negativo, inclusive zero. Na ausência ou valor negativo, consultar System.device_font_scale apenas com configurableFontScaleDefault e usar 1 na ausência. Secure.font_weight_adjustment usa 0 na ausência ou falha de conversão ASCII. Decimal finito e inteiro ASCII são o recorte do leitor, formatos não modelados recusam a projeção. A mesma prova de framework.jar fornece as duas flags de [G10.3f](operacoes-g10.md). Os campos são aplicados antes dos layouts e substituem os valores anteriores na configuração. A CLI prepara os dados no código-fonte. Integração do lançamento e comparação em D pendentes.

Rascunho 005240.1zg2JwYC, 005240.2kIfhh9M, 005322.dYFFDFcG e 005332.s3txpDx4. A edição automática seguinte não encontrou o trecho e repetiu o mesmo estado em 005348.3cBpN6SJ, 005348.dXld37nn, 005350.VwV7nd21 e 005350.H4TBag2K. Ambos com 629/8 e Clippy sem keystore 101 por campo system_terms_enabled sem leitura nos testes dessa variante. Adicionados controles para ambos os estados da flag.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (629 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 005404.XrVFWhAc, 005405.dfJcIdFe, 005446.j11C5dLx e 005457.KKbYtaTk. Saídas zero. Sem boot ou aceite.

## Permissões no endpoint de atividades (G12.2a)

A operação 257 de activity consulta diretamente a autoridade de permissões G7 da sessão, usando o UID autenticado pelo transporte como chamador e o UID do pedido como alvo. Removido o callback alocado que recebia apenas permissão, alvo e dispositivo. Uma consulta não suportada retorna exceção explícita e não expõe o diagnóstico interno com nome de pacote. A permissão nula recebe a negativa de G7. ActivityManagerService.java r1 (e713ead4798bf56e, 6177–6198 e 6241–6247) distingue o PID do próprio SystemServer e negativas por processo. O perfil admitido não tem esse PID convidado nem negativas específicas de processo. Nunca comparar o PID do pedido com o do supervisor macOS.

As quatro operações 257 da conversa G9 agora passam pela instalação local do Counter em G7. Controle sintético verifica concessão, negativa, permissão nula, visibilidade entre apps, UID ausente e dispositivo virtual. A primeira versão (050539.4ga4pn9P, 050539.KBzkvnZF, 050615.RMy31Y04 e 050622.wloDAbMf, 631/8) repassava o diagnóstico interno. A versão final também verifica a mensagem pública. A entrega pelo supervisor e a validação com o registro de plataforma da imagem em D continuam pendentes.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (631 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 050632.0sSWlXG7, 050632.dbWG7naq, 050708.bulBN3Y3 e 050715.X8KWC4Jw. Saídas zero. Sem boot ou aceite.

## Atendimento visual e controle de encerramento (G12.2b)

O plano visual leva o mesmo dono de permissões do vínculo até o atendimento, com conferência de UID e pacote. Start::serve_visual consome um plano com janela preparada, registra activity e activity_task, arma a drenagem, espera a publicação do compositor e só entrega FinishRequest após publicar window. O canal e os handles pertencem ao atendimento até saída ou falha. A sessão ainda precisa iniciar este caminho e associar o pedido ao ciclo do worker. Prova positiva e equivalência em D.

Primeira versão 050852.VRmDVTNQ, 050852.0XNisydk, 050928.rGnkIim2 e 050936.28KHgOgC. Formatação e Clippy verdes, 631 aprovados e uma falha, saída 101. Reprodução isolada 050954.pWGKxYUg confirmou EINVAL. Diagnóstico Rust 051003.9LVnfA4O sobre UnixStream::pair no macOS mostrou que soltar o peer antes da chamada pode falhar já em peer_addr. Controle final fecha só a escrita da contraparte, confirma o PID enviado e exige UnexpectedEof. Prazos nulos e plano ausente falham sem emitir bytes. Nenhum dos casos entrega prontidão, e a confirmação do compositor perde seu destinatário.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (632 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 051030.Hck8uEd2, 051030.lOuCsgOz, 051105.VjB2shb5 e 051113.DlYgbCnz. Saídas zero. Sem boot ou aceite.

## Produto visual sem adaptador (G12.2c)

O perfil visual hospedado usa SessionProduct::Visual sem canal ActivityLaunch quando aplicativo, autoridade e projeção ativa do display correspondem. A seleção antecede a abertura das áreas e a atualização das propriedades. Revalidar no broker antes do consumo. Recusar outro app, concorrência com SystemServer ou compositor externo, outros consumidores gráficos, dono incoerente, canal de propriedades do SystemServer ou papel de atividade, plano ausente e revogação. A autorização real de display pela política permanece no broker. A entrada do adaptador conserva o produto anterior.

Primeira versão de teste em 051232.pVB9BEkc (formatação), 051232.U0JqwgiU, 051240.tY665Ptc e 051247.W1SVO6WR. As três compilações saíram 101 por E0502 e E0506 no empréstimo da fixture pela closure. Anotada a referência com escopo de chamada. Formatação final de Binder, mantida no trecho Linux a formatação verificada no primeiro controle e preservadas duas asserções anteriores de outra seção. O supervisor ainda precisa fornecer a topologia real.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (633 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 051301.FhxRSIDo, 051301.93iU6Imd, 051335.DZNXau3M e 051342.HMrZ6R25. Saídas zero. Sem boot ou aceite.

## Perfil lógico do produto (G12.4s)

O display lógico e os limites de entrada do adaptador partem de um perfil comum de largura, altura e densidade do Core. O broker usa visual_configuration e o adaptador lê o perfil sob demanda. snapshot_geometry preserva os parâmetros explícitos, inclusive apenas um eixo. Os controles usam também outra orientação e densidade e recusam configurações truncadas ou fora dos limites. A densidade do dispositivo para CompatibilityInfo continua independente. [AET-170](../170/geometria.md) preserva as referências de laboratório. O checkout e o executável precisam corresponder após mudança do perfil. O binário distribuído permanece no perfil original. Verificação local visual_identity_test.py 17/17 em 051553.o2w6t2eI. Rustfmt restrito a display.rs.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (634 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 051553.DgmT6LoZ, 051558.af3pJAsc, 051633.SLHroy9T e 051642.wJIaQIu2. Saídas zero. Sem boot ou aceite.

## Densidade estável da imagem (G12.4t)

A projeção de compatibilidade do aplicativo instalado lê a densidade estável da origem do snapshot do app e mantém a densidade lógica independente. Inspeção 051828.hkTAgmiG com PropertyInfo, find_property e value sobre aet-029/property-snapshot e os três snapshots de cada sessão de 20261219-160644-capture-g9 e 20261219-220232-discover-g10-script. Nenhuma das sete árvores publica as áreas de qemu.sf.lcd_density ou ro.sf.lcd_density. snapshot::create troca apenas áreas de prontidão e serial no perfil do app. Reavaliar se o perfil passar a publicar essas áreas.

DisplayMetrics.java r1 506–512, android_os_SystemProperties.cpp (cd9f6960541f63f7) 96–104 e libbase parseint.h (34fef602ce7bdb19) 106–134. Consultar qemu primeiro, depois ro só se necessário, depois DENSITY_DEFAULT 160. Área ausente ou inteiro não reconhecido permite o padrão. Erros de abertura distintos de ausência, tamanho incorreto e leitura persistentemente instável impedem a projeção. Reuso da conversão de inteiros do serviço de propriedades, com limites assinados de 32 bits. O teste separado de imagem em 052139.kfCFZ4ti passou com 160 na configuração atual e reproduziu o modelo G9 de 178 com as mudanças antigas. Mantida a densidade do display de 420 no controle separado. Nenhuma conclusão sobre execução real.

Primeiro controle 051938.VUCF8dnU, 051938.3c8RIjej (636/8), 052013.cI9mMDXp, 052020.zPLL83J9 (Clippy sem keystore 101 por get_int sem consumidor nessa variante) e 052026.oQZQfD5u (imagem aprovada). A leitura numérica é compilada junto ao consumidor. Verificação de formatação de service.rs na primeira passagem, preservada a formatação anterior do teste de desligamento.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (636 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 052043.m0gxjEwp, 052043.CY2dSlIl, 052124.AX1buS7h e 052133.rzGqKu0n. Saídas zero. Sem boot ou aceite.

## Entrada e modo de interface do produto (G12.4u)

O modelo recompõe os campos de entrada, cor e modo da interface da captura G9 com o perfil visual sem periféricos físicos, HDR ou gama ampla. PhoneWindowManager.java r1 (e78d47476295fcae, 2926–2930 e 3197–3217) considera IME não vazio para keyboardHidden. DisplayContent.java 2491–2503 e 2565–2568 orienta a projeção. UiModeManagerService.java (d0b78b957cb8a2e0, 494–500, 601, 627–631, 1712–1775 e 2076–2095) consulta ui_night_mode após user_setup_complete. A inspeção 070708.KGoD9gIE com aapt2 36.1.0 no framework-res.apk (3e20b77d0299136c) confirma config_defaultUiModeType e config_defaultNightMode iguais a 1. Perfil sem dock. Modo automático ou personalizado sem resultado efetivo permanece pendente.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (638 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 070809.s2DuyvnR, 070809.VLwyqIak, 070845.PkAunGuH e 070852.4gchIWln. Saídas zero. Sem boot ou aceite.

## Idioma e direção do layout (G12.4v)

A configuração visual usa system_locales do usuário e debug.force_rtl da autoridade Global sem expor essas chaves no bundle. Android 15 r1 Settings.java 4623–4635, ActivityTaskManagerService.java 928–950, Configuration.java 2358–2362, TextUtils.java 2164–2170 e LocaleList.forLanguageTags distinguem ausência de valor vazio, direção pelo primeiro idioma e ordem sem repetições. A representação conserva a vírgula final quando o último item é duplicado, conforme o construtor de LocaleList. Aceitamos o caminho rápido de ULocale.java 1857–1897 (9a26c3fb6ffc686a) para idiomas canônicos com região opcional de duas letras. Extensões, scripts e resolução por likely subtags seguem pendentes com recusa explícita. Sem escrita no volume. System.java 1164–1183 (2e6beed122da807e) e Locale.java 1085–1120 (97c0ca7b6455dd22) orientam a herança em VM sem opções de idioma. A captura G9 coincide com en-US.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (640 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 073332.SyloVBvt, 073332.ID9HHOmU, 073414.gtHKLPeR e 073423.LtiKGrVm. Saídas zero. Sem boot ou aceite.

## Configuração inicial da sessão visual (G12.4w)

A sessão visual constrói a configuração do vínculo e do lançamento a partir do perfil e das tabelas, sem receber uma Configuration integral. Perfil inicial sem SIM ou atualização de assets. Android 15 r1 Configuration.java 1590, ActivityTaskManagerService.java 1038–1040 e 1061–1063 e ActivityRecord.java 8637–8638 sustentam sequências positivas independentes. O controle negativo recusa zero global e sequência de atividade negativa. Na reconstrução, as sequências e a identidade efêmera ainda vêm de G9 para igualdade de campos. O teste compara global do vínculo, global e override do lançamento e alterna display.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (640 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 073458.914Mxnvp, 073458.GsITwJmP, 073539.pWDu5T2J e 073548.oMvs1JAP. Saídas zero. Sem boot ou aceite.

## Memória reduzida por consumidor (G12.4x)

O launcher consulta ro.config.low_ram e só usa debug.force_low_ram se a primeira não resolver positivamente e ro.debuggable valer 1. Android 15 r1 ActivityManager.java 1256–1257 e 1673–1675, RoSystemProperties.java 48–49 e Build.java 1504–1505. O leitor da densidade resolve a mesma área de propriedades, propaga falhas e compartilha ParseBool com lmkd, preservando a precedência daquele consumidor. O teste do perfil fixado 073720.t1ILDJFd passou separadamente e confirmou low RAM inativo e 160 dpi. O efeito sobre maxRecents ainda aguarda composição e diferencial.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (641 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 073709.yIqlYzam, 073709.mMFzEgRH, 073737.hTbr6jOz e 073743.itEyuPp4. Saídas zero. Sem boot ou aceite.

## Visibilidade da origem no registro do lançamento (G12.4y)

A projeção da origem Shell reutiliza o registro do pacote e a tabela de restrições já lidos do volume, sem nova consulta Binder ou leitura do disco. No Android 15 r1 ActivityRecord.java 10538–10545 filtra o referrer e AppsFilterBase.java 415–426 dispensa filtragem para o AppId de núcleo. PackageManagerService.java 2047, Settings.java de pm 2387–2406, 2825–2829 e 3213 e a inspeção ABX 073757.KHHOeq8P em 20261219-160644-capture-g9 confirmam a identidade android.uid.shell, sharedUserId e userId 2000 e o caminho /system/priv-app/Shell. O recorte conservador omite a origem sem identidade coerente ou com restrições fora do perfil. Essa projeção não autoriza o chamador. Controles de UID divergente, caminho, ausência, ocultação, instalação e instant app.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (642 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 073908.6BxBttET, 073908.obpTQxdi, 073934.M2LXpQes e 073940.z3x3iB9E. Saídas zero. Sem boot ou aceite.

## Admissão direta de armazenamento (G12.2d)

O APK fixado permanece aberto até o plano e a admissão direta exige o testemunho privado de installd além das identidades e rótulos de CE e DE. InstalledCode mantém arquivo, aplicativo e versão. Managed continua exigindo a prova do adaptador. O caminho direto verifica dono, nome do APK, versão e diretórios antes e após o consumo único de APP1, sem simular uma requisição da Zygote. O UID de APP1 vem do mesmo principal Binder. O teste usa um emissor local e cobre EOF prematuro, inode, proprietário, rótulo e APK alterados. A emissão real e a conexão ao processo continuam pendentes.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (644 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 074916.C93sC4vT, 074917.wWHNwmmL, 074952.ThRUMU4q e 075000.IO61QOe7. Saídas zero. Sem boot ou aceite.

## Identidade antes da criação do processo (G12.2e)

A mesma verificação de identidade protege a preparação instalada, a fronteira anterior ao spawn e a construção da autoridade com PID real. Start verifica UID, pacote, componente, SDK, exportação, habilitação, serviço de configurações e permissões antes do processo. O teste usa comando que falharia ao criar o filho e exige PermissionDenied prévio para UID, SDK, exportação, Intent, provedor ou autoridade divergentes. O primeiro Clippy 075142.B7oGgENq exigiu remover a expectativa de código morto em InitialActivity. Mantidos os controles de processo efêmero, PID vivo, sequência e morte. A admissão de pacote continua condicionada ao catálogo e ao código fixado.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (644 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 075908.aKE8dyuF, 075119.0phxDjic, 075908.In6NM4ZH e 075914.yhScW0qN. Saídas zero. Sem boot ou aceite.

## Plano direto e aquisição dos canais (G12.2f)

O plano instalado mantém código, autoridade de atividade e reserva de volume juntos até o início do worker. DirectLaunch prepara a imagem do aplicativo e solicita os endpoints Binder e EGL somente dentro da admissão com testemunho. InstalledCode confere novamente APK, dono e diretórios após a preparação antes de liberar o comando. Controles locais verificam EOF dos canais descartados, mudanças tardias no APK e em CE, falta de diretórios e erro do emissor. Clippy 080030.VHS74uHN apontou falta de uso do início direto em testes. Acrescentada prova com reserva e ausência de CE e DE. Nenhum worker Android iniciado. O supervisor ainda precisa publicar a capacidade de janela sem depender de PID anterior à admissão de dados.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (644 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 080122.CIStS8oU, 080122.Z6GAWt0v, 080144.ECMmUvZ4 e 080149.EiUPM2KH. Saídas zero. Sem boot ou aceite.

## Liberação após publicação (G12.2g)

O processo visual direto aplica o confinamento e aguarda um byte no pipe privado antes de carregar a imagem, o linker ou o convidado. A duração de confinamento exclui a espera. A autoridade só libera o filho após publicar os serviços e entregar a capacidade de saída. A recusa fecha o pipe e a guarda coleta o filho. Controles com /bin/cat, recusa, EOF, comando inválido e preservação do próximo byte. O adaptador gerenciado continua com o protocolo anterior.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (648 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 081442.fpJp72l5, 081442.imLuHOl0, 081506.khIJlNmz e 081511.QlOAiED4. Saídas zero. Sem boot ou aceite.

## Inspeção de dados instalados sem reconciliação (G12.2h)

O installd pode verificar as duas raízes existentes por descritor sem chamar createAppData. Revisão da hipótese anterior. Android 15 r1 AppDataHelper.java 222–242 e Installer.java 230–281 (SHA-256 bede0bbcd59eaa56815d23bff94dd44d699571edaf21cee76580ab136e05f908 e eaca2e029af76361f13246087f1e552226937d3f4001ecef67b366c3c3257678) compõem seinfo com o sufixo do usuário e desativam migração. Mesmo assim, create_locked no dono local reconcilia caches e pode remover diretórios de SDK quando flags=3. A operação de abertura do catálogo para usuário 0 verifica UID e GID do principal, modo pelo SDK, contexto pela imagem e acesso getattr e search na política. Sem inspeção de conteúdo. Fixture privada cobre dados ausentes, acesso negado, identidades divergentes sem reparo e preservação dos dois diretórios de SDK. A prova privada, IVold e o vínculo do supervisor continuam necessários.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (649 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 081721.9eMVbjFm, 081721.nNtbcGEw, 081748.Ww1JmNXY e 081754.oTl3qp4i. Saídas zero. Sem boot ou aceite.

## Comprovante de abertura sob demanda (G12.2i)

A abertura instalada usa OPN1 após ICE1 e um pedido O no canal privado, separado do APP1 de criação. O installd observa o socket no atendimento Binder e só consulta as raízes após o pedido. O plano verifica o proprietário e os rótulos antes de pedir e confere o volume, UID, SDK, inodes, pacote e EOF. Controles recusam troca de operação, cancelamento, dados ausentes, identidade divergente e repetição. O supervisor ainda deve garantir a ordem de IVold. Primeira rodada 081909.j7mam6cg teve EINVAL ao armar o prazo do teste depois de fechar o par e Clippy 081934.MyS2Vd6i e 081939.SBnNZKIl apontou literal de byte. Prazo movido antes do fechamento e byte comparado diretamente. Formatação restrita aos módulos Rust do runtime, preservada a quebra anterior fora do trecho de m03.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (650 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 081954.cBPgtfOo, 081955.QkN881G7, 082028.nvUjiOfW e 082038.9kAQm04X. Saídas zero. Sem boot ou aceite.

## Produtor ligado à reserva instalada (G12.2j)

A reserva possui o canal de installd e recusa a segunda emissão. A composição confere a identidade do ambiente, o código e o display antes de entregar uma duplicata do diretório data já fixado pelo Lease. O worker rejeita coincidência numérica entre Binder, diretório e testemunho e verifica o conteúdo efetivo de seapp contra o mesmo digest do caminho gerenciado. ICE1 precede a preparação do armazenamento e o pedido de OPN1. Testes de comando sem execução, volume divergente, queda do produtor, duplicação e display revogado. A verificação de formatação abrange os módulos do runtime. m03 preserva a quebra anterior fora do trecho editado.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (650 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 082208.2yO5hrAt, 082208.UdCKwqgy, 082234.yPmoq3ek e 082239.22d9VdUe. Saídas zero. Sem boot ou aceite.

## Escopo da preparação de armazenamento interno (G12.2k)

O broker valida os quatro pedidos de IVold para CE interno pelo nó primário antes da política Binder. Apenas HostedActivity para Vold, synchronous ACCEPT_FDS com CLEAR_BUF, sem arquivo ou região. Os bytes e offsets devem coincidir com a projeção do listener privado, reset, onUserAdded(0,0,-1) ou prepareUserStorage(null,0,2). IVold.aidl r1 SHA-256 b6496461a9f402c76410b1426e17c6a35e5e421465cd8053ef00c55a4eddef11 linhas 25–34 e 100, AET-126. Controles de cada byte, direção, método, nó, flags e descritor. A restrição geral de pares permanece. Em 082427.pqjNYSxH houve WouldBlock no controle de abertura direta. O teste agora exige EOF em até dois segundos pois um fork concorrente pode postergar o fechamento. Em 082513.KcwhwTkc falhou apenas thread_cpu_reports_the_running_caller na janela de 20 ms. Repetição isolada 082552.FyjeAHgM aprovada sem mudança desse teste. Causa não demonstrada.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (652 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 082513.0VSwJR8R, 082553.QZrYQezL, 082535.DyUiPZnD e 082540.F9A8TWdt. Saídas zero. Sem boot ou aceite.

## Confirmação de armazenamento por sessão (G12.2l)

A preparação de CE usa o mesmo endpoint antes da publicação e exige quatro respostas vazias de sucesso e sinal privado único. O novo modo internal-ce informa registro pelo canal específico antes de receber pedidos. O cliente mantém a referência a vold pelas quatro chamadas, pede limpeza dos buffers e libera cada slot. O canal vinculado à geração permanece aberto após o preparo. Os testes cobrem status, tamanho, objetos, sinal adiantado ou repetido, registro ausente, reset, preparação e revogação. O sinal não prova autenticação do usuário. O contrato anterior verified-ce permanece. Sem ligar a CLI. Formatação dos módulos do runtime.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (654 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 082710.cSHEqzcH, 082710.fHQQ8HNU, 082733.hJfq7J9E e 082738.tKTL4du6. Saídas zero. Sem boot ou aceite.

## Concessão de CE e endpoint únicos (G12.2m)

A mesma conexão que mantém o listener de IVold publica os nomes da atividade após a preparação e permanece até a confirmação da drenagem. Abertura instalada exige ICE1, registro e preparação CE, OPN1 e só então canais do convidado. Revalidações antes da projeção, entrega de canais, criação do filho, publicação e prontidão. A perda da concessão invalida a saída ordenada. Os controles de EOF e ausência de CE ou DE são separados. Primeira rodada 082931.oXKhDOv6, 082932.KVXpk2Ap, 083000.1ayBNbfP e 083043.yrq1sfqt aprovada, repetida com controles ampliados. A composição do processo vold e a interrupção da espera ainda estão pendentes.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (654 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 083639.vbihsWXd, 083639.OwMRbE0J, 083757.0NgzKDhV e 083807.8zXFjm8g. Saídas zero. Sem boot ou aceite.

## Revogação de CE na espera da atividade (G12.2n)

O encerramento do canal de CE ou qualquer byte extra rejeita a espera da atividade mesmo com sinal simultâneo do broker ou do display. O poll existente agrega o descritor emprestado sem thread ou temporizador adicional. O comando nativo de vold valida o inventário de diretório compartilhado com o adaptador e só recebe Binder e confirmação interna. Teste de comando e retenção com diretório privado, metadados e propriedade incompatível, sem lançamento. Conectar os filhos à abertura continua pendente.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (655 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 083913.bNY5Xgsi, 083913.k3Uh1Q5f, 083955.Yc1KRgEu e 084004.KVptytxA. Saídas zero. Sem boot ou aceite.

## Ciclo de vida dos dois filhos de armazenamento (G12.2o)

A abertura reservada aciona installd para confirmar o layout e só então prepara vold. A cessão dos canais ao app exige confirmação de abertura, saída supervisionada de installd e retenção de vold até o fim da atividade. O guarda de cada processo coleta o filho nas falhas. O teste usa dois filhos locais, recusa uma segunda liberação e rejeita morte prematura. Atribuição de chamadas e hipótese de duração em [G10.3g](operacoes-g10.md). Falta a ligação do domínio privado, sem lançamento da CLI.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (656 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 084127.ILfI7lyS, 084127.4ISXu0gX, 084204.Qbts5jQd e 084212.PmBcSaEe. Saídas zero. Sem boot ou aceite.

## Prontidão do registro no domínio direto (G12.2p)

A publicação autorizada de servicemanager.ready acorda os consumidores da sessão uma vez. O compositor hospedado deixou de consultar a cada 10 ms e ainda confirma display e looper ativos antes do registro. A perda do gerente revoga a concessão do display. O adaptador mantém a condição anterior. Teste com pares privados e protocolo de propriedade cobre fechamento antes do comando, valor inválido, negativa e sucesso com dois receptores. Formatação conferida antes de restaurar duas quebras preexistentes de testes alheios em linux/mod.rs.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (657 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 084453.ZKZB7xxo, 084453.j6pR1153, 084529.j1NQ01qP e 084537.DIpuitFT. Saídas zero. Sem boot ou aceite.

## Domínio Binder de uma reserva visual (G12.2q)

A reserva ativa determina a identidade de atividade e app nos seis canais privados, com notificação e propriedades exclusivas do servicemanager. O teste verifica os pares e quatro descritores distintos, rejeita painel sem reserva e confirma que áreas ausentes impedem até o início do avaliador. O domínio reutiliza o perfil visual e o avaliador de política, sem SystemServer, artd ou canal gerenciado. Clippy inicial 084920.4mxGuIsm sinalizou campos ainda sem consumidor e comentário de segurança deslocado. Expectativa temporária de código morto delimitada até a conexão e comentário junto ao bloco.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (658 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 085116.B4HuuLFq, 085116.rnKwECIU, 085155.ASeZUoeI e 085207.HEVkZesW. Saídas zero. Sem boot ou aceite.

## Supervisão do registro privado (G12.2r)

A operação recebe os canais da própria reserva após publicação autorizada do registro e confirmação de que o filho continua vivo. O cliente consome os descritores antes do join do broker, inclusive na falha de spawn. A retirada ordenada exige SIGTERM do filho ainda vivo. Testes locais com sleep e true cobrem silêncio, desconexão, saída antes do consumo e retirada normal. Faltam acoplar o consumidor visual e provar a sequência integrada.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (659 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 085244.BZPfak8F, 085244.Ece3sfUJ, 085323.aJ6RM8UV e 085331.LaGDIS3F. Saídas zero. Sem boot ou aceite.

## Registro do alocador no consumo visual (G12.2s)

A abertura direta inicia o alocador do produtor visual depois da inspeção de armazenamento e exige confirmação privada após registro VINTF. O comando de referência continua aceitando o único canal. O novo modo exige descritores distintos, G seguido de EOF e filho vivo. RunningActivity retém o filho até a retirada do produtor. Ver [G10.3h](operacoes-g10.md) para contagens e limite de aquisição. Teste inicial 085501.MrOSFks9 e isolado 085603.mYBd4KYT reprovaram marcador válido. Controle local 085619.3eLdcllF com socketpair e SO_RCVTIMEO mostrou EINVAL depois do fechamento do par, mesmo com G legível. Configurar o prazo antes do spawn resolve a corrida. Controles incluem EOF vazio, marcador estranho e duplicado. Rustfmt também normalizou duas quebras ou espaços em m03.rs.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (660 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 085613.aPh4LuPZ, 085614.1xvtgFmr, 085652.wixjJJfA e 085701.B3fU8m8S. Saídas zero. Sem boot ou aceite.

## Aquisição EGL por demanda da atividade (G12.2t)

A reserva vincula display, preview opcional, domínio privado e ciclo da atividade à mesma abertura. O canal EGL só é criado durante a aquisição de canais pelo produtor admitido. A leitura MSG_PEEK preserva D para angle_display e recusa outro início. EOF dispensa SDK, hashes e processo. Com demanda, verificar os dois hashes usados em tools/android_session/session.py, manter ambiente vazio e exigir saída normal após o produtor. SDK local e checkout permanecem bases confiáveis como no adaptador, sem garantia contra substituição externa entre verificação e dlopen. Testes locais cobrem desistência, byte inválido e protocolo preservado. Sem execução do provedor nem ligação à CLI nesta etapa.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (662 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 085837.GLtL8gcy, 085838.yqRNfOY8, 085918.1H42PcyY e 085926.XXMGxmf2. Saídas zero. Sem boot ou aceite.

## Arquivos privados da sessão instalada (G12.2u)

A sessão direta prepara o snapshot privado, APEX verificados, identidade de boot, propriedades de build, inventário de montagem e somente a declaração VINTF do produtor gráfico. O gerenciamento de pacotes, o firewall de boot e as declarações health, keystore e stats da referência ficam fora. Readiness::new basta para a publicação autorizada do registro. As chaves de inicialização do SystemServer e o escritor genérico deixam de ser criados no caminho direto. O app mantém o recorte de propriedades sem default_prop. As verificações do avaliador e a autorização dinâmica do registro permanecem. O controle de imagem 090252.HwIlvYkx falhou ao limpar diretórios APEX somente leitura. A cópia privada residual foi removida após conferência. Reutilizado Scratch, o teste separado direct_files_match_consumers com --ignored passou em 090403.MyIj5Pbv, com as imagens locais, APK sintético, inspeção do vold, propagação de prontidão e escrita geral recusada. O controle do boot-id rejeita substituição.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (663 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 090325.697DJm8t, 090325.nUmpFEME, 090404.YRqPjMnj e 090412.CdPfphZw. Saídas zero. Sem boot ou aceite.

## Oferta local de display (G12.2w)

A sessão oferece display pela autoridade visual com o PID e UID do cliente e a geometria da reserva viva. O cache de bindApplication distingue nó local de handle delegado e preserva os bytes de referência mascarados. O callback é liberado no drain ou na notificação de morte. Testes cobrem identidade divergente, perda da reserva, nulidade, repetição e retirada. Ver G10.3i. Mudança no código posterior ao executável 64.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (676 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 093235.ZEa5btGj, 093235.hkYHkoud, 093316.DaD8uBOw e 093325.VJltdFZ7. Saídas zero. Sem boot ou aceite.

## PackageManager da instalação admitida (G12.2x)

A autoridade recebe o manifesto e o estado da instalação sob lease e oferece o nó local package ao mesmo PID e UID do display. O inventário de recursos só é criado no método 104. Sem inventário para 209 há recusa explícita. O método 145 deriva do papel do produto fixado. Ver G10.3j. Primeira compilação apontou uso depois da transferência (093657.bLdUdyKT, 093706.m2dliTnO e 093712.gRfGqZJW). A conferência de caminho precede a transferência. Teste separado installed_permission_profile_matches_counter_checks 093756.DPxI6kik com a imagem local, aprovado com e sem coletor prévio e com perfis de RAM distintos.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (677 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 093718.Dn87ylxu, 093718.tYlvSDdH, 093801.hBf5B0aG e 093809.8N70a2Fl. Saídas zero. Sem boot ou aceite.

## Papel SDK e propriedades dos pacotes (G12.2y)

A consulta ao inventário depende dos pins compilados e não inicia processo nem reabre APK. Primeiro uso nos métodos 145 e 209. AAPT2 36.1.0, inspeções 093759.OdpIHu1X e 093814.HmMhGHSd. Os 13 APKs fixados declaram um único serviço com a ação SDK sandbox no pacote com.android.sdksandbox e uma propriedade android.internal.PROPERTY_NO_APP_DATA_STORAGE. O teste de imagem repete a extração com o leitor AXML e confere os hashes (installed_permission_profile_matches_counter_checks 094236.j2WCR0a2, passou). Qualquer alteração das entradas invalida a projeção. Android 15 r1 PackageProperty.java 77–123 (621be097ee2d), PackageManagerService.java 5681–5699. Consulta nula recebe exceção. Propriedade conhecida ou componente do app com propriedades aguarda tratamento de visibilidade e valor. Só a ausência demonstrada permite lista vazia.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (678 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 094157.W92Bl8w1, 094157.zCnTVoOJ, 094237.ELReyv3k e 094245.vu6CIWDQ. Saídas zero. Sem boot ou aceite.

## Fachadas no endpoint visual (G12.2z)

A sessão oferece as cinco fachadas do G10.1 conforme Settings, associadas ao mesmo PID e UID do display. O manifesto distingue as ofertas da transferência de responsabilidades. A projeção de serviços comuns filtra voiceinteraction e a inscrição de IME retém um cliente somente até a morte ou o encerramento. Testes locais para configurações não padrão e retirada única. Ver G10.3k. Auditoria 094534.KRZAZBtc com --force-warn dead-code encontrou leitores diferenciais e o envio de TouchMode ainda sem consumidor no produto.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (679 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 094500.oFZxKRkv, 094501.7VZuKaYb, 094539.4SLGDLPi e 094608.pGZzqwAT. Saídas zero. Sem boot ou aceite.

## Leitores diferenciais fora do executável (G12.2aa)

Os codecs de configuração, Intent, transações, PackageInfo e seus tipos aninhados agora compilam seus leitores exclusivos de comparação apenas nos testes. Mantidos os leitores de produção, inclusive Rect. Retiradas as expectativas de módulo no produto com keystore. Sem keystore a entrada visual não existe. No produto restam duas pendências localizadas de integração, geração do caminho em G6.7 e evento TouchMode em G12.5. cargo check --release --features keystore --lib 094807.TI2ttwem saiu zero sem avisos. Inventário 094534.KRZAZBtc antes da separação.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (679 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 094708.PDNRhxrl, 094708.JNPZL09a, 094747.JYvJPutt e 094755.5Jp7FfC3. Saídas zero. Sem boot ou aceite.

## Observação privada do Binder direto (G12.2ab)

O domínio visual grava oferta, consulta e primeiro uso em authority.stderr somente com -l completo. AETHER_BINDER_COUNT=1 acrescenta totais por consumidor, destino, interface, código e direção após join. A sessão oferece um descritor exclusivo ao broker, sem alterar ambiente ou herdar captura de parcelas. Perda de escrita e estouro de chaves invalidam o relatório. Controles com socket para primeiro uso único, duas chamadas, ocultação de interface e argumento privados, fim único e ausência de contagem sem opção. Usar tests/differential/binder_count.py no lote D e comparar aos demais regimes. A8 permanece aberta. Rustfmt conferiu o recorte, mantida a formatação original de duas asserções alheias em linux/mod.rs.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (680 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 095023.E7RvKPLt, 095023.ShF0IxQr, 095102.UJSzkrjF e 095111.9BnstTnq. Saídas zero. Sem boot ou aceite.

## Cobertura das fontes do worker (G12.4ab)

20/12/2026 sobre `5fb9dc4d`. Inspeção de insumos do G12.4o. O processo visual recebe a sequência e o hash instalado, entra em activity-thread e seleciona ui_start. O publicador de ativos abre objetos de tamanho e digest fixados, somente leitura, e os expõe na árvore do convidado. O perfil do worker concede leitura desses objetos. A escolha de XML em SystemFonts.java 339–348 depende de newFontsFallbackXml. Auditamos os dois sem supor o valor da flag.

`python3 tasks/evidencias/169/fontes_g12.py` em Python 3.11.6 sobre o store local. As 208 entradas conferem. Cada XML referencia 204 arquivos ativos distintos, todos presentes. A inspeção bruta 095909.QGMnJ9vb encontrou uma referência ausente em fonts.xml 1585–1587, NotoColorEmojiLegacy.ttf. FontListParser.java r1 (SHA-256 f0591d46bcd158d35660c514f618bd012f4f7d777e5031116597801738289ed0) lê os filhos e descarta a família marcada ignore em 289–290. O controle 100000.5fno1hQQ separa essa ocorrência. O negativo 100000.rHC6lmVX recusa arquivo ausente também usado em família ativa. Sem alterar a imagem ou as verificações do worker. Em D verificar acesso sob isolamento, famílias, métricas e pixels nos três regimes. Nenhuma execução Android ou prova de equivalência.

## Leitura pública de DeviceConfig (G12.2ad)

O provedor atende o prefixo público e filtra overrides pelo namespace do app autorizado. O broker só permite transferir memória para a solicitação rastreada do par admitido. Controles cobrem mapa vazio, UTF-16, nulos, UID, prefixo, cauda e geração separada. Nas duas sessões manuais descritas em [G10.3o](operacoes-g10.md), preview.stdout registra seis e três apresentações, respectivamente, escala de backing 1 e primeiro drawable descartado. Faltam revogação limpa, recibo de resize e captura de pixels. Sem causa visual atribuída. Em D separar toque e resize sem toque e confrontar densidade, buffers e captura na mesma escala.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (691 passaram e nove ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 113148.bRxCCDBm, 113148.JLdeWWLa, 113213.0d5tj4wJ e 113219.RfTkJR1h. Saídas zero. Sem boot ou aceite.

## Vínculo e publicação do provedor privado (G12.2af)

O QuickCore envia o provedor privado único ao processo selecionado e exige AMS 31 antes de finishAttachApplication nesse perfil. IApplicationThread.aidl:85 e IActivityManager.aidl:209–210 do Android 15 r1, [fluxo em G10.3r](operacoes-g10.md). Binder restringe os objetos ao remetente antes da tradução. A autoridade verifica estado, PID, UID, contexto, thread anexada, posições e forma dos dois objetos, ProviderInfo integral e flags do holder. A referência privada permanece no processo e expira no transporte com a chamada. Nenhuma oferta externa ou registro global. Sem provedor a lista continua nula, inclusive no confronto byte a byte do Counter. Recusar perfis múltiplos ou sem modelo. Controle do vínculo e publicação com Recorder, incluindo reenvio, morte, troca de autoridade, identidade, ordem, objeto inválido e bytes excedentes. Em 124920.IJBeo1Tv e 124920.ePctEi7V, formatação e 701 testes aprovados. Clippy 124947.UtbMYPLk passou e 124953.xhHPnxkE sem keystore acusou o import fora da composição. Derivação limitada ao perfil e testes. Prova adicional 125050.EoTDcdsX, provider_query_from_installed_apk passou com o APK local. Confere ausência de metadados no vínculo e os três pares no pedido explícito. Sem execução do aplicativo ou comparação dos holders reais.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (701 passaram e onze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 125015.3YJ89rio, 125015.jVkjJxKe, 125040.Gr68tu7V e 125046.gkfVM6gO. Saídas zero. Sem boot ou aceite.

## Armazenamento externo ausente no cache de vínculo (G12.2ag)

A autoridade visual oferece mount no cache do processo, condicionado ao vínculo e à concessão CE viva. [G10.3v](operacoes-g10.md). Estado removed, perfil primário emulado sem montagem, idioma en-US, usuário 0, sem flags ou FOR_WRITE. Conferir no modelo os campos do Parcel, estado após revogação, identidade, SID, objetos e a recusa de mkdirs para o próprio caminho observado. Outros caminhos não recebem concessão. Nenhum registro global, thread, montagem ou diretório adicional. Em D comparar retorno e exceção do serviço.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (705 passaram e onze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 125902.y1M23OeJ, 125903.kRNmph59, 125929.h0TRGchq e 125934.KKoxgFDH. Saídas zero. Sem boot ou aceite.

## Segunda Activity da calculadora (G12.4ad)

20/12/2026 · Mac ARM64, build 68, Android 15, org.fossify.math SDK 36. Coleta de implementação com `python3 tasks/evidencias/169/capture_activity.py`, SystemServer, sem entrada. evidence-run 130122.730hlK8R (py_compile, 0) e 130122.Wy7CQIxK (coletor, 1). Lote fixado aet-169/20261220-160123-activity-reference, handoff, CLI 3, sessão 78765674 coletada. Preservar os dados locais. **Falhou** apesar de apresentar quadros. Em activity-probe.stderr, SecurityException de setThreadPriority no queued-work-looper. Em stderr.log, unexpected visual Activity lifecycle, incomplete Binder reply e leitura incompleta. A ordem dos erros não comprova causalidade. Sem aceite.

Leitura dos pedidos e respostas em authority.stderr, numerados a partir de 1 no recorte.

- 3–10 · attach, bind, IPM15 InitializationProvider (0x80), publish, finishAttach, lançamento e resume da Splash, topo e display.
- 11–14 · IPM14 j.E (0x280, ausente), IPM11 SplashActivity e SplashActivity.Green (0x100c0000 e 0x100c0280). IActivityTaskManager 1 antes do aviso de resume da Splash. Corpo de 312 bytes, objetos em 0 e 264, thread, pacote próprio, feature nula, Intent explícito para MainActivity sem extras, userHint -2, tipo nulo, token antigo, resultWho nulo, requestCode -1, flags 0, profiler e opções nulos. Retorno 0.
- 15–24 · perde topo e pausa (finished=false, userLeaving=true, dontReport=false, autoPiP=false). finishActivity do token antigo (0, sem dados, 0) retorna true. Resumed antigo, perda de topo, paused, lançamento e resume da nova, topo e display. IPM11 MainActivity com os mesmos dois conjuntos de flags.
- 25–32 · IStorageManager 30 duas vezes, /sdcard, 256, stub_primary removido. 35 mkdirs em files do pacote negado. Resumed nova, destroy antiga finished=true, destroyed antiga, idle nova. IPM35 LOAD_EMOJI_FONT vazio. 33–37 · pausa final com finished=true e userLeaving=false, destruição.

activity-probe.stdout contém a especialização ART antes dos quatro eventos esperados. session.py inclui a linha extra entre os eventos por prefixo. Separar o diagnóstico na origem e manter as comparações estritas.

## Activity privada do próprio pacote (G12.4ae)

IPM11 projeta uma Activity direta com nome e exported=false sem filhos no pacote do UID chamador. O inventário retém índices das declarações simples antes ou depois do launcher. A consulta exige classe única habilitada, mantém a afinidade e permissão da aplicação e não herda o tema do launcher. Teste sintético com duplicata, exportação, desativação e metadados. Teste isolado provider_query_from_installed_apk com o APK instalado de org.fossify.math, MainActivity, flags 0x100c0000 e 0x100c0280 e recusa de UID alheio (130735.FLScmyxy, passou). Falta lançar e comparar em D.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (706 passaram e onze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 130659.hmotNZ6T, 130659.gv12c9v0, 130725.NBau082n e 130731.90hFnybN. Saídas zero. Sem boot ou aceite.

## Substituição do token sem janela ativa (G12.4af)

O dono da janela aceita dois handles traduzidos do publicador original e exige o token vigente, PID, UID e contexto de sistema. Não transfere superfícies nem entrada. Recusa janela ativa, callback e reutilização. Fixa o novo antes de retirar o antigo. Controle de repetição, falha de aquisição, ausência de tabela de objetos e identidade alheia. A primeira compilação do teste encadeava duas escritas sem retorno (130919.t98D8aQf, 130924.MYpiGpp8 e 130929.1sZP3HNC, 101). Escritas separadas na repetição. O emissor em activity ainda está pendente.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (706 passaram e onze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 130932.kzL300sI, 130932.65GhivZ6, 130957.LZLEuyK6 e 131002.wB8NVjnG. Saídas zero. Sem boot ou aceite.

## Troca de Activity no mesmo processo, incluindo G12.4ah (G12.4ag)

A autoridade admite uma transição explícita antes do primeiro desenho e exige finishActivity da origem antes de activityPaused. A classe privada usa o mesmo UID e processo. Valida SID, PID, UID, thread Binder anexada, pacote, dois objetos traduzidos, token, formato do Intent e ausência de opções e resultados. Não aceita uma segunda troca. Quatro novos nós de identidade, referência do window já publicado e uma única sessão. O token inicial deixa de autorizar janela e só confirma a retirada da origem após resume da nova. Encerramento final depende de outro destroyed.

A primeira reprodução local encontrou flags 0 contra 0x80000 (131314.iD6AO8y2, 101). ActivityRecord.java r1, finishIfPossible, 3732–3739, propaga CLEAR_WHEN_TASK_RESET ao vizinho superior. O pedido vem sem flags. O teste passou após propagar somente esse bit no finish (131407.5Wpy86UR). Reforçada a comparação e mantido o vínculo direto com o endpoint publicado. AETHER_HANDOFF_REFERENCE aponta para authority.stderr da coleta G12.4ad, AETHER_LIST_APK para o APK instalado. Repetição isolada calculator_handoff_uses_original_requests_and_separate_tokens com --ignored (131451.W4yzOCXj, 1 passou). Reproduz 14, 16–19, 28 e 30 com tradução de objetos simulada. Compara pausa, topo, destruição, resume, Intent, referrer, estado e ActivityInfo com ApplicationInfo substituída pela da instalação local. Não compara ident, configuração ou entrega real. Negativos de alvo, SID, thread, UID, tabela de objetos, cauda, término ausente, repetição e token antigo. Em D validar a chamada Binder aninhada e a retirada real. A recusa da prioridade continua.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (707 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 131425.jdLBgVKx, 131425.NdqVj2AV, 131451.1ASwasZc e 131456.FXkcZh4X. Saídas zero. Sem boot ou aceite.

## G12.4ai · Referência após o desenho

20/12 · e71a9734, activity-probe.stderr 503–533, I1.b.onMenuItemClick PC 104. APK 7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed. Inspeção 185823.8mdOUmyp linhas 474–495 e 074229.ZPsUmC2Y linhas 280–282 sugerem UnitConverterPickerActivity privada. Prioridade de queued-work-looper na linha 422 é independente. Não inferir o segundo Intent em produção.

Com host ocioso e desbloqueado, compilar counter-audit em target/audit-169 e rodar python3 -B tasks/evidencias/169/capture_activity.py --picker. Coordenadas exclusivas do laboratório e hash RGBA do ícone de 20261219-220302-calculator-snapshot, c3c3fa0d, 2-start.png. Exigir correspondência, um toque interno, dois startActivity na ordem e respostas de sucesso. Em 220708 a apresentação foi revogada por bloqueio de tela. Leitura offline 191045.HieI6TJC confirma apenas MainActivity. Os lotes anteriores 220034, 220356 e 220449 falharam antes da janela, ver G11.12c e G11.13a. Controles do coletor 190222.28qhD1Xo, falha de sintaxe ao estender a fixture 191038.5jzjMQPX, corrigida, 4/4 em 191045.OWVkbzic. Próximo passo é comparar tokens e ordem real de callbacks.

## G12.4aj · Retenção das próximas coletas locais

20/12 · capture_activity.py e capture_click.py usam suite_store.destination no grupo aet-169. batch.run já coleta sessões terminais ao concluir. Removida segunda tentativa. Diagnóstico de clique e tentativa sem retorno completo entram na rotação global de dez lotes. O coletor fixa os insumos de teclado e Activity após verificar a sequência correspondente. Isso não aprova o caso, que continua sujeito ao ADR 084. Pastas históricas e referências de A0/G5/G9/G10 preservadas.

Mac ARM64, python3 -m unittest discover -s tasks/evidencias/169 -p test_capture_storage.py em ~/.local/share/aether-context-tools/logs/run-20261220-193641.Ozn7U2e0, 2/2 em raiz temporária, subprocesso simulado. Em tests/support com -p test_batch.py -k Storage, 193641.tTVoqO7l, 3/3. Sem interação real.

## G12.4ak · Retorno de parada do chamador

20/12 · A captura anterior omitia a operação 6. Inspeção frameworks/base android-15.0.0_r1 em core/java/android/app, IActivityClientController.aidl 41–58, servertransaction/StopActivityItem 37–48, ActivityThread 5754–5788 e servertransaction/PendingTransactionActions 135. A pausa tem resposta síncrona. A parada publica um callback assíncrono com estado potencialmente salvo. Em services/core/java/com/android/server/wm/ActivityClientController 239–268 o destinatário rejeita descritores no estado. A inspeção não confirma que a tela do seletor seja opaca.

Só --picker seleciona agora 6. Comparar resultTo da segunda chamada com os handles de 5 e 6 emitidos pelo mesmo processo. Aceitar a resposta de pausa intercalada e não exigir resposta da parada. Não interpretar o Bundle. Falta de parada exige inspeção de visibilidade e ordem antes de qualquer mudança de ciclo de vida. O log local permanece privado. Sem concessão no QuickCore.

Mac ARM64, python3 -B -m unittest discover -s tasks/evidencias/169 em ~/.local/share/aether-context-tools/logs/run-20261220-193918.Nc5Ekubb (8/8 captura) e gOr1SeCx (2/2 retenção). 193918.49juecY5 reproduz uma solicitação em 220708 e recusa classificar essa referência como pós-toque. Ainda sem execução real da nova sequência.

## G12.4al · Retorno à instância já desenhada

20/12 · API 35 ARM64 de 16 KiB, JDK 25, build-tools 36.1.0. Coletor compartilhado com a prova de prioridade, sem permissões adicionais. [Ciclo de vida](https://developer.android.com/guide/components/activities/activity-lifecycle), ActivityThread.java r1 5697–5729 e 5790–5800. Em tests/fixtures/quickcore/lifecycle, a Activity opaca B é iniciada por A após o callback de submissão do primeiro quadro. Após onStop de A, o executor principal pede finish de B. Sem toque, sem API privada ou captura do Mac.

Logs run-20261220-203306.MM1v2qyo, 203323.P464JVbr, 203359.nDc9tgfz, 203423.pmk1NEgM (início, hashes, coleta, fim). Lote 20261220-233400-e75f68c2ca, APK alinhado d0883b7f0861d9ce2132c744f9408af3f228b04ba4170c1f8febdc7bdf031685. PID e TID 3390, task 7. A pausa, B cria, inicia, retoma e submete quadro. A para e salva. B pausa em finalização. A reinicia, inicia e retoma na instância original. Só então B para e é destruída. A encerra. Desinstalação confirmada. 203419.TqaKXC06 passou cinco controles locais, inclusive ausência, recriação e mudança de task. Não prova apresentação Metal, Parcel do Android hospedado ou preservação do cálculo no Fossify.

## G12.4am–an · Menu da Calculator e destino do conversor

20/12 · Mac ARM64. Ícones distintos da captura c3c3fa0d confirmados no Swift 202621.3eskLaRg. Build counter-audit 202550.BFBon5Xi. Referências isoladas em regime SystemServer com tela ociosa. 202642.yYMMIZVn, 232643-2d8b5e21b3, 5f85033f. Pedido 37 ao ATM abre UnitConverterPickerActivity, pausa 41, lançamento 42, janela 48 e finishDrawing 51. Ausente parada 6. 202723.umq74Z9j recusa sequência incompleta. 202715.HLALdo0z, 232715-08f221056c, 7a8b03b9. --menu toca só os três pontos, cria PopupWindow sem novo startActivity. Ambas encerraram com erro. managed.stderr 9793 e 9754, android.anim, nativeApplyTransaction com Function not implemented. Também houve falhas de prioridade, AppSearch e SfxWorker. Nenhuma aprovada. Dois insumos locais fixados para reprodução, sem copiar os Parcels.

202809.PXyNuo3i, 202905.K5n9f2LK e 202922.BSAUXobZ. Na segunda sessão, token de add 37 igual ao IWindow de 28. Layout 38, tipo 1002, 515×294 em (539,125), insets de 21, buffer 557×336. ListPopupWindow.java, PopupWindow.java 1596–1624, WindowManager.java 2175 e 2855–2863, WindowManagerService.java 1934–1940, WindowState.java 3636–3652 e WindowLayout.java 57–60,166–175,259. Em QuickCore o subpainel modal usa o cliente da janela base com foco e recibo, mesma sessão, usuário, PID e pacote, posição dentro da base integral, anexação e coordenadas de cliente. Reutiliza canal e composição de diálogo. O retângulo sem limites de r1 é retornado no protocolo, sem aumentar a autorização de alocação. Sem identificação por título ou APK.

Release keystore, logs run-20261220-203100.c4trrcNb (47 testes), 203125.sKqUy3Yf e 203130.4vvCi2LK Clippy. Primeiro teste de replay não compilou por mover o Vec do Parcel em 203155.E6y7Po0U, 203202.fArmbMbj e 203208.6ZcYVahZ. Padrão 203213.AujnVLdD passou. Após empréstimo, 203220.4GNv7y8X, 203247.ZOJ2DKxU, 203247.O9mRmWGo, 203253.1NndNM6B passaram. Com controle dos dois finishDrawing, 203329.5Fw7pITp passou, 203443.dodcl9dl 47 passaram e um ignorado, Clippy 203443.rtKh6RpF e 203450.BKpxdbL0. 203419.Y1mzmz72 passou dez controles de captura. Reproduzir definindo AETHER_MENU_REFERENCE para authority.stderr da sessão 7a8b03b9 e cargo test --release --features keystore --lib calculator_menu_uses_the_base_client_as_its_attachment -- --ignored. Em D conferir conteúdo visível, toque, fechamento e cálculo após voltar.

## G12.4ao · Destino privado após o desenho

20/12 · A projeção isolada de 37 em 5f85033f rejeita o token antigo e reproduz Intent, ActivityInfo (exceto o ApplicationInfo dinâmico), referrer e estado de processo de 42 sem pausar a origem. A admissão operacional continua restrita à primeira troca. Mac ARM64 release keystore. Em run-20261220-203613.LBXbSxCJ passaram os dois casos de Activity, faltava AETHER_MENU_REFERENCE no terceiro. Com as três entradas 203820.2qhLz9hY passou 3/3. Autoridade 203639.Oi0OCpxf 28/28, Clippy com e sem keystore 203640.NNtyNEe9 e 203646.E7mXkTRR.

## G12.4ap · Recibo do menu no laboratório

20/12 · A captura 7a8b03b9 salvou novamente o quadro 1 sem recibo do painel. No app-script, o mesmo blit do drawable passa ao roteiro também após o recibo de painel. O passo panel exige imagem alterada, modal ainda aberto e quadro novo. O coletor compara o serial à apresentação após o toque e rejeita a retirada. Só no laboratório. Testes offline do coletor 6/6 em 204057.y04LPhxp, swiftc com avisos fatais no script e produção em 204057.FcOuyzz7 e 204058.eQBU2zrO. Em D, exigir ainda conteúdo legível do menu e seu fechamento. Em outra sessão, registrar 7+8, abrir conversor, comprovar tela distinta, voltar à mesma instância, conferir 7+8 e depois 15 pelo controle AET-118. Sessão gráfica desbloqueada necessária para ambos.

## G12.4aq · Foco e custódia de duas janelas

20/12 · Apenas o publicador de janela autenticado pode pedir avanço ou retorno. A origem conserva o próprio canal, SurfaceControl e observação do token. A cena retira a visibilidade e o foco, impede o segundo avanço e permite retomar o cliente da mesma sessão. Modelo de uma origem retida. Teste com dois clientes, colisão, apresentação prévia, repetição, morte dos dois tokens e contagem de liberações. A primeira compilação 204350.Ht3WFPVD apontou transferência indevida no teste, corrigida preservando o Parcel. Release 204407.CV5FdORU 48 aprovados e um ignorado, Clippy 204436.cnB5wYy4 e 204445.WM4BtTHg. Sem emissor operacional ainda. O apresentador exige números crescentes entre camadas e o compositor recusa mudança com oferta anterior. Tratar os dois e o relayout invisível antes da integração.

## G12.4ar · Recibos do compositor entre Activities

20/12 · Serial crescente de apresentação, limitado à palavra de 32 bits e conferido também no painel. Estatísticas e liberação Android preservam a numeração da fila de origem. A troca explícita exige base confirmada, ausência de gesto, tecla, resize, painel, espera ou recibo incompleto. Anúncio inicial único. O poll aceita canal pendente da base retida, topo e painel. Filtro duplo corrigido após 204616.SahdZNuI, 44 testes aprovados em 204630.fOWVZgF9 e ambos Clippy em 204700.hDgpMuAB e 204707.nuFE9PUV. A troca durante quadro em trânsito segue bloqueada.

## G12.4as · Retomada após perda da superfície

20/12 · android-15.0.0_r1 ActivityThread.java 5732–5770, ViewRootImpl.java 2572–2605, WindowManagerService.java 2579–2601 e SurfaceControl.java 1350–1396. INVISIBLE/GONE da base retida não devolve objetos. A retomada preserva IWindow e canal, renova compositor e superfície no relayout e só recupera foco em finishDrawing. Teste libera a referência original antes da volta e confirma que a camada antiga não é reutilizada. Release 204851.eWgE1iDf 48 aprovados, um ignorado repetido em 204923.ke9VNKmt, Clippy 204923.LjXTrW8D e 204930.AYphIXUq. Sem prova óptica.

## G12.4at · Navegação de uma Activity privada

20/12 · O endpoint original de janela é retido pela tarefa. Um destino privado direto no mesmo processo recebe quatro novos nós, separados das fachadas. A pausa confirmada aciona avanço, o desenho do topo agenda StopActivityItem da origem. O callback 6 aceita só o token esperado, sem objetos adicionais, estado nulo ou envelope Java limitado ao Parcel sem desserializar valores, sem persistência e descrição. Só há retomada da instância viva, sem recuperação após morte. Finish do topo pausa e retorna por ResumeActivityItem, a confirmação de retomada dispara Destroy do topo. Encerrar pelo host destrói ambos sem retorno. Referências r1 StopActivityItem, TransactionExecutor, PendingTransactionActions e IActivityClientController. Replay de 37/38 do conversor e projeção de 42. Parada e volta sintéticas porque a captura não chegou a 6. Ainda faltam callbacks reais, menu e navegação óptica em D. Limites de uma origem, sem resultados e sem troca com quadro em trânsito.

Check 205112.l29S7mxj. Em 205157.BZc4g9Rr falhou a expectativa antiga de operação indisponível para um pedido vazio. Agora recusa como malformado e conserva o controle de operação indisponível durante transição. Release 205235.fIKAV9jG 778 aprovados, 20 ignorados. Três replays Fossify 205303.EzSWz8ji, Clippy 205303.kd31wwIv e 205309.gnY0wUys.

## G12.4au · Primeiras divergências no QuickCore

20/12 · Build 85, counter-audit 205411.M5JXNdYL, controles 205411.srVsK6kV. Tela ociosa desbloqueada. Diagnóstico unitário de um toque no próprio drawable, só contagens Binder. Coletas reprovadas. Menu 205453.tJmP7kWt, lote 235453-0d6d06377e, 0c5d6357: 20 recibos de painel, timeout passo 5, sem prova óptica e SecurityException em queued-work-looper linha 421. Conversor 205521.FBQkzSQQ, 235521-2c405ea4ac: roteiro com quebras escapadas, nenhum toque. Correção de geração por linhas, oito testes 205556.h4YVWIWk. Repetição afetada 205556.RFaybMiS, 235556-97bc7213e1, a0d6a026, stderr.log 96–107: recibo 10, oferta 11 ainda em trânsito, _AWP recusado por recurso ocupado, falha propagada a activityPaused. Mesma exceção separada de prioridade, mantida a restrição. As duas sessões já tinham recusas de transação 0x100000040 e consulta a org.fossify.thankyou antes dos toques. Não atribuir a elas a interrupção síncrona de _AWP.

## G12.4av · Drenagem e primeira imagem do menu

20/12 · A troca desvincula a oferta do foco e mantém o socket no mesmo poll somente para a confirmação devida. Nada de redirecionar gestos. O monitor da aplicação compara o painel com o quadro anterior ao toque. Release de auditoria 205749.78OZUKyH, 44 testes 205814.HyTylDvx, ambos Clippy 205843.nwqTFYw7 e 205849.QSBuPVBZ.

205815.iTquk8fZ, 235815-63592cc4df, ea5d17c5: quadro modal 6917529027641081876, 5-menu.png, SHA-256 427c717123e917c526945dfb40ef681b7cc8b69283335d151121f37697864ac0. Inspeção visual da composição Metal mostrou Settings e About. Sessão reprovada pela exceção de prioridade. 205822.HlSC24bG, 235822-2840511d30, 0d72f790: confirmação 11 após a ocultação, sem recurso ocupado. Recusa do último relayout da origem, stderr.log 104 e activity-probe.stderr 504–516, IllegalStateException em ViewRootImpl.performTraversals. O snapshot do conversor ainda era da base. Não comprovados retorno ou cálculo.

## G12.4aw · Último layout antes de INVISIBLE

20/12 · 205934.BRLdBRcQ auditoria, 205953.7NTCRcvU 48 testes, Clippy 210021.4W23CqdT e 210027.ckGzMifh. Coleta 210003.BapwvIa1, 000003-97003e9861, recusou alteração de atributos. A leitura 210030.O12TuVHe dos pedidos 28/30/35/39/44/48/50 de 5f85033f mostra retirada exclusiva de 0x80 nos flags públicos da origem. ViewRootImpl 2931–2934 e WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON. Permitir apenas retirada sem aplicar política nova ou criar superfície. Testar rejeição da alteração de foco e ausência de concessão após invisibilidade. Auditoria 210058.e4WkZkVT, 48 testes 210117.2e7aYQBr, quatro replays 210144.Nt4vsGLm, Clippy 210145.3dVsaqNk e 210151.IRdou5s5.

210117.vFTSIlrj, 000117-1959fbf05e, a2f606b1. Sem exceção de relayout, três activityResumed, dois add, apenas um finishDrawing. O conversor abriu o container mas a origem tem quadro 11 pendente e uma submissão por cache recusada. Reprovado, sem imagem nova. Observação independente 205956.XJXgbEvS e 205958.tlO2O2Ij: digest da região do painel difere do controle vazio em c3c3fa0d.

## G12.4ax · Primeira apresentação do conversor

20/12 · Android 15 r1 Layer.cpp 3112–3130 e 3412–3459, TransactionCallbackInvoker.cpp 115–149 e 164–215, BLASTBufferQueue.cpp 353–415. A fila oculta aceita apenas o cache local do produtor anterior autorizado. Liberação com NO_FENCE após o leitor, callbacks sem latch (-1), sem fingir apresentação. Manter ordem de sequência e recusar replay. Build de auditoria 210344.GH78TIcV e 45 testes 210404.i2FoYf7o. Clippy 210432.Sqs8v1Vg e 210438.len6CStD apontou condição aninhada. Unificada e retirada a varredura de filas a cada apresentação. 45 testes em 210456.89nxTfuZ, Clippy em 210521.IryJiaBD e 210528.71sJRJlc, recompilação de auditoria 210525.PDawt2PV.

210404.aRUmSuRr, 000404-090fd8c5ee, 9101ef57. Quadros ocultos 8–10 liberados, controller 6 uma vez e 7 três vezes no fechamento. Imagem 5-picker.png SHA-256 14de3fc712659917e3de08694930427ed15cb4518b8524072d3bea9dbe7c4f09 mostra Unit converter com nove opções. Região da seta e título medida por 210423.Q7QbW372. Sessão reprovada, SecurityException na linha 421 do processo, recusas 0x100000040 ainda pendentes.

## G12.4ay · Expressão preservada no retorno

20/12 · Primeira coleta de diagnóstico 210552.s9op3HU9, 000552-7bc1ffda6b, terminou sem toque aguardando Vision. O recorte 6-expect de c3c3fa0d, inspecionado e medido em 210647.7rFlp0cN, já mostra 7+8. Roteiro sem OCR, guardas distintas para ícone da régua, cabeçalho do conversor e expressão. Comando python3 -B tasks/evidencias/169/capture_activity.py --direct --back com build counter-audit 210525.PDawt2PV, tela desbloqueada e ociosa, sem evento global.

210654.R4oM1CdQ, lote 20261221-000655-46d02f8460, df7b5e2b. No drawable 1080×2400 do APK 1.4.0, expressão no quadro 17, Unit converter no 21, seta em 74×80, mesma expressão no 31. Comparações 210721.Y9xGZ6HN e 210805.GgLKIKPa de 6-match e 14-match, 7-expression e 15-returned idênticos byte a byte, SHA-256 da tela inteira 063069c6314403d13de26600e45e7d71e0d73a5507e9be630b1abcb9fd8f3550. Controller 2 quatro vezes, 6 uma vez, duas admissões e três notificações de desenho. Nove testes do coletor 210805.vHER5iOc. A sessão falhou pela SecurityException em queued-work-looper, activity-probe.stderr 421. Não é aceite ou equivalência diferencial.

Em D usar separadamente [menu](calculator-menu-1080x2400.script) e [visita](calculator-visit-1080x2400.script) com o mesmo APK e configuração, sob ADR 084. Exigir dispensar o menu, voltar à origem, obter 15 e encerrar sem exceção. Esses dois roteiros ainda não foram executados.

## G12.4az · Ordem de apresentação pedida pelo produtor

20/12 · df7b5e2b recusou 0x100000040 nas camadas 2, 4 e 6 antes do primeiro buffer e substituiu os quadros 2 a 4 da base. Não atribuir o sintoma do usuário a isso sem coleta. Leitura r1 frameworks/native, BLASTBufferQueue.cpp:255–286, LayerState.h:159,179,204, SurfaceComposerClient.cpp:1163–1245,1359,1423,2235, SurfaceFlinger.cpp:4919–4928,5028–5038. O produtor habilita eEnableBackpressure e define destino sem buffer. Transações automáticas com buffer pendente devem esperar.

O decodificador discrimina a expulsão de cache e a configuração one-way pelos campos e objetos do Parcel completo. Somente superfície da autoridade local, referência viva, UID correspondente, sem fila anterior, máscara exata e destino na origem. O PID ausente de one-way não autoriza buffer. A primeira alocação ainda exige o PID de produtor e destino correspondente. Sem redimensionar a janela, conceder foco, habilitar entrada ou antecipar recibo. A fila limitada mantém callbacks e créditos até consumo, sem substituir quadros nessa modalidade. Preservado o comportamento anterior para as demais filas. Mensagens síncronas e mudança isolada de destino ainda fora deste recorte.

Mac ARM64 com keystore, run-20261220-211638.0OVVi9UP formatação local, 211638.l3rH0O1o 783 passaram, 21 ignorados, 211710.GYwFeI0I Clippy limpo. Controles de Parcel truncado, flags, destino, cauda, outro UID, camada aposentada, PID, ordem e quarta admissão. Sem aceite funcional.

## G12.4ba · Transação síncrona sem alterações

20/12 · df7b5e2b, nove chamadas síncronas ISurfaceComposer 8, uma de cada tamanho (200, 248 e 712 bytes) por camada. Tamanho sozinho não decide autorização. AOSP r1 frameworks/native libs/gui/ISurfaceComposer.cpp:64–109, aidl/android/gui/FrameTimelineInfo.aidl, SurfaceFlinger.cpp:5183–5230,5327–5334,5362–5370 e TransactionCallbackInvoker.cpp:55–59. Animação, solicitação de callback e alteração de camada mantêm efeitos mesmo sem buffer. A projeção vazia exige sessão de janela e processo admitidos, identidade, SID, perfil temporal neutro, um apply token, sem efeitos sobre cache, display, entrada, agenda ou listener e fim exato. Sem recibo de apresentação. Identificar flags e espécie de callback nas recusas, sem dados de aplicativo ou encaminhamento de handle.

Mac ARM64, run-20261220-211733.qSU135Iu build instrumentado de az. 212023.yibpUkRB formatação, 212023.OHksOY3c 784 passaram e 21 ignorados, 212056.rv2WoPBo Clippy com keystore. Casos de outro PID e UID, sessão morta, mutações, truncamento e cauda. Coleta de identificação ainda pendente.

## G12.4bb · Destino inicial sem BufferData

20/12 · Mac ARM64, coleta isolada de implementação em tela livre. Binário counter-audit 212102.zxE67of2, 212129.Um1nIkWL (002129-78df35058b, 46fadbe9) revelou no offset 560 valor zero, esperado um, nas três camadas. O teste também continha a palavra extra. Em r1 LayerState.cpp:186–191 hasBufferData=false elimina o Parcelable inteiro. Corrigir antes do campo trustedPresentationThresholds. Este lote distinguiu o pedido síncrono de opacidade 0x2 em 712 bytes e o listener ON_COMPLETE em 248. Nenhuma nova recusa de pacote. A volta foi conferida por 212214.KTnXegNB.

212159.tHzI0urY formatação, 212200.gqkFYBrn três controles BLAST passaram inclusive marcador espúrio, 212231.vcxKAKCr Clippy e 212239.6EnERzTK binário de coleta. Após correção 212304.NEYc7WwE (002304-9a79e407cf, 46241ecf) aceitou BLAST nas três camadas. Zero substituições observadas contra 14 na coleta anterior. Quadros 17, 22 e 32, expressão 7+8, conversor e expressão idêntica. Separadamente 212320.M2UXNqjt (002320-2d1faee062, ab72ddbf) aceitou BLAST também na janela 557×336, flags 0 máscara 2. 212335.a7tbAHtv verificou passos, PNG idêntico ao menu anterior (427c7171) e as duas imagens idênticas do cálculo (063069c6). Sem generalizar contagens como ganho. As três sessões saíram com 1, SecurityException em queued-work-looper. Falta D com avaliação final.

## G12.4bc · Opacidade e referências de saída

20/12 · r1 ViewRootImpl.java:9386–9414, LayerState.h:153 e SurfaceComposerClient.cpp:1423–1447. Em 46241ecf todas as bases pediram opacidade, em ab72ddbf o menu pediu transparência. Conferir o lote neutro com uma camada viva do processo e uma única máscara eLayerOpaque. A projeção da janela confirma o modo já exigido pela apresentação RGBX ou painel RGBA. Não admitir sobreposição opaca ou comandos adicionais. Para expulsão, a fila pode ainda deter o buffer depois que outra janela foi oferecida. Localizar uma única proprietária com camada viva, UID, PID, listener e buffer. A remoção não libera a referência Metal nem autoriza uma submissão na superfície anterior.

Mac ARM64, run-20261220-212450.C0RBSpmi formatação, 212450.DcOo6y9R 784 passaram e 21 ignorados, 212521.m4EKmnhe Clippy e 212528.3OEX5d05 build de diagnóstico. 212554.culaTGgP lote 002554-de786c7f6c, 4c250f20. Base opaque=true, painel opaque=false, 5-menu.png idêntico (427c7171), callback de 248 bytes ainda recusado duas vezes. Após a retirada da base ainda há três recusas de 236 bytes no encerramento. Exit 1 por SecurityException já conhecida. Sem aceite.

## G12.4bd · Listener sem superfície

20/12 · 4c250f20 pediu um ON_COMPLETE sem superfície por janela. AOSP r1 ISurfaceComposer.cpp:95–109, SurfaceFlinger.cpp:5327–5333, TransactionCallbackInvoker.cpp:55–59,163–194, ITransactionCompletedListener.cpp:214–235, SurfaceComposerClient.cpp:351–398. No domínio com janelas hospedadas e produtor admitido, conferir que o último objeto síncrono do par é exportação local antes de traduzir, listener ou apply token. Demais regimes sem nova dependência. Receber apenas uma inscrição ON_COMPLETE com ID positivo, conferir sessão, cauda, objetos e instante neutro. A notificação empresta o handle durante a chamada. Vetor de superfícies vazio, latch −1 e nenhum fence ou confirmação de Metal.

Mac ARM64, run-20261220-212703.kwOGsQiz formatação, 212703.WsSWfFGv 786 passaram e 21 ignorados, 212736.yPfoRqZL Clippy limpo, 212743.LQkIEpDy binário de coleta. 212807.5HbEogFI lote 002807-4abd71a3d6, c2aa0b13. Três configurações, três verificações RGBX, três notificações sem superfície, nove expulsões de cache e nenhuma transação de camada recusada. Expressão 7+8 nos quadros 17 e 30 com digest 063069c6, conversor no 22. Exit 1 por prioridade, sem aceite.

## G12.4be · Últimas referências do painel

20/12 · Em 4c250f20 o encerramento da base retirou preview antes da devolução das três alocações do painel. A checagem da apresentação pertence à abertura da fila. A devolução exige display, canal autorizado, camada viva, UID, PID de produtor e uma única correspondência listener/buffer em fila ainda existente. Não recria nada, não dá acesso ao conteúdo e não afeta a autorização de desenho. Ausência de correspondência continua sendo erro.

Mac ARM64, run-20261220-212848.SCe4GI7K formatação, 212848.5pBJoe2C 35 controles do compositor, 212918.JBxAIV6Z Clippy, 212924.hdoCmHf0 build instrumentado. Coleta 212951.JoU2I9FX lote 002951-3c16676725, be7a04ff. Menu 427c7171, duas configurações, duas opacidades, duas notificações, seis devoluções, sem transação de camada recusada, exit 1 por SecurityException de prioridade. 213007.gVg7Ssb1 verificou a ordem do roteiro, PNG do menu idêntico a ab72ddbf e igualdade de regiões e quadros completos antes e depois do conversor em c2aa0b13. São duas coletas de implementação. Em D repetir os fluxos com avaliação final, controles negativos e encerramento.

## G12.4bf · Dois controles da Calculator no executor

20/12 · Em D, com build counter-audit da revisão em target/audit-169/release, Calculator 1.4.0 no perfil 1080×2400 e sessão gráfica disponível, executar python3 -B tasks/evidencias/169/calculator_navigation.py via evidence-run. Duas sessões QuickCore seriais sem captura de parcelas. Roteiros [menu](calculator-menu-1080x2400.script) e [conversor](calculator-visit-1080x2400.script). Conferir região, ordem, recibo modal posterior ao toque, PNG salvo com hash emitido pelo apresentador, novos quadros de Activity, retorno e 15 após avaliar 7+8. A tela bloqueada é pré-requisito ausente registrado pelo batch. O segundo caso independe do primeiro. Não ignorar exceções em nenhuma sessão.

C, macOS ARM64, Python 3. Registros run-20261220-214357.HXDuNrVs (43 testes locais), 214410.tAIItOPv (14 do executor), 214410.PL41bOfm (rejeição das duas coletas abreviadas de C, ambas com exceção não capturada). D não executada.

## G12.4bg–bh · Settings e About

20/12 · [Diagnóstico e transporte](menu-destinos.md). activity-b76a854961b376897efd3bc128a23ccf, BadParcelableException no clique em I1.b.onMenuItemClick. A leitura isolada do APK 7c5443c2… mostrou lista de inteiros em Settings e dados adicionais de About. AAPT2 215459.54VV5rMm mostrou Settings exportada e About privada, ambas com rótulo, configChanges e parentActivityName. Android 15 r1 ActivityManager.java 5123–5148 verifica o mesmo proprietário antes de exported. ParsedActivityUtils.java 173–175, 347–355, 652–654, PackageInfoUtils.java 566–574 projetam esses atributos. O manifesto mantém os filtros de intenção simples como elegíveis para resolução explícita. Filhos complexos, alias, duplicata, atividade desabilitada, processo diferente ou atributo não suportado continuam sendo recusados.

A nova projeção own_activity exige pacote e UID do vínculo, classe concreta e mesmo processo, sem reutilizar o launcher. private_activity continua exigindo componente privado antes do desenho. Extras de Intent são encaminhados apenas após validar o escopo da visita e o limite de Binder expandido. Preservar conteúdo, só o convidado lê. Sem token, URI, ClipData ou concessão nova.

Release keystore / Mac ARM64: projeção APK real 215711.XJT6HJz7; três controles private_extras incluindo manifesto real 215757.WjsLQROm. Rustfmt 220119.9GDAvnno, unitários 220120.1KlyuxnD (790 passaram, 24 ignorados), Clippy com e sem keystore 220204.kw4w1Pj7 e 220213.hfZ2HPxJ. O coletor [capture_menu.py](capture_menu.py) separa destinos por sessão, exige seleção do menu, resposta de sucesso Binder e novo quadro base. Controles locais 220458.2XclnXHy. A apresentação e o estado na volta em cada destino dependem de coleta gráfica e da validação D. Na última tentativa de coleta antes da pausa faltou ociosidade do host, saída 3. Não atribuir uma imagem qualquer à Activity esperada sem inspeção de seu conteúdo.

## G12.4bi · Visitas consecutivas e transferência após fechar menu

20/12 · [Navegação após popup](navegacao-up.md). Controle calculator_visits_restore_main_and_reject_late_callbacks_after_splash. Rustfmt 221054.TmbSCfgP. 221509.9S2YEz0H falhou por mover Vec de Parcel com Drop no teste; clone do resultado e rustfmt 221532.Acsjnoax. Lote 221533.ukc8EPIx, 795 passaram e 25 ignorados. Teste ignorado APK real em 221615.3A2gRkx3, 1/1, comprova Replace, Push/Pop em duas visitas, recusa de tokens retirados e retorno sem relançar Main. Verificação integrada segue D.

Nova evidência manual do mantenedor 22h17, build 88, bbc4388fa1ea09339e5872112c8ef75e e 59a59b756da58a086f6cf89f6f02c02a. A exceção Java de prioridade continua independente. O trecho bruto do terminal registra PopupWindow #3/#4 destruídas, painel camada 4 quadro 5 ainda apresentado, duas recusas de transação de camada, window-manager activity transfer: resource busy e activity-authority window transfer: permission denied em activityPaused; encerramento run: not connected. activation.jsonl registra spawn e core.collected sem activity.reaped. Primeira causa atual fica no coordenador das janelas e na retirada de recursos do popup, após resolver a Activity. Priorizar correção e verificar testemunho de retorno no uso real. Não tratar o positivo unitário de handoff como evidência desta concorrência. Agente Menu Sol High investiga a corrida.

## G12.4bi–bk · Retirada modal e duas seleções do menu

20/12 · [Investigação da apresentação](menu-transfer.md). O mantenedor distinguiu duas falhas manuais. No build 88 bbc4388… e no build 89 About 7a369d048272e12021a5f0b79960f61c, PID 89025, a janela modal retirou #3/#4 com último quadro em voo e/ou quadro na fila. window-manager activity transfer: resource busy, activity-authority window transfer: permission denied, run: not connected. Na sessão 853ac694… PID 88469, a apresentação de retirada alpha=0 ocorreu antes da troca, Settings foi criada e então o ClipboardManager ausente causou exceção Java. A coleta 222803.XRVwfvn0 preservou a distinção.

O dono de janela continua exigindo token ativo, foco e ausência da janela lógica modal. SurfaceFlinger conserva a base anterior e a fila do popup ao transferir, confirma recibos existentes pelo serial da base/painel, retira a composição no caminho real, aguarda o recibo e só depois devolve buffers e apresenta a nova base. O controle de evict tardio exige UID, PID codificado no buffer, listener e a entrada da cache ainda custodiada, sem reabrir fila ou admitir desenho. Nenhuma espera síncrona ou liberação sem recibo. 222810.cUAFJm1X e 222854.mYnxSPbH rustfmt. Lote 223147.wcR58aro, 804 unitários (incluindo retired_modal_and_queued_buffers_drain_before_the_next_base e activity_transfer_waits_for_logical_dropdown_removal_and_retains_the_base), 25 ignorados; 223223.2wNgJlNx replay de visitas com APK; Clippy 223224.OgZX2AXA e 223238.BmMEHjFv.

[Executor](calculator_navigation.py) com quatro casos, seleção --case, [Settings](calculator-settings-1080x2400.script) e [About](calculator-about-1080x2400.script) exigem OCR do título em novo quadro base, recibo do popup, guarda de expressão e avaliação de 7+8 após a volta. Geometria restrita ao laboratório (1080×2400). 222807.iOhklMxY, 222858.ud6KL8ea e 222934.mDXtlCZz, 45 controles locais finais. O supervisão direto agora preserva ambos os resultados após join no supervision.stderr da sessão; em falha conjunta o erro retorna com os dois papéis e o código de erro é preservado; sucesso não grava esse arquivo. A retenção existente de scratch continua valendo. Teste joined_supervisors_keep_each_failure em 223147.wcR58aro. A prova dirigida será feita no próximo build quando a tela estiver disponível.

## G9.8i · Recibo de coleta do vsync

20/12 · [Encerramento G9.8](encerramento-g9.md). Fios de vsync eram detached até observar a revogação e terminar. O supervisor direto agora seleciona propriedade das conclusões no display antes de publicação, associa registro e revogação à mesma trava, retira o escritor, junta fora da trava, recusa aquisição posterior e limita a coleção a 16. O recibo compartilhado carrega só resultado, sem referência ao recurso. O domínio direto exige coleta concluída após o broker juntar; preserva a falha original. Fios concluídos ao reacquirir são recolhidos sem esperar fio ativo. O caminho gerenciado mantém política anterior. Controle de pânico sintético, posição pendente do recibo, EOF, contador zero após Drop e churn. Rustfmt 222530.TI5ngNeF, 222714.kODjaFKs e 222951.rI49R8S2. Erro de compilação 223003.oObFwlCz por mover propriedade de PrivateDisplay com Drop no teste; substituído por borrow em 223035.FExaoFfP. 223147.wcR58aro, 804 unitários (três de G9.8i) e 25 ignorados. Clippy 223224.OgZX2AXA e 223238.BmMEHjFv. O controle de ciclo de vida integrado permanece pendente.

## G12.4bk · Identidade da sessão de teste

20/12 · O instrumento run_session antes registrava stdout, stderr e exit, mas não PID independente da CLI. A frente Matrix identificou que inferir este PID da oferta Binder usaria como identidade o próprio dado verificado. Registrar argv, cli.pid do Popen, SHA-256 do binário e roteiro, e stdout/stderr/exit de --version. Conferir novamente digest após saída com sucesso. Não reexecutar launch nem incluir variáveis de ambiente completas. A prova local com Python como processo fixture (sucesso e saída 7) conferiu identidade, hash e código original. 223455.pWB2CqvC e 223535.ghi85JiU, 46 testes locais finais. O APK admitido da Calculator continua o mesmo. O executor offline da D será preparado na frente Matrix.

## G12.4bl · Diagnóstico de série recusada

20/12 · O mantenedor executou QuickCore Calculator --bench --repeat 5 (22h40), texto original SHA-256 6c6cac6772951ba99168b3324cb5e58368b4ef4f64ed948a1216aea565cacb9e. 224505.p5InfM5a confirmou cinco saídas 3, zero amostras válidas e nenhuma linha bench startup_ns. As cinco sessões mostraram quadros apresentados e foram recusadas por falha fatal em activity-probe.stderr. O terminal sem -l não identifica a primeira exceção de cada amostra. A exceção de prioridade da queued-work-looper aparece nos logs manuais anteriores, sem extrapolar para os cinco PIDs. [Registro CLI](../043/cli.md).

O leitor de logs preserva os mesmos padrões ADR084, informa categoria, linha e classe de primeira exceção Java. Somente quando o formato r1 é reconhecido, extrai o TID da recusa de prioridade (android_util_Process.cpp 112–115). Não propaga mensagens arbitrárias do app, não altera critérios nem inclui falha na estatística. Rustfmt 224430.Ggpoz4wp, controle first_fatal_diagnostic_keeps_the_category_without_copying_app_messages em 224557.fpYbiFuM (809/25), Clippy 224629.gXeMgWLM e 224635.7lxDdpUm. Manter restrição atual de scheduler enquanto a decisão específica de concessão por thread estiver pendente.

## G12.4bk · Quatro controles dirigidos build 91

A coleta About build 90 (lote 20261221-014901-b3776d4490, 224901.pEJN5p5s) mostrou o destino, mas a exceção de observer de animação interrompeu o percurso. A preparação Vision da sessão anterior excedeu hold (224750.F3Ya5r5Y). Para os títulos conhecidos do laboratório usar recortes de pixels da apresentação real, evitando custo da primeira leitura OCR no roteiro. O extrator offline drawable_digest.swift reproduz o digest RGBA sRGB do script (225236.3RB5RCXf, região do menu, 225237.dCLAtYKQ, About; 225329.4jYTxMae, Settings, captura 225301.fSIiurKE). Referências copiadas sem alteração para target/differential/references/pos-m06/calculator-destinations: about-build90.png SHA256 1be2d7540e8661a3cf308f584d315a12cb3dda6c9cd69776ff2596bf5983e698 e settings-build91.png SHA256 fcde7fb511269b7578e4ad376a0c67db28f9d28f74fa83caead022f52686d53c. Recorte x135 y0 900×125. Somente instrumentação de geometria conhecida, nenhum valor novo na infraestrutura de produção.

| Caso | Lote UTC | Evidência-run | Percurso |
|---|---|---|---|
| About | 20261221-015250-4e2860d3fc | 225250.TratV5L3 | 23 passos, destino quadro 61, volta 62, resultado 71 |
| Settings | 20261221-015340-07e7df8330 | 225340.UIChUa1E | 23 passos, destino quadro 67, volta 68, resultado 78 |
| Menu | 20261221-015400-12609bb6e4 | 225400.vjWU3WMw | 18 passos, menu visível, dispensado e cálculo 15 |
| Conversor | 20261221-015400-12609bb6e4 | 225400.vjWU3WMw | 19 passos, visita quadro 19, volta 29, resultado 39 |

Todos os quatro percursos confirmaram recibos Metal, expressão 7+8 preservada e resultado 15, dono da sessão, PID coletado e revogação ao fechar. No build 91, desapareceu a exceção do observer e o contrato de menu/visita foi observado. Cada execução terminou com código 3 por exceção Java independente no queued-work-looper (linha 421 de activity-probe.stderr, prioridade recusada, ADR021). ADR084 mantém os quatro resultados FAILED; nenhuma amostra de desempenho aceita. A capacidade de prioridade segue pendente de decisão, independente da navegação.

A primeira verificação offline 225414.bkoy6HIe recusou o recibo modal: o apresentador confirmou novamente o mesmo conteúdo e o script manteve o primeiro frame idêntico. O verificador agora exige associação ao conjunto de recibos modais visíveis desde o último tap, limpa ao receber retirada e valida o hash exato do PNG. 225636.f5f5TArq, 56 controles de instrumentação; 225637.UeagkRwK revalidou os quatro testemunhos de percurso, identidade e coleta, preservando a falha do ADR084. Registrar o limite na comparação D–G e manter a otimização de fluidez na AET-155.

## G12.4bm · Modal após redimensionar a janela base

20/12, 23h18–23h20, sessões do mantenedor no build 92. d8622a28ef727e932fa00df19c79b7e6 PID 13321, activity-probe.stderr:421 confirma aquisição própria QoS −2, cinco apresentações e revogação, activity.reaped. a7b2b986191146afe6ead134b1a3cf96 PID 15631 também confirma aquisição; sem apresentação registrada nesta sessão. Nenhuma equivalência ou benchmark inferido. 60a644e7ef927a33b64e8c2c48d96dd1 PID 15382 adquiriu QoS sem a exceção anterior. preview.stdout registra redimensionamentos de 1080×2400 até 1080×1640 (frame114); seguiu até frame117 e encerrou com falha do domínio/apresentador. activity-probe.stderr:614–640, InvocationTargetException → ViewRootImpl.setView → PopupWindow.showAsDropDown → IWindowSession.addToDisplayAsUser retorna UnsupportedOperationException. Pedido tipo 1002, size 515×0, gravity 0x10800033, flags 0x41860200, formato −3, insets 21. A geometria preliminar existente é válida: frame (539,125,1054,125), buffer 557×43. Altura zero na aquisição inicial já fazia parte da compatibilidade. Não afrouxar a medida real nem os flags.

Primeira hipótese pelo fluxo real: WindowSessions::add (window_session.rs) exige que a base anexada tenha layout.frame igual ao extent integral do display. frame_extent, entretanto, aceita o recorte top-left apresentado pelo redimensionamento; o log registra o último extent de 1080×1640. A condição de igualdade rejeita uma janela que continua sendo a dona autenticada do foco. Reproduzir com a fixture de redimensionamento anterior e o pedido 1002 existente. Plano: a autorização permanece ligada à base ativa e apresentada, ao token IWindow, UID/PID/sessão e crop concedido. Obter do layout já possuído a extensão da base atual, confirmar que é sua origem top-left e contida na configuração, converter pelo fator compatível para as coordenadas de apresentação. Limitar geometria modal ao pai atual, projetar attachedFrame real no add/relayout, conservar os limites NO_LIMITS upstream e o display fixado. Reavaliar parent ativo no primeiro finishDrawing, caso haja resize concorrente. Controles: base reduzida válida, altura zero inicial, medida positiva antes de show, configuração não modificada, tentativa fora dos limites, token alheio, retirado, popup sem apresentação e fluxo integral anterior. Sem criar nova autoridade ou modificar slots de apresentação. Diagnóstico dirigido quando tela livre; user continua trabalhando com build 92.

### G12.4bl/G10.3ak · Diagnóstico dirigido da série recusada

20/12, [prova de prioridade](prioridade-thread.md). 232731.tLxXMKC5, lote 20261221-022731-1429cf12cc. Build91 reproduziu primeira falha fatal na queued-work-looper (linha 421), exit3. Build92 confirmou QoS da própria thread, primeira apresentação, 10 s repouso, coleta/revogação, CLI 0 e verificações de dono. CLI→Metal 2387,091 ms e encerramento 50,302 ms, pico físico 289,52 MiB e repouso 148,62 MiB. Um diagnóstico antes/depois, sem bateria G, sem atribuir a cada amostra manual histórica uma causa não preservada.

### G12.4bm · Correção local e instrumentação do resize

WindowSessions obtém o frame do dono ativo com layout top-left válido, sem exigir igualdade com o display integral. A geometria recebe o frame atual e converte pelo fator compatível, confere limites e arredondamento, usa o attachedFrame real em add e relayout. O primeiro finishDrawing confere novamente que o pai autenticado e apresentado contém o frame antes da troca de foco. A configuração lógica do display e a autorização do token/sessão/UID/PID ficam preservadas. Nenhum ajuste ao limite dos flags, à altura zero preliminar ou ao orçamento da superfície.

Novo controle attached_dropdown_uses_the_resized_base_frame reproduz 1080×1640 pelo relayout assíncrono real, usa pedido 1002 com altura inicial zero, exige attachedFrame correto, recusa token alheio, geometria fora do pai no add e relayout e confere foco/restauração. Primeiro run 232528.WCNDXOGL reprovou por lifetime do canal da fixture: o Answer de add havia sido descartado antes de finishDrawing, broken pipe. Reter o canal conforme a fixture anterior. 232638.JAQ5Fbai, 2/2 (inclui controle original); 232822.1TFGGnlu, lote combinado 827 passaram, 25 ignorados. Clippy 232825.L5pb5uyw apontou identity_op no recorte independente de áudio; corrigido e Clippy ambos 233011.MskXcyU2 / 233018.ipmg7lMz saíram zero. O reparo da navegação segue fase C com prova dirigida real ainda a coletar.

O app_script instrumentado ganha resize W H restrito à área original e uma dimensão integral. Usa setContentSize de AppKit e aguarda uma apresentação Metal real do tamanho novo antes de enviar input. O verificador aceita somente o recibo correspondente e frame novo; exige menu visível com recibo pós-tap e retorno ao mesmo PNG redimensionado. Roteiro calculator-resize-1080x2400.script. 233242.3qkRKvHv, controles offline aprovados, incluindo dimensões/recibo errado. Não há ramo de resize novo na produção; somente instrumentação compilada no audit.

### G12.4bm · Prova dirigida integrada da Calculator build 93

20/12, Mac ARM64, Android 15, 1080×2400 inicial. 233446.A6KOkKW0, lote 20261221-023446-ab62325938, cinco casos independentes APPROVED, executor exit0. Todos obtiveram o PID do aplicativo, a autoridade QuickCore, apresentação real, encerramento, coleta e revogação. Ausência de fatal ADR084, replay de hashes e donos 233555.kbq1v6i3 exit0. Casos e sessões:

| Caso | ID de sessão, PID | Observação |
|---|---|---|
| resize | dfdda0b15a1916a05a191d499eb47eda, 22188 | 15 passos, resize apresentado 1080×1640 frame6; base e dismissed PNG SHA256 01d8e37a209185f5301176bd59bd37a1e57420196b12f4733da030b562d0ef4c, menu modal confirmado |
| menu | 3b08d2a4cf383335c81515ddba0a8760, 22210 | 18 passos, abertura, retirada e 15 apresentado |
| visit | e3fa45d908a10c36cf2f4b5dab38cde0, 22293 | 19 passos, conversor frame17 e volta 27 |
| settings | d1bd497c426bb53850d989ae7b021eea, 22328 | 23 passos, Settings frame67 e volta 68 |
| about | 694db0b5183cc69813b5b3560107677f, 22398 | 23 passos, About frame65 e volta 66 |

Nos quatro casos de navegação/cálculo, a expressão 7+8 preservou o SHA256 063069c6314403d13de26600e45e7d71e0d73a5507e9be630b1abcb9fd8f3550; 15 apresentado com SHA256 6cdedcb8c50e4d7006e758cdb5ebaf895a764a0392039cde8392e926529cacd7. No caso de resize, a imagem do menu e o retorno ao base redimensionado são evidências separadas. Os quatro FAILED do build91 estão superados neste recorte dirigido, sem repetir nem antecipar a matriz íntegra D; teste diferencial completo, outros tamanhos/escala, regimes e regressão de marco pendentes. AET-155 conserva a investigação posterior da fluidez. O lote segue a retenção global de dez e as referências dos títulos anteriores continuam separadas.

## Navegação interna e links externos (21/12)

O relato de encerramento ao tocar GitHub exige um caso separado dos títulos de G12.4bk. A visita ao conversor não exercita cada tipo de conversão. Inventariar os controles da versão instalada, capturar toque, primeiro erro Binder ou Java, ciclo de vida, retorno e resultado 15. Registrar separadamente fluidez das transições, primeira apresentação do destino e eventual intervalo sem conteúdo.

Hipótese por inspeção. Intent::read_fields aceita apenas URI nula. Authority::private_launch exige componente do pacote atual. Confirmar a operação real antes de alterar o contrato. Para ACTION_VIEW web, estudar resolução pelo navegador padrão do macOS sob autorização vinculada à interação do usuário, sem conceder abertura genérica ao convidado. Controlar chamador, origem, estado, repetição, esquemas locais, destinos com credenciais, ausência de navegador, recusa e revogação. Não registrar endereços privados. Preservar a Activity e seu cálculo. Não reportar sucesso se a entrega falhar.

### Contrato observado por leitura

AOSP r1 local, target/g10-src-ViSf7O. Intent.java:12160 e 12229 delegam mData a Uri. Uri.java:498–521, 873–900, 1187–1226 e 1815–1848 distinguem nulo (0), StringUri (1), OpaqueUri (2) e HierarchicalUri (3). As variantes não nulas escrevem String8. O tipo de transporte não autoriza a operação. O SDK do macOS, NSWorkspace.h:36–40 e 119–120, permite resolver o aplicativo padrão e obter o resultado da abertura assíncrona. Essas leituras não demonstram o fluxo do APK.

Primeiro instrumento em C. Classificar ACTION_VIEW com tag não nula sem ler ou gravar o destino. Correlacionar a mensagem com a operação do consumidor (consulta de resolução ou pedido de início), o PID e a primeira exceção. Não relaxar a recusa de URI no caminho privado ou na consulta. Para o caminho S distinguir listener zero, quantidade de callbacks e presença do elemento acima do mesmo status -22. Nenhum callback parcial ou concessão ao processo Android.

### G12.4 · Calculator, navegação e GitHub (21/12)

Mac ARM64, Calculator 1.4.0, QuickCore sem SystemServer, build de auditoria 97 com counter-audit 105732.eOs1geaO sobre b361aa3e. Lote 6ec0abcbdc, 105806.0mItk78i, calculator_navigation.py --case about --case settings --case visit. 3/3 aprovados, com recibos Metal, retorno à mesma expressão 7+8 e cálculo 15. Sobre nos quadros 67/69/79, Configurações 63/65/75, conversor 16/26/36. Não cobre as opções internas nem fluidez.

[Reprodução dirigida, somente em laboratório](calculator-github-1080x2400.script). Não incluir no lote automático que abre telas sem efeitos externos. AETHER_APP_SCRIPT com caminho absoluto, binário target/audit-169/release/aether run org.fossify.math --regime quickcore -l --hold 25. Antes de admitir um navegador real, prover controle de autorização e observador da entrega. Nunca considerar o fechamento do app um resultado positivo.

- 105905.SPpHyTcM, 5b8ef2b184. Toque 16 no quadro 66. Falha Binder em activity-authority, nó 2, código 1, UID 10009, exceção -7 por indisponibilidade de vaga privada. O fluxo do app chega a Toast.show:229 e morre na main por NullPointerException em INotificationManager.enqueueTextToast. A desconexão posterior não é a causa.
- Segunda captura com diagnóstico counter-audit limitado ao cabeçalho do chamador autorizado. Build 110002.a1Nhm7dL, 110030.EW58wlyh, 1b71ae815b. Toque 16 no quadro 52, ACTION_VIEW uri_tag=1 (StringUri), mesma recusa e mesma exceção. Não foi coletado o conteúdo da URI. O tipo não comprova esquema, destino, permissões ou elegibilidade.
- O caminho externo deve ser distinguido antes de reservar a vaga privada. Validar o pedido integral e o token ativo, exigir ação do usuário e entrega confirmada no host. O contrato de Toast pertence à frente de serviços G10.3 e deve funcionar mesmo quando o destino não pode ser aberto. Não simular sucesso, nem criar outro proprietário de janelas.

### G12.4 · Plano C de entrega web e avisos

Contrato limitado a ACTION_VIEW implícito de endereço HTTP(S) e Activity retomada. Validar chamador, pacote, token de origem, objetos Binder e fim do Parcel antes de consumir a capacidade. URI com dados nunca segue a rota privada. O dono da janela AppKit confere foco e interação recente de uso único, limita esquemas e autoridade, solicita a entrega ao handler padrão e não expõe o endereço em argv ou logs. Nenhum processo de navegador no runtime. Automação verifica a decisão sem abrir destinos. Falha ou cancelamento não contam como entrega. A Activity conserva seu token. Testar endereço local, credenciais, esquema customizado, payload inválido, repetição, perda de foco, falha de transporte e ausência de navegador. Reversão pela retirada do canal privado entre o proprietário da sessão e a janela. Toast textual usa a mesma fronteira e expira na janela. Custom Tabs e WebView são contratos distintos a investigar.

### G12.4 · Visitas privadas encadeadas

Lote 5e7548834a, Length, aparência e FAQ 0/3. Depois do desenho e de ACTIVITY_STOPPED, admitir mais uma Activity no mesmo pacote. A autoridade conserva cada lançamento anterior uma vez e só restaura o antecessor imediato após a destruição confirmada do filho. A janela mantém canais e handles distintos e escolhe a última base do processo, com retorno estritamente em pilha. Limite derivado do orçamento MAX_WINDOWS já existente. Proibir salto, reutilização de token, base sem apresentação e troca com diálogo aberto. Validar retirada em profundidade e a volta preservando o cálculo. A restrição anterior de uma única visita era um limite da implementação. Manter os controles negativos de propriedade e substituir a expectativa de recusa de toda terceira Activity apresentada por provas de encadeamento e recusa de retorno fora de ordem.

### G12.4bn · build 98, QuickCore em 21/12

- [Controles](controles-calculator.md). 110846.dXE2a4ew falhou 0/3 por falta de vaga. A pilha limitada por MAX_WINDOWS retém o chamador parado e restaura em ordem inversa. O negativo agora tenta voltar a uma atividade já retida em vez de recusar todo terceiro nível. 111305.IRP9OaZE revelou precedência incorreta da leitura do Intent, corrigida antes de 111441.ff7nJQbe. 111809.HdD3PK6T (068a88d94e) 3/3 e 111901.LXvCVm39 (0a64fc3a7b) 9/9 com retorno duplo, resultado 15 e revogação.
- [Toast](toast.md). 111029.dJb7Mngz sobreviveu à recusa. 111120.ZSLgZxcj confirmou NEW_TASK. 111329.JYTk0frd validou o pedido. 112147.R9ywC481 (c1fae06236) resolveu o navegador do host ao tocar GitHub. A automação recusa entrega externa. Em produção NSWorkspace exige gesto recente consumível e janela ativa. Testar manualmente o destino e a volta. Controles Swift 110915.FlfHpt5Q e 110918.41h3jEfD.
- 111750.M8NjIXFZ (dce83bb8ed) 0/2. Idioma solicita configuração local e detalhes do pacote. Widget chegou à superfície RGBA após projeção de tema e orientação (ParsedActivityUtils.java, teste instalado 111716.mD6xOz33). FLAG_SHOW_WALLPAPER permite base RGBA pré-multiplicada sobre preto, sem acesso ao papel de parede do host. 112136.O6gX93z1 (f5515d3fcf) abriu o seletor. Sem alterar a preferência. Idioma e controles internos seguem abertos.
