//! Curated contextual help topics and examples (natural + traditional).

pub(crate) fn topic(name: Option<&str>) -> Option<String> {
    let text = match name.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("run") => "\
aether run — Run an Android application

Natural examples:
  aether run uptodown
  aether run uptodown on quickcore with logs for 30 seconds
  aether run uptodown with error logs only without evidence
  aether run uptodown in ephemeral mode with logs
  aether run uptodown in environment laboratory
  aether run uptodown with benchmark repeated 10 times
  aether run uptodown with memory and cpu profiling and export as html to report.html

Traditional equivalent:
  aether run <target> [--env <name> | --ephemeral] [--automation]
             [--no-evidence] [-l [--only err,warn,policy | -e]]
             [--hold 1..300 | --bench [--repeat N]]
             [--profile [--focus ...] [--deep] [--html|--json] [--out <path>]]
             [--regime systemserver|hybrid|quickcore]

Constraints:
  - --hold accepts 1..=300 seconds.
  - --bench cannot be combined with --hold, --env, --ephemeral, --automation, or --profile.
  - --ephemeral and --env are mutually exclusive.
  - --repeat requires --bench.",
        Some("profile") => "\
aether profile — Dynamic execution and memory profiler (AET-206/AET-207)

Natural examples:
  aether profile uptodown
  aether profile uptodown memory
  aether profile uptodown startup
  aether profile uptodown with full diagnostics and export as html
  aether run uptodown with memory and cpu profiling and export as html to report.html
  aether run uptodown in full diagnostic mode and export as json

Traditional equivalent:
  aether run <target> --profile [--focus <list>] [--deep] [--html|--json] [--out <path>]

One opening of an installed app, measured by the Core (JSON on stdout):
  aether run <target> --profile --profile-source core [--deep | --trace] [--profile-scope package] [--profile-min-duration <N>ns|us|ms|s] [--json] [--regime systemserver|hybrid|quickcore]

  --trace                 Record each event, not only the totals of --deep
  --profile-scope         The package being opened, which is the only scope
  --profile-min-duration  List only what took at least this, and what encloses it
  Any of these three selects the Core without --profile-source.

Focuses:
  all, full, memory, cpu, startup, graphics, binder, qgk, thread, allocation, memory-mapping

Metric labeling:
  EXACT      Rust System allocator totals, stacks (>= bt_min), CLOCK_UPTIME_RAW phases
  SAMPLED    1 ms CPU `sample` stacks, 100 ms footprint/RSS/threads/FDs
  ESTIMATED  Shared memory estimate (PROC_PIDREGIONINFO), malloc quarantine
  STATIC     GitNexus edges and code ownership inventory

Note: Profiling is strictly separated from uninstrumented `--bench`.",
        Some("permissions") | Some("permission") => "\
aether permission — Manage per-app runtime permissions

Natural examples:
  aether show permissions
  aether show permissions for uptodown as json
  aether allow camera for uptodown
  aether deny microphone for uptodown
  aether reset camera permission for uptodown
  aether allow notifications for uptodown

Traditional equivalent:
  aether list permissions [--json [--icons]]
  aether permission <allow|deny|reset> <package> <permission...>

Readable names:
  camera, microphone (mic, audio), notifications, contacts,
  files (shared storage, write storage), all files (manage all files),
  location (fine location), coarse location, bluetooth, install packages

Safety:
  Ambiguous names like \"storage\" or \"storage access\" are rejected and list
  the explicit alternatives (files vs all files). No permission is granted implicitly.",
        Some("benchmark") | Some("bench") => "\
aether benchmark — Measure uninstrumented T0->T8 startup performance

Natural examples:
  aether benchmark calculator
  aether benchmark calculator on quickcore
  aether benchmark calculator 10 times
  aether run calculator with benchmark repeated 10 times

Traditional equivalent:
  aether run <target> [--regime quickcore|hybrid|systemserver] --bench [--repeat N]

Constraints:
  - Uses the uninstrumented release binary (never combined with --profile).
  - Measures the already-installed app; incompatible with --hold, --env, --ephemeral, --automation.",
        Some("natural") => "\
Aether Natural CLI — Deterministic English grammar

Keywords:
  on       Execution regime (quickcore, hybrid, systemserver)
  in       Mode (ephemeral/automation/diagnostic mode), environment, or dashboard tab
  with     Optional capabilities (logs, benchmark, profiling, preview, signature, update, watch)
  without  Disable optional capabilities (evidence)
  for      Duration (30 seconds, 2 minutes) or target (for uptodown, for run 123)
  and      Compose options or trailing export (and export as html to report.html)
  as       Output format (json, html) or package source (source 0..5)
  to       Destination path or target value (to 125%)
  from     Origin (from <installer-pkg>, from <account-type>)
  only     Filter (only errors and warnings, only <case>)
  repeat   Repetition count (repeated 10 times)

Properties:
  - Deterministic Rust parser: zero AI/LLM, zero external NLP deps, zero shell eval.
  - Coexists 100% with traditional flags and shares the same internal structs and exit codes.
  - Never implies --yes on destructive operations; never grants sensitive permissions implicitly.
  - Use `aether explain <command>` to inspect the parsed interpretation without side effects.",
        Some("examples") => "\
Aether CLI examples (natural and traditional)

Beginner:
  aether run uptodown on quickcore with logs for 30 seconds
  aether show installed apps
  aether show permissions for uptodown
  aether explain run uptodown on quickcore with logs for 30 seconds

Management:
  aether install app.apk with preview
  aether check app.apk before installation
  aether verify installation of uptodown
  aether uninstall uptodown with preview
  aether set display zoom to 125%
  aether set window shape to 9:16
  aether show environments as json

Diagnostics & benchmarks:
  aether benchmark calculator on quickcore 10 times
  aether profile uptodown memory and export as html
  aether run uptodown with full diagnostics and export as html to report.html
  aether diagnose app.apk
  aether inspect app.apk with signature

Autocomplete:
  aether completion zsh
  aether completion install zsh
  aether completion status
  aether completion uninstall zsh",
        _ => return None,
    };
    Some(text.to_owned())
}

pub(crate) const NATURAL_OVERVIEW: &str = "\
Natural CLI (coexists with traditional flags above):
  aether run <app> [on quickcore|hybrid|systemserver] [in ephemeral|automation mode | in environment <name>]
                   [with logs | with error logs only | with benchmark [repeated N times] | with [focus] profiling]
                   [without evidence] [for <N> seconds|minutes] [and export as html|json [to <path>]]
  aether open <app> [on <regime>] [with logs] [for <N> seconds|minutes]
  aether stop <app> [in environment <name>]
  aether benchmark <app> [on <regime>] [<N> times]
  aether profile <app> [focus] [with full diagnostics] [and export as html|json [to <path>]]
  aether show|list [installed] apps|permissions [for <pkg>]|environments|accounts [as json]
  aether allow|deny|reset <permission> [permission] for <pkg>
  aether show display zoom | aether set display zoom to <100|125|150|200>%
  aether show graphics engine | aether set graphics engine to <legacy|zephyr>
  aether show microg status | aether enable microg compatibility with accepted warning | aether disable microg compatibility
  aether show [compact|inline] dashboard [for run <id>] [in <tab> tab]
  aether explain <natural command>
  aether completion <zsh|bash|fish> | install|uninstall <shell> | status
  aether help [run|profile|permissions|benchmark|natural|examples]";
