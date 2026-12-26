#!/usr/bin/env bash
# Make a locally signed demo APK using only the SDK, NDK and JDK.
set -euo pipefail
cd "$(dirname "$0")/../.."
sdk=${ANDROID_HOME:?Set ANDROID_HOME to your Android SDK}
ndk=${ANDROID_NDK_HOME:-"$sdk/ndk/27.3.13750724"}
tools=${ANDROID_BUILD_TOOLS:-"$sdk/build-tools/36.0.0"}
platform=${ANDROID_PLATFORM_JAR:-"$sdk/platforms/android-36/android.jar"}
case $(uname) in Linux) host=linux-x86_64;; Darwin) host=darwin-x86_64;; esac
bin="$ndk/toolchains/llvm/prebuilt/$host/bin"
out="$PWD/target/android"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
mkdir -p "$out" "$work/classes" "$work/assets"
cp mobile/assets/OFL.txt "$work/assets/"
export CC_aarch64_linux_android="$bin/aarch64-linux-android24-clang" AR_aarch64_linux_android="$bin/llvm-ar"
export CC_x86_64_linux_android="$bin/x86_64-linux-android24-clang" AR_x86_64_linux_android="$bin/llvm-ar"
cargo build --locked --release -p luma-mobile --target aarch64-linux-android --target x86_64-linux-android
for pair in aarch64:arm64-v8a x86_64:x86_64; do
    arch=${pair%:*}
    abi=${pair#*:}
    mkdir -p "$work/lib/$abi"
    "$bin/${arch}-linux-android24-clang" -shared -fPIC -Os -I mobile/include mobile/android/bridge.c \
        "target/${arch}-linux-android/release/libluma_mobile.a" -ljnigraphics -landroid -llog -ldl -lm \
        -Wl,--exclude-libs,ALL,--gc-sections,-z,defs,-z,max-page-size=16384 -Wl,-soname,libluma.so \
        -o "$work/lib/$abi/libluma.so"
    "$bin/llvm-strip" --strip-unneeded "$work/lib/$abi/libluma.so"
done
java -m jdk.compiler/com.sun.tools.javac.Main -source 8 -target 8 -Xlint:-options -bootclasspath "$platform:$tools/core-lambda-stubs.jar" \
    -d "$work/classes" mobile/android/src/dev/luma/demo/*.java
"$tools/d8" --min-api 24 --lib "$platform" --output "$work" "$work"/classes/dev/luma/demo/*.class
key="$out/demo.p12"
if [[ ! -f "$key" ]]; then
    keytool -genkeypair -storetype PKCS12 -keystore "$key" -storepass android -alias demo \
        -keyalg RSA -keysize 2048 -validity 3650 -dname "CN=Luma UI Demo"
fi
for app in demo video moments desktop; do
    mkdir -p "$work/$app/res/mipmap-xxxhdpi"
    cp "icons/$app.png" "$work/$app/res/mipmap-xxxhdpi/launcher.png"
    manifest="$work/$app/AndroidManifest.xml"
    if [[ "$app" == video ]]; then
        sed 's/package="dev.luma.demo"/package="dev.luma.video"/;s/android:label="Luma UI"/android:label="Luma Video"/' mobile/android/AndroidManifest.xml >"$manifest"
    elif [[ "$app" == desktop ]]; then
        sed '/android.permission.INTERNET/a\    <uses-permission android:name="android.permission.CAMERA"/>\n    <uses-feature android:name="android.hardware.camera.any" android:required="false"/>
            s/package="dev.luma.demo"/package="dev.luma.desktop"/;s/android:label="Luma UI"/android:label="Luma Desktop"/' mobile/android/AndroidManifest.xml >"$manifest"
    elif [[ "$app" == moments ]]; then
        sed '/android.permission.INTERNET/d;s/package="dev.luma.demo"/package="dev.luma.moments"/;s/android:label="Luma UI"/android:label="Luma Moments"/' mobile/android/AndroidManifest.xml >"$manifest"
    else
        sed '/android.permission.INTERNET/d' mobile/android/AndroidManifest.xml >"$manifest"
    fi
    "$tools/aapt2" compile --dir "$work/$app/res" -o "$work/$app/resources.zip"
    "$tools/aapt2" link -I "$platform" --manifest "$manifest" -A "$work/assets" -o "$work/base.apk" "$work/$app/resources.zip"
    (cd "$work"; zip -q base.apk classes.dex lib/*/*.so)
    "$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/aligned.apk"
    apk="$out/luma-$app.apk"
    "$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$apk" "$work/aligned.apk"
    "$tools/apksigner" verify "$apk"
    echo "$apk"
done
