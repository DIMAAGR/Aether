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
