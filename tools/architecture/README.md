# Runtime boundaries and focused tests

## Phase ledgers

In `phases.json`, `declared_transfers` groups the submitted move and merge rows by current destination. Each entry retains the original method identity after alias resolution, consumer description, decision, tests, revision and outstanding work. Count distinct destinations separately from source methods. A group does not establish that the migration passed independent review. Check `issues` and the underlying evidence before accepting it.

`pending_rows` separates original and newly created entries with an explicit pending decision or outstanding work. The same split appears as `pending_originals` and `pending_created` in source groups and folders. These counts overlap decision categories. Missing origins are tracked separately. An unknown decision on an original ID leaves it missing even if a row exists.

The incremental command also writes `phases.json`. Its denominator is the original `revisoes.tsv` ledger. The eleven reviewed offsets in `posicoes_onda2.tsv` map wave-two references back to that ledger. Retain the original ID for a moved function. Write one tab-separated record per original in `docs/research/reconstrucao/indices/fase_<source owner>.tsv`. Use the header from `fase_core.tsv`. Files directly under src belong to the coordinator. Use `relative/path.rs#line:column#method` without the src prefix. Current locations are observations, never new identities.

Decisions are keep, move, merge, rewrite, remove, create or pending. Use merge for multiple original implementations consolidated at one destination. Record a truly new method separately as create. Use a dash for absent references and the current location of a removal. Counters record unresolved consumers, duplicate implementations and forbidden dependencies. Record peer owners as comma-separated names. Reference the rationale, callers, tests, evidence, patch revision and remaining work. Record performance opportunities separately. The optimized flag records new optimization work after the phase change only. It must remain zero during reconstruction.

Counts describe submitted decisions, including those awaiting review. Missing IDs remain pending. The structural check alone cannot authorize optimization. G02–G06 require independent review of actual callers, semantics, supplementary inventories including external interfaces, governance receipts and phase sequencing. Compare the same checkout and graph revision. Preserve original logs. Do not count a moved case twice or treat a reported zero as proof.

## Incremental requirements

Rebuild the inspector after changing its source with
`cargo build --offline --locked --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target --bin architecture`.
The incremental report calls `--calls-with-spans` and requires one validated
`call-span` per Rust body. Each range runs from the signature through the closing
brace, with one-based line and column numbers. Historical positions remain in
the report for reconciliation and never delimit live code. Regular `--calls`
output retains its original format. Recheck evidence contexts after changing
the inspector or the requirement rules.

Use [the AET-241 register](requirements.tsv) and [source map](../../docs/research/reconstrucao/requisitos.md). Pick the Git revision immediately before the unit. Keep the checkout stable. Build the existing scanner first. Use a fresh private output directory under target and keep receipts outside version control.

```sh
evidence="$HOME/.local/share/aether-context-tools/bin/evidence-run"
"$evidence" cargo build --offline --locked --manifest-path tools/architecture/Cargo.toml --target-dir tools/architecture/target --bin architecture
"$evidence" python3 -B tools/architecture/governance.py "$out" --requirements-base "$base" --graph "$graph"
```

Read requirements.json through Context Mode. A completed report with unresolved questions exits 1. A missing report is a failed run. A report cannot close the campaign. Site decisions and the existing full report stay separate. Use the full graph, cycle, metrics, clone, site and test checks at their authorized phases. A check name in the register identifies the appropriate evidence source. Only roots and policy are adjudicated automatically in this increment.

Supply local JSON from GitNexus MCP. Use the full indexed commit from list_repos as `revision`, the reviewed paths as `paths` and distinct directed pairs of repository paths as `edges`. Query both directions per path with cypher, returning x.filePath and y.filePath for CALLS. Check row counts, paginate and discard incomplete snapshots. Compare against the preceding graph for removed consumers and verify macros, FFI and indirect calls in source. Missing or stale graph data leaves evidence open. Never export source contents or credentials.

The scanner takes all Rust methods in changed files of the four supported crates and Python functions via AST. It conservatively includes unchanged siblings. Other files get file-level questions. Lexical signals, method starts and wait sites are hints. Inspect nested declarations and opaque calls explicitly. The complete calls receipt is regenerated once per affected crate. Only selected bodies join the historical ledger. Relocation records are separate. Revisit recheck_neighbors even if those files have no textual diff.

Optional `--answers FILE` accepts an object keyed by exact unit key and requirement ID. Each reference has a technical `reason`, 1-based source `line`, repository-relative local `receipt`, full receipt `sha256` and the unit's `context`. Reuse the same references when context is unchanged. Changed sources, observed peers, edge directions, policy, ADRs, catalog or analyzer invalidate earlier bindings. Rejections and valid references remain visible. Human or agent review must verify relevance and independence. References never override a failed test or turn a pending question into a pass. Null counters mean unmeasured. Keep reviewed work and architectural results in their own ledgers.

The first register is pinned at 339cc232. Keep decisions append-only with stable IDs and explicit sources for amendments. The validator checks original and HEAD criteria. Declared implementation status has no bearing on proof. Review changes to the validator and its controls independently.

Run from the repository root. These are development tools. They do not link into the Android runtime.

* `python3 -B tools/architecture/focused.py R242-01` requests one registered Rust test. Preserve raw output with evidence-run. The case ID selects a fixed target, features and exact name from [cases.tsv](../../tests/reconstrucao/cases.tsv). Python entries document the corresponding exact unittest invocations separately. Unknown or duplicate IDs, zero tests and unexpected fatal messages fail the check.
* `python3 -B tools/architecture/inventory.py check tools/architecture/legacy.json` compares historical files and inline test blocks without executing them. The initial manifest digest is `39cb97f3b24b4a8d464051051b53abf9fa4620d152e9e99250bc1c6acd15091b`. Do not regenerate the reference to make a check pass.
* After reconstruction, `cargo run --locked --manifest-path tools/architecture/Cargo.toml -- keystore` reports the selected library module graph and declared API, functions, file metrics and clone groups. Pass the resolved feature names as separate arguments. Preserve stdout and stderr separately. The policy table allows outgoing edges per owner. Unknown owners and unlisted edges do not grant permission. A diagnostic or unresolved module makes the invocation fail.

This source analysis is intentionally separate from compiler validation. The graph follows library modules and qualified references. Glob imports, unsupported conditional predicates and ambiguous files need review. Syntactic metrics on loaded files also include inactive declarations except recognized test items. Macro expansion, local bindings, generated declarations, FFI consumers, binary targets and external interfaces require separate checks. No graph result by itself proves dead code, API reachability or behavioral equivalence.

[Plan and validation order](../../docs/research/reconstrucao/matriz.md)

For a physical inventory of Rust calls, run `cargo run --offline --locked --manifest-path tools/architecture/Cargo.toml --bin architecture -- --calls` through evidence-run. The scan includes binary and inactive source files under src. See the [TSV columns and caveats](../../docs/research/reconstrucao/tdd_chamadas.md). Repeated expressions are review candidates. Check actual paths, loops, invalidation and authorization before sharing a result.

Run `python3 -B tools/architecture/review.py <stdout.log>` with the original output of a successful `--calls` scan of this checkout. Keep the tree stable during both commands. The queue includes methods without repetitions and sites within loops, including nested conditions. It checks file coverage, sizes, timestamps, group counts and [explicit decisions](../../docs/research/reconstrucao/indices/revisoes.tsv). A missing review stays pending. Changed files require a new review, even if only one method changed. A moved method is reported on stderr and returns failure. Record each reviewed path relative to src, name position and method, SHA-256 of the reviewed file, decision (kept or changed) and evidence filename. If the same reviewed body occurs in two verified snapshots, list unique file digests separated by commas. Supply one shared line:column or one comma-separated position per digest in the same order. The first position is the reference for an unknown digest, which always needs review. Never copy old decisions to a new digest without inspecting the change. Review callers when a dependency changes. File signatures alone cannot track cross-file semantics.

For a separate review of possible calls inside common macro arguments, use the same command with `--macro-arguments`. Join [argument sites and mixed groups](../../docs/research/reconstrucao/tdd_macro_arguments.md) to the normal report by source path and function position. A matching macro name does not resolve its definition or guarantee evaluation. The queue intentionally rejects this supplemental report.

## Reviewing Admin and Studio

The same architecture executable scans `src` relative to its working directory. Run it from the selected crate. The review command resolves both the source tree and the ledger from its own checkout. Each ledger uses the same six columns, with paths relative to that scope's source tree.

| Scanner working directory | Review option | Source tree | Ledger in `docs/research/reconstrucao/indices/` |
|---|---|---|---|
| Repository root | Omit the option | `src` | `revisoes.tsv` |
| `interfaces/admin` | `--scope admin` | `interfaces/admin/src` | `revisoes_admin.tsv` |
| `interfaces/settings` | `--scope settings` | `interfaces/settings/src` | `settings.tsv` |
| `interfaces/studio` | `--scope studio` | `interfaces/studio/src` | `revisoes_studio.tsv` |

Start in the repository root with `ARCHITECTURE_BIN` set to the absolute path of the existing architecture executable. Choose one scope. Set `receipt` to the absolute path of the successful scan's original `stdout.log` before running the last command.

```sh
evidence="$HOME/.local/share/aether-context-tools/bin/evidence-run"
scope=admin  # or settings or studio
(cd "interfaces/$scope" && "$evidence" "$ARCHITECTURE_BIN" --calls)
"$evidence" python3 -B tools/architecture/review.py --scope "$scope" "$receipt"
```

Keep the scope with each receipt. The report format has no crate identifier. File and size checks can reject mismatched inventories, but two trees with the same relative paths and sizes can look identical. Never concatenate receipts or transfer a decision across ledgers. Missing ledgers fail the review. See the [isolated scope test](../../docs/research/reconstrucao/tdd_review_scope.md).
## Migration coverage

Run `python3 -B tools/architecture/migration.py` in the checkout. It compares the current planning tables to one staged Git inventory. Exit 1 means an unresolved physical difference and exit 2 indicates invalid input or failed enumeration. Each row retains the intended action and owner. The report distinguishes proposal, supplement and explicit exclusions. File presence alone cannot establish that a consumer uses its new owner. See the [scope and limitations](../../docs/research/reconstrucao/tdd_migration.md).

## Frozen inputs

Run `python3 -B tools/architecture/consumers.py check` against the Git index.
It binds each literal include or module path to its Rust consumer, operation,
ordinal and frozen input digest. A changed binding fails even when both
files are intact. Exit 1 reports drift and exit 2 means the scan could not
establish a result. Use `snapshot` to inspect candidates before reviewing
changes to the [ledger](../../docs/research/reconstrucao/indices/consumidores.tsv).
Generated and mutable entries provide context. Only frozen bindings gate
the report. See [scope and examples](../../docs/research/reconstrucao/tdd_consumer_links.md).

## Manual architecture report

After reconstruction, use a clean checkout and Python 3.11 or newer. Choose a fresh report directory outside the repository. The command builds only the analyzer with its locked dependencies.

```sh
"$HOME/.local/share/aether-context-tools/bin/evidence-run" python3 -B tools/architecture/governance.py "$report"
```

Read `results.jsonl` for exit codes and blocked steps. Each producer keeps its own stdout and stderr. The four method queues must be complete. `profiles.json` groups equivalent sets of local features for source analysis. This report cannot establish runtime behavior or compiler coverage. The [manual workflow](../../.github/workflows/architecture.yml) also checks the frozen manifest digest and records tool versions. Leave it idle until validation is authorized.

## Instrumentation coverage

Run the architecture executable from the repository root with `--sites lib keystore telemetry` or `--sites bin keystore telemetry` for a focused inspection. Pass the selected feature closure. Use `--sites admin`, `--sites studio` or `--sites settings` for each independent interface. Keep the raw TSV and exit status together. An opaque macro, a missing decision and a point marker carry different evidence. None proves a measured interval.

The manual governance report includes separate JSON summaries for each variant. Supply `--site-decisions FILE` to bind [reviewed bodies](../../docs/research/reconstrucao/tdd_site_catalog.md) to source and receipt digests. Use `--require-sites` to fail on incomplete reviews. Keep sources immutable while scanning. Refer to the [scanner controls](../../docs/research/reconstrucao/tdd_catalogo_sites.md) for known limits.

## Comparing duplicate groups

Use `python3 -B tools/architecture/duplicates.py --history` to inspect the opening groups. With the [pinned grammars](../../docs/research/reconstrucao/tdd_copy_audit.md) available, run `--parser-check` then `--compare` against the staged tree. Keep parser errors and unresolved mappings in the report. A missing group can result from moving, splitting or shortening a function. Check the callers and the contract before attributing a reduction to shared work.
