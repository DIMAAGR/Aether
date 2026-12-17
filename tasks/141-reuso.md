# AET-141 — Eliminar consultas e cargas repetidas

**Em andamento** · Pós-M06 · QuickCore, PackageManager e ART · depende de AET-133.

## Implementação

Separar scanner, escrita de settings, projeção de JARs, hashes e DSO por instalação, build, sessão e app. Vincular reuso ao artefato imutável, versão, assinatura e geração. Invalidar atomicamente em update e remoção. Preservar W^X.

## Matriz e aceite

Comparar bytes lidos, chamadas, faltas e custo exclusivo com cache frio e quente. Exigir redução verificável das leituras repetidas e recusa integral de mutação concorrente, manifesto trocado e cache de outro ambiente.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Projeções APEX em 16/12/2026

O caminho anterior lia os quatro contêineres e todas as árvores em stage_role_apex e repetia a validação em check_classpaths. O supervisor agora confere o conteúdo da árvore privada que o consumidor vai usar e passa a mesma árvore para a análise dos classpaths. A leitura avulsa mantém a verificação integral. Preservar pins, revogação imediatamente antes da publicação, entradas exatas, verificação do contêiner na abertura pelo worker Rust, metadados e controle de Tethering. Rejeitar links, duplicações e erro de leitura. Não reter confiança entre sessões.

[Ensaio ABBA × 5](evidencias/141/apex.jsonl), Python 3.11 em macOS ARM64, quatro módulos da sessão pública bd062a92ed e classpaths de assets-clock. Comparar stage_role_apex seguido de check_classpaths na revisão 5743342 com a preparação integrada atual. Criar snapshot privado novo com manifesto vazio em cada tentativa. Comparar os bytes da lista de papéis, manifesto e inventário. Dez tentativas por variante, todas idênticas na saída. A mediana de 196,804 ms (190,505–316,087) caiu para 150,263 ms (145,253–209,072). Uma passagem evitada sobre 172.818.088 bytes lógicos, sem inferir I/O físico nem ganho ponta a ponta.

[Serviços e callbacks](evidencias/125/inventory-bd062a92ed.jsonl) e [perfil público anterior à mudança de APEX](evidencias/125/counter-bd062a92ed.jsonl). M06 [42/43](evidencias/141/m06-bd062a92ed.jsonl), com CANCEL durante drag. Após a alteração, [rota pública e perda de Layout em par](evidencias/141/retest-8593809701.jsonl) passaram em nova execução. M05 [38/42](evidencias/141/m05-aeb2606cdb.jsonl) inclui M00 aprovado, erro de fixture por hashtree_root ausente, recuperação recusada e dois dependentes bloqueados. Corrigida a fixture, 14 controles isolados aprovados. AET-139 mantém o diagnóstico de recuperação.

## Trabalho repetido no caminho público

[Reprodução sobre dois logs do Counter](evidencias/141/spans.jsonl) com main_spans de tests/differential/graphics_profile.py. Cada linha de main_ms contém nome, ms inclusivos, resíduo em ms após descontar filhos marcados na thread principal e profundidade. Uma lacuna em cada log. Esses resíduos incluem esperas e trabalho sem marcação. O construtor de PackageManager ocupa 578 e 618 ms residuais. A escrita de settings ocupa outros 103 e 99 ms dentro do construtor. Antes de retirar escritas, medir diferenças semânticas entre instalações e reaberturas, incluindo mudança de UID, permissões e queda entre persistência e publicação. Nunca pular reconciliação só por igualdade de tempo de modificação.

Em ambas as sessões, managed e activity-probe registraram uma tentativa de ler o DEX cru m05-framework.dex como arquivo ZIP pelo ClassPathURLStreamHandler do boot e uma ZipException por processo. O cliente de instalação não registrou essa falha. A inicialização de ART em tests/differential/m03.rs inclui o mesmo DEX de entrada nos caminhos de boot e da aplicação. Avaliar sua publicação única e a localização dos recursos em JAR com DEX alinhado, fixado por digest no build. Diferenciar busca de recurso e carregamento de classe. Exigir mesma ordem, domínio de APIs ocultas, JNI e origem das classes, zero erro de leitura, mesma admissão e redução de trabalho antes de promover. Não atribuir a duração de InitBeforeStartServices a essa exceção.

## Instalador em reabertura

Android 15 r1, PackageManagerService.java:1723,2235,2464 registra a fábrica, prepara InitAppsHelper e obtém o instalador. PackageInstallerService.java:309–326 prepara callbacks, install_sessions.xml, diretório, StagingManager, verificador, atualizações e arquivamento antes de registrar sua Lifecycle. PackageManagerService:4222,4303 chama systemReady e restauração. PackageInstallerService:339,404 e StagingManager.java:781–790 ligam a Lifecycle e o receptor de BOOT_COMPLETED. No [Counter instalado](140-servicos.md#ativação-e-demanda-do-counter-instalado-em-2d86c3908b), managed.stderr:8259 registra restoreSessions em 3 ms. Isso não mede o custo de construir o instalador.

Investigar se o journal durável da geração permite separar recuperação obrigatória de criação de novas sessões. Uma reabertura sem mutação ainda exige detectar transação interrompida, troca de assinatura, rollback e atualização pendente. Comparar estado, permissões e eventos antes e depois de queda em cada fronteira de commit. Em caso de dúvida, reconciliar pelo upstream antes de resolver. Manter notifyDexLoad e consultas de UID, pacote, propriedade, features e SDK sandbox identificadas no processo do APK. Um catálogo de resolução por si só não implementa esses contratos.

## Leituras de APK com donos distintos

No lançamento por nome, visual.rs:108–123 lê a cópia do catálogo em resolve_locked sob reserva. catalog.rs:81–103 valida o digest do arquivo de entrada e a geração de instalação. Após a troca do lock de volume, activity.rs:366 e visual_request.rs:78–102 abrem e fixam base.apk instalado. O caminho resolve_visual separado não deve entrar na contagem de run. Em session.py:395–399 a admissão do pedido valida novamente o arquivo atual. Em 452 ele é clonado. m03.rs:2566 verifica o clone antes de publicá-lo ao convidado. São objetos ou instantes de confiança distintos.

Medir bytes por objeto, origem e geração. Só consolidar leituras se a mesma referência imutável chegar ao consumidor e houver prova de que o caminho não foi substituído, inclusive com renomeação mantendo nlink igual a um. Em comparação com o controle, alterar conteúdo no mesmo inode, trocar diretório após resolver, substituir depois do despacho, truncar o clone e retirar a reserva. Preservar a recusa em cada fronteira. Não usar igualdade de digest entre objetos como autorização de uso.

## Preparação de classes antes de SystemServer.main

FrameworkProbe.main:315–345 resolve nove classes de boot e valida a hierarquia. prefetchServerClasses:55–101 confere os dois classpaths, obtém o loader de ZygoteInit e antecipa os JARs standalone. Além disso valida quatro classes com inicialização desativada e loaders filhos distintos. checkServerClasses:104–115 confere AMS, ATMS, PM e as interfaces Binder. O supervisor ainda exige a linha de verificação de propriedade em session.py:3485–3488. NetworkStatsServiceInitializer, StatsCompanion, RebootReadinessManagerService e ProfilingService aparecem iniciados mais tarde no [inventário](evidencias/125/activation-2d86c3908b.tsv).

Separar o controle de hierarquia das restrições de propriedade do loader, digest e namespace. Retirar Class.forName sem eliminar um consumidor posterior pode só deslocar o custo. Manter a referência ZygoteInit e comprovar pai, isolamento entre filhos, classe sombreada recusada e ausência de carga anterior ao consumo. Avaliar a eliminação de reboot e profiling no solicitante antes de otimizar seu prefetch. A opção -Ximage aponta deliberadamente para no-boot.art em m03.rs:1973. Classificar essa indisponibilidade à parte da ZipException ao consultar o DEX cru.
