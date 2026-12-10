#!/usr/bin/env bash
# Probe the R8 library patch of workspace.py with a given R8 jar.
#
#   r8_library_probe.sh R8_JAR SDK_CURRENT UPSTREAM_RULES WORK
#
# SDK_CURRENT holds the r1 prebuilts/sdk/current jars: system/android.jar,
# system-server/android.jar and module-lib/framework-{tethering,connectivity-t}.jar.
# UPSTREAM_RULES is the r1 packages/modules/common/proguard/system-server.pro.
# A probe class that references android.nfc.cardemulation.CardEmulation is shrunk
# the way Soong runs strict system server R8: system-server/android.jar as library
# and the rules file reached through -include from the tree root. The upstream
# rules must fail on the missing class and the patched rules must pass.
set -euo pipefail
[[ $# == 4 ]] || { echo "usage: $0 R8_JAR SDK_CURRENT UPSTREAM_RULES WORK" >&2; exit 2; }
r8=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
sdk=$(cd "$2" && pwd)
upstream=$(cd "$(dirname "$3")" && pwd)/$(basename "$3")
work=$4
here=$(cd "$(dirname "$0")" && pwd)
java=${JAVA_HOME:+$JAVA_HOME/bin/}java
javac=${JAVA_HOME:+$JAVA_HOME/bin/}javac
jar=${JAVA_HOME:+$JAVA_HOME/bin/}jar
[[ ! -e $work ]] || { echo "$work already exists" >&2; exit 2; }
mkdir -p "$work/src/p" "$work/classes" "$work/tree/packages/modules/common/proguard"
for f in system/android.jar system-server/android.jar module-lib/framework-tethering.jar \
        module-lib/framework-connectivity-t.jar; do
    mkdir -p "$work/tree/prebuilts/sdk/current/$(dirname "$f")"
    cp "$sdk/$f" "$work/tree/prebuilts/sdk/current/$f"
done
cat > "$work/src/p/Probe.java" <<'EOF'
package p;
public class Probe {
    public static Object holder() {
        return android.nfc.cardemulation.CardEmulation.getInstance(null);
    }
}
EOF
"$javac" -d "$work/classes" -cp "$sdk/system/android.jar" "$work/src/p/Probe.java"
(cd "$work/classes" && "$jar" cf ../probe.jar p)
rules=$work/tree/packages/modules/common/proguard/system-server.pro
printf -- '-keep class p.Probe { *; }\n-dontoptimize\n-dontobfuscate\n-include packages/modules/common/proguard/system-server.pro\n' \
    > "$work/tree/root.pro"
"$java" -version 2>&1 | head -1
"$java" -cp "$r8" com.android.tools.r8.R8 --version | head -1
shasum -a 256 "$r8" "$upstream" "$sdk"/system/android.jar "$sdk"/system-server/android.jar \
    "$sdk"/module-lib/framework-tethering.jar "$sdk"/module-lib/framework-connectivity-t.jar
run() {
    mkdir "$work/out-$1"
    (cd "$work/tree" && "$java" -cp "$r8" com.android.tools.r8.R8 --release --min-api 30 \
        --lib prebuilts/sdk/current/system-server/android.jar --output "$work/out-$1" \
        --pg-conf root.pro "$work/probe.jar") > "$work/r8-$1.log" 2>&1
}
cp "$upstream" "$rules"
if run upstream; then
    echo "upstream rules unexpectedly passed" >&2; exit 1
fi
grep -q 'Missing class android.nfc.cardemulation.CardEmulation' "$work/r8-upstream.log"
echo "upstream rules: $(grep -m1 'Missing class' "$work/r8-upstream.log")"
PYTHONDONTWRITEBYTECODE=1 python3 -c '
import sys; sys.path.insert(0, sys.argv[1])
import workspace
data = open(sys.argv[2], "rb").read()
if workspace.sha256(data) != workspace.R8_PINNED[workspace.R8_RULES]:
    sys.exit("upstream rules differ from r1")
open(sys.argv[3], "wb").write(workspace.r8_rules(data))
' "$here" "$upstream" "$rules"
run patched
[[ -s $work/out-patched/classes.dex ]]
echo "patched rules: R8 passed and wrote classes.dex"
shasum -a 256 "$rules"
