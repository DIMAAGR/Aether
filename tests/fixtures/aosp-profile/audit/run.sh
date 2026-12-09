#!/bin/sh
# Auditoria do fechamento de dependências M05/M06 sobre o Android de referência.
# Lê a imagem fixada em reference.lock, extrai system, vendor e os payloads APEX
# com o debugfs do e2fsprogs e roda as análises desta pasta. Só leitura de
# artefatos e de fontes r1; nenhuma execução Android.
#
#   tests/fixtures/aosp-profile/audit/run.sh [saida]
set -eu
cd "$(dirname "$0")/../../../.."
here=tests/fixtures/aosp-profile/audit
out=${1:-target/differential/aet-030-closure-audit}
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
image=$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a
debugfs=${AETHER_DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
aapt2=$sdk/build-tools/35.0.0/aapt2
dexdump=$sdk/build-tools/35.0.0/dexdump
readelf=$(ls -d "$sdk"/ndk/*/toolchains/llvm/prebuilt/darwin-x86_64/bin/llvm-readelf | tail -1)
flags=target/differential/aet-030-composition-research/ap3a-flags.tar.gz
profile=target/m05-aosp-profile/16d41c0ca10c222ab8c65d9d21099c3ce43a93cb2b6cda17d866a57f91b9a3d7
tag=refs/tags/android-15.0.0_r1

pin() { test "$(shasum -a 256 "$1" | cut -d ' ' -f1)" = "$2" || { echo "digest divergente: $1" >&2; exit 1; }; }
for f in system.img vendor.img; do
    pin "$image/$f" "$(sed -n "s/^sha256_$f=//p" tests/differential/reference.lock)"
done
pin "$flags" d6f7b6d59107ed1f118d83ef0dde53523409af65d59b202b1f21861eaf115e56
pin "$profile/system/framework/framework-res.apk" 1facfaf91ee8d4653309139c0f8751b1076232f17123a11faebc842e8f2a16cb

mkdir -p "$out/ref/vendor" "$out/apex" "$out/capex" "$out/src" "$out/api" "$out/ap3a"
# Layout fixado pelo digest de reference.lock: o super GPT começa no setor 4096
# e a extensão linear de system começa no setor 2048 dele. Vendor é a única
# partição GPT, setores 2048 a 210943.
dd if="$image/system.img" of="$out/system.ext4" bs=4096 skip=768 count=217723 2>/dev/null
dd if="$image/vendor.img" of="$out/vendor.ext4" bs=512 skip=2048 count=208896 2>/dev/null
"$debugfs" -R "rdump /system $out/ref" "$out/system.ext4" >/dev/null 2>&1 || true
"$debugfs" -R "rdump / $out/ref/vendor" "$out/vendor.ext4" >/dev/null 2>&1 || true
test -s "$out/ref/system/framework/framework.jar" && test -d "$out/ref/vendor/lib64"
rm -f "$out/system.ext4" "$out/vendor.ext4"

for f in "$out"/ref/system/apex/*.apex "$out"/ref/system/apex/*.capex; do
    n=$(basename "$f"); n=${n%.*}; d=$out/apex/$n
    rm -rf "$d"; mkdir -p "$d/p"
    case $f in
        *.capex) unzip -q -p "$f" original_apex > "$d/original.apex"; src=$d/original.apex ;;
        *) src=$f ;;
    esac
    unzip -q -o "$src" apex_payload.img apex_manifest.pb -d "$d"
    "$debugfs" -R "rdump / $d/p" "$d/apex_payload.img" >/dev/null 2>&1 || true
    rm -f "$d/apex_payload.img" "$d/original.apex"
done
for m in permission extservices adservices; do
    rm -rf "$out/capex/$m"; mkdir -p "$out/capex/$m"
    cp -R "$out/apex/com.google.android.$m/p" "$out/capex/$m/payload"
done

fetch() { # projeto caminho destino
    curl -fsSL "https://android.googlesource.com/$1/+/$tag/$2?format=TEXT" | base64 -D > "$3"
}
fetch platform/frameworks/base services/java/com/android/server/SystemServer.java "$out/src/SystemServer.java"
pin "$out/src/SystemServer.java" 9c25841942a67ba8eb23cb2f34ed8ff3751c39aa5e84b3e3bb1d0a0faeeb675d
grep -v '^#' "$here/api.lock" | while read -r digest name project dir file; do
    fetch "platform/packages/modules/$project" "$dir/api/$file" "$out/api/$name"
    pin "$out/api/$name" "$digest"
done
tar xzf "$flags" -C "$out/ap3a"

{
    echo "## Fechamento DT_NEEDED"
    python3 -I "$here/elf_closure.py" "$out" "$readelf" src/subsystems/linux/arch/aarch64_darwin/art-images.tsv \
        "$out/elf-closure.json" system_server=/system/lib64/libandroid_servers.so \
        app_process=/system/bin/app_process64 android_runtime=/system/lib64/libandroid_runtime.so \
        hwui=/system/lib64/libhwui.so libandroid=/system/lib64/libandroid.so egl=/system/lib64/libEGL.so \
        gles=/system/lib64/libGLESv2.so vulkan=/system/lib64/libvulkan.so \
        surfaceflinger=/system/bin/surfaceflinger installd=/system/bin/installd \
        keystore2=/system/bin/keystore2 gpuservice=/system/bin/gpuservice
    echo "## SystemServer r1"
    python3 -I "$here/system_server.py" "$out/src/SystemServer.java" "$out/system-server.json"
    echo "## Javalib Google x API r1"
    python3 -I "$here/javalib_coherence.py" "$PWD/$out" "$out/api" "$out/javalib.json"
    echo "## Javalib Google x API r1 por descritor"
    python3 -I "$here/javalib_descriptors.py" "$PWD/$out" "$out/api" "$out/javalib-descriptors.json"
    echo "## aconfig Google x release ap3a"
    python3 -I "$here/aconfig_values.py" "$out/ap3a" "$out/capex"
    echo "## IDs de recursos internos do framework.jar Google"
    python3 -I "$here/resource_ids.py" "$out/ref/system/framework/framework.jar" \
        "$profile/system/framework/framework-res.apk" "$out/ref/system/framework/framework-res.apk" "$aapt2" "$dexdump"
} | tee "$out/summary.txt"
(cd "$out" && shasum -a 256 summary.txt elf-closure.json system-server.json javalib.json javalib-descriptors.json src/SystemServer.java api/*.txt > SHA256SUMS)
