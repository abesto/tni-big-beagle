"""Feed the original Lua 107-host profile into Rust and verify Rust's output in Lua."""
from pathlib import Path
from time import perf_counter
import sys
root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root/'build'/'legacy'/'tests'))
import run
from lupa.luajit21 import LuaRuntime
lua = LuaRuntime()
lua.globals().timer_ms = lambda:perf_counter()*1000
def capture(text):
    (root/'build'/f'lua-{"double-" if "--double" in sys.argv else ""}{len(cases)}.txt').write_bytes(text.encode())
    cases.append(text)
(root/"build").mkdir(exist_ok=True)
cases = []
lua.globals().capture = capture
lua.globals().reportHistory = lambda *values:print("Lua", values)
read = lambda name:(run.TESTS/(name+'.lua')).read_text(encoding='utf8')
package = run.read_package()
profile = read("profile_history")
if "--double" in sys.argv:
    # Run the unmodified writer with larger windows in a private Lua runtime.
    package = (package.replace("KEEP=288", "KEEP=576")
               .replace('{"1w",2016}', '{"2w",4032}')
               .replace("saveSlots=288, saveFleetSlots=2016", "saveSlots=576, saveFleetSlots=4032"))
    profile = profile.replace("2015,0", "4031,0").replace("age<288", "age<576")
    assert "--verify" not in sys.argv
lua.execute('\n'.join([read("fixture"),package,read("helpers"),read("advance"),read("persistence_setup"),
 profile.replace('reportHistory(chance,','capture(result.bb_history_v3)\n reportHistory(chance,')]))
import zlib
for case in cases:
    raw = case.encode()
    compressed = zlib.compress(raw, 1)
    assert zlib.decompress(compressed) == raw
    print("v3",len(raw),"DEFLATE",len(compressed),"base64",4*((len(compressed)+2)//3))
if '--verify' in sys.argv:
    verify=lua.eval("""function(chart,flags,last)
        local c=require('lib.codec')
        local v=assert(c.unpackChart(assert(c.expandChart(chart)),false))
        local h=flags~='' and assert(c.unpackFleet(flags,last))
        local f=h and c.flagsFor(h,2016) or ''
        local peaks={}
        if h then for i=1,h.lastPeak do peaks[i]=h.peaks[i].slot..'='..string.format('%.17g',h.peaks[i].v) end end
        return v,f,table.concat(peaks,',')
    end""")
    def parse(line):
        identity,key,last,chart,flags=line.split('\t')
        v,f,p=verify(chart,flags,int(last))
        return identity,key,last,list(v.values()),f,p
    for i,text in enumerate(cases):
        output=(root/'build'/f'rust-{i}.txt').read_bytes().decode()
        a=text.splitlines()
        b=output.splitlines()
        assert len(a)==len(b)
        for x,y in zip(a,b):
            assert parse(x)==parse(y), (x,y)
        print("PASS",len(a),"records",len(text),"Lua bytes",len(output),"Rust bytes")
