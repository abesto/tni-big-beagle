// Passive profiling only. Keep phase=-1 for historical log readers.
// Count SDK/adapter ECALL instructions. The SDK wrappers for native memory
// operations use 480..499. Godot calls start at 500 (see SDK syscalls.h).
extern "C" {
volatile uint32_t bb_ecalls[81] = {};
}
static int64_t since, baseFrame;
static int64_t micros()
{
    return Time::get_singleton().get_ticks_usec();
}
static int64_t workerStart, workerEnd, packEnd;
extern "C" void gd_worker_done()
{
    workerEnd = micros();
}
// SDK native memory calls 480..482 are malloc, calloc and realloc.
static uint32_t allocations()
{
    return bb_ecalls[0] + bb_ecalls[1] + bb_ecalls[2];
}
struct UiFrame
{
    uint32_t layoutUs = 0, renderUs = 0, paintUs = 0, allocs = 0;
    bool rendered = false;
};
static struct UiWindow
{
    unsigned visible = 0, device = 0, renders = 0, slow = 0, peakFrame = 0, peakPeriod = 0;
    uint32_t layoutMax = 0, renderMax = 0, paintMax = 0, uiMax = 0, packMax = 0;
    uint32_t allocs = 0, allocMax = 0, callbackMax = 0;
    unsigned slowFrames[12] = {};
    void add(const UiFrame &f, int64_t begin, int64_t end, bool shown)
    {
        uint32_t ui = end - packEnd;
        visible += shown;
        device += shown && previousMode == 1;
        renders += f.rendered;
        allocs += f.allocs;
        allocMax = std::max(allocMax, f.allocs);
        layoutMax = std::max(layoutMax, f.layoutUs);
        renderMax = std::max(renderMax, f.renderUs);
        paintMax = std::max(paintMax, f.paintUs);
        packMax = std::max(packMax, uint32_t(packEnd - workerEnd));
        callbackMax = std::max(callbackMax, uint32_t(end - begin));
        if (ui > uiMax)
        {
            uiMax = ui;
            peakFrame = frame;
        }
        if (ui >= 8000)
        {
            if (slow < std::size(slowFrames))
                slowFrames[slow] = frame;
            ++slow;
        }
    }
    void report()
    {
        printf("ui_frames end=%u visible=%u device=%u renders=%u slow8=%u peak_frame=%u ui_max_us=%u "
               "layout_max_us=%u render_max_us=%u paint_max_us=%u pack_max_us=%u callback_max_us=%u "
               "ui_allocs=%u ui_alloc_max=%u gap_max_us=%u\n",
               frame, visible, device, renders, slow, peakFrame, uiMax, layoutMax, renderMax, paintMax,
               packMax, callbackMax, allocs, allocMax, peakPeriod);
        if (slow)
            printf("ui_slow first_frames=%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u,%u\n",
                   slowFrames[0], slowFrames[1], slowFrames[2], slowFrames[3], slowFrames[4], slowFrames[5],
                   slowFrames[6], slowFrames[7], slowFrames[8], slowFrames[9], slowFrames[10], slowFrames[11]);
        *this = {};
    }
} uiWindow;
struct StageTimes
{
    int count = 0;
    int64_t setup = 0, worker = 0, pack = 0, ui = 0;
    void add(int64_t begin, int64_t end)
    {
        ++count;
        setup += workerStart - begin;
        worker += workerEnd - workerStart;
        pack += packEnd - workerEnd;
        ui += end - packEnd;
    }
    void report(Object world)
    {
        printf("stages phase=-1 callbacks=%d speed_milli=%d open=%d setup_us=%lld worker_us=%lld pack_us=%lld ui_us=%lld\n",
               count, int(double(world.get("time_mult")) * 1000), int(opened),
               (long long)setup, (long long)worker, (long long)pack, (long long)ui);
        *this = {};
    }
};
static StageTimes stages;
// Unsigned deltas tolerate counter wrap between windows. Include setup, worker,
// packing, UI, profiler clocks and in-window logging. Exclude window reports.
static uint32_t initialCalls[81];
static void startCalls()
{
    for (unsigned i = 0; i < 81; ++i)
        initialCalls[i] = bb_ecalls[i];
}
static void reportCalls()
{
    uint32_t counts[81], native = 0, godot = 0;
    for (unsigned i = 0; i < 81; ++i)
    {
        counts[i] = bb_ecalls[i] - initialCalls[i];
        if (i < 20)
            native += counts[i];
        else if (i < 80)
            godot += counts[i];
    }
    printf("heap_calls alloc=%u calloc=%u realloc=%u free=%u copy=%u set=%u move=%u\n",
           counts[0], counts[1], counts[2], counts[3], counts[5], counts[6], counts[7]);
    printf("ecalls phase=-1 fast=1 compare=0 godot=%u native=%u other=%u property=%u method=%u array_ops=%u array_at=%u array_len=%u dictionary=%u\n",
           godot, native, counts[80], counts[65],
           counts[26], counts[41], counts[42], counts[43], counts[44]);
}
static bool passiveStarted;
static void measure(int64_t begin, int64_t frameNum, Object world, const UiFrame &ui, bool shown)
{
    auto end = micros();
    static int64_t previousBegin;
    auto gap = begin - previousBegin;
    previousBegin = begin;
    if (frame == 1 || !passiveStarted)
    {
        stages = {};
        uiWindow = {};
        since = end;
        baseFrame = frameNum;
        run(6);
        startCalls();
        passiveStarted = true;
        return;
    }
    uiWindow.add(ui, begin, end, shown);
    uiWindow.peakPeriod = std::max(uiWindow.peakPeriod, uint32_t(gap));
    stages.add(begin, end);
    if (stages.count >= 600)
    {
        reportCalls();
        printf("passive us=%lld frames=%lld\n", (long long)(end - since), (long long)(frameNum - baseFrame));
        uiWindow.report();
        stages.report(world);
        run(7);
        run(6);
        startCalls();
        since = end;
        baseFrame = frameNum;
    }
    return;
}
static void fingerprint(const uint8_t *data, size_t n)
{
    uint64_t h = 0;
    for (size_t i = 0; i < n; ++i)
        h = h * 31 + data[i];
    printf("BBH%c bytes=%zu check=%llx\n", n >= 4 ? data[3] : '?', n, (unsigned long long)h);
}

// libriscv exposes the instruction counter (including syscall penalties) via
// RDCYCLE. Read it before returning, then log on the next tick to avoid
// charging the report to the save. Keep the absolute value for headroom.
static uint64_t instructions()
{
    uint64_t value;
    asm volatile("rdcycle %0" : "=r"(value) : : "memory");
    return value;
}
static void reportLimits(Mod mod)
{
    printf("sandbox_budget units=%lld timeouts=%lld\n",
           (long long)mod.get_instructions_max(), (long long)mod.get_timeouts());
}
static struct SaveSample
{
    bool pending, completed;
    int64_t units, timeouts, beginUs, elapsedUs;
    uint64_t start, end, beforeHash, afterHash;
    size_t bytes;
    int64_t readyUs, hashUs, base64Us, writtenUs;
    int64_t nativeUs, checkUs;
    bool native, checked;
    uint64_t readyCount, packCount;
    size_t records, dirty, dirtyBytes, rawBytes, wireBytes, budget;
    uint32_t allocStart, encodeAllocs;
    int version, speed;
    bool replay, paused, truncated;
} sample;

// Sampling the host clock thousands of times would distort the save. Only
// count guest instructions around dirty records, keeping the actual pack order.
extern "C" uint64_t gd_pack_start()
{
    return instructions();
}
extern "C" void gd_record_packed(uint64_t start, size_t size)
{
    if (start)
    {
        sample.packCount += instructions() - start;
        ++sample.dirty;
        sample.dirtyBytes += size;
    }
    ++sample.records;
}
extern "C" void gd_history_ready(uint8_t version, bool replay, size_t size, size_t budget,
                                  int speed, bool paused, bool truncated)
{
    sample.encodeAllocs = allocations() - sample.allocStart;
    sample.readyCount = instructions();
    sample.readyUs = micros();
    sample.version = version;
    sample.replay = replay;
    sample.rawBytes = sample.wireBytes = size;
    sample.budget = budget;
    sample.speed = speed;
    sample.paused = paused;
    sample.truncated = truncated;
}
static void base64Ready(size_t size)
{
    sample.base64Us = micros() - sample.readyUs - sample.hashUs;
    sample.wireBytes = size;
}
static void writeProfileHistory(const char *key, const uint8_t *p, size_t n)
{
    if (native64 != Native64::Unavailable)
    {
        auto start = micros();
        V encoded = nativeHistory(p, n);
        auto finish = micros();
        sample.nativeUs = finish - start;
        if (!encoded.is_nil())
        {
            if (native64 == Native64::CheckFirstSave)
            {
                sample.checked = true;
                native64 = encoded.as_std_string() == history_base64(p, n)
                               ? Native64::Ready : Native64::Unavailable;
                sample.checkUs = micros() - finish;
            }
            if (native64 == Native64::Ready)
            {
                sample.native = true;
                base64Ready((n * 4 + 2) / 3);
                pool[1].as_dictionary().set(key, encoded);
                return;
            }
        }
    }
    auto out = history_base64(p, n);
    base64Ready(out.size());
    pool[1].as_dictionary().set(key, out);
}
extern "C" void gd_history_written()
{
    sample.writtenUs = micros();
}

static void reportSave()
{
    if (!sample.pending)
        return;
    sample.pending = false;
    printf("save_budget completed=%d units=%lld timeouts_before=%lld timeouts_after=%lld us=%lld bytes=%zu start=%llu end=%llu hash_start=%llu hash_end=%llu\n",
           int(sample.completed), (long long)sample.units, (long long)sample.timeouts,
           (long long)get_node<Mod>().get_timeouts(), (long long)sample.elapsedUs, sample.bytes,
           (unsigned long long)sample.start, (unsigned long long)sample.end,
           (unsigned long long)sample.beforeHash, (unsigned long long)sample.afterHash);
}
static void beginSave()
{
    reportSave();
    sample = {};
    auto mod = get_node<Mod>();
    sample.units = mod.get_instructions_max();
    sample.timeouts = mod.get_timeouts();
    sample.pending = true;
    printf("save_budget_begin units=%lld timeouts=%lld\n", (long long)sample.units, (long long)sample.timeouts);
    sample.beginUs = micros();
    sample.allocStart = allocations();
    sample.start = instructions();
}
static void savePayload(const uint8_t *data, size_t n)
{
    sample.bytes = n;
    sample.beforeHash = instructions();
    fingerprint(data, n);
    sample.afterHash = instructions();
    sample.hashUs = micros() - sample.readyUs;
}
static void endSave()
{
    sample.elapsedUs = micros() - sample.beginUs;
    sample.end = instructions();
    sample.completed = true;
    // Emit now even when a manual save is followed immediately by quitting.
    if (sample.version >= 4)
        printf("save_base64 native=%d native_us=%lld checked=%d check_us=%lld\n",
               int(sample.native), (long long)sample.nativeUs, int(sample.checked), (long long)sample.checkUs);
    printf("save_heap encode_allocs=%u total_allocs=%u\n", sample.encodeAllocs, allocations() - sample.allocStart);
    printf("save_stages version=%d replay=%d truncated=%d budget=%zu speed_milli=%d paused=%d "
           "records=%zu dirty=%zu dirty_bytes=%zu raw=%zu wire=%zu pack_ins=%llu encode_ins=%llu "
           "encode_us=%lld hash_us=%lld base64_us=%lld dictionary_us=%lld tail_us=%lld total_us=%lld\n",
           sample.version, int(sample.replay), int(sample.truncated), sample.budget, sample.speed, int(sample.paused),
           sample.records, sample.dirty, sample.dirtyBytes, sample.rawBytes, sample.wireBytes,
           (unsigned long long)sample.packCount, (unsigned long long)(sample.readyCount - sample.start),
           (long long)(sample.readyUs - sample.beginUs), (long long)sample.hashUs, (long long)sample.base64Us,
           (long long)(sample.writtenUs - sample.readyUs - sample.hashUs - sample.base64Us),
           (long long)(sample.elapsedUs - (sample.writtenUs - sample.beginUs)), (long long)sample.elapsedUs);
}