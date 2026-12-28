from lupa.luajit21 import LuaRuntime
import run
import sys
from time import perf_counter
lua=LuaRuntime()
lua.globals().printRedraw=lambda name,ms: print(f"{name}: {ms:.1f} ms for 300 redraws")
lua.globals().timer_ms=lambda: perf_counter()*1000
lua.globals().printResult=lambda label,ms,gc,reads,ticks,net,servers,ports: print(f"{label}: {ms:.1f}ms ({gc:.1f}ms GC), {reads*60/ticks:.0f} reads/sec, network {net:.1%}, servers {servers:.1%}, router ports {ports:.1%}")
read=lambda name: (run.TESTS / name).read_text(encoding="utf-8")
parts = [read("fixture.lua"), run.read_package(), read("helpers.lua"), read("advance.lua")]
if "--history" in sys.argv:
    def report(chance, sample, memory, size, save):
        print(f"{chance:.0%} coverage: {sample:.0f} ms sampling, {memory:.0f} KiB Lua heap, "
              f"{size:,} bytes, {save:.2f} ms median export")

    lua.globals().reportHistory = report
    parts.extend([read("persistence_setup.lua"), read("profile_history.lua")])
else:
    parts.append(read("profile.lua"))
lua.execute("\n".join(parts))
