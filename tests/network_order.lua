local tr="Traversals / tick"
local function check(target)
    s.filter,s.refresh=target.kind,true
    render()
    assert(ui.rows[1].item==target,target.key)
    ui.rows[1].hit.press()
    assert(s.target==target and ui.cards[1].key==tr)
    for _,card in ipairs(ui.cards) do assert(card.key~=BW) end
    s.key=BW
    render()
    assert(ui.cards[1].key==BW)
    for _,card in ipairs(ui.cards) do assert(card.key~=tr) end
    ui.toFleet.press()
end

dev.kind="Switches"
check(dev)
dev.kind="Routers"
check(dev)
check(s.byID.L10)
