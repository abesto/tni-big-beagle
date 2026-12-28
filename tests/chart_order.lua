local tx,rx,other="port1 tx / sample","port1 rx / sample","port2 tx / sample"
dev.kind="Routers"
dev.series,dev.names,dev.now={},{},{}
local put=writer(dev,s.slot,dev.now)
put(BW,20)
put(tx,10)
put(rx,5)
choose(dev)
render()
assert(ui.cards[2].key==tx and ui.cards[2].plot.paired)

local txPlot,rxPlot=ui.cards[2].plot.tx,ui.cards[2].plot
local txHistory,rxHistory=txPlot.data,rxPlot.data
put(rx,90)
put(tx,1)
put(other,120)
render()
assert(ui.cards[2].key==tx and ui.cards[2].stats.text:find("TX 1 "))
assert(ui.cards[2].now.text:find("RX 90 "))
assert(ui.cards[3].key==other and not ui.cards[4].key)
assert(ui.cards[3].now.text:find("RX %-%-"))
assert(rxPlot.scale==90 and txPlot.scale==90 and not rxPlot.marker.visible)
assert(rxPlot.segments[48].offset_top<txPlot.segments[48].offset_top)
assert(rxPlot.segments[48].tooltip_text:find("RX") and txPlot.segments[48].tooltip_text:find("TX"))
assert(txPlot.data==txHistory and txHistory.peak==10)
assert(rxPlot.data~=rxHistory and rxPlot.data.peak==90)
local oldTime=rxPlot.segments[48].tooltip_text
s.minute=s.minute+1
render()
assert(rxPlot.segments[48].tooltip_text~=oldTime)
ui.range.press()
assert(txPlot.data~=txHistory and txPlot.bin==s.bin)
ui.metricsButton.press()
ui.back.press()
assert(ui.cards[2].key==tx and ui.cards[2].plot.paired)

put("port3 tx / sample",200)
render()
put("port4 tx / sample",300)
render()
assert(ui.cards[5].key=="port4 tx / sample")
ui.toFleet.press()
choose(dev)
render()
assert(ui.cards[2].key=="port4 tx / sample")
s.key=rx
choose(dev)
render()
assert(ui.cards[1].key==rx)
assert(ui.cards[1].plot.tx.data.peak==10 and ui.cards[1].plot.data.peak==90)
s.pin=s.byID.L10
local pinnedPut=writer(s.pin,s.slot,s.pin.now)
pinnedPut(tx,150)
render()
assert(ui.refPlot.box.visible and ui.refPlot.tx.box.visible)
assert(ui.refPlot.scale==150 and ui.cards[1].plot.scale==150)
assert(not ui.refPlot.segments[48].visible and ui.refPlot.tx.segments[48].visible)
s.key=BW
choose(dev)
render()
assert(not ui.refPlot.tx.box.visible and ui.refPlot.marker.visible)
assert(not ui.cards[1].plot.tx.box.visible and ui.cards[1].plot.marker.visible)
