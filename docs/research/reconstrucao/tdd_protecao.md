# AET-243 · Ordem dos efeitos de mprotect

28/12/2026, árvore de 90578167 com a migração ELF e sockets, macOS 27.0 Apple Silicon, rustc 1.100.1. O alvo lib usa keystore. Reproduzir cada linha com `evidence-run python3 -B tools/architecture/focused.py ID`. Os sufixos abaixo identificam registros privados `run-20261228-*` com as duas saídas e o código de saída.

| Prova nova | Red | Green | Refactor |
|---|---|---|---|
| R243-PROT | 163552.B7NAakc4, 101. A página seguinte sem arquivo devolveu Pending em vez do EACCES do prefixo | 163710.YxOSaAEQ, 0 | 164024.EgaC7Ycx e 164111.wYWRtX6i, 0 |
| R243-OWNERS | 163705.2miFcNyk, 101. Três famílias no mesmo arquivo | 164024.nuSTYwU0, 0 | 164109.48Ajdzva, 0 |

**Falha independente.** 163619.j8iXr6HM falhou na compilação. A [chave de cache](tdd_elf.md) ainda incluía o caminho antigo. Não há resultado do caso nessa tentativa. A última compilação do teste da biblioteca preserva 11 avisos.

**Contrato.** A fixture monta dois registros contíguos de 16 KiB sem mapear memória do host. O primeiro é um arquivo executável que recusa a transição. O segundo representa código tardio sem arquivo. Consultado sozinho, o segundo precisa falhar. O pedido conjunto precisa devolver o primeiro errno sem iniciar a selagem seguinte. Rust avaliava as duas expressões do array antes de entrar no laço. O operador `?` propagava Pending e deixava passar o errno negativo contido em Ok. Agora o percurso avalia o prefixo, a página e a cauda em ordem, parando em qualquer recusa. Isso não desfaz um prefixo já efetivado.

**Escopo.** O despacho continua em AddressSpace. `syscalls/map.rs` cuida da posse dos intervalos, `protection.rs` das transições e `advice.rs` do descarte, materialização, sincronização e nome. O teste com syn confere o agrupamento dos métodos, não demonstra W^X. A combinação de registros é interna do Aether, sem equivalente direto em um aparelho Android. Permanecem pendentes as provas externas sobre permissões de páginas, compatibilidade e os controles do host. Não se executou legado.
