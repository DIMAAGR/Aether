# Aether Natural CLI

The Aether Natural CLI adds an English, declarative command syntax alongside the traditional flag-based CLI. Both syntaxes parse deterministically in Rust into the **same** internal command structs, validations, Core calls, and exit codes—without AI, LLMs, external NLP dependencies, network access, or shell `eval`.

> **Compatibility guarantee.** Every existing traditional command, flag, output format, exit code, and headless workflow continues to work unchanged.

## Quick start (for beginners)

```sh
# Run an installed app with logs for 30 seconds
aether run uptodown on quickcore with logs for 30 seconds

# Measure startup without heavy profiler instrumentation
aether benchmark calculator on quickcore 10 times

# Profile memory and CPU and export an offline HTML report
aether run uptodown with memory and cpu profiling and export as html to report.html

# Inspect the parsed meaning without running anything
aether explain run uptodown on quickcore with logs for 30 seconds

# Show apps, environments, and permissions
aether show installed apps
aether show permissions for uptodown as json
aether show environments

# Safe preview before making changes
aether install app.apk with preview
aether uninstall uptodown with preview
```

## Formal grammar

A command starts with a **verb** (traditional or natural alias) followed by positional targets and optional **prepositional clauses**. Clauses may appear in any unambiguous order, but duplicate or conflicting clauses are rejected with exit code `2`.

```ebnf
command     := traditional_cmd | natural_cmd
natural_cmd := verb target? clause*
clause      := "on" regime
             | "in" mode_or_env
             | "with" feature_list
             | "without" negatable_feature
             | "for" duration
             | "repeat" | "repeated" count "times"?
             | "only" filter_list
             | "every" duration
             | "as" format
             | "to" path
             | "from" source
             | "using" tool
             | "and" sub_action
duration    := integer ("s" | "sec" | "secs" | "second" | "seconds"
                       | "m" | "min" | "mins" | "minute" | "minutes")
```

### Reserved keywords

| Keyword | Meaning |
| --- | --- |
| `on` | Execution regime (`quickcore`, `hybrid`, `systemserver`) |
| `in` | Mode (`ephemeral mode`, `automation mode`, `diagnostic mode`, `full diagnostic mode`), environment (`environment <name>`), or dashboard tab (`<tab> tab`) |
| `with` | Enable optional features (`logs`, `error logs only`, `benchmark`, `profiling`, `memory profiling`, `cpu profiling`, `full diagnostics`, `preview`, `signature`, `icons`, `update`, `watch`, `accepted warning`) |
| `without` | Explicitly disable optional features (`evidence`, `evidences`) |
| `for` | Duration (`30 seconds`, `2 minutes`, bounded to `1..=300` for app runs and `1..=3600` for `call`/`probe`) or target (`for uptodown`, `for run 123`) |
| `and` | Compose options or trailing export action (`and export as html [to <path>]`) |
| `as` | Output format (`json`, `html`) or package source (`source 0..5`) |
| `to` | Output destination path or target value (`to 125%`) |
| `from` | Origin (`from <installer-pkg>`, `from <account-type>`) |
| `using` | Mechanism/tool qualifier |
| `only` | Filter (`only errors and warnings`, `only <case>`) |
| `every` | Sampling interval (reserved for timed options) |
| `repeat` / `repeated` | Repetition count (`repeated 10 times`) |
| `times` | Optional plural/singular unit after count |

### Quoting, Unicode, and keyword collisions

- Positional arguments (app names, packages, environment names, file paths) accept spaces, Unicode, and words that match reserved keywords (e.g., `aether run "my app" on quickcore` or `aether stop for in environment on`).
- Quoted values come straight from OS `argv`; Aether never re-splits or passes them to a shell.

## Complete equivalence matrix

| Natural syntax | Equivalent traditional syntax | Notes |
| --- | --- | --- |
| `run <app>` | `run <app>` | Default regime for build profile |
| `run <app> on quickcore` | `run <app> --regime quickcore` | Also `hybrid`, `systemserver` |
| `run <app> for 30 seconds` | `run <app> --hold 30` | `1..=300` seconds; also `minutes` |
| `run <app> with logs` | `run <app> -l` | Full session logs |
| `run <app> with error logs only` | `run <app> -l --only err` | Also `errors`, `warnings`, `policy` |
| `run <app> with logs only errors and warnings` | `run <app> -l --only err,warn` | Combines cleanly with `without evidence` |
| `run <app> without evidence` | `run <app> --no-evidence` | Accepts plural `evidences` |
| `run <app> in ephemeral mode` | `run <app> --ephemeral` | Mutually exclusive with `in environment` |
| `run <app> in automation mode` | `run <app> --automation` | Does not disable policy checks |
| `run <app> in environment <name>` | `run <app> --env <name>` | Preserves spaces/Unicode |
| `open <app> on quickcore with logs for 15 seconds` | `open <app> --regime quickcore -l --hold 15` | Rejects `--bench`, `--env`, `--ephemeral`, `--automation` |
| `stop <app> in environment <name>` | `stop <app> --env <name>` | Omits `--env` for installed container |
| `benchmark <app> on quickcore 10 times` | `run <app> --regime quickcore --bench --repeat 10` | Uninstrumented `T0→T8` benchmark |
| `run <app> with benchmark repeated 10 times` | `run <app> --bench --repeat 10` | Incompatible with `--hold`, `--env`, `--ephemeral`, `--automation` |
| `run <app> with profiling` | `run <app> --profile` | Uses permanent `tools/profile/` collector |
| `run <app> with memory and cpu profiling and export as html to out.html` | `run <app> --profile --focus cpu,memory --html --out out.html` | Also `full`, `startup`, `graphics`, `binder`, `qgk`, `thread`, `allocation`, `memory mapping` |
| `run <app> in full diagnostic mode and export as html` | `run <app> --profile --focus all --deep --html` | Deep profiling with `alloc-profile` + `sample` + `vmmap` |
| `profile <app> memory and export as html` | `run <app> --profile --focus memory --html` | Shorthand alias for `run ... --profile` |
| `show installed apps [as json]` | `list installed [--json]` | Also `list apps` / `show apps` |
| `show permissions [as json [with icons]]` | `list permissions [--json [--icons]]` | Same Core record used by Aether Settings |
| `show permissions for <pkg> [as json]` | `list permissions [--json]` (filtered to `<pkg>`) | Fails closed with exit `3` if package missing |
| `allow camera for <pkg>` | `permission allow <pkg> android.permission.CAMERA` | Explicit readable permission map below |
| `deny microphone for <pkg>` | `permission deny <pkg> android.permission.RECORD_AUDIO` | Never grants/denies implicitly |
| `reset camera permission for <pkg>` | `permission reset <pkg> android.permission.CAMERA` | Resets user decision to undecided |
| `allow notifications for <pkg>` | `permission allow <pkg> android.permission.POST_NOTIFICATIONS` | Respects macOS notification denial |
| `install <apk> with preview` | `install --preview <apk>` | Never implies `--yes` |
| `install <apk> with update from <pkg>` | `install --update --installer <pkg> <apk>` | Still requires interactive confirmation or explicit `--yes` |
| `check <apk> before installation` | `install --check <apk>` | Read-only registry check |
| `verify installation of <pkg>` | `install --verify <pkg>` | Read-only verification |
| `uninstall <pkg> with preview` | `uninstall --preview <pkg>` | Never implies `--yes` |
| `reset <pkg> with preview` | `reset --preview <pkg>` | Never implies `--yes` |
| `inspect <apk> with signature` | `inspect --signature <apk>` | Static APK signature diagnostic |
| `diagnose <apk>` | `doctor <apk>` | Static APK health check |
| `show information about <target>` | `resolve <target>` | Read-only resolution |
| `resolve <target>` | `resolve <target>` | Preserved verbatim |
| `show display zoom` | `display zoom` | Reads persisted zoom |
| `set display zoom to 125%` | `display zoom 125` | Accepts `100%`, `125%`, `150%`, `200%` |
| `show microg status` | `microg status` | ADR 104 status (default disabled) |
| `disable microg compatibility` | `microg disable` | Disables ADR 104 compatibility |
| `enable microg compatibility with accepted warning` | `microg enable --accept-warning` | Refused without explicit warning acceptance |
| `show accounts [as json]` | `accounts list [--json]` | Public account metadata only |
| `remove account <name> from <type>` | `accounts remove <type> <name>` | Removes local account record |
| `show environments [as json]` | `env list [--json]` | Also `list environments` |
| `reset environment <name>` | `env reset <name>` | Interactive confirmation; never implies `--yes` |
| `check policy for <op> of <apk> [...]` | `policy <op> [...] <apk>` | `op` in `install`, `run`, `debug` |
| `show [compact\|inline] dashboard [for run <id>] [in <tab> tab]` | `dashboard [--compact\|--inline] [--run <id>] [--tab <tab>]` | Tabs: `Overview`, `Tests`, `Apps`, `Performance`, `Tasks`, `Logs`, `Runtime` |
| `show task AET-NNN` | `dashboard --tab Tasks` (with note) | Does not fabricate unsupported CLI queries |
| `test graphics for 30 seconds` | `test graphics --hold 30` | Dev builds only (not `bundled-runtime`) |
| `test signatures` / `test baseline` / `test local with watch` | `test signatures` / `test baseline` / `test --watch local` | Preserves all test suite flags |
| `show available tests` | `test m06 --list` | Lists available M06 test cases |
| `call <so> <sym> [i64...] for 5 seconds` | `call --timeout 5 <so> <sym> [i64...]` | Timeout `0 < s <= 3600` |
| `probe <so\|apk> for 5 seconds` | `probe --timeout 5 <so\|apk>` | Timeout `0 < s <= 3600` |

## Readable permission names

Only unambiguous names map to official Android permission constants:

| Readable name | Official Android permission |
| --- | --- |
| `camera` | `android.permission.CAMERA` |
| `microphone`, `mic`, `audio` | `android.permission.RECORD_AUDIO` |
| `notifications`, `notification` | `android.permission.POST_NOTIFICATIONS` |
| `contacts` | `android.permission.READ_CONTACTS` |
| `files`, `shared storage`, `write storage` | `android.permission.WRITE_EXTERNAL_STORAGE` |
| `all files`, `manage all files` | `android.permission.MANAGE_EXTERNAL_STORAGE` |
| `location`, `fine location` | `android.permission.ACCESS_FINE_LOCATION` |
| `coarse location` | `android.permission.ACCESS_COARSE_LOCATION` |
| `bluetooth`, `bluetooth connect` | `android.permission.BLUETOOTH_CONNECT` |
| `install packages`, `unknown apps` | `android.permission.REQUEST_INSTALL_PACKAGES` |

Ambiguous requests such as `storage access` or `storage` are **rejected** with exit code `2` and list the explicit alternatives (`files`, `all files`). Raw `android.permission.*` names are always accepted directly.

## Aether Profiler vs Benchmark

- **Benchmark (`--bench` / `benchmark`)** runs the uninstrumented release binary and reports exact `CLOCK_UPTIME_RAW` `T0→T8` phase timings, sampled memory/threads/FDs, and shutdown timing. It **cannot** be combined with heavy profiling flags.
- **Profiler (`--profile` / `profile`)** invokes the permanent `tools/profile/collect.py` and `build_report.py` pipeline (`alloc-profile` release build with `line-tables-only`, 1 ms `sample` on CLI/ART/`angle_display`, `vmmap -wide`, `footprint -f bytes`, `heap -s`, Binder/QGK logs). Every metric in the offline HTML/JSON report is explicitly labeled `EXACT`, `SAMPLED`, `ESTIMATED`, or `STATIC`.

## Contextual autocomplete

```sh
# Print completion script
aether completion zsh
aether completion bash
aether completion fish

# Explicitly install, inspect, or remove shell integration (idempotent & reversible)
aether completion install zsh
aether completion status
aether completion uninstall zsh
```

- Uses the same static grammar specification as the parser and `aether help`.
- Dynamically suggests installed apps, environments, permissions, and `.apk`/`.aet` paths using lightweight filesystem/metadata reads only—never starts JVM/ART, never reads full APKs, and never accesses the network.
- Never modifies shell rc files during builds or normal commands; `install` writes a dedicated managed block delimited by markers and `uninstall` cleanly removes only that block.
- Target latency: `< 50 ms` per completion invocation (measured on the reference Mac).

## Help, typo suggestions, and `explain`

```sh
aether help              # Overview (natural + traditional)
aether help run          # Examples, flags, constraints, exit codes
aether help profile      # Profiler focuses, exports, vs benchmark
aether help permissions  # Readable map and safety rules
aether help benchmark    # Startup benchmark options
aether help natural      # Formal grammar & reserved keywords
aether help examples     # Curated beginner-to-advanced examples
aether explain <cmd...>  # Side-effect-free breakdown + equivalent traditional command
```

Unknown options trigger Levenshtein-based suggestions (`Did you mean?`) and never auto-execute.

## Known limitations

- `aether explain` never executes runtime checks or confirms whether a file path exists on disk.
- Profiling reports require the `alloc-profile` build (`target/profile-build/release/aether`) and `tools/profile/` scripts in a development checkout.
- `fish` shell execution tests depend on `fish` being installed on the host machine.
- `aether test` is unavailable in `bundled-runtime` builds, matching traditional behavior.
