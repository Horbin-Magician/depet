#!/usr/bin/env python3
"""Build and locally sign a native DePet.app with the locked Cargo graph."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
BUNDLE_ID = "local.depet.Midnight"


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def run(*args):
    subprocess.run(args, check=True)


def notices(resources, metadata, target):
    graph = output("cargo", "tree", "--locked", "--offline", "--target", target,
                   "--prefix", "none", "--edges", "normal,build", "--format", "{p} {f}")
    # This GPUI release otherwise selects NoopTextSystem and silently paints
    # a complete preference window with no labels.
    if not any(row.startswith("gpui_platform_macos ") and "font-kit" in row.split()[-1].split(",")
               for row in graph.splitlines()):
        raise RuntimeError("GPUI macOS text rendering requires font-kit")
    needed = {tuple(row.split()[:2]) for row in graph.splitlines()}
    supplements = {
        "accesskit-0.24.1": "accesskit", "accesskit_consumer-0.38.0": "accesskit",
        "accesskit_macos-0.26.3": "accesskit", "lyon_geom-1.0.20": "lyon_path",
        "lyon_path-1.0.19": "lyon_path", "profiling-1.0.18": "profiling",
        "profiling-procmacros-1.0.18": "profiling", "svg_fmt-0.4.5": "svg_fmt",
        "taffy-0.16.1": "taffy", "seahash-4.1.0": "accesskit",
        "pathfinder_geometry-0.5.1": "pathfinder", "pathfinder_simd-0.5.7": "pathfinder",
    }
    texts = {}
    index = [
        "DePet | Third-party notices", "Local build only. See RUST-NOTICES.html for Rust.",
        "Midnight by brocketdesign, adapted from the supplied Cat Cursor sources.",
        "https://github.com/brocketdesign/cat-cursor/tree/320436985a25f86e9e4518ab54f4dce4d7f83117",
        "No explicit license accompanied that copy. Local audio generated with OpenAI Sound.",
        "SeaHash authors are credited from the manifest with the standard MIT grant.",
        "objc2 family packages use the MIT option with the upstream project notice.", "",
    ]
    for pkg in metadata["packages"]:
        name, version = pkg["name"], pkg["version"]
        key = (name, "v" + version)
        if key not in needed:
            continue
        needed.remove(key)
        if name == "depet":
            continue
        folder = Path(pkg["manifest_path"]).parent
        paths = sorted(p for p in folder.iterdir() if p.is_file() and re.match(
            r"^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|AUTHORS|UNLICENSE)", p.name, re.I))
        if not paths:
            fallback = supplements.get(f"{name}-{version}")
            if pkg["repository"] == "https://github.com/madsmtm/objc2" and "MIT" in pkg["license"]:
                fallback = "objc2"
            if not fallback:
                raise RuntimeError(f"Review missing license for {name} {version}")
            paths = [ROOT / "packaging/licenses" / (fallback + ".txt")]
        refs = []
        for path in paths:
            text = path.read_text(encoding="utf-8").strip()
            if not text:
                raise RuntimeError(f"Empty notice in {path}")
            refs.append(f"[{texts.setdefault(text, len(texts) + 1)}]")
        index.extend([f"{name} {version}    {pkg['license']}", pkg["repository"] or "",
                      ", ".join(pkg["authors"]), " ".join(refs), ""])
    if needed:
        raise RuntimeError(f"Missing package metadata for {needed}")
    index.extend(f"----- [{i}] -----\n{text}\n" for text, i in texts.items())
    (resources / "THIRD_PARTY_NOTICES.txt").write_text("\n".join(index), encoding="utf-8")
    sysroot = Path(output("rustc", "--print", "sysroot"))
    shutil.copyfile(sysroot / "share/doc/rust/COPYRIGHT-library.html", resources / "RUST-NOTICES.html")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    os.chdir(ROOT)
    target = output("rustc", "--print", "host-tuple")
    if not target.endswith("-apple-darwin"):
        parser.error("Run this script on macOS with a native Rust toolchain")
    flags = ["--offline"] if args.offline else []
    run("cargo", "build", "--locked", "--release", "--bin", "depet", "--example", "studio", *flags)
    meta = json.loads(output("cargo", "metadata", "--locked", "--offline", "--format-version",
                             "1", "--filter-platform", target))
    version = next(p["version"] for p in meta["packages"] if p["name"] == "depet")
    release = Path(meta["target_directory"]) / "release"
    arch = target.split("-")[0].replace("aarch64", "arm64")
    archive = f"DePet-{version}-macos-{arch}.zip"
    DIST.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=DIST) as staging:
        stage = Path(staging)
        app = stage / "DePet.app"
        contents = app / "Contents"
        resources = contents / "Resources"
        resources.mkdir(parents=True)
        (contents / "MacOS").mkdir()
        shutil.copy(release / "depet", contents / "MacOS/DePet")
        info = dict(CFBundleExecutable="DePet", CFBundleName="DePet", CFBundleDisplayName="DePet",
                    CFBundleIdentifier=BUNDLE_ID, CFBundlePackageType="APPL", CFBundleVersion=version,
                    CFBundleShortVersionString=version, CFBundleIconFile="DePet.icns",
                    CFBundleDevelopmentRegion="zh_CN", CFBundleInfoDictionaryVersion="6.0",
                    LSMinimumSystemVersion="13.0", LSUIElement=True, NSHighResolutionCapable=True)
        (contents / "Info.plist").write_bytes(plistlib.dumps(info))
        icons = stage / "DePet.iconset"
        run(release / "examples/studio", icons, "--iconset")
        run("iconutil", "-c", "icns", icons, "-o", resources / "DePet.icns")
        notices(resources, meta, target)
        run("codesign", "--force", "--sign", "-", "--timestamp=none", app)
        run("codesign", "--verify", "--strict", "--verbose", app)
        run("ditto", "-c", "-k", "--keepParent", app, stage / archive)
        digest = hashlib.sha256((stage / archive).read_bytes()).hexdigest()
        dest = DIST / app.name
        if dest.exists():
            existing = plistlib.loads((dest / "Contents/Info.plist").read_bytes())
            if dest.is_symlink() or existing.get("CFBundleIdentifier") != BUNDLE_ID:
                raise RuntimeError(f"Unexpected existing bundle at {dest}")
            dest.rename(stage / "previous.app")
        app.rename(dest)
        (stage / archive).replace(DIST / archive)
        (DIST / (archive + ".sha256")).write_text(f"{digest}  {archive}\n", encoding="ascii")
        print(dest, DIST / archive, digest, sep="\n")


if __name__ == "__main__":
    main()
