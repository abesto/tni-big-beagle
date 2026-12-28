local rx="port1 rx / min"
writer(dev,s.slot,dev.now)(rx,42)
s.key=rx
choose(dev)
render()
ui.pin.press()
ui.toFleet.press()
local other=s.byID.L10
choose(other)
render()
assert(s.pin==dev and ui.cards[1].key=="Traversals / tick")
writer(other,s.slot,other.now)(rx,23)
render()
assert(ui.cards[1].key==rx and ui.refPlot.tx.box.visible)
