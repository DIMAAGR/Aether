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
