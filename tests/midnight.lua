ui.rows[1].hit.press()
ui.pin.press()
ui.toFleet.press()
choose(s.byID.L10)
render()
ui.range.press()
ui.range.press()
state.game_time_str="23:59"
advance(3)
local selected,version=s.target,s.inventoryVersion
local function checkView()
    assert(s.inventoryVersion==version and s.byID.D9==dev)
    assert(s.target==selected and s.mode=="chart" and s.pin==dev and s.bin==6)
end
state.game_time_str="24:00"
advance(1)
checkView()
state.game_time_str="00:00"
advance(3)
checkView()
assert(s.minute==16*1440+1439)
state.n_days=17
advance(3)
checkView()
assert(chart(dev,BW).n==3)
state.game_time_str="23:59"
advance(3)
state.n_days=18
advance(3)
checkView()
assert(s.minute==17*1440+1439)
state.game_time_str="00:00"
advance(3)
checkView()
assert(s.minute==18*1440 and chart(dev,BW).n==2)
