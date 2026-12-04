# Ambiente comum das fixtures ELF Android. Carregue com `. ../ndk.sh`.
# Exige o Android NDK r28c em ANDROID_NDK_HOME ou no caminho padrão do SDK.

EXPECTED_NDK="28.2.13676358"
API_LEVEL=35

sdk_root=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
ndk=${ANDROID_NDK_HOME:-"$sdk_root/ndk/$EXPECTED_NDK"}
revision=$(sed -n 's/^Pkg.Revision = //p' "$ndk/source.properties" 2>/dev/null || true)
if [ "$revision" != "$EXPECTED_NDK" ]; then
    echo "erro: NDK $EXPECTED_NDK esperado, encontrado '$revision' em $ndk" >&2
    exit 1
fi
ndk_bin="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin"

# build_elf <dir> <página máxima> <fonte> <biblioteca> [opções extras...]
# Gera <dir>/build/<biblioteca> sem libc, CRT nem TLS. RELRO fica desligado,
# exceto quando as opções extras pedem `-Wl,-z,relro`, que vem depois e
# prevalece no lld.
build_elf() {
    dir=$1
    page=$2
    source=$3
    library=$4
    shift 4
    mkdir -p "$dir/build"
    (
        cd "$dir"
        "$ndk_bin/clang" \
            --target=aarch64-linux-android$API_LEVEL \
            -O2 -fPIC -ffreestanding \
            -fvisibility=hidden \
            -fno-stack-protector \
            -fno-asynchronous-unwind-tables -fno-unwind-tables \
            -ffile-prefix-map="$dir"=. \
            -nostdlib -shared \
            "-Wl,-soname,$library" \
            -Wl,-z,norelro \
            "$@" \
            "-Wl,-z,max-page-size=$page" \
            -Wl,-z,defs \
            -Wl,--build-id=sha1 \
            -Wl,--hash-style=gnu \
            -o "build/$library" \
            "$source"
    )
}
