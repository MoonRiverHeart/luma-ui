#!/usr/bin/env bash
# Requires the local LumaCore.xcframework built by build.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
out="$PWD/target/ios"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
for sdk in iphonesimulator iphoneos; do
    if [[ "$sdk" == iphonesimulator ]]; then
        destination="generic/platform=iOS Simulator"
    else
        destination="generic/platform=iOS"
    fi
    xcodebuild -project mobile/ios/Example/LumaDemo.xcodeproj -scheme LumaDemo \
        -configuration Release -destination "$destination" -derivedDataPath "$work/build" \
        ARCHS=arm64 CODE_SIGNING_ALLOWED=NO build
    app="$work/build/Build/Products/Release-$sdk/LumaDemo.app"
    plutil -lint "$app/Info.plist"
    xcrun lipo "$app/LumaDemo" -verify_arch arm64
    if [[ "$sdk" == iphonesimulator ]]; then
        codesign --force --sign - "$app"
        codesign --verify --strict "$app"
        ditto -c -k --keepParent "$app" "$out/luma-demo-simulator.zip"
    else
        mkdir "$work/Payload"
        ditto "$app" "$work/Payload/LumaDemo.app"
        ditto -c -k --keepParent "$work/Payload" "$out/luma-demo-unsigned.ipa"
    fi
done
