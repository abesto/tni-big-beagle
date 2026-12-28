local function open(key)
    s.key=key
    choose(dev)
    render()
    assert(ui.cards[1].key==key)
    return ui.cards[1]
end
local trace="test trace"
for age,v in pairs({[4]=0,[3]=10,[2]=5,[0]=3}) do
    writer(dev,s.slot-age,{})(trace,v)
end
local plot=open(trace).plot
local points=plot.segments
assert(ui.style.text=="Auto" and plot.style=="Bars")
assert(points[44].offset_bottom-points[44].offset_top==1)
ui.style.press()
assert(ui.style.text=="Bars")
ui.style.press()
assert(ui.style.text=="Lines" and plot.style=="Lines")
assert(points[45].rotation<0 and points[46].rotation>0)
assert(not points[47].visible and points[48].visible and points[48].rotation==0)
assert(points[48].offset_right-points[48].offset_left<4)
writer(dev,s.slot-2,{})(trace,10)
render()
assert(points[46].rotation==0)
plot.box.size={x=480,y=54}
plot.box.resized()
render()
assert(math.abs(points[46].offset_right-points[46].offset_left-10.7)<.001)
ui.style.press()
assert(ui.style.text=="Steps" and plot.style=="Steps")
assert(points[45].rotation==0 and plot.joins[45].visible)
assert(not plot.joins[48] and not points[47].visible)
assert(points[48].offset_right-points[48].offset_left==10)
ui.style.press()
assert(ui.style.text=="Auto" and plot.style=="Bars" and not plot.joins[45].visible)
local tr="Traversals / tick"
local card=open(tr)
assert(card.axis[1].text=="D16 08:05" and card.axis[2].text=="D16 10:05")
assert(card.axis[3].text=="D16 12:00")
ui.range.press()
assert(card.axis[1].text=="D16 04:05" and card.axis[2].text=="D16 08:05")
ui.range.press()
assert(card.axis[1].text=="D15 12:05" and card.axis[2].text=="D16 00:05")
s.minute=s.minute+2
render()
assert(card.axis[3].text=="D16 12:02")
ui.range.press()
assert(card.limit.text=="Nominal 40" and card.plot.scale==40)
local put=writer(dev,s.slot,dev.network)
put(tr,48)
render()
assert(card.limit.text=="Nominal 40" and card.plot.scale==48)
assert(card.plot.segments[48].offset_top==0)
assert(card.plot.marker.visible and card.plot.marker.anchor_top==1-40/48)
s.pin=s.byID.L10
render()
assert(ui.refPlot.box.parent==card.plot.box and ui.refPlot.style=="Steps" and card.plot.style=="Steps")
ui.style.press()
assert(card.plot.segments[48].offset_right<ui.refPlot.segments[48].offset_left)
ui.style.press()
assert(card.plot.style=="Lines" and ui.refPlot.style=="Lines")
ui.style.press()
ui.style.press()
assert(card.plot.marker.anchor_top==0.5 and ui.refPlot.marker.anchor_top==0)
assert(card.plot.scale==80 and ui.refPlot.scale==80 and ui.refTitle.text:find("Nominal 80"))
s.pin=nil
put(BW,120)
open(BW)
assert(card.limit.text=="Nominal 100%" and card.plot.scale==120)
put("custom",0.25)
open("custom")
assert(not card.limit.visible and not card.plot.marker.visible and card.plot.scale==0.25)
local program=dev.programs[1]
program.rate=20
put(program.outKey,15)
open(program.outKey)
assert(card.limit.visible and card.limit.text=="Nominal 20" and card.plot.scale==20)
program.rate=nil
render()
assert(not card.limit.visible and card.plot.scale==15)
for i=1,7 do
    local name="program "..i.." process_load"
    put(name,7)
    dev.programs[i]={host=dev,hasLoad=true,loadKey=name,reserved=i,index=i}
end
dev.rankedPrograms=nil
open(dev.programs[1].loadKey)
assert(not card.limit.visible and card.plot.scale==7)
assert(ui.cards[2].key==tr and ui.cards[3].key==dev.programs[7].loadKey)
assert(ui.cards[5].key==dev.programs[5].loadKey)
local dense="dense trace"
for age=0,47 do writer(dev,s.slot-age,{})(dense,age%2) end
open(dense)
ui.style.press()
ui.style.press()
ui.style.press()
assert(plot.style=="Steps" and plot.pendingJoins and s.dirty)
for i=1,4 do render() end
assert(not plot.pendingJoins)
for i=2,48 do assert(plot.joins[i].visible) end
ui.style.press()
for i=2,48 do assert(not plot.joins[i].visible) end
exitHook()
