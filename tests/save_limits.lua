local last=s.slot
exitHook()
fleet=arr()
on_game_state_ready()
-- A save while a device is missing must retain its compressed chart.
local packed="D3:BB0R5\tconstant\t"..last.."\tC288:~0.125;\t\n"
later.bb_history_v3=later.bb_history_v3..packed
on_save_import(later)
advance(15)
assert(s.waiting and #s.targets==1)
local partial=snapshot()
assert(partial.bb_history_v3:find("BB0"))
assert(partial.bb_history_v3:find(packed,1,true))
on_save_import(partial)
advance(15)
fleet=arr(host("BB0",42,0))
advance(150)
assert(not s.waiting and chart(s.byID.D42,BW).peak==100)
assert(chart(s.byID.D42,"constant").peak==0.125)
assert(chart(s.byID.L10,BW).n==3)
on_save_import(later)
fleet=arr(host("",43,0))
advance(30)
assert(s.waiting and chart(s.byID.D43,BW).peak==0)
fleet=arr(host("BB0",43,0))
scan()
advance(1)
assert(s.byID.D43.identity and s.waiting)
assert(snapshot().bb_history_v3:find("D3:BB0R5\tBandwidth %%"))
advance(39)
assert(not s.waiting and chart(s.byID.D43,BW).peak==100)
local t=s.byID.D43
config.saveSeries=32
local put=writer(t,s.slot,{})
for i=1,config.saveSeries do put("old"..i.." output %",50) end
assert(#t.saved==config.saveSeries)
local old=t.saved[1].key
s.slot=s.slot+config.saveFleetSlots
writer(t,s.slot,{})("new output %",88)
assert(not t.saved[old] and #t.saved==config.saveSeries)
local replaced=snapshot()
assert(replaced.bb_history_v3:find("new output %%"))
state.n_days=state.n_days+7
clock(735)
on_save_import(replaced)
advance(30)
assert(chart(s.byID.D43,"new output %").peak==88)

-- A transient missing address must not separate fleet flags from chart time.
local device=s.byID.D43
local identity=device.identity
device.identity=nil
s.slot=s.slot+1
writer(device,s.slot,{})(BW,117)
device.identity=identity
assert(device.saved[BW].last==device.coverage[BW].last)
assert(snapshot().bb_history_v3:find(identity.."\t"..BW.."\t"..s.slot.."\t",1,true))
