# AET-119 — Estabelecer a autoridade nativa de janelas em Rust

**Marco de aceite** · [M12](../docs/roadmap/roadmap.md#provas-incrementais)

[Critérios de consolidação](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) · Exigir [latência e efeitos por gesto](137-gestos.md), [entrada e geometria](142-janelas.md) e [filas e repouso](143-quadros.md).

[Medições de referência](evidencias/043/README.md) · A escolha do alvo de apresentação passa pela autoridade Rust com verificação do produtor. WMS ainda decide a colocação e ATMS mantém tarefas.

**Dependências** — M06 integrado, controles da AET-031, AET-043 gráfica, mapa inicial da AET-116 e cenários da AET-118.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — A cena e o foco Rust ainda dependem de política do WMS. Transferir decisões do recorte em etapas. Comparar Java com backend nativo, adaptador mínimo e autoridade Rust independente conforme ADR 066.

**Aceite e reversão** — Provar proprietário único por sessão, display, superfície e janela. Testar token trocado, resize, oclusão, foco, ACK, fences e morte em dois apps. Medir latência e IPC por frame. Preservar o WMS como controle e reverter em sessão nova. Aplicar os controles comuns de segurança, lote e evidência do plano.

[ADR 073](../docs/decisions/decisoes.md#adr-073--execução-por-aplicativo) · Mapear por decisão a fronteira entre WMS, autoridade Rust e janela do host. Exigir isolamento por geração e reversão.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Consolidar após M06 junto com AET-125 e 130. Cada garantia funcional do M06 pertence à tarefa consumidora.

[Sessão protegida](evidencias/030-sessao-protegida.md) · O WMS confirmou display, confiança, acesso e recursos no perfil direto. Preservar o controle upstream ao validar o recorte nativo após M05. A consolidação integral de desempenho da AET-130 passa para depois do M06.

**[Abertura direta](evidencias/130-lab/README.md#perfil-direto)** · WindowAuthority agora possui conexões de SurfaceSession por nó, PID e UID. Continuam pendentes gerações de sessão e janela, posicionamento, transições e prova sem WMS. A abertura direta já dispensa a Activity HOME.

**[Segundo ciclo da AET-130](evidencias/130-lab/README.md)** · WindowAuthority possui cena de entrada, foco e canais por instância de display. Testes cobrem identificadores coincidentes em instâncias diferentes, retirada e confirmação obsoleta. Pendem a geração autenticada de sessão, janela e display, a separação da política do WMS, equivalência de ATMS e reversão integrada.

**Estado** — Preparação em andamento. Decisão aprovada no [ADR 066](../docs/decisions/decisoes.md#adr-066--home-e-autoridade-de-janelas). Validação integral após M06 e antes de M07.


## Resultado necessário para concluir a AET-119

Uma sessão headless admite e retira uma janela lógica de Activity própria em display privado. O Rust controla cada mutação do recorte. A composição em core/app seleciona o caminho antes de criar a sessão. O WMS original é controle reproduzível e rota de reversão. A execução candidata deve demonstrar o recorte sem exigir uma decisão do WMS Java. Adaptadores temporários preservam tipos, ABI, locks e chamadas de retorno. Registrar responsável e condição de remoção para cada adaptador.

A apresentação real, clique, redimensionamento e múltiplas janelas serão provas do M06. A fundação independe de benchmark, de paridade integral de WMS e de serviços de desktop. As demais substituições condicionais passaram à [AET-129](129-substituicoes-apos-m06.md). A otimização profunda segue na AET-125 após M06.

## Contratos e implementação

- [x] Mapear [Binder e dependências locais](../docs/research/home-window-manager.md), incluindo objetos e lock compartilhados, e registrar o custo de integração das alternativas.
- [x] Separar a [decisão de encaminhar foco](../src/subsystems/android/display/window_focus.rs) por display, camada, PID e token. [Primeira prova com WMS upstream](evidencias/119-foco.md) e [ordem dos eventos](evidencias/119-focus-756be9db.log).
- [ ] Depois do M06, revisar as transações reais, chamadores locais, locks, códigos de falha, referências e descritores. Congelar a matriz de autoridade por operação para os caminhos de controle e candidato. Exigir um único escritor e nenhuma espera por AppKit sob lock de ATMS.
- [ ] Gate In valida usuário, UID, PID, sequência de attach e morte em AMS, tarefa e token em ATMS, escopo e geração do display em DMS. Abrir a sessão Binder do cliente autorizado. Recusar token alheio, geração expirada e display fora do escopo sem efeito parcial.
- [ ] Couple associa a janela ao consumidor, canal, camada e configuração. Em Rust, validar add, relayout, limites, ordem, visibilidade e remoção. Preservar os callbacks de configuração, insets e ciclo. Não criar janela AppKit no modo headless.
- [ ] Execute coordena cena, buffer, fence, desenho quando houver, foco lógico e entrega por IMS. Diferenciar aceite da transação, confirmação de janela, evento de entrada e apresentação. Testar ACK atrasado, troca de dono, perda de foco, camada removida e recusa de produtor não autorizado.
- [ ] Gate Out revoga canal, token, ouvinte, referências e buffers na ordem de dependência, inclusive em morte, timeout e falha parcial. Demonstrar que retorno tardio não afeta outra geração ou consumidor.

## Abertura direta

- [x] Registrar [controles original e sem HOME](evidencias/119-home-macos.log), [Activity NoDisplay no AVD](evidencias/119-home-avd.log) e [ANR de foco](evidencias/119-62c870d0.log). A referência já desbloqueada não prova boot hospedado.
- [x] Integrar as duas Activities de identidade própria e [medir quatro cenários hospedados](evidencias/119-ab.md). O candidato com janela executou o Probe sem android:ui. Manteve WMS, um produtor e um auxiliar gráfico. A reconciliação de foco agora confere também o UID.
- [ ] Isolar por geração de sessão, janela e display. Provar posse RAII com composição explícita, rollback em falha parcial e revogação antes da destruição em ordem inversa. Rejeitar callbacks de gerações extintas mesmo após reutilização de PID e token.
- [ ] Discriminar o predicado de display pendente, resolver transações recusadas e a dependência do produtor gráfico antes de promover a rota de ensaio. Preservar referência e reversão em nova sessão.
- [x] Provar rota normal sem HOME visível, launcher Android ou android:ui. Rastrear resolução, elegibilidade, idle, desenho, boot, desbloqueio e disponibilidade CE. Remover a dependência da HOME se os contratos permitirem. Se for indispensável, demonstrar o ponto exato em que a rota direta falha e validar componente mínimo transitório com UID próprio, sem loop de relançamento nem processo dedicado residente.
- [x] Preservar o controle sem solicitação de HOME no perfil original. Uma execução bloqueada deve continuar negando acesso ao APK não directBootAware. É vedado fabricar prontidão, foco, confirmação de frame ou término de boot.

## Critérios de saída e reversão

- [ ] Comparar Android de referência, Aether upstream e candidato no mesmo APK assinado. Exigir os sete eventos, recurso, Intent, identidade, autorização, ordem de callbacks, encerramento supervisionado e ausência de ANR. Registrar separadamente negativas e comportamentos ainda sem oráculo.
- [ ] Demonstrar reversão em sessão nova após revogar a anterior. Não repetir operações com efeito, compartilhar autoridade ou relaxar W^X, isolamento e políticas. Preservar os controles em CI e verificar M00.
- [ ] Publicar evidências, desvios e riscos na matriz, grafo, README e quadro antes de liberar AET-032, 033, 039 e a execução hospedada da 069. O material de referência já preparado continua utilizável.

[Histórico da investigação](evidencias/119-home.md) · [Execuções](evidencias/119-home.tsv) · [Reprodução](../tests/differential/README.md#aet-119--home-transitória) · [Roadmap](../docs/roadmap/roadmap.md#substituição-seletiva-de-componentes-internos)

[Espera do compositor e revogação](130-consolidacao-qgk.md#compositor--espera-por-revogação). O leitor da concessão acorda o compositor sem uma thread ou um registro global adicional. A prova de retirada da cena não transfere os contratos internos do WMS nem encerra o isolamento por geração. Preservar ADR 066, WMS como controle e reversão.

[Diagnóstico de transações](130-consolidacao-qgk.md#separação-das-dez-recusas-de-cena). As duas HOME apresentaram quatro recusas do chamador HOME, quatro do APK, uma de posse da cena e um InputSink sem canal fora do perfil. Exigir autoridade por geração e produtor, testes de posse divergente, retirada e equivalência do contrato antes de ampliar a aceitação.

[Produto sem papel de parede](evidencias/130-wallpaper.md) · A declaração do serviço sem provedor mantinha o WMS à espera de desenho. Remover essa dependência no produto headless preservou os sete eventos nas aberturas observadas. A elegibilidade do APK ainda depende da transição legítima do usuário. Nenhuma inferência de acesso CE a partir do display.

### Janela sem canal de entrada no recorte direto

O [ISurfaceComposer](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/include/gui/ISurfaceComposer.h) define EarlyWakeupStart e EarlyWakeupEnd. O [SurfaceFlinger](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/surfaceflinger/SurfaceFlinger.cpp) verifica a autorização antes de escolher o agendamento. No display de cadência fixa, ambos têm avanço zero. Preservar a recusa a chamadas de aplicativos nessa via de controle e a flags de animação ou desconhecidas. Rever ao introduzir um compositor com fases distintas.

Em [413a43e2](evidencias/130-lab/cadence.jsonl), aceitar o agendamento expôs outra recusa. O [WindowState](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/wm/WindowState.java) atribui identidade e tipo. Em [cda1626a](evidencias/130-lab/window-probe.jsonl), a janela tipo 2 do Probe tinha configuração 29, sem canal, sem foco e sem toque, com divisão impedida. O valor InputApplicationInfo de 188 bytes continha uma referência e o tempo 5000. Região vazia, sem substituição por crop e sem os três tokens finais. O registro temporário mediu presença e tamanhos, sem gravar referências. Conservar a referência da aplicação até a troca ou retirada da camada. Exigir que o produtor vivo e o proprietário da transação sejam verificados separadamente.

### Conclusão sem buffer

O controle [86cb3b36](evidencias/130-lab/checked.jsonl) falhou no animador com 0x1000020000000. [8981eb22](evidencias/130-lab/listener.jsonl) não chegou à ociosidade dentro do prazo. [c4088bab](evidencias/130-lab/listener2.jsonl) confirmou ON_COMPLETE único e razões de brilho SDR 1,0. Preservar recusa de alterações fora desse recorte.

No [Layer.cpp](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/surfaceflinger/Layer.cpp), setTransactionCompletedListeners separa alterações sem apresentação. Para a cena lógica sem buffer pendente, aceitar um grupo consistente de camadas por listener. Aplicar sob a autoridade do display antes de enviar a resposta assíncrona. O contrato de [TransactionCallbackInvoker](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/services/surfaceflinger/TransactionCallbackInvoker.cpp) e [ITransactionCompletedListener](https://android.googlesource.com/platform/frameworks/native/+/android-15.0.0_r1/libs/gui/ITransactionCompletedListener.cpp) usa tempo de latch e aquisição -1, sem cerca de apresentação. A libgui fixada em window-manager-files.lock escreve ambos os números de frame, conforme inspeção 190428.pvyMzTLs. Reavaliar a ABI ao trocar de artefato. Não expandir esse caminho para buffers reais sem a gestão de apresentação e liberação.

Em [ea4f3380](evidencias/130-lab/completion.jsonl) e [8f254be4](evidencias/130-lab/completion2.jsonl), a entrega alcançou o callback Java. O receptor caiu em SyncFence.nGetDestructor na criação de TransactionStats. O [AndroidRuntime](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/core/jni/AndroidRuntime.cpp) registra android.hardware.SyncFence. O perfil do filho agora usa essa função de libandroid_runtime já verificada, com digest novo somente para a biblioteca de integração da Activity.

### Aquisição de entrada por transação de foco

BOOT_FINISHED conserva o vínculo de morte com window. A autoridade Rust do display verifica pedido pendente, proprietário e ACK da mesma geração da cena antes de adquirir inputflinger. A referência Binder acompanha somente a submissão one-way, inclusive na retirada de foco. A posse dos canais e da cena tem duração independente. Em falha não conceder foco, repetir a operação nem reativar uma geração retirada. O caminho frequente de entrada usa chamadas diretas. Não há registro global, thread de espera ou novo processo.

Matriz da frente. Cobrir ausência de pedido, cancelamento, ACK de outro PID ou cena, oferta pendente, display retirado, falha de envio e consumo único nos testes Rust de display. Rejeitar entrega antes de ACK, aquisição duplicada e envio sem referência nos controles de posse. Conferir o compositor real na CLI com Counter e uma nova apresentação supervisionada. Na consolidação conferir teclado, mouse, foco cruzado e morte com dois aplicativos. A alternativa anterior mantinha inputflinger do boot até a retirada. Medir o custo de novas consultas em trocas frequentes de foco antes de decidir retenção.

Em 16/12/2026, 48/48 testes Rust de display em 142630.OYl2eRdL e três casos do lote c04d30c352 passaram. A [sequência do compositor](evidencias/043/focus-c04d30c352.log) registra a aquisição após o ACK. O [Counter](evidencias/043/public-focus.jsonl) teve nove apresentações, um descarte e encerramento supervisionado sem força. O teste não exercitou digitação ou alternância entre dois aplicativos. O vínculo com window permanece obrigatório enquanto o WMS participa da decisão.

### Entrada independente de bootFinished · ADR 077

O registro Binder do listener autenticado identifica o interlocutor do display. A transação de foco depende da cena aceita e do ACK da geração corrente. Adquirir o vínculo de morte de window uma vez ao primeiro envio e inputflinger por transação. Cancelar foco na perda do último listener e revogar a entrada na morte do WMS. Manter a validação do aviso real de boot e a colocação upstream.

Matriz do recorte antes do lote. Exercitar cena A → B → A, PID divergente, display revogado, falha de aquisição, concessões independentes e reutilização do vínculo. Conferir traços com aviso antes, depois e ausente, rejeitar vínculo prematuro ou duplicado, aquisição sem ACK e envio incompleto. Reabrir Counter com notificação Android legítima, comprovar foco, sessão e limpeza. Na consolidação incluir pares, troca de foco, morte, arraste, redimensionamento e reinício.

Os 48 testes Rust de display passaram. [148cd05af7](evidencias/125/counter-148cd05af7.jsonl) passou 3/3. O registro precedeu o aviso de boot, o ACK da atualização 2 precedeu o vínculo window e a entrega a inputflinger. A execução real ainda recebeu bootFinished. A ausência do aviso foi exercitada apenas em testes isolados. WMS ainda participa de colocação e identidade de janela.

### Propriedade do encerramento visual por sessão

Matriz antes do lote. Após admitir código e armazenamento, vincular uma única vez o processo filho observado pelo supervisor privado. Aceitar finish somente na geração corrente, após vínculo, com a mesma identidade, diretório e código presente. Exigir destruição observada no mesmo filho. Recusar PID estranho ou negativo, geração alheia, repetição, EOF, inversão, revogação e morte. Testar o canal isolado nos dois lados, conferir no Counter a ordem autorização → vínculo → finish → destruição → drenagem PM → retirada. Preservar a decisão do ATMS sobre a Activity retomada e validar pid, UID, pacote, token e callbacks. Sem consulta ao Core por evento de entrada ou quadro. Pares e controles de perda continuam na consolidação.

[ddb154de53](evidencias/125/counter-ddb154de53.jsonl) passou 2/2. O recibo de destruição do mesmo filho veio 92,912 ms após a autorização de finish. Houve 8 apresentações, 1 descarte, revogação e 17/17 recolhidos. O lote 6818513a5c passou 4/4 e 181308.jSJLl5VY passou 14 testes Rust. [Contrato interno](../docs/architecture/qgk.md#vínculo-finalização-e-retirada). O caminho upstream de ATMS e WMS continua necessário. As três trocas de controle não transferem a gestão completa de tarefas.

### Dois gestos confirmados na rota instalada do Counter

Objetivo e plano na [auditoria de entrada](../docs/research/auditoria-entrada.md). Esta prova separa preparação do apresentador, entrega de DOWN/UP e resposta do APK Java. O histórico de nove apresentações acima não identifica o conteúdo de cada quadro. Manter WMS e a validação de proprietário do ATMS durante a coleta. Sem alteração do APK ou da entrada de produção.

Matriz antes do lote. Conferir a faixa do texto em capturas Android AET-069 com SHA-256 fixado (0 e 2). Exercitar isoladamente o analisador com recibos ordenados e com quadro descartado, imagem alterada, salto de valor, clique precoce, CANCEL, perda de foco, outro PID, retirada incompleta e inversão do relógio. Executar a variante instrumentada separada em display ativo com o Counter instalado, validar o mesmo dono de resolução a finish, foco, dois pares DOWN/UP, valores 0 → 1 → 2 por OCR do alvo Metal confirmado, destruição e recolhimento sem força. Rejeitar a amostra se faltar evidência. Comparar com a rota pública sem a fixture, separar custo da coleta e custo de preparação. Reabrir em sessão nova sem a feature em caso de divergência. Manter testes de pares, perda, resize e M00 na consolidação.

Em 16/12/2026 os quatro testes isolados do analisador passaram em 184244.TP6SgD89. A [sessão instalada 35ab](evidencias/043/35ab/clicks.json) comprovou 0, 1 e 2 nos quadros 1, 7 e 13, com o mesmo produtor e camada. UP até apresentação levou 198,144 e 191,362 ms. O trecho do supervisor ao primeiro buffer com o novo valor levou 164,463 e 158,637 ms, ainda sem separação interna de Java, ART, fila e compositor. Houve 17/17 recolhidos e saída −15 do SystemServer, registrada à parte. A [auditoria](../docs/research/auditoria-entrada.md#próxima-transferência-e-condições-de-reversão) mantém pendentes a atribuição por método, o diferencial de dois aplicativos e a transferência de autoridade por geração. Este ensaio não conclui a AET-119.

### Perda do produtor e foco do sobrevivente

[Recibos por sessão](evidencias/043/133/withdrawal-c9fe61fcb2.json) · M06 c9fe61fcb2. O Aether decide a preparação oculta após attach e valida o primeiro mapeamento antes de mostrar a janela. A perda confirmada do produtor termina a concessão com falha do filho. O controle de retirada do PackageManager permanece utilizável sem finish. Os dois sobreviventes receberam entrada depois do retorno de foco. O encerramento forçado do apresentador perdido permanece visível. Reavaliar retirada cooperativa com canal de revogação, limite e fallback supervisionado. ATMS e WMS ainda exercem autoridade sobre a tarefa e o alvo Android.
