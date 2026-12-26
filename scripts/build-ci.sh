#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTFLAGS="--remap-path-prefix=$HOME=/build"

case "$1" in
    macos-arm64)
        rustup target add aarch64-apple-darwin
        cargo build --locked --release --target aarch64-apple-darwin --bin luma --bin video_app --bin moments_app --bin desktop_app
        for app in luma video_app moments_app desktop_app; do
            xcrun lipo "target/aarch64-apple-darwin/release/$app" -verify_arch arm64
        done
        ;;
    linux-x86_64|windows-x86_64)
        cargo build --locked --release --bin luma --bin video_app --bin moments_app --bin desktop_app
        if [[ "$1" == linux-x86_64 && -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
            python3 scripts/atlas-ci.py
        fi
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
        mkdir -p target/ios
        xcrun swiftc -swift-version 5 -parse-as-library \
            mobile/ios/Sources/LumaUI/VideoResourceLoader.swift tests/ios/VideoSmoke.swift \
            -o target/ios/video-smoke
        target/ios/video-smoke
        rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
        mobile/ios/build.sh
        mobile/ios/package-app.sh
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
