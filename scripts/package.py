"""Build the release archives using tracked input files and named build outputs."""
import hashlib
import json
import os
import plistlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from zipfile import ZipFile, ZIP_DEFLATED


def read(*args):
    return subprocess.check_output(args, text=True).strip()


def check(condition, message):
    if not condition:
        raise SystemExit(message)


meta = json.loads(read("cargo", "metadata", "--locked", "--no-deps", "--format-version=1"))
versions = {p["version"] for p in meta["packages"]}
check(len(versions) == 1, "Rust package versions differ")
version = versions.pop()
check(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version), "Expected a stable version")
tag = f"v{version}"
if os.getenv("GITHUB_REF_TYPE") == "tag":
    check(os.environ["GITHUB_REF_NAME"] == tag, f"Expected tag {tag}")
android = ET.parse("mobile/android/AndroidManifest.xml").getroot()
harmony = json.loads(Path("mobile/harmony/AppScope/app.json5").read_text())["app"]
check(android.get("{http://schemas.android.com/apk/res/android}versionName") ==
      harmony["versionName"] == version, "Mobile versions must match Cargo.toml")

platform = sys.argv[1]
out = Path("target/artifacts")
out.mkdir(parents=True, exist_ok=True)
name = f"luma-ui-{version}"
desktops = ["linux-x86_64", "windows-x86_64", "macos-arm64"]
examples = ["counter", "activity", "workbench", "atlas"]
programs = ["gallery", "player", "rgba", "agent-harness", *examples]
abis = ["arm64-v8a", "x86_64"]


def pack(label, root, files):
    with ZipFile(out / f"{name}-{label}.zip", "w", ZIP_DEFLATED) as archive:
        for path in sorted(files):
            check(path.is_file() and not path.is_symlink(), f"Missing or unsafe input {path}")
            archive.write(path, Path(f"LumaUI-{label}") / path.relative_to(root))


def tracked(root):
    return [Path(p) for p in read("git", "ls-files", "--", str(root)).splitlines()]


def assemble():
    source = out / f"{name}-source.zip"
    subprocess.run(["git", "archive", "--format=zip", f"--prefix={name}/",
                    "-o", str(source), "HEAD"], check=True)
    suffixes = [f"{d}.zip" for d in desktops] + [
        "source.zip", "android.apk", "harmonyos.zip", "openharmony-unsigned.hap", "ios.zip",
        "ios-simulator.zip", "ios-unsigned.ipa",
    ]
    expected = {out / f"{name}-{s}" for s in suffixes}
    sums = out / "SHA256SUMS"
    check(set(out.iterdir()) - {sums} == expected, "Unexpected or missing release files")
    lines = []
    for path in sorted(expected):
        with ZipFile(path) as archive:
            check(archive.testzip() is None, f"Invalid archive {path}")
            files = archive.namelist()
            for f in files:
                check(not f.endswith((".p12", ".jks", ".p7b", ".pem", ".keystore",
                                      "local.properties", ".mobileprovision")), f"Private file {f}")
            if path.suffix in {".apk", ".hap"}:
                for abi in abis:
                    check(any(f.endswith(f"/{abi}/libluma.so") for f in files), f"Missing {abi}")
                check(("classes.dex" if path.suffix == ".apk" else "ets/modules.abc") in files,
                      f"Missing application code in {path}")
            if any(path.name.endswith(f"-{d}.zip") for d in desktops):
                # CRC checks alone miss paths used as both files and directories.
                with tempfile.TemporaryDirectory() as tmp:
                    archive.extractall(tmp)
                    ext = ".exe" if "windows" in path.name else ""
                    for binary in [p + ext for p in programs] + ["credits/SOURCES.md"]:
                        check((Path(tmp) / name / binary).is_file(), f"Missing {binary}")
            else:
                check(any(f.endswith("/OFL.txt") for f in files), f"Missing font license in {path}")
        lines.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n")
    sums.write_text("".join(lines))
    if "GITHUB_OUTPUT" in os.environ:
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print(f"tag={tag}", file=output)
    print(sums.read_text())


if platform in desktops:
    ext = ".exe" if platform.startswith("windows") else ""
    with ZipFile(out / f"{name}-{platform}.zip", "w", ZIP_DEFLATED) as archive:
        for program in programs:
            binary = program + ext
            directory = Path("target/release/examples" if program in examples else "target/release")
            archive.write(directory / binary, f"{name}/{binary}")
        archive.write("docs/desktop.md", f"{name}/README.md")
        archive.write("player/assets/cover-prompt.txt", f"{name}/credits/cover-prompt.txt")
        credits = Path("player/assets/SOURCES.md").read_text(encoding="utf-8")
        cover = f"https://github.com/MoonRiverHeart/luma-ui/blob/{tag}/player/assets/covers.png"
        archive.writestr(f"{name}/credits/SOURCES.md", credits.replace("(covers.png)", f"({cover})"))
elif platform == "android":
    shutil.copyfile("target/android/luma-demo.apk", out / f"{name}-android.apk")
elif platform == "ios":
    root = Path("mobile/ios")
    files = [p for p in tracked(root) if p.suffix in {".swift", ".pbxproj", ".xcconfig"}]
    files.append(root / "Sources/LumaUI/OFL.txt")
    xc = root / "LumaCore.xcframework"
    files.append(xc / "Info.plist")
    for variant in ["ios-arm64", "ios-arm64_x86_64-simulator"]:
        files.extend(xc / variant / p for p in
                     ["libLumaCore.a", "Headers/luma.h", "Headers/module.modulemap"])
    pack(platform, root, files)
    for suffix, prefix, sdk in [("simulator.zip", "", "iPhoneSimulator"),
                                ("unsigned.ipa", "Payload/", "iPhoneOS")]:
        package = Path(f"target/ios/luma-demo-{suffix}")
        with ZipFile(package) as archive:
            app = prefix + "LumaDemo.app/"
            info = plistlib.loads(archive.read(app + "Info.plist"))
            check(info["CFBundleIdentifier"] == "dev.luma.demo" and
                  info["CFBundleShortVersionString"] == version and
                  info["CFBundleVersion"] == str(harmony["versionCode"]) and
                  sdk in info["CFBundleSupportedPlatforms"], f"Wrong app metadata in {package}")
            check(archive.getinfo(app + info["CFBundleExecutable"]).file_size > 0,
                  f"Missing executable in {package}")
        shutil.copyfile(package, out / f"{name}-ios-{suffix}")
elif platform == "harmonyos":
    root = Path("mobile/harmony")
    files = [p for p in tracked(root) if p.suffix not in {".sh", ".c"}]
    files.append(root / "entry/src/main/resources/rawfile/OFL.txt")
    files.extend(root / "entry/libs" / abi / "libluma.so" for abi in abis)
    pack(platform, root, files)
    shutil.copyfile("target/harmony/luma-demo-unsigned.hap", out / f"{name}-openharmony-unsigned.hap")
elif platform == "assemble":
    assemble()
else:
    raise SystemExit(f"Unknown platform {platform}")
