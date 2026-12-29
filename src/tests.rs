use super::*;
pub(crate) mod fixture;
fn tests_binary() {
    let _guard = fixture::lock_host();
    for name in ["0", "1", "double-0", "double-1"] {
        let Ok(data) = std::fs::read_to_string(format!("build/lua-{name}.txt")) else {
            continue;
        };
        let mut app = App {
            slot: 4755,
            ..Default::default()
        };
        for line in data.lines() {
            let (id, mut a) = decode(line, 3, 4755).unwrap();
            a.pack();
            let mut b = vec![id.len() as u8];
            b.extend(id.as_bytes());
            b.extend(&a.packed);
            let (id2, v) = binary::decode_record(&b).unwrap();
            assert_eq!((id, a.key.as_str(), a.last), (id2, v.key.as_str(), v.last));
            for slot in a.last - KEEP + 1..=a.last {
                assert_eq!(a.at(slot), v.at(slot))
            }
            for width in HORIZONS {
                assert_eq!(a.recent(a.last, width), v.recent(v.last, width))
            }
            assert_eq!(binary::encode(&v), a.packed);
            app.waiting.entry(id.into()).or_default().push(a);
        }
        let bytes = app.encode();
        println!(
            "BBH{} {name}: {} v3 bytes -> {} binary",
            binary::VERSION,
            data.len(),
            bytes.len()
        );
        #[cfg(migration_test)]
        if matches!(binary::VERSION, 4 | 5) {
            std::fs::write(
                format!("build/legacy-{}-{name}.bin", binary::VERSION),
                &bytes,
            )
            .unwrap();
        }
        app.export();
        let mut restored = App {
            slot: 4755,
            last_slot: Some(4755),
            ..Default::default()
        };
        restored.import();
        assert_eq!(restored.payload, bytes);
        restored.ids.insert("unrelated".into(), 1);
        while !restored.payload.is_empty() {
            assert!(!restored.blocked);
            restored.replay()
        }
        assert_eq!(restored.encode(), bytes);
    }
}
#[test]
fn binary_edges() {
    for values in [
        vec![0.; 31],
        vec![-1.5, 0., 1e150, 0.125],
        vec![1., 255., 65535.],
        vec![12.5; 80],
    ] {
        let mut a = Series::new(BW);
        for (i, v) in values.into_iter().enumerate() {
            a.put(50 + 2 * i as i32, v)
        }
        let mut blob = vec![1, b'a'];
        blob.extend(binary::encode(&a));
        for i in 0..blob.len() {
            assert!(binary::decode_record(&blob[..i]).is_none())
        }
        let (_, b) = binary::decode_record(&blob).unwrap();
        for slot in 50..=a.last {
            assert_eq!(a.at(slot), b.at(slot))
        }
    }
}
#[test]
fn slot_maxima() {
    let mut a = Series::new(BW);
    for (s, v) in [
        (100, 111.),
        (100, 50.),
        (101, 95.),
        (104, 60.),
        (104, 100.),
        (105, 0.),
    ] {
        a.put(s, v);
    }
    assert_eq!(a.recent(105, 12), (Some(111.), 2, 4));
    assert_eq!(a.recent(105, 5), (Some(100.), 1, 3));
    assert_eq!(a.at(102), None);
    a.pack();
    if BINARY {
        return;
    }
    let line = format!("D3:ABCrouter\t{}", std::str::from_utf8(&a.packed).unwrap());
    let (_, b) = decode(line.trim_end_matches('\n'), 3, 105).unwrap();
    assert_eq!(b.recent(105, 12), a.recent(105, 12));
    assert_eq!(b.at(104), Some(100.));
}
#[test]
fn versions() {
    let (_, v) = decode(
        "D3:BB0R5\tBandwidth %\t123\t~130; |\tF-F,2:130,0:100",
        2,
        123,
    )
    .unwrap();
    assert_eq!(v.recent(123, 12), (Some(130.), 2, 2));
    let (_, v) = decode("D3:BB0R5\tBandwidth %\t123\t130,,100", 1, 123).unwrap();
    assert_eq!(v.recent(123, 12), (Some(130.), 2, 2));
    assert!(decode("i\tk\t123\tC999:!\t", 3, 123).is_none());
}
#[test]
fn preferences() {
    let s = Settings::default();
    assert_eq!(s.encode(), "1,1,0,0,1,0,Network,3,1,Servers,3,1,5");
    assert_eq!(BUDGETS[s.budget], 4000);
    let previous = Settings::parse("1,1,0,0,1,0,Network,3,1,Servers,3,1,3").unwrap();
    assert_eq!(BUDGETS[previous.budget], 1500);
    assert_eq!(Settings::parse(&s.encode()), Some(s));
}
#[test]
fn midnight() {
    assert_eq!(worker::minute("00:01", 1, 2879, false), Some(2879));
    assert_eq!(worker::minute("23:59", 2, 2879, false), Some(2879));
    assert_eq!(worker::minute("00:01", 2, 2879, false), Some(2881));
}

#[test]
fn lua_interop() {
    if BINARY {
        return tests_binary();
    }
    let _guard = fixture::lock_host();
    for i in 0..=1 {
        let Ok(data) = std::fs::read_to_string(format!("build/lua-{i}.txt")) else {
            eprintln!("Lua fixtures absent. Run tests/compat.py before building for interoperability checks.");
            return;
        };
        let mut out = String::new();
        let mut world = App {
            slot: 4755,
            imported: true,
            ..Default::default()
        };
        fixture::seed(&data);
        world.import();
        world.new_world();
        assert_eq!(world.settings.style, 2);
        assert_eq!(world.settings.budget, 3);
        assert!(world.settings.hidden.contains("dns"));
        assert_eq!(world.payload, data.as_bytes());
        world.scan = None;
        let mut unique = BTreeSet::new();
        for line in data.lines() {
            let (id, mut a) = decode(line, 3, 4755)
                .unwrap_or_else(|| panic!("decode failed: {}", &line[..line.len().min(80)]));
            unique.insert(id);
            a.packed.clear();
            a.pack();
            writeln!(
                out,
                "{id}\t{}",
                std::str::from_utf8(&a.packed)
                    .unwrap()
                    .trim_end_matches('\n')
            )
            .unwrap();
        }
        for (j, identity) in unique.iter().enumerate() {
            let id = j as u64 + 1;
            world.targets.insert(
                id,
                Target {
                    id,
                    identity: identity.to_string(),
                    ..Default::default()
                },
            );
        }
        assert_eq!(world.targets.len(), 107);
        let deferred = world.targets.remove(&1).unwrap();
        world.index();
        world.replay();
        assert_eq!(world.offset, 0);
        world.last_slot = Some(world.slot);
        world.replay();
        assert!(world.offset > 0);
        world.export();
        assert_eq!(fixture::saved(), data);
        while !world.payload.is_empty() {
            assert!(!world.blocked);
            world.replay();
        }
        assert_eq!(world.waiting.len(), 1);
        world.targets.insert(1, deferred);
        world.index();
        world.replay();
        assert_eq!(world.restored, data.lines().count());
        assert!(world.waiting.is_empty());
        world.export();
        let encoded = fixture::saved();
        assert_eq!(
            encoded.lines().collect::<BTreeSet<_>>(),
            data.lines().collect::<BTreeSet<_>>()
        );
        std::fs::write(format!("build/rust-{i}.txt"), out).unwrap();
    }
}

#[test]
fn late_replay() {
    let mut old = Series::new(BW);
    old.put(2, 90.);
    let mut live = Series::new(BW);
    live.put(2, 115.);
    live.put(KEEP + 10, 12.);
    live.merge(old);
    assert_eq!(live.recent(KEEP + 10, WEEK), (Some(115.), 1, 2));
    assert_eq!(live.live, Some(12.));
}
#[no_mangle]
extern "C" fn gd_query(p: *const u8, n: usize) {
    fixture::QUERY
        .set(unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(p, n)) }.into());
}

#[test]
fn identity_cap_ignores_empty_groups_and_warns_on_overflow() {
    let mut app = App::default();
    app.waiting.insert("0empty".into(), vec![]);
    for i in 0..256 {
        let mut s = Series::new(TR);
        s.put(0, 1.);
        app.waiting.insert(format!("D{i}"), vec![s]);
    }
    let bytes = app.encode();
    assert!(!app.truncated);
    let mut s = Series::new(TR);
    s.put(0, 2.);
    app.waiting.insert("Zextra".into(), vec![s]);
    assert_eq!(app.encode(), bytes);
    assert!(app.truncated);
}

#[test]
fn replay_limit() {
    let mut world = App {
        slot: KEEP,
        ..Default::default()
    };
    for i in 1..=96 {
        if i == 33 && BINARY {
            // 3,072 full-length series, comparable to the BeagleCPP tower.
            let _ = world.encode();
            assert!(!world.truncated);
        }
        let mut g = vec![];
        for j in 0..96 {
            let mut a = Series::new(&format!("metric {j}"));
            for slot in 1..=KEEP {
                a.put(slot, 10.);
            }
            g.push(a);
        }
        world.waiting.insert(format!("D{i}"), g);
    }
    let bytes = world.encode();
    assert!(world.truncated);
    drop(world);
    let mut app = App {
        slot: KEEP,
        last_slot: Some(KEEP),
        payload: bytes.clone(),
        offset: if BINARY { 4 } else { 0 },
        version: if BINARY { binary::VERSION } else { 3 },
        ..Default::default()
    };
    app.ids.insert("other".into(), 1);
    while !app.payload.is_empty() {
        assert!(!app.blocked);
        app.replay();
    }
    assert_eq!(app.encode(), bytes);
}

#[test]
fn export_finishes_pending_packs() {
    let mut app = App {
        slot: KEEP,
        ..App::default()
    };
    let mut t = Target {
        id: 1,
        identity: "device".into(),
        ..Target::default()
    };
    for n in [1, 2, 3, 16, 63, 64, 65, 99, 127, 128, 255, 256, 300] {
        let mut s = Series::new(&format!("metric{n}"));
        for i in 0..KEEP {
            s.put(i, (i % n) as f64 + 0.5);
        }
        t.series.push(s);
    }
    app.ids.insert(t.identity.clone(), t.id);
    app.order.push(t.id);
    app.targets.insert(t.id, t);
    app.flush_dirty();
    let cached = |a: &App| {
        a.targets[&1]
            .series
            .iter()
            .filter(|s| !s.packed.is_empty())
            .count()
    };
    assert_eq!(cached(&app), if BINARY { 2 } else { 12 });
    let bytes = app.encode();
    assert_eq!(cached(&app), 13);
    assert!(!app.truncated);
    for s in &mut app.targets.get_mut(&1).unwrap().series {
        if BINARY {
            let mut record = vec![1, b'x'];
            record.extend(&s.packed);
            let (_, restored) = binary::decode_record(&record).unwrap();
            for i in 0..KEEP {
                assert_eq!(s.at(i), restored.at(i));
            }
        }
        s.packed.clear();
    }
    while cached(&app) < 13 {
        app.flush_dirty();
    }
    assert_eq!(bytes, app.encode());
}
#[test]
fn stale_metric_hint_after_eviction() {
    let mut t = Target::default();
    t.put("old / sample", 1, Some(1.));
    let hint = t.put_at(BW, 1, Some(42.), usize::MAX);
    for i in 0..94 {
        t.put(&format!("extra {i}"), 1, Some(1.));
    }
    t.put("new", 2, Some(3.));
    let corrected = t.put_at(BW, 2, Some(84.), hint);
    assert_ne!(hint, corrected);
    assert_eq!(t.val(BW, 2), Some(84.));
    assert_eq!(t.val("extra 0", 2), Some(1.));
    t.put_at(BW, 2, None, corrected);
    assert_eq!(t.val(BW, 2), None);
    assert_eq!(t.find(BW).unwrap().at(2), Some(84.));
}

#[test]
fn navigation() {
    let mut app = App::default();
    app.ui.mode = 1;
    app.ui.target = 7;
    app.ui.pin = 4;
    app.browse(0);
    assert_eq!((app.ui.target, app.ui.pin), (0, 4));
    app.settings.views[0].filter = 2;
    app.action(7);
    assert_eq!(app.view().filter, 0);
}
#[no_mangle]
extern "C" fn gd_copy(h: u32) -> bool {
    fixture::COPIED.set(h);
    fixture::CLIPBOARD.get()
}
