#!/bin/bash
# Builds the macOS installer package from the release binaries of this checkout.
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
test -x "$root/target/release/aether"
built=$("$root/target/release/aether" --version)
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
    # The runtime still opens Android files by the path of the checkout that
    # built it (AET-184). On another Mac no app would start.
    if LC_ALL=C grep -aqF "$root/target" "$root/target/release/aether" ||
       LC_ALL=C grep -aqF "$root" "$root/target/release/aether"; then
        echo "the CLI depends on the checkout $root: not a release" >&2
        exit 1
    fi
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
cp "$root/target/release/aether" "$apps/Aether Installer.app/Contents/Helpers/aether"
cp "$root/LICENSE" "$root/NOTICE" "$root/THIRD_PARTY_NOTICES.md" "$apps/Aether Installer.app/Contents/Resources/"
"$root/interfaces/settings/bundle.sh" >/dev/null
ditto "$root/target/settings.noindex/Aether Settings.app" "$apps/Aether Settings.app"
plutil -replace AetherCLI -string "$cli" "$apps/Aether Settings.app/Contents/Info.plist"
plutil -remove AetherSeparateBuild "$apps/Aether Settings.app/Contents/Info.plist" 2>/dev/null || true

# The installed files belong to root and every user runs them.
chmod -R u+rwX,go+rX,go-w "$apps"

identity=${AETHER_SIGN_APP:--}
stamp=--timestamp
if [ "$identity" = - ]; then stamp=--timestamp=none; fi
sign() { codesign --force --options runtime "$stamp" --sign "$identity" "$@"; }
# From the inside out. Only the command that runs Android code has the entitlement.
sign --identifier dev.aether.cli --entitlements "$here/entitlements.plist" \
    "$apps/Aether Installer.app/Contents/Helpers/aether"
sign "$apps/Aether Installer.app"
sign "$apps/Aether Settings.app"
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
if [ -n "${AETHER_NOTARY:-}" ]; then
    xcrun notarytool submit "$work/final.pkg" --keychain-profile "$AETHER_NOTARY" \
        ${AETHER_NOTARY_KEYCHAIN:+--keychain "$AETHER_NOTARY_KEYCHAIN"} --wait
    xcrun stapler staple "$work/final.pkg"
    spctl --assess --type install --verbose "$work/final.pkg"
fi
mv "$work/final.pkg" "$package"
shasum -a 256 "$package"
