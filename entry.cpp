#include <api.hpp>

#include "tower.hpp"
#include <algorithm>
#include <cmath>
#include <cstring>

EXTERN_SYSCALL(uint64_t, sys_node_create, Node_Create_Shortlist, const char *, size_t, const char *, size_t);
using Str = std::string;
using Id = uint64_t;
using V = Variant;
// Rust owns all persistent application state. These handles are indices into
// the current callback only. Godot's Variant references expire on return.
static V pool[2048];
static unsigned top;
static unsigned hold(V v)
{
    if (top >= std::size(pool))
        return 0;
    pool[top] = std::move(v);
    unsigned i = top++;
    return pool[i].is_nil() ? 0 : i;
}
static Object object(const V &v)
{
    return v.get_type() == V::OBJECT ? v.as_object() : Object(0);
}
static Object resolve(Id id)
{
    return id ? object(get_node<Mod>().instance_from_id_(id)) : Object(0);
}
static Id ident(Object o)
{
    return o.is_valid() ? o.get_instance_id() : 0;
}
static Str str(const V &v)
{
    if (v.get_type() == V::STRING)
        return v.as_std_string();
    if (v.get_type() == V::STRING_NAME || v.get_type() == V::INT)
        return get_node<Mod>().str_(v).utf8();
    return "";
}
extern "C" Id gd_id(unsigned h)
{
    return ident(object(pool[h]));
}
static double number(const V &v)
{
    if (v.get_type() == V::BOOL)
        return bool(v);
    return v.get_type() == V::INT || v.get_type() == V::FLOAT ? double(v) : NAN;
}
// Both arrays are read-only during a tick. Never reuse their handles or
// bounds in another event. Keep the instance-ID check at each target lookup.
static unsigned links;
// Slot 2 is reserved during the worker. Fetch devices only if used.
static ModApiV1 *pendingDevices;
static unsigned lastArray, lastLength, bulkKeys, bulkFirst, bulkCount;
static int deviceCount, linkCount;
extern "C" double gd_num(unsigned h)
{
    return number(pool[h]);
}
extern "C" unsigned gd_links()
{
    if (!links)
    {
        auto controller = object(object(pool[1]).get("link_controller"));
        if (controller.is_valid())
            links = hold(controller.get("links"));
        if (pool[links].get_type() != V::ARRAY)
            links = 0;
    }
    return links;
}
extern "C" unsigned gd_devices()
{
    if (pendingDevices)
    {
        pool[2] = pendingDevices->get_devices();
        pendingDevices = nullptr;
    }
    return pool[2].get_type() == V::ARRAY ? 2 : 0;
}
extern "C" unsigned gd_len(unsigned h)
{
    auto &v = pool[h];
    if (v.get_type() != V::ARRAY)
        return 0;
    if (h != 2 && h != links)
    {
        if (h != lastArray)
        {
            lastArray = h;
            lastLength = v.as_array().size();
        }
        return lastLength;
    }
    auto &count = h == 2 ? deviceCount : linkCount;
    if (count < 0)
        count = v.as_array().size();
    return count;
}
extern "C" unsigned gd_at(unsigned h, unsigned i)
{
    if (i >= gd_len(h))
        return 0;
    // Only batch small snapshots of keys, never entire device arrays.
    if (h == bulkKeys && lastLength >= 3 && lastLength <= 16 && i == 0
        && !bulkCount && top + lastLength <= std::size(pool))
    {
        auto keys = pool[h].as_array().to_vector();
        bulkFirst = top;
        for (auto &key : keys)
            hold(std::move(key));
        bulkCount = top - bulkFirst;
    }
    if (h == bulkKeys && i < bulkCount)
        return pool[bulkFirst + i].is_nil() ? 0 : bulkFirst + i;
    return hold(pool[h].as_array().at(i));
}
extern "C" unsigned gd_keys(unsigned h)
{
    auto keys = pool[h].get_type() == V::DICTIONARY ? hold(pool[h].as_dictionary().keys()) : 0;
    bulkKeys = keys;
    bulkCount = 0;
    return keys;
}
extern "C" unsigned gd_item(unsigned h, unsigned k)
{
    return pool[h].get_type() == V::DICTIONARY ? hold(pool[h].as_dictionary().get(pool[k])) : 0;
}
static V property(unsigned h, std::string_view key)
{
    if (pool[h].get_type() == V::DICTIONARY)
    {
        auto d = pool[h].as_dictionary();
        const V name{Str(key)};
        // SDK Dictionary::get returns NIL when a key is absent.
        return d.get(name);
    }
    auto o = object(pool[h]);
    if (!o.is_valid())
        return {};
    if (key == "@props")
        return o("get_property_list");
    return o.get(key);
}
extern "C" unsigned gd_get(unsigned h, const char *p, size_t n)
{
    auto value = property(h, {p, n});
    return value.is_nil() ? 0 : hold(std::move(value));
}
// Numeric reads need neither a retained Variant nor a second call from Rust.
extern "C" double gd_number(unsigned h, const char *p, size_t n)
{
    return number(property(h, {p, n}));
}
extern "C" unsigned gd_sizes(unsigned h, int medium)
{
    auto o = object(pool[h]);
    return o.is_valid() ? hold(o("get_sizings_by_type", medium)) : 0;
}
extern "C" size_t gd_string(unsigned h, char *p, size_t n)
{
    // Rust probes with a small buffer and immediately retries large history strings.
    static Str pendingText;
    static unsigned source;
    Str s;
    if (h == source && n > 192 && pendingText.size() == n)
        s.swap(pendingText);
    else
        s = str(pool[h]);
    if (s.size() <= n)
        memcpy(p, s.data(), s.size());
    else if (s.size() <= 8388608)
    {
        source = h;
        pendingText.swap(s);
        return pendingText.size();
    }
    return s.size();
}
extern "C" void gd_save(const char *k, size_t kn, const char *p, size_t n)
{
    pool[1].as_dictionary().set(Str(k, kn), Str(p, n));
}
#ifdef BEAGLE_PROFILE
static void fingerprint(const uint8_t *, size_t);
static void savePayload(const uint8_t *, size_t);
#endif
// TNI 0.14.4 loses PackedByteArray type on disk. Transport binary history as unpadded Base64.
#include "transport.hpp"
#ifdef BEAGLE_BINARY
#include "godot_base64.hpp"
#endif
#ifdef BEAGLE_PROFILE
static void writeProfileHistory(const char *key, const uint8_t *p, size_t n);
#endif
extern "C" size_t gd_binary(unsigned h, uint8_t *dst, size_t n)
{
    static Str encoded;
    if (!dst)
    {
        encoded = str(pool[h]);
        if (encoded.size() % 4 == 1)
            return 0;
        return encoded.size() * 3 / 4;
    }
    Str input;
    input.swap(encoded);
    if (n != input.size() * 3 / 4)
        return 0;
    const auto pos = decode_history_base64(reinterpret_cast<const uint8_t *>(input.data()), input.size(), dst);
#ifdef BEAGLE_PROFILE
    if (pos)
        fingerprint(dst, pos);
#endif
    return pos;
}
extern "C" void gd_write_binary(const uint8_t *p, size_t n)
{
#ifdef BEAGLE_PROFILE
    savePayload(p, n);
#endif
    // A save during incremental import forwards the original history unchanged.
    const char *key = n >= 4 && p[3] == '6' ? "bb_history_v6"
                      : n >= 4 && p[3] == '5' ? "bb_history_v5" : "bb_history_v4";
#ifdef BEAGLE_PROFILE
    writeProfileHistory(key, p, n);
#elif defined(BEAGLE_BINARY)
    V encoded = nativeHistory(p, n);
    if (encoded.is_nil())
        encoded = V(history_base64(p, n));
    pool[1].as_dictionary().set(key, encoded);
#else
    pool[1].as_dictionary().set(key, history_base64(p, n));
#endif
}
extern "C" void gd_log(const char *p, size_t n)
{
    printf("%.*s\n", int(n), p);
}
extern "C" bool gd_copy(unsigned h)
{
    ModApiV1 api = get_node<Mod>().api_v1();
    auto base = api.get_base_ui();
    if (!base.is_valid())
        return false;
    auto cb = object(base.get("clipboard"));
    if (!cb.is_valid() || !object(pool[h]).is_valid())
        return false;
    V result = cb("register_item", pool[h], 0);
    return result.get_type() != V::BOOL || bool(result);
}
extern "C" void beagle_event(int event, int arg, double ms);
#include "mobileos.hpp"
static bool busy;
static unsigned frame;
static void run(int event, int arg = 0, double ms = 0)
{
    if (busy)
        return;
    busy = true;
    links = lastArray = bulkKeys = bulkCount = 0;
    deviceCount = linkCount = -1;
    beagle_event(event, arg, ms);
    busy = false;
}
static V on_game_state_ready()
{
    if (busy)
        return Nil;
    clear_ui();
    ++worldGeneration;
    active = true;
    frame = 0;
#ifdef BEAGLE_BINARY
    native64 = Native64::Unavailable;
#endif
    run(0);
    printf("Big Beagle Rust ready\n");
    return Nil;
}
#ifdef BEAGLE_PROFILE
#include "profile.hpp"
#endif
static V on_game_tick(double)
{
#ifdef BEAGLE_PROFILE
    reportSave();
#endif
    if (!active)
        return Nil;
    if (busy)
    {
        printf("Interrupted callback, suspending Big Beagle until restart\n");
        active = false;
        show(false);
        return Nil;
    }
    // The read budget and device deadlines use wall time, independent of FPS.
    const auto begin = Time::get_singleton().get_ticks_usec();
    ModApiV1 api = get_node<Mod>().api_v1();
    auto world = api.get_game_world();
    if (!world)
        return Nil;
    if (++frame == 1)
    {
        auto cb = Callable::Create<V(int64_t)>(exiting, V(int64_t(worldGeneration)));
        world->get("tree_exiting")("connect", cb);
        auto mod = get_node<Mod>();
#ifdef BEAGLE_PROFILE
        reportLimits(mod);
#endif
        printf("Sandbox memory %lld allocations %lld refs %lld\n", (long long)mod.get_memory_max(),
               (long long)mod.get_allocations_max(), (long long)mod.get_max_refs());
    }
#ifdef BEAGLE_BINARY
    if (frame == 2)
        probeBase64();
#endif
    if (frame == 1 || (!root && frame % 30 == 0) || frame % 120 == 0)
        mount(*world);
    if (root && !built && (!resolve(root).is_valid() || !resolve(panelId).is_valid()))
        clear_ui();
    if (root && !built && (stage || (frame > 1 && fontsReady())))
        buildStep();
#ifdef BEAGLE_PROFILE
    auto now = int64_t(Engine::get_singleton()("get_process_frames"));
#endif
    int action = pending;
    pending = 0;
    if (action >= 100 && action < 136)
    {
        auto edit = resolve(search);
        if (!rowReady(edit))
            action = 0;
    }
    if (action == 1 && root)
    {
        layout();
        show(true);
    }
    if (action == 2)
        show(false);
    if (opened && frame % 10 == 0)
    {
        auto m = resolve(pane);
        if (!m.is_valid())
        {
            clear_ui();
            return Nil;
        }
        auto fg = ident(object(m.get("current_foreground_app")));
        if (fg && fg != home)
        {
            show(false);
            action = 2;
        }
        else
            syncCloseTarget();
    }
    top = 1;
    hold(*world);
    hold(V{});
    pendingDevices = &api;
#ifdef BEAGLE_PROFILE
    workerStart = micros();
#endif
    run(1, action, double(begin) / 1000.);
    pendingDevices = nullptr;
#ifdef BEAGLE_PROFILE
    UiFrame ui;
    const auto allocStart = allocations();
    packEnd = micros();
#endif
    auto panel = opened ? resolve(root) : Object(0);
    if (opened && (!panel.is_valid() || !resolve(panelId).is_valid()))
    {
        clear_ui();
        return Nil;
    }
    bool visible = built && opened && bool(panel("is_visible_in_tree"));
    if (visible && frame % 60 == 0 && action != 1)
    {
#ifdef BEAGLE_PROFILE
        auto start = micros();
#endif
        layout();
#ifdef BEAGLE_PROFILE
        ui.layoutUs = micros() - start;
#endif
    }
    needsRender |= action != 0;
    if (visible && !painting && (needsRender || frame % 10 == 0))
    {
#ifdef BEAGLE_PROFILE
        auto start = micros();
        ui.rendered = true;
#endif
        needsRender = false;
        beginView();
        top = 1;
        auto edit = resolve(search);
        if (!edit.is_valid() || !resolve(scroll).is_valid() || !resolve(detailId).is_valid())
        {
            clear_ui();
            return Nil;
        }
        auto query = edit.get("text");
        displayedQuery = str(query);
        hold(std::move(query));
        run(2);
#ifdef BEAGLE_PROFILE
        ui.renderUs = micros() - start;
#endif
    }
    if (visible && painting)
    {
#ifdef BEAGLE_PROFILE
        auto start = micros();
#endif
        paint();
#ifdef BEAGLE_PROFILE
        ui.paintUs = micros() - start;
#endif
    }
#ifdef BEAGLE_PROFILE
    ui.allocs = allocations() - allocStart;
    measure(begin, now, *world, ui, visible);
#endif
    return Nil;
}
static V on_save_import(Dictionary d)
{
    if (busy)
        return Nil;
    top = 1;
    hold(d);
    run(3);
    return Nil;
}
static V on_save_export(Dictionary d)
{
    if (active && !busy)
    {
#ifdef BEAGLE_PROFILE
        beginSave();
#endif
        top = 1;
        hold(d);
        run(4);
#ifdef BEAGLE_PROFILE
        endSave();
#endif
    }
    return Nil;
}
static V on_player_input(InputEvent e)
{
    if (active && root && e.get_class() == "InputEventKey")
    {
        InputEventKey k(e.address());
        if (k.is_pressed() && !k.is_echo() && k.as_text_keycode() == "F7")
            pending = opened ? 2 : 1;
    }
    return Nil;
}
int main()
{
    setvbuf(stdout, nullptr, _IOLBF, BUFSIZ);
    ADD_API_FUNCTION(on_game_state_ready, "", "", "");
    ADD_API_FUNCTION(on_game_tick, "", "", "");
    ADD_API_FUNCTION(on_save_import, "", "", "");
    ADD_API_FUNCTION(on_save_export, "", "", "");
    ADD_API_FUNCTION(on_player_input, "", "", "");
    halt();
}
