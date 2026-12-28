# Governo das capacidades na abertura e no processo convidado

Fase 1, árvore `c5d52599`. Leitura integral dos dez arquivos em [governo.tsv](governo.tsv), 2.880 linhas. Chamadores e consumidores adicionais verificados por trechos e pelos levantamentos [abertura](abertura.md), [worker](worker.md), [adaptador](adaptador.md) e [encerramento](encerramento.md). Caminhos relativos a `src/core/app` salvo indicação. Nenhuma execução, aprovação ou medição nova. A cobertura do repositório e da cadeia de autoridades é parcial.

## Dez perguntas do mantenedor

### 1. O QGK ainda governa a arquitetura?

Sim, parcialmente. A posse da sessão condiciona a entrada, o regime seleciona a autoridade e a primeira solicitação de display condiciona a ativação. A coleta após falha parcial e a coerência entre orçamento declarado e aplicado continuam abertas. A distinção de [RULES.md, linhas 96–107](../../../RULES.md) aparece com clareza na sequência abaixo.

| Operação | Chamada e efeito comprovado no código | Limite |
|---|---|---|
| Gate IN | `activity/visual.rs:397–455` confere o vínculo da Lease, resolve sob reserva e entrega dados e dono à via direta. `activity/regime.rs:195–228` extrai ou recebe o inventário, admite e consulta o estado instalado. | Escolher um nome ou possuir o mesmo UID é insuficiente. |
| Await | `activity/direct_domain.rs:142–146` aguarda o manager com 12 s. No adaptador, `activity.rs:699–720` configura 240 s de leitura para admissão. | Prazos de etapas, sem garantia de limite total. |
| Couple | `activity/direct_domain.rs:51–103` associa perfil, display, porta opcional, clientes Binder e par Unix do produtor. `activity.rs:562–579` dá ao adaptador três canais e herança da Lease. | Perfis e canais diferem por regime. |
| Execute | `activity/direct_domain.rs:103–115` atende o app, confirma uso do componente quando houver e chama ready_worker. `activity.rs:786–832` inicia o adaptador, avaliador e monitores e negocia autorização. | O spawn do adaptador precede a autorização final da atividade. |
| Gate OUT | `activity/direct_domain.rs:117–128` reúne a thread de aquisição e espera o provedor. `activity.rs:840–889` reúne o adaptador e monitores, confere o registro e volta a conferir o vínculo. | Há retornos anteriores à reunião, detalhados em 6. |
| Free | `activity/angle.rs:55–60` chama release após sucesso do processo. `src/subsystems/zephyr/runtime.rs:165–174` move componentes iniciados para Released. | Os programas em disco persistem por instalação (`angle.rs:30–40`). O descritor de sessão é Copy, e mudar seu estado isoladamente não libera os recursos do SO. |

### 2. Onde se materializam os conceitos?

- **QuickCore e Gate Router.** `activity/visual.rs:424–476` desvia a abertura direta para `regime::quickcore`. SystemServer e Hybrid passam por `session`. A função rejeita QuickCore e exige equivalência entre a seleção do host precompilado e a presença da Lease (`activity.rs:505–521`). Install e Prepare sem Launch usam o regime padrão. A opção de abertura por si só não determina todas as fases.
- **Gates e GatePolicy.** `policy.rs:58–160` recebe fatos e devolve a primeira recusa com motivo e reparação. Assinatura inválida sempre recusa. Instalação pode aceitar assinatura legada ou origem fora do perfil. Executar e depurar exigem assinatura verificada e origem admitida. Container exige Consumer e build sem debug. Automação exige declaração. Debug ainda requer build de debug e chave autorizada. `policy.rs:175–253` lê até 16 KiB e associa a automação ao ambiente e signatário, as ferramentas ao ambiente e chave. A ausência do arquivo dá declaração vazia. `activity/visual.rs:657–686` implementa consulta de debug, sem iniciar transporte. As 1.296 combinações e 124 aceitações em `policy.rs:271–335` são expectativas de teste.
- **Registro de capacidades e QMAP local.** `activity/regime.rs:547–575` combina Settings e entrada de texto em Profile. `src/subsystems/android/facades.rs:154–247` produz pares nome/nó, inclui a lista de absent e filtra por suporte. IME selecionado, proxy global ou acessibilidade personalizada alteram ofertas distintas. `activity/app_worker.rs:463,715–716` entrega o perfil à inicialização e ao domínio. `activity/direct_domain.rs:70–74` registra nomes no manifesto. `src/subsystems/android/activity/authority.rs:715` acrescenta user e percorre as ofertas para a autoridade. A lista é um inventário local. Uma fachada de ausência pode responder ao cliente sem fornecer o serviço completo.
- **Resolução e ativação.** `activity/direct_domain.rs:150–156` prepara snapshot, APEX e boot. `activity.rs:746–782` prepara também perfil de sistema, adia packages em Prepare e Preview hospedado e configura o avaliador. `activity/angle.rs:22–28,64–86` consulta o primeiro byte sem retirá-lo. EOF ainda constrói a sessão leve e consulta pressão, mas evita SDK e processo. Byte inválido recusa antes. D inicia a verificação. A thread de espera pode existir antes da demanda.
- **Isolamento e IPC.** `activity.rs:38–63` vincula 16 bytes, dispositivo e inode antes de escrever a resposta. O protocolo visual usa VisualRequest no lugar dessa resposta simples. `activity.rs:115–136` aplica confinamento antes da espera opcional. Sem perfil e sem espera aceita None. A garantia depende do perfil efetivamente composto pelo pai. `worker.rs:147–294` verifica argv, lista de PIE para LinuxWorker, perfil de intérprete e seleção de carga. O contrato unsafe ainda exige linker e namespace corretos. `worker.rs:295–392` publica páginas e transfere a execução sob TLS no filho. A liberação explícita das três reservas pertence à via cooperativa ou de observação.

### 3. O que continua apenas conceitual neste recorte?

O [QGK, linhas 9–133 e 367–418](../../architecture/qgk.md) descreve um vocabulário mais amplo. Não identifiquei um QMAP global consultado a cada aquisição, um Route Finder genérico, Gate Manager universal ou uma implementação geral das operações Try, Cancel, Revoke, Trim e Reset. Há equivalentes locais. O enum Regime decide a rota, o perfil enumera serviços, o grafo gráfico valida transições e o guardião do volume limita a posse. `activity/regime.rs:76–133` compõe listas de proprietários e razões para diagnóstico, sem descobrir serviços vivos. O ADR 008 admite essa forma de composição.

### 4. Existem autoridades duplicadas?

O perfil de fachadas tem dois consumidores e origem comum. A distinção entre autorização do Core e resolução pelo serviço Binder é intencional. Há, porém, dois instantes de decisão para o motor gráfico. `activity/presenter.rs:675–680` decide criar o hub. `activity/angle.rs:125–151` volta a consultar a preferência e exige Zephyr para repassar a porta. `graphics.rs:20–21` recua a Legacy em erro. Mudança de preferência ou erro transitório entre as leituras pode produzir escolhas diferentes. Falta demonstrar a divergência em execução e a estabilidade da fonte. O apresentador também tem dois tratamentos. `graphics.rs:29–55` registra Swift no descritor se a seleção falhar, enquanto `activity/presenter.rs:37` propaga o erro ao selecionar a janela.

### 5. Há decisões de subsistemas que merecem revisão pelo Core?

`src/subsystems/zephyr/runtime.rs:13–91,184–190` define orçamento, retenção e redução por pressão. `graphics.rs:14–21,51–63` adota esses padrões. Warning reduz o cache de 32 a 16 MiB e os buffers de 512 a 256. Critical zera o cache e reduz a sessão de 512 a 256 MiB. Em `activity/angle.rs:78–82,130–135`, a decisão sobre cache se reduz a maior que zero para enviar o diretório. O argumento Zephyr transporta tempos, sequência de redução e limiar de mapeamento. Não carrega os 16 MiB. Falta rastrear a aplicação efetiva no provedor e no alocador. Se o orçamento for uma garantia por sessão, a responsabilidade pela escolha e observação deve ficar explícita no Core. Traduzir a pressão e efetuar a liberação são responsabilidades locais. A compatibilidade de cada fachada com o estado Android também é local.

### 6. Há rotas que contornam políticas?

**Assimetria a provar.** `activity/visual.rs:560–572` consulta a política com Registered, Verified e debuggable falso antes de selecionar o instalado. `visual.rs:828–876` verifica regime, estado e em certas rotas o container. A chamada a authorize_installed com o manifesto real está no ramo QuickCore para container (`regime.rs:223–225`). A via gerenciada descarta os bytes em `visual.rs:456` e entra em session. Há outras barreiras, incluindo a instalação em `visual/container.rs:977–1017`, os pins, a identidade e a autorização pelo canal. Permanece em aberto se garantem a mesma decisão para instalações antigas ou reconstruídas. Nenhuma execução indevida demonstrada. Para ambiente nomeado ou descartável, subject chama authorize antes da escolha final (`visual.rs:573–649`).

**Falha de supervisão identificável por leitura.** Após spawn e lançamento dos três monitores, `activity.rs:833–846` usa propagação imediata de erro ao gravar regime.json antes de wait. Uma recusa de escrita pula wait e todos os joins. Uma falha de wait também pula os joins. A biblioteca Rust documenta que descartar [Child](https://doc.rust-lang.org/std/process/struct.Child.html) não encerra o processo e descartar [JoinHandle](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html) desassocia a thread. O método perde a confirmação local da coleta. Isso não prova que o filho persista, pois canais e supervisores têm seus próprios mecanismos. Há ainda diferença entre o predicado de sucesso passado a scratch.finish em 878–883 e o retorno de 889, que também exige autorização completa e vínculo válido.

**Fronteira de laboratório.** `activity.rs:220–267,505–575` usa nomes e hashes de fixtures e separa o adaptador de diagnóstico do hospedado. `worker.rs:186–249` só calcula identidade no perfil LinuxWorker e admite mais duas identidades com runner-diagnostics. O gate de PIE não substitui a política do APK. A exposição de entradas internas continua dependente dos chamadores descritos em [adaptador](adaptador.md).

### 7. Há trabalho já realizado pelo QuickCore?

Não há evidência de que a abertura direta inicie o adaptador gerenciado em paralelo. Existem preparações equivalentes em rotas mutuamente exclusivas. Os dois caminhos consomem snapshot e APEX. A reapuração de identidade entre o adaptador e `worker.rs:186–249` é candidata a comparação apenas quando há garantia de mesmos bytes estáveis. A dupla leitura de preferência gráfica na mesma sessão tem semântica diferente de revalidar um vínculo após IPC. `activity.rs:293–341` pode iniciar até três sessões Prepare após Install para estabilizar settings_secure.xml sob verificação de dono e diretório. É custo de provisionamento, sem evidência de repetição em toda abertura.

### 8. Quais serviços podem compartilhar infraestrutura?

`worker/artifact.rs:41–65` já usa até quatro participantes por grupo, incluindo o chamador, ordena resultados e continua mesmo quando um item falha. Há consumidores para assets, bibliotecas e classpath em `tests/differential/m03.rs:1394,1462,1635`. O limite de threads não limita o total de descritores retidos até a entrega. `open_with` verifica tamanho, EOF, digest e versões e rebobina o mesmo descritor. `open_unread` omite a prova de conteúdo e devolve o mesmo tipo File (69–150). Os usos em `m03.rs:1384,3147–3158` dependem da verificação posterior. ANGLE valida duas bibliotecas em threads e entrega um caminho de diretório ao filho (`activity/angle.rs:97–129`). Unificar leitura só é cabível se a ligação entre objeto verificado e carregado continuar demonstrável. A coleta de filhos depois de erro é uma segunda fronteira concreta para comparar com a via direta de threads em escopo.

### 9. O QGK promove reuso efetivo?

Sim, nos contratos que mantêm a mesma semântica. Além da tabela de política, `src/core/foundation/failure.rs:6–11` fornece a classificação comum a `admission_check.rs:27–49`, ao runner e a `src/interfaces/cli/exit.rs:16–19`. O grafo de `src/core/contracts/graphics.rs:51–136` define seis estados e oito componentes. No provedor foram observadas transições explícitas de AngleProvider e opcionalmente ShaderCache, sem prova de controle dos oito recursos em operação.

`activity/reuse.rs:13–95` é instrumentação, sem cache ou autorização. Contabiliza SHA na thread local e CPU, faltas e I/O no supervisor inteiro. A medida de APEX é comum a `activity.rs:752–757` e `activity/direct_domain.rs:153`. A de app aparece em `activity/app_worker.rs:894` e `activity/visual_request.rs:587`. Threads auxiliares não herdam a célula. Somar CPU das janelas concorrentes de artifact-io também contaria intervalos sobrepostos. Esses contadores isolados não demonstram ganho.

### 10. Quais decisões merecem revisão?

Priorizar a prova de coleta após erro e a equivalência de admissão por regime. Depois, verificar se a escolha gráfica é estável por abertura e se os limites declarados chegam ao consumidor. Para a [seção 18 do QGK](../../architecture/qgk.md#18-critérios-para-introduzir-abstrações), a avaliação de uma eventual infraestrutura comum é a seguinte.

| Critério | Situação |
|---|---|
| 1. Consumidor concreto | Adaptador com três monitores e provedor com duas formas de spawn existem. |
| 2. Alternativa simples | Comparar guarda local de coleta e parâmetro imutável do motor antes de propor um gerenciador. Os dois problemas têm semânticas distintas. |
| 3. Dono e dependências | Composição no Core, espera e descritores nas plataformas, contrato Android nos subsistemas. A ausência global de ciclos continua pendente. |
| 4. Custo | Decisões na preparação. Nenhuma evidência para inserir consulta por quadro, transação ou syscall. |
| 5. Posse e falha parcial | Incompleto até demonstrar escrita recusada após spawn, falha de monitor, cancelamento, término e reaproveitamento seguro da sessão. |
| 6. Upstream | Preservar servicemanager, linker e PackageManager onde já participam. Ofertas locais não justificam novo registro universal. |
| 7. Segurança | Exigir controles permitidos e negados no host, inclusive troca de vínculo e de objeto após verificação. |
| 8. Registro e revisão | Hipóteses desta fase. Nenhuma abstração nova aprovada. Reavaliar com divergência observável, custo medido ou contrato compartilhado demonstrado. |

Nos [ADRs](../../decisions/decisoes.md), o 008 (102–112) permite tipos e posse, o 031 (564–580) já reconsidera serviços persistentes e preserva autorização por consumidor. O 038 (662–670) é histórico e limitado ao horizonte da delegação. O 075 (1057–1068) separa a implementação do lote de sua validação. O 092 (1379–1391) exige enquadramento por consumidor e marco e mantém a integração dos regimes na AET-169. Nenhum desses registros dispensa o exame da falha parcial. Permanecem pendentes a leitura integral das dependências cruzadas ainda fora dos inventários, a comparação com serviços Android efetivamente publicados, os controles de host e as medições por regime.
