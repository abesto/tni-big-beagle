on_game_state_ready()
advance(4)
assert(not ui.ready)
oslayer.screen=node()
oslayer.screen.main_control={launcher_container=node()}
advance(130)
assert(ui.ready,table.concat(logs," / "))
local dev=s.byID.D9
assert(dev.n==1 and s.byID.L10.n==1)
ui.launch.press()
assert(not s.target and not ui.resume and ui.heading.text:find("FLEET"))
choose(nil)
assert(s.mode=="fleet")
assert(tone(BW,90)=="amber" and tone(BW,100)=="coral")
assert(tone("dns output %",100)=="lilac" and tone(BW,nil)=="quiet")
assert(#s.list==1 and s.list[1].link and not s.programs)
assert(s.list[1].short=="F024-F025" and not s.list[1].title:find("65482"))
s.filter,s.refresh="All",true
render()
assert(ui.browser.visible and #s.list==2 and ui.rows[1].reading.text=="20%")
ui.statusButton.press()
assert(ui.status.visible and ui.status.text:find("queued") and ui.status.text:find("2 targets"))
ui.statusButton.press()
assert(not ui.status.visible and ui.rows[1].cells[4].tooltip_text:find("1/12 slots"))
local originalSlot=s.slot
s.slot=s.slot+2
render()
assert(ui.rows[1].reading.text=="old" and ui.rows[1].reading.tooltip_text:find("Stale"))
s.slot=originalSlot
render()
