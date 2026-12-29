"""Load and exercise only the Lua code inside the distribution ZIP."""

import json
from pathlib import Path
import sys
from time import perf_counter
from zipfile import ZipFile

from lupa.luajit21 import LuaRuntime

TESTS = Path(__file__).resolve().parent
ROOT = TESTS.parent
CASES = {
    "migration": "persistence_setup",
    "identity": "persistence_setup",
    "partial_ports": "dashboard_setup",
    "pin_fallback": "dashboard_setup",
    "chart_scale": "dashboard_setup",
    "network_order": "dashboard_setup",
    "server_order": "dashboard_setup",
    "chart_order": "dashboard_setup",
    "device_header": "dashboard_setup",
    "dashboard": "dashboard_setup",
    "port_rates": "dashboard_setup",
    "sampling": "dashboard_setup",
    "idle": "dashboard_setup",
    "budget": "dashboard_setup",
    "midnight": "dashboard_setup",
    "disappearing_device": "dashboard_setup",
    "firewalls": "persistence_setup",
    "program_visibility": "persistence_setup",
    "finalizers": "dashboard_setup",
    "recovery": "persistence_setup",
    "missing_history": "persistence_setup",
    "startup": "persistence_setup",
    "persistence": "persistence_setup",
    "codec": "persistence_setup",
    "retention": "persistence_setup",
    "save_limits": "persistence_setup",
}


def read_package():
    meta = json.loads((ROOT / "mod/mod.jsonc").read_text(encoding="utf-8"))
    path = ROOT / "dist" / f"big-beagle-{meta['version']}.zip"
    modules = sorted((ROOT / "mod/lib").glob("*.lua"))
    files = [ROOT / "mod/entry.lua", ROOT / "mod/mod.jsonc", *modules,
             ROOT / "README.md", ROOT / "LICENSE"]
    with ZipFile(path) as archive:
        assert archive.testzip() is None
        expected = {}
        for file in files:
            name = "lib/" + file.name if file in modules else file.name
            expected["big-beagle/" + name] = file.read_bytes().replace(b"\r\n", b"\n")
        for image in ("fleet", "routers", "switch", "firewall", "link", "programs", "device", "budget"):
            path_in_repo = f"docs/screenshots/{image}.png"
            expected["big-beagle/" + path_in_repo] = (ROOT / path_in_repo).read_bytes()
        assert sorted(archive.namelist()) == sorted(expected)
        for name, data in expected.items():
            assert archive.read(name) == data, name
        assert meta["id"] == "big-beagle" and meta["name"] == "Big Beagle"
        code = ["package.path=''; package.cpath=''"]
        for file in modules:
            body = archive.read("big-beagle/lib/" + file.name).decode()
            code.append(f'package.preload["lib.{file.stem}"]=function()\n{body}\nend')
        code.append(archive.read("big-beagle/entry.lua").decode())
    combined = "\n".join(code)
    for retired in ("foobar", "setup_launcher", "screen_app_launcher", "rocketstore",
                    "acquire_app_license", "lib.native", "lib.barktrace", "lib.probe"):
        assert retired not in combined.lower(), retired
    return combined


def report(size, export, reload, tick):
    print(f"107 targets: {size} history bytes, export {export:.2f} ms, "
          f"ready+import {reload:.2f} ms, max tick {tick:.2f} ms")


def run(case, setup, package):
    def script(name):
        return (TESTS / f"{name}.lua").read_text(encoding="utf-8")

    lua = LuaRuntime()
    lua.globals().timer_ms = lambda: perf_counter() * 1000
    lua.globals().report = report
    # The fixtures and the entrypoint share Lua locals in a single chunk.
    sections = [script("fixture"), package, script("helpers"), script("advance"),
                script(setup), script(case)]
    lua.execute("\n".join(sections), name=case)
    print(f"PASS {case}")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Run without -O so package assertions are enabled.")
    package = read_package()
    for case, setup in CASES.items():
        run(case, setup, package)
