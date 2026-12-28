local device=ro{get_instance_id=d.get_instance_id,logic_controller=ro(c),
    current_floor_num=0,warranty_period_remaining=5,condition=0,asset_registration_day=3}
c.hardware_address="AB12"
fleet=arr(device)
local copied
ModApiV1.get_base_ui=function()
    return ro{clipboard=ro{register_item=function(o,mode)
        assert(mode==0)
        copied=o
    end}}
end
choose(dev)
render()
assert(ui.deviceInfo.text=="F0  |  Warranty 5d  |  Normal  |  Max 40 trav/tick",ui.deviceInfo.text)
assert(ui.deviceInfo.tooltip_text:find("AB12") and ui.deviceInfo.tooltip_text:find("day 3"))
assert(ui.copyAddress.visible and not copied)
ui.copyAddress.press()
assert(copied==device and ui.copyAddress.text=="Copied")
copied=nil
fleet=arr(ro{get_instance_id=function() return 998 end})
ui.copyAddress.press()
assert(not copied and ui.copyAddress.text=="Failed")
fleet=arr(d)
choose(dev)
render()
assert(ui.deviceInfo.text=="Max 40 trav/tick" and ui.copyAddress.text=="Copy")
ModApiV1.get_base_ui=nil
ui.copyAddress.press()
assert(ui.copyAddress.text=="Failed")
local controller={get_sizings_by_type=function(kind)
    assert(kind==1)
    return arr(ro{title="Single Mode",link_installed_bw=20},ro{title="OM4",link_installed_bw=80})
end}
controller.links=arr(ro{get_instance_id=link.get_instance_id,link_controller=ro(controller),
    outlet_a=ro{link_type=1},installed_nbw=80,daily_cost=26,active=true})
state.link_controller=ro(controller)
choose(s.byID.L10)
render()
assert(ui.deviceInfo.text=="Fiber OM4  |  26/day  |  Max 80 trav/tick",ui.deviceInfo.text)
assert(not ui.copyAddress.visible)
exitHook()
