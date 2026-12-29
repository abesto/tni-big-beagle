-- The host reports errors that escape __gc, even when LuaJIT continues.
local dead=newproxy(prototype)
freed[dead]=true
assert(pcall(Object.__gc,dead))
invalid=0
local function recycle()
    for i=1,120 do
        local device=newproxy(prototype)
        if i%2==0 then freed[device]=true end
    end
end
for i=1,3 do
    recycle()
    collectgarbage("collect")
    assert(invalid==60*i and released==60*i)
    advance(10)
end
ui.rows[1].hit.press()
ui.toFleet.press()
assert(s.mode=="fleet" and s.active)
assert(dead and invalid==180)
local warnings=0
for _,line in ipairs(logs) do
    if line:find("caught GDObject finalizer error") then warnings=warnings+1 end
end
assert(warnings==1)
