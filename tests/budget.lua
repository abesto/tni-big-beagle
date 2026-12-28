assert(s.clockMode=="Time" and s.budget==config.defaultBudget)
ui.statusButton.press()
local saved={get=function(self,key,default) return self[key] or default end}
ui.budget.press()
assert(s.budget==4 and ui.budget.text=="Budget 2500/s")
on_save_export(saved)
ui.budget.press()
on_save_import(saved)
assert(s.budget==4)
saved.bb_settings_v1=saved.bb_settings_v1:gsub(",4$","")
on_save_import(saved)
assert(s.budget==config.defaultBudget)
advance(30)

-- A long pause earns one pass, even with many callbacks at the same timestamp.
ui.pause.press()
advance(60)
ui.pause.press()
local previous=s.workTick
tickMs=0
advance(40)
assert(s.workTick==previous+1)
ui.quit.press()
local reads=0
local run=queue.worker
queue.worker=function(...)
    run(...)
    reads=reads+s.reads
end
for _,speed in ipairs({1,2,4}) do
    state.time_mult=speed
    for _,index in ipairs({1,3,5}) do
        s.budget=index
        reads=0
        tickMs=5
        for i=1,1000 do
            timer.time_left=i%2
            advance(1)
        end
        assert(reads>0 and reads<=5*config.readBudgets[index]+config.SOFT)
    end
end

-- Sandbox fallback when the Time singleton is unavailable.
local frame=0
Time=nil
Engine.get_process_frames=function() return frame end
Engine.get_frames_per_second=function() return 60 end
on_game_state_ready()
advance(30)
assert(s.clockMode=="frames" and s.workTick==1)
frame=60
advance(30)
assert(s.workTick==2)

-- With one rendered frame per callback, polls fall on odd ticks. An empty
-- world must still be revisited even when tick 30 and 60 are skipped.
fleet=arr()
state.link_controller=ro{links=arr()}
Engine.get_frames_per_second=function() return 50 end
on_game_state_ready()
local function frames(n)
    for i=1,n do frame=frame+1 advance(1) end
end
frames(150)
assert(ui.ready and not ui.open and not s.scan and #s.targets==0)
fleet=arr(d)
frames(40)
assert(s.byID.D9)
