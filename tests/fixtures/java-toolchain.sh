# Toolchain Java das fixtures DEX do framework. Carregue com `. tests/fixtures/java-toolchain.sh`.
# Os digests fixados em framework-probe.py e m03.rs saem do javac 25 com
# --release 11 e do d8 do build-tools 36.1.0. O javac 25 da Oracle (25+37)
# e o 25.0.5 e o 27.0.1 do Homebrew geraram os mesmos bytes. O javac 21 do
# JBR gerou outros, por isso o PATH não escolhe o compilador.
#
# Uma fixture com outro conjunto comprovado define EXPECTED_JAVAC_MAJORS antes
# de carregar este arquivo, com as versões maiores que reproduziram seu digest.

EXPECTED_JAVAC_MAJORS=${EXPECTED_JAVAC_MAJORS:-25}
EXPECTED_BUILD_TOOLS=36.1.0

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
java_home=${AETHER_JAVA_HOME:-}
if [ -z "$java_home" ]; then
    for major in $EXPECTED_JAVAC_MAJORS; do
        java_home=$(/usr/libexec/java_home -v "$major" 2>/dev/null || true)
        [ -n "$java_home" ] && break
    done
fi
javac="$java_home/bin/javac"
javac_version=$("$javac" -version 2>&1 || true)
javac_major=${javac_version#javac }
javac_major=${javac_major%%.*}
case " $EXPECTED_JAVAC_MAJORS " in
    *" $javac_major "*) ;;
    *)
        echo "erro: javac $EXPECTED_JAVAC_MAJORS esperado, encontrado '$javac_version' em '$java_home'; defina AETHER_JAVA_HOME" >&2
        exit 1
        ;;
esac
android_jar="$sdk/platforms/android-35/android.jar"
build_tools="$sdk/build-tools/$EXPECTED_BUILD_TOOLS"
d8="$build_tools/d8"
dexdump="$build_tools/dexdump"
for tool in "$android_jar" "$d8" "$dexdump"; do
    test -e "$tool" || { echo "erro: $tool ausente" >&2; exit 1; }
done
echo "$javac_version ($java_home), build-tools $EXPECTED_BUILD_TOOLS" >&2
