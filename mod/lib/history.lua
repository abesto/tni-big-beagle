local s=require("lib.state")
local config=require("lib.config")
local codec=require("lib.codec")
local W=config.W
local KEEP=config.KEEP
local BW=config.BW
local horizons=config.horizons
local bridge=require("lib.bridge")
local num=bridge.num
local wrap=bridge.wrap
local WEEK=horizons[#horizons][2]
-- One byte per observed or skipped slot for fleet utilization only.
-- A repeated reading may upgrade the last slot, never count it twice.
local function observe(t,k,slot,v)
    t.coverage=t.coverage or {}
    local h=t.coverage[k]
    if not h then h={peaks={},first=1,lastPeak=0} t.coverage[k]=h end
    -- Keep only peaks that can win a future rolling window. Later, higher
    -- samples outlive earlier ones. The ring is bounded even on a long decline.
    local q=h.peaks
    while h.first<=h.lastPeak and q[wrap(h.first,WEEK)].slot<=slot-WEEK do
        h.first=h.first+1
    end
    local tail=q[wrap(h.lastPeak,WEEK)]
    if h.first<=h.lastPeak and tail.slot==slot and tail.v>=v then return end
    while h.first<=h.lastPeak and q[wrap(h.lastPeak,WEEK)].v<=v do
        h.lastPeak=h.lastPeak-1
    end
    h.lastPeak=h.lastPeak+1
    q[wrap(h.lastPeak,WEEK)]={slot=slot,v=v}
    local mark=v>=100 and "F" or "o"
    local gap=h.last and slot-h.last or WEEK
    if not codec.markSlot(h,gap,mark) then return end
    h.last,h.cached=slot,nil
end
local function coverage(t,key)
    local h=t.coverage and t.coverage[key]
    local width=horizons[s.horizon][2]
    if not h or s.slot-h.last>=width then return nil,0 end
    if h.cached~=s.slot or h.width~=width then
        local data=codec.flagsFor(h,width-(s.slot-h.last))
        local _,full=data:gsub("F","")
        local _,missing=data:gsub("-","")
        h.full,h.n,h.cached,h.width=full,#data-missing,s.slot,width
    end
    return h.full,h.n
end

local function saveKey(k)
    return #k>0 and #k<=180 and not k:find("%c")
end
local function fleetKey(k)
    return k==BW or k:sub(-8)=="output %"
end
local function lifetime(k)
    return fleetKey(k) and math.max(config.saveFleetSlots,config.saveSlots) or config.saveSlots
end
local function removeSaved(saved,i)
    local record=table.remove(saved,i)
    saved[record.key]=nil
end
local function remember(t,k,slot,v,used,cap)
    -- Hardware addresses can arrive after the first sample. Export checks uniqueness.
    if not saveKey(k) then return end
    local saved=t.saved
    if not saved then saved={} t.saved=saved end
    local a=saved[k]
    if not a then
        if #saved>=config.saveSeries then
            for i,old in ipairs(saved) do
                if old.last<=slot-lifetime(old.key) then
                    removeSaved(saved,i)
                    break
                end
            end
            if #saved>=config.saveSeries then return end
        end
        a={key=k,data="",count=0}
        saved[k]=a
        saved[#saved+1]=a
    end
    codec.append(a,codec.token(v,used,cap),a.last and slot-a.last or config.saveSlots)
    a.last=slot
end

local function makeRoom(t,slot)
    if #t.names<config.maxSeries then return true end
    for i,k in ipairs(t.names) do
        local oldest=slot-(fleetKey(k) and WEEK or KEEP)+1
        -- Pre-0.2 port totals cannot be converted to rates without elapsed time.
        if k:match(" [rt]x / sample$") or t.lastSeen[k]<oldest*5 then
            table.remove(t.names,i)
            t.series[k],t.lastSeen[k]=nil,nil
            if t.coverage then t.coverage[k]=nil end
            if t.rates then t.rates[k]=nil end
            if t.saved and t.saved[k] then
                for j,a in ipairs(t.saved) do
                    if a.key==k then removeSaved(t.saved,j) break end
                end
            end
            return true
        end
    end
end

local function writer(t,slot,row,minute)
    local slotIndex=wrap(slot,KEEP)
    -- Each slot holds maxima. A separate latest row drives the live readout.
    if t.tags[slotIndex]~=slot then
        for _,values in pairs(t.series) do values[slotIndex]=nil end
        t.tags[slotIndex]=slot
    end
    local function put(k,v,used,cap)
        if not num(v) then return end
        local values=t.series[k]
        if not values then
            if not makeRoom(t,slot) then t.capped=true return end
            values={}
            t.series[k]=values
            t.names[#t.names+1]=k
            if s.mode=="metrics" and s.target==t then s.refresh=true end
        end
        if fleetKey(k) then observe(t,k,slot,v) end
        t.lastSeen=t.lastSeen or {}
        t.lastSeen[k]=minute or slot*5
        row[k]=v
        if not values[slotIndex] or v>values[slotIndex] then
            values[slotIndex]=v
            values.revision=(values.revision or 0)+1
            remember(t,k,slot,v,used,cap)
        end
    end
    return put
end
local function chart(t,key)
    local bins,sorted,sum,full={},{},0,0
    local values=t and t.series[key]
    if values then
        for age=0,W*s.bin-1 do
            local slot=s.slot-age
            local j=wrap(slot,KEEP)
            local v=t.tags[j]==slot and values[j]
            if v then
                local b=W-math.floor(age/s.bin)
                bins[b]=math.max(bins[b] or v,v)
                sum=sum+v
                sorted[#sorted+1]=v
                if v>=100 then full=full+1 end
            end
        end
    end
    table.sort(sorted)
    local n=#sorted
    return {bins=bins,peak=sorted[n],avg=n>0 and sum/n or nil,n=n,
            p95=sorted[math.ceil(n*.95)],full=full}
end

local function value(t,key)
    if t and t.slot and t.slot>=s.slot-1 then
        if t.network[key]~=nil then return t.network[key] end
        if t.rates and t.rates[key]~=nil and t.lastSeen[key]>=(s.slot-1)*5 then
            return t.rates[key]
        end
        if t.detailSlot and t.detailSlot>=s.slot-1 then return t.now[key] end
    end
end
local function recent(t,key)
    key=key or BW
    local h=t.coverage and t.coverage[key]
    if not h then return nil end
    local start=s.slot-horizons[s.horizon][2]+1
    local lo,hi=h.first,h.lastPeak+1
    while lo<hi do
        local mid=math.floor((lo+hi)/2)
        if h.peaks[wrap(mid,WEEK)].slot<start then lo=mid+1 else hi=mid end
    end
    if lo>h.lastPeak then return nil end
    return h.peaks[wrap(lo,WEEK)].v,coverage(t,key)
end

return {
    observe=observe,
    remember=remember,
    makeRoom=makeRoom,
    coverage=coverage,
    writer=writer,
    saveKey=saveKey,
    lifetime=lifetime,
    fleetKey=fleetKey,
    chart=chart,
    value=value,
    recent=recent,
}
