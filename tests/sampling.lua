-- Transient array errors must not publish an empty inventory. A freed
-- object lacking an ID must not start a perpetual rescan loop.
do
    local lookup=ModApiV1.get_devices
    ModApiV1.get_devices=function() error("array unavailable") end
    scan()
    advance(4)
    assert(s.scan and s.byID.D9==dev)
    ModApiV1.get_devices=function() return {size=function() error("bad size") end} end
    advance(4)
    assert(s.scan and s.byID.D9==dev)
    ModApiV1.get_devices=lookup
    fleet[2]=ro{device_hardware_class=7,logic_controller=ro(c)}
    local version=s.inventoryVersion
    advance(20)
    assert(not s.scan and s.inventoryVersion==version+1 and #s.targets==2 and s.byID.D9==dev)
    fleet[2]=nil
end

-- A producer with no native load should open on utilization before raw output.
p.process_load=nil
s.fields.dns={"produced_last_tick"}
dev.programs=nil
sample(dev,s.slot)
ui.rows[1].hit.press()
assert(s.key=="Traversals / tick" and ui.cards[2].key=="dns [1] output %")
ui.toFleet.press()
ui.statusButton.press()
ui.pause.press()
local before=dev.n
state.game_time_str="12:05"
advance(25)
assert(dev.n==before and s.paused and ui.pause.text=="Resume sampling")
ui.pause.press()
advance(5)
assert(dev.n>before and not s.paused)
ui.statusButton.press()

-- Keep a server queued across timer wraps and changes of foreground priority.
resetWorker()
local beforeScan=dev.n
enqueue("first","detail",dev)
enqueue("other-key","detail",dev)
for i=1,6 do
    s.target=i%2==0 and dev or nil
    timer.time_left=i+2
    sampling.sweep()
end
assert(#s.jobs==1 and dev.n==beforeScan)
assert(take(220,false).key=="first")
enqueue("inspect:dns","inspect",{host=dev})
enqueue("inspect:controller","inspect",{host=dev})
take(220,false)
sampling.sweep()
assert(#s.jobs==1 and dev.n==beforeScan)
take(220,false)
sampling.sweep()
assert(dev.n==beforeScan+1 and #s.jobs==1)
s.target=nil
resetWorker()
assert(not next(s.deviceJobs))

-- At one slot per 20 callbacks, 107 detailed reads cannot all fit.
for i=1,105 do
    local uid=i+20
    fleet[#fleet+1]=ro{device_hardware_class=i<=11 and 7 or 2,logic_controller=ro(c),
        product_name="Box "..uid,get_instance_id=function() return uid end}
end
scan()
advance(200)
local backlog,oldest=0,0
for i=1,1200 do
    local m=5+math.floor(i/4)
    state.game_time_str=string.format("%02d:%02d",12+math.floor(m/60),m%60)
    timer.time_left=1-(i%31)/31
    advance(1)
    backlog=backlog+#s.jobs
    oldest=math.max(oldest,s.oldestAge)
end
assert(s.fast and #s.targets==107)
assert(backlog/1200<12 and oldest<48)
for _,t in ipairs(s.targets) do
    assert(t.slot>=s.slot-1 and t.n>=59)
    assert(t.detailSlot and t.detailSlot>s.slot-60)
    if t.kind=="Servers" then assert(t.detailSlot>=s.slot-1) end
end

-- With spare callbacks, collect a full fleet even as the game speed changes.
state.time_mult=2
for step=1,6 do
    state.game_time_str=string.format("17:%02d",5+step*5)
    advance(60)
    if step>=3 then
        assert(s.fast)
        for _,t in ipairs(s.targets) do
            assert(t.slot==s.slot,t.key)
            if t.kind=="Servers" then
                assert(t.detailSlot==s.slot and t.now["dns [1] output %"]==75)
            end
        end
    end
end
s.pin=dev
sample(dev,s.slot)
assert(dev.now["Device cpu_load"]==7)
s.pin=nil
sample(dev,s.slot+1)
assert(dev.now["Device cpu_load"]==nil and dev.now["dns [1] output %"]==75)
sample(dev,s.slot+4)
assert(dev.now["Device cpu_load"]==7)
