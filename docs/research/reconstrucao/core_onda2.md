# AET-241 · Core e revisão por método na segunda onda

## Build 233

02/01/2027 · 0.23.75+233, candidata local conforme ADR 078. Código de produção de 7ccd669f com incremento de versão. A CLI está em `target/release/aether`. SHA-256 `4a92412597c479451b2fd3c6c1a38c187f67921cec55b7ecf08fd11a4c20152a`. Sem tag ou instalador.

- CLI k8IjV0WR com `CARGO_INCREMENTAL=0 cargo build --offline --release --locked --features keystore,telemetry --bin aether -j 3`. Dashboard qX7nzTen com `CARGO_INCREMENTAL=0 cargo build --offline --release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir "$PWD/target" -j 2`.
- Plano UXw3Z9Hz 7/7. Recibos 2SsnjSNN e 5kcr7GmY. A CLI referencia os dois auxiliares ARM64 em `target/release/build/aether/f106b1c042876f7a/out`. Assinaturas estritas dos quatro binários conferidas. A versão do dashboard foi confirmada diretamente e via CLI. Abertura gráfica não exercitada.
- A build anterior foi copiada para `target/release-test-232`. Conservar o OUT_DIR original 7ee18fff609ef116. Limpeza vYhRq5T9 limitada a 18 arquivos de instalação de fórmulas já instaladas, com recibo de versão correspondente, e 156 diretórios temporários sem conteúdo além do marcador vazio. Nenhuma biblioteca instalada removida.

**31/12 · Contrato de apresentação em b501a114.** [Control](../../../src/core/contracts/presentation.rs) passa a ser o proprietário dos pacotes de 13 bytes trocados pelo compositor Android e pelo apresentador Rust. Antes havia três montagens manuais de visibilidade e fechamento em coordinator, resize_packet para dois percursos e uma enumeração local com decodificação em orders. Depois, cinco emissores usam Control::packet. Control::decode valida o produtor primeiro e interpreta ações 7, 8 e 9. O mapeamento de resize_packet está no inventário da origem em Subsystems. O de decode é criação no Core. O método control preserva o estado de exibição. Não contar esse deslocamento duas vezes.

O tamanho é comum, a admissão das dimensões permanece no compositor e a entrega parcial, reenvio dos bytes originais e fechamento antes de aparecer continuam no apresentador. Event::packet envia entrada por outro fluxo. Nenhum executor, alteração de QGK, nova opção de Settings ou mudança no protocolo Swift. Para reverter, restaurar simultaneamente as montagens, o enum e a leitura anteriores. Reavaliar em conjunto se o tamanho ou as ações mudarem. PRCT1 coteja o formato com bytes independentes, 256 ações, dois produtores válidos, seis pares de dimensões, dois estados, erros de identidade e limites de resize. Revisões independentes de Android e Interfaces.

**31/12 · Responsabilidades até 0d878ce5.** Em 0286f6c6, image_path reúne a resolução de três caminhos de imagem na composição de atividade, mantendo a abertura privada sem seguir links. Pending::new do cache de pacotes seleciona SYSTEM e Plan::new de binder_domain/managed seleciona PRODUCT. A raiz continua explícita. O inventário do Core relaciona 985 origens e 79 criações. Criação e revisão individual são contagens distintas.

Em Binder, interface_header centraliza o prefixo de identificação com erros distintos por consumidor. exception_header reduz 24 cadeias a 23 usos em 16 arquivos, preservando os sufixos e as decisões de limpar a saída. Os formatos próprios de installd e Intent permanecem locais. A regra de descrição observável migrou de transaction_count para observation, usada também por ReferenceCapture::parse. Os limites de nomes de serviço e oferta permanecem distintos. Leitura compartilhada de CharSequence preserva a prévia parcial. marked e layout_params adotam strict_bool. VAL_BOOLEAN em Bundle aceita outros inteiros e fica fora dessa conversão.

Essas migrações de protocolo pertencem ao Android. O pedido de looper depende de TID, ioctl, pedido pendente e limite do Binder. Não demonstra demanda por executor geral. Sem avanço atribuído ao QGK, desempenho, paralelismo ou cobertura global de instrumentação.

### Governança incremental · f9e76f06

- Métodos. A mudança do inspetor corrige a seleção de requisitos. Antes, a próxima posição da fila, inclusive histórica, encerrava o método. A última posição podia absorver testes e comentários. A assinatura e a chave final vêm agora de syn, inclusive para funções na mesma linha. O modo --calls preserva a saída antiga. --calls-with-spans é obrigatório no relatório e rejeita ausência de faixa. Mudanças em calls.rs invalidam o contexto das respostas.
- Validação. No mesmo conjunto de 2.355 métodos Rust com código inalterado entre os relatórios de 43980391 e f9e76f06, excluídos os cinco arquivos produtivos da mudança BOOL, 307 ganharam e 277 perderam perguntas. A diferença preliminar de 583 passou a 584 ao incluir a última linha de um método de 80 linhas. stats em series.rs:47 recuperou A02f e A19. send_record em packet_stream.rs:142–220 recuperou oito requisitos. O recorte de 79 linhas exclui A07. Esses totais são de aplicabilidade, sem concessão de aceite.
- Arquitetura e duplicação. A leitura do arquivo de configuração do resolvedor é de Platforms. A filtragem fica em host_link. Writer::nullable_string substitui duas implementações de write_nullable. Reader::strict_bool substitui três decodificadores para contratos que exigem zero ou um. Mantêm-se as 27 chamadas dos oráculos de teste e a semântica mais ampla dos demais booleanos.
- Consumidores. Sete emissões opcionais em contas e canais, 28 leituras estritas em alarm, notification, layout e response. O grafo 43980391 confirma host_link para resolver_config. O callback de probe precisa de conferência pela fonte.
- Custo, QGK e instrumentação. Sem mudança de política QGK, alegação de ganho de tempo ou contagem adicional de instrumentação. Os dados do inspetor representam sintaxe. A classificação arquitetural continua independente de aprovação e frequência em execução.

### Conversão de tempo e leitor do APK · 686c4970

Repetição após refatoração em 43980391, recibo 9Kwd0GfZ. TIME1, AP3 e CBASE1 passaram novamente (3/3). O nativo application_timestamp_truncates_to_guest_uptime_millis passou em sNQVxCbY. A conferência pela fonte inclui a chamada de teste omitida pelo grafo, totalizando seis funções produtivas e três de teste com dez usos textuais da conversão. O grafo 43980391 preservou o contexto dos dois métodos.

- Métodos. O grupo Core do verificador inclui os 14 pontos de entrada na raiz de src. As 985 origens têm decisão (955 manter, 19 mover, 2 fundir, uma reescrever e 8 remover), além de 78 criações. As 161 decisões visuais passaram por revisão cruzada. Não se infere aceite integral ou cobertura de todos os requisitos a partir da contagem.
- Custo. Cada clock_millis válido verifica dois campos, multiplica segundos e soma a fração truncada com aritmética verificada. Não há leitura de relógio, alocação ou espera nessa conversão. Uma chamada por timestamp, inclusive uma por pacote admitido em visit_reviewed_packages. Sem benchmark ou ganho atribuído.
- Arquitetura e consumidores. O corpo único de quickcore/settings.rs passou a foundation/time.rs em 686c4970. Removidos os reexports de quickcore e regime. A escolha de Monotonic continua em uptime_millis. start_millis, stage_update, stage_application, visit_reviewed_packages e with_product convertem os respectivos campos no mesmo ponto. Também migraram os testes de perfil, regime e app_worker. Reverter exige recolocar o corpo e os dois reexports, restaurar os caminhos e o dublê AP3. Não há nova opção de CLI ou Settings.
- Duplicação e QGK. A conversão já tinha um corpo. Não contabilizar a retirada de dois reexports como fusão de algoritmos. Não se alteraram serviços, políticas ou autorização. Não se introduziu executor. A leitura antecipada dos defaults conserva join no escopo e precedência do erro do manifesto. A coleta de reuse permanece local à thread.
- Instrumentação. Observer::timed atende ao contrato Sink. O caminho de settled não prova o uso desse método. Não há evidência nova de instrumentação integral.
- Validação. TIME1 falhou com arquivo ausente (EMqLyVgb). Após a transferência, o dublê AP3 sombreou constantes do harness (gIlPF1xe). O import direto e a função local corrigiram a colisão. 7b8DraPr passou nos dois casos. TIME1 cobre truncamento, máximo exato, segundos negativos, nanos fora do intervalo e overflow na multiplicação e na soma, todos os inválidos com InvalidData. Erros de consulta do host permanecem nos chamadores.
- Correção de parecer. A remoção produtiva de base em 26c1596c estava errada. GitNexus indicava zero chamadores mas inventory::admitted_bytes passa a função como valor para read_admitted. O cargo check ePnhRzYO falhou com E0425. Em 3052d116 restauramos a definição e importação em produção. CBASE1 agora compila os três corpos com recibo controlado e verifica recusa antes da leitura além do digest inválido. tOsKjkic vermelho, pMksMxSV falha na extração da visibilidade, E44I2vhf quatro aprovados e FecDob0w biblioteca compilada. Não reintroduzir a guarda sem migrar o callback.

### Segunda onda · de 3d5e9085 a bc78d287

- Métodos. A contagem em jqNhfpQi é de decisões (4.262/6.930). Não comprova segunda revisão individual concluída. O parecer de Shared e a fonte corrigiram os vínculos de check_current pela closure de verify_pending_app e de InstalledCode em commit, prepare, installed_state e VisualRequest.
- Custo computacional. Sem benchmark e sem inferência de ganho em RAM, inicialização ou paralelismo. Preservada a ordem dos descritores herdados de installd.
- Duplicação. 5f7f7ee1 extrai installd_command com ambiente limpo, raiz, stdin nulo e Binder antes de data. Lease::initial_data e ReservedLaunch::installd conservam suas opções. 26c1596c reúne seis conversões de NotFound em ausência em read_optional_record. Bytes vazios, limites e interpretação ficam nos consumidores. Binder reúne write_body em dabe2e9d e o predicado de objetos em bc78d287.
- Core. a8232dc5 transfere image, store, blob, blob_parts, stored_blob, SYSTEM, PRODUCT e PINS de package_cache para core/app/activity/profile_inputs.rs. A seleção de caminhos pertence à composição do perfil. Aprovação de bytes continua com o consumidor. Evita aprofundar referências cruzadas entre app_snapshot e system_profile.
- QGK. Sem novo registro, serviço ou política de admissão. Não há progresso adicional demonstrado nessa dimensão.
- Consumidores. Dez arquivos usam entradas do perfil incluindo system_profile, app_snapshot, system_fonts, instalação visual, Binder managed e recuperação. Em 8942f071 visual_request chama private_files::same_version diretamente (12 referências de produção e uma de teste). Componentes, documentos, idiomas, janela, pending e installation_identity usam a leitura opcional. O grafo s28N3XRR omite referências qualificadas e uma aresta de installd_command, conferidas na fonte.
- Instrumentação. Session::loss, Producer::timed_result e Collector::drain restritos a teste com o campo auxiliar. A prova nativa de telemetry não mede cobertura de execução global.
- Validação. [Diário](../../progress/engineering-log.md) com pilotos e testes focais. Os digests históricos permanecem fixos, com normalização de referências movidas. A suíte integrada, a M00 e as medições de desempenho aguardam a fase apropriada.

## 30/12 · Sessão, processos e abertura de diretórios

**Cobertura individual.** Após fb718e96, 556 das 985 origens do grupo Core têm decisão. Há 76 criações separadas. As posições 101–195 cobrem publicação, processos, perfis, APEX e adaptador. Duas linhas da fila de 454 posições referenciam coordenadas posteriores à origem. As posições 324 e 325 de visual/mod.rs correspondem a deref 88:8 e list_apps 154:8 em revisoes.tsv. A fila original está preservada. Restam 415 origens sob core e 14 na raiz do grupo. A contagem expressa decisões e não aprovação.

**Arquitetura e consumidores.** Em 76d5b4c2, o cache deixou de fornecer directory e session. A operação de caminho com O_DIRECTORY e O_NOFOLLOW passou a [Platforms](../../../src/platforms/macos/private_files/path.rs). Core, launcher e verificador usam esse proprietário. Operações relativas ao descritor ou com flags diferentes continuam separadas. O [snapshot](../../../src/core/app/activity/snapshot.rs) abre a sessão por caminho ou por pai já fixado, reusado por app_snapshot, role_apex e snapshot::create. O caminho de packages.list também usa esse contrato. O grafo UCveIeJd aponta dez chamadores de open_session e quatro de open_session_at. A conferência de fontes inclui closures e testes.

**Concorrência e QGK.** O recibo de installd é registrado antes de admit_direct. Projeção e abertura do worker dependem do código admitido. O caminho de sessão passa a projeção APEX e o manifesto de boot para a decisão de pacotes. Não há prova de independência para despachar todas essas etapas juntas. A coleta já usa ObservedChild para três observações, mantendo a ordem dos erros. O piloto QD1/2 exerceu a leitura de defaults em thread e o fallback serial. Não se mediram ganhos de tempo, RAM ou custo. Nenhum executor global, modificação de QGK ou ampliação de telemetria.

**Remoções e validação.** A partir de 07e00ea0, role_apex::entries existe apenas para o teste e a produção chama append_entries diretamente. Em e9453f1b nullable_handle projeta o resultado de binder. Em ca858333 três consumidores usam a confirmação de referências do Domain em ordem WEAK, STRONG. Em fb718e96 seis chamadas de janela e foco usam Writer diretamente. IDs e limitações constam no [diário](../../progress/engineering-log.md).

## 30/12 · Catálogo, Binder e cache até 86f32533

- **Métodos.** A reconciliação das posições 41–100 inclui as duas configurações de workspace, o catálogo, o protocolo de admissão, o registro de observações e o vínculo de Setup. Conferidos 93 originais de binder_domain por identidade e posição, com 91 permanências e duas remoções (user_directory em d5d4f8f4 e profile_path em 8bbc8d22). A [revisão independente](auditoria_shared.md) complementou 32 métodos sem ligação direta no grafo. Os intervalos não se somam a revisitas.
- **Arquitetura e duplicação.** Em 4724205c write_code e installd usam APK_DATA. Em 20cf5cb2 readonly_snapshot, checked_key, private e Store::open delegam a regra de diretório privado ao host. Em cbbe24c5 cache_dir aplica a mesma regra em cada filho aberto. O host compara tipo, modo exato 0700 e UID efetivo de uma amostra. A concessão do volume, a ordem das aberturas e as respostas de cada serviço ficam com o consumidor.
- **Consumidores e instrumentação.** Em 0c7e1f0d dois observadores opcionais de Binder usam clock_ns com UptimeRaw. Em 86f32533 três consumidores de Display usam Monotonic, mantendo propagação ou nova tentativa conforme a operação. Amostras malformadas seguem a política de erro do host. Sem novo evento global ou alteração do QGK. Saúde e broker compartilham append sem reenvio de linha parcial. A perda do traço não interrompe Health.
- **Custo e validação.** PC1 observa quatro aberturas e quatro amostras sem duplicar a raiz. Sem medição de latência ou RAM. Os recibos focais constam no [diário](../../progress/engineering-log.md). PATHOPEN1 distingue a abertura por caminho do coletor PATH1. O relatório local requirements-cbbe24c5 tem 525 originais pendentes em Core e 2.692 em Subsystems. As decisões não atestam validação.
- **Ferramentas.** Context Mode local por stdio para buscas, fontes e provas. O índice de buscas respondeu com atraso durante cargo. GitNexus reconstruído em 20cf5cb2 (e1vSe7My, 40.647 nós, 109.759 arestas) confirmou os quatro consumidores iniciais. Conferir o quinto na próxima atualização. RTK via daily para estado. Compilações e pilotos preservados em bruto. Nenhuma economia de créditos inferida.

## Fecho da sequência 431–455 e reconciliação 2–40

Nove origens de container.rs em mod.rs e location.rs, 15 decisões mantidas de admissão e uma remoção. O resultado tipado em Finding substituiu a busca textual em deferred. Confrontadas três criações de diretórios gerenciados, quatro auxiliares de admissão e Finding::new, distinto do construtor de Check. O piloto de diretórios usa APPLICATION_SUPPORT e PLACE de produção e mantém o caminho esperado independente. CO1 verifica localização e unicidade, CO3 os leitores. Essas provas de estrutura não demonstram todos os fluxos de instalação.

Config_path na posição 217 é local a base_without_library_config. Nas posições 2–20, o caminho de projeção percorre componentes de forma distinta da operação Linux de nome único. A conversão de status em código do protocolo continua própria de Binder. wait_success migrou para supervisor em 649a7b6c. 21–40 preservam a concorrência entre monitor do broker e readiness e sua ordem de coleta. A posição 26 mudou de proprietário em 9496d373. Android Properties monta a área vazia com a mesma marca, versão, tamanho e espaço inicial que o leitor valida. O Core continua dono dos caminhos, publicação e manifesto da sessão. registration produz o quadro ICE1 usado em ambos os extremos do contrato de instalação.

Indicadores. 64 origens verificadas em 431–455 e 2–40, mais a reconciliação de 217. Sem medição de ganho computacional. Unificados cabeçalho de propriedade, identificador de protocolo ICD1 e faixa de UIDs. O Core delegou o formato Bionic e manteve a montagem. QGK sem mudança. Migrações de consumidores documentadas por linha. Instrumentação preservada. Provas focais no diário.

## Configuração, supervisão e telemetria

416–423. O regime é projetado pela CLI e consumido na escolha do adaptador. A declaração de automação preserva limite, ambiente e signatário. A ausência de preferência permanece distinta de conteúdo inválido. 424–426. A origem still_running corresponde à reescrita try_wait em 9e3d4ba2. Os consumidores compartilham a observação com status de saída e repetição exclusiva em Interrupted. Em Drop a perda de posse não autoriza sinal. 427–430. Totals é inicializado por accumulate via or_default. A chamada encontrada em complete usa outro tipo. O transporte de traces preserva a identidade do pai e só transfere sessão própria.

Quinze origens reconciliadas. Sem nova medição computacional, unificação de QGK ou mudança de instrumentação neste recorte. Em paralelo houve consolidação em Android de leitura limitada do property_info, com dois consumidores e posse do arquivo definida em cada um.

## Reconciliação das posições 371–415

As linhas individuais abaixo e a fila original preservam a análise anterior. Nesta rodada o grafo e a fonte distinguem o método movido de doctor para apk_input (376), o ponto de observação do worker (408) e Check::new (414, linha 51) de Finding::new (linha 26). Para 396, só o grupo de verificação de arquivos usa o contador atômico com participantes limitados e restauração da ordem. O supervisor em 391–393 drena dois fluxos enquanto espera o processo. O transporte de contexto em 388–390 preserva a identidade local. Os três mecanismos têm requisitos diferentes.

397–398 revelaram dez aberturas de leitura idênticas em Core e quatro em Subsystems. [A primitiva de Platforms](../../../src/platforms/macos/private_files/path.rs) substitui as 14 sequências sem mudar as verificações locais de versão, digest ou tipo. O_NOFOLLOW aplica-se ao componente final. Permanecem distintos openat, escrita e append. O inventário de [R241-PATHOPEN1](../../../tests/reconstrucao/path_open.py) lista os métodos. O teste nativo verifica leitura, descritor, link final e ausência.

Separação dos resultados. 45 origens examinadas. Custo sem benchmark. Uma duplicação de host consolidada e auxiliares de captura de teste reunidos em Android. Uma migração interna de Core já existente reconciliada, nenhuma nova divisão. QGK sem alteração. Quatorze consumidores de host migrados. Nenhum incremento de instrumentação. Provas focais e pendências no diário.

## Solicitação visual e volume

356–358. Os acessos a app e installed usam o valor admitido e o descritor emprestado. A recuperação do cache também consulta app. Em admit_direct, os três controles cercam duas operações capazes de mudar a validade do estado observado. Preservados tanto os controles quanto a medição open.installd_receipt.

359–363. Os quadros de solicitação, despacho, armazenamento e término têm tamanhos e critérios distintos. A ordem da confirmação inicial, término e descarte e o vínculo ao mesmo processo impedem executar as confirmações simultaneamente. Perda do proprietário tem resultado próprio. A duração de receive_once é explícita.

364–366. O cache é ligado à sessão e consumido uma vez. Além de authorize, product::decide pode solicitar a decisão. acquire valida o digest antes da aquisição de código. Nenhuma mudança no custo foi medida.

367–370. Lease::settings detecta arquivos transitórios, lê tabelas limitadas e confere novamente as versões e o vínculo. A ausência de config é permitida. acquire e existing convergem em lock_root sem reabrir o descritor já selecionado. A exclusão depende da descrição aberta. Não há razão para introduzir outro gerenciador de locks.

O recorte acrescenta 15 leituras individuais. Em paralelo d8a802d0 retirou de Foundation a grafia do UUID de boot, usada apenas em ashmem. Os dois chamadores mantêm regras distintas de versão e origem. A validação de dígitos permanece em Shared. Sem mudança no QGK, no agendamento ou na instrumentação. UWlefVzh cobre o conjunto de testes de solicitação e volume, sem alegar execução de todos os métodos.

## Partes, atualização e confirmação

346–351. Em splits.rs, refused produz InvalidInput. authenticate e member conferem identidade, versão, certificados, ABI e partes antes de complete verificar os tipos exigidos. read usa read_source para arquivo avulso e, em diretório, aplica a sentinela de excesso, ordena e exige uma base. of reconstrói os mapas para with_code. O erro PermissionDenied local em update.rs não chama splits::refused apesar da aresta do grafo.

352–355. settle e leave_only seguem a versão persistida e conferem identidades antes da remoção. installed em c8cb1933 passou a compartilhar read_apk_prefix com read_stream e verify_file_with_digest. O leitor Android limita os bytes à fronteira com uma sentinela. Reserva, cache, posição do descritor, tradução de erro, autenticação e decisão de substituir continuam com os consumidores. replace_code preserva a autorização e o volume. APKR2 comprova ordenação em fonte, sem executar replace_code.

Em 7fbee14a, MonitorResults e receive_once passaram de Foundation para contracts/completion. As quatro funções surgiram depois da fila original. A movimentação interna conserva os corpos e remove monitor_results.rs. LaunchSlot permanece em Foundation. Concurrency e Binder agregam resultados. Dispatch, companions, telemetry/session e Android Activity recebem confirmações. Dois vínculos Android → Foundation removidos. Não há executor novo, mudança de prazo ou de ordem de encerramento.

Indicadores deste recorte no Core. Dez origens revistas e quatro funções adicionais inventariadas. Custo sem medição de desempenho. Uma leitura limitada unificada em Android. Um contrato realocado no Core. QGK sem serviço novo. Três consumidores da leitura e seis da conclusão. Instrumentação sem incremento. [Validação focal](../../progress/engineering-log.md) separada da cobertura.

## Abertura e provisionamento

319–333. A janela é validada antes da escolha do ambiente. A política de container precede launch_installed. A recuperação de sobras ocorre depois dessa chamada. Para os demais ambientes, a recuperação antecede subject e check_regime. A fonte confirmou launch_request também em open_or_show e launch_profiled. Preparar a instalação parada pelo caminho de laboratório e instalar via launcher mantêm critérios distintos. bUJTllS1 inclui quatro testes de estado pendente executados com o binário MEKb9Edu anterior às últimas alterações de Shared. O recorte não mede tempo de abertura.

334–345. A combinação de inventário, partes e imagem de sistema passa por with_code e with_product no provisionamento e na substituição do código. A reserva da pasta e a concessão de volume delimitam a publicação. finish_runtime não pode apagar um runtime já renomeado em resposta a falha posterior de sincronização. Em cxIz9haW, DIR3 exercita finish_runtime e prepare_runtime, DC3 cobre a leitura de origem em rebind e reopen com o produtor do registro substituído por dublê. Nenhum desses casos valida o provisionamento completo. Os quatro métodos suplementares read_origin, pending_package, pending_directories e finish_runtime estão registrados separadamente das posições históricas.

## Texto hexadecimal e consumidores

A gramática textual antes em Foundation passou para Shared em f272f208. Foundation preserva os nomes e a estrutura de UUID. A admissão Android importa a mesma implementação sem depender de Foundation para essa gramática. A validação aceita apenas os bytes ASCII 0–9 e a–f na largura pedida. A decodificação que admite maiúsculas tem contrato diferente. O histórico de hex_digest na posição 306 permanece ligado a f4b92f86.

Os três recortes falharam antes da transferência (YBCUgwrx, mWtc8nOq e aKwSMV5y). Piloto comum mDpLgoUn, 18 testes do Core em 5gpXy0wP, dez Android aprovados em In4jAbbA e controle restante aprovado na repetição 4Dj5vRXb após incluir as dependências reais de identity e selinux no piloto. O relatório de migração 1fHdRexa não encontrou os dois pilotos novos antes de entrarem no índice Git. A repetição 263v5Lil passou. A prova integrada continua pendente.

## Identidade de instalação

Na reconciliação 300–318, a posição 306 corresponde à migração histórica f4b92f86 para foundation/identity.rs. O método de comparação da assinatura é utilizado por new, verify_pending_app e install. verify_receipt chama check_installed. A leitura privada de origem que rebind e reopen compartilham ainda requer registro suplementar. Os três casos llMMuqNw discriminam origem, geração, proprietário, metadados de assinatura e compatibilidade de recibos legados. Não exercitam individualmente os 19 métodos.

## Reconciliação de abertura

Posições 293–299. O grafo confirmou os sete conjuntos de chamadores da revisão anterior. Os contratos de abertura, instalação e vínculo no worker têm evidências de entrada distintas. R247-SNAP1 cobre a leitura estável usada pelo worker. A prova da política completa e dos demais caminhos de admissão segue pendente. Sem alteração funcional nesse conjunto.

Cinco métodos adicionais foram reconciliados com a árvore atual, sem aumentar a contagem de origens. Os pilotos PW5–7, PUB1 e ENV2 passaram em j9jbjcdW. A criação de candidates remonta a f31cfcd3 e a troca da coleção a ed2f8241.

## Ambientes e raiz de suporte

278–292, `visual/environment.rs`. As duas funções `open` têm contratos diferentes. A administração lê sem criar. `Area::open` mantém a trava do ambiente ao abrir o pacote e compara a identidade do diretório depois da aquisição. `check` verifica o APK antes de reservar o ambiente. A remoção e a recuperação dependem da posse dos volumes. As quinze decisões e os consumidores estão em [fase_core.tsv](indices/fase_core.tsv). O predicado extraído `valid_name` tem limite de 64 bytes e permite sublinhado depois do primeiro byte, diferente da gramática dos perfis de atividade.

Em 649fecb6, Shared, Interfaces e Subsystems concordaram com `core/constants/paths.rs` como dono do prefixo relativo. Display, ambiente, instalação, armazenamento, contas e microG mantêm a escolha de HOME e as folhas. A abertura gerenciada percorre cada componente com o descritor anterior, UID e política de criação originais. A constante PLACE de teste no container permanece uma referência literal independente. O cache de assinaturas conserva o protocolo por descritor e as fixtures.

R241-SUP1 falhou por constante ausente (Ubuq1r1f) e R241-SUP2 por ausência de delegação (HRZZOPpL). Verdes YB3RtLoS, zK3RIMY8 e ILepkx6v. O registro inicialmente recusou o módulo tests, corrigido para reconstrucao (xkVubuKA). Revisão de métodos e migração lexical registradas separadamente. Sem alteração de QGK, telemetria ou otimização medida.

## Reservas e recuperação

Posições 266–277 em `container/transaction.rs`. A transação pertence à composição do aplicativo. O hospedeiro fornece a operação exclusiva de arquivo. A decisão de quais notas permitem publicar ou retirar uma instalação depende do protocolo do container.

- 266–269. `denied` uniformiza a recusa, inclusive em `for_directory`. `same` compara o diretório reaberto com a identidade fixada. `for_directory` vincula a nota ao nome e aos metadados da reserva. `create` grava a nota antes da transição.
- 270–273. `matches` trata nota ausente ou inválida como divergência e propaga outros erros. `require` exige correspondência. `move_exclusive` confere também a origem antes da renomeação. `release` revalida antes de apagar a nota. Essas consultas protegem momentos distintos da operação.
- 274–277. `install` prepara e publica sob reserva. `hide` reserva a origem retirada e libera a própria nota se a transição falhar. `discard` exige posse antes de descartar a árvore. `recover` restringe a limpeza às folhas reconhecidas e confirmadas.

A revisão de Shared confirmou 29 posições de publicação, retirada e transação. Corrigidos os consumidores de `publish_silent` e `denied`. A evidência QjK1OMcy cobre troca e perda de reserva entre 53 testes de grupos distintos. Não há prova nominal para cada método. Nenhuma alteração de QGK, instrumentação ou desempenho neste recorte.

## Publicação e armazenamento

Posições 252–265. O agente de Subsystems confirmou a API pública existente de environment, Shared confirmou a regra do componente de volume e Interfaces identificou parser de links em Settings sem vínculo com a crate. Coordenação decidiu reutilizar environment::container_package no Core. O teto já é parte do manifesto do container. Mover a regra de volta ao Core inverteria a dependência de environment. A gramática Android continua em admission. O protocolo entre sessões verifica texto UTF-8 não vazio com limite próprio e não foi convertido em validador de pacote.

- 252 matches_set. Confere digest da base, quantidade e igualdade ordenada de nomes e digests das partes.
- 253 are. Projeta as partes emprestadas para essa comparação nas rotas comum, em uso e silenciosa.
- 254 listed. Transfere a descrição dos splits ao recibo por cópia de nomes e resumos, sem transferir as imagens.
- 255 abis. Une as arquiteturas das partes à base para registrar inventário único em ordem estável.
- 256 publish. Publica a base antes das partes no diretório recebido, respeitando a política de substituição.
- 257 forget_runtime. Invalida somente a configuração descartável. Preserva o inode do lock e o registro do launcher legado, sincronizando o diretório quando muda.
- 258 publish_silent. Verifica diretório atual e recibo versionado após adquirir a reserva. Revalida armazenamento no caso idêntico, grava atualização somente se o alvo ainda coincidir.
- 259 update_in_place. Toma exclusividade do container e volume antes de reler o recibo. Se o conjunto já coincidir, verifica e registra a localização.
- 260 write_update. Exige identidade compatível e versão admissível. Gera novo diretório antes do recibo e verifica o resultado persistido. A ordem mantém o manifesto anterior como referência até a publicação.
- 261 publish_with_options. Separa atualização permitida, repetição idempotente e criação. Uma primeira publicação usa staging reservado, recibo, reabertura e sincronização antes de disponibilizar.
- 262 storage_of. Prepara armazenamento do usuário e diretórios por pacote. Somente uma raiz nova recebe diretórios iniciais.
- 263 storage_root. A medição de ocupação abre a raiz existente sem criá-la.
- 264 shared_storage. O caminho de execução resolve o HOME e delega a preparação à mesma rotina.
- 265 forget_storage. Na retirada e redefinição tolera ausência e preserva erros de acesso ao remover a área do pacote.

Arquitetura e migração. Nove consumidores do predicado em location (quatro), publication, removal, pending, installation_identity e administration. O décimo, install_rules, usa PACKAGE_LIMIT após verificações anteriores para preservar a causa específica. Retiradas dez cópias do teto. Nenhum novo serviço, evento ou alteração de QGK. Não há medição de desempenho neste recorte.

R247-IDT3. 2x5PRpOz identificou quatro validações locais em location. elAxL4lc mostrou que os pilotos extraídos ainda não tinham o contrato. 19u3yNTX passou 43 testes com o predicado real incluindo 230 e 231 bytes, formato inválido e nome reservado. QjK1OMcy passou 53 nativos no grupo Core, environment e Linux. d163uwiH e ttujoUbc passaram migração e consumidores. JTcYG2Pz conserva as 16 diferenças de inventário. Próximo 266, transaction::denied.

## Prévia e inventário de containers

Posições 240–251 da seleção original. O [registro por identidade](indices/fase_core.tsv) distingue os métodos originais inclusive os cinco leitores auxiliares do inventário fora desse intervalo.

- 240 Received.read. Recebe base e partes, rejeita uma parte isolada, usa o digest dos bytes inspecionados e delega a autenticação ao domínio Android. A coordenação da seleção permanece no Core.
- 241 digest. Compõe a identidade do conjunto na ordem dos splits. O mesmo contrato serve à observação de mudanças.
- 242 complete. A instalação confere partes requeridas. A abertura de um conjunto já admitido preserva o contrato anterior.
- 243 preview_install. Mantém descrição e impeditivos separados de autorização. O tempo de vida dos buffers é uma oportunidade para a etapa posterior. O piloto experimental fica fora da árvore.
- 244 existing_for_preview. A consulta opcional de versão, instalador e assinatura serve apenas à apresentação.
- 245 silent_update_from_store. A operação efetiva exige alvo versionado e revalida origem, assinatura e versão. Não reutilizar a projeção opcional como prova de autorização. A faixa de package_source possui política diferente da rejeição CLI. Decisão numérica ainda pendente.
- 246 check_stored. Na instalação a base é conferida antes dos splits e seu descritor é liberado.
- 247 others. Fornece um iterador sobre os mapas ordenados pelo recibo. O consumidor escolhe quanto tempo os conserva.
- 248 verify_splits. Interrompe na primeira falha e libera cada mapa após conferência.
- 249 admitted_splits. Ao abrir, retém os mapas necessários após validar a identidade no mesmo recibo.
- 250 installed_now. changed_packages instala observadores antes das leituras e mantém descritores inclusive para diretórios incompletos. Registro posterior à leitura perderia mudanças intermediárias.
- 251 container_states. Enumera diretórios e relocações por nome, preserva prioridade do caminho canônico e propaga falhas de permissão. Compartilha seleção dos candidatos com installed_now sem abrir observadores para simples listagem.

Revisão original até 251/454. No registro comum do coordenador há 60 pareceres em 985 identidades, com 16 já conferidos pelo agente de Shared. Arquitetura e consumidores sem nova migração neste recorte. Reutilizadas as operações de leitura admitida e de enumeração. QGK e instrumentação sem mudança. Nenhuma otimização nova. Validação de grupo nK9RA6b8 com 12 pilotos de aprovação, conjuntos de APK, admissão, prévia e propriedade. Sem execução Android integrada. Próximo 252, publication::matches_set.

## Reset e vínculo visual

XBM9WqCI passou cinco testes nativos, incluindo dois de vínculo. O responsável por Shared conferiu as 16 posições iniciais de fase_core.tsv, responsabilidades e evidências em vAsphF0z, S8vHFv5x, XJOrRgnI e XBM9WqCI. A fonte complementa o grafo em idle, launch e Marker::new. Os testes por grupo não demonstram execução individual de todos os métodos.

Fila 231–239. GitNexus em 678366da e fonte de 71174b51. binding_check permaneceu idêntico e o commit intermediário alterou somente o cálculo de uso e a descrição no arquivo de administração.

- 231 reset_app. A CLI encerra a execução em segundo plano após validar o nome. Só esquece armazenamento após reset bem-sucedido.
- 232 reset. Recupera pendências, toma exclusividade e mantém os volumes durante as renomeações, sincronizando recibos antes de dados. A ordem permite recuperar interrupções. A remoção aguarda as renomeações e mantém os descritores.
- 233 collect. Recolhe apenas entradas de remoção reconhecidas antes de adquirir os volumes.
- 234 opened. launch grava a última abertura em segundos Unix como atributo. Uma falha de registro é diagnóstica.
- 235 launcher. Após construir o intent confere componente, pacote e UID da aplicação. A igualdade do nome isolado seria insuficiente.
- 236 permission_differences. Na projeção comum evita comparar campo a campo a própria fatia. Em listas distintas compara conteúdo. Só coleta os nomes da segunda lista em caso de divergência. BTreeSet mantém ordem e unicidade. Cada autoridade resolve a definição e verifica o próprio UID.
- 237 permission_equivalence. Reutiliza solicitações no produto comum, recalcula para low RAM e dispensa registros apenas se ambas estiverem vazias. Libera a imagem antes de instalar no registro de diagnóstico.
- 238 note. Somente falhas alocam texto por contrato.
- 239 failures. verify_pending_app mantém diagnósticos de provider, launcher, permissões e compatibilidade visual. Independência dos erros preservada inclusive sem propriedades.

Custo e duplicação — seis projeções de nomes passaram a três para três solicitações iguais, inclusive em listas alocadas separadamente. Mantidas duas consultas e duas verificações por autoridade para os dois nomes distintos. Instrumentação — contador em R249-P1. Arquitetura, consumidores e QGK — sem mudança de proprietário ou concessão. Validação — wCWi5Ybc vermelho, GJV76h29 verde com nove pilotos. Hkf2GyKF formatação, Gx7Kqzko migração e 6b9FIblg consumidores passaram. GmqlqGuo mantém as 16 divergências históricas. Próximo 240, container/approval.

## Medição de armazenamento

Validação nativa y6ejNAn3 com três testes aprovados. A atualização do GitNexus falhou em C0rie3Di e FD8VDDW6 no componente nativo e passou em C69wzeq3 com GITNEXUS_WORKER_POOL_SIZE=1. Busca e arestas da Store confirmadas em 678366da. O analisador limitou os candidatos a pontos de entrada. A ausência de aresta não exclui consumidores.

A consulta de consumidores e impacto usou 76445940 após duas falhas nativas do analisador em 678366da. O Context Mode confirmou código e piloto de administração idênticos entre as duas revisões.

- 220 measure. Percorre entradas por descritor, soma tamanho lógico e quantidade e tolera desaparecimento ou permissão negada por entrada. Uma fila paralela mudaria a pressão de descritores e a ordem de falhas.
- 221 environment_usage. list_json mede cada ambiente existente. Mantém a ordem e omite somente o que desapareceu.
- 222 part. Empresta a raiz fixada e detém apenas os filhos. Distingue ausência de erro de permissão.
- 223 data. O volume anterior só entra quando data está ausente. Um diretório vazio presente não autoriza a troca.
- 224 occupied. A consulta Android separa código, dados CE/DE, cache e cache externo. Reutiliza o último componente nos dois caminhos locais e passa uma fatia menor para a árvore externa inteira. Mantém a reabertura por componente e a inclusão dos caches na contagem dos dados.
- 225 listening_at. describe verifica o endpoint anterior quando o container ainda não possui dados. Só a ausência do diretório vira falso.
- 226 describe. Mede o total e a subárvore separadamente. A primeira passagem tolera certas falhas por entrada que a segunda deve propagar na raiz. Transfere digest e detalhes do manifesto consumido sem clonar a String.
- 227 installed_app. Valida nome antes de localizar o container e procura o launcher no HOME. Uma consulta isolada conserva o erro de ausência.
- 228 installed_apps. Pré-aloca pelo total de nomes e descarta entradas removidas entre enumeração e descrição. Compartilhar o descritor pai mudaria a observação de trocas durante a enumeração. Reavaliar com teste de substituição e medição de aberturas.
- 229 checked. A instalação, a redefinição e a remoção compartilham a validação Android e o teto local de 230 bytes.
- 230 missing. Tradução localizada de NotFound. Os demais erros seguem intactos.

Revisão até 230/454. Custo — R241-AD1 passou de sete alocações novas para zero com I/O simulado. Duplicação — eliminadas concatenações repetidas e uma cópia de digest. Arquitetura — composição específica de CE/DE e armazenamento compartilhado permanece na administração. Nenhuma migração de consumidor ou política QGK. Instrumentação — contador isolado, sem novo evento em runtime. Validação — 3y4oi1il vermelho e TvMWgB0i verde com cinco pilotos, incluindo volumes em disco privados. Formatação x3ttTZBN, migração icwj90Da e consumidores oODfiIGC passaram. BxXbDIMl preserva as 16 diferenças do inventário.

## Partição da Store

Fila original sobre 76445940. GitNexus liga share a map, config_path à validação do manifesto e found a scan. A fonte confirma a criação tardia em readiness, o uso de map no lançamento direto e a sondagem do JAR em libraries e compatibility.

- 215 map. No lançamento direto obtém o caminho do pin da fonte com package_cache::stored_blob. Mantém tamanho, digest e diagnóstico no consumidor.
- 216 share. Abre sem seguir o último link e sem esperar um escritor, verifica tipo e lê até tamanho mais um. Confere os mesmos bytes que copia para memória compartilhada, completa a palavra final e libera os recursos graváveis antes da entrega. Uma segunda leitura criaria risco de divergência entre conferência e cópia.
- 217 config_path. Percorre segmentos de caminho e de alias por linha. Rejeita formas ambíguas e árvores de configuração não inventariadas. Essa política de produto difere da escolha de uma partição por digest.
- 218 Marker.new. O scanner inicializa sob demanda 256 deslocamentos por marcador. Guarda a ocorrência mais à direita antes do último byte e reutiliza a tabela entre linhas.
- 219 found. Marcador vazio não casa. Até três bytes usa janelas, acima disso salta segundo o byte final. A busca é local e mantém a ordem de leitura dos registros.

Revisão até 219/454. Arquitetura — package_cache::blob_parts define a partição. Migração — blob mantém a chave com barra inicial, map e has_stored_blob compartilham o caminho local. Duplicação — três cortes do digest se tornaram um. Custo — extensão do mesmo PathBuf no lugar de dois joins intermediários, sem medição de tempo ou RAM. QGK — nenhuma mudança. Instrumentação — guarda R248-WCM4 ampliada para constantes maiúsculas e três prefixos reais de dois caracteres em raiz sintética com espaços. Sem evento no runtime.

Validação — 2d204Ir7 detectou os três donos. lmt93nZz passou 16 pilotos. S8vHFv5x passou 16 testes nativos e ignorou oito, sem contabilizá-los. Formatação 3z546KqG, migração eFPPqjKK e consumidores HVAmhDgn passaram. TpTgjApr preserva as 16 diferenças históricas. Próximo 220, visual/administration::measure.

## Startup e identidade decimal

Fila original 196–214 sobre df2bef16. O grafo mostra check e publish_checked em check_build, e measure em Record.finish. A fonte completa arestas ausentes do grafo entre CLI, janelas, supervisores e observador.

- 196 Snapshot.new. Uma passagem por árvore soma memória e threads. FD ausente invalida só o total de FDs.
- 197 Record.idle. dispatch e window iniciam a inspeção antes de liberar a retirada. OnceLock compartilha inclusive a falha. Erro de regiões compartilhadas permite o restante da amostra.
- 198 Observer.add. Move a árvore apenas no primeiro pico ou ao superá-lo.
- 199 observe. Por amostra percorre a população, distingue PID e instante de criação e copia máximos individuais em BTreeMap. Máximos de threads e FDs independem do pico físico.
- 200 launch. Uma thread de escopo por medição desconta o custo da coleta do período de 100 ms. O fechamento do emissor interrompe a espera e o join antecede a entrega. Um pool mudaria a população medida.
- 201 Observer.finish. Exige repouso de dez segundos, processo vivo com identidade coincidente e amostra prévia. A árvore ociosa só é copiada se também representar o pico.
- 202 Window.record. A fase de prévia toma o registro emprestado somente em medição.
- 203 seconds. A janela usa o prazo interativo, dez segundos na medição e zero em segundo plano. O apresentador Swift também agenda dez segundos. Reavaliar os dois lados juntos se o protocolo mudar.
- 204 argument. Comando e adaptador codificam a medição como -1. O prazo local não substitui esse sentinela.
- 205 invalid. Erro comum de dados inválidos construído apenas na rejeição.
- 206 services. A inicialização registra uptime uma vez e recusa publicação repetida.
- 207 spawned. A captura após spawn confere a identidade não nula antes de associar o PID à janela de tempo.
- 208 collect. Após aposentadoria dos escritores, lê dois arquivos regulares privados, limita a leitura e revalida versões e diretório antes de publicar. A releitura dos metadados detecta substituições.
- 209 Record.finish. Valida ordem e início positivo antes dos intervalos, isola retirada e delega a confirmação da população ao observador.
- 210 HostMemoryObservation.current. Antes e depois da abertura calcula páginas livres sem especulativas por subtração verificada. Falha preserva ausência.
- 211 entry. A CLI guarda o resultado do relógio antes do parsing sem impor sucesso a comandos alheios.
- 212 measure. Os dois caminhos de bench cercam o lançamento visual com o observador. Paralelizar as leituras anterior e posterior destruiria a ordem medida.
- 213 power_mode. A CLI consulta o estado ao emitir o relatório e conserva o marcador de indisponibilidade.
- 214 parse. Uma passagem por fluxo valida quatro marcos do broker, primeiro quadro e sequência de retirada. O PID canônico vale nos dois fluxos e o quadro decimal deve coincidir com o recebido.

Revisão individual até 214/454. Arquitetura — foundation/identity agora fornece matches_decimal. Migração — package_list::check_build e startup::receipt::parse. Duplicação — retirada a closure de packages.list e as conversões em String de PID e quadro. Custo — duas alocações novas passaram a zero na entrada válida isolada, sem extrapolar tempo ou RSS. QGK — nenhuma política movida. Instrumentação — reutilizado FRESH_COUNTER, sem evento adicional no processo medido.

Validação local — R241-CI2B vermelho ILEtbgP7, verde XJOrRgnI com 15 pilotos, sete testes nativos vAsphF0z. Controle de grafia com sinal, zero inicial, divergência e excesso de faixa. Formatação O3QGblo8, migração gLZZl37i e consumidores 2yusCedy passaram. XIZkpoVZ conserva as 16 divergências de 9uYcVHMb. Sem bateria integral. Próximo 215, system_fonts::map.

## Adaptador e auxiliares da sessão

- 183 execute. A entrada de diagnóstico valida o nome, o digest e a coorte visual antes de construir os caminhos. A seleção pública continua separada.
- 184 endpoints. Cria três pares de canais privados, um por função, na ordem de herança do adaptador.
- 185 prepare. Por fase monta o comando, retira chaves herdadas e publica somente a seleção de captura válida. As cinco chaves fixas já não requerem formatação individual. A verificação do apresentador é restrita à prévia.
- 186 authorize. Sem canal não há envio. Na prévia com entrada envia primeiro o registro do catálogo. A concessão visual usa as mesmas decisões do avaliador de Binder.
- 187 executable. Em auditoria preserva a prioridade do contador sobre o script. O caminho normal seleciona a janela da build.
- 188 counter_schedule. Percorre apenas a quantidade solicitada e recusa excesso, atrasos fora de faixa e sintaxe inválida.
- 189 counter_load. As opções de auditoria continuam condicionadas a alvo e intervalo válidos. O modo settle impede cronograma explícito.
- 190 Asset::path. O cache da instalação guarda apenas o caminho. Os programas de auditoria continuam no diretório de compilação.
- 191 Asset::verified_path. A cada uso compara tipo, tamanho, blocos e EOF, inclusive após reparo. Ausência e divergência apontam para OUT_DIR ou instalação conforme a origem. Sem fallback para outra imagem. O apresentador direto e o adaptador chamam o verificador. A biblioteca web depende do canal de páginas.
- 192 spawn. Confere a presença conjunta dos canais e do avaliador antes de spawn. O comando é descartado antes de observar o processo. Três observadores independentes já acompanham controle, UI e instalador.
- 193 collect. Publicação e autorização podem falhar. A coleta ainda espera o processo e os observadores antes de avaliar a saída e retirar os logs temporários.
- 194 work. Empresta a árvore temporária quando presente e usa os logs da sessão nos demais casos.
- 195 session. Coordena criação, projeção, avaliador, spawn, autorização e coleta. A autorização fecha o canal antes da espera. Não há motivo para um executor global neste trecho.

Arquitetura e consumidores. As chaves de sessão e a entrada da captura estão em constants/environment. Um adaptador migrou e cinco construções temporárias saíram do laço. Sem nova opção de Settings, migração de política QGK, evento de telemetria ou medição de latência.

Validação. ykpTgWTu estabeleceu nove pilotos de referência. qNChRC5n reproduziu o diagnóstico sem orientação e a construção dinâmica de chaves. YmM4LhFG passou nove. A fixture de instalação 53yU61iZ precisou das constantes de abertura da fixture FIFO. tNAZXsM6 passou 11, inclusive rejeição da imagem local quando a instalada falta. TDHmbRl4 passou 13, com direct_files_match_consumers ignorado por depender de insumos fixados. Formatação 0hrjzG3h, consumidores r7Bkhavd e mapa TZvTjsTp passaram. Inventário 9uYcVHMb mantém as 16 divergências anteriores. Sem reinstalação, integração completa ou M00.

## Medição e projeção APEX

### Revisão individual

- 166 Scope::drop limpa ACTIVE na thread local, inclusive ao sair com erro. A medição explícita termina antes da segunda consulta de uso. Uma medição aninhada continua inválida.
- 167 pinned abre a origem e delega a conferência ao perfil de sistema por objeto.
- 168 verified_inventory lê entries.tsv com sentinela de tamanho e compara o digest antes de interpretar linhas. Compartilhado entre visita e montagem.
- 169 documents seleciona um diretório para compatibilidade ou permissões.
- 170 library_documents entrega permissões antes de sysconfig numa única visita, sem intercalar os grupos.
- 171 document_groups agrupa XML por prefixo e valida apenas os documentos selecionados. A ordem interna é a do inventário.
- 172 Payload::tree abre a árvore sob demanda uma vez por módulo e visita. O descritor não atravessa requisições.
- 173 row_fields verifica aridade sem vetor. O separador continua definido pelo chamador.
- 174 module_record compara o nome com a posição esperada e entrega cinco campos emprestados.
- 175 visit_files percorre os quatro módulos e recusa linhas de módulo excedentes. A seleção por callback evita manter todas as árvores abertas.
- 176 visit_apks abre só arquivos APK e preserva o caminho do módulo para o consumidor.
- 177 entries passou a append_entries na produção. Verifica tipo, rótulo, digest e igualdade dos filhos esperados e presentes. O adaptador entries de teste mantém a suíte original. A saída parcial permanece local e é descartada se a validação falhar.
- 178 write_new cria os recibos sem sobrescrever arquivos existentes.
- 179 replace verifica arquivo regular e vínculo único antes de truncar. A abertura difere de write_new.
- 180 active_names produz ART seguido dos módulos fixados. Compartilhado com a projeção de pacotes.
- 181 inventory escreve TSV e XML na mesma passagem e formata o caminho sem uma String por módulo.
- 182 stage é chamado pelo domínio direto dentro de reuse::measure. Reconfere entradas e registros antes da publicação. A ordenação das escritas e o congelamento final ficam na montagem. Paralelizar essas operações exigiria separar resultados e preservar a ordem da publicação.

### Indicadores independentes

- Custo e duplicações. O texto da base é liberado após a separação. A projeção escreve em kept com capacidade inicial da base e deixa de copiar quatro textos temporários. R247-AP-BUFFERS mediu sete alocações novas antes e duas depois, sem contar realocações. R247-AP-APPEND exige duas alocações de controle numa fixture com destino reservado e verifica os bytes anteriores.
- Arquitetura e consumidores. stage migrou para a escrita direta. Nenhuma responsabilidade nova transferida de outro subsistema, nenhuma política QGK ou configuração nova. A instrumentação existente conserva a fronteira da etapa apex.
- Validação. Vermelhos inDr61Ny e lWOHxQ5o. aV0HmP1A passou dez pilotos. jqrgYX9U passou sete testes nativos, incluindo limpeza após erro e recusa de arquivo extra, alterado ou link. Sete provas com insumos específicos ficaram ignoradas. Formatação GhaCbD6w, mapa 9ymmdxaA e consumidores DHDp4tcc passaram. zvn59q4I mantém as 16 divergências do inventário anterior. Revisão independente e integração pendentes.

## Manifesto do regime

- 162, manifest. A coleta de sessão sem lançamento visual emite o manifesto sem ofertas.
- 163, visual_manifest. A prévia visual em collection.rs delega com o aplicativo admitido. A presença do classificador depende do perfil visual e do regime.
- 164, manifest_with_offers. O domínio direto transmite o iterador na ordem de publicação, sem coletar nomes em outro vetor.
- 165, describe. Por emissão, escreve as listas, os motivos e a referência à matriz B2 no mesmo destino. As categorias continuam separadas por regime.

Arquitetura e consumidores. A composição do Core conserva a política de serviços. A escrita de listas pertence ao codec JSON compartilhado. O novo write_quoted escreve no destino do chamador e também atende quoted. Removidos o formatador local de listas, a concatenação por elemento e os textos temporários de motivos. Nenhum mecanismo QGK novo. A observabilidade continua pelo manifesto existente.

Custo e validação. R241-REGIME1 usa o corpo de produção e o domínio real com seleção simulada do classificador. dxbkk0Up precisou corrigir a localização do módulo de teste. qQ5QlCNc mediu 10 alocações e 15 realocações. fcXCGyur e 2L3n3HRG mediram 1 e 0 sem ofertas. O piloto verifica bytes exatos, 64 ofertas, ordem, escape e as duas escolhas do classificador. N3FTsY1t passou 20 casos e ignorou direct_files_match_consumers, dependente de arquivos fixados. DjV5PyNw detectou o novo campo do worker sintético da revisão 149. O piloto exige a linha exata na posição 289 e verifica os 33.378 bytes anteriores pelo mesmo SHA-256. A prova de privacidade do campo child permanece. 2L3n3HRG passou 21 pilotos.

Mapa e2mW69lv e consumidores ENivyKYL passaram. KdpTdurz conserva as 16 divergências do inventário. Rustfmt 17P5XQeD passou no regime e no codec. VDnY2kIV também apontou formatação anterior no módulo direto. Sem bateria integrada ou M00.

## Diretório de configurações

- 159, user_directory. O Core abre data/system/users/0 por componentes relativos ao volume. O caminho é reaberto para cada comparação. Lease continua a verificar versão e permissões adicionais.
- 160, settings_snapshot. Primeiro confere o titular do volume. A comparação de dispositivo e inode com o descritor retido precede a leitura limitada de settings_secure.xml pelo descritor.
- 161, provision. Executa Install uma vez. Até três Prepare, cada um entre duas observações. Uma escrita externa pode ocorrer entre tentativas. Manter as duas verificações por tentativa.

Reconstrução e consumidores. activity/user_settings.rs concentra a travessia, o limite das tabelas e a conferência de identidade. Session::settings e Settings::verify do Binder usam a mesma implementação que provision. A validação do volume continua com o chamador. A interpretação de áudio e mudanças permanece em Android. O caminho de volume conserva a verificação mais estrita de versão.

Duplicações e custo. Eliminados o método intermediário Session::user_directory e os leitores repetidos. O protótipo guardava metadados junto ao descritor e exigia adaptar o teste histórico. lIaDHpDl acusou uma divergência adicional. O formato final preserva File e as consultas de metadados. Nenhum ganho de latência alegado. Sem mudança no QGK, eventos ou opções de Settings.

Validação. NLhsLaKb vermelho, 1lr24pla com 45 aprovados e dois ignorados e 9KaKyfQC com nove pilotos. R248-USER1 cobre gravação posterior, volume diferente, excesso de tamanho de sistema e troca do diretório com conteúdo idêntico. O controle legado cobre links e limite da tabela segura. Ofhd38fD tem exatamente as 16 divergências anteriores de MyPZBNur. Mapa xhq3mrwz e consumidores 5q53YVNb passaram. eD0qCUJD aponta formatação do teste histórico em grants.rs, preservado. A revisão independente permanece pendente.

## Perfil embutido da Activity

### Revisão individual

- 155, hosted_base. Por construção de perfil, canonicaliza o destino, os essenciais e os logs. A área temporária vem do host. As regras de leitura e negação são específicas da execução. Consumidores profile, prepare e confinement.
- 156, profile. A cada worker compõe os diretórios privados e a visibilidade do armazenamento permitido. Preserva a ordem de negação, abertura de entrada e escrita do pacote. A raiz pode mudar entre chamadas.
- 157, SharedStorage::opener. quickcore/binding.rs usa a referência ao método que o grafo não resolveu. O par pertence à abertura. Cada oferta produz um token no instante da autorização.
- 158, WorkerSpec::command. Uma vez por worker direto, gerenciado ou acompanhante. Confere base.apk e vínculo antes dos endpoints. Mantém argumentos, ambiente explícito, concessão de descritores e ordem dos splits. Os três chamadores foram recuperados na fonte.

### Indicadores independentes

- Reconstrução. O serviço de configuração decodifica três campos imutáveis sem acessar o sistema de arquivos. A composição em activity possui o LazyLock e continua a entregar o perfil bruto ao adaptador de sessão. A raiz é resolvida por chamada.
- Consumidores. WorkerSpec e Plan gerenciado, Supervisor de ART, Plan do instalador e Service usam oito acessos tipados. Apenas a projeção dos argumentos é compartilhada.
- Duplicação. Removidos binder_domain::profile_path, dois closures de resolução e as repetições das chaves nos consumidores.
- Custo. Antes, cada opção buscava sua linha desde o começo. Agora o processo percorre o perfil uma vez quando há demanda. R249-CDN3 verifica três visitas mesmo após 32 repetições sobre duas raízes e preserva primeira ocorrência, espaços, CRLF, ausência e valor vazio. Sem medição de latência no aplicativo.
- QGK e observabilidade. Sem migração QGK, evento novo ou opção de Settings. A contagem é exclusiva do piloto.
- Validação. Vermelho 85cO3Q8Y, verde 8ye6sXYO. xkZaqm5p passou 61 e ignorou três provas de confinamento e arquivos fixados. IcRZQMwO compilou sem recursos padrão. K4c9y8JZ revelou imports ausentes de constantes e módulo externo nos pilotos. F13smXqe passou todos os 22 após incluir fontes reais. Mapa j0jWDeFh e consumidores aD7NrVf3 passaram. Inventário 2pvkAe96 conserva as 16 divergências de MyPZBNur. Rustfmt Z1FsqI8I passou no módulo novo. WkPBKuUB apontou diferenças de formatação nos arquivos existentes. Sem bateria integrada ou M00.

## Build 232 e supervisão

O binário local 0.23.74+232 depende de dois arquivos em `target/release/build/aether/7ee18fff609ef116/out`. Ambos estavam ausentes após a limpeza. A falha de abertura de org.fossify.notes indicava a ausência de aether-window. A comparação com 7e2cb2a6 confirmou os mesmos insumos Swift e build.rs. Recompilação conforme build.rs com xcrun swiftc para arm64-apple-macos14.0, apresentador `e2D5B8MH` e biblioteca `vXe95b11`. A primeira biblioteca `SC6EP9sf` tinha install name relativo. Repetir com caminho de saída absoluto. Os dois arquivos finais coincidem byte a byte com os conteúdos incorporados ao executável. A verificação do runtime permanece ativa.

Em `sXVGJBWP`, QuickCore exibiu o Notes com 99 quadros apresentados até a observação, sem sinal fatal observado. O ensaio de abertura não cobre uso de WebKit, edição ou persistência. AGENTS registra a dependência para limpezas futuras.

### Revisão individual

- 146 start_millis lê monotônico e boot por lançamento inicial ou acompanhante. Preserva ordem e conversão de regime.
- 147 memory_limit calcula o orçamento por criação do filho e restringe o pedido do ambiente. O diagnóstico deixa de reler a memória física e o ambiente.
- 148 killed conserva a margem de 16 MB e usa soma saturada no pico máximo. É um diagnóstico por proximidade.
- 149 PreparedWorker::spawn_observed registra tempo apenas com observador, instala o limite antes da criação e guarda o valor no Worker. Filho de teste sem imposição usa None.
- 150 require_live consulta o filho sem bloquear. O estado pode mudar entre a preparação e a liberação.
- 151 release_activity toma stdin uma vez, entrega o descritor emprestado e só escreve após aceite.
- 152 stop_after_drain confirma PID e sequência antes de parar o filho. A via gerenciada conserva o comando próprio.
- 153 serve valida identidade antes da apresentação, duplica o escritor antes da confirmação e posterga o sinal em segundo plano.
- 154 explain só consulta o término em NotConnected. Conserva erros não explicados e distingue saída normal de sinal.

### Indicadores

Core e custo mudaram com o estado do limite por worker. Uma leitura redundante removida no diagnóstico, sem migração adicional de consumidores ou política QGK. Sem evento novo, opção no Settings ou medição de latência. Display reutiliza espaço para caminhos de janelas conforme [rodada Android](rodada_android.md).

Controle vermelho `2uUfuX7L` com pico 2032 e limite original 2048. Seleções `QOIX21V5` (18 nativos) e `1SlEHrB8` (12 pilotos) passaram. O relatório `Pn0DqFWR` de 9c5fd37b ainda tem 32 de 34 requisitos sem prova. O grafo dessa revisão confirma cinco consumidores de start_sequence. Revisão independente e integração pendentes.

## Sequência de início da Activity

### Fila individual do Core

- 138, `InitialActivity::prepare`. A chamada em app_worker.rs recebe um pacote por abertura. Verifica UID, instalação e sequências da configuração antes de projetar idioma, disposição, compatibilidade e provedores. Os nomes pertencem ao bind e o manifesto permanece em packages. As sequências de configuração são distintas da sequência do processo.
- 139, `log_plan`. Por plano, publica dimensões, densidade e contagem, mantendo privados os valores de configuração.
- 140, `check_worker`. Encaminha ao mesmo Start::check_visual desde a construção e imediatamente antes da criação do processo. São fases distintas de admissão.
- 141, `may_use_network`. Consulta INTERNET com o UID validado para a projeção de raízes e para a entrega do canal ao processo. A decisão anterior não fica em cache.
- 142, `spawn_observed`. Valida aplicação e sequência antes das concessões opcionais, aguarda criação e confirma vida antes de montar Start. O adaptador spawn só existe em testes.
- 143, `ManagedWorker::start`. Em dispatch.rs recebe os endpoints em ordem, prepara o cliente e publica o PID após spawn. Timeout de escrita de 5 s apenas no controle.
- 144, `id`. Leitura do PID antes de mover o worker para a thread de supervisão. Sem cópia de contexto.
- 145, `supervise`. Cada operação consome um byte. Mantém entrega única de stdin, consulta não bloqueante e encerramento com confirmação. A thread já é concorrente com supervise_finish no caminho interativo. Não transferir seu canal para um pool global.

### Indicadores independentes

- Reconstrução e duplicações. O novo contrato `core/contracts/activity.rs::start_sequence` converte a sequência sem sinal para o domínio positivo de i64. Remove duas verificações de intervalo e unifica as conversões em três outras fronteiras. A comparação local de Worker::serve agora recusa também zero coincidente.
- Migração. VisualRequest::check_storage, InitialActivity::spawn_observed e Worker::serve preservam a recusa de permissão. Start::visual mantém InvalidInput. DrainedActivity::matches conserva o vínculo com o PID e devolve falso para sequência inválida. O método serve da fila posterior recebeu apenas a migração, sem crédito de revisão antecipado.
- Custo. [Android](rodada_android.md) removeu a normalização alocada dos predicados de mídia e reutilizou inline_list para argumentos de serviços. Sem alegação de ganho de tempo para a conversão.
- QGK e observabilidade. Nenhuma migração de política ou evento novo. Mantidos open.worker_spawn e o registro de supervisão. Nenhuma configuração no Settings.
- Validação. R248-SEQ1 vermelho `UPK5SD0J` por ausência da função. `49eGDcw1` passou 163 com um ignorado, incluindo 0, 1, máximo e valores superiores. `Sg6Htoep` compilou sem features padrão. `g6vcxdYB` expôs nome de teste fora do namespace exigido. Corrigido no módulo e no registro, sem alterar o seletor. `RfAc1sHo` e `UsS8v695` passaram (32 pilotos com controles de drenagem e de entrega). `Tg3pnZdj` passou o caso de atividade e parada do worker gerenciado. Mídia `lvSDaxjE` com nove aprovados e um ignorado, já incluídos no filtro amplo. Consumidores `zBVh7Vp8` passaram, mapa `n2DFXpzn` passou em `dYM1Qqsr` após inclusão no Git. Inventário `MyPZBNur` preserva as 16 divergências de `BM9ThFIZ`. Sem integração completa ou M00.

## Abertura direta e supervisão

### Revisão individual

- 133, `start_service`. Por processo auxiliar, abre saídas separadas e consome Command, liberando as cópias de endpoints do pai. O grafo encontrou seis chamadores diretos incluindo alocador e abertura. É o ponto comum existente para a criação desses processos.
- 134, `ReservedLaunch::open`. Por abertura, inicia installd, entrega as rotinas de inicialização de vold e dos endpoints à sequência de start. A parada de installd após a última inspeção e antes do alocador limita a vida da autoridade do instalador.
- 135, `installd`. Confere o alvo e prepara o comando selado, ambiente limpo, diretório e endpoints da sessão. O recibo é de uso único e pertence à abertura.
- 136, `start`. Reserva de janelas, vínculo e disponibilidade do host são revalidados em torno do registro, da projeção e do repasse de endpoints. Uma janela pode desaparecer e o canal de armazenamento pode mudar entre etapas. Não acumular resultados desses controles. A clonagem da instalação só ocorre com acompanhante. A geração da projeção depende do código admitido.
- 137, `RunningActivity::serve`. Por sessão, `activity.serve` foi localizado na fonte apesar da ausência da aresta no grafo. Delega prontidão e drenagem ao worker. Só registra reaped após a espera. O encerramento tenta parar alocador e vold mesmo se a primeira operação falhar.

### Indicadores independentes

- Core, duplicações e consumidores. Nenhuma extração adicional neste trecho. O grafo de 20c50f0f confirmou os dois chamadores de grant_channel. Publicar endpoints antecipadamente mudaria o protocolo. Não há medição de ganho de tempo ou RAM para paralelização.
- QGK e observabilidade. Sem alteração de política ou de eventos. Permanecem open.installd_spawn, open.app_projection, spawn e reaped.
- Custo Android. [Jobs](rodada_android.md) reutiliza inline_list e passa de três para duas alocações com 33 namespaces, mantendo 13 realocações. [Interfaces](rodada_interfaces.md) registra o delta das 55 funções dos arquivos de ordenação.
- Validação. `RZhTQan2` selecionou zero casos. Lista `8kEGMop3`, seletor exato `subsystems::android::activity::authority::tests::a_scheduled_job_runs_with_the_app_open_and_ends_as_the_app_says` aprovado em `5Hmz1nhk`. Nove pilotos de jobs em `XyukeucJ`. Sem nova prova integrada de abertura.

## Canais privados e produtores

### Revisão individual de DirectLaunch

- 125, `new`. Por abertura, `start` valida o worker e compara a identidade do diretório com o titular antes de guardar a referência à lease. Não reutilizar uma identidade antiga nem antecipar a reserva.
- 126, `facades`. `run` consulta o perfil por valor. Não cria o serviço.
- 127, `window_opening`. `attend` e `show` solicitam ao display as duas dimensões opcionais.
- 128, `desktop_extent`. Os mesmos consumidores pedem a extensão de três componentes. Manter a projeção própria evita confundir os dois formatos.
- 129, `app`. Os consumidores de apresentação usam a aplicação admitida de InstalledCode. A decisão de admissão continua no dono.
- 130, `arrivals`. Por domínio, `run` pesquisa os manifests até o primeiro com processo adicional. Sem produtor não cria canal. Um único produtor recebe o emissor por movimento. Só há clone para dois produtores.
- 131, `log_plan`. O grafo omitiu a chamada confirmada em `quickcore/mod.rs`. Mantida a delegação para o plano inicial sem duplicar o evento.
- 132, `reserve`. Consome a abertura, obtém o display privado e reserva janelas para a aplicação antes de entregar o par ao supervisor. Manter a ordem e a propriedade exclusiva.

### Indicadores

- Reconstrução e duplicação. Em 123–124 a função privada `grant_channel` substitui as duas sequências de criação, aceitação, herança e publicação em companions. O protocolo pertence à composição do lançamento. A primitiva de herança permanece no host.
- Migração. `grant_network` e `grant_neighbor_code` usam a mesma preparação, preservando chaves e servidores distintos. O grafo de d17e3660 confirmou também os quatro consumidores anteriores de `receive_once`.
- Otimização. R248-CAR3 em `HMLTrhPn` registrou um clone em vez de zero com apenas o outro produtor. `WK94oc7h` verifica entrega e desconexão nas quatro combinações. Sem estimativa de latência. Ver custos de [ordenação](rodada_interfaces.md) e [concessões de documentos](rodada_android.md).
- QGK e instrumentação. Nenhuma migração QGK ou evento adicional. Nenhuma nova opção de configuração.
- Validação. R248-CAR2 em `hZvrfrpT` falhou com E0425 e passou em `hdjYJJaL` usando UnixStream real e herança simulada. Verifica EOF após erro, ausência de publicação parcial e ordem entre aceitação e herança. Inventário `P8BuLZSG` com as mesmas 16 divergências de `BM9ThFIZ`. Consumidores `4E0kcQpz` passaram. Mapa `DbkgX0g8` acusou reconstrucao_bench.rs sem classificação. Suplemento corrigido, `YKFiEZiw` passou. Seleção nativa `8Qzdvsyb` com 221 aprovados e um ignorado, pilotos `ogJV8jQ9` com 40 aprovados. Settings `tAma1JF8` e Studio `Ig6LUgQf` passaram em cargo check offline. Rustfmt `cYwPUtVe` passou. Seletor `2ljBgFDT` passou após retirar a colisão do ID R249-DGR7. Sem M00 ou validação integrada.

## Espera por sinal único

### Revisão individual da fila Core

- 122, `Companions::start`. Uma vez por partida do acompanhante. Confere os workers vivos antes do preparo. Mantém endpoints independentes, concessões opcionais e `WAIT_FOR_ACTIVITY`. A criação precede o rendezvous Binder em `sync_channel(0)`. Liberar a Activity depende do sinal de prontidão e reter o worker depende do sucesso da liberação. O prazo de 12 s pertence ao chamador.
- 123, `grant_network`. Um par privado por concessão. O netd recebe sua ponta antes da herança do descritor e da publicação de `AETHER_APP_NETWORK_FD`.
- 124, `grant_neighbor_code`. Mesmo protocolo de publicação para o servidor de código e `AETHER_APP_PACKAGES_FD`. Candidato à extração local com teste de falha anterior à publicação. O servidor e a autorização permanecem distintos.

### Indicadores independentes

- Reconstrução do Core e duplicação. `core/foundation/synchronization.rs::receive_once` consome o receptor e traduz timeout e desconexão em uma única implementação sobre a biblioteca padrão. Quatro traduções locais removidas. O laço de drenagem da telemetria continua após timeout e o servicemanager tem diagnóstico próprio. Não há executor ou thread adicional.
- Migração de consumidores. `Companions::start` mantém NotConnected. `VisualRequest::authorize` mantém BrokenPipe e 4 s. `Capture::finish` conserva DRAIN e o erro interno. `Start::wait_for_compositor` distingue receptor ausente (NotConnected) de desconexão (BrokenPipe).
- QGK e observabilidade. Nenhum contrato QGK migrado. Permanecem os intervalos `companion.spawn` e `companion.binder`. Sem evento ou opção nova no Settings.
- Otimização computacional. Sem ganho de latência atribuído à espera. Nos pilotos Android, comparação de classes de 32 nomes de 64 para zero alocações e validação de 819 nomes de 819 para zero. Ver [Android](rodada_android.md). Na CLI, entrada rejeitada de 518 para uma alocação. O journal administrativo passa a mover os campos. Ver [interfaces](rodada_interfaces.md).
- Validação focal. R241-ACK1 cobre fila pronta com emissor encerrado, desconexão e envio tardio após timeout. Vermelho `4KWnSGmr`. Em `Bu5pglVA` e `lWmv5i7y` faltou o import RecvTimeoutError ainda necessário à drenagem. Restaurado. `aMxIhbvE` com keystore e telemetry passou 221, ignorou um e não demonstrou cobertura direta de app_service. `Wnr68Pet` passou 36 pilotos incluindo escolhas de contas. `HCXmQiRw` compilou sem features padrão. Journal `Q96JwRmH` → `fwr8zUZd`, seletor administrativo `VCEuxc0z` → `p1RcEXxT` (um caso). Nenhuma bateria integral ou M00.

## Agrupamento no admin e declarações Android

Base 4ad4996e. Revisão de interfaces e [Android](rodada_android.md), sem mudança de política do runtime, Settings, migração de Core ou QGK neste recorte.

- interfaces/admin/src/bench.rs, groups. O Studio consome os agrupamentos de amostras. Antes, cada amostra copiava quatro strings e varria os grupos até achar uma chave. Agora BTreeMap indexa referências aos relatórios, com seleção O(log G) por amostra e memória adicional O(G). A lista de saída preserva a ordem de primeira ocorrência nos empates. Somente a criação de grupo copia os quatro campos. Nenhuma estimativa de tempo.
- Controle funcional de desempate e atualização tardia, mais binário de teste isolado para contar alocações. g315VYdj demonstrou a necessidade de mudança no piloto inicial. O controle de alocação substituiu a inspeção textual provisória. 8uE8MNWH passou sete testes, bmmeX0cf verificou quatro cópias para 128 amostras em um grupo.
- R241-GROUP1 e R241-GROUP2. bqgjKBLM reproduziu a falta de seleção. O executor focal permite somente os dois nomes correspondentes aos novos destinos, sem features adicionais. YpyCeBHS e lZ3KszYY executaram um caso aprovado cada. O conjunto anterior do inspetor continua separado.
- Android. requested descarta entradas antes de copiar os nomes e consulta features por referência. once conserva a primeira declaração e rejeita conflitos como antes. U9ccGQNK passou 12 testes nativos. BPlDTB88 passou dez pilotos e controles de seleção. No recorte de 32 declarações filtradas, nenhuma alocação nova, e duas para a repetição com feature. Provas de custo isoladas, sem ativação de logs por item. Integração e M00 pendentes.

## Core 116 a 121 e packages list

Fila original core sobre 0ff4ee7a. GitNexus atualizado em 5Q170GBo. O grafo confirma registration no emissor e no leitor, receipt em create e verify, e page_segments em aligned_copy e finalize_compat_4k_protections. Complementar a chamada de receipt em event_source com a fonte.

| Posição | Método | Decisão |
|---|---|---|
|116|cold_recovery_needed|framework_status primeiro confirma pacotes e só admite a cópia de restrições na recuperação explicitamente autorizada e com backup isolado. Não antecipar leituras.|
|117|recovery_launch_state|Ler a réplica de backup autenticada. O leitor regular de estado exige as réplicas completas e não substitui esta seleção.|
|118|denied|Construir diagnóstico de permissão somente na recusa da lista, incluindo o motivo.|
|119|check|A verificação da sessão não autoriza registro depurável. O build possui parâmetro explícito em check_build.|
|120|check_build|Em publicação e conferência da sessão, validar UTF-8, término, campos, unicidade e depuração de todas as linhas. Conferir caminho, SDK e versão apenas na linha admitida, preservando a ordem dos diagnósticos.|
|121|verify|Percorrer os três diretórios por descritor, rejeitar links adicionais e impor limite também durante a leitura. Não compartilhar o resultado entre sessões.|

- Custo e observabilidade. R241-CI1 passou de 4 para 1 alocação em uma linha e de 11 para 8 em 257 linhas. Xv0f5tgl reproduziu o custo anterior, 8F4r5Faf passou com as comparações por fatias. Zero e extremos de i64 e u16 cobertos. Rejeitar sinal positivo, zeros extras, versão negativa não canônica, overflow, caminhos com sufixo e campos a mais. Sem estimativa de ganho de boot.
- Arquitetura. Eliminação de três temporários, sem migração adicional, mudança de QGK ou nova instrumentação no runtime. A gramática positiva do registro Android exclui zero e negativos, portanto não serve para o longVersionCode. A lista mantém um único conjunto de nomes durante a varredura.
- [Android](rodada_android.md). Bibliotecas Java reutilizam a busca de REQUIRED e copiam apenas nomes retidos. O parcel escreve as primeiras categorias via Writer::counted, sem lista temporária. Continua quadrático no pior caso, com possível custo maior quando há repetições no início.
- Validação. RT43GPyh passou 27 testes antes do recorte final. DnvG9cne passou 32, sendo três da lista, 22 de manifesto, dois de bibliotecas Java e cinco de parcel_info. QaXsozCi apontou a quebra da desestruturação, aplicada em wbbdPtND. 4J0WV2rX passou 25 pilotos. oSDJchEr e 3k8ahBLQ passaram mapa e consumidores. FFGWoj8Y manteve as 16 divergências de BM9ThFIZ. Integração e M00 pendentes.

## Core 106 a 115 e estado instalado

Base a5babdc4, fila core original em package_cache/records.rs. GitNexus e conferência de fonte identificaram consumidores de installed_state ausentes nas arestas. Frequências por fluxo, sem amostragem.

| Posição | Método | Decisão e custo |
|---|---|---|
|106|package_records|replace_code e settle. Ler só PACKAGES após conferir a autoridade das duas réplicas.|
|107|commit_update|Na atualização, validar versão antiga e nova com as mesmas restrições. Preservar app ID e exigir mudança de caminho e imagem única antes de substituir.|
|108|publish_checked|No provisionamento, confirmar ausência da identidade e validar lista e dados antes da criação. Reler as duas réplicas e confirmar vínculo antes de publicar identidade.|
|109|verify_stopped_installation|Publicação e admissão pendente. Conferir estado parado, UID, tempos, caminho do código e inodes dos dados. Não armazenar autorização em cache.|
|110|check_pending_state|Instalação e conferência de recibo. Reusar leitura, preservar verificação do código e entrega de posse em StoppedInstallation.|
|111|installed_state|Worker, recuperação e abertura visual. Usar pacote, versão e SDK do admitido sem projetar digest e UID de PackageIdentity.|
|112|state_of_another|Identidade de vizinho. Delegar a mesma leitura com SDK i32, sem antecipar erro de conversão.|
|113|read_installed_state|Uma abertura verificada, leitura de pacotes e restrições nessa ordem. Converter SDK somente após ambas. Tipos u16 e i32 sem despacho dinâmico.|
|114|component_used|Transição sob a lease do volume, entregando a autoridade verificada ao commit.|
|115|commit_component_use|Reutilizar os bytes do sistema e conferir que só stopped mudou. Não fundir as leituras da transação com uma nova abertura.|

- Core, duplicação e consumidores. Os três caminhos de leitura compartilham a sequência anterior. PackageIdentity continua necessário na publicação. Sem novo serviço, alteração QGK ou capacidade de Settings. Não paralelizar dependências de versão e publicação.
- Validação focal. zMp9H51j mostrou projeção de identidade dispensável, CDS9x4tZ confirmou a remoção. R247-READ5 controla contagens e ordem com falha injetada em cada leitura, SDK inválido e limites. O hash histórico continua cobrindo os corpos originais. SoGUiepQ passou 46 testes, dois ignorados por requerer worker confinado e arquivo histórico. O filtro EventHub não selecionou teste nativo específico. A prova do nome é R241-WAKE2.
- [Linux](rodada_linux.md). EventHub evita uma alocação de nome. Verity usa append_hex de shared e preserva as duas fixtures originais por adaptação exclusiva de teste. CuUeC5cT detectou uma diferença histórica corrigida em IiiJ0wkw, que voltou aos 16 caminhos de BM9ThFIZ. xbLr2Qjb identificou o contrato dos recibos sem linha suplementar. 6s8aaBCs confirmou o mapa após registro. Consumidores em 6cJ8fo1G.
- [Execution](rodada_execution.md). Após validação dos segmentos disjuntos e ordenados, alinhamento e aplicação das proteções usam a mesma janela por página. TTY1ubO8 falhou antes da implementação. hhF8zvP1 passou 11 testes, sete de execução, incluindo W^X. WQLqjw5A comparou 49.288 bytes sintéticos e 30.896 reais, com os dois diagnósticos de rejeição. Sem medida de tempo ou RSS.
- [Android](rodada_android.md). A inspeção de componentes reutiliza um buffer por chamada. A projeção das ABIs copia só valores distintos. Para 97 bibliotecas no piloto, 98 para 5 alocações, mantendo cinco realocações. Uma biblioteca passa de duas para três alocações. Não generalizar o ganho sem perfil do conjunto real. A alteração de fonte muda RULES e implica reexame.
- Instrumentação pelos pilotos de alocação e equivalência. rQzm9sGm detectou seletor fora do namespace focal e imports da fixture de catálogo. Após correção, Ywj4yycB passou 31 pilotos. NuU5RjSf passou seis testes de verity, sete de GApps e um de inspeção, com dois cenários de recuperação ignorados. 6MAyt5Sf passou sem features. Integração, revisão independente e M00 pendentes.

## Recibos de instalação em contracts

Sobre 7e2cb2a6, fila pacotes 91, 93, 111 e 112, integrada aos leitores do Core. GitNexus e fonte confirmaram que a chamada de event_source não aparecia entre os consumidores do antigo receipt. A cobertura da fila core continua na posição 106 a revisar.

- Reconstrução e duplicação. [install_receipt](../../../src/core/contracts/install_receipt.rs) define os dois layouts privados, sem serviço ou dependência de hospedeiro. registration codifica os 20 bytes de ICE1. receipt, transferido de installd, grava tipo, UID, SDK assinado, inodes e pacote. O supervisor deixou de montar uma segunda versão dos dois formatos.
- Consumidores. serve_with_receipt e Grant::register usam registration. create e event_source fornecem APP1 e OPN1 a receipt, Registered::verify deriva a expectativa de suas próprias entradas. A ordem de campos e os prazos não mudaram. O contrato não aceita tamanho ou identidade vindos do par para construir a expectativa.
- Revisão individual suplementar. data_id reabre o diretório a cada conferência. issue vincula um único leitor. register toma o canal antes de conferir o volume e repete a leitura de identidade após ICE1. open confere a identidade antes do sinal O. consume espera APP1. verify exige fim de fluxo e identidade atual após o último quadro. expect usa um único prazo por etapa mesmo com interrupções e fragmentação. Nunca consumir o início do quadro seguinte ao ler ICE1.
- Custo. Uma chamada write_all substitui três no registro inicial, sem prometer uma única syscall. No piloto de leitura, zero alocações no quadro inicial e uma no final após descontar o controle do canal. Sem paralelizar a troca ordenada. Sem nova política de QGK, opção de Settings ou log por fragmento.
- Frentes. [Android](rodada_android.md) reduziu alocações na leitura de seapp e nomes de processo. O piloto de 32 classes passou de 1.024 a 496 comparações. [Linux](rodada_linux.md) 633–640 reutiliza o buffer de nome e o acesso ao estado. [Platforms](rodada_platforms.md) documenta restauração Mach ainda pendente. Não somar métricas de filas sobrepostas.
- TDD e instrumentos. 7baP79j2 falhou sem o novo módulo. 6ZaLv8qs revelou duas diferenças históricas. tNTUGNw9 passou após recompor apenas a migração, a mudança de stderr e a assinatura reformatada de fixup_app_data. Fingerprints anteriores preservados. O caso R247-WIRE1 usa bytes conhecidos, SDK negativo e valores assimétricos. R247-PI2 mantém os controles de sockets.
- Validação no macOS. RnHey5rw esgotou espaço ao gravar a saída do compilador. Após limpeza de caches gerados, CARGO_PROFILE_TEST_DEBUG=0 e dois jobs, 8mMAH4IV passou 58 testes. Seleção ampliada buGksElB passou 88, com settings_provider_matches_the_captured_holder ignorado por requerer imagem fixada. wWeXyeFW passou 41 pilotos. RycEaPe3 compilou sem features. kCYio4v0 verificou formatação dos recibos. 9dmGX8fK e z87zNzlh passaram mapa e consumidores. tEWkr9AS reproduziu os 16 caminhos de BM9ThFIZ. Integração, revisão independente e M00 pendentes.

## Release de desenvolvimento 0.23.74 build 232

ADR 078, correções compatíveis sobre e11c9fe2 com a manutenção de stderr do [installd](rodada_android.md). Abertura de QuickCore para teste local no macOS. Não há instalador nem tag nesta entrega.

- CLI em target/release/aether. GTy9mnop, cargo build --offline --release --locked --features keystore,telemetry --bin aether -j 3 com CARGO_INCREMENTAL=0. Assinatura local verificada em HKXrCCwe. SHA-256 1ad260c7ca1fa88c19ed617b39fa6eed938b10d346591ad2780b952474286c3b em FgMsTMPY. Cópia anterior em target/release-test-231/aether.
- Dashboard. MtETMJq3 atualizou a compilação independente, mas Jcxbbgn2 ainda reportou 231 via CLI. LRKuj1uY usou --manifest-path tests/support/dashboard/Cargo.toml --target-dir target. r3vmOFUh verificou os dois manifestos, lockfiles, o hash da CLI e as versões da CLI e do dashboard direto e via CLI, inclusive saída compacta.
- v16Nxapj, target/release/aether run org.fossify.math on quickcore. Uma janela de entrada e seis quadros apresentados no trecho observado. Não houve erro de arquivo ausente nesse trecho. Sessão deixada aberta para o mantenedor, sem conclusão sobre encerramento ou interação.
- Sem incremento de cobertura por método pela compilação. A revisão de Shared reconciliou as filas conforme [relatório](rodada_shared.md). Permanecem as provas em lote e a revisão independente.

## Android Shared e Platforms em paralelo

Base 5a7f3261. Resultados dos agentes registrados por método em [Android](rodada_android.md), [Platforms](rodada_platforms.md) e [Shared](rodada_shared.md). Os intervalos são checkpoints das filas com sobreposição entre arquivos e host. Não somar linhas como cobertura única.

- Android, pacotes 67–86. Em cleanup_invalid_package_dirs percorrer os caminhos sob demanda, sem vetor de nomes nem clone no erro de enumeração. No controle de falha inicial CE e DE, quatro formatações passaram a uma. Ordem de sandbox e diretórios preservada.
- Platforms, display e linux. Liberar referências CoreFoundation iniciais em falha parcial e conferir a vida útil no sucesso. Reutilizar o executável como argv[0]. Para o caso sem argumentos adicionais, cinco alocações e uma realocação passaram a quatro e zero. A restauração dos portos após spawn exige decisão própria sobre o filho vivo e a comunicação do erro.
- Shared, arquivos e host. Após admitted, entry.size já respeita limit. A multiplicação saturada por três em u64 nunca diminui a entrada. Removidas duas comparações de reserva de ZIP. O piloto confere 1.470 combinações admitidas e preserva os controles de integridade.
- Core, consumidores e QGK sem nova migração nestas três alterações. A gestão de referências é do hospedeiro, a ordem de limpeza é do Android e a reserva é própria do codec. Sem nova configuração ou evento por chamada. Nenhuma inferência de tempo ou RSS.
- Validação macOS. DBUhubB5 passou quatro controles de plataforma, incluindo referências vivas durante IOSurfaceCreate. TLLxpEpM antecedeu a edição de Android. rDcOzSFx após essa edição passou 40 casos de installd, 15 de ZIP e sete do hub. k5u3D5su passou sete pilotos. Não somar reexecuções. Sem integração completa ou M00.

## Core 98 a 105 e leitura dos pins

Base 7f4b1b22, fila core, package_cache/product.rs. GitNexus confirmado em 7f4b1b22 após xsAzOWM2. Conferência de fonte necessária em catalog e no adapter, inclusive para os dois construtores com mesmo nome. Frequência estimada pelo fluxo.

| Posição | Método | Responsabilidade e custo |
|---|---|---|
|98|Setup::new|Catálogo prende a identidade do volume, código verificado e sua versão. Preservar posse dos descritores na sessão.|
|99|Setup::decide|Verificar dono antes e depois da decisão. Em alteração de estado, conferir identidade e revalidar código, sem cache de autorização.|
|100|Pending::new|Montar a raiz do perfil e encaminhar PINS e manifesto para bind. Sem estado global.|
|101|Pending::bind|Uma leitura do manifesto seguida de verificação do descritor e nome. Por linha, separar quatro campos, abrir origem e destino e guardar suas versões.|
|102|Pending::check|Comparar sessão, manifesto nomeado e retido, origens e destinos antes de preparar e publicar. A reabertura detecta mudança no vínculo.|
|103|Pending::prepare|Em início frio não abrir o cache. Em início normal verificar framework se houver diretório. Manter ordem da validação.|
|104|Pending::publish_decision|Recuperação fria autenticada publica sem reaproveitar cache, com diagnóstico específico. Preservar a distinção no chamador.|
|105|Pending::publish|Clonar e verificar cada produto, conferir cópias antes e depois de publicar, manter bytes e descritor originais até a troca atômica. Não paralelizar efeitos parciais sem prova de isolamento e recuperação.|

- Otimização. GqMM3ibI mediu quatro alocações temporárias em quatro linhas. ckkw2waL mediu zero com leitura de até cinco campos, exigindo ausência do quinto. A medida exclui E/S, strings persistentes e coleções de pacotes. Sem inferir tempo de boot ou RSS.
- Duplicação, Core e consumidores. O formato de quatro campos pertence a bind. Não apareceu outro consumidor da mesma conversão no levantamento. A mudança preserva os consumidores de Setup e Pending. Nenhum serviço, migração, contrato QGK ou configuração adicional.
- Observabilidade. Contador de alocações somente no piloto. R247-PINS1 confere os valores reais contra a gramática anterior, separadores ASCII, coluna ausente, coluna extra e espaço não ASCII. A comparação histórica desfaz apenas o trecho exato medido antes de verificar o hash.
- Validação macOS. ckkw2waL passou 33 pilotos. UR4fuIzk passou 15 testes nativos com keystore e telemetry, um histórico ignorado. cMbaqKHD passou 48 testes de shared antes do trabalho em ZIP. H72xVGUJ apontou formatação anterior nas linhas 1 e 43, fora do parser. Integração e M00 pendentes.

## Core 85 a 97 e réplicas de pacotes

Base 31ba87f8, fila core, src/core/app/activity/package_cache/mod.rs. GitNexus fb786bdd e conferência de product, records e recovery na fonte para chamadas ausentes no grafo. Frequência estimada pelo fluxo.

| Posição | Método | Decisão por consumidor |
|---|---|---|
|85|check_version|Setup::decide e check_manifest. Formatar diferenças somente em falha, preservar a classe do erro.|
|86|same_identity|Decisão do setup e manifesto. Sem ctime, exige revalidação do conteúdo quando a versão difere. Não usar isoladamente para admitir.|
|87|read_limited|Pending::new e nova leitura do manifesto. Voltar ao início, limitar a 1 MiB mais sentinela e exigir quebra final. Não compartilhar cursor em paralelo.|
|88|check_manifest|Pending::check verifica nome e descritor. Versão estável evita leitura. Em divergência de estado, comparar bytes e versão após releitura.|
|89|cache_dir|Abrir cada nível relativamente ao anterior. Manter dono e modo por diretório. O teste de arquivo histórico não foi executado.|
|90|matches|framework_status e preparação do produto. Filtrar tipo, vínculo, dono, modo, tamanho e frescor antes do digest.|
|91|unchanged|Após digest e em Pending, reabrir pelo nome para detectar troca. O descritor inicial sozinho não confirma o vínculo.|
|92|apk|Produto e framework percorrem componentes relativos ao descritor. Preservar diretório pai para validação posterior.|
|93|session|Pending abre a sessão em criação e conferência. Preservar reabertura sem seguir links.|
|94|optional|Recuperação e preparação de cache. Só ausência produz default. Demais erros propagados.|
|95|open_store|Abrir anchor e objects com identidade explícita. A abertura sozinha não certifica réplicas.|
|96|verified_store|Leitura, atualização e reabertura. Conferir os dois conjuntos antes de devolver a autoridade ao chamador.|
|97|From::from|Projetar AdmittedApp em PackageIdentity para instalação parada, mantendo UID da fixture e debuggable falso. Sem delegação ao worker.|

- Revisão paralela em [platforms](rodada_platforms.md) e [shared](rodada_shared.md). Planos para recursos CoreFoundation e processos, leitores little-endian mantidos separados. Sem alegar execução dos pilotos propostos.
- Otimização computacional sem ganho medido. A conferência de réplicas continua ordenada. Nenhuma hipótese de pool justificada neste trecho.
- Duplicação e Core. Seis nomes canônicos em constants/android/storage. PACKAGE_REPLICAS e RECORDS usam os mesmos nomes. Preservar seleção, modos, ordem local e autoridade nos dois consumidores. As fixtures independentes mantêm os nomes literais.
- Consumidores de APK. O pacote reexporta MAX_APK_SIZE como os demais limites de constants/android/apk. A importação privada de ícones continua condicionada a keystore. Sem alteração no valor, política Android, Settings ou QGK.
- Observabilidade pelo piloto de correspondência. Sem novos eventos ou temporizadores no caminho de verificação.
- Validação macOS. WEly04UJ falhou pela ausência de constantes, vFMMzTQ0 passou. oxzpRZW3 revelou E0433 no limite público. wd7sBXtz passou sem features. Qc4LTAt4 passou 15 testes com keystore e telemetry, um caso de arquivo ignorado. OzigSncs encontrou quatro incompatibilidades nos pilotos. uS17auCP passou 32 após usar limites reais e restringir as exceções aos imports exatos de constantes. s0XLezNb indicou três diferenças de formatação em testes preexistentes de protected.rs, fora dos trechos alterados. Mapa e consumidores e55YQQQ3 e H3YPP6c8 passaram. GENYhec3 mantém os mesmos 16 caminhos de BM9ThFIZ. M00 e integração pendentes.

## Core 69 a 84 e digest de APK

Base fb786bdd, fila core original. Revisão em src/core/app/activity/mod.rs e consumidores com GitNexus e Context Mode. Frequências abaixo inferidas do fluxo.

| Linha | Método | Consumo, custo e decisão |
|---|---|---|
|69|valid_name|Entrada diagnóstica de execute, até 40 bytes. Manter a gramática distinta da visual de até 64 bytes.|
|70|expect_control_byte|Espera de Activity no worker. Ler um byte exato, distinguir fim de fluxo de conteúdo incorreto.|
|71|identity|Leitura privada de até 16 bytes por verificação. Preservar recusa de tamanho incorreto. Medir antes de especializar o buffer.|
|72|admit|Uma troca por admissão. Comparar geração e verificar proprietário antes de confirmar pelo canal.|
|73|verify_owner|Admissão, snapshot e QuickCore. Exigir diretório, dispositivo, inode e identidade no descritor. Não armazenar resultado entre requisições.|
|74|visual_environment|Adapter visual. Comparar prefixos por fatias e dez dígitos hexadecimais ASCII sem montar String.|
|75|prepare_art_descriptors|Capacidade de 2048 antes do ART. Diagnóstico condicionado ao sinal de ativação.|
|76|session_path|Geração nova por sessão. Manter os 16 bytes de entropia por chamada.|
|77|session_destination|Ticket QuickCore e sessão nova. Um caminho derivado da mesma geração. Preservar ordem nativa e largura.|
|78|essentials|Laboratório, criação e regras de bibliotecas derivam a raiz do runtime. Sem cache global de caminhos.|
|79|laboratory|Descrição de aplicativo. Uma junção com apps.|
|80|workspace empacotado|Sessões visuais seguem o destino da instalação.|
|81|workspace de desenvolvimento|Canonicalizar target/differential na resolução. Não compartilhar resultado entre builds.|
|82|execute|Sessão e adapter. Preservar ordem de preparação e admissão. Comparar nome e extensão do APK visual sem formatação.|
|83|uptime_ns|Fonte UptimeRaw do processo usada na observação. Evitar instrumentação recursiva.|
|84|counter_request|Auditoria condicional a logs completos, aplicativo, janela e solicitação. Sem trabalho paralelo neste predicado.|

- Otimização. Oito nomes, oito alocações em BX0otPSR e zero em aDE8Aos0. Diagnóstico deixa de carregar o APK inteiro, com limite de 16 MiB. Sem medida de RSS ou latência.
- Duplicação e Core. apk_input::digest_open_apk centraliza hashing limitado e comparação final da versão. Abertura diagnóstica recusa links e confere a versão também antes da leitura. Manter políticas de cada origem nos chamadores.
- Consumidores. session/adapter via diagnostic_digest, visual/reservation e visual/container/location diretamente. Os dois últimos deixam de repetir a sequência de digest e validação. A comparação histórica reconstrói as operações do corpo real e mantém o hash anterior.
- QGK sem alteração. Concorrência depende da ordem de leitura e validação do descritor. Nenhum pool introduzido. Observabilidade por piloto de alocação, sem eventos por predicado ou opção de Settings.
- Validação focal no macOS. 9m2ieAlO falhou antes da implementação. p3xviXUe passou 7 testes Rust com keystore e telemetry. tEc9i5ya detectou a extração no teste histórico. BgJqjYiW e aDE8Aos0 passaram o caso isolado e 34 pilotos respectivamente. K3pMOS1Q passou rustfmt em apk_input e adapter. gwLwshwh apontou também formatação preexistente nos demais arquivos, preservada. IeF5fhIo gerou o mapa. RpxeW8T1 manteve os 16 caminhos de BM9ThFIZ. Integração e M00 pendentes.

## Contrato de snapshots do QGK e revisão paralela

Base `0838045c`. As linhas 44–46 e 65–68 motivaram a revisão conjunta dos leitores e emissores de saúde e suspensão.

- Revisão individual adicional documentada em [platforms 2–50](rodada_platforms.md), [shared 51–64](rodada_shared.md), [execution 481–487](rodada_execution.md) e [Zephyr 656–676](rodada_zephyr.md). Sem somar revisitas à cobertura global.
- Otimização medida no piloto de clone privado de sete bytes, três alocações Rust para uma. Sem medida de latência do QGK.
- Duplicação removida nas quatro classificações de estado e razão. Em private_files, o leitor reaberto e a limpeza compartilham a validação do componente, mantendo prioridade do erro de remoção. Em Zephyr o cálculo das capacidades permanece local.
- Reconstrução do Core em `src/core/contracts/gate_snapshot.rs`, sem estado global, dependência de host ou nova divisão. Reutilização do arquivo pelo admin, como nos identificadores dos gates.
- QGK preserva callbacks sem limite de 64, blockers com teto de 64 e fechamento exclusivo de endpoint sem recurso ou consumidor. Dormência exige geração zero. Razões de atividade permanecem específicas.
- Consumidores migrados em gate_trace::emit, broker_trace::emit, Snapshot::parse de owner e SuspendEndpoint::parse. Leitores conferem estado e razão, além dos controles próprios de identidade, ordem e tempo.
- Observabilidade sem novos campos nem escrita adicional. O registro parcial continua a invalidar a entrega. Não medir o emissor pelo próprio canal. Sem opção configurável nova.
- Validação macOS. Vermelho isolado `grUeq9ui`, verde `hr379bzX`. R248-QGK1 e R248-QGK2 cobrem os limites e combinações inválidas. `JyyU3Tfx` 39 testes nativos, incluindo dois ABI de execução, seis algoritmos compartilhados e sete de manifesto. `hUiBpGY3` seis testes administrativos, `xdEOGURK` oito de integração administrativa. `Dh791LK9` 13 pilotos de observação. `HofvAgl4` 11 de seleção, private_files e Zephyr. As suites têm sobreposição e não formam total único. A M00 e a integração completa seguem pendentes.

## Core 65 a 68 · Observação de saúde

Base `372f016a`. Frequências estruturais. Comparação de gate_trace, broker_trace e dos leitores gates/owner e gates/suspend no admin.

|Linha|Método|Decisão|
|---|---|---|
|65|destination|Uma abertura por concessão na configuração do worker. Manter descritor já aberto e checagens de tipo, único vínculo, proprietário e modo.|
|66|emit|Uma linha por observação válida. Cursor sobre 384 bytes locais. Health schema 1 permite contagem positiva sem o teto de 64 de suspend.|
|67|append|Tentar uma escrita por linha. Truncamento vira WriteZero. Repetir fragmentos arriscaria misturar registros de produtores diferentes.|
|68|traced_health|Uma consulta de relógio por evento até a primeira perda. Desativar apenas o destino, registrar o erro uma vez e manter callbacks. Nenhuma thread extra.|

- Revisão de quatro posições. Sem nova otimização ou ganho de tempo atribuído.
- Duplicação ainda presente na classificação de estados em quatro pontos. Verificar contrato comum de estado e razão em core/contracts com testes cruzados de leitura e emissão. Preservar limites, schema 2, estado closed, razões de retenção distintas e ordem por endpoint.
- Arquitetura, QGK e migrações de consumidores sem mudança nesta revisão. Observabilidade atual preservada, sem registrar o próprio emissor no fluxo que ele produz.
- Validação `m4ERDGUN` inclui owner_trace, private_destination e one_write_or_loss. `ONEuAXBI` com 13 pilotos de saúde, perda e entrega do broker após corrigir a seleção. Sem nova prova de carga nem M00.

## Seletor da segunda onda após 1f1dd986

Em `8gqN7c3M`, R165-ADM1 não pôde ser selecionado por causa da primeira entrada fora do namespace reservado, linha 921. Mantido o seletor estrito. Mover apenas os 17 testes da campanha para módulos reconstrucao preserva os testes legados fora da seleção.

- `WUMsImuk` e `MA3ICDuz` listam 1.588 testes cada. A diferença simétrica contém exatamente os 17 nomes antigos e seus novos nomes. Os 84 casos lib registrados estão na listagem com keystore e telemetry. Corpos iguais após descontar indentação, mesmos IDs, alvos e features.
- `HruRMoG6` 17 testes exatos aprovados em uma thread. `ONEuAXBI` 13 pilotos de observação aprovados e `MANzjCB8` cinco do seletor. Uma linha vazia extra apontada em `6NGrhXLg` foi removida, formatação aprovada em `aykoN7Vj`.
- `hyhf8vLU` aponta 16 caminhos legados. A única diferença frente a `zjiOb2VZ` é a resolução de container.rs pelo mapa. Nenhuma alteração em legacy.json, focused.py ou aprovações. Sem crédito adicional nos indicadores da segunda onda. Integração e M00 pendentes.

## Mapa de destinos após 2f965ade

O relatório `coiCoMSW` encontrou 86 itens sem vínculo no índice Git além de uma linha parcial e uma ausente. O histórico confirma a mudança de container.rs para container/mod.rs em `bc4b0b52` e a divisão de units.rs entre mod.rs e bytes.rs em `63ee6ff1`. A origem permanece no plano e na base congelada.

- Dos 43 destinos do Core, três pertencem às duas origens corrigidas e 40 são suplementares. Incluem supervisão por escopo de `f771bbf9`, transferência de recursos de `6d832550`, identidade de `f4b92f86` e parâmetros compartilhados da AET-246.
- O relatório `wxRfC0tX` confirmou zero pendências no Core e 43 externas. As inclusões externas abrangem Traces, ferramentas de revisão, perfis, orientações locais e decodificação. Os 15 PNG de `02165ee1` foram vinculados à custódia do inventário após verificar a assinatura de formato. O commit de origem não atribui tarefa nem comprova consumo.
- `p8XH66GU` aprovou a comparação do índice com 3.828 linhas presentes e 1.257 exclusões preexistentes, sem novas exceções. Suplemento com 153 destinos únicos ordenados. Cinco testes em `iWj6xKaL`. O controle de legado `zjiOb2VZ` continua independente.
- O grafo `VFiza6r8` em `2f965ade` confirma Entry::identity, Entry::send e Client::serve nos três caminhos do contrato de lançamento. Nenhum crédito adicional por método, otimização, duplicação, transferência arquitetural, QGK, consumidor ou instrumentação pela atualização das tabelas.

## Core 47 a 64 · Mensagens de lançamento

Base `38a23f56`. Fluxos pelo grafo e fonte. Frequências inferidas salvo contagem de Write em teste.

|Linha|Método|Decisão|
|---|---|---|
|47|admit|Checar digest, pacote, versão e SDK antes do perfil. Manter valores textuais exatos e primeira recusa.|
|48|visual_profile|Reuso de check_visual sem pin de launcher em static_profile e from_inventory_for.|
|49|check_visual|Respeitar primeira declaração, alias, processos e ABI. Não reordenar recusas.|
|50|same_record|Comparar esquema, proprietário e sufixo integral. Somente dispositivo numérico pode variar por remontagem.|
|51|fields|Dois splitn emprestados por comparação preservam sufixo e newline.|
|52|names|Sondagem de seleção em instalação externa, sem autoridade de admissão. Leitura limitada a 512 bytes.|
|53|pins|Par de referências do registro para bind, launch_client e Entry.|
|54|identity|Dois nomes por sessão gerenciada, um buffer dimensionado pelo contrato.|
|55|pinned|Associar owner ao registro uma vez por criação de Entry.|
|56|inspect|Inspecionar APK e validar manifesto quando necessário. Manter digest antes de analisar na instalação.|
|57|record_for|Reconstruir a linha canônica pelo perfil, dispositivo e inode observados. record auxiliar de teste não amplia o denominador.|
|58|resolve|Calcular digest se o chamador não o forneceu.|
|59|resolve_with_digest|Reusar digest pré-verificado no fluxo de abertura.|
|60|recorded|Leitura administrativa sem bytes nem migração.|
|61|resolve_record|Validar identidade dos dois descritores e sistema de arquivos antes da leitura. Só publicar após ausência e inspeção válida.|
|62|preparation|Criar setup vinculado e entregar uma mensagem por canal privado.|
|63|installation|Abrir cópia regular limitada sem seguir links. Verificar digest, inspecionar e só então enviar sem proprietário de volume.|
|64|send|Uma mensagem por entrega de instalação, preparação ou preview. write_all mantém retomada parcial.|

- Revisão de 18 posições originais sem somar revisitas.
- Otimização de duas chamadas a Write para uma quando o escritor aceita o registro inteiro. Sem inferir syscalls, latência de boot ou RSS.
- Duplicação eliminada nas três codificações de tamanho big-endian. Comprimento total do registro verificado antes de escrever.
- Arquitetura em `src/core/contracts/launch.rs` com dependência exclusiva de std. Seleção de fase, canais, admissão e ciclo do filho ficam em app. Sem sétima divisão.
- QGK sem alteração. Sem nova opção de Settings. Sem concorrência sobre o mesmo fluxo ordenado.
- Migração de Entry::identity, Entry::send e Client::serve. Adaptadores preservam dois nomes de até 255 bytes, componente de até 512 seguido do seletor e registro com quatro campos.
- Instrumentação em teste com escritor completo e limitado a três bytes. Sem evento adicional.
- Validação focal macOS. Contrato isolado `Nlj02s0c` → `9L5YfwH9`. Contagem antiga 2 em `1KQlDQiG`, verde `WYjUP2F7` com 16 aprovados e um ignorado por APKs assinados. `nvcLdnVW` 28 testes dos pilotos. rustfmt `w6GD8QZ1`, consumidores `CgAkSdz3`. Inventário legado `zjiOb2VZ` aponta 17 caminhos fora deste recorte. Mapa `9xk2MfVm` → `coiCoMSW` reconhece o contrato, mantém 86 sem vínculo, uma linha parcial e uma ausente. Integração e M00 pendentes.

## Core 39 a 46 · Bootstrap e broker

Base `9a98bcfe`. Frequência pelo fluxo, sem amostragem dinâmica.

|Linha|Método|Decisão|
|---|---|---|
|39|run|Uma delegação por comando, manter opção install sem preview.|
|40|preview|Delegar visual sem instalação nem prazo explícito.|
|41|window|Rejeitar mais de 300 s antes de execute.|
|42|confine_worker|Validar ambiente, resolver temporário antes da contenção e aguardar liberação apenas depois. Preservar ordem.|
|43|launch_client|Por lançamento admitido, obter pins antes de decodificar e enviar 32 bytes ao serviço.|
|44|Delivery::new|Uma flag por entrega, inicializada sem perda.|
|45|Delivery::report|Por observação, pular relógio após perda. A troca atômica suprime diagnósticos repetidos, sem serializar endpoints distintos.|
|46|emit|Validar identificadores e estado antes da linha de schema 2 em buffer local de 512 bytes. Manter caminhos de erro.|

- Revisão individual de oito posições, sem crédito duplo.
- Custo linear fixo em 64 bytes sem alocar ou converter pares para UTF-8. Sem ganho temporal medido.
- Duplicação removida em bootstrap e visual/neighbors/discovery, incluindo hex_to_32.
- Arquitetura em shared/algorithms/digest, junto do codificador. Sem nova migração para o Core.
- QGK sem nova política. Preservados estados, razões e identidade dos endpoints.
- Consumidores em launch_client, Shared::app e declared_by, quatro chamadas. Aceitar apenas 64 dígitos hexadecimais, inclusive caixa mista. Sinais antes aceitos pela conversão numérica deixam de ser válidos. Nenhuma alteração na verificação da assinatura.
- Observabilidade sem novo evento. As perdas write zero, interrupted e other são controles negativos.
- Validação macOS. Vermelho `0MmwRcS0`, verde `wkhfhHTo` seis testes nativos e `AtfDjDxN` 17 testes dos pilotos. Comprimentos 63 e 65, sinais, texto não ASCII, caractere inválido, ida e volta e caixa mista. Integração e M00 pendentes.

## Core 25 a 38 · Propriedades de sessão

Base `649a7b6c`. Frequências estruturais. As chamadas qualificadas em session e binder_domain/direct foram confirmadas em fonte porque o grafo não as resolveu.

|Linha|Método|Análise|
|---|---|---|
|25|create|Por arquivo, resolução relativa e criação exclusiva antes da escrita. Preservar garantias do diretório.|
|26|empty_area|Uma área de 128 KiB compartilhada entre escritas por chamada de properties. Cabeçalho little-endian.|
|27|build_properties|Duas leituras com digest fixado por execução. Reusar caminho entre fingerprint e vendor.|
|28|properties|Em stage, 10 ou 15 nomes em ordem fixa. Conferir três áreas existentes. Status privado publicado separadamente no lançamento.|
|29|compose|Por manifesto composto, preservar espaços e recusar envelope inválido.|
|30|mounts|Validar cada geometria antes de deduplicar. Manter ordenação das linhas completas em colisões com data e system.|
|31|data_system|Uma criação em direct ou stage, antes de declarar UID e GID.|
|32|data_geometry|Verificar captura antes de editar flags e anexar registro.|
|33|publish_inventory|Publicar XML antes de reler inventário para mounts. Escritas no mesmo manifesto impedem paralelização ingênua.|
|34|install_properties|system_profile e visual/provision abrem o leitor após anexar propriedades de build.|
|35|direct|QuickCore via binder_domain/direct publica inventário e boot_id sem gerar lista mutável.|
|36|boot_id|Uma identidade por boot, bits de versão e variante, recusar segunda criação.|
|37|managed_framework|Em stage, verificar fragmento keystore antes de compor serviços.|
|38|stage|Preparar sessão e firewall em ordem, gráficos apenas em preview, devolver manifesto aberto.|

- Revisão de 14 posições originais sem crédito cumulativo por revisita.
- Otimização da lista com arrays e uma reserva pelo comprimento dos nomes. Piloto inclui área, exclui I/O real, digest e build_properties. Alocações e realocações 18 → 2 e 26 → 2. Sem inferência sobre RSS, latência ou a barra direta do QuickCore.
- Duplicação de dois formatadores removida em favor de append_property_path.
- Arquitetura mantida no proprietário boot_files. Nenhuma transferência entre divisões.
- QGK sem alteração. Consumidores internos build_properties e properties migrados. Nenhuma nova opção de Settings.
- Instrumentação do alocador do piloto. Trace session.boot_files preservado.
- Validação macOS. Vermelho `lvhB6PaW` e `XG4MCwOG`, verde nativo `bNNcidL4` com quatro testes. Piloto de coleta desatualizado em `G9n7TChz` e `BRg5xQvJ`, corrigidos imports de logs, sessão, unidades e feature keystore. `VoDeUSKF` com 16 testes aprovados, três falhas de monitor induzidas. Controle negativo de tamanho, lista byte a byte e status fora da lista. M00 e integração pendentes.

## Core 12 a 24 · Espera supervisionada

Base `e6b239ed`. Numeração do inventário congelado. Frequência por fluxo inferida da fonte, sem perfil dinâmico.

| Linha | Método | Decisão e consumidor |
|---|---|---|
|12|wait_for_activity|Uma leitura de liberação em confine_worker após handoff. Manter byte exato.|
|13|stop|Parada intencional sem destinatário delega uma vez a stop_reporting.|
|14|reported_code|Uma conversão por saída para gestão, amostra, serviços e instalador. Código ou sinal negativo permanece no protocolo.|
|15|stop_reporting|Relatar antes de classificar SIGTERM enviado ou saída anterior. Prazo de 12 s com observação armada antes do sinal.|
|16|finish|Nome check-policy específico, prazo do chamador.|
|17|wait_success|Mover validação genérica para app/supervisor, preservando sete chamadas de política, volume, apresentação e execução direta.|
|18|policy_command|Preparar diretório, política pré-compilada, socket e stdin por processo. sealed trata descritores.|
|19|direct|Seleciona modo direto uma vez por lançamento.|
|20|installation|Seleciona modo de instalação com log próprio.|
|21|logged_policy|Compartilha limpeza de ambiente e redirecionamento. Preservar distinção de logs.|
|22|start_policy|Transferência do endpoint e descarte do comando antes do handshake.|
|23|prepare|Grant por fase, ambiente permitido e scratch opcional do avaliador.|
|24|supervise|Confirmar fase antes do spawn, separar canal de gestão, servir readiness enquanto o monitor avança e recolher com precedência do erro de monitor. Preservar prazo de 3 s.|

- Revisão individual de 13 posições sem crédito duplo.
- Otimização computacional sem ganho medido. Espera bloqueante sem worker adicional.
- Duplicação reduzida de cinco configurações sem pipes para uma e dois testes tardios de timeout removidos.
- Arquitetura em `core/app/supervisor.rs` por depender do observador macOS. A guarda continua em services e a captura do runner mantém os pipes.
- QGK sem alteração de admissão ou ciclo de vida.
- Consumidores de wait_exit em wait_success, services (W 12 s e K 3 s), installer (W 60 s condicionado à fase) e artd (3 s após kill). Só a sondagem P pode devolver pendência.
- Observabilidade preservada em child_sample, artd e callback de parada. Nenhum evento novo.
- Validação focal em macOS, biblioteca com keystore e telemetry. Vermelho `2raWDLWG` por método ausente e visibilidade. Verde `TCUXvmMp` 46 aprovados e três ignorados. Prazo zero conserva filho vivo, saída 23 preserva status e erro nomeado. `EhLvfJmE` 49 testes de pilotos aprovados, três pânicos declarados de observador e supervisor. Integração e M00 pendentes.

## Revisita Core 2 a 11

Após eb151384, os seis fluxos afetados indicados pelo GitNexus passavam por verify_pending_app. F3KKiqgs confirmou quatro casos nativos e XtT1EUGE três de administração. O primeiro inventário de revisões por arquivo não é usado como prova da segunda onda.

| Linha | Decisão por método de app_snapshot |
|---|---|
| 2 descend | Uma abertura por componente intermediário. Só criar em projeção, preservar o descritor de origem. Revisita. |
| 3 relative | Devolve posse do pai para criação. Clona o descritor da raiz só para uma folha sem diretório intermediário. |
| 4 source | Empresta a raiz, abre a folha e exige arquivo regular. Não reutilizar o descritor de outra leitura. |
| 5 project | Reabrir pelo nome após clonar para verificar a publicação efetiva, inclusive após troca do pai. |
| 6 jars | Na captura inicial, validar unicidade, pares file/fs, dígitos hexadecimais inclusive maiúsculas e metadados exatos. A identidade canônica minúscula tem outro contrato. |
| 7 freeze | Uma vez por projeção. Prefixos literais dos quatro módulos substituem formatação por linha do classpath. Retém linhas próprias após a vida do manifesto. |
| 8 check | A cada criação, comparar o mesmo subconjunto de linhas já validado em ordem, sem remontar conjunto e vetor. Igualdade exige ambos os iteradores esgotados. |
| 9 native_pin | Exige uma única entrada por caminho de JNI. A segunda consulta no iterador detecta duplicata. |
| 10 create | Validar a projeção antes da composição do manifesto. Preservar ordem de publicação, verificações e propriedade dos descritores. |
| 11 add_trusted_roots | Escrever cada arquivo antes de acrescentar as linhas ao buffer de manifesto. Uma única publicação final. Formatar no próprio buffer. |

Indicadores. Dez endereços reexaminados, sem extrapolar cobertura. Otimização de duas alocações novas para zero na comparação da fixture. Uma seleção compartilhada entre jars e check. Nenhuma nova migração entre proprietários, mudança de QGK ou evento de runtime. Mantidas as garantias de validação da primeira leitura. A frequência é por operação, sem benchmark de abertura.

Validação em macOS Apple Silicon. uzL72MSL mediu duas alocações e falhou no limite zero. 4PZbZ1wC passou quatro casos, ampliados para cinco em 8HMX2gEX. O caso das raízes verifica bytes e ausência de alocação de formatação com buffer reservado e digest simulado, sem medir o cálculo do digest ou a E/S. dqvjcVLZ passou dez testes nativos de app_snapshot, regime e snapshot com keystore,telemetry. Sem bateria integral ou M00.

## Core 427 a 455

A fila compactada verificada tem 455 linhas com cabeçalho. Os números são endereços históricos. Oito filas originais preservadas. Este recorte inclui revisitas já documentadas em [fachada](#fachada-e-leituras-do-container) e [prévia](#identidade-da-prévia). O fim do arquivo não equivale a 454 revisões comprovadas.

| Linha | Responsabilidade e custo por chamada |
|---|---|
| 427 default | Totals inicializa contadores por grupo. Some(0) distingue cobertura exclusiva inicial de tempo desconhecido. |
| 428 adopt | Transfere o Arc de Handoff à nova thread e recomeça a profundidade sem perder trace e pai. |
| 429 settled | Executa trabalho uma vez. Preserva retorno sem classificação, sucesso e erro explícitos. |
| 430 handoff | Só o vínculo proprietário pode atravessar threads. Uma referência forte por passagem. |
| 431 invalid | Concentra formatação de erros do container no caminho de falha. |
| 432 random | Solicita 16 bytes ao host por nonce. Não reutilizar identidade entre operações. |
| 433 recover | A fachada chama transaction::recover uma vez e relata falhas sem tomar posse do diretório. |
| 434 install_source | A projeção lê origem do recibo em location.rs. Preserva padrão manual para recibos antigos ou ausentes. |
| 435 installed_signers | Empresta signatários atuais e linhagem sem cópia. |
| 436 launcher_name | Lê dica de exibição limitada a 255 bytes. Não seleciona código executável. |
| 437 install_confirmed | Move o digest esperado para opções próprias antes da instalação. |
| 438 install_with_options | Lê o conjunto uma vez e transfere Received ao consumidor. |
| 439 install_received | Confere confirmação, splits, identidade e política antes de publicar. Preserva recusa do alvo silencioso obsoleto. |
| 440 preflight | Leitura limitada pela fonte. Erros do host continuam distintos de rejeição. |
| 441 preflight_bytes | Encaminha bytes sem digest ao verificador comum. |
| 442 preflight_bytes_with_digest | Reutiliza o digest e mantém a medição select.signature. |
| 443 verified_profile | Reaproveita a assinatura da instalação, sem nova leitura. |
| 444 opening_profile | Limita antes de verificar. Reavalia assinatura, manifesto e regras inclusive ao reutilizar a inspeção de conteúdo. |
| 445 split_profile | Confere a parte e para no primeiro bloqueio. Só memoriza a inspeção elegível. |
| 446 verified_profile_with_digest | Confere inventário com a assinatura antes de entregar o relatório. |
| 447 install_profile | Rejeita incompatibilidades antes das regras de instalação. Só concatena texto no erro. |
| 448 install_rules | Preserva ordem de namespace, tamanho, signatário e SDK. |
| 449 reserved_install_package | Encaminha consulta sem identidade à mesma política. |
| 450 reserved_install_package_for | Compara limites de namespace e catálogo sem normalizar por alocação. Mantém exceções condicionadas ao signatário. |
| 451 deferred | Removida a procura por texto na evidência. Doctor fornece o resultado tipado das duas variantes AET-061. |
| 452 blocking | Filtra Finding::Blocking por referência e permite curto-circuito em split_profile e inspect_verified. |
| 453 report | Consome as mesmas variantes. Só formata avisos e bloqueios e preserva a ordem. |
| 454 sdk_level | Recusa prefixo não canônico antes de interpretar u16. |
| 455 static_profile | Verifica signatário, namespace, versão, SDK, configuração e launcher. Sem relaxar as condições do perfil. |

**Indicadores independentes.** Revisão de 29 posições, incluindo revisitas. Reconstrução do Core em `domain/diagnosis`, que passa a representar o efeito do diagnóstico na admissão. A API pública Check e o resultado estrito do Doctor permanecem. Consumidores migrados são a filtragem e o relatório, incluindo prévia, splits e memorização. Duplicação eliminada em duas rotas de preflight e quatro comparações do tamanho. Otimização remove buscas por substring, sem reivindicar redução de latência. O Doctor projeta os resultados internos de volta para Vec<Check> sem clonar as mensagens. QGK inalterado. Observabilidade preserva as etapas de verificação. O piloto de atribuição passou a importar as constantes de gates.

**Validação.** ezk6Tmlb encontrou o import ausente, tfvn2b8z passou 23 casos de telemetria. Q2q5zF40 reproduziu classificação por mensagem, crNPziYs passou oito casos após a mudança. DnpKA3qv apontou dependências antigas dos pilotos de inspeção, identidade e migração de constantes. Y0XRKJSt e 2vqZ1LdE confirmaram os ajustes, preservando os hashes históricos. OrEpzOWI mostrou a ausência do verificador compartilhado de limite. xVheen9m passou 22 casos nativos em macOS Apple Silicon, cargo test --lib com keystore,telemetry. XGi2psDb passou 32 pilotos de admissão e instalação. As repetições não são somadas. Sem validação integrada, M00 ou alteração de autorização de carga nativa.

## Core 418 a 426

| Nº | Revisão individual |
|---|---|
| 418 preference | read_preference e engine aplicam fallback só na ausência. Limite em bytes antes de UTF-8, uma chamada de parser. |
| 419 Declaration::parse | Limita entrada antes do JSON. Consome campos por valor, rejeita tipos e nomes desconhecidos e exige schema. |
| 420 automation | A abertura testa primeiro o ambiente literal ou a autorização descartável. Só procura o signatário se o lugar for aceito. |
| 421 tool | Abertura condicionada ao par ambiente e chave. Busca linear com curto-circuito no documento de até 16 KiB. Sem índice adicional por leitura. |
| 422 texts | Move strings do array e interrompe no primeiro item recusado. Não duplicar validação após coletar. |
| 423 digests | Seleciona o validador hex compartilhado por ferramentas e signatários. |
| 424 cancel_and_wait | No timeout ou erro, observar antes de sinalizar. Se kill falha, liberar os leitores antes da última tentativa do dono. |
| 425 still_running → Running::try_wait | Preserva ExitStatus, inclusive o já coletado. Repete apenas Interrupted. Ok(None) comprova atividade. ECHILD segue erro. |
| 426 Drop | Em saída normal, erro ou unwind, faz a última observação e aguarda após a tentativa de cancelamento apenas quando vivo. A espera final continua sem prazo. |

Reconstrução do Core. O serviço de supervisão passou de um predicado privado a uma observação tipada disponível dentro do Core. Migração de consumidores. Quinze pontos em sete arquivos, processes (1), child_sample (1), services (1), artd (2), managed (2), installer (5) e direct (3). A contagem é de chamadas de produção, exclui as sondas diretas dos testes. O caminho especializado de processos POSIX e os veredictos de cada protocolo ficam nos respectivos proprietários. GitNexus identificou consumidores como advance, release_activity e start. Não resolveu o antigo predicado ou os métodos do instalador, conferidos no código pelo Context Mode.

Duplicação. Removidos os acessos diretos a try_wait do Child nesses pontos. Uma implementação da decisão sobre interrupção e nenhuma espera ativa adicional no caso normal. Otimização computacional sem ganho de tempo atribuído. QGK sem mudança. Observabilidade usa o mesmo resultado da supervisão sem mudar a serialização.

Validação em macOS Apple Silicon. XbnbChSG reproduziu a ausência de try_wait na guarda. Am5nI9SA passou 37 testes nativos com keystore,telemetry, três ignorados (confinamento do worker, confinamento de artd e arquivos da imagem). iFEqjgSz mostrou simuladores sem o método e sem unidades e uma divergência na prova histórica de transferência de serviços. Comparação com 086013a8 confirmou uma única mudança da fixture de parada para o evento tipado. O piloto exige exatamente essa substituição e confere o digest original da região reconstruída. Os simuladores exercitam o método real com o tipo de saída da respectiva fixture. 3moboANN passou 30 casos e Xmg0DolH mais 45, incluindo controles de interrupção, código de saída e perda de posse. Sem bateria integral ou M00.

## Core 410 a 417

| Nº | Responsabilidade, frequência e decisão |
|---|---|
| 410 before_stop | Selecionar uma vez pelo nome na ativação de cada serviço observado. Cinco papéis elegíveis. Desconhecido continua sem evento. |
| 411 ChildEvent::fmt | Escreve identificadores estáticos no formatador e só interpola geração e fase para artd. O gravador consome o evento sem remontar o nome. |
| 412 Denial::fmt | Formata motivo e correção no destino quando a recusa é apresentada. Sem alocação intermediária própria. |
| 413 decide | Por pedido, preserva a primeira recusa. Assinatura e origem precedem lugar, modo, declaração e autorização de debug. Não avaliar em paralelo. |
| 414 Check::new | Doctor e admission_check constroem evidência por verificação. Consome a String já produzida e conserva o nome da fase emprestado. |
| 415 parse | CLI e abertura reconhecem três nomes exatos, sem normalizar ou alocar. |
| 416 name | Devolve literal estático por regime. A correspondência de ida e volta está coberta. |
| 417 uses_system_server | Predicado compartilhado pela preparação, recuperação e reserva. Mantém QuickCore fora do adaptador gerenciado. |

Otimização e duplicação. No caminho de parada observado de Service::advance, duas consultas ao papel passaram a uma. Sem reivindicação de tempo medido. Arquitetura e consumidores. Um consumidor migrou o estado pendente de nome textual para ChildEvent do contrato existente. Nenhuma nova divisão, serviço ou mudança no QGK. Observabilidade. Mantidos os nomes do fio, coleta antes do término, inatividade sem trace e descarte único do evento.

Validação local. O piloto uHXQu3T2 detectou o nome textual no consumidor e a dependência ausente de constantes de logs. XHSaUnWt revelou a dependência de unidades e a asserção pelo tipo antigo. O harness passou a usar os módulos reais. 0T8FG3F8 passou sete testes de diagnostic_event, trace_decision e child_sample. qOrIhhoi passou cinco em core_session_split. C2rrmcC9 passou nove testes Rust de serviços e QuickCore, ZnPfgkfh mais nove do mesmo executável em política e regime. Sem cobertura nativa adicional atribuída ao Doctor. A busca MCP apresentou erro interno temporário, conferida via ponte local de Context Mode e restabelecida. GitNexus não resolveu Check::new pelo nome, conferido no original pelo Context Mode.

## Core 401 a 409

Revisão estrutural da segunda onda. A frequência é por entrada salvo indicação específica.

| Nº | Método e decisão |
|---|---|
| 401 | enter prepara páginas por segmento e pilha, ordena antes de publicar, mantém sinais, TLS, x18 e transferência de controle na thread dedicada. Sem distribuição dessas transições. |
| 402 | probe_entry concentra a invocação emprestada de quatro páginas dos três probes. |
| 403 | probe seleciona TLS e delega sem reconstruir o ambiente. |
| 404 | measure_original_prefix preserva o perfil original da medição. |
| 405 | bootstrap_worker encaminha política TLS e trace do worker pela entrada de prova. |
| 406 | launch_worker delega ao lançamento com trace habilitado. |
| 407 | launch_worker_with_trace rejeita argv vazio antes da admissão e usa pilha de 64 páginas com a estratégia de produção. |
| 408 | bionic_worker_boundary preserva o símbolo externo de observação imediatamente antes da transferência. |
| 409 | bionic_boundary só formata o diagnóstico de entrada pendente. Não deslocar para a execução normal. |

Otimização computacional integrada ao vínculo conforme [medição e limites](paralelismo_quickcore.md). Sem nova consolidação do QGK, transferência entre divisões ou eliminação de duplicações neste recorte. Um consumidor migrado, quickcore/binding. Os demais continuam no preparo serial. Instrumentação adicional de defaults, sem supervisor global. O serviço collect_scoped trata supervisores de retorno unitário. A coleta tipada da imagem continua no proprietário do vínculo.

Validação tKyaCB1i falhou antes da implementação por ausência de collect_image. o1NQxiFK passou 10 casos incluindo coleta após erro, precedência e fallback. As execuções completas estão discriminadas no relatório. A fila e os inventários permanecem inalterados. Sem integração final ou M00.

## Core 394 a 400

[Mapa da abertura e experimento](paralelismo_quickcore.md). A frequência abaixo é estrutural.

| Nº | Revisão individual |
|---|---|
| 394 probe_impl | Chamado pela entrada de prova e pelo lançamento do worker. Calcula identidade para LinuxWorker uma vez e reaproveita o resultado na admissão. Mantida a decisão antes da entrada. |
| 395 open | Um digest por arquivo. Encaminha sem lista dinâmica ao verificador de intervalo. |
| 396 open_all | Distribui índices com contador relaxado, inclui o chamador no limite de quatro e ordena os resultados após coleta. Uma falha de criação reduz o paralelismo. Correção após a prova 409, o worker real também reutiliza publish_activity_hwui em tests/differential/m03.rs. |
| 397 open_unread | Abertura sem seguir link e sem bloquear antes de conferir a versão. Não equivale a validar digest. |
| 398 open_with | Mesmo descritor para tamanho, digest, EOF e entrega. Coleta de uso condicional, não somar CPU de processo de intervalos sobrepostos. |
| 399 finish | Reconfere versão no descritor e no nome antes de restaurar modo e posição. Preserva as duas verificações. |
| 400 read | Conta pedidos e maior buffer, inclusive a tentativa de EOF. A métrica é tamanho solicitado, não bytes lidos. |

Otimização computacional em experimento isolado. Duplicação, reconstrução estrutural do Core, QGK e migração de consumidores sem alteração neste recorte. Instrumentação de teste com relógio monotônico e RSS externo. Validação de cinco casos de artefatos em release (kQeZEpGi), 24 amostras válidas de sobreposição e dois aquecimentos. Rustfmt 7O0bv1oW aponta quatro diferenças anteriores em image.rs, fora do módulo experimental. Integração e M00 pendentes.

## Core 387 a 393

Na base 41aceefd, a fila permanece intacta. Revisão individual de sete métodos.

| Nº | Chamadas, custo e propriedade |
|---|---|
| 387 module | Por site observado, corta prefixo e sufixos emprestados. A identificação da fonte permanece na ponte. |
| 388 arrive | Uma chegada por passagem. Transfere a correlação para a identidade da thread de destino. |
| 389 settled | Entrega trabalho e bytes ao produtor. A política de registro continua no serviço. |
| 390 carry | Aloca a passagem somente quando há handoff. Sem agendador próprio. |
| 391 run | Uma execução por filho. Mantém ambiente, pipes e guarda de término no supervisor. |
| 392 finish | Uma vez por pipe. Dispensa a leitura residual ao atingir o limite, reaproveita o vetor UTF-8 válido e preserva substituição de sequências inválidas. |
| 393 wait | Drena ambos os fluxos mesmo após o limite, aguarda o filho e mantém cancelamento e coleta no prazo. |

Otimização computacional comprovada por identidade do buffer cheio, sem medição de tempo. Duplicação eliminada em três conversões de vetores próprios. Reconstrução do Core e QGK sem transferência neste recorte. Consumidores migrados para `shared/codecs/utf8` são finish, retention::tail e codesign. O codec genérico atende host e Core. Rust mínimo 1.85, operação padrão equivalente desde 1.99. Instrumentação existente revisada, sem novos eventos.

Validação local macOS Apple Silicon, rustc 1.100.1, cargo test --lib com keystore,telemetry. QYFWGtWm revelou a cópia e WouldBlock no teste de consumo de reserva. Os dois testes de perfil passaram isolados em UYbgaUev. Depois da mudança passaram 24/24 em série (5w6a3GCK) e 24/24 em paralelo (tjwPdvFI), incluindo corte de caractere, saída extensa e timeout. Causa do WouldBlock inconclusiva. Sem bateria integrada ou M00.

## Aether Traces local

30/12/2026 · AET-244/245 · `5a843ab3` e `e4461683`. Leitor em interfaces/admin/src/traces.rs, binário aether-traces-reader e testes em interfaces/admin/tests/traces.rs. Interface SwiftUI, script de bundle e verificador em [interfaces/traces](../../../interfaces/traces/README.md). Instalação solicitada em `/Applications/Aether Traces.app`, sem versão anterior. macOS 27.0, Swift 6.4, arm64, alvo macOS 14+. Versão 0.23.73 (231), dev.aether.traces, assinatura ad hoc local.

Leitor vermelho `luyubkm8`, verde 3/3 `v31NbnFi`, leitura real `yCFDJypC`. Bundle final `SPH2TWfG`, verificação instalada `1sLk9FBY` e `vRklLyUT`, abertura `UKSGuXRE`. Sessão 4eae06d5 com 22 etapas em 639057000 ns, zero falhas indicadas. Casos sintéticos de evento e método v2 exibiram uma falha cada como previsto e versão desconhecida foi rejeitada. Observação da janela pelo subagente com dez sessões, busca quickcore selecionando 7 de 22 etapas e detalhe session.apex de 188,70 ms. O app lê capturas disponíveis e não ativa coleta. Sem notarização, coleta ao vivo, medição de overhead ou aprovação de marco.

## Volumes e entrada única do APK

30/12/2026 · Segunda onda em `d8426918` e `8f241db4`. Revisão dos métodos da fila original, com chamadas verificadas no GitNexus e no Context Mode.

| Core | Frequência, contrato e decisão |
| --- | --- |
| 367 volume::Lease::settings | Por abertura de Settings. Conferir .bak e .new antes de ler cada uma das quatro tabelas, config opcional. Preservar releituras de versões, diretório e vínculo dos dados. Mesma composição de nomes que native_fresh_settings, que exige ausência de todos os 16 nomes. |
| 368 acquire | Por aquisição de volume em preparo ou lançamento. Criar somente no caminho solicitado. Manter abertura relativa ao pai antes da trava. |
| 369 existing | Quando o consumidor já selecionou o diretório. Transferir o descritor exato para lock_root sem reabrir o nome. |
| 370 lock_root | Identificar a raiz e manter o bloqueio exclusivo nela. Criar anchor, objects e data apenas no volume novo. Manter data disponível ao escritor independente. |
| 371 inherit | Um descritor duplicado por adaptador. Preservar a mesma descrição aberta até o último dono encerrar. Não desbloquear antecipadamente nem transferir o descritor de dados no lugar da raiz. |
| 372 display::PreferenceError::fmt | Em erro de preferência. Manter a descrição de InvalidData no adaptador. |
| 373 source | Preservar a origem apenas quando há erro de codificação. A política de ausência permanece distinta. |
| 374 doctor::check | Diagnóstico da CLI por APK. Descartar o inventário ao terminar a análise e marcar assinatura e execução como indeterminadas. |
| 375 inspect_file | Entrada da CLI de inventário, mapeamento com o leitor comum. |
| 376 with_apk_bytes | Transferido de doctor para apk_input. Arquivos regulares mapeados desde zero. Fluxos não regulares passam ao leitor limitado do pacote sem fechar e reabrir. |
| 377 check_bytes | Entrada sem digest prévio. Não supor que o chamador verificou o conteúdo. |
| 378 check_bytes_with_digest | Inspeção de alto impacto usada também na admissão. Manter inventário, avaliação ELF, DEX e classificação por ABI. Não alterar a origem do digest opcional. |
| 379 policy::RefusedDeclaration::fmt | Mensagem de permissão da declaração local, sem expor conteúdo. |
| 380 source | Preservar o erro de I/O para diagnóstico. |
| 381 from | Converter recusa de domínio em PermissionDenied apenas na fronteira de aplicação. |
| 382 Declaration::read | Ler objeto privado limitado. Somente ausência admite default. A gramática permanece no serviço de configuração. |
| 383 probe::ProbeError::class | Manter distinção entre entrada recusada e erro do runner. |
| 384 fmt | Preservar a etapa no diagnóstico. |
| 385 probe | Uma seleção por formato. Ler quatro bytes completos. Entrada curta continua com formato desconhecido. Entregar o descritor selecionado ao caminho APK. ELF conserva o contrato do runner. |
| 386 probe_apk | Consumir o arquivo selecionado, validar inventário e biblioteca antes de entregar a imagem ao runner. Preservar ordem das mensagens. |

- Revisão de vinte métodos. Próximo 387 em profile.rs. A fila permanece a original.
- Custo de montagem de 16 nomes no piloto de origem fresca passou de 28 alocações ou realocações a zero. O piloto não mede o consumo de I/O real. Uma segunda abertura eliminada na detecção de APK e no fallback de fluxo.
- Duplicações removidas na composição dos caminhos e na verificação do tamanho máximo. Não há cache global das versões. Sem paralelizar confirmação e leitura do mesmo objeto.
- Arquitetura do Core com novo dono em `core/app/apk_input.rs`. A plataforma mantém ReadOnlyMap. O subsistema de pacote conserva leitura limitada, limite e conversão de erro. O nome da tabela usa espaço de pilha com escrita limitada antes de consultar o sistema de arquivos.
- QGK sem novo contrato ou executor. Migração de doctor e Native Probe para a entrada comum e dos dois caminhos de Settings para probe_settings_files.
- Instrumentação por contador do piloto de alocação, sem mudança nos eventos do runtime.
- Validação R248-VOL1 com baseline `OpLZ43ad`, vermelho `MtPWPcUh`, verde 8/8 `wRKmsUCU`, 6/6 nativos `tHL9df8i` e formatação `CIKtvleK`. R247-INPUT1/2/3 em `8zV8ULEo` (vermelho), `2Dn6a7oR` (11/11), `6fsX97dx` (12/12, 16 avisos). Casos de fluxo por socket, renomeação, prefixo divergente, truncado, vazio e limites. O piloto native_admission ainda buscava a antiga declaração de MIB em `41R2I6JK`. Com as constantes do Core, `HUbRC1ML` passou 8/8. Formatação `jKG5MI8u` mostrou diferenças herdadas em doctor.rs. Comparação com HEAD sem novas linhas divergentes nesse arquivo. Demais arquivos aprovados em `zYfoPvcn`.
- Governança incremental `xuCFL0Ce` sobre 5f0c7b4c até 8f241db4. Grafo `GHUdVN8c` consultado para 44 arquivos de código, 287 pares dirigidos distintos. Arestas inferidas exigem conferência na fonte. 56 arquivos alterados, 240 métodos em escopo, 143 realocações e 138 vizinhos indicados para revisão. A02a e A06a comprovados. Nenhuma violação registrada, 32 requisitos sem prova, saída 1. Sem extrapolar para conclusão ou M00.

## Transferência única por geração

30/12/2026 · AET-241/248 · `6a69bbf9`, `6d832550` e `cae88e5f`. Segunda onda em visual_request. GitNexus atualizado em `TvKYzvNI` para recuperar métodos ausentes do índice anterior. A fonte complementou as referências indiretas.

| Core | Evidência de responsabilidade e decisão |
| --- | --- |
| 356 InstalledCode::app | Worker, sessão direta e cache consultam o mesmo descritor lógico do app. Acesso por valor sem clonar arquivo. |
| 357 installed | A preparação direta toma o arquivo emprestado. Manter o descritor vivo e a propriedade em InstalledCode. |
| 358 admit_direct | Antes do comprovante, depois da espera e após a projeção, reconferir alvo e raízes. Uma única sequência local, executada três vezes. O preparado é descartado se a última validação falhar. |
| 359 selector | Selecionar pelo pedido de 81 bytes, geração, digest e modo. Manter os seletores 5 e 9 do adaptador. |
| 360 read_dispatch | Um quadro completo de 17 bytes por transição. Quatro chamadas condicionadas pelo regime. Leituras parciais não autorizam progresso. |
| 361 check_dispatch | Por recibo, exigir geração, seletor e vínculo vivo do APK. Não reutilizar metadata entre etapas. |
| 362 check_storage | Decodificar os cinco campos do comprovante, conferir sequência, tag, APK e raízes distintas. Comparar o par de inodes pelo mesmo método usado pela abertura direta. |
| 363 supervise_finish | Canal com ordem A/F/D, PID estável e perda de dono tratada à parte. Preservar a espera interativa e o prazo após F. Sem tráfego por quadro. |
| 364 bind_packages | Por geração, registrar uma única entrega mesmo durante o preparo. A publicação da resposta é independente da retirada do recurso. |
| 365 cache_decision | Checar identidade antes da retirada. Soltar a trava antes do preparo e publicar o resultado uma vez. Após falha do preparo, a geração continua consumida. |
| 366 acquire | O adaptador resolve o digest e adquire código e partes antes de usar dados CE. Manter as verificações físicas e de identidade. |

- Revisão individual de onze métodos. Próximo 367 em volume.rs. Os métodos novos não avançam a fila original.
- Otimização de concorrência com escopo de trava limitado à transferência. Sem alegação de ganho de latência. Uma geração não reabre durante a preparação.
- Duplicação eliminada nos protocolos de entrega e na comparação de raízes. Nenhuma das revalidações obrigatórias foi removida.
- Reconstrução do Core em `foundation/synchronization.rs`. LaunchSlot compõe OnceLock e Mutex da biblioteca padrão. A invariante de propriedade por geração não faz E/S. Uma nova geração usa outra instância. Comprovante, volume, canal, log e decisão de cache permanecem especializados.
- QGK sem novo registro ou executor. A espera por recibo continua no dono da sessão, com a mesma afinidade e ordem.
- Migrações de Grant e Decisions para LaunchSlot, e de admit_direct e check_storage para require_data_inodes. O piloto reproduziu uma segunda vinculação na própria chamada de preparo antes da mudança. Não foi observada uma segunda vinculação no fluxo normal.
- Instrumentação preservada em open.installd_receipt. Pilotos contam revalidações, consumo, descarte e inicialização.
- Validação inicial `ZRlK1RGl` e `0bFqhOgA` expôs constantes e temporizador ausentes dos pilotos. `ZHQTn4mv` passou 9/9. R248-ROOT2 vermelho `PNxQmlwI`, ajuste de visibilidade do piloto após `5RTqG41J`, 10/10 `pSmQmAOa`, nativos 12/12 `vX6aIIDA`, formatação corrigida de `K9tDEQxe` para `WNWKnccW`. R248-SLOT1 vermelho `q7tGReDO`, verde `P2gqAZ4K`. R248-SLOT2 e conjunto nativo 15/15 `qKQv6BKX` com 16 avisos, formatação `uqpMkoH2`. Dois grupos de quatro participantes concorrentes tiveram um vencedor por operação e geração. `ks5TTPRd` indicou mudança paralela do limite do APK e formatação de late_apk. O piloto agora aceita o caminho novo para o mesmo limite sintético. O resumo original do teste inline segue exigido, com normalização somente da quebra de linha identificada. `VsMqgIsO` passou 12/12. Mudanças paralelas de produção mantidas fora dos commits. Sem integração completa, M00 ou atualização do binário local.

## Candidata local 231

30/12/2026 · Versão 0.23.73+231 em `3a29d37d`, conforme ADR 078. Candidata local de correções compatíveis, sem tag, instalador ou publicação. Compilação na árvore principal com edições paralelas, sem reivindicar reprodução exata de um commit isolado. Plano de release 7/7 em `Uie57jMD`. CLI por `cargo build --release --locked --offline --features keystore --target-dir "$PWD/target" -j 3` em `boKv7iC4` (14 avisos), dashboard no mesmo destino por manifesto próprio em `WBo9uePm`. Assinaturas estritas verificadas em `5Tn3rWIx` e `t6u5FKbw`. Versões confirmadas em `EK1nBmBv`, `Dg4lxncm` e `oWF6bCXW`.

Prova `./target/release/aether run org.fossify.math on quickcore --hold 5 -l` com ANDROID_HOME do host e cópias privadas de manifest.json e package/base.apk em HOME descartável sob target. As execuções `jhqEUyOs` e `i5IfkPKo` saíram com 0, seis e sete quadros visíveis. Sem sinal fatal identificado nos logs inspecionados. Ambas registraram ZipException: zip END header not found. Não demonstra interação completa. Em /tmp, `YC4jBpx4` falhou com invalid data e `AVhCRfzT` com máscara 077 chegou a shared storage: Operation not permitted. A causa não foi isolada. Nenhuma permissão do runtime foi relaxada. O ambiente rejeitou limpeza por comando recursivo e a prova usou TemporaryDirectory com escopo automático. Sincronização local retomada após espaço livre voltar a superar 1 GiB. A fila 356 permanece aberta.

## Partes do APK e recuperação de código

30/12/2026 · AET-241/247, `c4406b17` e `718230fb`. Revisão individual em `visual/splits.rs` e `visual/update.rs`. Frequência por chamada, sem extrapolação para uso real.

| Core | Consumidores, custo e decisão |
| --- | --- |
| 346 refused | Construção do erro apenas em rejeições de autenticação, requisitos ou leitura. Manter InvalidInput local. |
| 347 authenticate | Entrada externa e aprovação. Reservar a capacidade da lista após conferir o limite. Manter assinatura por APK, detecção de duplicata sem distinção de caixa antes de ordenar e validação de ABI. Busca de duplicatas quadrática limitada a 64 partes. |
| 348 member | Por parte. Nome, pacote, versão, signatários e componentes antes da aceitação. Erro de identidade distinto. |
| 349 complete | Aprovação após autenticação. Quando a base dispensa partes, evitar criar listas de tipos que não participam do resultado. Preservar faltas e sua ordem nos demais casos. |
| 350 read | Por arquivo ou pasta. Dimensionar a lista de partes após conferir que há de 1 a 65 APKs. Manter ordenação, identificação de uma única base e propagação de erros de leitura. |
| 351 of | with_code. Consultar uma vez a lista do app. Reutilizar os mapas do container validado e preservar a inspeção nativa por parte. |
| 352 settle | Recuperação e fim da troca de código. Reler o registro da versão corrente antes da seleção, sem reutilizar estado anterior à publicação. |
| 353 leave_only | Por reconciliação. Selecionar diretórios com prefixo ~~ antes de copiar o nome. Manter todos os nomes internos para distinguir diretórios mistos. Fixar e reconferir arquivo e diretórios antes de remover alternativas. |
| 354 installed | Por atualização. Preservar a leitura limitada da versão anterior e verificação independente do caminho atual, metadados, conteúdo e assinatura. Não compartilhar autorização entre descritores. |
| 355 replace_code | Em troca de versão. Preservar ordem das provas de origem, versão e dados, publicação, nova reconciliação e limpeza do cache. |

Indicadores independentes

- Revisão de dez métodos. Próximo 356, visual_request/code.rs::app.
- Otimização medida no piloto de uma base e uma parte opcional. Leituras de tipos de 2 para 0, duas assinaturas verificadas. Base obrigatória e duas partes continuam com três leituras. Duas varreduras com 64 pastas alheias e um arquivo ~~file passaram de 130 nomes irrelevantes copiados para zero. Sem medição de latência.
- Duplicação removida na seleção posterior à cópia. Limite do manifesto de ambiente e cota do PackageInstaller são decisões diferentes, apesar do valor atual coincidir.
- Arquitetura do Core com seleção semântica em leave_only e enumeração física pelo mecanismo existente de macOS. Nenhuma nova raiz ou fila de execução.
- QGK sem alteração. A ordem de publicação e a reserva do volume permanecem requisitos locais.
- Migração de um consumidor para private_files::entries_matching. Preservar entries para as pastas internas.
- Instrumentação dos pilotos por TYPE_READS e UNRELATED. Sem alteração no Aether Traces.
- Validação de partes em `1pWSO86S` (duas leituras desnecessárias e dois pilotos sem constantes), `ZnNlaohs` (6/6 após importar BASE_APK e APP_DIR_PREFIX dos proprietários), `JqXkXPkV` (26/26) e `IhLhrTRN` (40 aprovados, um ignorado). Formatação de `OoYYwTLJ` para `2tN8ZlS5`. Atualização em `mTqYaaBc` (130 nomes), `58MkNp1T` (2/2), `tCfTQWlx` (26/26), `h6k5ms6H` (40 aprovados, sealed_app_data_matches_the_installed_directories ignorado, 16 avisos). O filtro inicial não selecionou os testes de diretórios. Rerun por reconstrucao_diretorios em `jmeTi5CK` passou 3/3. Formatação de `uPVMMlUM` para `AYmqfZhC`. Sem M00.

## Recuperação e publicação do runtime

30/12/2026 · Segunda onda, `core/app/activity/visual/recovery.rs` em `7240934a` e `8c736913`. Chamadas diretas e indiretas conferidas no GitNexus e na fonte, inclusive as importações da fachada em launch. Frequências por ramo da operação.

| Core | Caminho e decisão |
| --- | --- |
| 339 create | Uma pasta privada por abertura temporária. Reusar a raiz de workspace no provisionamento. Manter reserva e remoção por descritor após o uso. |
| 340 prepare_installed | Por instalação registrada. Diretório verificado e caminho têm usos distintos. Manter ambos. |
| 341 prepare | Uma coleta de estágios e uma administrativa antes de decidir se há volume preservado. Não paralelizar coleta e escolha do caminho. |
| 342 stage | Por preparo ou restauração. Nome aleatório e criação relativa ao pai. Nenhuma reserva compartilhada entre volumes. |
| 343 restore_runtime | Com dados existentes. Sob lease, executar settle, verificar código e estado e repetir a verificação após troca. Preservar exclusividade antes de remover o runtime antigo. |
| 344 prepare_runtime | Por novo volume. Conferir a identidade do diretório antes da prova, mover volume e sincronizar os dois diretórios antes da publicação. Recusa não publica. |
| 345 create_admitted | SystemServer ou QuickCore. Emprestar a raiz temporária e resolver a permanente localmente. Manter verificação do código, identidade, resolução do catálogo e liberação dos bytes antes da abertura. |

- Revisão individual de sete métodos existentes. Novo método finish_runtime conferido separadamente, sem inflar a fila original. Próximo 346, splits::refused.
- Otimização computacional de uma resolução por abertura temporária. O piloto contou zero resoluções adicionais nesse ramo e uma no permanente. Sem inferir tempo ou RSS.
- Duplicações eliminadas na publicação, limpeza e sincronização. Os dois ramos mantêm preparação e comprovações próprias.
- Reconstrução no proprietário de recuperação do Core. finish_runtime renomeia sem substituir, limpa pelo descritor em recusa ou falha anterior à publicação e sincroniza o pai após sucesso. Falha nessa sincronização não remove a pasta já publicada.
- QGK sem alteração. Nenhum executor novo. A sequência depende da reserva, do volume e da ordem de persistência.
- Migração de restore_runtime e prepare_runtime para finish_runtime. create e prepare_runtime agora explicitam se há raiz temporária disponível.
- Instrumentação do piloto com contador e conferência da raiz nos dois regimes. Sem mudança em Traces.
- Validação da publicação em `bVz2HuwZ` (vermelho), `7PdcfKfN` (piloto aprovado, histórico pendente), `NMxYRgVW` (2/2) e `xlZTOPa6` (40 aprovados, um ignorado). Formatação corrigida de `vlzpRYjA` para `DrOqtC01`. Reuso da raiz em `vzf5JjHq`, `apeB0Dg3`, `R8Qc5360` (22/22) e `45bBNLTY` (40 aprovados, 16 avisos, sealed_app_data_matches_the_installed_directories ignorado por depender de fixture local). Formatação final `NytjhgJY`. Quatro mutações rejeitadas em `HkQ2eP0x`. Os resumos históricos continuam os originais, com substituições delimitadas verificadas antes da comparação e pilotos executando os corpos atuais.
- Sincronização local recusada abaixo de 1 GiB. Remoção de um cache incremental de teste inativo após conferir ausência de compiladores. Nova sincronização em `8c736913` com 5186/5186 elegíveis. Binário de release, processos e evidências preservados. Sem M00 ou bateria integral.

## Controles de admissão

30/12/2026 · AET-247 · Fechadas as quatro divergências de `rv69JHkA` no escopo dos testes estruturais. Os controles de visual, app_data e package_cache falharam em `eB88KTDp`. Verificação de importações, valores e contagem de usos das constantes antes de comparar os corpos com os resumos originais em `kWGTcpf6`. Em `Da7fDnKm` restou apenas installd.

O daemon difere de `d2642f2a` em três corpos e um teste. A revisão `48a2c7d1` usa reopened_ce imediatamente após reopen verificar DIRECTORIES. A criação ainda usa prepared_ce. Exigir a sequência completa antes de comparar o restante. A revisão `cf1171a4` passou a usar o intervalo compartilhado e incluiu o teste de limites de UID e SDK, preservado separadamente. O caminho CE de rollback vem de storage. Nenhum resumo original foi trocado. Vermelho de compilação externa ao recorte em `HQttniVt` por AndroidAttr ausente. Após a importação aparecer na árvore paralela, `1878uEMl` passou os dois testes nativos de limites e reabertura. `mnSDbflp` rejeitou dez mutações em memória em constantes, usos, condições, testes e ordenação. `3jV9AZGi` passou 22/22 em opening_reuse, approval_cost, package_admission, private_directory e visual. Apenas validação, sem contar como novos métodos ou migrações.

## Abertura da sessão do sistema

30/12/2026 · `f9064a17` · Revisão por método em `core/app/activity/visual/provision.rs`. O GitNexus indicou impacto baixo para as duas entradas CLI. A fonte complementou arestas ausentes entre módulos. Frequências abaixo são por operação, sem amostragem de produção.

| Core | Consumidores, custo e decisão |
| --- | --- |
| 333 install_visual | CLI visual, uma delegação por instalação. Preservar opções padrão de container e a fachada pública. |
| 334 prepare_stopped | CLI visual de laboratório, uma leitura por pedido. Manter validação de origem antes de pending::install e a separação do launcher. |
| 335 provision_quickcore | recovery, por volume novo ou descartável. Manter debuggable do manifesto e stage_code sob lease. A identidade pendente usa política diferente. |
| 336 with_code | provision_quickcore e update::replace_code. Inventário, bibliotecas opcionais e splits por conjunto. A projeção linear empresta bytes sem copiar APKs. Mesma imagem para resolução e escrita. |
| 337 provision_native | provision_quickcore e pending. Dados iniciais sob reserva, diagnóstico e publicação ordenados. Atualização tem registro prévio e assinatura própria. |
| 338 with_product | provision_native e replace_code. Busca linear de colisão sem distinguir caixa antes de criar snapshot. Preservar verificação de bibliotecas sob demanda, propriedades, relógio e limpeza conforme logs. |

- Revisão individual de seis métodos. Próximo 339, `visual/recovery.rs::create`.
- Otimização computacional sem ganho reivindicado. Permanecem as mesmas aberturas por execução. Sem paralelismo novo entre operações dependentes.
- Duplicação eliminada em cinco sequências de abertura do pai e do filho.
- Reconstrução do Core por ampliação restrita da visibilidade de `package_cache::session` para a atividade. O proprietário já atendia o produto. O host continua responsável por abrir o diretório. Caminhos com pai já aberto, app-session, scratch e abertura direta por caminho mantidos separados.
- QGK sem mudança de política ou ciclo de vida.
- Migração de `boot_files::{install_properties, direct, stage}`, `snapshot::visual_readiness` e `system_profile::staging::stage`. Impacto médio na análise de alterações. Preservar ordenação e o diretório fixado por descritor, sem cache global.
- Observabilidade sem mudança. Preservados os tempos de sessão e o tratamento de instalação.
- Validação R241-SESSION1, fixture privada local. Corrigido import privado em `QbjGSMye`, vermelho apenas por visibilidade em `17w6VOYm`. Em `jIhcxoct` passaram 15 testes, inclusive ausência de session com app-session presente, links no pai e filho e identidade após renomeação. Ignorado archived_counter_recovery_is_authentic_and_admitted. Dezesseis avisos. Rustfmt `yQb5q1pX` saiu com 1. Comparação das linhas adicionadas e removidas pelo formatador contra `cdfba851` mostrou as mesmas diferenças em boot_files, snapshot e staging, nenhuma no cache. Sem alteração cosmética. Candidata local 230 anterior a esta consolidação. M00 reservada ao encerramento.

## Catálogo e identidade

30/12/2026 · AET-247 · O controle do catálogo agora inclui os corpos físicos de `hex` e `hex_text` em `core/foundation/identity.rs` e exige a reexportação em `admission/digest.rs`. Preservados os 38 corpos e o resumo original. Controle anterior vermelho em `St8rmzRs`, extensão inicial em `jJXQyRMV`, catálogo e identidade 2/2 em `UA15eLYA`. Quatro mutações em memória rejeitadas em `aN2SKR8Y` (corpo alterado, cópia local, função ausente e fachada incompleta). Resultado `rv69JHkA` de 14/18. Cache, daemon, dados e visual seguem divergentes. Apenas validação, sem avanço na fila de métodos ou novas migrações.

## Candidata 230 e instalação pendente

30/12/2026 · AET-241/247 · `24a9303c` e `c30cf9c8`. Segunda onda em `src/core/app/activity/visual/pending.rs`.

| Método | Responsabilidade, frequência e decisão |
| --- | --- |
| 329 `verify_receipt` | Por recibo e revalidação. Liberar Inventory após construir PendingApp e bytes do APK após certificate_metadata. Manter ordem de identidade, dispositivo e estado. |
| 330 `list_pending_apps` | Por listagem. Filtrar diretório e prefixo antes de copiar o nome. Preservar ordenação, reserva e tratamento de WouldBlock e NotFound na reserva. |
| 331 `verify_pending_app` | Por verificação. Compartilhar validação de pacote com a listagem. Manter cópia da origem e check_current independente antes e depois da projeção do Settings. |
| 332 `install` | Por instalação. Usar o mesmo prefixo. Manter releituras, publicação e reserva durante a operação. |

Indicadores independentes do recorte

- Revisão individual de quatro métodos. Próximo Core 333 em `visual/provision.rs`, `install_visual`.
- Otimização de tempo de vida de dois valores e cópia seletiva de nomes. Sem medição de RSS ou latência.
- Duplicações removidas na validação de nome e no filtro posterior à coleta.
- Arquitetura do Core com regra de admissão local em `pending_package`. Enumeração física permanece em `platforms/macos/private_files/directory.rs`. Nenhum serviço novo.
- QGK sem migração. As reservas e revalidações ordenadas não demonstraram demanda por executor.
- Consumidores migrados incluem listagem e verificação na regra de pacote e `pending_directories` no `entries_matching` existente.
- Instrumentação sem alteração. Observação do primeiro quadro pelo log existente.
- Validação R247-PEND1 com 64 diretórios irrelevantes, arquivo, link simbólico, diretório válido e limites de nome 230/231, reservado e malformado. Vermelho `NFIMLVUy`, verde isolado 4/4 `UM3YCZAM`, integrado 7/7 `2GeneZYy`. Formatação corrigida após `mMF7grll` e `MsEha7g2`, final `nyfseM3Q`.

A governança `YcoCIKG9` comparou `aba126b0` a `c30cf9c8` com o grafo GitNexus. Onze arquivos, 49 métodos e 21 realocações. A02a e A06a passaram, 32 requisitos sem prova, saída 1. A bateria `St8rmzRs` passou 13/18. As cinco divergências de `package_admission` já apareciam em `xRWdx1BP`. Frente a `9b6b28c8`, catálogo passou de 38 a 36 corpos locais após migração de hex e hex_text em `f4b92f86`. Dados, cache e visual incluem substituições de constantes. No daemon há teste adicional e divergência de corpo já na referência. Conferir cada contrato preservando os resumos originais.

### Prova local da candidata

A recompilação anterior conservou 0.23.71+229 (`Ni4xWksQ`). Pelo ADR 078, esta candidata distinta com correções compatíveis recebeu PATCH e build novos. O dashboard ainda estava em 0.23.35+193. Teste de manifestos e locks `YKA8XJxM` falhou e `TZC1C6Sj` passou 7/7. A compilação `i4BMuTtv` revelou ausência de Hold::Dormant. O painel agora mostra “sem pedidos”. Testes de estado `2ses2700` e cabeçalho nas larguras 40/65/80/100/146 `aKkugjKX` passaram.

Na árvore principal, `cargo build --release --locked --offline --features keystore --target-dir "$PWD/target" -j 3` passou com 14 avisos (`kldZYHAt`). Dashboard pelo manifesto em tests/support/dashboard no mesmo destino (`1vpNTyk2`). CLI, dashboard direto e via CLI informaram 0.23.72 (build 230) em `3FqhynuC`, `Dt44N0uq` e `dvXbAA2A`. Assinatura estrita `nFtglCST` passou. Sem tag ou publicação.

`Ai499BPL` usou HOME privado com cópia de manifest.json e package/base.apk de org.fossify.math.aet e SDK do host. `./target/release/aether run org.fossify.math on quickcore --hold 5 -l` saiu com 0 e SurfaceFlinger registrou o pacote visível no quadro 1. Sem falha fatal observada. Persiste ZipException em m05-framework.dex. A prova não cobre interação completa, diferencial ou M00.

## Abertura visual e presença de registros

Base a4c758de, implementação 2b67a380. O GitNexus identificou impacto alto em reject_launcher. As garantias do diretório e de entrada foram mantidas. O grafo atualizado confirma quatro usuários de entry_exists.

| Core | Caminho e decisão |
| --- | --- |
| 319 | launch_visual aplica regime padrão e logs desligados uma vez por solicitação. |
| 320 | launch_visual_with_logs resolve o ambiente implícito antes da entrada comum. Manter os erros dessa resolução. |
| 321 | launch_in seleciona modo e janela interativa. A CLI também pode informar ambiente e automação. |
| 322 | launch encaminha ao caminho comum sem seleção prévia nem ticket. Conservar a fronteira de telemetria. |
| 323 | launch_request valida a janela, aplica política e distingue abertura instalada, temporária e nomeada. Em subject, a seleção já admitida empresta o digest estático. Arquivo externo continua dono do digest calculado para seus bytes. Não reutilizar a autorização depois de espera. |
| 324 | ApkBytes::deref fornece uma fatia nas duas variantes. O caminho que entrega Vec mantém a cópia do mapeamento. Não ampliar a vida do descritor sem provar o contrato de uso. |
| 325 | list_apps percorre o registro em ordem, sem boot nem lock. A seleção de pasta e a consulta do estado final podem observar gerações diferentes. Reavaliar leituras com prova de estabilidade. |
| 326 | read_source_copy confere o conteúdo obtido por descritor. Manter releituras que verificam atualidade sob lease. |
| 327 | reject_pending continua recusando o recibo pendente com mensagem específica. |
| 328 | reject_launcher recusa inclusive link pendente. Também usado por install e verify_receipt. |

A API do host em private_files mantém entry e só traduz NotFound em ausência. Três consumidores em pending e um em volume migraram sem mover decisões Android para a plataforma. Não atribuir nova autoridade ao QGK. Sem paralelismo novo, alteração de Settings ou ganho de tempo inferido. CwnV5VOv detectou cópia do digest, yNk77g43 registrou a API ausente. O controle de presença cobre diretório privado, link sem destino, componente inválido, NUL, arquivo regular e caixa conforme o volume. i7uelpos e zcIAkpLV passaram oito testes nativos cada. h3K0SSH5 passou oito pilotos de abertura e aprovação após importar a ABI do proprietário. 1SZJrCQp verificou a biblioteca sem telemetry com 14 avisos. oBJQUBml manteve apenas a diferença anterior de rustfmt em launch.rs. Governança CYqav33T na árvore isolada com relações dos quatro arquivos Rust, dois critérios comprovados e 32 em aberto.

Na bateria de 18 casos, sbRDF1Eh e a base limpa 20Z08SKA tiveram as mesmas seis falhas. Em fJRgODdn restaram cinco, sendo quatro controles históricos de cache, catálogo, daemon e dados, além do piloto de recibo com referência à antiga USER_RANGE. A árvore paralela xRWdx1BP já passou o recibo e divergiu também no resumo visual, aprovado em isolamento. Não substituir hashes sem conferir as revisões originais. Pendentes de validação integrada.

### Diagnóstico local da release

A CLI sem bundled-runtime resolve recursos por CARGO_MANIFEST_DIR. A remoção da árvore temporária deixou a cópia cf1171a4 e o executável de release com raiz inexistente. fHwdiXhf reproduziu os error 2. Não usar o ZIP anterior como distribuição autônoma. XX9FcdiN recompilou target/release/aether na árvore principal com alterações paralelas, versão 0.23.71 build 229 e keystore. nOrVBmNd e E6BrpXJ5 verificaram versão e assinatura local.

Cópia do pacote e manifesto em HOME privado. 2mBNkMdh e FEWt88qX falharam com SIGABRT em RenderThread ao perder o SDK padrão no HOME de teste. UBuC0zl0 com ANDROID_HOME apontado para o SDK instalado, run org.fossify.math on quickcore --hold 5 -l, saiu 0 com primeiro quadro visível, cinco programas ANGLE e sem falha fatal observada em activity-73cf7b728e7fe94f40f69fe5fef66bc6. Há ZipException não fatal ao abrir m05-framework.dex como ZIP. Só comprova a abertura no ambiente testado. Nenhum dado de uso do aplicativo foi migrado.

## Recibos de instalação e alocações

GitNexus voltou a resolver os métodos após reconstrução QkhMZ5Xp. A fonte em pending.rs complementa o grafo de check_installed. As frequências são estruturais, sem estimativa de tempo de inicialização.

| Core | Operação |
| --- | --- |
| 314 | new vincula o candidato ao volume e ao único signatário na instalação. Preservar a validação antes de construir a prova. |
| 315 | check_signature é usado na instalação e na reabertura. Manter a recusa de origem legada e o confronto com a assinatura verificada. |
| 316 | check_installed relaciona metadados instalados, proprietário, inode, esquema e signatário sob a concessão do volume. Não substituir essa conferência pela leitura do recibo. |
| 317 | record serializa na publicação e na conferência canônica. Escrever o sufixo diretamente na String conserva os bytes sem uma String intermediária. |
| 318 | parse limita os campos emprestados a 14 em memória local, recusa excedentes e conserva campos vazios, esquemas de 11 e 14 campos e a comparação canônica integral. O limite de leitura de 1024 bytes continua no chamador. |

R247-CODEC1 mede alocações novas em corpos reais com política de aplicação simulada. SptERiax registrou leitura e escrita de 6 e 1 no legado, 7 e 2 em v2 e v3 e uma alocação na rejeição de campos excedentes. X9uAdtwF registrou 5 e 1 nos três esquemas e zero no excesso. Não mede realocações, RSS ou latência. Sem migração de autoridade, consumidor, QGK ou instrumentação do runtime. Nenhuma nova opção em Settings.

slLIKNJE aprovou três casos nativos de identidade com 20 avisos. HGF4desh identificou a constante ARM64_ABI ausente no piloto isolado durante alteração paralela de catalog.rs. Importar a declaração do proprietário quando presente preservou o contrato e os casos negativos. gUblctmS e Jm0YMDqw aprovaram sete testes, o segundo na árvore isolada de 8446c5cf. U49YlwRm verificou a biblioteca com keystore e 14 avisos. jL9kvxvr aprovou rustfmt. Governança AMcSGzyw em 8446c5cf contra cf1171a4 com relações do GitNexus. A02a e A06a comprovados. Saída 1 mantém os demais 32 sem prova suficiente. Não fechar o lote.

### Build local para teste

A execução y3JxsLfr na árvore compartilhada coincidiu com alterações paralelas. Para reprodução usar 3QkDzApQ em árvore isolada de cf1171a4, cargo build --release --locked --offline --features keystore -j 3. Aether 0.23.71 build 229, Mach-O arm64, 14 avisos. lF4d8t4Y, 2KPsnN67, Om3rjdS0 e eALFxXlq verificaram versão, ajuda, assinatura local e integridade do ZIP. Sem execução de APK, distribuição oficial, tag ou bateria integral.

## Origem do volume de Settings

Sobre f4b92f86. GitNexus ainda em b6c45dad na investigação inicial. A fonte completou chamadas não resolvidas na recuperação e reserva.

| Core | Fluxo e decisão |
| --- | --- |
| 307 | launcher_record materializa a prova e o registro para publicação, reabertura e atualização. Preservar a conferência do volume após consultar seu proprietário. |
| 308 | publish em recovery.rs publica sem substituir. A geração depende de prova válida. |
| 309 | keep na recuperação transfere a origem sem substituição. Só NotFound admite ausência. |
| 310 | rebind em restore_runtime precisa verificar o volume antes de comparar bytes. Quando os registros coincidem, retorna sem separar prefixos nem publicar. |
| 311 | volume_prefix compara proprietário e inode no caso alterado, por empréstimo. Não permitir que uma troca de digest altere o vínculo. |
| 312 | reopen em reservation.rs continua exigindo igualdade integral. Compartilha com rebind uma leitura limitada a 160 bytes em read_origin. Ausência e erro permanecem distintos. |
| 313 | check_volume também é usado por native_fresh_settings. Conferir proprietário e inode sob a concessão de uso. Não paralelizar publicação e revalidação. |

Uma regra de leitura consolidada, dois consumidores. Nenhuma mudança de semântica Android, QGK, instrumentação do runtime ou política de Settings. R247-DC3 usa os corpos de produção e simula I/O. Verifica ausência, erro, conteúdo, substituição e contagem de leituras. LcMuvucf detectou duas separações de prefixo no caso idêntico. NvJi5zy8 confirmou zero nesse caso e duas na atualização. 8m2Oxet1 aprovou seis testes, DWsOzqLK verificou a biblioteca com keystore e telemetry e H7zKGYYY verificou rustfmt. Sem medição de tempo global. O relatório incremental de governança ainda precisa ser renovado após a limpeza dos artefatos dev.

## Forma textual da identidade

Base b6c45dad. A fila permanece intacta. Consultas de chamadas do GitNexus em 301d7255 complementadas pela fonte local. As frequências representam o fluxo estático.

| Posição | Método e responsabilidade |
| --- | --- |
| 300 | identity empresta campos a check_volume. Não copiar strings nem inferir autorização do recibo. |
| 301 | from_inventory adapta install, verify_pending_app e verify_receipt ao caso sem signatário fornecido. |
| 302 | from_inventory_for também recebe bind. Materializa campos possuídos uma vez por candidato e exige versão, SDK e perfil antes de check_for. Avaliar custo de cópias de entradas recusadas sem reordenar erros. |
| 303 | check encaminha new e parse sem prova de signatário. Manter a distinção de contexto. |
| 304 | check_for preserva pacote, classe, versão, SDK, reserva de nome e forma textual do digest. A validação não concede identidade. |
| 305 | filename forma o nome de origem em read_source_copy. Uma alocação por chamada sem cache compartilhado. |
| 306 | hex_digest em check_for, new e parse verificava os mesmos 64 bytes minúsculos da configuração e admissão. Substituído por importação de foundation. |

A autoridade sobre a representação comum passa a [foundation/identity.rs](../../../src/core/foundation/identity.rs). A admissão reexporta hex e hex_text para preservar os consumidores de comprimento variável. A configuração usa o predicado em texts e conserva a parada na primeira entrada inválida. A instalação usa a mesma função por alias. O predicado não calcula hashes, não converte caixa nem substitui provas de autenticidade. A direção services → foundation evita dependência de Android. Nenhum estado compartilhado ou I/O. Uma consolidação, três caminhos migrados, duas cópias redundantes eliminadas. Nenhum ganho computacional medido, alteração de QGK, concorrência, Traces ou Settings.

R247-IDT1 ampliado para exigir zero cópias nos cinco consumidores e uma em foundation. DLfCLzus falhou com três. Os pilotos isolados passaram a incluir a fonte do proprietário. uLD2SQ2Q e X5aTpW06 aprovaram os 16 casos de identity_text, container_digest, manifest_cost, open_reservation, json_reader e display_catalog. pGQlYLmK e E6EeXpr6 verificaram a biblioteca offline com keystore, com e sem telemetry, sem cache incremental, 24 e 14 avisos. bWt8Ochr verificou rustfmt na fachada e no novo módulo.

Governança uEtS9CcG sobre dez arquivos. Entre 34 requisitos, 31 aplicáveis, dois provados, 29 sem comprovação e três fora do recorte. Há 55 métodos em escopo e 24 posições a relocalizar. Não contar como revisados. Saída 1. O espaço livre voltou a ficar abaixo de 1 GiB após a sincronização inicial. Não reconstruir o grafo até haver espaço. Revalidar consumidores e índices antes de aceitar o lote. Sem regressão integral ou M00.

## Leitura de APK por descritor

Em 3ca275e3, a fila preservada aponta para visual/external.rs. Os números identificam posições históricas. Frequências abaixo são estruturais por operação, sem amostragem dinâmica.

| Core | Método e consumidores | Trabalho e decisão |
| --- | --- | --- |
| 293 | authenticate_with_digest em admitted | Um preflight por invocação com digest disponível. O vetor vazio não reserva splits. Manter o caminho de perfil completo. |
| 294 | authenticate_opening em external_app_with_data | Um perfil de abertura e autenticação dos splits antes de bind_signed. Extração consome os objetos dos splits. O instalador também usa os manifestos e ABIs. Reavaliar retenção por split sem alterar ordem, validação do conjunto ou erros. |
| 295 | from_profile em 293 e install_received | install_profile aplica política sobre perfil existente antes de vincular. Abertura tem outra prova de entrada. |
| 296 | bind_signed em 294 e 295 | Confronta esquema e certificado com resultado verificado. A identidade não pode vir do recibo de instalação. Preservar a comparação independente e PermissionDenied. |
| 297 | bind em 296 e no worker | Monta dados, processos declarados e sessão antes de admitir no catálogo. Não paralelizar publicação dependente nem compartilhar identidade entre processos. |
| 298 | check_regime em launch_installed e launch_request | Dois pontos de entrada, decisão comum sem I/O. Preservar Unsupported para externo com system server. |
| 299 | bind_installed_worker em launch e run | Um descritor do supervisor. Preservar tipo, links, limite, leitura, versão, hash esperado, manifesto, certificado e identidade nessa ordem. Liberar bytes após certificado antes da vinculação. |

O seletor app_languages::prepare já recebia um descritor limitado e a versão de verified_code. Sua closure lê apenas com recurso configurado. A conferência via package_cache era uma reexportação de private_files::same_version. O novo visual_request::code::read_apk_snapshot pertence ao proprietário de provas de APK instalado e usa a primitiva existente. Dois consumidores substituíram alocação, leitura posicional e conferência repetidas. O estágio opcional mantém bind.read apenas no worker e exclui o segundo metadata do intervalo. O seletor libera o buffer antes de filtrar idiomas. Nenhum cache global, alteração de afinidade ou nova política QGK.

A prova R247-SNAP1 usa arquivo privado desvinculado, cursor ao fim, leitura com e sem estágio, crescimento e truncagem. Red D8VWWFPe, green d436pxo1, repetição o7LG2y9k. Idiomas 0D1dMBYw, dois casos. O piloto isolado 6mV80lde usava timed no lugar do timed_result já presente em quickcore/binding.rs na base. A simulação passou a exigir quickcore.languages com zero bytes e propagação de Result. UkxryVFp aprovou nove casos. Checks offline TU9DAmQY e GLMBxbBp com 24 e 14 avisos. Testes Rust com 16 avisos. NF7wLbgC confirmou as mesmas quatro linhas de diferença de formatação em visual_request/mod.rs e três arquivos limpos.

Sete posições investigadas, uma responsabilidade consolidada, dois consumidores, duas cópias locais substituídas. Antecipação da liberação constatada no código, sem medição de pico, RSS ou tempo. Não creditar avanço de QGK ou cobertura de Traces. Sem novo contrato Android ou opção para Settings. Critérios sem comprovação continuam abertos.

Governança tFPIYxJR em 301d7255 contra 3ca275e3. GitNexus confirmou os dois consumidores e o teste. O relatório registrou 46 métodos atuais em escopo, 28 posições a relocalizar e 34 vizinhos para conferência. A02a e A06a aprovados. Saída 1 mantém 32 requisitos sem prova automática suficiente. Esses números não substituem a revisão individual. Próximo item Core 300.

## Recuperação de diretórios temporários

30/12 · Sobre 722fc880. A abertura visual chama environment::recover em dois ramos de launch_request. O grafo não mostrou essa ligação, conferida na fonte. GitNexus apontou 38 alcançados por entries antes da mudança. O contrato geral continua devolvendo todas as entradas exceto ponto e ponto duplo. A seleção específica de recuperação acontece durante a leitura, antes de alocar o nome. A enumeração termina antes de visitar ou remover diretórios.

| Posição | Revisão individual e decisão |
|---|---|
| Core 291 recover | Uma tentativa de limpeza por ramo aplicável. Falha produz aviso, sem decidir o resultado da abertura. Preservar os cinco segundos de estabilização. |
| Core 292 leftovers | Somente nomes temporary e activity com nonce válido. Sob posse exclusiva, conferir idade, manter a posse dos volumes até a remoção e contar apenas uma remoção efetiva. Relógio futuro continua com idade zero. |
| Arquivos 35 reclaim | Limpeza simples de preparações, launchers e pastas em remoção. Recusar erro depois da aquisição, inclusive desaparecimento. Não importar o tratamento de erros específico da sessão. |
| Arquivos 36 staged | Conferência de prefixo, sufixo e 32 dígitos hexadecimais emprestados. Não aplicar a arquivos comuns ou links. |
| Arquivos 38 entries | Uma descrição de arquivo independente por leitura. entries_matching só copia entradas escolhidas. O nome emprestado não atravessa readdir. O guardião local fecha o stream em saída normal, erro ou desenrolamento. fdopendir só toma posse em sucesso. |
| Core 277 recover, revisita | A reserva continua comparando a nota do diretório mantido sob posse antes de remover. Uma entrada sem nota correspondente não é removida. |

| Dimensão | Evidência |
|---|---|
| Revisão individual | Cinco posições adicionais, 103 distintas na sequência registrada. Core 277 já contado. Preservadas as oito filas originais. |
| Otimização | Evitar a cópia dos nomes descartados na recuperação e a classificação de arquivos como possíveis pastas. No piloto, duas consultas ao predicado para arquivo comum caíram para zero em dois percursos. Não estimar RSS ou tempo de abertura. |
| Duplicação | Removidos dois laços locais de enumeração, abertura e aquisição exclusiva. A política de tratamento de erros após aquisição permanece específica. |
| Reconstrução | O mecanismo de posse por descritor pertence a platforms/macos/private_files/directory.rs. A decisão de elegibilidade para remoção continua no Core. Não mover reservas para pool. |
| QGK | Uma posse por vez, liberada inclusive após erro. Abertura ou aquisição com WouldBlock e NotFound avança ao próximo candidato. As demais falhas chegam ao chamador. |
| Consumidores | reclaim, environment::leftovers e transaction::recover usam visit_staged. O piloto da transação passa a usar o gerador de nonce do Core. |
| Observabilidade | Contadores de chamadas e verificação de posse nas fixtures. Nenhum rótulo de produção adicional. |
| Validação | 28 testes focais mtQVaPJJ, nove casos nativos exatos com oito threads em Y1L6naPQ e 9QowENYv. Checks keystore com e sem telemetry pZ4HOvMh e NyHR9qpa. Catálogo de 1.667 casos. |

RCV1 teve erro de tipo na fixture i1TcwXyi, corrigido antes do vermelho oRasPQSR. Verde pdSGylKG. RCV2 usou diretório temporário privado, arquivo, link, diretório ocupado e erro após aquisição. Oito nativos passaram em AlYZ1RmT. A repetição 9SAUNzWB encontrou AlreadyExists em duas fixtures. RCV3 reproduziu a colisão em hNUOh7o0 com quatro threads iniciadas por barreira. Usar o nome aleatório existente em vez do relógio. Verificar 32 caminhos distintos e a remoção das próprias pastas sem serializar os testes.

O hash de container_owners verifica separadamente o trecho de recuperação, o helper da fixture com RCV3 e todos os demais bytes de transaction.rs. A terceira região coincide com 722fc880, inclusive os quatro controles originais. Rustfmt lLsDJEkD verde em directory e transaction após correção da quebra da asserção. As diferenças anteriores de environment persistem. Reversão conjunta dos consumidores e da seleção por descritor. A correção de concorrência da fixture é independente. Sem diferencial Android, regressão integral, alteração configurável ou mudança de contrato público.

## Raiz de ambientes

30/12 · Sobre 847f913d. GitNexus classificou a raiz de Applications como crítica. A fonte confirma a ligação de environments à CLI e ao contexto de inicialização. A verificação de Applications continua obrigatória com os mesmos modos de leitura e criação. O diretório pai de Applications também contém Environments. Transferir o descritor já validado evita resolver esse pai pelo caminho absoluto uma segunda vez. O caminho textual devolvido continua o mesmo.

| Core | Revisão individual |
|---|---|
| 278 implied | Seleção implícita por alvo em abertura e medição. Depende da presença da seleção. Não memorizar entre comandos. |
| 279 mode | Decisão constante por lançamento. Automação tem precedência, instalação corresponde a consumidor, os demais ambientes a desenvolvimento. Preservar políticas de admissão. |
| 280 valid | Uma regra ASCII para nomes de 1 a 64 bytes. Primeiro caractere alfanumérico minúsculo ou dígito. Produzir diagnóstico só em pedido explícito. |
| 281 root | Uma caminhada por abertura, consulta, listagem ou reset. Usar application_directories e abrir Environments relativo ao pai verificado. |
| 282 declaration | Leitura independente na autorização. Manter padrão somente em ausência. Não condicionar a política de automação à existência de Applications. |
| 283 child | Revisita. Usar managed_entry, que centraliza abertura, UID e modo. O ambiente passa o UID do pai e a hierarquia de instalação conserva o UID inicial da HOME. |
| 284 in_use | Traduzir WouldBlock para diagnóstico local. Conservar os demais erros. |
| 285 Area::open | Uma posse compartilhada por ambiente. Após travar, reabrir a entrada para confirmar identidade. O intervalo de aquisição justifica a segunda abertura. |
| 286 Area::check | Ler o APK como fluxo, confirmar a versão ao final e recusar digest divergente. A validação posterior dentro da reserva permanece necessária. |
| 287 hold_app | Até três caminhos, com um prefixo de descritores por caminho. A falta de um componente encerra só aquele percurso. Não distribuir entre threads partes da mesma posse. |
| 288 environments | Uma enumeração e ordenação por listagem da CLI ou contexto. Descartar não diretórios, UTF-8 inválido e nomes não aceitos sem gerar erros transitórios. |
| 289 open | Consulta de administração só abre o diretório solicitado. Manter a ausência de criação. |
| 290 reset_environment | Exigir posse exclusiva, manter descritores dos aplicativos até a troca de nome e a limpeza. Preservar sincronização do pai e erros antes de qualquer remoção. |

Indicadores independentes. Revisão de 12 novas posições, 98 distintas no recorte acumulado. Otimização de uma reabertura absoluta a menos por raiz e 192 para zero alocações novas na seleção de 64 entradas de estágio. Duplicação retirada da checagem de dono e modo e da regra de nomes. Reconstrução no proprietário de acesso por descritor em container/location.rs. QGK sem mudança de autorização ou vida dos locks. Consumidores em container::root, managed, environment::root e child, além de valid e environments para o predicado. Observabilidade apenas nos pilotos.

Validação ENV1 vermelha HcBTXGRH pela segunda resolução absoluta e verde qignVmcL. ENV2 vermelha x4mmYWHe e verde ZS6QPCyn com 27 testes. Módulos environment_root, volumes, package_watch, private_directory, container_owners, admitted_read, container_digest e PackageAdmission.test_visual. Inventário com 1.664 IDs distintos. Teste de ordem de descritores simulado, incluindo ausência, dono e modo inválidos. Checks keystore com e sem telemetry fdaOaUzb e SMzUVa5p. Sem novas diferenças de rustfmt BKg1IP83. Reversão conjunta das fachadas e do uso do pai. Sem inferir equivalência em caso de renomeação concorrente pelo host, redução de latência ou suporte Android adicional.

## Criação na recuperação e no cache

30/12 · Sobre ffc90edf. A falha de lN3VD1UU precedia as duas alterações. Comparação por nome e corpo com o mesmo extrator de métodos dos testes.

- APX9. O conjunto de 43 de 104a819c reproduz o hash antigo. Os 36 que não mudaram mantêm o mesmo digest agregado nas duas árvores. Seis tinham revisões anteriores em admitted, open_with_preverified, authorize, review, create e stage. Conferidos em grupo próprio para separar a reutilização de digest, o trace e o gerador de nomes. prepare_runtime tem hash próprio e DIR3. Permanecem os controles da região de testes e da lista de funções.
- REC4. Os 29 de d4638b9f reproduzem o controle original. Os 27 inalterados coincidem antes e depois. hex_digest já havia sido substituído pela reexportação de admission::hex. O teste exige a reexportação e ausência de segunda função em verifier, complementado pelo piloto IdentityText.test_one_digest_rule. open_cache_dir e a nova prova nativa têm controles individuais. Preservado o hash da suíte original de assinatura.

| Dimensão | Resultado |
|---|---|
| Revisão individual | Core 344 prepare_runtime confirma a reserva antes da pasta data. Guardar prova, publicar volume, sincronizar e só então publicar runtime. Limpar o estágio por descritor se houver erro. Pacotes 537 open_cache_dir percorre componentes uma vez por consulta e só admite criação após NotFound quando autorizada. Preservar UID, restrições de escrita e modo final. 86 posições na sequência, sem incorporar totais de outras sessões. |
| Otimização | O cache conserva leitura antes de criação para evitar mkdir no acerto. Não estimar tempo a partir da redução textual. |
| Duplicação | Duas ocorrências restantes dos dez blocos match sobre files::make_directory ou private_files::make_directory retiradas. |
| Reconstrução | Operação do host no proprietário existente. Publicação e políticas do cache permanecem em suas camadas. |
| QGK | Não mover a publicação para workers concorrentes. A prova e as sincronizações dependem da geração admitida. Falha de permissão continua distinta de ausência. |
| Consumidores | Mais dois, totalizando dez da mesma migração. Nenhuma criação exclusiva modificada. |
| Observabilidade | Apenas eventos na fixture de preparação e contagem de operações. |
| Validação | DIR3 e DIR4 verdes antes da migração Fhv8Ce9G e ZOG4hgsp. M78loEYi com 30 testes focais e wx2795Fx com dois casos nativos exatos após migração. 1.662 IDs únicos. |

DIR3 usa a função de produção com I/O simulado e cobre recusa, troca de diretório, falha de criação ou abertura, reuso e criação. DIR4 usa diretório privado temporário no host, com ausência em modo de leitura, criação, reabertura, permissões e link. A primeira chamada combinada JrMOjhmq foi rejeitada pelo Cargo antes da execução. Repetida com ambos os nomes após o separador do libtest e --exact. Checks offline locked com keystore e telemetry VEY3NYu8 e sem telemetry 7u3ehOzC. Sem novo delta de formatação em cS7ULTAF. Reversão em conjunto das chamadas e de seus controles individuais. Sem opção pública nova.

## Criação de diretórios privados

30/12 · Sobre ed2f8241. A inspeção de chamadas por alias complementou GitNexus, que omitiu chamadas a make_directory. O impacto de open_directory e directory_at é crítico. Suas implementações foram preservadas. Oito consumidores retiraram os tratamentos locais de AlreadyExists. make_directory_if_missing informa se mkdirat criou a entrada. ensure_directory exige depois a abertura por descritor com os controles existentes de componente, grafia e links. A operação de sistema pertence a platforms/macos/private_files. Decidir se é permitido criar, qual proprietário aceitar e quando exigir reserva exclusiva continua no chamador.

| Fila | Uso, frequência e decisão |
|---|---|
| Arquivos 33 make_directory | Uma tentativa por componente solicitado. O contrato exclusivo preserva AlreadyExists. Só os novos auxiliares aceitam uma entrada prévia e a abertura continua obrigatória antes do uso. |
| Core 2 descend e 283 child | Percorrem componentes em preparação ou leitura. Não criar no caminho de consulta. Conservar os testes de UID e modo no ambiente. |
| Activity 749 make_all | Abrir em sequência por descritor, parando no primeiro erro. Sem interpretar existência como autorização. |
| Core 262 storage_of | Por preparação, decidir primeira criação pelo resultado da criação da pasta do usuário. Uma abertura por pedido. Preservar remoções feitas pelo usuário. O retorno da criação não é barreira de conclusão das 12 subpastas. |
| 263 storage_root e 264 shared_storage | Administração só abre a raiz existente. A preparação de binding cria o armazenamento quando necessário. A política de criação não pode ser a mesma nas duas rotas. |
| 265 forget_storage | Remoção por pacote em data, obb e media. Ignorar ausência e propagar outras falhas. Nenhuma criação ou remoção do restante do usuário. |
| 266 denied e 267 same | Erro de recusa e conferência de identidade no descritor atual em cada passagem de posse. Preservar abertura após mudança de nome. |
| 268 for_directory e 269 create | Uma reserva por operação. Dispositivo e UID compatíveis antes de compor a identidade da nota. Criação exclusiva. |
| 270 matches e 271 require | Conferência da nota na recuperação ou operação protegida. Ausência ou formato inválido não permitem executar a ação. Não memorizar o resultado entre operações. |
| 272 move_exclusive e 273 release | Conferir reserva e origem antes da troca sem substituição. Conferir a nota de novo na liberação. Manter os limites de cada chamada, sem prometer atomicidade entre elas. |
| 274 install e 275 hide | Diretório novo da instalação exige exclusividade. Ocultar usa a posse recebida e verifica a identidade antes e depois da troca. Não adotar criação idempotente aqui. |
| 276 discard e 277 recover | Revalidar antes de remover. Percurso linear restrito às entradas temporárias próprias. Pular ocupada ou desaparecida. Sem distribuir exclusão e recuperação por workers. |

Indicadores independentes do recorte. Revisão individual de 20 posições adicionais, 84 distintas nesta sequência. Otimização de dez para cinco aberturas da pasta 0 e duas para uma tentativa de criar Alarms no piloto. Duplicação eliminada em oito consumidores. Arquitetura com operação compartilhada no host, sem nova divisão do Core. QGK mantém criação exclusiva e reserva por identidade. Consumidores em app_snapshot, ANGLE, Gatekeeper, ambiente, localização, armazenamento compartilhado, publicação e Activity. Observabilidade local por contadores, sem novo evento de produção.

Validação DIR1 vermelha ypkluNkD e verde gVmHfdWJ. KDjtUdNe passou 24 testes após incluir Gatekeeper. DIR2 nativo iCijmsNR, gSQ6Cbld e ZwwU5KUf com um caso por execução, 16 avisos de compilação na última. O caso final sincroniza dois criadores e cobre tipo de arquivo, link, nome inválido e modo em diretório privado temporário. Não executa instalação real. Checks keystore com e sem telemetry Jt4i8sVJ e hoKQxYCO. Sem diferenças novas de rustfmt em uR6WfZny, l1CrXc2y e eOSWqN6P. Catálogo com 1.660 IDs distintos.

O hash de grants.rs protege a região de testes. APX9 divergiu no hash agregado de visual. REC4 esperava hex_digest em verifier. Ambos falharam em lN3VD1UU antes de tocar recovery e cache. Comparar os controles com o histórico antes de migrar esses pontos. O registro da transação foi apenas inspecionado. Nenhum caso de transação anterior contado como executado.

## Memória da seleção de candidatos

30/12 · Sobre f31cfcd3. A medição motivou revisar a árvore temporária introduzida na extração. A entrada de files::entries já possui o vetor de nomes. Em candidates, converter os bytes em String sem copiar, recusar nomes inválidos, remover o sufixo, ordenar por pacote e preferir o diretório a um índice de mesmo nome. Eliminar vizinhos repetidos antes das consultas. candidate_directory restaura a extensão canônica na capacidade da própria String apenas durante a abertura. Os consumidores ficam com a posse do nome. A saída persistente do observador continua em BTreeMap.

- Revisão individual de Core 250 e 251 já contados. Permanecem 64 posições diferentes nesta sequência.
- Otimização medida por R247-PW7 em processo isolado. Em 512 pacotes canônicos e novamente com 512 índices adicionais, pico acima dos bytes vivos da entrada caiu de 31.968 para zero no alocador do piloto. A métrica cobre a seleção, exclui criação da entrada, leitura de recibos e armazenamento de resultados. Reutilização de capacidade na coleta depende da toolchain. Não extrapolar para RSS ou latência.
- Duplicação removida da árvore auxiliar e das duas cópias de nomes para as saídas.
- Reconstrução sem novo proprietário. Uma única implementação de seleção no inventário.
- QGK mantém a inscrição antes do instantâneo, os descritores e o retorno de erros de autorização.
- Consumidores installed_now e container_states agora recebem nomes próprios, sem infraestrutura paralela de cache.
- Observabilidade com LIVE_COUNTER na fixture. Nenhuma alteração de trace do runtime.
- Validação vermelha aHgAkszB, seguida de TUwmy9l5 medindo ambos os cenários antes da asserção. Verde I7l6D28J com 23 testes do grupo de inventário e três sondagens em cada ordem. rustfmt 0ru8WVZF. Checks keystore com e sem telemetry UtVcBfgM e AddSC1hN. Catálogo com 1.658 IDs distintos.

Em caso de regressão na seleção, o algoritmo anterior em f31cfcd3 já preservava a política de erro para pastas movidas. Comparar novamente a vida das alocações ao trocar toolchain ou iteradores.

## Inventário de containers

30/12 · Sobre 7f4e01f8. GitNexus indicou impacto alto em container_states e candidate_name. Consumidores incluem declaração de autenticadores, propriedade, visibilidade, CLI e aplicativos dinâmicos. A lista de estados usa o mesmo critério do observador de pacotes. Antes, o ramo .place repetia a sondagem canônica e convertia qualquer falha de recibo em Incomplete. O contrato de container_states exige propagar erros de permissão. O caminho consultado por locate mantém sua própria confirmação de diretório.

| Posição | Revisão individual |
|---|---|
| Core 246 check_stored | Publicação inicial, atualização e confirmação de conjunto existente. Validar a base uma vez e liberar o descritor antes das partes. |
| 247 others | Iteração preguiçosa por parte em ordem do recibo. Consumidores demandam tempos de vida diferentes para o mapeamento. |
| 248 verify_splits | Em conferência, descartar cada mapa antes do próximo e interromper no primeiro erro. Paralelizar aqui aumentaria o número de mapas simultâneos. |
| 249 admitted_splits | Sem partes, dispensar abertura do diretório de APKs. Com partes, devolver o conjunto de mapas ao consumidor que os retém. Não substituir por descarte imediato. |
| 250 installed_now | Um instantâneo por inscrição ou mudança. Inscrever o pai antes da enumeração e cada diretório antes da leitura. Conservar descritores inclusive das pastas incompletas para nova notificação. |
| 251 container_states | Uma enumeração por consulta. Compartilhar a seleção dos candidatos, respeitar a preferência canônica e distinguir recibo incompleto de falha de acesso. Raiz ausente continua sendo lista vazia. |

| Dimensão | Resultado e limite |
|---|---|
| Revisão individual | Seis posições novas, 64 distintas no recorte. |
| Otimização | Em R247-PW5, sete sondagens de diretório antes e três depois em cada ordem. Uma leitura por candidato resolvido. A listagem passa a usar uma árvore temporária de nomes emprestados. Custo adicional de memória por nome distinto ainda sem medição em diretórios grandes. |
| Duplicação | Retiradas sondagem repetida do caminho canônico, classificação local dos erros e ordenação final. |
| Reconstrução | Uma política de seleção em candidates, candidate_directory e candidate_metadata no proprietário do inventário em Core. Sem novo serviço global. |
| QGK | Apenas NotFound e InvalidData de índice ou recibo são tratados como ausência ou incompletude. Falha ao abrir um diretório canônico enumerado continua propagada. Registro e vida dos descritores permanecem no observador. |
| Consumidores | installed_now e container_states. Um observador mantém a inscrição, uma listagem devolve estados sem instalar observadores. |
| Observabilidade | Contagem local de sondagens, inscrições e leituras. Sem mudança no trace de produção. |
| Validação | bW8JVWRG vermelho pela sondagem e pela recusa ocultada. AErCOvcx verde. xNSneq3A repetiu 22 testes com ordens direta e reversa. 1.657 IDs únicos. |

Módulos de tests.reconstrucao em package_watch, container_owners, apk_set, admitted_read, container_digest e installed_lists. Simulação local da relocação, sem operação real no Finder. Os controles cobrem alteração durante leitura, diretório incompleto, nova tentativa após falha, inscrição anterior e descarte. Checks keystore com e sem telemetry hlxpGlpx e 1eMvPGHW. rustfmt 7WxNdfBd verde no arquivo de produção. Para reverter a extração, manter explícita a propagação de erros nos dois caminhos. Sem nova opção de Settings.

## Pico na releitura

30/12 · Fase 3 sobre ff9d3868. GitNexus confirmou Apks::record em write_update e publish_with_options. A fonte confirmou a chamada a Manifest::installed, que o grafo só associou a testes. Uma serialização por nova geração. O escritor possuía Details até o fim da releitura. Após fechar o objeto JSON, apenas a String de saída é necessária. Descartar Details nesse ponto libera vetores, nomes e digests antes de reconstruir o manifesto, inclusive quando o leitor recusa o resultado. Sem cache, mudança de schema, paralelismo ou remoção da releitura.

- Revisão individual de Pacotes 620. 58 endereços distintos no recorte. Manter Core 260 e 261 como referências anteriores.
- Otimização computacional com 7.840 bytes a menos no pico observado de 38.570 para 30.730. Uma execução isolada de cada versão. O leitor sozinho alcançou 23.434 bytes adicionais. O contador acompanha Layout de blocos vivos, ajusta realocações bem-sucedidas e desconta a fixture inicial. Não mede RSS, custo do alocador ou latência.
- Duplicação de memória reduzida durante a releitura. Nenhuma segunda implementação removida.
- Reconstrução sem transferência nova. O codec continua em environment.
- QGK sem alteração de política ou autoridade.
- Consumidores sem nova migração. A redução atende às duas rotas pelo escritor comum.
- Observabilidade restrita ao contador de testes, sem alteração de Aether Traces.
- Validação R247-MAN3 vermelha dk0koxoe e verde 0K85Pwr7 com os mesmos módulos do recorte anterior, 17 testes. Comparação de bytes, objeto e limite de pico relativo ao leitor. 1.655 IDs distintos. Checks keystore com e sem telemetry mGbgf0Ry e nJbIZNPL. Mesmas diferenças de rustfmt US3sUZGo. Reversão local retirando o descarte antecipado.

## Publicação do recibo

30/12 · Fase 3 sobre e4b6aed4. Posições originais da segunda onda. GitNexus ligou silent_update_from_store a silent_update, publish_silent a install_received, write_update às duas rotas e publish_with_options ao caminho explícito. Conferidos na fonte os usos de Manifest::installed pelo Core ausentes do grafo. AET-247, sem mudança de esquema ou de autoridade.

| Core | Consumo, frequência e decisão |
|---|---|
| 245 silent_update_from_store | Um pedido por atualização da loja. Ler primeiro o conjunto e a instalação. Exigir origem, assinatura e versão compatíveis antes da mutação. Levar recibo, versão e descritor ao ponto de confirmação, inclusive para conjunto idêntico. |
| 252 matches_set | Abertura e publicação. Digest e cardinalidade precedem comparação linear ordenada. Preservar saída no primeiro desvio. |
| 253 are | Cada decisão sobre o conjunto usa iteração emprestada. Reavaliar ao mudar a posse do diretório. |
| 254 listed | Um vetor próprio de nomes e digests por recibo emitido. Os empréstimos da conferência não substituem a posse durante a escrita. |
| 255 abis | União por geração. Ordena e deduplica nomes emprestados só com splits. Não repetir a produção em cada ramo. |
| 256 publish | Uma publicação por base e por parte, em ordem, com parada no erro. Escritas no mesmo diretório de geração não são tarefas independentes. |
| 257 forget_runtime | Uma invalidação antes da troca do manifesto em atualização. Preserva inode de lock e registro legado. Sincroniza o diretório se removeu arquivos. |
| 258 publish_silent | A decisão inicial escolhe posse compartilhada para conjunto igual e exclusiva para alteração. Reconfere diretório, versão e recibo sob posse. Divergência volta ao usuário. |
| 259 update_in_place | Uma posse exclusiva de diretório e volume. Relê o recibo porque a observação de publish_with_options precede a exclusão. Não eliminar essa leitura. |
| 260 write_update | Sob exclusão, exige signatário compatível e versão sem downgrade. Incremento verificado. Preserva instância e instante inicial, mescla procedência e entrega a projeção ao dono comum antes de invalidar runtime. |
| 261 publish_with_options | Instalação explícita. Distingue igualdade, recusa e atualização antes de reservar a primeira geração. Nova instância e instante somente na criação. |

| Dimensão | Evidência deste recorte |
|---|---|
| Revisão individual | Onze posições adicionais. 57 distintas na sequência registrada, sem inferir a cobertura das demais sessões. |
| Otimização | Não há ganho de tempo demonstrado. Cada operação já produzia um único recibo. |
| Duplicação | Dois blocos de Details, serialização e conversão de erro passaram a um em Apks::record. |
| Reconstrução | Projeção do conjunto consolidada em core/app/activity/visual/container/publication.rs. O formato e a validação permanecem em subsystems/environment/manifest.rs. |
| QGK | Nenhuma alteração de admissão, posse ou cancelamento. Não mover a publicação de geração para pool. |
| Consumidores | write_update e publish_with_options. As rotas explícita e silenciosa continuam convergindo em write_update. |
| Observabilidade | Sem evento novo. |
| Validação | R247-PUB1 vermelho cNQqCduI. yDAVge0e revelou ordem inválida na fixture. Mantida a recusa e incluída ordem válida. 1nH1PNwN passou 16 testes com um aviso de variável não usada no piloto. Catálogo com 1.654 IDs distintos. |

Reprodução focal em tests.reconstrucao com publication_record, manifest_cost, apk_set, container_owners, update_identity e container_digest. Manifesto e codec reais com inventário simulado. Controles para geração zero, ordem das partes e preservação dos campos. Checks offline locked keystore com e sem telemetry aVt6n396 e bjk87gI7. Mesmas diferenças de rustfmt em zgUizMnG. Reversão conjunta dos dois consumidores e da fixture. Sem instalação no host, diferencial Android ou nova opção no Settings.

## Identidade da prévia

30/12 · Sobre 85ffba5a. GitNexus mostra install e preview entrando por preview_install e install_received e preview_install entrando antes por verified_profile. O alcance de verified_profile_with_digest e report inclui a abertura de aplicações. Impacto crítico no grafo. Limitar a mudança à posse, manter a chamada do inspetor, o ponto de trace e a comparação dos digests antes de qualquer registro.

| Posição original | Uso, custo e decisão |
|---|---|
| Core 240 read | Uma leitura de base e partes por pedido. Inspeciona os bytes, recusa parte isolada e associa a identidade verificada à mesma base. A autenticação das partes depende dos signatários. Avaliar custo e memória do conjunto antes de distribuir trabalho. |
| 241 digest | Percorre nomes e digests na ordem autenticada por prévia e confirmação. O digest do conjunto não substitui o da base. |
| 242 complete | Uma conferência de dependências por prévia ou instalação. Pendência informativa no primeiro caso e impeditiva no segundo. |
| 243 preview_install | Por pedido de CLI ou instalador. Com assinatura disponível, transferir a posse para preview_profile e recuperar o mesmo objeto em sucesso ou falha. Sem ele, preservar o aviso v1. Não duplicar a cadeia para manter o resultado de apresentação. |
| 244 existing_for_preview | Consulta o recibo por descritor após a inspeção e projeta versão, ordem e instalador para exibição. Falha de leitura não autoriza atualização. Evitar reusar o resultado fora dessa prévia. |
| 443 verified_profile | install_received ainda precisa do relatório completo. A prévia só projeta registro e impedimentos. Manter classificação original de erro no caminho obrigatório. |
| 446 verified_profile_with_digest | Abertura e preflight continuam usando o mesmo contrato. inspect_verified recebe a assinatura emprestada, preserva o parâmetro de digest, o bloqueio por divergência e a condição de remember. O relatório só é montado depois da conferência. |
| 453 report | Uma construção por inspeção aceita. Mantém as verificações de catálogo, compatibilidade estática, advertências e propriedade da assinatura. Na prévia só se movem os campos necessários. |

**Indicadores independentes.** Revisão individual de oito posições adicionais, 46 no recorte rastreável. Otimização de cinco clones para zero em cinco cenários assinados. Duplicação removida de um objeto por prévia assinada, sem alegar remoção de uma segunda implementação. Arquitetura com inspeção compartilhada no dono atual em app/admission_check, nenhuma divisão nova. QGK mantém a admissão separada da apresentação. Consumidores com uma troca de entrada em preview_install. Observabilidade preserva select.inspect por inspeção. Validação com R247-PID1 vermelho rUxPFuZ0 e 16 testes verdes ECYgsFzi. Catálogo com 1.653 IDs distintos.

O piloto usa os blocos reais da decisão e da inspeção com inventário, relatório e assinatura simulados. Verifica ausência, sucesso, falha de leitura, divergência, incompatibilidade, split ausente, identidade do armazenamento e classificação no caminho obrigatório com e sem digest pré-calculado. Não ensaia APKs nem comprova redução de latência. Checks offline locked keystore com e sem telemetry jwOxMLEt e 9mlhjv9j. Mesmo conjunto de diferenças de formatação ante 85ffba5a em aBBl2mVn. Reversão conjunta da extração e do consumidor. Sem novo ajuste de usuário.

## Leitores da fachada

Correção sobre bc4b0b52. Além dos três leitores localizados por caminho literal, container_owners calculava o caminho anterior duas vezes. Três erros em K8sKuSj0. Passaram em Am4ox7Rq, inclusive as três verificações por hash, sem modificar seus valores. O teste agora também rejeita a fachada antiga e exige os dois leitores de metadados em location. container_source.FACADE centraliza o caminho nas fixtures de leitura. EGU540Zg cobre os dez casos anteriores, os três de container_owners e dois de approval_cost. Não somar a repetição a métodos revisados ou migrações de produção. O grafo em bc4b0b52 confirmou prepare, installed, command e session_choices.

## Fachada e leituras do container

30/12 · Fase 3 sobre 21df28b8. Conferência do [mapa](indices/core.tsv) contra a árvore após a mudança. Os números nas seções antigas são fotografias de cada revisão. A base 977a6640 tinha 76 arquivos, o plano prevê 134 destinos distintos e a árvore tem 155 arquivos. Os 134 existem. Dos 20 caminhos de origem desdobrados, sete permanecem e 13 saíram, como previsto. Há 21 caminhos adicionais. As seis divisões atuais têm 128 arquivos em app, dois em constants, seis em contracts, quatro em domain, três em foundation e 11 em services, mais a fachada raiz. Continuam abertas as decisões de propriedade descritas abaixo.

| Fila original | Revisão individual e decisão |
|---|---|
| Core 431 invalid | Só no erro de dados do container. Formatação local para o diagnóstico do manifesto ou APK. Não converter erro de permissão em falha de formato. |
| 432 random | Uma coleta de 16 bytes por nome temporário, usada em publicação, remoção, preparação e recuperação. Manter entropy do host, sem cache ou distribuição entre workers. |
| 433 recover | Invocado nas fronteiras de abertura e mutação. A recuperação transacional pode falhar e emitir aviso. A operação solicitada decide seu próprio resultado. Não soltar a posse para executar a limpeza em paralelo. |
| 434 install_source | Uma leitura por preparação ou vizinho consultado. Abre pelo pacote e lê o recibo no descritor. Campo ausente, esquema anterior ou falha conservam o padrão local. Transferido integralmente a location. |
| 435 installed_signers | Duas chamadas em approval e uma em publication. Empréstimo da lista e da linhagem sem cópias. Manter uma projeção única para prévia e autorização sob o bloqueio. |
| 436 launcher_name | Uma leitura opcional de até 255 bytes no diretório conferido por comando ou escolha de permissão. Transferido a location. Só exibição, sem autoridade sobre execução. |
| 437 install_confirmed | Uma cópia do digest para InstallOptions, que possui a confirmação. Manter o contrato de posse até rever todas as entradas. |
| 438 install_with_options | Uma leitura de Received por instalação regular, antes de entrar na mesma implementação que a atualização silenciosa. Não abrir o caminho de novo. |
| 439 install_received | Confere confirmação, conjunto completo e política antes da publicação. Empresta o nome do inventário até o último diagnóstico. Preservar ordem de splits, assinatura, publicação, launcher e preparação. Não compartilhar descritor antigo através de uma publicação. |

### Indicadores após a mudança da fachada

| Dimensão | Resultado e limite |
|---|---|
| Revisão individual | Nove posições em Core 431–439, referenciadas pelo caminho original. Recorte rastreável de 38 posições distintas nesta sequência de trabalho, incluindo as já revisitadas. Core 24, 122, 132, 192–193, 200, 396, 424–426, 431–439. Activity 406, 544, 548–552, 555–556, 641, 674, 696. Pacotes 67–68 e 145. Serviços 94 e 101. Linux 950–951. Display 391 parcial fica fora. O universo de 5.471 nas oito filas é preservado, sem inferir percentual de encerramento. |
| Otimização | Uma alocação a menos na seleção do nome por instalação no piloto. Nenhuma extrapolação de tempo ou memória global. |
| Duplicação | Removida a cópia do nome. As duas implementações da fachada foram movidas uma vez cada. Nenhuma segunda implementação alegada como eliminada. |
| Reconstrução | Leitura de metadados por descritor em location.rs, fachada em mod.rs. Última divergência de caminho resolvida. A fiscalização de responsabilidades continua independente. |
| QGK | Mesmas decisões de admissão e autoridade. Não instituído novo registro, agendador ou política de recursos. |
| Consumidores | quickcore/binding e visual/neighbors leem a procedência. presenter/command e visual/permission_choices leem o nome. As quatro entradas usam o novo dono via reexportação, sem alterar API. Três leitores de fonte migrados em open_reservation, update_identity e worker_commands. |
| Observabilidade | Medição focal de alloc e identidade do buffer. Nenhuma nova etapa de produção. |
| Validação | R247-CM1 e CM2. Vermelho da localização e leitores 6YVVayBt. Alocação adicional antes da mudança DQ7cwdMe. Verdes BGnshINe, dez testes em container_metadata, WorkerCommands.test_names, update_identity e open_reservation. Catálogo com 1.652 IDs distintos. Checks offline locked keystore com e sem telemetry nokedyLz e 9O5nKuCw. Comparação rustfmt iCKyGaSD contra 21df28b8 após ajuste da reexportação. Mesmas linhas propostas nos dois arquivos, ambos ainda fora do formato integral. |

GitNexus classificou como alto o impacto das duas leituras. As arestas ausentes para helpers privados foram conferidas na fonte. Reversão conjunta da fachada, das reexportações e dos três leitores. Sem alteração de formato persistido, opção de Settings, ABI ou contrato Android. Manter testes de instalação real e regressão para o lote autorizado.

## Reserva e processo de lançamento

30/12 · Fase 3 sobre 466d3e89. Posições nas filas históricas com cabeçalho. GitNexus não ligou serve_visual nem providers_in aos chamadores. Conferência na fonte em core/app/activity/processes/mod.rs, activity/authority/{opening,session}.rs e package/authority/components.rs.

| Fila | Frequência, custo, dependência e decisão |
|---|---|
| Core 132, Activity 544 | DirectLaunch::reserve consome o plano. WindowReservation::reserve recusa duplicação e estado incompatível. Dois canais unitários separam registro e plano. Não exigir que os dois lados cheguem juntos. |
| Activity 548, 555 e 556 | check_window_start, valid_target e valid_application conferem o estado, processo, UID, pacote e destino nos limites da operação. Preservar validação após mudança de estado. |
| Activity 549 e 550 | bind_windows prepara uma vez após verificar principal e escala. Envio sem espera do plano antes de publicar o display local. check_display volta a conferir a associação na publicação. |
| Display 391 e Activity 551 | Primeira etapa de SurfaceFlinger::serve confirma registro depois de validar a configuração e antes de consumir o plano. wait_for_compositor toma o receptor uma vez. Distinguir prazo vencido de canal fechado. O restante de serve segue na fila. |
| Activity 696 | publish_window exige Starting, aguarda registro, confere display e só então publica a janela e registra o handle. Não adiantar a publicação no pool. |
| Activity 552 | serve_visual consome Start por lançamento visual. Emprestar o nome opcional, consultar providers uma única vez se mudar e reutilizar a String depois do sucesso. Uma referência validada às packages atende também à consulta de bibliotecas. A projeção em aplicações distintas continua necessária. |

O registro pode ficar pronto em paralelo com a preparação. O prazo do compositor é um limite de espera, enquanto o de Core 200 dispara a próxima amostra. A confirmação do leitor Binder requer encontro entre emissor e receptor. Estes três contratos têm consequências distintas para vida útil e backpressure. Os canais padrão bastam. Sem alterações de afinidade, executor ou política de prioridade.

### Indicadores deste recorte

| Dimensão | Evidência |
|---|---|
| Revisão individual | Dez posições acompanhadas no caminho de reserva e abertura, incluindo Activity 544 retomada, mais uma leitura parcial de Display 391. Não incrementar automaticamente o total histórico. |
| Otimização | Contagem de alloc por ausência, igualdade, mudança e recusa caiu de 0/1/2/2 para 0/0/0/0 com capacidade suficiente e providers simulados. Crescimento pode realocar. Não mede tempo de inicialização. |
| Duplicação | Duas expressões clone removidas e uma única obtenção de packages. |
| Reconstrução | Nenhuma transferência neste recorte. Seis divisões, 155 arquivos até aqui. |
| QGK | Preservados os pontos de admissão e a barreira de publicação. Nenhuma nova política. |
| Consumidores | Nenhuma migração deste recorte. A composição continua em processes. |
| Observabilidade | Contador só no piloto. Nenhum novo rótulo em Aether Traces. |
| Validação | R248-LPR1 vermelho hpQ5MRVO e verde com ActivityOwners.test_authority k7JBlrmb. Inclui nome longo, ausência de packages e recusa. rustfmt XaI2lEYJ. cargo check offline e locked, keystore com telemetry bjzBGBco e sem Z65pAT4w. Catálogo com 1.650 IDs únicos. Sem execução Android ou regressão integral. |

30/12/2026 · Fase 3, sessão sobre 37c27d02. Referências relativas a src/core. [Plano por origem e consumidor](plano_core.md) · [76 origens](indices/core.tsv) · [QGK](governo.md). As dimensões abaixo não se somam.

## Confronto com o plano

977a6640 é o pai do primeiro registro da AET-241 (00cfe39e). As 76 entradas de git ls-tree -r --name-only 977a6640 src/core coincidem por caminho com a primeira coluna de core.tsv. A referência do plano c60647e5 também tem 76. Cruzamento da segunda coluna, separada por vírgulas, com a árvore em 3769395d, antes de agrupar a observação em concurrency.

| Grupo | Antes | Atual | O que conferir |
|---|---:|---:|---|
| app | 66 | 128 | Composição, adaptadores, ordem e publicação |
| contracts | 3 | 6 | Eventos de diagnóstico, telemetria, nomes de persistência |
| domain | 2 | 4 | Decisões de admissão e regime |
| services | 0 | 10 | Configuração, supervisão, observação e seis unidades de telemetria |
| constants, foundation e fachada | 5 | 5 | Sem ampliação do contrato global |
| Total | 76 | 153 | Contagem física, sem inferência de aceite |

Das 76 origens, 49 com destino único mantêm caminho e sete saíram dele. Entre as 20 com vários destinos, oito ainda existem e 12 saíram. O plano previa sete mantidas e 13 retiradas nesse último grupo. Há 133 dos 134 destinos literais. A fachada visual/container.rs permanece ao lado das unidades extraídas, em vez de visual/container/mod.rs. A correção física exige migrar simultaneamente os leitores de fonte. Os 20 caminhos fora da coluna de destinos incluem a própria fachada, telemetria, observação e unidades do broker. Não contar um caminho presente como responsabilidade transferida.

## Responsabilidade, remoção e consumidores

| Origem na base | Dono e substituição | Uso verificado e limite |
|---|---|---|
| app/policy.rs | domain/admission.rs recebe os tipos e decide. services/configuration.rs recebe Declaration e parse. | policy reexporta os tipos e conserva leitura privada, classificação de falha e ponto de entrada. Nenhuma leitura no domínio. |
| app/display.rs | services/configuration.rs implementa preference e PreferenceError. | read_preference fornece bytes, limite, fallback e parser para forma, motor e zoom. A política de forma e o acesso ao arquivo continuam no adaptador. |
| app/activity/regime.rs | domain/regime.rs recebe Regime, parse, name e uses_system_server. | A fachada reexporta Regime e mantém a composição do manifesto. A interpretação do regime já não pertence ao construtor da sessão. |
| app/activity/binder_policy.rs e app/supervisor.rs | services/supervision.rs recebe Running e a coleta residual. | Avaliador e supervisor usam a mesma guarda. O sinal aceitável e a drenagem dos pipes continuam nos consumidores. O adaptador faltava até esta revisão. |
| app/activity.rs, sessão | services/concurrency/observation.rs passa a possuir filho e monitores. Removidos Running local, Child cru, três spawns infalíveis e o laço de join em session/collection.rs. | session::session → collection::spawn → ObservedChild::new/observe → authorize → collection::collect → ObservedChild::collect. A decisão de publicar pertence ao app. |
| Quatro funções de recurso em app/activity.rs | activity/session/assets.rs, macro asset! e uma célula por chave. | WEB, WINDOW, COUNTER e SCRIPT compartilham seleção e preservam verificação independente. Consolidação interna de app. [Provas](tdd_recursos.md). |
| Abertura e publicação de perfil | contracts/profile_storage.rs concentra nomes, services/telemetry recebe ativação, produção, agregação e exportação. | visual/next_profile, visual/container/publication e telemetry/activation usam os nomes. app/profile e visual/profiling usam o serviço. Atribuição de CPU e perdas ainda exigem validação. |
| Evidência de processos | contracts/diagnostic_event.rs define ChildEvent e ArtdPhase. | child_sample, services, artd, managed e installer em binder_domain consomem o contrato. A emissão permanece local. |

As transferências comprovadas acima são sobretudo de app para domínio, contratos e serviços. As mudanças no Binder e em Linux não demonstram por si uma transferência dos subsistemas para o Core.

## Revisão por método

Referências de linha nas filas originais, incluindo o cabeçalho. O arquivo local compactado foi descomprimido antes da comparação com stored_sha256. Preservadas as oito filas, os endereços e os checkpoints. Frequências abaixo derivam do fluxo por operação, sem amostragem de uso real.

| Fila e método | Consumidor, custo e decisão |
|---|---|
| Core 192, collection::spawn | Uma vez por sessão admitida. Após lease e registro, instalar a guarda imediatamente. Fechar o Command antes dos leitores. Zero monitores no modo direto, três no hospedado. Os três leitores podem bloquear em paralelo. Falha ao criar o segundo ou terceiro exige recolher os anteriores. |
| Core 193, collection::collect | Uma espera normal por filho, até três junções. Preservar prioridade do manifesto e evitar evento terminal sem status. Não remover scratch antes dos leitores. Separar erro de observação do status real. |
| Core 424, cancel_and_wait | Supervisor no cancelamento. Verifica posse, só então sinaliza e espera. Não compartilhar resultado entre filhos. |
| Core 425, still_running | try_wait pode repetir por interrupção. Saída observada e perda de posse não autorizam kill. Nenhum PID armazenado separadamente. |
| Core 426, Running::drop | Retaguarda comum do avaliador, supervisor e agora adaptador. Uma consulta de posse mesmo após wait normal. O caminho de descarte não comprova encerramento regular. |
| Activity 406, bind_for_other | Uma resolução por pedido imediato, antes de conferir exportação e permissão. Pedido adiado conserva o Intent e resolve novamente ao atender. |
| Activity 641, bind_own | Consumidores locais, conta, job e fila. Resolver por chamada e entrar em bind_resolved. O vizinho pronto usa a resolução da própria autorização. Nenhum cache entre chamadas. |
| Activity 674, retrieve | Início de serviço e bind convergem em service_record para a busca linear entre registros vivos e o limite de criação. Falha de ligação ainda descarta registro novo ocioso. |
| Pacotes 67, 68 e 145 | migrate_app_data, migrate e hand_over. [Custo, caminhos de recusa e limites das reconferências](tdd_installd_paths.md#migração-entre-ce-e-de). |

Novos corpos fora da fila original. ObservedChild::new instala Running sem alocar uma lista. observe encontra o primeiro dos três slots livres e registra o handle antes da tentativa seguinte. collect consome a guarda e devolve status e observação separados. join_all retira cada handle uma vez e preserva o primeiro erro. Drop recolhe o filho antes dos leitores. A ordem depende de os escritores do pai terem sido fechados. Descendentes com escritores herdados, espera sem prazo e falha secundária no descarte ainda precisam de prova e tratamento específico. Não atribuir ao serviço garantias de prazo ou de contenção entre processos.

## Pendências e decisões a reavaliar

- AET-248. Em 3769395d o broker ainda reunia três monitores com retornos antecipados em pânico. Rever a separação da coleta de threads com escopo e das threads próprias. Preservar prioridade de falhas, encerramento do canal e ordem dos participantes. Vizinho, watcher da janela e amostragem de memória têm condições de desbloqueio diferentes. Mapear os escritores antes de migrar.
- AET-249 e 251. context_transport, display e supervisão Linux conservam controle de threads. Comparar cancelamento, EOF, erro secundário e posse com a sessão. A resolução do manifesto e as permissões de componentes permanecem no contrato Android. Não deslocar a autoridade de serviço para resolver uma duplicação de consulta.
- AET-246 e 252. Reavaliar conversões repetidas de preferências nos adaptadores, incluindo Settings, contra os erros tipados já disponíveis. Medir por leitura. Não declarar consolidação de todos os adaptadores com base nos três consumidores do display.
- AET-165. Correlacionar admissão, posse e retirada na mesma geração até o último escritor. O evento session.core.collected é condicionado à evidência de saída. Ainda não demonstra duração total, Gate OUT de todos os processos ou causalidade T0→T8.

## Indicadores independentes

| Dimensão | Evidência deste recorte |
|---|---|
| Segunda revisão | 11 endereços identificados acima. Filas originais de Activity 848, arquivos 610, CLI 153, Core 454, display 681, Linux 999, Pacotes 697 e serviços 1.029. Total de 5.471 entradas. Sem somar revisões anteriores potencialmente sobrepostas. |
| Custo computacional | Bind imediato novo e existente passou de duas resoluções a uma. Migração tem contagens próprias. Sem ganho temporal atribuído à guarda. |
| Duplicações | Retirados a segunda consulta do bind imediato e o proprietário local do filho da sessão. |
| Arquitetura | Uma lacuna concreta da supervisão do adaptador tratada. 133 caminhos literais não constituem taxa de conclusão. |
| QGK | Posse antes de instalar observadores e retirada antes de retornar na falha parcial. Controle de prazos permanece aberto. |
| Consumidores | O adaptador passou a usar Running por ObservedChild. Supervisor e avaliador já usavam Running. |
| Observabilidade | Preservados status, resultado dos monitores e marca terminal. Sem novo evento, opção ou integração de Settings. |
| Validação | Provas focais abaixo. Sem legado, diferencial, bateria ou M00. |

## Provas R248-OBS

macOS 27.0 arm64, rustc 1.100.1. Recibos locais run-20261230. python3 -B -m unittest tests.reconstrucao.observed_child tests.reconstrucao.activity_root.ActivityRoot.test_manifest_collection tests.reconstrucao.session_transfer tests.reconstrucao.cancel.

WQStxaEq demonstrou a posse crua e a ausência do serviço. SGwYO8F8 expôs import incorreto no piloto. jn6TPcYM revelou atributo interno fora do início da fonte sintética. Corrigidos os dois. VLnnUs5n passou 13 casos. A espera recusada agora também reúne os três monitores e não cria marca terminal. Os pânicos declarados de monitores são controles negativos, com observação do primeiro erro e reunião dos demais. yUWsFqEY acrescentou um caso nativo com EOF de filho privado, capacidade esgotada e saída 17. Rustfmt bAX3iEkC e cargo check --locked --offline -j 2 com keystore,telemetry (21D9uVBi, 24 avisos) e keystore (AXkOE84g, 14 avisos) passaram. Reverter o serviço e o consumidor juntos reabre a falta de guarda durante a preparação parcial.

## Coordenação de monitores por operação

30/12 · Sobre 3769395d. AET-248, Core 24 e dependências. A sexta divisão services recebe concurrency/mod.rs e a guarda anterior em concurrency/observation.rs. São 154 caminhos depois da nova fachada. Os seis grupos do Core são app, constants, contracts, domain, foundation e services. Sem serviço residente ou configuração adicional.

| Método e consumidores | Trabalho, posse e decisão |
|---|---|
| Evaluator::supervise em binder_policy.rs | Por adaptador hospedado, verificar fase antes de ativar política, entregar canal e lançar domínio. Um monitor do broker. readiness consome controle. Coletar o monitor antes de decidir o erro observado e aceitar a saída do avaliador. |
| Broker::supervise em binder_domain/broker.rs | Sem compilador, só monitor. Com compilador, até três leitores em paralelo. managed e installer leem protocolos distintos, artd espera eventos. Manter inicialização server, installer, artd e coleta inversa. Em falha de criação, destruir o broker e fechar pontas antes de reunir os já iniciados. |
| services/concurrency::collect_scoped | Os dois consumidores entregam monitores iniciados na ordem de precedência. Recolher cada resultado mesmo se um monitor entrou em pânico. Primeiro pânico, depois erro de operação, depois primeiro erro dos monitores. O adaptador com handles próprios mantém sua precedência distinta. Sem alocação de fila ou alteração de afinidade. |
| Core 200, Observer::launch | Uma thread de amostragem só na medição. recv_timeout desconta o tempo de coleta, queda do emissor sinaliza parada. O resultado contém a amostra e o instante de saída. Preservar o tipo e a cadência locais. |
| Core 396, Artifact::open_all | Até quatro participantes contando o chamador, índice atômico, lotes locais e ordenação por índice. Uso verificado nos diferenciais m03 e bionic_resources. Recusa de auxiliar reduz paralelismo. Sem evidência de que seja custo da inicialização real. |
| Activity 544, WindowReservation::reserve | Os canais unitários da abertura pertencem à negociação de registro e plano. Não encaminhar por fila de tarefas independente. Revisão do cancelamento da geração ainda em aberto. |

A verificação de duas bibliotecas ANGLE possui vínculo de trace por thread e controle de versão do arquivo. Não substituir os dois handoffs por uma medição agregada. A fila limitada de telemetry/producer usa try_send para não bloquear a produção e a drenagem em telemetry/session tem prazo próprio. A pressão de quadros e a afinidade da janela pertencem ao apresentador e à plataforma. Os prazos de readiness e o agendamento Android têm relógios e regras diferentes. Não há medição que sustente pool persistente, executor global, prioridade extra ou paralelização dos gates de autorização. Reavaliar compartilhamento do limite em operações independentes com tempo de spawn, memória residente, itens simultâneos, entrega do trace e erros por tarefa medidos no mesmo caminho. Sem melhora de latência alegada.

R248-BDM4 · 2AwIboJw reproduziu a falta dos dois últimos joins explícitos no piloto após pânico do primeiro. A biblioteca padrão aguarda threads com escopo, mas a propagação implícita de outro pânico não preserva o resultado da operação. FYUszVVD expôs visibilidade do módulo sintético e K2LeQalN registrou a sequência do cenário de monitor saudável com três pânicos declarados. Corrigidos os dois no piloto, mantendo os controles de recusa e ordem anteriores e exigindo os três joins. kTMfFJxe passou seis casos incluindo recusa em cada spawn. OiR65Lko passou 14 casos. R248-OBS4 usa duas threads reais, duas falhas de observação e duas falhas por pânico declarado. leRtTRUD passou os quatro OBS. KPG0202V passou formatação e YTVVSAnO e zIOPCyNe passaram cargo check com 24 e 14 avisos. Não há prova de latência ou de bloqueio limitado no caso de um escritor externo retido.

Context Mode validou os oito originais gzip pelo hash do conteúdo descomprimido. GitNexus resolveu os identificadores, com chamadas não resolvidas para alguns métodos Rust, complementadas pela fonte. Uma consulta usou uma relação indisponível e foi refeita pelo esquema de relações genéricas. RTK via daily, ganho histórico global sem crédito atribuído à sessão. O verify gVU1ul5B durante a movimentação encontrou oito fontes antigas, duas pendentes e uma órfã. Sincronizar após o commit.

## Binder direto

R248-DIR1 · Sobre f771bbf9. Em binder_domain/direct/mod.rs, run abre o domínio e chama Direct::supervise em participants.rs uma vez por operação. A validação de participantes, snapshot e política precede o monitor. O spawn passou a ser falível. Recusa libera os extremos capturados sem consumir o cliente. O avaliador recebe finish com o mesmo prazo. No sucesso, link.run mantém o contexto da abertura, o cliente termina antes do join e o erro da operação precede o do transporte. collect_scoped substituiu a terceira versão de join e tradução de pânico. Nenhuma alteração de concessões ou da ordem de inicialização.

OztKiilp retornou sucesso sob recusa injetada. JAF1uAV9 passou nos quatro casos da abertura e revelou a falta de app_worker::confine na projeção de prepare. Incorporado o método real, exigindo TMPDIR e o perfil na ordem. EvJhUCqC passou nove testes de opening_verdicts, BinderMigration.test_direct e worker_commands. Cargo check ruoTYFAu passou com 24 avisos. Rustfmt ua8tKmtf pediu ajuste da expressão de readiness e 5pulzDqL passou. Fixture sintética com thread nativa e transporte local simulado. O sinal de conclusão do avaliador e as decisões de autorização continuam no proprietário do protocolo.

## Resultado compartilhado entre Binder e Core

30/12 · Sobre 42c31092. AND-561, Serviços 101, Linux 950 e 951. O mapa de src/core não cobria a origem no subsistema. A decisão de deixar cada protocolo interpretar individualmente o resultado de um grupo de monitores foi reavaliada. Nas duas rotas, um pânico impede certificar a operação. Uma falha de I/O conserva a precedência do protocolo se nenhum monitor entrou em pânico.

- Serviços 101, context_transport::supervise encaminha uma chamada por sessão sem observador. supervise_observed seleciona os papéis, recebe a autoridade, distribui o display ao participante autorizado e constrói os grupos. Mantém a criação e a posse dos canais. Os consumidores diretos incluem Direct::supervise e as provas Linux. O grafo aponta também session_broker e CLI na cadeia indireta.
- Linux 950, supervise_session_with_display encaminha a mesma sessão sem observador. Linux 951, supervise_observed_session abre as áreas e compõe Readiness, dados privados, produto e controle antes de entrar no transporte. As invariantes de área fixa e display exclusivo continuam nesses chamadores. Nenhuma leitura ou autorização foi retirada.
- foundation/monitor_results.rs recebe o veredito da operação em new, registra os resultados com record e decide em finish. Não recebe handles, caminhos, identidade, dados do pânico ou opções de agendamento para armazenamento. Conserva só o primeiro erro e o nome estático do primeiro monitor em pânico. Espaço constante, sem fila. Substitui a precedência local de services/concurrency::collect_scoped e os quatro pontos de retorno antecipado de Binder. A camada de serviços continua responsável pelas threads do Core. O subsistema usa apenas o fundamento, conforme RULES.md.
- Binder reúne N participantes fixos, compositor e endpoint se presentes e P trabalhadores de propriedades. N + P ou N + P + 2 chamadas explícitas, na mesma ordem. A biblioteca padrão já aguardava as threads restantes no fim do escopo. A mudança torna seus resultados observáveis mesmo após erro. Falha impede finish_observation. Participantes tardios e artd sob demanda ainda são controlados pelo escopo e requerem revisão própria. Nenhuma conclusão sobre prazo, custo temporal ou correção de todos os participantes dinâmicos.

R249-BC1 · python3 -B -m unittest tests.reconstrucao.binder_completion. Em 86U57fFx só a primeira das seis respostas foi recolhida explicitamente. O piloto usa o trecho real e resultados controlados, com e sem display, múltiplos erros e pânicos simulados. djqoP9zo e Ns06jTZs passaram 11 casos antes e depois da formatação. vT6ftBsB indicou imports e uma linha de diagnóstico no mesmo arquivo, yEkVADef passou após rustfmt. A46FtLbV e WJbVBRdJ passaram cargo check com 24 e 14 avisos. GitNexus classificou o impacto ascendente de supervise_observed como alto. O resumo baixo do diff não dispensa a validação integrada posterior. Para reverter, restaurar os dois consumidores e retirar o fundamento na mesma mudança.

Após esta transferência há 155 caminhos em src/core, seis divisões e dois consumidores diretos do novo fundamento. O conteúdo registrado neste arquivo é incremental. As contagens da seção inicial referem-se ao checkpoint indicado. Em 42c31092 o Context Mode voltou a 5.141 de 5.141 fontes, sem órfãos ou atraso. A limpeza direta da projeção foi recusada pelo cliente. cargo clean -p aether apenas no target privado (wccUCOIo) preservou os recibos e as fontes de medição.

## Ativação de artd

30/12 · Serviços 94 e 101 sobre aca553eb. Na propriedade ctl.interface_start, confirmar o participante, a interface, a persistência e a autorização antes do pedido. request_artd oferece um par e aguarda resposta com prazo. O supervisor verifica se há filho ativo, responde 2 sem criar leitor adicional ou inicia o filho e responde 1. Antes, a impossibilidade de instalar o leitor depois da resposta 1 chegava a scope.spawn infalível. Agora activate_artd coordena o retorno de spawn_scoped. Recusa aposenta o controle inclusive por descritores duplicados, consome o slot e retorna a recusa de propriedade. A desconexão é observada por Supervisor::serve. retire registra a fase, consulta o filho e aguarda até três segundos após sinal. A comprovação da coleta real fica separada do piloto.

R248-ACH4 usa UnixStream local e duplo do envio marcado, sem processo artd. pw7ModKI falhou por ausência da operação. FwevuEyf passou os quatro casos de tests.reconstrucao.artd_channel, R249-BC1 e o controle de stderr. DPVq81rQ passou rustfmt e hnycbvrR passou cargo check com 24 avisos. Mesmo custo de criação na aceitação, nenhum segundo leitor quando ocupado. O protocolo de geração e o estado do slot pertencem ao transporte. Não armazenar supervisor Android no serviço de concorrência.

## Confirmação do processo adicional

30/12 · Core 122. Companions::start é chamado por start.spawn em members.rs depois de resolver o processo. Uma vez por novo filho, remove os encerrados, cria os canais, prepara os recursos admitidos, aplica concessões e inicia o worker. A primeira confirmação de vida precede o pedido. O envio anterior só comprovava a entrada na fila. A nova variante Arrival::Process transporta o emissor de um sync_channel sem capacidade. O leitor de supervise_observed confirma a posse antes de tentar qualquer operação Binder que possa depender da autoridade de Activity. O consumidor só então chama release_activity, que verifica o filho novamente antes do byte de liberação.

O relógio de 12 s acompanha o handshake do manager direto, como escolha local revisável. Não é prazo de attach Android. A expiração descarta o receptor, impede a aceitação tardia e devolve TimedOut. Falha de criação deixa cair a confirmação e devolve NotConnected. O descarte do worker conserva a guarda do filho. O vizinho continua com a resposta de Domain::remote e sem espera nova sob o lock de Shared::enter. A chegada permite instalação de leitor, não autoriza o conteúdo convidado. A resposta não comprova que a aplicação já fez attach.

R248-CAR1 · xeMWF41S liberou o processo com a fila parada. Um8HDphE passou sete controles. K9MAp74i detectou falta de observabilidade. A nova etapa companion.binder mede o envio e a espera, separada de companion.spawn. h5SnYjvN passou oito casos incluindo 30 rótulos de abertura, recusa de criação, expiração, entrada tardia, sucesso e papel do vizinho. Teste de sockets Unix privados com 100 ms no lugar do prazo de produção, sinal de liberação e Binder simulados. Reproduzir com python3 -B -m unittest tests.reconstrucao.companion_arrival tests.reconstrucao.opening_verdicts.OpeningVerdicts.test_labels. HSlSVPni e cRyfy6aH passaram cargo check com 24 e 14 avisos e DyOiesFS passou rustfmt.

Custo adicional de um canal local e uma sincronização por processo adicional. Não afeta o caminho sem companhia. Medir a distribuição com trace na validação autorizada, inclusive sob pressão. Não criar executor para um leitor cuja vida acompanha o processo. A saída dos leitores dinâmicos ainda depende do escopo. O trabalho não cria opção pública, não altera a ABI e não encerra o contrato Android de múltiplos processos.

## 02/01/2027 · APKs do perfil e transações Android

**visit_pinned_files, 000c870d.** A descoberta de bibliotecas em `system_profile/libraries.rs` recebe um fluxo verificado e volta ao início para ler o manifesto. O preparo em `system_profile/staging.rs` exige bytes, tamanho limitado, metadados e estabilidade do arquivo. Ambos chamam o visitante de `system_profile/mod.rs` uma vez por varredura. O GitNexus encontrou a saída para `role_apex::visit_apks` e omitiu as duas entradas, confirmadas nos pontos de chamada.

A composição em Core/App determina a ordem SYSTEM, PRODUCT, objetos avulsos e APEX. O caminho físico de instalação pertence a `core/constants/profile.rs`. A descoberta e `role_apex::stage` agora usam `profile_paths::STORE`. O subdiretório apex continua com o proprietário do formato. Antes o visitante montava target e store separadamente e o preparo repetia o caminho completo instalado. Nenhuma leitura precisa escolher entre duas cópias.

Cada abertura entrega um File ao callback. O empréstimo do manifesto acaba ao retornar e a saída antecipada por erro solta os descritores locais. A falha de abertura ou de validação interrompe a visita por propagação de Result. Reutilizar bytes entre os dois fluxos exigiria nova prova de identidade, versão e tempo de vida. A ordem observável e o primeiro erro exigem preservar a publicação serial. Não há medição que justifique um pool. Formatação de caminhos e leitura de bytes são trabalho funcional mesmo com telemetria desligada.

R247-AP3 falhou em CnPOUa9G porque o callback recebeu target/store sem a árvore target. No teste isolado apenas essentials/android/store/apex contém o arquivo esperado. Em 00bpH33h os dois consumidores preservaram a ordem, o controle de mutação e a leitura da origem instalada. A prova não inicia uma sessão gráfica.

**Out::s16, 4c45a360.** Os quatro escritores de PathPattern, ProviderInfo, ApplicationInfo e ActivityInfo usam sete pontos de chamada na montagem das respostas. O adaptador seleciona o campo de pacote. A regra de nulo, comprimento em unidades UTF-16, terminador e alinhamento pertence ao Writer de Binder. O transporte recebe os bytes prontos. A delegação usa o escritor já emprestado e elimina a bifurcação local entre string e inteiro negativo.

R241-PIS16 conferiu os bytes após cada escrita com prefixo, nulo, vazio, ASCII, acento, caractere suplementar e NUL interno. Antes da delegação os bytes já coincidiam e o contador marcou zero em seis chamadas (AdIYhCwn). Depois marcou seis (5alxPX0O). A instrumentação só existe no piloto. O grafo ae677be0 não resolveu a chamada pelo campo da tupla. A fonte e o contador identificam a ligação.

**Activity, fa3a266c.** A comparação do grafo ae677be0 com 7e151757 confirmou Token::write para Writer::null_binder e duas chamadas de ActivityWindowInfo::write para Rect::write. O marcador nulo conserva a lista de offsets. O nó local continua em push_binder. R249-AEX4 confrontou palavras independentes, coordenadas negativas e os dois limites diferentes. R249-AOW4 reprovou o auxiliar anterior em km8DlUDK. Os três controles passaram em 2mkpxdqO. AET-241 ainda requer avaliação independente, telemetria e medições nas fases correspondentes.

## 02/01/2027 · Reconciliação física em e6334a11

Comparação de `git ls-tree -r --name-only <rev> src/core` com as colunas de origem e destinos de [indices/core.tsv](indices/core.tsv). Contar caminhos distintos em cada coluna, separando os destinos por vírgula. As seções anteriores conservam os números de cada revisão.

| Divisão | 977a6640 | Plano | 38a23f56 | e6334a11 |
|---|---:|---:|---:|---:|
| app | 66 | 119 | 129 | 131 |
| constants | 2 | 2 | 35 | 36 |
| contracts | 3 | 3 | 8 | 14 |
| domain | 2 | 4 | 4 | 4 |
| foundation | 2 | 2 | 5 | 5 |
| services | 0 | 3 | 11 | 12 |
| Fachada mod.rs | 1 | 1 | 1 | 1 |
| Total | 76 | 134 | 193 | 203 |

Das 76 origens, 55 permanecem no mesmo caminho e 21 saíram. Há 148 caminhos novos em relação à origem e 70 fora do conjunto de destinos planejados. Entre os 134 destinos previstos, 133 mantêm o nome. O commit 63ee6ff1 dividiu `constants/units.rs` em uma fachada e `constants/units/bytes.rs`. O módulo de administração inclui o arquivo de bytes diretamente. A presença de um caminho não determina a aceitação de seus métodos.

Uma restrição do plano mudou em 7e151757. Os bytes de `app/activity.args` mudaram em sete prefixos para instalar os insumos fora de target. R248-AT1 exige as contagens por prefixo e recupera o hash histórico após a substituição inversa. O ensaio sem target em 000c870d também cobre o caminho de APEX que o visitante compunha fora da lista de argumentos.

O GitNexus e6334a11 confirmou três chamadores de `services/concurrency::collect_scoped`, em broker, participantes do domínio direto e política Binder. A coleta de sessão em `app/activity/session/collection.rs` registra três observadores com ObservedChild e consome a guarda em collect. Os proprietários conservam as decisões de início e supervisão. Os quatro controles de fachada, unidades, observação e vínculos passaram em 5qefVXRi. Não foi medido ganho de paralelismo.
