#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
bin="${OHOS_SDK_NATIVE:?Set OHOS_SDK_NATIVE to the native SDK directory}/llvm/bin"
export CC_aarch64_unknown_linux_ohos="$bin/aarch64-unknown-linux-ohos-clang" AR_aarch64_unknown_linux_ohos="$bin/llvm-ar"
export CC_x86_64_unknown_linux_ohos="$bin/x86_64-unknown-linux-ohos-clang" AR_x86_64_unknown_linux_ohos="$bin/llvm-ar"
cargo build --locked --release -p luma-mobile --target aarch64-unknown-linux-ohos --target x86_64-unknown-linux-ohos
for pair in aarch64:arm64-v8a x86_64:x86_64; do
    triple="${pair%:*}-unknown-linux-ohos"
    out="mobile/harmony/entry/libs/${pair#*:}"
    mkdir -p "$out"
    "$bin/$triple-clang" -shared -fPIC -Os -I mobile/include mobile/harmony/bridge.c \
        "target/$triple/release/libluma_mobile.a" -lace_napi.z -lasset_ndk.z -lpixelmap -lohaudio -lm -ldl \
        -Wl,--exclude-libs,ALL,--gc-sections,-z,defs,-soname,libluma.so -o "$out/libluma.so"
    "$bin/llvm-strip" --strip-unneeded "$out/libluma.so"
done
mkdir -p mobile/harmony/entry/src/main/resources/rawfile
cp mobile/assets/OFL.txt mobile/harmony/entry/src/main/resources/rawfile/
