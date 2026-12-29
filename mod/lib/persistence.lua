local s=require("lib.state")
local config=require("lib.config")
local bridge=require("lib.bridge")
local history=require("lib.history")
local log=bridge.log
local STYLE="bb_chart_style_v1"
local HIDDEN="bb_hidden_programs_v1"
local SETTINGS="bb_settings_v1"
local HISTORY="bb_history_v3"
local V2="bb_history_v2"
local LEGACY="bb_history_v1"
local codec=require("lib.codec")
local retention=math.max(config.saveSlots,config.saveFleetSlots)
local maxRecordBytes=400+config.KEEP*27+config.horizons[#config.horizons][2]*34
local filters={All=true,Network=true,Routers=true,Switches=true,Firewalls=true,Servers=true,Links=true}
local rows={[0]=true,[8]=true,[16]=true,[24]=true,[36]=true}

local function defaults()
    s.chartStyle=1
    s.hiddenPrograms={}
    s.budget=config.defaultBudget
    s.horizon,s.bin,s.programs,s.grouped,s.includeAll,s.manual=1,1,false,true,false,nil
    s.views={{filter="Network",sort=3,desc=true},{filter="Servers",sort=3,desc=true}}
    s.filter,s.sort,s.desc="Network",3,true
end

local function settings()
    local views={s.views[1],s.views[2]}
    views[s.programs and 2 or 1]={filter=s.filter,sort=s.sort,desc=s.desc}
    local values={s.horizon,s.bin,s.manual or 0,s.programs and 1 or 0,
        s.grouped and 1 or 0,s.includeAll and 1 or 0}
    for _,view in ipairs(views) do
        values[#values+1]=view.filter
        values[#values+1]=view.sort
        values[#values+1]=view.desc and 1 or 0
    end
    values[13]=s.budget
    return table.concat(values,",")
end

local function applySettings(text)
    if #text>120 then return end
    local a={}
    for v in (text..","):gmatch("([^,]*),") do a[#a+1]=v end
    if #a~=12 and #a~=13 then return end
    local h,b,m=tonumber(a[1]),tonumber(a[2]),tonumber(a[3])
    if not config.horizons[h] or (b~=1 and b~=2 and b~=6) or not rows[m] then return end
    for _,i in ipairs({4,5,6,9,12}) do if a[i]~="0" and a[i]~="1" then return end end
    if not filters[a[7]] or (a[10]~="All" and a[10]~="Servers") then return end
    local views={}
    for i=7,10,3 do
        if not a[i+1]:match("^[1-6]$") then return end
        views[#views+1]={filter=a[i],sort=tonumber(a[i+1]),desc=a[i+2]=="1"}
    end
    if config.readBudgets[tonumber(a[13])] then s.budget=tonumber(a[13]) end
    s.views,s.horizon,s.bin,s.manual=views,h,b,m~=0 and m or nil
    s.programs,s.grouped,s.includeAll=a[4]=="1",a[5]=="1",a[6]=="1"
    local view=views[s.programs and 2 or 1]
    s.filter,s.sort,s.desc=view.filter,view.sort,view.desc
end

-- Keep the original payload intact if the player saves during import.
local function encode()
    if s.pendingHistory then return s.pendingHistory end
    if not s.slot then return "" end
    local ids,records={},{}
    local bytes,raw=0,0
    for _,t in ipairs(s.targets) do
        local id=t.identity
        if id then ids[id]=(ids[id] or 0)+1 end
    end
    local eligible={}
    for _,t in ipairs(s.targets) do
        -- A reused target can gain an address before its replay has finished.
        -- Keep exporting the waiting group until the whole scan commits.
        if t.saved and ids[t.identity]==1 and not (s.waiting and s.waiting[t.identity]) then
            eligible[#eligible+1]=t
            if #eligible==config.saveTargets then break end
        end
    end
    for id,t in pairs(s.waiting or {}) do
        if #eligible>=config.saveTargets then break end
        if (ids[id] or 0)<2 and t.last>s.slot-retention then eligible[#eligible+1]=t end
    end
    -- Round-robin by series so a single busy host cannot fill the budget.
    for rank=1,config.saveSeries do
        for _,t in ipairs(eligible) do
            local a=t.saved[rank]
            if a and a.last>s.slot-history.lifetime(a.key) then
                local h=a.fleet or (t.coverage and t.coverage[a.key])
                local chart=a.packed or codec.packChart(a)
                local flags,flagSavings=codec.packFleet(h)
                local line=t.identity.."\t"..a.key.."\t"..a.last.."\t"..chart.."\t"..flags.."\n"
                if bytes+#line>config.saveBytes then
                    log("save history cap reached at "..bytes.." bytes")
                    return table.concat(records),raw
                end
                raw=raw+#line+(a.rawSize or #a.data)-#chart+flagSavings
                records[#records+1]=line
                bytes=bytes+#line
            end
        end
    end
    return table.concat(records),raw
end

local function export(data)
    local payload,raw=encode()
    local key=s.pendingHistory and s.pendingFormat or HISTORY
    data[key]=payload
    for _,other in ipairs({LEGACY,V2,HISTORY}) do
        if other~=key then data[other]="" end
    end
    data[SETTINGS]=settings()
    data[STYLE]=config.chartStyles[s.chartStyle]
    local names={}
    for name in pairs(s.hiddenPrograms) do names[#names+1]=name end
    table.sort(names)
    data[HIDDEN]=table.concat(names,"\n")
    local stats=raw and raw>0 and string.format(" (before packing %d, saving %.1f%%)",raw,100*(1-#payload/raw)) or ""
    log("saved "..#payload.." history bytes"..stats)
end
local function read(data,key)
    local v=data:get(key,"")
    return type(v)=="string" and v or ""
end
local function decode(data)
    local format,payload=HISTORY,read(data,HISTORY)
    if payload=="" then format,payload=V2,read(data,V2) end
    if payload=="" then format,payload=LEGACY,read(data,LEGACY) end
    if #payload>config.saveBytes then log("history too large: "..#payload.." bytes") payload="" end
    return {style=read(data,STYLE),hidden=read(data,HIDDEN),prefs=read(data,SETTINGS),payload=payload,format=format}
end
local function apply(save)
    defaults()
    applySettings(save.prefs)
    for i,name in ipairs(config.chartStyles) do
        if name==save.style then s.chartStyle=i end
    end
    for name in (save.hidden or ""):gmatch("[^\n]+") do s.hiddenPrograms[name]=true end
    s.waiting=nil
    log(save.payload=="" and "no saved history" or "history import "..#save.payload.." bytes ("..save.format..")")
    s.pendingFormat=save.format
    s.pendingHistory=save.payload~="" and save.payload or nil
end

local function indexHistory(scan)
    local ids={}
    for _,t in ipairs(scan.items) do
        local id=t.identity
        if id then
            if ids[id]~=nil then ids[id]=false else ids[id]=t end
        end
    end
    scan.ids,scan.cursor,scan.records,scan.seen=ids,1,0,{}
    scan.waiting,scan.retry,scan.unmatched,scan.restored={},{},0,0
    scan.future,scan.expired,scan.ambiguous=0,0,0
    for id,group in pairs(s.waiting or {}) do
        local t=ids[id]
        if group.last>s.slot-retention then
            if t then
                for _,a in ipairs(group.saved) do
                    scan.retry[#scan.retry+1]={target=t,series=a}
                end
            elseif t==nil then
                -- A false entry means duplicate identities. Never guess which owns it.
                scan.waiting[id]=group
            end
        end
    end
end

local function restore(scan,t,a)
    local key=a.key
    if a.last<=s.slot-history.lifetime(key) then return end
    local live=t.series[key]
    local samples=codec.unpackChart(a.data,false)
    if not samples then return end
    if not live and not history.makeRoom(t,s.slot) then return end
    if t.saved and not t.saved[key] and #t.saved>=config.saveSeries then return end
    local savedLast=a.last
    local start=a.last-#samples+1
    local first=math.max(start,s.slot-config.saveSlots+1)
    local values=live or {}
    for slot=first,a.last do
        local v=samples[slot-start+1]
        if v then
            local i=bridge.wrap(slot,config.KEEP)
            if t.tags[i]~=slot or not values[i] or v>values[i] then values[i]=v end
            t.tags[i]=slot
        end
    end
    if not live then t.names[#t.names+1]=key end
    values.revision=(values.revision or 0)+1
    t.series[key]=values
    t.lastSeen=t.lastSeen or {}
    t.lastSeen[key]=math.max(t.lastSeen[key] or 0,a.last*5)
    if first>start and first<=a.last then
        local tokens={}
        for i=first-start+1,#samples do
            tokens[#tokens+1]=samples[i] and codec.token(samples[i]) or " "
        end
        a.data=table.concat(tokens)
    end
    a.count=math.max(1,a.last-first+1)
    if first>a.last then a.data=codec.token(samples[#samples]) end
    local tail=a.data:match("~[^;]*;$")
    a.tail=tail and #tail or 1
    codec.reindex(a)
    t.saved=t.saved or {}
    local previous=t.saved[key]
    if previous then
        for i,record in ipairs(t.saved) do
            if record==previous then t.saved[i]=a break end
        end
    else t.saved[#t.saved+1]=a end
    t.saved[key]=a
    -- Inventory is visible during restore. Append only readings collected
    -- since the save, including a higher peak in its final slot.
    if live then
        for slot=math.max(a.last,s.slot-config.saveSlots+1),s.slot do
            local i=bridge.wrap(slot,config.KEEP)
            if t.tags[i]==slot and values[i] then history.remember(t,key,slot,values[i]) end
        end
    end
    local newer=t.coverage and t.coverage[key]
    if a.fleet then
        t.coverage=t.coverage or {}
        t.coverage[key]=a.fleet
        if newer then
            local week=config.horizons[#config.horizons][2]
            local p=newer.first
            -- For a discarded peak, only its saturation flag matters. A later
            -- candidate dominates it for every window that still contains it.
            local flags=codec.flagsFor(newer,week)
            for i=1,#flags do
                local slot=newer.last-#flags+i
                local peak=p<=newer.lastPeak and newer.peaks[bridge.wrap(p,week)]
                local mark=flags:sub(i,i)
                if slot>=savedLast and mark~="-" then
                    local v=peak and peak.slot==slot and peak.v or mark=="F" and 100 or 0
                    history.observe(t,key,slot,v)
                end
                if peak and peak.slot==slot then p=p+1 end
            end
        end
        a.fleet=nil
    end
    t.historyRevision=(t.historyRevision or 0)+1
    scan.restored=scan.restored+1
    s.dirty=true
    if s.mode=="metrics" and t==s.target then s.refresh=true end
end

local function readRecord(scan,line)
    local id,key,last,text=line:match("^([^\t]+)\t([^\t]+)\t(%d+)\t(.+)$")
    last=tonumber(last)
    if not last or #id>180 or id:find("%c") or not history.saveKey(key) then return end
    if last>s.slot then scan.future=scan.future+1 return end
    if last<=s.slot-history.lifetime(key) then scan.expired=scan.expired+1 return end
    local t=scan.ids[id]
    if t==false then scan.ambiguous=scan.ambiguous+1 return end
    local record=id.."\t"..key
    if scan.seen[record] then return end
    scan.seen[record]=true
    local data,flags=text:match("^([^\t]+)\t(.*)$")
    local a={key=key,last=last,data=data}
    if s.pendingFormat==LEGACY then
        local values=codec.unpackChart(text,true)
        if not values then return end
        local tokens,temp={},{}
        for i,v in ipairs(values) do
            tokens[i]=v and codec.token(v) or " "
            if v and history.fleetKey(key) then history.observe(temp,key,last-#values+i,v) end
        end
        a.data,a.fleet=table.concat(tokens),temp.coverage and temp.coverage[key]
    else
        if not data or #data>config.KEEP*27+1 then return end
        if s.pendingFormat==HISTORY then
            a.data=codec.expandChart(data)
            if not a.data or #a.data>config.KEEP*27 then return end
            -- Unmatched records may be saved repeatedly before replay. Keep
            -- their original packing so they still fit the same byte budget.
            if not t then a.packed,a.rawSize,a.data=data,#a.data,nil end
        end
        if history.fleetKey(key) then
            a.fleet=codec.unpackFleet(flags,last,s.pendingFormat==V2)
            if not a.fleet then return end
        elseif flags~="" then return end
    end
    if t then
        restore(scan,t,a)
        return
    end
    local group=scan.waiting[id]
    if not group then
        if scan.unmatched>=config.saveTargets then return end
        scan.unmatched=scan.unmatched+1
        group={identity=id,last=last,saved={}}
        scan.waiting[id]=group
    end
    if #group.saved<config.saveSeries and not group.saved[key] then
        group.saved[#group.saved+1]=a
        group.saved[key]=a
        group.last=math.max(group.last,last)
    end
end

local function restoreBatch()
    local scan=s.restore
    if not scan.records then
        indexHistory(scan)
        scan.retryCount=#scan.retry
    end
    for i=1,4 do
        local job=table.remove(scan.retry)
        if job then
            -- A save during replay still serializes the original waiting group.
            local a=job.series
            local fleet=a.fleet and codec.unpackFleet(codec.packFleet(a.fleet),a.last)
            local data=a.data or codec.expandChart(a.packed)
            restore(scan,job.target,{key=a.key,last=a.last,data=data,fleet=fleet})
        else
            local stop=s.pendingHistory and s.pendingHistory:find("\n",scan.cursor,true)
            if not stop or scan.records>=config.saveTargets*config.saveSeries then
                s.pendingHistory=nil
                -- A removed device can leave a week of unmatched history.
                -- Retry quickly during startup, then let manual scans bypass the delay.
                if not s.waiting or scan.retryCount>0 then
                    s.retryDelay=120
                else
                    s.retryDelay=math.min(3600,(s.retryDelay or 120)*2)
                end
                s.waiting=next(scan.waiting) and scan.waiting or nil
                local total=scan.records+scan.retryCount
                if total>0 then
                    log("history restored "..scan.restored.."/"..total.." series, "..scan.unmatched..
                        " unmatched IDs, "..scan.future.." future, "..scan.expired.." expired, "..
                        scan.ambiguous.." ambiguous, "..(s.tick-scan.started).." ticks")
                end
                s.restore=nil
                s.dirty=true
                return
            end
            if stop-scan.cursor<=maxRecordBytes then
                readRecord(scan,s.pendingHistory:sub(scan.cursor,stop-1))
            end
            scan.cursor=stop+1
            scan.records=scan.records+1
        end
    end
    if s.pendingHistory then
        scan.percent=math.floor(100*(scan.cursor-1)/#s.pendingHistory)
    elseif scan.retryCount>0 then
        scan.percent=math.floor(100*(1-#scan.retry/scan.retryCount))
    end
end

return {defaults=defaults,export=export,decode=decode,apply=apply,restoreBatch=restoreBatch}
