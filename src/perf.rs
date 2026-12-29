//! Host microbenchmarks. Run separately so parallel tests do not skew results.
use super::*;
use std::{hint::black_box, time::Instant};

fn timing(label: &str, n: usize, mut f: impl FnMut()) {
    let mut times = vec![];
    for i in 0..12 {
        let start = Instant::now();
        for _ in 0..n {
            f()
        }
        if i > 0 {
            times.push(start.elapsed().as_secs_f64() * 1000. / n as f64)
        }
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{} {label}: {:.4} ms [{:.4}, {:.4}]",
        if BINARY {
            std::str::from_utf8(binary::MAGIC).unwrap()
        } else {
            "Rust v3"
        },
        times[5],
        times[0],
        times[10]
    );
}

#[test]
#[ignore]
fn components() {
    let _guard = crate::tests::fixture::lock_host();
    for budget in [2, 4, 5] {
        let mut runs = vec![];
        for i in 0..12 {
            let run = crate::tests::fixture::run_profile(budget, i == 0);
            if i > 0 {
                runs.push(run)
            }
        }
        for j in 0..3 {
            runs.sort_by(|a, b| a[j].total_cmp(&b[j]));
            println!(
                "budget {} {}x {:.3} us/tick",
                BUDGETS[budget],
                1 << j,
                runs[5][j]
            );
        }
    }
    let mut a = App {
        slot: 4755,
        ..Default::default()
    };
    timing("scan", 20, || {
        a.scan();
        while a.scan.is_some() {
            unsafe { READS = 0 };
            a.inventory()
        }
        assert_eq!(a.targets.len(), 107);
    });
    for detail in [false, true] {
        timing(
            if detail {
                "detail incl network"
            } else {
                "network"
            },
            5,
            || {
                a.slot += 1;
                for t in a.targets.values_mut() {
                    unsafe { READS = 0 }
                    let (o, c) = t.resolve().unwrap();
                    t.network(o, c, a.slot, a.clock_ms);
                    if detail {
                        t.sample(o, c, a.slot * 5, false, &mut a.fields);
                    }
                }
                black_box(&a.targets);
            },
        );
        timing("repack after sweep", 1, || {
            for t in a.targets.values_mut() {
                for s in &mut t.series {
                    if s.last == a.slot {
                        s.packed.clear();
                        s.pack();
                    }
                }
            }
            black_box(&a.targets);
        });
    }
    for name in ["0", "1", "double-0", "double-1"] {
        if !BINARY && name.starts_with("double") {
            continue;
        }
        let text = std::fs::read_to_string(format!("build/lua-{name}.txt")).unwrap();
        let ids: BTreeSet<_> = text
            .lines()
            .map(|l| l.split_once('\t').unwrap().0)
            .collect();
        let mut source = App {
            slot: 4755,
            ..Default::default()
        };
        for line in text.lines() {
            let (id, record) = decode(line, 3, 4755).unwrap();
            source.waiting.entry(id.into()).or_default().push(record);
        }
        let raw: usize = source
            .waiting
            .values()
            .flatten()
            .map(Series::raw_bytes)
            .sum();
        let payload = source.encode();
        println!(
            "snapshot {name}: raw arrays {raw} bytes, encoded {} bytes",
            payload.len()
        );
        assert!(!source.truncated);
        let prepare = || {
            let mut app = App {
                slot: 4755,
                last_slot: Some(4755),
                version: if BINARY { binary::VERSION } else { 3 },
                ..Default::default()
            };
            for (j, id) in ids.iter().enumerate() {
                let uid = j as u64 + 1;
                app.targets.insert(
                    uid,
                    Target {
                        id: uid,
                        identity: id.to_string(),
                        ..Default::default()
                    },
                );
            }
            app
        };
        let mut app = prepare();
        let mut times = Vec::new();
        for i in 0..12 {
            app = prepare();
            let start = Instant::now();
            app.payload = payload.clone();
            if BINARY {
                app.offset = 4
            }
            app.index();
            while !app.payload.is_empty() {
                assert!(!app.blocked);
                app.replay()
            }
            if i > 0 {
                times.push(start.elapsed().as_secs_f64() * 1000.)
            }
            assert_eq!(app.restored, text.lines().count());
        }
        times.sort_by(f64::total_cmp);
        println!(
            "load {name} ({} bytes): {:.4} ms [{:.4}, {:.4}]",
            payload.len(),
            times[5],
            times[0],
            times[10]
        );
        timing(&format!("save {name}"), 1, || {
            black_box(app.encode());
        });
        timing(&format!("uncached save {name}"), 1, || {
            for t in app.targets.values_mut() {
                for a in &mut t.series {
                    a.packed.clear()
                }
            }
            black_box(app.encode());
        });
        timing(&format!("update + save {name}"), 1, || {
            app.slot += 1;
            for t in app.targets.values_mut() {
                t.put(BW, app.slot, Some(20.));
            }
            black_box(app.encode());
        });
    }
}
