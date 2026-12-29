//! Host measurements of raw BBH6. All validation and file I/O outside timed regions.
use super::*;

pub(super) fn compare(name: &str, raw: &[u8]) {
    let path = format!("build/encoding/{name}.bin");
    if std::env::var_os("VERIFY").is_none() {
        return;
    }
    if cfg!(any(fleet_packing, clip_trial, constant_blocks)) {
        assert!(std::fs::read(path).unwrap() == raw, "BBH6 mismatch: {name}");
    } else {
        std::fs::write(path, raw).unwrap();
    }
}

fn snapshot(a: &mut App, ids: &[String], name: &str) {
    let raw = a.encode();
    let count = a.targets.values().map(|t| t.series.len()).sum();
    let mut load_us = vec![];
    let mut warm = vec![];
    for _ in 0..11 {
        let mut b = world(ids, a.slot);
        let start = Instant::now();
        load(&mut b, &raw, count);
        load_us.push(micros(start));
        let start = Instant::now();
        let again = b.encode();
        warm.push(micros(start));
        assert!(again == raw);
    }
    println!(
        "snapshot name={name} bytes={} load={:.2} warm={:.2}",
        raw.len(),
        p(&load_us, 50),
        p(&warm, 50)
    );
    charts(a, name);
}

fn edge_cases() {
    let mut all = vec![];
    for n in 1..=72 {
        for value in [0., -0., 1., 2., 3., 42., 65535., 65536., -1., 0.125] {
            let mut s = Series::new(BW);
            for slot in 0..n {
                s.put(slot, value);
            }
            all.extend(binary::encode(&s));
        }
    }
    let mut s = Series::new(BW);
    for i in 0..WEEK + 120 {
        if i % 7 != 3 {
            s.put(i, (i % 150) as f64);
        }
        if i < 100 || i > WEEK - 30 {
            all.extend(binary::encode(&s));
        }
    }
    for gap in [72, 144, 1, 576, 73, 0] {
        s.put(s.last + gap, 900.);
        all.extend(binary::encode(&s));
    }
    compare("edges", &all);
}

pub(super) fn run_cases() {
    edge_cases();
    let (ids, mut a) = tower();
    a.defer_pack = true;
    compare("initial", &a.encode());
    let mut samples = vec![];
    let mut updates = vec![];
    #[cfg(clip_trial)]
    let mut capacity = 0usize;
    #[cfg(not(clip_trial))]
    let capacity = 0usize;
    for cycle in 0..37 {
        let start = Instant::now();
        update(&mut a, cycle, 640);
        let elapsed = micros(start);
        let start = Instant::now();
        let raw = a.encode();
        let save_us = micros(start);
        assert!(!a.truncated);
        compare(&format!("rolling-{cycle}"), &raw);
        if (4..36).contains(&cycle) {
            samples.push(save_us);
            updates.push(elapsed / 18.);
        }
        #[cfg(clip_trial)]
        {
            capacity = capacity.max(
                a.targets
                    .values()
                    .flat_map(|t| &t.series)
                    .map(|s| s.blocks.clip_capacity())
                    .sum(),
            );
        }
    }
    println!(
        "rolling median={:.2} p95={:.2} update={:.2} series={} cache={capacity}",
        p(&samples, 50),
        p(&samples, 95),
        updates.iter().sum::<f64>() / updates.len() as f64,
        core::mem::size_of::<Series>()
    );
    snapshot(&mut a, &ids, "tower");
    samples.clear();
    for i in 0..16 {
        repeat_peak(&mut a, i);
        let start = Instant::now();
        let raw = a.encode();
        samples.push(micros(start));
        compare(&format!("peak-{i}"), &raw);
    }
    println!("same_slot median={:.2}", p(&samples, 50));
    for name in ["0", "1"] {
        let text = std::fs::read_to_string(format!("build/lua-double-{name}.txt")).unwrap();
        let ids = text
            .lines()
            .map(|l| l.split_once('\t').unwrap().0.to_owned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let mut a = world(&ids, 4755);
        for line in text.lines() {
            let (id, s) = decode(line, 3, 4755).unwrap();
            a.targets.get_mut(&a.ids[id]).unwrap().series.push(s);
        }
        compare(name, &a.encode());
        samples.clear();
        for _ in 0..15 {
            for s in a.targets.values_mut().flat_map(|t| &mut t.series) {
                s.packed.clear();
            }
            let start = Instant::now();
            black_box(a.encode());
            samples.push(micros(start));
        }
        println!("repack name={name} median={:.2}", p(&samples, 50));
        snapshot(&mut a, &ids, name);
    }
    worker(4, 80);
}
