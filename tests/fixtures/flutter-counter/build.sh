#!/bin/sh
# Build and sign the Flutter counter in release into the folder given. No Gradle.
# FLUTTER_ROOT must hold Flutter 3.47.9 with the Android release artifacts.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
flutter=${FLUTTER_ROOT:-$(dirname "$(dirname "$(command -v flutter)")")}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-36/android.jar"
strip="$sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin/llvm-strip"
engine="$flutter/bin/cache/artifacts/engine/android-arm64-release"
maven="$here/../../../essentials/flutter/maven"
grep -q '"frameworkVersion": "3.47.9"' "$flutter/bin/cache/flutter.version.json" || { echo "Flutter 3.47.9 required" >&2; exit 1; }
sh "$here/fetch.sh"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-flutter.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/app" "$work/res" "$work/r" "$work/classes" "$work/jars" "$work/dex" "$work/apk/lib/arm64-v8a" "$work/apk/assets"
cp -R "$here/lib" "$here/pubspec.yaml" "$here/pubspec.lock" "$work/app/"

# The step that the Flutter Gradle plugin runs: assets and the AOT library.
(cd "$work/app"
 "$flutter/bin/flutter" --suppress-analytics pub get --offline --enforce-lockfile >/dev/null
 "$flutter/bin/flutter" --suppress-analytics assemble --output="$work/bundle" -dTargetFile=lib/main.dart \
     -dTargetPlatform=android-arm64 -dBuildMode=release -dTreeShakeIcons=true \
     android_aot_bundle_release_android-arm64 >"$work/assemble.log" 2>&1 || { cat "$work/assemble.log" >&2; exit 1; })
cp -R "$work/bundle/flutter_assets" "$work/apk/assets/"
cp "$(find "$work/bundle" -name app.so)" "$work/apk/lib/arm64-v8a/libapp.so"
unzip -q -j "$engine/flutter.jar" lib/arm64-v8a/libflutter.so -d "$work/apk/lib/arm64-v8a"
"$strip" --strip-unneeded "$work"/apk/lib/arm64-v8a/*.so

packages=
for file in "$maven"/*; do
    name=$(basename "$file")
    case $name in
    *.jar) cp "$file" "$work/jars/$name" ;;
    *.aar)
        mkdir "$work/aar"
        unzip -q "$file" -d "$work/aar"
        cp "$work/aar/classes.jar" "$work/jars/${name%.aar}.jar"
        if [ -n "$(ls -A "$work/aar/res" 2>/dev/null)" ]; then
            "$tools/aapt2" compile --dir "$work/aar/res" -o "$work/res/${name%.aar}.zip"
        fi
        package=$(sed -n 's/.*package="\([^"]*\)".*/\1/p' "$work/aar/AndroidManifest.xml" | head -1)
        packages="$packages${packages:+:}$package"
        if [ -f "$work/aar/proguard.txt" ]; then cat "$work/aar/proguard.txt"; echo; fi >> "$work/aar.pro"
        rm -rf "$work/aar" ;;
    esac
done
"$tools/aapt2" compile --dir "$here/res" -o "$work/res/zz-app.zip"
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" --min-sdk-version 24 --target-sdk-version 36 \
    --version-code 1 --version-name 1.0.0 --auto-add-overlay --extra-packages "$packages" --java "$work/r" \
    -o "$work/base.apk" "$work"/res/*.zip
class_path="$platform:$engine/flutter.jar:$(echo "$work"/jars/*.jar | tr ' ' ':')"
find "$work/r" "$here/src" -name '*.java' > "$work/sources"
javac -nowarn --release 17 -cp "$class_path" -d "$work/classes" "@$work/sources"
(cd "$work/classes" && find . -name '*.class' | LC_ALL=C sort | zip -q -X -D "$work/jars/zz-app.jar" -@)
java -cp "$tools/lib/d8.jar" com.android.tools.r8.R8 --release --min-api 24 --lib "$platform" --output "$work/dex" \
    --map-diagnostics info none     --pg-conf "$here/keep.pro" --pg-conf "$flutter/packages/flutter_tools/gradle/flutter_proguard_rules.pro" \
    --pg-conf "$work/aar.pro" "$work"/jars/*.jar "$engine/flutter.jar"
cp "$work"/dex/classes*.dex "$work/apk/"
(cd "$work/apk" && find . -type f -exec touch -t 198001010000 {} + && find . -type f -exec chmod 644 {} +
 find . -type f ! -name '*.so' | sed 's|^\./||' | LC_ALL=C sort | zip -q -X -D "$work/base.apk" -@
 find . -type f -name '*.so' | sed 's|^\./||' | LC_ALL=C sort | zip -q -X -D -0 "$work/base.apk" -@)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/unsigned.apk"
(cd "$work" && shasum -a 256 unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
keytool -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
    -validity 30 -dname "CN=Aether disposable Flutter fixture" >/dev/null 2>&1
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:fixture --min-sdk-version 24 \
    --v4-signing-enabled false --out "$out/flutter-counter.apk" "$work/unsigned.apk"
