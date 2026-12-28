-- A 0.1.0 save has a CSV of maxima ending at the recorded slot.
local legacy=blank()
local last=s.slot
legacy.bb_history_v1="D3:BB0R5\tBandwidth %\t"..last.."\t135,,50,100\n"
legacy.bb_settings_v1=first.bb_settings_v1
on_save_import(legacy)
assert(snapshot().bb_history_v1==legacy.bb_history_v1)
advance(40)
local function check(t,key,peak,full,n)
    local p,f,count=recent(t,key)
    assert(p==peak and f==full and count==n,table.concat({tostring(p),tostring(f),tostring(count)},"/"))
end
check(s.byID.D9,BW,135,2,3)
local upgraded=snapshot()
assert(upgraded.bb_history_v1=="" and upgraded.bb_history_v3~="")
on_save_import(upgraded)
advance(40)
check(s.byID.D9,BW,135,2,3)

local util="dns [1] output %"
local function fill(t)
    t.tags,t.names,t.series,t.saved,t.coverage={},{},{},nil,nil
    for age=2020,0,-1 do
        local put=writer(t,last-age,{})
        if age~=350 then
            put(BW,age==2015 and 150 or age==700 and 120 or 12.25)
            put(util,age==2015 and 101 or age==700 and 100 or 80)
        end
        if age<300 then
            put("port0 tx / sample",age)
            put("Device cpu_load",0)
            put("Device cpu_load",age%91)
            if age%3==0 then put("port1 rx / sample",age==0 and 0 or 1/age) end
        end
    end
end
fill(s.byID.D9)
s.horizon,s.bin=5,6
check(s.byID.D9,BW,150,2,2015)
local full=snapshot()
for i=1,2 do
    on_save_import(full)
    advance(40)
    local t=s.byID.D9
    check(t,BW,150,2,2015)
    check(t,util,101,2,2015)
    assert(chart(t,BW).n==288 and chart(t,"Device cpu_load").peak==90)
    assert(chart(t,"port0 tx / sample").peak==287)
    assert(chart(t,"port1 rx / sample").n==96)
    assert(chart(t,"port1 rx / sample").peak==1/3)
    s.slot=last+1
    check(t,BW,120,1,2014)
    check(t,util,100,1,2014)
    s.slot=last
    full=snapshot()
end
config.saveSlots,config.saveFleetSlots=12,720
on_save_import(full)
advance(40)
check(s.byID.D9,BW,120,1,719)
assert(chart(s.byID.D9,BW).n==12)
local short=snapshot()
config.saveSlots,config.saveFleetSlots=288,2016
on_save_import(short)
advance(40)
check(s.byID.D9,BW,120,1,719)
assert(chart(s.byID.D9,BW).n==12)

local corrupt=blank()
corrupt.bb_history_v3="D3:BB0R5\tBandwidth %\t"..last.."\t~bad;\tF,0:120\n"..
    "D3:BB0R5\tdns [1] output %\t"..last.."\t|\tF,2:120\n"
on_save_import(corrupt)
advance(40)
assert(chart(s.byID.D9,BW).peak==30 and not s.pendingHistory)
