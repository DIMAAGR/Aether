"""Audit the hosted worker's preinstalled font inputs without starting ART."""
from hashlib import file_digest
from pathlib import Path
import re
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[3]
CONFIGS = ("/system/etc/font_fallback.xml", "/system/etc/fonts.xml")


def verified_assets():
    assets = {}
    for row in (ROOT / "tests/differential/font-assets.lock").read_text().splitlines():
        digest, size, guest = row.split()
        if not re.fullmatch("[a-f0-9]{64}", digest) or guest in assets:
            raise ValueError(row)
        path = ROOT / "target/store/sha256" / digest[:2] / digest
        if path.is_symlink() or not path.is_file() or path.stat().st_mode & 0o222:
            raise ValueError(guest)
        with path.open("rb") as source:
            if path.stat().st_size != int(size) or file_digest(source, "sha256").hexdigest() != digest:
                raise ValueError(guest)
            if guest in CONFIGS:
                source.seek(0)
                assets[guest] = source.read()
            else:
                assets[guest] = None
    return assets


def references(xml):
    active, ignored = set(), set()
    root = ElementTree.fromstring(xml)
    for family in root.iter("family"):
        names = ignored if family.get("ignore") in ("1", "true") else active
        for font in family.findall("font"):
            text = (font.text or "") + "".join(child.tail or "" for child in font)
            names.add("/system/fonts/" + text.strip())
    return active, ignored - active


def check(assets):
    for name in CONFIGS:
        active, ignored = references(assets[name])
        missing = active - assets.keys()
        if not active or missing:
            raise ValueError((name, sorted(missing)))
        print(name, len(active), "active, absent only in ignored families", sorted(ignored - assets.keys()))


if __name__ == "__main__":
    files = verified_assets()
    print(len(files), "verified assets")
    check(files)
