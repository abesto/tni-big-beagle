// Run the production MobileOS builder and painter against a small Godot double.
// Unknown calls fail the test, including attempts to register a system app.
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <map>
#include <string>
#include <vector>
using Str = std::string;
using Id = uint64_t;
struct Vector2
{
    float x = 0, y = 0;
};
struct Color
{
    float r, g, b, a;
};
struct Array : std::vector<Str>
{
    static Array Create()
    {
        return {};
    }
    void append(Str s)
    {
        push_back(s);
    }
};
static std::map<int64_t, int64_t> pressed;
struct V
{
    int64_t n = 0;
    double scalar = 0;
    Str s;
    Vector2 xy;
    V() = default;
    template <class T>
        requires std::is_arithmetic_v<T>
    V(T v) : n(v), scalar(v)
    {
    }
    V(const char *text) : s(text)
    {
    }
    V(Str text) : s(text)
    {
    }
    V(Vector2 v) : xy(v)
    {
    }
    V(Color)
    {
    }
    V(Array a) : s(a.front())
    {
    }
    operator int64_t() const
    {
        return n;
    }
    operator Vector2() const
    {
        return xy;
    }
    V operator()(Str method, V callback) const
    {
        assert(method == "connect");
        if (n)
            pressed[n] = callback.n;
        return {};
    }
};
using Variant = V;
static V Nil;
struct Callable
{
    template <class T> static V Create(T *, V payload)
    {
        return payload;
    }
};
static bool allowSystem, allowTitle, allowShell;
static int nextId = 20;
static std::map<int64_t, std::map<Str, V>> tree;
struct Object : V
{
    Object(int64_t id) : V(id)
    {
    }
    bool is_valid() const
    {
        return n && tree.contains(n);
    }
    V get(Str key) const
    {
        if (!is_valid())
            fprintf(stderr, "stale %lld key %s\n", (long long)n, key.c_str());
        assert(is_valid());
        if (key == "pressed")
            return n;
        return tree[n][key];
    }
    void set(Str key, V v) const
    {
        assert(is_valid());
        tree[n][key] = v;
    }
    void voidcall(Str method, V a = {}, V b = {}) const
    {
        if (method == "add_child")
            tree.at(a.n)["parent"] = n;
        else if (method == "queue_free")
            tree.erase(n);
        else if (method == "set_deferred" || method.starts_with("add_theme_"))
            set(a.s, b);
        else
            assert(false);
    }
    V operator()(Str method, V a = {}, V b = {}, V c = {}, V d = {}) const
    {
        assert(is_valid());
        if (method == "get_state")
            return n;
        if (method == "get_parent")
            return get("parent");
        if (method == "get_node_count")
            return 1;
        if (method == "get_node_property_count")
            return 2;
        if (method == "get_node_property_name")
            return b.n == 0 ? (n == 6 ? "theme" : "theme_override_fonts/normal_font")
                            : (n == 6 ? "theme_override_fonts/font" : "theme_override_fonts/mono_font");
        if (method == "get_node_property_value")
            return b.n == 0 ? 8 : n;
        if (method == "get_theme_font")
            return 8;
        if (method == "get_theme_constant")
            return 2;
        if (method == "get_process_frames")
            return 10;
        if (method == "get_string_size")
        {
            assert(b.n == 0 && c.n == -1);
            const float width = n == 8      ? (a.s[0] == '0' ? 75.f : 80.f)
                                : n == 7    ? 70.f
                                : d.n == 12 ? 80.f
                                            : 90.f;
            return Vector2(width, 15);
        }
        if (method == "is_inside_tree")
            return !get("detached").n;
        if (method == "find_child")
            return a.s == "*Launcher*Container*" ? get("fallback") : V{};
        assert(false);
        return {};
    }
};
static Object resolve(Id id)
{
    return Object(id);
}
static Id ident(Object o)
{
    return o.is_valid() ? o.n : 0;
}
static Object object(V v)
{
    return Object(v.n);
}
static Str str(V v)
{
    return v.s;
}
struct Engine
{
    static Object get_singleton()
    {
        return Object(9);
    }
};
struct Mod
{
    bool is_allowed_class(Str s)
    {
        assert(s == "SystemFont");
        return allowSystem;
    }
    bool is_allowed_resource(Str s)
    {
        if (s.ends_with("tower_link.tscn"))
            return allowTitle;
        assert(s.ends_with("net_shell.tscn"));
        return allowShell;
    }
};
template <class T> T get_node()
{
    return {};
}
static V loadv(Str s)
{
    assert(Mod().is_allowed_resource(s));
    return s.ends_with("tower_link.tscn") ? 6 : 7;
}
enum class Node_Create_Shortlist
{
    CREATE_CLASSDB
};
static Id sys_node_create(Node_Create_Shortlist, Str type, size_t, Str, size_t)
{
    assert(type != "SystemFont" || allowSystem);
    tree[++nextId]["class"] = type;
    return nextId;
}
#include "../mobileos.hpp"

static void build()
{
    for (int i = 0; i < 130 && !built; i++)
        if (stage || fontsReady())
            buildStep();
    assert(built && stage == 85);
}
static V prop(int field, Str key)
{
    return resolve(fields[field].id).get(key);
}
static void finish(int mode)
{
    gd_finish(mode, false, true);
    for (int i = 0; painting && i < 40; i++)
        paint();
    assert(!painting);
}
static void dashboard()
{
    Object world(1);
    assert(!mount(world));
    world.set("mobile_os_cvl", 2);
    tree[2]["screen"] = 3;
    assert(!mount(world));
    tree[3]["main_control"] = 4;
    tree[4]["launcher_container"] = 5;
    tree[8]["default_font"] = 8;
    tree[3]["size"] = Vector2(450, 800);
    tree[3]["global_position"] = Vector2(0, 51);
    tree[4]["global_position"] = Vector2(0, 108);
    allowSystem = allowTitle = active = true;
    assert(mount(world));
    build();
    layout();
    assert(tree[root]["parent"].n == 3 && tree[root]["class"].s == "Control");
    assert(tree[root]["mouse_filter"].n == 2 && tree[root]["anchor_bottom"].n == 1);
    assert(tree[panelId]["parent"].n == int64_t(root) && tree[boxId]["parent"].n == int64_t(panelId));
    assert(tree[panelId]["anchor_right"].n == 1 && tree[panelId]["anchor_bottom"].n == 1);
    assert(tree[panelId]["offset_top"].n == 54);
    for (float y : {51.f, 80.f, 108.f, 125.f})
    {
        tree[4]["global_position"] = Vector2(0, y);
        layout();
        assert(tree[panelId]["offset_top"].n == 54);
    }
    layout();
    assert(tree[panelId]["offset_top"].n == 71);
    assert(tree[tile]["parent"].n == 5 && tree[tile]["flat"].n && tree[tile]["name"].s == "BigBeagle");
    assert(tree[tile]["tooltip_text"].s == "Network and program monitoring");
    // Check the visible children after font discovery, not the hidden font keepers.
    std::vector<int64_t> children;
    for (auto &[id, props] : tree)
        if (props["parent"].n == int64_t(tile))
            children.push_back(id);
    assert(children.size() == 2);
    auto &icon = tree[children[0]], &caption = tree[children[1]];
    assert(icon["class"].s == "Control" && icon["mouse_filter"].n == 2);
    assert(icon["anchor_left"].scalar == .5 && icon["anchor_right"].scalar == .5);
    assert(icon["offset_left"].n == -38 && icon["offset_right"].n == 38);
    assert(icon["offset_top"].n == 3 && icon["offset_bottom"].n == 79);
    assert(caption["text"].s == "Big Beagle" && caption["horizontal_alignment"].n == 1);
    assert(caption["anchor_right"].n == 1 && caption["anchor_top"].scalar == .79f);
    assert(caption["anchor_bottom"].n == 1 && !caption.contains("font") && !caption.contains("font_size"));
    assert(tree[titleKeeper]["parent"].n == int64_t(panelId) && !tree[titleKeeper]["visible"].n);
    assert(tree[dataFont]["font_names"].s == "Cascadia Mono");
    assert(prop(40, "font").n == 6 && prop(102, "font").n == int64_t(dataFont));
    assert(prop(103, "font_size").n == 12 && prop(51, "font_size").n > prop(391, "font_size").n);
    assert(!prop(52, "clip_text").n && prop(52, "custom_minimum_size").xy.y > 0);
    for (int slot : {31, 32, 35, 33, 24, 20, 11, 29, 2})
        assert(prop(slot, "font").n == 6 && prop(slot, "font_size").n == 16);
    assert(!opened);
    auto gen = int64_t(generation) << 32;
    auto old = tile;
    tree[2]["activator_control"] = 10;
    tree[10]["activate_button"] = 11;
    tree[11]["text"] = "Close MobileOS";
    tree[2]["secmon_control"] = 12;
    tree[12]["activate_button"] = 13;
    tree[13]["text"] = "Close MobileOS";
    show(true);
    assert(!closeTarget); // F7 while the display is tucked away
    tree[2]["showing"] = true;
    syncCloseTarget();
    auto hit = closeTarget;
    assert(hit && tree[hit]["parent"].n == 11 && tree[hit]["visible"].n);
    assert(tree[11]["text"].s == "Close application" && tree[13]["text"].s == "Close MobileOS");
    tree[2]["showing"] = false;
    syncCloseTarget();
    assert(!tree[hit]["visible"].n);
    assert(tree[11]["text"].s == "Close MobileOS");
    show(false);
    tree[2]["showing"] = true;
    for (int i = 0; i < 3; i++)
    {
        signal_action(gen | 1);
        assert(pending == 1);
        show(true);
        assert(opened && tree[root]["visible"].n);
        assert(closeTarget == hit && tree[hit]["visible"].n);
        assert(tree[11]["text"].s == "Close application");
        signal_action(pressed.at(hit));
        assert(pending == 2 && !pressed.contains(11) && !pressed.contains(13));
        show(false);
        assert(!tree[hit]["visible"].n);
        assert(tree[11]["text"].s == "Close MobileOS");
        assert(!opened && !tree[root]["visible"].n && tile == old);
    }
    show(true);
    tree[4]["current_foreground_app"] = 9;
    show(false);
    assert(tree[11]["text"].s == "Close application");
    tree[4]["current_foreground_app"] = 0;
    tree[11]["text"] = "Close MobileOS";
    assert(!tree[hoverIds[0]]["visible"].n && tree[hoverIds[0]]["mouse_filter"].n == 2);
    hover_row(gen | 65536);
    assert(tree[hoverIds[0]]["visible"].n && prop(102, "mouse_filter").n == 1);
    hover_row(gen);
    assert(!tree[hoverIds[0]]["visible"].n);
    tree[scroll]["size"] = Vector2(285, 188);
    tree[fields[100].id]["size"] = Vector2(285, 28);
    assert(gd_fit() == 6 && gd_width() == 285);
    show(true);
    tree[scroll]["scroll_vertical"] = 12;
    beginView();
    gd_field(50, 0, "", 0, "", 0);
    gd_field(4, 0, "Load 5%", 7, "", 0);
    tree[plots[0].box]["size"] = Vector2(480, 54);
    for (int i = 0; i < 190; i++)
        gd_line(0, i, 20, 16, 0, 1, 0);
    gd_finish(1, false, true);
    paint();
    assert(painting && plots[0].concealed && !rowReady(resolve(search)));
    while (painting)
        paint();
    assert(prop(4, "disabled").n && !plots[0].concealed && plots[0].nodes.size() == 190);
    assert(tree[plots[0].layer]["scale"].xy.x == 480.f / 768);
    needsRender = true;
    assert(!rowReady(resolve(search)));
    beginView();
    gd_field(4, 0, "Scan", 4, "", 0);
    finish(0);
    assert(!prop(4, "disabled").n && tree[scroll]["scroll_vertical"].n == 12);
    const Str hint = "Network usage over the selected range";
    for (int pass = 0; pass < 4; ++pass)
    {
        beginView();
        if (pass != 2)
            gd_field(104, 0xffffff, "50%", 3, hint.data(), hint.size());
        assert(fields[104].unchanged == (pass == 1));
        finish(0);
        assert(bool(prop(104, "visible")) == (pass != 2));
        assert(prop(104, "tooltip_text").s == hint);
        assert(prop(104, "text").s == "50%");
    }
    beginView();
    gd_field(104, 0xffffff, "80%", 3, "", 0);
    finish(0);
    assert(prop(104, "text").s == "80%" && prop(104, "tooltip_text").s.empty());
    needsRender = false;
    assert(rowReady(resolve(search)));
    gd_query("new", 3);
    assert(!rowReady(resolve(search)));
    tree[tile]["detached"] = 1;
    allowSystem = allowTitle = false;
    assert(mount(world) && tile != old && !tree.contains(old));
    assert(!tree.contains(hit) && !closeTarget);
    assert(tree[11]["text"].s == "Close MobileOS");
    build();
    assert(!titleFont && !dataFont && !acceptMono(resolve(8)));
    signal_action(gen | 1);
    hover_row(gen | 65536);
    assert(!opened && !pending && !tree[hoverIds[0]]["visible"].n);
    clear_ui();
    tree[4]["launcher_container"] = 0;
    tree[4]["fallback"] = 5;
    assert(!face(resolve(0), resolve(6)));
    allowShell = true;
    assert(mount(world));
    build();
    assert(dataFont == 7 && dataSize == 13);
}
static void finalizers()
{
    // Stale IDs and callbacks must be harmless even when only half the
    // objects in the destroyed subtree have already been reclaimed.
    int missing = 0, released = 0;
    for (int i = 0; i < 180; i++)
    {
        auto t = tile, p = root;
        tree.erase(t);
        assert(!resolve(t).is_valid());
        ++missing;
        auto old = int64_t(generation) << 32;
        clear_ui();
        assert(!resolve(p).is_valid());
        ++released;
        signal_action(old | 1);
        assert(!pending);
        assert(mount(Object(1)));
    }
    assert(missing == 180 && released == 180);
    build();
    ++worldGeneration;
    exiting(worldGeneration - 1);
    assert(active);
    exiting(worldGeneration);
    assert(!active && !opened);
    hover_row((int64_t(generation) << 32) | 65536);
    assert(!tree[hoverIds[0]]["visible"].n);
}
int main()
{
    for (int i = 1; i <= 9; ++i)
        tree[i] = {};
    dashboard();
    finalizers();
    puts("PASS dashboard, finalizers");
}
