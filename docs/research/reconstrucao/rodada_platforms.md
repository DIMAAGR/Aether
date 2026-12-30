# AET-241 · Arquivos privados no macOS

Recorte inicial da fila `wave2/arquivos.queue.tsv`, posições 2–50. Os três
arquivos em `src/platforms/macos/private_files` permanecem iguais entre
o grafo `2f965ade` e a base `51d083ba`. O índice local usa
`aether-v1/d96463b6f8f59c6b/`. A fila original foi conferida por SHA-256.
As frequências a seguir são por operação, derivadas do código. Não há
amostra temporal ou estimativa de ganho em uso real.

## Plano e limites

1. Confrontar as chamadas no grafo com as operações reais sobre descritores.
2. Medir as alocações de um clone em diretório privado. Partilhar o nome
   entre abertura e remoção nos dois produtores de leitores anônimos.
3. Conservar ordem dos erros, validação do componente, dono, modo, links,
   acesso somente para leitura e limpeza inclusive quando a abertura falha.
   Reversão local nos dois produtores e auxiliares de diretório.
4. Reexecutar o piloto focal. Reservar validação integrada e M00 ao lote.

O grafo devolveu 331 arestas CALLS para a pasta inteira. Há homônimos
e lacunas. Por exemplo, em `allocation.rs:18`, `space` usa
`libc::fstatfs`. O grafo aponta a implementação Linux e omite os usos
em `linux/descriptors/volume/mod.rs:202,773` e
`android/activity/authority/{storage_stats.rs:114,storage.rs:41}` sob
`src/subsystems`. O impacto ascendente até três níveis inclui cinco
símbolos para cada produtor de leitores, 28 para `open_with` e 38 para
`remove`. Os dois últimos permanecem com a API e validação originais.

## Custo por chamada e decisão

| Fila | Método de allocation.rs | Trabalho e limite de compartilhamento |
| --- | --- | --- |
| 2 | space | Uma consulta de volume por pedido. Espaço livre varia entre pedidos. |
| 3 | attribute | Buffer de 1 KiB e fgetxattr por nome. Compartilha interpretação com 29. |
| 4 | flush | Um fsync por barreira solicitada em volume/mod.rs:677–684. Manter ordem. |
| 5 | native | Conversão de RecordLock na pilha por set ou conflict. |
| 6 | set | Um F_SETLK por alteração. Não acumular travas. |
| 7 | conflict | Um F_GETLK por consulta. Conservar resposta atual e pid. |
| 8 | set_attribute | Uma delegação com substituição permitida. |
| 9 | create_attribute | Uma delegação com XATTR_CREATE. Evita consulta seguida de escrita. |
| 10 | write_attribute | Uma fsetxattr por chamada de 8 ou 9. Reúso já local. |
| 11 | readonly_snapshot | Por conteúdo, entropia, criação exclusiva, reabertura, remoção, comparação de inodes e escrita linear. Compartilhar reabertura com 14. |
| 12 | clone_file | Verifica arquivo regular e usa fclonefileat por projeção. O custo de cópia depende do volume. |
| 13 | clone_directory | Dois componentes e abertura do diretório antes de clonefileat. Manter o descritor vivo. |
| 14 | readonly_clone | Por projeção, valida diretório e dono, clona, reabre, remove e compara tamanho. Reutilizar nome sem guardar metadados potencialmente antigos. |
| 15 | allocate_empty | Por reserva elegível, verifica inode vazio, F_PREALLOCATE e set_len após conferir bytes concedidos. |

| Fila | Método de directory.rs | Trabalho e limite de compartilhamento |
| --- | --- | --- |
| 16 | validate_component | Uma varredura por nome, sem alocação. Rejeitar vazio, pontos e separador. |
| 17 | component | Validação e CString por entrada de bytes. Reusar a representação nativa no mesmo ciclo. |
| 18 | open | Seleção constante de acesso e exclusividade por abertura. |
| 19 | open_lock | Nova descrição de arquivo por concorrente, sem truncamento. |
| 20 | open_for_append | Seleção de O_APPEND por abertura. Preserva atomicidade do host. |
| 21 | open_with | Uma conversão e openat por abertura. Manter CLOEXEC, NOFOLLOW e NONBLOCK. |
| 22 | remove | Uma conversão e unlinkat por remoção. Separar a parte nativa para 11 e 14. |
| 23 | rename | Valida dois nomes e usa renameatx_np. Exclusividade pertence à mesma operação. |
| 24 | open_directory | Abre e compara nome devolvido por 25 por nível. Não eliminar em volumes insensíveis a caixa. |
| 25 | path_of | Buffer PATH_MAX e F_GETPATH por consulta. Caminho muda após renomear. |
| 26 | create_note | Dois CStrings e symlinkat por nota, sem sobrescrita. |
| 27 | read_note | readlinkat limitado a 129 bytes para rejeitar truncamento acima de 128. |
| 28 | stored_name_matches | Um getattrlist sem seguir links e comparação limitada ao buffer. |
| 29 | Entry::attribute | getxattr sem seguir links e buffer de 1 KiB por nome. Mesma interpretação de 3, origem diferente. |
| 30 | Entry::set_attribute | setxattr sem seguir links por nome. Manter a distinção de 10. |
| 31 | open_search_root | O_SEARCH por raiz, sem seguir link final. |
| 32 | directory_at | Um openat por nível. Nova tentativa com O_SEARCH e metadados apenas após EPERM. |
| 33 | make_directory | mkdirat com modo 0700 por componente. Tratar existência no chamador. |
| 34 | same_directory | Comparação constante de tipo, dispositivo, inode e dono já lidos. |
| 35 | reclaim | Percorre entradas e árvores selecionadas. Uma trava por vez em visit_staged, pulando ausentes e ocupadas. |
| 36 | staged | Prefixo, sufixo e 32 dígitos hexadecimais por candidato. Predicado sem alocação. |
| 37 | remove_directory | Uma unlinkat com AT_REMOVEDIR por diretório. Preservar distinção de arquivo. |
| 38 | entries | Percurso linear com armazenamento dos nomes. Seleção antecipada já disponível em entries_matching. |
| 39 | status_of | Converte bytes uma vez por consulta e delega. |
| 40 | status_of_component | Valida CStr e usa fstatat sem seguir links. Evita recriar CString. |

| Fila | Método de mod.rs | Trabalho e limite de compartilhamento |
| --- | --- | --- |
| 41 | same_version | Duas chaves de metadados já disponíveis. Conservar tempos, identidade, modo e links. |
| 42 | read_object | Projeta bytes e inode de 44 sem nova leitura. |
| 43 | open_private_object | Valida arquivo regular, modo 0600, link único, dono e limite por abertura de 44 ou 45. |
| 44 | read_versioned_object | Reserva pelo tamanho observado e lê até um byte adicional. Detecta alteração de tamanho. |
| 45 | map_versioned_object | Rejeita tamanho zero e confere versão novamente antes de mapear. Não presume imutabilidade futura. |
| 46 | publish | Uma escrita linear e duas sincronizações, com rename entre elas. A falha antes do rename tenta limpar o temporário. |
| 47 | Held::exclusive | Uma aquisição exclusiva por descritor entregue ao guardião. |
| 48 | Held::shared | Uma aquisição compartilhada com o mesmo tempo de vida do descritor. |
| 49 | Held::drop | Uma liberação antes do fechamento, inclusive no retorno por erro. |
| 50 | read_attribute | Trunca o buffer recebido ou distingue ENOATTR de outros erros. Já atende 3 e 29. |

O Core decide quando publicar, projetar ou recuperar um objeto. As rotinas
acima dependem de descritores, tipos Darwin ou contratos do diretório
privado. Não apareceu segundo consumidor independente de uma política
portável que justifique movê-la para o Core ou criar registro QGK.
Em particular, o predicado 36 recebe prefixo e sufixo dos consumidores.
O código de recuperação visita uma entrada protegida por vez. Não se
propõe paralelizar aquisição, leitura e limpeza do mesmo objeto.

## Evidência focal

No macOS 27.0, com rustc 1.100.1 (20ddd0171), o novo piloto em
`tests/reconstrucao/private_objects.py` usa arquivos
sintéticos no diretório privado do piloto, chamadas reais à libSystem e
entropia fixa apenas para o nome do snapshot. O contador fica no alocador
do piloto. Nenhum log ou relógio por chamada entrou no runtime. O único
diagnóstico explícito de 46 corresponde à interrupção injetada em teste.
Para avaliar latência futura, medir por publicação ou projeção no chamador
e separar tempo de sincronização, tamanho e número de entradas.

Com a máscara original restaurada no subprocesso de `evidence-run`:

- `run-20261230-142844.KYOvonm2` · o controle inicial observou três
  alocações de Rust em `readonly_clone` para um arquivo de sete bytes.
  A asserção de no máximo uma alocação falhou como esperado.
- `run-20261230-143015.iox5IHF3` · após reutilizar o nome em
  `unlinked_reader`, a classe passou. A remoção continua obrigatória
  se a abertura falhar e seu erro continua prioritário.
- `run-20261230-143033.YtK8oBUR` · `python3 -m unittest tests.reconstrucao.private_objects.PrivateObjects`,
  três testes aprovados e uma alocação no clone após incluir também o
  snapshot. Verifica conteúdo, descritor
  somente leitura, zero links, limpeza, link simbólico, nomes inválidos,
  limite de alocação do clone e os dois pilotos anteriores.
- `run-20261230-143048.oosYtG5M` · rustfmt edição 2024, verificação dos
  dois arquivos Rust, código zero.

O GitNexus `detect_changes` da árvore concorrente identificou no recorte
os dois produtores, `open_with`, `remove` e a região adjacente a `rename`.
O corpo de `rename` foi preservado. O grafo anterior não contém os três
novos auxiliares. A revisão independente, confronto dos recibos históricos
e relatório incremental permanecem pendentes com a coordenação. Este
recorte não encerra a fila nem comprova desempenho de ponta a ponta.

Na retomada, o catálogo MCP carregou Context Mode com atraso. A conexão
local auxiliar excedeu o tempo do cliente e as consultas seguiram pelo
MCP direto. A busca por prefixo exigiu o rótulo completo de requisitos.
Foram usados `ctx_resume`, `ctx_search`, `ctx_batch` e `ctx_execute`
complementados por GitNexus e `daily`. Leituras diretas limitadas à
skill, ao diagnóstico de disponibilidade e a dois trechos exatos para
editar após a compactação do retorno. O diagnóstico `evidence-run --help`
tentou executar a opção como comando e saiu 127, fora dos pilotos.

## Display 16–29 · IOSurface e processos auxiliares

Base `31ba87f8`, GitNexus `fb786bdd`. O primeiro arquivo do
[segundo intervalo de platforms](indices/frentes_onda2.tsv) é
`src/platforms/macos/iosurface_hub/mod.rs`. O arquivo não diverge do
grafo. O objeto `wave2/display.queue.tsv` conferiu com SHA-256
`6a951bbab6a46c00d7dc4da3aaa0687138ef2e30c6c99ce0e587d25cbe6fabc0`.
As linhas 16–209 abrangem 194 métodos em 18 arquivos. A leitura atual
termina em 29, antes do arquivo seguinte. Frequências inferidas por
operação, sem medição de tempo ou execução de testes nesta etapa.

| Fila · linha | Método | Chamador, frequência, custo e decisão |
| --- | --- | --- |
| 16 · 214 | create | `publication.rs:262` e fixture painted. Por superfície, cria cinco CFNumber, um dicionário e uma IOSurface. Libera temporários no caminho normal. Planejar controle das falhas parciais antes de reutilizar valores ou paralelizar. |
| 17 · 245 | key | `relay.rs:156,217,235` monta a tupla token, slot e geração na retirada, admissão e inserção. Duas construções no registro aceito, sem heap. Conservar a geração e evitar cache compartilhado. |
| 18 · 259 | HubState::expired | `relay_loop:122–129` só consulta quando há retirada pendente, após mensagem ou espera de até 1 s. Sob mutex remove da frente enquanto exceder 16 ou atingir 5 s. Custo proporcional aos removidos com consulta média constante por chave. Preservar descarte dos Arcs após soltar a trava. |
| 19 · 273 | HubState::drop | Na destruição do estado, uma desalocação Mach por direito ainda pendente de encaminhamento. A transferência em `relay.rs:189,200` muda a responsabilidade. Não repetir liberação nem delegar a outra thread. |
| 20 · 318 | SpawnedProc::id | Uma conversão de PID por consulta de 26. Custo constante, sem nova consulta ao kernel. |
| 21 · 322 | SpawnedProc::try_wait | Supervisão do Core, 25 e 27 consultam sem bloqueio via WNOHANG. Usar o mesmo estado de 23 e não criar outro laço de sondagem. |
| 22 · 326 | SpawnedProc::wait | 25 e 28 aguardam a coleta com opções zero. Ausência de resultado nessa via é InvalidData. Não bloquear o relay com essa espera. |
| 23 · 332 | SpawnedProc::collect | Uma consulta por espera sem resultado memorizado e novas tentativas por EINTR. Zero indica filho ativo. Saída positiva memoriza o status. Manter acesso mutável exclusivo e um só coletor. |
| 24 · 355 | SpawnedProc::wait_success | `direct/mod.rs:45,163` e `presenter/window.rs:241` encerram ANGLE e a janela. Usa o resultado anterior ou o prazo de wait_for_exit. Formata nome e status só no erro. Preservar distinção entre prazo e falha do filho. |
| 25 · 369 | SpawnedProc::drop | Na destruição, consulta 21. Só envia SIGKILL e aguarda se receber Ok(None). Um erro na consulta não autoriza sinal. Preservar esse limite e a coleta final. |
| 26 · 381 | WaitChild::id | `process/watch.rs:109,296` usa o PID no registro e na conferência do evento. Delegação constante a 20. |
| 27 · 384 | WaitChild::try_wait | `process/watch.rs:122,189,226–242` consulta nas corridas de registro, eventos e prazo. Delegação a 21 sem duplicar a espera. |
| 28 · 387 | WaitChild::wait | `process/watch.rs:301` usa 22 após o evento correspondente. Manter a checagem de identidade do evento antes da coleta. |
| 29 · 401 | spawn_sealed_with_port | `direct/angle.rs:139` e `direct/presenter/window.rs:188` iniciam auxiliares confiáveis. Trabalho linear em bytes de argumentos e ambiente e em descritores explícitos. A cópia de prog em 408 é candidata a remoção. Não paralelizar a troca dos portos de inicialização da tarefa. |

### Consumidores e arquitetura

Os caminhos `direct/` acima ficam em `src/core/app/activity/binder_domain/`.
O impacto ascendente em três níveis, incluindo testes, retornou 8 símbolos
para create, 5 para spawn, 1 para wait_success e nenhum para expired.
O único chamador resolvido de wait_success foi o teste. O despacho
`Spawned::Posix` e a chamada em `relay.rs:125` corrigem as duas lacunas
na leitura. Não somar esses números como frequência dinâmica.

O Core seleciona os auxiliares e os prazos. Mach, CoreFoundation, PID,
espera POSIX e os adaptadores de WaitChild permanecem no macOS. A
duplicação aparente em 26–28 já converge para o coletor único. Nenhuma
política portátil nova ou demanda de registro QGK foi identificada.

### Provas propostas e observabilidade

- **16.** O código não verifica retorno nulo de CFNumberCreate ou
  CFDictionaryCreate antes de consumir os ponteiros. Injetar falha em
  cada criação em piloto isolado, contar liberações e verificar o contrato
  de retorno com o consumidor. Confirmar o caminho normal BGRA e o passo
  de linha. É uma hipótese de falha parcial, sem ocorrência medida.
- **17–19.** Reutilizar `iosurface_hub.py` com registro e retirada.
  Conferir fronteiras de 16 e 17 itens, tempos anterior e igual a 5 s,
  geração distinta, retenção pelo quadro e liberação única de pendências.
- **20–28.** Preservar R248-VIEW1, VIEW2, VIEW3 e VIEW5. Conferir
  EINTR, status em cache, consulta com erro, saída não zero e prazo
  vencido. Uma coleta terminal por filho, sem sinal após erro de consulta.
- **29.** Antes de eliminar a cópia, medir alocações na preparação de
  argv e comparar caminho, argv[0], terminadores, ambiente explícito,
  diretório e descritores. Simular erro por etapa em processo isolado.
  Em 518 a restauração é tentada mesmo se posix_spawn falhar, mas o
  retorno é descartado. Definir com o Core o tratamento se a restauração
  falhar com filho já criado, inclusive coleta e diagnóstico, antes de
  alterar esse contrato.

Evitar relógio e log por chave, consulta ao PID ou passagem do relay.
O relay já diagnostica recusa em `relay.rs:219`. Se houver hipótese
de contenção, medir separadamente espera por INIT_PORTS_LOCK e duração
da criação em piloto, sem registrar argumentos ou ambiente. Não há
estimativa de ganho. A revisão independente e o relatório incremental
seguem pendentes. Próxima posição original de display em platforms, 30.

Recuperação com `ctx_resume`, busca por rótulo completo, `ctx_execute`
e `ctx_batch`. Uma consulta recebeu caminho indefinido antes de o índice
ser resolvido e foi refeita com o caminho exato. GitNexus por contexto,
relações e impacto. `daily git status` para a árvore. Sem leitura direta
de código, atualização de índice ou alteração do runtime nesta etapa.

## Retomada integral em 7f4b1b22 · display 16 e 29

O catálogo original e o grafo desta base compreendem revisões distintas.
O [registro anterior](indices/revisoes.tsv) marcava 214:4 e 401:15
como preservados. Reabertos após leitura da [revisão do hub](revisao_iosurface_hub.md).
As duas [referências históricas](referencias.tsv), angle.rs:146 e
presenter.rs:591, correspondem a direct/angle.rs:139 e
direct/presenter/window.rs:188. O grafo reencontrou acquire e present.
O caminho de criação é exercido também em publication.rs:262, via
publish, além de painted e surface encontrados pelo grafo.

| Posição | Controle inicial | Alteração e observação |
| --- | --- | --- |
| 16 | `run-20261230-154924.5o5KFgtR` recebeu valor nulo no dicionário simulado. | Interromper no primeiro número ausente, liberar apenas o prefixo válido e recusar dicionário nulo. O piloto injeta falha em cada uma das sete aquisições, confere BGRA, passo 64, propriedade única e nenhuma referência restante. A superfície válida continua sendo entregue ao chamador. |
| 29 | `run-20261230-154545.sJH0Mk3u` falhou na igualdade dos endereços do programa e argv[0]. Cinco alocações e uma realocação na entrada mínima. | Compartilhar a CString, reservar vetores e incluir o terminador na capacidade. `run-20261230-154809.WEa3g4MS` mediu quatro alocações e zero realocações. Com argumento vazio, bytes não UTF-8, diretório e ambiente explícito, nove e uma. Sem medição de latência. |

No macOS 27.0, rustc 1.100.1, `run-20261230-154956.srXwU0Ej`
passou quatro pilotos em `tests.reconstrucao.{platforms_surface,platforms_spawn,iosurface_hub}`.
`run-20261230-155019.DnrC6DHO` passou rustfmt na fachada. As provas
usam o corpo extraído de create com funções simuladas e a preparação de
spawn até antes da trava. Não exercitam o framework ou processo real.
Preservados os descritores, o ambiente, a serialização e a tentativa de
restauração. A falha de restauração continua pendente de um plano que
retenha o filho criado, trate encerramento e recolha seu status.
Reversão independente por método com seus controles de regressão.
Após revisão, o controle `run-20261230-155252.7uWRxtDt` mostrou que
apenas o dicionário permanecia na posse direta do chamador no momento
de criar a superfície. Embora a chamada passe explicitamente
`kCFTypeDictionaryValueCallBacks`, o caminho normal agora preserva a
ordem original. Mantém os cinco números e o dicionário vivos durante
IOSurfaceCreate e libera o dicionário primeiro. O piloto confere os
seis identificadores. `run-20261230-155315.DBUhubB5` passou os quatro
testes e `run-20261230-155322.LROieZh3` passou rustfmt na fachada.
Máscara restaurada nos subprocessos do coletor. Após lentidão das
consultas diretas, reutilizou-se Context Mode MCP local stdio persistente.

## Display 30–50 · publicação e relay

Em `iosurface_hub/`, a frequência abaixo é inferida por operação.
O GitNexus confirmou os caminhos internos resolve → named → parse_tag
e new → relay_loop → register → introduce. A fonte complementa o
despacho por Arc e a posse dos direitos. Não acrescentar relógios nem
logs por quadro. Para diagnosticar atraso, separar em piloto a cópia
de pixels, espera de registro e encaminhamento. Preservar a mensagem
de recusa e a thread única que ordena recebimento e retirada.

| Posição · método | Fluxo, custo e decisão |
| --- | --- |
| 30 · evict | Última referência ao slot. Uma tentativa Mach com timeout zero sob trava do apresentador, somente com porta ativa. |
| 31 · Presenter::drop | Libera o direito remanescente ao destruir o apresentador, sem tentar transferi-lo novamente. |
| 32 · fmt | Diagnóstico do slot sob demanda. Evitar formatação no quadro normal. |
| 33 · Slot::drop | Solicita 30 e libera a referência CoreFoundation apenas ao fim da posse compartilhada. |
| 34 · meta | Leitura por valor de metadados fixos. Sem duplicar a superfície. |
| 35 · surface | Em gpu.rs:27,72 empresta a superfície para importação. Preservar vida do slot. |
| 36 · pixels | Em metrics.rs:106 aloca memória compartilhada alinhada a 16 KiB e copia por linha sob trava de leitura. Caminho de captura, separado da importação 35. |
| 37 · valid_meta | No relay e em publish, valida identidade, dimensões, opacidade e passo com aritmética conferida antes da admissão. |
| 38 · forward_slot | 48 e 49 enviam um direito por registro, com liberação local quando a transferência falha. |
| 39 · named | 41 lê a identificação de tamanho limitado. Conservar a distinção entre dados normais e etiqueta de slot. |
| 40 · parse_tag | Decodifica cinco campos little-endian da etiqueta de 32 bytes. Sem alocação por leitura. |
| 41 · resolve | Seleciona origem, confere tamanho e delega espera a 45. Não procurar por slot sem geração. |
| 42 · owned | Somente fixture POSIX. Inicia filho próprio e transfere responsabilidade de coleta ao teste wait_collects_once. |
| 43 · new | Um par de direitos e uma thread por hub. Falhas de criação revogam os recursos já adquiridos. |
| 44 · send_port | A preparação de sessão lê o nome da porta. Não cria um direito novo por acesso. |
| 45 · registered | Por resolução, aguarda com prazo e predicado sob mutex. Clona Arc somente se as dimensões coincidirem. |
| 46 · IosurfaceHub::drop | Envia parada, aguarda a thread e libera direitos. A ordem evita destruir a porta durante a recepção. |
| 47 · relay_loop | Uma recepção por mensagem. Timeout apenas com retirada pendente. Evitar sondagem ociosa. |
| 48 · welcome | Por apresentação, troca o destinatário e drena pendências em ordem. Custo linear na fila acumulada. |
| 49 · introduce | Se houver apresentador, encaminha. Caso contrário, guarda um direito por slot para 48. |
| 50 · register | Confere superfície e identidade antes de inserir sob mutex. Libera direitos na recusa, acorda consumidores depois de soltar o mutex. |

Também conferido `publication.rs:250 publish`, ausente da fila congelada.
O consumidor em gpu.rs:71 solicita uma superfície por saída. Verifica
eixos, cria BGRA, valida metadados, obtém a porta e chama 49. Não mover
propriedade de IOSurface ou Mach ao Core. Os pilotos de registro e retirada
do recibo conjunto não cobrem toda a comunicação Mach.

## Display 51–130 · desenho, ações, entrada e ritmo

Base 7f4b1b22. Em `metal/`, os consumidores de import, draw e wait
incluem mix e show. A tela chama collect e submit dentro de present.
Em `window/`, o Core fornece mensagens e o adaptador macOS conduz
eventos, conversão de coordenadas e entrada. GitNexus devolveu 157
arestas CALLS em metal e 358 em window antes da filtragem. Arestas
homônimas como byte fora da janela foram descartadas. Frequências
inferidas. Os testes de pixels incluem leitura de volta. Não confundir
esse custo com o caminho do apresentador.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 51 · 66 | drop | Última textura. Remover alocação da residência e debitar o orçamento uma vez. |
| 52 · 81 | size | Cada apresentação lê dimensões armazenadas, sem consulta Metal. |
| 53 · 144 | movable | A compilação exige Prepared Send. Nenhum custo por quadro. |
| 54 · 161 | refused | Somente na recusa converte a descrição nativa em erro. |
| 55 · 164 | missing | Somente na falta de recurso produz Unsupported. |
| 56 · 173 | gpu | Por Prepared recebido, construir GPU dentro do autoreleasepool local. |
| 57 · 183 | open | Abertura direta compõe preparação e construção. Manter ambos os modos. |
| 58 · 191 | prepare | Uma descoberta de dispositivo e família por preparação. Compilar antes do primeiro desenho. |
| 59 · 214 | build | Uma fila, residência e conjunto limitado de slots por GPU. Nada por camada. |
| 60 · 248 | slot | Por slot, fixar capacidade de argumentos e buffer de registros. |
| 61 · 271 | pipelines | Por preparação, criar biblioteca e pipelines. Medir separadamente da apresentação. |
| 62 · 299 | capabilities | Consultar capacidades já obtidas pelo preparo. Não sondar de novo. |
| 63 · 305 | used | Contabilizar bytes em uso em tempo constante, inclusive texturas retidas em voo. |
| 64 · 313 | texture | Por textura própria, delegar ao mesmo orçamento de 67. |
| 65 · 325 | import | Por IOSurface, conferir formato e elemento. Importar sem copiar pixels. |
| 66 · 341 | validate_size | Validar dois eixos por pedido, antes de alocar ou multiplicar. |
| 67 · 349 | make | Por criação, comparar saldo e tamanho, reservar residência e realizar a criação uma vez. |
| 68 · 393 | owns | Comparar a identidade do orçamento antes do uso cruzado. |
| 69 · 399 | finished | Por consulta, ler valor sinalizado sem aguardar a GPU. |
| 70 · 404 | collect | Em present e wait, varrer slots e soltar somente retenções já concluídas. |
| 71 · 413 | wait | Por ticket válido, aguardar com prazo e recolher retenções. Nunca aguardar ticket futuro. |
| 72 · 433 | draw | Por alvo, conferir posse e enviar por submit. Preservar ordem dos comandos. |
| 73 · 582 | drop | Na destruição, aguardar até 2 s. Se expirar, retém objetos deliberadamente para proteger trabalho em voo. Medir memória sob falha antes de mudar. |
| 74 · 611 | record | Por retângulo, validar números, limites e recorte antes de codificar. |
| 75 · 19 | view | Por imagem mapeada, conferir alinhamento, multiplicação e comprimento do descritor. |
| 76 · 7 | gpu | Fixture abre dispositivo por cenário, fora da medição de desenho. |
| 77 · 10 | whole | Fixture calcula retângulo completo por imagem. |
| 78 · 14 | pixels | Fixture lê toda a imagem no retorno, custo proporcional aos pixels. |
| 79 · 36 | fill | Fixture monta e transfere uma imagem por preparação. |
| 80 · 57 | color | Fixture cria uma camada de cor por operação. |
| 81 · 65 | picture | Fixture liga textura e recorte por imagem. |
| 82 · 75 | show | Fixture desenha, espera e lê pixels em sequência para observar resultado. |
| 83 · 99 | click | Um instante por clique substitui o anterior. |
| 84 · 103 | take_click | Por pedido, retirar o clique antes de conferir prazo. Impedir reutilização. |
| 85 · 109 | opened_settings | Ao abrir ajustes, limpar recusa e sinalizar ausência. |
| 86 · 114 | declined_settings | Ao recusar ajustes, guardar instante uma vez. |
| 87 · 119 | back | Ao retornar, consumir estado anterior, sem espera. |
| 88 · 123 | ask | Por ação, interpretar partes e verificar gesto ou estado antes de produzir o efeito. |
| 89 · 247 | claimed | Transferir posse pendente uma vez por confirmação. |
| 90 · 254 | settings | Por acesso a ajustes, conferir identificador e clique antes da autorização. |
| 91 · 274 | keeps_files | Predicado constante por tipo de ação. Não duplicar retenção. |
| 92 · 280 | web | Por endereço, limitar comprimento, alfabeto, esquema e autoridade antes do uso. |
| 93 · 318 | place | Uma seleção codificada em dois bytes com sentinela de cancelamento. |
| 94 · 322 | document | Por resultado de documento, medir e concatenar bytes do caminho. |
| 95 · 331 | permission | Uma decisão ternária por resultado de permissão. |
| 96 · 347 | dock | Por mensagem de dock, conferir conteúdo antes do despacho. |
| 97 · 15 | is_real | Por medida, exigir números finitos. |
| 98 · 30 | middle | Centro por posicionamento em custo constante. |
| 99 · 38 | contains | Teste por evento de entrada, partilhado com toque e roda. |
| 100 · 42 | top | Limite superior por cálculo de posição. |
| 101 · 47 | fit | Por ajuste, validar geometria e centralizar com escala limitada. |
| 102 · 66 | position | Por toque, projetar e limitar as duas coordenadas. |
| 103 · 75 | parse_desktop | Por abertura, interpretar dimensões da área de trabalho sem aceitar sobra. |
| 104 · 84 | parse_opening | Por abertura, validar o par inicial de dimensões. |
| 105 · 94 | sampling | Por amostra, reduzir os fatores fornecidos sem alocar. |
| 106 · 106 | desktop_canvas | Por redimensionamento, calcular área útil e validar pixels resultantes. |
| 107 · 119 | desktop_rect | Por posicionamento, limitar e centralizar a imagem. |
| 108 · 134 | video_shape | Por forma de vídeo, aplicar escala e arredondamento coerentes. |
| 109 · 43 | accented | Por caractere composto, buscar combinação admissível e manter restrições alfabéticas. |
| 110 · 68 | strokes | Por texto digitado, distinguir tecla isolada, ASCII e composição. |
| 111 · 95 | shortcut | Por atalho, gerar par de mensagens apenas para tecla reconhecida. |
| 112 · 104 | message | Por mensagem, empacotar tipo e carga sem heap. |
| 113 · 109 | letter | Por comparação de tecla, normalizar letras ASCII. |
| 114 · 129 | key_down | Por tecla nova, iterar caracteres e teclas mantidas. Suprimir duplicatas e liberar equivalentes antes de registrar. |
| 115 · 160 | key_repeat | Por repetição, consultar tecla mantida sem repetir tradução. |
| 116 · 164 | key_up | Por liberação, retirar a tecla correspondente. |
| 117 · 169 | touch_down | Por início de toque, exigir área válida e nenhum toque em curso. |
| 118 · 176 | touch_move | Por deslocamento, manter a mesma sequência de toque. |
| 119 · 181 | touch_up | No fim, concluir somente o toque corrente. |
| 120 · 188 | touched | Por toque aceito, projetar posição e empacotar mensagem. |
| 121 · 197 | wheel | Por rolagem, acumular frações e limitar deltas. Ignorar durante toque. |
| 122 · 230 | cancel | Ao cancelar, drenar teclas e toque uma vez. Trabalho proporcional às teclas ativas. |
| 123 · 28 | accept | Por sinal GPU ou tela, rejeitar repetição e tempo inválido. Esperar o par antes de consumir. |
| 124 · 77 | after_drop | Por descarte, decidir repetição a partir da visibilidade e tentativas. |
| 125 · 97 | default | Um valor inicial por estimador, sem relógio novo. |
| 126 · 107 | seconds | Consulta constante ao intervalo aprendido. |
| 127 · 114 | learn | Por amostra finita elegível, atualizar suavização assimétrica sem guardar histórico. |
| 128 · 117 | refused | Criar InvalidData somente ao recusar pacote. |
| 129 · 121 | admit | Uma decisão por condição usando o mesmo erro sob demanda. |
| 130 · 253 | exists | Por identificação de superfície, conferir token, slot e geração antes do uso. |

Os auxiliares atuais submit (metal/mod.rs:450), screen e present
(metal/screen.rs:79,96) preservam a ordem da fila e a vida dos recursos.
A preparação pode anteceder a apresentação porque 53 verifica Send.
Manter AppKit na thread principal. Para testar atraso, contar descartes
e medir por lote a diferença entre conclusão da GPU e exibição. Evitar
logs por tecla, ponteiro, região ou camada. A validação focal futura
deve incluir dispositivo ausente, orçamento cheio, ticket inválido,
reordenação de sinais, tecla repetida, cancelamento e coordenadas fora
do quadro. Não há prova de benefício em paralelizar as mutações do
estado ou criar um serviço QGK para as conversões locais.

## Display 131–209 · sessão, testes e ações

Em window/shell.rs, 131–155 delimitam os efeitos de AppKit. A leitura
de quadros e do dock ocorre fora do despacho principal. O consumo
serial em 138 preserva o estado de 156–161. As posições 162–178 são
fixtures. Em window_actions.rs, 179–209, o envio parte do Core, inclusive
tell_mac → notify, withdraw, toast e hide_toast no grafo de 44 arestas.
A seleção e o tratamento da resposta pertencem ao protocolo da janela.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 131 · 66 | read | Uma leitura de parâmetros por processo. Conferir argumentos antes da janela. |
| 132 · 122 | aside | Sondar variável de modo ao abrir, sem verificar por quadro. |
| 133 · 127 | uptime | Ler tempo monotônico de interface para prazo e visibilidade. |
| 134 · 133 | post | Despachar evento para a fila principal do AppKit. |
| 135 · 137 | turn | Entrar na janela corrente por evento enviado. |
| 136 · 141 | with | Empréstimo mutável local à thread, sem mutex entre janelas. |
| 137 · 146 | now | Uma amostra de tela e visibilidade por transição. |
| 138 · 165 | turn | Drenar em ordem eventos derivados. Deque só cresce quando há trabalho adicional. |
| 139 · 193 | follow | Ajustar display link apenas quando muda a necessidade de acompanhar a tela. |
| 140 · 213 | wake_at | Programar despertar verificando o estado ainda atual. |
| 141 · 223 | wake | Limitar atraso e enfileirar uma ação na thread principal. |
| 142 · 232 | act | Por ação executar o efeito correspondente, mantendo ordem de envio. |
| 143 · 256 | draw | Por número de quadro, reter a textura e registrar conclusão. |
| 144 · 269 | draw_again | No redesenho, reusar a última textura válida. |
| 145 · 279 | present | Por apresentação, recolher trabalhos e entregar retornos separados de GPU e tela. |
| 146 · 310 | place | Por mudança de geometria, atualizar camada e área dentro da transação. |
| 147 · 343 | arrive | Por imagem recebida, importar antes de inserir e disparar evento. |
| 148 · 364 | open | A cada abertura, escolher ativação conforme modo e visibilidade. |
| 149 · 376 | end | No encerramento ocultar e descarregar saída antes da saída do processo. |
| 150 · 393 | restore | Ao restaurar, desminimizar se necessário e devolver foco. |
| 151 · 447 | new | Construção de objeto nativo uma vez por instância. |
| 152 · 455 | read_frames | Ler quadros em ordem e entregar ao AppKit pela fila principal. |
| 153 · 480 | read_dock | Leitura separada das mensagens do dock. Restaurar pela fila principal. |
| 154 · 495 | window | Criar NSWindow e ajustar delegado uma vez por janela. |
| 155 · 539 | run | Inicializar sessão, descritores e ciclo nativo apenas na partida. |
| 156 · 202 | new | Por sessão, configurar prazos, filas e estado de revogação. |
| 157 · 237 | refreshes | Consultar necessidade de atualização antes de armar display link. |
| 158 · 242 | reads | Consultar término e revogação antes de prosseguir com leitura. |
| 159 · 461 | code | Codificar tipo e valor de evento sem alocação. |
| 160 · 5 | new | Inicialização do controle de apresentação por sessão. |
| 161 · 153 | dark | Combinar repouso e prazo de despertar por decisão de exibição. |
| 162 · 20 | at | Fixture define instante explícito, sem dormir. |
| 163 · 24 | image | Fixture gera um evento de imagem por número. |
| 164 · 32 | gpu | Fixture gera a confirmação da GPU. |
| 165 · 39 | display | Fixture gera a confirmação da tela com instante. |
| 166 · 43 | drawn | Fixture gera a confirmação de desenho. |
| 167 · 48 | show | Fixture exercita sequência imagem, desenho, GPU e tela. |
| 168 · 57 | opened | Fixture cria sessão aberta e confere tamanho, desenho e envio. |
| 169 · 69 | unseen | Fixture simula tela não visível e confere o acompanhamento. |
| 170 · 83 | fails | Fixture confere falha terminal sem ações extras. |
| 171 · 268 | crowded | Fixture ocupa fila com imagens para observar pressão. |
| 172 · 19 | bits | Fixture serializa bits sem perder precisão por amostra. |
| 173 · 28 | character | Fixture decodifica caracteres hexadecimais por entrada. |
| 174 · 33 | answer | Fixture calcula resposta de geometria, entrada e ações para comparação. |
| 175 · 251 | right | Fixture abre direito de memória conforme descritor solicitado. |
| 176 · 261 | sent | Fixture envia dados e direitos por par de sockets. |
| 177 · 278 | bytes | Fixture concatena representação binária do quadro. |
| 178 · 309 | told | Fixture reduz pacote recebido a resultado verificável. |
| 179 · 91 | decode | Uma resposta de tamanho fixo por aviso. Recusar tipo desconhecido. |
| 180 · 113 | pair | Por canal criar par com limites de leitura e escrita. |
| 181 · 129 | opens_later | Guardar descritor que sinaliza abertura diferida. |
| 182 · 134 | is_open | Consultar estado da abertura antes de admitir pedido. |
| 183 · 148 | launched | Após lançamento, preparar ponta não bloqueante. |
| 184 · 156 | notices | Expor apenas a ponta existente de notificações. |
| 185 · 161 | reply | Uma recepção por leitura. Distinguir mensagem inválida de ausência temporária. |
| 186 · 176 | notify | Serializar e encaminhar um aviso para 188. |
| 187 · 187 | withdraw | Encaminhar retirada por identificador. |
| 188 · 191 | tell | Por notificação, criar linha sob demanda e escrever por inteiro sob trava. |
| 189 · 204 | open_web | Delegar abertura ao canal validado de 208. |
| 190 · 208 | toast | Por mensagem transitória, delegar texto ao canal único. |
| 191 · 212 | hide_toast | Ocultação sem conteúdo pelo tipo reservado. |
| 192 · 217 | close | Solicitar fechamento uma vez pelo canal. |
| 193 · 225 | choose_language | Validar índice e percorrer idiomas antes de abrir seleção. |
| 194 · 243 | share | Limitar conteúdo e enviar partes em ordem antes de confirmar. |
| 195 · 255 | claim_share | Enviar identificador de compartilhamento por solicitação. |
| 196 · 260 | share_files | Por lista de arquivos, validar e transmitir caminhos antes da confirmação. |
| 197 · 278 | view_file | Validar representação do caminho antes de pedir exibição. |
| 198 · 290 | open_installer | Validar representação do caminho antes de pedir instalador. |
| 199 · 296 | send_pieces | Por parte, ajustar limite à fronteira de caractere. Não dividir UTF-8. |
| 200 · 312 | choose_document | Por escolha, codificar separadamente abertura e salvamento. |
| 201 · 321 | ask_permission | Filtrar controles e limitar texto de permissão por pedido. |
| 202 · 339 | choose_account | Conferir contas, sanear descrição e montar uma seleção. |
| 203 · 349 | open_settings | Atalho para ajustes sem destinatário adicional. |
| 204 · 355 | open_settings_for | Montar solicitação de ajustes conforme destinatário. |
| 205 · 369 | request_sheet | Associar estado da folha ao pedido enviado. |
| 206 · 377 | pending | Expor descritor para espera somente com seleção pendente. |
| 207 · 387 | selection | Consumir a resposta segundo o tipo pendente e validar representação. |
| 208 · 424 | request | Uma verificação de tamanho, NUL, folha e abertura antes de enviar. Não sobrepor solicitações. |
| 209 · 459 | notice_line | Serializar textos e botões em uma linha. Custo proporcional aos bytes. |

A fila congelada omite partes do leitor de pacotes (fill, words, word,
long, read, frame, memory, new, surface, layers, inside, layer e panel),
do controle de entrada e encerramento em state/mod.rs e do ciclo
draw_first → drawn → signal → settle em state/presentation.rs.
Esses caminhos precisam de revisão adicional por método. Não supor que
o simples encaixe das posições cobre os módulos atuais. Para a tela,
medir atraso agregado no recebimento e na apresentação, sem registrar
texto de entrada, documentos, pedidos ou botões. Manter as verificações
de prazo na sequência que usa a mesma referência temporal. Provas
pendentes incluem truncamento, estado revogado, relógio de exibição
inválido, entrega fora de ordem e dois pedidos simultâneos.

## Linux 2–109 · adaptadores macOS

As posições da fila linux identificam a origem da revisão. O código
fica em macos. As entradas 2–18 servem a command e describe, 19–34
montam e aplicam a contenção, 35–45 fornecem posse CoreFoundation,
46–74 cobrem eventos, 75–83 posse temporária, 84–100 rede e 101–109
interfaces nativas de armazenamento e digest. Na busca agrupada o grafo
devolveu 317 arestas candidatas, inclusive homônimos. A ausência de
chamada direta no grafo em confinement ou idle_sleep não demonstra
desuso. Os custos são por invocação ou evento, inferidos do código.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 2 · 18 | codesign | Por bundle, chamar assinatura uma vez e decodificar erro só na falha. |
| 3 · 32 | safe_label | Por rótulo, limitar e varrer caracteres antes de usar no nome. |
| 4 · 71 | build | Por instalação, montar conteúdo em área temporária e assinar após ajustar permissões. |
| 5 · 102 | same_launcher | Por candidato, comparar conteúdo limitado após abrir componentes e validar links. Não confiar só no nome. |
| 6 · 149 | bundle_name | Compor nome limitado por pacote e digest antes da publicação. |
| 7 · 157 | installed_icon | Por consulta, conferir arquivo do ícone via metadados sem seguir link. |
| 8 · 167 | identifier | Formar identificador pelo digest, comum à preferência e ao bundle. |
| 9 · 172 | notices_blocked | Consultar preferência nativa por pacote. Não memorizar uma escolha mutável. |
| 10 · 177 | staging | Predicado de staging por entrada. Reusa a validação de arquivos privados. |
| 11 · 181 | markers | Preparar marcadores de identidade por busca. |
| 12 · 189 | ours | Por candidato, conferir marcadores em leitura limitada do plist. |
| 13 · 201 | folder | Abrir diretório sob opções defensivas por operação. |
| 14 · 214 | bundles | Por varredura, filtrar antes de abrir cada candidato. Marcadores sob demanda. |
| 15 · 235 | find | Escolher resultado determinístico entre bundles admitidos. |
| 16 · 246 | remove | Recuperar staging e remover somente árvores conferidas. Serializar por diretório. |
| 17 · 260 | publish | Por publicação, validar pacote e destinos antes de produzir ou trocar bundle. |
| 18 · 10 | write | Por arte, criar arquivo exclusivo e converter no host. Custo de subprocesso fora da execução normal. |
| 19 · 36 | literal | Por caminho, exigir forma absoluta e conferir cada componente. |
| 20 · 59 | new | Uma base de perfil por processo, com regras explícitas. |
| 21 · 75 | rule | Por regra validar caminho e verificar ancestrais admitidos. Conservar deduplicação local. |
| 22 · 100 | read | Delegar permissão de leitura por caminho à regra comum. |
| 23 · 106 | open_entry | Permitir apenas metadados e atributos da entrada indicada. |
| 24 · 114 | transient_entries | Por conjunto temporário, conferir e escapar diretório e nomes antes de construir a regra. |
| 25 · 139 | write | Delegar escrita autorizada por caminho sem alargar prefixos. |
| 26 · 145 | later | Exigir extensão posterior para a subárvore definida. |
| 27 · 154 | deny | Negar entrada literal via regra única. |
| 28 · 159 | deny_prefix | Negar prefixo via regra única. |
| 29 · 165 | prefix | Conceder prefixo somente quando solicitado pelo construtor. |
| 30 · 169 | text | Emprestar representação existente sem cópia. |
| 31 · 176 | apply | Por admissão, conferir perfil e aplicar no host. Já mede a operação nativa. |
| 32 · 211 | offer | Por concessão, validar destino antes de emitir extensão. |
| 33 · 230 | accept | Consumir extensão uma vez e propagar rejeição nativa. |
| 34 · 241 | effective | Após aplicar, exigir recusa esperada no controle de contenção. Não inferir isolamento completo. |
| 35 · 44 | drop | Última posse CF. Liberar exatamente uma vez. |
| 36 · 53 | new | Converter uma string C por aquisição e recusar nulo. |
| 37 · 63 | as_ptr | Emprestar ponteiro enquanto o texto vive. |
| 38 · 70 | preference | Por consulta sincronizar preferência e conferir tipo do valor. |
| 39 · 90 | of | Criar lista a partir do texto admitido e testar nulo. |
| 40 · 108 | as_ptr | Emprestar lista sem reter novamente. |
| 41 · 118 | from_owned | Adotar dicionário recebido somente se o ponteiro for válido. |
| 42 · 124 | get | Por chave, obter valor emprestado e conferir tipo nativo. |
| 43 · 133 | integer | Por inteiro, limitar conversão após leitura tipada. |
| 44 · 142 | boolean | Por booleano, usar o mesmo acesso tipado. |
| 45 · 147 | dictionary | Reter dicionário filho antes de devolver propriedade independente. |
| 46 · 13 | as_fd | Emprestar descritor para espera, sem duplicar. |
| 47 · 19 | new | Por observador, criar fila nativa usando o auxiliar comum. |
| 48 · 37 | next | Um kevent por consulta à mudança de diretório. |
| 49 · 19 | from | Adaptar falha de criação sem apagar código nativo. |
| 50 · 28 | pipe | Resolver a primitiva de pipe uma vez. Adquirir as pontas por pedido. |
| 51 · 60 | status_flags | Consultar flags atuais antes de qualquer atualização. |
| 52 · 94 | read_pipe | Uma leitura por tentativa com contagem real. |
| 53 · 100 | write_pipe | Uma escrita por tentativa com contagem real. |
| 54 · 154 | delay | Converter duração em milissegundos arredondando para cima, sem encurtar prazo. |
| 55 · 163 | request | Montar pollfd por interesse, incluindo fechamento e erro. |
| 56 · 175 | ready | Interpretar apenas os bits solicitados para cada retorno. |
| 57 · 186 | wait_native | Uma chamada poll por conjunto, depois de conferir cardinalidade. |
| 58 · 198 | poll_one | Caminho de descritor único em pilha, compartilhando conversões. |
| 59 · 270 | write_marker | Por notificação, exigir escrita do byte marcador inteiro. |
| 60 · 281 | read_marker | Por consumo, exigir leitura do marcador. |
| 61 · 318 | close_on_exec | Definir fechamento em exec no descritor recebido. |
| 62 · 326 | new_queue | Abrir kqueue e proteger antes de expor a posse. |
| 63 · 361 | new | Construir observador por fila, reutilizando 62. |
| 64 · 365 | change | Por alteração, delegar com descritor emprestado. |
| 65 · 369 | forget | Por retirada, enviar alteração de remoção à mesma fila. |
| 66 · 393 | change_raw | Por registro, construir a mudança nativa e preservar informação opcional. |
| 67 · 414 | wait | Por espera, converter prazo e ler apenas eventos inicializados. |
| 68 · 474 | as_fd | Expor descritor do temporizador durante sua vida. |
| 69 · 506 | read_timer | Uma leitura de evento para obter disparos do temporizador. |
| 70 · 565 | as_fd | Emprestar canal da inscrição enquanto o token existe. |
| 71 · 572 | drop | Ao destruir inscrição, cancelar uma vez. |
| 72 · 581 | watch_clock | Por observação de relógio, registrar a fonte e ligá-la à fila. |
| 73 · 587 | subscribe | Obter canal da notificação e configurar leitura sem bloqueio. |
| 74 · 604 | consume | Por aviso, exigir quatro bytes completos. |
| 75 · 22 | acquire | Adquirir proteção de repouso somente quando solicitada. |
| 76 · 27 | create | Criar asserção com nome nativo e validar retorno antes de assumir posse. |
| 77 · 43 | release | Liberar asserção uma vez e reportar falha. |
| 78 · 59 | drop | No descarte preservar a política de falha fatal se liberação falhar. |
| 79 · 32 | is_socket | Conferir por metadados se o objeto recebido é socket. |
| 80 · 36 | is_receipt | Conferir se o recibo recebido é FIFO. |
| 81 · 40 | keeper | Inicializar uma única fila e thread de retenção. Reutilizar entre remessas. |
| 82 · 65 | release_delivered | Por lote entregue, remover retenções sob trava e soltar recursos depois. |
| 83 · 90 | keep | Por transferência, clonar posse e registrar recibo antes de publicar. |
| 84 · 17 | check | Converter retorno negativo em último erro da operação. |
| 85 · 24 | with_address | Por endereço, preparar IPv4 ou IPv6 na pilha preservando escopo e porta. |
| 86 · 65 | read_address | Por resposta, conferir representação e ler sem presumir alinhamento. |
| 87 · 95 | unplugged | Consultar condição de ausência de rede no caminho configurado. |
| 88 · 101 | connect | Por conexão, conferir estado, adquirir socket e ajustar flags antes de conectar. |
| 89 · 135 | pair | Criar par de extremos não bloqueantes e configurar ambos simetricamente. |
| 90 · 205 | resolve | Por consulta, preparar parâmetros e percorrer respostas. Não manter cache próprio de nomes. |
| 91 · 276 | take_error | Consultar erro pendente do socket por decisão de conexão. |
| 92 · 292 | name | Consultar endereço local ou remoto por pedido. |
| 93 · 307 | receive | Uma tentativa de recepção, propagando tamanho e erro. |
| 94 · 321 | send | Uma tentativa de envio, preservando escrita parcial. |
| 95 · 327 | available | Consultar bytes disponíveis no instante da chamada. |
| 96 · 335 | shutdown | Solicitar encerramento da direção informada. |
| 97 · 411 | watch | Abrir fonte de alteração de rota com fechamento em exec e sem bloqueio. |
| 98 · 425 | news | Ler aviso e filtrar tipo antes de disparar trabalho de rede. |
| 99 · 443 | is_route_change | Decisão constante por tipo de evento de rota. |
| 100 · 487 | as_fd | Expor socket emprestado para espera. |
| 101 · 26 | create | Criar proprietário por chamada nativa e aceitar apenas comprimento válido. |
| 102 · 38 | seal | Por selagem, conferir tamanho e verificar resultado antes de devolver. |
| 103 · 59 | verify | Por verificação, exigir resultado afirmativo do contrato nativo. |
| 104 · 96 | acquire | Por sessão, validar entradas e obter referência nativa não nula. |
| 105 · 124 | drop | Soltar referência nativa ao terminar a posse. |
| 106 · 156 | seal_message | Por mensagem, conferir capacidade e comprimento da saída. Não registrar material. |
| 107 · 192 | open_message | Por mensagem, conferir tamanho mínimo e resultado da abertura. |
| 108 · 11 | md5 | Adaptar comprimento ao contrato legado por digest solicitado. |
| 109 · 22 | sha1 | Adaptar comprimento ao segundo contrato legado sem compartilhar estado. |

Respeitar a separação entre autorização do Core, aplicação do perfil e
mecanismos do host. O proprietário CF privado de 35 não expõe uma
construção de números ou um vetor que substitua o protocolo do hub.
O código do hub continua local. Não executar chamadas concorrentes de
publicação na mesma árvore nem expor conteúdo das concessões, chaves,
endereços ou texto de perfis em logs. Para eventual medição separar
assinatura, espera de eventos e conexão. Os controles aplicáveis são
nomes recusados, links, perfil rejeitado, descritor fechado, entrega
interrompida e comprimentos inválidos. Não executados nesta leitura.

## Linux 110–193 · memória

Os chamadores encontrados incluem publicação e carga em memória,
pixels → shared_memory, Held → lock, consultas de residência e orçamento
sob pressão. As posições 110–125 pertencem aos mapas anônimos e cópia,
126–131 a diagnóstico, 132–157 a arquivos, 158–163 a JIT e proteção,
164–168 ao benchmark. Regiões, reservas, residência e pressão seguem
até 193. Custos inferidos, sem benchmark. Não compartilhar mutações
de regiões nem deslocar semântica de memória convidada ao macOS.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 110 · 11 | native | Converter proteção por mapeamento. Manter política W^X comum. |
| 111 · 22 | check | Por intervalo conferir alinhamento e soma antes da operação. |
| 112 · 39 | map | Selecionar colocação fixa ou livre sem repetir validação nativa. |
| 113 · 49 | hint | Delegar sugestão de endereço ao mesmo caminho. |
| 114 · 54 | map_with_placement | Por mapa, conferir retorno do host. Não assumir que dica é obrigação. |
| 115 · 89 | grow | Por expansão, calcular cauda, reservar e proteger. Reverter em falha. |
| 116 · 145 | protect | Aplicar proteção somente a intervalo conferido. |
| 117 · 158 | unmap | Desmapear após validar limites e propagar erro nativo. |
| 118 · 173 | move_pages | Verificar intervalos antes de remapear e liberar origem. |
| 119 · 204 | install_rx | Por publicação RX, conferir regiões, proteção efetiva e resultado no destino. Não remover a verificação posterior. |
| 120 · 240 | remap | Encapsular uma operação de remapeamento Mach. |
| 121 · 275 | is_free | Consultar regiões antes de afirmar disponibilidade. |
| 122 · 320 | darwin | Uma conversão por conselho de memória. |
| 123 · 331 | advise | Passar conselho ao host preservando erro. |
| 124 · 8 | read | Por leitura, copiar pelo Mach com destino limitado. Instrumentar só no modo existente. |
| 125 · 27 | write | Por escrita, conferir tamanho nativo e observar pelo mesmo mecanismo. |
| 126 · 16 | enter | Instalar escopo de observação local à thread. |
| 127 · 21 | drop | Na saída repor escopo anterior, inclusive ao aninhar. |
| 128 · 43 | new | Criar observação quando solicitada. |
| 129 · 60 | drop | Na saída acumular duração e contagem no observador. |
| 130 · 68 | observe | Por operação observada, atualizar contadores e iniciar relógio somente quando habilitado. |
| 131 · 85 | report | Reduzir contadores por relatório, fora do caminho de cópia. |
| 132 · 12 | lock_exclusive | Por exclusividade, pedir trava não bloqueante ao auxiliar comum. |
| 133 · 16 | lock_shared | Por compartilhamento, mudar somente o tipo de trava. |
| 134 · 22 | try_lock | Executar flock e conservar erro para o chamador. |
| 135 · 44 | acquire | Por posse de volume, manter cópia do arquivo durante a trava. |
| 136 · 52 | inode | Por inode adquirir trava da região correspondente. |
| 137 · 59 | lock_byte | Aplicar comando de trava na faixa prevista, propagando conflito. |
| 138 · 76 | drop | Ao terminar a posse, liberar conforme volume ou inode. |
| 139 · 90 | unlock | Liberar a trava do descritor ainda válido. |
| 140 · 99 | sync_shared | Sincronizar faixa compartilhada apenas na barreira pedida. |
| 141 · 110 | map | Validar alinhamento, faixa e proteção por mapa de arquivo. |
| 142 · 173 | deref | Emprestar fatia pelo tempo do mapeamento sem copiar. |
| 143 · 181 | drop | Na última posse desfazer o mapa uma vez. |
| 144 · 191 | metadata | Consultar arquivo associado quando for necessário revalidar. |
| 145 · 198 | new | Arredondar com aritmética conferida e mapear uma vez em leitura. |
| 146 · 229 | shared_memory | Criar memória nomeada temporariamente, separar leitor e retirar nome. Não compartilhar nomes entre operações. |
| 147 · 275 | readonly_shm | Verificar modo de leitura pela rotina comum. |
| 148 · 279 | writable_shm | Verificar permissão de escrita pelo mesmo auxiliar. |
| 149 · 302 | temporary_directory | Reutilizar diretório já resolvido no processo, sem memorizar falha transitória. |
| 150 · 311 | resolve_temporary_directory | Resolver e canonizar diretório pela API do host no primeiro sucesso. |
| 151 · 329 | anonymous | Criar conteúdo vazio privado e ajustar tamanho pedido. |
| 152 · 540 | new | Conferir capacidade e modo antes de criar vista dos pixels. |
| 153 · 564 | source | Preparar origem de leitura via 152. |
| 154 · 569 | canvas | Preparar destino gravável via 152. |
| 155 · 574 | read | Por cópia conferir soma e comprimento antes de acessar bytes. |
| 156 · 587 | pixels | Emprestar pixels mutáveis apenas pelo tempo da vista exclusiva. |
| 157 · 596 | drop | Desfazer vista ao fim da posse. |
| 158 · 75 | map | Criar mapa de publicação sob contrato JIT e verificar retorno. |
| 159 · 106 | drop | Na saída desfazer mapa. Preservar política fatal para falha de limpeza. |
| 160 · 141 | write | Por publicação usar janela de escrita via callback nativo. |
| 161 · 165 | copy_into_jit | Consumir contexto da cópia uma vez na thread responsável. |
| 162 · 41 | fmt | Formatar proteção somente no diagnóstico solicitado. |
| 163 · 92 | fmt | Formatar proteção efetiva em diagnóstico sem alterar o mapa. |
| 164 · 22 | cpu_time | Benchmark consulta tempo de CPU por amostra. |
| 165 · 33 | code_image | Benchmark lê imagem selecionada antes das iterações. |
| 166 · 41 | call | Benchmark executa artefato próprio mantendo resultado observável. |
| 167 · 59 | emit | Emitir linha de resultado do benchmark fora do trecho medido. |
| 168 · 74 | benchmark | Benchmark separa preparação, publicação e uso. Não executar nesta fase. |
| 169 · 7 | query | Materializar regiões só para consumidores que pedem coleção. |
| 170 · 14 | visit | Por intervalo visitar regiões em ordem, liberar direitos e emitir interseções. |
| 171 · 89 | published_jit | Quando habilitado conferir a região nativa publicada. |
| 172 · 120 | published_jit | Na variante sem esse recurso retornar falso. Não contar duas execuções. |
| 173 · 34 | new | Iniciar reserva sem sugestão pelo mesmo construtor. |
| 174 · 38 | with_hint | Conferir tamanho e reservar no host, aceitando dica conforme contrato. |
| 175 · 70 | base | Ler base já armazenada. |
| 176 · 74 | len | Ler extensão já armazenada. |
| 177 · 84 | load | Por carga verificar sobreposição e proteção final antes de registrar intervalo. |
| 178 · 156 | write | Por escrita validar limites e exclusões antes de copiar. |
| 179 · 179 | make_read_only | Por transição conferir intervalo e dividir registros após sucesso da proteção. |
| 180 · 206 | make_executable | Por transição conferir faixa e invalidar cache de instruções quando aplicável. |
| 181 · 303 | invalid | Criar erro descritivo no caminho inválido. |
| 182 · 15 | count | Consultar residência por lotes de páginas e limitar última faixa. |
| 183 · 47 | current | Obter medida corrente pela interface de sistema. |
| 184 · 82 | current | Obter estatística Mach e soltar direito do host por consulta. |
| 185 · 118 | from_statistics | Validar versão e converter contadores em bytes sem estouro. |
| 186 · 167 | physical_memory | Consultar capacidade física pelas unidades do adaptador comum. |
| 187 · 172 | swap_usage | Obter estrutura de swap por consulta do sistema. |
| 188 · 186 | pressure_changed | Por sinal de pressão escrever marcador mínimo. |
| 189 · 194 | release_writer | No fim da fonte liberar escritor uma única vez. |
| 190 · 200 | new | Por observador criar pipe e fonte de despacho. Preservar contexto até cancelamento. |
| 191 · 228 | drain | Consumir marcadores acumulados antes de retornar à espera. |
| 192 · 234 | as_fd | Emprestar descritor ao consumidor da fila. |
| 193 · 240 | drop | Cancelar e liberar fonte, mantendo limpeza do contexto no callback. |

A observação de 126–131 é o destino existente para contagem e duração
de chamadas Mach. Uma eventual comparação deve separar páginas, bytes
e número de regiões. Não somar o custo de emissão por amostra ao da
publicação. Controles pendentes incluem desalinhamento, soma inválida,
sobreposição, proteção incompatível, indisponibilidade de mapa e
cancelamento da fonte. Nenhuma transição W^X foi modificada.
