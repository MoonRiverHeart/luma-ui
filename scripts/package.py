"""Build the release archives using tracked input files and named build outputs."""
import hashlib
import json
import os
import plistlib
from pathlib import Path
import re
import shutil
import struct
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
apps = {"demo": name, "video": f"luma-video-{version}", "moments": f"luma-moments-{version}", "desktop": f"luma-desktop-{version}"}
titles = {"demo": "Luma UI", "video": "Luma Video", "moments": "Luma Moments", "desktop": "Luma Desktop"}
abis = ["arm64-v8a", "x86_64"]


def pack(label, root, files, package=name):
    with ZipFile(out / f"{package}-{label}.zip", "w", ZIP_DEFLATED) as archive:
        for path in sorted(files):
            check(path.is_file() and not path.is_symlink(), f"Missing or unsafe input {path}")
            archive.write(path, Path(f"{package}-{label}") / path.relative_to(root))


def tracked(root):
    return [Path(p) for p in read("git", "ls-files", "--", str(root)).splitlines()]


def assemble():
    source = out / f"{name}-source.zip"
    subprocess.run(["git", "archive", "--format=zip", f"--prefix={name}/",
                    "-o", str(source), "HEAD"], check=True)
    suffixes = [f"{d}.zip" for d in desktops] + [
        "android.apk", "harmonyos.zip", "openharmony-unsigned.hap",
        "ios-simulator.zip", "ios-unsigned.ipa",
    ]
    expected = {out / f"{pkg}-{s}" for pkg in apps.values() for s in suffixes}
    expected.update([source, out / f"{name}-ios.zip"])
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
                    kind = next(k for k, prefix in apps.items() if path.name.startswith(prefix + "-"))
                    root = Path(tmp) / apps[kind]
                    program = f"{kind}_app{ext}"
                    if "macos" in path.name:
                        bundle = root / f"{titles[kind]}.app/Contents"
                        check((bundle / "Resources/AppIcon.icns").is_file(), "Missing app icon")
                        program = bundle / "MacOS" / program
                    check((root / program).is_file(), f"Missing {program}")
                    if kind == "demo":
                        check((root / "credits/SOURCES.md").is_file(), "Missing credits")
            else:
                check(any(f.endswith("/OFL.txt") for f in files), f"Missing font license in {path}")
        lines.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n")
    sums.write_text("".join(lines))
    if "GITHUB_OUTPUT" in os.environ:
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print(f"tag={tag}", file=output)
    print(sums.read_text())


def mac_app(archive, kind, root, executable, program):
    with tempfile.TemporaryDirectory() as tmp:
        bundle = Path(tmp) / f"{titles[kind]}.app"
        contents = bundle / "Contents"
        (contents / "MacOS").mkdir(parents=True)
        (contents / "Resources").mkdir()
        shutil.copy(executable, contents / "MacOS" / program)
        png = Path(f"mobile/ios/Example/Assets.xcassets/{kind}.appiconset/icon.png").read_bytes()
        icon = struct.pack(">4sI4sI", b"icns", len(png) + 16, b"ic10", len(png) + 8) + png
        (contents / "Resources/AppIcon.icns").write_bytes(icon)
        info = dict(CFBundleIdentifier=f"dev.luma.{kind}", CFBundleName=titles[kind],
                    CFBundleExecutable=program, CFBundlePackageType="APPL", CFBundleIconFile="AppIcon",
                    CFBundleShortVersionString=version, CFBundleVersion=str(harmony["versionCode"]),
                    NSHighResolutionCapable=True)
        if kind == "desktop":
            info["NSCameraUsageDescription"] = "Take photos for your local desktop gallery."
        (contents / "Info.plist").write_bytes(plistlib.dumps(info))
        subprocess.run(["codesign", "--force", "--sign", "-", bundle], check=True)
        subprocess.run(["codesign", "--verify", "--strict", bundle], check=True)
        for path in contents.rglob("*"):
            if path.is_file():
                archive.write(path, Path(root) / path.relative_to(tmp))


if platform in desktops:
    ext = ".exe" if platform.startswith("windows") else ""
    binaries = Path("target/aarch64-apple-darwin/release" if platform == "macos-arm64" else "target/release")
    for kind, root in apps.items():
        with ZipFile(out / f"{root}-{platform}.zip", "w", ZIP_DEFLATED) as archive:
            program = f"{kind}_app{ext}"
            executable = binaries / ("luma" + ext if kind == "demo" else program)
            if platform == "macos-arm64":
                mac_app(archive, kind, root, executable, program)
            else:
                archive.write(executable, f"{root}/{program}")
            archive.write(f"icons/{kind}.png", f"{root}/icon.png")
            if kind == "desktop":
                archive.write("docs/luma-desktop.md", f"{root}/README.md")
                for image in ("home", "windows", "portrait", "split"):
                    archive.write(f"docs/desktop-{image}.jpg", f"{root}/desktop-{image}.jpg")
                archive.write("demo/shell/assets/SOURCES.md", f"{root}/credits/SOURCES.md")
            else:
                archive.write("docs/desktop.md", f"{root}/README.md")
            if kind in ("moments", "desktop"):
                archive.write("src/moments/LICENSE.ui-moments", f"{root}/credits/LICENSE.ui-moments")
            if kind == "demo":
                archive.write("player/assets/cover-prompt.txt", f"{root}/credits/cover-prompt.txt")
                credits = Path("player/assets/SOURCES.md").read_text(encoding="utf-8")
                cover = f"https://github.com/MoonRiverHeart/luma-ui/blob/{tag}/player/assets/covers.png"
                archive.writestr(f"{root}/credits/SOURCES.md", credits.replace("(covers.png)", f"({cover})"))
elif platform == "android":
    for kind, pkg in apps.items():
        shutil.copyfile(f"target/android/luma-{kind}.apk", out / f"{pkg}-android.apk")
elif platform == "ios":
    root = Path("mobile/ios")
    files = [p for p in tracked(root) if p.suffix in {".swift", ".pbxproj", ".xcconfig"}
             or "Assets.xcassets" in p.parts]
    files.append(root / "Sources/LumaUI/OFL.txt")
    xc = root / "LumaCore.xcframework"
    files.append(xc / "Info.plist")
    for variant in ["ios-arm64", "ios-arm64_x86_64-simulator"]:
        files.extend(xc / variant / p for p in
                     ["libLumaCore.a", "Headers/luma.h", "Headers/module.modulemap"])
    pack(platform, root, files)
    for kind, pkg in apps.items():
        for suffix, prefix, sdk in [("simulator.zip", "", "iPhoneSimulator"),
                                    ("unsigned.ipa", "Payload/", "iPhoneOS")]:
            package = Path(f"target/ios/luma-{kind}-{suffix}")
            with ZipFile(package) as archive:
                app = prefix + "LumaDemo.app/"
                info = plistlib.loads(archive.read(app + "Info.plist"))
                check(info["CFBundleIdentifier"] == f"dev.luma.{kind}" and app + "Assets.car" in archive.namelist() and
                      info["CFBundleShortVersionString"] == version and
                      info["CFBundleVersion"] == str(harmony["versionCode"]) and
                      sdk in info["CFBundleSupportedPlatforms"], f"Wrong app metadata in {package}")
                check(archive.getinfo(app + info["CFBundleExecutable"]).file_size > 0,
                      f"Missing executable in {package}")
            shutil.copyfile(package, out / f"{pkg}-ios-{suffix}")
elif platform == "harmonyos":
    root = Path("mobile/harmony")
    files = [p for p in tracked(root) if p.suffix not in {".sh", ".c", ".py"}]
    files.append(root / "entry/src/main/resources/rawfile/OFL.txt")
    files.extend(root / "entry/libs" / abi / "libluma.so" for abi in abis)
    pack(platform, root, files)
    for kind, pkg in apps.items():
        if kind == "demo":
            continue
        with tempfile.TemporaryDirectory() as tmp:
            variant = Path(tmp)
            for path in files:
                dest = variant / path.relative_to(root)
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, dest)
            subprocess.run([sys.executable, root / "select-app.py", variant, kind], check=True)
            # Include resources generated by select-app.py, such as the camera permission reason.
            pack(platform, variant, (p for p in variant.rglob("*") if p.is_file()), pkg)
    for kind, pkg in apps.items():
        shutil.copyfile(f"target/harmony/luma-{kind}-unsigned.hap", out / f"{pkg}-openharmony-unsigned.hap")
elif platform == "assemble":
    assemble()
else:
    raise SystemExit(f"Unknown platform {platform}")
