local s=require("lib.state")
local function log(x) print(tostring(x)) end
-- LuaJIT Support 0.2.1 calls check_gdobject in __gc, even for a node
-- recycled since its last read. Catch the error before it escapes __gc.
-- Object is the GDObject metatable in this mod's private Lua state.
local failedFinalizer
if type(Object)=="table" and Object.__name=="GDObject" and type(Object.__gc)=="function" then
    local finalize=Object.__gc
    Object.__gc=function(obj)
        local ok,err=pcall(finalize,obj)
        if not ok and failedFinalizer==nil then failedFinalizer=err or true end
    end
    log("GDObject finalizer guard active")
else
    log("GDObject finalizer guard unavailable")
end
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
local function settle(full,step)
    if not collectgarbage then return true end
    -- A removed device can invalidate a Godot wrapper before its finalizer runs.
    local ok,err
    if full then ok,err=pcall(collectgarbage,"collect")
    else ok,err=pcall(collectgarbage,"step",step or 8) end
    collectgarbage("stop")
    if not ok and not s.gcWarning then
        s.gcWarning=true
        log("Lua cleanup failed: "..tostring(err))
    end
    if failedFinalizer and not s.finalizerWarning then
        s.finalizerWarning=true
        log("caught GDObject finalizer error: "..tostring(failedFinalizer))
    end
    failedFinalizer=nil
    return ok and err==true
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
        local outer=s.phase
        s.phase="UI"
        stopGC()
        local ok,err=pcall(callback.run)
        if not ok then log("UI callback: "..tostring(err)) end
        settle()
        s.phase=outer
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
