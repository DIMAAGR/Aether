# AET-247, AET-249 e AET-252 · Escolhas revogáveis e propriedade da sessão

Em 157a0b7f, controles R252-COPY1 e COPY3 da [recontagem](tdd_copy_audit.md). Fase 3, novos pilotos sintéticos, sem Android, instalação, leitura de aplicativos ou sinais reais. Em caso de reversão retornar aos três métodos de leitura e às três operações de posse, preservando as mudanças locais de installer e a guarda de retorno do host da AET-249.

## E34

Em activity/authority/grants/choices.rs, install_packages_allowed, installs_offered e battery_optimization_allowed consultam três respostas distintas em permissions/requests.rs. A consulta ao mapa de apps usa o UID da sessão. Pode retornar None quando a aplicação não declara aquele acesso. may_offer_installs inclui autorização por loja. transport, handoff, picker e package_installer não podem trocar essas políticas entre si. refresh_choices relê o armazenamento, chama apply, pode habilitar ALL_FILES e retira a fonte se houver erro. Sem fonte, retorna imediatamente. A consulta anterior à atualização evita I/O se o acesso não se aplica. A segunda só é necessária quando o estado pode ter mudado. Mesmo um resultado positivo pode ser revogado. Não usar cache entre requisições nem generalizar para alarmes, que só recarregam um resultado negativo.

COPY1 conta leituras e atualizações separadamente para as três operações, fonte ausente e presente, incluindo revogação, concessão, ausência de decisão e UID de controle. O leitor recebe a política como função estática para manter o empréstimo fora da atualização. O piloto DGR4 mantém a cobertura anterior de alarmes e permissões.

## E46

Em activity/authority/package_installer.rs, own_session e own_session_mut projetam a sessão por id para leitura ou alteração e verificam o pacote de start.bind. abandon_session consulta, verifica e volta à árvore para remover. Deve remover somente uma entrada ocupada do mesmo pacote e descartá-la antes dos dois avisos. O piloto COPY3 observa separadamente buscas, mutação, destruição e ordem de callbacks. Ausência e proprietário divergente produzem a mesma exceção com o id sem remover ou avisar. GET_SESSION_INFO em installer.rs retorna presença zero nesses casos. Preservar essa distinção, a enumeração filtrada e o teste INS de leitura única. O lookup anterior em session_id_for_node verifica existência antes de decodificar o parcel da interface de sessão. Eliminá-lo alteraria a precedência de erro ou exigiria manter um empréstimo através da decodificação e dos efeitos. Contar apenas buscas dentro da operação, sem atribuir a economia ao despacho inteiro.

O registro pode separar resolução de nó, enumeração e avisos depois da última linha tocada em known. A propriedade de empréstimo e abandono da sessão cabe em session.rs, mantendo as operações mutáveis do protocolo e do commit que cruzam o delta do mantenedor na raiz. Ambas as cópias devem preservar a política de origem, os testes e as diferenças locais. A enumeração e o GET usam o mesmo predicado da autoridade sem construir um erro descartado.
Na conferência de GET_SESSION_INFO, answer_installer em installer.rs:62 clonava o pacote inclusive em GET_ALL_SESSIONS. Só CREATE_SESSION transfere a identidade para uma Session durável, depois de recusar usuário, pacote, modo, capacidade e ID inválidos. COPY7 mede a preparação do nome e o ramo real de listagem com escritor sintético, sucesso no usuário zero e controle de recusa fora dele. Espera zero cópias na consulta.
## Execução em 29/12

macOS 27.0 ARM64, Python 3.11.6 e rustc 1.100.1. Prefixo run-20261229-. Para repetir usar `python3 -B -m unittest` com tests.reconstrucao.owner_access e o nome exato na tabela. O contador registra buscas explícitas na árvore, não comparações internas entre chaves.

| ID | Caso | Red | Green | Refactor | Observado |
|---|---|---|---|---|---|
| COPY1 | OwnerAccess.test_refresh | 055503.EdbdsooC | 055628.OHnMIkTX | 055639.e8xojNr5 | 90 → 72 leituras em 54 decisões. Permanecem 18 recargas. |
| COPY3 | OwnerAccess.test_session | 055506.45L46IeR | 055630.17mVJnod | 055640.lbAbeaf3 | 10 → 9 buscas em nove operações, descarte antes dos dois avisos e nenhum efeito nas recusas. |
| COPY7 | CallerPackage.test_borrow | 055545.x84WUHHh | 055631.NXQWhuB2 | 055640.vRRP4aB9 | 1 → 0 alocações frescas no trecho de listagem, sem contar o escritor real. |

refresh_choices mantém a decisão sobre aplicação e perda da fonte. O caminho sem armazenamento retorna a leitura anterior e o caminho com armazenamento consulta a política outra vez mesmo se a recarga não produzir uma nova decisão. Não inferir disponibilidade do arquivo ou ativar uma leitura adicional para decidir.

O predicado pertence a Session. O filtro genérico preserva o tipo de empréstimo, inclusive mutável, sem duplicar a permissão. entry remove o registro já examinado. O pacote é emprestado no despacho comum, com to_owned na construção da sessão. O estudo de viabilidade inicial excluía a extração de known, awaited e answer_session. O plano revisado mantém esses métodos no pai. registry concentra resolução de nó, avisos e enumeração, session concentra posse, empréstimo e abandono. A transição preservou os dez trechos locais com três linhas de contexto. Simulação privada 055610.3lsiETeX e aplicação 055628.yJXVhnUL, seguidas da confirmação dos 18 arquivos em 055654.XibI3nKF.

Repetição após formatação das folhas novas. INS1–5 em 055641.Sax7JNd8, 055641.Dh0dqQbm, 055642.OXpSSmYA, 055642.F5Vmvyee e 055643.RrfZ2U7G. DGR4 e VAR6 em 055643.Ks7ilQAC e 055644.4p96DDsX. Todos com saída zero. O contador de operações não estima o custo de uma árvore vazia, alocações internas do mapa ou a latência de I/O real.
