#!/usr/bin/env bash
# The Linux SDK is distributed together with the Windows SDK. Only unpack Linux.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cd "$work"
archive=ohos-sdk-windows_linux-public.tar.gz
sha=17cabf4aa94b02d9ee7366f49988eee549edbf6666a0743974aa5e1562f4cf88
mirror=https://github.com/openharmony-rs/ohos-sdk/releases/download/v5.0.3
official=https://repo.huaweicloud.com/openharmony/os/5.0.3-Release
download() {
    curl --fail --silent --show-error --location --retry 3 --connect-timeout 20 \
        --speed-limit 10240 --speed-time 60 --output "$2" "$1"
}
# The mirror splits the original archive into three files. Check the
# combined SHA-256 against the original release before extracting anything.
chunks() {
    for part in aa ab ac; do
        download "$mirror/$archive.$part" part || return 1
        cat part >> sdk.tar.gz || return 1
        rm part
    done
    echo "$sha  sdk.tar.gz" | sha256sum -c -
}
if ! chunks; then
    download "$official/$archive" sdk.tar.gz
    echo "$sha  sdk.tar.gz" | sha256sum -c -
fi
tar -xzf sdk.tar.gz --wildcards --no-anchored 'linux/*.zip'
rm sdk.tar.gz
sdk="$OHOS_BASE_SDK_HOME/15"
mkdir -p "$sdk"
for component in native ets js toolchains previewer; do
    file=$(find . -name "$component-linux-x64-5.0.3.135-Release.zip" -print -quit)
    unzip -qo "$file" -d "$sdk"
    test -f "$sdk/$component/oh-uni-package.json"
done
