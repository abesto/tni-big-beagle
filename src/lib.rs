#![cfg_attr(not(test), no_std)]
#[macro_use]
extern crate alloc;
use alloc::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    string::{String, ToString},
    vec::Vec,
};
use core::fmt::Write;
#[cfg(all(idle_encoding, not(native_history)))]
compile_error!("idle_encoding requires native history");
#[cfg(all(budget_probe, not(save_trials)))]
#[path = "../tests/budget_probe.rs"]
mod budget_probe;
mod history;
#[cfg(all(save_trials, any(test, budget_probe)))]
mod save_model;
use history::*;
mod ui;
mod worker;
use ui::*;
#[cfg(all(test, history_bench))]
mod history_bench;
mod save;
#[cfg(test)]
mod tests;

#[cfg(not(test))]
mod runtime {
    use core::alloc::{GlobalAlloc, Layout};
    extern "C" {
        fn malloc(n: usize) -> *mut u8;
        fn free(p: *mut u8);
        fn abort() -> !;
    }
    struct Heap;
    unsafe impl GlobalAlloc for Heap {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if l.align() > 16 {
                return core::ptr::null_mut();
            }
            malloc(l.size())
        }
        unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
            free(p)
        }
    }
    #[global_allocator]
    static ALLOCATOR: Heap = Heap;
    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        if let Some(loc) = info.location() {
            super::log(loc.file());
        }
        unsafe { abort() }
    }
    #[no_mangle]
    pub extern "C" fn rust_eh_personality() {}
}
extern "C" {
    fn gd_links() -> u32;
    fn gd_devices() -> u32;
    #[cfg(game_profile)]
    fn gd_worker_done();
    fn gd_get(h: u32, p: *const u8, n: usize) -> u32;
    fn gd_item(h: u32, k: u32) -> u32;
    fn gd_keys(h: u32) -> u32;
    fn gd_at(h: u32, i: u32) -> u32;
    fn gd_len(h: u32) -> u32;
    fn gd_string(h: u32, p: *mut u8, n: usize) -> usize;
    fn gd_number(h: u32, p: *const u8, n: usize) -> f64;
    fn gd_num(h: u32) -> f64;
    fn gd_id(h: u32) -> u64;
    fn gd_sizes(h: u32, medium: i32) -> u32;
    fn gd_binary(h: u32, p: *mut u8, n: usize) -> usize;
    fn gd_write_binary(p: *const u8, n: usize);
    fn gd_save(k: *const u8, n: usize, p: *const u8, m: usize);
    fn gd_log(p: *const u8, n: usize);
    fn gd_copy(h: u32) -> bool;
    fn gd_width() -> i32;
    fn gd_fit() -> i32;
    fn gd_query(p: *const u8, n: usize);
    fn gd_line(card: i32, x: i32, y: i32, w: i32, h: i32, weight: i32, color: u32);
    fn gd_field(slot: i32, color: u32, p: *const u8, n: usize, t: *const u8, m: usize);
    fn gd_finish(mode: i32, programs: bool, reset: bool);
}
fn log(s: &str) {
    unsafe { gd_log(s.as_ptr(), s.len()) }
}
// Only the current event may use an H. Persistent state stores instance IDs.
#[derive(Clone, Copy, Default)]
struct H(u32);
impl H {
    fn get(self, key: &str) -> Self {
        if self.0 == 0 {
            return self;
        }
        charge();
        Self(unsafe { gd_get(self.0, key.as_ptr(), key.len()) })
    }
    fn at(self, i: usize) -> Self {
        charge();
        Self(unsafe { gd_at(self.0, i as u32) })
    }
    fn len(self) -> usize {
        charge();
        unsafe { gd_len(self.0) as usize }
    }
    fn keys(self) -> Self {
        charge();
        Self(unsafe { gd_keys(self.0) })
    }
    fn item(self, k: H) -> Self {
        charge();
        Self(unsafe { gd_item(self.0, k.0) })
    }
    fn id(self) -> u64 {
        charge();
        unsafe { gd_id(self.0) }
    }
    fn num(self) -> Option<f64> {
        let v = unsafe { gd_num(self.0) };
        v.is_finite().then_some(v)
    }
    fn s(self) -> String {
        if self.0 == 0 {
            return String::new();
        }
        let mut buf = [0u8; 192];
        let n = unsafe { gd_string(self.0, buf.as_mut_ptr(), buf.len()) };
        if n <= buf.len() {
            return String::from_utf8_lossy(&buf[..n]).into_owned();
        }
        if n > LIMIT {
            return String::new();
        }
        let mut large = vec![0; n];
        unsafe {
            gd_string(self.0, large.as_mut_ptr(), n);
        }
        String::from_utf8(large).unwrap_or_default()
    }
}
static mut READS: usize = 0;
fn charge() {
    unsafe { READS += 1 }
}
fn reads() -> usize {
    unsafe { READS }
}
pub const KINDS: [&str; 7] = [
    "Network",
    "All",
    "Routers",
    "Switches",
    "Firewalls",
    "Links",
    "Servers",
];
const BUDGETS: [usize; 6] = [500, 1000, 1500, 2500, 4000, 6000];
const HORIZONS: [i32; 6] = [12, 36, 144, 288, 2016, 4032];
const RANGES: usize = if BINARY { 6 } else { 5 };
const STYLES: [&str; 4] = ["Auto", "Bars", "Lines", "Steps"];
#[derive(Default, Clone, PartialEq)]
struct Program {
    release: String,
    ordinal: usize,
    keys: [String; 4],
    name: String,
    prefix: String,
    load: bool,
    out: bool,
    rate: Option<f64>,
    cost: f64,
}
impl Program {
    fn metric_keys(prefix: &str) -> [String; 4] {
        ["process_load", "produced_last_tick", "output %", "cpu_load"]
            .map(|field| format!("{prefix}{field}"))
    }
    fn metric(&self) -> &str {
        let [load, output, percent, cpu] = &self.keys;
        if self.load {
            load
        } else if self.rate.is_some() {
            percent
        } else if self.out {
            output
        } else {
            cpu
        }
    }
}
#[derive(Default)]
struct Port {
    name: String,
    stamp: Option<f64>,
    stamp_text: String,
    keys: [String; 2],
    min: i32,
    counts: [Option<f64>; 2],
}
#[derive(Default)]
struct Target {
    id: u64,
    index: usize,
    link: bool,
    kind: usize,
    name: String,
    addr: String,
    identity: String,
    info: String,
    hint: String,
    programs: Vec<Program>,
    ports: Vec<Port>,
    start: usize,
    series: Vec<Series>,
    network_indices: [usize; 4],
    capacity: Option<(i32, f64, f64)>, // slot, refresh deadline (ms), bandwidth
    left: Option<f64>,
    check_at: f64,
    net: Option<i32>,
    detail: Option<i32>,
    full: Option<i32>,
    capped: bool,
}
impl Target {
    fn full_since(&self) -> i32 {
        self.find(RESIZE)
            .map_or(0, |s| s.last + i32::from(s.at(s.last) == Some(1.)))
    }
    fn resize(&mut self, slot: i32, mixed: bool) {
        // One slot can contain traffic at both sizes. Its peak cannot be split.
        self.put(RESIZE, slot, Some(if mixed { 1. } else { 0. }));
        self.info.clear();
    }
    fn title(&self) -> String {
        if self.link {
            self.name.clone()
        } else {
            format!("{}  {}", self.addr, self.name)
        }
    }
    fn find(&self, k: &str) -> Option<&Series> {
        self.series.iter().find(|a| a.key == k)
    }
    fn val(&self, k: &str, slot: i32) -> Option<f64> {
        self.find(k).filter(|v| v.seen >= slot - 1)?.live
    }
    fn put(&mut self, k: &str, slot: i32, v: Option<f64>) {
        self.put_at(k, slot, v, usize::MAX);
    }
    fn put_at(&mut self, k: &str, slot: i32, v: Option<f64>, hint: usize) -> usize {
        let v = v.filter(|v| v.is_finite());
        let index = if self.series.get(hint).is_some_and(|s| s.key == k) {
            Some(hint)
        } else {
            self.series.iter().position(|s| s.key == k)
        };
        if let Some(i) = index {
            if let Some(value) = v {
                self.series[i].put(slot, value);
            } else {
                self.series[i].live = None;
            }
            return i;
        }
        let Some(v) = v else {
            return usize::MAX;
        };
        if !valid(k) {
            return usize::MAX;
        }
        if self.series.len() >= 96 {
            if let Some(i) = self
                .series
                .iter()
                .position(|s| s.last <= slot - life(&s.key) || s.key.ends_with(" / sample"))
            {
                self.series.remove(i);
            } else {
                self.capped = true;
                return usize::MAX;
            }
        }
        let mut a = Series::new(k);
        a.put(slot, v);
        self.series.push(a);
        self.series.len() - 1
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    filter: usize,
    sort: usize,
    desc: bool,
}
#[derive(PartialEq, Debug)]
struct Settings {
    views: [View; 2],
    programs: bool,
    group: bool,
    all: bool,
    manual: usize,
    horizon: usize,
    bin: i32,
    budget: usize,
    style: usize,
    hidden: BTreeSet<String>,
}
impl Default for Settings {
    fn default() -> Self {
        let v = View {
            filter: 0,
            sort: 2,
            desc: true,
        };
        Self {
            views: [v, View { filter: 6, ..v }],
            programs: false,
            group: true,
            all: false,
            manual: 0,
            horizon: 0,
            bin: 1,
            budget: 4, // 4,000 logical reads/s
            style: 0,
            hidden: BTreeSet::new(),
        }
    }
}
#[derive(Default)]
struct Scan {
    offline: Vec<(u64, usize)>,
    link: bool,
    index: usize,
    items: Vec<Target>,
    misses: u8,
}
#[derive(Default)]
struct App {
    #[cfg(all(save_trials, wire_cache))]
    wire: save_model::Wire,
    settings: Settings,
    ui: Ui,
    tick: u64,
    minute: i32,
    session_minute: Option<i32>,
    slot: i32,
    paused: bool,
    targets: BTreeMap<u64, Target>,
    order: Vec<u64>,
    scan: Option<Scan>,
    retry: u64,
    sweep: usize,
    background: usize,
    jobs: VecDeque<u64>,
    next: f64,
    passes: u64,
    timer_checks: u64,
    details: u64,
    clock_ms: f64,
    wake_ms: f64,
    speed: Option<f64>,
    #[cfg(idle_encoding)]
    defer_pack: bool,
    #[cfg(all(test, idle_encoding))]
    prepared: usize,
    pack_cursor: usize,
    pack_series: usize,
    fast: bool,
    last_slot: Option<i32>,
    start: u64,
    last_reads: usize,
    read_sum: usize,
    #[cfg(game_profile)]
    coverage: (usize, usize, usize),
    #[cfg(game_profile)]
    baseline: (usize, u64, u64, i32, u64, u64),
    fields: BTreeMap<String, (usize, Vec<String>)>,
    payload: Vec<u8>,
    version: u8,
    offset: usize,
    waiting: BTreeMap<String, Vec<Series>>,
    ids: BTreeMap<String, u64>,
    restored: usize,
    imported_bytes: usize,
    blocked: bool,
    truncated: bool,
    late: VecDeque<String>,
    imported: bool,
    observed: u64,
    nonzero: u64,
}
impl App {
    fn view(&self) -> View {
        self.settings.views[self.settings.programs as usize]
    }
    fn scan(&mut self) {
        if self.scan.is_none() {
            self.scan = Some(Scan::default());
        }
    }
    fn new_world(&mut self) {
        if !self.imported {
            *self = Self::default();
        }
        self.imported = false;
        self.scan();
        self.ui.refresh = true;
    }
}
#[cfg(not(any(test, budget_probe)))]
#[no_mangle]
pub extern "C" fn beagle_event(event: i32, arg: i32, ms: f64) {
    // The C++ dispatcher serializes events and queues signal callbacks.
    static mut STATE: Option<App> = None;
    let a = unsafe { (&mut *core::ptr::addr_of_mut!(STATE)).get_or_insert_with(App::default) };
    match event {
        0 => a.new_world(),
        1 => {
            a.imported = false;
            a.action(arg);
            a.tick(ms);
            #[cfg(game_profile)]
            unsafe {
                gd_worker_done()
            }
            a.flush_dirty();
        }
        2 => a.render(),
        3 => {
            *a = App::default();
            a.import();
            a.imported = true;
            a.scan();
        }
        4 => a.export(),
        #[cfg(game_profile)]
        6 => {
            a.coverage = (0, 0, 0);
            a.baseline = (
                a.read_sum,
                a.passes,
                a.observed,
                a.minute,
                a.timer_checks,
                a.details,
            );
        }
        #[cfg(game_profile)]
        7 => {
            let (reads, passes, observed, minute, timers, details) = a.baseline;
            let (eligible, covered, detailed) = a.coverage;
            log(&format!(
                "measured budget={} reads={} passes={} network={} min={minute}..{} targets={} restored={} timers={} details={} speed_milli={} eligible={eligible} covered={covered} detailed={detailed}",
                BUDGETS[a.settings.budget],
                a.read_sum - reads,
                a.passes - passes,
                a.observed - observed,
                a.minute,
                a.targets.len(),
                a.restored,
                a.timer_checks - timers,
                a.details - details,
                (a.speed.unwrap_or(0.) * 1000.) as i32
            ));
        }
        _ => (),
    }
}
