"""Build the independent AppKit front end for a local release CLI."""
import argparse
from pathlib import Path
import plistlib
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", type=Path, help="New .app path (existing apps are never overwritten)")
parser.add_argument("--check-ui", action="store_true", help="Build only the isolated UI test executable")
parser.add_argument("--identifier", default="dev.aether.installer", help="Bundle identifier, for tests")
parser.add_argument("--installed-cli", help="Path of the CLI on the target Mac, for a package")
args = parser.parse_args()
app = args.output.absolute()
if args.installed_cli and not args.installed_cli.startswith("/"):
    parser.error("The installed CLI needs an absolute path")
if app.suffix != ".app" or app.is_symlink() or app.exists():
    parser.error("Choose a new .app path")
cli = (ROOT / "target/release/aether").resolve(strict=True)
version, build = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"].split("+")
sources = ROOT / "src/platforms/macos/installer"
files = [sources / "installer.swift", sources / "views.swift"]
files.append(ROOT / "tasks/evidencias/077/check.swift" if args.check_ui else sources / "main.swift")
info = dict(CFBundleIdentifier="dev.aether.installer.check" if args.check_ui else args.identifier,
            CFBundleName="Aether Installer", CFBundleDisplayName="Aether Installer",
            CFBundleExecutable="Installer", CFBundlePackageType="APPL",
            CFBundleShortVersionString=version, CFBundleVersion=build, AetherCLI=args.installed_cli or str(cli),
            NSHighResolutionCapable=True, CFBundleIconFile="Installer.icns",
            LSMinimumSystemVersion="13.0", NSPrincipalClass="NSApplication")
if not args.check_ui:
    info["CFBundleDocumentTypes"] = [dict(CFBundleTypeName="Android Package",
        CFBundleTypeRole="Viewer", LSHandlerRank="Alternate", CFBundleTypeExtensions=["apk"],
        LSItemContentTypes=["public.archive.apk", "dev.aether.android-package"]),
        dict(CFBundleTypeName="Aether App", CFBundleTypeRole="Viewer", LSHandlerRank="Owner",
             LSItemContentTypes=["dev.aether.container"])]
    info["UTExportedTypeDeclarations"] = [dict(UTTypeIdentifier="dev.aether.container",
        UTTypeDescription="Aether App",
        UTTypeConformsTo=["com.apple.package", "public.composite-content"],
        UTTypeTagSpecification={"public.filename-extension": ["aet"]})]
    info["UTImportedTypeDeclarations"] = [dict(UTTypeIdentifier="dev.aether.android-package",
        UTTypeDescription="Android Package", UTTypeConformsTo=["public.zip-archive"],
        UTTypeTagSpecification={"public.filename-extension": ["apk"],
                                "public.mime-type": "application/vnd.android.package-archive"})]

def run(*args):
    subprocess.run(args, check=True)

with tempfile.TemporaryDirectory(dir=app.parent, suffix=".noindex") as temp:
    staged = Path(temp) / app.name
    contents = staged / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    run("xcrun", "swiftc", "-parse-as-library", "-warnings-as-errors", *files, "-o", contents / "MacOS/Installer")
    icons = Path(temp) / "Installer.iconset"
    icons.mkdir()
    for size in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            side = str(size * scale)
            suffix = "@2x" if scale == 2 else ""
            run("/usr/bin/sips", "-z", side, side, ROOT / "assets/brand/aether-mark.png",
                "--out", icons / f"icon_{size}x{size}{suffix}.png")
    run("/usr/bin/iconutil", "-c", "icns", icons, "-o", contents / "Resources/Installer.icns")
    run("/usr/bin/codesign", "--sign", "-", "--timestamp=none", staged)
    run("/usr/bin/codesign", "--verify", "--strict", staged)
    staged.rename(app)
