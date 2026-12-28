local s=require("lib.state")
local function log(x) print(tostring(x)) end
local function try(f,...)
    s.reads=s.reads+1
    local ok,v=pcall(f,...)
    if ok then return v end
    return nil
end
local function index(o,k) return o[k] end
local function get(o,k)
    if o then return try(index,o,k) end
    return nil
end
local function call(o,k,...)
    local f=get(o,k)
    if f then return try(f,...) end -- Godot Object methods are bound
    return nil
end
local function sizeOf(a) return a:size() end
local function itemAt(a,i) return a:get(i) end
local function keyList(a) return a:keys() end
local function size(a) if a then return try(sizeOf,a) end end
local function count(a) return size(a) or 0 end
local function at(a,i) if a then return try(itemAt,a,i) end end
local function keys(a) if a then return try(keyList,a) end end
local function num(x) return type(x)=="number" and x==x and math.abs(x)<math.huge end
local function fmt(x) return num(x) and string.format("%.4g",x) or "--" end
local function wrap(i,n) return n>0 and (i-1)%n+1 or 1 end
local function id(o) return call(o,"get_instance_id") end

-- Keep finalization inside host callbacks. A full pass scans the entire history.
local function stopGC()
    if collectgarbage then collectgarbage("stop") end
end
local function settle(full)
    if not collectgarbage then return end
    -- A removed device can invalidate a Godot wrapper before its finalizer runs.
    local ok,err
    if full then ok,err=pcall(collectgarbage,"collect")
    else ok,err=pcall(collectgarbage,"step",8) end
    collectgarbage("stop")
    if not ok and not s.gcWarning then
        s.gcWarning=true
        log("Lua cleanup failed: "..tostring(err))
    end
end
-- Keep nodes out of engine-held closures. A rebuilt tile reuses one slot,
-- but signals from the old tile must never invoke the new handler.
local function bind(handler,slot)
    local token=s.generation
    local key=slot or #s.callbacks+1
    local revision=slot and {}
    s.callbacks[key]={revision=revision,run=handler}
    return Callable.create(function()
        if s.generation~=token or not s.active then return end
        local callback=s.callbacks[key]
        if not callback or callback.revision~=revision then return end
        stopGC()
        local ok,err=pcall(callback.run)
        if not ok then log("UI callback: "..tostring(err)) end
        settle()
    end)
end

return {
    log=log,
    try=try,
    get=get,
    call=call,
    count=count,
    size=size,
    at=at,
    keys=keys,
    num=num,
    fmt=fmt,
    wrap=wrap,
    id=id,
    stopGC=stopGC,
    settle=settle,
    bind=bind,
}
