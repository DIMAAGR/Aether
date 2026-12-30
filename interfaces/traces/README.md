# Aether Traces

An offline viewer for Aether captures on Apple Silicon. AET-244 and AET-245
define the producer and export. This interface reads existing captures and
never activates profiling or sends commands to a running session.

## Implementation and checks

The shared Rust reader in `interfaces/admin` accepts a regular local file.
It recognizes v1 stage records, v2 spans and v2 method aggregates. The native
macOS window opens recent sessions from the selected workspace and individual
captures through Open or Finder. A reader failure clears the previous details.

Validate clock anchors, overlapping children, out-of-order records, lost
events, exact nanoseconds, method-only captures, unknown versions, malformed
input, symlinks and byte limits. Validate the release against a local
`stages.jsonl`, check the signed bundle and test the installed executable.
No changes to the runtime or its admission policy are required.

## Local build and use

On macOS 14 or later with Apple Silicon, Xcode command line tools and the
locked admin dependencies in Cargo's local cache, run these from the project root.

```sh
bash interfaces/traces/bundle.sh
python3 -B interfaces/traces/check.py "/Applications/Aether Traces.app" path/to/stages.jsonl
```

The script prints the ad hoc signed bundle path under `target/traces-build`.
Copy the bundle to Applications before the second command, or pass its build
path instead. The local bundle records the checkout path for discovery.
Use the folder button to select another location. Open a capture with ⌘O,
switch folders with ⇧⌘O or rescan with ⌘R. You can also drop a file onto the
window. The sidebar scans up to three levels and 12,000 entries, listing
the 200 newest matching files. Manual opening uses an explicit file path.

The reader accepts at most 64 MiB and 65,536 records per capture. The
timeline spans the first observed start through the last end. Stage self
time excludes the union of recorded direct child intervals. A clock anchor
does not appear as a stage. Missing metrics are shown as a dash. Aggregate
bars use per-method totals without reconstructing an execution order.
