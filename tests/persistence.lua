choose(s.byID.D9)
ui.style.press()
ui.style.press()
local styled=snapshot()
assert(styled.bb_chart_style_v1=="Lines")
on_save_import(styled)
assert(s.chartStyle==3)
styled.bb_chart_style_v1=nil
on_save_import(styled)
assert(s.chartStyle==1)
local staleQuit=ui.quit.press
exitHook()
fleet=arr(host("BB0",42,0))
on_save_import(later)
on_game_state_ready()
assert(snapshot().bb_history_v3==later.bb_history_v3)
advance(160)
local target=s.byID.D42
assert(s.programs and s.manual==16 and not s.grouped and s.bin==2 and s.horizon==2)
assert(target.n==1 and target.network[BW]==0 and not target.o and not target.c and not target.timer)
local a=chart(target,BW)
assert(a.n==3 and a.full==1 and a.peak==100)
assert(chart(target,"dns [1] output %").peak==75)
assert(chart(s.byID.L10,BW).n==3)
ui.launch.press()
staleQuit()
assert(ui.open)
clock(720)
on_save_import(first)
advance(60)
assert(chart(s.byID.D42,BW).peak==20)
on_save_import(blank())
advance(60)
assert(s.bin==1 and s.manual==nil and s.grouped and s.horizon==1)
assert(chart(s.byID.D42,BW).peak==0)
-- Renumbering the network address cannot transfer a device's history.
fleet=arr(host("other",43,0))
on_save_import(first)
advance(60)
assert(chart(s.byID.D43,BW).peak==0)
fleet=arr(host("BB0",44,0),host("BB0",45,0))
on_save_import(first)
advance(60)
assert(chart(s.byID.D44,BW).peak==0 and chart(s.byID.D45,BW).peak==0)
assert(not snapshot().bb_history_v3:find("BB0"))
local invalid=blank()
invalid.bb_settings_v1="1,8,14,3,1,7,All,2,0,x,1,1"
invalid.bb_history_v3="bogus\nD3:BB0R5\tBandwidth %\t4752\tnope\n"
fleet=arr(host("BB0",46,0))
on_save_import(invalid)
advance(60)
invalid.bb_history_v3=string.rep("a",config.saveBytes)
on_save_import(invalid)
advance(60)
assert(not s.pendingHistory)
assert(s.bin==1 and chart(s.byID.D46,BW).peak==0)
on_game_state_ready()
advance(155)
assert(s.horizon==1 and chart(s.byID.D46,BW).peak==0)
clock(740)
advance(20)
clock(710)
advance(20)
assert(chart(s.byID.D46,BW).n==1)
exitHook()

-- Exercise the packaged modules under a full fleet and a fixed save budget.
fleet=arr()
for i=1,106 do fleet[i]=host("node"..i,100+i,i%40) end
clock(720)
on_game_state_ready()
advance(350)
assert(#s.targets==107)
for _,t in ipairs(s.targets) do
    t.tags,t.names,t.series,t.saved,t.coverage={},{},{},nil,nil
    for age=config.saveFleetSlots-1,config.saveSlots+9,-1 do
        local put=writer(t,s.slot-age,{})
        put(BW,age==1500 and 137 or 50)
        put("dns [1] output %",age==900 and 110 or 33)
    end
    for age=config.saveSlots+8,0,-1 do
        local put=writer(t,s.slot-age,{})
        put(BW,100/(age+1))
        put("Capacity / tick",40)
        put("Traversals / tick",age%40)
        put("dns [1] output %",100/(age+1))
    end
end
-- The fixture generates a week in one callback, bypassing normal incremental GC.
collectgarbage("collect")
local start=timer_ms()
s.manual,s.bin,s.horizon=8,6,5
local full=snapshot()
local elapsed=timer_ms()-start
assert(#full.bb_history_v3>10000 and #full.bb_history_v3<=config.saveBytes)
local orig=config.saveBytes
config.saveBytes=4096
assert(#snapshot().bb_history_v3<=4096)
config.saveBytes=orig
exitHook()
start=timer_ms()
on_save_import(full)
on_game_state_ready()
local import=timer_ms()-start
local maxTick=0
for i=1,650 do
    start=timer_ms()
    advance(1)
    if i==70 then assert(s.pendingHistory and s.restore and not s.scan and #s.targets==107) end
    if i==150 then assert(ui.ready and s.pageSize==8) end
    maxTick=math.max(maxTick,timer_ms()-start)
end
assert(ui.ready and not s.pendingHistory and #s.targets==107 and chart(s.byID.D101,BW).n==config.saveSlots)
assert(chart(s.byID.D206,BW).n==config.saveSlots)
for _,t in ipairs(s.targets) do
    local peak,fullCount,observed=recent(t,BW)
    assert(peak==137 and fullCount==2 and observed==2016)
    local output,limit,seen=recent(t,"dns [1] output %")
    assert(output==110 and limit==2 and seen==2016)
end
assert(not s.world and not s.linkList and not s.deviceList)
for _,msg in ipairs(logs) do
    assert(not msg:find("UI callback:") and not msg:find("stopped:") and not msg:find("save .* failed:"),msg)
end
report(#full.bb_history_v3,elapsed,import,maxTick)
exitHook()
state.connect=function() return 1 end
on_game_state_ready()
advance(3)
assert(not s.hooked)
world=nil
on_game_tick()
assert(not s.active)
