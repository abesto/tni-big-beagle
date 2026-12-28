local function simulate()
    for i=1,105 do
        local uid=i+20
        local device={device_hardware_class=i<=11 and 7 or 2,logic_controller=ro(c),product_name="Box "..uid,get_instance_id=function() return uid end}
        fleet[#fleet+1]=ro(device)
    end
    oslayer.screen=node()
    oslayer.screen.main_control={launcher_container=node()}
    on_game_state_ready()
    advance(200)
    local gc=collectgarbage
    local gcTime,collections,steps=0,0,0
    collectgarbage=function(op,n)
        if op=="collect" or op=="step" then
            local before=timer_ms()
            local done=gc(op,n)
            gcTime=gcTime+timer_ms()-before
            if op=="collect" then collections=collections+1 else steps=steps+1 end
            return done
        end
        return gc(op,n)
    end
    local minutes=0
    local function measure(name)
        collections,steps,gcTime=0,0,0
        local start=timer_ms()
        for i=1,600 do
            if i%4==0 then minutes=minutes+1 end
            state.game_time_str=string.format("%02d:%02d",12+math.floor(minutes/60),minutes%60)
            timer.time_left=1-(i%31)/31
            advance(1)
        end
        printResult(name, timer_ms()-start, gcTime,collections,steps,gc("count"))
    end
    measure("active closed")
    ui.launch.press()
    advance(30)
    measure("active open")
    s.paused=true
    measure("paused open")
    ui.quit.press()
    measure("paused closed")
end
simulate()
