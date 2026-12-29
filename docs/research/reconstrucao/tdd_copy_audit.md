# AET-242 e AET-252 · Recontagem por conteúdo e plano de prova

## Estado observado

Levantamento estático em 29/12/2026 sobre o índice Git preparado na árvore de `74d13878`, sem misturar edições locais. O recibo privado `run-20261229-054537.wxZtiqUw` contém o programa de leitura em `argv.nul`, saída e estado. A assinatura SHA-256 da população é `92c374a90fff0ffbbf298c4aaa8e4a911ce7153052eef2dde76314105b214c64`, acumulando por caminho em ordem lexical os bytes do caminho, NUL e o OID ASCII do blob. Serve para distinguir esta amostra do HEAD ou de uma árvore posterior. Sem Cargo, execução de legado ou bateria. Os casos abaixo são propostas para o próximo TDD.

[Grupos históricos](indices/grupos.tsv), [decisões](indices/triagem.tsv), [funções](indices/funcoes.tsv), [base](base.tsv) e [metodologia](duplicacoes.md) continuam intactos. SHA-256 do primeiro arquivo `cdf3d3b108d51a71b6060ec33c657a751728cab44dbed916153ef8723dae0f65`. Não renumerar os IDs por ordem da saída atual.

| Medida | Fase 1 | Índice desta leitura |
|---|---:|---:|
| Arquivos nas dez gramáticas | 1.606 | 2.301 |
| Corpos identificados, incluindo aninhados | 15.198 | 17.667 |
| Excluídos por erro no nó | 53 | 55 |
| Corpos válidos antes do limiar | 15.145 | 17.612 |
| Grupos textuais T e ocorrências | 22 / 49 | 19 / 43 |
| Grupos estruturais E e ocorrências | 40 / 89 | 38 / 85 |

O resultado histórico contém T19 dentro de E33. Não somar ocorrências como funções únicas. A mudança da população entre medições também impede inferir ganho de tempo ou memória. Os 55 excluídos agora são C 26, C++ 25, Rust 2, Swift e Python 1 cada. A distribuição dos grupos E atuais é Rust 20, Python 8, Java 4, C 3, C++ 2 e Bash 1. T tem Rust 6, Python 6, Bash 4 e Java 3.

## Protocolo de comparação

1. Resolver cada referência histórica por número de arquivo em base.tsv, contando de um após o cabeçalho, intervalo e nome em funcoes.tsv. Confirmar cardinalidade e uma única assinatura dos membros por grupo. Os 62 grupos deram 62 chaves distintas de linguagem, classe e prefixo de assinatura. Os números de linha servem para resolver o passado e localizar evidência, sem exigir posição estável hoje.
2. Capturar o mapa de blobs uma vez com `consumers.Staged` e ler por OID em lote. Usar as mesmas quinze extensões e versões de gramática de duplicacoes.md, Tree-sitter 0.27.0 e Python 3.11.6. O levantamento leu os conjuntos de tokens e extensões da cópia privada de `fullscan.py` validada por SHA-256 `e2bd9b23448c540077a2611e2195a756998c8abbb581eff320cb1a5626104b02`. Não executar o gerador histórico sobre os índices oficiais. A dependência privada ainda impede reprodução portátil em CI.
3. Percorrer o corpo em ordem, excluir comentários e folhas vazias. Usar o próprio nó de corpo em Dart e a alternativa de corpo Swift. Formar T pelas folhas com NUL e E substituindo identificadores e nomes de variável por @ salvo vocabulário preservado, literais, conteúdos e fragmentos por #. Agrupar SHA-256 completo atual com pelo menos 45 folhas e duas ocorrências, omitindo E quando houver apenas um T distinto no grupo. Comparar os primeiros 24 dígitos hexadecimais com a chave histórica, incluindo na consulta ocorrências únicas antes da supressão. A métrica Rust de `tools/architecture/metrics.rs` usa outra representação e limiar. Preservar os dois universos.
4. Em caminhos com SHA-256 de arquivo idêntico à base, os 7.348 corpos válidos atuais calibrados couberam no multiconjunto histórico por caminho, início, fim, folhas, T e E, sem sobra atual. Essa verificação é direcional. Não comprova cobertura inversa nem resolve macros, aliases ou contratos. Para automatizar a decisão, guardar também a sequência canônica para conferir igualdade e rejeitar chaves ambíguas.

Das 62 chaves, 49 continuam agrupadas (19 T, 30 E). Todas as 35 de preservação, nove de dez de separação e cinco de 17 de unificação têm pelo menos duas ocorrências. As outras 13, incluindo E61 de separação, deram zero, nenhuma deu uma. Surgiram oito E sem chave histórica e nenhum T. O filtro de detalhe do recibo mostrou quatro E com pelo menos um caminho em `src/`, `interfaces/` ou `tools/android_session/`. Incluem E34 remodelada, `catalog.rs:42` e `gates.rs:49` do Admin em `name`, `alloc_profile/mod.rs:171,182` em `alloc` e `alloc_zeroed`, e `package/gapps/render.rs:49` e `environment/manifest.rs:225` em `list`. Os demais quatro não tiveram seus membros detalhados. Esses candidatos não herdam automaticamente o contrato de outra enumeração, alocação ou formato.

## Destino dos 17 candidatos históricos

São 35 posições originais. Nas onze decisões a seguir (22 posições) a chave antiga desapareceu e há um mecanismo comum verificável por chamada. As linhas referem-se à amostra, com caminhos abreviados pelo dono. Preservar adaptações e provas já disponíveis. Não atribuir ganho mensurado à redução de código.

| Grupo | Consumo atual e limite a preservar |
|---|---|
| T10 | `interfaces/cli/apps.rs:6` reexporta `aether::quoted_json` ligado a `shared/codecs/json.rs:230`. Uma regra de escape, com contrato de Unicode e controles. [Prova](tdd_quoted.md). |
| T17 | `platforms/macos/memory/protection.rs:42` e `subsystems/execution/elf/mod.rs:231` delegam a `shared::protection_display::text`. Compartilhar apresentação dos oito estados, manter os tipos e a autoridade de proteção separados. |
| T20 | `linux/ashmem.rs:7` e `linux/network_config.rs:5` importam `memory/access.rs:12 read_control` como read e load. Conservar a validação sob SPACE a cada operação. [Prova](tdd_memoria.md). |
| E28 | `interfaces/admin/src/services.rs:403` e `windows.rs:106` usam `limited_file::broker`. O caminho incremental em services:297 usa broker_lines com descritor aberto. A versão, rotação e interpretação da linha dependem do consumidor. [Prova](tdd_limited_file.md). |
| E29 e E55 | `core/app/activity/session/assets.rs:18–37`, macro `asset!` para WEB, WINDOW, COUNTER e SCRIPT. Uma seleção de origem com quatro células independentes. Preservar a primeira inicialização e erro por recurso, inclusive em concorrência. [Prova](tdd_recursos.md). |
| E38 | `activity/visual/container/location.rs:312,321` escolhem mapeamento ou vetor e passam a `stored_checked:325` e `with_receipt:336`. Não retirar checagem de versão em torno da leitura. |
| E39 | `android/package/inspection/file.rs:53,169` usam `peek_manifest` com o mesmo limite de XML e parsers parse e parse_platform distintos. Impedir tolerância de plataforma no perfil comum. |
| E58 | `tools/android_session/session.py:1479,1578` usam `_launch_peer` para áudio e netd. Health:1819 também delega. As funções homônimas em 1697 e 1757 têm herança adicional de descritores ou preparação de armazenamento. Não colapsar as cinco por nome. [Prova](tdd_android_session.md). |
| E59 | `activity/binder_policy.rs:79,83` chamam `logged_policy:87`, que prepara política, limpa ambiente, escolhe log por finalidade e mantém o indicador de instalação em start_policy. |
| E60 | `platforms/macos/memory/file.rs:12,16` delegam a `try_lock:22`. Shared e Exclusive conservam modos distintos, LOCK_NB e tratamento de erro. |

### Seis pendências com 13 posições

São duplicações entre caminhos, sem prova de que uma única requisição execute os dois. Os controles propostos contam chamadas e efeitos por operação. Um teste que só exija sumir uma assinatura aceitaria renomear ou deslocar a repetição.

| Grupo e origem | Menor decisão e controle focal proposto |
|---|---|
| E34, chave nova. `android/activity/authority/grants/choices.rs:313,322,331` | `install_packages_allowed`, `installs_offered` e `battery_optimization_allowed` continuam com a mesma sequência, de 49 para 52 folhas. R252-COPY1 deve verificar consulta no UID correto, None sem recarga, Some(false) e Some(true) com uma recarga e nova consulta, inclusive revogação e remoção. Um método privado recebe seletor de permissão, sem empréstimo atravessando refresh_choices. Não aplicar a notifications_allowed:292 ou exact_alarms_allowed:300, cujas condições diferem. |
| E35, chave mantida. `authority/language.rs:31` e `ui_mode.rs:36` | `answer_locales` e `answer_ui_mode` preparam Writer e tratam Refusal::Exception. R252-COPY2 deve injetar falha depois de bytes parciais, conferir descarte, código, motivo, zero final, ausência de FDs e log específico. Extrair somente enquadramento e manter mutabilidade do serviço. |
| E46, chave mantida. `authority/package_installer.rs:783,792` | `own_session` e `own_session_mut` filtram por pacote instalador após get ou get_mut. Incluir `abandon_session:801` no exame semântico. R252-COPY3 deve medir uma busca por empréstimo e testar sessão alheia, ausente, alteração legítima e recusa sem remover. Compartilhar só predicado e erro, sem duplicar lookup nem expor sessão. Há alterações locais neste arquivo. Adiar edição até conciliar os dois estados. |
| E47, chave mantida. `android/binder/context_transport/client.rs:37,102` | `require_manager_policy` e `require_verity_policy` usam exchange com opcodes diferentes. R252-COPY4 verifica opcode e uma troca, 0 sucesso, 2 PermissionDenied, restante Other e propagação de erro de transporte. Compartilhar tradutor, excluir watch_display:110 que diferencia InvalidData. |
| E52, chave mantida. `core/app/worker/mod.rs:28,56` | `probe` e `measure_original_prefix` compõem Invocation antes de probe_impl. R252-COPY5 usa destino inerte, confere perfil Tls ou Original, argv com aether-entry e argumento, env unitário, quatro páginas e cwd raiz. Se centralizar, construir temporários no escopo da chamada sem retornar empréstimos e preservar obrigações unsafe em ambas as entradas. |
| E57, chave mantida. `activity/app_worker.rs:58` e `activity/visual/neighbors/connection.rs:126` | `wait_for_activity` e `expect` leem exatamente um byte. R252-COPY6 usa leitor em memória, sucesso com sufixo não consumido, EOF, erro de transporte e byte errado InvalidData. Manter R no primeiro, byte parametrizado no segundo, diagnóstico local e posse de sessão. Só compartilhar leitura se não introduzir dependência entre protocolos. |

## Próximo TDD de governança

* R242-COPY1. Em fixture sintética deslocar linhas e mover um corpo inteiro entre arquivos preservando T e E. Trocar só identificador ou literal mantém E quando permitido. Alterar operador deve quebrar E. Dois T iguais não contam como E adicional. Cobrir 44 e 45 folhas.
* R242-COPY2. Verificar cardinalidade, desaparecimento, um sobrevivente, duplicata adicional, erro no nó, posição histórica ausente e colisão de prefixo simulada. Rejeitar referência incompleta. Conservar explicitamente todo grupo novo e suprimido com a razão, sem filtro de caminhos no relatório completo.
* R242-COPY3. Controle de deriva inspirado em E34. Mudar todos os corpos de modo idêntico, exigir indicação de possível sucessor por linhagem de consumidores e confirmação manual do contrato. Trocar só uma função por delegação deve sinalizar migração parcial. Não aceitar novas numerações ou a queda bruta de grupos como prova de fechamento.
* Priorizar E47 e E34 pela fronteira local de efeitos observáveis. Para cada extração, exigir Red do vínculo ao mecanismo comum, Green de paridade comportamental e Refactor repetindo o mesmo seletor. Manter inventário derivado separado do histórico, com versões dos parsers, resumo da amostra e detalhes dos movimentos. Esta nota encerra apenas a investigação, sem tornar a heurística critério automático de rejeição.
