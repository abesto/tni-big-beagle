fleet[2]=ro{device_hardware_class=4,product_name="FireWatch ES4A",
    logic_controller=ro{hardware_address="FW1",installed_nbw=52,nbw_used_last_tick=13},
    get_instance_id=function() return 44 end}
on_save_import(blank())
advance(160)
if not ui.open then ui.launch.press() end
local function selectFilter(kind)
    for _,f in ipairs(ui.filterButtons) do
        if f.kind==kind then f.button.press() return end
    end
    error("Missing filter "..kind)
end
local fw=s.byID.D44
assert(fw.kind=="Firewalls" and s.filter=="Network" and #s.list==2)
selectFilter("All")
assert(#s.list==3)
selectFilter("Routers")
assert(#s.list==0)
selectFilter("Switches")
assert(#s.list==0)
selectFilter("Firewalls")
assert(#s.list==1 and s.list[1]==fw)
local data=snapshot()
on_save_import(data)
advance(160)
render()
assert(s.filter=="Firewalls" and #s.list==1 and s.list[1]==s.byID.D44)
ui.rows[1].hit.press()
assert(ui.cards[1].key=="Traversals / tick" and ui.cards[1].now.text=="Now 13 / 52")
