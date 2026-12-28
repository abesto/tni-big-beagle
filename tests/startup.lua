local put=writer(s.byID.D9,s.slot,{})
for i=1,60 do put("test "..i,i) end
local saved=snapshot()
-- Force the first live sample to arrive before the bandwidth record.
local text=saved.bb_history_v3
local a,b=text:find("D3:BB0R5\tBandwidth %%\t[^\n]*\n")
assert(a)
saved.bb_history_v3=text:sub(1,a-1)..text:sub(b+1)..text:sub(a,b)
local links=state.link_controller
state.link_controller=ro{links=arr()}
fleet=arr()
on_save_import(saved)
state.n_days=18
advance(80)
assert(#s.targets==0 and s.pendingHistory and not s.restore)
state.n_days=16
advance(5)
assert(snapshot().bb_history_v3==saved.bb_history_v3)
fleet=arr(host("BB0",42,16))
state.link_controller=links
for i=1,45 do
    advance(1)
    if s.restore then break end
end
assert(#s.targets==2 and not s.scan and s.restore)
advance(6)
if not ui.open then ui.launch.press() end
s.programs,s.filter,s.refresh=false,"All",true
render()
assert(ui.scan.disabled and ui.scan.text:find("Load") and #s.list==2)
local target=s.byID.D42
assert(target.network[BW]==40 and s.pendingHistory)
assert(snapshot().bb_history_v3==saved.bb_history_v3)
advance(40)
assert(not s.restore and not s.pendingHistory)
render()
assert(not ui.scan.disabled and ui.scan.text=="Scan")
local stats=chart(target,BW)
assert(stats.n==3 and stats.full==1 and stats.peak==100)
local peak,full,n=recent(target,BW)
assert(peak==100 and full==1 and n==3)
assert(target.network[BW]==40)
local merged=snapshot()
fleet=arr(host("BB0",43,0))
on_save_import(merged)
advance(90)
assert(chart(s.byID.D43,BW).peak==100)
assert(s.byID.D43.series[BW][(s.slot-1)%config.KEEP+1]==40)
exitHook()
