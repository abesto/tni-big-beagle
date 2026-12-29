-- An early build faulted in LuaJIT's trace exit handler. Use the interpreter
-- in this mod's private Lua state; the host still supplies the LuaJIT bridge.
if jit and jit.off then pcall(jit.off) end
local config=require("lib.config")
local s=require("lib.state")
local ui=s.ui
local bridge=require("lib.bridge")
local get=bridge.get
local call=bridge.call
local log=bridge.log
local stopGC=bridge.stopGC
local settle=bridge.settle
local queue=require("lib.queue")
local resetWorker=queue.resetWorker
local sampling=require("lib.sampling")
local scan=sampling.scan
local minute=sampling.minute
local display=require("lib.ui")
local persistence=require("lib.persistence")

local pendingImport
local function clearWorld()
    for k in pairs(ui) do ui[k]=nil end
    for k in pairs(s) do if k~="ui" then s[k]=nil end end
    s.reads=0
end
local function attach()
    local generation=s.generation
    local function exiting()
        if not s.active or s.generation~=generation then return end
        stopGC()
        log("world exiting; stopping worker")
        clearWorld()
        settle(true)
    end
    local result=call(s.world,"connect","tree_exiting",Callable.create(exiting))
    s.hooked=result==0
    log("world exit hook "..tostring(result))
end
-- Time is an engine singleton. Unlike game time it keeps the same rate at 4x.
local function realMillis(delta)
    if not s.clockChecked then
        s.clockChecked=true
        s.clock=Time
    end
    if s.clock then
        local ms=call(s.clock,"get_ticks_msec")
        if bridge.num(ms) then return ms end
        s.clock=nil
        s.dueMs=nil
    end
    -- Some bridges restrict singleton access. Estimate elapsed wall time from
    -- rendered frames so multiple game ticks in a frame never create extra credit.
    local frame=call(Engine,"get_process_frames")
    if bridge.num(frame) then
        if not s.frame or frame-s.frame>=30 then
            local fps=call(Engine,"get_frames_per_second")
            s.fps=bridge.num(fps) and fps>0 and fps or 60
            s.frame=frame
        end
        s.elapsed=(s.elapsed or 0)+math.max(0,frame-(s.lastFrame or frame))*1000/s.fps
        s.lastFrame=frame
    else
        local scale=get(Engine,"time_scale")
        s.elapsed=(s.elapsed or 0)+(delta or 0)*1000/(bridge.num(scale) and scale>0 and scale or 1)
    end
    return s.elapsed
end
local function tick(poll)
    if s.restore and not poll then persistence.restoreBatch() end
    if not poll and s.hooked and ui.ready and s.tick%10~=0 and not ui.restoreScroll then
        if s.tick%3==0 then display.syncApp() end
        if ui.open and not ui.hidden then display.flushColors() end
        return
    end
    s.reads=0
    s.deviceList,s.linkList=nil,nil
    s.world=call(ModApiV1,"get_game_world")
    if not s.world then
        if s.minute then clearWorld() end
        return
    end
    if not s.hooked and (s.tick==1 or s.tick%120==0) then attach() end
    local now=minute()
    if not now then
        if s.minute then
            log("clock gone; stopping collection")
            display.cleanup()
            clearWorld()
        elseif s.tick==60 then log("waiting for game clock") end
        return
    end
    if now~=s.minute then
        if s.mode=="chart" or math.floor(now/5)~=s.slot then s.dirty=true end
        if s.minute and now<s.minute then
            if #s.targets>0 then s.pendingHistory=nil end
            s.byID,s.targets,s.scan={},{},nil
            resetWorker()
            s.waiting,s.pin,s.refresh=nil,nil,true
            scan()
        end
        s.minute,s.slot=now,math.floor(now/5)
    end
    -- Worker polls can skip every exact multiple of the retry interval.
    local retry=#s.targets==0 and 30 or s.waiting and (s.retryDelay or 120)
    if not s.scan and not s.restore and (s.rescan or
        (retry and s.tick>=(s.lastScanTick or 0)+retry)) then
        s.rescan=nil
        scan()
    end
    if ui.ready and ui.open and s.tick%10==0 then
        ui.hidden=call(ui.panel,"is_visible_in_tree")==false
    end
    local visible=ui.ready and ui.open and not ui.hidden
    local drawing=visible and s.tick%10==0 and s.dirty
    local tinting=visible and ui.colorQ[ui.colorAt]~=nil
    if poll then
        if s.restore then persistence.restoreBatch() end
        s.workTick=s.workTick+1
        queue.worker((drawing or ui.job and not ui.ready) and 135 or (tinting and 30 or 0),sampling)
        s.workerReads=s.reads
        -- Charge the completed batch before another can start. Never bank idle time.
        -- A redraw may leave too little room for even one job. Retry that
        -- sweep sooner so a regular polling interval cannot lock onto redraws.
        local minimum=drawing and s.pending.sweep and 0 or 1000/30
        local cost=math.max(minimum,1000*s.reads/config.readBudgets[s.budget])
        s.dueMs=s.realMs+cost
    end
    if s.target and s.byID[s.target.key]~=s.target then
        display.backToFleet()
        display.render()
    end
    if not ui.ready and not ui.failed then
        if not ui.job then
            local os=get(s.world,"mobile_os_cvl")
            local screen=get(os,"screen")
            if not screen then
                if s.tick==1 or s.tick==120 then log("waiting for mobile_os_cvl.screen") end
                return
            end
            log("computer screen "..tostring(get(screen,"name")))
            ui.job=coroutine.create(function() display.mount(screen) end)
        end
        local ok,err=coroutine.resume(ui.job)
        if not ok then
            log("mount failed: "..tostring(err))
            display.cleanup()
            ui.failed=true
        end
    elseif visible and s.tick%10==0 then
        if s.mode~="chart" then display.layout() end
        if s.mode~="chart" and s.query~=ui.search.text then
            s.query,s.page,s.refresh,s.dirty=ui.search.text,1,true,true
        end
        if s.dirty then display.render(true) else display.diagnostics() end
    end
    if ui.ready and s.tick%3==0 then display.syncApp() end
    if visible then
        if ui.restoreScroll then
            ui.tableScroll.scroll_vertical=ui.restoreScroll
            ui.restoreScroll=nil
        end
        display.flushColors()
    end
end

function on_game_state_ready()
    stopGC()
    if s.active then display.cleanup() end
    clearWorld()
    s.active,s.generation,s.callbacks,s.tick=true,{},{},0
    s.targets,s.byID,s.fields={},{},{}
    s.page,s.pages=1,1
    s.mode,s.key,s.pageSize="fleet",config.BW,16
    if pendingImport then
        persistence.apply(pendingImport)
        pendingImport=nil
    else persistence.defaults() end
    resetWorker()
    scan()
    log("ready; JIT "..tostring(jit and jit.status and jit.status()))
    settle(true)
end
-- A sandbox cutoff can unwind past pcall. A surviving VM can detect it
-- only when the host invokes another callback.
local function recover()
    local phase=s.phase
    s.phase=nil
    s.deviceList,s.linkList,s.world=nil,nil,nil
    s.interruptions=(s.interruptions or 0)+1
    if phase=="cleanup" then s.gcPasses=nil end
    if phase==s.lastInterruption and s.tick-s.interruptedAt<=60 then
        s.retryTicks=math.min(600,(s.retryTicks or 15)*2)
        s.resumeAt=s.tick+s.retryTicks
    else
        s.retryTicks=nil
    end
    s.lastInterruption,s.interruptedAt=phase,s.tick
    s.refresh,s.dirty=true,true
    if phase=="tick" then
        s.scan=nil
        resetWorker()
        scan()
    end
    log("interrupted "..phase.." callback at tick "..s.tick.."; retry in "..(s.retryTicks or 1).." ticks")
end

local function cleanTick(idle)
    s.phase="cleanup"
    local finished=settle(not s.active,idle and 32 or 8)
    if finished and s.gcPasses then
        s.gcPasses=s.gcPasses>1 and s.gcPasses-1 or nil
    end
    s.phase=nil
end

function on_game_tick(delta)
    if not s.active then return end
    if s.phase then recover() return end
    s.tick=s.tick+1
    if s.resumeAt then
        if s.tick<s.resumeAt then return end
        s.resumeAt=nil
        s.interruptedAt=s.tick
    end
    if not s.paused then
        s.phase="clock"
        s.reads=0
        s.realMs=realMillis(delta)
        if not s.clockMode then
            s.clockMode=s.clock and "Time" or s.frame and "frames" or "delta"
            log("budget clock="..s.clockMode.." reads/sec="..config.readBudgets[s.budget])
        end
        s.phase=nil
    end
    local poll=not s.paused and (not s.dueMs or s.realMs>=s.dueMs)
    -- Keep checking for a rebuilt desktop even when the worker is idle.
    if not poll and not s.restore and s.hooked and ui.ready and s.tick%60~=0 then
        if not ui.open or (s.tick%10~=0 and s.tick%3~=0 and not ui.restoreScroll
            and (ui.hidden or not ui.colorQ[ui.colorAt])) then
            if s.gcPasses then cleanTick(true) end
            return
        end
    end
    s.phase="tick"
    stopGC()
    local ok,err=pcall(tick,poll)
    s.deviceList,s.linkList,s.world=nil,nil,nil
    if not ok then
        log("stopped: "..tostring(err))
        display.cleanup()
        clearWorld()
    end
    cleanTick(not poll and not ui.open)
end

function on_save_import(data)
    stopGC()
    local ok,save=pcall(persistence.decode,data)
    if not ok then
        log("save read failed: "..tostring(save))
        save={prefs="",payload=""}
    end
    if s.active then
        s.phase,s.resumeAt,s.lastInterruption=nil,nil,nil
        persistence.apply(save)
        s.byID,s.targets,s.scan={},{},nil
        s.list,s.groups,s.origin,s.target,s.pin=nil,nil,nil,nil,nil
        s.minute,s.slot,s.mode,s.page=nil,nil,"fleet",1
        s.refresh,s.dirty=true,true
        if ui.ready then display.browse("fleet") end
        resetWorker()
        scan()
    else
        pendingImport=save
    end
    settle(true)
end

function on_save_export(data)
    if not s.active then return end
    local outer=s.phase
    s.phase="save"
    -- Finish any in-flight GC cycle and one that sees the released payload.
    s.gcPasses=2
    stopGC()
    local ok,err=pcall(persistence.export,data)
    -- The host budgets serialization and finalizers together. Leave the
    -- temporary strings for incremental cleanup on subsequent ticks.
    s.phase=outer
    if not ok then log("save write failed: "..tostring(err)) end
end
