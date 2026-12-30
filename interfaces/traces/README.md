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
