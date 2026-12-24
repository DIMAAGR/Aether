# Roteiros de memória Linux (AET-015)

Cada roteiro roda nos dois lados da suíte diferencial: no Android, por
syscalls cruas (`aether-ref linux-memory`); no Mac, pela fronteira
`aether::linux::syscall` (`differential linux-memory`). Nenhum endereço é
impresso: os passos citam resultados anteriores por rótulo.

Uma linha por passo, `rótulo operação argumentos...`, e `#` inicia comentário.

| Operação | Argumentos | Linha observada |
| --- | --- | --- |
| `pagina` | — | tamanho de página do convidado |
| `mmap` | endereço, tamanho, proteção, flags, fd, offset | `endereco`, `endereco fixo` ou `erro N` |
| `mprotect` | endereço, tamanho, proteção | `0` ou `erro N` |
| `munmap` | endereço, tamanho | `0` ou `erro N` |
| `mremap` | origem, tamanho antigo, tamanho novo, flags, destino | `endereco`, `endereco fixo` ou `erro N` |
| `nomeia` | endereço, tamanho | `prctl(PR_SET_VMA, PR_SET_VMA_ANON_NAME, …, "aether")` |
| `protecao` | endereço | proteção efetiva da página ou `ausente` |
| `escreve` | endereço | grava 0x5a |
| `le` | endereço | valor do byte |
| `grava32`, `grava64` | endereço, valor | grava a palavra |
| `chamada` | número, até cinco argumentos | resultado da syscall ou `erro N` |

Valores: decimal, `0x…`, `-1` ou `@rótulo[+deslocamento]`. O `retorno` do caso
é o `-errno` da última syscall do roteiro, ou 0 em sucesso.

O roteiro da AET-016 usa set_tid_address e compara o retorno ao gettid real da thread inicial, normalizado para independer do PID da execução.

`file.txt` usa uma cópia do próprio roteiro como arquivo publicado. A transformação `pagina-arquivo` preserva o roteiro e cria um marcador de dados no offset 16384. O Aether publica o arquivo sob um nome convidado explícito, e o runner Android abre a cópia conferida por SHA-256. O caso compara F_GETFD, F_GETFL, fstat, cursores, offsets, acesso depois de close e proteções efetivas.

`futex.txt` anexa duas threads ao mesmo dispatcher. A referência usa clone e o kernel Android para comparar identidades, espera relativa, wake e clear_child_tid. `entropy.txt` compara o comprimento e os efeitos de getrandom sem gravar as amostras no relatório. `entropy_device.txt` verifica fstat e fstatat dos dispositivos virtuais urandom/null (tipo caractere, tamanho zero), leitura de urandom sem imprimir bytes, EOF de null, EFAULT ao escrever metadata em endereço inválido, EINVAL em readlink de dispositivo direto e EBADF após close. A projeção Aether continua somente leitura.

- `file_lookup.txt` cobre `O_PATH`, `newfstatat`, `AT_EMPTY_PATH`, `readlinkat` de `/proc/self/fd`, truncamento e resultado após fechar o descritor.
- `file_rx.txt` mapeia uma página RX do Native Probe por offset, fecha o descritor, confirma a guarda e a proteção efetiva, executa a função e desmapeia a página. A suíte valida separadamente o SHA-256 da biblioteca.
- `file_concurrent.txt` usa dois descritores independentes do mesmo arquivo em threads concorrentes e valida a ordenação de duas leituras do relógio monotônico de baixa resolução.
- `signal_context.txt` executa `ldr x0, [x0]` com endereço nulo. O handler observa a pilha alternativa, a máscara e o PC, avança o contexto uma instrução e faz o retorno carregar 42. A prova verifica a restauração da máscara e o relato do sinal por `waitpid` em um filho sem handler.

- `remap_grow.txt` verifica crescimento anônimo no lugar, mudança com a página seguinte ocupada, preservação dos bytes e das proteções, extensão zerada e erros por origem desalinhada ou já desmapeada.
- `file_parts.txt` compara, sobre um arquivo comum, `readv` e `preadv` com parte vazia, sem partes e com partes demais, `ppoll` sempre pronto, `fadvise64` com conselho e tamanho inválidos, os ioctls de terminal que `isatty` usa e o resultado de cada uma após fechar o descritor.
