# Contributing to Aether

Start with the [public task catalogue](README.md#task-progress) or [GitHub Issues](https://github.com/DIMAAGR/Aether/issues). A useful contribution can be a reproducible bug report, an upstream test inventory, a fixture or a documentation correction. The [engineering rules](AGENTS.md) and [source layout](RULES.md) explain where changes belong.

## Start with a small change

- **Documentation and fixtures.** Write a short 16 KiB ELF preflight using the NDK tools and the existing fixtures. Show the expected LOAD alignment with an accepted and a rejected example. This slice can be completed without a device.
- **Upstream test inventory.** For [AET-041](tasks/041-conformance-upstream.md), inventory one small Bionic case that matches a tested contract. Record revision, license, harness prerequisites and the matching Aether fixture.
- **Help wanted.** [AET-041](tasks/041-conformance-upstream.md) and [AET-097](tasks/097-throughput-art.md) are proposed for help wanted. For AET-097, start by reviewing the checksums and phase boundaries in the recorded samples.

Discuss architecture or compatibility changes in the relevant Issue. Describe the contract and what observation will establish it. Use project-owned fixtures and keep the CLI usable headlessly. Link the ADR when the change affects a decision.

## Build and test

The certified host is macOS on Apple Silicon. The [toolchain instructions](tasks/010-toolchain-e-regressao.md) give the pinned Rust, Android NDK and SDK versions.

```sh
cargo build --locked
cargo fmt --check
tests/verify.sh
```

`tests/verify.sh` builds fixtures and checks [M00](docs/engineering/baseline-m00.md). Run `cargo test --locked` for a quick Rust check after fixtures are built. Use `tests/verify.sh --android` when the change needs the locked Android reference. [Differential setup and oracles](tests/differential/README.md)

## Reproduce measurements

- Run `tests/differential/host/arm64-bench.sh` for the native ARM64 comparison. Record pairing, warmups, checksums and environment. [AET-042](tasks/042-bench-arm64.md)
- Use the [ART harness](tests/differential/README.md) with the locked inputs. Preserve DEX hashes, collector, trace mode and case parameters. Record the physical Android and locked emulator profiles separately.
- Keep uninstrumented samples when using a diagnostic build. Record toolchain, OS build, power and thermal conditions where relevant. Report medians, dispersion and the location of raw evidence.

## Submit a pull request

Link the AET task or bug, describe the observed contract and list the checks you ran. State any gaps in verification. Update the task and its evidence when completing work. Follow the [roadmap automation guide](.github/roadmap/README.md) to regenerate the public catalogue.

## License and third-party contributions

Original contributions to Aether are submitted under the [Apache License, Version 2.0](LICENSE), unless explicitly stated otherwise. Only submit material you have the right to contribute under its applicable terms. Keep existing third-party copyright, license and attribution notices intact, identify upstream revisions and modifications, and update [third-party notices](THIRD_PARTY_NOTICES.md) and the [provenance register](docs/compatibility/proveniencia-upstream.md) when introducing external material. Do not submit proprietary Android or vendor artifacts without permission to redistribute them.
