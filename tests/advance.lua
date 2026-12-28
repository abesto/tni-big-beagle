local function advance(n)
    for i=1,n do wallMs=wallMs+tickMs on_game_tick(0.1) end
    assert(s.active,logs[#logs])
end
