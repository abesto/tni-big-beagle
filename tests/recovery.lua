local gc=collectgarbage
local steps,full=0,0
collectgarbage=function(op,n)
    if op=="step" then steps=steps+1 end
    if op=="collect" then full=full+1 end
    return gc(op,n)
end
local before=snapshot()
assert(full==0 and steps==0,"save ran garbage collection")
advance(20)
assert(steps>0 and full==0)

-- Abandon the Lua stack inside a protected call, as a host cutoff would.
local function interrupt(fn)
    local co=coroutine.create(fn)
    local ok,reason=coroutine.resume(co)
    assert(ok and reason=="cutoff",tostring(reason))
end
local export=persistence.export
persistence.export=function() coroutine.yield("cutoff") end
interrupt(function() on_save_export(blank()) end)
persistence.export=export
advance(1)
assert(s.interruptions==1 and not s.paused)
assert(snapshot().bb_history_v3==before.bb_history_v3)

local worker=queue.worker
queue.worker=function()
    s.deviceList=fleet
    coroutine.yield("cutoff")
end
s.dueMs=nil
interrupt(function() on_game_tick(0.1) end)
queue.worker=worker
advance(1)
assert(s.interruptions==2 and not s.world and not s.deviceList)
advance(100)
assert(not s.scan and chart(s.byID.D9,BW).peak==100)
ui.networkTab.press()
choose(s.byID.D9)
render()
local handler=bridge.bind(function() coroutine.yield("cutoff") end)
interrupt(handler)
advance(1)
assert(s.interruptions==3)
ui.toFleet.press()
assert(s.mode=="fleet" and s.active)
clock(745)
advance(60)
assert(s.byID.D9.slot==s.slot and s.byID.D9.network[BW]==30)

-- Repeated interruptions back off without blocking the next save or UI.
local cleanup=collectgarbage
for i=1,2 do
    collectgarbage=function(op,n)
        if op=="step" then coroutine.yield("cutoff") end
        return cleanup(op,n)
    end
    s.dueMs=nil
    interrupt(function() on_game_tick(0.1) end)
    collectgarbage=cleanup
    advance(1)
end
assert(s.resumeAt and s.interruptions==5)
assert(snapshot().bb_history_v3:find("BB0"))
ui.quit.press()
s.paused=true
advance(600)
assert(not s.resumeAt and not s.gcPasses and full==0)
ui.launch.press()
assert(ui.open)
