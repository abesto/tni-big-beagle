local s=require("lib.state")
local config=require("lib.config")
local SOFT=config.SOFT
local BW=config.BW
local bridge=require("lib.bridge")
local log=bridge.log
local get=bridge.get
local call=bridge.call
local count=bridge.count
local at=bridge.at
local keys=bridge.keys
local num=bridge.num
local fmt=bridge.fmt
local id=bridge.id
local history=require("lib.history")
local writer=history.writer
local queue=require("lib.queue")
local enqueue=queue.enqueue
local function scan()
    if s.restore then s.rescan=true return end
    if not s.scan then s.scan={pos=0,items={},byID={}} end
end
local function stamp(m) return string.format("D%d %02d:%02d",math.floor(m/1440),math.floor(m/60)%24,m%60) end
local function minute()
    local clock=get(s.world,"game_time_str")
    local h,m=tostring(clock):match("(%d+):(%d+)")
    local day=get(s.world,"n_days")
    if not h or not num(day) then return end
    local time=tonumber(h)*60+tonumber(m)
    -- Midnight can expose tomorrow with yesterday's clock or vice versa.
    -- Keep the last reading until both fields agree before advancing history.
    if s.minute and s.minute%1440>=23*60 then
        local previous=math.floor(s.minute/1440)
        if day==previous+1 and time>=23*60 then return s.minute end
        if day==previous and (time<60 or time>=1440) and not get(s.world,"loop_day") then
            return s.minute
        end
    end
    return day*1440+time
end

-- Borrow each inventory array at most once per callback. Do not queue wrappers.
local function devices(links)
    if links then
        if not s.linkList then s.linkList=get(get(s.world,"link_controller"),"links") end
        return s.linkList
    end
    if not s.deviceList then s.deviceList=call(ModApiV1,"get_devices") end
    return s.deviceList
end
local function resolve(t)
    local o=at(devices(t.link),t.index)
    if not o or not t.uid or id(o)~=t.uid then scan() return end
    return o,get(o,t.link and "controller" or "logic_controller")
end
-- UI actions run outside the worker. Resolve a fresh object without keeping
-- the game's array alive between callbacks or trusting a reused list index.
local function selected(t)
    if not t or not t.uid or s.byID[t.key]~=t then return end
    local list
    if t.link then
        list=get(get(call(ModApiV1,"get_game_world"),"link_controller"),"links")
    else
        list=call(ModApiV1,"get_devices")
    end
    local o=at(list,t.index)
    if o and id(o)==t.uid then return o end
end

local function linkType(o,cap)
    local outlet=get(o,"outlet_a") or get(o,"outlet_b")
    local kind=get(outlet,"link_type")
    local medium=kind==0 and "Copper" or kind==1 and "Fiber"
    if not medium then return "Tower Link" end
    local sizes=call(get(o,"link_controller"),"get_sizings_by_type",kind)
    for i=0,math.min(count(sizes),16)-1 do
        local size=at(sizes,i)
        if num(cap) and get(size,"link_installed_bw")==cap then
            local title=get(size,"title")
            if type(title)=="string" and title~="" then
                if title:lower():find(medium:lower(),1,true) then return title end
                return medium.." "..title
            end
        end
    end
    return medium
end

local conditions={[0]="Normal",[1]="General failure",[2]="Overvoltage damage"}
local function describe(t,o,c)
    if not o then return end
    local cap=get(t.link and o or c,"installed_nbw")
    if t.link then
        if t.maxTraversal~=cap or not t.medium then t.medium=linkType(o,cap) end
        t.setup=get(o,"setup_cost")
        t.daily=get(o,"daily_cost")
        t.active=get(o,"active")
    else
        t.floor=get(o,"current_floor_num")
        t.warranty=get(o,"warranty_period_remaining")
        t.condition=conditions[get(o,"condition")]
        t.registered=get(o,"asset_registration_day")
        t.hardware=get(c,"hardware_address")
    end
    t.maxTraversal,t.infoSlot=cap,s.slot
end

local function inspect(t)
    local o=selected(t)
    describe(t,o,not t.link and get(o,"logic_controller"))
end

local function copyAddress(t)
    local device=selected(t)
    if not device or t.link then return false end
    local clipboard=get(call(ModApiV1,"get_base_ui"),"clipboard")
    local register=get(clipboard,"register_item")
    if not register then log("game clipboard unavailable") return false end
    local ok,result=pcall(register,device,0)
    if not ok then log("clipboard registration failed: "..tostring(result)) end
    return ok and result~=false
end

local function identify(t,o,c,name)
    name=name or get(o,t.link and "link_descript" or "product_name")
    if type(name)~="string" or name=="" then return end
    -- Only reuse the last address for the same Godot instance and model.
    if t.model~=name then t.model,t.identity=name,nil end
    local ident=t.link and name or get(c,"hardware_address")
    if type(ident)~="string" or ident=="" then return end
    local key=(t.link and "L" or "D")..#ident..":"..ident..name
    t.identity=history.saveKey(key) and key or nil
end

local hardwareKinds={[1]="Switches",[2]="Routers",[4]="Firewalls",[7]="Servers"}
local function inventory()
    local scan=s.scan
    local list=devices(scan.links)
    -- A failed bridge read is not an empty inventory. Retry the batch
    -- without evicting live targets or their history.
    local n=bridge.size(list)
    if not num(n) then
        if not scan.links or list then return end
        -- The link controller is optional. Allow a brief interruption
        -- without blocking all future device scans if it disappears.
        scan.missingLinks=(scan.missingLinks or 0)+1
        if s.linkListExpected and scan.missingLinks<=3 then return end
        n=0
    end
    if scan.links then s.linkListExpected=list~=nil end
    for i=scan.pos,math.min(n-1,scan.pos+config.scanBatch-1) do
        local o=at(list,i)
        local c=get(o,scan.links and "controller" or "logic_controller")
        local cls=get(o,"device_hardware_class")
        local cap=get(c,"installed_nbw")
        local eligible=o and (scan.links or (c and (cls==2 or cls==7 or (num(cap) and cap>0))))
        -- A list index cannot identify a device after removals or reordering.
        local uid=eligible and id(o)
        if uid then
            local name=get(o,scan.links and "link_descript" or "product_name")
            local addr=scan.links and "" or tostring(get(c,"nw_or_hw_addr") or "")
            local key=(scan.links and "L" or "D")..tostring(uid)
            local t=s.byID[key]
            if not t then
                t={names={},series={},prev={},tags={},key=key,uid=uid,
                   link=scan.links,now={},n=0}
            end
            t.index=i
            identify(t,o,c,name)
            t.kind=scan.links and "Links" or hardwareKinds[cls] or "Other"
            t.address=addr~="" and addr or ("#"..(i+1))
            t.short=addr~="" and (addr.."  "..tostring(name or "")) or (tostring(name or "Link").." #"..(i+1))
            t.title=(scan.links and "Link " or "")..tostring(name or "?").." "..addr.." #"..(i+1)
            if scan.links and type(name)=="string" and name~="" then
                t.short=name
                t.title="Link "..name
                t.address=name
            end
            if not scan.byID[key] then
                scan.items[#scan.items+1]=t
                scan.byID[key]=t
            end
        end
        scan.pos=i+1
    end
    if scan.pos<n then return end
    if not scan.links then scan.links,scan.pos=true,0 return end
    -- The game can expose an empty world before loading its devices. Leave
    -- the original payload untouched until identities can actually match.
    if #scan.items>0 and (s.pendingHistory or s.waiting) then
        s.restore={items=scan.items,started=s.tick}
    end
    -- Spread servers across batches since each one needs a separate program read.
    local servers,others={},{}
    for _,t in ipairs(scan.items) do
        local list=t.kind=="Servers" and servers or others
        list[#list+1]=t
    end
    local order={}
    for i,t in ipairs(servers) do order[1+math.floor((i-1)*#scan.items/#servers)]=t end
    local j=1
    for i=1,#scan.items do
        if not order[i] then order[i],j=others[j],j+1 end
    end
    s.order,s.fast,s.sweepSlot=order,false,nil
    s.inventoryVersion=(s.inventoryVersion or 0)+1
    s.lastScanTick=s.tick
    s.targets,s.byID,s.scan,s.pos=scan.items,scan.byID,nil,0
    if s.pin and s.byID[s.pin.key]~=s.pin then s.pin=nil end
    s.refresh,s.dirty=true,true
    log("inventory "..#s.targets.." targets")
end
local function discover(d)
    if s.byID[d.host.key]~=d.host then return end
    local _,c=resolve(d.host)
    if not c then return end
    local obj=c
    if d.index then
        obj=at(get(c,"running_programs"),d.index)
        if not obj or get(obj,"release_name")~=d.kind then return end
    end
    local props=call(obj,"get_property_list")
    local n=math.min(count(props),320)
    for i=d.pos,math.min(n-1,d.pos+31) do
        local k=at(at(props,i),"name")
        if type(k)=="string" and (k:find("load") or k:find("usage") or
            k:find("last_tick") or k:find("utiliz") or k:find("processed")) then
            if num(get(obj,k)) then d.names[#d.names+1]=k end
        end
    end
    d.pos=d.pos+32
    if d.pos<n then enqueue("inspect:"..d.kind,"inspect",d) return end
    s.fields[d.kind]=d.names
    log(d.kind.." counters "..table.concat(d.names,","))
end
local function network(t,slot,o,c)
    if not o then o,c=resolve(t) end
    if not o then return end
    if not t.identity then identify(t,o,c) end
    local row={}
    local put=writer(t,slot,row,s.minute)
    local used=get(c,"nbw_used_last_tick")
    local cap=t.link and get(o,"installed_nbw") or get(c,"installed_nbw")
    if num(used) and num(cap) and cap>0 then put(BW,100*used/cap,used,cap) end
    put("Traversals / tick",used)
    put("Capacity / tick",cap)
    put("Wasted / tick",get(c,"nbw_wasted_last_tick"))
    t.n,t.network,t.slot=t.n+1,row,slot
    if t==s.target or t==s.pin or s.mode=="fleet" then s.dirty=true end
end

local function forgetPort(row,port)
    row[port.name.." tx / min"]=nil
    row[port.name.." rx / min"]=nil
end

local function samplePorts(t,c,slot,budget)
    local row=t.rates or {}
    local put=writer(t,slot,row,s.minute)
    local ports=get(c,"network_ports")
    local ids=keys(ports)
    local totalPorts=count(ids)
    local portCount=math.min(config.maxPorts,totalPorts)
    -- A busy device can take several passes to revisit a port.
    for i=portCount+1,config.maxPorts do
        if t.prev[i] then
            forgetPort(row,t.prev[i])
            t.prev[i]=nil
        end
    end
    for j=0,portCount-1 do
        if s.reads>=budget-6 then
            t.portStart=((t.portStart or 0)+j)%portCount
            if budget==SOFT then t.capped=true end
            break
        end
        local i=((t.portStart or 0)+j)%portCount
        local k=at(ids,i)
        local p=at(ports,k)
        local since=get(p,"up_timestamp")
        local up=get(p,"is_up")
        local previous=t.prev[i+1]
        local current={name=tostring(k),stamp=since,minute=s.minute}
        if previous and (previous.name~=current.name or previous.stamp~=since) then
            forgetPort(row,previous)
            previous=nil
        end
        t.prev[i+1]=current
        for _,dir in ipairs({"tx","rx"}) do
            local name=current.name.." "..dir.." / min"
            local prior=row[name]
            row[name]=nil
            local v=get(p,"total_"..dir.."_since_up")
            if num(v) and up~=false then
                local old=previous and previous[dir]
                if old and v>=old then
                    local elapsed=s.minute-previous.minute
                    if elapsed>0 then
                        put(name,(v-old)/elapsed)
                    else
                        -- Keep the first counter in this minute as the next baseline.
                        v=old
                        row[name]=prior
                    end
                end
                current[dir]=v
            end
        end
    end
    t.rates,t.portSlot=row,slot
    t.capped=t.capped or totalPorts>config.maxPorts
end

local function reserves(t,c,put)
    local stack=get(c,"use_stack")
    local tags=keys(stack)
    local tagCount=count(tags)
    for i=0,math.min(config.maxTags,tagCount)-1 do
        local tag=at(tags,i)
        put("USE "..tostring(tag),at(stack,tag))
    end
    t.capped=t.capped or tagCount>config.maxTags
end

local function sample(t,slot)
    local o,c=resolve(t)
    if not o then return end
    if t==s.target and t.infoSlot~=slot then describe(t,o,c) end
    -- A pending detail job blocks the sweep, even if the slot changes in the queue.
    if t.slot~=slot then network(t,slot,o,c) end
    local row={}
    local put=writer(t,slot,row,s.minute)
    -- Prioritize producer readings when a full fleet barely fits in one slot.
    local programsOnly=s.fast and t.kind=="Servers" and t~=s.target and t~=s.pin
        and t.fullSlot and slot-t.fullSlot<4
    local function extra(o,prefix,kind,index)
        if not o then return end
        if not s.fields[kind] and not s.pending["inspect:"..kind] then
            enqueue("inspect:"..kind,"inspect",{host=t,index=index,kind=kind,pos=0,names={}})
        end
        for _,k in ipairs(s.fields[kind] or {}) do
            if s.reads>=SOFT-12 then break end
            if programsOnly then
                if k=="produced_last_tick" or k=="process_load" then put(prefix..k,get(o,k)) end
            elseif k~="cpu_load" and k~="nbw_used_last_tick" and k~="nbw_wasted_last_tick"
                and k~="current_load" then put(prefix..k,get(o,k)) end
        end
    end
    if not programsOnly then
        if t.link then
            put("Link average ratio",get(o,"average_load_ratio"))
            put("Link peak ratio",get(o,"peak_load_ratio"))
            put("Link day high",get(o,"highest_nbw_for_day"))
            put("Link average / tick",get(o,"average_bw_per_tick"))
        end
        put("Device current_load",get(c,"current_load"))
        local cpu,total=get(c,"cpu_load"),get(c,"total_cpu_capacity")
        put("Device cpu_load",cpu)
        put("Device total_cpu_capacity",total)
        if num(cpu) and num(total) and total>0 then put("CPU allocation %",100*cpu/total,cpu,total) end
        local mem,ram=get(c,"used_memory"),get(c,"total_mem_capacity")
        put("Memory used",mem)
        put("Memory capacity",ram)
        if num(mem) and num(ram) and ram>0 then put("Memory %",100*mem/ram,mem,ram) end
        extra(c,"Device ","controller")
    end
    local prgs=get(c,"running_programs")
    local programCount=count(prgs)
    if prgs then put("Running programs",programCount) end
    local programs=t.programs or {}
    local seen={}
    local length=math.min(config.maxPrograms,programCount)
    local changed=#programs~=length
    for i=0,length-1 do
        local p=at(prgs,i)
        local release=tostring(get(p,"release_name") or "Program")
        seen[release]=(seen[release] or 0)+1
        local prefix=release.." ["..seen[release].."] "
        local cpu
        if not programsOnly then
            cpu=get(p,"cpu_load")
            put(prefix.."cpu_load",cpu)
        end
        extra(p,prefix,release,i)
        local outKey=prefix.."produced_last_tick"
        local utilKey=prefix.."output %"
        local output=row[outKey]
        local prog=programs[i+1]
        if not prog or prog.outKey~=outKey or prog.address~=t.address then
            local name=release..(seen[release]>1 and (" #"..seen[release]) or "")
            prog={release=release,name=name,host=t,address=t.address,kind=t.kind,short=name.."  "..t.address,
                title=name.." on "..t.title,outKey=outKey,utilKey=utilKey,loadKey=prefix.."process_load"}
            if t.kind=="Servers" then
                -- Install size already includes both code and data.
                prog.reserved=(cpu or get(p,"cpu_load") or 0)+(get(p,"gpu_load") or 0)
                    +(get(p,"stack_size") or 0)+(get(p,"install_size") or 0)
                prog.index=i
            end
            programs[i+1]=prog
            changed=true
        end
        if num(row[prog.loadKey]) and not prog.hasLoad then
            prog.hasLoad=true
            changed=true
        end
        if num(output) then
            local rate=get(p,"produce_factor")
            local traffic=get(p,"require_user_traffic")
            local fixed=not traffic and num(rate) and rate>0 and rate or nil
            if prog.rate~=fixed then changed=true end
            prog.rate=fixed
            if prog.rate then put(utilKey,100*output/prog.rate,output,prog.rate) end
            if not prog.hasOutput then
                prog.hasOutput=true
                changed=true
            end
        end
    end
    if changed then
        t.rankedPrograms=nil
        if s.programs then s.refresh=true end
    end
    for i=#programs,length+1,-1 do programs[i]=nil end
    t.programs=programs
    t.capped=t.capped or programCount>config.maxPrograms
    if not programsOnly then
        reserves(t,c,put)
        samplePorts(t,c,slot,SOFT)
        t.fullSlot=slot
    end
    t.now,t.detailSlot=row,slot
    if t==s.target or t==s.pin or s.programs then s.dirty=true end
end

-- Probe timers in small batches. A timer wrapping schedules one fresh read.
-- At high speed a sweep can miss ticks. Never backfill missed observations.
local function sweep()
    local n=#s.targets
    if n==0 then return end
    if s.sweepSlot~=s.slot then
        s.fast=s.sweepSlot and (s.slot>s.sweepSlot+1 or s.workTick-s.slotStart<n) or false
        s.sweepSlot,s.slotStart=s.slot,s.workTick
    end
    for i=1,math.min(n,config.sweepBatch) do
        s.pos=s.pos%n+1
        local t=s.order[s.pos]
        local foreground=t==s.target or t==s.pin
        if not s.deviceJobs[t.key] and (not s.fast or foreground or t.slot~=s.slot) then
            local o,c=resolve(t)
            if not o then return end
            local left
            if not s.fast or foreground then left=get(get(c,"tick_timer"),"time_left") end
            if t.slot~=s.slot or (num(left) and t.left and left>t.left+0.00001) then
                network(t,s.slot,o,c)
                if foreground or t.kind=="Servers" then enqueue("detail:"..t.key,"detail",t) end
            end
            t.left=num(left) and left or nil
        end
    end
    -- Update ports on idle passes. Under sustained load allow a small
    -- rotating batch even if the fleet takes longer than one slot.
    local idle=s.reads<20
    if s.fast and #s.jobs==0 and s.reads<SOFT-24 and (idle or s.workTick>=s.nextPorts) then
        s.nextPorts=s.workTick+4
        for _=1,math.min(n,config.sweepBatch) do
            s.portCursor=s.portCursor%n+1
            local t=s.targets[s.portCursor]
            if not t.link and t.portSlot~=s.slot and t.slot and not s.deviceJobs[t.key] then
                local _,c=resolve(t)
                if c then samplePorts(t,c,s.slot,idle and 60 or s.reads+17) end
                if not idle or s.reads>=40 then break end
            end
        end
    end
    -- Admit background details in rotation. Enqueuing the entire fleet every
    -- slot costs more than the worker can drain at high simulation speeds.
    if #s.jobs>=4 or (s.fast and s.workTick<s.backgroundAt) then return end
    for i=1,math.min(n,config.sweepBatch) do
        s.cursor=s.cursor%n+1
        local t=s.targets[s.cursor]
        if t.slot and t.detailSlot~=s.slot and t.kind~="Servers" and not s.deviceJobs[t.key] then
            enqueue("detail:"..t.key,"detail",t)
            s.backgroundAt=s.workTick+(s.fast and 8 or 4)
            break
        end
    end
end
local function detail(t)
    if s.byID[t.key]~=t then return end
    sample(t,s.slot)
    if t==s.targets[1] and (t.n==1 or t.n==12 or t.n==96) then
        log(t.title.." sample "..t.n.." at "..stamp(s.minute).." timer="..fmt(t.left)..
            " used="..fmt(t.network["Traversals / tick"]).." series="..#t.names)
    end
end

return {
    inspect=inspect,
    copyAddress=copyAddress,
    stamp=stamp,
    minute=minute,
    scan=scan,
    inventory=inventory,
    sweep=sweep,
    detail=detail,
    discover=discover,
    network=network,
    sample=sample,
}
