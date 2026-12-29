//! Byte-compatible BBH6 fast paths. Each can be isolated in the offline harness.
use super::*;

#[cfg(fleet_packing)]
pub(super) fn flags(flags: &VecDeque<u8>, out: &mut Vec<u8>) {
    const MAP: [u8; 256] = {
        let mut m = [0; 256];
        m[b'F' as usize] = 2;
        m[b'o' as usize] = 1;
        m
    };
    let (x, y) = flags.as_slices();
    let mut raw = [0u8; WEEK as usize];
    raw[..x.len()].copy_from_slice(x);
    raw[x.len()..flags.len()].copy_from_slice(y);
    let mut chunks = raw[..flags.len()].chunks_exact(5);
    out.extend(chunks.by_ref().map(|q| {
        MAP[q[0] as usize] * 81
            + MAP[q[1] as usize] * 27
            + MAP[q[2] as usize] * 9
            + MAP[q[3] as usize] * 3
            + MAP[q[4] as usize]
    }));
    if !chunks.remainder().is_empty() {
        out.push(
            chunks
                .remainder()
                .iter()
                .fold(0, |a, &v| a * 3 + MAP[v as usize]),
        );
    }
}

#[cfg(constant_blocks)]
pub(super) fn constant(mut chart: impl ExactSizeIterator<Item = f64>, out: &mut Vec<u8>) -> bool {
    let n = chart.len();
    let Some(x) = chart.next() else { return false };
    if !x.is_finite() || !chart.all(|v| v.to_bits() == x.to_bits()) {
        return false;
    }
    // Match BBH6's strict palette break-even rule, including -0.0.
    let int = x as u16;
    let width = if (int as f64).to_bits() == x.to_bits() {
        bits(int as usize)
    } else {
        64
    };
    if width == 0 {
        out.push(0);
    } else if width > 1 && n * width > 72 {
        out.extend([65, 1]);
        out.extend(x.to_le_bytes());
    } else if width == 64 {
        out.push(64);
        out.extend(x.to_le_bytes());
    } else {
        out.push(width as u8);
        pack(out, core::iter::repeat_n(int as usize, n), width);
    }
    true
}

#[cfg(all(test, fleet_packing))]
#[test]
fn wrapped_fleet_flags_match_scalar_writer() {
    let mut ring = VecDeque::with_capacity(WEEK as usize);
    for i in 0..WEEK + 37 {
        if ring.len() == WEEK as usize {
            ring.pop_front();
        }
        ring.push_back(b"-FoFo-o"[i as usize % 7]);
        if i > 16 && i < WEEK - 5 {
            continue;
        }
        let mut bytes = Vec::new();
        flags(&ring, &mut bytes);
        let mut expected = Vec::new();
        for (j, flag) in ring.iter().enumerate() {
            if j % 5 == 0 {
                expected.push(0u8);
            }
            let b = expected.last_mut().unwrap();
            *b = *b * 3
                + match flag {
                    b'F' => 2,
                    b'o' => 1,
                    _ => 0,
                };
        }
        assert_eq!(bytes, expected);
    }
}

#[cfg(all(test, constant_blocks))]
#[test]
fn constant_threshold_and_fallback() {
    for (x, n, tag) in [
        (0., 72, 0),
        (-0., 1, 64),
        (-0., 2, 65),
        (1., 72, 1),
        (3., 36, 2),
        (3., 37, 65),
    ] {
        let mut bytes = Vec::new();
        assert!(constant(core::iter::repeat_n(x, n), &mut bytes));
        assert_eq!(bytes[0], tag);
        let mut chart = VecDeque::new();
        read_values(&mut Reader(&bytes), n, &mut chart).unwrap();
        assert_eq!(chart.len(), n);
        assert!(chart.iter().all(|v| v.to_bits() == x.to_bits()));
    }
    for values in [[0., -0.], [2., 1.], [1., f64::NAN], [f64::NAN; 2]] {
        let mut bytes = vec![42];
        assert!(!constant(values.into_iter(), &mut bytes));
        assert_eq!(bytes, [42]);
    }
}
