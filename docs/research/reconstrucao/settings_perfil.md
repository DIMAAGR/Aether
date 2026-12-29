# AET-245 · Reservar a próxima abertura pelo Aether Settings

Investigação e plano antes do Red em 6c97e75c, incluindo a CLI nova presente na árvore de trabalho. A consulta no índice não tinha o novo next.rs e indicava cli.rs desatualizado. Conferi as fontes ativas por Context Mode e estado via RTK. Na primeira leitura o símbolo NextProfile do Core ainda não constava na busca local. A integração completa depende da outra frente.

## Fronteira observada

* interfaces/settings/src/main.rs:13–24 seleciona o caminho absoluto do executável. cli.rs:31–46 usa Command sem shell, valida saída UTF-8 em sucesso e reduz falha à primeira linha. load:48–95 monta o catálogo com até dez comandos, incluindo contas. Não consultar cada instalação nessa passagem.
* src/interfaces/cli/mod.rs:105–107 condiciona profile-next a keystore e telemetry. profile/next.rs:13–51 aceita arm com flag opcional final --deep, status ou cancel sobre um pacote. Escreve uma única linha JSON fixa e pode falhar depois de efetivar uma mudança. O protocolo não informa identidade física ou geração. Nenhuma inferência pelo nome apresentado, nenhum segundo efeito em erro e nenhum acesso do Settings aos arquivos privados do Core.
* model.rs:365–379 não contém identificador de instalação. Page::App usa o pacote (553–565), tanto na lista como por link. Em window.rs:712–766 a página existe também para registros parciais. Escolha um cartão após manage em app_page:1563–1579 só para instalação completa. Não depender da leitura de permissões, da existência do launcher ou de uma abertura atual. Developer:1484 explica ambientes, sem contexto de aplicativo selecionado. Não duplicar ali a listagem nem introduzir menu global.
* window.rs:354–365 mantém um trabalhador serial. work:1797–1872 normalmente refaz load após mudança. deliver:1874 volta à fila principal. A resposta específica pode encerrar a iteração como Preview, sem reler todas as contas e aplicativos. show:659–709 reconstrói tags e preserva rolagem na mesma página. perform:1310 segura o empréstimo dos alvos, que deve terminar antes de reconstruir o cartão. Não consultar a CLI durante desenho.

## Proposta aprovada para controle focal

Modelar operação, estado confirmado e solicitação identificada em model.rs. Uma consulta explícita Check distingue estado não lido de indisponibilidade e de Off. Só após resposta válida disponibilizar as escolhas pertinentes de agregado, detalhado e cancelamento. Indicar custo adicional de detalhes, escopo da próxima abertura e que consultar de novo atualiza a observação. Não prometer gravação em curso ou iniciar o app. Reutilizar row, card e button com nomes acessíveis. Zero comandos ao carregar, desenhar ou voltar à página. Um processo sob demanda por ação, sem temporizador, cadastro global ou segunda consulta automática. Alternativas de sondagem por pacote, consulta em cada redesenho e leitura direta dos arquivos trazem custo proporcional ao catálogo, risco de ciclo ou duplicação de autoridade.

Cli::run deve receber argv tipado e devolver somente as três linhas canônicas com LF. Rejeitar resposta incompatível com a operação, bytes extras, duplicatas, estado desconhecido, erro do executável ou CLI antiga. Mostrar indisponibilidade explícita e oferecer nova consulta. Não encaminhar stderr à página. Usar Job e Answer próprios com pacote, operação e identificador monotônico da solicitação. Recusar clique concorrente, resposta de outra operação, resultado fora da página e retorno antigo após A→B→A ou troca do catálogo. Invalidar na mudança de escopo e em Loaded, inclusive após falha. Nenhum desses controles concede autorização. A CLI revalida a instalação quando o trabalho é executado. O protocolo por pacote não garante a identidade daquela exibida antes de uma substituição externa. Uma solicitação já aceita na fila pode terminar depois da navegação.

## Provas propostas

PS1 confere argv de cada ação, pacote distinto do rótulo e uma chamada. PS2 confronta a matriz operação × estado e entradas inválidas, incluindo falha sem repetição. PS3 controla ordem, duplicatas, identidade e invalidação. PS4 verifica o custo de entrega, integração do cartão e controles disponíveis, com dublês determinísticos. Casos isolados em tests/reconstrucao/settings_profile.py sem execução do Aether, conta, instalação, rede ou AppKit. Uma verificação real de acessibilidade, navegação, acionamento e consumo pelo Core continua necessária no lote. Reversão conjunta do cartão, adaptador e estado, sem alteração do armazenamento.

## Implementação e evidência isolada de 29/12/2026

O Core apareceu na árvore durante a revisão. Em src/core/app/activity/visual/next_profile.rs, profile_next seleciona o pacote pelo nome exato, mantém a guarda do contêiner, recusa transação pendente e delega autorização a profiling::installation. Arm devolve o modo solicitado, Status o modo pendente e Cancel devolve ausência. Sem pedido, Status e Cancel ainda autorizam antes de responder. Esse contrato confere com as alternativas aceitas por Cli::profile_next. Leitura de fonte, sem executar o produtor.

ProfilePanel separa observação, espera e falha. begin recebe apenas ações permitidas na sessão da página, avança o serial com soma verificada e preserva uma cópia da solicitação. finish aceita uma única resposta igual, invalidate descarta espera e resultado sem zerar o serial. description distingue comando indisponível de Off. Controller::show invalida em mudança de página e answered invalida ao receber catálogo. perform confere o pacote da página, trata erro de envio e solta o empréstimo antes da reconstrução. O novo ramo em work retorna ao laço sem chamar load. Profile_card só constrói controles para ações pertinentes, com Check desativado enquanto o trabalhador responde. O botão de abrir continua independente, portanto aguardar a confirmação antes de iniciar o app. Uma observação já pode estar desatualizada após mudança por outro cliente.

[Piloto](../../../tests/reconstrucao/settings_profile.py) em macOS 27.0 arm64, rustc 1.100.1 edição 2024, temporários privados. Comando por seletor, substituindo o sufixo pela coluna da tabela.

```sh
(umask 077 && ~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.settings_profile.SettingsProfile.test_arguments)
```

| Caso | Sufixo | Red 1 | Green 0 | Refactor 0 |
| --- | --- | --- | --- | --- |
| PS1 | test_arguments | 025338.wBTQAKQH | 025428.TI4j3LTV | 025459.1fi4c7uW |
| PS2 | test_fixed_replies | 025338.lRDeeAQE | 025430.RLzofhbd | 025501.F93r7GWi |
| PS3 | test_scope | 025338.qG0sBQEs | 025431.0kexOuuT | 025502.IrHBFGz0 |
| PS4 | test_on_demand | 025338.dtMHj380 | 025439.hgrUshqu | 025503.jynbn5c6 |

Recibos run-20261229- seguidos do identificador. Os Reds foram de ausência das interfaces de leitura, painel e entrega necessárias aos casos. As provas verdes exercitaram as quatro formas de argv, 44 combinações de resposta e ação, erros sem repetição, respostas divergentes, duplicadas e antigas, A→B→A, indisponibilidade e uma entrega sem recarregar o catálogo. Em 025431.Km4Lcgda PS4 incluiu o método novo adjacente na extração de load, gerando falso positivo. Restringi o recorte ao corpo de load. O Green de PS4 advertiu sobre trecho inalcançável no dublê de um único Job. O Refactor acrescentou o ramo normal de carga ao dublê, exigiu indisponibilidade explícita, conferiu a página no clique e melhorou os rótulos. Cada resultado final tem um teste aprovado sem avisos. A ligação visual foi inspecionada por estrutura, o trabalhador foi exercitado por seu ramo e o transporte foi simulado. Não houve prova de clique nativo, de instalação ou de perfil real.

As seções de teste congeladas de cli.rs e model.rs permaneceram idênticas ao índice. Nenhuma linha com prefixo interfaces/settings/ foi encontrada em indices/{funcoes,revisoes,revisoes_admin,revisoes_studio}.tsv. Incluir os métodos novos no inventário específico quando essa raiz for coberta. Busca e inspeção local pelo Context Mode, verificação de estado via RTK, recibos brutos preservados. Nenhuma sincronização em paralelo.
