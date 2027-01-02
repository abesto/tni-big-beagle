static Id root, panelId, grid, tile, screen, pane, home, scroll, search;
static Id mobileOS, closeTarget;
static bool capturingClose, renamedClose;
static constexpr auto desktopCaption = "Close MobileOS";
static constexpr auto appCaption = "Close application";
static int inset, pendingInset;
static Str displayedQuery;
static bool opened, active;
static int generation, worldGeneration, pending;
static bool needsRender;
static Id titleFont, dataFont;
// Hidden labels retain the font resources without restyling the desktop tile.
// Only the resource's instance ID crosses the callback boundary.
static Id face(Object control, Object font)
{
    if (!control.is_valid() || !font.is_valid())
        return 0;
    control.voidcall("add_theme_font_override", "font", font);
    return ident(font);
}
static int fontNode, fontProp;
static Id titleKeeper, dataLabel;
static bool findingTitle;
static constexpr int fontsDone = 64;
static Object sceneFont(const char *path)
{
    if (!get_node<Mod>().is_allowed_resource(path))
    {
        fontNode = fontsDone;
        return Object(0);
    }
    auto scene = object(loadv(path));
    auto state = scene.is_valid() ? object(scene("get_state")) : Object(0);
    if (!state.is_valid())
    {
        fontNode = fontsDone;
        return Object(0);
    }
    int budget = 10;
    int count = std::min<int64_t>(findingTitle ? 24 : 64, state("get_node_count"));
    for (; fontNode < count; ++fontNode, fontProp = 0)
    {
        int i = fontNode;
        if (--budget < 0)
            return Object(0);
        int n = std::min<int64_t>(findingTitle ? 32 : 40, state("get_node_property_count", i));
        for (; fontProp < n; ++fontProp)
        {
            if (--budget < 0)
                return Object(0);
            int j = fontProp;
            auto k = str(state("get_node_property_name", i, j));
            bool shellFace = !findingTitle && (k == "theme_override_fonts/normal_font" || k == "theme_override_fonts/mono_font");
            if (!shellFace && k != "theme" && k != "label_settings" && k != "theme_override_fonts/font")
                continue;
            auto v = object(state("get_node_property_value", i, j));
            if (!v.is_valid())
                continue;
            if (k == "theme")
            {
                auto font = object(v.get("default_font"));
                if (findingTitle)
                {
                    if (!font.is_valid())
                        font = object(v("get_font", "font", "Label"));
                    if (font.is_valid())
                        titleFont = face(resolve(titleKeeper), font);
                    continue;
                }
                v = font;
            }
            if (k == "label_settings")
                v = object(v.get("font"));
            if (v.is_valid())
            {
                ++fontProp;
                return v;
            }
        }
    }
    fontNode = fontsDone;
    return Object(0);
}
static int dataSize;
static bool acceptMono(Object font)
{
    if (!font.is_valid())
        return false;
    for (int px : {13, 12, 14})
    {
        auto span = [&](const char *s) {
            Vector2 size = font("get_string_size", s, 0, -1, px);
            return size.x;
        };
        auto width = span("iiiiiiiiii");
        if (width >= 60 && width <= 82 && width == span("WWWWWWWWWW") &&
            width == span("0123456789") && width == span(" @.1/2:25%"))
        {
            dataSize = px;
            return true;
        }
    }
    return false;
}
static Object mono(Object panel)
{
    dataSize = 13;
    if (get_node<Mod>().is_allowed_class("SystemFont"))
    {
        Object font(sys_node_create(Node_Create_Shortlist::CREATE_CLASSDB, "SystemFont", 10, "", 0));
        if (font.is_valid())
        {
            auto names = Array::Create();
            for (auto name : {"Cascadia Mono", "Consolas", "Menlo", "DejaVu Sans Mono", "Liberation Mono"})
                names.append(name);
            font.set("font_names", names);
            if (acceptMono(font))
                return font;
        }
    }
    auto theme = object(panel("get_theme_font", "mono_font", "RichTextLabel"));
    return acceptMono(theme) ? theme : Object(0);
}
static Object make(const char *name, Object parent)
{
    Object o(sys_node_create(Node_Create_Shortlist::CREATE_CLASSDB, name, strlen(name), "", 0));
    parent.voidcall("add_child", o);
    return o;
}
static void rect(Object o, float x, float y, float w, float h)
{
    o.set("position", Vector2(x, y));
    o.set("size", Vector2(w, h));
}
static Color rgb(unsigned c)
{
    return Color(((c >> 16) & 255) / 255.f, ((c >> 8) & 255) / 255.f, (c & 255) / 255.f, 1.f);
}
static Variant signal_action(int64_t packed)
{
    if ((packed >> 32) == generation && active)
        pending = int(packed);
    return Nil;
}
static void bind(Object o, int action)
{
    auto cb = Callable::Create<V(int64_t)>(signal_action, V((int64_t(generation) << 32) | unsigned(action)));
    o.get("pressed")("connect", cb);
}
#include "native.hpp"
static bool rowReady(Object edit)
{
    return opened && !painting && !needsRender && edit.is_valid() && str(edit.get("text")) == displayedQuery;
}
// MobileOS still sees the desktop underneath our panel. Catch pointer presses
// on the primary activator without changing its signals or foreground app.
static void syncCloseTarget()
{
    auto os = opened ? resolve(mobileOS) : Object(0);
    bool capture = opened && os.is_valid() && bool(os.get("showing"));
    if (capture == capturingClose)
        return;
    capturingClose = capture;
    auto target = resolve(closeTarget);
    if (capture && !target.is_valid())
    {
        auto control = object(os.get("activator_control"));
        if (!control.is_valid())
        {
            printf("Big Beagle: MobileOS activator unavailable\n");
            return;
        }
        auto button = object(control.get("activate_button"));
        if (!button.is_valid())
        {
            auto phone = object(control("find_child", "*Activator*", true, false));
            if (phone.is_valid())
                button = object(phone.get("activate_button"));
        }
        if (!button.is_valid())
        {
            auto candidate = object(control("find_child", "*Button*", true, false));
            if (!candidate.is_valid() || str(candidate.get("text")) != desktopCaption)
            {
                printf("Big Beagle: no close button under %s (candidate %s)\n",
                       str(control.get("name")).c_str(),
                       candidate.is_valid() ? str(candidate.get("name")).c_str() : "missing");
                return;
            }
            button = candidate;
        }
        target = make("Button", button);
        closeTarget = ident(target);
        target.set("self_modulate", Color(1, 1, 1, 0));
        target.set("focus_mode", 0);
        target.set("mouse_filter", 0);
        fill(target);
        bind(target, 2);
        printf("Big Beagle: bound Close MobileOS on %s\n", str(button.get("name")).c_str());
    }
    if (!target.is_valid())
        return;
    target.set("visible", capture);
    auto button = object(target("get_parent"));
    if (!button.is_valid())
        return;
    auto text = str(button.get("text"));
    if (capture)
    {
        renamedClose = text == desktopCaption;
        if (renamedClose)
            button.set("text", appCaption);
    }
    else if (renamedClose && text == appCaption)
    {
        // A native app can take over the same caption before we notice it.
        auto main = resolve(pane);
        auto fg = main.is_valid() ? ident(object(main.get("current_foreground_app"))) : 0;
        if (!fg || fg == home)
            button.set("text", desktopCaption);
    }
}
static void show(bool yes)
{
    auto panel = resolve(root);
    auto main = yes ? resolve(pane) : Object(0);
    opened = yes && panel.is_valid() && main.is_valid();
    if (panel.is_valid())
        panel.set("visible", opened);
    if (opened)
        home = ident(object(main.get("current_foreground_app")));
    syncCloseTarget();
}
static void clear_ui()
{
    opened = false;
    syncCloseTarget();
    for (auto id : {tile, root, closeTarget})
    {
        auto o = resolve(id);
        if (o.is_valid())
            o.voidcall("queue_free");
    }
    for (auto &f : fields)
        f = {};
    for (auto &p : plots)
        p = Plot{};
    stage = 0;
    built = false;
    generation++;
    painting = false;
    previousMode = 0;
    searchMode = -1;
    needsRender = false;
    restoreScroll = false;
    pending = 0;
    root = panelId = tile = grid = pane = screen = scroll = search = 0;
    mobileOS = closeTarget = 0;
    renamedClose = false;
    inset = pendingInset = 0;
}
static bool mount(Object world)
{
    auto os = object(world.get("mobile_os_cvl"));
    if (!os.is_valid())
        return false;
    auto s = object(os.get("screen"));
    if (!s.is_valid())
        return false;
    auto main = object(s.get("main_control"));
    if (!main.is_valid())
        main = object(os.get("screen_main"));
    if (!main.is_valid())
        main = object(s("find_child", "MainPane", true, false));
    if (!main.is_valid())
        return false;
    auto g = object(main.get("launcher_container"));
    if (!g.is_valid())
        g = object(main("find_child", "*Launcher*Container*", true, false));
    if (!g.is_valid())
        return false;
    auto oldTile = resolve(tile), oldRoot = resolve(root);
    if (root && screen == ident(s) && grid == ident(g) && pane == ident(main) &&
        oldTile.is_valid() && oldRoot.is_valid() && resolve(panelId).is_valid() &&
        bool(oldTile("is_inside_tree")) && bool(oldRoot("is_inside_tree")))
        return true;
    clear_ui();
    mobileOS = ident(os);
    pane = ident(main);
    grid = ident(g);
    screen = ident(s);
    auto btn = make("Button", g);
    tile = ident(btn);
    bind(btn, 1);
    btn.set("name", "BigBeagle");
    btn.set("custom_minimum_size", Vector2(104, 106));
    btn.set("tooltip_text", "Network and program monitoring");
    btn.set("flat", true);
    btn.set("mouse_default_cursor_shape", 2);
    // The launcher grid can give the tile more than its minimum width.
    auto icon = make("Control", btn);
    icon.set("mouse_filter", 2);
    icon.set("anchor_right", .5f);
    icon.set("anchor_left", .5f);
    icon.set("offset_left", -38);
    icon.set("offset_right", 38);
    icon.set("offset_top", 3);
    icon.set("offset_bottom", 79);
    auto plate = [&](int x, int y, int w, int h, unsigned c) {
        auto r = make("ColorRect", icon);
        rect(r, x, y, w, h);
        r.set("color", rgb(c));
        r.set("mouse_filter", 2);
    };
    plate(0, 0, 76, 76, 0xc7dbc7);
    plate(4, 4, 69, 69, 0x172e2e);
    plate(3, 3, 68, 68, 0x82c2ad);
    plate(9, 10, 56, 51, 0x18383b);
    plate(11, 12, 52, 47, 0x214a4d);
    plate(14, 53, 46, 2, 0xb3e8c9);
    int bars[] = {13, 27, 19, 35};
    for (int i = 0; i < 4; i++)
        plate(15 + i * 12, 50 - bars[i], 8, bars[i], 0x7af0c4);
    auto label = make("Label", btn);
    fill(label);
    label.set("anchor_top", .79f);
    label.set("text", "Big Beagle");
    label.set("horizontal_alignment", 1);
    label.set("mouse_filter", 2);
    // MobileOS may reflow direct children. Keep the header inset on a child
    // of our own Control so a reflow cannot reset it to the screen origin.
    auto overlay = expand(expand(make("Control", s)), true);
    root = ident(overlay);
    overlay.set("visible", false);
    overlay.set("mouse_filter", 2);
    fill(overlay);
    auto panel = make("ColorRect", overlay);
    panelId = ident(panel);
    fill(panel, 0, 41);
    panel.set("color", rgb(0x4d4f4a));
    auto heading = make("Label", panel);
    heading.set("visible", false);
    titleKeeper = ident(heading);
    titleFont = 0;
    findingTitle = true;
    fontNode = fontProp = 0;
    auto keeper = make("Label", panel);
    dataLabel = ident(keeper);
    keeper.set("visible", false);
    dataFont = face(keeper, mono(panel));
    printf("MobileOS tile installed\n");
    return true;
}
static bool fontsReady()
{
    if (findingTitle)
    {
        auto font = sceneFont("res://scenes/screen/apps/towerlink/tower_link.tscn");
        if (!font.is_valid() && fontNode < fontsDone)
            return false;
        if (font.is_valid())
            titleFont = face(resolve(titleKeeper), font);
        findingTitle = false;
        fontNode = fontProp = 0;
        return dataFont != 0;
    }
    if (!dataFont)
    {
        auto font = sceneFont("res://scenes/screen/apps/netshell/net_shell.tscn");
        if (acceptMono(font))
            dataFont = face(resolve(dataLabel), font);
        else if (fontNode < fontsDone)
            return false;
    }
    return true;
}
static void layout()
{
    auto s = resolve(screen), m = resolve(pane), panel = resolve(panelId);
    if (!s.is_valid() || !m.is_valid() || !panel.is_valid())
        return;
    Vector2 size = s.get("size"), a = s.get("global_position"), b = m.get("global_position");
    float top = b.y - a.y;
    if (!(top >= 20 && top <= size.y * .4f))
    {
        pendingInset = 0;
        if (inset)
            return;
        auto header = object(s.get("header"));
        if (!header.is_valid())
            header = object(s("find_child", "Header", true, false));
        if (!header.is_valid())
            return;
        Vector2 headerSize = header.get("size");
        top = headerSize.y + 6;
        if (!(top >= 20 && top <= size.y * .4f))
            return;
    }
    int next = int(std::floor(top)) - 3;
    // Ignore a single transient measurement during a screen resize.
    if (inset && next != inset && next != pendingInset)
    {
        pendingInset = next;
        return;
    }
    pendingInset = 0;
    if (next != inset)
    {
        inset = next;
        panel.set("offset_top", inset);
    }
}
extern "C" void gd_query(const char *p, size_t n)
{
    auto edit = resolve(search);
    if (edit.is_valid())
        edit.set("text", Str(p, n));
}
static V exiting(int64_t gen)
{
    if (gen == worldGeneration && active)
    {
        active = false;
        opened = false;
        pending = 0;
    }
    return Nil;
}
