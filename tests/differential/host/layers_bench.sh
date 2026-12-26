#!/bin/sh
# AET-221: one frame of layers in Metal by hand, in the Zephyr core and in
# ANGLE, and with textures that only the GPU can reach. Opens no window. Prints one line per process and scene, then compares
# the pictures. usage: layers_bench.sh [rounds] [frames]
set -eu
export MACOSX_DEPLOYMENT_TARGET=26.0
cd "$(dirname "$0")/../../.."
rounds=${1:-5} FRAMES=${2:-300}
sdk=${ANDROID_HOME:-$HOME/Library/Android/sdk}
angle=$sdk/emulator/lib64/gles_angle
inc=$sdk/ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-layers.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
for headers in EGL GLES3 KHR; do ln -s "$inc/$headers" "$work/$headers"; done
xcrun clang -O2 -fobjc-arc -Wall -Wextra -Werror -framework Metal -framework Foundation -I"$work" \
    tests/differential/host/layers_bench.m -o "$work/bench"
core=$(cargo test --offline --release --lib --features keystore,zephyr-core --no-run --message-format=json 2>"$work/build" |
    python3 -c 'import json,sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("executable"): print(m["executable"])') || { cat "$work/build"; exit 1; }
[ -n "$core" ] || { cat "$work/build"; exit 1; }
one() {
    printf '{"pressure":%s}\n' "$(sysctl -n kern.memorystatus_vm_pressure_level)"
    case $1 in
    metal | private) "$work/bench" $1 src/platforms/macos/metal/compose.metal "$FRAMES" "$work/$1" ;;
    angle) "$work/bench" angle "$angle" "$FRAMES" "$work/angle" ;;
    core) FRAMES=$FRAMES PICTURE=$work/core "$core" --ignored --exact --nocapture --test-threads=1 \
        platforms::macos::metal::tests::layers_bench >"$work/out" || { cat "$work/out"; exit 1; }
        grep '^{' "$work/out" ;;
    esac
}
i=0
while [ $i -lt "$rounds" ]; do
    if [ $((i % 2)) = 0 ]; then order="metal core private angle"; else order="angle private core metal"; fi
    for who in $order; do one $who; done
    i=$((i + 1))
done
python3 -I - "$work" <<'P'
import sys
from array import array
def load(who, scene): return open(f"{sys.argv[1]}/{who}.{scene}", "rb").read()
bad = False
for scene in ("app", "layers64"):
    floor = load("metal", scene)
    for who in ("core", "private", "angle"):
        other = load(who, scene)
        most = max(abs(a - b) for a, b in zip(floor, other))
        differ = sum(a != b for a, b in zip(floor, other))
        print(f"{scene}: {who} against metal, {differ} of {len(floor)} bytes differ, by at most {most}")
        bad |= most > 2
sys.exit(bad)
P
