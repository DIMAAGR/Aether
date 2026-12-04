# AET-011 — Provar a entrada de um processo ELF dinâmico

**Estado** — Concluída.

**Dependências** — [AET-004](004-referencia-android-16k.md), [AET-008](008-importacao-elf.md), [AET-009](009-abi-arm64.md).

## Entrega

Investigar a entrada de um executável Android com argumentos, ambiente e vetor auxiliar.

## Critérios de conclusão

- [x] Registrar os dados de entrada e a cadeia de bibliotecas exigidos por uma fixture própria.
- [x] Executar a entrada com resultado conhecido e diagnosticar uma dependência de inicialização ausente.

[Referência de escopo](../docs/research/art.md)

## Resultado no macOS ARM64 e no Android de referência

O PIE e seu intérprete são ELF64 AArch64, alinhados a 16 KiB, compilados com o NDK r28c para API 35. Ambos dispensam CRT, libc, relocações de entrada e bibliotecas em `DT_NEEDED`. O PIE declara em `PT_INTERP` o caminho absoluto do intérprete da fixture. As quatro execuções usam o mesmo driver diferencial de hashes da AET-005. [Fontes e build](../tests/fixtures/process-entry) · [Hashes](../tests/fixtures/process-entry/sha256.lock)

No Mac, o Aether mapeia os dois ELF, monta a pilha RW com guardas nas duas pontas e entrega o SP alinhado a 16 bytes ao `e_entry` do intérprete. Esse código ARM64 encontra `AT_ENTRY` e chama a entrada do PIE. No Android, o runner chama `execve` com os mesmos argumentos e ambiente e o kernel fornece a pilha. A fixture confere `argc`, `argv`, `envp`, os terminadores e seis entradas auxiliares. Ela cruza `AT_PHDR`, `AT_PHENT`, `AT_PHNUM` e `AT_ENTRY` com o ELF carregado, verifica `AT_PAGESZ=16384` e a assinatura ELF em `AT_BASE`. [Código da medição](../tests/fixtures/process-entry/entry.c)

| Caso | argv[1] | Única variável de ambiente | Aether | Android |
| --- | --- | --- | --- | --- |
| entry_arg1 | 1 | AETHER_PROBE=5 | 40 | 40 |
| entry_arg2 | 2 | AETHER_PROBE=5 | 45 | 45 |
| entry_env7 | 1 | AETHER_PROBE=7 | 42 | 42 |
| entry_missing | 1 | AETHER_PROBE=5 | Caminho do intérprete ausente no catálogo | execve devolveu ENOENT com o PIE presente e o intérprete ausente |

O valor de sucesso é `30 + 5 × argumento + valor do ambiente`. O intérprete próprio reconhece uma entrada auxiliar privada que permite devolver o controle ao driver no Mac. No Android ele encerra o processo e o pai recolhe o status com `waitpid`. O Aether consultou as proteções no kernel durante a carga e confirmou a liberação das três reservas. A equivalência demonstrada cobre os campos consumidos e o resultado. O perfil da pilha, o término cooperativo e o conjunto reduzido de entradas auxiliares limitam a generalização para outros executáveis. [Resultados por caso](../tests/differential/resultados/aet-012-android15-16k.json)

Para reproduzir somente a prova de entrada, rode `tests/differential/run.sh entry_arg entry_env entry_missing`. O modo `process` pertence ao driver de testes.
