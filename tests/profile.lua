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
    local gcTime=0
    collectgarbage=function(op,n)
        if op=="collect" or op=="step" then
            local before=timer_ms()
            local done=gc(op,n)
            gcTime=gcTime+timer_ms()-before
            return done
        end
        return gc(op,n)
    end
    local minutes,reads=0,0
    local worker=queue.worker
    queue.worker=function(...)
        worker(...)
        reads=reads+s.reads
    end
    local function measure(name,speed)
        state.time_mult=speed
        tickMs=1000/60
        local ticks=80/speed
        local network,servers,ports=0,0,0
        local slots=math.ceil(600/ticks)
        local function runSlot()
            minutes=minutes+5
            state.n_days=16+math.floor((720+minutes)/1440)
            for i=1,ticks do
                local m=minutes+math.floor((i-1)*5/ticks)
                state.game_time_str=string.format("%02d:%02d",(12+math.floor(m/60))%24,m%60)
                timer.time_left=1-(s.tick%31)/31
                advance(1)
            end
        end
        for i=1,3 do runSlot() end
        gcTime,reads=0,0
        local start=timer_ms()
        for i=1,slots do
            runSlot()
            for _,t in ipairs(s.targets) do
                if t.kind=="Routers" and t.portSlot==s.slot and t.rates["port1 rx / min"] then ports=ports+1 end
                if t.slot==s.slot then network=network+1 end
                if t.kind=="Servers" and t.detailSlot==s.slot and t.now["dns [1] output %"] then
                    servers=servers+1
                end
            end
        end
        printResult(name.." "..speed.."x",timer_ms()-start,gcTime,reads,slots*ticks,
            network/(107*slots),servers/(12*slots),ports/(94*slots))
    end
    for _,speed in ipairs({1,2,4}) do measure("closed",speed) end
    ui.launch.press()
    advance(30)
    for _,speed in ipairs({1,2,4}) do measure("fleet",speed) end
    -- Isolate UI work from sampling. Refresh one live row each pass.
    ui.tableScroll.size={x=445,y=640}
    ui.rows[1].line.size={x=445,y=28}
    s.filter,s.refresh="All",true
    render()
    local host=ui.rows[1].item
    local function redraw(name)
        local start=timer_ms()
        for i=1,300 do
            host.network={[BW]=i%100,["Traversals / tick"]=i%40,["Capacity / tick"]=40}
            render()
        end
        printRedraw(name,timer_ms()-start)
    end
    redraw("fleet "..s.pageSize.." rows")
    choose(host)
    s.bin=6
    for age=287,0,-1 do
        local put=writer(host,s.slot-age,{})
        put(BW,age%100)
        put("Wasted / tick",age%7)
        for port=1,3 do put("port"..port.." tx / min",age%port) end
    end
    render()
    redraw("device 24h")
    ui.toFleet.press()
    s.paused=true
    measure("paused open",4)
    ui.quit.press()
    measure("paused closed",4)
end
simulate()
