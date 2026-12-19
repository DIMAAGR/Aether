# AET-141 — Eliminar consultas e cargas repetidas

**Em andamento** · Pós-M06 · QuickCore, PackageManager e ART · depende de AET-133.

## Implementação

Separar scanner, escrita de settings, projeção de JARs, hashes e DSO por instalação, build, sessão e app. Vincular reuso ao artefato imutável, versão, assinatura e geração. Invalidar atomicamente em update e remoção. Preservar W^X.

## Matriz e aceite

Comparar bytes lidos, chamadas, faltas e custo exclusivo com cache frio e quente. Exigir redução verificável das leituras repetidas e recusa integral de mutação concorrente, manifesto trocado e cache de outro ambiente.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 4/8 concluídas.

- [x] S1. Projeções APEX sem leituras repetidas (16/12).
- [x] S2. Reuso por geração e verificação em blocos (builds 25 a 28).
- [x] S3. Catálogo HWUI por worker e DEX de laboratório fora do snapshot (builds 29 e 30).
- [x] S4. Identidade estrita e conteúdo integral no lugar de ctime (build 32).
- [ ] S5. Separar scanner e escrita de settings por instalação, build, sessão e app.
- [ ] S6. Demonstrar invalidação atômica em update e remoção.
- [ ] S7. Comparação consolidada de bytes, chamadas, faltas e custo exclusivo com cache frio e quente.
- [ ] S8. Recusa integral de mutação concorrente, manifesto trocado e cache de outro ambiente.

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

## Busca de prontidão do servidor

17/12, candidata 0.6.2+15. AET-134/135/141, AET-148 incremental. Em core/app/activity/readiness.rs cada espera lê registros completos e testa todas as janelas do tamanho do marcador. O perfil visual examina managed.stderr desde o início para StartAudioService e para o retorno de StorageManagerService na fase 550. Não reutilizar offsets entre consumidores. Comparar a busca por janelas com str::contains sobre UTF-8 válido e preservar a busca por bytes nas entradas opacas. Manter sufixo, limite, prazo e erro anterior ao marco. Ensaiar os dois marcadores em ordem ABBA em logs preservados, comparar o índice da primeira linha e exigir redução local antes de manter. Negativas com bytes inválidos, linha curta, ausência, sobreposição, limite e divisão de bloco. Não atribuir ao boot a economia local. Reverter a função se o controle divergir. [Matriz integrada](135-cliente.md#separação-das-esperas-de-áudio-e-armazenamento).

Primeira alternativa recusada sob carga. [Ensaio UTF-8](evidencias/141/trace-utf8-loaded.jsonl) em 125327.saLC8ZNn, três amostras com cinco processos de compilação e 178,1–294,2% de CPU agregada. Média por par de buscas de 6,037 ms no controle e 16,130 ms com validação UTF-8. Repetir sem compilação e comparar a alternativa de Boyer–Moore–Horspool em bytes. Preparar a tabela uma vez por espera. Rejeitar se qualquer posição divergir do controle em linhas reais ou no conjunto exaustivo curto. Preservar controle para marcadores curtos e limitar a tabela à duração da espera.

### Resultado do build 15

macOS 27 ARM64, rustc 1.100.1 com otimização. A conversão UTF-8 também perdeu na [repetição](evidencias/141/utf8-repeat.jsonl) e no [ensaio com menor carga](evidencias/141/utf8-quiet.jsonl), neste último 2,983 → 9,518 ms. O Core passou a usar Boyer–Moore–Horspool diretamente nos bytes em trace_match.rs. A busca por janelas continua para sequências de até três bytes. Sufixos, leitura por blocos, prazos e encerramento do produtor continuam sob responsabilidade de readiness.rs.

Quatro arquivos em memória, dois prefixos por par, cinco ciclos ABBA com cinco pares por amostra. As primeiras linhas encontradas coincidiram em 200 pares por variante em cada execução. A média por par caiu de 3,373 para 1,369 ms [com compiladores observados](evidencias/141/byte.jsonl) e de 1,981 para 0,862 ms [na repetição](evidencias/141/byte-repeat.jsonl), economia local de 1,12 ms (56,5%). A [amostra da repetição](evidencias/141/byte-repeat-load.jsonl) não detectou compiladores. A amostragem por segundo pode perder processos breves. O ensaio exclui E/S e espera pelo Android.

O teste exaustivo comparou 260.096 pares de sequências binárias curtas. Passaram também bytes opacos e marcador dividido entre blocos. Lote seletivo de 17/12 com 50 testes Rust do Core, 14 de lançamento, 14 do painel e 4 do relatório, além do terminal em PTY, Clippy e builds release. CLI, painel e encaminhamento pela CLI exibiram 0.6.2 (build 15). Logs locais de 125522.mJh7hLmT a 125705.HD4FBYVx.

Reprodução em zsh enquanto os quatro lotes originais estiverem retidos.

```sh
rustc --edition 2024 -O -D warnings tests/support/readiness_bench.rs -o target/readiness-byte-bench
target/readiness-byte-bench target/differential/suites/m06/*{684ed2bd37,52a2c2581a,2712b125ce,2bd48e055d}/v6-public/activity-*/managed.stderr
```

### Verificação de artefatos em blocos

17/12, investigação a partir de 9dadce6. system_profile::verify lê até 64 MiB mais um byte em Vec antes de calcular SHA-256. role_apex::stage usa o mesmo caminho para os quatro contêineres e para os objetos da árvore clonada. app_snapshot::project e package_cache::preserve repetem a leitura integral. package_cache::matches exige o tamanho original até 1 MiB e visual_request::verify_apk exige tamanho original até 16 MiB. Manter os bytes em boot_files e snapshot quando usados para a própria escrita. Nenhum hash prévio substitui a leitura do descritor atual.

Plano do build 17 com AET-134 e 148. Usar SHA-256 incremental em shared/algorithms/digest.rs, memória de leitura de até 64 KiB, EOF obrigatório, no máximo um byte além do limite, repetição de Interrupted e propagação de falha de E/S. Preservar os limites por chamador, a autorização do volume, os metadados e o erro de cada contrato. Reverter retornando ao Vec nos consumidores afetados se houver divergência. Testar vazio, fronteira de bloco, múltiplos blocos, excesso, truncamento, alteração final, leitura curta e falha. Comparar digest e tempo com controle anterior em ABBA nos quatro contêineres fixados de role_apex.lock, com build otimizado, mesmo Mac e blocos efetivamente lidos. Verificar os caminhos reais da CLI em lote seletivo. Não extrapolar o tamanho do buffer para RSS ou custo global.

[ABBA do build 17](evidencias/141/digest17.jsonl) com macOS 27 ARM64 e rustc 1.100.1 release. Dez leituras de cada contêiner por variante em cinco ciclos, 80/80 hashes iguais aos fixados. Total de 77.618.345 bytes por conjunto. Soma das médias 66,599 → 53,489 ms, redução local de 19,7%. A memória solicitada para o buffer da nova leitura ficou limitada a 65.536 bytes por verificação. [Duas amostras de carga](evidencias/141/digest17-load.jsonl) sem compilador ou Studio observados.

| Contêiner | Mediana anterior em ms | Mediana em blocos | p95 anterior | p95 em blocos |
|---|---:|---:|---:|---:|
| adservices | 18,408 | 13,843 | 29,814 | 18,982 |
| extservices | 22,156 | 18,772 | 33,064 | 29,534 |
| permission | 16,801 | 13,909 | 29,770 | 36,760 |
| tethering | 3,993 | 3,433 | 16,022 | 3,748 |

O p95 por posto é o maior valor de dez. Permission teve um máximo maior com blocos. A redução estrutural de memória de leitura independe da dispersão. Sem conclusão de latência global. Reproduzir com `cargo build --locked --release --features keystore --example profile_digest` e `target/release/examples/profile_digest`. Validação seletiva de 54 testes Rust, 14 do dashboard, sete do relatório, Clippy e formatação, logs locais 132529.yE9S6smj a 132640.j2PXkA9w e 132646.JxFNwYQb.

[CLI 74e1313094](evidencias/141/74e1313094.jsonl) · 3/3 em 193,416 s, Counter instalado e temporário, 132654.bsX2Oc9x. [Carga](evidencias/141/counter17-load.jsonl) com compiladores em 166/175 amostras, pico agregado 355,2%. Não atribuir a variação total ao build ou ao Studio.

## Plano de reuso por geração em 17/12 (base 27b925a)

O build 24 preserva o cache só em Preview. No temporário 58fd7a577c as cinco sessões coletaram novamente o certificado de framework-res. Os três preparos gastaram 467, 426 e 433 ms no scanner segundo managed.stderr. A abertura de installd em binder_grants::Session::configure ocorre sob o lock do volume em session.py e antes de managed::Plan publicar o perfil. Reaplicar aí a decisão de package_cache::prepare, vinculada ao diretório do catálogo e ao APK verificado. Falta de cache volta ao scanner, divergência de identidade interrompe. Conferir a previsão contra o conjunto exato de coletas. Não dispensar a fila e o commit de settings, inclusive no terceiro preparo.

role_apex::stage já verifica os inventários antes de publicar a árvore. Fixar nessa passagem as linhas de JAR e os hashes JNI que app_snapshot::create consumirá. Recusar manifesto trocado mesmo se um novo hash acompanhar o arquivo. Verificar os clones destinados ao outro processo. A posse termina com a geração. Não compartilhar autorização em update, remoção ou entre volumes. Preservar checks de signer, UID, CE, alterações no mesmo inode e substituição por rename em visual_request. Sem cache global nem alteração em AOSP ou no oráculo LAB. Reversão em sessão nova com as projeções e o scanner do build 24.

Matriz antes da primeira execução. Medir chamadas e bytes das leituras SHA, tempo separado de preparação, APEX, scanner, escrita de settings e projeção do app, faltas e I/O nos limites dos processos. Comparar instalação, três preparos e abertura, e controle instalado com reuso desativado e ativo. Manter separados custo de parede, CPU, resíduo de spans e leitura física. Negativas locais para geração/volume, manifesto e clone adulterados, hash, link, falta e frescor. Executar juntos os contratos de activity, digest, package, cliente e dashboard, os oráculos do adaptador e Counter real instalado e temporário. Após o lote corrigir em conjunto, repetir apenas afetados e bloqueados, depois repetir toda a matriz da tarefa. Integração global M06/M05/M00 reservada ao encerramento. AET-135 e a próxima migração de espera do cliente aguardam.

### Implementação e primeira bateria do build 25

O Core vincula a decisão a um único volume e à geração do supervisor. A preparação mantém o descritor de base.apk que gerou o catálogo. Sob o lock do volume, antes de iniciar installd, compara novamente proprietário, código, dispositivo e inode. O controle privado de installd devolve no preparo dois bytes limitados antes do PID. Catálogo e EOF permanecem inalterados. A abertura mantém a confirmação por geração. O servidor exige a decisão antes de oferecer os metadados e ignora a variável herdada. Ausência de cache usa o scanner. A previsão 1 permite o cache do parser e exige nova coleta de certificado. A previsão 2 exige também o tempo confirmado por packages.xml com réplicas íntegras. Cada reabertura começa sem decisão. Nenhuma VM ou autorização persiste para economizar validação.

Os nomes dos sete JARs vêm do classpath. Os hashes e a geometria vêm do inventário efetivamente projetado por role_apex, pois a imagem base difere em três hashes. app_snapshot compara as linhas com a cópia fixada em memória e verifica os clones, inclusive as duas bibliotecas JNI pelo lock de conectividade. A verificação do worker permanece independente. O contador SHA inclui leituras até EOF, inclusive o byte de controle quando aplicável. Cada etapa usa o tempo de parede e a contagem de bytes da própria thread. CPU, faltas e I/O do Core abrangem o processo inteiro durante a etapa. Os vetores io e drain registram, nessa ordem, chamadas de leitura, bytes lidos, mapeamentos e bytes mapeados arredondados à página. Não somar esses dois vetores cumulativos. Os dois limites são o retorno do construtor do PM e a drenagem, ausente na instalação. As amostras concorrentes são diagnósticas. Nenhum contador libera trabalho.

Primeira execução 144332.sa7qm0YQ a 145145.2iyQrYEx, cliente nativo 145106.nwjeIMXz, CLI [7220ecfd89](evidencias/141/7220ecfd89.jsonl) 3/3. Leituras independentes encontraram três falhas mesmo com saída zero dos processos. A instalação não passa pelo drain (145304.xo94rlC7). A amostra do servidor precedia a declaração de PID (145403.K2XWaRCT). Em d7c433de a criação do app antecipou em 25,966 ms a observação de saída do shell (145401.8aIRa2Sm). O Rust publica o início na criação, mede PM separadamente e aguarda o sucesso do shell antes de publicar o worker. Mantida a sobreposição da projeção. O limite de quatro segundos cabe no timeout de cinco do canal. Falha ou desconexão não libera o processo.

Repetição específica 145552.CW9N4bPu, [35fa211a0c](evidencias/141/35fa211a0c.jsonl) 2/2 e 145836.nXCddEus. Os leitores de prontidão e lançamento passaram (145905.AYo3z5ES e nnUM9Hs8). A escrita em partes de uma linha DSO intercalou com logcat em bad2ed96 (145903.fdug7KMk). Formatação antes da escrita, linhas completas obrigatórias e análise individual no jq. Repetição sem cache 150046.HfsKV8bW, leitura corrigida 150120.kd9N0o8S. Preservados os logs anteriores.

Segunda execução 150128.HoDjAyMR a 150456.93KBZ3WQ. No perfil nativo, 61/62. Durante o cancelamento, a fixture criou um dd fora do processo diretamente supervisionado e ele abriu dispatch durante a remoção do diretório (errno 66). O mesmo caso passou no perfil padrão. [d8f1c58a6b](evidencias/141/d8f1c58a6b.jsonl) 3/3 em 166,387 s, [sete sessões](evidencias/141/reuse25r.jsonl) e [cinco controles instalados](evidencias/141/installed25r.jsonl) com relatórios aprovados. O segundo e terceiro preparos tiveram 36 leituras e 133.400 bytes de APK até o fim de StartPackageManagerService, mas scanner de 345 e 1.720 ms na mesma máquina. Separar a redução de operações da dispersão de latência.

Correção exclusiva da fixture. Usar exec para que o leitor do sinal de despacho em cancelamento seja o próprio filho supervisionado. Manter o caso de recusa após o despacho e exigir o encerramento do canal sem confirmação. O mesmo teste isolado passou nos dois perfis, 151153.GlV5eKjY e 151305.lqFC1QLA. Repetição integral da matriz da tarefa iniciada em 151430.IppORjuf.

Terceira matriz 151430.IppORjuf a 151736.vDkPA2uM, todos os controles locais aprovados. SHA-256 da CLI padrão b4656f3900bc14a99d9484bf8786e227e28c36f8d98a24faaf5eafa310300a42 e do cliente experimental da mesma candidata da segunda matriz da2d906e454c75f562eb5562f7d8c9101dbe380754903f27d9560096c4407cb0. [Seis aberturas diretas](evidencias/141/installed25f.jsonl) e seus relatórios passaram (152603.JGz4ePq5, 152604.LmLg7E9C e 152604.4qqHj4Jl). Lote [d3dc6c12f0](evidencias/141/d3dc6c12f0.jsonl) 2/3. Assinatura, instalação e primeiro preparo chegaram à retirada, mas o contrato de áudio da reabertura recebeu uma única ocorrência de screen_state=on. Segunda e terceira preparações e apresentação temporária ficaram bloqueadas. [Investigação da AET-140](140-servicos.md#áudio-na-reabertura-temporária).

Repetição isolada [72db322c1b](evidencias/141/72db322c1b.jsonl) 2/2 em 117,926 s com o mesmo executável, sem modificar a contagem exigida. [Cinco sessões](evidencias/141/audio25verify.jsonl) e quatro relatórios aprovados 165130.bVRU20Ku a 165132.Pog1M6Ma. A repetição não prova resolução da intermitência.

Protocolo para completar dez controles de cada configuração do scanner em aberturas instaladas com ART. Mesma dupla de binários, mesmo volume, macOS ARM64, jornada completa e hold 1, sem purgar o cache do host. Cinco blocos com reuso confirmado, controle sem reuso duas vezes, revalidação e reuso confirmado. Cada abertura cria um processo novo. O controle AETHER_COUNTER_COLD_SCAN=1 sob -l impede a preservação dos tempos dos pacotes, sem alterar o APK ou a verificação do worker. Distinguir a primeira revalidação (1) de reuso confirmado (2) e ausência de concessão (0). Conservar todas as tentativas. Usar os blocos r, f, g, h e i, nativo e suíte fora do comparativo. Não usar o número de leituras do scanner como estimativa de economia global.

## Resultado do build 25

0.6.4+25 identifica nova candidata executável da mesma versão, com diagnóstico e reuso internos, sem nova capacidade pública. Base 27b925a. Repetição da matriz após o temporário isolado, logs 165142.VBeBBtUY a 165158.nJ65ARFL. Os 22 comandos passaram. Perfis Rust nativo e padrão com 62 e 68 casos sobrepostos, dashboard 13+16, seis grupos do adaptador e oráculos com 15+11+18+11+4+7 casos. Clippy, formatação, quadro e versões aprovados. PTY 170001.h0rconbA, modos normal, compacto e inline, perda do terminal e atualização automática. Reutilizado o binário nativo conferido por hash. A CLI pública continua com o cliente ART.

[c004765ed8](evidencias/141/c004765ed8.jsonl) passou 3/3 em 140,296 s. [Sete sessões](evidencias/141/reuse25g.jsonl), [prontidão](evidencias/141/readiness25g.jsonl), [lançamentos](evidencias/141/launch25g.jsonl) e [custos](evidencias/141/counter25g.jsonl) conferidos, 165513.CwQGqHHd a 165515.rQ1z3izt. Instalação com scanner, três preparos com quatro diretórios preservados, decisão 1, 2 e 2 respectivamente, lançamento com 2. Nenhum preparo despachou app. Mantida a validação do conjunto exato de certificados, da fila e dos registros selados. Nenhuma mudança no oráculo de áudio. A repetição da matriz passou depois da falha d3dc6c12f0. A intermitência continua registrada.

### Medições no Counter instalado

[Resumo por regime](evidencias/141/summary25.jsonl), execução 170007.UDp53t68. Cinco blocos, mesmo executável, cliente ART, hold 1, -l. Os relatórios de lançamento confirmam o perfil Binder e 16 filhos recolhidos por abertura. Os índices são as últimas cinco linhas de cada bloco, excluindo a abertura experimental que antecede o bloco f. Não confundir com retorno a um processo quente. Nenhum caso sem instrumentação nesta comparação.

| Configuração | Aprovadas | Scanner min / mediana / p95 em ms | PM mediana em ms | Leitura APK chamadas / bytes | APK + cache em bytes | Mapeados de APK em bytes | Mediana / p95 até Metal em s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Sem reuso | 10/10 | 696 / 1.018 / 3.611 | 2.831,5 | 110 / 692.500 | 809.000 | 59.949.056 | 25,899 / 64,991 |
| Revalidação | 5/5 | 249 / 349 / 1.268 | 2.028 | 50 / 141.692 | 609.132 | 18.759.680 | 15,200 / 96,732 |
| Confirmado | 10/10 | 239 / 252 / 961 | 1.429 | 36 / 133.400 | 600.840 | 18.759.680 | 13,343 / 44,843 |

p95 por posto, nestes tamanhos o máximo. As leituras acima são do convidado até o retorno de StartPackageManagerService. As leituras de APK e cache do parser caíram 208.160 bytes (25,7%). O Core separadamente processou 13.365.440 bytes adicionais em nove verificações SHA com mediana de 19,829 ms para a etapa. A projeção APEX continuou com 172.830.936 bytes nas verificações em blocos. A projeção do app verificou 3.413.757 bytes. A escrita de settings permaneceu obrigatória, com medianas de 165 e 155,5 ms no controle e no reuso confirmado. Não inferir ganho de I/O global. A carga variou e o p95 de apresentação da revalidação excedeu o do controle. O aceite de desempenho segue aberto.

Reprodução com os binários identificados acima. Executar `target/release/aether test m06 --only v6-public --only v6-temporary` e os blocos de `target/release/aether run dev.aether.probes.counter -l --hold 1` com o controle nas posições 2 e 3. Para cada bloco na ordem das sessões, executar `sh tasks/evidencias/141/reuse.sh <diretórios>` e `cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example launch_cost -- <diretórios>`. Em tasks/evidencias/141 executar `jq -nce -f compare25.jq {installed,timings}25{r,f,g,h,i}.jsonl` com expansão de chaves.

Próximo trabalho na AET-141. Avaliar a segunda verificação dos quatro APKs já clonados por system_profile, sem aceitar troca de arquivo, de conteúdo no mesmo inode ou do manifesto. Examinar o custo em bytes de todas as fronteiras. O fechamento exige invalidação de atualização e remoção sob concorrência, paridade integrada, comparação sem instrumentação e critérios comuns. Não declarar ganho de latência global.

## Plano do build 26 · base 3ae77c3

Em activity::session, system_profile::stage publica quatro clones e hashes antes de role_apex::stage e boot_files::stage. Estes completam o manifesto, sem ler os quatro APKs. No perfil hospedado session.py:3504–3568 trava o volume e solicita C (Preview) ou o preparo de installd (Prepare). Só depois managed::Plan libera o servidor. package_cache::preserve repete o SHA para decidir sobre o mtime do diretório. Os 13.365.440 bytes incluem blobs do cache que continuam obrigatórios. Comparar a soma system + cache, sem atribuir o total ao trabalho duplicado.

Reservar diretórios e linhas do manifesto, reter descritores de origem e destino por geração após boot_files, clonar exclusivamente e autenticar no pedido sob lock. Conferir manifesto, origem, diretórios e cópias novamente no fim da decisão. Recusar alteração, troca concorrente, remoção, links, dono divergente e replay. Cache ausente, vencido, incorreto ou desligado exige publicação íntegra e scanner. Instalação e LAB conservam a ordem anterior. Evitar confiar só em timestamps ou mover o lock para outro processo. Falha descarta a geração antes de managed. Reversão conjunta no Core para dupla conferência em nova sessão.

Matriz no mesmo Mac com os pins de package_cache.lock e Counter instalado e temporário. Exercitar os negativos acima, as duas features, dashboard e PTY, contrato do adaptador, abertura nativa, v6-public e v6-temporary. Cinco blocos quente/frio/frio/renovação/quente. Exigir quatro hashes a menos no total quente, zero perda de integridade no frio, mesmas decisões, leituras, faltas, entrega Metal e drenagem registradas. Critérios globais de desempenho permanecem na consolidação.

### Correção da publicação do manifesto

No primeiro lote, 63 e 69 testes Rust passaram, mas a abertura nativa 1ed045a3 e os dois casos de b270e9f572 falharam antes do cache. Os processos manager de 1ed045a3, 4cd30200 e eef7c152 registraram ENOENT. A investigação inicial não considerou que tests/differential/bionic_resources.rs::publish_snapshot_except abre e lê todo file anunciado para cada consumidor antecipado. O preparo de mounts usa o conjunto de partições, que já contém /system. Reter também as linhas file e fs dos quatro arquivos no Core. Depois de conferir as cópias e a versão original do manifesto, publicar a versão completa por rename atômico antes de responder ao adaptador. Os leitores anteriores permanecem com a versão inicial coerente. Conservar a verificação integral de cada entrada pelo consumidor.

### Controle de repouso e repetição

A seletiva nativa d86ce3cb e 95bc1f6bb2 passaram após publicar o manifesto completo. Repetição da matriz com 77a35e86, 9356214bee 3/3 e PTY aprovados. Primeira série de medições d–h com 20/25 aberturas concluídas. [Tentativas dos blocos incompletos e repetições](evidencias/141/interruptions26.csv). O macOS registrou tela desligada às 17h25min20s, repouso às 17h25min53s, ativações parciais e retorno da tela às 17h41min56s. Em 95e500d7, d29c4684 e 65903d65 o apresentador encerrou na linha 329 sem quadro inicial. Em d256f44e encerrou na 579. Em 81c05d36 o sinal ao worker falhou antes da janela. Os cinco casos tinham recebido a decisão esperada do cache. Não contar as interrupções como sucesso. Para a repetição com janela ativa, impedir repouso ocioso temporariamente com caffeinate -di, sem alterar os timeouts.

Seletiva com duas aberturas quentes, duas frias e renovação. Quatro passaram. Na segunda quente, 48727d3d, managed terminou em linux/binder.rs com publicação de parcel indisponível. O adaptador expirou após 180 s. O espaço chegou a menos de 400 MiB durante o lote. Após limpeza de cache incremental e objetos intermediários, 2,1 GiB livres. A falha não distingue reserva inválida, extensão indisponível ou erro de escrita em android/binder::publish. Não há diagnóstico que permita atribuí-la ao disco. Repetição isolada 3fc7470d aprovada. Manter a intermitência aberta e distinguir o erro de publicação na próxima investigação de Binder. Sem alteração de contratos ou descarte da série interrompida.

## Resultado do build 26

Aether 0.6.4+26. CLI padrão dd080e46fdae4303ff962aa348e2ec6f1299783c0e5e702e695faaf3a2f84666, cliente nativo 15c9e219a29063befef5b212a957f65ad470c212eae6111fe2945dd9c0cf8bde. Em Prepare e Preview o Core verifica cada clone uma vez sob o lock. Vincula a decisão ao volume, à sessão, ao manifesto e aos descritores de cada APK. Confere a versão do código instalado antes do despacho. O scanner ainda opera sem cache. O modo de instalação mantém as 11 verificações iniciais. A substituição do manifesto é atômica. As conferências de versão antes e depois da publicação dos clones não impedem escrita externa posterior.

Após as seletivas, lote de 17h50min47s, 63 testes do perfil nativo, 69 do keystore, 29 do dashboard, adaptador, Clippy, formato, quadro, [cliente nativo e visual](evidencias/141/launch26i.jsonl), [9317699a29](evidencias/141/counter26i.jsonl) 3/3 e terminal virtual com atualização ao vivo. [Prontidão](evidencias/141/readiness26i.jsonl) e [contadores](evidencias/141/reuse26i.jsonl) incluem as três preparações com quatro diretórios preservados. Cada uma manteve a escrita de settings.

[Repetição integral j–n](evidencias/141/summary26.jsonl) com o mesmo protocolo do build 25. 25/25 sessões distintas, apresentação confirmada, 16 processos recolhidos em cada. Nenhuma das 385 amostras de carga registrou aether-studio ou compiladores monitorados. Mac em bateria. Frio significa parser desligado, sem limpeza do cache de páginas do host. Medidas em ms, exceto a apresentação em segundos. p95 por posto.

| Regime | n | Scanner mín / med / p95 | PM med | Leituras APK | Bytes APK e parser | Faltas servidor med | Metal mín / med / p95 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Frio | 10 | 669 / 678,5 / 686 | 1.906,5 | 110 | 809.000 | 44.885,5 | 12,709 / 13,349 / 22,989 |
| Renovação | 5 | 236 / 240 / 268 | 1.461 | 50 | 609.132 | 43.287 | 12,248 / 12,879 / 13,612 |
| Confirmado | 10 | 230 / 235 / 280 | 1.361 | 36 | 600.840 | 43.536 | 12,029 / 12,827 / 14,504 |

[System e cache somados](evidencias/141/hashes26.jsonl). No quente e na renovação, 20 → 16 objetos, 62.282.638 → 49.268.138 bytes de SHA e 983 → 778 chamadas incluindo EOF. Os 350.940 bytes acima do frio correspondem aos blobs verificados. No frio os dois builds processaram 48.917.198 bytes em 764 chamadas. Na mediana quente, duração somada de 206,510 → 156,478 ms e faltas do supervisor de 42 → 49. O custo de vincular os descritores após boot_files está fora desses dois temporizadores. As séries dos builds ocorreram em horários diferentes. A redução determinística de leituras não demonstra ganho global de latência. O tempo até Metal inclui outras etapas e os intervalos se sobrepõem. AET-141 permanece aberta para isolar o custo do consumidor de JARs e DSOs, quantificar CPU exclusiva e verificar invalidação durante a publicação e o aceite integrado.

Reprodução em tasks/evidencias/141 após coletar os blocos como no build 25, incluindo a carga externa por segundo.

```sh
jq -nce -f compare25.jq {installed,timings}26{j,k,l,m,n}.jsonl
jq -nce -f hashes26.jq installed{25r,25f,25g,25h,25i,26j,26k,26l,26m,26n}.jsonl
```

## Plano do build 27 · base 279d189

Fluxo em binder_services::Service::prepare → src/hosted.rs → m03::child → launch. A hipótese inicial colocava ambos antes do lock. A ordem observada no lote abaixo corrige essa hipótese. Em m03.rs:3545 e 4018, publish_binder_session_snapshot chama bionic_resources::publish_snapshot_except, que lê integralmente cada file imutável e valida seu SHA antes de publicar o descritor. O perfil do servidor em 2218 e as imagens independentes do shell e do app precisam dos próprios artefatos. scan_io só começa com a publicação do framework no servidor. Logo seus contadores não medem os dois leitores anteriores.

[Dependências ELF](evidencias/141/native_dependencies.tsv) · nome, quantidade de entradas, fecho do manager, fecho do provider. llvm-readelf -d do NDK 29.0.14033849 nos dois executáveis, libvintf, libtinyxml2, bibliotecas system/lib64, apex/*/lib64 e runtime/lib64/bionic da sessão 418cbfac e nos dois linker64. A primeira leitura sem linkers acusou ld-android.so ausente. Os SONAME foram confirmados nos dois interpretadores. Aplicar [native_dependencies.awk](evidencias/141/native_dependencies.awk) sobre os dois stdout originais 180346.nnamMwtK e 180420.avPaxlxh e ordenar em locale C. Unir homônimos superestima o fecho. A inspeção estática não cobre dlopen. O provedor de tests/fixtures/system-server/apex_service.cpp usa o inventário de APEX e o contrato Binder. Não remover contêineres, inventário, aliases de libc, linker, propriedades, políticas ou a conferência de cada arquivo entregue.

Planejar a projeção só nos dois perfis hospedados nativos. Retirar JAR, DEX, APK e bibliotecas específicas do ART e dos módulos Java não usados no fecho. Manter libbase, libc++, bibliotecas do sistema e ICU. Não alterar o manifesto compartilhado nem criar um cache de confiança. O laboratório continua integral. Contabilizar por processo os arquivos omitidos, JARs, DSOs e bytes lidos antes da publicação, só com diagnóstico. Negar alias para arquivo omitido. Testar separação dos papéis, ausência de abertura do arquivo omitido e recusa de digest alterado nos mantidos. Exercitar troca da cópia entre verificação e publicação. Reversão em nova sessão com a leitura integral. Não mudar semântica de memória ou W^X.

Matriz após implementação. Testes em ambas as features, binário, dashboard e PTY, adaptador e controle diferencial compilado. Incluir only_long_work_is_bitten, que falhou no lote externo M05 77c6264ffa sem identificar a causa. Sem repetir o marco. Cliente nativo e CLI instalada e temporária, comparar contadores por leitor, manter previsões exatas do scanner, escrita de settings, retirada de todos os workers, prontidão e apresentação. Em caso de falha isolar e repetir a matriz após correção. Deixar a comparação controlada de latência para o conjunto de medições da tarefa sem extrapolar as leituras para ganho de tempo.

## Resultado do build 27

Aether 0.6.4+27 em macOS ARM64. SHA-256 padrão 05b905be1d53d1a215ba56d137d9013a6733698c40937a83d1261c4effb63003 e cliente nativo d6b63b32830b238cc2296f8f3ae27521618be8ae324b8a3046acd4c0ab334e59. A seleção em src/hosted.rs é local aos dois processos. O leitor comum não abre os arquivos excluídos e não publica o respectivo fs. Recusa alias que mencione uma exclusão. As áreas de propriedades continuam no fluxo próprio. As verificações de cópias do Core agora cercam a publicação do manifesto. Os testes provocam troca por arquivo idêntico, gravação e remoção depois da leitura do clone, antes da decisão final. O manifesto inicial permaneceu intacto.

Cliente ec87ce7f e CLI 7e37dbe46a 3/3. A primeira auditoria 185102.3JEJsmlS previu 51 exclusões para o provedor e encontrou 55. Em Prepare e Preview o evento worker.manager.started antecede a decisão do cache. O worker.provider.started ocorre depois de installd, conforme session.py:3558 e 3627. Só o manager recebe o manifesto sem os quatro APKs. Na instalação, os dois recebem a versão completa. A [auditoria em Rust](evidencias/141/native_snapshot.rs) passou a exigir essa ordem por sessão, com contagem exata conforme a fase. [Seletiva](evidencias/141/projection27a.jsonl) aprovada nas mesmas sete sessões.

Repetição a partir de 185124.xLWykw71. Passaram os 63 casos selecionados nativos, 69 keystore, dois casos no binário em cada perfil, watchdog isolado, 29 testes do dashboard, PTY com live updates, adaptador, Clippy e formatação. O alvo diferencial compilou sem executar Android. [Cliente nativo 89839034 e apresentações](evidencias/141/launch27b.jsonl), [CLI 8d932b37c1](evidencias/141/counter27b.jsonl) 3/3, [prontidão](evidencias/141/readiness27b.jsonl) e [scanner](evidencias/141/reuse27b.jsonl). As três aberturas recolheram 16 processos cada. A escrita de settings na abertura pública levou 942 ms. A primeira apresentação variou entre 8,014 e 18,309 s. As 101 amostras externas não registraram Studio ou compiladores monitorados. Sem inferência de ganho de latência.

[Contagem final](evidencias/141/projection27b.jsonl) · 14/14 conferências em sete sessões. Cada processo deixou de ler 19 JARs (18.248.088 bytes), 20 DSOs (22.717.112 bytes), os DEX e os APKs sem consumidor. Ficaram 35 DSOs com 13.739.840 bytes em cada processo. Os números abaixo representam bytes lógicos de arquivos imutáveis do manifesto, sem inventário avulso, contêineres ou propriedades mutáveis. A coluna integral é reconstruída pelos tamanhos de arquivos da mesma sessão. A coluna observada conta os bytes efetivamente verificados pelo leitor.

| Fase | Leitor | Integral estimado | Observado | Omitidos |
|---|---|---:|---:|---:|
| Instalação | cada | 178.471.337 | 44.580.015 | 55 |
| Preparo | manager | 165.587.909 | 44.711.087 | 51 |
| Preparo | provider | 178.602.409 | 44.711.087 | 55 |
| Abertura | manager | 165.588.263 | 44.711.441 | 51 |
| Abertura | provider | 178.602.763 | 44.711.441 | 55 |

Reproduzir com os perfis do build 26. Compilar com `rustc --edition 2024 -D warnings tasks/evidencias/141/native_snapshot.rs -o target/native_snapshot27` e passar os diretórios activity-* das duas rotas e do cliente nativo ao auditor. Não deduzir I/O físico nem CPU exclusiva das durações. Permanecem as leituras integrais dos contêineres, os consumidores ART e a comparação controlada de custo.

## Plano do build 28 · base 8d0e30d

Em m03.rs:956–1020, 2232 e 4036 o provedor e o SystemServer materializam separadamente os cinco contêineres identificados por SHA. ART tem 42.332.160 bytes e os módulos permission, extservices, adservices e tethering têm 23.763.013, 24.535.612, 22.611.451 e 6.708.269. O Core também valida os quatro módulos antes da projeção em role_apex.rs:172. Cada publicação tem consumidor e instante próprios. Manter a conferência integral em cada processo, o inventário, a ordem e as permissões. Não passar confiança pela identidade do caminho. verified_classpath_file já lê em blocos de até 256 KiB. Em publish_connectivity_native, StatsD, JNI, recursos, Binder e serviços, há casos de fs::read seguido de nova abertura. Em HWUI, assets, APK instalado e arquivos do manifesto Bionic, há buffers de tamanho integral.

Unificar no worker Rust a leitura até EOF com SHA-256 em até 64 KiB, versão de arquivo estável, caminho sem link final, tamanho exato quando fixado e retorno do mesmo descritor rebobinado. Reutilizar o digest de shared e a conferência de metadados da plataforma. Preservar política de cada chamador, inclusive a alternativa de package-clock, RELRO, controles de tamanho e somente leitura. Nenhuma mudança em mapeamento, execução ou política de cache. Medir chamadas, bytes, teto do buffer, faltas e CPU por processo no diagnóstico completo, separando APEX de classes e bibliotecas. Conservar o controle por revisão em sessão nova.

Matriz. Entradas próprias vazias, parciais, limite, byte final, extensão, truncamento, substituição, link, diretório, digest diferente, pinos alternativos e descritor rebobinado. Compilar o controle diferencial e os perfis com e sem keystore. Repetir a matriz do build 27, incluindo PTY e auditoria dos serviços. Para cada sessão validar cinco contêineres no provider e cinco no servidor, total exato por processo e limite real de leitura. Confirmar projeções, coletas, fila, entrega e retirada. Não considerar volume de SHA como I/O físico, máximo de buffer como RSS ou tempos instrumentados como aceite de desempenho global.

### Primeiro lote e seletiva

Em 190221.EP3nXxlo faltou espaço ao montar o rlib do binário nativo. Em 190301.xyZxSLJj a escrita de fingerprint do controle diferencial falhou pela mesma causa. Até a escrita de exit.txt do segundo caso falhou. Ambos contam como falhas. Limpeza de objetos de compilação e cache incremental locais, sem apagar sessões. Cliente nativo 20a88829 e abertura instalada aprovados. No temporário de e83c0e6a18, 8678b4e4 apresentou quatro quadros, perdeu o quinto em android_window.swift:579 e encerrou antes da drenagem. A auditoria de drenagem recusou o resultado. A tela tinha bloqueio de repouso ocioso. Sem causa isolada para a falha gráfica. O [primeiro inventário](evidencias/141/artifact28a.jsonl) mostrou também que env_clear mantinha o app e o shell ART fora da instrumentação. Habilitar só AETHER_TEST_ARTIFACT_IO quando o Core tem diagnóstico completo nesses processos. Não repassar o ambiente do supervisor.

Testes do binário nativo 190827.SuEsz742 e compilação diferencial 190839.yzzyQESv aprovados isoladamente. [Seletiva de v6-temporary](evidencias/141/artifact28s.jsonl) em 7026260fba passou com as cinco sessões, contadores e drenagem. Não alterar limites do apresentador. O shell nativo dispensa ART e não deve gerar registros da leitura de classes.

## Resultado do build 28

Aether 0.6.4+28, macOS ARM64, Android 15, Counter. O worker Rust em src/core/app/worker/artifact.rs entrega o descritor conferido desde o início, após verificar SHA-256 até EOF, tamanho e estabilidade dos metadados. O buffer de leitura do ART passou de 42.332.160 para 65.536 bytes. A área de preparação continua responsável por impedir escrita depois da entrega. Os consumidores mantêm permissões, pinos e RELRO.

Repetição após a seletiva, a partir de 191013.nmNXhgHi. Cliente nativo fac2b7fb e CLI padrão d1395216fd (v6-build, v6-public e v6-temporary 3/3) aprovados. Formatação, Clippy, compilação diferencial, adaptador, testes locais e PTY 191305.mKnjYC7T passaram. Foram 72 casos com keystore, 66 nativos, 3 sem recursos opcionais, watchdog isolado, 3 do binário por perfil e 29 do dashboard, com sobreposição entre seleções. Controle diferencial apenas compilado. CLI padrão restaurada.

[Leituras](evidencias/141/artifact28b.jsonl) em sete sessões. O provedor e o SystemServer verificaram cada um cinco APEX, 119.950.505 bytes e 1.838 chamadas incluindo EOF por sessão. Nenhum pedido excedeu 64 KiB. Medianas de CPU do processo nas janelas de leitura de 64,04 e 57,87 ms, respectivamente, ambas com mediana de zero faltas. O SystemServer conferiu também 32 entradas de classes e 77 bibliotecas. Nas três aberturas o app verificou 23 entradas de classes (92.331.533 bytes), 217 bibliotecas (69.914.624 bytes) e um APK de 8.594 bytes por vez. O instalador ART participou de seis sessões. O cliente nativo dispensou ART. Esses contadores medem bytes lógicos e CPU do processo durante a verificação. Não medem RSS nem tráfego físico.

[Projeções](evidencias/141/projection28b.jsonl), [reuso](evidencias/141/reuse28b.jsonl), [prontidão](evidencias/141/readiness28b.jsonl), [abertura](evidencias/141/launch28b.jsonl) e [Counter](evidencias/141/counter28b.jsonl) conferidos. Instalada, temporária e nativa chegaram ao Metal em 8,860, 8,730 e 8,581 s, apresentaram 7, 6 e 7 quadros e recolheram os 16 processos em cada abertura. As 81 amostras de carga não detectaram Studio nem compiladores monitorados. Sem conclusão de ganho global ou de resolução da falha intermitente do quinto quadro.

Reproduzir a auditoria com os registros locais de diagnóstico completo da repetição.

```sh
sh tasks/evidencias/141/artifact_io.sh target/differential/suites/m06/*d1395216fd/v6-*/activity-* target/differential/activity-fac2b7fb*
```

AET-141 aberta. Confrontar bibliotecas e classes publicadas com uso real por consumidor antes de propor novas reduções.

## Plano do build 29 · base 6aa4871

No app visual, m03::publish_activity_hwui percorre as 377 linhas de art-images.tsv e procura em 394 linhas de window-manager-files.lock para cada um dos 195 nomes de activity-hwui.lock. Há caminhos com várias versões no catálogo geral. Indexar em uma passagem por catálogo no worker, rejeitar ausência e ambiguidade apenas nos nomes pedidos, preservar ordem, fonte i18n, SHA, RELRO e permissões. Comparar a seleção completa com a busca anterior e medir a pesquisa isolada. Não persistir o índice entre sessões. Reversão local pela seleção anterior.

Aberturas bem-sucedidas em Descriptors::open_inner, leituras entregues em descriptors/mod.rs e mapas em memory/syscalls.rs já têm nome canônico. Antes de launch_worker_with_trace, congelar só para diagnóstico completo do app os nomes exportados de HWUI, outras DSOs, JAR e DEX. Amostrar contagens distintas e totais em streams::write nos marcadores observing e destroyed, sem publicar nomes, sem usar o sinal para decisões. Não inferir dispensabilidade de uma ausência. Manter fechamento DT_NEEDED e controles anteriores.

Matriz do build 28 com inventário das 195 bibliotecas, classes e demais DSOs, grupos disjuntos, aliases, repetição, ausência, ambiguidade, contadores monotônicos e exclusão de caminhos sem exportação. Comparar instalada, temporária e cliente nativo sem assumir cache físico frio. Medir somente a pesquisa de catálogo em pares com resultado idêntico. Manter os controles de publicação, drenagem e PTY.

## Resultado do build 29

Mac ARM64, Android 15, Aether 0.6.4+29, base 6aa4871. [Catálogo](../tests/differential/hwui_catalog.rs) por worker. O [microbenchmark](evidencias/141/catalog.rs) alternou a ordem em [20 pares](evidencias/141/catalog29a.jsonl) com seleção idêntica dos 195 nomes, pinos e fontes. Busca anterior com mediana 2,986 ms, intervalo 2,898–3,239 ms, p95 3,198 ms. Índice com mediana 0,073 ms, intervalo 0,062–0,120 ms, p95 0,084 ms. Percentil por posto superior. A janela inclui montar o índice e selecionar as linhas. Exclui abertura, digest e publicação.

[Contadores do convidado](evidencias/141/visual29a.jsonl) iguais na instalada, temporária e nativa, desde observing até destroyed. A tabela mostra arquivos distintos exportados antes da entrada no convidado e chamadas acumuladas com sucesso. O_PATH excluído das aberturas, EOF incluído nas leituras. O volume mapeado soma comprimentos, inclusive remapeamentos.

| Grupo | Publicados | Abertos | Lidos | Mapeados | Aberturas | Leituras | Bytes lidos | Mapas | Bytes mapeados |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| HWUI | 195 | 195 | 195 | 195 | 195 | 195 | 12.480 | 1.466 | 76.496.896 |
| Outras bibliotecas | 74 | 73 | 73 | 73 | 75 | 75 | 4.800 | 573 | 45.072.384 |
| JAR | 34 | 34 | 34 | 34 | 68 | 345 | 2.224.445 | 72 | 70.664.192 |
| DEX | 5 | 1 | 1 | 1 | 4 | 85 | 10.426 | 3 | 49.152 |

Manter todos os JARs e a cadeia HWUI. O conjunto inclui exports do snapshot além das [verificações do worker](evidencias/141/artifact29a.jsonl). Os grupos agregados não identificam os quatro DEX e a biblioteca sem acesso. A sessão 22697b50 contém quatro DEX de provas M03. Confirmar a correspondência por origem antes de retirar qualquer arquivo. Investigar o custo das 68 aberturas de JAR e do segundo digest por biblioteca em publish_fixed_code sem dispensar verificação de código executável.

Lote iniciado em 191845.Gl7IYnd0. Formatação, Clippy, compilação diferencial, adaptador, 74 casos selecionados com keystore, 68 nativos, 3 sem opcionais, watchdog, 4 do binário por perfil e 29 do dashboard passaram. Seleções sobrepostas. PTY 192325.JcqLcLmM confirmou atualização ao vivo. [Projeções](evidencias/141/projection29a.jsonl), [reuso](evidencias/141/reuse29a.jsonl), [prontidão](evidencias/141/readiness29a.jsonl), [Counter](evidencias/141/counter29a.jsonl) e [abertura](evidencias/141/launch29a.jsonl) aprovados. CLI 988d18dee8 3/3 e cliente nativo 22697b50. Coleta de 16 processos em cada abertura. Instalada, temporária e nativa com 8, 7 e 8 apresentações e 9,679, 9,415 e 11,802 s até Metal, acima do build 28. Nenhum compilador monitorado ou Studio em 83 amostras. Uma tentativa instrumentada por rota não explica a diferença. AET-141 aberta e sem aceite de desempenho integrado.

CLI restaurada eb0bcbfda68bbc7e81c720489e378c8991cda42776cc626a26560b342bb7609a. Nativa c565e0e1a060d0b375d64d8a89363b9705fb3e7785dd8e937c1dbfef35a627f1.

```sh
rustc --edition 2024 --test -O tasks/evidencias/141/catalog.rs -o target/catalog29
target/catalog29 --nocapture --test-threads=1
sh tasks/evidencias/141/visual_io.sh target/differential/suites/m06/*988d18dee8/v6-public/activity-* target/differential/suites/m06/*988d18dee8/v6-temporary/activity-b8bb4908* target/differential/activity-22697b50*
```

## Plano do build 30 · base fda30d2

O manifesto base de aet-029/property-snapshot inclui em /data/local/tmp/aether-diff os DEX m03-probe, m03-references, m03-barriers e m03-memory, total de 11.336 bytes. m03.rs:1779–1814 usa essas classes nas provas diferenciais. snapshot::create clona a mesma árvore para System, Installer com ART e App. Em m03.rs:2129, publish_binder_session_snapshot publica os arquivos antes de selecionar a classe hospedada. Os DEX do framework e do cliente vêm de verificações separadas. O gerenciador e o provedor já dispensam todos os DEX.

Separar o publicador hospedado em src/hosted.rs do controle em tests/differential/main.rs. Omitir somente os quatro nomes completos no registro de exports do snapshot Binder, inclusive linhas de filesystem, recusar alias para nome omitido, manter a cópia privada e os demais pinos. Reverter pelo callback integral. Conferir nome próximo, alias nos dois sentidos, ausência de leitura dos omitidos, digest trocado, LAB integral e inventário independente por processo. No Counter exigir um DEX usado e preservação das demais contagens de arquivos em relação ao build 29.

Para as 68 aberturas de JAR medir a primeira abertura de cada um e as repetições em Descriptors::open_inner até a inserção, sem contar resolução anterior e sem inferir custo de ART. Identificar a DSO sem acesso por SHA-256 do nome convidado exportado e cruzar offline com catálogo, sem caminho nem dados do usuário no log. Conservar toda a cadeia ELF. Executar matriz do build 29, auditorias dos snapshots e PTY. Cliente nativo dispensa o snapshot do instalador. A amostra usa diagnóstico completo.

## Resultado do build 30

17/12/2026 · Mac ARM64, Android 15, base fda30d2. [Publicador Rust](../src/hosted.rs) omite os quatro DEX de laboratório no snapshot Binder hospedado. As árvores privadas clonadas ainda contêm os arquivos. A [auditoria](evidencias/141/session_snapshot.rs) conferiu todos os manifestos após saída. [17 publicações](evidencias/141/session30a.jsonl) em sete sessões, sete SystemServer, seis instaladores ART, três apps e um artd. Cada uma dispensou quatro arquivos e 11.336 bytes de verificação, 192.712 bytes lógicos no lote. Sem inferência sobre disco físico ou RSS. O controle diferencial conserva a árvore completa.

[Uso no Counter](evidencias/141/visual30a.jsonl). Nas três aberturas, somente um DEX publicado, aberto e mapeado. Mesmas contagens de acessos do build 29 para HWUI, bibliotecas, JAR e DEX. [Tempo e identidade](evidencias/141/files30a.jsonl). As 34 reaberturas de JAR somaram 42.580, 35.293 e 26.081 ns dentro de open_inner, respectivamente na instalada, temporária e nativa. Não alterar esse caminho com base nesses custos. Excluem resolução anterior, leituras e trabalho no ART. A [correspondência no catálogo](evidencias/141/resolve_dso.sh) em 193320.cxwiWR3z identificou /vendor/lib64/egl/libGLES.so. Manter o driver verificado e a concessão de display. Esta amostra do Canvas por software não cobre usos de EGL.

Matriz iniciada em 192814.MRdVKy5K, cinco testes de binário por perfil, controles Rust, adaptador, formatação, Clippy, build diferencial e dashboard aprovados. PTY 193303.9UgGcMmo confirmou atualização ao vivo. CLI e5de2a9b87 3/3 e cliente nativo 935e2dbd aprovados. [Artefatos](evidencias/141/artifact30a.jsonl), [projeções nativas](evidencias/141/projection30a.jsonl), [reuso](evidencias/141/reuse30a.jsonl), [prontidão](evidencias/141/readiness30a.jsonl), [Counter](evidencias/141/counter30a.jsonl) e [coleta](evidencias/141/launch30a.jsonl) conferidos. 7, 9 e 7 apresentações, 16 processos recolhidos em cada abertura. CLI restaurada 70ba1f1c80c123df6fa000e01554a75d6ab92f63d50c9876d0c75af06374651e. Nativa a068e1ee25ce9dd9b21858e20023883538288a01596f8837e36ef45397162107.

Até Metal foram 17,421, 9,683 e 7,701 s. Das 90 amostras de carga, uma detectou compilador e nenhuma detectou Studio. A rota instalada levou 8,433 s no intervalo de ofertas e 3.710 ms em StartPackageManagerService. No managed.stderr de 90c6408e esse serviço terminou às 22:31:43.686, antes das quatro recusas de mmap do índice WAL às 22:31:45.001–007. A rota instalada é o controle sem concessão da AET-138 e já tinha as mesmas quatro recusas nos builds 28 e 29. Não atribuir a lentidão do PackageManager ao índice nem ao Studio. AET-141 segue aberta.

```sh
rustc --edition 2024 -D warnings tasks/evidencias/141/session_snapshot.rs -o target/session_snapshot30
target/session_snapshot30 target/differential/suites/m06/*e5de2a9b87/v6-*/activity-* target/differential/activity-935e2dbd*
sh tasks/evidencias/141/visual_files.sh target/differential/suites/m06/*e5de2a9b87/v6-public/activity-* target/differential/suites/m06/*e5de2a9b87/v6-temporary/activity-d4e78d73* target/differential/activity-935e2dbd*
sh tasks/evidencias/141/resolve_dso.sh tasks/evidencias/141/files30a.jsonl
```

[Build 31 · plano da trava de volume](148-sessao-rust.md#plano-do-build-31--base-3ed0ca0). Vincular catálogo, preparo e reuso à mesma reserva, manter a validação dos pinos e verificar os inventários de sete sessões.

[Resultado do build 31](148-sessao-rust.md#resultado-do-build-31) · Exclusividade do volume validada. O contraste entre WAL instalado e temporário permanece.

[Plano do build 32](148-sessao-rust.md#plano-do-build-32--comprovantes-de-installd) · Remover a transferência do escritor de installd pelo adaptador e cruzar o registro com os inodes já validados no Core. Não reutilizar o comprovante entre tentativas.

### Falha durante a validação do build 32

b263bcfc2e falhou na entrada do cache, antes da cópia dos quatro APKs, com diretórios de destino ainda vazios. O manifesto de 67005 bytes exibe ctime posterior ao mtime e um atributo de proveniência do macOS. Correlação, sem prova de autoria. Pending::bind guarda a versão depois de boot_files::stage fechar o último escritor. Pending::check rejeita inclusive mudança de ctime. Manter a comparação estrita. Investigar a transição com cliente instalado, preparação temporária, referência do manifesto mantida até a publicação, erro discriminando o estágio e provas negativas com troca e conteúdo alterado de mesmo tamanho e mtime. Não recuperar autorização em caso de erro. Reverter a duração do descritor e a vinculação juntas se não ajudarem. Repetir casos afetados antes da matriz.

O lote 410d8ea677 passou na abertura instalada. Na temporária não chegou a criar reuse-cache.json. O diagnóstico seletivo e80f6e320d isolou uma mudança de ctime do APK entre Setup::new e Setup::decide, com inode, tamanho e mtime estáveis. O responsável pela alteração permanece desconhecido. O APK é integralmente verificado nas duas leituras. No preparo, invalidar a versão anterior e estabelecer uma versão corrente apenas depois de conferir novamente o hash completo dos pins, rótulo, usuário, permissões, links, inode, caminho, volume e mtime. Conferir estabilidade estrita inclusive de ctime durante o hash e a decisão de cache. Não reutilizar uma versão antiga no despacho. Provar recusa de troca, conteúdo alterado com mtime restaurado, rótulo adulterado e modificação posterior à leitura.

[Resultado do build 32](148-sessao-rust.md#resultado-do-build-32) · Mudança só de ctime atribuída a nenhum processo identificado. Identidade estrita e conteúdo integral substituem o ctime como prova de versão no preparo e no manifesto. Repetição 04d15c1110 3/3 e nativo 8d9d73e7da.
