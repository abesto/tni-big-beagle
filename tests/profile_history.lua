-- Feed a week of observations directly to the same writer used by the game.
fleet=arr()
for i=1,106 do fleet[i]=host("node"..i,100+i,i%40) end
on_game_state_ready()
advance(350)
assert(#s.targets==107)
math.randomseed(17)
for _,chance in ipairs({1,0.4}) do
 collectgarbage('collect')
 local sampleStart=timer_ms()
 for i,t in ipairs(s.targets) do
    t.tags,t.names,t.series,t.saved,t.coverage={},{},{},nil,nil
    local cap=({28,35,45,60,144,162})[1+i%6]
    for age=2015,0,-1 do
      if math.random()<chance then
        local put=writer(t,s.slot-age,{})
        local used=math.random(0,math.floor(cap*1.08))
        put(BW,100*used/cap,used,cap)
        for j=1,(i<=11 and (i<=7 and 3 or 2) or 0) do
          local rate=({1,3,20})[j]
          local output=math.random(0,rate)
          put("app"..j.." [1] output %",100*output/rate,output,rate)
          if age<288 then put("app"..j.." [1] produced_last_tick",output) end
        end
        if age<288 then
          put("Capacity / tick",cap)
          put("Traversals / tick",used)
          put("Wasted / tick",math.max(0,used-cap))
          if i<=11 or math.random()<0.15 then
            put("Device cpu_load",i%7)
            put("Memory used",128)
            for j=1,6 do put("port"..j.." rx / sample",math.random(0,250)) end
          end
        end
      end
    end
    if i%5==0 then collectgarbage("collect") end
 end
 collectgarbage("collect")

 local elapsed=timer_ms()-sampleStart
 local memory=collectgarbage("count")
 local times,result={}
 for i=1,5 do
    collectgarbage("collect")
    local start=timer_ms()
    result=snapshot()
    times[i]=timer_ms()-start
 end
 table.sort(times)
 reportHistory(chance,elapsed,memory,#result.bb_history_v3,times[3])
 on_save_import(result)
 advance(1500)
 assert(not s.pendingHistory and #s.targets==107)
end
