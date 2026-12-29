# AET-248 · Recibos, regimes e trabalhadores

## Antes da edição

Em 400d877a, com as mesmas três origens da [revisão](proximo_core_d204.md), preservar reexports, caminhos lógicos dos testes, limites de admissão e duração dos recursos. Seletores Python em tests.reconstrucao.core_session_split.SessionSplit. Os testes antigos permanecem dados para hash e conferência de caminho. Sem execução de legado ou de código convidado. A validação de Cargo compete à coordenação.

* CS1 startup. Deixar Record, collect, finish, memory e o sufixo inline na fachada. Levar somente parse a receipt com import privado. Conferir a origem única e o hash. Nos três testes StartupReader manter exatamente as injeções e asserções, inclusive o limite de uma travessia de preview. Não combinar leituras ou revalidar cedo.
* CS2 regime. Enum e semântica pura no domínio, mesma feature, exportação pública via fachada. Prova sem dependências do domínio para a composição. Confirmar default, três grafias, rejeição e presença do servidor. Composição do QuickCore em um irmão de regime. A matriz B2 continua incluída da profundidade original.
* CS3 binding. No último check_path reutilizar o state de Installed e manter a validação na mesma etapa. Emprestar a lista de idiomas do binding ou do perfil até preparar o overlay. Não reutilizar referências para as tabelas que a aplicação pode alterar. Exercitar empréstimo e ausência de cópias intermediárias com sentinelas, incluindo seleção, fallback, erro e identidade inválida. Não suprimir a cópia do estado parado usada pelo commit posterior.
* CS4 processos. Declarar processes sob app_worker via path relativo para manter campos privados acessíveis aos testes do pai sem publicá-los a irmãos. O diretório físico é activity/processes. O nome lógico dos testes continua em activity::app_worker. Conferir o sufixo desde reconstrucao_stop e os tipos acessíveis, incluindo rejeição por um irmão. Repartir preparo de perfil, inicial, companheiros, via direta, gerenciada e supervisão, preservando ordem e vínculo.
* CS5 splits. Uma string em ordem de inventário, sem coleção temporária de strings nem formatação por elemento em um novo buffer. Ausência de variável quando não houver entradas. Comparar os bytes, número de visitas e alocações com a versão anterior em dados artificiais. Sem extrapolar para tempo real de abertura.

## Corte observado

* startup/mod.rs:20–110 preserva Window e Record, incluindo leitura pelo descritor e validações finais dos dois nomes e diretório antes de publicar. A porta privada receipt::parse recebe as duas observações originais. Um texto passa por broker.lines e um por preview.lines. Mantive a conversão de PID e número do primeiro quadro e as duas sequências de ordenação. A fase interna valida os marcadores. A externa insere os relógios do Core na série. A API de Sample, measure e power_mode e o observador de memória permanecem na mesma árvore.
* domain/regime.rs:15–36 recebe o tipo e a seleção sem dependência da composição. A visibilidade de uses_system_server passa de activity para crate::core para permitir a chamada da composição ao domínio sem caminho de retorno. A função não é pública à CLI. O default continua SystemServer e os dois regimes gerenciados usam o servidor. app/activity/regime.rs mantém o manifesto, as exportações, a suíte de cinco casos e a matriz por inclusão relativa. A única declaração nova em activity.rs é mod quickcore.
* quickcore/mod.rs:45,56 separa commit do planejamento e conserva a posse da lease pelo chamador até a retirada. A geração, dono, referências de diretório de armazenamento e hold copiados ao entrar na composição são escalares ou empréstimos. quickcore/binding.rs:13 recebe a instalação uma vez e entrega DirectLaunch, o commit opcional e o controle. A decisão, os pacotes e os descritores saem pela mesma ordem. O PropertyReader local de preparação pode ser liberado ao concluir o plano, antes de abrir o presenter. O leitor contém o caminho e informações de propriedades lidas em memória. Não é a guarda do processo nem o pin da instalação. settings.rs:18,49,54 concentra a projeção das tabelas e os relógios de Android sem confundir horário de apresentação com relógio do convidado.
* O vínculo em binding.rs empresta a lista com as_deref e usa o fallback do perfil apenas na ausência da lista. app_languages::prepare continua fazendo a cópia própria exigida por AppLanguages. O overlay, quando selecionado, substitui só a lista da aplicação. A validação tardia usa installed.state.code_path emprestado depois do tratamento dos idiomas. O teste compara os ponteiros e os erros nesses dois pontos, inclusive erro de idioma anterior à rejeição do caminho. A cópia de LaunchState só quando stopped continua necessária para comparar a versão anterior à projeção. Não houve remoção das revalidações externas.
* app_worker.rs conserva wait_for_activity, RUN_ACTIVITY, KILLED e ENDED e os testes. O caminho #[path = "processes/mod.rs"] mantém o dono lógico app_worker::processes dentro de app_worker. A declaração é privada. O controle negativo sobre a declaração de Worker exige E0616 ao tentar ler child de um módulo irmão da fachada. Os campos usados por literais das provas ficam acessíveis a app_worker via pub(super) no módulo de processos e pub(in super::super) nos filhos. A visibilidade dos métodos de composição é delimitada a crate::core::app::activity. Não há um segundo mod processes na raiz de activity. Uma futura mudança da profundidade da fachada app_worker requer revisão desses caminhos.
* processes/mod.rs:35–195 mantém a posse e o fim do worker e o protocolo de liberação. profile.rs:8–228 prepara a política e o comando. initial.rs:31–193 valida as identidades de bind, PID e sequência na criação. companions.rs:21–83 detém os canais específicos de processos adicionais. direct.rs:34–395 conserva as barreiras anteriores e posteriores à projeção e o atestado de drain. managed.rs:12–84 trata transferência, poll e parada no fluxo gerenciado. Este último é o consumidor ManagedWorker. Não houve edição do módulo de SystemServer em binder_domain/managed.rs.
* As regiões físicas históricas começam em tests da inicialização e do regime e em reconstrucao_stop do worker, incluindo os auxiliares. São respectivamente 2.239, 5.924 e 33.378 bytes comparados à revisão anterior por digest no piloto. A inclusão de lockfile continua no arquivo original. A verificação de texto não substitui a compilação integrada e a enumeração de nomes.

## Evidência focal de 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1, diretório temporário privado por compilação, umask 077 restaurado. Um caso por chamada de `evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.core_session_split.SessionSplit.test_SUFFIX`. IDs com prefixo local run-20261229-. Os Red são recusas do layout antigo antes dos controles de comportamento. Não significam falha de funcionamento dos algoritmos originais. A etapa de revisão incluiu rustfmt somente nos arquivos novos sem descer pelos filhos, 035637.tPKwnesw. Conferidos os recibos sem filtragem de stdout ou stderr. RTK para revisão e alterações locais, pesquisa e processamento com Context Mode e conferência de texto original nos trechos editados. Sem execução de casos congelados.

| Sufixo | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| startup | 035235.iNSXe5hC | 035407.TFBboDFO | 035641.avvF8HYk |
| regime | 035235.11WYzDEZ | 035451.jcVzkoN4 | 035641.vHBvv3Lv |
| binding | 035235.a9QlzINl e 035356.EA2QJGLA | 035454.o3OG8ZUK | 035642.I7o52xwR |
| processes | 035235.mZu9XXeQ e 035356.cL23dkKQ | 035550.ZkB553fP | 035643.J70ELkWI |
| splits | 035235.1NtQtSoN e 035356.RR0uFPDp | 035551.leptepRH | 035643.sWt7n9uR |

Os três últimos Red foram repetidos depois de completar os dublês e o controle negativo de privacidade, antes de editar as origens. No piloto de splits, zero entradas não definem variável nem alocam. Com 1, 2 e 127 entradas houve uma alocação inicial por lista, ante 3, 4 e 129 com a sequência anterior de format, collect e join. O mesmo comando sintético recebeu os mesmos bytes inclusive nomes longos Unicode. O contador FRESH exclui realloc e a cópia interna de Command::env fora do dublê. A sequência enumera splits uma vez. Não se deduz ganho temporal ou limite de bytes real desses números.

As montagens de StartupReader usam parse do novo arquivo, preservando o ponto de troca de versão. AppWorker localiza os dois impls em processes/mod.rs e a chamada efetiva em companions.rs. O controle de custo usa as regiões originais em profile e direct. Stop continua contando a ocorrência em todo o conjunto. SupervisionText preservou a montagem anterior porque as constantes permanecem na fachada. Cada repetição abaixo reportou um caso e saída 0.

| Caso | Green | Refactor |
| --- | --- | --- |
| R241-SR1 | 035407.vG75kAHk | 035644.LQROydoH |
| R241-SR2 | 035409.N0D7a1Bu | 035644.0cTZbX9h |
| R241-SR3 | 035410.7OtnrzBq | 035645.bPjsudQt |
| R248-AW1 | 035620.xCt88zQh | 035645.Fkd5eDvy |
| R248-AW2 | 035621.FLKudoG5 | 035645.VWULxQe1 |
| R247-P3 | 035622.B7GnvUBF | 035646.R9vDXHFp |
| R247-P4 | 035622.sRtabOcS | 035646.16mJ64Ws |
| R248-S9 | 035623.JvHaQPh8 | 035646.KwEjx20t |
| R248-VIEW4 | 035623.JFVN6nCq | 035647.ffFhJnWZ |
