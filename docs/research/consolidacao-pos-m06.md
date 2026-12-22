# Consolidação arquitetural e operacional de M07 a M16

**Atualização de 21/12, ADR 092.** As [tarefas redistribuídas](../roadmap/decomposicao-169.md#distribuição-da-infraestrutura) pertencem diretamente a M07–M16. Os requisitos técnicos de saída continuam ativos. A precedência global sobre M07 abaixo é histórica. Ver [marcos e coortes](../roadmap/roadmap.md).

[ADR 077](../decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação) · [Mapa do caminho atual, recortes e medições](../../tasks/evidencias/125/README.md).

**Plano aberto · 15 dez. 2026.** [ADR 073](../decisions/decisoes.md#adr-073--execução-por-aplicativo) e [ADR 072](../decisions/decisoes.md#adr-072--m06-com-autoridade-composta). Preservar o aplicativo original e a possibilidade de escolher outra implementação por contrato. O Aether é a camada de compatibilidade. O hospedeiro fornece o usuário real e os recursos físicos. A admissão, autorização, posse e retirada de cada capacidade cabem ao Aether. ART, serviços Java e políticas upstream continuam onde a paridade justificar. A prova atual valida um recorte e não congela a composição.

## Sequência e responsabilidade

[Provisionamento visual](../../tasks/125-qgk-servicos-sob-demanda.md#provisionamento-visual-sem-consumidor-gráfico) · AET-133 → AET-125 com AET-135, AET-136 e AET-140 → validação de reabertura. M07 continua bloqueado.

1. M06 aprovado em 16/12/2026. [Matriz](../../tasks/evidencias/118/lote-m06.md) com os cinco contratos gráficos e as regressões de encerramento. [ADR 076](../decisions/decisoes.md#adr-076--consolidação-obrigatória-entre-m06-e-a-expansão-de-aplicativos) mantém a expansão bloqueada.
2. AET-118 fixa os controles próprios de Hello, Counter, Input e Layout, inclusive em pares. A segunda campanha usa esse conjunto fechado. AET-043 mede o mesmo perfil. AET-116 cruza o caminho crítico com o trabalho antecipado, retido ou duplicado e distribui hipóteses aos donos. Usar os cenários iniciais da 118 sem exigir seu fechamento.
3. AET-125 decompõe prontidão, identidade, SystemServer e subgates. Em paralelo, AET-119 transfere a autoridade de janelas com o WMS como controle. AET-044 experimenta políticas somente sobre capacidades já separadas. AET-129 avalia outras substituições onde houver justificativa. Registrar também decisões de manter upstream e motivos para descartar experimentos.
4. AET-130 integra os recortes, reavalia o Core, M05 e M06 e comprova posse, custo e retirada. Após a campanha de otimização, AET-118 repete os fluxos na composição final e só então amplia o conjunto de aplicativos conforme admissão. M07 exige ambas aprovadas e os demais critérios do roadmap. Não há dependência circular entre começar a medir e validar o resultado.

## Critério para decidir o que executar

Para cada custo, primeiro demonstrar por qual contrato a operação precisa existir e se precisa bloquear a abertura. Eliminar controles exclusivos de laboratório do caminho de produção. Verificar a responsabilidade nativa do host e os limites de autorização. Testar reutilização apenas com validade, geração e revogação demonstráveis. Considerar preparação concorrente pelo QGK e aquisição somente pelo consumidor. Só então otimizar a implementação restante. Uma etapa sobreposta continua consumindo CPU e memória. Uma mudança de horário não prova eliminação de trabalho.

No [recorte de abertura gráfica](../../tasks/125-qgk-servicos-sob-demanda.md#frente-de-consulta-do-pacote-gráfico), assinatura, resolução e desbloqueio continuam pertencendo aos contratos Android. O host agenda a consulta e possui a concessão de execução. O cliente de pacote deixou de esperar o WMS e o pedido à fila de armazenamento deixou de esperar o registro final de StartServices. O perfil ainda exige os registros como evidência e depende da fase 600, do AMS e da transição real de usuário.

## Frentes abertas e comprovação

[Controle f5779874ca, laboratório e tentativas](../../tasks/evidencias/043/README.md). As observações de uma rodada não bastam para definir um limite de desempenho.

| Frente | Resultado disponível | Próximo critério verificável |
|---|---|---|
| AET-043 e 116 | Ordem do supervisor, relógio Metal e fases aninhadas da thread principal nas seis sessões. | Medir desde a CLI, segmentar instalação, frio e quente. Amostrar espera, CPU, page-ins, I/O e recursos em repouso sem misturar instrumentações. |
| AET-132 e 044 | Três processos de metadados removidos. Primeira elegibilidade de cache para quatro pacotes de sistema. | A/B com a mesma instalação, validar eficácia, invalidação e custo em repouso. Sem daemon para mascarar custo. |
| AET-125 | Propriedades, identidade e espera por marcadores com posse local. [Primeiros despachos anteriores](../../tasks/evidencias/130-lab/direct-first-use.tsv). | Atualizar o inventário no gráfico. Distinguir oferta, lookup, chamada, uso local e lock. Provar retirada independente do boot global e do SystemServer. |
| AET-119 | Seleção do produtor na autoridade Rust e recorte recalculado por configuração. | Desacoplar política de tarefas e tokens sem delegar permissões ao apresentador. Repetir foco, morte e dois consumidores. |
| AET-130 | Composição atual sob regressão. | Validar cancelamento, revogação, último consumidor, reativação e desempenho residual na mesma geração e em gerações distintas. |
| AET-118 | Coorte própria e inventário estático. | Somente depois da campanha e da admissão, ampliar por capacidade. |

Cada tentativa futura do catálogo deve apontar para a linha de inventário por pacote, versão e digest e registrar ABI, SDK, APIs e capacidades exercitadas, ambiente e geração, revisão, dados iniciais e referência. Separar admissão, instalação, resolução, abertura, apresentação, interação com mudança de estado, persistência, fechamento, reabertura e recursos residuais. Vincular falhas por camada a logs e reproduções. Registrar métricas por fase, evidência visual e funcionalidades verificadas. Um bloqueio interrompe a classificação das fases dependentes. O portal confere os 27 registros externos com o inventário e não atribui resultados funcionais a esses APKs.

## Evidência inicial e caminho crítico

[Dois rastros reais](../../tasks/evidencias/043-hello-start.tsv) extraídos de managed.stderr das [sessões de Hello](../../tasks/evidencias/069-hello-host.md). Parear o nome de cada evento D SystemServerTiming Start com o V correspondente e duração em ms. Há 150 pares únicos por execução, incluindo fases e agregados. Os tempos são inclusivos. A segunda sessão coincidiu com a regressão M00. Nenhuma é uma medição controlada de desempenho. StartSystemUI, por exemplo, registra uma etapa do servidor e não comprova a criação de um processo android:ui.

Na primeira sessão, em ms desde session.prepare, o controle de propriedade incompleta ocupou 3276–5277. managed.spawn ocorreu em 5482, audio.prepare em 11449, managed.services.observed em 13849, direct.request em 15115, zygote.boot_completed em 15140, admissão do ambiente e armazenamento em 15852, autorização em 15852, alocador disponível em 15883, processo do APK em 15917 e observação da fila em 18483. A prévia fechou em 33188. Esses marcos do supervisor incluem testes e coleta. Não equivalem a pedido até apresentação. A barreira anterior ao pedido direto e a distância até o primeiro desenho merecem atribuição separada. A ordem temporal sozinha não prova dependência.

**Hipóteses prioritárias.** StartServices abrange 5661 ms na primeira sessão. Dentro da sequência, separar varredura, assinatura, estado de volumes e persistência do PackageManager (1854 ms), construção e prontidão do AMS (340 ms na construção), conectividade (161 ms), WMS (110 ms) e áudio (98 ms). Distinguir publicação, chamadas internas e chamadas efetivas do consumidor. Nunca somar os tempos aninhados ou supor que o tempo de um serviço será recuperado. Separar o ensaio de propriedade do caminho do produto mantendo o teste de negativa. Comparar a criação antecipada do adaptador EGL offscreen com sua primeira demanda mesmo quando o app desenha com Canvas.

## Inventário de contratos

A lista de tempos é o índice de investigação. Aplicar a cada marcador, serviço e submódulo encontrado a ficha abaixo. Há chamadas locais sem evento Binder e fases sem serviço próprio. As linhas a seguir delimitam cortes a validar. Custos exclusivos, consumidores não observados e recursos em repouso ainda são desconhecidos onde não há evidência. A ausência de uma transação externa não autoriza remoção.

| Fronteira e consumidores | Contrato necessário e dependência atual | Recorte investigável e diferencial |
| --- | --- | --- |
| PackageManager, Installer, ART e recursos | PackageInstaller, IPackageManager e consultas internas de AMS precisam de assinatura, versão, UID, split, ABI, permissões e dados privados. O servidor também examina pacotes alheios. | Manter Java para resolução e ART para bytecode. Reusar índice verificado por geração em package e installd. Invalidar em atualização, remoção, troca de perfil ou assinatura. Comparar intent, erros, recursos, DEX e reinstalação. |
| UserManagerService e UserController | IUserManager e estado interno de AMS orientam elegibilidade, broadcasts, perfis e acesso a DE e CE. A fase coletiva de usuário 0 precede o app. | Projetar identificadores estáveis por ambiente autorizado. Verificar a operação pedida antes de adquirir dados. Comparar Direct Boot, usuário inválido, troca de geração, eventos e ausência de HOME. |
| LockSettingsService, Gatekeeper e Keystore | ILockSettings, desafio, token, vínculo de chave e política de uso atendem sistema e consumidores protegidos. Desbloqueio do host sozinho não satisfaz autenticação Android. | Reusar gatekeeper, keystore, key_wrapping e user_keys. Manter verificação upstream onde não houver equivalência. Testar segredo incorreto, replay, expiração, bloqueio, custódia persistente e negação após revogação. |
| StorageManager, IVold e installd | Pacote, AMS e processos exigem volume vinculado, dados DE por identidade e CE somente com autorização. Reset e abertura podem concorrer. | Reusar vold, storaged e volumes privados. Acoplar descritores por consumidor ao evento legítimo de disponibilidade. Em reset revogar antes de reabrir. Testar falha parcial, Symlink, inode trocado, persistência e dois apps. |
| AMS, ATMS, ActivityThread e zygote | IActivityManager, IActivityTaskManager e registros internos unem intent, seq, PID, token, tarefa e ciclo. O servidor hoje antecipa serviços gerais. | Core decide admissão e supervisiona. Preservar callbacks Java e ART. Separar autorização e envio por aplicação da conclusão global. Comparar sete eventos do Probe, recusa, processo morto, reabertura e tarefa anterior. |
| WMS, DMS, InputManager e compositor | IWindowManager, IWindowSession, IDisplayManager, canais e SurfaceControl com locks e tokens internos de ATMS. O primeiro buffer depende da superfície e do produtor correto. | Rust controla concessões da cena. Manter adaptadores Java até paridade. Acoplar entrada só ao alvo elegível e composição ao produtor visível. Comparar pixels, oclusão, fences, resize, ACK, perda de foco e morte por geração. |
| AudioService e mídia | IAudioService, foco, configuração de streams e codecs podem vir do framework antes do app. Configuração não justifica reprodução física. | Rastrear origem por operação. Preservar política lógica, adquirir saída, captura e conversão separadamente. Testar silêncio, foco concorrente, permissão de microfone, erro de formato e ausência de mudança global. |
| Connectivity, netd, telefonia, localização e vibração | Registro, callbacks internos e consultas de features podem decorrer do boot. Apps só devem ganhar acesso autorizado por contrato. | Separar consulta, assinatura de eventos e uso físico. Testar rede negada, ausência legítima de hardware, revogação durante callback e app sem pedidos. Nenhuma resposta fictícia. |
| Energia, tarefas, observadores e diagnóstico | PowerManager, AlarmManager, JobScheduler, Watchdog, estatísticas e notificações têm produtores internos. Um callback pendente pode sobreviver à janela. | Mapear obrigações por prazo e política. Suspender só fontes sem obrigação. Comparar alarmes, timeout, cancelamento, morte, repouso e recuperação. Manter controles de falha e segurança. |

Ficha por item em AET-125, ligada ao identificador da AET-043 e ao caso da 118. Registrar dono, versão e função, caller externo ou local, API Binder/JNI, lock e ordem, dependência de app, framework ou boot, evento de preparação, primeiro uso e último uso, CPU e espera exclusivas, memória, threads, FDs e wakeups residuais, backend atual e candidato, condição de ativação, suspensão, retenção e descarte, negações, teste diferencial e retorno ao controle. Descer até a causa explicativa. Para itens desconhecidos manter a referência. Para eliminar uma dependência exigir retirada experimental com caso positivo, consumidor ausente e falha induzida. [Mapa de identidade](identidade-ambiente.md) · [Contratos de janelas](home-window-manager.md).

## Fronteira física do host

Complemento à [matriz Host Native First](../compatibility/host-native-first.md). Candidatos a avaliar por equivalência, sem promessa de disponibilidade ou paridade. Adaptar no módulo de plataforma existente e conservar testes diretos do contrato. Um segundo backend só justifica uma interface compartilhada quando houver variação real.

| Área | Semântica que permanece no Aether ou upstream | Execução física candidata no Mac |
| --- | --- | --- |
| Áudio e decodificação | Foco, volume por stream, captura autorizada, perfil, timestamps e erros | Core Audio, AudioToolbox, AVFoundation e VideoToolbox sob demanda |
| Gráficos e composição | Layout, Canvas, filas, transformações, cores, sincronização e posse | IOSurface, Core Animation, Metal e Core Graphics conforme o formato |
| Janelas e entrada | Tarefa, display, foco, IME, coordenadas, cancelamento e ACK | AppKit, NSEvent e sistema de texto, sem launcher de dispositivo |
| Rede | UID, autorização, namespace lógico, callbacks e erros | Sockets e Network.framework sem duplicar a pilha do host |
| Armazenamento, identidade e criptografia | UID lógico, DE e CE, chaves por consumidor, autenticação e revogação | Arquivos privados, descritores, Keychain, Security e CryptoKit onde equivalentes |
| Energia e temporizadores | Despertar autorizado, prazos, suspensão e relógios convidados | Eventos nativos, fontes de timer, relógios monotônicos e notificações de energia |
| Memória e processos | ABI, páginas, W^X, limites, morte e supervisão | VM do Darwin, pressão de memória, spawn, kqueue e coleta pelo Core |
| IPC | Identidade Binder, autorização, ordem, objetos, morte e passagem de capacidades | UnixStream, direitos de descritor e memória compartilhada. Chamadas diretas locais quando preservarem isolamento e identidade |

Para cada backend comparar upstream isolado, adaptação nativa e manutenção da implementação atual. Medir custo de ponte, segurança, cobertura e custo de atualização de ABI e licença. Um teste isolado deve permitir trocar a implementação e diagnosticar divergência sem reiniciar o ambiente inteiro. Não reproduzir um driver físico para satisfazer uma consulta lógica.

## Medição, prova e reversão comuns

AET-043 marca o pedido recebido no Core, admissão, primeira instrução do app, Application, onCreate, onResume, primeiro buffer, apresentação confirmada, entrada entregue e primeiro frame correspondente. Informar intervalos desde o pedido e entre marcos. Abertura gráfica termina na primeira apresentação útil confirmada com entrada elegível. Relatar interação separadamente do evento no host ao frame que contém sua resposta. No headless, reportar o callback de referência separado. Último OUT inicia a medição de retirada até revogação, drenagem, recolhimento e estabilização de memória, CPU e wakeups, com amostras em 1, 10 e 60 s.

| Condição inicial | Trabalho e limite |
| --- | --- |
| Provisionamento | Ambiente ausente até pacote e volume persistidos e reabertura autorizável. Registrar instalação, compilação, primeira preparação e primeira execução separadas. |
| Frio | Volume pronto, sem processo ou recurso preparado do Aether. Declarar estado de cache do host e artefatos persistentes. Meta aspiracional abaixo de 500 ms. |
| Dormente | Sem consumidor. Identificar o estado mínimo sobrevivente e incluir restauração, validação e custo acumulado de repouso. |
| Preparado | Recurso pronto e sem posse. Incluir antecipação, misses, retenção e descarte desperdiçado. |
| Acoplado | Outro consumidor mantém o recurso. Medir nova concessão, esperas e impacto no primeiro consumidor. |
| Quente | Mesmo aplicativo e processo vivos. Pedido de retorno até conteúdo útil e entrada elegível. Meta aspiracional abaixo de 100 ms. Separar já visível de retomada. |

Intercalar controle e candidato no mesmo Mac, APK, estado de volume, política, build e carga. Usar o laboratório e a TUI existentes, séries com e sem coleta, mediana, dispersão, caudas, falhas e custo do observador. Registrar CPU efetiva, espera, bloqueio, I/O, mudanças de contexto, wakeups, threads, processos, FDs, footprint privado e compartilhado, caches, cópias, alocações, Binder, JNI, atrasos e frames perdidos. Medir todo o conjunto incluindo auxiliares e preparação anterior ao pedido. Reconstruir dependências por thread e geração. Descontar filhos por união dos intervalos e atribuir o caminho crítico por dependências reais. Metas de repouso são CPU e wakeups desnecessários próximos de zero, memória residual mínima e retirada rápida. Justificar cada processo, thread e travessia mantida. Nenhum limite de tempo substitui aprovação funcional.

Cada tarefa abaixo herda estes critérios. Preparar implementação e matriz completas antes dos testes longos. Usar grupos por serviço, contrato e consumidor, paralelismo só com isolamento, builds verificados reutilizáveis, falhas independentes continuando e dependentes bloqueados. Registrar por caso JSONL, logs, esperado, obtido, causa, ambiente, artefatos e revisão. Corrigir em conjunto, repetir afetados, integração e M00. Comparar AOSP, M05 protegido e M06 fixado, incluindo assinatura, autorização, DE e CE, isolamento, persistência, ciclo, visual, entrada, dois apps, revogação e encerramento. Um ganho sem paridade reprova. Reverter por capacidade em sessão nova após retirar concessões e confirmar a recuperação. Nunca recuar permissões ou reaproveitar tokens para manter o candidato.

## Frentes transversais

[Continuidade](continuidade-pos-m06.md) · [Compartilhamento](../../tasks/144-compartilhamento.md) · [Transporte](../../tasks/145-transporte.md) · [Metas e escala](../../tasks/146-escala.md) · [Painel e CLI](../../tasks/147-painel.md). A decisão por um serviço comum ou apresentador integrado depende de isolamento e comparação contra a composição atual. Preservar a execução headless e evitar dependência antecipada de daemon.

## Saída do Pós-M06

O [quadro gerado](../../MARCOS.md) conta 29 entregas. A [AET-169](../../tasks/169-quickcore-autoridade.md) coordena a transferência de autoridade pelo ADR 085. As AET-150, 151, 152, 156, 157 e 168 integram a consolidação. As AET-170 e 171 preservam a referência de compatibilidade e a reabertura após reinício. A [AET-133](../../tasks/133-correlacao-counter.md) é a referência concluída. O cenário público c9fe61fcb2 levou 8.414,516 ms do preparo até spawn e 11.020,965 ms da entrada da CLI à apresentação. As duas origens diferem. Fixar os controles da AET-118 sem exigir sua expansão antecipada. AET-043 e 116 coordenam a medição de todas as frentes. Incorporar as decisões de cache da 044, substituições da 129 e custos de ART e runner na 141.

```mermaid
flowchart LR
  B[133 · referência] --> K[139 · chaves] & S[140 · serviços] & W[138 · WAL] & P[136 · workers]
  K & S & W --> A[134 · prontidão]
  A & W & P --> Q[125 · capacidades]
  B --> L[135 · cliente] & C[141 · reuso]
  L & C --> R[132 · execução]
  B --> I[137 · gestos]
  I --> F[142 · foco e geometria] & G[143 · apresentação]
  F & G --> J[119 · janelas]
  P --> H[144 · infraestrutura comum] --> Q
  G --> D[145 · transporte] --> J
  H & D --> E[146 · escala] --> N[147 · painel]
  Q & R & J & E & N --> T[130 · consolidação]
  T --> V{Aceite integrado}
  QC[169 · QuickCore] --> V
  REF[170 · compatibilidade] & VOL[171 · reabertura] --> V
  V -->|aprovado| X[Expandir controles da 118 antes do M07]
  V -->|falha| Y[Reabrir origem no Pós-M06]
```

As setas regulam aceite. A investigação e os testes isolados podem progredir em paralelo. Antes da bateria, fixar a matriz, a revisão, os hashes, a condição inicial e os limites de regressão. Testar primeiro a mudança completa em isolamento, continuar casos independentes, identificar bloqueios e repetir só os afetados. Exigir M00, M05 e M06 na consolidação, inclusive perda do produtor, permissões, persistência e pares. Reverter por frente em sessão nova após retirar concessões e drenar recursos.

**Pré-requisito aberto da M00 (21/12/2026).** `tests/verify.sh` reprova na contagem, sem teste falhando: o `correctness.py` exige aprovados iguais aos planejados, e um `#[ignore]` no perfil padrão já basta. Medido pela frente do Studio: 776 aprovados de 776 executados, 796 planejados, 20 ignorados. O `owned_lookup_cost` já causava isso na `main` desde o build 44, pela leitura do código.

Resolvido sem mudar a regra e sem ADR. Nenhum dos 20 continua ignorado no perfil padrão:

| Testes | Antes | Agora | O que mudou |
| --- | --- | --- | --- |
| `owned_lookup_cost` | 1 | 0 | A medição saiu do `cargo test`. A igualdade entre as buscas é teste comum |
| `scene_wire`, `window_session`, `facades` | 13 | 0 | As linhas de captura usadas viraram fixtures em `tests/fixtures/quickcore/{scene,facades}`. Asserções iguais |
| `activity/authority`, `package/authority` | 5 | 0 | Manifesto sintético só com os componentes usados, lido pelo parser real. Linhas das duas capturas em `tests/fixtures/quickcore/activity`. Com `AETHER_LIST_APK`, os mesmos testes leem o APK real |
| `m03`, pinos do AppSearch | 1 | 0 | Pinos, RELRO, recusa de bytes diferentes e recusa sem autoridade testados com uma biblioteca própria. Os bytes reais são conferidos pelo `prepare-appsearch.py` e a cada abertura gerenciada |

Cada fixture guarda a origem e o SHA-256 do log completo, exceto as três de `facades`: duas são cópias do `captures.txt`, a terceira é um Parcel, e os testes conferem o digest delas. Nenhuma contém caminho ou usuário do Mac.

Resultado em 21/12, Mac ARM64: perfil padrão com 796 aprovados de 796 e nenhum ignorado (`103036.cm0CLWym`). Os cinco da calculadora também passam com o APK real, sha256 `7c5443c2…` (`103124.sog0jrGA`). Biblioteca com keystore: 892 aprovados e 16 ignorados, que não entram na contagem da M00 (`103058.dph89kux`). Clippy limpo nos dois perfis (`103025.udK7Yt5R`, `103042.SGu0ZrJk`). A M00 completa ainda precisa ser executada.

O ADR com lista nominal deixou de ser necessário: seria uma exceção à regra para testes que não precisam dela.

Para aceitar desempenho, intercalar controle e candidato no mesmo Mac em pelo menos dez sessões por regime. Publicar contagem, falhas, mediana, dispersão e p95. Separar provisionamento, frio, quente, clique imediato e janela estabilizada. Cronometrar até efeito visível confirmado, com e sem instrumentação. Relatar CPU exclusiva, GPU, memória, threads, FDs, wakeups e repouso por 30 s. Comparar comportamento no Android de referência e tempos somente em condições comparáveis. Exigir redução reproduzível do caminho pré-spawn e da latência interativa acima da variação do controle, sem regressão funcional, perda de entrada ou resíduo sem dono. Justificar cada dependência mantida com consumidor, custo e teste de retirada. 500 ms frio e 100 ms quente continuam aspiracionais. Resultados inconclusivos mantêm a frente aberta. Nenhuma pendência estrutural migra para o M07.
