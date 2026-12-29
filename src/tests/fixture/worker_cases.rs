//! Behavioral ports of the Lua sampling, port, budget, idle and midnight suites.
use super::*;

fn array(h: u32, values: Vec<u32>) {
    ARRAYS.with_borrow_mut(|m| m.insert(h, values));
}
fn number(h: u32, value: f64) {
    NUMBERS.with_borrow_mut(|m| m.insert(h, value));
}
fn prop(h: u32, key: &str, value: u32) {
    PROPS.with_borrow_mut(|m| m.insert((h, key.into()), value));
}
fn fleet() -> App {
    let mut a = App::default();
    a.scan();
    while a.scan.is_some() {
        unsafe { READS = 0 };
        a.inventory();
    }
    a
}
fn single() -> App {
    array(2, vec![1000]);
    array(6, vec![]);
    fleet()
}
// Force the same full detail job regardless of timer phase, as in Lua sample().
fn detail(a: &mut App, minute: u32, tx: f64) {
    MIN.set(minute);
    number(110, tx);
    a.ui.target = 1000;
    a.jobs.push_front(1000);
    let before = a.details;
    a.tick((a.tick + 1) as f64 * 1000.);
    assert_eq!(before + 1, a.details);
}

#[test]
fn rates_use_elapsed_minutes_and_reset_independently() {
    let _guard = lock_host();
    let mut a = single();
    let rate = "port1 tx / min";
    let legacy = "port1 tx / sample";
    detail(&mut a, 720, 10.);
    a.targets
        .get_mut(&1000)
        .unwrap()
        .put(legacy, a.slot, Some(5000.));
    for (minute, tx) in [(740, 210.), (740, 216.), (741, 220.), (801, 820.)] {
        detail(&mut a, minute, tx);
        assert_eq!(a.targets[&1000].val(rate, a.slot), Some(10.));
    }
    let t = &a.targets[&1000];
    let peak = |key| {
        let series = t.find(key).unwrap();
        (a.slot - 35..=a.slot)
            .filter_map(|slot| series.at(slot))
            .reduce(f64::max)
    };
    assert_eq!(peak(rate), Some(10.));
    assert_eq!(peak(legacy), Some(5000.));
    detail(&mut a, 806, 1.);
    assert_eq!(a.targets[&1000].val(rate, a.slot), None);
    assert_eq!(a.targets[&1000].val("port1 rx / min", a.slot), Some(0.));
    number(104, 9.);
    detail(&mut a, 811, 501.);
    assert_eq!(a.targets[&1000].val("port1 rx / min", a.slot), None);
    assert_eq!(a.targets[&1000].val(rate, a.slot), None);
    detail(&mut a, 816, 551.);
    assert_eq!(a.targets[&1000].val(rate, a.slot), Some(10.));
    prop(14, "is_up", 100);
    detail(&mut a, 821, 601.);
    assert_eq!(a.targets[&1000].val(rate, a.slot), None);
}

#[test]
fn partial_port_rotation_and_invalidation() {
    let _guard = lock_host();
    let mut a = single();
    array(9, (20..36).collect());
    let live = |a: &App| {
        (20..36)
            .filter(|i| a.targets[&1000].val(&format!("{i} tx / min"), a.slot) == Some(10.))
            .count()
    };
    detail(&mut a, 720, 10.);
    detail(&mut a, 725, 60.);
    assert_eq!(live(&a), 16);
    // A heavy program and reserve list leaves room for only some ports.
    array(7, vec![8; 12]);
    array(10, (40..52).collect());
    for i in 2..22 {
        detail(&mut a, 720 + i * 5, 10. + 50. * i as f64);
        assert!(
            (176..=220).contains(&a.last_reads),
            "{} reads",
            a.last_reads
        );
    }
    let t = &a.targets[&1000];
    for i in 20..36 {
        let s = t.find(&format!("{i} tx / min")).unwrap();
        assert!(s.last > a.slot - 10, "port {i} starved");
        assert_eq!(s.live, Some(10.));
    }
    array(7, vec![8]);
    array(10, vec![8]);
    number(104, 99.);
    detail(&mut a, 830, 1110.);
    assert_eq!(live(&a), 0);
    detail(&mut a, 835, 1160.);
    assert_eq!(live(&a), 16);
    array(9, vec![]);
    detail(&mut a, 840, 1210.);
    assert_eq!(live(&a), 0);
}

#[test]
fn producer_without_load_and_duplicate_releases() {
    let _guard = lock_host();
    let mut a = single();
    array(7, vec![8, 20, 21, 22]);
    for h in [8, 20, 21, 22] {
        prop(h, "process_load", 0);
    }
    prop(20, "release_name", 8);
    prop(20, "produced_last_tick", 100);
    prop(21, "release_name", 21);
    prop(21, "require_user_traffic", 101);
    prop(22, "release_name", 22);
    prop(22, "produced_last_tick", 0);
    detail(&mut a, 720, 10.);
    let t = &a.targets[&1000];
    assert_eq!(t.val("Device current_load", a.slot), Some(2.));
    assert_eq!(t.val("USE dns", a.slot), Some(3.));
    assert_eq!(t.programs[0].metric(), "dns [1] output %");
    assert_eq!(t.val(t.programs[0].metric(), a.slot), Some(75.));
    assert_eq!(t.programs[1].name, "dns #2");
    assert_eq!(t.val(t.programs[1].metric(), a.slot), Some(0.));
    assert!(t.programs[2].metric().ends_with(" produced_last_tick"));
    assert!(t.programs[3].metric().ends_with(" cpu_load"));
}

#[test]
fn queued_devices_skip_timer_wraps_and_priority_changes() {
    let _guard = lock_host();
    let mut a = fleet();
    a.jobs.push_back(1012);
    a.sample_network(1000);
    for i in 1..=6 {
        a.ui.target = if i % 2 == 0 { 1000 } else { 0 };
        number(12, i as f64 + 2.);
        assert!(a.sample_network(1000).is_none());
    }
    assert_eq!(a.observed, 1);
    assert_eq!(a.jobs, [1000, 1012]);
    a.ui.pin = 1001;
    a.sample_network(1001);
    assert_eq!(a.jobs, [1001, 1000, 1012]);
    a.new_world();
    assert!(a.jobs.is_empty());
}

#[test]
fn pause_and_stalled_render_frame_earn_only_one_poll() {
    let _guard = lock_host();
    let mut a = single();
    a.tick(0.);
    a.action(6);
    MIN.set(725);
    let before = (a.observed, a.read_sum, a.minute);
    for _ in 0..120 {
        a.tick(9000.);
    }
    assert_eq!((a.observed, a.read_sum, a.minute), before);
    a.action(6);
    a.tick(9000.);
    assert_eq!(a.observed, before.0 + 1);
    let reads = a.read_sum;
    for _ in 0..40 {
        a.tick(9000.);
    }
    assert_eq!(a.read_sum, reads);
}

#[test]
fn budget_round_trip_and_pre_budget_settings() {
    let _guard = lock_host();
    let mut a = App::default();
    let default = a.settings.budget;
    a.action(5);
    let selected = a.settings.budget;
    assert_ne!(selected, default);
    a.export();
    a.action(5);
    a.import();
    assert_eq!(a.settings.budget, selected);
    SAVE.with_borrow_mut(|m| {
        let prefs = m.get_mut("bb_settings_v1").unwrap();
        prefs.truncate(prefs.rfind(',').unwrap());
    });
    a.import();
    assert_eq!(a.settings.budget, default);
}

#[test]
fn offline_history_does_not_keep_worker_awake() {
    let _guard = lock_host();
    array(2, vec![1000, 1001]);
    array(6, vec![]);
    let mut a = fleet();
    CONTROLLER_MISSING.set(1001);
    a.scan();
    while a.scan.is_some() {
        a.inventory();
    }
    assert_eq!(a.order, [1000]);
    assert!(a.targets.contains_key(&1001));
    a.tick(0.);
    a.tick(100.);
    assert!(a.wake_ms > 100.);
    let before = (a.passes, a.timer_checks, ID_LOOKUPS.get());
    for i in 6..25 {
        a.tick(i as f64 * 20.);
    }
    assert_eq!(before, (a.passes, a.timer_checks, ID_LOOKUPS.get()));
}

#[test]
fn fast_server_resamples_programs_and_refreshes_full_details() {
    let _guard = lock_host();
    let mut a = single();
    a.ui.pin = 1000;
    a.tick(0.);
    let start = a.slot;
    let cpu = "Device cpu_load";
    assert_eq!(a.targets[&1000].val(cpu, start), Some(7.));
    a.ui.pin = 0;
    for i in 1..=4 {
        // Model a slot change before the previous sweep finished.
        a.start = a.sweep as u64;
        MIN.set(720 + 5 * i);
        number(115, i as f64);
        a.tick(i as f64 * 1000.);
        assert!(a.fast);
        let t = &a.targets[&1000];
        assert_eq!(t.val("dns [1] output %", a.slot), Some(5. * i as f64));
        assert_eq!(t.find(cpu).unwrap().at(start), Some(7.));
        assert_eq!(t.val(cpu, a.slot), (i == 4).then_some(7.));
    }
}

#[test]
fn read_budget_is_wall_time_based() {
    let _guard = lock_host();
    for speed in [1, 2, 4] {
        prop(1, "time_mult", 100 + speed);
        for (index, budget) in BUDGETS.iter().enumerate() {
            let mut a = fleet();
            a.settings.budget = index;
            for i in 0..1000 {
                TICK.set(i);
                MIN.set(720 + i * speed / 16);
                a.tick(i as f64 * 5.);
            }
            assert!(
                a.read_sum > 0 && a.read_sum <= 5 * budget + 220,
                "speed={speed} budget={budget} reads={}",
                a.read_sum
            );
        }
    }
}

#[test]
fn empty_world_retries_and_invalid_handles_do_not_loop() {
    let _guard = lock_host();
    array(2, vec![]);
    array(6, vec![]);
    let mut a = App::default();
    a.new_world();
    for i in 1..=150 {
        a.tick(i as f64 * 20.);
    }
    assert!(a.targets.is_empty());
    array(2, vec![1000, 0]);
    for i in 151..=190 {
        a.tick(i as f64 * 20.);
    }
    assert_eq!(a.order, [1000]);
    assert!(a.scan.is_none());
    a.ui.pin = 1000;
    a.scan();
    DEVICES_AVAILABLE.set(false);
    for _ in 0..8 {
        a.inventory();
    }
    assert!(a.scan.is_some() && a.targets.contains_key(&1000));
    DEVICES_AVAILABLE.set(true);
    array(2, vec![0]);
    while a.scan.is_some() {
        a.inventory();
    }
    assert_eq!(a.ui.pin, 0);
    assert!(a.targets.is_empty());
}

#[test]
fn midnight_preserves_selection_and_history_in_either_update_order() {
    let _guard = lock_host();
    let mut a = single();
    a.ui.mode = 1;
    a.ui.pin = 1000;
    a.settings.bin = 6;
    for (day, time, expected) in [
        (16, "23:59", 17 * 1440 - 1),
        (16, "24:00", 17 * 1440 - 1),
        (16, "00:00", 17 * 1440 - 1),
        (17, "00:00", 17 * 1440),
        (17, "23:59", 18 * 1440 - 1),
        (18, "23:59", 18 * 1440 - 1),
        (18, "00:00", 18 * 1440),
    ] {
        number(4, day as f64);
        TEXT.with_borrow_mut(|m| m.insert(3, time.into()));
        detail(&mut a, 0, 10.);
        assert_eq!(a.minute, expected);
        assert_eq!(
            (a.ui.mode, a.ui.target, a.ui.pin, a.settings.bin),
            (1, 1000, 1000, 6)
        );
        let previous = 17 * 288 - 1;
        let bw = a.targets[&1000].find(BW).unwrap();
        assert_eq!(bw.at(previous), (a.slot - previous < KEEP).then_some(20.));
        assert_eq!(bw.at(a.slot), Some(20.));
    }
}

#[test]
fn fast_router_sweeps_keep_port_rates_live() {
    let _guard = lock_host();
    array(2, vec![1012]);
    array(6, vec![]);
    let mut a = fleet();
    a.tick(0.);
    for i in 1..=3 {
        // Network already swept, leaving the router for background collection.
        a.start = a.sweep as u64;
        a.targets.get_mut(&1012).unwrap().net = Some(a.slot + 1);
        MIN.set(720 + i * 5);
        number(110, 10. + 50. * i as f64);
        a.tick(200. * i as f64);
        assert!(a.fast);
        let t = &a.targets[&1012];
        let rate = "port1 tx / min";
        assert_eq!(t.val(rate, a.slot), Some(10.));
        assert_eq!(t.find(rate).unwrap().at(a.slot), Some(10.));
    }
}

#[test]
fn fast_fleet_backlog_and_recovery() {
    let _guard = lock_host();
    // Original sampling.lua uses 200 ms callbacks at 1,500 reads/s.
    check_fleet(2, 200.);
    check_fleet(4, 1000. / 60.);
    check_fleet(5, 1000. / 60.);
}

fn check_fleet(budget: usize, ms: f64) {
    let mut a = App::default();
    a.new_world();
    a.settings.budget = budget;
    prop(1, "time_mult", 0);
    prop(8, "process_load", 0);
    prop(1106, "tick_timer", 0);
    prop(1106, "running_programs", 0);
    prop(1106, "network_ports", 0);
    MIN.set(725);
    number(12, 8.);
    for i in 1..=200 {
        a.tick(i as f64 * ms);
    }
    let mut backlog = 0;
    let mut since = BTreeMap::new();
    let mut oldest = 0;
    for i in 1..=1200 {
        number(12, 1. - (i % 31) as f64 / 31.);
        MIN.set(725 + i / 4);
        a.tick((200 + i) as f64 * ms);
        backlog += a.jobs.len();
        since.retain(|id, _| a.jobs.contains(id));
        for &id in &a.jobs {
            oldest = oldest.max(i - *since.entry(id).or_insert(i));
        }
        assert_eq!(a.jobs.len(), a.jobs.iter().collect::<BTreeSet<_>>().len());
    }
    assert_eq!(a.targets.len(), 107);
    assert!(
        backlog < 1200 * 12 && oldest < 48,
        "jobs {backlog} oldest {oldest}"
    );
    let mut min_slots = 60;
    for t in a.targets.values() {
        assert!(t.net.unwrap() >= a.slot - 1);
        for key in [BW, TR] {
            let series = t.find(key).unwrap();
            let n = (a.slot - 60..a.slot)
                .filter(|&slot| series.at(slot).is_some())
                .count();
            min_slots = min_slots.min(n);
        }
        assert!(t.detail.unwrap() > a.slot - 60);
        if t.kind == 6 {
            assert!(t.detail.unwrap() >= a.slot - 1);
        }
    }
    println!(
        "{} reads/s, {ms:.2} ms callbacks, minimum {min_slots}/60 BW and TR slots",
        BUDGETS[budget]
    );
    if ms == 200. || BUDGETS[budget] == 6000 {
        assert!(min_slots >= 59);
    }
    prop(1, "time_mult", 102);
    for step in 1..=6 {
        MIN.set(1025 + 5 * step);
        for i in 1..=60 {
            a.tick((1400 + 60 * (step - 1) + i) as f64 * ms);
        }
        if step >= 3 {
            for t in a.targets.values() {
                assert_eq!(t.net, Some(a.slot));
                if t.kind == 6 {
                    assert_eq!(t.detail, Some(a.slot));
                    assert_eq!(t.val("dns [1] output %", a.slot), Some(75.));
                }
            }
        }
    }
}
