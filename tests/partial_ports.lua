ui.quit.press()
resetWorker()
s.world=world
dev.kind="Routers"
local many={}
for i=1,16 do many["port"..i]=ro(port) end
c.network_ports=dict(many)
local function step()
    s.minute=s.minute+5
    s.slot=math.floor(s.minute/5)
    port.total_tx_since_up=port.total_tx_since_up+50
    s.reads=0
end
for i=1,2 do step() sample(dev,s.slot) end
local function live()
    local n=0
    for i=1,16 do
        if history.value(dev,"port"..i.." tx / min") then n=n+1 end
    end
    return n
end
assert(live()==16)
step()
s.fast,s.sweepSlot,dev.slot=true,s.slot,s.slot
s.jobs,s.pending,s.deviceJobs={},{},{}
sampling.sweep()
assert(dev.portSlot==s.slot)
assert(live()==16)
step()
dev.slot=s.slot
assert(live()>0 and live()<16)
port.up_timestamp=99
sample(dev,s.slot)
assert(live()==0)

step()
sample(dev,s.slot)
assert(live()==16)
c.network_ports=dict({})
step()
sample(dev,s.slot)
assert(live()==0)
