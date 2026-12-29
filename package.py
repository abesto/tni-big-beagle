"""Package one sandbox build without installing it."""
import argparse
import json
from pathlib import Path
import re
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

root = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
mode = parser.add_mutually_exclusive_group()
mode.add_argument("--profile", action="store_true", help="Package the passive profiler")
mode.add_argument("--tag", help="Require a matching vMAJOR.MINOR.PATCH release tag")
args = parser.parse_args()
manifest = json.loads((root / "mod/mod.jsonc").read_text(encoding="utf8"))
version = manifest["version"]
if manifest["id"] != "big-beagle" or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
    parser.error("Invalid mod ID or version")
if args.tag is not None and args.tag != f"v{version}":
    parser.error(f"Expected v{version}, got {args.tag!r}")

variant = "profile" if args.profile else "binary"
elf = (root / f"build/{variant}.elf").read_bytes()
if elf[:6] != b"\x7fELF\x02\x01" or elf[18:20] != b"\xf3\0" or b"bb_history_v6" not in elf:
    parser.error("Expected a RISC-V BBH6 build")
if (b"passive us=" in elf) != args.profile:
    parser.error("Profiler instrumentation does not match the requested build")
if args.profile:
    manifest["description"].insert(0, "Profiler active. Passive logging only.")
suffix = "-profile" if args.profile else ""
path = root / "dist" / f"big-beagle-{version}{suffix}.zip"
path.parent.mkdir(exist_ok=True)
# Keep package metadata independent of checkout timestamps and host OS.
files = {
    "mod.jsonc": (json.dumps(manifest, indent=2) + "\n").encode(),
    "entry.elf": elf,
    **{name: (root / name).read_bytes().replace(b"\r\n", b"\n")
       for name in ("LICENSE", "SDK-LICENSE")},
}
with ZipFile(path, "w") as archive:
    for name, data in files.items():
        entry = ZipInfo("big-beagle/" + name)
        entry.create_system = 3
        entry.external_attr = 0o100644 << 16
        archive.writestr(entry, data, compress_type=ZIP_DEFLATED)
print(path)
