# AET-241 · Interfaces e plataformas

Base de leitura `2312598f`. GitNexus `678366da`, sem diferença rastreada em
`src/interfaces` e `src/platforms` até a base. O inventário e os pareceres
são separados. Cada linha em [interfaces](indices/fase_interfaces.tsv) ou
[platforms](indices/fase_platforms.tsv) identifica uma decisão de propriedade.
Exceto R241-DIST1, os testes citados são referências anteriores. Nenhuma bateria, prova de
desempenho ou aprovação independente nesta rodada. A revisão incremental
dos [requisitos](requisitos.md) e o recibo de consumidores continuam abertos.

## Inventário

Os objetos locais `wave2/*.queue.tsv` do catálogo da campanha passaram pela
comparação SHA-256 após descompressão. Cruzamento por arquivo, posição e
método com [revisoes.tsv](indices/revisoes.tsv), sem somar revisitas.

| Caminho | Originais | Mesma posição | Outras revisões registradas | Pareceres da onda | Pareceres fora da onda |
|---|---:|---:|---:|---:|---:|
| src/interfaces | 139 | 103 | 26 | 138 | 26 |
| src/platforms | 722 | 686 | 159 | 719 | 159 |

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
| cli/natural | 22 | 21 |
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
| macos/thread_pointer | 87 | 84 |
| macos/window | 80 | 80 |
| macos/window/state | 16 | 16 |

O perímetro físico inclui 39 arquivos Rust e um Java na CLI. No hospedeiro
há 82 Rust, 12 Swift, seis fontes assembler, um cabeçalho e um shader Metal.
Fachadas, installer, alloc_profile e fontes fora da fila precisam de revisão
suplementar. A localização física por si só não atribui identidade original.

### Interfaces externas

Contagem separada das filas acima. [Settings](indices/settings.tsv) registra
146 métodos em nove arquivos, [Studio](indices/revisoes_studio.tsv) 382 em
39 e [Admin](indices/revisoes_admin.tsv) 415 em 29. Há 38 arquivos Rust em
Admin. Confrontar os nove adicionais com os suplementos antes de criar IDs.
[Traces](rodada_traces.md) tem quatro arquivos Swift em disco. Preservar as
revisões anteriores e verificar também as pontes Swift do Studio, Objective-C
do Settings e os pontos de entrada de empacotamento. Nenhum crédito de CLI
para essas quatro filas.

## Fronteiras examinadas

**Reconciliação das filas de origem.** A tabela separa a segunda onda de outros registros anteriores de `revisoes.tsv`. Incluindo as criações, o TSV de Interfaces tem 167 decisões e o de Platforms tem 889. Em Platforms são 872 permanências, onze criações, quatro reescritas, uma transferência e uma retirada de produção. A única posição sem destino saiu exclusivamente da produção. Faltam a regra de origem de pacote na CLI e os três leitores do catálogo de ART. Os projetos de interface externos têm contagem separada.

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

Suplemento fora da segunda onda e das revisões anteriores. `platforms/macos/process/mod.rs#677:15#load_average` assume a leitura dos três valores de Darwin antes feita em `subsystems/linux/runtime/mod.rs:37`. O GitNexus mostrou `syscall` chamando `sysinfo`, com cinco impactos a montante. O Context Mode encontrou uma única chamada a `libc::getloadavg` em `src` antes da extração. A interface de relógio vizinha continua intacta. A leitura só fornece a amostra se os três campos foram escritos. Linux conserva diagnóstico, unidade fixa e estrutura de memória do convidado. Shared sugeriu controles de retorno parcial e Subsystems e Core aprovaram a separação. Para reverter, restaurar a leitura no mesmo ponto de `sysinfo` antes de retirar a função.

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

**Catálogo de ART.** Ficam pendentes em `macos/thread_pointer/library.rs` os métodos `art_image` (70:4), `art_relro` (84:15) e `inspect_fixed_code` (153:15). O `include_str!` da linha 71 lê `subsystems/linux/arch/aarch64_darwin/art-images.tsv`, transferido ao Linux na fase 9b de `docs/research/architecture-migration.md:30`. Em `tools/architecture/consumers.py:174` a ligação é um insumo de dados. Não há dispensa em `legacy.json`. As linhas 68–69 vinculam a leitura à publicação na rota de sinal. O chamador em `subsystems/linux/memory/syscalls/map.rs:260` informa arquivo, posição e comprimento. A leitura única de `inspect_fixed_code` produz o resumo. O outro caminho, `subsystems/execution/process/mod.rs:38` em `art_file_relro`, dispõe do resumo, mas a política de dependências impede a chamada direta de Execution ao Linux.

Subsystems confirmou referências em `android/runtime/profile.rs:3`, em `tests/differential/{art-high-heap-apex.py:59,extract-media-jni.sh:21,extract-ndk.sh:16,hwui_catalog.rs:6,m03.rs:44,1479}` e em `tests/fixtures/{aosp-profile/audit/run.sh:69,framework-probe/hwui.py:15}`. Houve consenso com Core, Shared e Subsystems para preservar a tabela em Linux. A separação do leitor depende de provar acesso pelos dois chamadores com leitura única, disponibilidade na rota de sinal, identidade SHA dos registros e preservação dos controles RELRO, W^X e de exportação.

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
  A fonte numérica única interessa aos quatro donos. Shared descarta
  propriedade. Subsystems considera Environment ou constantes Android.
  A coordenação propõe constantes Android. A política atual de Environment
  permite Android e Shared, sem Core direto. Falta resolver a fronteira
  com o binário sem ampliar a API. Preservar erros, valor ausente e clamp
  por consumidor. Provar 0, 5, -1, 6, texto inválido e ausência antes do corte.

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

### Interfaces externas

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
