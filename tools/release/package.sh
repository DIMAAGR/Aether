#!/bin/bash
# Builds the macOS installer package and disk image from the release binaries of this checkout.
#
# usage: package.sh OUTPUT_DIRECTORY
#   AETHER_SIGN_APP      "Developer ID Application" identity. Ad hoc when absent
#   AETHER_SIGN_PACKAGE  "Developer ID Installer" identity. Unsigned when absent
#   AETHER_NOTARY        notarytool keychain profile. Needs both identities
#   AETHER_NOTARY_KEYCHAIN  keychain with that profile, when not the default one
#   AETHER_RELEASE=1     refuses anything that is not ready for another Mac
#   AETHER_UNSIGNED=1    lets a release go without Developer ID. macOS then
#                        blocks the package until the user allows it
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
output=${1:?output directory}
install="/Applications/Aether"
cli="$install/Aether Installer.app/Contents/Helpers/aether"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
binary=${AETHER_BUILD_CLI:-$root/target/release/aether}
test -x "$binary"
: "${AETHER_RUNTIME_ARCHIVE:?missing offline QuickCore archive}"
: "${AETHER_WINDOW:?missing aether-window from this build}"
built=$("$binary" --version)
if [ "$built" != "aether ${version%%+*} (build ${version#*+})" ]; then
    echo "target/release/aether is '$built', not $version: build it first" >&2
    exit 1
fi

release=${AETHER_RELEASE:-0}
if [ "$release" = 1 ]; then
    if [ "${AETHER_UNSIGNED:-0}" = 1 ]; then
        if [ -n "${AETHER_SIGN_APP:-}${AETHER_SIGN_PACKAGE:-}${AETHER_NOTARY:-}" ]; then
            echo "an unsigned release cannot have a signing identity" >&2
            exit 1
        fi
    elif [ -z "${AETHER_SIGN_APP:-}" ] || [ -z "${AETHER_SIGN_PACKAGE:-}" ] || [ -z "${AETHER_NOTARY:-}" ]; then
        echo "a release needs both Developer ID identities and the notary profile, or AETHER_UNSIGNED=1" >&2
        exit 1
    fi
    "$here/portable.sh" "$binary"
fi

mkdir -p "$output"
output=$(cd "$output" && pwd)
# Spotlight must not list these copies of the apps.
work=$(mktemp -d "$output/package.noindex.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
apps="$work/root$install"
mkdir -p "$apps"
python3 "$root/tools/installer/bundle.py" --installed-cli "$cli" "$apps/Aether Installer.app"
mkdir "$apps/Aether Installer.app/Contents/Helpers"
cp "$binary" "$apps/Aether Installer.app/Contents/Helpers/aether"
runtime="$apps/Aether Installer.app/Contents/Resources/Runtime"
python3 "$here/runtime.py" restore "$AETHER_RUNTIME_ARCHIVE" "$runtime" "$AETHER_WINDOW"
cp "$root/LICENSE" "$root/NOTICE" "$root/THIRD_PARTY_NOTICES.md" "$apps/Aether Installer.app/Contents/Resources/"
"$root/interfaces/settings/bundle.sh" >/dev/null
ditto "$root/target/settings.noindex/Aether Settings.app" "$apps/Aether Settings.app"
plutil -replace AetherCLI -string "$cli" "$apps/Aether Settings.app/Contents/Info.plist"
plutil -remove AetherSeparateBuild "$apps/Aether Settings.app/Contents/Info.plist" 2>/dev/null || true

"$root/interfaces/studio/bundle.sh" >/dev/null
ditto "$root/target/studio/Aether Studio.app" "$apps/Aether Studio.app"
cargo build --release --locked --manifest-path "$root/tests/support/dashboard/Cargo.toml" --target-dir "$root/target"
cp "$root/target/release/aether-dashboard" "$apps/aether-dashboard"

# The installed files belong to root and every user runs them.
chmod -R go+rX,go-w "$apps"

# Nothing may ask for a newer macOS than the one the installer accepts.
oldest=$(sed -n 's/.*os-version min="\([0-9]*\).*/\1/p' "$here/distribution.xml")
find "$apps" -type f \( -perm +111 -o -name '*.dylib' \) ! -path '*/Aether Studio.app/*' | while IFS= read -r file; do
    # The Android files are not Mach-O and have no answer.
    needs=$({ vtool -show-build "$file" 2>/dev/null || true; } | awk '$1 == "minos" && !n { n = int($2) } END { if (n) print n }')
    if [ -n "$needs" ] && [ "$needs" -gt "$oldest" ]; then
        echo "${file#"$apps/"} needs macOS $needs, and the installer accepts $oldest" >&2
        exit 1
    fi
done

identity=${AETHER_SIGN_APP:--}
stamp=--timestamp
if [ "$identity" = - ]; then stamp=--timestamp=none; fi
sign() { codesign --force --options runtime "$stamp" --sign "$identity" "$@"; }
# From the inside out. Only the command that runs Android code has the entitlement.
sign --identifier dev.aether.cli --entitlements "$here/entitlements.plist" \
    "$apps/Aether Installer.app/Contents/Helpers/aether"
sign "$apps/Aether Installer.app"
sign "$apps/Aether Settings.app"
sign "$apps/Aether Studio.app"
sign --identifier dev.aether.dashboard "$apps/aether-dashboard"
codesign --verify --strict "$apps/aether-dashboard"
for app in "$apps"/*.app; do codesign --verify --deep --strict "$app"; done

# Fixed places: an app moved by the user must not receive the update instead.
pkgbuild --analyze --root "$work/root" "$work/components.plist" >/dev/null
for ((i = 0; ; ++i)); do
    plutil -replace "$i.BundleIsRelocatable" -bool false "$work/components.plist" 2>/dev/null || break
done
pkgbuild --root "$work/root" --component-plist "$work/components.plist" --identifier dev.aether.pkg \
    --version "${version%%+*}.${version#*+}" --install-location / "$work/aether.pkg" >/dev/null
sed "s/@VERSION@/${version%%+*} (${version#*+})/" "$here/distribution.xml" > "$work/distribution.xml"
package="$output/Aether-${version%%+*}-${version#*+}.pkg"
set -- --distribution "$work/distribution.xml" --package-path "$work"
if [ -n "${AETHER_SIGN_PACKAGE:-}" ]; then set -- "$@" --sign "$AETHER_SIGN_PACKAGE" --timestamp; fi
productbuild "$@" "$work/final.pkg" >/dev/null
notarize() {
    xcrun notarytool submit "$1" --keychain-profile "$AETHER_NOTARY" \
        ${AETHER_NOTARY_KEYCHAIN:+--keychain "$AETHER_NOTARY_KEYCHAIN"} --wait
    xcrun stapler staple "$1"
    xcrun stapler validate "$1"
}
if [ -n "${AETHER_NOTARY:-}" ]; then
    notarize "$work/final.pkg"
    spctl --assess --type install --verbose "$work/final.pkg"
fi
mv "$work/final.pkg" "$package"
pkgutil --expand-full "$package" "$work/expanded"
payload="$work/expanded/aether.pkg/Payload$install"
for app in "Aether Installer" "Aether Settings" "Aether Studio"; do
    codesign --verify --deep --strict "$payload/$app.app"
done
codesign --verify --strict "$payload/aether-dashboard"
test -x "$work/expanded/aether.pkg/Payload$cli"
test -x "$payload/Aether Installer.app/Contents/Resources/Runtime/host/java/bin/java"
test -x "$payload/Aether Installer.app/Contents/Resources/Runtime/host/aether-window"
mkdir "$work/image"
ln "$package" "$work/image/${package##*/}"
image="${package%.pkg}-arm64.dmg"
# Build without mounting a temporary writable disk or needing Disk Arbitration.
hdiutil makehybrid -hfs -hfs-volume-name "Aether ${version%%+*} (${version#*+})" \
    -o "$work/source.dmg" "$work/image"
hdiutil convert "$work/source.dmg" -format UDZO -o "$work/Aether.dmg"
if [ "$identity" != - ]; then
    codesign --timestamp --sign "$identity" "$work/Aether.dmg"
    codesign --verify --strict "$work/Aether.dmg"
fi
if [ -n "${AETHER_NOTARY:-}" ]; then
    notarize "$work/Aether.dmg"
    spctl --assess --type open --context context:primary-signature --verbose "$work/Aether.dmg"
fi
hdiutil verify "$work/Aether.dmg"
mv "$work/Aether.dmg" "$image"
(cd "$output" && shasum -a 256 "${image##*/}" "${package##*/}" > SHA256SUMS && shasum -a 256 -c SHA256SUMS)
