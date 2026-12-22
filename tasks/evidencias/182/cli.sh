#!/bin/bash
# Controls of the CLI over a private HOME that holds a copy of the Gallery.
# usage: cli.sh HOME
set -u
export HOME=${1:?a private HOME}
cd "$(dirname "$0")/../../.." || exit 1
app="$HOME/Library/Application Support/Aether/Applications/org.fossify.gallery.aet"
g=org.fossify.gallery p=android.permission
t() { echo "\$ aether $*"; target/release/aether "$@" 2>&1; echo "exit $?"; }
t permission reset $g $p.READ_MEDIA_IMAGES $p.READ_MEDIA_VIDEO
t permission allow $g $p.READ_MEDIA_IMAGES $p.READ_MEDIA_VIDEO
cat "$app/permissions-v1"
echo "# not requested, not a runtime permission, absent app, path as a name"
t permission deny $g $p.CAMERA
t permission allow $g $p.READ_MEDIA_IMAGES $p.INTERNET
t permission allow org.absent.app $p.CAMERA
t permission allow ../x $p.CAMERA
echo "# record altered outside Aether: refused and preserved"
cp -p "$app/permissions-v1" "$HOME/good"
echo x >> "$app/permissions-v1"
t list permissions --json | grep $g | cut -c1-260
t permission deny $g $p.READ_MEDIA_IMAGES
tail -1 "$app/permissions-v1"
mv "$HOME/good" "$app/permissions-v1"
echo "# APK that no longer matches its receipt"
mv "$app/package/base.apk" "$HOME/apk"
(cat "$HOME/apk"; echo x) > "$app/package/base.apk"; chmod 600 "$app/package/base.apk"
t permission deny $g $p.READ_MEDIA_IMAGES
mv "$HOME/apk" "$app/package/base.apk"
t permission reset $g $p.READ_MEDIA_IMAGES
cat "$app/permissions-v1"
