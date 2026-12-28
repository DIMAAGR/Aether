# AET-165 · QGK Inspector no Studio

Recorte de apresentação somente leitura. Base de investigação `e0801c84`, árvore em `19d73da1` durante a edição com a implementação do Admin em paralelo. [Página QGK](../../../interfaces/studio/src/pages/qgk.rs), [cores de estado](../../../interfaces/studio/src/pages/mod.rs#L59) e [prova estrutural](../../../tests/reconstrucao/inspector.py#L11).

## Origem e autoridade

O primeiro proprietário é `power.health.notifications`, dependência de `power.health`. A árvore da sessão vem de `aether_admin::gates::tree`. O Admin valida os relatórios, a época de processo, a ordem e a geração e define o estado da sessão. O Studio usa o `Gate.snapshot` já escolhido. Não refaz a seleção a partir de `Session.events`, de um PID ou da presença de um worker. Isso conserva a análise de término e mudança de época em um só lugar. Acquired é o nome administrativo da atividade do recurso. O último estado publicado pode diferir do estado atribuído a uma sessão com evidência parcial.

| Caminho no Studio | Comportamento |
|---|---|
| `pages/mod.rs::gate` 59 e `qgk.rs::holding` 28 | Dormant recebe cor própria. Continua fora dos estados que mantêm o recurso. NotObserved tem cor discreta. Os nomes vêm do Admin. |
| `qgk` 36 e `gate_row` 160 | O aviso identifica relatórios do proprietário e eventos de ciclo de vida. A linha oferece o identificador completo na dica. Filtros, escolha de sessão e navegação permanecem locais. |
| `gate_tree` 174 | Dormant conta como observado. Users mostra os consumidores do último relatório. Zero é exibido quando publicado. Sem relatório, há um traço. A contagem anterior de Gates filhos ativos não media consumidores. |
| `gate_timeline` 245 e `gate_graph` 329 | Um relatório gera uma indicação textual de origem e estado. O relógio monotônico bruto não é convertido em posição na vida da sessão. As barras continuam reservadas aos eventos de etapas. O grafo usa os estados administrativos e a relação de dependência. |
| `gate_detail` 426 | Separa estado da sessão e estado publicado. Mostra origem, geração, PID, instante monotônico em ns, consumidores, recursos, ativações vistas para o PID, recurso, política, motivo, provedor, escopo e pai. A explicação vem de `gates::explain`. A ausência de observação exibe dados de catálogo sem duração ou contagem inventada. Gates com etapas continuam pela visualização anterior. |
| `gate_side` 633 | Mostra Gates dependentes. Uma aplicação da sessão não prova que existe consumidor. Só exibe o título de etapas com marcas disponíveis. Trim permanece indisponível com explicação de que o dono decide. Nenhuma chamada de aquisição, liberação ou pedido de Trim foi criada na página. |

## Evidência R165-UI

Python 3.11.6 em macOS 27.0 arm64. A fixture lê os arquivos Rust e verifica estruturalmente a ligação dos campos, origem, distinção de estados, projeção da árvore e ausência das inferências antigas. A passagem final acrescentou verificações do caminho sem observação e da separação entre timestamp e linha do tempo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest tests.reconstrucao.inspector.Inspector.test_owner_snapshot
```

| Passagem | Evidência | Resultado |
|---|---|---|
| Red | `run-20261228-184119.qR4gYN4Z` | 1, faltava o ramo Dormant na projeção de cores |
| Green | `run-20261228-184159.nPXa9FNj` | 0, um caso |
| Refactor | `run-20261228-184250.0JFkYNGh` | 0, um caso após compartilhar cabeçalho e explicação e separar ausência de observação |

A prova não compila GPUI nem executa uma sessão. Também não comprova o custo com e sem observador, a autorização de Trim ou o comportamento do proprietário. Esses contratos exigem provas próprias. Sem Cargo, teste legado ou bateria neste recorte. A reversão pode retirar a apresentação detalhada mantendo o mapeamento completo do enum do Admin e o controle indisponível.
