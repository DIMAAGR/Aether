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

Valores: decimal, `0x…`, `-1` ou `@rótulo[+deslocamento]`. O `retorno` do caso
é o `-errno` da última syscall do roteiro, ou 0 em sucesso.

O roteiro da AET-016 usa set_tid_address e compara o retorno ao gettid real da thread inicial, normalizado para independer do PID da execução.
