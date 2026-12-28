ui.rows[1].hit.press()
state.game_time_str="12:04"
advance(20)
assert(ui.cards[1].plot.segments[48].tooltip_text:find("12:04"))
ui.metricsButton.press()
ui.search.text="cpu_load"
advance(20)
gone=true
scan()
advance(2)
assert(not s.target and ui.heading.text:find("FLEET"))
ui.metricsButton.press()
advance(28)
assert(s.mode=="fleet" and s.query=="" and ui.search.text=="" and #s.list==1)
assert(not s.origin and ui.search.placeholder_text=="Find model or @address")
