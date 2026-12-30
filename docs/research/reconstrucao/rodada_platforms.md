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

## Linux 194–270 · transporte, energia e processos

A consulta conjunta de memória, canais e processos retornou 674 arestas
candidatas antes de eliminar homônimos. Entre os consumidores, charging
e power_mode leem a fonte, prepare_art_descriptors usa limits e
session_broker depende de watch. Comparar o coletor Child com o de
SpawnedProc (display 20–28). Ambos usam o mesmo WaitChild e o mesmo
prazo sem transferir a posse do PID. Frequências inferidas.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 194 · 64 | pair | Por par, preparar dois extremos e compartilhar o estado de exportação. |
| 195 · 79 | local | Consultar atomicamente se o canal permanece privado. |
| 196 · 85 | export_channel | Clonar o descritor e disputar a transição de exportação antes de entregá-lo. |
| 197 · 95 | shutdown | Encerrar na direção pedida pelo consumidor. |
| 198 · 99 | buffer | Consultar tamanho já contabilizado na direção solicitada. |
| 199 · 103 | set_buffer | Por atualização, limitar capacidade e sincronizar configuração antes de publicar valor. |
| 200 · 122 | buffer_setting | Escolher contador de envio ou recepção sem duplicar política. |
| 201 · 130 | send | Enviar sem direitos pela mesma rotina de registros. |
| 202 · 134 | send_files | Por pacote com direitos, delegar envio mantendo a associação. |
| 203 · 141 | try_send_record | Solicitar tentativa atômica sem separar cabeçalho e carga. |
| 204 · 145 | send_record | Conferir limite, estado de exportação e direitos por registro antes da transmissão. |
| 205 · 227 | receive | Selecionar recepção de um registro preservando limites entre pacotes. |
| 206 · 274 | as_fd | Emprestar descritor para espera enquanto o canal viver. |
| 207 · 54 | read | Por consulta acessar propriedades IOKit e tratar ausência de bateria. |
| 208 · 80 | mains | Representar alimentação externa quando aplicável sem inventar bateria. |
| 209 · 87 | from_properties | Interpretar propriedades tipadas e conferir capacidade declarada. |
| 210 · 129 | percent | Por leitura converter razão em porcentagem com multiplicação e divisão conferidas. |
| 211 · 136 | watch_power | Uma assinatura de mudança de energia por observador. |
| 212 · 141 | live_mode | Por consulta executar pmset e interpretar linhas. Candidato a medir por evento antes de guardar estado possivelmente obsoleto. |
| 213 · 5 | ensure_descriptor_capacity | Por preparação, consultar limites e ajustar capacidade respeitando teto herdado. |
| 214 · 47 | limit_memory | Por filho limitado, preparar atributos e ponteiros de lançamento. Não duplicar no Core a ABI Darwin. |
| 215 · 58 | drop | Destruir atributos ao fim da posse, inclusive em erro. |
| 216 · 23 | signal_exit | Por término, distinguir sinal e indicação de despejo. |
| 217 · 28 | signal_name | Converter código em nome somente para diagnóstico. |
| 218 · 43 | pid | Obter PID corrente por solicitação do chamador. |
| 219 · 48 | process_nice | Consultar prioridade distinguindo valor negativo válido de falha. |
| 220 · 66 | thread_cpu | Ler estatística de CPU da thread na unidade nativa. |
| 221 · 96 | thread_key | Obter identidade pthread da thread atual. |
| 222 · 103 | signal_thread | Encaminhar um sinal para a thread indicada, usando o código da própria chamada. |
| 223 · 113 | is_initial_thread | Consultar se a thread é inicial antes de operações restritas. |
| 224 · 120 | supervisor_gone | Observar alteração de pai no controle de vida do supervisor. |
| 225 · 125 | exit_worker | Encerrar trabalhador sem executar limpeza global do processo. |
| 226 · 140 | utc_offset | Por consulta converter hora corrente usando estado local do sistema. |
| 227 · 188 | arguments | Emprestar argumentos e ambiente nativos enquanto permanecerem válidos. |
| 228 · 200 | entropy | Preencher a saída em blocos aceitos pelo host. Não registrar bytes. |
| 229 · 211 | mach_scale | Obter escala do relógio Mach e tratar indisponibilidade. |
| 230 · 221 | absolute_to_nanos | Por conversão aplicar escala com verificação de representação. |
| 231 · 237 | clock_time | Consultar relógio escolhido, inicializando saída somente no sucesso. |
| 232 · 259 | clock_ns | Encaminhar leitura à conversão conferida de nanossegundos. |
| 233 · 264 | checked_clock_ns | Validar fração e conferir produto e soma antes de retornar. |
| 234 · 306 | scheduling | Por consulta obter parâmetros da thread atual. |
| 235 · 332 | sleep_relative | Preservar intervalo restante ao interromper espera relativa. |
| 236 · 353 | thread_precedence | Aplicar precedência e consultar valor observado, sem presumir suporte. |
| 237 · 392 | ready_to_fork | Preparar subsistema nativo de notificações antes da criação de filho. |
| 238 · 407 | sealed | Montar comando com preparação anterior ao exec e controle de descritores. |
| 239 · 456 | adopt_broker_fds | Conferir conjunto e posse de descritores do broker antes da adoção. |
| 240 · 491 | inherit_adapter_endpoint | Por adaptador, indicar o endpoint explicitamente herdado. |
| 241 · 500 | inherit_private_fd | Permitir herança apenas do descritor selecionado no filho. |
| 242 · 533 | ending | Aguardar até o prazo observando término e uso antes da coleta. Medir separadamente das esperas normais. |
| 243 · 584 | child_usage | Conferir estado do filho antes de obter uso por PID. |
| 244 · 598 | current_usage | Consultar uso próprio pelo mesmo caminho de contabilização. |
| 245 · 603 | rusage_for | Uma consulta nativa de recursos por processo. |
| 246 · 631 | rusage_with_energy | Tentar variante com energia quando disponível. |
| 247 · 644 | usage_for | Combinar escala e estatísticas, recorrendo à variante suportada conforme necessário. |
| 248 · 18 | same_instance | Comparar PID e instante inicial, evitando confundir reutilização de PID. |
| 249 · 25 | children | Por enumeração dimensionar lista e repetir se houver mais processos. |
| 250 · 61 | fd_count_from_bytes | Aceitar contagem apenas quando a resposta contém registros inteiros inequívocos. |
| 251 · 71 | fd_count | Reservar espaço conferido antes de consultar descritores por processo. |
| 252 · 97 | process | Por processo conferir instância e consolidar medições disponíveis. |
| 253 · 195 | shared_bytes | Por amostra percorrer objetos com teto temporal de dois segundos. Não contar vistas como objetos independentes. |
| 254 · 247 | shared_pages | Por grupo de mapeamentos reduzir páginas sem somar sobreposição. |
| 255 · 9 | terminate_child | Antes de enviar sinal consultar término e tratar desaparecimento do filho. |
| 256 · 88 | id | Adaptar acesso ao PID sem consulta adicional ao sistema. |
| 257 · 91 | try_wait | Delegar consulta sem bloqueio ao Child dono. |
| 258 · 94 | wait | Delegar coleta bloqueante ao Child dono. |
| 259 · 155 | wait_for_exit | Por espera com prazo, usar observador comum e retorno do chamador. |
| 260 · 185 | terminate_observed | Por encerramento, distinguir saída já observada, prazo zero e escalonamento. |
| 261 · 212 | watch_and_wait | Uma fila por espera. Verificar filho nos limites de tempo e observar eventos antes da coleta. |
| 262 · 47 | of_peer | Consultar identidade do par pelo socket e conferir tamanho do token. |
| 263 · 69 | pid | Ler PID contido no token já adquirido. |
| 264 · 73 | to_bytes | Por transmissão, serializar campos na ordem nativa prevista. |
| 265 · 81 | from_bytes | Por recepção, reconstruir campos de comprimento fixo. |
| 266 · 89 | kill | Direcionar sinal pela identidade auditada, sem reduzir autorização ao PID. |
| 267 · 98 | is_alive | Consultar a instância pelo token, conservando distinção de processo encerrado. |
| 268 · 107 | usage | Por leitura de recursos, conferir se a identidade segue válida. |
| 269 · 6 | root | No modo de desenvolvimento, usar raiz definida na compilação. |
| 270 · 11 | root | Na variante instalada, resolver raiz a partir do executável uma vez por processo. |

Manter ordenação de direitos por registro e de sinais por filho. No
piloto de desempenho, separar criação, tempo bloqueado, leitura de
estatísticas e custo de subprocesso em 212. Sem log por pacote, chave
ou amostra do relógio. A decisão de frequência de atualização cabe ao
consumidor do Core após observação. Verificar em lote exportação
concorrente, registros incompletos, ausência de bateria, término durante
registro de eventos, prazo zero e identidade que deixou de existir.

## Linux 271–337 · sessão, sinais, medição e consulta

A sessão usa os canais de controle e encontro em 271–291. As operações
de 292–316 atendem entrega e restauração de sinais. A medição e consultas
ao sistema ocupam 317–325 e o adaptador SQLite 326–337. Consumidores do
grafo incluem describe, dispatch, attend, deliver e os usuários de
stages. Acesso em sinais e transições de thread exige conservar a
separação entre representação do host e operações do convidado.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 271 · 29 | byte | Codificar pedido de exibir ou fechar em um byte. |
| 272 · 54 | noted | Na entrega do sinal preservar somente a indicação necessária. Não alocar nem imprimir. |
| 273 · 106 | force | Restaurar ação anterior antes de repassar sinal selecionado. |
| 274 · 134 | drop | Na destruição restaurar ações em ordem inversa e sinalizar falha. |
| 275 · 153 | checked | Conferir tipo FIFO, usuário e modo por abertura. |
| 276 · 167 | open | Abrir canal de primeiro plano pelo construtor comum. |
| 277 · 171 | open_background | Selecionar nome de segundo plano no mesmo construtor. |
| 278 · 211 | request | Por evento de fila distinguir pedido, interrupção e término. |
| 279 · 275 | as_fd | Expor descritor da fila durante a sessão. |
| 280 · 281 | drop | Remover nome da sessão ao destruir o responsável. |
| 281 · 287 | listening | Sondar presença do canal de primeiro plano. |
| 282 · 292 | serving | Sondar presença do canal de fundo. |
| 283 · 296 | connect | Abrir e conferir FIFO, distinguindo serviço ausente de erro. |
| 284 · 307 | ask | Solicitar ação pelo mesmo escritor de controle. |
| 285 · 312 | end_background | Usar o canal de fundo para encerramento. |
| 286 · 316 | write | Por pedido conectar e transmitir byte inteiro. |
| 287 · 26 | place | Derivar nome de encontro a partir de dispositivo e inode no diretório temporário. |
| 288 · 38 | checked | Por par conferir usuário real e configurar prazos antes de usar o canal. |
| 289 · 57 | open | Por servidor preparar endereço, permissões e escuta sem bloqueio. |
| 290 · 102 | drop | Remover nome do socket no fim da posse. |
| 291 · 108 | connect | Por cliente, distinguir ausência e validar par após conexão. |
| 292 · 13 | from_raw | Por entrega emprestar contexto e informação nativa com vida limitada. |
| 293 · 25 | signal_code | Ler código do sinal recebido. |
| 294 · 28 | mask | Copiar máscara original para o consumidor. |
| 295 · 31 | set_mask | Atualizar máscara do contexto a ser retomado. |
| 296 · 34 | sp | Ler ponteiro de pilha sem chamada adicional. |
| 297 · 37 | pc | Ler contador de programa salvo. |
| 298 · 40 | pstate | Observar indicadores do processador no quadro salvo. |
| 299 · 43 | fault_address | Ler endereço da falha do contexto. |
| 300 · 47 | read_gpr | Copiar apenas o conjunto de registros gerais do contrato. |
| 301 · 51 | frame_pointer | Expor ponteiro do quadro salvo. |
| 302 · 54 | link_register | Expor registrador de retorno salvo. |
| 303 · 59 | restore_gpr | Repor conjunto geral com tamanho fixo. |
| 304 · 66 | resume | Aplicar campos de retomada em conjunto antes de devolver controle. |
| 305 · 74 | vectors | Emprestar vetor SIMD enquanto o contexto estiver vivo. |
| 306 · 77 | fpsr | Ler estado de ponto flutuante. |
| 307 · 80 | fpcr | Ler controle de ponto flutuante. |
| 308 · 83 | restore_fp | Repor registradores e estado de ponto flutuante juntos. |
| 309 · 10 | current | Consultar pilha alternativa da thread corrente. |
| 310 · 24 | install | Instalar intervalo de pilha pelo contrato nativo. |
| 311 · 49 | restore | Restaurar estado capturado depois do uso. |
| 312 · 59 | on_stack | Conferir se a thread está na pilha alternativa. |
| 313 · 67 | action | Por sinal instalar ação e propagar erro. |
| 314 · 88 | set_mask | Modificar máscara da thread usando o retorno pthread. |
| 315 · 98 | default_delivery | Restituir ação padrão e reenviar sinal quando solicitado. |
| 316 · 107 | wait | Aguardar sinal do conjunto sem sondagem. |
| 317 · 204 | settled | Delegar trabalho estabilizado à medição já selecionada. |
| 318 · 216 | carry | Por padrão o destino não cria contexto transportável. |
| 319 · 232 | thread_identity | Consultar identidade nativa quando a telemetria requer atribuição. |
| 320 · 376 | link | Por transição capturar portador somente com telemetria ativa. |
| 321 · 391 | run | No destino instalar escopo carregado ou executar trabalho direto. |
| 322 · 20 | bytes | Por chave consultar sysctl com tamanho fixo e conferir resposta. |
| 323 · 46 | physical_bytes | Ler memória física pela representação nativa, retendo apenas sucesso estável. |
| 324 · 54 | boot_session | Obter e validar identidade de boot, estável no processo. |
| 325 · 60 | decode_boot | Conferir separadores, NUL e dígitos antes da conversão. |
| 326 · 127 | authorize | Verificar ação SQLite no autorizador, antes de permitir a operação. |
| 327 · 148 | spend | Por callback de progresso decrementar orçamento sem estouro. |
| 328 · 158 | drop | Fechar conexão ao fim da posse. |
| 329 · 165 | open | Por operação abrir conexão própria e tratar erro de criação. |
| 330 · 179 | failure | Copiar diagnóstico nativo enquanto a conexão é válida. |
| 331 · 185 | prepare | Por comando validar texto e rejeitar conteúdo residual após preparação. |
| 332 · 208 | drop | Finalizar instrução antes de fechar a conexão. |
| 333 · 215 | bind | Por argumento vincular tipo e comprimento conferidos. |
| 334 · 238 | step | Por passo distinguir linha, fim e erro. |
| 335 · 247 | column | Por célula converter valor enquanto a linha está ativa. |
| 336 · 269 | plain | Validar identificador simples antes de montar tabela. |
| 337 · 278 | select | Por seleção validar esquema, preencher linhas, aplicar autorização e orçamento antes de consumir a resposta. |

Sem log, alocação nova ou relógio adicional no tratador de sinais.
Atribuir o custo de seleção separadamente à materialização das linhas
e à consulta, sem registrar valores ou texto. Os sinais de uma sessão
e a restauração de seus callbacks não são operações intercambiáveis.
Testes a preservar incluem sessão ausente, FIFO de outro tipo, retorno
de sinal com todos os registradores, transporte de escopo desabilitado,
entrada de boot inválida e consulta acima do orçamento.

## Linux 338–424 · ponteiro de thread

O grafo liga adaptação e biblioteca a publish_fixed_code e art_file_relro,
estratégia às execuções e x18 a add_linux_gates. Encoding concentra os
formatos usados pelas estratégias. A unidade de custo relevante é o ponto
de adaptação por imagem e, separadamente, o acesso na thread. Construção
não equivale a execução. Não registrar cada instrução, ponteiro ou acesso.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 338 · 14 | stub | Por ponto adaptado montar bloco local e dados auxiliares sob limites. |
| 339 · 45 | encode | Delegar codificação ao caminho com endereço explícito. |
| 340 · 57 | encode_at | Por imagem conferir faixa e preparar saída e dados de adaptação em ordem. |
| 341 · 15 | new | Inicializar armazenamento fixo por sequência. |
| 342 · 22 | push | Anexar uma palavra ao bloco local. |
| 343 · 27 | extend | Anexar sequência limitada pelo mesmo escritor. |
| 344 · 31 | bytes | Emitir somente palavras válidas na ordem de bytes prevista. |
| 345 · 38 | deref | Emprestar prefixo inicializado para leitura. |
| 346 · 44 | deref_mut | Emprestar prefixo inicializado para ajuste exclusivo. |
| 347 · 55 | branch | Por desvio exigir deslocamento representável. |
| 348 · 64 | ldr_literal | Por referência literal conferir alcance. |
| 349 · 72 | pair | Compartilhar validação de operandos de pares. |
| 350 · 78 | stp_pre | Selecionar forma de gravação com atualização anterior. |
| 351 · 83 | stp | Selecionar forma de gravação em par. |
| 352 · 88 | ldp | Selecionar forma de leitura em par. |
| 353 · 93 | ldp_post | Selecionar forma de leitura com atualização posterior. |
| 354 · 97 | unsigned | Validar representação do deslocamento sem sinal. |
| 355 · 105 | ldr | Delegar a leitura simples ao formato comum. |
| 356 · 110 | str | Delegar gravação simples ao formato comum. |
| 357 · 116 | push | Emitir uma operação de salvamento por registro solicitado. |
| 358 · 122 | pop | Emitir operação de restauração correspondente. |
| 359 · 126 | blr | Codificar chamada indireta por referência de registrador. |
| 360 · 130 | mrs_nzcv | Salvar indicadores quando o contrato exige preservação. |
| 361 · 134 | msr_nzcv | Repor indicadores salvos antes de retomar. |
| 362 · 140 | movz | Representar constante imediata em uma palavra. |
| 363 · 146 | cbz | Reutilizar verificação de alcance para desvio condicional. |
| 364 · 153 | mov | Mover valor entre registradores sem memória intermediária. |
| 365 · 36 | admit_package_code | Instalar inventário admitido uma vez. Segunda tentativa deve falhar. |
| 366 · 42 | admit_neighbor_code | Registrar vizinho admitido sob trava, conferindo duplicação e limite. |
| 367 · 55 | late_code | Consultar código tardio apenas no conjunto admitido. |
| 368 · 61 | in_admitted | Pesquisar inventário principal e depois vizinhos sob leitura. |
| 369 · 70 | art_image | Por imagem buscar registro correspondente na tabela incorporada. |
| 370 · 84 | art_relro | Derivar região RELRO apenas de imagem reconhecida. |
| 371 · 92 | executable_segment | Conferir origem admitida antes de buscar segmento. |
| 372 · 117 | package_segment | Por segmento cruzar alinhamento e faixa com inventário do pacote. |
| 373 · 133 | within_inventory | Predicado de limite comum às inspeções. |
| 374 · 137 | of_length | Filtrar entrada pelo comprimento observado. |
| 375 · 153 | inspect_fixed_code | Antes da leitura integral conferir tamanho, inventário e correspondência. |
| 376 · 182 | package_non_executable_image | Distinguir imagem admitida sem segmento executável. |
| 377 · 186 | fixed_code | Conferir limites e conteúdo da imagem fixa antes da cópia. |
| 378 · 227 | package_image | Consultar presença de segmentos da imagem no inventário. |
| 379 · 232 | foreign_system_call | Por faixa classificar chamadas externas pelo contrato de instrução. |
| 380 · 242 | sealed_code | Por imagem validar lacunas e faixas esperadas antes da admissão. |
| 381 · 274 | any_system_call | Verificar alinhamento e presença de chamadas na faixa delimitada. |
| 382 · 286 | publish_fixed_code | Por publicação conferir custos de expansão e resultado de memória. Não fundir com admissão. |
| 383 · 377 | x18_sites | Vincular pontos x18 apenas a imagens identificadas. |
| 384 · 42 | cell | Obter célula da thread atual no adaptador nativo. |
| 385 · 67 | prepare | Delegar estratégia padrão ao preparador comum. |
| 386 · 71 | prepare_with | Usar estratégia selecionada no mesmo caminho de adaptação. |
| 387 · 76 | adapt | Por imagem validar limites antes de resolver e codificar. |
| 388 · 89 | prepare_dalvikvm | Preparar imagem de execução com as verificações adicionais exigidas. |
| 389 · 99 | current_cell | Expor célula atual sem compartilhar estado entre threads. |
| 390 · 105 | drop | Ao sair do escopo, repor valor anterior da célula. |
| 391 · 113 | enter_guest_thread | Instalar valor apenas durante a entrada da thread convidada. |
| 392 · 126 | in_session | Por sessão aninhada guardar contexto e restaurá-lo mesmo ao sair por erro. |
| 393 · 137 | add_linux_gates | Validar origem dos pontos antes de adaptar chamadas do convidado. |
| 394 · 147 | add_svc | Examinar somente a faixa declarada em ordem, preservando verificações por ponto. |
| 395 · 53 | name | Obter nome estático da estratégia. |
| 396 · 66 | from_name | Resolver nome somente entre variantes disponíveis. |
| 397 · 93 | resolve | Por preparação obter descrição nativa conferida. |
| 398 · 117 | pool | Formar dados compartilhados da estratégia por imagem. |
| 399 · 130 | site | Escolher adaptação do ponto segundo a estratégia resolvida. |
| 400 · 143 | slot | Selecionar armazenamento temporário conforme registro envolvido. |
| 401 · 155 | tlv_stub | Conservar registradores e indicadores com bloco limitado por acesso. |
| 402 · 16 | function | Fixture cria vista da função no intervalo da página própria. |
| 403 · 26 | publish | Fixture publica código próprio e confere resultado antes de chamar. |
| 404 · 48 | set_cell | Fixture configura valor local antes do caso. |
| 405 · 53 | get_cell | Fixture lê valor local para comparar preservação. |
| 406 · 34 | key | Inicializar chave pthread uma vez e conservar status de criação. |
| 407 · 50 | couple | Por thread vincular célula apenas quando a chave existir. |
| 408 · 75 | resolve | Por variante conferir disponibilidade da representação nativa. |
| 409 · 119 | pool | Produzir constantes específicas por variante. |
| 410 · 131 | site | Selecionar implementação do ponto sem duplicar seleção na chamada. |
| 411 · 151 | pthread_slot | Selecionar posição de preservação por registro. |
| 412 · 162 | pthread_stub | Gerar sequência pthread para o ponto autorizado. |
| 413 · 197 | tsd_stub | Gerar sequência de acesso local conforme estratégia disponível. |
| 414 · 261 | measure_component | Benchmark separar custo de quadro, acesso e adaptação em sessão. |
| 415 · 10 | publish | Por janela de prova publicar imagem e conferir regiões e proteção. |
| 416 · 39 | entry | Obter entrada a partir da reserva ainda viva. |
| 417 · 45 | measure_window | Delegar medição à variante configurável. |
| 418 · 49 | measure_window_with | Por ensaio preparar, chamar em sessão e liberar ao fim. |
| 419 · 62 | measure_window_threads | Em ensaio paralelo compartilhar imagem, separar sessões e reunir threads antes da liberação. |
| 420 · 12 | aether_x18_cell | Retornar célula x18 local da thread. |
| 421 · 16 | reset | Restabelecer estado inicial local no limite da sessão. |
| 422 · 20 | read | Ler valor da thread atual. |
| 423 · 24 | write | Escrever valor somente na thread atual. |
| 424 · 40 | patch | Por imagem conferir posição, bytes e alcance antes de alterar posição autorizada. |

As variantes de ensaio não substituem a estratégia selecionada. Uma
comparação útil mede preparação por imagem, custo de acesso, sessão
aninhada, preservação de registradores e escalabilidade por thread.
Conservar verificações de autorização, limites, W^X e divergências de
imagem. Os consumidores de inventário e do adaptador de memória
continuam explícitos. Não generalizar o formato ARM64 como serviço
do Core. Nenhuma prova de execução foi iniciada.

## Linux 425–480 · políticas de thread, eventos e canais

Os consumidores incluem policy, news, transfer, reply, window_opening,
futex e notify_global. A consulta conjunta de sinais, instrumentação,
SQL, thread, diretórios, canais e tela devolveu 727 arestas antes de
filtrar homônimos. O custo de 425–444 depende da frequência de mudança,
não do número de instruções executadas pela thread. O de 453–473
depende de registros, bytes e direitos enviados.

| Fila · linha na base | Método | Frequência, custo e decisão |
| --- | --- | --- |
| 425 · 38 | native | Traduzir classe de disco para política nativa. |
| 426 · 54 | native | Converter nível pedido na representação de prioridade. |
| 427 · 113 | change | Confirmar estado antes de solicitar alteração de QoS. |
| 428 · 125 | require_independent_default | Exigir estado inicial independente antes de alterar classe. |
| 429 · 129 | confirm | Ler valor efetivo na própria thread e comparar com o esperado. |
| 430 · 141 | revoke | Confirmar posse antes de revogar solicitação. |
| 431 · 146 | requested | Gerar a representação do estado esperado conforme classe. |
| 432 · 157 | default_qos | Capturar estado corrente para comparar com o padrão. |
| 433 · 169 | request_qos | Por alteração requisitar e observar a política na mesma thread. |
| 434 · 194 | mach | Adaptar status Mach ao contrato de erro. |
| 435 · 202 | io_result | Converter resultado de política de E/S preservando falha nativa. |
| 436 · 214 | snapshot | Por leitura combinar precedência, classe e política de disco observáveis. |
| 437 · 253 | apply | Aplicar campos solicitados e conferir observação antes de assumir sucesso. |
| 438 · 279 | set_disk | Aplicar política de disco no contexto correto. |
| 439 · 290 | post | Publicar atomicamente pedido de política para o destinatário. |
| 440 · 294 | cancel | Cancelar pedido pendente sem aplicar mudança. |
| 441 · 300 | take | Consumir solicitação uma vez no contexto da thread responsável. |
| 442 · 313 | set_importance | Encaminhar precedência e mapear eventual rejeição. |
| 443 · 336 | set | Preservar valores anteriores ao compor a mudança. |
| 444 · 357 | install | Executar alteração e obter estado posterior para decisão de recuperação. |
| 445 · 55 | drop | Descarregar biblioteca apenas no término da posse. |
| 446 · 100 | open | Resolver símbolos exigidos na abertura e recusar conjunto incompleto. |
| 447 · 152 | changed | Por alteração escrever marcador. Não realizar varredura no callback. |
| 448 · 166 | nothing | Callback sem efeito usado como barreira de sincronização. |
| 449 · 179 | as_fd | Expor leitor de avisos para espera. |
| 450 · 185 | new | Por árvore, abrir fonte, caminho e fila de entrega com contexto válido. |
| 451 · 241 | take | Drenar dados disponíveis até ausência temporária. |
| 452 · 258 | drop | Na destruição sincronizar com fila antes de liberar contexto. |
| 453 · 24 | send_marked_file | Por socket anexar recibo de retenção antes de encaminhar. |
| 454 · 33 | send_modal_files | Enviar conjunto modal de arquivos com marcador. |
| 455 · 70 | receive_marked_file | Ao receber arquivo, validar tipo regular e acesso de leitura. |
| 456 · 78 | receive_marked_descriptor | Conferir combinação de socket e recibo antes de aceitar descritor. |
| 457 · 94 | receive_marker | Receber marcador e controles auxiliares juntos. Preservar indicador de truncamento. |
| 458 · 120 | send | Por envio dimensionar bloco de controle conforme quantidade de direitos. |
| 459 · 182 | buffer | Criar armazenamento alinhado de controle sem heap por mensagem. |
| 460 · 187 | received | Por recepção percorrer controles e assumir posse dos descritores entregues uma vez. |
| 461 · 17 | retire | Por retirada encerrar fluxo no sentido previsto. |
| 462 · 30 | read | Antes da leitura observar prontidão e erro nativo. |
| 463 · 47 | first_byte | Consultar primeiro byte distinguindo encerramento e ausência temporária. |
| 464 · 80 | as_fd | Emprestar descritor da ponta de escuta. |
| 465 · 100 | accept | Por conexão aceitar e aplicar opções esperadas ao fluxo. |
| 466 · 110 | integer_option | Ler opção inteira no socket correto. |
| 467 · 133 | as_fd | Emprestar descritor do fluxo conectado. |
| 468 · 146 | pair | Por canal, criar e preparar ambos os extremos. |
| 469 · 173 | has_unnamed_peer | Consultar se o par remoto tem nome antes de depender dele. |
| 470 · 177 | send | Por tentativa preservar tamanho efetivamente enviado. |
| 471 · 197 | shutdown | Encerrar direção solicitada preservando tratamento do restante disponível. |
| 472 · 229 | send_files | Por envio com direitos, manter payload e controles associados. |
| 473 · 266 | receive | Por leitura extrair bytes e direitos da mesma chamada nativa. |
| 474 · 16 | unseen | Por consulta verificar repouso da tela e estado da sessão visível. |
| 475 · 38 | active_extent | Por atualização obter monitores ativos e reduzir os limites. |
| 476 · 56 | main_extent | Consultar tela principal como alternativa quando aplicável. |
| 477 · 62 | extent | Conferir dimensões finitas e reduzir por eixo sem somar monitores. |
| 478 · 14 | load | Resolver primitiva de despertar e distinguir indisponibilidade. |
| 479 · 28 | call | Por despertar adaptar falha e preservar condição de corrida esperada. |
| 480 · 52 | wait_shared | Resolver espera uma vez, distinguir prazo zero e converter duração antes de bloquear. |

Não combinar a aplicação de políticas em threads diferentes. Preservar
a ordem entre entrega de direitos, recibo e liberação da retenção.
Medir por lote espera do canal, contagem de direitos e desfecho da
transferência, sem dados do conteúdo ou descritores no log. Controles
previstos incluem rejeição da política, cancelamento em trânsito, fila
cheia, par encerrado, mensagem truncada e monitor ausente. A leitura
das 722 posições originais não encerra a revisão da pasta atual.

## Reconciliação da árvore · definições adicionais

Amostra em 7f4b1b22, após as alterações iniciais de arquivos privados.
Os dois corpos reabertos em display 16 e 29 não acrescentam funções.
O Context Mode encontrou os 73 arquivos originais e mais nove arquivos
Rust em src/platforms. A busca lexical procura declarações fn nomeadas
com corpo, inclusive funções locais, variantes condicionais e testes.
Exclui protótipos sem corpo. Não expande macros nem equivale ao código
compilado com uma combinação específica de features.

O cruzamento por arquivo, nome e multiplicidade com
[revisoes.tsv](indices/revisoes.tsv) encontrou as 722 posições originais
e 159 outras já registradas. O índice anterior tem 695 registros mantidos
e 186 alterados. Além deles, aparecem 51 definições sem registro
correspondente e 169 funções identificadas por atributo de teste próximo.
Total lexical de 1.101. Para distinguir homônimos foram usadas as linhas
de origem e a proximidade na árvore. O cruzamento não certifica igualdade
de corpo, de consumidores ou de custo. As tabelas seguintes individualizam
as 210 definições além das filas que não foram classificadas como testes
pelo atributo. Incluem auxiliares de fixtures.

### Alocações, arquivos, eventos, interfaces e superfícies

O percurso do alocador liga alloc e alloc_zeroed a allocated, depois
record_alloc e report. A trava do perfil torna a concorrência relevante
quando o perfil está ligado. Não deduzir custo normal a partir de uma
execução instrumentada. Sem nova trilha de logs ou medição por registro.

| Arquivo · linha | Método | Uso, custo e decisão |
| --- | --- | --- |
| alloc_profile/mod · 117 | uptime_ns | Registrar tempo monotônico por evento observado. |
| alloc_profile/mod · 123 | current_tid | Obter identidade da thread somente com perfil ativo. |
| alloc_profile/mod · 134 | acquire | Recusar reentrada da mesma thread e esperar CAS da trava. Medir contenção antes de dividir tabelas. |
| alloc_profile/mod · 149 | active | Consultar estado antes e depois da aquisição para excluir finalização concorrente. |
| alloc_profile/mod · 160 | drop | Limpar proprietário e liberar trava no fim do escopo. |
| alloc_profile/mod · 173 | allocated | Registrar somente ponteiro válido após alocação. |
| alloc_profile/mod · 185 | alloc | Delegar ao sistema e informar tamanho sem criar outro buffer. |
| alloc_profile/mod · 191 | alloc_zeroed | Mesmo fluxo para memória zerada, preservando inicialização. |
| alloc_profile/mod · 197 | dealloc | Consultar rastreamento antes de devolver memória ao sistema. |
| alloc_profile/mod · 206 | realloc | Separar consulta e atualização através da realocação nativa. Contabilizar troca somente após sucesso. |
| alloc_profile/mod · 225 | atexit_finish | Finalizar uma vez na saída do processo. |
| alloc_profile/mod · 231 | init | Ler configuração e preparar armazenamento antes de ativar callbacks. |
| alloc_profile/mod · 292 | finish | Desativar coleta antes da consolidação final sob guarda. |
| alloc_profile/records · 6 | bucket_index | Selecionar faixa por tamanho usando trabalho limitado. |
| alloc_profile/records · 24 | hash_ptr | Distribuir endereços pela tabela local sem guardar ponteiro em log. |
| alloc_profile/records · 34 | hash_frames | Reduzir sequência de quadros por pilha observada. |
| alloc_profile/records · 44 | intern_stack | Reutilizar identificador de pilha após conferir coincidência. |
| alloc_profile/records · 79 | insert_alloc | Registrar alocação em tabela limitada. Medir ocupação e sondagens em piloto. |
| alloc_profile/records · 116 | tracked | Procurar entrada por ponteiro e tamanho sob a mesma guarda. |
| alloc_profile/records · 141 | maybe_sample | Limitar a emissão ao intervalo, exceto amostra forçada. |
| alloc_profile/records · 150 | record_alloc | Atualizar totais e pico por alocação observada. A captura adicional depende do modo. |
| alloc_profile/records · 219 | record_free | Debitar alocação conhecida e atualizar totais de liberação. |
| alloc_profile/report · 5 | write_raw | Emitir bytes diretamente no descritor para evitar reentrada do alocador. |
| alloc_profile/report · 27 | new | Criar buffer local de capacidade fixa por registro. |
| alloc_profile/report · 33 | push_bytes | Copiar até o espaço restante, sem crescimento dinâmico. |
| alloc_profile/report · 38 | push_str | Delegar texto à mesma cópia limitada. |
| alloc_profile/report · 41 | push_json_str | Escapar bytes ao escrever o campo JSON. |
| alloc_profile/report · 58 | push_u64 | Formatar inteiro no armazenamento local. |
| alloc_profile/report · 72 | push_hex | Formatar hexadecimal sem novo objeto de texto. |
| alloc_profile/report · 89 | as_bytes | Emprestar apenas a parte já escrita. |
| alloc_profile/report · 94 | stack | Emitir identificação e quadros da pilha registrada. |
| alloc_profile/report · 109 | sample | Produzir amostra dos contadores no intervalo selecionado. |
| alloc_profile/report · 134 | transition | Emitir alteração do estado observado. |
| alloc_profile/report · 161 | metadata | Emitir cabeçalho e contexto inicial uma vez por sessão. |
| alloc_profile/report · 177 | summary | Consolidar contadores e faixas ao encerrar a captura. |
| app_launcher · 41 | escaped | Escapar texto de plist ao montar o bundle. |
| app_launcher · 47 | info | Validar campos e produzir metadados antes da assinatura. |
| directory_changes · 24 | follow | Registrar acompanhamento do diretório na fila existente. |
| fd_events · 73 | set_nonblocking | Modificar flags conservando bits alheios à operação. |
| fd_events · 106 | pipe_has_data | Consultar quantidade pendente sem consumir dados. |
| fd_events · 117 | set_socket_option | Centralizar chamada de configuração de socket. |
| fd_events · 204 | poll | Preparar interesses por grupo e distribuir respostas de poll. |
| fd_events · 341 | register | Instalar alteração kevent em uma fila admitida. |
| fd_events · 375 | watch | Aplicar alterações de interesse tratando falhas nativas. |
| fd_events · 402 | apply | Traduzir um pedido para registro na fila. |
| fd_events · 480 | arm_timer | Armar temporizador e tratar estado anterior conforme o resultado nativo. |
| in_transit · 144 | ends | Fixture observa o fim do fluxo de recibo. |
| inet · 153 | list | Obter lista atual de interfaces, sujeita a mudança. |
| inet · 161 | of | Filtrar endereços da lista durante seu empréstimo. |
| inet · 175 | drop | Soltar lista inteira uma vez com freeifaddrs. |
| inet · 182 | is_own | Procurar primeiro endereço pertencente à máquina. |
| inet · 261 | set_option | Traduzir opção e delegar à configuração comum. |
| inet · 354 | outgoing | Consultar interface de saída sem memorizar escolha de rota mutável. |
| inet · 382 | prefix | Calcular prefixo da máscara da interface correspondente. |
| iosurface_hub/mod · 586 | slot | Fixture registra e resolve um slot próprio. |
| iosurface_hub/mod · 596 | painted | Fixture cria superfície pintada e controla trava durante escrita. |
| iosurface_hub/mod · 649 | surface | Fixture cria a superfície de teste e prepara conteúdo. |
| iosurface_hub/mod · 667 | meta | Fixture monta os metadados de identidade do slot. |
| iosurface_hub/mod · 679 | send | Fixture envia direito da superfície e libera referência local. |
| iosurface_hub/mod · 687 | note | Fixture envia mensagem de controle ao hub. |
| iosurface_hub/mod · 704 | buffer | Fixture monta memória compartilhada e etiqueta do quadro. |
| iosurface_hub/publication · 250 | publish | Por publicação, conferir eixos, criar superfície e encaminhar a porta. Ver display 16 e 49. |

O uso da tabela compartilhada reduz a repetição de pilhas. Para decidir
se convém distribuí-la por thread, medir pressão de memória, tempo de
espera e alocações realizadas numa thread e liberadas em outra. Sem essa
prova, preservar um único dono para as associações entre ponteiro e pilha.

### Memória, entrega, arquivos e sessões

Os novos auxiliares de arquivos mantêm a validação local antes da
operação Darwin. Recepção de registros e visita de diretórios já
serializam a parte que depende de identidade e posição do leitor.
Testar erros de fechamento e colisão sem substituir a identidade real
do arquivo pela de seu nome.

| Arquivo · linha | Método | Uso, custo e decisão |
| --- | --- | --- |
| memory/file · 283 | check_shm | Por descritor verificar acesso, extensão e propriedades próprias de memória compartilhada Darwin. |
| memory/file · 336 | empty_backing | Criar arquivo temporário privado sem nome persistente para cada mapa. |
| memory/jit · 37 | publish | Conferir faixa e página antes da escrita publicada. Preservar janela JIT. |
| memory/jit · 198 | run | Fixture chama função publicada após preparar região e proteção. |
| memory/protection · 14 | to_native | Traduzir conjunto de permissões para representação de mmap. |
| memory/protection · 35 | violates_wx | Verificar conflito entre escrita e execução antes de aplicar. |
| memory/protection · 76 | effective_protection | Obter proteção observável no host, mantendo distinção do pedido. |
| memory/protection · 104 | protections | Consultar regiões quando o consumidor requer o conjunto de proteções. |
| memory/protection · 109 | page_size | Consultar dimensão nativa da página, separada da semântica Android. |
| memory/protection · 119 | protection_at | Visitar página específica e selecionar a proteção da faixa que contém o endereço. |
| memory/reservation · 234 | protect | Aplicar mprotect apenas a intervalo admitido dentro da reserva. |
| memory/reservation · 251 | regions | Consultar mapa efetivo da reserva no host. |
| memory/reservation · 260 | release | Desmapear e verificar ausência antes de encerrar propriedade. |
| memory/reservation · 274 | unmap | Executar liberação nativa e propagar erro. |
| memory/reservation · 292 | drop | No descarte, evitar desmapear novamente intervalo já liberado. |
| memory/reservation · 601 | range_is_unmapped | Fixture verifica ausência de mapeamento mediante aquisição e devolução controladas. |
| memory/reservation · 612 | allocate_at | Fixture tenta obter faixa exata para controle posterior. |
| memory/reservation · 630 | deallocate | Fixture devolve a faixa de controle. |
| memory/reservation · 640 | heap_blocks_in_use | Fixture consulta estatística de blocos do heap fora da execução normal. |
| metal/mod · 450 | submit | Por submissão, selecionar slot liberado pelo ticket e preservar objetos até a conclusão. |
| metal/screen · 79 | screen | Por tela, preparar CAMetalLayer associado ao dispositivo e formato. |
| metal/screen · 96 | present | Por quadro, obter destino e submeter desenho com retornos de conclusão e exibição. |
| packet_stream · 53 | new | Preparar buffers de canal uma vez por extremo. |
| packet_stream · 232 | receive_record | Sob exclusão do leitor, reconstruir tamanho e direitos preservando o limite do registro. |
| packet_stream · 283 | pair | Fixture prepara dois extremos privados por cenário. |
| packet_stream · 291 | packet | Fixture prepara carga de tamanho conhecido. |
| packet_stream · 297 | assert_peer_closed | Fixture verifica fechamento pelo estado de prontidão seguido de recepção. |
| private_files/directory · 56 | open_component | Abrir componente já validado, preservando flags e posse exclusiva do descritor. |
| private_files/directory · 72 | remove_component | Remover componente já conferido sob o mesmo diretório. |
| private_files/directory · 81 | unlinked_reader | Validar o CStr nativo uma vez para reabertura e remoção. Recibos em arquivos 11 e 14. |
| private_files/directory · 183 | entry_exists | Mapear somente NotFound para ausência. Não ocultar recusa. |
| private_files/directory · 191 | entry | Por acesso, confirmar nome armazenado e metadados sem seguir link. |
| private_files/directory · 321 | make_directory_if_missing | Por tentativa distinguir criação e existência, sem consulta prévia. |
| private_files/directory · 330 | ensure_directory | Após criação ou existência, abrir e conferir o diretório. |
| private_files/directory · 354 | remove_tree | A cada nível, conferir identidade, tipo e dono antes da remoção. |
| private_files/directory · 409 | visit_staged | Selecionar entradas e manter uma trava por vez enquanto o visitante age. |
| private_files/directory · 456 | entries_matching | Filtrar antes de copiar nomes e distinguir fim da enumeração de erro. |
| private_files/directory · 462 | drop | Encerrar o fluxo que passou a ser dono do descritor de diretório. |
| process/mod · 152 | inherited_streams | Ao preparar filho, conferir até três descritores padrão antes de herdar. |
| process/session_usage · 150 | snapshot | Enumerar processos relacionados por amostra e rejeitar troca de identidade. |
| process/watch · 32 | follow_parent | Registrar acompanhamento do pai e verificar corrida com saída precoce. |
| process/watch · 102 | watch_child | Por processo observado, verificar registro e término concorrente antes da espera. |
| process/watch · 167 | terminate_and_wait | Retornar status pela rotina única de encerramento observado. |
| process_identity · 163 | child | Fixture cria filho e canal próprios para testar identidade viva e vencida. |
| session_control · 61 | take | Reservar uma única instalação de sinais da sessão e reconhecer falha anterior de restauração. |
| session_control · 175 | named | Criar FIFO nomeada com verificações antes de publicar canal. |
| session_meeting · 71 | next | Por tentativa, aguardar conexão e validar o usuário antes de entregar o fluxo. |

O caminho watch_and_wait → watch_child registra a observação do filho.
O encerramento usa terminate_observed. As verificações de corrida devem
ser preservadas mesmo quando a primeira consulta não vê o processo.

### Telemetria, políticas e sockets

No caminho de stages a decisão central é observed. O receptor pode não
solicitar o trabalho. A implementação mantém a operação pendente até sua
primeira execução e devolve o resultado já produzido. Um novo invólucro
de tempo por método tornaria a atribuição ambígua. As consultas do
observador de trace preservam prazo absoluto, inclusive após eventos
intermediários.

| Arquivo · linha | Método | Uso, custo e decisão |
| --- | --- | --- |
| stages · 48 | full | Consultar limite de registros antes de formatar. |
| stages · 55 | add | Por registro admitido, atualizar contador e escrever ou acumular sob a mesma trava. |
| stages · 69 | nanos | Ler relógio do estágio apenas quando a rota escolhida exige duração. |
| stages · 95 | line | Formatar identidade, pai e tempos na emissão. |
| stages · 111 | write | Serializar escrita e verificação de capacidade do destino. |
| stages · 119 | from | Adiar construção da linha até a aceitação efetiva do registro. |
| stages · 124 | moment | Por momento, obter identidade e registrar intervalo no destino legado. |
| stages · 138 | enable | Ativar rota solicitada e registrar instante inicial uma vez. |
| stages · 154 | routes | Ler máscara de rotas segundo as features da compilação. |
| stages · 162 | enabled | Expor ativação sem duplicar decisão de roteamento. |
| stages · 167 | attach | Ao anexar arquivo, descarregar registros iniciais em ordem sob a mesma trava. |
| stages · 176 | inherit | Adotar destino configurado pelo ambiente quando autorizado. |
| stages · 247 | current | Consultar receptor vigente no escopo local da thread. |
| stages · 256 | scoped | Trocar receptor durante a chamada e restaurar na saída. |
| stages · 259 | drop | Ao sair, repor receptor anterior e ajustar contagem de escopos. |
| stages · 279 | timed | Delegar trabalho sem bytes adicionais ao medidor comum. |
| stages · 285 | timed_bytes | Por estágio informar bytes sem iniciar cronômetro paralelo. |
| stages · 292 | timed_result | Obter indicador de erro a partir do próprio resultado do trabalho. |
| stages · 303 | observed | Executar trabalho uma vez, mesmo se o receptor não chamar a operação. Atalho direto quando inativo. |
| stages · 335 | drop | Restaurar identificador do pai ao sair de estágio aninhado. |
| stages · 361 | mark | Emitir marco no destino ativo sem construir registro desnecessário. |
| stages · 463 | timed | Fixture coleta duração e executa trabalho via receptor de teste. |
| stages · 473 | mark | Fixture guarda marco para verificar ordem. |
| sysctl · 9 | stable | Guardar somente leitura bem-sucedida de constante estável do sistema. |
| table_query · 389 | ask | Fixture prepara linhas e parâmetros da consulta em memória. |
| table_query · 402 | ids | Fixture extrai identificadores para confrontar respostas. |
| thread_pointer/library · 419 | merged | Fixture monta páginas de dados e instruções na mesma imagem. |
| thread_pointer/library · 433 | inspect | Fixture inspeciona imagem fixa própria com dimensões controladas. |
| thread_pointer/tests · 135 | probes | Fixture expõe observações do estado preservado nos ensaios. |
| thread_policy · 101 | acquire | Por concessão, guardar identidade e estado inicial antes de solicitar política. |
| thread_policy · 375 | disk | Fixture lê classe de disco observada e a compara com a representação local. |
| thread_policy · 391 | base_priority | Fixture consulta prioridade básica da própria thread. |
| thread_policy · 398 | base_priority_of | Fixture seleciona prioridade da thread indicada a partir do retorno comum. |
| thread_policy · 405 | priorities | Fixture obtém dois valores de prioridade em uma chamada nativa. |
| thread_policy · 428 | own | Fixture captura estado da thread antes e depois da intervenção. |
| thread_policy · 433 | set_own | Fixture aplica política na própria thread de teste. |
| thread_policy · 440 | round_trip | Fixture coordena canais para verificar alteração e retorno ao estado anterior. |
| thread_policy · 481 | request_self_qos | Fixture solicita classe diretamente para produzir mudança observável. |
| thread_policy · 570 | probe_child_policy | Fixture verifica estado herdado em outro processo. |
| thread_policy · 696 | check_remote_policy | Fixture coordena observação remota com a thread ainda viva. |
| trace · 15 | new | Registrar arquivo, produtor e cancelamento opcional na mesma fila. |
| trace · 59 | producer_exited | Por espera respeitar o prazo restante e distinguir saída do produtor. |
| tree_changes · 83 | load | Reusar tabela nativa enquanto a referência fraca puder ser promovida. |
| unix_rights · 19 | read_only_regular | Conferir modo de abertura e tipo regular do arquivo recebido. |
| unix_rights · 41 | marked | Por entrega marcada configurar envio e controlar espera com prazo. |
| unix_rights · 223 | fill | Fixture preenche canal sem bloqueio para observar pressão e encerramento. |
| unix_stream · 86 | new | Por escuta, conferir endereço e recuperar opção do socket. |
| unix_stream · 151 | new | Por fluxo, consultar par antes de assumir o canal conectado. |
| unix_stream · 212 | set_buffer | Delegar ajuste de capacidade à mesma interface de opções. |
| unix_stream · 221 | set_option | Centralizar ajuste no adaptador comum de descritores. |
| unix_stream · 225 | set_send_low_water | Definir limiar de envio por extremo para preservar prontidão esperada. |
| unix_stream · 237 | receive_property_status | Receber até quatro bytes com prazo único de dois segundos para todo o status. |
| window/actions · 376 | clicked | Fixture prepara estado com um clique para validar consumo único. |

Os controles de prioridade em testes comparam o valor observado pela
própria thread e pelo observador remoto. Não transportar para o Core
os códigos nativos de QoS. Uma eventual mudança exige separar custo de
solicitação, verificação, restauração e fila de entrega.

### Pacotes e transições da janela

O consumidor read_frames recebe pacotes, encaminha ações à thread
principal e alimenta step. O estado entrega ações a act. Desenho e
exibição retornam por eventos distintos. Essas relações complementam
os callbacks que o grafo resolve apenas parcialmente.

| Arquivo · linha | Método | Uso, custo e decisão |
| --- | --- | --- |
| window/packet · 132 | fill | Preencher carga em leituras parciais respeitando o mesmo prazo. |
| window/packet · 155 | words | Ler conjunto de palavras de comprimento conhecido pelo preenchimento comum. |
| window/packet · 161 | word | Interpretar uma palavra delegando ao leitor de conjunto. |
| window/packet · 166 | long | Interpretar inteiro de oito bytes em ordem little-endian. |
| window/packet · 175 | read | Por mensagem validar marcador, tamanho e conjunto de descritores antes da variante. |
| window/packet · 227 | frame | Conferir dimensões e número do quadro antes da admissão. |
| window/packet · 237 | memory | Arredondar área de memória da imagem à fronteira exigida. |
| window/packet · 245 | new | Construir identificação da superfície com os três campos do protocolo. |
| window/packet · 258 | surface | Ler identidade e conferir existência e dimensões antes da importação. |
| window/packet · 270 | layers | Conferir contagem antes de iterar camadas e montar a resposta. |
| window/packet · 285 | inside | Predicado de limites compartilhado pelos recortes. |
| window/packet · 289 | layer | Por camada validar números, posição e limites antes de referenciar origem. |
| window/packet · 329 | panel | Conferir painel e acesso ao arquivo de imagem antes de entregar conteúdo. |
| window/shell · 417 | should_terminate | Encaminhar intenção de término à fila principal. |
| window/shell · 427 | should_close | Encaminhar pedido de fechar janela sem executar a transição no callback. |
| window/shell · 433 | changed_sight | Notificar mudança de visibilidade no mesmo fluxo de eventos. |
| window/shell · 440 | refresh | Entregar atualização da tela sem redesenho concorrente direto. |
| window/shell · 638 | orders | Fixture recupera ordens emitidas pelo Core para confronto. |
| window/state/mod · 247 | deadline | Calcular o menor prazo entre esperas aplicáveis. |
| window/state/mod · 263 | touchable | Por toque, confirmar área interativa e estado da janela. |
| window/state/mod · 269 | open | Consultar predicado de abertura antes de admitir ação. |
| window/state/mod · 273 | step | Por evento, aplicar uma transição e devolver lista ordenada de ações. |
| window/state/mod · 332 | end | Produzir efeito final apenas na primeira transição de término. |
| window/state/mod · 340 | withdraw | Retirar quadros em ordem e limpar estado de apresentação. |
| window/state/mod · 369 | stop_input | Interromper entrada antes do fechamento e sinalizar o consumidor. |
| window/state/mod · 375 | close | Coordenar parada de entrada, aviso e retirada sem reordenar efeitos. |
| window/state/mod · 389 | ended | Ao terminar a entrada, conferir se ainda há quadros a drenar. |
| window/state/mod · 401 | tick | Por expiração, processar o estado visível e o próximo desenho permitido. |
| window/state/mod · 418 | request_size | Emitir mudança de tamanho quando necessária e preservar o pedido anterior. |
| window/state/mod · 442 | input | Transformar entrada admitida em mensagem e avaliar redesenho. |
| window/state/panels · 5 | accepts_size | Por imagem conferir dimensão e continuidade com o pedido anterior. |
| window/state/panels · 16 | image | Validar sequência, tamanho e espaço antes de aceitar imagem na fila. |
| window/state/panels · 60 | takes_next | Limitar quadros em voo e não adiantar conteúdo durante painel ou modal. |
| window/state/panels · 68 | accept_panel | Conferir sequência de painel, posição e exclusividade antes do desenho. |
| window/state/presentation · 19 | draw_first | Ativar primeiro quadro somente quando há uma frente elegível. |
| window/state/presentation · 29 | draw_next | Avaliar antecipação de desenho sem exceder a capacidade. |
| window/state/presentation · 44 | drawn | Localizar quadro confirmado antes de avançar a fila. |
| window/state/presentation · 76 | announce | Anunciar número quando permitido pelo estado visível. |
| window/state/presentation · 90 | signal | Combinar sinal da GPU e da tela no quadro correspondente. |
| window/state/presentation · 116 | settle | Resolver os quadros da frente somente quando a decisão estiver completa. |
| window/state/presentation · 158 | overtake | Retirar quadro ultrapassado e promover o próximo sem perder confirmação. |
| window/state/presentation · 167 | promote | Reavaliar frente e próximo desenho conforme o estado atual. |
| window/state/presentation · 175 | presented | Consolidar confirmações e liberar referências da apresentação concluída. |
| window/state/presentation · 217 | refresh | Por atualização da tela decidir primeira apresentação ou repetição. |
| window/state/presentation · 229 | sight | Ao perder visibilidade retirar trabalho conforme o protocolo. |
| window/state/presentation · 237 | draw_again | Agendar redesenho somente com espaço e janela aberta. |
| window/state/presentation · 253 | shown_again | Consumir confirmação de repetição antes de ajustar estimativa. |
| window/state/presentation · 267 | learn | Atualizar estimador somente em condição visível elegível. |

Identidade de quadro, limites de camadas, capacidade de voo e sinal de
exibição são dependentes. A fila principal já preserva a ordem. Uma
separação adicional exigiria medir bloqueio real no produtor e provar
a entrega dos eventos de fechamento, repetição e retirada.

### Funções com atributo de teste

Localização por linha de declaração na árvore lida. A numeração de
iosurface_hub/mod.rs inclui os ajustes a 16 e 29. Cada linha abaixo
identifica as funções individuais e o grupo de contratos em que devem
ser avaliadas. A descoberta lexical não executa as funções nem decide
se estão ativas no perfil usado pela release. Não contar estes 169 casos
como aprovados. Os pilotos Python citados anteriormente são distintos.

| Arquivo em macos | Linhas das funções | Controle |
| --- | --- | --- |
| app_launcher | 372 | Assinatura, singularidade e publicação exclusiva do launcher em área privada. |
| confinement | 256, 292, 312, 337 | Forma do caminho, intervalos temporários, perfil e recusa em filho. |
| directory_changes | 66 | Despertar quando surge entrada. |
| idle_sleep | 74 | Recusa de asserção sem criar proprietário. |
| in_transit | 118, 149, 184, 204 | Direito em trânsito após fechamento e custo do recibo. |
| inet | 461 | Filtragem de mudança de rota. |
| iosurface_hub/mod | 551, 633, 725, 752, 772, 796, 826 | Tag, identidade, retirada e encerramento do relay. |
| iosurface_hub/reconstrucao_posix | 15 | Coleta única e estado memorizado. |
| memory/anonymous | 345, 368, 393 | Alinhamento, cópia, substituição e proteção. |
| memory/file | 388, 410, 495, 514, 608 | Posse de arquivo, memória anônima e diretório temporário. |
| memory/jit | 206, 274, 321, 346, 378, 396 | Publicação, proteção e chamada autorizada. |
| memory/publication_benchmark | 233 | Benchmark de publicação, fora dos testes de estabilidade. |
| memory/reservation | 313, 332, 365, 399, 420, 467, 493, 540, 562, 684 | Sobreposição de faixas, proteção e liberação. |
| memory_pressure | 254, 263, 315 | Unidades, estatística e liberação do monitor. |
| metal/screen | 151 | Importação de imagem externa. |
| metal/tests | 82, 118, 145, 180, 202, 221, 283, 330, 387 | Recorte, cor, composição, orçamento e retenção em voo. |
| packet_stream | 308, 336, 354, 366, 400 | Registros completos e exclusão entre exportação e direitos. |
| power_source | 169, 182, 195 | Capacidade, estado e notificação. |
| private_files/directory | 534, 564, 619 | Ausência, entradas especiais e vida da trava. |
| private_files/mod | 183 | Snapshot imutável sem links. |
| process/mod | 282, 682, 683, 728, 775, 794, 830, 849 | Limites de recursos, relógios e precedência. |
| process/session_usage | 267, 284, 298 | Identidade, contagem e compartilhamento de páginas. |
| process_identity | 176, 194 | Validade da identidade e sinalização do alvo. |
| session_control | 344 | Pedido recebido apenas pela sessão viva. |
| session_meeting | 128 | Descoberta e limpeza do encontro. |
| stages | 405, 420, 430, 479 | Ordem, limite e transporte de escopo. |
| sysctl | 87, 110 | Identidade de boot e retenção de sucesso. |
| table_query | 409, 433, 458 | Vinculação, seleção autorizada e limite de execução. |
| thread_pointer/encoding | 163, 190 | Formas de instrução e operandos inválidos. |
| thread_pointer/library | 406, 438, 465, 480, 497 | Admissão de imagens e separação de dados. |
| thread_pointer/strategy | 208, 218, 230 | Registros preservados e estratégia. |
| thread_pointer/tests | 59, 94, 178, 222, 267, 274, 284, 294 | Estado geral, SIMD, sessões e publicação. |
| thread_pointer/variants | 282, 291 | Variantes compatíveis com o host de prova. |
| thread_pointer/x18 | 97 | Leitura e gravação local de x18. |
| thread_policy | 464, 492, 503, 540, 561, 629, 669, 688 | QoS, precedência e observação remota. |
| tree_changes | 278 | Despertar por alteração em profundidade. |
| unix_rights | 234, 251 | Pressão e término durante envio. |
| unix_stream | 318 | Encerramento do fluxo. |
| user_display | 74 | Extensão por eixo e não por soma. |
| window/actions | 383, 397, 453, 512, 545 | Autorização de clique e estrutura de pedidos. |
| window/shell | 646 | Abertura iniciada pelo Core. |
| window/state/tests | 94, 133, 172, 188, 238, 280, 288, 299, 322, 347, 365, 383, 448, 490, 522 | Ordem de sinais, quadros, prazo e encerramento. |
| window/tests | 144, 167, 195, 212, 238, 366, 397, 423 | Comparação com Swift, entrada e pacotes incompletos. |
| window_actions | 484, 517, 527, 548, 568, 595, 610, 621, 649, 681, 706, 733 | Recibos, ciclo do canal e avisos. |

O teste de benchmark mantém classificação própria mesmo aparecendo no
inventário de funções com atributo de teste.

## Fontes nativas fora das filas Rust

A árvore inclui 12 arquivos Swift, um cabeçalho C, um shader Metal e
seis fontes de montagem. Um arquivo binário de metadados local não
integra o código. Na base 7f4b1b22 o GitNexus retornou 318 nós Function
em Swift e no cabeçalho, entre eles callbacks e closures. A consulta de
relações produziu 511 arestas candidatas. Por exemplo, launch chama
begin e end do indicador, receive dos avisos e o receptor de falha.
Algumas relações entre send em módulos distintos são ambíguas e não
foram usadas para inferir consumidores. Referência de linha pelo início
do nó, convertido para índice de arquivo iniciado em um.

### Integração com o host e recepção de quadros

O instalador, o launcher e a janela continuam interfaces da CLI e do
runtime. O trabalho por documento ou por processo não pertence ao
caminho de apresentação por quadro. Não emitir objetos, chaves ou
conteúdo de notificações para medir atividade. As interfaces de material
de usuário são revistas apenas quanto a posse, chamadas e limites.

| Arquivo · linha inicial | Operação | Custo por ocorrência e decisão |
| --- | --- | --- |
| key_wrapping · 21 | seal | Por material recebido, usar o contrato de selagem da biblioteca nativa. |
| key_wrapping · 28 | recover | Por recuperação, conferir a estrutura recebida e delegar abertura à biblioteca. |
| key_wrapping · 37 | verify | Verificar resultado e limpar o material temporário na saída. |
| key_wrapping · 43 | encrypt | Por mensagem, usar a chave recuperada apenas dentro da operação. |
| key_wrapping · 51 | decrypt | Por mensagem, propagar rejeição nativa e limpar a cópia temporária. |
| key_wrapping · 61 | createOwner | Por chamada FFI, criar proprietário e copiar somente o resultado admitido. |
| key_wrapping · 71 | sealKey | Por chamada Rust, conferir buffers e delegar à operação nativa. |
| key_wrapping · 87 | verifyKey | Entregar ao adaptador Rust apenas o resultado da verificação. |
| key_wrapping · 99 | sealMessage | Conferir a saída disponível antes de devolver a mensagem selada. |
| key_wrapping · 117 | openMessage | Conferir saída e limpar temporários antes de retornar à FFI. |
| user_keys · 25 | derive | Delegar derivação de chave à biblioteca na operação de usuário. |
| user_keys · 30 | seal | Por conjunto de usuário, empacotar a saída no formato existente. |
| user_keys · 44 | open | Por leitura, reconstruir o conjunto somente após a abertura válida. |
| user_keys · 55 | userKeys | Adquirir e entregar referência de usuário sob o contrato da FFI. |
| user_keys · 79 | releaseUserKeys | Consumir referência retida uma única vez na liberação. |
| installer/main · 4 | main | Iniciar ciclo AppKit e menu uma vez por processo instalador. |
| installer/installer · 51 | run | Executar CLI em fila própria com captura limitada de diagnóstico. |
| installer/installer · 97 | folder | Resolver diretório da origem por URL recebida. |
| installer/installer · 101 | readSourceMeta | Obter e decodificar metadados da origem antes de decidir limpeza. |
| installer/installer · 117 | releaseStaged | Remover apenas staging reconhecido e associado à origem conferida. |
| installer/installer · 123 | inspect | Por documento, examinar tipo e interpretar resultado da CLI antes de oferecer instalação. |
| installer/installer · 150 | install | Montar argumentos após a escolha e interpretar resposta de instalação. |
| installer/installer · 188 | start | Iniciar abertura com processo observado e comunicar término à thread principal. |
| installer/installer · 220 | applicationDidFinishLaunching | Apresentar a entrada inicial do instalador após lançamento. |
| installer/installer · 223 | application | Receber documentos do AppKit e encaminhar ao fluxo de abertura. |
| installer/installer · 224 | applicationShouldHandleReopen | Ao reabrir, reutilizar janela ou voltar à entrada inicial. |
| installer/installer · 228 | applicationShouldTerminateAfterLastWindowClosed | Determinar política de término quando a última janela fecha. |
| installer/installer · 229 | applicationShouldTerminate | Verificar condição de término sem abandonar trabalho ativo. |
| installer/installer · 232 | windowShouldClose | Responder ao pedido de fechamento conforme estado da janela. |
| installer/installer · 233 | windowWillClose | Retirar referência e liberar staging somente ao fechar. |
| installer/installer · 241 | window | Construir e posicionar janela para a vista solicitada. |
| installer/installer · 258 | showWelcome | Reaproveitar janela inicial ao receber nova ativação. |
| installer/installer · 262 | start | Por contêiner, reter a operação de abertura até retorno de conclusão. |
| installer/installer · 281 | open | Para cada origem, escolher entre abrir contêiner e apresentar revisão. |
| installer/installer · 298 | choose | Abrir painel de seleção e encaminhar a escolha válida. |
| app_launcher · 21 | main | Iniciar o launcher mantendo delegado vivo durante o ciclo AppKit. |
| app_launcher · 29 | applicationDidFinishLaunching | Ao iniciar, decidir reabertura ou criação de sessão e conectar avisos. |
| app_launcher · 39 | applicationDidBecomeActive | Ao ativar, atualizar estado de notificações. |
| app_launcher · 44 | cli | Localizar entrada da CLI pelo contrato do launcher. |
| app_launcher · 45 | usable | Conferir caminho e capacidade de execução antes do uso. |
| app_launcher · 56 | launch | Por lançamento, configurar canal do processo, observar avisos e término. |
| app_launcher · 115 | applicationShouldHandleReopen | Direcionar nova ativação à sessão existente. |
| app_launcher · 120 | reopen | Solicitar reexibição pelo canal comum. |
| app_launcher · 124 | request | Por comando, enviar a representação ao processo responsável. |
| app_launcher · 131 | applicationShouldTerminate | Na intenção de término, notificar o canal antes de concluir. |
| app_launcher · 140 | finish | Consolidar estado, liberar indicador e exibir diagnóstico apenas quando aplicável. |
| surface · 15 | submit | Por atualização, validar dimensões e criar representação de imagem para a camada. |
| surface · 63 | revoke | Ao revogar, retirar a camada e encerrar recurso associado. |
| launcher_notices · 21 | opened | Callback de abertura chamado por ação do usuário em notificação. |
| launcher_notices · 24 | answered | Callback de resposta transporta identificador e escolha. |
| launcher_notices · 46 | text | Decodificar texto recebido por fragmentos de bytes válidos. |
| launcher_notices · 60 | receive | Por linha, interpretar aviso e atualizar conjunto de notificações. |
| launcher_notices · 86 | check | Reavaliar autorização ao ativar launcher. |
| launcher_notices · 90 | note | Consultar configuração assíncrona e atualizar preferência da aplicação. |
| launcher_notices · 100 | end | Encerrar fluxo e remover avisos pertencentes à sessão. |
| launcher_notices · 115 | follow | Consumir transições de notificação em sequência. |
| launcher_notices · 123 | remove | Retirar notificações pendentes e entregues do conjunto indicado. |
| launcher_notices · 129 | show | Solicitar autorização quando aplicável e apresentar conteúdo admitido. |
| launcher_notices · 149 | userNotificationCenter | Responder à apresentação de notificação em primeiro plano. |
| launcher_notices · 155 | userNotificationCenter | Por resposta, conferir sessão, identificador e ação antes do callback. |
| crash_report · 14 | receive | Acumular somente trechos relevantes de diagnóstico recebido. |
| crash_report · 33 | show | Criar painel de falha sob demanda. |
| crash_report · 50 | choose | Oferecer escolha de aplicativo ou documento após ação explícita. |
| crash_report · 69 | performClose | Encerrar modal sem novo processo de recuperação. |
| crash_report · 80 | path | Construir traçado da vista por atualização da representação. |
| installer/views · 44 | makeBody | Compor aparência do botão conforme estado da interface. |
| installer/views · 52 | sensitive | Classificar permissão para apresentação por identificador. |
| installer/views · 66 | row | Formatar uma linha de revisão. |
| installer/views · 79 | permissions | Agrupar permissões e controlar expansão por escolha. |
| installer/views · 107 | details | Compor vista de detalhes a partir dos metadados carregados. |
| installer/views · 199 | close | Encaminhar fechamento à janela. |
| dock_loading · 9 | begin | Instalar observador durante carregamento. |
| dock_loading · 21 | update | Por atualização ajustar indicador conforme política de ativação. |
| dock_loading · 45 | clear | Invalidar atenção e temporizador ao remover o indicador. |
| dock_loading · 58 | end | Remover observador e limpar estado uma vez. |
| frame_reader.h · 71 | aether_ios_init_receiver | Adquirir porta de recepção e liberar memória retornada pelo host. |
| frame_reader.h · 119 | aether_ios_recv_slot | Conferir mensagem de slot, direitos e metadados antes da entrega. |
| frame_reader.h · 156 | aether_bytes | Completar leitura parcial com relógio de prazo e espera de prontidão. |
| frame_reader.h · 173 | aether_header | Ler cabeçalho fixo pelo mesmo leitor de bytes. |
| frame_reader.h · 191 | aether_read_shm | Conferir modo e tamanho de memória compartilhada recebida. |
| frame_reader.h · 200 | aether_pixel_size | Calcular extensão de pixels dentro dos limites de painel. |
| frame_reader.h · 209 | aether_base_pixels | Converter área base conforme o alinhamento do contrato. |
| frame_reader.h · 216 | aether_base_size | Cruzar extensão base e tamanho real do arquivo. |
| frame_reader.h · 224 | aether_layer_valid | Validar números e limites por camada. |
| frame_reader.h · 237 | aether_packet_layers | Receber registros e direitos em conjunto, rejeitando contagens inválidas. |
| frame_reader.h · 366 | aether_packet_ios | Delegar variante IOSurface ao decodificador de camadas. |
| frame_reader.h · 370 | aether_packet | Delegar variante de pacote ao mesmo caminho de admissão. |
| frame_reader.h · 374 | aether_frame | Adaptar leitura de quadro ao formato comum. |

As inicializações adicionais de key_wrapping.swift:13–14 distinguem
criação e reabertura do proprietário. Em user_keys.swift:12,18 há
geração e reconstrução do conjunto. installer/installer.swift:93
inicializa os dados de origem. O cabeçalho e o leitor Rust exigem
controle diferencial de formato, limites e direitos. Conservar a
interpretação em cada ABI até provar uma fonte compartilhada sem
alterar o leitor. Sem execução de launcher, instalação ou janela.

### android_window.swift

A [revisão da entrada](revisao_window_inputs.md) e a
[revisão dos quadros](revisao_frames.md) permitem confrontar as duas
interfaces. desktopCanvas, desktopLayout e canvas usam auxiliares
locais de escala. A construção de geometria em 530 preenche um registro
de apresentação por camada. Não há razão demonstrada para duplicar no
Core as transições de AppKit. A oportunidade de convergência é validar
o mesmo protocolo com as fixtures Rust e Swift, incluindo perda de foco
e confirmações recebidas em ordem inversa.

| Arquivo · linha inicial | Operação | Custo por ocorrência e decisão |
| --- | --- | --- |
| android_window · 13 | destination | Por encaminhamento, limitar e interpretar destino web antes de sair da janela. |
| android_window · 37 | allowed | Conferir tipo do arquivo contra os tipos aceitos. |
| android_window · 59 | parseDesktop | Interpretar dimensões de desktop na abertura. |
| android_window · 80 | sampling | Selecionar amostragem conforme escala da apresentação. |
| android_window · 85 | desktopCanvas | Por mudança de área calcular tela lógica de desktop. |
| android_window · 87 | pixels | Arredondar e limitar pixels de cada eixo. |
| android_window · 93 | desktopRect | Projetar área do desktop no retângulo disponível. |
| android_window · 99 | desktopLayout | Atualizar geometria das camadas em transação sem animação implícita. |
| android_window · 114 | canvas | Calcular área útil na escala corrente. |
| android_window · 119 | bounded | Conter dimensões nos limites aceitos antes da conversão. |
| android_window · 128 | layout | Por alteração ajustar camada e conteúdo em uma transação. |
| android_window · 137 | shape | Obter proporção e limites do vídeo sem tocar na textura. |
| android_window · 144 | position | Limitar coordenadas à área da imagem. |
| android_window · 154 | keepsFiles | Decidir conservação de arquivos pelo tipo de ação. |
| android_window · 160 | release | Guardar instante do gesto que acabou de ocorrer. |
| android_window · 162 | consume | Retirar autorização de gesto uma vez dentro do prazo. |
| android_window · 179 | acceptsFirstMouse | Definir aceitação do primeiro clique da janela. |
| android_window · 189 | accepts | Conferir se a entrada está habilitada antes de encaminhar evento. |
| android_window · 201 | performKeyEquivalent | Por atalho, distinguir comando local e sequência enviada ao aplicativo. |
| android_window · 229 | typed | Obter composição pelo layout corrente de teclado. |
| android_window · 254 | strokes | Por texto, decidir sequência de teclas a emitir. |
| android_window · 276 | release | Liberar teclas equivalentes antes de admitir a nova sequência. |
| android_window · 277 | letter | Comparar formas de letra para evitar liberação duplicada. |
| android_window · 288 | scrollWheel | Por evento de roda, filtrar estado e encaminhar deslocamento. |
| android_window · 293 | scroll | Converter deslocamento e reter fração para movimento seguinte. |
| android_window · 307 | bits | Empacotar componente de movimento no formato de entrada. |
| android_window · 310 | keyDown | Por pressão conferir estado, atalhos e representação digitada. |
| android_window · 329 | keyUp | Retirar tecla mantida e registrar gesto quando aplicável. |
| android_window · 347 | mouseDown | Conferir área e iniciar sequência de toque. |
| android_window · 356 | mouseDragged | Atualizar posição do toque iniciado. |
| android_window · 363 | rightMouseDown | Entregar início de ação secundária pelo caminho local. |
| android_window · 364 | rightMouseUp | Finalizar ação secundária correspondente. |
| android_window · 365 | mouseUp | Concluir gesto e liberar estado antes de emitir a resposta. |
| android_window · 375 | cancel | Ao perder entrada, limpar teclas, ponteiro e autorização de gesto. |
| android_window · 388 | emit | Projetar coordenadas e encaminhar uma mensagem de entrada. |
| android_window · 410 | showAutomationWarning | Criar aviso de automação somente no modo correspondente. |
| android_window · 433 | sendFixtureScroll | Fixture injeta deslocamento e observa entrega. |
| android_window · 444 | sendFixtureEvent | Fixture injeta evento ou atalho pelo caminho AppKit. |
| android_window · 466 | accept | Por retorno de desenho, combinar conclusão e exibição antes de decidir. |
| android_window · 493 | after | Decidir nova tentativa após descarte. |
| android_window · 516 | learn | Atualizar estimativa por resultado de exibição. |
| android_window · 633 | warm | Quando necessário iniciar acompanhamento de tela para nova apresentação. |
| android_window · 645 | presentAgain | Por atualização elegível, voltar a codificar a base ativa. |
| android_window · 670 | learn | Usar resultado de apresentação para ajustar estimativa local. |
| android_window · 679 | coolDown | Invalidar atualização contínua quando termina a necessidade. |
| android_window · 684 | retryFrame | Após espera reenviar quadro pelo caminho correspondente à origem. |
| android_window · 697 | windowDidChangeOcclusionState | Por mudança de oclusão, escolher retirada ou adiamento. |
| android_window · 708 | withdrawCovered | Retirar quadro coberto e resolver pendências conforme visibilidade. |
| android_window · 741 | deferFrame | Programar nova avaliação de quadro em vez de sondar continuamente. |
| android_window · 789 | keepSize | Ao mudar tamanho, limitar medidas antes de persistir geometria. |
| android_window · 797 | main | Uma inicialização do processo de janela e da aplicação. |
| android_window · 852 | prepareHidden | Preparar janela inicialmente oculta, preservando medição da preparação. |
| android_window · 874 | sendSettingsLeft | Avisar saída dos ajustes pelo canal do Core. |
| android_window · 882 | settingsLeft | Atualizar estado de retorno dos ajustes antes do aviso. |
| android_window · 895 | observePages | Registrar canal de páginas e observar mensagens sem bloquear a fila principal. |
| android_window · 934 | placePages | Posicionar conteúdo de página de acordo com a área do aplicativo. |
| android_window · 943 | observeActions | Registrar canal de ações e descartar leitura inválida. |
| android_window · 968 | performAction | Por ordem recebida, verificar estado e gesto antes de executar um efeito. |
| android_window · 1109 | show | Preparar apresentação local de arquivo somente após conferir destino. |
| android_window · 1148 | openChosen | Encaminhar arquivo ao aplicativo escolhido. |
| android_window · 1153 | isArchive | Por arquivo, inspecionar início e metadados antes de classificá-lo. |
| android_window · 1164 | askInstaller | Exigir gesto e decisão de instalação antes de encaminhar pacote. |
| android_window · 1195 | installApk | Validar arquivo selecionado e abrir o instalador da mesma distribuição. |
| android_window · 1227 | share | Preparar itens de compartilhamento após conferir quantidade e posição. |
| android_window · 1260 | openSettings | Vincular abertura de ajustes ao gesto e ao estado de consentimento. |
| android_window · 1331 | askPermission | Uma folha de permissão por pedido aceito, com resposta explícita. |
| android_window · 1370 | chooseAccount | Uma seleção de conta por pedido, mantendo cancelamento distinto. |
| android_window · 1416 | chooseDocument | Por escolha de documento, selecionar painel conforme modalidade. |
| android_window · 1417 | reply | Enviar resultado de documento por canal de resposta. |
| android_window · 1439 | finish | Ao concluir painel, traduzir confirmação ou cancelamento em uma resposta. |
| android_window · 1463 | observe | Observar descritor de quadros e coordenar leitura com o ciclo de apresentação. |
| android_window · 1482 | awaitFirstFrame | Armar limite inicial e encerrar se nenhum quadro válido chegar. |
| android_window · 1667 | prepareRenderer | Preparar dispositivo, fila e pipelines uma vez antes do primeiro desenho. |
| android_window · 1696 | prepareWindow | Construir janela e camada com escala e avisos aplicáveis. |
| android_window · 1759 | showWindow | Mostrar e ativar somente quando autorizado pela fase de abertura. |
| android_window · 1773 | windowWillStartLiveResize | Atualizar estado ao começar redimensionamento interativo. |
| android_window · 1777 | windowWillExitFullScreen | Sinalizar transição de saída da tela cheia. |
| android_window · 1781 | windowDidFailToEnterFullScreen | Restaurar estado após tentativa frustrada de tela cheia. |
| android_window · 1783 | windowWillEnterFullScreen | Registrar transição de entrada em tela cheia. |
| android_window · 1789 | windowDidExitFullScreen | Concluir saída e atualizar geometria. |
| android_window · 1797 | windowDidChangeScreen | Por troca de tela reavaliar dimensões. |
| android_window · 1801 | applicationDidChangeScreenParameters | Recalcular após mudança dos monitores. |
| android_window · 1805 | windowDidEnterFullScreen | Ajustar tamanho após entrada em tela cheia. |
| android_window · 1809 | positionFrame | Alinhar camada e páginas com a geometria corrente. |
| android_window · 1819 | windowDidResize | Durante redimensionamento combinar escala, tamanho e cancelamento de entrada. |
| android_window · 1847 | requestLayout | Solicitar nova área apenas conforme estado e dimensão. |
| android_window · 1875 | reshape | Redefinir forma dentro dos limites da tela. |
| android_window · 1895 | place | Aplicar quadro admissível à janela. |
| android_window · 1907 | drainIosSlots | Por lote drenar registros IOSurface antes da resolução de textura. |
| android_window · 1936 | receive | Por pacote distinguir memória, camadas e superfície antes de preparar conteúdo. |
| android_window · 2141 | mapPixels | Mapear bytes e vincular tempo de vida ao buffer Metal. |
| android_window · 2153 | encode | Por desenho codificar pipeline e limites da região. |
| android_window · 2175 | encodeActiveBase | Selecionar codificador segundo a origem da base ativa. |
| android_window · 2181 | texture | Consultar textura por identidade e drenar registros se necessário. |
| android_window · 2187 | whole | Formar camada cobrindo a textura completa. |
| android_window · 2195 | prepareLayers | Preparar pipelines de composição fora do trabalho normal de desenho. |
| android_window · 2214 | mixes | Observar disponibilidade do misturador antes de compor. |
| android_window · 2222 | mixed | Por lote validar e preparar referências das camadas ativas. |
| android_window · 2239 | encodeIos | Por imagem IOSurface codificar acesso direto à textura. |
| android_window · 2266 | drawIos | Submeter alvo IOSurface e observar os dois sinais de apresentação. |
| android_window · 2316 | announceRead | Confirmar leitura apenas para o número de quadro elegível. |
| android_window · 2339 | drawNext | Agendar próximo desenho conforme ritmo estimado. |
| android_window · 2350 | draw | Escolher caminho de desenho conforme representação disponível. |
| android_window · 2359 | promote | Retirar frente da fila e avaliar próximo quadro ou trabalho pendente. |
| android_window · 2378 | overtake | Registrar quadro ultrapassado para posterior confirmação ordenada. |
| android_window · 2385 | draw | Por quadro construir comando e obter drawable, preservando tratamento de falha. |
| android_window · 2425 | observe | Relacionar retorno ao quadro pendente antes de tomar decisão. |
| android_window · 2438 | decide | Por resultado, decidir confirmação, retirada ou nova tentativa. |
| android_window · 2463 | presented | Ordenar recibos de ultrapassados e do quadro exibido antes da liberação. |
| android_window · 2595 | publishGeometry | Atualizar geometria anunciada junto da área de páginas. |
| android_window · 2611 | windowDidChangeBackingProperties | Adaptar escala ao mudar backing e cancelar entrada incompatível. |
| android_window · 2626 | windowDidBecomeKey | Restabelecer foco e conferir retorno de ajustes. |
| android_window · 2637 | windowDidResignKey | Ao perder foco desfazer estado de entrada. |
| android_window · 2641 | restoreWindow | Desminimizar e ativar janela existente. |
| android_window · 2649 | applicationShouldHandleReopen | Direcionar reabertura à restauração local. |
| android_window · 2657 | observeDock | Aguardar mensagens do dock e restaurar apenas após ordem reconhecida. |
| android_window · 2681 | applicationShouldTerminate | Delegar intenção de sair ao protocolo de fechamento. |
| android_window · 2686 | windowShouldClose | Resolver quadros visíveis, cessar entrada e solicitar encerramento. |
| android_window · 2710 | stopInput | Impedir novas mensagens de entrada e armar limite de saída. |
| android_window · 2722 | windowWillClose | Finalizar janela ao observar fechamento. |
| android_window · 2724 | finish | Cancelar observadores e encerrar apresentação e páginas antes da saída. |

Há tempos de preparação do renderer e da janela e acúmulo de tempo
de mapeamento. Manter distinção entre essas medidas e atraso até exibir.
Antes de alterar o fluxo, medir frequência de mensagens em rolagem,
redimensionamento e recuperação de oclusão. Não acrescentar registro
de nomes de arquivos, respostas de conta ou conteúdo de entrada.

### web_pages.swift

O grafo inclui funções locais e deixa de distinguir quatro sobrecargas
de webView. A fonte acrescenta cancelamento em 133, confirmação em 949,
finalização com consulta de dimensões em 954 e falha provisória em 967.
As inicializações em 63 e 100 vinculam a página aos receptores, 83
associa tarefa e identificador, 469 instala estado por página e 1099
conecta a vista à fonte de leitura. Não atribuir ao grafo cobertura de
despacho dos delegates WebKit.

| Arquivo · linha inicial | Operação | Custo por ocorrência e decisão |
| --- | --- | --- |
| web_pages · 25 | hitTest | Por evento converter ponto e confirmar região antes de escolher vista. |
| web_pages · 29 | acceptsFirstMouse | Definir aceitação inicial de clique. |
| web_pages · 37 | keyDown | Encaminhar pressão à vista apropriada. |
| web_pages · 38 | keyUp | Encaminhar liberação na mesma sequência. |
| web_pages · 40 | mouseDown | Entregar início do gesto de ponteiro. |
| web_pages · 41 | mouseDragged | Manter destino durante arrasto. |
| web_pages · 42 | mouseUp | Concluir gesto no destino existente. |
| web_pages · 43 | rightMouseDown | Tratar início do gesto secundário. |
| web_pages · 44 | rightMouseUp | Entregar fim do gesto secundário. |
| web_pages · 45 | scrollWheel | Encaminhar rolagem na região admitida. |
| web_pages · 48 | performKeyEquivalent | Despachar atalho apenas quando a vista tem o foco indicado. |
| web_pages · 64 | userContentController | Por mensagem do conteúdo verificar forma e entregar ao controlador. |
| web_pages · 102 | alive | Conferir se a operação assíncrona ainda pertence à página. |
| web_pages · 104 | webView | Ao iniciar tarefa, reter identidade e encaminhar apenas pedidos admissíveis. |
| web_pages · 137 | end | No encerramento cancelar trabalhos e invalidar sessão nativa. |
| web_pages · 142 | drop | Retirar trabalho vigente e cancelar pedido associado. |
| web_pages · 148 | fail | Propagar erro apenas para tarefa viva e liberar associação. |
| web_pages · 158 | head | Por resposta conferir campos antes de entregar cabeçalho. |
| web_pages · 178 | next | Por parte conferir vida da tarefa e finalizar uma única vez. |
| web_pages · 196 | go | Aplicar política da página antes da tarefa de carregamento. |
| web_pages · 212 | list | Interpretar lista de valores recebidos pelo pedido. |
| web_pages · 228 | custom | Normalizar nomes de campos para decisão local. |
| web_pages · 240 | asksFirst | Determinar se é necessária decisão anterior ao carregamento. |
| web_pages · 246 | send | Iniciar tarefa depois de concluir consulta assíncrona aplicável. |
| web_pages · 257 | cookies | Aplicar o estado de navegação autorizado à origem correspondente. |
| web_pages · 274 | keep | Concluir atualização assíncrona antes de retomar a tarefa. |
| web_pages · 287 | job | Encontrar trabalho corrente por identidade da tarefa. |
| web_pages · 289 | urlSession | Tratar mudança de destino com resposta final obrigatória. |
| web_pages · 292 | stop | Encerrar o redirecionamento recusado sem duplicar a conclusão. |
| web_pages · 314 | urlSession | Responder à entrega da resposta conforme o estado do trabalho. |
| web_pages · 324 | urlSession | Entregar parte de conteúdo somente ao trabalho ativo. |
| web_pages · 328 | urlSession | Resolver término ou erro e retirar associação. |
| web_pages · 483 | view | Criar configuração e WebView sob demanda por página. |
| web_pages · 518 | block | Aplicar regras de conteúdo antes da exibição. |
| web_pages · 525 | connects | Cruzar admissão global com a opção local de rede. |
| web_pages · 527 | reaches | Conferir alcance de navegação da página. |
| web_pages · 530 | follows | Solicitar decisão de continuação e devolver seu resultado. |
| web_pages · 536 | scripts | Selecionar scripts conforme a configuração da página. |
| web_pages · 539 | add | Atualizar scripts do controlador somente ao configurar conteúdo. |
| web_pages · 573 | layout | Reposicionar a vista considerando foco e área disponível. |
| web_pages · 575 | number | Extrair componente numérica da geometria local. |
| web_pages · 596 | focus | Ajustar primeiro respondente quando a vista está ativa. |
| web_pages · 609 | holds | Conferir posse geométrica do ponto. |
| web_pages · 611 | give | Entregar evento ao destinatário após ajustar foco. |
| web_pages · 630 | drop | Finalizar gesto pendente na mudança de destino. |
| web_pages · 638 | userContentController | Encaminhar mensagem por página ao canal correspondente. |
| web_pages · 645 | picture | Uma captura assíncrona por região de página solicitada. |
| web_pages · 669 | visualState | Confirmar estado visual após concluir captura. |
| web_pages · 681 | receive | Despachar comando identificado para a página viva. |
| web_pages · 707 | part | Extrair componente de cor na configuração visual. |
| web_pages · 720 | answer | Entregar resposta à operação identificada e consumir pendência. |
| web_pages · 735 | load | Preparar navegação ou conteúdo fornecido conforme a origem. |
| web_pages · 773 | deny | Comunicar recusa de navegação. |
| web_pages · 778 | refuse | Comunicar recusa da operação correspondente. |
| web_pages · 783 | command | Encaminhar ação de navegação ou manutenção à instância. |
| web_pages · 799 | end | Encerrar respostas e remover tratadores, carregamento e vista. |
| web_pages · 816 | tell | Enviar evento sem esperar resposta síncrona. |
| web_pages · 822 | ask | Registrar uma resposta pendente por identificador de solicitação. |
| web_pages · 832 | cancelFetch | Retirar pendência cancelada antes de avisar o consumidor. |
| web_pages · 837 | changed | Consultar estado visual ou histórico quando houver alteração. |
| web_pages · 856 | state | Atualizar representação do histórico e comunicar posição. |
| web_pages · 874 | moved | Conferir mudança de página antes de atualizar estado. |
| web_pages · 885 | samePage | Comparar páginas na representação definida. |
| web_pages · 887 | bare | Calcular forma usada na comparação de navegação. |
| web_pages · 893 | webView | Por tentativa de navegação obter decisão antes de liberar transição. |
| web_pages · 909 | decide | Aplicar escolha recebida uma vez à continuação pendente. |
| web_pages · 927 | webView | Conferir resposta de navegação antes de prosseguir. |
| web_pages · 944 | webView | Marcar navegação provisória no evento inicial. |
| web_pages · 965 | webView | Ao falhar navegação, delegar ao caminho comum de erro. |
| web_pages · 971 | failed | Registrar categoria de falha e notificar o consumidor. |
| web_pages · 1003 | webViewWebContentProcessDidTerminate | Notificar término inesperado do processo de conteúdo. |
| web_pages · 1011 | webView | Tratar pedido de nova janela segundo a política de navegação. |
| web_pages · 1018 | webView | Encaminhar solicitação de entrada a diálogo sob controle do host. |
| web_pages · 1028 | webView | Mostrar aviso e completar a chamada. |
| web_pages · 1033 | webView | Apresentar confirmação e devolver escolha. |
| web_pages · 1039 | dialog | Coordenar resposta e folha de diálogo sem concluir duas vezes. |
| web_pages · 1059 | webView | Tratar pedido de seleção de arquivo pela política disponível. |
| web_pages · 1065 | webView | Entregar decisão explícita sobre captura de mídia. |
| web_pages · 1117 | isFile | Classificar origem de arquivo antes da navegação. |
| web_pages · 1119 | inward | Transformar representação de dados recebida na fronteira local. |
| web_pages · 1125 | inward | Transformar texto de entrada segundo o mesmo contrato. |
| web_pages · 1131 | outward | Adaptar representação de saída para o interlocutor. |
| web_pages · 1138 | catching | Limitar operação de registro de esquemas ao ciclo correspondente. |
| web_pages · 1140 | free | Callback local da preparação de tratamento de esquemas. |
| web_pages · 1146 | json | Validar representação JSON antes da serialização. |
| web_pages · 1154 | object | Interpretar mensagem JSON recebida. |
| web_pages · 1158 | shows | Conferir se a origem é exibível no modo corrente. |
| web_pages · 1164 | device | Classificar destino local antes da decisão de acesso. |
| web_pages · 1182 | reaches | Aplicar política da coleção de páginas ao destino. |
| web_pages · 1187 | layout | Por atualização reposicionar páginas na área da janela. |
| web_pages · 1193 | whose | Escolher página que contém o ponto. |
| web_pages · 1199 | pointer | Encaminhar ponteiro ao destinatário ou guardar operação pendente. |
| web_pages · 1227 | take | Entregar ações pendentes à página indicada. |
| web_pages · 1229 | near | Conferir proximidade ao ponto esperado para a ação. |
| web_pages · 1254 | picture | Coordenar capturas de várias vistas antes da composição final. |
| web_pages · 1278 | read | Receber e recompor registros completos antes de interpretar mensagem. |
| web_pages · 1310 | prepare | Preparar bloqueios do controlador antes da admissão. |
| web_pages · 1313 | block | Montar representação das regras para compilação. |
| web_pages · 1317 | mine | Compilar grupos de filtros antes de habilitar o uso. |
| web_pages · 1350 | receive | Por mensagem identificar página, criar, atualizar ou remover estado. |
| web_pages · 1361 | cookies | Completar operação de dados de navegação antes de responder. |
| web_pages · 1390 | goes | Conferir correspondência de domínio na operação autorizada. |
| web_pages · 1399 | send | Serializar e transmitir registro limitado sem misturar respostas. |
| web_pages · 1428 | stop | Encerrar páginas, canal e fonte de leitura uma única vez. |
| web_pages · 1450 | start | Entrada FFI cria controlador para a janela viva. |
| web_pages · 1457 | layout | Entrada FFI converte coordenadas da janela ao layout de páginas. |
| web_pages · 1463 | pointer | Entrada FFI recebe evento emprestado durante a chamada. |
| web_pages · 1469 | picture | Entrada FFI entrega captura por conclusão assíncrona. |
| web_pages · 1477 | stop | Entrada FFI termina controlador ao fechar a janela. |

A conclusão assíncrona exige conferir se a página e o trabalho continuam
ativos. Separar fila de interface, entrega da resposta e captura visual.
A medição proposta é por pedido concluído ou cancelado, sem conteúdo,
endereços, identificadores de navegação ou dados de formulários. Manter
controles de recusa, destruição durante carregamento, resposta tardia,
perda do processo de conteúdo e cancelamento do gesto. Não há prova de
equivalência com Android pela leitura do delegate.

### Metal e montagem

| Fonte em macos | Operação | Custo e limite |
| --- | --- | --- |
| metal/compose.metal | corner · 18 | Por vértice, projetar posição e coordenada da origem conforme o registro preparado em metal/mod.rs. |
| metal/compose.metal | fill · 24 | Por fragmento sólido retornar a cor sem buscar textura. |
| metal/compose.metal | paint · 28 | Por fragmento de imagem, amostrar textura e combinar opacidade e cor. Manter o ensaio de mesclagem e recorte. |
| thread_pointer/cell.S | aether_guest_tp · 9 | Armazenamento por thread inicializado pelo carregador. Não compartilhar estado mutável entre sessões. |
| thread_pointer/cell.S | aether_current_tls_cell · 20 | Resolver célula da thread chamadora. Distinguir primeira resolução de acesso repetido. |
| thread_pointer/cell.S | aether_guest_tp_descriptor · 33 | Fornecer o descritor do modelo ao adaptador de estratégia. |
| thread_pointer/bridge_frame.S | aether_save_frame · 4 | Macro de preservação sem custo de despacho adicional. O código gerado é parte do custo por acesso. |
| thread_pointer/bridge_frame.S | aether_restore_frame · 41 | Repor o estado na mesma sequência de execução. Não eliminar preservação por resultado parcial. |
| thread_pointer/slot.S | aether_tls_slot_bridge | Combina as macros e o acesso à célula corrente, usado pelo adaptador de ponteiro. |
| thread_pointer/slot.S | aether_x18_bridge | Usa o mesmo quadro com a célula lógica de x18, sem misturar os dois estados. |
| thread_pointer/probe.S | tls_snap · 7 | Capturar estado do ensaio antes e depois de cada acesso. |
| thread_pointer/probe.S | tls_case · 54 | Gerar 20 casos de preservação da ABI, sem tratá-los como execuções realizadas. |
| thread_pointer/probe.S | aether_probe_spin · 202–212 | Delimitar trecho próprio de espera do ensaio. |
| thread_pointer/check.S | aether_tls_check · 5–24 | Consumir valores preservados depois da operação de teste. |
| thread_pointer/check.S | tls_snapshot · 27 | Macro de captura usada pela fixture de regressão. |
| thread_pointer/check.S | aether_tls_snapshot · 85–161 | Observar registradores e indicadores antes e depois do acesso próprio. |
| thread_pointer/variants.S | frame_save · 3 e frame_restore · 37 | Par de macros do ensaio de variantes. Conferir paridade com a referência sem introduzir dependência no caminho de produção. |
| thread_pointer/variants.S | aether_tls_pthread_bridge · 75 | Variante de medição do acesso via pthread. |
| thread_pointer/variants.S | aether_bench_frame · 92 | Isolar custo do quadro na medição por componente. |
| thread_pointer/variants.S | aether_bench_accessor · 104 | Isolar o custo de acesso. |
| thread_pointer/variants.S | aether_bench_thunk · 118 | Medir a operação intermediária separadamente da preparação. |

### Conferência e limites da rodada

A conferência em `7e2cb2a6` encontrou 722 posições originais com os
nomes e multiplicidades esperados, 210 definições Rust adicionais e 169
funções com atributo de teste nas linhas registradas. Os 318 nós das
tabelas Swift e C foram contados separadamente. Primeira consulta de
conferência misturou 305 linhas Swift com os auxiliares Rust. Corrigido
o delimitador por seção e repetida a verificação sem mudar as filas.

GitNexus em `7f4b1b22` não resolveu doze definições Rust com a mesma
combinação de arquivo, nome e proximidade de até quinze linhas.
A fonte inclui quatro callbacks de janela, probes, três funções de
processo, uma variante de published_jit e três implementações WaitChild.
Os nós do grafo incluem também closures e protótipos externos. A diferença
não equivale a código morto. O único arquivo de src/platforms divergente
da base do grafo nessa conferência era iosurface_hub/mod.rs.

A leitura e os pilotos não aprovam a pasta. A comparação histórica por
nome ainda exige recibos de relações atualizados, relatório incremental
e revisão independente. Sobreposições de geometria e entrada entre
Swift e Rust precisam de prova de paridade antes de qualquer migração
ao Core. A restauração de portas após criação continua pendente. Não
foram executados Cargo, regressão integral, M00 ou benchmarks pelo
responsável deste recorte. Não há ganho de tempo declarado a partir da
redução de alocações.

### Plano pendente · restauração de portas após spawn

Proposta para decisão do Core, sem mudança de comportamento nesta rodada.
Os dois chamadores reais aplicam `?` antes de construir Spawned::Posix
e ViewProc::Posix. Portanto, transformar diretamente uma restauração
malsucedida em retorno de erro pode deixar sem proprietário um filho
que já começou. A mudança exige definir como a sessão encerra ou
recupera o estado do processo que fez o lançamento.

1. Em piloto com operações simuladas, separar resultado do lançamento,
   da restauração e da limpeza. Exercitar as quatro combinações de
   sucesso e falha das duas primeiras chamadas. Registrar ordem e posse
   dos recursos, sem imprimir identificadores de portas ou ambiente.
2. Após sucesso do lançamento, transferir o PID imediatamente a um
   proprietário local, antes de qualquer saída por falha. Sem sucesso
   não construir um identificador de filho nem enviar sinal. Preservar
   o erro original se a restauração também falhar.
3. Se a restauração falhar, impedir nova troca de portos na seção
   coordenada até decisão de recuperação. O mutex atual só alcança
   participantes deste caminho. Verificar os demais lançamentos do
   Core antes de aceitar essa barreira como suficiente.
4. No caso com filho criado, consultar estado sob posse exclusiva. Se
   terminou, recolher uma vez. Se estiver confirmado vivo, solicitar
   término e recolher com prazo. Se a consulta falhar, não enviar sinal
   por suposição. O plano de sessão deve manter a posse até resolver
   coleta ou falha terminal. Não assumir que Drop confirma o término.
5. Validar no host isolado limpeza dos atributos, direitos e memória da
   consulta original separadamente. Confirmar em ANGLE e na janela
   ausência de segundo lançamento enquanto houver estado indeterminado.
   Preservar controles de término concorrente e prazo vencido. Não
   aplicar a mudança sem definir destino da posse no erro de coleta.

A revisão histórica também diferencia publicações privadas, quadro
retido e retirada aguardando apresentador. A ausência de uma chave no
mapa não prova que o direito em pending_forward possa ser liberado.
O teste deve exercitar registro, retirada, quadro ainda vivo, eventual
troca de apresentador e destruição, observando uma entrega ou liberação
por direito. Uma política de descarte antecipado depende dessa prova.

### Integração proposta com a supervisão existente

- ANGLE passa por `direct/mod.rs:131–185`. A thread de
  `angle::acquire` retorna ao join do provedor e o resultado passa por
  `operation.and(release)` e `domain.supervise`. É preciso preservar
  evidência da falha de restauração mesmo quando operation já falhou.
  Usar o diagnóstico da sessão antes da combinação dos resultados,
  identificando a fase de falha e o resultado de coleta, sem portas,
  ambiente ou argumentos. O incidente deve reprovar o caso positivo.
- A janela passa por `direct/presenter/window.rs:188,221–242`.
  Falha de restauração não é uma desconexão normal após apresentação.
  Não converter a falha em GONE, nem sinalizar ocioso ou pronto.
  O supervisor deve iniciar o encerramento da operação, reter o
  proprietário e transmitir o erro a quem aguarda o lançamento.
- Em ambos os caminhos guardar SpawnedProc desde o sucesso do spawn.
  Se a recuperação não puder acabar no adaptador, transportar o
  proprietário junto da falha até o supervisor, antes da conversão em
  io::Error. Reutilizar WaitChild, try_wait e wait_for_exit para a
  observação com o prazo já fornecido por `session.drain_timeout` ou
  `self.timeout`. As rotinas terminate_child e terminate_observed hoje
  recebem Child. Avaliar extensão local ao contrato WaitChild somente
  se os dois tipos puderem preservar a mesma confirmação de vida, a
  sinalização ao filho observado e a coleta exclusiva por waitpid.
  Uma falha de sinalização exige nova consulta, sem declarar coleta.
  No esgotamento do prazo conservar a responsabilidade no supervisor
  até confirmar a coleta, sem perder o diagnóstico inicial.
- Exigir de ambos os consumidores ausência de resposta
  positiva, uma única observação terminal por filho, nenhuma nova
  sinalização depois dela, cancelamento observável da sessão e nenhum
  novo lançamento com estado de portas indeterminado. Injetar falha de
  restauração simultânea a erro da operação principal, saída precoce,
  interrupção da espera, consulta recusada, sinal recusado e estouro
  do prazo. A escolha de recuperação do processo hospedeiro permanece
  aberta. Esta proposta não autoriza alteração automática do runtime.

Como controle do comportamento atual,
`run-20261230-160638.cH15AyiK` executou com código zero os quatro
testes de `display_owners.DisplayOwners.test_hub`, `posix_watch`
e `posix_cleanup` em tests.reconstrucao. Eles cobrem a distribuição
das funções e as corridas de observação e limpeza existentes. A injeção
de falha de restauração proposta acima ainda não foi executada.
