//! Fixed ABI fixture for the closed-dashboard schedule in tests/profile.lua.
use super::*;
use std::cell::Cell;
use std::cell::RefCell;
mod capture;
#[cfg(not(history_bench))]
mod dashboard;
#[cfg(all(block_history, small_blocks))]
mod migration;
#[path = "fixture/persistence.rs"]
mod persistence;
#[path = "fixture/worker_cases.rs"]
mod worker_cases;
pub(crate) use capture::*;
// Both ABI tests use the same single-threaded host read counter.
pub(crate) fn lock_host() -> std::sync::MutexGuard<'static, ()> {
    static HOST: std::sync::Mutex<()> = std::sync::Mutex::new(());
    HOST.lock().unwrap_or_else(|e| e.into_inner())
}
thread_local! {
    #[cfg(save_trials)]
    pub(crate) static TRIAL_SPEED:Cell<f64>=Cell::new(f64::NAN);
    static PROPS:RefCell<BTreeMap<(u32,String),u32>>=Default::default();
    static TEXT:RefCell<BTreeMap<u32,String>>=Default::default();
    static BYTES:std::cell::RefCell<Vec<u8>>=Default::default();
    static LEGACY:RefCell<Vec<u8>>=Default::default();
    static SAVE:std::cell::RefCell<BTreeMap<String,String>>=Default::default();
    static MIN:Cell<u32>=Cell::new(720);
    static TICK:Cell<u32>=Cell::new(0);
    static ID_LOOKUPS:Cell<usize>=Cell::new(0);
    static DEVICES_AVAILABLE:Cell<bool>=Cell::new(true);
    static CONTROLLER_MISSING:Cell<u32>=Cell::new(0);
    static ARRAYS:std::cell::RefCell<BTreeMap<u32,Vec<u32>>>=Default::default();
    static NUMBERS:std::cell::RefCell<BTreeMap<u32,f64>>=Default::default();
}
#[no_mangle]
extern "C" fn gd_binary(h: u32, p: *mut u8, n: usize) -> usize {
    let source = match h {
        504 | 505 | 507 => &BYTES,
        506 => &LEGACY,
        _ => return 0,
    };
    source.with_borrow(|b| {
        if !p.is_null() && n == b.len() {
            unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), p, n) }
        }
        b.len()
    })
}
#[no_mangle]
extern "C" fn gd_write_binary(p: *const u8, n: usize) {
    BYTES.set(unsafe { std::slice::from_raw_parts(p, n) }.to_vec());
}
pub(super) fn seed(data: &str) {
    SAVE.with_borrow_mut(|d| {
        d.clear();
        d.insert("bb_history_v3".into(), data.into());
        d.insert("bb_chart_style_v1".into(), "Lines".into());
        d.insert("bb_hidden_programs_v1".into(), "dns".into());
        d.insert(
            "bb_settings_v1".into(),
            "2,2,16,1,1,0,Network,3,1,Servers,3,1,4".into(),
        );
    });
}
pub(super) fn saved() -> String {
    SAVE.with_borrow(|d| d["bb_history_v3"].clone())
}
#[no_mangle]
extern "C" fn gd_save(k: *const u8, n: usize, p: *const u8, m: usize) {
    let read = |ptr, len| {
        std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) })
            .unwrap()
            .to_string()
    };
    SAVE.with_borrow_mut(|d| d.insert(read(k, n), read(p, m)));
}
#[no_mangle]
extern "C" fn gd_log(_: *const u8, _: usize) {}
#[no_mangle]
extern "C" fn gd_get(h: u32, p: *const u8, n: usize) -> u32 {
    let key = std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, n) }).unwrap();
    if let Some(value) = PROPS.with_borrow(|d| {
        if d.is_empty() {
            None
        } else {
            d.get(&(h, key.into())).copied()
        }
    }) {
        return value;
    }
    if key.starts_with("bb_") {
        if key == "bb_history_v6" && BYTES.with_borrow(|b| b.starts_with(b"BBH6")) {
            return 507;
        }
        if key == "bb_history_v4" && BYTES.with_borrow(|b| b.starts_with(b"BBH4")) {
            return 504;
        }
        if key == "bb_history_v5" {
            if BYTES.with_borrow(|b| b.starts_with(b"BBH5")) {
                return 505;
            }
            if LEGACY.with_borrow(|b| !b.is_empty()) {
                return 506;
            }
        }
        return SAVE.with_borrow(|d| {
            d.keys()
                .position(|k| k == key)
                .map_or(0, |i| 2000 + i as u32)
        });
    }
    match key {
        "game_time_str" => 3,
        "n_days" => 4,
        "link_controller" => 5,
        "links" => 6,
        "logic_controller" if CONTROLLER_MISSING.get() == h => 0,
        "logic_controller" | "controller" | "product_name" | "hardware_address"
        | "nw_or_hw_addr" | "link_descript" => h,
        "device_hardware_class" => {
            if h < 1012 {
                107
            } else {
                102
            }
        }
        "installed_nbw" => {
            if h == 1106 {
                180
            } else {
                140
            }
        }
        "nbw_used_last_tick" => 108,
        "current_load" => 102,
        "cpu_load" => 107,
        "running_programs" => 7,
        "release_name" => 8,
        "produce_factor" => 120,
        "produced_last_tick" => 115,
        "process_load" => 113,
        "network_ports" => 9,
        "total_tx_since_up" => 110,
        "total_rx_since_up" => 114,
        "up_timestamp" => 104,
        "use_stack" => 10,
        "tick_timer" => 11,
        "time_left" => 12,
        _ => 0,
    }
}
#[no_mangle]
extern "C" fn gd_number(h: u32, p: *const u8, n: usize) -> f64 {
    #[cfg(save_trials)]
    if h == 1
        && TRIAL_SPEED.get().is_finite()
        && unsafe { std::slice::from_raw_parts(p, n) } == b"time_mult"
    {
        return TRIAL_SPEED.get();
    }
    gd_num(gd_get(h, p, n))
}
#[no_mangle]
extern "C" fn gd_num(h: u32) -> f64 {
    if let Some(value) = NUMBERS.with_borrow(|m| m.get(&h).copied()) {
        return value;
    }
    match h {
        4 => 16. + (MIN.get() / 1440) as f64,
        12 if TICK.get() == u32::MAX => 0.,
        12 => (31 - TICK.get() % 31) as f64 / 60.,
        100..=199 => (h - 100) as f64,
        _ => f64::NAN,
    }
}
#[no_mangle]
extern "C" fn gd_string(h: u32, p: *mut u8, n: usize) -> usize {
    let s = TEXT
        .with_borrow(|d| d.get(&h).cloned())
        .unwrap_or_else(|| match h {
            1 => QUERY.with_borrow(Clone::clone),
            2000.. => SAVE.with_borrow(|d| d.values().nth(h as usize - 2000).unwrap().clone()),
            3 => format!("{:02}:{:02}", MIN.get() / 60 % 24, MIN.get() % 60),
            8 => "dns".into(),
            13 => "port1".into(),
            _ => h.to_string(),
        });
    if s.len() <= n {
        unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len()) }
    }
    s.len()
}
#[no_mangle]
extern "C" fn gd_id(h: u32) -> u64 {
    ID_LOOKUPS.set(ID_LOOKUPS.get() + 1);
    h as u64
}
#[no_mangle]
extern "C" fn gd_sizes(h: u32, medium: i32) -> u32 {
    PROPS.with_borrow(|d| {
        d.get(&(h, format!("sizes_{medium}")))
            .copied()
            .unwrap_or_default()
    })
}
#[no_mangle]
extern "C" fn gd_devices() -> u32 {
    if DEVICES_AVAILABLE.get() {
        2
    } else {
        0
    }
}
#[no_mangle]
extern "C" fn gd_links() -> u32 {
    6
}
#[no_mangle]
extern "C" fn gd_len(h: u32) -> u32 {
    if let Some(n) = ARRAYS.with_borrow(|m| m.get(&h).map(Vec::len)) {
        return n as u32;
    }
    match h {
        2 => 106,
        6 | 7 | 9 | 10 => 1,
        _ => 0,
    }
}
#[no_mangle]
extern "C" fn gd_at(h: u32, i: u32) -> u32 {
    if let Some(item) =
        ARRAYS.with_borrow(|m| m.get(&h).map(|v| v.get(i as usize).copied().unwrap_or(0)))
    {
        return item;
    }
    match h {
        2 => 1000 + i,
        6 => 1106,
        7 | 10 => 8,
        9 => 13,
        _ => 0,
    }
}
#[no_mangle]
extern "C" fn gd_keys(h: u32) -> u32 {
    h
}
#[no_mangle]
extern "C" fn gd_item(h: u32, _: u32) -> u32 {
    if h == 10 {
        103
    } else {
        14
    }
}
#[test]
fn inventory_failure_and_controller_recovery() {
    let _guard = lock_host();
    let mut a = App::default();
    a.scan();
    while a.scan.is_some() {
        a.inventory();
    }
    let count = a.targets.len();
    let id = a.order[0];
    a.targets.get_mut(&id).unwrap().put(TR, 0, Some(33.));
    a.scan();
    DEVICES_AVAILABLE.set(false);
    a.inventory();
    DEVICES_AVAILABLE.set(true);
    let scan = a.scan.as_ref().unwrap();
    assert!(!scan.link && scan.index == 0);
    while a.scan.is_some() {
        a.inventory();
    }
    assert_eq!(a.targets.len(), count);
    assert_eq!(a.targets[&id].val(TR, 0), Some(33.));
    CONTROLLER_MISSING.set(id as u32);
    assert!(a.sample_network(id).is_none());
    assert_eq!(a.observed, 0);
    assert_eq!(a.targets[&id].net, None);
    while a.scan.is_some() {
        a.inventory();
    }
    assert_eq!(a.targets[&id].val(TR, 0), Some(33.));
    assert!(!a.order.contains(&id));
    CONTROLLER_MISSING.set(0);
    a.scan();
    while a.scan.is_some() {
        a.inventory();
    }
    assert!(a.order.contains(&id));
    assert!(a.sample_network(id).is_some());
    assert_eq!(a.observed, 1);
}

#[test]
fn reuse_handles_only_within_tick() {
    let _guard = lock_host();
    let mut a = App::default();
    a.scan();
    while a.scan.is_some() {
        unsafe { READS = 0 };
        a.inventory();
    }
    a.ui.target = a.order[0];
    ID_LOOKUPS.set(0);
    a.tick(1000.);
    assert_eq!(a.details, 1);
    assert_eq!(ID_LOOKUPS.get(), 6);
    let t = a.targets.get_mut(&a.ui.target).unwrap();
    assert_eq!(t.detail, Some(a.slot));
    t.index = 1;
    assert!(t.resolve().is_none());
    assert_eq!(ID_LOOKUPS.get(), 7);
}

#[cfg(all(native_history, not(adaptive_history)))]
#[test]
fn prefer_bbh4_over_experimental_and_text_history() {
    let _guard = lock_host();
    seed("older text");
    BYTES.set(b"BBH4".to_vec());
    LEGACY.set(b"BBH5".to_vec());
    let mut a = App::default();
    a.import();
    assert_eq!(a.version, 4);
    assert_eq!(a.payload, b"BBH4");
    BYTES.set(vec![]);
    a.import();
    assert_eq!(a.version, 5);
    assert_eq!(a.payload, b"BBH5");
    #[cfg(block_history)]
    {
        BYTES.set(b"BBH6".to_vec());
        a.import();
        assert_eq!(a.version, 6);
        assert_eq!(a.payload, b"BBH6");
    }
}
#[cfg(all(native_history, not(adaptive_history)))]
#[test]
fn migrate_bbh5_to_current() {
    let _guard = lock_host();
    for mode in 1..=3 {
        // One full block of zeros followed by a single one.
        let last = 72i32 << (mode - 1);
        let mut record = vec![1, b'x', 1, b'y'];
        record.extend(last.to_le_bytes());
        record.extend(((last as u16 + 1) | mode << 14).to_le_bytes());
        record.extend([0, 1, 1]);
        assert!(binary::decode_saved(&record, 4).is_none());
        let mut legacy = b"BBH5".to_vec();
        legacy.extend((record.len() as u16).to_le_bytes());
        legacy.extend(record);
        BYTES.set(legacy.clone());
        let mut app = App {
            slot: last,
            last_slot: Some(last),
            ..Default::default()
        };
        app.import();
        assert_eq!(app.version, 5);
        app.export();
        BYTES.with_borrow(|b| assert_eq!(b, &legacy));
        app.ids.insert("other".into(), 1);
        app.replay();
        app.export();
        BYTES.with_borrow(|b| {
            assert_eq!(&b[..4], binary::MAGIC);
            let (_, series) = binary::decode_record(&b[6..]).unwrap();
            assert_eq!(series.at(0), Some(0.));
            assert_eq!(series.at(last - 1), Some(0.));
            assert_eq!(series.at(last), Some(1.));
        });
    }
    BYTES.set(Vec::new());
}

#[cfg(adaptive_history)]
#[test]
fn upgrade_bbh4_preserves_values_and_survives_early_save() {
    let _guard = lock_host();
    let mut a = App {
        slot: 55,
        ..Default::default()
    };
    let mut series = Series::new(BW);
    series.put(55, 76.);
    a.waiting.insert("device".into(), vec![series]);
    let expected = a.encode();
    assert_eq!(&expected[..4], b"BBH5");
    let mut legacy = expected.clone();
    legacy[..4].copy_from_slice(b"BBH4");
    BYTES.set(legacy.clone());
    let mut app = App {
        slot: 55,
        last_slot: Some(55),
        ..Default::default()
    };
    app.import();
    assert_eq!(app.version, 4);
    app.export();
    BYTES.with_borrow(|b| assert_eq!(b, &legacy));
    app.ids.insert("other".into(), 1);
    app.replay();
    assert_eq!(app.waiting["device"][0].at(55), Some(76.));
    app.export();
    BYTES.with_borrow(|b| assert_eq!(b, &expected));
    BYTES.set(Vec::new());
}

#[cfg(all(idle_encoding, history_bench))]
#[test]
fn idle_window() {
    let _guard = lock_host();
    for (budget, n) in [(4, 107), (5, 107), (4, 12), (5, 12)] {
        let mut a = App::default();
        a.settings.budget = budget;
        a.new_world();
        while a.scan.is_some() {
            unsafe { READS = 0 };
            a.inventory();
        }
        a.order.truncate(n);
        a.targets.retain(|id, _| a.order.contains(id));
        a.index();
        a.retry = u64::MAX;
        // Give the worker 640 callbacks per slot and let its own timers
        // determine which callbacks, if any, are available for packing.
        for i in 0..640 {
            simulate_tick(&mut a, 720 + i / 128);
        }
        let mut busy = 0;
        let mut idle = 0;
        let mut packs = 0;
        for i in 0..640 * 4 {
            let before = (a.passes, a.prepared);
            simulate_tick(&mut a, 725 + i / 128);
            assert!(!a.paused);
            if before.0 != a.passes {
                busy += 1;
                assert_eq!(before.1, a.prepared);
            }
            if !a.defer_pack {
                idle += 1;
                assert!(a.prepared - before.1 <= 2);
                packs += a.prepared - before.1;
            }
        }
        println!(
            "targets={n} budget={} callbacks=2560 worker={} idle={} packed={}",
            BUDGETS[budget], busy, idle, packs
        );
        assert!(busy > 0);
        // At 107 targets the 31-frame countdown can expire before the full sweep.
        if n == 12 {
            assert!(packs > 0);
        }
    }
}

#[cfg(idle_encoding)]
#[test]
fn pack_only_when_caught_up_or_paused() {
    let _guard = lock_host();
    MIN.set(720);
    TICK.set(0);
    let mut a = App::default();
    a.new_world();
    for i in 1..=30 {
        a.tick(i as f64 * 100.);
        a.flush_dirty();
    }
    assert!(!a.targets.is_empty());
    assert_eq!(a.prepared, 0);
    a.next = 5000.;
    a.wake_ms = 0.;
    a.tick(3100.);
    a.flush_dirty();
    assert_eq!(a.prepared, 0);
    a.jobs.clear();
    a.scan = None;
    a.wake_ms = 3300.;
    a.last_slot = Some(a.slot);
    a.tick(3200.);
    a.flush_dirty();
    assert_eq!(a.prepared, 2);
    a.tick(3400.);
    a.flush_dirty();
    assert_eq!(a.prepared, 2);
    a.paused = true;
    a.late.push_back("missing".into());
    a.tick(3500.);
    a.flush_dirty();
    assert_eq!(a.prepared, 2);
    a.tick(3600.);
    a.flush_dirty();
    assert_eq!(a.prepared, 14);
    let bytes = a.encode();
    assert!(!a.truncated && bytes.len() > 4);
    for t in a.targets.values_mut() {
        for s in &mut t.series {
            s.packed.clear();
        }
    }
    for i in 1..=200 {
        a.tick(3600. + i as f64);
        a.flush_dirty();
    }
    assert_eq!(a.encode(), bytes);
}

#[test]
fn countdown_skips_bridge_reads_until_due() {
    let _guard = lock_host();
    let mut a = App::default();
    a.scan();
    while a.scan.is_some() {
        unsafe { READS = 0 };
        a.inventory();
    }
    let id = a.order[0];
    TICK.set(20);
    a.sample_network(id);
    assert_eq!(a.observed, 1);
    a.jobs.clear();
    let before = reads();
    for frame in 21..31 {
        TICK.set(frame);
        a.clock_ms = (frame - 20) as f64 * 1000. / 60.;
        a.sample_network(id);
    }
    assert_eq!(reads(), before);
    TICK.set(31);
    a.clock_ms = 184.;
    a.sample_network(id);
    assert_eq!(a.observed, 2);
    a.jobs.clear();
    a.slot += 1;
    a.sample_network(id);
    assert_eq!(a.observed, 3);
}

#[test]
fn coverage() {
    let _guard = lock_host();
    for budget in [2, 4, 5] {
        run_profile(budget, true);
    }
}
#[cfg(history_bench)]
pub(crate) fn simulate_tick(a: &mut App, minute: u32) {
    trial_tick(a, minute);
    a.flush_dirty();
}
#[cfg(history_bench)]
pub(crate) fn trial_tick(a: &mut App, minute: u32) {
    MIN.set(minute);
    TICK.set(a.tick as u32);
    a.tick((a.tick + 1) as f64 * 1000. / 60.);
}
pub(crate) fn run_profile(budget: usize, verbose: bool) -> [f64; 3] {
    let mut timings = [0.; 3];
    {
        let mut a = App::default();
        a.new_world();
        a.settings.budget = budget;
        let mut ms = 0.;
        let mut tick = |a: &mut App, m| {
            MIN.set(m);
            TICK.set(a.tick as u32);
            ms += 1000. / 60.;
            a.tick(ms);
            a.flush_dirty();
        };
        for _ in 0..200 {
            tick(&mut a, 720)
        }
        let mut minutes = 720;
        for speed in [1, 2, 4] {
            let ticks: u32 = 80 / speed;
            let slots = 600u32.div_ceil(ticks);
            let mut counts = [0usize; 3];
            let mut start_reads = 0;
            let mut start = std::time::Instant::now();
            for step in 0..slots + 3 {
                if step == 3 {
                    start_reads = a.read_sum;
                    start = std::time::Instant::now();
                }
                minutes += 5;
                for i in 0..ticks {
                    tick(&mut a, minutes + i * 5 / ticks)
                }
                if step < 3 {
                    continue;
                }
                assert_eq!(a.targets.len(), 107);
                let slot = (16 * 288 + minutes / 5) as i32;
                for t in a.targets.values() {
                    counts[0] += usize::from(t.net == Some(slot));
                    for (i, kind, key) in [(1, 6, "dns [1] output %"), (2, 2, "port1 rx / min")] {
                        counts[i] += usize::from(
                            t.kind == kind && t.find(key).is_some_and(|s| s.seen == slot),
                        );
                    }
                }
            }
            timings[speed.trailing_zeros() as usize] =
                start.elapsed().as_secs_f64() * 1e6 / (slots * ticks) as f64;
            if verbose {
                let pct = |i: usize| 100. * counts[i] as f64 / (slots * [107, 12, 94][i]) as f64;
                println!(
                    "{} {speed}x reads/s {:.0} network {:.1} dns {:.1} ports {:.1}",
                    BUDGETS[budget],
                    (a.read_sum - start_reads) as f64 * 60. / (slots * ticks) as f64,
                    pct(0),
                    pct(1),
                    pct(2)
                );
            }
            assert!(counts.iter().all(|&c| c > 0));
        }
    }
    timings
}
