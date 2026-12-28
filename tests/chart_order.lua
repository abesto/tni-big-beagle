local tx,rx,other="port1 tx / sample","port1 rx / sample","port2 tx / sample"
dev.kind="Routers"
dev.series,dev.names,dev.now={},{},{}
local put=writer(dev,s.slot,dev.now)
put(BW,20)
put(tx,10)
put(rx,5)
choose(dev)
render()
assert(ui.cards[2].key==tx and ui.cards[3].key==rx)

local txPlot,rxPlot=ui.cards[2].plot,ui.cards[3].plot
local txHistory,rxHistory=txPlot.data,rxPlot.data
put(rx,90)
put(tx,1)
put(other,120)
render()
assert(ui.cards[2].key==tx and ui.cards[2].now.text=="Now 1")
assert(ui.cards[3].key==rx and ui.cards[3].now.text=="Now 90")
assert(ui.cards[4].key==other)
assert(txPlot.data==txHistory and txHistory.peak==10)
assert(rxPlot.data~=rxHistory and rxPlot.data.peak==90)
local oldTime=rxPlot.bars[48].tooltip_text
s.minute=s.minute+1
render()
assert(rxPlot.bars[48].tooltip_text~=oldTime)
ui.range.press()
assert(txPlot.data~=txHistory and txPlot.bin==s.bin)
ui.metricsButton.press()
ui.back.press()
assert(ui.cards[2].key==tx and ui.cards[3].key==rx)

put("port3 tx / sample",200)
render()
put("port4 tx / sample",300)
render()
assert(ui.cards[5].key=="port3 tx / sample")
ui.toFleet.press()
choose(dev)
render()
assert(ui.cards[2].key=="port4 tx / sample")
s.key=rx
choose(dev)
render()
assert(ui.cards[1].key==rx)
