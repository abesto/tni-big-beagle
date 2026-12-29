local config=require("lib.config")
local bridge=require("lib.bridge")
local wrap=bridge.wrap
local WEEK=config.horizons[#config.horizons][2]

-- The save dictionary takes UTF-8 strings. Space marks a gap, ! through {
-- encode 0..90, | is 100 and ~ introduces a semicolon-terminated number or ratio.
local function token(v,used,cap)
    if v==100 then return "|" end
    if v>=0 and v<=90 and v%1==0 then return string.char(33+v) end
    -- The winning sample carries its own denominator. Capacity can change
    -- mid-slot, so separate maxima for usage and capacity cannot recover it.
    if cap and v%1~=0 and used>=0 and used<1e6 and cap>0 and cap<1e6
        and used%1==0 and cap%1==0 then
        local ratio="~"..used.."/"..cap..";"
        local decimal=string.format("~%.17g;",v)
        return #ratio<#decimal and ratio or decimal
    end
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
                local field=text:sub(i,stop-1)
                local v=tonumber(field)
                if not v then
                    local used,cap=field:match("^(%d+)/(%d+)$")
                    if used and tonumber(cap)>0 then v=100*tonumber(used)/tonumber(cap) end
                end
                if not bridge.num(v) then return end
                values[#values+1]=v
                i=stop+1
            else return end
        end
    end
    if values[#values] then return values end
end

-- Raw charts reserve } for a run of spaces. Dictionary entries are the same
-- variable-width tokens as raw charts, with one printable index per reading.
local function tokenEnd(text,i)
    if text:byte(i)==126 then return text:find(";",i+1,true) end
    return i
end

-- Small integers already take one byte. Start a dictionary only when a
-- longer token appears. If it fills, expand once and keep raw tokens.
local function index(a,tok)
    if tok==" " then return tok end
    local code=a.refs[tok]
    if code then return code end
    if #a.dict==90 then return end
    code=string.char(33+#a.dict)
    a.dict[#a.dict+1]=tok
    a.refs[tok]=code
    return code
end

local runs={}
for n=0,config.KEEP do
    runs[n]=n<4 and string.rep(" ",n) or "}"..string.char(33+math.floor(n/90),33+n%90)
end
local function gapCount(data,i)
    return (data:byte(i+1)-33)*90+data:byte(i+2)-33
end

local function reindex(a,force)
    if not force then
        a.rawSize=#a.data
        a.data=a.data:gsub("    +",function(run) return runs[#run] end)
        if not a.data:find("~",1,true) then return end
    end
    local codes,i={},1
    a.dict,a.refs={[0]=" "},{}
    while i<=#a.data do
        if a.data:byte(i)==125 then
            codes[#codes+1]=a.data:sub(i,i+2)
            i=i+3
        else
            local stop=tokenEnd(a.data,i)
            local code=index(a,a.data:sub(i,stop))
            if not code then
                a.dict,a.refs,a.raw=nil,nil,true
                return
            end
            codes[#codes+1]=code
            i=stop+1
        end
    end
    a.data=table.concat(codes)
    a.tail=1
end

local function dropDictionary(a)
    local values,i={},1
    while i<=#a.data do
        if a.data:byte(i)==125 then
            values[#values+1]=a.data:sub(i,i+2)
            i=i+3
        else
            values[#values+1]=a.dict[a.data:byte(i)-32]
            i=i+1
        end
    end
    a.data=table.concat(values)
    a.dict,a.refs,a.raw=nil,nil,true
end

-- Trim by elapsed slots. The oldest remaining slot may cut through a gap.
local function trim(a,remove)
    local i=1
    while remove>0 do
        if a.data:byte(i)==125 then
            local n=gapCount(a.data,i)
            a.rawSize=a.rawSize-math.min(remove,n)
            i=i+3
            if n>remove then return runs[n-remove]..a.data:sub(i) end
            remove=remove-n
        else
            local stop=tokenEnd(a.data,i)
            local bytes=a.dict and #a.dict[a.data:byte(i)-32] or stop-i+1
            a.rawSize=a.rawSize-bytes
            i,remove=stop+1,remove-1
        end
    end
    return a.data:sub(i)
end

local function append(a,tok,gap)
    local width=config.saveSlots
    if gap>=width or gap<0 then
        a.data,a.count,a.rawSize="",0,0
        a.dict,a.refs,a.raw=nil,nil,nil
    elseif gap==0 then
        a.rawSize=a.rawSize-(a.dict and #a.dict[a.data:byte(-1)-32] or a.tail)
        a.data=a.data:sub(1,-1-a.tail)
        a.count=a.count-1
    else
        a.data=trim(a,a.count+gap-width)..runs[gap-1]
        a.rawSize=(a.rawSize or 0)+gap-1
        a.count=math.min(width-1,a.count+gap-1)
    end
    if #tok>1 and not a.raw and not a.dict then reindex(a,true) end
    a.rawSize=a.rawSize+#tok
    if a.dict then
        local code=index(a,tok)
        if code then tok=code else dropDictionary(a) end
    end
    a.data,a.count,a.tail=a.data..tok,a.count+1,#tok
end

local function packChart(a)
    local data=a.data
    if #data>5 and data:byte(1)==data:byte(-1) and data==data:sub(1,1):rep(#data) then
        local tok=a.dict and a.dict[data:byte(1)-32] or data:sub(1,1)
        return "C"..#data..":"..tok
    end
    if a.dict then return "D"..string.char(32+#a.dict)..table.concat(a.dict)..data end
    return "R"..data
end

local function expandGaps(data)
    if not data:find("}",1,true) then return data end
    local gaps=0
    local expanded=data:gsub("}(..)",function(pair)
        local n=(pair:byte(1)-33)*90+pair:byte(2)-33
        if n<4 or n>config.KEEP-gaps then return "}" end
        gaps=gaps+n
        return string.rep(" ",n)
    end)
    if not expanded:find("}",1,true) then return expanded end
end

local function expandChart(text)
    local mode=text:sub(1,1)
    if mode=="C" then
        local n,tok=text:match("^C(%d+):(.+)$")
        n=tonumber(n)
        if n and n>=1 and n<=config.KEEP and #tok<=27 and tokenEnd(tok,1)==#tok then
            return tok:rep(n)
        end
    elseif mode=="R" then
        return expandGaps(text:sub(2))
    elseif mode=="D" then
        local n=(text:byte(2) or 0)-32
        if n<1 or n>90 then return end
        local dict,values,i={[0]=" "},{},3
        for j=1,n do
            local stop=tokenEnd(text,i)
            if not stop or stop>#text or stop-i>=27 then return end
            dict[j]=text:sub(i,stop)
            i=stop+1
        end
        local codes=expandGaps(text:sub(i))
        if not codes or #codes>config.KEEP then return end
        for j=1,#codes do
            local tok=dict[codes:byte(j)-32]
            if not tok then return end
            values[#values+1]=tok
        end
        return table.concat(values)
    end
end

-- Four ternary observations fit in one printable byte. Reserve comma for
-- the peak list. Leading padding leaves the newest observation at the end.
local pack4,unpack4={},{}
for i=0,80 do
    local group,n="",i
    for j=1,4 do
        local digit=n%3+1
        group=("-oF"):sub(digit,digit)..group
        n=math.floor(n/3)
    end
    local code=string.char(45+i)
    pack4[group],unpack4[code]=code,group
end
-- Keep the newest group open for upgrades within the same five-minute slot.
-- Only a complete group crosses into the packed string.
local function markSlot(h,gap,mark)
    if gap==0 then
        if mark=="o" or h.tail:sub(-1)=="F" then return false end
        h.tail=h.tail:sub(1,-2).."F"
    elseif gap>=WEEK or gap<0 then
        h.groups,h.tail="",mark
    else
        local n=#h.tail+gap-1
        if n>=4 then
            local group=pack4[h.tail..string.rep("-",4-#h.tail)]
            h.groups=(h.groups..group..string.rep(pack4["----"],math.floor(n/4)-1)):sub(-WEEK/4)
            h.tail=string.rep("-",n%4)..mark
        else
            h.tail=h.tail..string.rep("-",gap-1)..mark
        end
    end
    return true
end

local function flagsFor(h,width)
    local n=math.ceil((width-#h.tail)/4)
    if n<=0 then return h.tail:sub(-width) end
    return (h.groups:sub(-n):gsub(".",unpack4)..h.tail):sub(-width)
end

local function packFlags(h)
    local tail=h.tail:sub(-config.saveFleetSlots)
    local n=math.min(config.saveFleetSlots,#h.groups*4+#tail)
    local bytes=math.ceil((n-#tail)/4)
    local groups=bytes>0 and h.groups:sub(-bytes) or ""
    return n..":"..#tail..tail..groups,n
end
local function expandFlags(text)
    local n,size,body=text:match("^(%d+):([1-4])(.+)$")
    n,size=tonumber(n),tonumber(size)
    if not n or n>WEEK or n<size or #body~=size+math.ceil((n-size)/4) then return end
    local groups=body:sub(size+1)
    if groups:find("[^\045-\125]") then return end
    return (groups:gsub(".",unpack4)..body:sub(1,size)):sub(-n)
end
-- The monotone queue contains exactly the peaks that can still become
-- the maximum as a window advances. All other slots only need a flag.
local function packFleet(h)
    if not h then return "",0 end
    local flags,n=packFlags(h)
    local entries={flags}
    for i=h.first,h.lastPeak do
        local p=h.peaks[wrap(i,WEEK)]
        local age=h.last-p.slot
        if age<n then entries[#entries+1]=age..":"..string.format("%.17g",p.v) end
    end
    return table.concat(entries,","),n-#flags
end

local function unpackFleet(text,last,plain)
    local flags,tail=text:match("^([^,]+),(.+)$")
    if flags and not plain then flags=expandFlags(flags) end
    if flags and flags:find("[^Fo%-]") then return end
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
    flags=flags:sub(-config.saveFleetSlots)
    local size=(#flags-1)%4+1
    local groups=flags:sub(1,-size-1):gsub("....",pack4)
    return {last=last,groups=groups,tail=flags:sub(-size),peaks=peaks,first=1,lastPeak=#peaks}
end

return {
    flagsFor=flagsFor,markSlot=markSlot,append=append,reindex=reindex,
    packChart=packChart,expandChart=expandChart,token=token,unpackChart=unpackChart,
    packFleet=packFleet,unpackFleet=unpackFleet,
}
