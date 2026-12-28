local gc=collectgarbage
local full,steps=0,0
collectgarbage=function(op,n)
    if op=="collect" then full=full+1 end
    if op=="step" then steps=steps+1 end
    return gc(op,n)
end

local rendered=0
local renderDashboard=display.render
display.render=function()
    rendered=rendered+1
    renderDashboard()
end
ui.panel.is_visible_in_tree=function() return false end
s.dirty=true
advance(30)
assert(rendered==0 and s.dirty)
ui.panel.is_visible_in_tree=function() return true end
advance(10)
assert(rendered>0 and full==0 and steps==40)

ui.statusButton.press()
ui.pause.press()
ui.quit.press()
local reads=0
local worldLookup=ModApiV1.get_game_world
ModApiV1.get_game_world=function()
    reads=reads+1
    return worldLookup()
end
steps=0
advance(120)
assert(reads==2 and steps==2 and full==0)
ui.launch.press()
ui.pause.press()
advance(20)
assert(not s.paused and reads==22 and full==0)
exitHook()
assert(full==1 and not s.active)
