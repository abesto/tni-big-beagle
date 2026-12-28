"""Build an installable Big Beagle archive using the Python standard library."""

import argparse
import json
from pathlib import Path
import re
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parent
MOD = ROOT / "mod"


def build(tag=None):
    manifest = json.loads((MOD / "mod.jsonc").read_text(encoding="utf-8"))
    version = manifest["version"]
    if manifest["id"] != "big-beagle" or not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected big-beagle with a numeric major.minor.patch version")
    if tag is not None and tag != f"v{version}":
        raise ValueError(f"Tag {tag!r} does not match mod.jsonc (v{version})")
    if f"Big Beagle {version} mounted" not in (MOD / "lib/ui.lua").read_text(encoding="utf-8"):
        raise ValueError("Update the startup version in mod/lib/ui.lua")

    files = [MOD / "mod.jsonc", MOD / "entry.lua", *sorted((MOD / "lib").glob("*.lua"))]
    files.extend([ROOT / "LICENSE", ROOT / "README.md"])
    output = ROOT / "dist" / f"big-beagle-{version}.zip"
    output.parent.mkdir(exist_ok=True)
    with ZipFile(output, "w") as archive:
        for path in files:
            name = path.relative_to(MOD).as_posix() if path.is_relative_to(MOD) else path.name
            # Use fixed timestamps and LF so repeated builds match across checkouts.
            entry = ZipInfo("big-beagle/" + name)
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            data = path.read_bytes().replace(b"\r\n", b"\n")
            archive.writestr(entry, data, compress_type=ZIP_DEFLATED)
        for image in sorted((ROOT / "docs/screenshots").glob("*.png")):
            entry = ZipInfo("big-beagle/docs/screenshots/" + image.name)
            entry.create_system = 3
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, image.read_bytes())
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="Require the release tag to match the manifest")
    print(build(parser.parse_args().tag))
