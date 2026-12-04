#!/bin/sh
# Ambiente Android de referência do Aether (AET-004).
#
# Uso: tests/differential/reference.sh <comando>
#   create   cria o AVD dedicado, sem tocar em outros AVDs
#   start    reaproveita o emulador do AVD se ele já estiver no ar; senão
#            inicia sem janela e espera o boot terminar
#   serial   imprime o serial do emulador do AVD em execução
#   check    confere imagem, dispositivo e páginas contra reference.lock;
#            com --hashes, também os SHA-256 da imagem de sistema
#   info     imprime a configuração observada (chave=valor)
#   hashes   imprime o SHA-256 dos arquivos da imagem de sistema
#   stop     encerra o emulador do AVD
#
# Variáveis: ANDROID_HOME (padrão ~/Library/Android/sdk) e
# AETHER_REF_PORT (porta do console, padrão 5584, serial emulator-5584).
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
lock="$here/reference.lock"

AVD=Aether_API35_16K
PACKAGE="system-images;android-35;google_apis_ps16k;arm64-v8a"
DEVICE=pixel_8
port=${AETHER_REF_PORT:-5584}

sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb="$sdk/platform-tools/adb"
emulator="$sdk/emulator/emulator"
avdmanager="$sdk/cmdline-tools/latest/bin/avdmanager"
image="$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a"
avd_home=${ANDROID_AVD_HOME:-$HOME/.android/avd}
config="$avd_home/$AVD.avd/config.ini"

die() { echo "erro: $*" >&2; exit 1; }

expected() { sed -n "s/^$1=//p" "$lock"; }

# Serial do emulador que executa este AVD, ou vazio. Outros emuladores em
# execução não são usados.
serial() {
    "$adb" start-server > /dev/null 2>&1 || true
    for s in $("$adb" devices | awk '/^emulator-[0-9]+\tdevice$/ { print $1 }'); do
        name=$("$adb" -s "$s" emu avd name 2> /dev/null | head -n 1 | tr -d '\r')
        if [ "$name" = "$AVD" ]; then
            echo "$s"
            return 0
        fi
    done
}

set_config() {
    if grep -q "^$1=" "$config"; then
        sed -i '' "s|^$1=.*|$1=$2|" "$config"
    else
        echo "$1=$2" >> "$config"
    fi
}

create() {
    [ -f "$image/source.properties" ] || die "imagem ausente: rode sdkmanager --install \"$PACKAGE\""
    if [ -f "$config" ]; then
        echo "AVD $AVD já existe"
    else
        echo no | "$avdmanager" create avd -n "$AVD" -k "$PACKAGE" -d "$DEVICE" > /dev/null
        echo "AVD $AVD criado"
    fi
    # Configuração fixa da referência. Sem snapshots: cada boot é frio.
    set_config hw.ramSize 2048
    set_config disk.dataPartition.size 2G
    set_config hw.gpu.enabled yes
    set_config hw.gpu.mode swiftshader_indirect
    set_config hw.audioInput no
    set_config hw.audioOutput no
    set_config fastboot.forceColdBoot yes
}

start() {
    s=$(serial)
    if [ -n "$s" ]; then
        echo "reaproveitando $s"
    else
        [ -f "$config" ] || die "AVD $AVD inexistente: rode $0 create"
        free_kib=$(df -k "$avd_home" | awk 'NR == 2 { print $4 }')
        [ "$free_kib" -ge 4194304 ] || die "menos de 4 GiB livres em $avd_home"
        mkdir -p "$root/target/differential"
        log="$root/target/differential/emulator.log"
        nohup "$emulator" -avd "$AVD" -port "$port" -no-window -no-audio \
            -no-boot-anim -no-snapshot -gpu swiftshader_indirect \
            > "$log" 2>&1 &
        s="emulator-$port"
        echo "iniciando $s (log em $log)"
        "$adb" -s "$s" wait-for-device
    fi
    elapsed=0
    until [ "$("$adb" -s "$s" shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ]; do
        [ "$elapsed" -lt 600 ] || die "boot não terminou em 600 s"
        sleep 5
        elapsed=$((elapsed + 5))
    done
    echo "boot concluído em $s"
}

prop() { "$adb" -s "$s" shell getprop "$1" | tr -d '\r'; }

info() {
    s=$(serial)
    [ -n "$s" ] || die "emulador do AVD $AVD não está em execução: rode $0 start"
    echo "serial=$s"
    echo "avd=$AVD"
    echo "pacote=$PACKAGE"
    echo "revisao_imagem=$(sed -n 's/^Pkg.Revision=//p' "$image/source.properties")"
    echo "emulador=$("$emulator" -version 2> /dev/null | sed -n 's/^Android emulator version //p' | head -n 1)"
    echo "abi=$(prop ro.product.cpu.abi)"
    echo "abilist=$(prop ro.product.cpu.abilist)"
    echo "versao=$(prop ro.build.version.release)"
    echo "api=$(prop ro.build.version.sdk)"
    echo "fingerprint=$(prop ro.build.fingerprint)"
    echo "build_id=$(prop ro.build.id)"
    echo "build_tipo=$(prop ro.build.type)"
    echo "patch_seguranca=$(prop ro.build.version.security_patch)"
    echo "produto=$(prop ro.product.name)"
    echo "kernel=$("$adb" -s "$s" shell uname -srm | tr -d '\r')"
    echo "pagina_getconf=$("$adb" -s "$s" shell getconf PAGE_SIZE | tr -d '\r')"
    echo "pagina_kernel=$("$adb" -s "$s" shell grep -h KernelPageSize /proc/self/smaps | sort -u | awk '{ print $2 $3 }' | tr '\n' ' ' | sed 's/ $//')"
}

hashes() {
    cd "$image"
    shasum -a 256 kernel-ranchu ramdisk.img system.img vendor.img build.prop
}

check() {
    [ -f "$lock" ] || die "reference.lock ausente"
    status=0
    revision=$(sed -n 's/^Pkg.Revision=//p' "$image/source.properties")
    [ "$revision" = "$(expected revisao_imagem)" ] || { echo "divergente: revisão da imagem $revision"; status=1; }
    observed=$(info)
    for key in abi versao api fingerprint pagina_getconf pagina_kernel; do
        value=$(echo "$observed" | sed -n "s/^$key=//p")
        if [ "$value" != "$(expected "$key")" ]; then
            echo "divergente: $key=$value, esperado $(expected "$key")"
            status=1
        fi
    done
    if [ "${2:-}" = --hashes ]; then
        # Capture primeiro: uma falha de shasum não pode ser mascarada pelo
        # status do consumidor de um pipe que recebeu só parte da lista.
        observed_hashes=$(hashes) || return 1
        while read -r sum file; do
            [ "$sum" = "$(expected "sha256_$file")" ] || { echo "divergente: SHA-256 de $file"; return 1; }
        done <<EOF
$observed_hashes
EOF
    fi
    [ "$status" = 0 ] && echo "referência conferida: $(echo "$observed" | sed -n 's/^serial=//p')"
    return "$status"
}

case "${1:-}" in
    create) create ;;
    start) start ;;
    serial) serial ;;
    info) info ;;
    hashes) hashes ;;
    check) check "$@" ;;
    stop)
        s=$(serial)
        [ -n "$s" ] && "$adb" -s "$s" emu kill > /dev/null && echo "$s encerrado" || echo "nenhum emulador do AVD em execução"
        ;;
    *) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2 ;;
esac
