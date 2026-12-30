# AET-241 · Dependências da abertura direta do QuickCore

## Experimento de sobreposição

Em 30/12/2026, macOS 27.0 Apple Silicon e rustc 1.100.1, comparei apenas `permission_source()` e `core_defaults()` sobre a imagem local fixada. O primeiro autentica e lê o manifesto e o segundo verifica o JAR. A versão paralela inicia uma thread auxiliar para o JAR, executa o manifesto na thread do teste e aguarda ambas. O processo é novo a cada amostra. O cache estático começa vazio e o cache de arquivos do sistema permanece disponível.

| Medida em release | Série | Um auxiliar |
|---|---:|---:|
| Tempo mediano do par | 64,96 ms | 35,31 ms |
| Mínimo a máximo | 59,84 a 122,40 ms | 29,71 a 49,04 ms |
| CPU mediana do processo, resolução de 10 ms | 60 ms | 60 ms |
| Mediana do pico RSS por processo | 10,80 MiB | 10,91 MiB |
| Faixa dos picos RSS | 10,69 a 10,92 MiB | 10,81 a 10,94 MiB |

A diferença das medianas foi 29,65 ms (45,6%) e +0,11 MiB de RSS. As faixas de RSS se sobrepõem. Não há evidência de custo fixo por thread. A CPU observada tem resolução insuficiente para excluir diferenças pequenas. O RSS inclui o harness e não mede memória física da árvore de processos. O tempo não inclui as tabelas, o provedor, a preparação de permissões ou a primeira apresentação. O experimento não altera o caminho de produção.

Para reproduzir, compilar com `CARGO_INCREMENTAL=0 cargo test --release --offline --locked --features keystore,telemetry --lib -j 3 --no-run --message-format=json` (00Lv2wyZ). Usar o executável de teste resultante em `evidence-run /usr/bin/time -l "$bin" "image_overlap::$mode" --ignored --nocapture --test-threads=1`. Conferir um caso aprovado em cada processo. Descartar um par de aquecimento (PQNALm5J, zPdqyGFd), repetir seis blocos serial, parallel, parallel, serial. Medir elapsed_us do teste e RSS em bytes de time. A compilação exploratória sem otimizações x5vcWFHH fica fora das estatísticas.

Recibos dos blocos em ordem de execução

- 5RUDD6EP · w95p0llz · GP2k8VHe · UxasEc0U
- 5XSAvJ6m · FP80Si8d · cIHwvtFB · wPRveDXJ
- z4ugTZzr · 8SFgnO77 · iupesLDW · VqE8GH5L
- FNXhqUO6 · yRlaWQdr · UMsP5fhP · Y19p1pqI
- GX3MfCAz · ygFPFFC5 · 2P1fgfV5 · qY2ki7DY
- SfAdDQ7i · jWuTUNTu · QBkMStDG · piLpAoSx

A etapa seguinte é comparar a mesma abertura até o primeiro quadro em ambos os modos. Antes de ativar a sobreposição, preservar a precedência de erros, manter o timestamp e a autoridade na thread original, correlacionar a auxiliar no Traces e cobrir a falha de criação. `collect_scoped` coleta supervisores de resultado unitário e não devolve o valor autenticado do JAR.

Leitura em `41aceefd`, anterior ao experimento. Recibo local `yCFDJypC` do [leitor de Traces](core_onda2.md), sessão `4eae06d5`. O JSON contém 22 intervalos raiz de um PID, sem sobreposição entre esses intervalos. A janela de 639,057 ms termina no spawn do worker. A soma dos 22 intervalos é 556,346 ms. Os 15 da imagem somam 538,196 ms. Há 82,711 ms fora das marcações, inclusive 32,899 ms após settings e 22,173 ms após o spawn de installd. Não atribuir essas lacunas à operação vizinha sem instrumentação.

## Barreiras

A verificação paralela de `Artifact::open_all` não participa de `session.apex`. Seus quatro usos externos estão na suíte diferencial (`m03.rs` e `bionic_resources.rs`). O caminho `role_apex.rs` opera em diretórios vinculados por descritor, com `pinned`, `verified_inventory` e clonagem por módulo. Medir essa etapa exige separar custo de verificação e de publicação. O limite de quatro participantes de `open_all` não descreve esse caminho.

Valores em ms de parede e CPU da thread que marcou a etapa. Os caminhos abaixo são relativos a [activity](../../../src/core/app/activity/). CPU de outra thread ou processo fica fora dessa coluna.

| Etapa | Parede | CPU | Dependência e consumidor |
|---|---:|---:|---|
| quickcore.signing | 0,212 | 0,212 | `quickcore/binding.rs:92–108` usa bytes vigentes antes de soltá-los, prepara Installed e ApplicationInfo. |
| quickcore.platform_manifest | 100,755 | 24,779 | `system_profile/image.rs:16–42` obtém PermissionSource da imagem. O registro, a instalação de permissões e as escolhas do UID dependem da fonte. |
| quickcore.settings | 84,238 | 27,766 | `quickcore/settings.rs:19–43` lê tabelas e ApplicationInfo, valida defaults, provedor e fachadas. A identificação do provedor fica com o dono. |
| quickcore.languages | 0,246 | 0,086 | `quickcore/binding.rs:229–246` consome locales e force_rtl do vínculo, altera só esta sessão. |
| quickcore.planned | 0 | 0 | `quickcore/mod.rs:75–85` marca o fim do plano e precede a seleção do destino da sessão. |
| session.snapshot | 2,939 | 2,298 | `binder_domain/direct/mod.rs:188–196` cria a sessão de sistema onde APEX abrirá diretórios e manifesto. |
| session.apex | 188,697 | 99,826 | `role_apex.rs:254–355` valida, clona e confere módulos, revalida registros, substitui manifesto e congela a projeção. |
| session.boot_files | 1,813 | 1,332 | `boot_files.rs:239–252` acrescenta linhas ao mesmo manifesto. Executar junto com a substituição arriscaria perder entradas. |
| session.properties | 0,294 | 0,163 | `binder_domain/direct/participants.rs:90–121` obtém prontidão após publicar as propriedades. |
| session.policy | 7,235 | 0,601 | O mesmo supervisor entrega a política ao broker e acompanha o avaliador. Broker e cliente já progridem em paralelo. |
| session.servicemanager_ready | 64,110 | 0,008 | `binder_domain/direct/mod.rs:179–182,231–249` aguarda publicação com prazo e verifica sobrevivência do filho antes da abertura. |
| open.installd_spawn | 1,464 | 0,852 | `processes/direct.rs:164–185` inicia o instalador com autoridade da abertura. O serviço continua ativo depois do spawn. |
| open.installd_receipt | 0,313 | 0,035 | `visual_request/code.rs:395–409` revalida destino e inodes antes e depois do recibo e novamente após a preparação. |
| open.app_projection | 81,163 | 10,855 | `app_snapshot.rs:151–231` confere o manifesto congelado, projeta arquivos e consome código admitido. Preservar a barreira de autorização. |
| open.allocator_ready | 4,717 | 0,008 | Após encerrar installd, `binder_domain/direct/mod.rs:199–230` exige registro do allocator antes do worker. |

## Candidatos e custo

1. **Manifesto e preparação de settings.** As leituras da imagem em `system_profile/image.rs:91–122` independem de PermissionSource. Avaliar uma única thread auxiliar com escopo, mantendo a posse das tabelas, a ordem dos erros, o instante do provedor, a afinidade do display e a identificação sob a autoridade atual. Coletar a auxiliar inclusive no erro. Garantir fallback serial em falha de criação e propagar o vínculo de Traces. Reutilizar o serviço de concorrência onde o contrato coincidir. Sobrepor integralmente só esses dois intervalos pouparia no máximo 84,238 ms nessa amostra, 13,18% da janela. A fração realmente independente, cache aquecido, disputa por leitura e custo de agendamento reduzem a oportunidade.
2. **APEX.** O laço por módulo é sequencial. Separar o custo de conferir os arquivos daquele de clonar e enumerar as árvores antes de testar verificações concorrentes limitadas. Preservar ordem de erros e saída, descritores relativos à raiz, rechecagem e escritor único. `core/app/worker/artifact.rs:43–67` dispõe de até quatro participantes e ordena resultados, porém abre por caminho e retém os arquivos. O GitNexus não registrou consumidores de `open_all`. A fonte encontrou quatro em testes diferenciais, em `m03.rs:1394,1462,1635` e `bionic_resources.rs:111–112`. Nenhum uso pelo estágio APEX. Para dois participantes e fração independente f, a economia ideal seria 94,35 × f ms antes das esperas e da contenção. Não há medida de f.
3. **Esperas.** O display, áudio, provedor e broker já têm coordenação própria. Verificar subetapas do intervalo entre spawn e recibo e da consulta de display antes de propor mais threads. A baixa CPU local durante o registro não torna a dependência dispensável.

## O que medir

O [observador anterior](concorrencia_abertura.md) registrou 208,02 e 360,15 ms de APEX em duas aberturas, e outro ensaio encontrou atividade concorrente em 55 de 103 intervalos. Não combinar esses tempos com a captura desta tabela. O recibo não inclui RSS, footprint nem pressão de memória. Não há base para estimar RAM economizada. Mapas de APK, buffers da imagem e pilha auxiliar podem coexistir por mais tempo.

Comparar execuções alternadas serial e candidata com a mesma fixture, build, modo de coleta e condição de cache. Registrar mediana, dispersão, cauda, CPU, pico de memória física do processo, pressão, threads, descritores e T0 até apresentação. Separar cache frio e aquecido. Verificar falhas simultâneas, erro precoce, falha de spawn e ausência de auxiliares sobreviventes. A soma de tempos de etapas sobrepostas não mede latência de ponta a ponta. Esta análise não executou benchmarks nem alterou o runtime.
