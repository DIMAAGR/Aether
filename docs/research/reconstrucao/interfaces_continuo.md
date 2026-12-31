# AET-241 · Interfaces e plataformas

Base de leitura `2312598f`. GitNexus `678366da`, sem diferença rastreada em
`src/interfaces` e `src/platforms` até a base. O inventário e os pareceres
são separados. Cada linha em [interfaces](indices/fase_interfaces.tsv) ou
[platforms](indices/fase_platforms.tsv) identifica uma decisão de propriedade.
Somente pilotos com recibo de execução explícito foram executados nesta revisão. Nenhuma bateria, prova de
desempenho ou aprovação independente nesta rodada. A revisão incremental
dos [requisitos](requisitos.md) e o recibo de consumidores continuam abertos.

## Inventário

Os objetos locais `wave2/*.queue.tsv` do catálogo da campanha passaram pela
comparação SHA-256 após descompressão. Cruzamento por arquivo, posição e
método com [revisoes.tsv](indices/revisoes.tsv), sem somar revisitas.

| Caminho | Originais | Mesma posição | Outras revisões registradas | Pareceres da onda | Pareceres fora da onda |
|---|---:|---:|---:|---:|---:|
| src/interfaces | 139 | 103 | 26 | 139 | 26 |
| src/platforms | 722 | 686 | 159 | 722 | 159 |

Os 861 originais têm referência histórica. Dos 72 deslocados, 64 têm nome
único no arquivo. Em `macos/iosurface_hub/mod.rs` os dois conjuntos de
`drop`, `id`, `try_wait` e `wait` estão 13 linhas abaixo das posições
273/318/322/326 e 369/381/384/387. Conferidos os receptores em
`HubState`, `SpawnedProc` e `WaitChild for SpawnedProc`. A fila
[interfaces da segunda onda](frentes_onda2.md) também cobre
entradas fora de `src/interfaces`, sob coordenação geral.

| Subpasta de origem | Posições | Pareceres |
|---|---:|---:|
| interfaces/cli | 66 | 66 |
| cli/completion | 16 | 16 |
| cli/gapps | 3 | 3 |
| cli/inspect | 4 | 4 |
| cli/natural | 22 | 22 |
| cli/natural/parser | 27 | 27 |
| cli/profile | 1 | 1 |
| platforms/macos | 275 | 275 |
| macos/app_launcher | 1 | 1 |
| macos/iosurface_hub | 35 | 35 |
| macos/memory | 73 | 73 |
| macos/metal | 32 | 32 |
| macos/private_files | 49 | 49 |
| macos/process | 49 | 49 |
| macos/signals | 25 | 25 |
| macos/thread_pointer | 87 | 87 |
| macos/window | 80 | 80 |
| macos/window/state | 16 | 16 |

O perímetro de origem inclui 39 arquivos Rust e um Java na CLI. O Java passou a Android em b694217c. O levantamento do hospedeiro encontrou 82 arquivos Rust, 12 Swift, seis fontes assembler, um cabeçalho e um shader Metal. O suplemento por linguagem abaixo mantém as posições fora da fila Rust separadas.

### Verificador de assinatura em Java

Em b694217c, `src/interfaces/cli/inspect/VerifyApk.java` passou a `src/subsystems/android/package/signature/VerifyApk.java`. `main:14` trata os resultados de apksig e o perfil da API 35 para os consumidores do verificador, inclusive armazenamento. `digest:10` é chamado por `main`. O GitNexus encontrou a chamada interna e a fonte confirmou a entrada por `verifier.rs:98–111`, que grava o arquivo em diretório privado antes de executar Java. O caminho compilado mudou. O nome em disco e nos argumentos continua `VerifyApk.java`. Shared e Subsystems recomendaram este dono e Core aprovou a transferência. A origem tem 3.338 bytes e SHA-256 `fb7ef8cd54f707e4ab60c35608e754a9e9ebe2665dc83c9232d2fbb6b98fd3c7`.

`tests/differential/compat_campaign.py:34` passou a identificar a fonte no novo destino. A identificação de ferramentas em `checkpoint` inclui o próprio script. O digest do script mudou e `prior_record` recusa reaproveitar inventários com o conjunto anterior. Nenhum recibo anterior foi regravado. A reversão precisa manter concordância entre a localização do Java, a inclusão no Rust e os caminhos de inventário e de teste.

Em `tests.reconstrucao.verify_apk_owner.VerifyApkOwner`, R241-JAVA1 (`test_single_android_source`) verifica cópia única, nome, tamanho, hash e argumentos. R241-JAVA2 (`test_inventory_rejects_changed_inputs`) executa as funções reais de inventário em diretório temporário com insumos sintéticos. Alterações isoladas de Java, campanha, fontes da campanha, JAR, APK e marca de inspeção impedem reutilização. O primeiro vermelho `220626.xNLkAKOr` parava na origem ausente. A preparação do layout de destino a partir da única fonte existente permitiu demonstrar também o caminho antigo do inventário em `220641.oJsuQGTu` (saída 1). Os dois testes passaram em `221020.NOQ04nCR` (saída 0). Essa prova de localização e coerência não executou apksig nem a bateria diferencial.

### Suplemento do hospedeiro

O Context Mode contou 295 declarações `func` e treze inicializadores explícitos em doze fontes Swift sob `src/platforms/macos`. O GitNexus retornou 305 nós Function em Swift. O grafo incluiu closures e referências de eventos, e omitiu quatro sobrecargas de `webView` em `web_pages.swift:133,949,954,967`. Conferi a fonte para distinguir as duas formas de contagem. As referências abaixo indicam linhas de declaração, chamadas, callbacks e entradas ABI. As decisões mantêm os métodos nos respectivos adaptadores de host.

#### Launcher, instalação e apresentação auxiliar

| Fonte e posições | Consumidor e decisão |
| --- | --- |
| app_launcher.swift 21,29,39,44,45,56 | A entrada AppKit instala o delegado e observa ativação. `launch` usa `cli` e `usable` para localizar o executável e confere o pacote do plist. A inicial de cada segmento aceita letra ASCII ou sublinhado. O filtro de publicação Rust admite também dígito e o contrato Android acrescenta limite de 255 bytes. Não fundir esses filtros. |
| app_launcher.swift 115,120,124,131,140 | Reabertura e notificações passam por `reopen` e `request`. A terminação aguarda a sessão e `finish` encerra o indicador e apresenta a falha. O launcher e `installer/installer.swift:192` fornecem explicitamente `--regime quickcore`. A escolha padrão da CLI em `launch.rs:345` só vale na ausência da opção e depende de `bundled-runtime`. A abertura segue submetida à admissão do runtime. |
| crash_report.swift 14,33,50,69,80 | O launcher entrega linhas a `receive` e chama `show` ao terminar com falha. `choose` responde à ação da tela, `performClose` cancela o modal e `path` fornece o desenho da vista. |
| dock_loading.swift 9,21,45,58 | `begin` acompanha a abertura, `update` reage à ativação, `clear` cancela a atenção e `end` remove a observação ao apresentar ou concluir. |
| launcher_notices.swift 21,24,36,46,60 | Os callbacks `opened` e `answered` informam o launcher. O inicializador de Notice e `text` interpretam os campos limitados recebidos por `receive`. O texto exige marcador, pares hexadecimais e UTF-8 válido. |
| launcher_notices.swift 86,90,100,115,123,129,149,155 | A ativação pede `check` e `note` lê o estado de notificações. `follow` sequencia as ações, `show` e `remove` aplicam alterações locais e `end` remove avisos persistentes. Os dois delegados do sistema distinguem apresentação e resposta. |
| installer/main.swift 4 e installer/installer.swift 51,93,97,101,117,123,150,188 | A aplicação inicializa o instalador. Documento, diretório e metadados laterais pertencem à preparação da seleção. `inspect` e `install` usam `run` da CLI, `releaseStaged` libera o preparo e `start` inicia o pacote com opção explícita. |
| installer/installer.swift 220,223,224,228,229,232,233,241,258,262,281,298 | O delegado dirige abertura e reabertura, protege a instalação em curso na tentativa de fechar e libera a janela encerrada. `window` hospeda as vistas, `showWelcome` reutiliza a janela, `open` recebe arquivos e solicita abertura ou instalação e `choose` configura o seletor. |
| installer/views.swift 44,52,66,79,107,199 | `makeBody` desenha a ação. `details` usa `row` e `permissions`. `sensitive` destaca 26 nomes na apresentação. `close` identifica a janela da revisão. A concessão continua em Android, inclusive em `permissions/mod.rs::runtime_requests` e `requests.rs::members`. Shared, Core e Subsystems concordaram em preservar a distinção. |
| surface.swift 15,63 | `MacSurface.submit` apresenta o conteúdo e `revoke` invalida a superfície e a camada. As fixtures `graphics-buffer/{hello,live}.swift` são compiladas por `tests/differential/hello-surface.py:37` e `tools/android_session/session.py:3547`. Não atribuir esses métodos ao apresentador de produção. |
| key_wrapping.swift 13,14,21,28,37,43,51,61,71,87,99,117 | As entradas C de criação, selagem, verificação e mensagens são consumidas por `key_wrapping.rs`. Conservar na ponte de plataforma a criação e reabertura do proprietário, as chamadas às bibliotecas nativas e a representação de retorno por FFI. |
| user_keys.swift 12,18,25,30,44,55,79 | `userKeys` cria ou reabre o conjunto e usa `seal` ou `open`, com derivação local. `releaseUserKeys` encerra a retenção transferida pela ABI. Esses métodos e os anteriores estão na compilação Swift de `build.rs:13–14`. |

#### Janela AppKit e Metal

Em `android_window.swift`, a leitura da fonte encontrou 118 funções e os inicializadores 49 e 530. Os 121 nós Function do grafo incluem as closures locais `bits` (307), `reply` (1417) e `finish` (1439). Mantê-las nos métodos proprietários evita transportar estado dos eventos para fora da janela. As entradas abaixo se referem ao mesmo arquivo.

| Linhas | Decisão e consumidores |
| --- | --- |
| 13,37 | `destination` restringe o destino oferecido por `performAction`. `allowed` seleciona tipos de arquivo exibíveis por `show`. As decisões específicas do sistema de janelas permanecem no host. |
| 49,59,80,85,87,93,99,114,119,128,137,144 | `PresentationArea` interpreta a configuração da área de trabalho. A amostragem e o limite do canvas alimentam o redimensionamento. `desktopLayout` e `layout` posicionam o quadro, `shape` orienta o ajuste e `position` traduz coordenadas para rolagem e emissão de eventos. |
| 154,160,162 | `keepsFiles` seleciona ações que preservam anexos. `mouseUp` registra o clique com `release`. `performAction` e os diálogos consomem o gesto em `consume`. Não transferir esse estado temporal para o leitor de pacote. |
| 179,189,201,229,254,276,277,310,329 | Os callbacks de teclado usam `accepts` e `performKeyEquivalent`. `typed` e `strokes` alimentam o pressionamento, com `release` e `letter` locais. A soltura corresponde ao evento guardado. |
| 288,293,347,356,363,364,365,375,388 | A rolagem normaliza deslocamento. Eventos de botão, arrasto e soltura passam por `emit`, que pode cancelar o estado local. |
| 410,433,444 | `showAutomationWarning`, `sendFixtureScroll` e `sendFixtureEvent` pertencem às configurações condicionais de automação em 406–454. O aviso aparece em `prepareWindow` e as entradas de fixture continuam separadas do caminho ordinário do AppKit. |
| 466,493,516,530 | `observe` alimenta `DisplayReceipt.accept`. `decide` consulta `DropRetry.after`. `learn` atualiza `RestLimit` somente com amostras pertinentes. O inicializador de Layer relaciona descritor e imagem para a composição. |
| 633,645,670,679,684,697,708,741,789 | `presented` inicia a repetição por `warm` e `presentAgain`. `learn` e `coolDown` controlam cadência. O timer usa `retryFrame`. Mudança de oclusão e decisão de apresentação acionam `withdrawCovered` ou `deferFrame`. `keepSize` responde a redimensionamento. |
| 797,852,874,882,895,934,943,968 | `main` inicia a janela oculta e observa comandos. Os avisos de saída de Settings usam `settingsLeft` e `sendSettingsLeft`. `observePages` e `placePages` integram a biblioteca web. `observeActions` entrega as ações a `performAction`. |
| 1109,1148,1153,1164,1195,1227 | A ação de visualização usa `show` e `openChosen`. `askInstaller` e `installApk` tratam a escolha com a conferência de cada arquivo por `isArchive`. `share` abre o serviço de compartilhamento. Esses controles de seleção não concedem admissão. |
| 1260,1331,1370,1416 | `performAction` abre Settings e diálogos de permissão, conta e documento. Os callbacks de documento preservam o retorno de conclusão e cancelamento. A decisão de runtime continua em Android. |
| 1463,1482,1667,1696,1759 | `main` configura a observação do canal e o renderizador. O prazo de `awaitFirstFrame` pertence à janela. `prepareWindow` prepara a vista e `receive` pode revelar a janela em `showWindow`. |
| 1773,1777,1781,1783,1789,1797,1801,1805,1809,1819,1847,1875,1895 | Os callbacks AppKit de tela cheia e monitor acionam o redimensionamento. `positionFrame` e `requestLayout` projetam a geometria. `receive` solicita `reshape` e este chama `place`. |
| 1907,1936,2141,2153,2175,2181,2187 | `drainIosSlots` recebe superfícies por Mach. `receive` lê metadados do cabeçalho C e mapeia pixels quando necessário. `encode` e `encodeActiveBase` alimentam a renderização. `texture` resolve a superfície usada em `whole` e `mixed`. |
| 2195,2214,2222,2239,2266,2316 | `prepareLayers` prepara o renderizador para `mixes`. `mixed` trata a composição, `encodeIos` e `drawIos` usam o recurso de GPU. `announceRead` informa ao produtor que não há mais leitores dos quadros anteriores. A confirmação de exibição continua pendente até a apresentação. |
| 2339,2350,2359,2378,2385,2425,2438,2463 | `drawNext` encaminha a sobrecarga por tipo. `promote` e `overtake` coordenam os quadros pendentes. Os sinais chegam a `observe` e `decide`, que distinguem espera, falha e confirmação em `presented`. |
| 2595,2611,2626,2637,2641,2649,2657,2681,2686,2710,2722,2724 | Mudanças de escala e foco conduzem à publicação da geometria. A reabertura e o Dock usam `restoreWindow`. Os delegados de encerramento e `stopInput` coordenam fechamento, e `finish` encerra também as páginas carregadas. |

`frame_reader.h` possui treze funções. `aether_ios_init_receiver:71` e `aether_ios_recv_slot:119` atendem a janela nas linhas 1680 e 1915. `aether_packet_layers:237`, chamada em 1942, usa leitura de bytes (156), cabeçalho (173), memória compartilhada (191), tamanho do pixel (200), pixels de base (209) e validação de camada (224). `aether_base_size:216` expõe o cálculo da base à janela. As fachadas `aether_packet:370` e `aether_frame:374` passam por `aether_packet_ios:366` e têm consumidores em `tests/fixtures/graphics-buffer/frame_reader.c`. Manter a validação de transporte no host.

`metal/compose.metal` é incluído em `metal/mod.rs`. O pipeline seleciona pelo nome `corner:18` para converter coordenadas do retângulo e amostragem, `fill:24` para cor sólida e `paint:28` para textura e opacidade. São entradas de GPU sem chamadas Rust diretas.

#### Páginas WebKit

Em `web_pages.swift`, o recorte é de 104 declarações `func` e cinco inicializadores explícitos. Além de linhas iniciadas por atributos, os 109 nós do grafo incluem closures de `stop`, `number`, `part`, `answer`, `decide`, `free`, `near`, `block` e `mine`. Os homônimos do apresentador e da biblioteca foram separados por receptor. A propriedade permanece no adaptador WebKit por exigir objetos, fila e callbacks do sistema. O contrato Android continua no subsistema correspondente.

| Linhas | Decisão e consumidores |
| --- | --- |
| 25,29,37,38,40,41,42,43,44,45,48 | `Frame` decide o destino do toque e primeiro clique. `Clip` encaminha teclado, ações equivalentes, botões, arrasto e rolagem segundo o contrato AppKit. |
| 63,64,83,100,102,104,133 | `Ear` encaminha mensagens de script à página. `Courier` vincula página e tarefa WebKit, identifica trabalho ativo e responde a início e cancelamento. |
| 137,142,148,158,178,196 | `end` cancela trabalhos restantes, `drop` remove uma tarefa e `fail` comunica falha. `head` processa a resposta e `next` pede o próximo trecho. `go` inicia a requisição condicionada à página. |
| 212,228,240,246,257,274,287 | `list`, `custom` e `asksFirst` tratam cabeçalhos em `go`. `send` consulta cookies, `keep` retém os da resposta e `job` reconcilia uma tarefa da sessão com a requisição WebKit. |
| 289,314,324,328 | Os delegados de URLSession tratam redirecionamento, resposta, dados e conclusão. O encerramento de uma requisição compete ao adaptador que mantém a tabela de tarefas. |
| 469,483,518,525,527,530,536,539 | A página cria ou reutiliza a vista. `block`, `connects`, `reaches` e `follows` aplicam as restrições do pedido antes de carregar ou seguir navegação. `scripts` usa `add` para instalar os recursos da página. |
| 573,596,609,611,630,638 | `layout` reposiciona e atualiza foco. `holds` participa da seleção para eventos, `give` e `drop` entregam ou terminam o gesto. As mensagens dos scripts retornam à página via `userContentController`. |
| 645,669,681,735,773,778,783,799 | `picture` captura a vista. `receive` encaminha estado visual, carregamento e comandos. `deny` e `refuse` distinguem as recusas locais. `end` encerra observações e pedidos pendentes. |
| 816,823,832,837,856,874,885,887 | `tell`, `ask` e `cancelFetch` usam o canal da coleção. `changed` agenda a publicação de estado. `moved` distingue mudanças de fragmento com `samePage` e `bare`. |
| 893,927,944,949,954,965,967,971,1003 | Os delegados de navegação decidem sobre ação e resposta, acompanham início, confirmação, término e falhas provisórias ou posteriores e reagem ao encerramento do processo WebKit. `failed` projeta o erro para o canal. |
| 1011,1018,1028,1033,1039,1059,1065 | Os callbacks de interface tratam nova janela, solicitações de script, diálogo, seletor e mídia. `Pages.object` é passado como função a `flatMap` em 1021. |
| 1099,1117,1119,1125,1131,1138,1146,1154,1158,1164,1182 | `Pages` possui o canal e a vista. `inward` e `outward` convertem representações no limite da biblioteca. `catching` atende à configuração de esquema, `json` e `object` à representação das mensagens, `isFile`, `shows`, `device` e `reaches` à seleção local de destinos. |
| 1187,1193,1199,1227,1254 | `layout` propaga dimensões. `whose` e `pointer` direcionam o evento e `take` mantém a interação da página. `picture` reúne a captura do aplicativo e das páginas para a prova. |
| 1278,1310,1350,1361,1390,1399,1428 | `read` lê o canal, `prepare` aplica configurações e `receive` despacha por página. `cookies` usa `goes` para a seleção. `send` escreve respostas e `stop` encerra o conjunto. |
| 1451,1458,1464,1470,1478 | A janela resolve `aether_web_start`, `aether_web_layout`, `aether_web_pointer` e `aether_web_stop` por símbolo em 909,936,919 e 2737. `aether_web_picture` é usado pela fixture `tests/fixtures/graphics-buffer/app_script.swift:739`. O uso de prova não implica que o símbolo seja privado do build de teste. |

#### Fontes assembler

Em `macos/thread_pointer`, o vínculo via `global_asm!` requer a leitura das inclusões e referências externas. O GitNexus não retornou funções desses arquivos. Permanecem no adaptador da ABI de plataforma, com separação entre código ativo e medição.

| Fonte | Consumidores e decisão |
| --- | --- |
| cell.S 9,20,33 | `mod.rs:27` incorpora a célula TLS, seu acesso no contexto da thread e o descritor. A ponte e a fachada Rust consultam essa célula. |
| bridge_frame.S 4,41 | `mod.rs:28` associa as macros de preservação e restauração do quadro às duas pontes de `slot.S`. |
| slot.S 5–13 | `aether_tls_slot_bridge` é referenciada por `adaptation.rs`, `mod.rs` e `variants.rs`. `aether_x18_bridge` pertence a `x18.rs`. As duas mantêm destinos e consumidores distintos. |
| check.S 5,27,85 | `tests.rs:4` usa o ciclo de verificação e a captura de estado nas provas do adaptador. |
| probe.S 7,54,202 | `tests.rs:5` incorpora a captura, casos gerados por macro e o intervalo da prova de execução. |
| variants.S 3,37,75,92,104,118 | `variants.rs:17` inclui preservação de quadro e medições de ponte, quadro, acesso e thunk sob `tls-variants`. A configuração comum dispensa essas medições. |

### Decisões de integração externa

#### Mediana do Admin

No commit 09d18492, `interfaces/admin/src/bench.rs:320` passou a expor ao próprio crate a mediana de uma fatia ordenada e não vazia. `series.rs:47` tinha a mesma soma dos dois elementos centrais antes da divisão. A duplicação foi removida. O grafo indicou os consumidores `summary`, `compare` e `series::stats`. A fonte confirmou cinco usos, respectivamente um, dois e dois. Não havia dependência entre os arquivos e o novo caminho vai de `series` para `bench`. O piloto de Studio em `launches_split.py` já extrai a seção de `bench` que contém a função. A separação preserva mediana das diferenças absolutas e último valor finito em séries, média e p99 com pelo menos cem amostras no laboratório. Shared e Subsystems não encontraram equivalente no próprio escopo. Core aprovou a consolidação dentro do Admin. A reversão consiste em restaurar a função privada de `series` e restringir a visibilidade em `bench`.

O piloto `R241-AMED1` de `tests.reconstrucao.admin_median.AdminMedian.test_sorted_sample` falhou com E0603 em `214057.jqhkTbkJ` (1) e passou em `214122.rdaz0gvn` (0, um caso). Exercita fatias pares, ímpares, unitárias, vazias e sem números finitos, preservação das entradas, último valor, dispersão, limiares 99 e 100 e comparação com bases positiva, nula e negativa. O scanner anterior a 09d18492 representa 425 posições do Admin. A transferência de `middle` aponta ao destino de `median`, e as posições posteriores em `series` foram conferidas na fonte após a remoção de quatro linhas.

#### Contagem externa

As filas de [Settings](indices/settings.tsv), [Studio](indices/revisoes_studio.tsv)
e [Admin](indices/revisoes_admin.tsv) foram reconciliadas com os suplementos
no [registro externo](indices/interfaces_externas.tsv). [Traces](rodada_traces.md)
e os scripts de empacotamento permanecem separados das contagens Rust.

#### Traces e empacotamento

O recorte Swift de produção tem 27 posições em `interfaces/traces/Sources`. A consulta de chamadas no GitNexus retornou 14 funções. A fonte inclui também um inicializador e doze propriedades computadas. A tabela mantém separadas as extensões do recibo Rust. Cada posição permanece na interface que exibe a captura.

| Fonte e posição | Consumidor | Responsabilidade |
| --- | --- | --- |
| Application.swift 5 main | entrada do executável | Distingue consulta do arquivo e abertura da aplicação. |
| Application.swift 24 body | SwiftUI Scene | Abre a janela e liga aparecimento e abertura externa ao modelo. |
| Capture.swift 8 measured | open, filter | Mede o carregamento e a filtragem do visualizador. |
| Capture.swift 22 failed | main, includes, ink | Interpreta contagem e desfecho para classificar as linhas na tela. |
| Capture.swift 26 category | ink | Separa o prefixo do nome usado para colorir a linha. |
| Capture.swift 30 matches | includes | Busca textual no nome, módulo, arquivo, resultado, PID e thread. |
| Capture.swift 49 aggregate | Timeline, Inspector | Diferencia tempo acumulado de intervalo de evento. |
| Capture.swift 50 title | Timeline | Nomeia o tipo da captura aberta. |
| Capture.swift 58 load | main, open | Chama o leitor do bundle com um caminho, decodifica a saída e distingue estados 4, 5 e 6. O contrato do arquivo permanece no leitor Rust do Admin. |
| Capture.swift 83 text | open | Converte falha de leitura em mensagem da interface. |
| Capture.swift 97 id | SwiftUI Identifiable | Identifica a origem pela localização do arquivo. |
| Capture.swift 98 name | Viewer, display | Oferece o nome da origem para apresentação e ajuda. |
| Capture.swift 101 display | Viewer, Timeline | Abrevia o identificador de sessão na lista. |
| Capture.swift 106 discover | scan | Descobre até 200 capturas recentes após examinar até 12 mil entradas. Pula links, pacotes, ocultos, diretórios de sessão, volume e dados e limita profundidade. |
| Capture.swift 134 elapsed | Timeline, Inspector | Seleciona unidade legível para duração opcional em nanossegundos. |
| Capture.swift 165 init | TracesApp | Restaura a pasta escolhida no visualizador. |
| Capture.swift 172 scan | TracesApp, chooseFolder | Atualiza a lista e reabre a seleção ou a primeira captura. |
| Capture.swift 188 chooseFolder | Viewer | Seleciona pasta e persiste a preferência. |
| Capture.swift 205 chooseFile | Viewer | Seleciona um arquivo e encaminha a abertura. |
| Capture.swift 211 open | Viewer, TracesApp, scan, chooseFile | Limita a arquivos locais e descarta resposta assíncrona de pedido substituído pelo identificador. |
| Capture.swift 239 filter | Browser, open | Ordena índices por tempo, duração, tempo próprio ou nome e conserva a seleção visível. |
| Capture.swift 245 includes | filter | Combina filtro de falhas e busca textual da linha. |
| Viewer.swift 7 ink | Timeline, Inspector | Prioriza a cor de falha antes da categoria. |
| Viewer.swift 20 body | TracesApp | Liga a seleção de arquivo, lista e abertura externa ao modelo. |
| Viewer.swift 106 body | Viewer | Exibe intervalos ou tempos acumulados na lista de eventos. |
| Viewer.swift 216 field | Inspector | Apresenta rótulo e conteúdo de cada atributo. |
| Viewer.swift 226 body | Viewer | Mostra os campos da linha selecionada e permite copiar seu nome. |

O empacotamento mantém as responsabilidades abaixo. A revisão das fontes não executou montagem, assinatura nem abertura dos bundles.

| Fonte em interfaces | Consumidor | Decisão |
| --- | --- | --- |
| settings/bundle.sh 29–32 | distribuição do Settings | Preservar pré-requisito da CLI, instalação do ícone e verificação da assinatura. |
| studio/bundle.sh 18,24–27 | distribuição do Studio | Manter a cópia do ícone local e a chamada ao compilador comum antes da assinatura. |
| traces/bundle.sh 14–16,23–28 | distribuição do Traces | Manter o leitor Rust junto do executável Swift, assinar o auxiliar e o bundle e verificar ambos. |
| compile-icon.sh 10–27 | três bundles e tools/installer/bundle.py | Manter a decisão entre catálogo e ICNS conforme disponibilidade de actool e Xcode 26. Preservar recusa de catálogo existente. |
| draw-icon.swift 25 color | carregamento de cores | Interpretar as cores da fonte em camadas para o desenho do ícone. |
| draw-icon.swift 38 draw | laço de tamanhos 94–95 | Compor o ícone a cada escala usando gradiente e camadas. |
| draw-icon.swift 48 shadow | draw | Configurar a sombra no contexto do desenho. |
| draw-icon.swift 82 chunk | gravação 94–97 | Enquadrar imagens e o contêiner ICNS no formato de saída. |
| studio/bundle/icon.swift 22 draw | comando manual na linha 1 e laço na 42 | Enquadrar raster fornecido na grade. Esse script recebe uma imagem pronta. O gerador comum recebe catálogo em camadas. Não há chamada do script manual na montagem do Studio. |

Os controles `settings/tests/drive.m`, `studio/tests/drive.swift` e `traces/Tests/filter.swift` estão fora da produção. A assinatura e o modo de leitura locais continuam a cargo dos bundles e do leitor existente.

## Fronteiras examinadas

**Reconciliação das filas de origem.** A tabela separa a segunda onda de outros registros anteriores de `revisoes.tsv`. Incluindo as criações, o TSV de Interfaces tem 168 decisões e o de Platforms tem 896. Em Platforms são 873 permanências, quinze criações, seis reescritas, uma transferência e uma retirada de produção. A única posição sem destino saiu exclusivamente da produção. A CLI registra 165 permanências e três criações. Os projetos de interface externos têm contagem separada.

### Abertura de diretório por caminho

`package_cache::directory` exigia as mesmas flags de leitura de diretório
que o launcher, o verificador Android e as chamadas diretas em
`snapshot::create`, `location::locate` e `diagnostics/retention`.
O destino é `platforms/macos/private_files/path.rs:17`. A migração consta
no registro do Core com sua origem, sem contar outra criação em Platforms.
O diretório final deve existir e não pode ser um link simbólico. Os pais
continuam com resolução normal. A abertura relativa a descritor e os
contratos com flags adicionais ficaram separados.

Em `app_launcher.rs`, `folder` conserva a conversão de ausência em
`Ok(None)` para `find` e `remove`. `publish` cria o diretório quando
necessário e continua a conferir UID e modo depois de abri-lo. O grafo
de `20cf5cb2` mostrou os dois chamadores de `folder`. A inspeção da
fonte completou a relação de `publish` com `install_received` e a ligação
de `package_cache/product.rs` ao antigo módulo pai via `use super::*`.
Core, Shared, Subsystems e Platforms concordaram com a transferência.

O grafo atualizado em `76d5b4c2` identifica 47 chamadores distintos
de `open_directory_nofollow`. A fonte contém 55 chamadas em 48
chamadores, incluindo testes. O teste nativo novo chama o método cinco
vezes, `role_apex::stage` duas e o controle de recuperação a frio três.
Em `visual/control.rs`, `shown` pertence a `open_or_show` e `current` a
`wait_closed`. O recibo incremental `76d5b4c2-r2` confere os 168 destinos
de Interfaces e os 896 de Platforms, incluindo a transferência do Core.

O nativo `o7N24Vyl` registrou E0425 e a prova de rota `wlbpTnSM`
detectou a declaração anterior. O recibo `RmXwQDio` aprovou R241-PATHOPEN1
e R241-PATHOPEN2. A segunda prova cobre a retirada do método de Core e
as sete chamadas diretas nos cinco arquivos com flags antes repetidas.
O teste nativo cobre diretório, link final, pai simbólico, entrada regular,
ausência, modo de leitura, bloqueio e fechamento no exec. A conferência
de formatação dos três arquivos Rust passou em `FIQdscXx` depois dos
ajustes de quebra de linha indicados em `qTYqtmtZ` e `cPrNeOb5`.

### Leitura de padrões do QuickCore

Os nove destinos suplementares examinados em `cbbe24c5` incluem quatro
em `quickcore/settings.rs`. Os controles anteriores cobriam
`collect_image` diretamente. O Context Mode confirmou os callbacks de
`read_defaults` em `link.run` e `unwrap_or_else`. O grafo identificou
os vínculos de `read_image` e `prepare_with_defaults` com a preparação
da sessão.

R241-QD1 e R241-QD2 passaram em `Yn15pQNQ` com o código real da
orquestração e threads reais. O primeiro caso confere o vínculo com a
thread auxiliar, a coleta da leitura e a prioridade do erro de manifesto.
O segundo confere a reutilização do resultado, a leitura serial na ausência
do auxiliar, os campos transferidos e a prioridade da falha de autoridade.
As fontes de imagem, vínculo de telemetria, relógio e projeções Android
são dublês. A prova não inicia o convidado nem mede latência.

### Admissão externa e vínculo do trabalhador

Em `20cf5cb2`, o GitNexus encontrou doze chamadas para os sete métodos de
`core/app/activity/visual/external.rs`. O Context Mode confirmou os dois
chamadores de `bind_installed_worker` em `tests/differential/m03.rs:609,1954`
por meio da fachada pública. As provas anteriores de abertura recortavam
o código antes de `check_regime` ou substituíam a admissão por dublês.

Os pilotos em `tests/reconstrucao/external_binding.py` compilam o módulo
de produção inteiro e o `Regime` real. O primeiro recibo `Eq7luzLy`
registrou E0609 no dublê de `Outline`. Depois da correção do campo
`manifest`, os três casos passaram em `wYbJAvGZ`.

| Caso | Decisão e controle |
| --- | --- |
| R241-EXT1 | `authenticate_with_digest` exige pré-validação. `from_profile` aplica a admissão do perfil antes do certificado. `authenticate_opening` autentica as partes na ordem recebida. `bind_signed` recusa divergência de esquema, assinante e assinante adicional. `bind` transmite os campos, os processos declarados e as partes à sessão e propaga a rejeição do catálogo. |
| R241-EXT2 | `check_regime` é chamado por `launch_request` e `launch_installed`. Das seis combinações de origem e regime, a origem externa recusa SystemServer e Hybrid com o diagnóstico de QuickCore. |
| R241-EXT3 | `bind_installed_worker` recebe um descritor real. Recusa diretório, segundo vínculo, tamanho acima do limite, digest divergente, metadados inválidos e certificado ausente. O limite exato alcança `bind` e a sequência de eventos identifica onde cada recusa interrompe a operação. |

Os casos verificam a composição de chamadas e a propagação dos erros.
Perfil, digest, certificado, partes, vínculo de sessão, catálogo e captura
de bytes usam dublês. O limite de bytes é reduzido no piloto. A prova não
valida criptografia, instalação real, o ART ou execução diferencial.

### Diretório privado e consumidores Binder

A auditoria cruzou as 93 origens de `core/app/activity/binder_domain` de
`revisoes.tsv` com o GitNexus em `fa04705c`, o recibo `d1826e11` e os
originais pelo Context Mode. As 91 funções presentes no recibo têm destino
por arquivo, método e posição reconferida na árvore. As duas remoções são
`Session::user_directory` em `d5d4f8f4` e `profile_path` em `8bbc8d22`.
As decisões pertencem ao registro do Core. A contagem de Platforms exclui
essas origens. A leitura dos testes identifica cobertura disponível, sem
atribuir execução aos casos que só foram consultados.

O reexport de `DispatchGate` em `binder_domain/mod.rs:19` preserva a
supervisão no Core. O cliente arma a referência fraca em
`installer.rs:331`. O servidor exige supervisão viva em
`managed.rs:413` e libera uma resolução em `:455`. O envio em
`visual_request/dispatch.rs:151` recebe o callback que reconfere o alvo.
As leituras em `direct/angle.rs:95`, `grants.rs:193` e `mod.rs:58`
delegam somente a abertura a `open_read_nofollow_nonblock`. A abertura
das propriedades em `participants.rs:115` exige escrita e a amostragem
dos filhos exige anexação. Ambas preservam os próprios modos.

Core, Subsystems, Shared e Platforms concordaram em reunir o predicado
de diretório em `private_files/mod.rs::is_private_directory`. O descritor
continua com cada chamador. O predicado recebe seus metadados, exige
diretório, modo exato 0700 com máscara 07777 e UID efetivo. Os chamadores
são `grants::private`, `volume::checked_key`, `Store::open` do Keystore e
`allocation::readonly_snapshot`. O Keystore agora dispensa a consulta
de UID quando o tipo ou o modo já impedem a admissão. O valor anterior
não tinha outro uso. Preservam-se os erros e a validação anterior ao
provisionamento. O clone compara o UID do arquivo de origem, o installd
confia no descritor e o verity observa um único UID para dois diretórios.
Essas três políticas continuam separadas. Em `76d5b4c2`, o grafo e a
fonte confirmaram o quinto consumidor. A função local `checked` em
`package_cache::cache_dir` exige o mesmo predicado para cada componente
aberto, desde `data` até a versão do cache.

O GitNexus apontou impacto alto para `readonly_snapshot` e encontrou
`open_neighbor_node` e `framework_snapshot`. A chamada de `Store::open`
em `android/keystore/mod.rs:186` apareceu na fonte. O grafo não resolveu
o receptor. O RED nativo `8end63PC` e o de R241-DIRUID1 `buJsB8y1`
confirmaram a ausência inicial do predicado. O piloto injeta apenas
o retorno de `geteuid` e conta as chamadas sem alterar o usuário do
processo. R241-DIRUID1 e R251-PO3 passaram em `0NCSCWnu`, com uma
alocação em `readonly_clone`. R247-WD4 passou em `H7LIu5e8`.
Os seis testes R248-OCL1 a OCL6 passaram em `hsMS6GZF`. O recorte
nativo `caNWBjZo` passou nos 16 casos, incluindo arquivo regular com
modo 0700, diretórios com acesso excessivo, bit especial, falta de
escrita e diretório privado aceito.

### Conversão numérica em locale C

Em `b589056a`, `macos/locale.rs:3` recebeu a operação nativa de `android/properties/service.rs::double`. A função usa uma locale C numérica privada, confere a construção da cadeia terminada por NUL, limpa o erro da thread antes da chamada e o lê antes de liberar a locale. Só retorna valor se a leitura avançou e consumiu toda a entrada sem erro. A escolha de aceitar NaN e recusar infinitos permanece no consumidor Android. O GitNexus confirmou `valid_type` chamado por `set`, `load_persistent` e `boot_value`. Shared e Subsystems concordaram com esse limite e a coordenação aprovou a extração.

O teste nativo `platforms::macos::locale::tests::c_double_requires_full_input_and_preserves_special_values` cobre entrada vazia, espaços, NUL, sufixo, vírgula, notação hexadecimal, subfluxo, transbordo, recuperação após erro, zero negativo, NaN e infinitos. O vermelho `223937.0tsmroNS` apresentou E0432 (101). Em `224021.KBfCYRbp`, passaram os doze selecionados de locale e propriedades (0). O controle de política R241-PDOUBLE1 teve vermelho em `223943.FIBq5pYf` e passou com PSV1 em `224012.qkMc01NE` (dois testes, saída 0).

### Abertura por caminho

`macos/private_files/path.rs:6` implementa `open_read_nofollow_nonblock`, reexportada pela fachada em `mod.rs:8`. A operação recebe um caminho e abre em leitura com `O_NOFOLLOW | O_NONBLOCK`. Somente o componente final fica impedido de ser um link simbólico. A resolução normal dos pais continua a cargo do sistema. `directory.rs:57` mantém `openat` para um componente já validado relativo a um descritor. Aberturas com escrita, criação ou anexação não participam da transferência.

A conferência de fonte encontrou dez chamadas em Core e quatro em Subsystems. `artifact::{open_unread,open_with}`, `apk_input::diagnostic_digest`, `catalog::installation`, `system_fonts::share`, `grants::directory_boot`, `binder_domain::log_reader`, `angle::acquire`, `selection::read_bounded` e `diagnostics::checked_stream` continuam responsáveis pelos respectivos controles após a abertura. `execution/runner/input::read_provider`, `android/properties/persistent::open` e `android/package/signature/verifier::{verifier,diagnose_file}` também preservam seus critérios. Em particular, a CLI alcança o diagnóstico via `session/adapter.rs:22` e as duas chamadas de `log_reader` em `binder_domain/{managed,installer}.rs` aparecem nas funções `serve`. Shared não tem chamada equivalente. A coordenação aprovou o contrato do host após consulta a Subsystems e Shared.

Os extratores de `private_files/mod.rs` leem funções nomeadas ou o trecho de `Held`. O novo módulo não altera esses limites. O controle nativo `platforms::macos::private_files::tests::path_open_preserves_read_flags_and_rejects_final_symlinks` confere leitura, `O_RDONLY`, `O_NONBLOCK`, `FD_CLOEXEC`, `ELOOP` do link final e `ENOENT` em diretório temporário privado novo. O vermelho `4IXZmNMM` apresentou E0425. O recibo intermediário `222530.u4rYHY0X` (101) parou antes dos testes por perda do import de `OpenOptionsExt` em `diagnostics/retention.rs`. O piloto de consumidores é R241-PATHOPEN1.

Após corrigir o import, a nova execução `222621.uvn8wZCJ` passou no controle nativo de abertura. O comando completo saiu com 101, com 665 êxitos, seis ignorados, 928 filtrados e uma falha na lista de nomes de classes em `android/activity/transaction/tests.rs:16`. Os quinze pilotos em `222817.1R5AVDvD` passaram (saída 0). A consolidação foi publicada em `65c845ba`. Os resultados são separados para impedir que a prova da abertura oculte a falha de transação.

O recibo focal posterior `223058.JGptjqdu` (saída 0) confirma a recuperação de `the_captured_transactions_are_rewritten_byte_for_byte` após a correção da apresentação dos nomes no recorte Android. Foram 666 êxitos, seis ignorados e 928 filtrados.

### Uso de processo V4

Em 1dcef85a, `macos/process_usage.rs:4` centraliza duas chamadas ao mesmo formato V4 de libproc. O grafo 09d18492 mostrou `explain` em `process::ending` com dois impactos, e `android/lmkd/{pressure,registry}::usage` e uma prova de identidade em `ProcessIdentity::usage` com três. `ending` consulta o pico somente após SIGKILL, preserva WNOWAIT e converte falha em ausência da medida. `usage` propaga o erro antes de consultar a tarefa e verifica o audit token após as duas leituras. O leitor adquire o erro do sistema imediatamente. As demais informações V2 e V6 continuam com seus donos. A alteração deslocou `load_average` para 673:15 sem mudar seu contrato. Para reverter, repor os dois acessos V4 nos chamadores antes de remover a declaração do novo módulo.

`R241-V4H1` em `tests.reconstrucao.host_usage_v4.HostUsageV4.test_accounting` falhou por E0425 em `215329.YBUSIDrK` (1) e passou em `215343.QrmgATLS` (0, um teste). O piloto compilou o leitor, os dois consumidores e dublês de sistema. Exercitou saída normal sem coleta, SIGKILL com pico conhecido e ausente, tarefa válida, identidade expirada, falha com errno 13 sem chamar a consulta posterior que escreveria 5. Não foi uma medição direta de libproc.

Admin também usa V4 em `interfaces/admin/src/host.rs:45` para `alive`, `processes`, `started_ns` e `usage`. O grafo mostrou vinte impactos. As três resoluções de Cargo de runtime, Admin e Studio usam libc 0.2.191. O runtime exige macOS ARM64 e Rust 1.85. Admin exige Rust 1.89, sem recursos condicionais próprios e sem a mesma restrição explícita de alvo. O crate inclui fontes de constantes e contratos por caminho, sem precedente de importação de módulo nativo. `tools/architecture/consumers.py` acompanha essas inclusões, mas a tabela de dependências não define a relação de Admin com Platforms. Core, Shared e Subsystems concordam com a extração interna, e Core aprovou manter a integração local do Admin. Ambos usam um registro V4 zerado com sucesso em retorno zero. O painel projeta erro como ausência e o runtime coleta o último erro imediatamente. O controle nativo `host.rs:288 observes_itself_and_rejects_a_reused_pid` observa uso do processo atual e rejeita reuso. A prova R241-V4H1 cobre os consumidores internos. Esta decisão pode ser revista se houver um contrato entre crates que cubra alvo e versão mínima de Rust. O fallback da escala de tempo do painel fixa numerador e denominador em pelo menos um. A função do runtime reporta erro de leitura ou denominador zero e não foi fundida com ela.

### Certificados do sistema

O novo leitor `platforms/macos/trust_store.rs:3` fica atrás de `keystore` nas duas fachadas e lê unicamente `/etc/ssl/cert.pem`. Core e Subsystems concordaram com a separação da leitura. O grafo anterior apontou `start` em `processes/direct.rs:281` chamando `app_snapshot::add_trusted_roots` em sessões com rede. O Core pede as raízes em `app_snapshot.rs:252` antes de abrir o destino. A interpretação do texto, os nomes de arquivo e os diretórios do convidado permanecem em Android. Nenhum caminho do usuário ou fonte alternativa foi adicionado. Reverter exige restaurar a chamada anterior em `android/netd/certificates.rs` antes de retirar o módulo do host.

`R241-HROOT1` em `tests.reconstrucao.host_trust_store.HostTrustStore.test_system_roots_pem` falhou em `213409.UgbsMJYQ` (1, módulo ausente) e passou em `213434.UfVeWW1W` (0, um caso). Compara resultado ou erro da leitura independente do caminho fixo e não imprime os dados. A fixture Android conserva a própria referência. A primeira inspeção de impacto após a edição ainda atribuiu linhas de declaração a módulos adjacentes, sem reconhecer o novo arquivo.

### Suplementares anteriores

O recibo `241-migration.IH2ZUnMu/requirements-3f4aae7a/calls-core.stdout` já contém `process::load_average` e a chamada em `sysinfo:35:44`. Antes das mudanças de Settings e FIONREAD, o cruzamento com o recibo mostrou doze posições de produção sem origem nos TSV históricos. As linhas `create` registram as criações anteriores, com revisão de origem, sem atribuí-las a esta passagem.

- `cli/completion/mod.rs` em f6258dee mantém `open_profile` e `rewrite_profile` na edição do perfil da CLI. A conferência de identidade por metadados não bloqueia edição concorrente posterior. Em `cli/natural/parser/mod.rs`, d17e3660 introduziu `with_fixed_words` para normalizar a gramática fixa.
- `macos/private_files/directory.rs` em fb786bdd reúne `open_component`, `remove_component` e `unlinked_reader` na operação relativa a um descritor. A falha de limpeza tem precedência. `entry_exists` em 2b67a380 distingue ausência e erro. `make_directory_if_missing` e `ensure_directory` em ffc90edf distinguem criação e abertura efetiva.
- `visit_staged`, `entries_matching` e a guarda local de `closedir` vieram de f2d5629c. Shared identificou que 24a9303c mudou apenas a visibilidade de `entries_matching`. A origem foi corrigida após conferência por histórico de introdução. O bloqueio exclusivo acompanha cada visita e o fluxo de enumeração é fechado inclusive no desenrolamento.

### Settings sem motivo

Em 22a80261, `macos/window_actions.rs:349` passou a compilar `open_settings` apenas nos testes. A função era interna ao crate. O grafo não listou chamadas. A conferência dos arquivos Rust, scripts e adaptadores encontrou quatro usos nos testes da própria janela, um em `android/activity/authority/tests.rs:3128` e oito em `tests/reconstrucao/window_actions.py`. Os dois primeiros grupos mantêm a fachada. O piloto já extraía a implementação de produção e agora exercita diretamente `open_settings_for` com a mesma carga e motivo ausente. A instalação usa a forma com motivo. Houve concordância de Core, Shared e Subsystems.

`R241-WSET1` falhou em `211728.4DgvGrl1` (1, E0308) pela presença de um método inerente em produção. Em `211751.X0BKkE2i`, `test_production_settings_entry` e `test_sheet_owner` passaram (0, dois casos), sem remover as verificações do piloto. A consulta ao log após contenção SQLite confirmou o resultado sem repetir o teste. Em `tools/architecture/calls.rs:367`, o scanner omite métodos de implementação condicionados a teste. Por isso a decisão remove somente do escopo produtivo. A reversão consiste em retirar a condicional e restaurar as chamadas originais no piloto.

**Retorno do serviço de propriedades.** `macos/unix_stream.rs:237` acumula até quatro bytes e usa prazo absoluto de dois segundos para aguardar o descritor em caso de WouldBlock. Fechamento retorna a quantidade parcial. A interpretação do código e a recusa de resposta incompleta ficam em `subsystems/linux/sockets/mod.rs:366` e os controles de referência em `subsystems/android/properties/service.rs:619,662`. Subsystems e Shared concordaram em preservar a operação de transporte. Shared propôs parametrizar largura e prazo se estes passarem a expressar política do protocolo convidado. Não se infere aceitação do resultado pelo mero preenchimento do buffer.

**Raiz do runtime.** O grafo anterior resolveu as duas declarações de `macos/runtime.rs::root` na primeira posição. A fonte separa explicitamente os dois casos por `bundled-runtime`. A posição 6:8 usa o manifesto da compilação de desenvolvimento. A posição 11:8 resolve o executável, segue a posição canônica do bundle e retém `Resources/Runtime` em OnceLock. A busca qualificada identificou 29 pares distintos de arquivo abreviado e método consumidor para `runtime::root`. Eles selecionam a implementação pela compilação.

### Nome do launcher

Em `macos/app_launcher.rs`, `publish` admite até 255 bytes ASCII em segmentos alfanuméricos ou com sublinhado. `bundle_name` retém até 224 e acrescenta doze caracteres de resumo para o nome do bundle. O limite de 230 do container considera seus próprios sufixos. Core e Subsystems confirmaram a distinção. Shared não oferece validador sintático equivalente e apontou o caminho sem indicação em `installed_icon`.

Em `core/app/activity/binder_domain/direct/presenter/command.rs`, a ausência de `visual/container/location.rs::launcher_name` usa o pacote de `AdmittedApp`. O índice privado escolhe em `subsystems/android/admission/mod.rs:166` uma linha de registro ou a sessão vinculada. `registry.rs:36` exige `package_name` ao ler tanto a fixture assinada como a linha de terceiro. `bind_session` aplica a mesma verificação em `mod.rs:82`, inclusive no caminho de `visual/external.rs:61` e na prova de `binder/domain/mod.rs:325`. `all` e `registered` apenas selecionam índices, e `for_process_digest` reutiliza a identidade existente. Em `admission/digest.rs:54–68`, a inicial permitida é letra ASCII ou sublinhado e os demais bytes são alfanuméricos ASCII ou sublinhado. O corte em 224 respeita fronteiras UTF-8 por essa pré-condição. Conferir novamente se um chamador passar um nome sem admissão.

### Carga do host

Suplemento fora da segunda onda e das revisões anteriores. `platforms/macos/process/mod.rs#673:15#load_average` (linha 677 antes da consolidação V4 em 1dcef85a) assume a leitura dos três valores de Darwin antes feita em `subsystems/linux/runtime/mod.rs:37`. O GitNexus mostrou `syscall` chamando `sysinfo`, com cinco impactos a montante. O Context Mode encontrou uma única chamada a `libc::getloadavg` em `src` antes da extração. A interface de relógio vizinha continua intacta. A leitura só fornece a amostra se os três campos foram escritos. Linux conserva diagnóstico, unidade fixa e estrutura de memória do convidado. Shared sugeriu controles de retorno parcial e Subsystems e Core aprovaram a separação. Para reverter, restaurar a leitura no mesmo ponto de `sysinfo` antes de retirar a função.

`R241-HLOAD1`, `tests.reconstrucao.host_load_average.HostLoadAverage.test_complete_sample`, falhou por ausência de `load_average` em `run-20261230-210353.JtGfI2kB` (1) e passou em `run-20261230-210410.xDOP9mWr` (0, um teste). O dublê exerce erro, zero, dois prefixos incompletos e o trio completo, preservando um valor zero legítimo. A prova isolada não mede a carga real do sistema. O grafo anterior à inserção atribuiu o trecho a símbolos vizinhos de teste, o que exige conferir a nova aresta após a atualização.

### Capacidade Unix

A revisão independente de Shared corrigiu a direção dos consumidores em oito entradas. Em particular, a emissão vem de `lmkd/clients.rs:153`, `sockets/packets.rs:40` e `display/vsync/subscriptions.rs:181`. A recepção parte de `lmkd/clients.rs:80` e `sockets/packets.rs:70,251`. A exportação do canal ocorre em `binder/submission.rs:114` e `display/window_session/creation.rs:279`. O fechamento vem de `sockets/endpoints.rs:529` e `display/vsync/subscriptions.rs:13`. A emissão em `sockets/mod.rs:248` usa Connected.

Em `src/platforms/macos/packet_stream.rs`, os registros anteriores de `new` (53:19) estão em `tdd_host_primitives.md`, os de `buffer` (99:19) e `set_buffer` (103:19) em `tdd_packet_cost.md`. O GitNexus em 649fecb6 apontou doze impactos para o construtor e nenhum para os acessores. A fonte confirmou o único leitor e o único configurador em `subsystems/linux/sockets/options.rs`, `get_option` e `set_option`. As chamadas a `new` em Linux (`endpoints.rs:429`, `binder/mod.rs:528,567`), Android (`lmkd/clients.rs:48`, `display/vsync/subscriptions.rs:31`) e as de `pair` (`endpoints.rs:43`, `window_session/creation.rs:277`) conservam a assinatura e a criação física da conexão.

Core, Shared e Subsystems concordaram em transferir o cálculo da capacidade Unix ao Linux. O valor de 212992 também é o padrão INET, mas INET não aplica os mínimos Unix. `new` armazena zero até a primeira configuração e `buffer` expõe ausência ao Linux, evitando transportar política para os consumidores Android. `set_buffer` exige `NonZeroI32`. O mínimo de envio é 2048 e o de recepção é 256 depois do limite e da duplicação no Linux, inclusive para entradas negativas e zero. O mínimo físico de envio de um quadro inteiro permanece em Darwin. A trava cobre a operação nativa e a publicação somente após sucesso. Falha preserva o valor anterior. A reversão precisa restaurar as duas interfaces em conjunto.

Prova focal `R241-PBUF1`, `tests.reconstrucao.packet_cost.PacketCost.test_configured_capacity`, com a implementação real de PacketStream e o transporte simulado do piloto. Recibo `run-20261230-205943.vFHlakk9` saiu com 1 por E0308 entre inteiro e ausência. `run-20261230-210031.tg3SNb2o` saiu com 0 e um caso aprovado, incluindo configuração inicial ausente, recepção sem operação física, mínimo físico de 4100, erro injetado sem publicação, liberação da trava e teto de 425984. A recusa de `file` para o diretório externo dos recibos foi tratada por `ctx_execute` no piloto com leitura dirigida de `stderr.log`. Subsystems confirmou o par Linux `R241-PKT1` no recibo `210102.51LwTwHa`. Não houve prova integrada de kernel neste recorte.

### FIONREAD

As duas posições que usavam `ioctl(FIONREAD)` eram `platforms/macos/fd_events.rs#106:15#pipe_has_data` de `revisoes.tsv` e `platforms/macos/inet.rs#327:15#available` da segunda onda. A primeira converte um inteiro em `count > 0` para `eventhub_wake::{attach,before_wait}` e `window_actions::is_open`. A segunda entrega a contagem bruta para `linux/descriptors/io::available` e `unix_stream::shutdown`. GitNexus encontrou o trio e a chamada de desligamento. A inspeção qualificada acrescentou o consumidor Linux.

Core, Shared e Subsystems concordaram em consolidar apenas o acesso ao descritor emprestado e ao inteiro de saída. Shared conferiu a diferença entre `== -1` em `pipe_has_data` e `< 0` em `inet::check`. A única chamada agora está em `fd_events.rs:111`. A operação recolhe `last_os_error` na falha de ioctl, preserva a contagem e a projeção booleana e mantém a reexportação de `available` por `inet`. A direção já existia para `set_socket_option`. A reversão restaura a leitura em cada arquivo. O retorno zero sozinho não distingue EOF de ausência temporária.

`R241-FION1` em `tests.reconstrucao.descriptor_available.DescriptorAvailable.test_available` falhou em `212113.fPQpFAIc` (1, ausência da primitiva em fd_events) e passou em `212135.SnPHCKJt` (0, um teste). O piloto com rustc extraiu as duas funções e a reexportação. Em pipe e par Unix reais, verificou contagens 0, 3, 2, 2 e 0, fechamento com dados pendentes, EOF e preservação de O_NONBLOCK. Na fila kqueue, ioctl retornou exatamente -1 e ambas as formas devolveram o mesmo errno da chamada direta. O grafo anterior também atribuiu a mudança à função vizinha `set_socket_option`, que não mudou.

**Perfil de alocação.** As 35 posições de `macos/alloc_profile` vêm de `revisoes.tsv` fora da segunda onda. A seleção do alocador em `main.rs` depende de `alloc-profile` e a ativação depende do ambiente. As tabelas e os formatadores pré-alocados evitam recursão no alocador. Em `hash_frames`, a entrada são endereços de largura `usize` e zero fica reservado, com substituição por um. A referência independente de janela em `window/tests.rs:337` trata bytes. Em `subsystems/android/package/contents.rs:16`, a constante `RULES` encadeia resumos calculados sobre bytes durante a compilação. Core, Shared e Subsystems concordam em preservar os três contratos locais.

**Catálogo de ART.** Ficam no adaptador de host em `macos/thread_pointer/library.rs` os métodos `art_image` (70:4), `art_relro` (84:15) e `inspect_fixed_code` (153:15). O `include_str!` da linha 71 lê `subsystems/linux/arch/aarch64_darwin/art-images.tsv`, transferido ao Linux na fase 9b de `docs/research/architecture-migration.md:30`. Em `tools/architecture/consumers.py:174` a ligação é um insumo de dados. Não há dispensa em `legacy.json`. As linhas 68–69 vinculam a leitura à publicação na rota de sinal. O chamador em `subsystems/linux/memory/syscalls/map.rs:260` informa arquivo, posição e comprimento. A leitura única de `inspect_fixed_code` produz o resumo. O outro caminho, `subsystems/execution/process/mod.rs:38` em `art_file_relro`, dispõe do resumo, mas a política de dependências impede a chamada direta de Execution ao Linux.

Subsystems confirmou referências em `android/runtime/profile.rs:3`, em `tests/differential/{art-high-heap-apex.py:59,extract-media-jni.sh:21,extract-ndk.sh:16,hwui_catalog.rs:6,m03.rs:44,1479}` e em `tests/fixtures/{aosp-profile/audit/run.sh:69,framework-probe/hwui.py:15}`. Houve consenso com Core, Shared e Subsystems para preservar a tabela em Linux. O parecer de Android distingue a dependência de empacotamento de uma chamada em tempo de execução. Shared confrontou a regra e Core aprovou esta leitura dirigida. `RULES.md:81` trata de imports e reexports Rust e `policy.tsv` restringe Platforms a Shared. A aresta específica inclui apenas o arquivo de dados, sem chamar código Linux ou criar exceção geral. A rota mantém leitura única, consulta de RELRO e controles de W^X.

O Context Mode resolveu o único `include_str!` de `library.rs` para o caminho Linux acima e calculou SHA-256 `7345eb6b12fbf81c5ae5218c33b04eaf64056a26498f4ce2bb5d2d08b8f906be`. As 409 linhas de dados contêm 407 identificadores SHA distintos. Os pares 35/67 e 36/70 repetem a chave com os mesmos quatro campos de layout. Todas as chaves usam 64 caracteres hexadecimais minúsculos, os quatro campos são hexadecimais e o fim RELRO é igual ou superior ao início. O controle anterior R241-TP1 exercita consulta única e ausência de dados completos. `android/runtime/profile.rs::every_integration_is_admitted_with_its_relro` exercita a fachada de execução. A conferência de integridade dos dados foi estática.

**Leituras de inteiros.** Em `iosurface_hub/publication.rs:205`, `parse_tag` recebe 32 bytes, confere a marca e admite falha opcional de conversão. Em `window/packet.rs:169`, `Body::long` depende de preencher o fluxo com prazo. O auxiliar de Shared pressupõe intervalo admitido. Shared e Subsystems consultaram a possibilidade de delegar campos sem sinal de fatias já validadas em Linux e guest_abi. Concordância restrita aos casos que conservem a validação, o retorno de erro e a compilação das provas isoladas.

* `macos/window` cobre 80 originais e 13 revisões do leitor de pacotes.
  O comentário em `window/mod.rs:1–7` ainda dizia que só testes chamavam
  a janela. Corrigido em sete linhas, mantendo idêntico o restante do
  arquivo de 18 linhas. Em `Cargo.toml:79–80`, `rust-window` inclui
  `zephyr-core`. Swift é o padrão. `core/app/graphics.rs:29–44` permite
  selecionar Rust quando compilado. `direct/presenter/command.rs:25,57,65–67`
  escolhe o auxiliar selado com `__window`. A cadeia passa por
  `main.rs:18–23`, `lib.rs:30–35`, `platforms/mod.rs:10–11` e
  `platforms/macos/mod.rs:51–54` até `window/shell.rs::run`.
  `read_frames` apresenta memória, ignora preparação e vídeo e recusa
  painéis e outras fontes. Os vetores de teclado não comprovam despacho
  AppKit. A leitura estática não substitui execução do apresentador.
  A amostra de Shared ampliou os chamadores de `state::code` com
  `step:315` e `withdraw:366`, além de `close:384` e `request_size:439`.

* `window/state` contém 16 originais e 30 revisões anteriores. O
  consumidor `shell::turn` informa tempo e visibilidade e executa as
  ações. AET-211 admite fechar uma janela nunca exibida, trata a falta de
  drawable como descarte e observa uma tela apagada como ocultação.
  `FIRST_FRAME` de 60 s, `CLOSE` de 12 s e `WAKING` de 2 s limitam
  a apresentação. Core, Shared e Subsystems concordam em preservar essa
  máquina no host, independente do prazo da sessão e do repouso da
  composição em Zephyr. A fonte confirmou consumidores de `reads` e
  `touchable` em testes. Antes de qualquer redução de superfície pública,
  conferir também a montagem do apresentador e código gerado.

* `macos/iosurface_hub` apresenta 35 originais e uma revisão anterior
  de `publish`. A consulta nominal de `id`, `try_wait` e `wait` no
  grafo resolve os métodos inerentes. A fonte comprova a delegação
  em `mod.rs:393–403` para `WaitChild`. A prova estática de propriedade
  distingue as superfícies nomeadas por `resolve` no envio de Android
  das superfícies internas de composição de `publish`, que ficam fora
  do registro pesquisável pelo convidado.

* `macos/memory` cobre 73 originais e 14 revisões fora da onda.
  `regions.rs:89,120` define dois `published_jit` mutuamente exclusivos.
  O grafo retornou uma única definição. A fonte confirma a variante
  que retorna falso sem a opção experimental. Preservar a distinção
  entre proteção observada e efetiva, entre granularidade real e
  compatibilidade ELF e entre bloqueio de volume e de inode.
  A escolha de compatibilidade de página continua no carregador.
* Shared reviu por amostragem `summary`, `default_launch_regime`,
  `supersede`, `apps::run`, `check_hold_seconds`, `edit_distance`,
  `icon::write`, `ready_to_fork`, `sealed`, `inherit_adapter_endpoint`,
  `inherit_private_fd`, `snapshot` e `shared_bytes`. Sem divergência de
  dono. A contagem de `sealed` foi esclarecida no TSV.

* `macos/metal` reúne 32 originais e três revisões de `submit`, `screen`
  e `present`. Os dois destruidores foram conferidos pelos UIDs de
  `Resource.drop` e `Gpu.drop`. O primeiro reduz o orçamento depois
  do último uso. O segundo, em timeout no encerramento, conserva recursos
  nativos em vez de liberar referências que o dispositivo ainda utiliza.
  Essa retenção deliberada merece medição posterior, sem atribuir ganho
  a uma mudança de tempo de vida. Os callbacks de apresentação da janela
  diferem da espera síncrona de leitura dos testes.

* `macos/private_files` soma 49 originais mais `entry` e `remove_tree`.
  O par de operações sobre atributos no descritor aberto e na entrada sem
  abertura converge em `read_attribute`. Abrir e fechar o arquivo regular
  durante a inspeção da entrada afetaria os bloqueios POSIX. Ver
  `subsystems/android/inode.rs:92,100`. Em `readonly_clone` o nome passa
  por CString e rejeição de barra antes de fclonefileat. Só depois do
  clone `unlinked_reader` verifica o componente e remove o nome até em
  falha de abertura. Não adiantar essa validação sem controlar a ordem de
  erros para nome vazio, ponto, barra, NUL e diretório recusado.

* `macos/process` contém 49 originais e quatro revisões fora da onda
  (`inherited_streams`, `snapshot`, `follow_parent` e `watch_child`).
  No grafo `9543d343` a consulta por arquivo passou de `ready_to_fork`
  para `inherit_private_fd`, sem registrar `sealed`, `adopt_broker_fds`
  e `inherit_adapter_endpoint`. Context Mode confirmou as três declarações
  em `process/mod.rs:407,456,491`. A busca qualificada por `process::sealed`
  retornou 66 linhas de 33 arquivos, 59 pares de arquivo e nome e 56 nomes
  de função distintos, incluindo testes. Essa
  contagem não prova cobertura total. Revalidar o recibo de relações antes
  de qualquer substituição. A coleta nativa via `WaitChild` atende tanto
  `std::process::Child` como `iosurface_hub::SpawnedProc`. A classificação
  de saída e o orçamento da operação continuam no supervisor.

* As 26 decisões de CLI fora da onda preservam as posições originais de
  `revisoes.tsv`. Há 24 em `profile`, uma em `completion/context.rs`
  e uma em `natural/validation.rs`. O atalho de perfil natural produz
  argumentos, enquanto `profile/request.rs` separa as extensões e escolhe
  um pedido tipado. Os dois `parse_profile_command` formam uma cadeia.
  A abertura direta e a reserva Next admitem opções diferentes.
* Em `macos/signals` o grafo não resolve vários acessos ao estado Darwin.
  `subsystems/linux/signals/mod.rs:118–199` comprova os empréstimos no
  trampoline e o retorno ao contexto. `alt_stack.rs:30–117` mantém a
  reserva e `actions.rs:143,288` escolhe ação e espera. A máscara da
  thread e a do frame são estados distintos, preservados pelas duas
  operações homônimas. Não transferir ABI Darwin ou posse da pilha ao Core.

* `apps.rs:96,104` remove sobreposição entre pendentes e containers só
  nos vetores devolvidos a `json` e `table`. A existência e a ordem dos
  registros vêm de `visual/mod.rs:154`, `pending.rs:92` e
  `container/inventory.rs:156`. Não há gravação ou decisão sobre admissão.
  `visual/administration.rs:206` busca instalações e tolera desaparecimento.
  `neighbors/discovery.rs:128,192` examina autenticadores e provedores.
  Core, Subsystems e Shared concordam em preservar a projeção de tela.
* `bench.rs:564` e `interfaces/admin/src/series.rs:52` coincidem no
  percentil de posto mais próximo. A CLI ordena inteiros, aplica escala
  e calcula mínimo, média, mediana, p95 e máximo. Admin filtra valores
  não finitos, preserva a última observação e calcula o desvio absoluto
  mediano. Core, Subsystems e Shared concordam em manter cada contrato.
  Os métodos de Report são distintos dos cinco invólucros locais de teste.
  GitNexus foi consultado por UID e a fonte confirmou o uso em `repeat`.
* `launch.rs:337,345,356` seleciona o padrão apenas para as duas entradas
  da distribuição. Core, Subsystems e Shared concordam com a localização.
  A seleção não concede acesso. A admissão continua sob responsabilidade
  do Core. Os pilotos anteriores usavam substitutos para o padrão.

### R241-DIST1

Em macOS 27.0, rustc 1.100.1, o piloto
[`CliDistribution.test_launch_regime`](../../../tests/reconstrucao/cli_distribution.py)
compilou a função real da CLI com `Regime` do Core em diretório privado.
Sem `bundled-runtime` esperava SystemServer e com a opção esperava QuickCore.
Cada compilação aceitou os três regimes explícitos antes e depois do alvo,
recusou regime inválido, sem valor e repetido. Um teste passou com dois
subcasos, 3,303 s, saída 0, sem fatal no recibo `run-20261230-200830.XtEF7OBQ`.
O coletor restaurou a umask do chamador no subprocesso. A prova cobre parsing,
sem iniciar convidado ou comprovar disponibilidade dos regimes.

```sh
python3 -m unittest tests.reconstrucao.cli_distribution.CliDistribution.test_launch_regime
```

* `cli/natural/validation.rs:8,52` valida `PACKAGE_SOURCES` para
  `parse_install` e compartilha a faixa com `cli/launch.rs:389`.
  `subsystems/environment/manifest.rs:461` aceita o mesmo domínio de
  inteiros, mas admite ausência com valor zero e valida a estrutura JSON.
  A coordenação identificou também normalização por saturação em
  `core/app/activity/visual/container/approval.rs:150` e
  `subsystems/android/activity/authority/package_installer/staging.rs:125`.
  Shared descartou propriedade. A alternativa de constantes Android
  exigiria atravessar a fronteira entre biblioteca e binário. A coordenação
  aprovou manter na CLI o diagnóstico de entrada, com a mesma constante nos
  dois parsers, sem ampliar a API. `launch.rs:413` usa 2 quando a opção
  falta. R252-CLR3 cobre -1, 0, +5, 5, 6, estouro, texto inválido e vazio.
  R252-CMDX2 cobre os dois extremos e recusa abaixo e acima da faixa.

* `cli/mod.rs:227,308` e `cli/inspect.rs:13–14` selecionam rotas. A CLI
  possui apresentação, erros e argumentos. A inspeção de assinatura,
  inventário de distribuição e validação de container pertencem aos seus
  contratos de domínio. Preservar a diferença entre inspeção estática e
  verificação explícita. Ver [CX2 e CX3](tdd_cli_inspection.md).
* `macos/stages.rs:292` tem revisão suplementar em [tdd_profile_tree](tdd_profile_tree.md).
  GitNexus não resolveu chamadores de `timed_result`. A fonte inclui
  `visual_request/code.rs:21,406`, `visual/profiling.rs:75`,
  `visual/container/location.rs:418` e `quickcore/settings.rs:29` no Core.
  O adaptador de host encaminha um veredito opcional por `observed`,
  mantém relógios e aninhamento legados e garante execução única mesmo
  quando o destino declina. O produtor do Core classifica `Outcome` por
  `Site`. O Core compõe o destino em `core/app/profile.rs:132–144`.
  Core, Shared e Subsystems concordam em manter a separação. Unificar as
  funções por nome inverteria a dependência ou perderia a rota sem produtor.
  As sete passagens de `link` em QuickCore e abertura direta correspondem a
  sete chamadas de `link.run` na fonte. Sem extrapolar para outros regimes.
* `shared/testing.rs:11,29` usa `platforms::process::sealed` em testes.
  Shared e Platforms propõem o destino `platforms::process` sob `cfg(test)`.
  Há 13 referências nominais em Platforms e 17 em Subsystems. Validar
  também consumidores por importação. `eventually` não requer processo.
  `tests/common/mod.rs` atende à compilação de integração separada.
  A proteção explícita de `src/shared/testing.rs` em
  `tools/architecture/inventory.py:30` exige arbitragem antes do corte.
  Preservar selagem, marcador do filho, filtro exato, uma execução e
  diagnóstico com stdout e stderr inclusive se nenhum teste executar.
* A proposta de Shared para codificação de digest não cobre
  `alloc_profile/report.rs::push_hex`. O relatório escreve endereço
  `usize` em JSON com prefixo, tamanho variável e buffer local. A inspeção
  de assinatura da CLI tampouco implementa o leitor de blocos APK. Parecer
  favorável ao dono Android para o bloco e a Execution para a regra ELF
  compartilhada, sem confundir alinhamento convidado com `page_size` do host.

## Continuidade

### Conferência independente das fronteiras

**Core e CLI.** A leitura das fachadas cobriu usos que o GitNexus não encontrou como chamada direta. `cli/doctor.rs:19` chama `doctor::check` e `cli/inspect.rs:16` chama `doctor::inspect_file`. Ambos usam `apk_input::with_apk_bytes`. `cli/call.rs:41` prepara a supervisão e `run_as_runner:88–92` executa a prova e traduz a classe de erro. `installer.rs:242` aciona a desinstalação do runtime, enquanto `completion/mod.rs:129` trata scripts de conclusão do shell. Os dois usos de `Regime::parse` estão em `launch.rs:272` e `profile/opening.rs:39`.

**Core e Android.** `MonitorResults` recebe em ordem os resultados dos monitores em `core/services/concurrency/mod.rs:20–24` e `android/binder/context_transport/mod.rs:672–683`. A primeira falha de pânico tem precedência sobre o resultado de E/S. `receive_once` tem quatro consumidores de produção em `authorize`, `start`, `finish` e `wait_for_compositor`. Em `android/settings/retained.rs`, a cadeia de chamada de `identify` parte de `quickcore/binding.rs:189` via `session.provider.1`, e `keep_for_itself` depende da verificação de armazenamento em `activity/authority/transport.rs:455`. A ligação de `for_application` em `quickcore/settings.rs:65` precede a leitura de `binding_settings`. O reexport sob `cfg(test)` de `settings/mod.rs:130` dá acesso a `captured_provider` para nove chamadas de teste, uma em domínio Binder, uma na autoridade de atividade e sete nas fachadas.

**Shared e Platforms.** `src/shared/mod.rs:6–7` restringe o suporte de isolamento a testes. O grafo registra 33 consumidores de `isolated`, dos quais 16 estão em Platforms, incluindo cinco por importação em `thread_pointer/tests.rs`, e 17 em Subsystems. A função homônima de `android/permissions/mod.rs` recebe o identificador do aplicativo. Os dois consumidores diretos de `isolated_output` são `isolated` e a prova de JIT. A implementação chama `platforms::process::sealed` antes de executar o teste filho exato e recolher sua saída. A aresta é real sob teste. O SHA de `src/shared/testing.rs` coincide com `base.tsv:500` e `tools/architecture/inventory.py:26–31,120–123` protege o arquivo inteiro. A regra de transferência de testes internos não alcança esse arquivo. Registrei a limitação junto ao responsável por Shared e à coordenação, preservando o isolamento e as provas.

### Interfaces externas

**Conferência das posições.** A leitura das 954 origens únicas encontrou 953 destinos distintos na fonte, todos com o nome na linha e coluna indicadas. A diferença vem da mediana comum no Admin. São 940 permanências, onze criações suplementares, duas reescritas e uma fusão. O campo de consumidores aponta chamadores relevantes, inclusive entradas por trait e eventos da janela. O inventário de chamadas permanece no recibo. A reconciliação de posições não encerra revisão independente nem validação.

**Admin.** A entrada externa de `actions.rs:18` foi confirmada por fonte em `tests/support/dashboard/src/main.rs:13,104`. O executável importa `actions` com o nome de `commands` e passa os argumentos após `task` a `publish`. A busca nominal por `actions::publish` perdeu esse uso. O parecer sobre a leitura V4 em `host.rs:45` está em [uso de processo V4](#uso-de-processo-v4).

**Studio.** Das 382 posições, 14 pertencem a módulos sob `cfg(test)` em `main.rs:4–5,15–16`. São `capture::shot` e os treze auxiliares de `usage.rs`. As 368 restantes incluem a página produtiva `pages/tests.rs`, responsável pela apresentação da bateria. `tests` aciona `comparison` e `case_detail` em 382 e 467, inclusive quando o grafo não encontra os alvos. O coletor reage a pedidos de página e descarta resultados substituídos por um novo turno. A seleção de sessão fixa ID e diretório para evitar misturar lotes. Os componentes de edição traduzem índices do GPUI entre UTF-16 e UTF-8 e movem a seleção por grafemas. O filtro de abertura em `main::package` exige caminho absoluto e extensão APK, deixando a validação do conteúdo ao runtime. Shared e Android concordaram com essa separação e com a delegação de `launches/comparison.rs::mib` a `format::bytes` do Admin.

O [registro externo](indices/interfaces_externas.tsv) usa caminhos completos a partir de `interfaces/`, separados das contagens de `src`. O recibo `241-migration.IH2ZUnMu/requirements-3f4aae7a` contém 147 métodos de Settings, 425 de Admin e 382 de Studio em `calls-{settings,admin,studio}.stdout`. Os índices anteriores são `settings.tsv`, `revisoes_admin.tsv` e `revisoes_studio.tsv`. Mantive a identidade anterior por arquivo e método, conferindo posições e ordem dos homônimos. As origens históricas somam 146, 415 e 382, respectivamente. Os callbacks de macros de AppKit, os programas Swift e o empacotamento exigem conferência além desse denominador. Os campos de teste indicam o controle relacionado e não uma nova execução.

**Settings.** O registro cobre as 147 posições Rust, inclusive `model/mod.rs:168`, onde `asked` identifica categorias presentes a partir dos nomes pedidos. A fila de trabalho em `window/mod.rs:1236` executa os comandos e devolve respostas à thread da janela. A coleta de consumidores no GitNexus foi confrontada com `calls-settings.stdout`, inclusive os callbacks do bloco de implementação Objective-C em `window/mod.rs:155–315` ausentes da contagem ordinária. `model::link` mantém o limite de 230, exige ponto e inicial alfabética ASCII e só cria uma página. O nome de admissão Android também pode começar por sublinhado, portanto um predicado comum ampliaria a entrada da navegação.

A seleção de permissões em `model/mod.rs:503,522,533` mostra divergências, escolhe os nomes de primeiro plano na concessão mista e avisa sobre revogação. O pedido chega por `window::record` e `cli.rs:173` a `src/interfaces/cli/permissions.rs:146`, que interpreta a ação e exige ao menos um nome. O Core reinspeciona o inventário com o resumo do container em `visual/permission_choices.rs:139`, recusa nome não pedido e atualiza o conjunto de uma vez. Subsystems confirmou a política por SDK em `android/permissions/requests.rs:106–143` e a aplicação por nome em `apply:292`. Core, Shared e Subsystems concordaram em conservar a seleção de grupo e o alerta como apresentação. A aplicação efetiva não depende da tela.

Continuar nas posições sem parecer das filas acima, distinguindo decisões
anteriores de custo, dependência e ciclo de vida. A regra de dependências
está em [policy.tsv](../../../tools/architecture/policy.tsv). A ausência
de uma aresta no grafo exige conferência de chamadas qualificadas, macros,
traits, callbacks e FFI. O índice local foi consultado por Context Mode
stdio com `--agent codex` após a indisponibilidade do conector direto.
O primeiro `ctx_resume` da sessão não tinha histórico. As buscas demoradas
foram separadas do processamento dos originais. A coordenação centraliza
sincronização, recibos, validação e publicação.

### Provas focais nas fronteiras do Core

No recibo `a8232dc5`, os 18 métodos de display, sete de app/graphics e
sete de contracts/graphics conservam o dono. Os 58 de telemetria têm 55
destinos produtivos e três métodos mantidos apenas para testes. Os
pareceres individuais ficam em `indices/fase_core.tsv`.

- `R241-UNIT1` em `tests/reconstrucao/core_units.py`, recibo `fGPQJMSV`
  (1/1), extrai os contratos de `kibibytes`, `mebibytes`,
  `activation_trace_key` e `at_or_above_app_uid`. Verifica os limites de
  representação, a chave e a fronteira dos UIDs, incluindo isolados.
- `R241-GFX1/2` em `tests/reconstrucao/graphics_contract.py`, recibo
  `KQWy7jOh` (2/2), monta os módulos de gráficos e o ciclo de vida do
  Zephyr. Cada filho recebe ambiente limpo. As variantes com e sem
  `rust-window` cobrem a escolha do apresentador e as recusas de backend.
  Preferência e pressão de memória usam dublês. A prova dispensa janela e GPU.
- `R241-TEL1` em `tests/reconstrucao/telemetry_surface.py` falhou antes
  da restrição (`oBOvj7qW`) e passou junto de `R244-COUNT1/2`
  (`wSJwTJl2`, 3/3). O piloto executa produção e teste. Uma compilação
  negativa exige E0599 para `Session::loss`, `Producer::timed_result` e
  `Collector::drain` em produção. O campo privado `drained` e sua
  inicialização acompanham o último método em `cfg(test)`. Permanecem
  disponíveis `Batch::write_json`, `Store::consume` e os dois métodos
  `producer` de Session e Capture, usados em montagens independentes.

### Conferência de diagnostics e system_profile

Os 69 destinos de `activity_shared_review_fase.tsv` coincidem com o
recibo `a8232dc5`. O cruzamento das relações do GitNexus com as fontes
pelo Context Mode confirmou os usos por RAII de Rotation e Scratch em
`quickcore/mod.rs:90,95,137`, as quatro formas de acesso a
`ProfileCache::get` e `app_snapshot.rs:68,194` chamando
`system_profile::verify`. Em `system_profile/image.rs:118` o destino é
`app_info::settings_provider`. A chamada produtiva ao método do perfil
vem de `quickcore/settings.rs:75`. A linha 29 desse arquivo também
encaminha `core_defaults` a `timed_result`.

A conferência dos pilotos separou o que é extraído dos dublês.
`R247-AP2` substitui `check_library_config`, `platform_rules` e
`visit_reviewed_manifests`. `R247-AP3` e `R246-SP4` substituem `verify`.
O controle nativo `rejects_wrong_grant` chama o verificador real.
`R249-P2` substitui `load_platform_rules`. Esta conferência de vínculos
não executou novamente os testes históricos.

### Reserva visual e vínculos da CLI

`R241-VRES1/2` em `tests/reconstrucao/visual_reservation.py` passaram
com e sem telemetria (`YjKnwVgX`, 2/2). O piloto extrai
`resolve_installed`, `resolve_locked` e `open`. A resolução verifica a
ordem das seis operações e a interrupção em cada recusa. A abertura
preserva as tabelas opcionais e encaminha a chamada uma vez, sem prova
prévia ou solicitação de perfil. O piloto substitui a leitura de arquivo,
a validação do catálogo e `open_with_preverified`. O controle anterior
`R248-OPR1` substitui `resolve_installed` e `R248-OPR2` verifica a
presença de `Entry::resolve` no texto.

No relatório incremental `a7d8ed5e`, os 168 destinos de Interfaces, 896
de Platforms e 59 de Telemetry coincidiram com os registros. Os três
métodos novos de Interfaces e os 15 de Platforms têm posição e commit.
Em `fase_interfaces.tsv`, a conferência dos chamadores e montagens ligou
14 métodos a controles existentes. A saída de permissões em JSON usa
`R252-PERM1/2/3`. O piloto de texto substitui esse emissor. O estado dos
aplicativos usa o teste nativo de JSON, pois `R241-CW1` substitui o
renderizador. A CLI encaminha a explicação primeiro a `cli::explain`,
que decide quando recorrer a `natural::explain`.
