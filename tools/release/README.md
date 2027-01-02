# Offline QuickCore base

**Repack pending for `runtime-78488cf5be5e`.** The pinned archive contains
`essentials/framework/visual-worker-v5/classes.dex`. The current runtime
requires `essentials/framework/visual-worker-v11/classes.dex`. Restoring the
old layout translates directory names only. Packaging must still fail when
the required worker is absent.

Prepare a new isolated export with the matching worker and native libraries.
The archived `target/android-runtime/libaether_runtime_visual.so` and the
local `essentials/android/runtime/libaether_runtime_visual.so` differ. Keep
the local input intact and verify the provenance of the selected build.
Restore into a fresh destination without overlaying the checkout.

Before publishing, check the new archive against `runtime.py`'s `REQUIRED`
list and verify the installed fixture's first frame and reopen on the
isolated runner with `verify_install.sh`. Update `base.txt` and
`runtime.sha256` together when the replacement base is approved.
