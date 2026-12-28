local config=require("lib.config")
local bridge=require("lib.bridge")
local wrap=bridge.wrap
local WEEK=config.horizons[#config.horizons][2]

-- The save dictionary takes UTF-8 strings. Space marks a gap, ! through {
-- encode 0..90, | is 100 and ~ introduces a semicolon-terminated double.
local function token(v)
    if v==100 then return "|" end
    if v>=0 and v<=90 and v%1==0 then return string.char(33+v) end
    return string.format("~%.17g;",v)
end

local function unpackChart(text,legacy)
    local values={}
    if legacy then
        for field in (text..","):gmatch("([^,]*),") do
            if #values>=48 then return end
            local v=tonumber(field)
            if field~="" and not bridge.num(v) then return end
            values[#values+1]=v or false
        end
    else
        local i=1
        while i<=#text do
            if #values>=config.KEEP then return end
            local b=text:byte(i)
            i=i+1
            if b==32 then values[#values+1]=false
            elseif b>=33 and b<=123 then values[#values+1]=b-33
            elseif b==124 then values[#values+1]=100
            elseif b==126 then
                local stop=text:find(";",i,true)
                if not stop or stop-i>25 then return end
                local v=tonumber(text:sub(i,stop-1))
                if not bridge.num(v) then return end
                values[#values+1]=v
                i=stop+1
            else return end
        end
    end
    if values[#values] then return values end
end

-- The monotone queue contains exactly the peaks that can still become
-- the maximum as a window advances. All other slots only need a flag.
local function packFleet(h)
    if not h then return "" end
    local flags=h.data:sub(-config.saveFleetSlots)
    local entries={flags}
    for i=h.first,h.lastPeak do
        local p=h.peaks[wrap(i,WEEK)]
        local age=h.last-p.slot
        if age<#flags then entries[#entries+1]=age..":"..string.format("%.17g",p.v) end
    end
    return table.concat(entries,",")
end

local function unpackFleet(text,last)
    local flags,tail=text:match("^([Fo%-]+),(.+)$")
    if not flags or #flags>WEEK then return end
    local peaks={}
    local prevAge,prev=#flags,math.huge
    for field in (tail..","):gmatch("([^,]*),") do
        local age,v=field:match("^(%d+):(.+)$")
        age,v=tonumber(age),tonumber(v)
        if not age or age>=prevAge or not bridge.num(v) or v>=prev then return end
        local mark=flags:sub(#flags-age,#flags-age)
        if mark~=(v>=100 and "F" or "o") then return end
        if age<config.saveFleetSlots then peaks[#peaks+1]={slot=last-age,v=v} end
        prevAge,prev=age,v
    end
    if prevAge~=0 then return end
    return {last=last,data=flags:sub(-config.saveFleetSlots),peaks=peaks,first=1,lastPeak=#peaks}
end

return {token=token,unpackChart=unpackChart,packFleet=packFleet,unpackFleet=unpackFleet}
