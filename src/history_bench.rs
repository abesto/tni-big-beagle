//! Host-only comparison. See tests/history-blocks.sh.
use super::*;
use crate::tests::fixture::{lock_host, simulate_tick};
use std::{cell::Cell, hash::Hasher, hint::black_box, time::Instant};
#[cfg(save_trials)]
pub(crate) mod trials;

thread_local! {
    static DIGEST: Cell<Option<std::hash::DefaultHasher>> = const { Cell::new(None) };
}

fn capture(f: impl FnOnce(&mut std::hash::DefaultHasher)) {
    if let Some(mut hash) = DIGEST.take() {
        f(&mut hash);
        DIGEST.set(Some(hash));
    }
}

#[no_mangle]
extern "C" fn gd_line(card: i32, x: i32, y: i32, w: i32, h: i32, weight: i32, color: u32) {
    let args = black_box([card, x, y, w, h, weight, color as i32]);
    capture(|hash| {
        for v in args {
            hash.write_i32(v)
        }
    });
}

#[no_mangle]
extern "C" fn gd_field(slot: i32, color: u32, p: *const u8, n: usize, t: *const u8, m: usize) {
    let text = black_box(unsafe { std::slice::from_raw_parts(p, n) });
    let tip = black_box(unsafe { std::slice::from_raw_parts(t, m) });
    capture(|hash| {
        hash.write_i32(slot);
        hash.write_u32(color);
        hash.write_usize(n);
        hash.write(text);
        hash.write_usize(m);
        hash.write(tip);
    });
}

fn median(name: &str, repeats: usize, mut f: impl FnMut()) {
    let mut times = vec![];
    for i in 0..10 {
        let start = Instant::now();
        for _ in 0..repeats {
            f();
        }
        if i != 0 {
            times.push(start.elapsed().as_secs_f64() * 1e6 / repeats as f64);
        }
    }
    times.sort_by(f64::total_cmp);
    println!("{name} {:.3} us", times[4]);
}

#[cfg(save_trials)]
use crate::save_model::world;
#[cfg(not(save_trials))]
mod world;
#[cfg(not(save_trials))]
use world::world;

fn load(a: &mut App, data: &[u8], count: usize) {
    a.payload = data.to_vec();
    a.offset = 4;
    while !a.payload.is_empty() {
        a.replay();
        assert!(!a.blocked);
    }
    assert_eq!(a.restored, count);
}

fn check_history(a: &App, bytes: usize) {
    let mut hash = std::hash::DefaultHasher::new();
    #[cfg(adaptive_history)]
    let mut modes = [0usize; 4];
    let mut excess = 0;
    let mut wins = 0;
    let mut whole = 0;
    for t in a.targets.values() {
        for s in &t.series {
            hash.write(s.key.as_bytes());
            hash.write_i32(s.last);
            for age in 0..KEEP {
                hash.write_u64(s.at(s.last - age).unwrap_or(f64::NAN).to_bits());
            }
            for width in HORIZONS {
                let (peak, full, seen) = s.recent(s.last, width);
                hash.write_u64(peak.unwrap_or(f64::NAN).to_bits());
                hash.write_usize(full);
                hash.write_usize(seen);
            }
            let flat = binary::whole_size(s);
            #[cfg(adaptive_history)]
            {
                assert!(s.packed.len() <= flat);
                let mode = (s.packed[s.key.len() + 6] >> 6) as usize;
                assert_eq!(mode == 0, s.packed.len() == flat);
                modes[mode] += 1;
            }
            whole += flat;
            wins += usize::from(flat > s.packed.len());
            excess += s.packed.len().saturating_sub(flat);
        }
    }
    println!(
        "history_digest {:016x} whole_records={whole}",
        hash.finish()
    );
    #[cfg(adaptive_history)]
    println!(
        "chosen whole={} b72={} b144={} b288={}",
        modes[0], modes[1], modes[2], modes[3]
    );
    println!("best_of bytes={} blocks_smaller={wins}", bytes - excess);
}

fn snapshot(name: &str) {
    let text = std::fs::read_to_string(format!("build/lua-double-{name}.txt")).unwrap();
    let ids: Vec<_> = text
        .lines()
        .map(|l| l.split_once('\t').unwrap().0.to_owned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let count = text.lines().count();
    let mut a = world(&ids, 4755);
    for line in text.lines() {
        let (id, s) = decode(line, 3, 4755).unwrap();
        a.targets.get_mut(&a.ids[id]).unwrap().series.push(s);
    }
    let data = a.encode();
    assert!(!a.truncated);
    println!(
        "snapshot {name} targets={} records={count} bytes={}",
        ids.len(),
        data.len()
    );
    let mut times = Vec::new();
    for i in 0..10 {
        let mut b = world(&ids, 4755);
        let start = Instant::now();
        load(&mut b, &data, count);
        if i != 0 {
            times.push(start.elapsed().as_secs_f64() * 1e6);
        }
        assert_eq!(b.encode(), data);
        a = b;
    }
    times.sort_by(f64::total_cmp);
    println!("load {:.3} us", times[4]);
    median("cached", 20, || {
        black_box(a.encode());
    });
    median("repack", 1, || {
        for t in a.targets.values_mut() {
            for s in &mut t.series {
                s.packed.clear();
                #[cfg(reuse_choice)]
                s.choice.set(None);
            }
        }
        assert_eq!(black_box(a.encode()).len(), data.len());
    });
    a.ui.target = a.ids["D5:node1R5"];
    for bin in [1, 12] {
        a.settings.bin = bin;
        DIGEST.set(Some(Default::default()));
        a.charts();
        assert_eq!(a.ui.order.len(), 5);
        let hash = DIGEST.take().unwrap().finish();
        println!("chart_digest {bin} {hash:016x}");
        median(&format!("charts_{}h", bin * 4), 40, || a.charts());
    }

    check_history(&a, data.len());
    // Start from full records, then test all phases of the rolling window.
    let mut times = Vec::new();
    let mut sizes = Vec::new();
    for step in 1..=288 {
        a.slot += 1;
        for t in a.targets.values_mut() {
            t.put(BW, a.slot, Some(((step * 17 + t.id * 7) % 121) as f64));
        }
        let start = Instant::now();
        let bytes = black_box(a.encode());
        times.push(start.elapsed().as_secs_f64() * 1e6);
        sizes.push(bytes.len());
        assert!(!a.truncated);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "rolling median={:.3} p95={:.3} us mean_bytes={}",
        times[144],
        times[273],
        sizes.iter().sum::<usize>() / sizes.len()
    );
    let bytes = a.encode();
    check_history(&a, bytes.len());
    let mut b = world(&ids, a.slot);
    load(&mut b, &bytes, count);
    assert_eq!(b.encode(), bytes);
    for (id, t) in &a.targets {
        let old = t.find(BW).unwrap();
        let new = b.targets[id].find(BW).unwrap();
        for age in 0..KEEP {
            assert_eq!(old.at(a.slot - age), new.at(a.slot - age));
        }
        assert_eq!(old.recent(a.slot, WEEK), new.recent(a.slot, WEEK));
    }
}

// Replay the same pre-export backlog with the collector paused. The first
// export only fills caches, so clearing the previously dirty records restores it.
#[cfg(idle_encoding)]
fn pause_trial(a: &mut App, minute: u32, dirty: &[(u64, usize)], expected: &[u8]) {
    let cursor = (a.pack_cursor, a.pack_series);
    a.paused = true;
    for &(id, i) in dirty {
        a.targets.get_mut(&id).unwrap().series[i].packed.clear();
    }
    let start = Instant::now();
    for _ in 0..60 {
        simulate_tick(a, minute);
    }
    let pause_us = start.elapsed().as_secs_f64() * 1e6;
    let left = dirty
        .iter()
        .filter(|&&(id, i)| a.targets[&id].series[i].packed.is_empty())
        .count();
    let start = Instant::now();
    let bytes = black_box(a.encode());
    let save_us = start.elapsed().as_secs_f64() * 1e6;
    assert_eq!(bytes, expected);
    (a.pack_cursor, a.pack_series) = cursor;
    for &(id, i) in dirty {
        a.targets.get_mut(&id).unwrap().series[i].packed.clear();
    }
    let baseline = a.prepared;
    let mut ticks = 0;
    while a.prepared - baseline < dirty.len() {
        simulate_tick(a, minute);
        ticks += 1;
        assert!(ticks < 1000);
    }
    assert!(dirty
        .iter()
        .all(|&(id, i)| !a.targets[&id].series[i].packed.is_empty()));
    let start = Instant::now();
    let bytes = black_box(a.encode());
    let ready_us = start.elapsed().as_secs_f64() * 1e6;
    assert_eq!(bytes, expected);
    println!("pause {} left={left} pause_us={pause_us:.3} save_us={save_us:.3} drain={ticks} ready_us={ready_us:.3}",BUDGETS[a.settings.budget]);
}

fn sampling(budget: usize) {
    let mut a = App::default();
    a.new_world();
    a.settings.budget = budget;
    for _ in 0..200 {
        simulate_tick(&mut a, 720);
    }
    assert_eq!(a.targets.len(), 107);
    let mut timings = vec![];
    let mut minute = 720;
    // 20 frames per five-minute slot, matching the existing host 4x fixture.
    let mut group = |a: &mut App| {
        for _ in 0..72 {
            minute += 5;
            for i in 0..20 {
                simulate_tick(a, minute + i / 4);
            }
        }
    };
    for _ in 0..8 {
        group(&mut a);
    }
    #[cfg(idle_encoding)]
    let prepared = a.prepared;
    let before = (a.read_sum, a.observed, a.details);
    for _ in 0..16 {
        let start = Instant::now();
        group(&mut a);
        timings.push(start.elapsed().as_secs_f64() * 1e6 / 1440.);
    }
    timings.sort_by(f64::total_cmp);
    let dirty: Vec<_> = a
        .targets
        .iter()
        .flat_map(|(&id, t)| {
            t.series
                .iter()
                .enumerate()
                .filter(|(_, s)| s.packed.is_empty())
                .map(move |(i, _)| (id, i))
        })
        .collect();
    let pending = dirty.len();
    let start = Instant::now();
    let bytes = black_box(a.encode());
    let save = start.elapsed().as_secs_f64() * 1e6;
    assert!(!a.truncated && bytes.len() > 4);
    check_history(&a, bytes.len());
    println!(
        "work {} reads={} network={} details={}",
        BUDGETS[budget],
        a.read_sum - before.0,
        a.observed - before.1,
        a.details - before.2
    );
    println!("backlog {} dirty={pending}", BUDGETS[budget]);
    #[cfg(idle_encoding)]
    {
        println!(
            "idle {} prepared={}",
            BUDGETS[budget],
            a.prepared - prepared
        );
        pause_trial(&mut a, minute, &dirty, &bytes);
    }
    println!(
        "sampling {} mean={:.3} median={:.3} us/tick save_us={save:.3} bytes={}",
        BUDGETS[budget],
        timings.iter().sum::<f64>() / 16.,
        timings[8],
        bytes.len()
    );
}

#[test]
#[ignore]
fn compare() {
    let _guard = lock_host();
    assert!(BINARY);
    for budget in [4, 5] {
        sampling(budget);
    }
    for name in ["0", "1"] {
        snapshot(name);
    }
}
