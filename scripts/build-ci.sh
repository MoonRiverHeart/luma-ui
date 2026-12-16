#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"

case "$1" in
    linux-x86_64|windows-x86_64|macos-arm64)
        cargo build --locked --release --bins --features player
        ;;
    android)
        rustup target add aarch64-linux-android x86_64-linux-android
        export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.3.13750724}"
        if [[ ! -x "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip" ||
              ! -f "${ANDROID_PLATFORM_JAR:-$ANDROID_HOME/platforms/android-36/android.jar}" ||
              ! -x "${ANDROID_BUILD_TOOLS:-$ANDROID_HOME/build-tools/36.0.0}/aapt2" ]]; then
            export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.3.13750724"
            "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --sdk_root="$ANDROID_HOME" \
                'platforms;android-36' 'build-tools;36.0.0' 'ndk;27.3.13750724'
        fi
        mobile/android/build.sh
        ;;
    ios)
        rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
        mobile/ios/build.sh
        cd mobile/ios
        xcodebuild -scheme LumaUI -configuration Release -destination 'generic/platform=iOS Simulator' \
            -derivedDataPath "$RUNNER_TEMP/luma" CODE_SIGNING_ALLOWED=NO build
        xcrun --sdk iphonesimulator swiftc -typecheck -parse-as-library -target arm64-apple-ios15.0-simulator \
            -I "$RUNNER_TEMP/luma/Build/Products/Release-iphonesimulator" \
            -I LumaCore.xcframework/ios-arm64_x86_64-simulator/Headers Example/LumaDemoApp.swift
        ;;
    harmonyos)
        rustup target add aarch64-unknown-linux-ohos x86_64-unknown-linux-ohos
        export OHOS_BASE_SDK_HOME="$RUNNER_TEMP/ohos-sdk"
        export NODE_PATH="$RUNNER_TEMP/hvigor/node_modules"
        bash scripts/ohos-sdk.sh
        npm install --ignore-scripts --no-audit --no-fund --prefix "$RUNNER_TEMP/hvigor" \
            --registry=https://repo.harmonyos.com/npm/ @ohos/hvigor@5.19.8 @ohos/hvigor-ohos-plugin@5.19.8
        mobile/harmony/assemble-openharmony.sh
        ;;
    *) echo "Unsupported platform $1" >&2; exit 2 ;;
esac
