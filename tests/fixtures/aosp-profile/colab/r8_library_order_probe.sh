#!/bin/bash
# Which definition R8 uses when two library jars define the same class.
#
# usage: r8_library_order_probe.sh R8_JAR WORK
#
# A program class overrides Base.hidden(int), which only the "full" library jar
# declares; the "stub" jar defines Base without it, as the prebuilt SDK does for
# android.os.Binder. The override survives shrinking only when R8 sees the full
# definition. The probe runs R8 with the full jar first, with the stub first, and
# with the stub on the command line and the full jar as -libraryjars of a rules
# file, the position the recipe's system-server.pro patch has.
set -euo pipefail
r8=$1 work=$2
mkdir -p "$work"
cd "$work"
mkdir -p stub/p full/p prog/q
echo 'package p; public class Base { public Base() {} }' > stub/p/Base.java
echo 'package p; public class Base { public Base() {} public String hidden(int c) { return null; } }' > full/p/Base.java
cat > prog/q/Main.java <<'EOF'
package q; public class Main { static class Impl extends p.Base { public String hidden(int c) { return "x"; } }
  public static Object make() { return new Impl(); } }
EOF
javac -d stubc stub/p/Base.java && jar cf stub.jar -C stubc .
javac -d fullc full/p/Base.java && jar cf full.jar -C fullc .
javac -cp full.jar -d progc prog/q/Main.java && jar cf prog.jar -C progc .
echo '-keep class q.Main { public static java.lang.Object make(); }' > keep.pro
printf -- '-include %s/keep.pro\n-libraryjars %s/full.jar\n' "$PWD" "$PWD" > rules-after.pro
jdk=$(dirname "$(dirname "$(command -v javac)")")
kept() {
    local name=$1 conf=$2; shift 2
    mkdir -p "out-$name"
    java -cp "$r8" com.android.tools.r8.R8 --release --min-api 30 --output "out-$name" --pg-conf "$conf" \
        "$@" --lib "$jdk" --pg-map-output "map-$name.txt" prog.jar
    grep -c 'hidden' "map-$name.txt" || true
}
full_first=$(kept full-first keep.pro --lib full.jar --lib stub.jar)
stub_first=$(kept stub-first keep.pro --lib stub.jar --lib full.jar)
rules_after=$(kept rules-after rules-after.pro --lib stub.jar)
echo "override kept: full first=$full_first stub first=$stub_first rules file after command line=$rules_after"
[[ $full_first == 1 && $stub_first == 0 && $rules_after == 0 ]]
echo "R8 uses the first library definition; -libraryjars in a rules file cannot precede the command line"
