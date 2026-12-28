local fullTone=display.fullTone
assert(fullTone(nil,0,false)=="quiet" and fullTone(0,10,true)=="quiet")
for _,programs in ipairs({false,true}) do
    assert(fullTone(1,4,programs)==fullTone(5,20,programs))
    local last=1.1
    for _,count in ipairs({1,5,10,25,50,75,100}) do
        local rgb=colors[fullTone(count,100,programs)]
        assert(rgb[2]<last)
        last=rgb[2]
    end
end
local function checkHover()
    local r=ui.rows[1]
    assert(r.name.text:sub(1,1)~=">" and r.name.mouse_filter==1)
    assert(not r.hover.visible and r.hover.mouse_filter==2)
    r.hit.mouse_entered()
    assert(r.hover.visible and r.reading.mouse_filter==1 and r.reading.tooltip_text)
    r.hit.mouse_exited()
    assert(not r.hover.visible)
end
checkHover()
assert(ui.rows[1].cells[2].text=="8 / 40")
assert(ui.sorters[3].tooltip_text:find("installed capacity"))
assert(ui.sorters[6].tooltip_text:find("wasted"))
assert(percent(99.99)==">99%" and percent(nil)=="--")
ui.sorters[3].press()
assert(s.list[1].link)
ui.sorters[3].press()
assert(s.list[1]==dev)
ui.tableScroll.size={x=285,y=188}
ui.rows[1].line.size={x=285,y=28}
render()
assert(s.pageSize==6 and not ui.sorters[2].visible and ui.sorters[3].visible)
s.views[2].sort=6
ui.programTab.press()
assert(s.sort==3 and not ui.sorters[6].visible)
ui.networkTab.press()
ui.tableScroll.size={x=445,y=640}
render()
assert(s.pageSize==20 and ui.sorters[5].visible and not ui.sorters[6].visible)
assert(ui.horizon.visible and ui.horizon.text=="Range 1h")
do
    local old=s.slot
    local host={series={},names={},tags={}}
    for _,age in ipairs({2016,2015,288,287,144,143,36,35,12,11,0}) do
        local put=writer(host,old-age,{})
        put(BW,20)
        put(BW,100+age)
        put(BW,0)
        put("dns output %",0)
    end
    for i,label in ipairs({"1h","3h","12h","1d","1w"}) do
        assert(ui.horizon.text=="Range "..label)
        local peak,f,n=recent(host)
        assert(peak==99+horizons[i][2] and f==2*i and n==f)
        local _,pf,pn=recent(host,"dns output %")
        assert(pf==0 and pn==n)
        ui.horizon.press()
    end
    assert(ui.sorters[4].text=="Peak")
    local test={}
    for slot=1,4100 do observe(test,BW,slot,5000-slot) end
    s.slot=4100
    for i,h in ipairs(horizons) do
        s.horizon=i
        local peak,f,n=recent(test)
        assert(peak==899+h[2] and f==h[2] and n==f)
    end
    s.horizon=1
    observe(test,BW,4100,6000)
    assert(recent(test)==6000)
    s.slot=4112
    assert(recent(test)==nil)
    s.slot=old+12
    assert(coverage(host,BW)==nil)
    s.slot=old
end
ui.lines.press()
assert(s.pageSize==8)
for i=1,4 do ui.lines.press() end
assert(s.pageSize==20)
ui.tableScroll.size={x=700,y=1550}
render()
assert(s.pageSize==36 and ui.sorters[6].visible)
ui.rows[1].hit.press()
assert(ui.detail.visible and ui.cards[1].now.text:find("Now 8 / 40"),logs[#logs])
assert(ui.heading.text=="BIG BEAGLE  /  DEVICE" and not ui.device.press)
advance(12)
assert(ui.cards[1].now["self_modulate:r"]==colors.sea[1])
ui.metricsButton.press()
assert(ui.back.visible and ui.heading.text=="BIG BEAGLE  /  METRICS")
ui.back.press()
assert(s.mode=="chart" and s.target==dev)
assert(math.abs(ui.cards[1].plot.segments[48].offset_top-340*.8)<.001)
assert(ui.cards[1].title.tooltip_text:find("8 / 40") and ui.cards[1].title.tooltip_text:find("20%% used"))
assert(ui.cards[1].key=="Traversals / tick" and ui.cards[1].limit.text=="Nominal 40")
assert(ui.cards[2].key=="USE dns" and ui.cards[2].now.text=="Now 3")
assert(#ui.cards==5 and not ui.mainPlot and not ui.moreRows)
for _,card in ipairs(ui.cards) do assert(not card.title.press and not card.focus) end
assert(ui.cards[1].stats.tooltip_text:find("slots observed") and s.key=="Traversals / tick")

assert(dev.now["USE dns"]==3)
port.total_tx_since_up=22
advance(120)
assert(dev.n==1)
state.game_time_str="12:01"
timer.time_left=1.9
advance(2)
assert(dev.rates["port1 tx / min"]==12)
assert(dev.now["dns [1] process_load"]==13 and dev.now["Device current_load"]==2)
ui.toFleet.press()
ui.programTab.press()
assert(s.programs and s.filter=="Servers" and #s.list==1)
checkHover()
assert(ui.rows[1].item.heading and ui.rows[1].band.visible and ui.rows[1].name.text:find("R5"))
assert(ui.sorters[2].text=="Load" and ui.rows[2].cells[2].text=="13" and ui.rows[2].reading.text=="75%")
assert(ui.rows[2].cells[4].text=="75%*" and ui.rows[2].cells[5].text=="0/1")
ui.rows[1].hit.press()
assert(s.target==dev and s.key=="Traversals / tick" and ui.cards[2].key=="dns [1] process_load")
ui.toFleet.press()
ui.rows[2].hit.press()
assert(s.target==dev and s.key=="dns [1] process_load" and ui.cards[1].title.text=="dns [1] load")
ui.toFleet.press()
ui.networkTab.press()
assert(not s.programs and s.filter=="All")
ui.rows[1].hit.press()
port.total_tx_since_up=1
state.game_time_str="12:05"
advance(3)
assert(not dev.rates["port1 tx / min"])
port.up_timestamp=9
timer.time_left=2
advance(2)
assert(not dev.rates["port1 rx / min"])
ui.metricsButton.press()
ui.search.text="process_load"
advance(12)
assert(#s.list==1)
checkHover()
assert(ui.rows[1].name.tooltip_text:find("Raw game counter"))
ui.rows[1].hit.press()
assert(s.key=="dns [1] process_load")
s.key=BW
ui.pin.press()
ui.toFleet.press()
ui.search.text="link"
advance(12)
ui.rows[1].hit.press()
assert(s.target.link and ui.refPlot.box.visible and s.pin==dev)
assert(s.target.network[BW]==10 and s.target.now["Link peak ratio"]==0.6)
ui.scan.press()
advance(6)
assert(s.byID.D9==dev and dev.n>=4)
c.nbw_used_last_tick=40
state.game_time_str="12:10"
advance(3)
c.nbw_used_last_tick=0
state.game_time_str="12:25"
advance(3)
local a=chart(dev,BW)
assert(a.n==4 and a.full==1 and a.peak==100 and a.p95==100 and a.avg==35)
assert(a.bins[48]==0 and not a.bins[47])
ui.range.press()
assert(s.bin==2 and chart(dev,BW).peak==100)
ui.range.press()
assert(s.bin==6)
state.game_time_str="23:59"
advance(3)
state.n_days=17
state.game_time_str="00:00"
advance(3)
assert(chart(dev,BW).n==6)
state.game_time_str="12:11"
advance(4)
assert(chart(dev,BW).peak==0)
for i=1,105 do
    fleet[#fleet+1]=ro{device_hardware_class=2,logic_controller=ro(c),product_name="Router "..i,
        get_instance_id=function() return i+20 end}
end
scan()
advance(160)
assert(#s.targets==107)
for _,t in ipairs(s.targets) do assert(t.n>0 and t.detailSlot) end
-- Advance 5 in-game minutes every 20 callbacks. Each fleet sweep takes 18.
for i=1,12 do
    state.game_time_str=string.format("%02d:%02d",13+math.floor(i/12),i*5%60)
    advance(20)
    for _,t in ipairs(s.targets) do assert(t.slot==s.slot) end
end
ui.toFleet.press()
assert(not s.target and s.query=="link" and #s.list==1)
ui.search.text=""
advance(12)
assert(#s.list==107 and s.pages==math.ceil(107/s.pageSize))
s.page=2
render()
ui.tableScroll.scroll_vertical=12
ui.rows[1].hit.press()
ui.toFleet.press()
advance(1)
assert(s.page==2 and ui.tableScroll.scroll_vertical==12 and not s.target)
s.filter="Routers"
browse("fleet")
render()
assert(#s.list==105)
local other={release_name="dns",produce_factor=20,produced_last_tick=0}
local traffic={release_name="inspector",require_user_traffic=true,produce_factor=1,produced_last_tick=9}
local firmware={release_name="kernel",cpu_load=2}
s.fields.inspector={"produced_last_tick"}
c.running_programs=arr(p,other,traffic,firmware)
s.reads=0
network(dev,s.slot)
sample(dev,s.slot)
ui.programTab.press()
assert(#s.list==3 and s.list[1].host==dev)
assert(s.hostCount==1 and ui.rows[1].item.heading)
assert(ui.rows[2].name.text=="    dns" and ui.rows[3].name.text=="    dns #2")
local first={host=dev,name="dns-lite"}
local second={host=dev,name="dns-server"}
local third={host=s.byID.D21,name="dns-server"}
local pages,hosts=hostPages({first,third,second},3)
assert(hosts==2 and #pages==2 and #pages[1]==3 and pages[1][2]==first and pages[1][3]==second)
assert(pages[2][1].host==third.host and pages[2][2]==third)
assert(#hostPages({first,third,second},1)==2)
ui.groupToggle.press()
assert(not s.groups and not ui.rows[1].item.heading and ui.rows[1].reading.text=="75%")
assert(ui.rows[2].reading.text=="0%" and ui.rows[2].name.text:find("#2"))
assert(ui.rows[3].reading.text=="--" and ui.rows[3].cells[2].text=="--")
ui.rows[3].hit.press()
assert(s.key=="inspector [1] produced_last_tick")
ui.toFleet.press()
ui.allPrograms.press()
assert(#s.list==4)
ui.sorters[3].press()
assert(ui.rows[1].reading.text=="0%")
ui.networkTab.press()
assert(s.filter=="Routers" and #s.list==105)
ui.programTab.press()
assert(s.filter=="Servers" and not s.desc)
ui.networkTab.press()
s.target=s.byID.L10
c.running_programs=arr(p)
-- Priorities change when the active target changes, without duplicate work.
resetWorker()
local bg=s.byID.D21
enqueue("bg","detail",bg)
enqueue("bg","detail",bg)
enqueue("front","detail",s.target)
assert(#s.jobs==2 and not take(100,false))
assert(take(220,false).key=="front")
s.workTick=s.workTick+192
enqueue("new","sweep")
assert(take(220,false).key=="bg")
resetWorker()
-- A full-sized device should trigger backoff through the worker itself.
local ports={}
for i=1,16 do ports["p"..i]=port end
c.network_ports=dict(ports)
c.use_stack=dict{a=1,b=2,c=3,d=4,e=5,f=6,g=7,h=8,i=9,j=10,k=11,l=12}
local programs=arr()
for i=1,12 do programs[i]=p end
c.running_programs=programs
for i=1,3 do
    enqueue("heavy","detail",bg)
    s.reads=0
    s.workTick=s.workTick+1
    worker(0)
    assert(s.reads>=SOFT*.8 and s.reads<=SOFT,s.reads)
end
assert(s.stride==2)
local revisited=false
for i=1,20 do
    port.total_rx_since_up=port.total_rx_since_up+1
    s.reads=65
    s.minute=s.minute+1
    sample(bg,s.slot)
    for key,v in pairs(bg.rates) do
        if key:find(" rx / min") and v==1 then revisited=true end
    end
end
assert(revisited,"No port deltas on partial passes")
for i=1,12 do adjust(true) end
assert(s.stride==8)
for i=1,180 do adjust(false) end
assert(s.stride==1)
resetWorker()
gone=true
scan()
advance(4)
assert(#s.targets==1 and not s.pin)
local old=ui.root
local previousExit=exitHook
deny=true
on_game_state_ready()
advance(5)
previousExit()
assert(old.freed and ui.failed and s.targets[1].n>0 and oslayer.screen.children[2].freed)
exitHook()
assert(not s.active)
on_game_state_ready()
advance(5)
state.game_time_str=nil
wallMs=wallMs+tickMs
on_game_tick()
assert(not s.active)
-- Desktop tiles must work without loading scripts or building native scenes.
deny=false
state.game_time_str="15:12"
local pane,grid,screen=node(),node(),node()
oslayer.screen=screen
screen.main_control=pane
screen.global_position={y=51}
pane.global_position={y=108}
pane.launcher_container=grid
local font={}
themeMono={get_string_size=function(str) return {x=#str*8} end}
local fonts={get_node_count=function() return 1 end,get_node_property_count=function() return 1 end,
    get_node_property_name=function() return "theme_override_fonts/font" end,
    get_node_property_value=function() return font end}
function loadv(path)
    if path:match("tower_link.tscn$") then return {get_state=function() return fonts end} end
    forbidden=true
    error("unexpected resource access")
end
on_game_state_ready()
advance(145)
assert(not forbidden and ui.launch.parent==grid and not ui.open,table.concat(logs," / "))
assert(ui.heading.usedFont==font and ui.rows[1].name.usedFont==themeMono)
assert(ui.rows[1].reading.usedFont==themeMono and ui.cards[1].now.usedFont==themeMono)
assert(ui.device.usedFont==themeMono and ui.device.fontSize>ui.cards[1].stats.fontSize)
assert(ui.cards[1].title.usedFont==themeMono and ui.cards[1].title.parent.parent.parent.margin_left==6)
for _,control in ipairs({ui.toFleet,ui.metricsButton,ui.pin,ui.range,ui.search,ui.sorters[4],
        ui.horizon,ui.filterButtons[1].button,ui.lines,ui.quit}) do
    assert(control.usedFont==font and control.fontSize==16)
end
assert(ui.cards[1].stats.usedFont==themeMono and ui.refTitle.usedFont==themeMono)

assert(ui.launch.flat and ui.launch.children[1].offset_right==38)
assert(ui.launch.name=="BigBeagle" and ui.launch.children[2].text=="Big Beagle")
assert(ui.launch.tooltip_text:find("Big Beagle"))
assert(ui.panel.offset_top==54)
ui.launch.press()
advance(12)
assert(ui.open and ui.panel.offset_top==54 and ui.heading.text=="BIG BEAGLE  /  FLEET")
ui.quit.press()
assert(not ui.open)
ui.launch.press()
local app=node()
app.get_instance_id=function() return 40 end
pane.current_foreground_app=app
advance(6)
assert(not ui.open)
local handlers=#s.callbacks
local oldTile=ui.launch
oldTile.is_inside_tree=function() return false end
advance(60)
assert(ui.launch~=oldTile and ui.launch.parent==grid and oldTile.freed)
oldTile.press()
assert(not ui.open and #s.callbacks==handlers)
assert(not forbidden)
loadv=nil
themeMono={get_string_size=function(str) return {x=str:find("i") and 30 or 90} end}
pane.current_foreground_app=nil
on_game_state_ready()
advance(145)
assert(ui.ready and not ui.native and ui.launch.parent==grid and ui.heading.usedFont==nil)
ui.launch.press()
assert(ui.open and ui.panel.offset_top==54 and not ui.mono)
ui.quit.press()
assert(not ui.open and ui.launch.visible~=false)
-- A system face only runs with explicit class permission. Use a smaller
-- size when a ten-character number would clip at the preferred size.
local origCreate=create_node
local system={get_string_size=function(str,align,width,px)
    assert(align==0 and width==-1)
    return {x=#str*(px==12 and 8 or 9)}
end, get_font_name=function() return "Consolas" end}
Array={create=function() return {append=table.insert} end}
Mod={is_allowed_class=function(k) return k=="SystemFont" end}
function create_node(k,name)
    if k=="SystemFont" then return system end
    return origCreate(k,name)
end
on_game_state_ready()
advance(155)
assert(ui.ready and ui.mono==system and ui.rows[1].reading.fontSize==12)
assert(system.font_names[1]=="Cascadia Mono" and ui.face:find("Consolas"))
Mod.is_allowed_class=function() return false end
Mod.is_allowed_resource=function(path) return path:find("net_shell.tscn")~=nil end
local shellFont={get_string_size=function(str) return {x=#str*7} end}
fonts.get_node_property_value=function() return shellFont end
function loadv(path)
    if path:find("net_shell.tscn") then return {get_state=function() return fonts end} end
end
on_game_state_ready()
advance(155)
assert(ui.ready and ui.mono==shellFont and ui.face:find("NetShell"))
assert(not fixedWidth({get_string_size=function(str) return {x=str:find("0") and 75 or 80} end},13))
-- Even with native registration available, only attach a private desktop button.
do
    local unexpected=0
    pane.setup_launcher=function() unexpected=unexpected+1 end
    pane.show_home=function() unexpected=unexpected+1 end
    Mod.is_allowed_resource=function() return true end
    function loadv(path)
        if not path:match("tower_link.tscn$") and not path:match("net_shell.tscn$") then
            unexpected=unexpected+1
        end
    end
    on_game_state_ready()
    advance(155)
    assert(ui.ready and ui.launch.flat and ui.launch.parent==grid and ui.root.parent==screen)
    local tile,root=ui.launch,ui.root
    local series=s.targets[1].series
    for i=1,3 do
        tile.press()
        assert(ui.open and ui.panel.visible and ui.panel.offset_top==54)
        ui.quit.press()
        advance(15)
        assert(not ui.open and not ui.panel.visible and ui.launch==tile and s.targets[1].series==series)
    end
    on_game_state_ready()
    advance(155)
    tile.press()
    assert(tile.freed and root.freed and not ui.open and ui.launch~=tile)
    assert(unexpected==0)
end
oslayer.screen=node()
on_game_state_ready()
advance(120)
assert(ui.failed and not ui.launch and s.targets[1].n>0)
assert(not mutated)
for _,msg in ipairs(logs) do assert(not msg:find("UI callback:") and not msg:find("stopped:"),msg) end
