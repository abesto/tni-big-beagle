local rate="port1 tx / min"
local legacy="port1 tx / sample"
writer(dev,s.slot,dev.now)(legacy,5000)
ui.quit.press()
dev.kind="Routers"
local function pass(minutes,delta)
    s.minute=s.minute+minutes
    s.slot=math.floor(s.minute/5)
    port.total_tx_since_up=port.total_tx_since_up+delta
    s.reads=0
    sample(dev,s.slot)
end
pass(20,200)
assert(dev.rates[rate]==10)
pass(0,6)
assert(dev.rates[rate]==10)
pass(1,4)
assert(dev.rates[rate]==10)
ui.launch.press()
choose(dev)
pass(60,600)
render()
assert(chart(dev,rate).peak==10 and chart(dev,legacy).peak==5000)
local found=false
for _,card in ipairs(ui.cards) do
    assert(card.key~=legacy)
    if card.key==rate or card.key=="port1 rx / min" then
        assert(card.plot.scale==10)
        found=true
    end
end
assert(found)
port.up_timestamp=9
pass(5,500)
assert(not dev.rates[rate])
pass(5,50)
assert(dev.rates[rate]==10)
ui.toFleet.press()
ui.quit.press()
resetWorker()
s.world=world
local last=dev.fullSlot
for i=1,3 do
    s.minute=s.minute+5
    s.slot=math.floor(s.minute/5)
    port.total_tx_since_up=port.total_tx_since_up+50
    s.fast,s.sweepSlot,s.reads=true,s.slot,0
    dev.slot=s.slot
    s.jobs,s.pending,s.deviceJobs={},{},{}
    sampling.sweep()
    assert(dev.portSlot==s.slot and dev.rates[rate]==10 and dev.fullSlot==last)
end
exitHook()
