local s=require("lib.state")
local config=require("lib.config")
local bridge=require("lib.bridge")
local history=require("lib.history")
local log=bridge.log
local SETTINGS="bb_settings_v1"
local HISTORY="bb_history_v1"
local filters={All=true,Network=true,Routers=true,Switches=true,Servers=true,Links=true}
local rows={[0]=true,[8]=true,[16]=true,[24]=true,[36]=true}

local function defaults()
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

-- Only compact strings cross the save dictionary boundary. Empty fields
-- preserve gaps. The last slot number anchors each series in simulation time.
local function encode()
    if s.pendingHistory then return s.pendingHistory end
    if not s.slot then return "" end
    local ids,records={},{}
    local bytes=0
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
        if (ids[id] or 0)<2 and t.last>s.slot-config.saveSlots then eligible[#eligible+1]=t end
    end
    -- Round-robin by series so a single busy host cannot fill the budget.
    for rank=1,config.saveSeries do
        for _,t in ipairs(eligible) do
            local a=t.saved[rank]
            if a and a.last>s.slot-config.saveSlots then
                local line=t.identity.."\t"..a.key.."\t"..a.last.."\t"..table.concat(a.values,",").."\n"
                if bytes+#line>config.saveBytes then
                    log("save history cap reached at "..bytes.." bytes")
                    return table.concat(records)
                end
                records[#records+1]=line
                bytes=bytes+#line
            end
        end
    end
    return table.concat(records)
end

local function export(data)
    local payload=encode()
    data[SETTINGS]=settings()
    data[HISTORY]=payload
    log("saved "..#payload.." history bytes")
end
local function read(data,key)
    local v=data:get(key,"")
    return type(v)=="string" and v or ""
end
local function decode(data)
    local payload=read(data,HISTORY)
    if #payload>config.saveBytes then payload="" end
    return {prefs=read(data,SETTINGS),payload=payload}
end
local function apply(save)
    defaults()
    applySettings(save.prefs)
    s.waiting=nil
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
    scan.ids,scan.cursor,scan.records=ids,1,0
    scan.waiting,scan.retry={},{}
    for id,group in pairs(s.waiting or {}) do
        local t=ids[id]
        if group.last>s.slot-config.saveSlots then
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

local function restore(t,a)
    local k=a.key
    if a.last<=s.slot-config.saveSlots then return end
    local start=a.last-#a.values+1
    local finish=a.last
    local live=t.series[k]
    if live then
        -- A device may have reported live samples before its address appeared.
        -- Rebuild this series in time order so rolling peaks include both sources.
        if t.coverage then t.coverage[k]=nil end
        finish=s.slot
    end
    local scratch={}
    for slot=math.max(start,s.slot-config.saveSlots+1),finish do
        local v=tonumber(a.values[slot-start+1])
        local i=bridge.wrap(slot,config.KEEP)
        if live and t.tags[i]==slot and live[i] then
            v=math.max(v or live[i],live[i])
            live[i]=nil
        end
        if v then history.writer(t,slot,scratch)(k,v) end
    end
end

local function readRecord(scan,line)
    local id,key,last,text=line:match("^([^\t]+)\t([^\t]+)\t(%d+)\t([^\t]+)$")
    last=tonumber(last)
    if not last or last>s.slot or last<=s.slot-config.saveSlots or #id>180 or
        #text>config.saveSlots*26 or not history.saveKey(key) then return end
    local t=scan.ids[id]
    if t==false or (t and t.series[key]) then return end
    local values={}
    for token in (text..","):gmatch("([^,]*),") do
        if #values>=config.saveSlots then return end
        if token~="" and not bridge.num(tonumber(token)) then return end
        values[#values+1]=token
    end
    local a={key=key,last=last,values=values}
    if t then
        if not t.saved or #t.saved<config.saveSeries then restore(t,a) end
        return
    end
    local group=scan.waiting[id]
    if not group then
        group={identity=id,last=last,saved={}}
        scan.waiting[id]=group
    end
    if #group.saved<config.saveSeries then
        group.saved[#group.saved+1]=a
        group.last=math.max(group.last,last)
    end
end

local function restoring(scan)
    if not s.pendingHistory and not s.waiting then return false end
    if not scan.records then indexHistory(scan) end
    -- Keep the original save available until this scan commits.
    for i=1,2 do
        local job=table.remove(scan.retry)
        if job then
            restore(job.target,job.series)
        else
            local stop=s.pendingHistory and s.pendingHistory:find("\n",scan.cursor,true)
            if not stop or scan.records>=config.saveTargets*config.saveSeries then
                s.pendingHistory=nil
                s.waiting=next(scan.waiting) and scan.waiting or nil
                return false
            end
            if stop-scan.cursor<=config.saveSlots*26+320 then
                readRecord(scan,s.pendingHistory:sub(scan.cursor,stop-1))
            end
            scan.cursor=stop+1
            scan.records=scan.records+1
        end
    end
    return true
end

return {defaults=defaults,export=export,decode=decode,apply=apply,restoring=restoring}
