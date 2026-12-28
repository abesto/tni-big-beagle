from lupa.luajit21 import LuaRuntime
import run
from time import perf_counter
lua=LuaRuntime()
lua.globals().timer_ms=lambda: perf_counter()*1000
lua.globals().printResult=lambda label,ms,gc,n,steps,kb: print(f"{label}: {ms:.1f}ms total, {gc:.1f}ms GC ({n} full, {steps} steps), {kb:.0f} KiB")
read=lambda name: (run.TESTS / name).read_text(encoding="utf-8")
lua.execute("\n".join((read("fixture.lua"),run.read_package(),read("helpers.lua"),read("advance.lua"),read("profile.lua"))))
