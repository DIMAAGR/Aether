# Runtime boundaries and focused tests

Run from the repository root. These are development tools. They do not link into the Android runtime.

* `python3 -B tools/architecture/focused.py R242-01` requests one registered Rust test. Preserve raw output with evidence-run. The case ID selects a fixed target, features and exact name from [cases.tsv](../../tests/reconstrucao/cases.tsv). Python entries document the corresponding exact unittest invocations separately. Unknown or duplicate IDs, zero tests and unexpected fatal messages fail the check.
* `python3 -B tools/architecture/inventory.py check tools/architecture/legacy.json` compares historical files and inline test blocks without executing them. The initial manifest digest is `39cb97f3b24b4a8d464051051b53abf9fa4620d152e9e99250bc1c6acd15091b`. Do not regenerate the reference to make a check pass.
* After reconstruction, `cargo run --locked --manifest-path tools/architecture/Cargo.toml -- keystore` reports the selected library module graph and declared API, functions, file metrics and clone groups. Pass the resolved feature names as separate arguments. Preserve stdout and stderr separately. The policy table allows outgoing edges per owner. Unknown owners and unlisted edges do not grant permission. A diagnostic or unresolved module makes the invocation fail.

This source analysis is intentionally separate from compiler validation. The graph follows library modules and qualified references. Glob imports, unsupported conditional predicates and ambiguous files need review. Syntactic metrics on loaded files also include inactive declarations except recognized test items. Macro expansion, local bindings, generated declarations, FFI consumers, binary targets and external interfaces require separate checks. No graph result by itself proves dead code, API reachability or behavioral equivalence.

[Plan and validation order](../../docs/research/reconstrucao/matriz.md)

For a physical inventory of Rust calls, run `cargo run --offline --locked --manifest-path tools/architecture/Cargo.toml --bin architecture -- --calls` through evidence-run. The scan includes binary and inactive source files under src. See the [TSV columns and caveats](../../docs/research/reconstrucao/tdd_chamadas.md). Repeated expressions are review candidates. Check actual paths, loops, invalidation and authorization before sharing a result.
