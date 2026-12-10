#!/bin/sh
# Monta o APK de teste da AET-020 com o Android SDK (build-tools 36.1.0,
# plataforma android-35) e o Native Probe da AET-065.
# Uso: ANDROID_HOME=/caminho/do/sdk ./build.sh
#
# O digest registrado em verify.sh foi reproduzido com o javac 21.0.7 do JBR,
# 25 da Oracle, 25.0.5 e 27.0.1 do Homebrew. O ZIP grava o modo Unix das
# entradas, por isso os modos são fixados abaixo e o digest não depende da umask.
set -eu
EXPECTED_JAVAC_MAJORS="21 25 27"

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../java-toolchain.sh"
BUILD_TOOLS="$EXPECTED_BUILD_TOOLS"
PLATFORM="android-35"
API_LEVEL=35

sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
tools="$sdk/build-tools/$BUILD_TOOLS"
android_jar="$sdk/platforms/$PLATFORM/android.jar"
for required in "$tools/aapt2" "$tools/d8" "$tools/zipalign" "$android_jar"; do
    [ -e "$required" ] || { echo "erro: $required ausente" >&2; exit 1; }
done

# A biblioteca nativa é exatamente o artefato da AET-065.
probe="$here/../native-probe/build/libprobe.so"
[ -f "$probe" ] || "$here/../native-probe/build.sh" > /dev/null

out="$here/build"
work="$out/work"
rm -rf "$work"
mkdir -p "$work/classes" "$work/dex" "$work/stage/lib/arm64-v8a"

"$tools/aapt2" link \
    --manifest "$here/AndroidManifest.xml" \
    -I "$android_jar" \
    --min-sdk-version $API_LEVEL --target-sdk-version $API_LEVEL \
    --version-code 1 --version-name 1.0 \
    -o "$work/base.apk"

"$javac" --release 11 -nowarn -cp "$android_jar" -d "$work/classes" \
    "$here/src/dev/aether/probe/MainActivity.java"
"$tools/d8" --release --min-api $API_LEVEL --lib "$android_jar" \
    --output "$work/dex" "$work/classes/dev/aether/probe/MainActivity.class"

cp "$work/dex/classes.dex" "$work/stage/classes.dex"
cp "$probe" "$work/stage/lib/arm64-v8a/libprobe.so"
# Modos e datas fixos para o ZIP ser reproduzível.
chmod 0644 "$work/stage/classes.dex"
chmod 0755 "$work/stage/lib/arm64-v8a/libprobe.so"
find "$work/stage" -exec touch -t 198001010000 {} +

cp "$work/base.apk" "$work/unaligned.apk"
(
    cd "$work/stage"
    zip -q -X -D -9 "$work/unaligned.apk" classes.dex
    # Bibliotecas sem compressão, para poderem ser mapeadas do APK.
    zip -q -X -D -0 "$work/unaligned.apk" lib/arm64-v8a/libprobe.so
)
# -P 16: bibliotecas .so alinhadas a 16 KiB dentro do ZIP.
"$tools/zipalign" -f -P 16 4 "$work/unaligned.apk" "$out/probe.apk"

cd "$out"
shasum -a 256 probe.apk
