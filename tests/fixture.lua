local wallMs,tickMs=0,200
-- LuaJIT Support 0.2.1 exports the GDObject userdata metatable as Object.
local prototype=newproxy(true)
Object=getmetatable(prototype)
local released,invalid=0,0
local freed=setmetatable({},{__mode="k"})
Object.__name="GDObject"
Object.__gc=function(o)
    if freed[o] then
        invalid=invalid+1
        error("Attempt to index object that is no longer valid.")
    end
    released=released+1
end
local monotonic={get_ticks_msec=function() return wallMs end}
Time=monotonic
Engine={}
local function arr(...)
    local a={...}
    function a:size() return #self end
    function a:get(i) return self[i+1] end
    return a
end
local function dict(t)
    local ks=arr()
    for k in pairs(t) do ks[#ks+1]=k end
    return {keys=function() return ks end, get=function(_,k) return t[k] end}
end
local function ro(t)
    return setmetatable({}, {__index=t,__newindex=function() mutated=true; error("mutation") end})
end
local function node()
    local t={size={x=510,y=340},children={}}
    t.add_child=function(o) table.insert(t.children,o) o.parent=t end
    t.get_parent=function() return t.parent end
    t.reparent=function(o) t.parent=o end
    t.add_theme_constant_override=function(k,v) t[k]=v end
    t.add_theme_font_override=function(k,f) t.usedFont=f end
    t.add_theme_font_size_override=function(k,v) t.fontSize=v end
    t.get_theme_font=function(k,kind)
        assert(k=="mono_font" and kind=="RichTextLabel")
        return themeMono
    end
    t.queue_free=function() t.freed=true end
    t.connect=function(sig,cb) if sig=="pressed" then t.press=cb else t[sig]=cb end return 0 end
    t.set_indexed=function(k,v) t[k]=v end
    t.get_indexed=function(k) return t[k] end
    return t
end
function create_node(class,name)
    if deny and class=="ScrollContainer" then error("blocked") end
    return node()
end
Vector2={create=function() return {} end}
Callable={create=function(f) return f end}
local p={cpu_load=6,release_name="dns",get_instance_id=function() return 88 end,
    produce_factor=20,produced_last_tick=15,process_load=13,
    get_property_list=function() return arr(dict{name="process_load"},dict{name="produced_last_tick"}) end}
local port={total_tx_since_up=10,total_rx_since_up=14,up_timestamp=4}
local timer={time_left=1}
local c={tick_timer=timer,installed_nbw=40,nbw_used_last_tick=8,current_load=2,cpu_load=7,
    running_programs=arr(ro(p)),network_ports=dict{port1=ro(port)},use_stack=dict{dns=3}}
local d=ro{device_hardware_class=7,logic_controller=ro(c),product_name="R5",
    get_instance_id=function() if not gone then return 9 end end}
local link=ro{get_instance_id=function() return 10 end,link_descript="F024-F025",controller=ro{nw_or_hw_addr="65482",nbw_used_last_tick=8},installed_nbw=80,peak_load_ratio=0.6}
local oslayer={}
local exitHook
local state={game_time_str="12:00",n_days=16,mobile_os_cvl=oslayer,link_controller=ro{links=arr(link)},
    connect=function(sig,cb) assert(sig=="tree_exiting") exitHook=cb return 0 end}
local world=ro(state)
local fleet=arr(d)
ModApiV1={get_devices=function() return gone and arr() or fleet end,
    get_game_world=function() return world end}
local logs={}
function print(x) logs[#logs+1]=x end
