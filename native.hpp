// Native MobileOS controls. Only instance IDs survive a sandbox callback.
// Slot numbers mirror ui.rs: buttons, section controls, rows and cards.
struct Value
{
    Str text, tip;
    unsigned color = 0xffffff;
    bool visible = false;
};
struct Field
{
    Id id = 0;
    Value last, next;
    bool unchanged = false;
};
struct Stroke
{
    int x, y, w, h, weight;
    unsigned color;
    bool operator==(const Stroke &) const = default;
};
struct Plot
{
    Id box = 0, layer = 0;
    bool concealed = true;
    std::vector<Id> nodes;
    std::vector<Stroke> next, last;
    float width = 0;
};
static Field fields[680];
static Plot plots[5];
static Id boxId, browserId, rowsId, detailId, cardsId;
static int stage, fieldIndex, cardIndex;
static size_t segment;
static constexpr int firstTip = 440;
static constexpr int strokeBudget = 96;
static bool painting, built;
static int previousMode, searchMode = -1;
static int64_t fleetScroll;
static bool restoreScroll;
static void fill(Object o, int l = 0, int t = 0, int r = 0, int b = 0)
{
    o.set("anchor_right", 1.f);
    o.set("anchor_bottom", 1.f);
    o.set("offset_left", l);
    o.set("offset_top", t);
    o.set("offset_right", r);
    o.set("offset_bottom", b);
}
static Object slot(Object o, int n)
{
    if (n)
    {
        fields[n].id = ident(o);
        o.set("visible", false);
    }
    return o;
}
static Object expand(Object o, bool vertical = false)
{
    o.set(vertical ? "size_flags_vertical" : "size_flags_horizontal", 3);
    return o;
}
static Object horizontal(Object p)
{
    return make("HBoxContainer", p);
}
static Object background(Object p, unsigned c)
{
    auto o = make("ColorRect", p);
    o.set("color", rgb(c));
    o.set("mouse_filter", 2);
    return o;
}
static Object band(Object p, unsigned c)
{
    auto o = make("MarginContainer", p);
    background(o, c);
    return o;
}
static void rule(Object p)
{
    background(p, 0x61635c).set("custom_minimum_size", Vector2(0, 1));
}
static void typeface(Object o, Id font, int size)
{
    if (font)
        face(o, resolve(font));
    o.voidcall("add_theme_font_size_override", "font_size", size);
}
static Object caption(Object p, int n, int size = 0, bool stretch = true)
{
    auto o = slot(make("Label", p), n);
    if (stretch)
    {
        expand(o);
        o.set("clip_text", true);
    }
    if (size)
        typeface(o, size == 18 ? titleFont : dataFont, size);
    o.set("mouse_filter", 1);
    return o;
}
static Object button(Object p, int n, int action = 0, int size = 16)
{
    auto o = slot(make("Button", p), n);
    if (size)
        typeface(o, titleFont, size);
    o.set("focus_mode", 0);
    bind(o, action ? action : n);
    return o;
}
static void column(Object o, int i)
{
    const int widths[] = {0, 82, 54, 53, 78, 68};
    o.set("clip_text", true);
    if (i)
        o.set("custom_minimum_size", Vector2(widths[i], 0));
    else
        expand(o);
}
static Id hoverIds[36];
static Variant hover_row(int64_t packed)
{
    if ((packed >> 32) == generation && active)
    {
        auto shade = resolve(hoverIds[int(packed & 0xffff)]);
        if (shade.is_valid())
            shade.set("visible", bool(packed & 65536));
    }
    return Nil;
}
static void buildRow(int i)
{
    int n = 100 + 8 * i;
    auto group = slot(make("MarginContainer", resolve(rowsId)), n);
    slot(background(group, 0x2a2b29), n + 1);
    auto hover = background(group, 0x17524f);
    hover.set("visible", false);
    auto hit = button(group, 0, 100 + i, 0);
    hit.set("text", " ");
    hit.set("flat", true);
    hit.set("mouse_default_cursor_shape", 2);
    for (int enter = 0; enter <= 1; ++enter)
    {
        auto cb = Callable::Create<V(int64_t)>(hover_row, V((int64_t(generation) << 32) | (enter << 16) | i));
        hit.get(enter ? "mouse_entered" : "mouse_exited")("connect", cb);
    }
    hoverIds[i] = ident(hover);
    auto line = horizontal(hit);
    fill(line, 5, 0, -8);
    line.set("mouse_filter", 1);
    line.set("mouse_default_cursor_shape", 2);
    for (int j = 0; j < 6; ++j)
    {
        auto o = caption(line, n + 2 + j, dataSize, false);
        column(o, j);
        o.set("mouse_default_cursor_shape", 2);
        if (j)
            o.set("horizontal_alignment", 2);
    }
}
static void buildCard(int i)
{
    int n = 390 + 10 * i;
    auto pad = make("MarginContainer", slot(band(resolve(cardsId), 0x262e30), n));
    for (auto side : {"margin_left", "margin_right", "margin_top", "margin_bottom"})
        pad.voidcall("add_theme_constant_override", side, 6);
    auto body = make("VBoxContainer", pad);
    auto head = horizontal(body);
    caption(head, n + 1, 14);
    caption(head, n + 2, 13, false);
    auto values = horizontal(body);
    caption(values, n + 3, 13, false);
    caption(values, n + 4, 13).set("horizontal_alignment", 2);
    auto plot = make("Control", band(body, 0x161d21));
    plot.set("custom_minimum_size", Vector2(150, 54));
    plots[i].box = ident(plot);
    // The box must participate in Godot layout even before its first paint.
    auto layer = make("Control", plot);
    // Keep stroke coordinates independent of deferred container layout.
    layer.set("size", Vector2(768, 54));
    layer.set("mouse_filter", 2);
    layer.set("visible", false);
    plots[i].layer = ident(layer);
    if (!i)
    {
        auto ref = slot(horizontal(body), n + 5);
        caption(ref, n + 6, 13);
        caption(ref, 60, 13, false);
    }
    auto axis = horizontal(body);
    for (int j = 0; j < 3; j++)
        caption(axis, n + 7 + j, 12).set("horizontal_alignment", j);
}
static Object addStroke(Plot &p, Object layer)
{
    auto o = make("ColorRect", layer);
    o.set("mouse_filter", 2);
    o.set("visible", false);
    p.nodes.push_back(ident(o));
    return o;
}
// Spread node construction across callbacks, as the Lua coroutine does.
static void buildStep()
{
    int s = stage++;
    // Preallocate two strokes per sample, enough for a full line or step trace.
    if (s >= 65)
    {
        int first = (s - 65) * 24;
        auto &p = plots[first / 96];
        auto layer = resolve(p.layer);
        for (int i = 0; i < 24; ++i)
            addStroke(p, layer);
        built = first + 24 == 5 * 96;
        return;
    }
    if (s >= 45)
    {
        int first = (s - 45) * 12;
        auto box = resolve(plots[first / 48].box);
        for (int i = first; i < first + 12; ++i)
        {
            auto o = make("Control", box);
            // The parent card controls visibility. Hover areas never affect layout.
            fields[firstTip + i].id = ident(o);
            o.set("anchor_left", (i % 48) / 48.f);
            o.set("anchor_right", (i % 48 + 1) / 48.f);
            o.set("anchor_bottom", 1.f);
            o.set("mouse_filter", 1);
        }
        return;
    }
    if (s == 0)
    {
        auto box = make("VBoxContainer", resolve(panelId));
        boxId = ident(box);
        fill(box, 8, 5, -12, -5);
        auto head = horizontal(box);
        auto icon = make("Control", head);
        icon.set("custom_minimum_size", Vector2(22, 20));
        float heights[] = {.36f, .71f, .48f, .94f};
        for (int j = 0; j < 4; j++)
        {
            auto o = background(icon, 0x5cdbb5);
            o.set("anchor_left", j / 4.f);
            o.set("anchor_right", (j + .75f) / 4);
            o.set("anchor_top", 1 - heights[j]);
            o.set("anchor_bottom", 1.f);
        }
        caption(head, 40, 18);
        button(head, 3);
        button(head, 4);
        button(head, 2);
        caption(box, 41, 13);
        auto budget = slot(horizontal(box), 42);
        button(budget, 5);
        button(budget, 6);
        rule(box);
    }
    else if (s == 1)
    {
        auto browser = slot(expand(make("VBoxContainer", resolve(boxId)), true), 43);
        browserId = ident(browser);
        auto tabs = horizontal(slot(band(browser, 0x222421), 54));
        expand(button(tabs, 7, 7, 17));
        expand(button(tabs, 8, 8, 17));
        auto query = horizontal(browser);
        auto edit = expand(make("LineEdit", query));
        search = ident(edit);
        typeface(edit, titleFont, 16);
        edit.set("clear_button_enabled", true);
        button(query, 37);
        button(query, 59, 31);
        button(query, 19);
        auto filters = slot(horizontal(browser), 55);
        for (int i = 11; i <= 16; i++)
            button(filters, i);
        auto programs = slot(horizontal(browser), 56);
        button(programs, 44, 16);
        button(programs, 45, 11);
        button(programs, 18);
        button(programs, 17);
        rule(browser);
    }
    else if (s == 2)
    {
        auto browser = resolve(browserId);
        auto status = horizontal(browser);
        caption(status, 46);
        button(status, 20);
        auto titles = horizontal(slot(band(browser, 0x1d1f1c), 47));
        for (int i = 0; i < 6; i++)
        {
            auto o = button(titles, 21 + i);
            column(o, i);
            if (!i)
                o.set("alignment", 0);
        }
        make("Control", titles).set("custom_minimum_size", Vector2(4, 0));
        auto view = expand(make("ScrollContainer", browser), true);
        scroll = ident(view);
        auto rows = expand(make("VBoxContainer", view));
        rowsId = ident(rows);
        caption(rows, 48);
        auto page = horizontal(band(browser, 0x222421));
        button(page, 27);
        caption(page, 49);
        button(page, 29);
        button(page, 30);
        button(page, 28);
    }
    else if (s < 39)
        buildRow(s - 3);
    else if (s == 39)
    {
        auto detail = slot(expand(make("VBoxContainer", resolve(boxId)), true), 50);
        auto target = horizontal(detail);
        button(target, 31);
        button(target, 32);
        expand(make("Control", target));
        button(target, 34);
        button(target, 35);
        button(target, 33);
        auto identity = horizontal(detail);
        caption(identity, 51, 17);
        button(identity, 36);
        auto info = caption(detail, 52, 13);
        info.set("clip_text", false);
        info.set("autowrap_mode", 2);
        info.set("custom_minimum_size", Vector2(0, 18));
        auto view = expand(make("ScrollContainer", detail), true);
        detailId = ident(view);
        auto cards = expand(make("VBoxContainer", view));
        cardsId = ident(cards);
        cards.voidcall("add_theme_constant_override", "separation", 6);
        caption(cards, 53);
    }
    else
    {
        buildCard(s - 40);
    }
}

extern "C" int gd_width()
{
    Vector2 size = resolve(scroll).get("size");
    return size.x > 0 ? int(size.x) : 450;
}
extern "C" int gd_fit()
{
    auto first = resolve(fields[100].id), rows = resolve(rowsId);
    if (!first.is_valid() || !rows.is_valid())
        return 20;
    Vector2 size = resolve(scroll).get("size"), row = first.get("size");
    int gap = int64_t(rows("get_theme_constant", "separation"));
    return row.y > 0 && size.y > 0 ? int((size.y + gap) / (row.y + gap)) : 20;
}
extern "C" void gd_field(int n, unsigned color, const char *p, size_t len, const char *t, size_t m)
{
    if (n >= firstTip && n < int(std::size(fields)))
    {
        fields[n].next.tip.assign(t, m);
        fields[n].next.visible = true;
    }
    else if (n > 0 && n < firstTip)
    {
        auto &f = fields[n];
        if (f.last.visible && f.last.color == color && f.last.text == std::string_view(p, len) &&
            f.last.tip == std::string_view(t, m))
        {
            f.unchanged = true;
            return;
        }
        f.unchanged = false;
        auto &v = f.next;
        v.text.assign(p, len);
        v.tip.assign(t, m);
        v.color = color;
        v.visible = true;
    }
}
extern "C" void gd_line(int card, int x, int y, int w, int h, int weight, unsigned color)
{
    if (card >= 0 && card < 5)
        plots[card].next.push_back({x, y, w, h, weight, color});
}
static void beginView()
{
    for (auto &f : fields)
        f.unchanged = f.next.visible = false;
    for (auto &p : plots)
        p.next.clear();
}
extern "C" void gd_finish(int mode, bool programs, bool reset)
{
    if (previousMode == 0 && mode != 0)
        fleetScroll = int64_t(resolve(scroll).get("scroll_vertical"));
    restoreScroll = previousMode != 0 && mode == 0;
    previousMode = mode;
    if (reset && !restoreScroll)
        resolve(mode == 1 ? detailId : scroll).set("scroll_vertical", 0);
    int prompt = mode == 0 && programs ? 4 : mode;
    if (mode != 1 && searchMode != prompt)
    {
        searchMode = prompt;
        resolve(search).set("placeholder_text", mode == 3   ? "Find a program"
                                                : mode == 2 ? "Find a metric or program"
                                                : programs  ? "Program, model or @address"
                                                            : "Find model or @address");
    }
    fieldIndex = segment = 0;
    cardIndex = mode == 1 ? 0 : 5;
    painting = true;
}
static void paintFields(int end, int budget)
{
    while (fieldIndex < end && budget > 0)
    {
        // Preserve the hidden browser or device subtree for the return trip.
        if (fieldIndex == 100 && fields[50].last.visible)
            fieldIndex = 390;
        if (fieldIndex == 390 && !fields[50].last.visible)
        {
            fieldIndex = firstTip;
            break;
        }
        auto &f = fields[fieldIndex++];
        auto &v = f.next;
        if (!f.id || f.unchanged || (!v.visible && !f.last.visible))
            continue;
        auto o = resolve(f.id);
        if (!o.is_valid())
            continue;
        if (&f == &fields[4] && v.visible && f.last.text != v.text)
            o.set("disabled", v.text.starts_with("Load"));
        if (f.last.visible != v.visible)
            o.set("visible", v.visible);
        if (v.visible)
        {
            if (!v.text.empty() && v.text != f.last.text)
                o.set("text", v.text);
            if (v.color != f.last.color || (!f.last.visible && !v.text.empty()))
                o.set("self_modulate", rgb(v.color));
            if (v.tip != f.last.tip || !f.last.visible)
                o.set("tooltip_text", v.tip);
        }
        if (v.visible)
            std::swap(f.last, v);
        else
            f.last.visible = false;
        budget -= 2;
    }
}
static void conceal(Plot &p)
{
    if (!p.concealed)
    {
        resolve(p.layer).set("visible", false);
        p.concealed = true;
    }
}
static void paint()
{
    static int64_t openedAt = -1;
    if (fieldIndex < firstTip)
    {
        bool entering = fields[50].next.visible && !fields[50].last.visible;
        if (entering)
        {
            openedAt = int64_t(Engine::get_singleton()("get_process_frames"));
            for (auto &p : plots)
                conceal(p);
        }
        paintFields(firstTip, cardIndex == 0 ? 192 : 48);
        if (fieldIndex < firstTip)
            return;
        if (!fields[50].last.visible)
        {
            if (restoreScroll)
            {
                resolve(scroll).voidcall("set_deferred", "scroll_vertical", fleetScroll);
                restoreScroll = false;
            }
            painting = false;
            return;
        }
    }
    int budget = strokeBudget;
    while (cardIndex < 5 && budget > 0)
    {
        auto &p = plots[cardIndex];
        constexpr float sy = 54.f / 88;
        while (segment < std::max(p.next.size(), p.last.size()) && budget > 0)
        {
            auto i = segment++;
            if (i >= p.next.size())
            {
                resolve(p.nodes[i]).set("visible", false);
                --budget;
                continue;
            }
            auto &d = p.next[i];
            if (i < p.last.size() && p.last[i] == d)
                continue;
            bool create = i == p.nodes.size();
            auto o = create ? addStroke(p, resolve(p.layer)) : resolve(p.nodes[i]);
            if (create)
                budget -= 3;
            if (i >= p.last.size())
                o.set("visible", true);
            float dx = d.w, dy = d.h * sy;
            rect(o, d.x, d.y * sy, std::max(1.f, std::hypot(dx, dy)), std::max(1.f, d.weight * sy));
            if (d.h || i >= p.last.size() || p.last[i].h)
                o.set("rotation", std::atan2(dy, dx));
            if (i >= p.last.size() || p.last[i].color != d.color)
                o.set("color", rgb(d.color));
            --budget;
        }
        if (segment < std::max(p.next.size(), p.last.size()))
        {
            conceal(p);
            return;
        }
        p.last.swap(p.next);
        segment = 0;
        ++cardIndex;
    }
    if (cardIndex < 5)
        return;
    // All batches share the same local space. Scale the completed traces
    // together after layout, including when the viewport changes mid-paint.
    for (auto &p : plots)
    {
        if (p.last.empty())
            continue;
        Vector2 size = resolve(p.box).get("size");
        if (size.x < 1)
            return;
        if (p.width != size.x)
        {
            resolve(p.layer).set("scale", Vector2(size.x / 768.f, 1));
            p.width = size.x;
        }
    }
    for (auto &p : plots)
        if (p.concealed && !p.last.empty())
        {
            resolve(p.layer).set("visible", true);
            p.concealed = false;
        }

    if (openedAt >= 0)
    {
        size_t count = 0;
        for (auto &p : plots)
            count += p.last.size();
        auto now = int64_t(Engine::get_singleton()("get_process_frames"));
        printf("Charts ready: %u strokes after %u frames\n", unsigned(count), unsigned(now - openedAt));
        openedAt = -1;
    }

    // Hover text is independent of geometry and can finish after presentation.
    int tips = 48;
    while (fieldIndex < int(std::size(fields)) && tips > 0)
    {
        auto &f = fields[fieldIndex++];
        if (f.next.visible && f.next.tip != f.last.tip)
        {
            resolve(f.id).set("tooltip_text", f.next.tip);
            f.last.tip.swap(f.next.tip);
            --tips;
        }
    }
    painting = fieldIndex < int(std::size(fields));
}