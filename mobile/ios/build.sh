#!/usr/bin/env bash
# Build a Swift Package containing the C static library and UIKit view.
set -euo pipefail
cd "$(dirname "$0")/../.."
export IPHONEOS_DEPLOYMENT_TARGET=15.0
cargo build --release --locked -p luma-mobile --target aarch64-apple-ios \
    --target aarch64-apple-ios-sim --target x86_64-apple-ios
dest=mobile/ios/LumaCore.xcframework
device=ios-arm64
sim=ios-arm64_x86_64-simulator
for variant in "$device" "$sim"; do
    mkdir -p "$dest/$variant/Headers"
    cp mobile/include/luma.h "$dest/$variant/Headers/"
    echo 'module LumaCore { header "luma.h" export * }' > "$dest/$variant/Headers/module.modulemap"
done
cp mobile/assets/OFL.txt mobile/ios/Sources/LumaUI/
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
for triple in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
    lib="target/$triple/release/libluma_mobile.a"
    if [[ -n ${LLVM_OBJCOPY:-} ]]; then
        # Distribute native objects without the compiler's embedded bitcode.
        "$LLVM_OBJCOPY" --remove-section=__LLVM,__bitcode --remove-section=__LLVM,__cmdline \
            "$lib" "$work/$triple.a"
    else
        cp "$lib" "$work/$triple.a"
    fi
done
cp "$work/aarch64-apple-ios.a" "$dest/$device/libLumaCore.a"
"${LIPO:-lipo}" -create "$work/aarch64-apple-ios-sim.a" \
    "$work/x86_64-apple-ios.a" -output "$dest/$sim/libLumaCore.a"
python3 - "$dest" "$device" "$sim" <<'PY'
import plistlib, sys
from pathlib import Path
folder, device, sim = sys.argv[1:]
def library(identifier, arch):
    return dict(LibraryIdentifier=identifier, LibraryPath="libLumaCore.a",
                HeadersPath="Headers", SupportedArchitectures=arch, SupportedPlatform="ios")
variants = [library(device, ["arm64"]),
            dict(library(sim, ["arm64","x86_64"]), SupportedPlatformVariant="simulator")]
metadata = dict(AvailableLibraries=variants, CFBundlePackageType="XFWK", XCFrameworkFormatVersion="1.0")
(Path(folder)/"Info.plist").write_bytes(plistlib.dumps(metadata))
PY
