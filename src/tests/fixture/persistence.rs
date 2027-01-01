//! Persistence cases from the Lua suite, using the mock game ABI.
use super::*;
const LAST: i32 = 4755;
const HOST_ID: &str = "D3:BB0R5";
const DNS: &str = "dns [1] output %";

fn host() -> std::sync::MutexGuard<'static, ()> {
    let guard = lock_host();
    BYTES.set(vec![]);
    SAVE.set(BTreeMap::new());
    guard
}

fn world(ids: &[(u64, &str)]) -> App {
    let mut app = App {
        slot: LAST,
        last_slot: Some(LAST),
        ..Default::default()
    };
    for &(id, identity) in ids {
        app.targets.insert(
            id,
            Target {
                id,
                identity: identity.into(),
                ..Default::default()
            },
        );
    }
    app.index();
    app
}

fn finish(app: &mut App) {
    for _ in 0..2500 {
        if app.payload.is_empty() && app.late.is_empty() {
            return;
        }
        assert!(!app.blocked);
        app.replay();
    }
    panic!("history replay stalled");
}

fn load(ids: &[(u64, &str)]) -> App {
    let mut a = world(ids);
    a.import();
    finish(&mut a);
    a
}

fn add_history(t: &mut Target) {
    for (age, v) in [(3, 20.), (2, 100.), (0, 30.)] {
        t.put(BW, LAST - age, Some(v));
    }
}

fn scan(a: &mut App) {
    a.scan();
    while a.scan.is_some() {
        a.inventory();
    }
}

fn advance(a: &mut App, minute: u32, n: usize) {
    MIN.set(minute);
    for _ in 0..n {
        // The host clock continues across a world reset.
        TICK.set(TICK.get() + 1);
        a.tick(TICK.get() as f64 * 1000. / 60.);
        a.flush_dirty();
    }
}

#[test]
fn link_resize_survives_save_and_late_replay() {
    let _guard = host();
    let ids = [(9, "L1:aa")];
    let mut a = world(&ids);
    let t = a.targets.get_mut(&9).unwrap();
    t.link = true;
    t.resize(LAST - KEEP - 1, false);
    t.put(CAP, LAST, Some(80.));
    a.export();
    assert_eq!(load(&ids).targets[&9].full_since(), LAST - KEEP - 1);
    let mut legacy = world(&ids);
    let t = legacy.targets.get_mut(&9).unwrap();
    t.link = true;
    t.put(CAP, LAST - 6, Some(20.));
    t.put(CAP, LAST - 4, Some(40.));
    t.put(CAP, LAST - 1, Some(40.));
    legacy.export();
    let mut restored = world(&ids);
    restored.targets.get_mut(&9).unwrap().link = true;
    restored.import();
    finish(&mut restored);
    assert_eq!(restored.targets[&9].full_since(), LAST - 4);
    a.export();
    let mut early = world(&ids);
    let t = early.targets.get_mut(&9).unwrap();
    t.link = true;
    t.put(CAP, LAST, Some(40.));
    early.import();
    finish(&mut early);
    let t = &early.targets[&9];
    assert_eq!(t.full_since(), LAST + 1);
    assert_eq!(t.find(CAP).unwrap().at(LAST), Some(40.));
}

#[test]
fn migration() {
    let _guard = host();
    let mut a = world(&[(9, HOST_ID)]);
    let t = a.targets.get_mut(&9).unwrap();
    add_history(t);
    for i in 1..=16 {
        for dir in ["rx", "tx"] {
            t.put(&format!("port{i} {dir} / sample"), LAST, Some(10.));
        }
    }
    for i in 34..=96 {
        t.put(&format!("filler{i}"), LAST, Some(10.));
    }
    assert_eq!(t.series.len(), 96);
    a.export();

    let mut early = world(&[(9, HOST_ID)]);
    early.import();
    early.replay();
    early
        .targets
        .get_mut(&9)
        .unwrap()
        .put("new live metric", LAST, Some(17.));
    finish(&mut early);
    assert!(early.targets[&9].find("filler96").is_some());

    let mut a = load(&[(9, HOST_ID)]);
    let t = a.targets.get_mut(&9).unwrap();
    for i in 1..=16 {
        for (dir, v) in [("rx", 1.), ("tx", 2.)] {
            t.put(&format!("port{i} {dir} / min"), LAST, Some(v));
        }
    }
    assert_eq!(t.series.len(), 96);
    assert!(t.series.iter().all(|s| !s.key.ends_with(" / sample")));
    assert_eq!(t.find(BW).unwrap().recent(LAST, WEEK).0, Some(100.));
    t.put("overflow", LAST + 12, Some(1.));
    assert!(t.capped && t.find("overflow").is_none());
    t.put("new counter", LAST + KEEP, Some(42.));
    assert_eq!(t.find("new counter").unwrap().at(LAST + KEEP), Some(42.));
}

#[test]
fn identity() {
    let _guard = host();
    ARRAYS.with_borrow_mut(|m| m.insert(2, vec![1000]));
    PROPS.with_borrow_mut(|m| {
        m.extend([
            ((1000, "hardware_address".into()), 90),
            ((1000, "product_name".into()), 91),
        ])
    });
    TEXT.with_borrow_mut(|m| m.insert(91, "R5".into()));
    let addr = |value: &str| {
        TEXT.with_borrow_mut(|m| m.insert(90, value.into()));
    };
    for initial in ["BB0", ""] {
        let mut a = world(&[]);
        addr(initial);
        scan(&mut a);
        assert_eq!(a.targets[&1000].identity.is_empty(), initial.is_empty());
        a.targets.get_mut(&1000).unwrap().put(BW, LAST, Some(100.));
        addr("");
        scan(&mut a);
        addr("BB0");
        scan(&mut a);
        assert_eq!(a.targets[&1000].identity, HOST_ID);
        a.export();
        assert_eq!(
            load(&[(42, HOST_ID)]).targets[&42]
                .find(BW)
                .unwrap()
                .at(LAST),
            Some(100.)
        );
        addr(&"x".repeat(181));
        scan(&mut a);
        assert!(!a.ids.contains_key(HOST_ID));
        a.export();
        assert!(load(&[(43, HOST_ID)]).targets[&43].find(BW).is_none());
    }
}

#[test]
#[cfg(not(history_bench))]
fn firewalls() {
    let _guard = host();
    ARRAYS.with_borrow_mut(|m| m.insert(2, vec![1000, 1044]));
    PROPS.with_borrow_mut(|m| {
        for (k, h) in [
            ("device_hardware_class", 104),
            ("installed_nbw", 152),
            ("nbw_used_last_tick", 113),
            ("product_name", 90),
            ("hardware_address", 91),
        ] {
            m.insert((1044, k.into()), h);
        }
    });
    TEXT.with_borrow_mut(|m| m.extend([(90, "FireWatch ES4A".into()), (91, "FW1".into())]));
    let mut a = world(&[]);
    scan(&mut a);
    assert_eq!(a.targets[&1044].kind, 4);
    a.sample_network(1044).unwrap();
    for (filter, n) in [(0, 2), (1, 3), (2, 0), (3, 0), (4, 1)] {
        a.action(10 + filter);
        a.render();
        assert_eq!(a.ui.row_count(), n);
    }
    a.export();
    let mut a = world(&[]);
    scan(&mut a);
    a.import();
    finish(&mut a);
    assert_eq!(a.view().filter, 4);
    a.sample_network(1044).unwrap();
    a.render();
    a.action(100);
    a.render();
    assert_eq!(a.ui.target, 1044);
    assert_eq!(a.ui.selected_key(), TR);

    FIELDS.with_borrow(|m| assert!(m.values().any(|(s, _, _)| s.contains("Now 13 / 52"))));
}

#[test]
fn startup() {
    let _guard = host();
    let mut source = world(&[(9, "D4:10001000")]);
    let t = source.targets.get_mut(&9).unwrap();
    for i in 1..=60 {
        t.put(&format!("test {i}"), LAST, Some(i as f64));
    }
    add_history(t);
    source.export();
    let original = source.encode();

    ARRAYS.with_borrow_mut(|m| m.extend([(2, vec![]), (6, vec![])]));
    let mut a = App::default();
    a.new_world();
    a.import();
    advance(&mut a, 3615, 80);
    assert!(a.targets.is_empty());
    advance(&mut a, 735, 5);
    assert_eq!(a.payload, original);
    ARRAYS.with_borrow_mut(|m| m.insert(2, vec![1000]));
    PROPS.with_borrow_mut(|m| m.insert((1000, "nbw_used_last_tick".into()), 116));
    for _ in 0..90 {
        advance(&mut a, 735, 1);
        if a.observed > 0 {
            break;
        }
    }
    assert_eq!(a.targets[&1000].val(BW, LAST), Some(40.));
    assert_eq!(a.payload, original);
    a.export();
    let mut check = App::default();
    check.import();
    assert_eq!(check.payload, original);
    advance(&mut a, 735, 60);
    assert!(a.payload.is_empty());
    let s = a.targets[&1000].find(BW).unwrap();
    assert_eq!(s.live, Some(40.));
    assert_eq!(s.recent(LAST, WEEK), (Some(100.), 1, 3));
    a.export();
    let reloaded = load(&[(43, "D4:10001000")]);
    assert_eq!(reloaded.targets[&43].find(BW).unwrap().at(LAST), Some(40.));
}

#[test]
fn missing_history() {
    let _guard = host();
    let mut source = world(&[(9, "D4:10001000")]);
    add_history(source.targets.get_mut(&9).unwrap());
    source.export();
    ARRAYS.with_borrow_mut(|m| m.insert(2, vec![]));
    let mut a = App::default();
    a.new_world();
    a.import();
    let mut inventories = 0;
    for _ in 0..7200 {
        let scanning = a.scan.is_some();
        advance(&mut a, 735, 1);
        inventories += usize::from(scanning && a.scan.is_none());
    }
    assert!((1..12).contains(&inventories), "{inventories} inventories");
    assert!(a.waiting.contains_key("D4:10001000"));
    a.export();
    ARRAYS.with_borrow_mut(|m| m.insert(2, vec![1000]));
    scan(&mut a);
    advance(&mut a, 735, 80);
    assert!(a.waiting.is_empty());
    assert_eq!(
        a.targets[&1000].find(BW).unwrap().recent(LAST, WEEK).0,
        Some(100.)
    );
}

#[test]
fn recovery_during_partial_replay() {
    let _guard = host();
    let mut a = world(&[(9, HOST_ID)]);
    let t = a.targets.get_mut(&9).unwrap();
    add_history(t);
    for i in 1..=80 {
        t.put(&format!("test {i}"), LAST, Some(i as f64));
    }
    let expected = a.encode();
    a.export();
    for n in [1, 2, 4] {
        let mut interrupted = world(&[(9, HOST_ID)]);
        interrupted.import();
        assert_eq!(interrupted.payload, expected);
        for _ in 0..n {
            interrupted.replay();
        }
        assert!(interrupted.offset > 4 && !interrupted.payload.is_empty());
        interrupted.paused = true;
        interrupted.export();
    }
    assert_eq!(load(&[(9, HOST_ID)]).encode(), expected);
}

#[test]
fn persistence() {
    let _guard = host();
    let mut source = world(&[(9, HOST_ID), (10, "L1:xx")]);
    for t in source.targets.values_mut() {
        add_history(t);
    }
    source
        .targets
        .get_mut(&9)
        .unwrap()
        .put(DNS, LAST, Some(75.));
    source.settings.programs = true;
    source.settings.bin = 2;
    source.settings.manual = 16;
    source.settings.horizon = 1;
    source.settings.group = false;
    source.settings.hidden.insert("dns".into());
    source.ui.target = 9;
    source.action(34);
    source.action(34);
    source.export();
    SAVE.with_borrow(|d| assert_eq!(d["bb_chart_style_v1"], "Lines"));

    let mut a = world(&[(42, HOST_ID), (10, "L1:xx")]);
    a.import();
    assert_eq!(a.settings, source.settings);
    a.targets.get_mut(&42).unwrap().put(BW, LAST, Some(0.));
    finish(&mut a);
    let t = &a.targets[&42];
    assert_eq!(t.find(BW).unwrap().live, Some(0.));
    assert_eq!(t.find(BW).unwrap().recent(LAST, WEEK), (Some(100.), 1, 3));
    assert_eq!(t.find(DNS).unwrap().at(LAST), Some(75.));
    assert_eq!(a.targets[&10].find(BW).unwrap().recent(LAST, WEEK).2, 3);
    SAVE.with_borrow_mut(|m| m.remove("bb_chart_style_v1"));
    let other = load(&[(43, "D5:otherR5")]);
    assert_eq!(other.settings.style, 0);
    assert!(other.targets[&43].find(BW).is_none());
    let mut duplicate = load(&[(44, HOST_ID), (45, HOST_ID)]);
    assert!(duplicate.targets.values().all(|t| t.find(BW).is_none()));
    duplicate.export();
    assert!(load(&[(46, HOST_ID)]).targets[&46].find(BW).is_none());

    BYTES.set(vec![]);
    seed("bogus\nD3:BB0R5\tBandwidth %\t4752\tnope\n");
    SAVE.with_borrow_mut(|m| {
        m.insert("bb_settings_v1".into(), "1,8,14,3,1,7,All,2,0,x,1,1".into())
    });
    let invalid = load(&[(46, HOST_ID)]);
    assert_eq!(invalid.settings.bin, 1);
    assert!(invalid.targets[&46].series.is_empty());
    seed(&"a".repeat(LIMIT));
    assert!(load(&[(46, HOST_ID)]).targets[&46].series.is_empty());

    // A rewind after live sampling is a new timeline, unlike the empty startup world.
    ARRAYS.with_borrow_mut(|m| m.insert(2, vec![1000]));
    let mut a = App::default();
    a.new_world();
    advance(&mut a, 710, 60);
    advance(&mut a, 740, 60);
    assert_eq!(a.targets[&1000].find(BW).unwrap().recent(a.slot, WEEK).2, 2);
    advance(&mut a, 710, 60);
    assert_eq!(a.targets[&1000].find(BW).unwrap().recent(a.slot, WEEK).2, 1);
}

#[test]
fn persistence_full_fleet() {
    let _guard = host();
    let mut source = world(&[]);
    scan(&mut source);
    assert_eq!(source.targets.len(), 107);
    source.settings.manual = 8;
    source.settings.bin = 6;
    source.settings.horizon = 4;
    for t in source.targets.values_mut() {
        for age in (0..WEEK).rev() {
            let v = 100. / (age + 1) as f64;
            let chart = age <= KEEP + 8;
            t.put(
                BW,
                LAST - age,
                Some(if chart {
                    v
                } else if age == 1500 {
                    137.
                } else {
                    50.
                }),
            );
            t.put(
                DNS,
                LAST - age,
                Some(if chart {
                    v
                } else if age == 900 {
                    110.
                } else {
                    33.
                }),
            );
            if chart {
                t.put(CAP, LAST - age, Some(40.));
                t.put(TR, LAST - age, Some((age % 40) as f64));
            }
        }
    }
    source.export();
    assert!(!source.truncated);
    let mut a = world(&[]);
    scan(&mut a);
    a.import();
    assert_eq!(a.settings, source.settings);
    assert!((10000..=LIMIT).contains(&a.payload.len()));
    a.replay();
    assert_eq!(a.restored, 12);
    assert!(!a.payload.is_empty());
    finish(&mut a);
    assert_eq!(a.restored, 107 * 4);
    for t in a.targets.values() {
        for (key, peak) in [(BW, 137.), (DNS, 110.)] {
            let s = t.find(key).unwrap();
            assert_eq!(s.recent(LAST, WEEK), (Some(peak), 2, WEEK as usize));
            assert_eq!(s.at(LAST - KEEP), None);
            assert_eq!(s.at(LAST - KEEP + 1), Some(100. / KEEP as f64));
        }
    }
}

fn roundtrip(a: &mut Series) -> Series {
    a.pack();
    if BINARY {
        let mut data = vec![1, b'x'];
        data.extend(&a.packed);
        binary::decode_record(&data).unwrap().1
    } else {
        let record = std::str::from_utf8(&a.packed)
            .unwrap()
            .trim_end_matches('\n');
        decode(&format!("x\t{record}"), 3, a.last).unwrap().1
    }
}

#[test]
fn codec() {
    let _guard = host();
    let old = "D3:BB0R5\tBandwidth %\t4755\t~130; |\tF-F,2:130,0:100\n";
    SAVE.with_borrow_mut(|m| m.insert("bb_history_v2".into(), old.into()));
    let mut a = world(&[(9, HOST_ID)]);
    a.import();
    a.export();
    SAVE.with_borrow(|m| assert_eq!(m["bb_history_v2"], old));
    finish(&mut a);
    let t = a.targets.get_mut(&9).unwrap();
    assert_eq!(t.find(BW).unwrap().recent(LAST, WEEK), (Some(130.), 2, 2));
    t.put(BW, LAST, Some(400. / 3.));
    t.put(BW, LAST, Some(99.));
    a.export();
    assert_eq!(
        load(&[(9, HOST_ID)]).targets[&9].find(BW).unwrap().at(LAST),
        Some(400. / 3.)
    );
    for token in ["C99999:!", "D!!z", "R~1/0;"] {
        assert!(decode(&format!("x\tk\t4755\t{token}\t"), 3, LAST).is_none());
    }
    for record in ["R~bad;\t1:1F,0:120", "R|\t1:1F,2:120"] {
        assert!(decode(&format!("x\t{BW}\t4755\t{record}"), 3, LAST).is_none());
    }
    let mut s = Series::new(BW);
    let threshold = 100. * 99999. / 100000.;
    for i in 1..=KEEP {
        s.put(i, threshold);
    }
    assert_eq!(
        roundtrip(&mut s).recent(KEEP, KEEP),
        (Some(threshold), 0, KEEP as usize)
    );
    s.put(KEEP, 100.);
    assert_eq!(roundtrip(&mut s).at(KEEP), Some(100.));

    let mut chart = Series::new("metric");
    let mut slot = 0;
    let mut oracle = BTreeMap::<i32, f64>::new();
    for i in 1..=700 {
        slot += if i % 17 == 0 {
            0
        } else if i % 7 == 0 {
            11
        } else {
            1
        };
        let value = if i < 30 {
            (i % 8) as f64
        } else if i < 150 {
            (i % 5) as f64 / 3.
        } else {
            (i + 100) as f64
        };
        chart.put(slot, value);
        oracle
            .entry(slot)
            .and_modify(|n| *n = n.max(value))
            .or_insert(value);
        if i % 13 == 0 {
            let decoded = roundtrip(&mut chart);
            for j in slot - KEEP + 1..=slot {
                assert_eq!(decoded.at(j), oracle.get(&j).copied());
            }
        }
    }
}

#[test]
fn codec_flags() {
    let mut series = Series::new(BW);
    let mut oracle = BTreeMap::new();
    let mut slot = 0;
    for i in 1..=4300 {
        slot += if i % 11 == 0 {
            7
        } else if i % 5 == 0 {
            2
        } else {
            1
        };
        let mut v = if i % 3 == 0 { 110. } else { 60. };
        series.put(slot, v);
        if i % 19 == 0 {
            v = 125.;
            series.put(slot, v);
        }
        oracle.insert(slot, v);
        if i % 31 == 0 {
            let decoded = roundtrip(&mut series);
            for width in [1, 2, 3, 12, 36, 144, 288, 2016, WEEK] {
                let readings = oracle.range(slot - width + 1..=slot).map(|(_, x)| *x);
                let expected = (
                    readings.clone().reduce(f64::max),
                    readings.clone().filter(|&x| x >= 100.).count(),
                    readings.count(),
                );
                assert_eq!(series.recent(slot, width), expected);
                assert_eq!(decoded.recent(slot, width), expected);
            }
        }
    }
}

#[test]
fn retention() {
    let _guard = host();
    let old = "D3:BB0R5\tBandwidth %\t4755\t135,,50,100\n";
    SAVE.with_borrow_mut(|m| m.insert("bb_history_v1".into(), old.into()));
    let mut a = world(&[(9, HOST_ID)]);
    a.import();
    a.export();
    SAVE.with_borrow(|m| assert_eq!(m["bb_history_v1"], old));
    finish(&mut a);
    a.export();
    let a = load(&[(9, HOST_ID)]);
    assert_eq!(
        a.targets[&9].find(BW).unwrap().recent(LAST, WEEK),
        (Some(135.), 2, 3)
    );

    let mut a = world(&[(9, HOST_ID)]);
    let t = a.targets.get_mut(&9).unwrap();
    for age in (0..=WEEK + 4).rev() {
        let slot = LAST - age;
        if age != KEEP + 62 {
            for (key, peak, second, base) in [(BW, 150., 120., 12.25), (DNS, 101., 100., 80.)] {
                t.put(
                    key,
                    slot,
                    Some(if age == WEEK - 1 {
                        peak
                    } else if age == 700 {
                        second
                    } else {
                        base
                    }),
                );
            }
        }
        if age < KEEP + 12 {
            t.put("tx", slot, Some(age as f64));
            t.put("cpu", slot, Some(0.));
            t.put("cpu", slot, Some((age % 91) as f64));
            if age % 3 == 0 {
                t.put(
                    "rx",
                    slot,
                    Some(if age == 0 { 0. } else { 1. / age as f64 }),
                );
            }
        }
    }
    for _ in 0..2 {
        a.export();
        a = load(&[(9, HOST_ID)]);
        let t = &a.targets[&9];
        for (key, peak, second) in [(BW, 150., 120.), (DNS, 101., 100.)] {
            let s = t.find(key).unwrap();
            assert_eq!(s.recent(LAST, WEEK), (Some(peak), 2, (WEEK - 1) as usize));
            assert_eq!(
                s.recent(LAST + 1, WEEK),
                (Some(second), 1, (WEEK - 2) as usize)
            );
        }
        for (key, peak, count) in [
            ("tx", (KEEP - 1) as f64, KEEP),
            ("cpu", 90., KEEP),
            ("rx", 1. / 3., KEEP / 3),
        ] {
            let s = t.find(key).unwrap();
            let values = (0..=KEEP).filter_map(|age| s.at(LAST - age));
            assert_eq!(values.clone().reduce(f64::max), Some(peak));
            assert_eq!(values.count(), count as usize);
        }
    }
}

#[test]
fn save_during_late_discovery_keeps_both_parts_of_a_device() {
    let _guard = host();
    let mut data = String::new();
    for i in 0..13 {
        let id = if i == 0 { "A" } else { "B" };
        writeln!(data, "{id}\tk{i}\t4755\tC2:~0.125;\t").unwrap();
    }
    seed(&data);
    let mut a = world(&[(42, "other")]);
    a.import();
    a.replay();
    assert_eq!(a.waiting["B"].len(), 11);
    a.targets = world(&[(1, "A"), (2, "B")]).targets;
    a.index();
    a.replay();
    a.export();
    let b = load(&[(1, "A"), (2, "B")]);
    assert_eq!(b.targets[&1].series.len(), 1);
    assert_eq!(b.targets[&2].series.len(), 12);
    assert_eq!(b.targets[&2].find("k12").unwrap().at(LAST), Some(0.125));
}

#[test]
fn save_limits() {
    let _guard = host();
    seed("D3:BB0R5\tconstant\t4755\tC288:~0.125;\t\n");
    let mut a = load(&[(10, "L1:xx")]);
    assert_eq!(a.waiting[HOST_ID][0].at(LAST - 287), Some(0.125));
    a.export();
    let mut a = load(&[(10, "L1:xx"), (43, "")]);
    let t = a.targets.get_mut(&43).unwrap();
    t.put(BW, LAST, Some(0.));
    t.identity = HOST_ID.into();
    a.index();
    assert!(!a.late.is_empty());
    a.export();
    let mut a = load(&[(43, HOST_ID)]);
    let t = a.targets.get_mut(&43).unwrap();
    assert_eq!(t.find("constant").unwrap().at(LAST - 287), Some(0.125));
    assert_eq!(t.find(BW).unwrap().at(LAST), Some(0.));
    for i in 1..=95 {
        t.put(&format!("old{i} output %"), LAST, Some(50.));
    }
    assert_eq!(t.series.len(), 96);
    t.put("new output %", LAST + WEEK, Some(88.));
    assert_eq!(t.series.len(), 96);
    t.identity.clear();
    t.put(BW, LAST + WEEK + 1, Some(117.));
    t.identity = HOST_ID.into();
    a.slot = LAST + WEEK + 1;
    a.index();
    a.export();
    let mut b = world(&[(43, HOST_ID)]);
    b.slot = a.slot;
    b.import();
    finish(&mut b);
    let t = &b.targets[&43];
    assert_eq!(t.find("new output %").unwrap().at(a.slot - 1), Some(88.));
    assert_eq!(t.find(BW).unwrap().recent(a.slot, WEEK), (Some(117.), 1, 1));
}
