#!/usr/bin/env bash
# Requires the local LumaCore.xcframework built by build.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
out="$PWD/target/ios"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
for variant in demo video moments desktop; do
    title="Luma UI"
    condition=LUMA_DEMO
    if [[ "$variant" == video ]]; then
        title="Luma Video"
        condition=LUMA_VIDEO
    elif [[ "$variant" == moments ]]; then
        title="Luma Moments"
        condition=LUMA_MOMENTS
    elif [[ "$variant" == desktop ]]; then
        title="Luma Desktop"
        condition=LUMA_DESKTOP
    fi
    for sdk in iphonesimulator iphoneos; do
        if [[ "$sdk" == iphonesimulator ]]; then
            destination="generic/platform=iOS Simulator"
        else
            destination="generic/platform=iOS"
        fi
        xcodebuild -project mobile/ios/Example/LumaDemo.xcodeproj -scheme LumaDemo \
            -configuration Release -destination "$destination" -derivedDataPath "$work/$variant" \
            ARCHS=arm64 CODE_SIGNING_ALLOWED=NO "PRODUCT_BUNDLE_IDENTIFIER=dev.luma.$variant" \
            "INFOPLIST_KEY_CFBundleDisplayName=$title" "ASSETCATALOG_COMPILER_APPICON_NAME=$variant" \
            "SWIFT_ACTIVE_COMPILATION_CONDITIONS=$condition" build
        app="$work/$variant/Build/Products/Release-$sdk/LumaDemo.app"
        plutil -lint "$app/Info.plist"
        xcrun lipo "$app/LumaDemo" -verify_arch arm64
        if [[ "$sdk" == iphonesimulator ]]; then
            codesign --force --sign - "$app"
            codesign --verify --strict "$app"
            ditto -c -k --keepParent "$app" "$out/luma-$variant-simulator.zip"
        else
            mkdir "$work/$variant/Payload"
            ditto "$app" "$work/$variant/Payload/LumaDemo.app"
            ditto -c -k --keepParent "$work/$variant/Payload" "$out/luma-$variant-unsigned.ipa"
        fi
    done
done
