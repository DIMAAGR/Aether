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
# Shared immutable composition. No expansion of tokens from the profile.
set -f
while IFS= read -r line; do
    set -- "$@" $line
done <src/core/app/activity.args
python3 tests/differential/binder-domain.py --launch-mode "$launch_mode" --user-store "$store" \
    --logs "$logs" --window-manager-boundary "$marker" $maintenance "$@"
