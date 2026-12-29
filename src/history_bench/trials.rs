//! Synthetic save trials only. No SDK, game process or campaign data.
use super::*;
use crate::save_model::*;
#[cfg(encode_trial)]
#[path = "encoding.rs"]
mod phases;
#[cfg(encode_trial)]
#[test]
#[ignore]
fn encoding() {
    let _guard = lock_host();
    phases::run_cases();
}
fn tick(a: &mut App, minute: u32) {
    crate::tests::fixture::trial_tick(a, minute);
    prepare(a);
}
fn micros(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e6
}
fn p(v: &[f64], percentile: usize) -> f64 {
    let mut sorted = v.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[(sorted.len() * percentile).div_ceil(100) - 1]
}
fn worker(budget: usize, frames: u32) {
    let mut a = App::default();
    a.new_world();
    a.settings.budget = budget;
    crate::tests::fixture::TRIAL_SPEED.set(80. / frames as f64);
    for _ in 0..200 {
        tick(&mut a, 720);
    }
    assert_eq!(a.targets.len(), 107);
    assert_eq!(a.settings.budget, budget);
    assert_eq!(a.speed, Some(80. / frames as f64));
    let mut minute = 720;
    // Prime a full 48 h window, then switch to the measured cadence.
    for _ in 0..576 {
        minute += 5;
        for j in 0..20 {
            tick(&mut a, minute + j / 4);
        }
    }
    let mut saves = vec![];
    let mut periods = vec![];
    let mut pending = vec![];
    let mut sizes = vec![];
    let mut prepared = 0;
    let mut before = (0, 0, 0);
    for period in 0..13 {
        if period == 1 {
            prepared = a.prepared;
            before = (a.read_sum, a.observed, a.details);
        }
        let start = Instant::now();
        for _ in 0..18 {
            minute += 5;
            for j in 0..frames {
                tick(&mut a, minute + j * 5 / frames);
            }
        }
        let us = micros(start);
        let backlog = dirty(&a);
        let start = Instant::now();
        let (raw, wire) = save(&mut a);
        let cost = micros(start);
        #[cfg(encode_trial)]
        phases::compare(&format!("worker-{period}"), &raw);
        verify(&raw, &wire);
        if period > 0 {
            periods.push(us / (frames * 18) as f64);
            saves.push(cost);
            pending.push(backlog as f64);
            sizes.push(raw.len() as f64);
        }
    }
    println!(
        "work {} {} {} {} {}",
        BUDGETS[budget],
        frames,
        a.read_sum - before.0,
        a.observed - before.1,
        a.details - before.2
    );
    println!("worker budget={} frames={frames} tick={:.4} save={:.2} p95={:.2} dirty={} prepared={} bytes={}",BUDGETS[budget],p(&periods,50),p(&saves,50),p(&saves,95),p(&pending,50),a.prepared-prepared,p(&sizes,50));
    check_history(&a, sizes[0] as usize);
}
fn charts(a: &mut App, label: &str) {
    a.ui.target = a.order[0];
    a.ui.order.clear();
    for bin in [1, 12] {
        a.settings.bin = bin;
        DIGEST.set(Some(Default::default()));
        a.charts();
        assert_eq!(a.ui.order.len(), 5);
        println!(
            "chart_digest {label} {bin} {:016x}",
            DIGEST.take().unwrap().finish()
        );
        median(&format!("{label}_chart_{}h", bin * 4), 50, || a.charts());
    }
}
fn reload(a: &mut App, ids: &[String], label: &str) {
    let count = a.targets.values().map(|t| t.series.len()).sum();
    let (raw, wire) = save(a);
    verify(&raw, &wire);
    let mut loads = vec![];
    let mut warm = vec![];
    for _ in 0..9 {
        let mut b = world(ids, a.slot);
        let start = Instant::now();
        let data = decode_wire(&wire);
        load(&mut b, &data, count);
        loads.push(micros(start));
        let again = save(&mut b);
        assert!(again.0 == raw && again.1 == wire);
        let start = Instant::now();
        black_box(save(&mut b));
        warm.push(micros(start));
    }
    println!(
        "snapshot label={label} bytes={} wire={} load={:.2} warm={:.2}",
        raw.len(),
        wire.len(),
        p(&loads, 50),
        p(&warm, 50)
    );
    check_history(a, raw.len());
    charts(a, label);
}
fn rolling(frames: usize) {
    let (ids, mut a) = tower();
    let start = Instant::now();
    let initial = save(&mut a);
    let cold = micros(start);
    verify(&initial.0, &initial.1);
    println!("first_us={cold:.2}");
    a.defer_pack = true;
    let mut saves = vec![];
    let mut sizes = vec![];
    let mut updates = vec![];
    let mut reuse = vec![];
    let mut pending = vec![];
    // Rotate the active 84% every 90-minute interval. Include all
    // phases of the oldest clipped block, including synchronized sealing.
    for cycle in 0..36 {
        let start = Instant::now();
        update(&mut a, cycle, frames);
        let update = micros(start);
        let backlog = dirty(&a);
        let start = Instant::now();
        let (raw, wire) = save(&mut a);
        let cost = micros(start);
        verify(&raw, &wire);
        if cycle >= 4 {
            saves.push(cost);
            sizes.push(raw.len() as f64);
            updates.push(update / 18.);
            pending.push(backlog as f64);
            reuse.push(extra(&a).0 as f64 / raw.len() as f64);
        }
    }
    println!("rolling frames={frames} dirty={} save={:.2} p95={:.2} bytes={} update={:.2} update95={:.2} reuse={:.4} cache={}",p(&pending,50),p(&saves,50),p(&saves,95),p(&sizes,50),updates.iter().sum::<f64>()/updates.len() as f64,p(&updates,95),p(&reuse,50),extra(&a).1);
    a.minute = a.slot * 5;
    if frames == 640 {
        reload(&mut a, &ids, "tower");
    }
}
fn snapshot_wire(name: &str) {
    let text = std::fs::read_to_string(format!("build/lua-double-{name}.txt")).unwrap();
    let ids: Vec<_> = text
        .lines()
        .map(|l| l.split_once('\t').unwrap().0.to_owned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut a = world(&ids, 4755);
    for line in text.lines() {
        let (id, s) = decode(line, 3, 4755).unwrap();
        a.targets.get_mut(&a.ids[id]).unwrap().series.push(s);
    }
    let mut cold = vec![];
    for _ in 0..9 {
        for s in a.targets.values_mut().flat_map(|t| &mut t.series) {
            s.packed.clear();
        }
        let start = Instant::now();
        let (raw, wire) = save(&mut a);
        cold.push(micros(start));
        verify(&raw, &wire);
    }
    println!("forced label={name} save={:.2}", p(&cold, 50));
    reload(&mut a, &ids, name);
}
#[test]
#[ignore]
fn run() {
    let _guard = lock_host();
    for (budget, frames) in [(2, 640), (4, 80), (4, 20), (5, 20)] {
        worker(budget, frames);
    }
    rolling(640);
    rolling(20);
    for name in ["0", "1"] {
        snapshot_wire(name);
    }
}
