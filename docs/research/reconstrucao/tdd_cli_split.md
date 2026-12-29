# AET-245 e AET-252 · explicação, gramática e despacho

## Plano antes dos pilotos (d2043649)

Seguir [a fila e as dependências](proxima_cli_d204.md). Nenhum caso aciona coletor, launcher, laboratório, credencial, pacote ou Binder. Novos pilotos em tests/reconstrucao. Cada seletor deve ser executado separadamente. Preservar as montagens existentes até integração coordenada. Registrar separadamente falhas de montagem e controles que já passem na origem.

### Decisão a validar

O contrato de explicação existente em natural/mod.rs:15–46 e 217–220 é produzir intenção e comando equivalente, sem executar. O plano do perfil restringe a explicação de diagnóstico a campos permitidos. Em cli/mod.rs:99 o desvio para explain ocorre antes da extração por profile/request.rs. Um run tradicional passa por grammar::is_natural:49 e pode cair em cópia integral do argv. A mesma hipótese vale para profile-next. Em perfil com sintaxe natural, erros e detalhes também podem conter valores livres. A recusa deve impedir que um tratado como desconhecido seja reemitido por fallback. A classificação deve acontecer mesmo em build reduzido que não inclui a implementação do perfil.

Avaliar a intenção pelo parser que executaria a ação, sem iniciar ação nem inferir disponibilidade ou autoridade de um pedido aceito sintaticamente. Uma forma segura sem o recurso é recusar por categoria, sem valores. Preservar formas comuns (inclusive logs no alvo e palavras que também são nomes de opções quando legítimas) e os diagnósticos de comandos sem perfil. Uma descrição sanitizada não pode fazer parecer que uma operação já ocorreu. Não prometer ocultação de todo comando arbitrário pelo simples uso de explain.

### Matriz da unidade

- R245-EXPX1 a 3 em cli_explain.CliExplain. Usar valores fictícios únicos para alvo, destino e erro, linguagem tradicional, perfil natural, solicitação administrativa, comando sem versão disponível e controles de preservação de comando comum. Comparar a resposta de explain diretamente em vez de capturar dados privados. Sucesso de sintaxe não deve significar sucesso de coleta.
- R252-NATX1 a 3 em natural_split.NaturalSplit. Medir alocações de buffers longos em ambiente e destino. Verificar conteúdo, ordem e independência de argv e details, equivalência de gramática e separação dos destinos. Manter a precedência das recusas de permissão e de conflito do benchmark.
- R252-CMDX1 a 3 em commands_split.CommandsSplit. Extração da função real parse_install_options com tipos inertes. Medir clones antes de validar a cauda e atestar propriedade da saída aceita, pacote de origem, confirmação, opções conflitantes e valores que se parecem com flags. Congelar as três funções de teste internas de cli/mod.rs na fachada e verificar rotas e configuração sem mover esses testes.

Reversão por unidade com respectivas montagens. Sem ensaio de integração ou alegação de desempenho nativo neste recorte.

## Red anterior à edição

Ambiente macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. O primeiro e o terceiro piloto EXPX compilam os parsers reais com cfg de keystore, sem transporte ou abertura. O segundo compila natural isolado. Os demais usam selecao.pilot. Cada seletor executado em separado com memória livre acima de 25%, disco superior a 2 GiB, verificação de Cargo antes de cada início e espera quando ocupado. Os nomes recebem o prefixo tests.reconstrucao e os recibos locais o prefixo run-20261229-.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest "tests.reconstrucao.$seletor"
```

| ID | Seletor | Red, 1 | Primeira causa |
| --- | --- | --- | --- |
| R245-EXPX1 | cli_explain.CliExplain.test_core | 034633.QRNnbmXZ | O pedido tradicional explícito de Core reproduziu a sentinela |
| R245-EXPX2 | cli_explain.CliExplain.test_reduced | 034634.UHjm940o | Mesmo resultado sem a feature |
| R245-EXPX3 | cli_explain.CliExplain.test_compatibility | 034744.xAg6XrKv | profile-next reproduziu o pacote depois dos controles comuns |
| R252-NATX1 | natural_split.NaturalSplit.test_environment | 034747.yXTFObul | 3 alocações novas, esperadas 2 |
| R252-NATX2 | natural_split.NaturalSplit.test_export | 034748.5aLQfP3w | 3 alocações novas, esperadas 2 |
| R252-NATX3 | natural_split.NaturalSplit.test_routes | 034749.DHgR6ljd | monólito existente, controle funcional inicial passou |
| R252-CMDX1 | commands_split.CommandsSplit.test_digest | 034750.uaEhuNFO | 2 alocações para digest repetido, esperadas 0 |
| R252-CMDX2 | commands_split.CommandsSplit.test_installer | 034751.z5Fxzmwe | 1 alocação sem confirmação, esperadas 0 |
| R252-CMDX3 | commands_split.CommandsSplit.test_routes | 034752.nqcjtcbR | ausência de módulo launch, hash dos três testes conferido |

A contagem NATX considera somente novas alocações de 4093 bytes, tamanho exato do valor Unicode usado, sem contar crescimento de vetor. CMDX observa as alocações novas apenas dentro do parser real em tipos de dados dublês. Os casos funcionais que ficam depois da primeira falha ainda não têm resultado no Red. Os dois casos de estrutura são controles da distribuição física e preservação. Não demonstram defeito de execução na origem.

Decisão coordenada sobre explain. Manter a explicação histórica do Lab sem extensões e das opções comuns. Essa saída pode reproduzir alvo, caminho e valores informados, por desenho. Não a usar como diagnóstico sanitizado nem prometer confidencialidade geral. Redação obrigatória para pedido explícito ou implícito de Core e para profile-next, inclusive quando o binário não puder honrar o pedido. A saída deve distinguir intenção de comprovação de suporte. Não realizar status, arm, cancel, seleção de instalação ou leitura de arquivo durante explain.

### Confirmação pelo despacho

Para que natural não dependa de profile, a seleção da explicação pertence à fachada da CLI, que já recebe argv. O instrumento EXPX passou a localizar o handler real chamado pelo desvio de explain e usar o mesmo caminho antigo enquanto a nova função não existe. Em repetição anterior à edição os três Red permaneceram pelo mesmo motivo (034850.oTMqSRum, 034857.1kS6bdYD e 034903.7OoZyB6e). O predicado das extensões deve residir no vocabulário compartilhado, sem nova lista. O parser tipado permanece dono da validação quando keystore estiver disponível. Sem o recurso, exige-se recusa estática. Para Next é aceitável recusar a explicação administrativa em todos os perfis em vez de inventar autorização, status ou ação. Os testes de despacho com dublês de explain devem continuar conferindo o verbo bruto, a cauda, o texto de erro e o código de saída.

## Corte em 400d877a

O comando bruto em cli/mod.rs seleciona explain:343 antes de traduzir. O handler recusa prévia de profile-next por categoria. Para run e profile reconhece extensões por natural/vocabulary.rs::is_extension, a mesma função chamada por profile/request.rs. Sem keystore retorna uma recusa estática. Com keystore explica somente a origem e, para Core, o modo solicitado. A descrição é de intenção com disponibilidade desconhecida, inclusive em pedidos que a abertura não pode executar. Usa os parsers reais e descarta todo texto livre de erro. Uma extensão malformada não recai na explicação genérica. A opção explícita de laboratório também recebe explicação por categoria. Sem extensões mantém o fluxo histórico do laboratório e dos demais comandos. O vocabulário é independente da disponibilidade de execução e natural não passa a depender de profile.

### Métodos e invariantes

- natural/parser/mod.rs mantém translate, parse_stop, parse_show, parse_show_dashboard, parse_install, parse_check, parse_verify, parse_uninstall, parse_inspect, parse_diagnose, parse_resolve, parse_call_or_probe, parse_test, parse_activity e consume_duration. Decidir a linguagem, passar as flags tradicionais sem tradução e distinguir tempo do comando e da atividade continua na mesma ordem. A API parse_profile_command é reexportada.
- natural/parser/launch.rs contém parse_profile_command, parse_run_like, parse_with_clause, parse_log_filter_words, parse_export_clause, parse_benchmark, parse_regime e push_unique. Só parse_run_like mudou internamente. Move o valor de ambiente já validado para details e clona uma vez para argv. O caminho tem um único ponto de emissão depois de provar que benchmark e perfil se excluem e que um destino requer um deles. As outras duas cópias de alvo são de entrada emprestada, necessárias para os dois donos. O Refactor retirou o trecho de caminho repetido, inclusive a necessidade de take.
- natural/parser/permissions.rs reúne parse_allow_deny_reset, parse_set, parse_toggle e parse_remove. Nenhum efeito ou confirmação novos. A rota reset environment continua prioritária.
- cli/mod.rs mantém run e usage_error e os três testes congelados. cli/launch.rs mantém visual, strip_bench_export, preflight, parse_launch, default_launch_regime e run_profile_request, incluindo a proveniência da tradução e o empréstimo da lista sem exportação. Em parse_install_options:352 o parser usa referências para digest e instalador até confirmar a cauda completa. Só então produz o digest e os três nomes independentes da origem, sem mudar o valor padrão 2. O Refactor eliminou a segunda atribuição de confirmação, usando a presença do digest ou a opção yes. O tipo Launch e os campos de logging e regime permitem acesso pelo pai para as provas congeladas.
- cli/commands.rs mantém display_command, microg_command e accounts_command com a mesma responsabilidade de formatação e delegação. Os módulos de comandos e lançamento só são incluídos sob keystore. Nenhuma alteração do contrato da biblioteca, da autorização de execução, do Settings, da coleta ou do canal do launcher.

Comparação nominal por Context Mode do conteúdo com 400d877a, normalizando apenas a visibilidade de funções movidas, encontrou mudança de corpo em run (troca do destino de explain), parse_run_like e parse_install_options. A função explain é nova na fachada. O predicado de extensões migrou com o mesmo corpo. Conferência dos artefatos staged e build integrado ficam com a coordenação. A árvore foi consultada por daily e MCP antes da edição. Recibos de testes preservados por evidence-run e inspecionados por Context Mode.

### Green e Refactor

Todos os recibos na tabela têm código zero, mesmo prefixo e reprodução dos Reds.

| Caso | Green | Refactor |
| --- | --- | --- |
| EXPX1 | 035052.nmrp9Bkh | 035134.JiTeywgk |
| EXPX2 | 035053.8G1oOUCa | 035135.7O1mROjW |
| EXPX3 | 035054.OWzgBgS9 | 035136.gCU9mw3R |
| NATX1 | 035055.s3QSLnYz | 035136.SmfTfaki |
| NATX2 | 035112.3kgSYHVV | 035137.EMWKWm4V |
| NATX3 | 035056.dGazjcB2 | 035138.e0rsI1ux |
| CMDX1 | 035057.xFXzlfbP | 035138.ZKxAzAlh |
| CMDX2 | 035057.VwkGrPHE | 035139.sX1ZBQH9 |
| CMDX3 | 035058.3hdhRhdt | 035139.2WbAZi3D |

Em 035055.pLmpufPe NATX2 já alcançou o limite de duas alocações nas duas rotas e revelou um pressuposto incorreto na última asserção do piloto novo. A cláusula with profiling não aceita --out diretamente. A implementação anterior de parse_with_clause já tratava esse token como opção desconhecida. A prova agora exige a mesma recusa e verifica a preservação de caminho com espaços tanto na forma natural and export as json to quanto na forma mista on quickcore --profile --out. Não houve mudança de gramática para aceitar a forma incorreta. O custo caiu de três para dois buffers por valor longo. A recusa de instalação não precisa mais das cópias de dados cujo uso seria condicionado ao aceite. Nos casos válidos persistem uma cópia para o digest e três para os nomes.

### Controles afetados em execução individual

- VERB1 035139.MegNFwFZ e VERB2 035140.1m9UIT6A. cli_dispatch.py usa o mesmo dublê de explicação também no novo escopo.
- ARGV1 035140.qxPmWJYH e ARGV2 035141.PlGgCTmX em bench_argv.py. Montagem do filho launch com ajuste de visibilidade para raiz avulsa.
- PARSE1 035141.UOHEAusb e PARSE2 035142.6WwVATG6 em profile_parse.py. A montagem reúne a entrada da fachada e a rota visual, contando chamadas no ponto de uso do predicado compartilhado.
- CW4 035142.hMMzddBW em cli_workflows.py, usando as mesmas funções em commands. CL2 035143.Rpi9duRe, CL3 035143.5DG3kjgi e CL4 035144.en5F1we5 em cli_language.py, sem edição.
- NCLI1 035145.m4nuaAVJ, NCLI2 035145.LKfGSyfx, NCLI3 035146.T7YPWF6y, NCLI4 035146.NfLszzZI e NCLI5 035147.IqG4VLfH em profile_next_cli.py, importando o mesmo dublê no novo escopo.

Asserções preexistentes preservadas. Nenhum binário de produto ou teste legado executado nesta unidade. Não se extrapola o resultado para latência, domínios fora da CLI ou sigilo de dados no argv do próprio processo.
