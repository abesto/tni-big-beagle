local tr="Traversals / tick"
dev.kind="Switches"
ui.rows[1].hit.press()
assert(ui.cards[1].key==tr and ui.cards[1].now.text=="Now 8 / 40")
for _,card in ipairs(ui.cards) do assert(card.key~=BW) end
s.key=BW
render()
assert(ui.cards[1].key==BW)
for _,card in ipairs(ui.cards) do assert(card.key~=tr) end

dev.kind="Routers"
s.key=BW
choose(s.byID.L10)
render()
assert(ui.cards[1].key==BW and ui.cards[2].key==tr)
choose(dev)
render()
assert(ui.cards[1].key==BW and ui.cards[2].key==tr)
