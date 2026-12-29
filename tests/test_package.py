"""Distribution checks equivalent to tests/run.py in the Lua repository."""
import json
import unittest
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
MOD = ROOT / "mod"


class PackageTests(unittest.TestCase):
    def test_release_archives(self):
        meta = json.loads((MOD / "mod.jsonc").read_text(encoding="utf8"))
        for variant, elf in [
            ("release", ROOT / "build/binary.elf"),
            ("profile", ROOT / "build/profile.elf"),
        ]:
            with self.subTest(variant=variant), ZipFile(ROOT / "dist" / f"big-beagle-{meta['version']}{'-profile' if variant == 'profile' else ''}.zip") as z:
                self.assertIsNone(z.testzip())
                expected = {"entry.elf": elf, "LICENSE": ROOT / "LICENSE", "SDK-LICENSE": ROOT / "SDK-LICENSE"}
                self.assertCountEqual(z.namelist(), ["big-beagle/" + name for name in [*expected, "mod.jsonc"]])
                for name, path in expected.items():
                    data = path.read_bytes()
                    if name != "entry.elf":
                        data = data.replace(b"\r\n", b"\n")
                    self.assertEqual(z.read("big-beagle/" + name), data)
                manifest = json.loads(z.read("big-beagle/mod.jsonc"))
                self.assertEqual(manifest["id"], "big-beagle")
                self.assertEqual(manifest["name"], "Big Beagle")
                self.assertEqual(manifest["version"], meta["version"])
                self.assertEqual(manifest["dependencies"], {"tower-networking-inc": "~0.14.4"})
                self.assertEqual("Profiler active" in str(manifest["description"]), variant == "profile")
                code = z.read("big-beagle/entry.elf")
                self.assertIn("Back up your tower", str(manifest["description"]))
                for version in (4, 5, 6):
                    self.assertIn(f"bb_history_v{version}".encode(), code)
                self.assertIn(b"raw_to_base64", code)
                for marker in (b"base64_probe native=", b"save_base64 native=", b"save_stages version=", b"ui_frames end=", b"heap_calls alloc=", b"save_heap encode_allocs="):
                    self.assertEqual(marker in code, variant == "profile", marker)
                self.assertEqual(code[:6], b"\x7fELF\x02\x01")
                self.assertEqual(code[18:20], b"\xf3\x00")
                for retired in (b"foobar", b"setup_launcher", b"screen_app_launcher", b"rocketstore",
                                b"acquire_app_license", b"lib.native", b"lib.barktrace", b"lib.probe"):
                    self.assertNotIn(retired, code.lower(), retired)
                for retired in (b"gd_fast_bridge", b"update_server_timescale", b"autosave_enabled",
                                b"Profile request speed_milli", b"benchmark finished"):
                    self.assertNotIn(retired, code, retired)
                if variant == "profile":
                    self.assertIn("Passive logging only", str(manifest["description"]))
                    self.assertIn(b"passive us=", code)

    def test_only_dashboard_shortcut(self):
        entry = (ROOT / "entry.cpp").read_text(encoding="utf8")
        self.assertEqual(entry.count("as_text_keycode()"), 1)
        self.assertIn('as_text_keycode() == "F7"', entry)