//! Offline-only RV64 guest. No game entry point or files are exposed.
use super::*;
extern "C" {
    fn measure_export(kind: u32, records: usize, warm: bool);
    fn finish_export(truncated: bool);
}
#[no_mangle]
pub extern "C" fn probe() {
    for (kind, text) in [
        include_str!("../build/lua-0.txt"),
        include_str!("../build/lua-1.txt"),
        include_str!("../build/lua-double-0.txt"),
        include_str!("../build/lua-double-1.txt"),
        "",
        "",
    ]
    .into_iter()
    .enumerate()
    {
        let mut a = App {
            slot: 4755,
            ..Default::default()
        };
        let mut records = 0;
        for line in text.lines() {
            let (id, series) = decode(line, 3, 4755).unwrap();
            let next = a.ids.len() as u64 + 1;
            let uid = *a.ids.entry(id.into()).or_insert(next);
            a.targets
                .entry(uid)
                .or_insert_with(|| Target {
                    id: uid,
                    identity: id.into(),
                    ..Default::default()
                })
                .series
                .push(series);
            records += 1;
        }
        // Synthetic fleet scaled to the observed campaign counts. Fleet
        // metrics retain older flags. Other metrics use
        // integers plus a few constant and fractional columns.
        if kind >= 4 {
            let width = if kind == 4 { 288 } else { 400 };
            for uid in 1..=121u64 {
                let identity = format!("D5:node{uid}R5");
                let mut t = Target {
                    id: uid,
                    identity: identity.clone(),
                    ..Default::default()
                };
                for j in 0..(if uid <= 104 { 25 } else { 24 }) {
                    let name = match j {
                        0 => BW.into(),
                        1 if uid <= 14 => "app [1] output %".into(),
                        _ => format!("counter {j}"),
                    };
                    let mut s = Series::new(&name);
                    let span = if fleet(&name) {
                        if width == 288 {
                            2016
                        } else {
                            4032
                        }
                    } else {
                        width
                    };
                    for age in (0..span).rev() {
                        let x = (age * 37 + j * 11 + uid as i32) % 127;
                        let v = if fleet(&name) {
                            x as f64 / 1.125
                        } else if j % 5 == 0 {
                            42.
                        } else {
                            x as f64
                        };
                        s.put(a.slot - age, v);
                    }
                    t.series.push(s);
                    records += 1;
                }
                a.ids.insert(identity, uid);
                a.targets.insert(uid, t);
            }
            assert_eq!(records, 3008);
        }
        for warm in [false, true] {
            unsafe {
                measure_export(kind as u32, records, warm);
            }
            a.export();
            unsafe {
                finish_export(a.truncated);
            }
        }
    }
}
