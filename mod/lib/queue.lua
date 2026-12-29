local s=require("lib.state")
local config=require("lib.config")
local SOFT=config.SOFT
local bridge=require("lib.bridge")
local log=bridge.log
-- The bridge does not report remaining sandbox instructions. Charge calls to
-- getters/arrays, reserve room for UI, and admit at most one deep read per tick.
local function resetWorker()
    s.jobs,s.pending,s.deviceJobs={},{},{}
    s.restore,s.rescan,s.retryDelay=nil,nil,nil
    s.stride,s.cool,s.pressure,s.nextSweep,s.nextDetail=1,0,0,0,0
    s.deepCost,s.cursor,s.backgroundAt=0,0,0
    s.portCursor,s.nextPorts=0,0
    s.sweepSlot,s.fast=nil,false
    s.workTick,s.dueMs=0,nil
    s.serial=0
end
local function enqueue(key,kind,target)
    if s.pending[key] then return end
    -- A single device may supply several independent program field inspections.
    local device=kind=="detail" and target.key or kind=="inspect" and target.host.key
    if kind=="detail" and s.deviceJobs[device] then return end
    if device then s.deviceJobs[device]=(s.deviceJobs[device] or 0)+1 end
    s.serial=s.serial+1
    local job={kind=kind,item=target,key=key,device=device,born=s.workTick,serial=s.serial}
    s.jobs[#s.jobs+1]=job
    s.pending[key]=true
end
local function priority(job)
    local kind,t=job.kind,job.item
    if kind=="sweep" then return 0 end
    if kind=="detail" and (t==s.target or t==s.pin) then return 1 end
    if kind=="scan" then return 2 end
    if kind=="inspect" or (kind=="detail" and t.kind=="Servers") then return 3 end
    return 4
end
local function take(remaining,deep)
    local best,score,order
    for i,j in ipairs(s.jobs) do
        local cheap=j.kind=="sweep" or j.kind=="scan"
        local needed=j.kind=="sweep" and 92 or j.kind=="scan" and 78 or 155
        if remaining>=needed and (cheap or (not deep and s.workTick>=s.nextDetail)) then
            -- Age waiting jobs so continual foreground changes cannot starve them.
            local rank=math.max(0,priority(j)-math.floor((s.workTick-j.born)/48))
            if not best or rank<score or (rank==score and j.serial<order) then
                best,score,order=i,rank,j.serial
            end
        end
    end
    if not best then return end
    local j=s.jobs[best]
    s.jobs[best]=s.jobs[#s.jobs]
    s.jobs[#s.jobs]=nil
    s.pending[j.key]=nil
    if j.device then
        local remaining=s.deviceJobs[j.device]-1
        s.deviceJobs[j.device]=remaining>0 and remaining or nil
    end
    return j
end

local function adjust(near)
    if near then
        s.cool=0
        s.pressure=s.pressure+1
        if s.pressure>=3 and s.stride<8 then
            s.stride=s.stride*2
            s.pressure=0
            s.dirty=true
            log("throttle 1/"..s.stride.." backlog="..#s.jobs.." reads="..s.reads)
        end
    else
        s.pressure=math.max(0,s.pressure-1)
        s.cool=s.cool+1
        if s.cool>=60 and s.stride>1 then
            s.stride=s.stride/2
            s.cool=0
            s.dirty=true
            log("recover 1/"..s.stride)
        end
    end
end
local function worker(reserve,handlers)
    if s.scan then enqueue("scan","scan") end
    if #s.targets>0 and s.workTick>=s.nextSweep then enqueue("sweep","sweep") end
    local deep=false
    s.oldestAge=0
    for _,job in ipairs(s.jobs) do s.oldestAge=math.max(s.oldestAge,s.workTick-job.born) end
    local overdue=#s.jobs>12 and s.oldestAge>=24
    for _=1,config.jobsPerTick do
        if deep and not s.pending.scan and not s.pending.sweep then break end
        local job=take(SOFT-reserve-s.reads,deep)
        if not job then break end
        if job.kind=="sweep" then
            handlers.sweep()
            s.nextSweep=s.workTick+s.stride
        elseif job.kind=="scan" then
            handlers.inventory()
        else
            deep=true
            -- Slow incoming sweeps first. Keep draining cheap queued work.
            s.nextDetail=s.workTick+(s.deepCost>=SOFT*.8 and s.stride or 1)
            if job.kind=="inspect" then handlers.discover(job.item) else handlers.detail(job.item) end
            s.deepCost=s.reads
        end
    end
    -- One fleet-wide interval boundary alone does not count as overload.
    if overdue or s.reads>=SOFT*.8 then adjust(true)
    elseif #s.jobs<=12 then adjust(false)
    else s.cool,s.pressure=0,0 end
end

return {
    resetWorker=resetWorker,
    enqueue=enqueue,
    take=take,
    adjust=adjust,
    worker=worker,
}
