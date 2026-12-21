# AET-125 — Aplicar o ciclo do QGK aos serviços da sessão

**Marco de aceite** · [M15](../docs/roadmap/roadmap.md#provas-incrementais)

[Critérios de consolidação](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) · Exigir [prontidão por operação](134-prontidao.md), [workers](136-workers.md), [WAL](138-wal.md), [autorização](139-chaves.md) e [serviços](140-servicos.md).

[Medições de referência](evidencias/043/README.md) · Await local sem polling em logs. A observação de prontidão do Service Manager em memória compartilhada e os contratos internos do SystemServer seguem abertos.

[AET-132 · caminho de abertura](132-caminho-run.md) · Medir sessões públicas separadas do laboratório. Manter a prova de autorização, revogação e limpeza por consumidor ao adiar serviços e reutilizar artefatos.

**Dependências** — M06 integrado, AET-043 gráfica, mapa inicial da AET-116 e casos da AET-118.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — SystemServer prepara ramos sem consumidor demonstrado. Classificar cada marcador, dependência interna e barreira de identidade. Comparar serviço Java, biblioteca isolada e adaptador do host. Implementar prontidão por operação e aquisição recursiva pelos donos existentes.

**Aceite e reversão** — Entregar fichas de serviços, primeira utilização e custos antes e após a retirada. Testar compartilhamento, exclusividade, grupos, cancelamento, revogação, DE e CE, reset e reativação. Reverter a dependência individual preservando autenticação, erros e notificações legítimas. Aplicar os controles comuns de segurança, lote e evidência do plano.

[ADR 073](../docs/decisions/decisoes.md#adr-073--execução-por-aplicativo) · Trocar cada espera global por uma condição comprovada do consumidor. Preservar estados Android exigidos pela operação, inclusive DE, CE e revogação.

[ADR 072](../docs/decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · Consolidar após M06 em paralelo com AET-119. Medir o controle upstream desde o primeiro frame.

**[Abertura direta](evidencias/130-lab/README.md#perfil-direto)** · A oferta e o primeiro despacho Binder distinguem publicação e uso entre processos. O consumidor de armazenamento resolve localmente a fábrica no ensaio sem player. Faltam dependências internas Java, cancelamento de aquisição e reativação compartilhada com dois APKs.

**Prioridade vigente pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha).** Preservar a baseline e corrigir regressões agora. Executar a segunda campanha da [AET-130](130-consolidacao-qgk.md) após M06 e antes de M07.


**Estado** — Revisão arquitetural registrada em 15 dez. 2026. Implementação estrutural antecipada no recorte M00–M05, conforme o [ADR 031](../docs/decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor).


**Origem** — Pedidos do mantenedor em 11 dez. 2026, o segundo com o modelo de subgates, as políticas e as medições: os serviços da sessão devem seguir o ciclo Gate In → Couple → Execute → Gate Out, divididos em submódulos acoplados só quando disponíveis e necessários, para manter ativos apenas os componentes essenciais.

Na consolidação, usar os [controles de HOME e WindowManager](../docs/research/home-window-manager.md) validados pela AET-119 como referência. Associar cada janela, canal e buffer a um consumidor e a uma geração. Medir a saída do último consumidor e separar a vida da Activity do tempo que seu processo permanece em cache.

**[Campanha hospedada de 15 dez.](evidencias/119-ab.md)** No perfil sem coletor, media.metrics.enabled=0 retirou duas esperas de cerca de cinco segundos sem simular publicação. Medir separadamente o coletor real quando existir. A otimização estrutural continua após M06 e antes de M07. 15 s não é orçamento final.

## Sequência de trabalho

O [levantamento pré-M06](evidencias/030-qgk.md) pertence à AET-030 e à AET-031. A referência inclui o controle com manutenção. O ciclo estrutural começa após a linha de base da AET-043. Definir primeiro consumidor, dependências obrigatórias, prontidão, revogação e último consumidor por serviço. Medir inicializações independentes em paralelo, infraestrutura compartilhada e descarte com primitivas nativas do macOS. Encaminhar hipóteses de cache à AET-044 e de outras substituições à AET-129 sem exigir o resultado dessas tarefas para concluir a AET-125.

## Situação atual

O [QGK](../docs/architecture/qgk.md) aparece hoje como posse, RAII e composição explícita, conforme o [ADR 008](../docs/decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição). A ativação granular ainda é parcial. `installd`, `lmkd` e HAL de bateria são processos próprios, iniciados juntos no começo da sessão e mantidos até o fim. Os submódulos são divisões do código-fonte e sobem com o serviço.

O ADR 008 prevê revisão quando existir o primeiro serviço com ciclo de vida próprio. Essa condição já foi atingida.

### Acoplamentos observados no M05 em b3b9936

- O [supervisor](../src/core/app/supervisor.rs) controla um filho por execução. Na [prova do domínio](../tests/differential/binder-domain.py), o escopo de limpeza de `exercise_readiness` vincula a pilha ao fim da prova. Separar o término de um cliente da posse da sessão antes de admitir dois apps.
- O [domínio Binder](../src/subsystems/android/binder/members.rs) já atende vários processos autenticados. A [política](../src/subsystems/android/binder/policy.rs) e os canais da prova conhecem papéis específicos. Dois clientes de manutenção não demonstram admissão de apps arbitrários. Verificar ingresso tardio e morte individual sem conceder o papel do SystemServer.
- A [cena](../src/subsystems/android/display/scene.rs) verifica o proprietário e o ADR 023 reserva o display ao SystemServer. Preservar esse dono comum. Testar referências por execução inclusive após reutilização de PID. Revogar uma janela não pode retirar o display dos demais clientes.
- O [volume](../src/subsystems/linux/descriptors/volume.rs) atende o SystemServer com identidade específica. O [armazenamento de integridade](../src/subsystems/linux/verity/store.rs) exige exclusividade. Manter um dono por ambiente, validar concessões privadas por app e impedir duas ativações concorrentes de abrirem o mesmo estado para escrita.
- A [AET-030](030-inicializacao-sessao.md#provisionamento-e-reabertura-do-ambiente-art) demonstrou ativação, saída e reativação do artd e reabertura preservando `packages.list`. A prova de ExtShared cobre VDEX, sem AOT. A segunda execução sem artd também ocorre sem artefatos provisionados. Medir seleção efetiva pelo ART e registrar separadamente os sete erros no dalvik-cache.

## Medição inicial

Boot da sessão até a instalação dos provedores, em 11 dez. 2026. Uma execução, com amostras de `ps` separadas por 42 s. O RSS não inclui a memória comprimida pelo macOS.

| Processo | RSS na última amostra | CPU em 42 s |
| --- | ---: | ---: |
| SystemServer (ART e serviços Java) | 44 MB, com pico de 127 MB | 6,19 s |
| Autoridade Binder | 5,0 MB | 0,91 s |
| `servicemanager` original | 6,7 MB | 0,78 s |
| HAL de bateria em Rust | 4,8 MB | 0,15 s |
| `installd` em Rust | 4,2 MB | 0,13 s |
| `lmkd` em Rust | 4,2 MB | 0,01 s |

Os três serviços em Rust somam 13 MB. O `lmkd` dorme até um evento e quase não usa CPU. `installd` e HAL de bateria perguntam à fila Binder de novo a cada 5 ms, mesmo sem trabalho ([parcel.rs](../src/subsystems/android/binder/parcel.rs)). Os números do SystemServer, da autoridade e do `servicemanager` estão inflados: nesse boot, o SystemServer repetia um registro de erro à espera do DropBox.

Duas hipóteses saem daí, ainda sem prova: trocar essa consulta por espera de evento elimina a maior parte da CPU ociosa dos serviços pequenos, e o maior ganho de memória está nos serviços Java que o app não usa.

## Modelo

Aplicar [Gate IN → Await → Couple → Execute → Gate OUT → Free](../docs/architecture/qgk.md#aquisição-assíncrona-no-aether) em cinco escopos. O consumidor de um serviço pode ser outro serviço. Cada dependência tem dono, condição de prontidão e política de retenção próprias. Um serviço pode continuar disponível com subgates desacoplados.

### Auditoria por nível

A auditoria e a implementação seguem juntas na [AET-130](130-consolidacao-qgk.md#aplicação-por-dono). Aplicar as [operações por demanda e por geração](../docs/architecture/qgk.md#operações-por-demanda-e-por-geração) também ao Core e ao consumidor individual. Para cada nível distinguir titular, trabalho em voo e geração. Registrar como a espera termina, quem pode cancelar e qual recurso permanece após saída. Justificar operações dispensáveis conforme o código.

A comparação usa a implementação de cb33789. **Existe** identifica comportamento local inspecionado ou exercitado no limite citado. **Parcial** indica uma garantia mais estreita. **Pendente** registra o que ainda exige implementação ou prova. Nenhuma linha declara suporte a múltiplos APKs simultâneos.

| Escopo | Existe | Parcial | Pendente |
|---|---|---|---|
| Ambiente | [Domínio Binder](../src/subsystems/android/binder/domain.rs) autentica o gerente, exige looper ativo e endpoint atual para publicar prontidão. revoke retira a propriedade e solta a posse. | [Supervisor de prova](../tests/differential/binder-domain.py) coordena processos e recolhe a sessão. Prontidão Binder, DE, CE e autorização por chave diferem conforme [ADR 067](../docs/research/identidade-ambiente.md). | Posse de ambiente na composição Rust, preparação única por geração, consumidores concorrentes independentes e retirada sem reuso de credenciais. |
| Serviço | supervise_artd recebe demanda, cria geração e recolhe o filho. Dois clientes de manutenção acionaram uma instância, com nova ativação posterior. | O aceite do processo antecede a resposta do serviço. A saída depende da observação de clientes pelo mecanismo upstream. Outros acompanhantes são antecipados. | Medir pedido → publicação → resposta. Expirar um solicitante sem cancelar os outros, tratar falha de inicialização e reinício sem repetição de efeitos. |
| Submódulo | [Resolver de netd](../src/subsystems/android/netd/resolver.rs) tem nó, publicação, despacho e retirada da última referência próprios. A remoção preserva ouvintes de INetd. [Keystore](../src/subsystems/android/keystore/mod.rs) retira a operação pelo nó. | A opção dns determina publicação no início. Liberação separada não prova inicialização tardia. Uma operação do protetor tem limites específicos. | Acionar um submódulo real por necessidade, liberá-lo e reativá-lo sem reiniciar o pai. Provar dependência compartilhada entre dois submódulos. DexOpt recusado por installd não vale como exemplo funcional. |
| Recurso | [VSync](../src/subsystems/android/display/vsync.rs) limita conexões, permite pedido único e devolve a vaga em Drop. BitTubeSender fecha a escrita mesmo com duplicação. [SurfaceFlinger](../src/subsystems/android/display/surface_flinger.rs) retira canal, foco e camada. | Testes de conexão e sessão cobrem um recorte. WindowFocus valida o alvo e consome a confirmação uma vez. | Validar gerações de janela, sessão e display na AET-119, depois retenção independente de buffers, fences, conexão e observador. Medir custo e vazamentos. |
| Contexto do aplicativo | A shell consulta AMS e PMS, o supervisor autoriza o processo e registra sete eventos. O alocador nasce após autorização da HOME com janela. | Future e notificação de boot coexistem com polling e prazo. A Activity chega a destroy antes da retirada da sessão. Em cache, o processo pode sobreviver. | Distinguir posse por aplicativo, janela e tarefa em segundo plano, inclusive fechamento parcial e cancelamento enquanto outro aplicativo usa a mesma infraestrutura. |

O quadro abaixo classifica a abrangência de cada etapa no exemplo da linha. Local significa que existe prova específica no escopo indicado. Parcial indica evidência de uma parte da etapa. Pendente exige a prova descrita acima. Um resultado local não se propaga para o nível superior.

| Exemplo | Gate IN | Await | Couple | Execute | Gate OUT | Free |
|---|---|---|---|---|---|---|
| Ambiente com vários clientes | Parcial | Parcial | Pendente | Parcial | Pendente | Parcial |
| Serviço artd de manutenção | Local | Parcial | Parcial | Local | Parcial | Local |
| Submódulo Resolver de netd | Parcial | Pendente | Parcial | Local | Parcial | Local |
| Recurso BitTube de VSync | Local | Parcial | Local | Local | Local | Local |
| Contexto do Probe | Local | Parcial | Parcial | Local | Parcial | Parcial |

### Assincronia e dependências

Em [54775d19](evidencias/030-activation-54775d19.jsonl), session.ui.released antecede os dois pedidos de manutenção. Os eventos de início dos clientes estão separados por 1,277 ms e antecedem worker.artd-1.started. A reativação cria artd-2. O [verificador](../tests/differential/activity-shutdown.py) confirmou 49 processos recolhidos, cinco recusas e seis revogações, sem SIGKILL. Isso mostra sobreposição das demandas e vida independente da UI. Não mede o instante de prontidão de cada cliente nem prova cancelamento individual.

Em [834ef9cf](evidencias/030-identidade.tsv), há 437 ms da fase 1000 ao estado desbloqueado. O aviso de Zygote é anterior à fase. Await deve reconsultar a autoridade correta após a notificação. Em [7aa850ca](evidencias/119-ab.md#repetição-com-falha-antes-da-home), JobScheduler aguardou o latch de JobStore depois da morte de android.io. Falha da dependência precisa alcançar os aguardantes com erro observável. Um prazo limita o pedido, não autoriza sinalizar sucesso.

**Primeiro experimento depois da baseline da AET-043.** Usar o serviço de manutenção já observado e dois consumidores autorizados no mesmo ambiente. Separar a validação do artefato imutável da aquisição do serviço quando nenhuma das duas altera o estado da outra. Comparar execução serial e concorrente. Só acoplar o cliente após ambas. Manter a publicação Binder, as permissões, o contrato Android e a ordem de efeitos. Para um subgate, avaliar o resolvedor apenas se a descoberta exigida pelos clientes continuar válida. Se a publicação for obrigatória, preservar a interface e medir a preparação interna separadamente.

| Ordem dos eventos a testar | Resultado exigido |
|---|---|
| A inicia, B entra, A cancela antes de pronto | Uma preparação compatível, somente B adquire uso. A não recebe callback utilizável. |
| A e B cancelam, conclusão tardia chega | Nenhuma publicação órfã. Desfazer aquisições próprias em ordem inversa, liberar exatamente uma vez. |
| Dois ramos independentes, um falha | Não expor o pai parcial. Preservar o ramo ainda usado por outro consumidor. Propagar causa e falha de limpeza. |
| B entra durante retenção ou depois de iniciada revogação | Durante retenção íntegra revalidar direitos. Durante revogação aguardar o fim e usar nova geração. |
| A encerra em Execute, B mantém uso | Drenar ou cancelar conforme contrato, impedir novo uso por A e preservar B. Testar callback reentrante e morte do consumidor. |
| Última janela fecha, trabalho legítimo persiste | Reter somente dependências do trabalho. Após a conclusão verificar FD, thread, canal, GPU, memória e wakeups contra a baseline. |

Usar barreiras controladas no teste em vez de inferir concorrência por sleeps. Registrar marcas monotônicas por demanda, geração, consumidor e dependência, sem registrar segredos. Distinguir espera em fila, preparação compartilhada, tempo até cada Couple, execução, saída individual, intervalo retido e confirmação de Free. Contar CPU do preparador uma vez, mesmo que dois clientes aguardem. Repetir sem contadores opcionais. Não alterar APK, interfaces AIDL, ABI JNI ou inserir passagem por um roteador em cada chamada.

### Revisão do ADR 008

Há consumidores concretos e fronteiras de teste diferentes, mas as condições de liberação variam por contrato. Reusar a composição local, referências tipadas, notificações e donos RAII existentes. Ainda falta demonstrar duplicação semântica e benefício de uma abstração comum. Não criar executor, gerenciador central, registro ou linguagem de comandos. O [ADR 031](../docs/decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor) documenta a revisão. Testes locais com keystore em run-20261215-114951.q1ON6Bne, 288 aprovados. Reanálise do traço em run-20261215-115025.aUVibRWr. A baseline M00 passou em run-20261215-115224.pdTPR6M9. Nenhum benchmark de vários APKs foi executado nesta revisão.

### Três estados diferentes

- **Compilado.** O código está no binário. Páginas nunca usadas podem nem chegar à RAM.
- **Inicializado.** A capacidade criou estado: threads, descritores, tabelas, observadores.
- **Residente.** A memória que ocupa RAM de fato naquele momento.

O alvo são os dois últimos. Carregamento dinâmico só entra se a composição estática com aquisição sob demanda não resolver, o que mantém o [ADR 002](../docs/decisions/decisoes.md#adr-002--módulos-rust-e-núcleo-mínimo).

### Gate OUT, retenção e Free

Gate OUT encerra a posse do consumidor. Quando não há mais demanda ou trabalho legítimo, o dono aplica uma política explícita e mensurável. Free pode ocorrer imediatamente ou ao fim da retenção. As alternativas são

- **manter** disponível, para o próximo uso ser imediato;
- **suspender**, guardando o estado e devolvendo o que for caro;
- **liberar** por completo.

Serviços essenciais podem ficar sempre ativos enquanto durar a demanda do ambiente. Nesse caso, sem trabalho, dormem à espera de um evento.

## Políticas a avaliar

- **Permanência.** Quanto tempo o dono retém recursos sem concessões de uso.
- **Reutilização.** Um novo pedido aproveita o que já está acoplado, sem repetir a preparação.
- **Suspensão por ociosidade.** Quando suspender, e o que se perde ou se guarda.
- **Pressão de memória.** Quais capacidades soltar primeiro, e em que ordem em relação aos apps que o `lmkd` encerra.
- **Dependências compartilhadas.** Uma capacidade usada por várias só sai depois da última, sem ciclos nem ordem implícita.

## Entrega

1. **Medir** a situação atual com as métricas abaixo.
2. **Dormir de verdade.** Espera por evento na fila Binder, sem consulta periódica.
3. **Gate IN.** Resolver, admitir e adquirir demanda. Avaliar LazyServiceRegistrar e servicemanager antes de adaptar.
4. **Await.** Preparar dependências independentes em paralelo quando demonstrado seguro e esperar prontidão, falha ou cancelamento.
5. **Couple.** Conceder referência explícita por consumidor e geração após validação.
6. **Execute.** Usar o contrato direto com as verificações próprias.
7. **Gate OUT.** Retirar apenas o consumidor que sai.
8. **Free.** Liberar recursos conforme dependências, operações e política de retenção.
9. **Serviços Java.** Levantar quais serviços do SystemServer podem ficar fora de uma sessão sem quebrar o contrato observado pelo app.

## Medições

Antes e depois de cada mudança, no mesmo Mac, com a sessão parada e com um app aberto:

| Métrica | O que responde |
| --- | --- |
| Footprint físico | Quanto o processo custa ao Mac, com a memória comprimida |
| Memória privada | Quanto seria devolvido se a capacidade saísse |
| CPU ociosa | Quanto gasta sem fazer nada |
| Threads | Quantas existem, e quantas são necessárias |
| Wakeups | Quantas vezes acorda por segundo sem trabalho |
| Latência do primeiro acesso | O preço de ligar sob demanda |
| Latência dos acessos seguintes | Se o ciclo pesa no uso normal |

As duas latências decidem junto com a memória: uma capacidade que economiza pouco e demora a voltar deve permanecer acoplada.

## Limites

- Enquanto houver processos sob sua proteção, `lmkd` precisa continuar vigiando a memória. Ele pode dormir, mas não sair.
- Um serviço encerrado não pode perder estado que o Android espera encontrar, nem parecer morto para quem observa sua morte.
- Nada de resposta fixa no lugar de um serviço ausente. Um serviço que não existe no aparelho deve aparecer como ausente pelos meios do próprio Android.
- O ciclo não é fronteira de segurança. As permissões continuam verificadas a cada chamada.
- Vale a pena só com ganho medido: reiniciar um serviço custa tempo e CPU.

## Critérios de conclusão

- [x] Auditar o estado das seis etapas nos cinco escopos e registrar o que permanece parcial.
- [ ] Executar os seis cenários de concorrência acima, inclusive negação por geração, sem bloqueio circular nem perda de notificação.
- [ ] Demonstrar por diferencial que o mesmo APK usa os contratos originais e que o caminho frequente não volta à resolução.

- [ ] Registrar as sete métricas antes e depois, no mesmo Mac e com o mesmo app.
- [ ] Comparar os cinco escopos de ativação e registrar qual foi escolhido para cada serviço, e por quê.
- [ ] Definir a política de Gate OUT, retenção e Free de cada capacidade, inclusive das que ficam sempre ativas.
- [ ] Nenhum serviço da sessão acordar periodicamente sem trabalho.
- [ ] Ao menos um Gate passar pelo ciclo completo duas vezes na mesma sessão, com diferencial do comportamento observado.
- [ ] Ao menos um submódulo ser acoplado e solto por demanda, com o serviço disponível o tempo todo e a liberação verificada.
- [ ] Ao menos uma dependência compartilhada por duas capacidades sair só depois da última.
- [x] Rever o [ADR 008](../docs/decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição) e os [critérios do QGK](../docs/architecture/qgk.md#18-critérios-para-introduzir-abstrações), com a decisão registrada.
- [ ] Verificar a [baseline do M00](../docs/engineering/baseline-m00.md).

### Retenção e ativação a comparar

| Política | Após a última posse | Evento que encerra retenção |
| --- | --- | --- |
| Econômica | Drenar e devolver imediatamente tudo que for dispensável. | Conclusão da limpeza. |
| Inteligente | Estimar por recurso a probabilidade de reutilização a partir dos intervalos observados e do custo medido de reativação. Registrar memória e energia retidas. | Pressão de memória, restrição de energia ou vencimento único quando a economia esperada deixar de justificar o custo. |
| Desempenho | Permitir um orçamento maior de memória e tempo para reduzir a latência, com teto explícito. | Prazo máximo, pressão ou revogação. |

Usar eventos de saída, morte Binder, cancelamento, conclusão, pressão e mudança de energia. Cancelar vencimentos obsoletos ao readquirir. Não consultar periodicamente se ainda há consumidores. Distinguir espera interna de serviço, trabalho agendado legítimo e retenção. Nenhuma política autoriza retenção pesada indefinida.

**Hipótese macOS.** Comparar a CLI que encerra a sessão com um LaunchAgent opcional por usuário. O [launchd da Apple](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html) pode manter um endpoint Mach ou socket e iniciar o processo quando chega um pedido. Avaliar [SMAppService](https://developer.apple.com/documentation/servicemanagement/smappservice) para registro em instalações empacotadas, inclusive recusa ou revogação pelo usuário. Evitar KeepAlive permanente, início no login e temporizadores de sondagem. Autenticar cada conexão antes de selecionar o ambiente. Testar duas chegadas durante a saída, falhas repetidas, logout e indisponibilidade do agente. Preservar CLI headless independente de login gráfico ou pacote .app. Verificar se até o supervisor pode sair. Zero processos próprios residentes é uma hipótese.

### Critérios adicionais do ambiente

- [ ] Exercitar 0 → 1 → 2 → N (N ≥ 3) → 1 → 0 apps. Correlacionar PIDs e instâncias de SystemServer, PackageManager, ActivityManager, domínio Binder e compositor. Exigir uma única composição comum por ambiente mesmo com primeira abertura concorrente.
- [ ] Com APKs iguais e diferentes, verificar processos, identidades, permissões, memória, classloaders e dados privados. Repetir em dois ambientes com UID numérico coincidente. Negar acessos cruzados a arquivos, IPC, entrada e cena, inclusive referências antigas após reativação.
- [ ] Fechar, cancelar e provocar falha em um cliente enquanto o outro segue executando operações verificáveis. Injetar falha na ativação e nova demanda durante Cooling. Conferir limpeza parcial, ausência de dupla publicação, perdas e vazamentos.
- [ ] Fechar a última janela com tarefa legítima em curso. Verificar progresso, conclusão e cancelamento em provas distintas. Conferir que só as dependências necessárias permanecem e que o último término libera a sessão.
- [ ] Em Dormant verificar saída de SystemServer, ART, compositor e auxiliares pesados, liberação de descritores, buffers, recursos GPU e asserções de energia. Medir todos os processos próprios juntos. Metas ainda sem prova de footprint físico total ≤ 16 MiB, CPU indistinguível do repouso dentro da resolução registrada e zero wakeups periódicos dispensáveis.
- [ ] Comparar as três políticas, saída completa e ativação via launchd com mesma carga e estado inicial. Declarar máquina, alimentação, pressão, janelas de observação, repetições e limites antes da coleta. Separar Cooling e Dormant. Registrar as sete métricas, energia, tempo até liberação e latências p50/p95 do pedido até prontidão e primeiro frame. Comparar abertura fria, reutilização e reativação, inclusive custo de ativar o agente.
- [ ] Reabrir duas vezes o mesmo ambiente sem reprovisionar. Comparar dados, configurações, pacotes, permissões e decisões reais de validação do ART sobre VDEX e OAT. Alterar uma entrada relevante e comprovar invalidação e recompilação apenas quando exigidas, preservando os filtros.
- [ ] Repetir os diferenciais funcionais e negativos de segurança do M05 e M06, incluindo AET-039, e registrar regressões, resultados ausentes e limites da prova por política.

### Caminho crítico de abertura do APK

A otimização estrutural restante sucede M06. Preservar desde o M05 os logs brutos, falhas e relógios da [primeira Activity](../docs/engineering/primeira-activity.md). Os cerca de 15 segundos observados em StartServices medem uma fase interna. Não constituem meta, limite de aceitação ou tempo de abertura do APK.

- [ ] Separar provisionamento, instalação ou atualização, partida a frio de ambiente provisionado, reativação, reabertura com serviços ativos e retorno ao processo vivo. Registrar estado inicial de caches, artefatos ART, processos e dados persistentes.
- [ ] Correlacionar o pedido externo com admissão, resolução, criação do processo, attach, bind, primeira execução da Application, onCreate, resume e primeiro frame real no M06. Identificar o caminho crítico por dependências e esperas sem somar tempos sobrepostos. Marcar eventos ausentes e separar falhas das amostras completas.
- [ ] Medir por etapa latência monotônica, CPU, footprint físico, pico de memória, wakeups e I/O de todos os participantes. Registrar resolução, custo de instrumentação, relógio e condições do host. Distinguir tempo de trabalho de espera por Binder, locks, polling, timers, disco ou carregamento de classes e bibliotecas.
- [ ] Demonstrar quais serviços cada APK exige. Avaliar ativação sob demanda e paralelismo somente entre inicializações independentes. Priorizar primitivas macOS, infraestrutura compartilhada, caches e artefatos persistentes validados. Medir leituras e carregamentos redundantes antes e depois de cada alteração.
- [ ] Comparar com o mesmo APK, entradas e contratos upstream. Preservar autorização, integridade, isolamento, invalidação, ordem dos callbacks e M00. Medir também a liberação após o último consumidor, inclusive quando o último trabalho legítimo termina depois da janela.

**Prioridade confirmada em 14 dez. 2026.** Minimizar o tempo do pedido até a primeira execução observável do APK, sem meta fixa de 15 s. Para cada serviço iniciado, demonstrar a dependência que o exige ou medir o efeito de omiti-lo quando o contrato permitir. No encerramento do último app, discriminar recursos liberados espontaneamente, retidos por trabalho legítimo e retirados à força. A coleta [por processo](../tests/differential/README.md#observação-de-abertura-no-m05) começou no M05. A [reabertura 840b7276](../docs/engineering/primeira-activity.md#medições-antes-da-primeira-execução) é uma falha de HOME, excluída dos percentis de abertura.

Em [e1e8bfa7](evidencias/030-activation-e1e8bfa7.jsonl), o pedido da shell veio 20.248 ms depois da criação do SystemServer. A partir da criação do cliente, o supervisor observou a criação da HOME em 2.010 ms, a confirmação de boot em 44.606 ms e a criação do processo do APK em 45.673 ms. Durante os 3.665 ms observados desse processo, a diferença de CPU foi 1.493 ms e os contadores de wakeups não avançaram. A última amostra marcou 170.985.584 bytes de footprint e 152.305.664 residentes. Treze dos 37 processos observados receberam pedido de término forçado. A sessão falhou durante o vínculo com o sistema e fica fora dos percentis de primeira execução.

**Espera e repetição em dfaec12d.** StartServices levou 20.227 ms e incluiu 11.316 ms de StartAudioService. O log do servidor registrou 29 tentativas de reinicialização de volume por limites inválidos e 71 avisos de storaged ausente. O serviço de áudio recusou 682 chamadas ao método 19 e 29 ao método 23 da política. A shell observou o desbloqueio em 43 consultas ao longo de 41.949 ms, intervalo que inclui BOOT TIMEOUT. Os registros se sobrepõem. A contribuição causal de cada espera requer nova medição com as dependências funcionais. [Execução](evidencias/030-binder-system-server.tsv)

**Primeira Application observada.** Em [cdf78f74](evidencias/030-activation-cdf78f74.jsonl), o supervisor iniciou o SystemServer 28.714 ms antes da shell. A partir da shell observou a HOME em 6.429 ms, a confirmação de boot em 57.760 ms, o processo do aplicativo em 58.951 ms e a primeira mensagem de Application em 65.944 ms. O registro é uma observação do log com sondagem nominal de 25 ms. Não mede a instrução exata, abertura a frio ponta a ponta ou uma sessão bem-sucedida. A shell, a criação do processo e a leitura do evento foram observadas por threads distintas.

**Primeira medição até resume.** Na [reabertura e55ddd43](evidencias/030-activation-e55ddd43.jsonl), a criação do SystemServer precedeu a shell em 20.989 ms. Depois da criação da shell, o supervisor observou a confirmação de boot em 44.631 ms, a criação do processo do APK em 45.829 ms, Application em 47.991 ms e resume em 48.134 ms. Doze dos 38 processos receberam pedido de término forçado. O PID do APK encerrou por sinal antes da coleta final. Usar os contadores nos eventos intermediários e preservar como indisponível o total desse processo. A amostra reprovou e fica fora dos percentis de sucesso.

O [relatório](../tests/differential/activation-report.py) aceita `--activity` para medir os intervalos entre a criação do processo e as observações de cada callback. Em e55ddd43, o primeiro intervalo levou 2.162,46 ms, com 1.915,90 ms de CPU, 119 pageins, cinco wakeups por interrupção e zero por ociosidade. Na observação de Application havia 177.293.472 bytes de footprint e 259.309.568 residentes. A amostra de resume marcou 179.751.096 e 261.931.008 bytes respectivamente. As medidas de memória são instantâneas. O tempo anterior ao início do processo é compartilhado com o boot e requer instrumentação separada.

**Primeiro ciclo completo, sessão ainda reprovada.** No [traço 4dce97d4](evidencias/030-activation-4dce97d4.jsonl), o SystemServer nasceu 16.087 ms antes da shell. O supervisor observou a HOME em 4.780 ms, o boot em 45.984 ms, o processo do APK em 46.535 ms, a Application em 47.809 ms e destroy em 48.066 ms, todos a partir da criação da shell. O pedido da shell inclui a abertura da HOME e a espera de desbloqueio. O intervalo entre o nascimento do processo do APK e a observação de Application foi de 1.274 ms. A sessão reabriu uma instalação persistente. Os 12 pedidos de término forçado em 45 processos e as recusas dos serviços impedem usar essa amostra como referência de encerramento normal ou como meta de desempenho.

**Encerramento supervisionado.** Em [54775d19](evidencias/030-activation-54775d19.jsonl), da criação da shell até a observação de Application decorreram 49.183 ms. A criação do processo ocorreu aos 47.850 ms. A interface foi liberada 29 ms após o pedido de parada. A retirada de prontidão foi registrada 18.173 ms após o pedido, incluindo manutenção sintética, duas gerações de artd e controles de revogação. Os 49 processos terminaram sem SIGKILL. Na AET-125, medir separadamente o instante em que o último aplicativo fecha, a retirada de cada recurso e o custo da instrumentação. O supervisor atual pede a parada explicitamente. A sessão reprovou e permanece fora dos percentis de sucesso.

**Esperas e repetição em serviços.** Em af9129ad a biblioteca de mídia carregou às 04h50min25,994 no relógio do servidor e a consulta de media.player retornou sem serviço às 04h50min31,088. Os 5.094 ms transcorreram em outra thread. Medir a dependência antes de atribuir a espera ao caminho crítico. Em bb0dbb9e houve 24 recusas de limites de volume. Na [sessão efe5940a](evidencias/030-activation-efe5940a.jsonl) a inicialização passou nas cinco consultas de pares de limites, sem o aviso de repetição. Ainda ocorreu BOOT TIMEOUT. A correção de contrato não mede ganho de latência. [Evidência](evidencias/030-binder-system-server.tsv)

### Linha do tempo do pedido de teste

Na [reabertura 54c71b8c](evidencias/030-activation-54c71b8c.jsonl) a instalação já existia e o ambiente foi iniciado de novo. O relógio monotônico do supervisor usa launch.prepare como origem, quando o cliente de teste começa a ser preparado. A solicitação externa de um usuário ainda não está instrumentada. [Reprodução](../tests/differential/README.md#linha-do-tempo-da-reabertura)

| Observação | Tempo relativo |
| --- | ---: |
| Preparação da sessão | −19.847 ms |
| Criação do SystemServer | −16.142 ms |
| Preparação do cliente | 0 ms |
| Criação da shell | 7 ms |
| Criação da HOME | 1.711 ms |
| Confirmação do boot | 43.105 ms |
| Autorização do APK | 44.046 ms |
| Criação do processo do APK | 44.079 ms |
| Primeira mensagem de Application | 45.580 ms |
| Destruição da Activity | 45.871 ms |
| Pedido de parada | 45.885 ms |
| Liberação da interface | 45.923 ms |
| Retirada da prontidão | 56.953 ms |

A [shell](evidencias/030-services-54c71b8c.log) fez 41 consultas em 40.507 ms até observar o desbloqueio. A espera se sobrepõe ao timeout do WindowManager. Do nascimento do processo até a primeira mensagem houve 1.501 ms de relógio, 1.090 ms de CPU, 79 pageins, dois wakeups de interrupção e zero de ociosidade. Na observação havia 219.498.704 bytes de footprint e 295.747.584 residentes. A primeira mensagem é um limite superior para a entrada no código do APK. O teste continua reprovado no áudio. Essas medições preservam o diagnóstico anterior à otimização.

[Prova de exclusividade e cancelamento](130-consolidacao-qgk.md#binder--substituição-do-contexto-e-cancelamento). O contexto do domínio exige nova autorização após retirada. Cancelar a demanda pelo próximo item deixa um par de descritores compartilhado até evento ou encerramento.

[Produto sem papel de parede](evidencias/130-wallpaper.md) · A declaração do serviço sem provedor mantinha o WMS à espera de desenho. Remover essa dependência no produto headless preservou os sete eventos nas aberturas observadas. A elegibilidade do APK ainda depende da transição legítima do usuário. Nenhuma inferência de acesso CE a partir do display.

## Áudio após M06 e antes de M07

- [ ] Comparar o [perfil da AET-056](056-audio-dispositivos.md) com ativação no primeiro consumidor de cada contrato. Separar registro, primeiro despacho, configuração por stream e aplicação por dispositivo. Medir o custo do worker e testar a remoção de configurações globais sem consumidor. Manter o controle de 35 e 47 negativas por perfil, autorização, consultas, falhas e reativação. Justificar qualquer mudança de sequência pelo diferencial Android. O backend físico continua condicional.

## Gráficos após M06 e antes de M07

Usar o [Counter interativo](evidencias/033-counter-host.md) como referência CPU. O caminho observado usa Canvas em RGBX, um mapeamento de leitura e MTLBuffer por quadro, uma passagem de conversão no Metal e CAMetalLayer. O descritor atravessa IPC, sem vídeo. A capacidade de três buffers não indica a profundidade efetiva da fila em cada apresentação.

- [ ] Correlacionar por geração, consumidor e quadro os tempos de NSEvent, concessão de foco, InputDispatcher, execução do app, submissão, espera na fila, preparação do Metal, GPU e apresentação. Preservar domínios de relógio, medir overhead com coleta desligada e distinguir latência de throughput. Não atribuir um quadro ao clique só pela proximidade temporal.
- [ ] Comparar mapeamentos persistentes por alocação e geração com o caminho atual. Avaliar IOSurface, interoperabilidade HWUI/Skia, GLES/Vulkan e formatos nativos que dispensem conversão. Validar fences, pressão de memória, falha e revogação antes de reusar qualquer recurso. Não conceder escrita ao apresentador.
- [ ] Medir distribuição clique até apresentação, pacing a 60 e 120 Hz quando disponíveis, descartes, fila, CPU, GPU, memória e wakeups. Exercitar carga prolongada e múltiplos consumidores. Manter no M06 a prova funcional de ordem, isolamento, sincronização e encerramento.

## Frente de consulta do pacote gráfico

A abertura do APK instalado exige consultar o assinante, a Activity e o usuário pelo Binder do ambiente atual. O macOS não possui essa autoridade. Um resultado da instalação não garante o estado atual do componente. A preparação do cliente pode começar depois da publicação do PackageManager e do AMS, sem aguardar WMS ou StartServices. Manter um único cliente shell do pedido até a resposta. A falha do servidor durante a preparação deve recolher o cliente sem enviar comandos. A entrada pelo componente ainda depende da fase 600 real, do armazenamento, das verificações de identidade e do Core.

| Caso | Resultado exigido | Camada |
|---|---|---|
| PM seguido de SetSystemProcess, sem WMS | Liberar apenas a consulta | host_readiness_test |
| PM ausente, ordem invertida, término prematuro | Recusar preparação | host_readiness_test |
| Cliente encerrado com registro anterior e aviso de boot | Nenhum pedido ao servidor | host_readiness_test |
| Preparação duplicada, fora de ordem ou sem autorização | Rejeitar o rastro | graphics_profile_test |
| Reabertura do Counter instalado | Iniciar shell antes da barreira, conferir desbloqueio, UID, certificado, autorização e recibo, recolher todos os processos | v6-public |
| Instalação, perfis sem interface, reset, dois APKs e perda de foco | Preservar contratos originais | Consolidação M05 e M06, seguida de M00 |

Reverter o agendamento e o cliente DEX juntos. Recompilar o cliente com `sh tests/fixtures/framework-probe/build-direct.sh visual` antes da build do worker. O APK permanece intacto. A comparação deve separar início do cliente, fim dos serviços e pedido direto. O intervalo entre preparação e pedido agora pode conter trabalho concorrente.

Em 16/12/2026, os três grupos locais passaram em 55d35a3a96. [Counter 365d1b02d0](evidencias/043/public-preflight.jsonl) passou 2/2. Shell lançado 3130,569 ms antes de observar StartServices. Pedido 0,529 ms depois dessa observação. Quatro consultas até confirmar usuário desbloqueado, UID 10009, oito apresentações, um descarte e 17/17 processos recolhidos sem força. Primeira apresentação em 17015,436 ms desde session.prepare. Um ensaio com carga variável comprova a ordem e não estima ganho causal. O Android continua inicializando seus serviços. A antecipação do cliente aumenta o tempo de residência dele.

### Despacho por disponibilidade do armazenamento

Na reabertura gráfica, agendar a solicitação atrás de H_SYSTEM_READY quando o callback do StorageManagerService da fase 550 tiver retornado. A fila do serviço confirma a conexão viva com vold e o servidor confere a fase 600 na fila principal, identidade, firewall, tarefas e display. Só então acoplar o aviso de boot ao cliente. O cliente ainda precisa confirmar o desbloqueio e resolver novamente o componente. A conclusão de StartServices e o limite do watchdog passam a ser evidências conferidas depois da resposta, sem liberar capacidades. Manter o caminho serial nos demais perfis.

Matriz da segunda parte. Exercitar falta do evento de armazenamento, falha dos alarmes, exceção principal e ausência ou inversão dos registros finais. Exigir a ordem entre pedido, fila real, confirmação de idle, admissão do ambiente, armazenamento, autorização e início do APK. Omitir cada transição como controle negativo. Repetir apenas os grupos de prontidão e relógios e a reabertura pela CLI. Na consolidação, conferir os demais fluxos e a regressão de referência.

Os dois grupos de be35923c47 e os dois casos de [2aaec0a8a3](evidencias/043/public-storage-dispatch.jsonl) passaram. O servidor confirmou o armazenamento 38,426 ms depois do pedido e o idle 568,585 ms depois do pedido. Houve três consultas de usuário, desbloqueio real e resolução do UID 10009. O Android ainda passou pela fase 1000 antes do desbloqueio. O resultado permite agendar a solicitação sem aguardar StartServices. Não demonstra independência completa da inicialização do sistema nem do WMS.

### Produto gráfico sem provedor de câmera · ADR 077

O Core limita o candidato ao lançamento visual direto hospedado. A referência de laboratório e a instalação preservam o produto anterior. Investigar a eliminação do construtor, ServiceThread, receptores, registro Binder/local e callbacks do proxy pelo ramo de produto previsto no Android 15. Sem alterar grants, AppOps, recursos declarados ou fases.

Matriz antes da bateria

- Conferir SHA-256 e permissões do manifesto compilado dos quatro APKs. Rejeitar participantes ausentes, duplicados, HOME, SystemUI ou Activity Probe misturados ao consumidor. Manter o display obrigatório por enquanto.
- Reproduzir o inventário contra a revisão fixada, distinguir thread, callback, geração de oferta, primeira chamada direta e chamada de infraestrutura. Recusar correlação ambígua.
- Comparar Counter público instrumentado com 052897132e. Exigir traço positivo de WMS e Binder, ausência do proxy, mesma admissão, prontidão, foco, apresentação e encerramento supervisionado. Separar custo removido de variação da sessão.
- Na consolidação repetir demais interfaces, pares, perfis sem janela, M00, M05 e M06. Uma nova fixture ou provedor exige nova revisão de produto.

O lote local 402e343f70 comprovou dois grupos. O caso de inventário só foi confirmado em 9f5dfc4c98 e o teste Rust de conflitos passou. SHA-256 dos quatro APKs conforme signed.lock e nenhuma permissão declarada segundo aapt2 36.1.0. O lote 9a5726554d recusou config_prop genérico. Corrigida a projeção privada de camera_config_prop com tipo exato e leitura verificada pela política. [aea6ccd072](evidencias/125/counter-aea6ccd072.jsonl) passou 2/2. [Inventário](evidencias/125/README.md) e revisão de dependências ainda em curso.

### Desbloqueio por consumidor gráfico

Antes do lote. Inscrever um receptor no contexto de sistema antes de solicitar idle e retirá-lo ao receber ACTION_USER_UNLOCKED do usuário 0. A entrega acorda o cliente privado. Consultar uma vez FLAG_AND_UNLOCKED e resolver novamente o componente. Falhar se a concessão já foi perdida. A confirmação do Zygote continua necessária ao controle de ciclo, sem acordar o consumidor visual. Manter o perfil de controle sem janela.

Matriz. Verificar hashes DEX, ausência, duplicação e inversão da notificação, sinais incompletos e perda do worker. Reabrir o mesmo Counter público, exigir uma única consulta após aviso, resolução pelo PackageManager, armazenamento, autorização, foco, apresentação e retirada. Conservar a leitura de traços anteriores. Incluir provisionamento, revogação, pares e os demais APKs na consolidação.

O lote 66194eff01 passou 2/2 e [8fda72748c](evidencias/125/counter-8fda72748c.jsonl) passou 2/2. Na mesma instalação do Counter a consulta após a espera passou de três para uma. O aviso de [UserController](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/am/UserController.java#785) segue a transição real. O cliente confirmou UID 10009 e o supervisor recolheu 17/17. A duração até Metal variou de 13,755 para 13,780 s. Nenhum ganho de latência demonstrado.

O [inventário](evidencias/125/inventory-8fda72748c.jsonl) e managed.stderr mostram limites independentes. Keystore2 atende o perfil de chaves de LockSettings, mas falta android.security.authorization para onDeviceUnlocked. O perfil VPN legado não possui ILegacyKeystore e o volume externo não possui ExternalStorageService. Manter essas lacunas fora das capacidades declaradas. Não publicar sucesso de autenticação, VPN ou armazenamento externo sem os contratos correspondentes. Não substituir a falha por um serviço vazio.

### Despacho do Core separado da retirada de boot

Matriz antes da execução. Distinguir usuário disponível, resolução de componente, despacho autorizado a AMS e admissão do processo. Recusar geração ou seletor errados, arquivo retirado, UID ou componente divergente, EOF e resposta de controle incorreta. Aceitar a ordem da autorização gráfica sem depender do momento da retirada de boot. Exigir retirada e persistência no fechamento. Preservar a exigência anterior nos perfis de controle. Repetir apenas atividade Rust, sessão, CLI, análise da linha do tempo e Counter instalado.

[da3e217c64](evidencias/125/counter-da3e217c64.jsonl) passou 2/2, fc60801b10 passou 3/3 e a atividade Rust passou 9/9. Desde a criação do servidor, o receptor observou o desbloqueio em 9.219,485 ms, o Core autorizou o despacho em 9.861,051 ms e o ambiente foi admitido em 10.033,450 ms. Até Metal foram 14.593,225 ms desde session.prepare. A posição da retirada de boot foi variada somente em traços isolados. O servidor ainda atravessou a fase 1000. A observação do cliente ainda usa a saída privada do processo. Não extrapolar para autenticação de terceiros ou boot independente.

### Descoberta de PM e AMS pelo consumidor

Candidato na reabertura hospedada. Usar a implementação Android de ServiceManager.waitForService já presente no pool Binder do cliente. Conferir descritores e reter os proxies na pilha da operação até o retorno. O perfil LAB conserva a barreira anterior. A ausência ou morte do cliente não pode liberar a próxima etapa.

Matriz. Compilar DEX e verificar hashes. Exercitar ausência, mistura de caminhos, sinal parcial, morte, duplicação e ordem. Reabrir Counter exigindo resolução, autorização, controle CE, foco e encerramento. Comparar o período de retenção do cliente, as chamadas e o caminho até Metal. Avaliar eventuais retries e interferência sobre o servidor antes de adotar.

[0565f88418](evidencias/125/counter-0565f88418.jsonl) passou 2/2 com sete avisos de espera de um segundo por package, cliente iniciado logo após o servidor, 31,801 s até Metal. Não adotar a ativação imediata. Novo recorte por oferta do mesmo produtor no domínio da sessão. Testar ordem inversa, pid divergente, ausência de oferta, repetição, EOF, cancelamento, prazo e correlação do cliente com os dois serviços reais. Manter a coleta opcional independente do agendamento.

### Catálogo local do QuickCore · primeira entrega

Matriz antes da bateria. Verificar assinaturas com apksigner 36.1.0 e payloads originais dos quatro APKs, conferir pacote, versão e launcher via aapt2 e leitor Rust independente. Testar publicação e reabertura sem regravar, troca de volume, alteração do APK, registro adulterado, link, seleção errada e frame truncado. Resolver o Counter instalado pela CLI sem Android. Executar o mesmo Counter integrado, exigir os dois serviços Binder reais, ausência de polling antecipado, UID, assinatura, componente, despacho, foco e retirada. Comparar com e sem instrumentação quando possível. Testes sem alteração de instalações do usuário. A atualização para outra versão assinada e a remoção de uma instalação permanente continuam fora da paridade demonstrada.

Primeira bateria do catálogo. 13 testes Rust passaram com os APKs locais. 6ef42f8505 passou 3/3. O primeiro ensaio integrado f0c42aca80 acusou escopo incorreto de core_visual. Após correção, [90b8db4f54](evidencias/125/counter-90b8db4f54.jsonl) passou 2/2. Sem coleta, 180015.fnqDA1rk detectou inicialização tardia da política de áudio. Separar o cliente de pacotes da aquisição do áudio. 180112.C273hCzy passou sem coleta e [fa15593cac](evidencias/125/counter-fa15593cac.jsonl) passou 2/2 com coleta. A oferta de package e activity do mesmo produtor evitou as sete esperas do ensaio 0565f88418.

Hello temporário 180331.xOdhLuDX falhou após observar os quatro eventos gráficos, inclusive destroyed finishing. Em activity-68e058b5cbafa5f153ceb53* havia packages-backup.xml e reserva de 90760 bytes, sem principal. Não validar a sessão. Matriz de recuperação antes de repetir. Testar a retirada após drenagem de PM, recusa de confirmação ausente, reserva ou modo divergente, backup pendente e publicação concorrente. Repetir Hello completo e Counter já instalado, exigir inventário íntegro e descarte do temporário.

### Retirada da sessão e escrita do PackageManager

A falha 180331.xOdhLuDX interrompeu uma transação de packages.xml. Um inventário válido em um instante não elimina um WRITE_SETTINGS agendado para depois. O encerramento visual solicita ao handler do PM local que serialize o trecho de persistência de PackageManagerService.shutdown sob mLock, sem executar o desligamento inteiro do dispositivo. Só escreve quando a fila indica trabalho pendente. Libera o lock antes do recibo. Mantém verificação independente do selo, backup, reserva, modo e arquivos finais. O recibo não impede nova mutação posterior. O controle de integridade continua obrigatório.

O lote local 28cebb004e passou 4/4 e o Rust 180815.rowKxVpD passou 13/13. O primeiro adaptador falhou por carregador inadequado em 53724b44aa. Em 1cde4a3738 constatou-se que WRITE_SETTINGS não existe como campo refletível. O próprio classes2.dex de services.jar 3ba7e604… contém 13, 14 e 19 nas posições 002b, 0035 e 003f de shutdown, seguido de writeSettings(boolean) em 004b, conforme 181034.pMQd4ap8. Rever esses códigos quando mudar o DEX. No Counter 04ff16e064 passou 2/2 com gravação pendente, confirmação e encerramento.

Hello temporário 181117.5jv5TZIu passou, 73,15 s totais com instalação, três preparações do usuário, execução e retenção de 3 s. Houve pedidos reais de gravação nas quatro retiradas diretas. A sessão 067cd9dfb8989e5e455d59dd0ca21e79 recebeu o desbloqueio, observou pausa, parada e destruição, concluiu a escrita e não deixou o diretório temporário. O custo de estabilização do primeiro usuário continua pendente.

**21/12 · [Recuperação de escrita interrompida](evidencias/149/recuperacao-pm.md).** A releitura do manifesto do Counter preservado mostrou restrições backup-only; packages íntegro. Controle próprio histórico 1/1 recuperou ambos pares e sete eventos, 42 recolhidos/fatal0. Cache frio de abertura original implementado para estado autenticado e codePath fixado; exemplar arquivado 1/1 read-only, 8/6 testes. `check_replicas` permanece critério de pares; visual e M00 pendentes.

### Uma verificação de assinatura por instalação visual

O Hello de 181117.5jv5TZIu executou quatro verificações completas do mesmo APK via apksigner, uma no ingresso e três na preparação sem worker. Mover as preparações hospedadas para o registro de código instalado verificado pelo Core. Nenhum canal de admissão ou geração nessa fase. Manter apksigner e a comparação ZIP no ingresso e controle LAB. Matriz antes da execução. Negar sem base.apk, com digest alterado, registro curto, tupla alheia ou byte adicional. Verificar CLI Hello temporária completa, identidade, desbloqueio, encerramento e número de verificações independentes. Confirmar M00 no fechamento do recorte.

Resultado 181723.nHp1OCzc. Hello temporário passou, 72,09 s com retenção de 3 s, uma instalação, três preparações e uma execução. Houve uma ocorrência do aviso de carregamento do apksigner.jar em lugar das quatro de 181117.5jv5TZIu, coerente com o caminho executado. A diferença de tempo não demonstra melhora sustentada. A observação do arquivo ABX em 181804.etpPVGP8 encontrou alterações somente de id e preserve_in_restore em default_device_input_method e input_methods_subtype_history durante uma transição de 72 registros. SettingsState.java, linhas 2018–2061 da referência local, atribui novo id quando muda a preservação e exclui valores nulos da exceção de reinicialização pelo sistema. Não ignorar essas alterações. A estabilização completa permanece exigida. O primeiro observador 181752.LGHqe3Te falhou antes da amostragem.

181703.9ZRUaOhg e 181708.M7AbOMPE passaram no Rust e nos quatro casos locais. 181840.1h8KYiBa confirmou por SDK as quatro tuplas de certificado e conteúdo e a recusa de substituição. M00 passou em 181841.RuUfvMlE.

### Preparação do inventário de entrada sem reiniciar o ambiente

Matriz antes da bateria. Comparar Hello temporário com 181723.nHp1OCzc. Somente na preparação hospedada sem seleção anterior e após desbloqueio e concessão de armazenamento, reconciliar o inventário vazio pelo próprio InputMethodManagerService. Usar handler e ImfLock upstream. Recusar outro dono, usuário, seleção, métodos presentes, perda e ausência de recibo. Preservar o comparador ABX, a reabertura de prova byte a byte, a assinatura, o catálogo, a ausência de worker durante preparação e a retirada supervisionada. O perfil LAB permanece controle. Conferir número de sessões, estabilidade e fechamento em vez de inferir melhoria por latência. DEX 182526.s5DMZmiu.

**Experimento retirado.** 182643.uOnS5Mtc recusou o adaptador ZeroJankProxy. Após conferir o proprietário real, 182746.0LvblLRB confirmou a reconciliação. O encerramento começou 187 ms após o retorno, antes dos 200 ms da escrita diferida de SettingsState. Em 182910.TAtHbbng kqueue observou a publicação real em 215,497 ms. Ainda foram necessárias três preparações. Em 183054.xHWda4AW os dois registros nulos já continham preserve_in_restore na primeira preparação. Na segunda, somente zen_settings_updated mudou, apenas id e preserve_in_restore. A terceira passou o oráculo integral. Ciclo total de 83,36 s com 3 s de janela. O recorte não eliminou sessões e foi removido. Não alterar manualmente os três registros nem disparar nova leitura artificial da política de notificações. Preservar no traço completo apenas os nomes e os campos alterados após validação, sem valores.

Fontes Android 15 r1 em frameworks/base. InputMethodManagerService.postInputMethodSettingUpdatedLocked consulta os IMEs disponíveis e pode redefinir a seleção. ZenModeHelper.readXml publica o estado da migração ao ler a política. SettingsState.shouldPreserveSetting trata a republicação do mesmo valor pelo sistema de forma diferente para nulos. Essa relação explica os deltas observados, sem provar exclusividade do escritor.

### Relógio do pedido instalado

O painel do Counter na árvore local mostrou que session.prepare excluía o trecho anterior à criação do supervisor. No perfil instalado com coleta completa, marcar a entrada em launch_visual_with_logs antes da seleção, a conclusão do catálogo e o instante anterior ao spawn do supervisor. Relacionar ao relógio Darwin de session.prepare e ao recibo Metal. Excluir criação do processo CLI e parsing de argumentos. Manter origem histórica e não extrapolar para instalação temporária. Matriz com e sem relógio, traço legado, inversão, sequência curta e origem inválida. Reconstruir e confirmar o DEX original, testar supervisão local, executar Counter instalado uma vez, exigir os mesmos contratos e M00.

### Da resolução instalada ao despacho sem depender de uma tela de boot

[Auditoria por componente, método e linha](../docs/research/auditoria-servicos.md) · [Consumidores e efeitos](evidencias/125/consumers-08fe22a14a.json). Resultado do controle 08fe22a14a com Counter. 133 classes, 126 Starting e 1.367 callbacks. Das 181 ofertas, 158 não tiveram despacho observado. O fecho de dependências e essa ausência não demonstram serviço dispensável. O shell ART adquire PM e AMS, aguarda 1.807,383 ms pelo sinal e reconsulta. A pilha WMS.performEnableScreen → AMS.finishBooting → UserController.maybeUnlockUser ainda vincula identidade à tela. USER_UNLOCKED observado a 8.065,779 ms da preparação. Nenhum ganho atribuído a esse intervalo.

**Objetivo e limites**. Tornar o despacho instalado dependente da capacidade autorizada do ambiente. Depende de AET-030/031, 039 e do recorte de display da AET-119. AET-130 valida o transporte. Deixar admissão de terceiros e recuperação geral de credenciais fora deste recorte. Preservar AMS, ATMS, PM e shell como rota integral de referência. Manter shell residente introduziria posse ociosa. Um pedido restrito do Core com identidade própria pode dispensar o segundo ART somente após equivalência de autorização e efeitos.

- [x] Classificar classes, registros e primeiros consumidores separadamente no controle e testar a leitura offline.
- [ ] Reproduzir em volume descartável o errno 9 de SQLite WAL da AET-030 e a indisponibilidade de IKeystoreAuthorization.onDeviceUnlocked. Testar inode, truncamento, fechamento, mapeamento sem execução e rejeição entre volumes. Recusar operações dependentes de credenciais indisponíveis.
- [ ] Separar serial e identidade da instalação de uma concessão CE por geração. Registrar o efeito de cada callback de UserController, LockSettings, vold e StorageManager. Exercitar DE bloqueado para CE, desbloqueio legítimo, revogação e nova sessão sem depender de performEnableScreen. Não sintetizar boot nem broadcasts.
- [ ] Em catalog.rs:82 e visual_request.rs:192, confrontar publicação, atualização e remoção com a decisão PM de InstallActivityProbe.java:78–212. Provar invalidação antes do despacho em troca de assinatura, manifesto, UID, volume, política ou geração. Preservar o segundo exame após a espera.
- [ ] Comparar um único pedido de start autorizado do Core com startActivityAsUserWithFeature:259–268. Conservar atribuição real do chamador, firewall, tarefa, bind, retomada, finish e limpeza. Proibir fallback após despacho para evitar lançamento duplicado.
- [ ] Testar isoladamente catálogo, recibos e proxies expirados. Integrar Activity Probe com sete eventos, Counter e Input instalados, Android 15 de referência e controle upstream, instalação fria e reabertura. Medir espera, CPU de cada ART, wakeups, IPC, memória residual e tempo até apresentação em pares com e sem coleta.

Aceitar por operação somente com identidade e efeitos equivalentes, negativa preservada, uma Activity autorizada e nenhum recurso órfão. Revogar a geração e voltar ao controle na próxima abertura diante de divergência. Espera-se retirar a dependência de tela e um processo auxiliar. Resultado do candidato pendente.

**Reprodução mínima de armazenamento.** Em volume temporário do teste Rust private_wal_index_needs_a_distinct_mapping_grant, criar o índice de 32 KiB, duplicar o FD, fechar o original, observar mmap compartilhado RW no alias, negar RX, truncar e fechar. Um leitor de APK não obtém o arquivo. O controle mede a recusa atual, não comprova SQLite funcional. Um candidato exige autorização explícita por inode, coerência entre aliases, proteção contra truncamento concorrente, teste de recuperação e revogação por ambiente. Proibido usar o sufixo do nome como autorização.

Em 62835fb34e o teste private_wal_index_needs_a_distinct_mapping_grant reproduziu EBADF sem depender do boot e confirmou a recusa nos controles negativos. Esse resultado não autoriza mmap compartilhado do volume privado. Próximo recorte de identidade depende de provar a vida do índice WAL e o contrato de IKeystoreAuthorization. A retirada da dependência de WMS não pode antecipar uma autorização CE.

## Provisionamento visual sem consumidor gráfico

Em 1a7ed01bf7 as três sessões de preparação custaram 10.531, 10.115 e 8.499 ms. A segunda mudou id e preserve_in_restore de zen_settings_updated, default_device_input_method e input_methods_subtype_history. A terceira comprovou igualdade integral. Preservar provision em activity.rs, identidade, oráculo ABX e nova admissão do lançamento. Não pressupor que a terceira sessão é dispensável nem transplantar dados protegidos. Usar o mesmo Counter assinado e comparar os extremos monotonic_ns de activation.jsonl.

Plano conjunto de 17/12, dependente da correlação AET-133 e dos controles de retirada da AET-140. O QuickCore seleciona a preparação pelo catálogo fechado, sem concessão de janela. Em session.py a composição ainda reserva um endpoint de app, publica HAL de gráficos e aguarda StartServices para preparar o shell. Em Binder, PackageOffers já observa os registros autorizados do mesmo SystemServer. Usar o aviso de uso único como oportunidade de aquisição real. Aguardar a fila de armazenamento após a fase 550, preservar Service Manager, IVold, fase 600, USER_UNLOCKED, controle negativo bloqueado, nova resolução, assinatura e persistência. Conferir a conclusão dos serviços depois, sem usá-la para iniciar o cliente. Manter o ART separado até existir substituto da identidade shell.

- AET-135 coordena prepare_installer e complete_installer. Verificar sete transações de preparação sem startActivity, inclusive ambas as verificações de certificado e de disponibilidade. Recusar aviso inválido, EOF, cliente perdido e ordem errada.
- AET-136 e AET-140 separam o perfil de preparação em linux/mod.rs, m03.rs, propriedades e session.py. Não reservar participante de app, HOME ou alocador, nem anunciar HAL gráfico ou provedor de câmera. Só aceitar aviso legítimo de boot no canal supervisionado. Manter display interno, firewall, controles de CE e o perfil de texto intactos. Recusar mistura de consumidores, pedido de processo e falta de proprietário.
- Reversão pelo seletor da preparação pública. Manter laboratório, M05 e lançamento instalado como controles. Medir número de sessões, tempo agregado, sequência de eventos, serviços ausentes, apresentação e retirada. Testar perfis e eventos isoladamente, depois v6-temporary e v6-public. Manter resultados negativos, verificar M00 na consolidação. Nenhuma mudança de contrato ou do ADR 075.

### Resultado do perfil de preparação

[Controle e candidato](evidencias/125/setup-49b8b17b0f.jsonl) · Apple M3, macOS 27.0, Counter Android 15 assinado e DEX visual da AET-140. No lote 49b8b17b0f a preparação do cliente começa após as ofertas do mesmo SystemServer, com aquisição real dos dois proxies e sem concessão de lançamento. O canal de Zygote só aceita a notificação de boot e verifica o usuário protegido. A preparação não recebe participante Binder do APK nem declara HAL gráfico ou inicializa CameraServiceProxy. Continuam o display interno, SystemServer, o ART do shell e três sessões. O número de alterações de campos continua 9, 3 e 0, sem registrar valores.

Comparação histórica individual de 1a7ed01bf7 para 49b8b17b0f. Preparação agregada de 29,146 s para 22,008 s, menos 7,138 s. O temporário completo passou de 52,419 para 48,272 s. A instalação oscilou de 13,223 para 16,476 s. O pacote instalado até Metal passou de 8,559 para 9,197 s. A variação de carga não foi controlada. Não inferir ganho sustentado de abertura.

Reproduzir com target/release/aether test m06 --only v6-temporary --only v6-public. Seguir sessões conforme temporary.json, extrair diferenças entre monotonic_ns do primeiro evento e shell.spawn, direct.request, user.unlock.observed e o último evento. Conferir StartCameraServiceProxy em managed.stderr, contar user.settings.* por sessão e usar public_sample para o pacote instalado. Aprovados 3/3, 18 casos de host_readiness_test.py, 18 de activity-shutdown-test.py, teste Rust provisioning_has_no_application_or_allocator, Clippy e M00 integral 3c8cb4ccab. Regressão integral M05/M06 pendente.

## Reavaliação pela AET-169 (19/12/2026)

Esta tarefa passa a fornecer o mecanismo das [89 responsabilidades sob demanda](evidencias/169/ofertas-g10.md) e das fachadas do regime QuickCore (grupo G10). Os itens que só aguardam ofertas do SystemServer ficam como referência. Ver [QuickCore, seção 11](../docs/architecture/quickcore.md#11-tarefas-coordenadas-b6) e o [ADR 085](../docs/decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado).
