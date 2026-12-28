local s=require("lib.state")
local ui=s.ui
local config=require("lib.config")
local MAX_ROWS=config.MAX_ROWS
local W=config.W
local BW=config.BW
local horizons=config.horizons
local bridge=require("lib.bridge")
local log=bridge.log

local try=bridge.try
local get=bridge.get
local call=bridge.call
local count=bridge.count
local at=bridge.at
local num=bridge.num
local fmt=bridge.fmt
local wrap=bridge.wrap
local id=bridge.id
local bind=bridge.bind
local history=require("lib.history")
local chart=history.chart
local recent=history.recent
local value=history.value
local sampling=require("lib.sampling")
local scan=sampling.scan
local function portName(key)
    return key:match("^(.-) [rt]x / min$")
end
local function availableMetric(t,key)
    if t.series[key] then return key end
    -- A port card includes both directions even if only one has been read.
    local port=portName(key)
    if port then
        local other=port..(key:match(" rx / min$") and " tx / min" or " rx / min")
        if t.series[other] then return other end
    end
    return t.series[BW] and BW or t.names[1] or BW
end
local function choose(t)
    if not t or s.byID[t.key]~=t then return end
    if s.target~=t then ui.chartKey=nil end
    sampling.inspect(t)
    ui.copyUntil=nil
    s.target=t
    s.mode="chart"
    s.dirty=true
end
local stamp=sampling.stamp
local TR,CAP,CPU,MEM="Traversals / tick","Capacity / tick","CPU allocation %","Memory %"
local PEAK="Peak"
-- Column order is part of the v1 save format.
local columns={
    {key="Device", label="Name", width=0, minWidth=0,
     program="Program / host", programKey="Device",
     programTip="One running program on one host. Click for history.\nSearch by program, model or address."},
    {key=TR, label="Used/max", width=82, minWidth=315,
     program="Out/tick", programKey="output",
     programTip="Units produced last tick / nominal units per tick.\nA dash means no fixed rate is known."},
    {key=BW, label="Net", width=54, minWidth=0,
     program="Util", programKey="util",
     programTip="Last-tick output / nominal production x 100.\nA full reserve or missing input can lower output.\nThis is not CPU load or request demand."},
    {key=PEAK, label="Peak", width=53, minWidth=375,
     program="Peak", programKey="Peak",
     programTip="Highest output utilization observed across\nthe selected range."},
    {key="Full", label="Full", width=78, minWidth=430,
     program="Full", programKey="Full",
     programTip="Slots reaching nominal output / observed slots\nin the selected window. A single spike counts once."},
    {key="Wasted / tick", label="Waste", width=68, minWidth=505,
     program="Net", programKey="network",
     programTip="Host bandwidth used / installed capacity x 100."}
}
local function ratio(t,a,b)
    return fmt(value(t,a)).." / "..fmt(value(t,b))
end
local function percent(v)
    if not num(v) then return "--" end
    if v>99 and v<100 then return ">99%" end
    if v>0 and v<1 then return "<1%" end
    return string.format("%.0f%%",v)
end
local function context(t,key)
    for _,p in ipairs(t.programs or {}) do
        if key==p.utilKey or key==p.outKey then
            return fmt(value(t,p.outKey)).." / "..fmt(p.rate).." output per tick   |   "..percent(value(t,p.utilKey)).." of nominal"
        end
    end
    if key==BW or key==TR or key==CAP or key=="Wasted / tick" or key:find("^Link ") then
        return ratio(t,TR,CAP).." traversals/tick   |   "..percent(value(t,BW)).." used"
    elseif key==CPU or key:find("cpu_load") or key:find("total_cpu") then
        return "Host CPU allocated   "..ratio(t,"Device cpu_load","Device total_cpu_capacity")
    elseif key==MEM then
        return "Memory used   "..ratio(t,"Memory used","Memory capacity")
    elseif key:find("produced_last_tick") then return "Output last tick   |   "..fmt(value(t,"Running programs")).." running programs"
    elseif key:find("^USE ") then return "Available units in the device reserve"
    elseif key:find("/ min") then return "Average per in-game minute since the last port read"
    elseif key:find("current_load") then return "Raw controller reading   |   Meaning unconfirmed"
    elseif key:find("power_load") then return "Device power load (W)"
    elseif key:find("Memory ") then return ratio(t,"Memory used","Memory capacity").." memory units"
    else return t.kind.."   |   "..fmt(value(t,"Running programs")).." running programs" end
end
local function stale(t,key)
    return t.lastSeen and t.lastSeen[key] and value(t,key)==nil
end
local function freshness(t,key)
    local at=t.lastSeen and t.lastSeen[key]
    if not at then return "No observation" end
    return (stale(t,key) and "Stale. Last reading " or "Read ")..stamp(at)
end
local function metricValue(t,key)
    if stale(t,key) then return "old" end
    if key==TR then return ratio(t,TR,CAP) end
    if key=="Device cpu_load" then return ratio(t,key,"Device total_cpu_capacity") end
    if key=="Memory used" then return ratio(t,key,"Memory capacity") end
    local v=value(t,key)
    if key:find("%%") then return percent(v) end
    return fmt(v)
end
local function dim(o,k)
    local v=get(get(o,"size"),k)
    if num(v) and v>0 then return v end
end
local function layout()
    local w=dim(ui.panel,"x") or 400
    local h=dim(ui.tableScroll,"y") or math.max(80,(dim(ui.panel,"y") or 500)-220)
    local row=dim(ui.rows[1].line,"y") or 28
    local gap=call(ui.tableBox,"get_theme_constant","separation") or 4
    local fit=math.max(1,math.min(MAX_ROWS,math.floor((h+gap)/(row+gap))))
    local lines=s.manual or fit
    if s.pageSize~=lines then
        s.page=math.floor((s.page-1)*s.pageSize/lines)+1
        s.pageSize,s.refresh,s.dirty=lines,true,true
    end
    local width=dim(ui.tableScroll,"x") or w-20
    local signature=math.floor(width).."/"..lines
    if ui.signature~=signature then
        ui.signature=signature
        ui.mask={}
        for i,col in ipairs(columns) do ui.mask[i]=width>=col.minWidth end
        ui.statusButton.visible=true
        ui.reorder.visible=w>=360
        ui.compact=w<350
        s.dirty=true
    end
    if not ui.mask[s.sort] then
        s.sort,s.desc,s.refresh,s.dirty=3,true,true,true
    end
end
local tips={
    [BW]="Share of traversal capacity used last tick.\nUsed / installed capacity x 100.\n25 of 28 traversals is 89.3%.\nAmber from 90%, coral at capacity.",
    [TR]="Traversal units used last device tick / capacity.\nThese are game traffic units, not bytes per second.",
    [CAP]="Installed traversal capacity per device tick.\nA Tower Link uses its own installed capacity.",
    ["Wasted / tick"]="Traversal units the game flags as wasted last tick.\nIrrelevant traffic reaching other devices can waste\nbandwidth. Exact counter rules are unconfirmed.\nThis does not measure spare capacity.",
    [CPU]="CPU assigned to programs / host CPU capacity.\nThis allocation can stay fixed as traffic changes.",
    [MEM]="Used memory / total memory x 100.\nProgram allocations can remain constant.",
    ["Memory used"]="Memory occupied on this device / total capacity.",
    ["Memory capacity"]="Total memory available to this device.",
    ["Device total_cpu_capacity"]="Total CPU units available on the host.",
    ["Device power_load"]="Power load reported by the device in watts.",
    ["Device current_load"]="Raw current_load field. It has matched power\nload on tested routers. Its meaning is unconfirmed.",
    ["Running programs"]="Number of entries in the running program list.",
    ["Link day high"]="Highest reported traversal count for this game day.",
    ["Link average / tick"]="Game-reported average traversals per tick.",
    ["Link average ratio"]="Game-reported average link load ratio, shown raw.",
    ["Link peak ratio"]="Game-reported peak link load ratio, shown raw.",
    [PEAK]="Highest observed bandwidth percentage in the\nselected range.",
    Full="Five-minute slots reaching 100% / observed slots\nin the selected window. A brief spike counts once.\nThis is not time spent at capacity.",
    Device="Click a device to open its dashboard.\nHover over its name for the complete identifier."
}
local function tip(key)
    if tips[key] then return tips[key] end
    if key:find("output %%") then return columns[3].programTip end
    if key:find("^USE ") then return "Units currently held in this device's reserve.\nThis is a stock, not a production rate." end
    if key:find("produced_last_tick") then return "Units this program produced last tick.\nConsumed or served requests may differ." end
    if key:find("/ sample") then return "Legacy counter change over a variable sampling interval." end
    if key:find("/ min") then
        return (key:find(" tx ") and "Transmitted" or "Received").." per in-game minute since the last port read.\nA counter reset leaves a gap."
    end
    if key:find(" process_load$") then return "Raw game counter for program load. Units are game-defined." end
    if key:find("cpu_load") then return "CPU units assigned to the program or host.\nThis does not measure traffic or request rate." end
    if key:find("gpu_load") then return "Reported GPU load in game units.\nThe value may reflect a fixed allocation." end
    return "Raw game counter: "..key.."\nUnits and interpretation have not been verified."
end
local statsTip="Now = latest reading. Peak = highest observed value.\nAvg and P95 use five-minute maxima. P95 is the\nvalue at or below which 95% of these maxima fall.\nGaps are missing data. A baseline mark means zero."
local function hint(o,text)
    if ui.hints[o]~=text then
        o.tooltip_text=text
        o.mouse_filter=1
        ui.hints[o]=text
    end
end
-- The sorted first member ranks each host. Pack whole hosts onto a page.
-- A group larger than the page setting gets a scrollable page of its own.
local function hostPages(list,limit)
    local groups,byHost={},{}
    for _,program in ipairs(list) do
        local host=program.host
        if not byHost[host] then
            byHost[host]={}
            groups[#groups+1]=byHost[host]
        end
        local g=byHost[host]
        g[#g+1]=program
    end
    local page={}
    local pages={page}
    for _,g in ipairs(groups) do
        if #page>0 and #page+1+#g>limit then
            page={}
            pages[#pages+1]=page
        end
        local host=g[1].host
        page[#page+1]={heading=true,host=host,title=host.title,short=host.short,count=#g}
        for _,program in ipairs(g) do page[#page+1]=program end
    end
    return pages,#groups
end
local function programNames()
    local names,seen={},{}
    local function add(name)
        if not seen[name] then
            seen[name]=true
            names[#names+1]=name
        end
    end
    for name in pairs(s.hiddenPrograms) do add(name) end
    for _,host in ipairs(s.targets) do
        for _,p in ipairs(host.programs or {}) do add(p.release) end
    end
    table.sort(names)
    return names
end
local function rebuild()
    local list={}
    local picker=s.mode=="visibility"
    local metrics=s.mode=="metrics"
    local query=(ui.search.text or ""):lower()
    local source=metrics and (s.target and s.target.names or {}) or s.targets
    if picker then
        source=programNames()
    elseif s.programs and not metrics then
        s.loadColumn=false
        source={}
        for _,host in ipairs(s.targets) do
            for _,p in ipairs(host.programs or {}) do
                if not s.hiddenPrograms[p.release] and (p.hasLoad or p.hasOutput or s.includeAll) then
                    source[#source+1]=p
                end
            end
        end
    end
    local simple=picker or metrics
    s.total=#source
    for _,item in ipairs(source) do
        local title=simple and item or item.title
        local match=simple or s.filter=="All" or item.kind==s.filter
            or (s.filter=="Network" and item.kind~="Servers")
        if match and title:lower():find(query,1,true) then
            list[#list+1]=item
            if not simple and s.programs and item.hasLoad then s.loadColumn=true end
        end
    end
    if not simple then
        local col=columns[s.sort]
        local k=s.programs and col.programKey or col.key
        local rank={}
        for _,item in ipairs(list) do
            local host=item.host or item
            if k=="Device" then rank[item]=item.title
            elseif k==PEAK or k=="Full" then
                local peak,full=recent(host,item.utilKey)
                if k==PEAK then rank[item]=peak else rank[item]=full end
            elseif k=="output" then rank[item]=value(host,s.loadColumn and item.loadKey or item.outKey)
            elseif k=="util" then rank[item]=value(host,item.utilKey)
            elseif k=="network" then rank[item]=value(host,BW)
            else rank[item]=value(item,k) end
        end
        table.sort(list,function(a,b)
            local x,y=rank[a],rank[b]
            if x==y then return a.title<b.title end
            if x==nil then return false end
            if y==nil then return true end
            if s.desc then return x>y end
            return x<y
        end)
    end
    s.list=list
    s.groups=nil
    if s.programs and not simple and s.grouped then
        s.groups,s.hostCount=hostPages(list,s.pageSize)
    end
    s.pages=s.groups and #s.groups or math.max(1,math.ceil(#list/s.pageSize))
    s.page=math.min(s.pages,s.page)
    s.refresh=false
end
local function browse(mode)
    ui.tableScroll.scroll_vertical=0
    s.mode,s.page,s.refresh=mode,1,true
    s.query=""
    ui.search.text=""
    ui.search.placeholder_text=mode=="visibility" and "Find a program" or mode=="metrics" and "Find a metric or program" or s.programs and "Program, model or @address" or "Find model or @address"
end
local function backToFleet()
    local saved=s.origin
    browse("fleet")
    if saved then
        s.page,s.query=saved.page,saved.query
        ui.search.text=s.query
        ui.restoreScroll=saved.scroll
    end
    s.origin=nil
    s.target=nil
end
local function switchFleet(programs)
    if s.programs==programs then
        s.filter=programs and "Servers" or "Network"
        browse("fleet")
        return
    end
    s.views[s.programs and 2 or 1]={filter=s.filter,sort=s.sort,desc=s.desc}
    s.programs=programs
    local state=s.views[programs and 2 or 1]
    s.filter,s.sort,s.desc=state.filter,state.sort,state.desc
    browse("fleet")
end
local function sampleTime(i)
    if ui.timeSlot~=s.slot or ui.timeBin~=s.bin then
        ui.times,ui.timeSlot,ui.timeBin={},s.slot,s.bin
    end
    if not ui.times[i] or i==W then
        local minute=(s.slot-(W-i)*s.bin)*5
        ui.times[i]=stamp(minute-(s.bin-1)*5).." - "..stamp(math.min(s.minute,minute+4))
    end
    return ui.times[i]
end
-- Live readings can change without raising a five-minute peak. Cache just
-- the visible plots, including the pinned comparison.
local function plotData(plot,t,key)
    local series=t.series[key]
    local revision=series and series.revision
    if plot.series~=series or plot.revision~=revision or plot.slot~=s.slot or plot.bin~=s.bin or plot.key~=key then
        plot.data=chart(t,key)
        plot.series,plot.revision=series,revision
    end
    return plot.data
end
-- Each sample owns the segment from its predecessor. At a gap, start
-- with a dot instead of drawing through the unobserved interval.
local function segment(plot,i,v,previous,scale)
    local node=plot.segments[i]
    local step=plot.width/W
    local height=plot.heightPx-plot.stroke
    local x=(i-.5)*step
    local y=height*(1-v/scale)
    local length,angle
    if previous then
        local dy=height*(previous-v)/scale
        length=math.sqrt(step*step+dy*dy)+.7
        angle=math.atan(dy/step)
        x,y=x-step,y-dy
    else
        length,angle=plot.stroke+1,0
        x=x-length/2
    end
    node.offset_left,node.offset_right=x,x+length
    node.offset_top,node.offset_bottom=y,y+plot.stroke
    node.rotation=angle
end
local function bucket(plot,i,v,previous,scale)
    local node=plot.segments[i]
    local step=plot.width/W
    local x=(i-1)*step
    local y=plot.heightPx*(1-v/scale)
    node.rotation=0
    if plot.style=="Bars" then
        local width=step*.84/plot.count
        local left=x+step*.08+width*(plot.index-1)
        node.offset_left,node.offset_right=left,left+width*.93
        node.offset_top,node.offset_bottom=math.min(y,plot.heightPx-1),plot.heightPx
        return
    end
    local stroke=plot.stroke
    y=y*(plot.heightPx-stroke)/plot.heightPx
    node.offset_left,node.offset_right=x,x+step
    node.offset_top,node.offset_bottom=y,y+stroke
    if previous and previous~=v then
        local join=plot.joins[i]
        if not join then
            -- A full dashboard can need hundreds of verticals on first use.
            if ui.joinBudget==0 then
                plot.pendingJoins,s.dirty=true,true
                return
            end
            ui.joinBudget=ui.joinBudget-1
            join=plot.makeStroke(plot)
            join.mouse_filter=2
            plot.joins[i]=join
        end
        local from=(plot.heightPx-stroke)*(1-previous/scale)
        join.offset_left,join.offset_right=x-stroke/2,x+stroke/2
        join.offset_top,join.offset_bottom=math.min(y,from),math.max(y,from)+stroke
        join.visible=true
    end
end
local function paint(plot,data,scale,key,index,count,direction)
    local style=config.chartStyles[s.chartStyle]
    if style=="Auto" then style=count>1 and "Steps" or "Bars" end
    local restyle=plot.style~=style or plot.index~=index or plot.count~=count
    plot.style,plot.index,plot.count=style,index,count
    local first=1
    local resize=not plot.width
    if resize then
        plot.width=dim(plot.box,"x") or 150
        plot.heightPx=dim(plot.box,"y") or 54
    elseif not plot.pendingJoins and not restyle and plot.painted==data and plot.scale==scale then
        if plot.minute==s.minute then return end
        first=W
    end
    local retry=plot.pendingJoins
    plot.pendingJoins=false
    local changed=plot.key~=key or plot.slot~=s.slot or plot.bin~=s.bin or restyle
    local help=tip(key)
    if direction then help=direction..". "..help end
    local prevChanged=false
    for i=first,W do
        local node=plot.segments[i]
        local v=data.bins[i]
        local different=plot.last[i]~=v
        if (plot.last[i]==nil)~=(v==nil) then node.visible=v~=nil end
        local missing=retry and style=="Steps" and not plot.joins[i] and v and data.bins[i-1] and data.bins[i-1]~=v
        if missing or resize or restyle or different or prevChanged or scale~=plot.scale then
            if plot.joins[i] then plot.joins[i].visible=false end
            if v then
                local draw=style=="Lines" and segment or bucket
                draw(plot,i,v,data.bins[i-1],scale)
            end
        end
        if v then
            if different or changed or (i==W and plot.minute~=s.minute) then
                node.tooltip_text=sampleTime(i).."   "..fmt(v).."\n"..help
            end
        end
        plot.last[i]=v
        prevChanged=different
    end
    plot.painted,plot.key,plot.minute=data,key,s.minute
    plot.scale,plot.slot,plot.bin=scale,s.slot,s.bin
end
local function visible(node,on)
    if ui.visibility[node]~=on then node.visible=on ui.visibility[node]=on end
end
local function setText(node,v)
    if ui.text[node]~=v then node.text=v ui.text[node]=v end
end
-- Only tint the control itself. The theme still supplies focus and hover states.
local colors={
    salmon={1,.67,.61}, red={1,.33,.29}, green={.47,1,.47},
    quiet={.72,.80,.9}, ink={1,1,1}, sea={.45,1,.92}, sky={.62,.86,1},
    pink={1,.48,.78}, amber={1,.79,.38}, coral={1,.52,.48}, lilac={.84,.74,1}
}
local function shadeText(node,name)
    if ui.colors[node]==name then return end
    if not ui.pendingColor[node] then
        ui.colorQ[#ui.colorQ+1]=node
        ui.pendingColor[node]=true
    end
    ui.colors[node]=name
end
local function flushColors()
    -- Bound setter calls while paging through a large table.
    for i=1,8 do
        local node=ui.colorQ[ui.colorAt]
        if not node then
            ui.colorAt,ui.colorQ=1,{}
            return
        end
        ui.pendingColor[node]=nil
        ui.colorAt=ui.colorAt+1
        local rgb=colors[ui.colors[node]]
        call(node,"set_indexed","self_modulate:r",rgb[1])
        call(node,"set_indexed","self_modulate:g",rgb[2])
        call(node,"set_indexed","self_modulate:b",rgb[3])
    end
end
local function tone(key,v)
    if not num(v) then return "quiet" end
    if key==BW then
        if v>=100 then return "coral" end
        if v>=90 then return "amber" end
        return "sea"
    end
    if key=="Wasted / tick" and v>0 then return "amber" end
    if key:find("output %%") or key:find("produced_last_tick") then return "lilac" end
    if key:find("^USE ") then return "sea" end
    return "sky"
end
local function fullTone(full,n,programs)
    if not full or full==0 or not n or n==0 then return "quiet" end
    local pct=math.max(1,math.min(100,math.floor(100*full/n+.5)))
    local key=(programs and "producer" or "network")..pct
    if not colors[key] then
        -- Spread the low end out so rare spikes and recurring saturation look different.
        local f=math.sqrt(pct/100)
        local a,b=colors.sea,colors.amber
        if programs then a,b=colors.sky,colors.lilac end
        if f>.5 then
            a,b=b,programs and colors.pink or colors.red
            f=f-.5
        end
        local rgb={}
        for i=1,3 do rgb[i]=a[i]+(b[i]-a[i])*2*f end
        colors[key]=rgb
    end
    return key
end

local function rowColors(r,network,peak,full,n,output,waste)
    local util=s.programs and "output %" or BW
    shadeText(r.cells[2],"ink")
    local usage=network
    if s.programs then usage=output end
    shadeText(r.cells[3],tone(util,usage))
    shadeText(r.cells[4],tone(util,peak))
    shadeText(r.cells[5],fullTone(full,n,s.programs))
    shadeText(r.cells[6],s.programs and tone(BW,network) or tone("Wasted / tick",waste))
end
local function fleetCells(r,item)
    local host=item.host or item
    local key=item.utilKey or BW
    local peak,full,n=recent(host,key)
    local total=horizons[s.horizon][2]
    local partial=n and n<total
    local observed=(n or 0).."/"..total.." slots observed"
    local vals={}
    if s.programs then
        rowColors(r,value(host,BW),peak,full,n,value(host,key))
        vals[2]=fmt(value(host,item.outKey)).." / "..fmt(item.rate)
        vals[6]=metricValue(host,BW)
        local explanation=item.hasLoad and tip(item.loadKey) or not item.hasOutput and "No measured output. Click to inspect host."
            or item.rate and columns[3].programTip or "No fixed rate known. Click for raw output history."
        hint(r.name,"Open device dashboard\n"..item.title.."\n"..explanation)
    else
        rowColors(r,value(host,BW),peak,full,n,nil,value(host,"Wasted / tick"))
        vals[2]=metricValue(host,TR)
        vals[6]=metricValue(host,"Wasted / tick")
    end
    if s.programs and s.loadColumn then vals[2]=metricValue(host,item.loadKey)
    elseif item.outKey and stale(host,item.outKey) then vals[2]="old" end
    vals[3]=metricValue(host,key)
    vals[4]=percent(peak)..(partial and "*" or "")
    vals[5]=full and (full.."/"..n) or "--"
    for j=2,#columns do
        if ui.mask[j] then
            local col=columns[j]
            local text=s.programs and col.programTip or tip(col.key)
            local metric=col.key
            if s.programs then metric=j==2 and item.outKey or j==6 and BW or key end
            if s.programs and j==2 and s.loadColumn then
                metric,text=item.loadKey,tip(item.loadKey)
            end
            local note=(j==4 or j==5) and observed or freshness(host,metric)
            if j==5 and full and n>0 then
                note=note.."   |   "..percent(100*full/n).." full"
            end
            setText(r.cells[j],vals[j])
            hint(r.cells[j],text.."\n"..note)
        end
    end
end
local function renderTable(simple,t)
    local picker=s.mode=="visibility"
    if s.refresh then rebuild() end
    local start=(s.page-1)*s.pageSize
    local info=picker and "Click to hide or show on all hosts" or simple and t.title or s.programs and (#s.list.." / "..s.total.."   "..s.filter..(s.loadColumn and "   |   Program load" or "   |   Output / nominal per tick")) or (#s.list.." / "..#s.targets.."   "..s.filter..
        (ui.mask[5] and "   |   Full = saturated / observed" or "   |   Click a heading to sort"))
    visible(ui.horizon,not simple and ui.mask[4])
    setText(ui.horizon,"Range "..horizons[s.horizon][1])
    local grouped=s.groups and s.groups[s.page]
    if grouped then
        info=s.filter.."   |   "..s.hostCount.." hosts   |   "..#s.list.." programs"
    end
    setText(ui.info,info)
    setText(ui.groupToggle,s.grouped and "Flat list" or "By host")
    visible(ui.tabs,not simple)
    shadeText(ui.networkTab,s.programs and "ink" or "green")
    shadeText(ui.programTab,s.programs and "green" or "ink")
    for _,f in ipairs(ui.filterButtons) do
        shadeText(f.button,s.filter==f.kind and (s.programs and "lilac" or "sea") or "ink")
    end
    setText(ui.networkTab,"Network")
    setText(ui.programTab,"Programs")
    visible(ui.programFilters,s.programs and not simple)
    visible(ui.hidePrograms,s.programs and not simple)
    if s.programs and not simple then
        local count=0
        for _ in pairs(s.hiddenPrograms) do count=count+1 end
        setText(ui.hidePrograms,count>0 and ("Hidden "..count) or "Hide...")
        shadeText(ui.hidePrograms,count>0 and "amber" or "ink")
    end
    setText(ui.allPrograms,s.includeAll and "Show producers" or "Show all")
    visible(ui.headers,not simple)
    for i,b in ipairs(ui.sorters) do
        visible(b,ui.mask[i])
        shadeText(b,s.sort==i and (s.programs and "lilac" or "sea") or "ink")
        local label=s.programs and columns[i].program or columns[i].label
        local note=s.programs and columns[i].programTip or tip(columns[i].key)
        if i==2 and s.programs and s.loadColumn then
            label,note="Load","Program load reported by the game. A dash means unavailable."
        end
        hint(b,note.."\nClick to sort. Click again to reverse.")
        setText(b,label..(s.sort==i and (s.desc and " v" or " ^") or ""))
    end
    local signature=ui.signature..s.mode..tostring(s.programs)..tostring(s.grouped)
    for i,r in ipairs(ui.rows) do
        local item
        if grouped then item=grouped[i]
        elseif i<=s.pageSize then item=s.list[start+i] end
        local heading=grouped and item and item.heading
        local changed=r.item~=item or r.signature~=signature or r.inventory~=s.inventoryVersion
        if changed then
            r.inventory=s.inventoryVersion
            r.item,r.signature=item,signature
            r.line.visible=item~=nil
            if item then
                local title=simple and item or item.title
                local text=simple and item or item.short
                if grouped and not heading then text="    "..item.name end
                setText(r.name,text)
                shadeText(r.name,heading and "sea" or "ink")
                r.band.visible=r.tinted and (heading or (not grouped and i%2==0)) or false
                hint(r.name,"Open device dashboard\n"..title)
                for j=2,#columns do
                    if heading then r.cells[j].visible=j==2
                    else r.cells[j].visible=simple and j==2 or (not simple and ui.mask[j]) end
                end
            end
        end
        if item then
            if picker then
                local hidden=s.hiddenPrograms[item]
                local action=(hidden and "Show " or "Hide ")..item.." on all hosts"
                setText(r.cells[2],hidden and "Hidden" or "Shown")
                shadeText(r.cells[2],hidden and "amber" or "sea")
                hint(r.name,action)
                hint(r.cells[2],action)
            elseif simple then
                setText(r.cells[2],metricValue(t,item))
                shadeText(r.cells[2],tone(item,value(t,item)))
                hint(r.name,tip(item).."\n"..context(t,item))
                hint(r.cells[2],tip(item).."\n"..freshness(t,item))
            elseif heading then
                local usage=value(item.host,BW)
                setText(r.cells[2],"Net "..metricValue(item.host,BW))
                shadeText(r.cells[2],tone(BW,usage))
                hint(r.cells[2],tip(BW).."\n"..freshness(item.host,BW))
            else
                -- Sampling replaces the live row tables. A slot change also
                -- expires old values and slides the Peak and Full windows.
                local host=item.host or item
                local detail=s.programs and host.now or nil
                if changed or r.historyRevision~=host.historyRevision or r.network~=host.network or r.detail~=detail or r.slot~=s.slot
                    or r.horizon~=s.horizon or r.loadColumn~=s.loadColumn then
                    fleetCells(r,item)
                    r.historyRevision=host.historyRevision
                    r.network,r.detail,r.slot=host.network,detail,s.slot
                    r.horizon,r.loadColumn=s.horizon,s.loadColumn
                end
            end
        end
    end
    setText(ui.pages,s.page.." / "..s.pages)
    setText(ui.lines,s.manual and (s.manual.." rows") or ("Auto "..s.pageSize))
    visible(ui.empty,#s.list==0)
    setText(ui.empty,s.scan and "Reading inventory..." or s.programs and not simple and "No matches. Check filters and hidden programs." or "No matches")
end

local function programMetric(p)
    local series=p.host.series
    if p.hasLoad and series[p.loadKey] then return p.loadKey end
    if p.rate and series[p.utilKey] then return p.utilKey end
    if series[p.outKey] then return p.outKey end
end

local function defaultMetric(t)
    if t.kind=="Servers" then
        for _,p in ipairs(t.programs or {}) do
            if p.hasLoad and t.series[p.loadKey] then return p.loadKey end
        end
        for _,p in ipairs(t.programs or {}) do
            if p.rate and t.series[p.utilKey] then return p.utilKey end
        end
    end
    return BW
end

local function chartOrder(t,key)
    -- Rank ports when opening the dashboard. New metrics can fill empty
    -- cards, but a traffic change must never move a chart the player is reading.
    local list=ui.chartOrder
    if #list==#ui.cards then return list end
    local seen={}
    local portsSeen={}
    local function mark(key)
        seen[key]=true
        local port=portName(key)
        if port then portsSeen[port]=true end
    end
    for _,name in ipairs(list) do mark(name) end
    local function add(key)
        if #list<#ui.cards and t.series[key] and not seen[key] and not portsSeen[portName(key)] then
            list[#list+1]=key
            mark(key)
        end
    end
    add(key)
    local function addProgram(name)
        local reserved=0
        if t.series[BW] and not seen[BW] then reserved=reserved+1 end
        if t.series[TR] and not seen[TR] then reserved=reserved+1 end
        if #list<#ui.cards-reserved then add(name) end
    end
    if t.kind=="Servers" then
        for _,p in ipairs(t.programs or {}) do
            if p.hasLoad then addProgram(p.loadKey) end
        end
        for _,p in ipairs(t.programs or {}) do
            if not p.hasLoad and p.rate then addProgram(p.utilKey) end
        end
    end
    add(BW)
    add(TR)
    add("Wasted / tick")
    for _,key in ipairs(t.names) do if key:find("produced_last_tick") then add(key) end end
    for _,key in ipairs(t.names) do if key:find("^USE ") then add(key) end end
    add("Link average / tick")
    add("Link day high")
    local ports={}
    for _,key in ipairs(t.names) do
        if portName(key) then ports[#ports+1]=key end
    end
    table.sort(ports,function(a,b)
        local x,y=value(t,a) or -1,value(t,b) or -1
        if x==y then return a<b end
        return x>y
    end)
    for _,key in ipairs(ports) do add(key) end
    return list
end
local function nominal(t,key)
    if key==BW or key==CPU or key==MEM or key:find(" output %%$") then return 100 end
    if key=="Link average ratio" or key=="Link peak ratio" then return 1 end
    if key==TR or key=="Wasted / tick" or key=="Link day high" or key=="Link average / tick" then
        return value(t,CAP) or t.maxTraversal
    end
    if key=="Device cpu_load" then return value(t,"Device total_cpu_capacity") end
    if key=="Memory used" then return value(t,"Memory capacity") end
    if key:find(" produced_last_tick$") then
        for _,p in ipairs(t.programs or {}) do
            if key==p.outKey then return p.rate end
        end
    end
end
local function limitText(key,limit)
    return limit and ("Nominal "..fmt(limit)..(key:find("%%") and "%" or "")) or ""
end
local function timeAxis()
    if ui.axisSlot~=s.slot or ui.axisBin~=s.bin then
        local start=(s.slot-W*s.bin+1)*5
        local middle=start+W*s.bin*5/2
        ui.axisStart=start>=0 and stamp(start) or ""
        ui.axisMiddle=middle>=0 and stamp(middle) or ""
        ui.axisSlot,ui.axisBin=s.slot,s.bin
    end
    if ui.axisMinute~=s.minute then
        ui.axisEnd=stamp(s.minute)
        ui.axisMinute=s.minute
    end
end
local function plotStyle(plot,paired,limit,scale)
    if plot.paired~=paired then
        plot.paired=paired
        visible(plot.tx.box,paired)
    end
    local height=limit and limit>0 and 1-limit/scale or nil
    if height~=plot.height then
        plot.height=height
        local marker=plot.marker
        visible(marker,height~=nil)
        if height then
            marker.anchor_top,marker.anchor_bottom=height,height
            marker.offset_top,marker.offset_bottom=0,1
        end
    end
end
local function portStats(direction,t,key,data)
    local peak=data.n>0 and data.n<W*s.bin and "Peak* " or "Peak "
    return direction.." "..metricValue(t,key).."  "..peak..fmt(data.peak).."  P95 "..fmt(data.p95)
end
local function portCard(card,t,port,ref)
    local rx,tx=port.." rx / min",port.." tx / min"
    local plot=card.plot
    local a,b=plotData(plot,t,rx),plotData(plot.tx,t,tx)
    local top=math.max(a.peak or 0,b.peak or 0)
    local otherRx,otherTx
    if ref and (ref.series[rx] or ref.series[tx]) then
        otherRx,otherTx=plotData(ui.refPlot,ref,rx),plotData(ui.refPlot.tx,ref,tx)
        top=math.max(top,otherRx.peak or 0,otherTx.peak or 0)
    end
    if top<=0 then top=1 end
    if ref then
        visible(ui.refPlot.box,otherRx~=nil)
        visible(ui.refTx,otherRx~=nil)
        if not otherRx then setText(ui.refTitle,"No series   "..ref.short)
        else
            setText(ui.refTitle,"Pin RX "..metricValue(ref,rx).."   "..ref.short)
            setText(ui.refTx,"TX "..metricValue(ref,tx))
            plotStyle(ui.refPlot,true)
            paint(ui.refPlot,otherRx,top,rx,3,4,"Pinned RX")
            paint(ui.refPlot.tx,otherTx,top,tx,4,4,"Pinned TX")
        end
    end
    setText(card.title,port.." / min")
    hint(card.title,"RX received (teal), TX sent (amber).\n"..tip(rx))
    visible(card.limit,true)
    setText(card.limit,"0 - "..fmt(top))
    hint(card.limit,"Shared scale for received and sent traffic.")
    setText(card.now,portStats("RX",t,rx,a))
    setText(card.stats,portStats("TX",t,tx,b))
    shadeText(card.now,"sea")
    shadeText(card.stats,"amber")
    hint(card.now,"Received. "..freshness(t,rx).."\n"..statsTip)
    hint(card.stats,"Sent. "..freshness(t,tx).."\n"..statsTip)
    plotStyle(plot,true)
    paint(plot,a,top,rx,1,otherRx and 4 or 2,"RX")
    paint(plot.tx,b,top,tx,2,otherRx and 4 or 2,"TX")
end
local function renderCards(t)
    ui.joinBudget=16
    timeAxis()
    -- A device may have had no readings when the dashboard was opened.
    local key=availableMetric(t,s.key)
    local requestedPort=portName(s.key)
    if not s.pin or not requestedPort or portName(key)==requestedPort then s.key=key end
    if ui.chartKey~=key then
        ui.chartKey,ui.chartOrder=key,{}
    end
    local ref=s.pin
    local pinned=ref and ref~=t
    local paired=portName(key)
    local compare=pinned and not paired and t.series[key]~=nil and ref.series[key]~=nil
    local reference=compare and plotData(ui.refPlot,ref,key)
    local refLimit=compare and nominal(ref,key)
    visible(ui.refRow,pinned or false)
    if not pinned or not paired then
        visible(ui.refTx,false)
        visible(ui.refPlot.box,compare or false)
        if pinned then
            local prefix=compare and (metricValue(ref,key).."   "..limitText(key,refLimit).."   ") or "No series   "
            setText(ui.refTitle,"Pin  "..prefix..ref.short)
        end
    end
    if pinned then hint(ui.refTitle,ref.title) end
    local list=chartOrder(t,key)
    for i,card in ipairs(ui.cards) do
        local k=list[i]
        visible(card.group,k~=nil)
        card.key=k
        local port=k and portName(k)
        if port then
            portCard(card,t,port,pinned and k==key and ref)
        elseif k then
            shadeText(card.stats,"quiet")
            local data=plotData(card.plot,t,k)
            local limit=nominal(t,k)
            local top=math.max(limit or 0,data.peak or 0)
            if compare and k==key then top=math.max(top,refLimit or 0,reference.peak or 0) end
            if top<=0 then top=1 end
            visible(card.limit,limit~=nil)
            if limit then
                setText(card.limit,limitText(k,limit))
                hint(card.limit,k=="Wasted / tick" and "Installed traversal capacity, for comparison."
                    or "Current nominal maximum. The chart expands to fit higher peaks.")
            end
            if k==key and compare then
                plotStyle(ui.refPlot,false,refLimit,top)
                paint(ui.refPlot,reference,top,key,2,2,"Pinned")
            end
            setText(card.title,k:gsub(" produced_last_tick"," output / tick"):gsub(" process_load$"," load"):gsub(" output %%$"," utilization %%"))
            hint(card.title,tip(k).."\n"..context(t,k))
            hint(card.now,tip(k).."\n"..freshness(t,k))
            setText(card.now,stale(t,k) and "Stale" or "Now "..metricValue(t,k))
            shadeText(card.now,compare and k==key and "sea" or tone(k,value(t,k)))
            if card.plot.painted~=data or card.plot.scale~=top then
                local unit=k:find("%%") and "%" or ""
                local summary=stamp((s.slot-W*s.bin+1)*5).." - now   |   "..(s.bin*5).."m per point"
                summary=summary.."\n"..data.n.."/"..(W*s.bin).." slots observed   Avg "..fmt(data.avg)..(data.avg and unit or "")
                if k==BW or k:find("output %%") then summary=summary.."   Full "..data.full.."/"..data.n end
                hint(card.stats,summary.."\n"..statsTip)
                setText(card.stats,(data.n<W*s.bin and data.n>0 and "Peak* " or "Peak ")..fmt(data.peak)..unit.."   P95 "..fmt(data.p95)..unit.."   |   0 - "..fmt(top)..unit)
            end
            plotStyle(card.plot,false,limit,top)
            paint(card.plot,data,top,k,1,compare and k==key and 2 or 1)
        end
        if k then
            setText(card.axis[1],ui.axisStart)
            setText(card.axis[2],ui.axisMiddle)
            setText(card.axis[3],ui.axisEnd)
        end
    end
end
local function diagnostics()
    if ui.copyUntil and s.tick>=ui.copyUntil then
        ui.copyUntil=nil
        setText(ui.copyAddress,"Copy")
    end
    local progress=s.restore and ((s.restore.percent or 0).."%")
    local state=progress and ("Restoring "..progress) or s.paused and "Paused" or s.scan and "Scanning"
        or (s.pendingHistory or s.waiting) and "Waiting for devices" or "Ready"
    setText(ui.scan,progress and ("Load "..progress) or s.scan and "Scanning" or "Scan")
    local interval=s.fast and "By slot" or "1/"..s.stride
    local inventory=state.."  |  "..#s.targets.." targets  |  Sweep "..interval
    local queue=#s.jobs.." queued  |  oldest "..(s.oldestAge or 0).." passes  |  "..(s.workerReads or 0).."/"..config.SOFT.." reads"
    setText(ui.statusButton,s.paused and "Paused" or s.stride>1 and "1/"..s.stride or "Status")
    hint(ui.statusButton,inventory.."\n"..queue.."\nClick for collector details.")
    visible(ui.status,ui.statusOpen)
    visible(ui.budgetRow,ui.statusOpen)
    visible(ui.pause,ui.statusOpen)
    local disabled=s.paused or s.restore~=nil
    if ui.scanDisabled~=disabled then
        ui.scanDisabled=disabled
        ui.scan.disabled=disabled
    end
    if ui.statusOpen then
        setText(ui.budget,"Budget "..config.readBudgets[s.budget].."/s")
        setText(ui.pause,s.paused and "Resume sampling" or "Pause sampling")
        setText(ui.status,inventory.."\n"..queue)
    end
end
local function deviceHeader(t)
    local parts,notes={},{}
    if t.link then
        parts[1]=t.medium or "Tower Link"
        if num(t.daily) then parts[#parts+1]="Daily cost "..fmt(t.daily) end
        if t.active==false then parts[#parts+1]="Inactive"
        elseif t.active then notes[#notes+1]="Link active" end
        if num(t.setup) then notes[#notes+1]="Setup cost "..fmt(t.setup) end
        local peak=t.now and t.now["Link day high"]
        if num(peak) then notes[#notes+1]="Peak today "..fmt(peak).." traversals/tick" end
    else
        if num(t.floor) and t.floor>=0 then parts[1]=string.format("Floor F%03d",t.floor) end
        if num(t.warranty) then
            local days=math.max(0,t.warranty)
            parts[#parts+1]="Warranty "..days..(days==1 and " day left" or " days left")
        end
        if t.condition=="Normal" then notes[#notes+1]="No hardware fault reported"
        elseif t.condition then parts[#parts+1]="Fault: "..t.condition end
        if num(t.registered) and t.registered>=0 then notes[#notes+1]="Registered on day "..t.registered end
        if t.hardware and t.hardware~="" then notes[#notes+1]="Hardware address "..t.hardware end
    end
    local summary=table.concat(parts," | ")
    visible(ui.deviceInfo,summary~="")
    setText(ui.deviceInfo,summary)
    hint(ui.deviceInfo,table.concat(notes,"\n"))
    setText(ui.device,t.short)
    hint(ui.device,t.title..(t.capped and "\nSeries limit reached" or ""))
    visible(ui.copyAddress,not t.link)
    if not ui.copyUntil then setText(ui.copyAddress,"Copy") end
end
local function render(measured)
    if not ui.ready or not ui.open then return end
    s.dirty=false
    local t=s.target
    local detail=s.mode=="chart" and t~=nil
    local metrics=s.mode=="metrics"
    local picker=s.mode=="visibility"
    setText(ui.heading,picker and "BIG BEAGLE  /  PROGRAMS" or metrics and "BIG BEAGLE  /  METRICS" or detail and "BIG BEAGLE  /  DEVICE" or "BIG BEAGLE  /  FLEET")
    visible(ui.detail,detail)
    visible(ui.browser,not detail)
    diagnostics()
    visible(ui.back,metrics or picker)
    setText(ui.back,picker and "Done" or "< Back to device")
    visible(ui.filters,not detail and not metrics and not s.programs)
    if not detail then
        if not measured then layout() end
        renderTable(metrics or picker,t)
        return
    end
    local ref=s.pin
    deviceHeader(t)
    setText(ui.pin,ref==t and "Unpin" or ref and "Clear pin" or "Pin")
    shadeText(ui.pin,ref and "amber" or "ink")
    setText(ui.style,config.chartStyles[s.chartStyle])
    setText(ui.range,(s.bin*4).."h")
    hint(ui.range,"Cycle all charts through 4h, 8h and 24h.\n"..(5*s.bin).."m per point. Gaps mean no data.")
    renderCards(t)
end
local function show(open)
    ui.panel.visible=open
    if open then s.dirty=true end
    ui.open=open
end
local function titleFont(node,px)
    if ui.font then
        call(node,"add_theme_font_override","font",ui.font)
        call(node,"add_theme_font_size_override","font_size",px)
    end
end
local function button(parent,caption,action,slot)
    local b=ui.make("Button",parent)
    if caption~=" " then titleFont(b,16) end
    b.text=caption
    b.focus_mode=0
    local cb=bind(function()
        action()
        render()
    end,slot)
    local result=b.connect("pressed",cb)
    assert(result==0 or result==nil,"pressed connection "..tostring(result))
    return b
end
local function size(x,y)
    local v=Vector2.create()
    v.x=x
    v.y=y
    return v
end
local function fill(o)
    o.anchor_right=1
    o.anchor_bottom=1
    o.offset_left=0
    o.offset_top=0
    o.offset_right=0
    o.offset_bottom=0
end
-- The primary display uses Screen.main_control. AppDesktop.main belongs to
-- the other display. Prefer the live launcher container over a fixed node path.
local function desktop(screen)
    local os=get(s.world,"mobile_os_cvl")
    local main=get(screen,"main_control") or get(os,"screen_main") or get(screen,"main")
    local candidates={main or false,get(os,"screen_main") or false,get(screen,"main") or false,
        call(screen,"find_child","MainPane",true,false) or false}
    for _,pane in ipairs(candidates) do
        local grid=get(pane,"launcher_container")
        if grid then return pane,grid end
    end
    -- Some builds nest the pane in another layout node.
    local queue={screen}
    local names={}
    for i=1,72 do
        local node=queue[i]
        if not node then break end
        if i<=20 then names[i]=tostring(get(node,"name") or "?") end
        local grid=get(node,"launcher_container")
        if grid then return node,grid end
        if get(node,"title_lbl") and get(node,"app_scene") and get(node,"tbtn") then
            local parent=call(node,"get_parent")
            if parent then return main,parent end
        end
        local children=call(node,"get_children")
        for j=0,math.min(count(children),72-#queue)-1 do
            local child=at(children,j)
            if child then queue[#queue+1]=child end
        end
        if i%8==0 then coroutine.yield() end
    end
    log("desktop search: "..table.concat(names,", "))
    return main,call(screen,"find_child","*Launcher*Container*",true,false)
end

local function nativeFont()
    -- Read only style resources from Tower Link. Never instantiate the app.
    if not loadv then return end
    local scene=try(loadv,"res://scenes/screen/apps/towerlink/tower_link.tscn")
    local state=call(scene,"get_state")
    local theme
    for i=0,math.min(24,call(state,"get_node_count") or 0)-1 do
        for j=0,math.min(32,call(state,"get_node_property_count",i) or 0)-1 do
            local k=call(state,"get_node_property_name",i,j)
            if k=="theme_override_fonts/font" or k=="label_settings" or k=="theme" then
                local v=call(state,"get_node_property_value",i,j)
                if k=="theme" then theme=v
                elseif k=="label_settings" then
                    local font=get(v,"font")
                    if font then return font end
                elseif v then return v end
            end
        end
        if i%3==2 then coroutine.yield() end
    end
    return get(theme,"default_font") or call(theme,"get_font","font","Label")
end

-- Measure at the size used in the table. Reject proportional fallbacks
-- and faces too wide for a 10-character traversal count in an 82px cell.
local function fixedWidth(font,px)
    if not font then return false end
    local function span(str)
        return get(call(font,"get_string_size",str,0,-1,px),"x")
    end
    local w=span("iiiiiiiiii")
    return num(w) and w>=60 and w<=82 and w==span("WWWWWWWWWW")
        and w==span("0123456789") and w==span(" @.1/2:25%")
end
local function systemMono()
    -- A blocked class can interrupt an entire mod callback. Require an
    -- affirmative permission check before requesting a new font resource.
    if not Array or call(Mod,"is_allowed_class","SystemFont")~=true then return end
    local families=Array.create()
    for _,family in ipairs({"Cascadia Mono","Consolas","Menlo","DejaVu Sans Mono","Liberation Mono"}) do
        families:append(family)
    end
    local font=create_node("SystemFont","BigBeagleData")
    if font then font.font_names=families end
    return font
end
local function dataFace(panel)
    local function accept(font,source)
        if not font then return end
        for _,px in ipairs({13,12,14}) do
            if fixedWidth(font,px) then
                ui.mono,ui.dataSize=font,px
                ui.face=source.." / "..tostring(call(font,"get_font_name") or "mono").." "..px.."px"
                return true
            end
        end
    end
    if accept(try(systemMono),"system") then return end
    if accept(call(panel,"get_theme_font","mono_font","RichTextLabel"),"theme") then return end
    local path="res://scenes/screen/apps/netshell/net_shell.tscn"
    if not loadv or call(Mod,"is_allowed_resource",path)~=true then return end
    local state=call(try(loadv,path),"get_state")
    for i=0,math.min(64,call(state,"get_node_count") or 0)-1 do
        for j=0,math.min(40,call(state,"get_node_property_count",i) or 0)-1 do
            local k=call(state,"get_node_property_name",i,j)
            if k=="theme_override_fonts/font" or k=="theme_override_fonts/normal_font"
                or k=="theme_override_fonts/mono_font" or k=="label_settings" or k=="theme" then
                local v=call(state,"get_node_property_value",i,j)
                if k=="label_settings" then v=get(v,"font") end
                if k=="theme" then v=get(v,"default_font") end
                if accept(v,"NetShell") then return end
            end
        end
        if i%3==2 then coroutine.yield() end
    end
end

local function inset()
    local a=get(get(ui.screen,"global_position"),"y")
    local b=get(get(ui.pane,"global_position"),"y")
    local h=dim(ui.screen,"y")
    local offset=num(a) and num(b) and b-a or 0
    if offset<20 or (h and offset>h*.4) then
        local header=get(ui.screen,"header") or call(ui.screen,"find_child","Header",true,false)
        offset=(dim(header,"y") or 38)+6
    end
    -- Cover the desktop's top bevel but leave the stock separator visible.
    ui.panel.offset_top=math.floor(offset)-3
end
local function syncApp()
    if ui.open then
        local fg=get(ui.pane,"current_foreground_app")
        if fg and id(fg)~=ui.homeID then show(false) end
        if s.tick%60==0 then inset() end
    end
    if s.tick%60==0 then
        local grid=get(ui.pane,"launcher_container") or ui.grid
        local detached=call(ui.launch,"is_inside_tree")==false or (ui.tileID and not id(ui.launch))
        if detached or (ui.gridID and id(grid)~=ui.gridID) then
            call(ui.launch,"queue_free")
            ui.installTile(grid)
        end
    end
end
local function mount(screen)
    local serial=0
    local function make(class,parent)
        serial=serial+1
        local node=assert(create_node(class,"BB"..serial),"cannot create "..class)
        parent.add_child(node)
        return node
    end
    ui.make,ui.size,ui.hints,ui.text,ui.visibility=make,size,{},{},{}
    ui.colors,ui.pendingColor,ui.colorQ,ui.colorAt={},{},{},1
    ui.screen=screen
    ui.pane,ui.grid=desktop(screen)
    for attempt=1,3 do
        if ui.grid then break end
        for _=1,30 do coroutine.yield() end
        ui.pane,ui.grid=desktop(screen)
    end
    log("primary pane="..tostring(get(ui.pane,"name")).." grid="..tostring(get(ui.grid,"name")))
    assert(ui.grid,"no desktop launcher container; collecting without a floating shortcut")
    ui.font=nativeFont()
    local root=make("Control",screen)
    ui.root=root
    root.mouse_filter=2 -- ignore clicks outside the app
    root.size_flags_horizontal=3
    root.size_flags_vertical=3
    fill(root)
    local panel=make("Control",root)
    ui.panel=panel
    panel.visible=false
    fill(panel)
    dataFace(panel)
    local function dataFont(node,extra)
        if not ui.mono then return end
        call(node,"add_theme_font_override","font",ui.mono)
        call(node,"add_theme_font_size_override","font_size",ui.dataSize+(extra or 0))
    end
    -- LuaJIT lacks a Color constructor. Change individual channels on our nodes.
    local function tint(o,r,g,b)
        call(o,"set_indexed","color:r",r)
        call(o,"set_indexed","color:g",g)
        call(o,"set_indexed","color:b",b)
    end
    local function mark(parent,small)
        local icon=make("Control",parent)
        icon.mouse_filter=2
        if small then
            icon.custom_minimum_size=size(22,20)
        else
            fill(icon)
            icon.anchor_left=.5
            icon.anchor_right=.5
            icon.anchor_top=0
            icon.anchor_bottom=0
            icon.offset_left=-38
            icon.offset_right=38
            icon.offset_top=3
            icon.offset_bottom=79
            local function plate(left,top,right,bottom,r,g,b)
                local rect=make("ColorRect",icon)
                rect.mouse_filter=2
                rect.offset_left=left
                rect.offset_top=top
                rect.offset_right=right
                rect.offset_bottom=bottom
                tint(rect,r,g,b)
            end
            plate(0,0,76,76,.78,.86,.78)
            plate(4,4,73,73,.09,.18,.18)
            plate(3,3,71,71,.51,.76,.68)
            plate(9,10,65,61,.095,.22,.23)
            plate(11,12,63,59,.13,.29,.30)
            plate(14,53,60,55,.70,.91,.79)
            for i,height in ipairs({13,27,19,35}) do
                local x=15+(i-1)*12
                plate(x,50-height,x+8,50,.48,.94,.77)
            end
            return
        end
        for i,height in ipairs({.36,.71,.48,.94}) do
            local bar=make("ColorRect",icon)
            bar.mouse_filter=2
            bar.anchor_left=(i-1)/4
            bar.anchor_right=(i-.25)/4
            bar.anchor_top=1-height
            bar.anchor_bottom=1
            tint(bar,.36,.86,.71)
        end
    end
    local bg=make("ColorRect",panel)
    fill(bg)
    tint(bg,.30,.31,.29)
    local red=call(bg,"get_indexed","color:r")
    if not num(red) or red>.4 then
        bg.visible=false
        for _=1,6 do fill(make("Panel",panel)) end
        log("using stacked panel fallback")
    end
    local box=make("VBoxContainer",panel)
    ui.panel=panel
    fill(box)
    box.offset_left=8
    box.offset_top=5
    box.offset_right=-12
    box.offset_bottom=-5
    local function line(parent) return make("HBoxContainer",parent) end
    local function label(parent)
        local l=make("Label",parent)
        l.size_flags_horizontal=3
        l.clip_text=true
        return l
    end
    local function band(parent,r,g,b)
        local wrap=make("MarginContainer",parent)
        local shade=make("ColorRect",wrap)
        shade.mouse_filter=2
        tint(shade,r,g,b)
        if not num(red) or red>.4 then shade.visible=false end
        return wrap
    end
    local function rule(parent)
        local stripe=make("ColorRect",parent)
        stripe.custom_minimum_size=size(0,1)
        stripe.mouse_filter=2
        tint(stripe,.38,.39,.36)
    end
    local head=line(box)
    mark(head,true)
    ui.heading=label(head)
    titleFont(ui.heading,18)
    shadeText(ui.heading,"salmon")
    ui.statusOpen=false
    ui.statusButton=button(head,"Status",function() ui.statusOpen=not ui.statusOpen end)
    ui.scan=button(head,"Scan",scan)
    shadeText(ui.scan,"amber")
    ui.quit=button(head,"Quit",function() show(false) end)
    shadeText(ui.quit,"red")
    ui.status=label(box)
    ui.status.visible=false
    dataFont(ui.status)
    ui.budgetRow=line(box)
    ui.budgetRow.visible=false
    ui.budget=button(ui.budgetRow,"Budget",function()
        s.budget=s.budget%#config.readBudgets+1
    end)
    hint(ui.budget,"Cycle estimated reads per real second.\nLower rates leave more gaps at high game speeds.")
    ui.pause=button(ui.budgetRow,"Pause sampling",function()
        s.paused=not s.paused
        s.dirty=true
    end)
    ui.pause.visible=false
    hint(ui.pause,"Stop the sampling worker until you resume. Missed readings stay empty.")
    hint(ui.status,"A sweep checks up to "..config.sweepBatch.." targets per batch.\nPasses count worker runs. Reads estimate bridge load.\nold = stale, -- = unavailable, * = partial history.")
    rule(box)
    coroutine.yield()
    local browser=make("VBoxContainer",box)
    browser.size_flags_vertical=3
    ui.browser=browser
    ui.tabs=line(band(browser,.135,.14,.13))
    ui.networkTab=button(ui.tabs,"Network",function() switchFleet(false) end)
    ui.programTab=button(ui.tabs,"Programs",function() switchFleet(true) end)
    for _,tab in ipairs({ui.networkTab,ui.programTab}) do
        tab.size_flags_horizontal=3
        titleFont(tab,17)
    end
    hint(ui.networkTab,"Network devices include routers, switches and links.\nChoose All to include server bandwidth.")
    hint(ui.programTab,"Start with server production. All includes other hosts.")
    local query=line(browser)
    ui.search=make("LineEdit",query)
    titleFont(ui.search,16)
    ui.search.size_flags_horizontal=3
    ui.search.clear_button_enabled=true
    ui.back=button(query,"< Back to device",function()
        if s.mode=="visibility" then backToFleet() else choose(s.target) end
    end)
    ui.filterButtons={}
    local filters=line(browser)
    ui.filters=filters
    for _,kind in ipairs({"All","Routers","Switches","Links","Servers"}) do
        local b=button(filters,kind,function() s.filter,s.page,s.refresh=kind,1,true end)
        ui.filterButtons[#ui.filterButtons+1]={button=b,kind=kind}
    end
    ui.programFilters=line(browser)
    for _,kind in ipairs({"Servers","All"}) do
        local b=button(ui.programFilters,kind,function() s.filter,s.page,s.refresh=kind,1,true end)
        ui.filterButtons[#ui.filterButtons+1]={button=b,kind=kind}
    end
    ui.allPrograms=button(ui.programFilters,"Show all",function()
        s.includeAll=not s.includeAll
        s.page,s.refresh=1,true
    end)
    ui.groupToggle=button(ui.programFilters,"Flat list",function()
        s.grouped=not s.grouped
        s.page,s.refresh=1,true
        ui.tableScroll.scroll_vertical=0
    end)
    ui.hidePrograms=button(query,"Hide...",function()
        s.origin={page=1,query=s.query,scroll=0}
        browse("visibility")
    end)
    hint(ui.hidePrograms,"Hide programs across all hosts. Device charts and sampling stay unchanged.")
    hint(ui.groupToggle,"Switch between host groups and a global ranking.\nThe first matching row determines each host's rank.")
    hint(ui.allPrograms,"Include running programs without output counters.\nA dash means unavailable, not zero.")
    rule(browser)
    local status=line(browser)
    ui.info=label(status)
    ui.horizon=button(status,"Range 1h",function()
        s.horizon=wrap(s.horizon+1,#horizons)
        s.page,s.refresh=1,true
        ui.tableScroll.scroll_vertical=0
    end)
    hint(ui.horizon,"Change Peak and Full together.\n1h, 3h, 12h, 1d or 1w of simulation time.\nOnly observed five-minute slots count.\n* marks partial coverage. Hover a peak for counts.")
    ui.headers=band(browser,.115,.12,.11)
    local titles=line(ui.headers)
    ui.sorters={}
    for i,col in ipairs(columns) do
        local b=button(titles,col.label,function()
            if s.sort==i then s.desc=not s.desc else s.sort,s.desc=i,i~=1 end
            s.page,s.refresh=1,true
        end)
        b.clip_text=true
        if i==1 then b.size_flags_horizontal=3 b.alignment=0
        else b.custom_minimum_size=size(col.width,0) end
        hint(b,tip(col.key).."\nClick to sort. Click again to reverse.")
        ui.sorters[i]=b
    end
    make("Control",titles).custom_minimum_size=size(4,0)
    local view=make("ScrollContainer",browser)
    view.size_flags_vertical=3
    local rows=make("VBoxContainer",view)
    rows.size_flags_horizontal=3
    ui.rows,ui.tableScroll,ui.tableBox={},view,rows
    ui.empty=label(rows)
    for i=1,MAX_ROWS do
        local group=make("MarginContainer",rows)
        local shade=make("ColorRect",group)
        shade.mouse_filter=2
        tint(shade,.165,.17,.16)
        shade.visible=false
        local hover=make("ColorRect",group)
        hover.mouse_filter=2
        tint(hover,.09,.32,.31)
        hover.visible=false
        group.visible=false
        -- One button owns the entire row. Child labels pass clicks through
        -- while retaining their own metric-specific tooltips.
        local hit=button(group," ",function()
            local item=ui.rows[i].item
            if not item or ui.search.text~=s.query then return end
            if s.mode=="visibility" then
                if s.hiddenPrograms[item] then s.hiddenPrograms[item]=nil
                else s.hiddenPrograms[item]=true end
                return
            end
            if s.mode=="fleet" then
                s.origin={page=s.page,query=s.query,scroll=view.scroll_vertical or 0}
            end
            if s.mode=="metrics" then
                s.key=item
                choose(s.target)
            elseif s.programs and item.heading then
                s.key=defaultMetric(item.host)
                choose(item.host)
            elseif s.programs then
                local host=item.host
                s.key=programMetric(item) or BW
                choose(host)
            else
                if not s.pin then s.key=defaultMetric(item) end
                choose(item)
            end
            ui.detailScroll.scroll_vertical=0
        end)
        hit.flat=true
        hit.mouse_default_cursor_shape=2
        local tinted=num(red) and red<=.4
        hit.connect("mouse_entered",bind(function()
            if tinted then hover.visible=true end
        end))
        hit.connect("mouse_exited",bind(function() hover.visible=false end))
        local row=line(hit)
        fill(row)
        row.mouse_filter=1
        row.mouse_default_cursor_shape=2
        row.offset_left=5
        row.offset_right=-8
        local name=label(row)
        dataFont(name)
        name.mouse_default_cursor_shape=2
        local cells={}
        for j=2,#columns do
            local v=make("Label",row)
            dataFont(v)
            v.mouse_default_cursor_shape=2
            v.clip_text=true
            v.custom_minimum_size=size(columns[j].width,0)
            v.horizontal_alignment=2
            hint(v,tip(columns[j].key))
            cells[j]=v
        end
        ui.rows[i]={line=group,band=shade,tinted=tinted,hit=hit,hover=hover,name=name,cells=cells,reading=cells[3]}
        if i%2==0 then coroutine.yield() end
    end
    local page=line(band(browser,.135,.14,.13))
    button(page,"Prev",function() s.page=wrap(s.page-1,s.pages) view.scroll_vertical=0 end)
    ui.pages=label(page)
    ui.lines=button(page,"Auto",function()
        s.manual=({[0]=8,[8]=16,[16]=24,[24]=36})[s.manual or 0]
        view.scroll_vertical=0
        layout()
    end)
    hint(ui.lines,"Rows per page: Auto, 8, 16, 24, 36. Scroll for overflow.")
    ui.reorder=button(page,"Refresh",function() s.page,s.refresh=1,true end)
    hint(ui.reorder,"Reapply the current sort to live values.")
    button(page,"Next",function() s.page=wrap(s.page+1,s.pages) view.scroll_vertical=0 end)
    local container=make("VBoxContainer",box)
    container.size_flags_vertical=3
    ui.detail=container
    local target=line(container)
    ui.toFleet=button(target,"< Back to fleet",backToFleet)
    ui.metricsButton=button(target,"Metrics",function()
        if s.target then browse("metrics") end
    end)
    make("Control",target).size_flags_horizontal=3
    shadeText(ui.toFleet,"sky")
    ui.style=button(target,"Auto",function()
        s.chartStyle=wrap(s.chartStyle+1,#config.chartStyles)
    end)
    hint(ui.style,"Chart style for this save. Click to cycle Auto, Bars, Lines and Steps.\nAuto uses bars for one series and steps for comparisons.")
    ui.pin=button(target,"Pin",function()
        if s.pin then s.pin=nil else s.pin=s.target end
    end)
    ui.pin.tooltip_text="Pin a reference, then open another target with the same metric"
    local identity=line(container)
    ui.device=label(identity)
    ui.copyAddress=button(identity,"Copy",function()
        setText(ui.copyAddress,sampling.copyAddress(s.target) and "Copied" or "Failed")
        ui.copyUntil=s.tick+90
    end)
    hint(ui.copyAddress,"Add this device to the game clipboard.\nChoose its network or hardware address there.")
    ui.deviceInfo=label(container)
    -- A wrapped, clipped Godot Label can shrink to a single pixel in a VBox.
    ui.deviceInfo.clip_text=false
    ui.deviceInfo.autowrap_mode=2
    ui.deviceInfo.custom_minimum_size=size(0,(ui.dataSize or 14)+5)
    dataFont(ui.deviceInfo)
    shadeText(ui.deviceInfo,"quiet")
    dataFont(ui.device,4)
    if not ui.mono then call(ui.device,"add_theme_font_size_override","font_size",18) end
    shadeText(ui.device,"sea")
    ui.range=button(target,"4h",function()
        s.bin=({[1]=2,[2]=6,[6]=1})[s.bin]
    end)
    hint(ui.range,"Cycle all device charts through 4h, 8h and 24h.")
    local detailScroll=make("ScrollContainer",container)
    ui.detailScroll=detailScroll
    detailScroll.size_flags_vertical=3
    local detail=make("VBoxContainer",detailScroll)
    detail.size_flags_horizontal=3
    local function plot(parent,overlay)
        local box=make("Control",parent)
        if overlay then
            fill(box)
            box.mouse_filter=2
            box.visible=false
        else box.custom_minimum_size=size(150,54) end
        local layer=make("Control",box)
        fill(layer)
        layer.mouse_filter=2
        layer.visible=false
        local p={box=box,segments={},joins={},last={},stroke=overlay and 1.3 or 1.8,paired=false,
            tx={box=layer,segments={},joins={},last={},stroke=overlay and 2 or 2.6}}
        local function stroke(trace)
            local node=make("ColorRect",trace.box)
            local rgb=trace.rgb
            tint(node,rgb[1],rgb[2],rgb[3])
            node.visible=false
            node.pivot_offset=size(0,trace.stroke/2)
            return node
        end
        p.makeStroke,p.tx.makeStroke=stroke,stroke
        p.rgb=overlay and {.76,.57,1} or {.23,.78,.84}
        p.tx.rgb=overlay and {1,.5,.76} or {1,.68,.28}
        for i=1,W do
            p.segments[i]=stroke(p)
            p.tx.segments[i]=stroke(p.tx)
            if i%5==0 then coroutine.yield() end
        end
        box.connect("resized",bind(function()
            p.width,p.tx.width=nil,nil
            s.dirty=true
        end))
        local marker=make("ColorRect",box)
        tint(marker,.94,.40,.38)
        marker.mouse_filter=2
        marker.visible=false
        marker.anchor_right=1
        marker.offset_right=0
        p.marker=marker
        return p
    end
    ui.cards={}
    call(detail,"add_theme_constant_override","separation",6)
    for i=1,5 do
        local group=band(detail,.15,.18,.19)
        local pad=make("MarginContainer",group)
        for _,side in ipairs({"left","right","top","bottom"}) do
            call(pad,"add_theme_constant_override","margin_"..side,6)
        end
        local body=make("VBoxContainer",pad)
        local card={group=group}
        local heading=line(body)
        card.title=label(heading)
        card.limit=make("Label",heading)
        dataFont(card.limit)
        shadeText(card.limit,"quiet")
        dataFont(card.title,1)
        local values=line(body)
        card.now=make("Label",values)
        dataFont(card.now)
        card.stats=label(values)
        card.stats.horizontal_alignment=2
        dataFont(card.stats)
        shadeText(card.stats,"quiet")
        card.plot=plot(band(body,.085,.115,.13))
        if i==1 then
            ui.refPlot=plot(card.plot.box,true)
            ui.refRow=line(body)
            ui.refTitle=label(ui.refRow)
            dataFont(ui.refTitle)
            shadeText(ui.refTitle,"lilac")
            ui.refTx=make("Label",ui.refRow)
            dataFont(ui.refTx)
            shadeText(ui.refTx,"pink")
        end
        local axis=line(body)
        card.axis={}
        for j=1,3 do
            local tick=label(axis)
            tick.horizontal_alignment=j-1
            dataFont(tick,-1)
            shadeText(tick,"quiet")
            card.axis[j]=tick
        end
        ui.cards[i]=card
    end
    coroutine.yield()
    ui.installTile=function(grid)
        ui.grid,ui.gridID=grid,id(grid)
        local tile=button(grid,"",function()
            ui.homeID=id(get(ui.pane,"current_foreground_app"))
            s.refresh=true
            show(true)
            inset()
        end,"tileCallback")
        ui.launch,ui.tileID=tile,id(tile)
        tile.name="BigBeagle"
        tile.flat=true
        tile.tooltip_text="Big Beagle - network and program monitoring"
        tile.custom_minimum_size=size(104,106)
        tile.mouse_default_cursor_shape=2
        mark(tile,false)
        local title=make("Label",tile)
        fill(title)
        title.anchor_top=.79
        title.horizontal_alignment=1
        title.mouse_filter=2
        title.text="Big Beagle"
        log("desktop tile attached: index="..tostring(call(tile,"get_index"))..
            " grid="..tostring(get(grid,"name")))
    end
    ui.installTile(ui.grid)
    inset()
    layout()
    browse("fleet")
    ui.ready=true
    show(false)
    log("Big Beagle 0.2.0 mounted: desktop tile"..
        ", title="..(ui.font and "Tower Link" or "inherited")..
        ", data="..(ui.face or "inherited"))
end
local function cleanup()
    if ui.launch then call(ui.launch,"queue_free") end
    call(ui.root,"queue_free")
    for k in pairs(ui) do ui[k]=nil end
    s.callbacks={}
end

return {
    colors=colors,
    mount=mount,
    render=render,
    diagnostics=diagnostics,
    layout=layout,
    flushColors=flushColors,
    syncApp=syncApp,
    cleanup=cleanup,
    choose=choose,
    hostPages=hostPages,
    browse=browse,
    backToFleet=backToFleet,
    tone=tone,
    fullTone=fullTone,
    percent=percent,
    fixedWidth=fixedWidth,
}
