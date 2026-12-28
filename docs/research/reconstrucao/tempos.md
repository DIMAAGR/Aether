# O que as medições conseguem distinguir

[AET-241](../../../tasks/241-reconstrucao-core.md) · Fase 1 sobre e1c024e5 e a árvore local de abertura · [Inventário](tempos.tsv). Investigação de fonte, duas sessões já disponíveis no host e comparação com [dados históricos](series.md). Sem execução do runtime, bateria ou benchmark.

## Da operação ao relatório

O levantamento sintático local de 655 fontes Rust encontrou 36 chamadas de `timed`, oito de `timed_bytes` e cinco de `mark` em 21 funções de 11 arquivos, excluídos os auxiliares do instrumento e chamadas de teste. São 49 pontos e 47 nomes. Uma mudança em `process.main` ou `select.signature` requer identificar qual dos dois locais emitiu a observação. A análise não expande macros nem seleciona a configuração de build. As 744 ocorrências sintáticas de eprintln!, 191 de println! e 137 de panic! em src incluem código condicional e testes. Separar saída de protocolo, resultado da CLI, diagnóstico humano e falha antes de decidir migrações.

[stages.rs](../../../src/platforms/macos/stages.rs#L166) lê tempo monotônico e CPU da thread em instantes sucessivos. Os intervalos ficam deslocados. A conversão de erro de relógio em zero perde a validade da amostra. Durante desenrolamento por pânico, o guard restaura o estado local, sem assegurar evento terminal. O teste de ativação evita consultar o relógio no caminho desligado, cujo custo ainda precisa ser medido. A afirmação histórica de 1,2 µs por registro em [tools/profile](../../../tools/profile/README.md) não estabelece a baseline desta árvore. A ausência de opção explícita também não limpa uma variável herdada.

[process.rs](../../../src/platforms/macos/process.rs#L503) seleciona CLOCK_MONOTONIC e CLOCK_THREAD_CPUTIME_ID. A [implementação pública da Apple](https://github.com/apple-oss-distributions/Libc/blob/main/gen/clock_gettime.c#L113) utiliza timeval na composição do primeiro e uma leitura própria da thread no segundo. CLOCK_UPTIME_RAW usa outra origem. A revisão pública consultada não identifica a libc exata dos hosts históricos. Isso oferece uma explicação plausível para a granularidade abaixo, sem atribuir causalidade a cada diferença.

[stages.py](../../../tools/profile/stages.py#L23) agrupa por nome do log e exige o prefixo literal de JSON. Um erro de decodificação pode desaparecer mesmo no meio do arquivo. Campos ausentes podem interromper a leitura e versão desconhecida é recusada. O resumo descarta âncoras, vincula filhos por PID e pai e agrega por papel e etapa. O exclusivo subtrai a soma dos filhos com piso zero. Não valida sobreposição, órfãos ou limites da janela. A diferença positiva entre duração e CPU inclui espera por escalonamento, além de bloqueio. O intervalo global entre extremos inclui lacunas.

[Agregação e comparação](../../../tools/profile/stages.py#L71) usam zero para métricas de sessão quando falta uma etapa. Com uma chamada em duas sessões a mediana de 0,5 pode aparecer como zero. Os tempos unitários agrupam as chamadas presentes, dando mais peso aos processos com maior frequência. A diferença de exclusivo abaixo de 2 ms pode sumir quando a contagem não muda. A ordem por diferença crescente coloca ganhos antes de regressões. O resumo aether-stages/1 não preserva a árvore de IDs necessária ao Studio. Para [AET-237](../../../tasks/237-tempos-por-etapa.md), preservar o leitor atual e testar separadamente a importação do fluxo original, com versão, integridade e descarte explícitos.

## Conferência independente das sessões

Foram examinados os registros v1 dos dois stages.jsonl encontrados em target/differential e stderr adjacentes. Identificação pelo prefixo SHA-256 do arquivo principal. Os caminhos privados, argumentos e texto arbitrário ficaram fora do relatório. Não há garantia de igualdade de revisão, carga ou estado dos caches.

| Observação | A · 6cee3a6984c6e852 | B · db0d59865772bebc |
|---|---:|---:|
| Âncoras separadas | 4 | 5 |
| Registros restantes / processos / nomes | 76 / 4 / 46 | 72 / 5 / 45 |
| Com pai / duração positiva | 10 / 68 | 10 / 63 |
| CPU maior que duração | 6 | 5 |
| Leituras de CPU fora da grade de 1 µs | 67 | 58 |

Entre os registros decodificados não apareceram chaves repetidas, órfãos, filhos fora do pai, irmãos sobrepostos ou tempos negativos. Todo início e duração de parede é múltiplo de 1.000 ns. O excesso de CPU varia de 41 a 792 ns. Conservar ambos os números brutos e sinalizar a incerteza. Para investigar 100 ou 200 ns, medir blocos com volume conhecido, controle vazio, resultado observável e repetições independentes. O tempo de uma chamada isolada fica abaixo da granularidade observada. A ausência de `launch.verify_admitted` nas duas sessões requer verificar elegibilidade em [visual.rs](../../../src/core/app/activity/visual.rs#L848). Cobertura por nome não demonstra cobertura de todos os ramos.

| Etapa | Primitiva | Origem e função | Captura A | Captura B |
|---|---|---|---:|---:|
| bind.certificate | timed | [external.rs:107](../../../src/core/app/activity/visual/external.rs#L107) bind_installed_worker | 3 | 3 |
| bind.hash | timed_bytes | [external.rs:100](../../../src/core/app/activity/visual/external.rs#L100) bind_installed_worker | 3 | 3 |
| bind.identity | timed | [external.rs:112](../../../src/core/app/activity/visual/external.rs#L112) bind_installed_worker | 3 | 3 |
| bind.outline | timed | [external.rs:106](../../../src/core/app/activity/visual/external.rs#L106) bind_installed_worker | 3 | 3 |
| bind.read | timed_bytes | [external.rs:95](../../../src/core/app/activity/visual/external.rs#L95) bind_installed_worker | 3 | 3 |
| companion.spawn | timed | [app_worker.rs:512](../../../src/core/app/activity/app_worker.rs#L512) start | 1 | 2 |
| images.hash | timed_bytes | [mod.rs:540](../../../src/subsystems/linux/mod.rs#L540) package_code | 2 | 2 |
| images.inspect | timed_bytes | [mod.rs:543](../../../src/subsystems/linux/mod.rs#L543) package_code | 2 | 2 |
| images.read | timed_bytes | [mod.rs:538](../../../src/subsystems/linux/mod.rs#L538) package_code | 2 | 2 |
| launch.resolve | timed | [visual.rs:421](../../../src/core/app/activity/visual.rs#L421) open_with_preverified | 1 | 1 |
| launch.room | timed | [visual.rs:875](../../../src/core/app/activity/visual.rs#L875) launch_installed | 1 | 1 |
| launch.select | timed | [visual.rs:832](../../../src/core/app/activity/visual.rs#L832) launch_installed | 1 | 1 |
| launch.verify_admitted | timed | [visual.rs:868](../../../src/core/app/activity/visual.rs#L868) launch_installed | 0 | 0 |
| open.allocator_ready | timed | [direct_domain.rs:167](../../../src/core/app/activity/direct_domain.rs#L167) start_allocator | 1 | 1 |
| open.app_projection | timed | [app_worker.rs:894](../../../src/core/app/activity/app_worker.rs#L894) start | 1 | 1 |
| open.installd_receipt | timed | [visual_request.rs:396](../../../src/core/app/activity/visual_request.rs#L396) admit_direct | 1 | 1 |
| open.installd_spawn | timed | [app_worker.rs:804](../../../src/core/app/activity/app_worker.rs#L804) open | 1 | 1 |
| open.worker_spawn | timed | [app_worker.rs:451](../../../src/core/app/activity/app_worker.rs#L451) spawn_observed | 1 | 1 |
| process.main | mark | [hosted.rs:152](../../../src/hosted.rs#L152) run, [hosted.rs:165](../../../src/hosted.rs#L165) run | 3 | 4 |
| quickcore.installed_state | timed | [regime.rs:226](../../../src/core/app/activity/regime.rs#L226) quickcore | 1 | 1 |
| quickcore.languages | timed | [regime.rs:393](../../../src/core/app/activity/regime.rs#L393) quickcore | 1 | 1 |
| quickcore.libraries | timed | [regime.rs:252](../../../src/core/app/activity/regime.rs#L252) quickcore | 1 | 1 |
| quickcore.planned | mark | [regime.rs:455](../../../src/core/app/activity/regime.rs#L455) quickcore | 1 | 1 |
| quickcore.platform_manifest | timed | [regime.rs:289](../../../src/core/app/activity/regime.rs#L289) quickcore | 1 | 1 |
| quickcore.settings | timed | [regime.rs:341](../../../src/core/app/activity/regime.rs#L341) quickcore | 1 | 1 |
| quickcore.signing | timed | [regime.rs:259](../../../src/core/app/activity/regime.rs#L259) quickcore | 1 | 1 |
| select.contents | timed | [admission_check.rs:104](../../../src/core/app/admission_check.rs#L104) opening_profile | 1 | 1 |
| select.hash | timed | [container.rs:1273](../../../src/core/app/activity/visual/container.rs#L1273) external_app_with_data | 1 | 1 |
| select.inspect | timed_bytes | [admission_check.rs:145](../../../src/core/app/admission_check.rs#L145) verified_profile_with_digest | 3 | 0 |
| select.outline | timed | [admission_check.rs:102](../../../src/core/app/admission_check.rs#L102) opening_profile | 1 | 1 |
| select.signature | timed_bytes | [admission_check.rs:66](../../../src/core/app/admission_check.rs#L66) preflight_bytes_with_digest, [admission_check.rs:98](../../../src/core/app/admission_check.rs#L98) opening_profile | 4 | 1 |
| session.apex | timed | [direct_domain.rs:152](../../../src/core/app/activity/direct_domain.rs#L152) stage | 1 | 1 |
| session.boot_files | timed | [direct_domain.rs:155](../../../src/core/app/activity/direct_domain.rs#L155) stage | 1 | 1 |
| session.policy | timed | [direct_domain.rs:314](../../../src/core/app/activity/direct_domain.rs#L314) supervise | 1 | 1 |
| session.properties | timed | [direct_domain.rs:304](../../../src/core/app/activity/direct_domain.rs#L304) supervise | 1 | 1 |
| session.servicemanager_ready | timed | [direct_domain.rs:198](../../../src/core/app/activity/direct_domain.rs#L198) with_manager | 1 | 1 |
| session.snapshot | timed | [direct_domain.rs:151](../../../src/core/app/activity/direct_domain.rs#L151) stage | 1 | 1 |
| worker.confine_and_wait | timed | [m03.rs:4872](../../../tests/differential/m03.rs#L4872) child | 2 | 2 |
| worker.fonts_and_resources | timed | [m03.rs:3580](../../../tests/differential/m03.rs#L3580) launch | 2 | 2 |
| worker.framework_jar | timed | [m03.rs:2967](../../../tests/differential/m03.rs#L2967) launch | 2 | 2 |
| worker.hwui | timed | [m03.rs:3568](../../../tests/differential/m03.rs#L3568) launch | 2 | 2 |
| worker.mainline | timed | [m03.rs:3269](../../../tests/differential/m03.rs#L3269) launch | 2 | 2 |
| worker.native_code | timed | [m03.rs:3162](../../../tests/differential/m03.rs#L3162) launch | 2 | 2 |
| worker.ndk | timed | [m03.rs:3571](../../../tests/differential/m03.rs#L3571) launch | 2 | 2 |
| worker.published | mark | [m03.rs:4037](../../../tests/differential/m03.rs#L4037) launch | 2 | 2 |
| worker.runner | mark | [m03.rs:4800](../../../tests/differential/m03.rs#L4800) launch | 2 | 2 |
| worker.session_snapshot | timed | [m03.rs:2693](../../../tests/differential/m03.rs#L2693) launch | 2 | 2 |

## Uma mudança de entrada explica 11.819 bytes

Em direct_domain, `timed("session.apex")` envolve reuse::measure, que executa [role_apex::stage](../../../src/core/app/activity/role_apex.rs#L189). A janela exterior inclui diagnóstico e usa outra leitura de tempo. Uma falha de E/S do diagnóstico pode se propagar. Subtrair os tempos não isola o custo do instrumento. Os contadores lógicos de reuse abrangem a leitura em fluxo por thread, com EOF, enquanto os contadores de disco têm escopo de processo. Falta de página, leitura lógica e transferência física têm significados diferentes.

| Sessão | Parede interna (ns) | Exterior (ns) | Bytes lógicos | Leituras | Bytes de disco |
|---|---:|---:|---:|---:|---:|
| A | 202.768.959 | 203.264.000 | 172.842.755 | 2.762 | 173.199.360 |
| B | 187.688.042 | 187.831.000 | 172.842.755 | 2.762 | 173.002.752 |

Reconstrução independente a partir dos hashes do [lock](../../../src/core/app/activity/role_apex.lock) e dos arquivos locais. Para cada fluxo de N bytes a previsão é teto(N / 65.536) + 1 leitura, supondo blocos completos até o último e uma consulta de EOF. As contagens fecham nas duas sessões.

| Módulo | Contêiner (bytes) | Arquivos da árvore | Bytes da árvore | record.json por leitura |
|---|---:|---:|---:|---:|
| Permission | 23.763.013 | 15 | 23.337.225 | 685 |
| ExtServices | 24.535.612 | 6 | 24.219.201 | 685 |
| AdServices | 22.611.451 | 17 | 41.003.140 | 685 |
| Tethering | 6.716.321 | 18 | 6.643.944 | 684 |

Quatro contêineres (77.626.397) e 56 arquivos (95.203.510) somam-se a duas leituras de cada record, da tabela de identidades e dos classpaths (12.848). São 72 fluxos, com repetições. O SHA do inventário entries.tsv é calculado em memória e fica fora do contador, assim como a enumeração dos diretórios. O estágio confere a fonte, projeta árvores e confere o destino, inclusive o tratamento específico de lib64 em Tethering. As gravações sequenciais dos documentos da sessão exigem avaliar visibilidade em falha parcial. A seleção posterior de JARs em Projection::freeze cobre outro conjunto.

Repetindo a conta com `git show 1e6d8645^:src/core/app/activity/role_apex.lock` e a projeção anterior ainda presente, obtêm-se 71 fluxos, 172.830.936 bytes e 2.760 leituras. Esses números coincidem com os bytes e chamadas das 232 observações históricas. A única linha de lock diferente é Tethering. Seu contêiner passou de 6.708.269 a 6.716.321 bytes e entrou o XML de 3.767 bytes. O crescimento do inventário de 3.015 para 3.246 não entra na soma. A igualdade é evidência estrutural, sem identificar individualmente a revisão de cada execução antiga.

O [registro AET-170](../../../tasks/evidencias/170/tethering-compat.md) documenta a manutenção do APK, os sete registros adicionais de configuração e o descompasso de verificações duplicadas na primeira tentativa. [tethering.py](../../../tests/fixtures/aosp-profile/apex-tools/tethering.py) recupera o XML do objeto conferido ou da imagem fixada, reconstrói a árvore, admite o APK anterior por identidade e verifica o resultado projetado. [check_tethering.py](../../../tests/fixtures/aosp-profile/apex-tools/check_tethering.py) distingue a raiz histórica, reconfere projeção independente, alinhamento e as três identidades. Mantém seis controles comuns e um para o XML atual. O [formato APEX do Android](https://source.android.com/docs/core/ota/apex) separa a imagem assinada do contêiner assinado. Preservar as duas verificações e a identidade do APK também em qualquer caminho de reuso. Um resultado de compatibilidade de configuração não concede acesso à rede.

**Consequência para a investigação.** Estratificar por identidade dos insumos, versão das regras, geração, tamanho, frequência, estado dos caches e consumidor. O [microbenchmark](../../../tests/support/profile_digest.rs) alterna os dois métodos em ABBA por cinco ciclos para cada um dos quatro contêineres. As 80 observações previstas incluem abertura e excluem a maior parte do estágio. Manter a medida de throughput separada de admissão, enumeração e publicação. Testar futuramente origem alterada entre conferência e cópia, entrada extra, link simbólico, identidade revogada e gravação interrompida. Reutilização depende de imutabilidade verificável e invalidação. Não remover a segunda conferência com base no custo agregado.

## Alocações e exportação

[alloc_profile.rs](../../../src/platforms/macos/alloc_profile.rs#L604) é um instrumento opcional instalado pelo executável. Exclui o primeiro argumento __hosted. A abertura exige O_NOFOLLOW e CLOEXEC, cria com modo 0600 e trunca. Um arquivo preexistente pode ter outros modos. O cabeçalho carrega caminho completo do executável e endereço, e os registros podem conter endereços de pilha e identificador nativo da thread. Restringir ao laboratório. A exportação futura exige classificação e filtragem antes da gravação, sem copiar o cabeçalho atual para o Studio.

* As tabelas têm 65.536 entradas de alocação e 4.096 pilhas de até 24 endereços. No layout estimado de 40 e 208 bytes por entrada, são 3.473.408 bytes reservados, fora as demais estruturas. Verificar com size_of e páginas efetivamente residentes. A falha parcial de calloc pode deixar uma tabela reservada.
* O bloqueio por espera ativa evita reentrada do dono, mas serializa o caminho ativo, inclusive captura de pilha e saída síncrona. O limiar padrão de 64 KiB seleciona detalhe. A amostra de 25 ms depende de operações, com disparo forçado para operações grandes. Avaliar concorrência, períodos ociosos e custo por volume.
* A subtração saturada não recupera a origem de alocações anteriores à ativação. Na realocação, registrar liberação antes do resultado pode atribuir uma nova identidade mesmo em falha, quando o [contrato de GlobalAlloc](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html#method.realloc) mantém a alocação original. Exigir conservação de identidade, saldo e contagem de tráfego em falha.
* Sondagem linear e marcadores de remoção tornam relevante a ocupação histórica. O fechamento publica sobreviventes rastreados e perdas das tabelas. Não contabiliza necessariamente truncamento do buffer, escrita interrompida ou falha de registro em atexit. Testar desligamento concorrente e distinguir saída incompleta de ausência de vazamentos.

## Reprodução e limites

Saídas privadas de evidence-run de 28/12/2026. Auditoria sintática 133041.2QFCbsD9, correlação 133152.8frw9j1r, relógios 133250.jk2GEAOG, eventos de reuso 133337.oxkZWfZr e identidades 133428.vTbSqASZ. Na pasta de trabalho da [investigação](README.md), executar clocks.py, apex_event.py e roles.py com Python e evidence-run, preservando os mesmos insumos. Os dois primeiros dependem da retenção local. A tabela de pontos associa nomes às localizações observadas e não substitui uma captura dinâmica. Nenhum dado desta análise autoriza calibrar para baixo as metas propostas.
