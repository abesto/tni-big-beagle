extends SceneTree
func _init():
    print("Godot ", Engine.get_version_info().string)
    if not Marshalls.has_method("raw_to_base64"):
        print("No raw_to_base64")
        quit()
        return
    for n in [256,257,258,1668815,1664995,1664994]:
        var data = PoolByteArray()
        data.resize(n)
        for i in range(n):
            data[i] = i % 256
        var start = OS.get_ticks_usec()
        var encoded = Marshalls.raw_to_base64(data)
        var elapsed = OS.get_ticks_usec() - start
        var f = File.new()
        if f.open("native-" + str(n) + ".txt",File.WRITE) != OK:
            quit()
            return
        f.store_string(encoded)
        f.close()
        print(n, " bytes ", elapsed, " us")
    quit()