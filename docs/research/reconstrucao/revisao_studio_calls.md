# AET-241 · Revisão das chamadas do Studio

## Escopo e critérios

Origens anteriores às edições em `interfaces/studio/src/`, revisão `fce20bf4`, sem divergência de produção do Studio na passagem a `50dad60e`. O relatório privado `224104.vvpdTwRW` continha 381 funções. Os 69 registros prévios de `indices/revisoes_studio.tsv` coincidiam por origem e digest de arquivo no início. As 312 pendências restantes distribuem-se por 30 arquivos, incluindo auxiliares congelados. Conferência de nomes e linhas na fonte e de unicidade por arquivo e linha no quadro abaixo. O total sintático da seleção é 11.549 sítios com 715 grupos e 2.268 ocorrências, 346 macros, 859 sítios em laço e 25 em espera. Chamadas de desenho sobre elementos diferentes, braços exclusivos e ações de clique não têm o mesmo custo nem a mesma vida. Sem inferência de frequência a partir desses totais.

Manter os métodos abaixo nesta onda salvo os recortes STX identificados. O quadro associa as funções com o mesmo contrato aos mesmos controles. O nome e a linha remetem à origem anterior ao deslocamento. O plano e as provas estão em [TDD do Studio](tdd_studio_calls.md). As propostas restantes exigem medida e pilotos antes de editar. Não introduzir opção de runtime ou regra de autorização na interface.

## Inspector, Traces e atualização

O caminho de leitura parte de `Studio::want` e `acquire` em studio.rs. O turno avança, a seleção decide os feeds, o estado que não pertence ao próximo escopo é liberado e o pump anterior sai. Em troca de Logs, limpar também pausa, linha e cauda. Quadros e comprovantes de oferta voltam ao estado inicial antes mesmo da saída para janela invisível. Em collect.rs 146–159, Runtime pede Usage e Art, Graphics e Qgk pedem Usage e Focus, Logs pede Agents, History e Logs. A aquisição adicional de Performance depende da aba. As páginas já revistas de Logs e Qgk são dependências e não novas pendências desta lista.

Separar inspeção de APK do Inspector de execução. A primeira chega por escolha de arquivo ou abertura do sistema. A tarefa GPUI entrega o resultado de `actions::inspect` em executor de fundo. Comparar só o nome permitia sobrescrever o resultado de uma nova consulta ao mesmo arquivo. STX1 vincula a resposta à identidade da operação até a entrega. Em runtime e performance, ler sessões já disponíveis preserva a origem do dado sem duplicar todo o histórico. O Arc de Performance protege a posse dos dados ao atravessar métodos com empréstimo mutável. A detecção de avisos e o limite da paleta não autorizam releitura de fontes nem substituem a política de retenção.


### `collect.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `all` 75, `for_users` 79, `name` 85, `icon` 106, `shows_build` 127, `feeds` 131, `name` 200 | Catálogo de páginas e feeds. A visibilidade por modo limita as páginas oferecidas, sem conceder permissão de execução. Preservar ordem para atalhos e aquisição de dados. |
| `count` 381, `settled` 384 | As contagens iteram casos a cada chamada. O total encerrado exclui PENDING e RUNNING. Provar distribuição única por lote antes de reutilizar resultados entre sidebar, overview, benchmarks e tests. |
| `pending` 442, `live` 448, `session` 451 | Distinguir primeira leitura de fonte lenta, sessões vivas e consulta por ID exato. Não substituir busca exata pela preferência de prefixo da navegação. |
| `due` 619 | first registra o turno. Perda do feed, época e idade comandam nova aquisição. Não memoizar apenas pelo relógio. |
| `board` 949 | Atualização de agentes ou selo da Board pode reler detalhes de todas as tarefas abertas. Separar versão de cada arquivo antes de suprimir releituras quando só mudar agente. |
| `sample` 975, `own` 985 | Amostragem de processos e pressão global diferem de CPU e despertares do próprio Studio. Preservar tempo e identidade da amostra anterior. |

### `studio.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `now` 32, `focus_handle` 189, `find_workspace` 195, `new` 218 | Tempo de interface, foco e construção. A busca de workspace calcula ancestrais do executável mesmo quando há checkout explícito. Candidato a adiar, preservando a exclusividade de caminho explícito e ordem de fallback. |
| `restyle` 347, `save` 360, `feeds` 401, `back` 453, `pages` 459, `nth` 464, `refresh` 469, `set_developer` 474 | Preferências e navegação alteram fontes desejadas. Conservar reaquisição por época, ordem dos atalhos e distinção entre mudanças de estilo e modo. |
| `notify` 482, `announce` 506 | STX4 só em announce. Armazenar novo conjunto antes de notificar e reduzir o anterior aos removidos. Primeira amostra silenciosa, só avisar sessão presente nos dados e lote de mesmo nome que acabou. notify limita lista a 64. |
| `follow` 549, `follow_then` 557 | Thread independente espera o filho e lê o log integral para escolher a última linha limpa. Risco de leitura grande. Só limitar com prova de última linha não vazia, UTF-8, ausência de LF e tratamento do status. Não trocar espera por polling. |
| `plan_launch` 617, `measure` 628, `import_bench` 645, `open_app` 681, `show_window` 686, `run_group` 698, `rerun` 702 | Plano, medição, importação, abertura de aplicativo ou janela e disparo de grupo ou repetição são ações distintas. Não fundir execução com coleta de resultado. Verificar identidade de processo na apresentação. |
| `choose_apk` 725, `inspect` 741, `install` 762 | STX1 só em inspect. A escolha de arquivo e a abertura recebida do sistema convergem aqui. Cada pedido guarda seu próprio Arc até a conclusão. O diálogo e a tarefa partilham essa referência. A instalação só parte da ação posterior. |
| `choose_repository` 772, `edit` 820, `copy` 841, `export` 845 | Troca bem-sucedida de checkout reinicia dados, preferências e collector. Edição, cópia e exportação são efeitos explícitos independentes. Não repetir em render. |
| `confirm` 868, `dismiss` 903, `palette` 909, `index` 920, `find` 951 | STX6 só em index. Conferir identidade do coletor presente no disparo e preencher apenas campos ainda vazios. A referência fraca evita reter dados do checkout antigo durante a espera. Confirmação, descarte, paleta e foco não mudam. |
| `sidebar` 966, `header` 1112, `render` 1342 | Sidebar, cabeçalho e render consomem o snapshot no quadro. Compartilhar estatísticas de lote exige invalidar quando os casos forem trocados. Não congelar tema, foco ou notificações do quadro anterior. |

### `overlay.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `severity` 42, `menu` 52, `sheet` 241, `overlays` 283 | Cores, menu, folha e seleção do diálogo. A variante Inspect mudou o primeiro campo para Arc de PathBuf. O empréstimo de Path no render continua válido, sem retenção de resultado anterior. |
| `entries` 62 | STX5. A busca mantém minúsculas Unicode e conjunção de palavras. Parar no sexagésimo acerto conserva ordem, modos e ações, inclusive quando o candidato procurado aparece tarde. Busca vazia dispensa normalizar candidatos. |
| `step` 212, `accept` 221, `palette_list` 388 | Setas, Enter e desenho recomputam entries. Um cache precisaria invalidar texto, modo e cada feed. A aceitação por posição merece teste próprio se a lista mudar entre o quadro e Enter. |
| `notice_list` 446, `inspection` 511 | Lista de jobs e avisos com caminhos acionáveis. O diálogo diferencia espera, erro e resultado, só oferece instalação admitida. A API de actions continua recebendo Path. |

### `pages/runtime.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `percent` 16, `component` 20, `components` 31, `expand` 48 | Percentuais, nomes e agrupamento de processos por componente. A busca linear opera sobre conjunto pequeno de categorias e conserva ordem. A expansão guarda chave de sessão ou processo. Verificar reaproveitamento de PID em outra sessão. |
| `runtime` 77 | STX2. Emprestar sessões vivas e selecionada do mesmo snapshot e consumir até 14 encerradas por iterador. Preservar a listagem separada de execuções privadas e o filtro de expansão. O retorno antecipado sem sessão merece controle quando só houver execução privada. |
| `session_row` 265, `art` 337 | A linha retém ID para clique. Totais de sessão e CPU viva têm fontes distintas. ART rejeita origem divergente ou amostra ausente. Não inferir ausência de coleta por valor zero. |

### `pages/performance.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `bars` 20, `session_picker` 106, `summary` 126 | Escala de barras demanda máximo antes do desenho. Picker reacquire a aba gráfica. Resumo percorre séries por tipo e calcula estatísticas e comparação por controle. Antes de agrupar, medir volume de séries e preservar omissão de grupos vazios. |
| `performance` 60 | STX3. Resumo não consulta sessões. Outras abas mantêm um Arc da lista enquanto métodos mutáveis recebem a sessão emprestada por collect::default. Preservar seleção explícita, preferência implícita e mensagem de ausência. |

### `pages/graphics.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `squeeze` 17, `size` 25, `yes` 28, `presentation_facts` 114 | Agrupamento de picos, dimensões, presença e fatos da apresentação. Respeitar diferenças entre zero e não registrado e o denominador de quadros cobertos. Testar futuro limite zero de squeeze antes de aceitar origem variável. |
| `layer_tree` 241, `layer_detail` 428 | Árvore reconstituída por filtro, seleção por ID, fallback apresentado ou primeiro e escala pelo conjunto. Seleção explícita pode alcançar camada filtrada. Decidir comportamento antes de restringir universo ao desenhado. |

### `pages/services.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `tone` 10, `time` 18 | Mapeamento de uso e unidade de tempo. A decisão de evidência de retirada da oferta permanece no leitor e no relatório, sem consulta nova neste formato. |

### `pages/diagnostics.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `tint` 16, `failures` 26, `diagnostics` 54 | Texto e aplicativo filtram grupos de falha. A cópia permite recortar hits sem mutar o original. Comparar memória antes de converter em vistas emprestadas por grupo e sessão. |
| `fault_detail` 233, `plural` 315, `title` 320, `report` 329 | Origem por arquivo, sessão e linha antes de associar falhas. A lista é limitada mas o relatório pode precisar de mais dados. Manter exportação, singular e título consistentes. |

### `pages/mod.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `choice` 40, `verdict` 48, `regime` 69, `regime_tag` 73, `running` 80, `short` 98, `age` 104, `when` 112, `host` 119 | Alternativas e rótulos dependem de estado, regime, relógio e host. Não transformar ausência de valor em capacidade ativa. Conservar recortes de texto em fronteiras válidas. |
| `subtitle` 140, `synced` 186, `content` 195, `welcome` 230, `dropdown` 244 | Subtítulo e sincronização dependem da página. O menu captura alternativas para o disparo posterior. Preservar a condição de boas-vindas sem workspace. |
| `default_session` 255, `session_choices` 259 | Seleção em collect::default aceita prefixo. O menu expõe até 24 opções e captura ID próprio. STX3 reusa a mesma função no snapshot retido temporariamente. |
| `select` 287, `next` 288 | Setas reconstroem lista de aplicativos ou casos e mantêm seleção dentro dos limites. Logs delegam a move_record. Verificar empates de nome e pacotes ausentes antes de remover strings intermediárias. |

### `ui.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `set_roomy` 14, `tall` 18, `row` 27, `col` 30, `under` 36, `named` 44, `icon` 51, `mono` 59, `label` 66, `strong` 72, `small` 79, `body` 86, `dot` 93, `rule` 96, `grow` 99 | Elementos básicos, altura contextual, IDs e tipografia. Construções semelhantes criam elementos com propriedade separada. Manter estilos por quadro. |
| `render` 105, `tip` 121, `button` 132, `marked` 159, `unavailable` 177, `link` 197, `segments` 210, `segment` 218, `filter` 236, `picker` 256, `field` 259, `checkbox` 273, `toggle` 285 | Ajuda, botões, filtros, seleção e controles. IDs e callbacks vivem até o evento. Evitar cache global de elementos ou alteração de foco, rótulos e disponibilidade. |
| `progress` 304, `bar` 308 | bar soma o prefixo a cada parte positiva. Custo quadrático potencial. Provar acumulador em ordem IEEE idêntica incluindo vazios, negativos e limiar 0,999. progress de uma única parte não motiva complexidade extra. |
| `pair` 334, `metric` 358, `notice` 377, `empty` 387, `tile` 411, `split` 453 | Pares, métricas, avisos, estado vazio, cartões e divisão de painéis. Preservar largura, quebra de linha e estado de ausência. |
| `line` 481, `targets` 585, `plot` 611, `columns` 627 | Linha e alvos precisam dos limites antes de mapear pontos. columns soma segmentos para a escala e novamente para a coluna. Testar soma armazenada por coluna se cardinalidade justificar alocação auxiliar. |
| `tally` 684, `counted` 695, `histogram` 707, `tone` 778 | Contagens, histograma e tons. Estatística, extremo e classes têm usos distintos. Testar conjunto vazio, amostra constante, último intervalo e posição dos marcadores. |

### `input.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `new` 49, `text` 62, `set` 65, `left` 74, `right` 82, `select_left` 90, `select_right` 94, `select_all` 98, `home` 103, `end` 107, `backspace` 111, `delete` 123 | Texto, cursor e edição. Limites anteriores e seguintes dependem da seleção. Não fundir movimento com seleção ou apagamento sem controlar clusters Unicode e direção. |
| `on_mouse_down` 135, `on_mouse_up` 151, `on_mouse_move` 155, `show_character_palette` 166, `paste` 175, `copy` 181, `cut` 188 | Mouse, paleta e área de transferência. Paste transforma LF em espaço, cópia e corte dependem da faixa. Preservar notificações de mudança e eventos de plataforma. |
| `move_to` 197, `cursor_offset` 204, `index_for_mouse_position` 212, `select_to` 230, `offset_from_utf16` 244, `offset_to_utf16` 259, `range_to_utf16` 274, `range_from_utf16` 278, `previous_boundary` 282, `next_boundary` 290 | Posição visual, offsets UTF-8 e UTF-16 e fronteiras de texto. Conversões percorrem prefixos. Provar passagem dupla de extremos num único percurso com emoji, combinação e posição interior de surrogate. |
| `text_for_range` 299, `selected_text_range` 311, `set_selected_text_range` 323, `text_length_utf16` 335, `marked_text_range` 343, `unmark_text` 353, `replace_text_in_range` 359, `replace_and_mark_text_in_range` 383 | Interação IME. Faixa explícita precede marca e seleção. Substituição marcada recalcula deslocamento após editar. Uma única conversão anterior não serve para os novos offsets. |
| `bounds_for_range` 422, `selection_bounds_for_range` 446, `character_index_for_point` 458, `id` 489, `source_location` 493, `request_layout` 497, `prepaint` 510, `paint` 608, `render` 652, `focus_handle` 684, `bind` 689 | Geometria, layout, prepaint, pintura, foco e binding. Layout anterior só pode ser reutilizado enquanto o texto e dimensões coincidirem. Confirmar ausência de geometria e foco alternado. |

### `pages/applications.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `listed` 19, `app_key` 62, `applications` 70, `app_state` 201 | Aplicativos filtrados por aba e texto e ordenados por estado ou nome. Clones e chamadas de minúsculas em sort_by_key são candidatos a chaves locais. Preservar app_key e primeiro resultado na seleção. |
| `app_table` 216, `launch_or_show` 367, `app_grid` 384, `app_detail` 433 | Tabela e grade têm navegação própria. Abrir aplicativo e focar janela têm efeitos distintos. Detalhe percorre sessões e limita cenários e permissões visíveis. |

### `pages/benchmarks.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `benchmarks` 16, `laboratory` 37, `where_time_goes` 362 | Laboratório filtra por tipo, grupo e texto. Em 137–138 duas cópias de séries sustentam ações independentes. Avaliar Arc por seleção e contagem do lote uma vez. Ordenação de spans por tempo não pode mudar escopo. |

### `pages/compatibility.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `compatibility` 16, `evidence_of` 167, `reports` 311 | Compatibilidade cruza app, cenário, caso e lote. Contagens de falha e aprovação podem compartilhar percurso apenas no mesmo lote. Não inferir sucesso de ausência nem perder referência da ação de relatório. |

### `pages/documentation.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `read` 21, `follow_link` 34, `inline` 68, `block` 117, `documentation` 244 | Leitura e navegação por âncora e caminho. Blocos calculam largura antes de mostrar até 200 linhas de tabela. A página limita blocos e links. Preservar limites e índices de links ao reduzir cópias. |

### `pages/environments.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `kind` 15, `sessions_in` 26, `environments` 39, `lifecycle` 115, `environment_detail` 152 | Identidade do ambiente antes de pesquisar sessões. Repetição da filtragem por linha, ciclo e detalhe. Uma visão por quadro poderia servir aos três com prova de correspondência e ordem, inclusive mais de uma sessão viva. |

### `pages/launches.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `ms` 16, `mib` 19, `strip` 23, `phases` 83, `measured` 108, `named_app` 117, `launches` 128, `launch_plan` 237 | Unidades, agrupamento, aplicação e edição de plano de lançamento. Deduplicação em ordem de encontro e ordenação dos regimes preservadas. Não executar plano durante a projeção. |
| `launch_results` 368, `phase_table` 483, `launch_history` 569, `group_list` 641, `group_compare` 710 | Resultados e fases por grupo, pontos ordenados por chaves temporais e comparação com escopo próprio. Verificar colisão de lançamento de mesmo app e instante antes de indexar por par. |

### `pages/overview.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `heading` 19, `to` 37, `overview` 47, `last_batch` 263, `launch_card` 371, `failure_card` 448, `evolution_card` 505 | Resumo e navegação. last_batch repete contagens por status para barras e números. Testar redução por lote preservando prioridade de falhas, bloqueios e itens mostrados. Cards mantêm origem separada. |
| `regressions` 523, `milestone` 611, `in_progress` 693, `activity` 773, `shelf` 856, `mark` 908 | Regressões exigem contrato correspondente. Marco e atividade percorrem tarefas, agentes e commits. Ordenação consulta dados repetidamente. Provar chave por item antes de antecipar trabalho. Prateleira precisa casar pacote vivo. |

### `pages/releases.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `closed_per_build` 13, `tests_per_build` 66, `releases` 113 | Agregação por build e recorte temporal. Busca por número renderiza números dentro de find. Preservar versão canônica, relação com digest instalado, lotes entre instantes e limites de exibição. |

### `pages/roadmap.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `criteria` 13, `standing` 33, `roadmap` 53, `open_path` 263 | Critérios e andamento unem quadro e detalhes. Busca de tarefas repetida por marco e ordenação dependente de bloqueios. A abertura de referência deve continuar sendo um gesto explícito. |

### `pages/settings.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `option` 23, `switch` 50, `settings` 63 | Opções e preferências do Studio. A leitura de sessões vivas na ação reflete o instante do clique. Não transportar autorização a partir do estado visual. |

### `pages/tasks.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `tint` 10, `claims` 20, `item` 43, `filtered` 81, `tasks` 94, `pick_task` 247 | Tarefas e critérios filtrados por estado, prioridade e área. Cópias posteriores de tarefas por marco podem ser substituídas por índices locais com prova de estabilidade e itens sem marco. |
| `kanban` 258, `card` 337, `task_list` 386, `task_detail` 444 | Kanban, cartões, lista e detalhe. Manter regra de juntar Later e Next, diferenças na ordenação, limites de 12 cartões e 120 itens e identidade nas ações. |

### `pages/tests.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `cases` 16, `tests` 35, `groups` 214, `case_row` 298 | Busca e ordenação por componente. Grupos contam falhas, aprovações e proporções separadamente. Agregar no escopo filtrado sem misturar com totais gerais e manter prioridades da seleção. |
| `comparison` 382, `case_detail` 467, `bar_of` 653, `actions_source` 658 | Comparação, detalhe e gráficos usam lote, dependências e origem do caso. A lista de 80 alterações não limita o total. Preservar ausência de dependência e escolha de evidência. |

### `assets.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `load` 61, `list` 70, `antialias` 82, `fonts` 108 | Recursos incorporados emprestados, enumeração por prefixo e configuração de fontes e antialiasing do host. Manter duração dos bytes e observação das preferências do processo. |

### `capture.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `shot` 17 | Especificação de captura. Repetições consomem partes diferentes. Preservar dimensões e seleção de página. Não produzir capturas no piloto. |

### `main.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `arguments` 65, `version` 112, `package` 120, `keys` 136, `menus` 163, `main` 187 | Argumentos, versão, caminho de arquivo, atalhos, menus e janela. A fila assíncrona escolhe o primeiro APK reconhecido e aciona inspect. Rever URL incompleta, UTF-8 e custo de formar mensagem de valor ausente mesmo quando válido. |

### `prefs.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `default` 27, `file` 43, `load` 59, `parse` 66, `value` 86, `save` 100 | Defaults, seleção do arquivo, leitura, conversão e publicação via extensão part. Verificar no futuro autores concorrentes e substituição da pasta. Não tocar preferências pessoais. |

### `presenter.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `window` 7, `show` 14 | PID e instante do processo preview são verificados antes de pedir ativação ao AppKit. A consulta do processo corrente e o pedido são distintos e não autorizam encerramento. |

### `theme.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `set_light` 37, `t` 42 | Tema corrente lido no desenho. Escolha de cores frequente mas sem evidência de custo que justifique guardar valores após alteração de aparência. |

### `usage.rs`

| Funções e linhas originais | Decisão e dependências |
|---|---|
| `new` 24, `launch` 42, `calls` 51, `settings` 67, `drop` 73 | Auxiliares congelados. Preparação, comandos registrados, preferências temporárias e limpeza envolvem disco e diretório do processo. Não executar nem alterar. |
| `open` 86, `host` 99, `read` 105, `until` 111, `shows` 119, `click` 128, `keys` 135, `page` 139 | Controles congelados de janela, atualização, espera, busca, clique e navegação. Não substituir prazos e avanço de relógio por consultas isoladas. A correspondência sobre Inspect usa curinga no primeiro campo. |
## Próximos controles

- Em integração, exercitar troca de checkout durante a leitura do índice de paleta. STX6 controla a entrega em isolamento. O turno por si só muda também ao navegar, por isso a guarda compara a identidade do coletor.
- Mensurar uma passagem por lote para approved, failed, blocked e settled, incluindo estados desconhecidos. Não reutilizar totais gerais em filtros e grupos. Testar listas vazias e ordenação estável.
- Comparar alocações por evento de entrada e por desenho, isolando leitura de arquivos em board ou follow_then do custo de UI. Exercitar legibilidade em modo usuário e desenvolvedor com o mesmo snapshot.
- RTK via daily para escopo e revisão. Context Mode local para consultas, processamento das origens, resumos por função, diffs e logs. Uma consulta de actions encontrou a virada de HEAD, repetida após conferir o índice de 50dad60e e a igualdade do Studio. Sem indexação própria. Não publicar capturas de usuário ou confundir o tamanho do índice com economia aferida.
