#!/bin/sh
# Android 15 r1 diagnostic composition. New fixtures require explicit provision.
set -eu
cd "$(dirname "$0")/../.."
store=${1:?expected persistent user store}
marker=${2:?expected SystemServer boundary}
operation=--install-activity
maintenance=--artd-verify
launch_mode=hosted
case $# in
    2|3) activity= ;;
    5|6) if [ "$#" = 6 ]; then
           test "$3" = reopen
           operation=--launch-activity
           case $6 in
               launch) ;;
               install-home) operation=--install-activity; launch_mode=install-home ;;
               transient|window|direct) maintenance= ; launch_mode=$6 ;;
               launch-app) maintenance= ; launch_mode=event ;;
               observe-locked) maintenance= ; launch_mode=no-home ;;
               *) exit 2 ;;
           esac
       fi
       activity=${4:?expected fixture directory}; digest=${5:?expected APK hash} ;;
    *) exit 2 ;;
esac
case ${3:-} in
    provision) test ! -e "$store"; set -- --keystore create ;;
    create|reopen) set -- --reopen-users --keystore "$3" ;;
    "") set -- --reopen-users ;;
    *) echo "expected provision, create or reopen for private keystore" >&2; exit 2 ;;
esac
if [ "$1" = --reopen-users ]; then test -d "$store/data"; fi
if [ -n "$activity" ]; then set -- "$@" "$operation" "$activity" "$digest"; fi
logs=target/differential/aet-030-window-manager-verified-$(uuidgen | cut -c1-8 | tr A-F a-f)
test ! -e "$logs"
secure=$store/data/system/users/0/settings_secure.xml
if [ "$1" = --reopen-users ]; then shasum -a 256 "$secure"; fi
printf '%s\n' "$logs"
trap 'shasum -a 256 "$secure"' EXIT
python3 tests/differential/binder-domain.py \
    --system-server-bootstrap target/differential/aet-030-storage/property-areas \
    --framework-assets target/differential/aet-030-alarm-upstream/assets-clock \
    --property-service \
    --system-server-native package-abi \
    --launch-mode "$launch_mode" \
    --system-server-no-trace \
    --apex-archive target/store/sha256/d0/d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d \
    --process-cpuset \
    --compiler-properties \
    --display-storage \
    --user-store "$store" \
    --permission-service \
    --role-apex target/store/apex/c3c3e20b1f335f4e893cafc607910c62064e2ada68066aaaaf603e366cfc2875 target/store/apex/19f6b5f6ac071bb72f138ee3ab7132c31c20277c6d84219bb9e6e24f9b292812 target/store/apex/1906bef1a875220de15562cba58f424861f3b18f3da0aeb56aa3cbfaf2ff9f1b \
    --aosp-profile target/m05-aosp-profile/1ce6380c7efeecfc6ae7c22be1634b994e7c54c814e341646bae3dcfe21dd662 \
    --logs "$logs" \
    --package-storage \
    --system-providers \
    --device-config-service \
    --hint-manager-service \
    --vibrator-manager-service \
    --alarm-service \
    --system-clock-service \
    --window-manager-profile target/m05-window-manager/layer-profile \
    --window-manager-boundary "$marker" \
    --audio-client \
    --audio-policy \
    --audio-parameters \
    --gatekeeper \
    --fused-location \
    --module-metadata \
    --companions \
    --artd \
    --persistent-data \
    $maintenance \
    --vold \
    --netd \
    --connectivity-service \
    --network-stats \
    --dnsresolver \
    --tethering-apex target/store/apex/863dc66e3054683623daf7abdcd0666657bf32564271ffa794bc2381dbc0192f \
    "$@"
