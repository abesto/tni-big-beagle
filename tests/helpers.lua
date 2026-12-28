local config=require("lib.config")
local BW,horizons,SOFT=config.BW,config.horizons,config.SOFT
local history=require("lib.history")
local chart,coverage,writer,observe,recent=history.chart,history.coverage,history.writer,history.observe,history.recent
local enqueue,take,adjust=queue.enqueue,queue.take,queue.adjust
local function worker(n) queue.worker(n,sampling) end
local sample,network=sampling.sample,sampling.network
local render,browse,choose,hostPages=display.render,display.browse,display.choose,display.hostPages
local colors=display.colors
local percent,tone,fixedWidth=display.percent,display.tone,display.fixedWidth
