from lupa.luajit21 import LuaRuntime
import run
from time import perf_counter
lua=LuaRuntime()
lua.globals().timer_ms=lambda: perf_counter()*1000
lua.globals().printResult=lambda label,ms,gc,reads,ticks,net,servers: print(f"{label}: {ms:.1f}ms ({gc:.1f}ms GC), {reads*60/ticks:.0f} reads/sec, network {net:.1%}, servers {servers:.1%}")
read=lambda name: (run.TESTS / name).read_text(encoding="utf-8")
lua.execute("\n".join((read("fixture.lua"),run.read_package(),read("helpers.lua"),read("advance.lua"),read("profile.lua"))))
