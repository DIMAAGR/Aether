# AET-207 — Aether Natural CLI, Profiler CLI e autocomplete contextual

**Estado** · Implementada e verificada na `0.23.0+158` (`ADR 112`; teste ao vivo de `fish` pendente de binário no host; M00 pendente no fechamento do marco) · marco M07.5 (entrega independente em paralelo à [AET-206](206-recuperacao-desempenho.md)) · iniciada em 25/12/2026 sobre `0.22.18+157`.

**Versão alvo** · `0.23.0+158` (MINOR conforme [ADR 078](../docs/decisions/decisoes.md), nova capacidade pública aditiva).

**Relacionadas** · [AET-206](206-recuperacao-desempenho.md), [AET-182](182-configuracoes-android.md), [ADR 104](../docs/decisions/decisoes.md), [ADR 112](../docs/decisions/decisoes.md) (a formalizar), [guia]( ../docs/reference/natural-cli.md), [quadro](README.md).

## Objetivo

Estender integralmente a CLI do Aether com uma sintaxe declarativa próxima da linguagem natural em inglês (**Aether Natural CLI**), determinística em Rust (sem IA, sem LLM, sem dependências externas pesadas e sem `eval`/shell), coexistindo 100% com a sintaxe tradicional baseada em flags sobre a **mesma** representação estruturada interna, validações, contratos do Core e códigos de saída.

Inclui:

- Gramática formal cobrindo todos os comandos existentes (inclusive ocultos e condicionados por feature).
- Integração completa de `--bench` / `benchmark` e do novo Aether Profiler (`--profile` / `aether profile ...` acoplado a `tools/profile/` e `alloc-profile`).
- Autocomplete contextual nativo para `zsh` (prioridade macOS), `bash` e `fish`, gerado a partir da mesma especificação de gramática, com instalação explícita, idempotente e reversível.
- Ajuda contextual reestruturada (`help`, `help <tópico>`, `<cmd> --help`), sugestões por distância de edição (nunca executadas automaticamente) e `aether explain <comando>` livre de efeitos colaterais.

## Inventário completo da CLI auditado em `src/interfaces/cli/`

| Comando | Feature | Visibilidade atual | Equivalência natural planejada |
| --- | --- | --- | --- |
| `call [--timeout s] <so> <sym> [i64...]` | sempre | pública | `call <so> <sym> [i64...] [for <dur> \| with timeout <dur>]` |
| `probe [--timeout s] <so\|apk>` | sempre | pública | `probe <so\|apk> [for <dur> \| with timeout <dur>]` |
| `inspect [--signature] <apk\|.aet>` | sempre | pública | `inspect <apk\|.aet> [with signature]` |
| `doctor <apk>` | sempre | pública | `diagnose <apk>` / `doctor <apk>` |
| `list <apps\|installed> [--json]` | `keystore` | pública | `show\|list [installed] apps [as json]` |
| `list permissions [--json [--icons]]` | `keystore` | pública | `show\|list permissions [for <pkg>] [as json [with icons]]` |
| `permission <allow\|deny\|reset> <pkg> <perm...>` | `keystore` | pública | `allow\|deny\|reset <perm...> [permission] for <pkg>` |
| `display zoom [100\|125\|150\|200]` | `keystore` | pública | `show display zoom` / `set display zoom to <N>%` |
| `microg [status\|enable --accept-warning\|disable]` | `keystore` | **oculta** do `--help` | `show microg status` / `enable microg compatibility [with accepted warning]` / `disable microg compatibility` |
| `accounts [list [--json]\|remove <type> <name>]` | `keystore` | **oculta** do `--help` | `show\|list accounts [as json]` / `remove account <name> from <type>` |
| `resolve <target>` | `keystore` | pública | `resolve <target>` / `show information about <target>` (somente leitura) |
| `install [--yes\|--preview\|--confirmed <sha>\|--check\|--preflight\|--prepare-stopped\|--verify <pkg>\|--update\|--installer <pkg>\|--package-source <0..5>] <apk>` | `keystore` | pública | `install <apk> [with preview \| with update \| from <pkg> \| as source <0..5>]`, `check <apk> before installation`, `verify installation of <pkg>` |
| `uninstall [--yes\|--preview] <pkg>` | `keystore` | pública | `uninstall <pkg> [with preview]` |
| `reset [--yes\|--preview] <pkg>` | `keystore` | pública | `reset <pkg> [with preview]` |
| `run <target> [--env n\|--ephemeral] [--automation] [--no-evidence] [-l [--only ...\|-e]] [--hold s\|--bench [--repeat N]] [--regime ...]` | `keystore` | pública | `run <target> [on <regime>] [in <mode\|env>] [with <opts>] [without evidence] [for <dur>] [and export as <fmt> [to <path>]]` |
| `open <target> [-l] [--hold s] [--regime ...]` | `keystore` | pública | `open <target> [on <regime>] [with logs] [for <dur>]` |
| `stop <target> [--env n]` | `keystore` | pública | `stop <target> [in environment <name>]` |
| `policy <install\|run\|debug> [--env n\|--ephemeral] [--automation] [--tool <sha>] <apk>` | `keystore` | pública | `check policy for <op> of <apk> [...]` |
| `env <list [--json]\|reset [--yes] <name>>` | `keystore` | pública | `show\|list environments [as json]`, `reset environment <name>` |
| `activity <install\|open\|preview\|run> <env> <apk> [--hold s]` | `keystore` | experimental | `activity <op> <apk> in environment <env> [for <dur>]` |
| `dashboard [--compact\|--inline] [--run id] [--tab tab]` | sempre | pública | `show [compact\|inline] dashboard [for run <id>] [in <tab> tab]` |
| `task <start\|progress\|finish> AET-NNN [--stage s] [--message m]` | sempre | pública | `show task AET-NNN` (se suportado pelo dashboard) / `task <action> AET-NNN ...` |
| `test [m06\|visual\|corpus\|signatures\|--watch\|graphics\|local\|...]` | não `bundled-runtime` | pública | `test <suite> [for <dur>] [with watch] [only <case>]`, `show available tests` |
| `profile` / `--profile` (novo) | `keystore` | novo | `profile <target> [focus] [with ...] [and export as html\|json [to <path>]]`, `run <target> with [focus] profiling` |
| `completion` (novo) | sempre | novo | `completion <zsh\|bash\|fish>`, `completion install\|uninstall <shell>`, `completion status` |
| `explain` (novo) | sempre | novo | `explain <comando natural>` (sem efeitos colaterais) |
| `help` / `-h` / `--help` / `-V` / `--version` | sempre | pública | `help [run\|profile\|permissions\|benchmark\|natural\|examples]` |
| `__runner` | sempre | interna | preservada exatamente como está (nunca sugerida) |

## Regras de segurança e compatibilidade

1. **Zero `--yes` implícito.** Nenhum alias natural de `install`, `uninstall`, `reset`, `env reset` ou `microg enable` confirma automaticamente.
2. **Permissões explícitas.** Mapa explícito e documentado de nomes legíveis para `android.permission.*`; termos ambíguos como `storage access` são **recusados** com apresentação das alternativas (`files` / `all files` / `media`).
3. **ADR 104 preservado.** Ativar compatibilidade microG exige aviso e `--accept-warning` (ou `with accepted warning` explícito).
4. **Colisão com palavras reservadas.** Nomes de aplicativos, ambientes, caminhos, aspas, espaços e caracteres Unicode permanecem preservados quando posicionados como argumento alvo.
5. **Zero execução arbitrária.** Nenhuma invocação de `sh -c`, `eval`, LLM ou rede.
6. **Separação de benchmark e perfilamento.** `--bench` sem `--profile` permanece sem instrumentação pesada; `--profile` identifica explicitamente `exact`, `sampled`, `estimated` e `static`.
7. **Autocomplete sem efeitos colaterais.** Meta `< 50 ms` (medida em condições reais), sem JVM, ART, leitura integral de APKs ou acesso à rede.

## Arquitetura de módulos em `src/interfaces/cli/`

- `natural/{mod.rs, grammar.rs, vocabulary.rs, parser.rs, validation.rs, suggestions.rs, examples.rs}` — especificação estática única que alimenta parser, validação, `explain`, ajuda, sugestões e autocomplete.
- `profile/{mod.rs, options.rs, report.rs}` — opções `--profile` / `aether profile` integradas a `tools/profile/collect.py` e `build_report.py`.
- `completion/{mod.rs, context.rs, zsh.rs, bash.rs, fish.rs}` — geradores de shell, lookup leve de apps/ambientes/permissões/caminhos e instalação explícita/idempotente/reversível.

## Critérios de aceite

- [x] 100% dos comandos tradicionais continuam com comportamento e códigos de saída idênticos (`traditional_commands_pass_through_unchanged`).
- [x] Matriz completa de equivalência natural ↔ tradicional testada comparando estruturas/argv internos (`run`, `open`, `stop`, `benchmark`, `profile`, `show`, `allow`/`deny`/`reset`, `set`, `enable`/`disable`, `install`, `check`, `verify`, `uninstall`, `inspect`, `diagnose`, `resolve`, `remove`, `test`, `call`, `probe`, `activity`).
- [x] Controles negativos para ordens ambíguas, duplicatas, incompatibilidades (`--bench` vs `--profile`/`--hold`), opções ausentes, erros de digitação (`Did you mean?`), colisões com palavras reservadas, espaços/Unicode, permissões ambíguas (`storage access`) e confirmação destrutiva (`with yes` recusado).
- [x] `aether explain` sem efeitos colaterais e saída idêntica ao comando tradicional equivalente (`4.27–4.54 ms`).
- [x] `aether profile` e `--profile` integrados ao coletor/relatório real de `tools/profile/` (com `--json` adicionado ao `bench::single_json` para `benchmark ... and export as json`).
- [x] Autocomplete testado em shells reais disponíveis (`zsh 5.9`, `bash 3.2.57`; `fish` ausente no host — geração e ciclo de vida isolado verificados) com latência **`3,88–4,60 ms` mediana, máx `5,22 ms`** (`< 50 ms`).
- [x] Testes unitários (`34/34` `keystore`, `9/9` `--no-default-features`), `docs/reference/natural-cli.md`, ADR 112 e atualização curta em inglês no `README.md`.
