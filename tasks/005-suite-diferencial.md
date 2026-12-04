# AET-005 — Comparar a fixture ELF com Android

**Estado** — Concluída em 4 de dezembro de 2026.  
**Dependências** — [AET-002](002-execucao-elf-minima.md), [AET-004](004-referencia-android-16k.md).

## Entrega

Criar a primeira execução reproduzível da suíte diferencial para a função ARM64.

## Critérios de conclusão

- [x] Executar os mesmos casos e comparar retornos, registrando a menor reprodução e os artefatos usados.
- [x] Distinguir divergência, teste não executado e equivalência observada.

## Resultado

A [suíte diferencial](../tests/differential/README.md) executa as mesmas bibliotecas ELF no Aether e no [Android de referência](004-referencia-android-16k.md). Ela roda fora de `cargo test`, por `tests/differential/run.sh`, e reaproveita o emulador quando ele já está iniciado.

**Como cada caso roda:**

- O driver envia o mesmo arquivo aos dois lados e confere o SHA-256 no host, no Aether (linha `sha256:` da CLI) e no dispositivo (`sha256sum`). Se os hashes não coincidirem, o caso não é executado.
- No Mac, roda `aether call` ou `aether probe`.
- No Android, roda o runner [`aether-ref`](../tests/differential/runner/aether_ref.c). Ele carrega a biblioteca pelo linker do Android (`dlopen`) num processo filho e lê as proteções efetivas em `/proc/self/maps`. Ele também registra o retorno, a falta com `si_code`, a proteção da pilha e a liberação após `dlclose`, no mesmo formato da CLI.

**O que a comparação considera:**

- o resultado: retorno, sinal ou rejeição;
- o tamanho do mapeamento e as regiões e proteções relativas à base;
- a liberação.

As mensagens de cada lado ficam no resultado, mas não entram na comparação.

Os casos estão em [`cases.tsv`](../tests/differential/cases.tsv). Cada um tem a classificação esperada, e as diferenças conhecidas exigem o par exato de resultados e uma referência. O resultado desta tarefa está em [`resultados/aet-005-android15-16k.json`](../tests/differential/resultados/aet-005-android15-16k.json).

### Casos e classificação

Resumo: 18 equivalentes, 4 diferenças conhecidas, 1 divergência e 1 não executado.

| Caso | Origem | Aether | Android | Classificação |
| --- | --- | --- | --- | --- |
| `combine_2_5` | M00 | `2005` | `2005` | Equivalente |
| `combine_5_2` | M00 | `5002` | `5002` | Equivalente |
| `combine_neg` | M00 | `-6958` | `-6958` | Equivalente |
| `trap` | M00 | `SIGTRAP` | `SIGTRAP` | Equivalente |
| `probe_42` | M00 | `42` | `42` | Equivalente |
| `probe_control_7` | M00 | `7` | `7` | Equivalente |
| `missing_symbol` | M00 | rejeitado | rejeitado | Equivalente |
| `elf_4k` | M00 | rejeitado | rejeitado | Equivalente |
| `truncated` | M00 | rejeitado | rejeitado | Equivalente |
| `wrong_abi` | M00 | rejeitado | rejeitado | Equivalente |
| `probe_apk` | M00 | — | — | Não executado |
| `data_sum` | AET-006 | `50` | `50` | Equivalente |
| `data_add_2` | AET-006 | `42` | `42` | Equivalente |
| `data_add_neg` | AET-006 | `0` | `0` | Equivalente |
| `bss_nonzero` | AET-006 | `0` | `0` | Equivalente |
| `bss_fill_3` | AET-006 | `24576` | `24576` | Equivalente |
| `bss_fill_neg` | AET-006 | `-8192` | `-8192` | Equivalente |
| `rodata_read` | AET-006 | `23130` | `23130` | Equivalente |
| `rodata_write` | AET-006 | `SIGBUS` | `SIGSEGV` | Conhecida ([R01](../docs/research/registro.md)) |
| `text_write` | AET-006 | `SIGBUS` | `SIGSEGV` | Conhecida (R01) |
| `data_execute` | AET-006 | `SIGBUS` | `SIGSEGV` | Conhecida (R01) |
| `segment_wx` | AET-006 | rejeitado | rejeitado | Equivalente |
| `segment_no_read` | AET-006 | rejeitado | `50` | Conhecida ([AET-006](006-segmentos-e-protecoes.md#permissões-incompatíveis)) |
| `stack_exec` | AET-006 | rejeitado | `50` | **Divergente** |

### O que a comparação mostrou

- **Memória.** Em todos os casos que mapearam dos dois lados, o tamanho e as regiões coincidem: `r--`, `r-x` e `rw-` nas mesmas páginas de 16 KiB. Nas bibliotecas com BSS, os 114688 bytes também coincidem, assim como a liberação completa do intervalo ao fim. O Android mantém a pilha em `rw-`.
- **Faltas.** O `SIGTRAP` do `brk` coincide (`TRAP_BRKPT`, no endereço `+0x4268` da imagem). Os três acessos contra a proteção geram `SIGSEGV` com `SEGV_ACCERR` no Android, nos endereços `+0x3b8`, `+0x44a8` e `+0x84c0`, e `SIGBUS` no Aether. Isso confirma por execução a diferença que a AET-006 havia previsto pela leitura do código-fonte.
- **Rejeições.** Os dois lados recusam o símbolo ausente, o ELF truncado, a ABI x86-64 e o segmento `W+E`. O motivo coincide em todos, menos no ELF de 4 KiB: o Aether recusa pelo alinhamento antes de mapear, e o Android falha depois do mapeamento com `empty/missing DT_HASH/DT_GNU_HASH`, porque os segmentos de 4 KiB não ficam onde as tabelas dinâmicas esperam.
- **Segmento sem `PF_R`.** O Android carrega e mapeia o código como somente execução (`--x`), e a chamada devolve `50`. O Aether recusa por decisão do recorte da AET-006. Fica registrado como diferença conhecida.
- **`PT_GNU_STACK` com `PF_X`.** O Android carrega a biblioteca, ignora o pedido de pilha executável (a pilha continua `rw-`) e devolve `50`. O Aether recusa. Essa regra de admissão não tinha comparação registrada, por isso fica como **divergência**, sem alteração na fixture nem na classificação. A decisão sobre aceitar e ignorar o pedido, como o Android, fica registrada como questão aberta ([Q10](../docs/research/registro.md#questões-abertas)).
- **Não executado.** A carga a partir do APK depende do caminho de app Android (M05) e continua sem comparação.

### Reprodução e determinismo

Duas execuções seguidas com o mesmo emulador produziram JSONs idênticos. O JSON não grava PIDs nem endereços absolutos. Sem dispositivo, os casos ficam como `nao-executado` e a suíte falha. Com o `reference.lock` divergente, o `run.sh` para antes de executar.

| Item | Valor |
| --- | --- |
| Revisão do Aether | `12ecd2d` |
| Runner Android | `aether-ref`, NDK r28c, API 35, PIE, `max-page-size=16384`, SHA-256 `495436a0fefc916b0dd0a45f8f51577ff7931b488158987e0daafc0b5710f96c`, build reproduzível |
| Referência | [AET-004](004-referencia-android-16k.md), `emulator-5584` |
| Suíte convencional | `cargo test --all-targets` continua com 60 testes e não executa a diferencial (`test = false` no `Cargo.toml`) |

### Limitações

- A comparação cobre bibliotecas sem dependências. Relocações, imports e TLS entram nas próximas tarefas do M01, com casos novos nesta suíte.
- Faltas do código convidado são comparadas pelo sinal. O `si_code` só aparece do lado Android, porque o Aether ainda não trata sinais do convidado (M02).

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
