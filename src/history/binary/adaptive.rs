//! Benchmark-only BBH5 writer. Top two bits of chart length select the
//! whole series or consecutive 72, 144, 288 slot chunks (oldest first).
use super::*;

#[cfg(not(native_history))]
compile_error!("adaptive encoding requires native history");

const WIDTHS: [usize; 4] = [0, 72, 144, 288];

pub(super) fn write(series: &Series, out: &mut Vec<u8>) {
    let chart = &series.chart;
    let n = chart.len();
    let start = out.len();
    out.extend((n as u16).to_le_bytes());
    write_values(chart, out);
    let mut best = out.len() - start - 2;
    // Each block needs at least one tag. Ties always keep the earlier choice.
    if best <= 2 || n <= 72 {
        return;
    }
    // A previous winner is only a hint. Always compare with whole-series bytes.
    #[cfg(reuse_choice)]
    let hint = series
        .choice
        .get()
        .filter(|&(slot, _)| (0..72).contains(&(series.last - slot)));
    #[cfg(not(reuse_choice))]
    let hint: Option<(i32, usize)> = None;
    let mut candidate = Vec::new();
    let mut chunk = VecDeque::new();
    for mode in [2, 3, 1] {
        let width = WIDTHS[mode];
        if hint.is_some_and(|(_, winner)| winner != mode) {
            continue;
        }
        if (cfg!(only_144) && mode != 2) || width >= n || n.div_ceil(width) >= best {
            continue;
        }
        candidate.clear();
        for first in (0..n).step_by(width) {
            let end = n.min(first + width);
            chunk.clear();
            chunk.extend(chart.range(first..end).copied());
            write_values(&chunk, &mut candidate);
            if candidate.len() + (n - end).div_ceil(width) >= best {
                break;
            }
            if end == n {
                best = candidate.len();
                out[start + 1] = ((n >> 8) as u8) | ((mode as u8) << 6);
                out.truncate(start + 2);
                out.extend_from_slice(&candidate);
            }
        }
    }
    #[cfg(reuse_choice)]
    if hint.is_none() {
        series
            .choice
            .set(Some((series.last, (out[start + 1] >> 6) as usize)));
    }
}

#[test]
fn exact_choice_and_round_trip() {
    let mut seen = [false; 4];
    for period in [1, 72, 144, 288, 576] {
        let mut a = Series::new("metric");
        for i in 0..KEEP {
            let v = if period == 1 {
                0.
            } else {
                (i / period) as f64 + 0.125
            };
            a.put(1000 + i, v);
            if !matches!(i, 0 | 71 | 72 | 143 | 144 | 287 | 288 | 574 | 575) {
                continue;
            }
            #[cfg(reuse_choice)]
            a.choice.set(None);
            let packed = encode(&a);
            let mode = (packed[a.key.len() + 6] >> 6) as usize;
            seen[mode] = true;
            let mut minimum = usize::MAX;
            for width in [KEEP as usize, 72, 144, 288] {
                if cfg!(only_144) && width != 144 && width != KEEP as usize {
                    continue;
                }
                let mut reference = vec![];
                for chunk in a.chart.make_contiguous().chunks(width) {
                    write_values(&chunk.iter().copied().collect(), &mut reference);
                }
                minimum = minimum.min(reference.len());
            }
            assert_eq!(packed.len(), minimum + 7 + a.key.len());
            let mut record = vec![1, b'x'];
            record.extend(&packed);
            let (_, b) = decode_record(&record).unwrap();
            assert_eq!(b.chart, a.chart);
            assert_eq!(encode(&b), packed);
            for cut in 0..record.len() {
                assert!(decode_record(&record[..cut]).is_none());
            }
        }
    }
    assert!(seen[0] && seen[2]);
    if !cfg!(only_144) {
        assert!(seen[1] && seen[3]);
    }
}

#[cfg(reuse_choice)]
#[test]
fn periodic_reselection() {
    let mut a = Series::new("x");
    for slot in 0..KEEP {
        a.put(slot, 0.125);
    }
    encode(&a);
    assert_eq!(a.choice.get(), Some((KEEP - 1, 0)));
    for slot in KEEP..KEEP + 71 {
        a.put(slot, 1.125);
    }
    let before = encode(&a);
    assert_eq!(before[7] >> 6, 0);
    a.put(KEEP + 71, 1.125);
    let after = encode(&a);
    assert_ne!(after[7] >> 6, 0);
    assert!(after.len() < before.len());
    assert_eq!(a.choice.get(), Some((KEEP + 71, (after[7] >> 6) as usize)));
}

#[test]
fn changing_distribution_and_gaps() {
    let mut a = Series::new(BW);
    let mut raw = VecDeque::new();
    for i in 0..1700 {
        let slot = 2000 + i;
        let v = match i {
            144..=287 => continue,
            0..=575 => (i / 144) as f64 + 0.25,
            576..=1151 => 0.,
            _ => (i % 87) as f64 / 3.,
        };
        if i == 288 {
            raw.resize(288, None);
        }
        raw.push_back(Some(v));
        if raw.len() > KEEP as usize {
            raw.pop_front();
        }
        a.put(slot, v);
        if i % 29 == 0 || matches!(i, 575 | 1151) {
            let mut record = vec![1, b'x'];
            record.extend(encode(&a));
            let (_, restored) = decode_record(&record).unwrap();
            for (age, v) in raw.iter().rev().enumerate() {
                assert_eq!(restored.at(slot - age as i32), *v);
            }
            assert_eq!(a.recent(slot, WEEK), restored.recent(slot, WEEK));
            if i == 575 {
                assert_ne!(record[a.key.len() + 8] >> 6, 0);
            }
            if i == 1151 {
                assert_eq!(record[a.key.len() + 8] >> 6, 0);
            }
            a = restored;
        }
    }
}
