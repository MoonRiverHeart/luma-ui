#!/usr/bin/env bash
# Build an unsigned OpenHarmony HAP without modifying the DevEco project.
set -euo pipefail
cd "$(dirname "$0")"
export OHOS_BASE_SDK_HOME=${OHOS_BASE_SDK_HOME:?Set the OpenHarmony SDK root containing the 15 directory}
export OHOS_SDK_NATIVE="$OHOS_BASE_SDK_HOME/15/native"
: "${NODE_PATH:?Set NODE_PATH to node_modules containing @ohos/hvigor and @ohos/hvigor-ohos-plugin}"
./build.sh
out="$PWD/../../target/harmony"
mkdir -p "$out"
# Hvigor requires an ASCII project path.
project="$PWD"
scratch=$(mktemp -d)
trap 'rm -r "$scratch"' EXIT
for app in demo video moments desktop; do
cd "$project"
work="$scratch/$app"
mkdir -p "$work/entry/oh_modules"
cp -R AppScope hvigor hvigorfile.ts oh-package.json5 "$work/"
cp -R entry/{src,libs,hvigorfile.ts,oh-package.json5,build-profile.json5} "$work/entry/"
sed -e 's/"HarmonyOS"/"OpenHarmony"/g' -e 's/"5.0.3(15)"/15/g' build-profile.json5 >"$work/build-profile.json5"
sed 's/"phone"/"default"/' entry/src/main/module.json5 >"$work/entry/src/main/module.json5"
if [[ "$app" != demo ]]; then
    python3 select-app.py "$work" "$app"
fi
cd "$work"
ln -s ../src/main/cpp/types/libluma entry/oh_modules/libluma.so
echo "sdk.dir=$OHOS_BASE_SDK_HOME" >local.properties
node "$NODE_PATH/@ohos/hvigor/bin/hvigor.js" --mode module -p module=entry@default \
    -p product=default -p buildMode=release assembleHap --no-daemon
cp entry/build/default/outputs/default/entry-default-unsigned.hap "$out/luma-$app-unsigned.hap"
done
