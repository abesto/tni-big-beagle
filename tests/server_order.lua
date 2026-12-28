local function program(name,cpu,gpu,stack,install,load)
    s.fields[name]={"process_load","produced_last_tick"}
    return ro{release_name=name,cpu_load=cpu,gpu_load=gpu,stack_size=stack,
        install_size=install,code_size=install,process_load=load,
        produced_last_tick=1,produce_factor=2}
end
local small=program("small",1,0,1,1,100)
local middle=program("middle",2,1,1,2,0)
local large=program("large",1,2,2,2,nil)
local tie=program("tie",1,0,1,4,20)
c.running_programs=arr(small,middle,large,tie)
s.reads=0
sample(dev,s.slot)
ui.rows[1].hit.press()
local function check()
    assert(ui.cards[1].key=="Traversals / tick")
    assert(ui.cards[2].key=="large [1] output %")
    assert(ui.cards[3].key=="middle [1] process_load")
    assert(ui.cards[4].key=="tie [1] process_load")
    assert(ui.cards[5].key=="small [1] process_load")
    assert(dev.programs[1].release=="small")
end
check()
s.reads=0
sample(dev,s.slot)
render()
check()
c.running_programs=arr(small,middle)
s.reads=0
sample(dev,s.slot)
render()
assert(ui.cards[2].key=="middle [1] process_load" and ui.cards[3].key=="small [1] process_load")
for _,card in ipairs(ui.cards) do assert(card.key~=BW) end
s.key=BW
render()
assert(ui.cards[1].key==BW)
for _,card in ipairs(ui.cards) do assert(card.key~="Traversals / tick") end
