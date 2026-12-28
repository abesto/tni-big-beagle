local dev=s.byID.D9
local put=writer(dev,s.slot,{})
for i=1,16 do
    put("port"..i.." rx / sample",10)
    put("port"..i.." tx / sample",10)
end
for i=#dev.names+1,config.maxSeries do put("filler"..i,10) end
assert(#dev.names==96 and #dev.saved==96)
local old=snapshot()
on_save_import(old)
advance(6)
assert(s.restore)
writer(s.byID.D9,s.slot,{})("new live metric",17)
advance(100)
assert(s.byID.D9.series.filler96)
on_save_import(old)
advance(100)
dev=s.byID.D9
put=writer(dev,s.slot,{})
for i=1,16 do
    put("port"..i.." rx / min",1)
    put("port"..i.." tx / min",2)
end
assert(#dev.names<=96 and #dev.saved<=96)
for i=1,16 do
    assert(chart(dev,"port"..i.." rx / min").peak==1)
    assert(dev.saved["port"..i.." tx / min"])
end
assert(chart(dev,BW).peak==100)
-- Some rates may already exist from the fixture's initial sweep.
local remaining=0
for _,k in ipairs(dev.names) do
    if k:find("/ sample") then remaining=remaining+1 end
end
for i=1,remaining do put("extra"..i,1) end
for _,k in ipairs(dev.names) do assert(not k:find("/ sample")) end
config.saveSlots=12
s.slot=s.slot+12
writer(dev,s.slot,{})("overflow",1)
assert(not dev.series.overflow)
s.slot=s.slot+config.KEEP
writer(dev,s.slot,{})("new counter",42)
assert(chart(dev,"new counter").peak==42)
