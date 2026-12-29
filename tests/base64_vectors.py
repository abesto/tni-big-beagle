"""Generate standard Base64 for the mock Godot Marshalls API."""
from base64 import b64encode
from pathlib import Path

build = Path(__file__).resolve().parents[1] / "build"
for size in (256, 257, 258, 1668815, 1664995, 1664994):
    data = (bytes(range(256)) * (size // 256 + 1))[:size]
    (build / f"native-{size}.txt").write_bytes(b64encode(data))
