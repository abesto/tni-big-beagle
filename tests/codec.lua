local codec=require("lib.codec")
local function roundtrip(a)
    local packed=codec.packChart(a)
    local data=assert(codec.expandChart(packed))
    assert(#data==(a.rawSize or #a.data))
    return assert(codec.unpackChart(data,false))
end

-- An earlier release stored individual chart tokens and one flag per slot.
local old=blank()
old.bb_history_v2="D3:BB0R5\tBandwidth %\t"..s.slot.."\t~130; |".."\tF-F,2:130,0:100\n"
on_save_import(old)
assert(snapshot().bb_history_v2==old.bb_history_v2)
advance(40)
local peak,full,n=recent(s.byID.D9,BW)
assert(peak==130 and full==2 and n==2)
local save=snapshot()
assert(save.bb_history_v3~="" and save.bb_history_v2=="")

-- Different capacity readings can win the same slot as the maximum ratio.
local t=s.byID.D9
c.installed_nbw,c.nbw_used_last_tick=3,4
network(t,s.slot)
c.installed_nbw,c.nbw_used_last_tick=100,99
network(t,s.slot)
on_save_import(snapshot())
advance(40)
assert(chart(s.byID.D9,BW).peak==400/3)
assert(codec.token(400/3,4,3)=="~4/3;")
local threshold=100*99999/100000
local fractional={data="",count=0}
for i=1,288 do
    codec.append(fractional,codec.token(threshold,99999,100000),1)
end
assert(roundtrip(fractional)[1]==threshold and threshold<100)
codec.append(fractional,codec.token(100),0)
assert(roundtrip(fractional)[288]==100)

-- Exercise same-slot replacements, full dictionaries, gap runs and eviction.
local a={data="",count=0}
local expected={}
for i=1,700 do
    local gap=i%17==0 and 0 or i%7==0 and 11 or 1
    local v=i<30 and i%8 or i<150 and (i%5)/3 or i+100
    codec.append(a,codec.token(v),gap)
    if gap==0 then table.remove(expected) end
    for j=1,gap-1 do expected[#expected+1]=false end
    expected[#expected+1]=v
    while #expected>288 do table.remove(expected,1) end
    if i%13==0 then
        local values=roundtrip(a)
        assert(#values==#expected)
        for j,x in ipairs(expected) do assert(values[j]==x) end
    end
end
assert(a.raw and not a.dict)
assert(not codec.expandChart("C99999:!"))
assert(not codec.expandChart("D!!z"))
assert(not codec.unpackChart("~1/0;",false))

local holder={}
local flags=""
local slot=0
for i=1,4300 do
    local gap=i%11==0 and 7 or i%5==0 and 2 or 1
    slot=slot+gap
    local v=i%3==0 and 110 or 60
    observe(holder,BW,slot,v)
    if i%19==0 then v=125 observe(holder,BW,slot,v) end
    flags=(flags..string.rep("-",gap-1)..(v>=100 and "F" or "o")):sub(-2016)
    local h=holder.coverage[BW]
    if i%31==0 then
        local restored=assert(codec.unpackFleet(codec.packFleet(h),slot))
        for _,width in ipairs({1,2,3,12,36,144,288,2016}) do
            assert(codec.flagsFor(h,width)==flags:sub(-width))
            assert(codec.flagsFor(restored,width)==flags:sub(-width))
        end
    end
end
