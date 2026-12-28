local function blank()
    return setmetatable({},{__index={get=function(self,key,default)
        return rawget(self,key) or default
    end}})
end
local function snapshot()
    local data=blank()
    on_save_export(data)
    assert(type(data.bb_settings_v1)=="string" and #data.bb_history_v3<=config.saveBytes)
    return data
end
local function clock(m)
    state.game_time_str=string.format("%02d:%02d",math.floor(m/60),m%60)
end
local function host(hw,uid,used)
    local ctl={hardware_address=hw,installed_nbw=40,nbw_used_last_tick=used,
        running_programs=arr(p),nw_or_hw_addr="@dns"}
    return ro{device_hardware_class=7,logic_controller=ro(ctl),product_name="R5",
        get_instance_id=function() return uid end}
end
c.hardware_address="BB0"
oslayer.screen=node()
oslayer.screen.main_control={launcher_container=node()}
on_game_state_ready()
on_save_import(blank())
advance(150)
assert(ui.ready and s.targets[1].identity)
ui.launch.press()
ui.horizon.press()
ui.programTab.press()
ui.groupToggle.press()
s.manual,s.bin=16,2
local first=snapshot()
clock(725)
c.nbw_used_last_tick=40
advance(18)
clock(735)
c.nbw_used_last_tick=12
advance(18)
local later=snapshot()
assert(first.bb_history_v3~=later.bb_history_v3)
