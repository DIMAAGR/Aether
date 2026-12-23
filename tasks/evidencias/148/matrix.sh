#!/bin/sh
# Pós-M06 batch matrix (builds 32 and 33). Each step runs once through evidence-run; failures
# are recorded and independent steps continue. ONLY="a b" repeats the named steps. Session cases run serially.
cd /Users/italomatos/developer/miscelaneous/aether || exit 2
E=$HOME/.local/share/aether-context-tools/bin/evidence-run
OUT=${1:?usage: matrix.sh <tsv> <native-tag>}
TAG=${2:?native tag}
[ -n "$ONLY" ] || : > "$OUT"
step() {
  name=$1; shift
  case " ${ONLY:-$name} " in *" $name "*) ;; *) return 0;; esac
  line=$("$E" "$@" 2>&1 | sed -n 's/^Evidência completa: //p')
  rc=$(cat "$line/exit.txt")
  printf '%s\t%s\t%s\n' "$name" "$rc" "$line" >> "$OUT"
}
ACT="src/core/app/activity.rs src/core/app/activity/install_receipt.rs src/core/app/activity/artd.rs src/core/app/activity/binder_domain.rs src/core/app/activity/binder_grants.rs src/core/app/activity/binder_policy.rs src/core/app/activity/managed.rs src/core/app/activity/package_cache.rs src/core/app/activity/visual.rs src/core/app/activity/visual_request.rs src/core/app/activity/volume.rs src/core/app/activity/boot_files.rs src/core/app/activity/child_sample.rs tasks/evidencias/148/lease.rs"
# What the snapshot tests compare: the Counter's own packages, from native-counter.
export AETHER_LIST_REFERENCE=$PWD/essentials/references/counter-packages
export AETHER_LIST_APK=$PWD/essentials/apps/installed-dev.aether.probes.counter/counter.apk
export AETHER_RESTRICTIONS_APP=dev.aether.probes.counter
# Local contracts
step fmt-activity rustfmt --edition 2024 --check --config skip_children=true $ACT
step fmt-all cargo fmt --all -- --check
step fmt-dashboard cargo fmt --manifest-path tests/support/dashboard/Cargo.toml -- --check
step catalog-build rustc --edition 2024 --test -O tasks/evidencias/141/catalog.rs -o target/catalog32
step catalog target/catalog32 --nocapture --test-threads=1
step check-default cargo check --locked --lib --bin aether --test differential
step check-keystore cargo check --locked --features keystore --test differential
step artifact cargo test --locked --lib core::app::worker::artifact
step bitten cargo test --locked --features keystore --lib only_long_work_is_bitten
step hosted-keystore cargo test --locked --features keystore --bin aether -- hosted:: apps::
step hosted-native cargo test --locked --features art-launch-client --bin aether hosted::
step lib-native cargo test --locked --features art-launch-client --lib -- --include-ignored installd::tests scan_io projected_owner_belongs_to_the_export_across_aliases_and_fd_reuse framework_is_private_and_exact seal_excludes_writers host_service binder::offers core::app::activity core::app::worker::artifact platforms::macos::confinement platforms::macos::memory::file
step lib-keystore cargo test --locked --features keystore --lib -- --include-ignored installd::tests scan_io projected_owner_belongs_to_the_export_across_aliases_and_fd_reuse framework_is_private_and_exact seal_excludes_writers shared::algorithms::digest core::app::activity core::app::worker::artifact binder::offers binder::policy::visual_tests binary_xml user_settings package::settings terminate_owned_child_preserves_status platforms::macos::confinement platforms::macos::memory::file android::admission package::manifest readiness::classifier visual_product app_volume null_device kill_tests installation_requires only_a_non_linux apk_tree external_storage install_receipt subsystems::android::zygote native_code_images elf:: binder_domain::artd
step recovery cargo test --locked --features recovery-fault --lib -- subsystems::linux::descriptors subsystems::linux::memory
step clippy-native cargo clippy --locked --features art-launch-client --lib --bin aether -- -D warnings
step clippy-keystore cargo clippy --locked --features keystore --lib -- -D warnings
step py-hosted python3 tests/differential/hosted_launch_test.py
step py-shutdown python3 tests/differential/activity-shutdown-test.py
step py-cache python3 tests/differential/package_cache_test.py
step py-readiness python3 tests/differential/host_readiness_test.py
step py-identity python3 tests/differential/visual_identity_test.py
step py-ownership python3 tests/differential/visual_ownership_test.py
step py-graphics python3 tests/differential/graphics_profile_test.py
step py-batch python3 tests/support/test_batch.py
step dash-test cargo test --locked --all-targets --manifest-path tests/support/dashboard/Cargo.toml --target-dir target
step dash-clippy cargo clippy --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --all-targets -- -D warnings
step dash-build cargo build --release --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target
step dash-version target/release/aether-dashboard --version
step diff-check /usr/bin/git diff --check
step marcos sh tasks/marcos.sh --check
step lease-build rustc --edition 2024 -D warnings tasks/evidencias/148/lease.rs -o target/lease32
step session-snapshot-build rustc --edition 2024 -D warnings tasks/evidencias/141/session_snapshot.rs -o target/session_snapshot32
step native-snapshot-build rustc --edition 2024 -D warnings tasks/evidencias/141/native_snapshot.rs -o target/native_snapshot32
# Native client, then restore the default CLI
step native-build cargo build --release --locked --features art-launch-client
case " ${ONLY:-native-build} " in *" native-build "*) cp target/release/aether "target/release/aether-native-$TAG" ;; esac
step native-counter python3 -c 'import runpy,uuid,sys; m=runpy.run_path("tests/differential/m05_suite.py"); s=m["suite_store"]; case=m["Case"]("native-counter","Pós-M06","native-counter",lambda path:m["command"](path,sys.argv[1:])); sys.exit(m["run"]([[case]],s.destination(s.ROOT,"m06",uuid.uuid4().hex[:10])))' "target/release/aether-native-$TAG" run dev.aether.probes.counter -l --hold 1
step keystore-build cargo build --release --locked --features keystore
step version target/release/aether --version
step dash-cli-version target/release/aether dashboard --version
step shasum shasum -a 256 target/release/aether "target/release/aether-native-$TAG"
step v6 target/release/aether test m06 --only v6-public --only v6-temporary
step lease python3 -c 'import runpy,uuid,sys; m=runpy.run_path("tests/differential/m05_suite.py"); s=m["suite_store"]; case=m["Case"]("volume-lease","Pós-M06","volume-lease",lambda path:m["command"](path,sys.argv[1:])); sys.exit(m["run"]([[case]],s.destination(s.ROOT,"m06",uuid.uuid4().hex[:10])))' target/lease32
step volume-off python3 -c 'import runpy,uuid,sys; m=runpy.run_path("tests/differential/m05_suite.py"); s=m["suite_store"]; case=m["Case"]("volume-off","Pós-M06","volume-off",lambda path:m["command"](path,sys.argv[1:])); sys.exit(m["run"]([[case]],s.destination(s.ROOT,"m06",uuid.uuid4().hex[:10])))' target/release/aether run counter --hold 1
# AET-149 build 38: guest controls from the APK's native code, alone and beside another session
step isolation python3 tasks/evidencias/149/isolation.py target/release/aether
step isolation-pair python3 tasks/evidencias/149/isolation.py target/release/aether --with counter
# AET-149 build 41: the first third-party APK opens, frames and closes (AET-118 calculator)
step calculator target/release/aether run essentials/apps/installed-org.fossify.math/org.fossify.math.apk -l --hold 1
# Build 43: the listing names every admitted app; the calculator is installed. The
# catalogue grew since, and the user's own apps are listed after it.
step list-apps sh -c 'target/release/aether list apps --json | tee /dev/stderr | grep -q "\"package\":\"org.fossify.math\".*\"state\":\"installed\"" && test "$(target/release/aether list apps --json | grep -c "\"package\"")" -ge 8'
# AET-149 build 42: functional battery on the installed calculator through the
# instrumented presenter (counter-audit only), then restore the default CLI.
step script-build cargo build --release --locked --features counter-audit
step calc-input env AETHER_APP_SCRIPT="$PWD/tasks/evidencias/118/calculator-input-1080x2400.script" target/release/aether run org.fossify.math -l --hold 120
step calc-reopen env AETHER_APP_SCRIPT="$PWD/tasks/evidencias/118/calculator-reopen.script" target/release/aether run org.fossify.math -l --hold 120
step calc-history python3 -I tasks/evidencias/118/calculator_history.py
step calc-controls sh tasks/evidencias/118/script_controls.sh target/release/aether
step keystore-restore cargo build --release --locked --features keystore
echo done >> "$OUT"
