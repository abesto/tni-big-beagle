local dev=s.byID.D9
c.hardware_address=""
scan()
advance(15)
c.hardware_address="BB0"
advance(600)
assert(s.byID.D9==dev and chart(dev,BW).peak==100)
local data=snapshot()
assert(data.bb_history_v3:find("D3:BB0R5",1,true))
on_save_import(data)
advance(60)
assert(chart(s.byID.D9,BW).peak==100)

-- A new target can start collecting before its first address is available.
c.hardware_address=""
c.nbw_used_last_tick=40
on_save_import(blank())
advance(100)
assert(not s.byID.D9.identity)
c.hardware_address="BB0"
clock(745)
c.nbw_used_last_tick=12
advance(150)
assert(s.byID.D9.identity)
on_save_import(snapshot())
advance(100)
assert(chart(s.byID.D9,BW).peak==100)

c.hardware_address=string.rep("x",181)
scan()
advance(20)
assert(not s.byID.D9.identity)
assert(not snapshot().bb_history_v3:find("D3:BB0R5",1,true))
