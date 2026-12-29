//! Shared synthetic tower and transport for native and RV64 save tests.
use super::*;
#[path = "history_bench/world.rs"]
mod fixture;
pub(crate) use fixture::world;
#[cfg(encode_trial)]
pub(crate) fn repeat_peak(a: &mut App, cycle: usize) {
    for t in a.targets.values_mut() {
        for s in &mut t.series {
            s.put(s.last, 200. + cycle as f64);
        }
    }
}
#[cfg(budget_probe)]
#[path = "../tests/trial_guest.rs"]
mod guest;
extern "C" {
    fn encode64(p: *const u8, n: usize, out: *mut u8);
    fn decode64(p: *const u8, n: usize, out: *mut u8) -> usize;
}
fn append(out: &mut Vec<u8>, raw: &[u8]) {
    let start = out.len();
    out.resize(start + (raw.len() * 4 + 2) / 3, 0);
    // Exactly ceil(4n/3) bytes without padding.
    unsafe { encode64(raw.as_ptr(), raw.len(), out[start..].as_mut_ptr()) }
}
fn plain(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    append(&mut out, raw);
    out
}
pub(crate) fn decode_wire(wire: &[u8]) -> Vec<u8> {
    let mut out = vec![0; wire.len() * 3 / 4];
    assert_eq!(
        unsafe { decode64(wire.as_ptr(), wire.len(), out.as_mut_ptr()) },
        out.len()
    );
    out
}

#[cfg(wire_cache)]
#[derive(Default)]
pub(crate) struct Wire {
    out: Vec<u8>,
    cursor: usize,
    reused: usize,
}
#[cfg(wire_cache)]
impl Wire {
    pub(crate) fn reset(&mut self, n: usize) {
        *self = Self {
            out: Vec::with_capacity((4 * n + 2) / 3),
            ..Default::default()
        };
    }
    pub(crate) fn record(&mut self, raw: &[u8], a: &mut Series) {
        // Key length + key, last slot, chart length, width, first block length.
        let first = raw.len() - a.packed.len() + 1 + a.key.len() + 4 + 2 + 2 + 2;
        a.blocks.transport(first, |offset, bytes, bank| {
            // Interior triples are independent of adjacent records. A changing
            // prefix selects one of three lazy caches. Never cache edge bits.
            let skip = (3 - offset % 3) % 3;
            let len = bytes.len().saturating_sub(skip) / 3 * 3;
            if len < 24 {
                return;
            }
            let start = offset + skip;
            let cached = &mut bank[skip];
            if cached.is_empty() {
                append(cached, &bytes[skip..skip + len]);
            } else {
                self.reused += len;
            }
            append(&mut self.out, &raw[self.cursor..start]);
            self.out.extend_from_slice(cached);
            self.cursor = start + len;
        });
    }
    fn finish(&mut self, raw: &[u8]) -> Vec<u8> {
        append(&mut self.out, &raw[self.cursor..]);
        core::mem::take(&mut self.out)
    }
}
pub(crate) fn save(a: &mut App) -> (Vec<u8>, Vec<u8>) {
    let raw = a.encode();
    assert!(!a.truncated);
    #[cfg(wire_cache)]
    let wire = a.wire.finish(&raw);
    #[cfg(not(wire_cache))]
    let wire = plain(&raw);
    (raw, wire)
}
pub(crate) fn verify(raw: &[u8], wire: &[u8]) {
    assert_eq!(wire.len(), (raw.len() * 4 + 2) / 3);
    assert!(wire == plain(raw), "cache changed Base64");
    assert!(decode_wire(wire) == raw);
}
pub(crate) fn extra(a: &App) -> (usize, usize) {
    #[cfg(wire_cache)]
    return (
        a.wire.reused,
        a.targets
            .values()
            .flat_map(|t| &t.series)
            .map(|s| s.blocks.cached_bytes())
            .sum(),
    );
    #[cfg(not(wire_cache))]
    {
        let _ = a;
        (0, 0)
    }
}
pub(crate) fn prepare(a: &mut App) {
    #[cfg(eager_trial)]
    if !a.paused && a.payload.is_empty() && a.late.is_empty() {
        // Two two-record passes, including callbacks where collection ran.
        a.defer_pack = false;
        a.flush_dirty();
    }
    a.flush_dirty();
}
pub(crate) fn dirty(a: &App) -> usize {
    a.targets
        .values()
        .flat_map(|t| &t.series)
        .filter(|s| s.packed.is_empty())
        .count()
}
fn value(slot: i32, uid: i32, j: i32) -> f64 {
    let x = (slot * 37 + uid * 11 + j * 13) % 127;
    if j == 0 {
        x as f64 / 1.125
    } else if j % 3 == 0 {
        42.
    } else {
        x as f64
    }
}
pub(crate) fn tower() -> (Vec<String>, App) {
    let ids: Vec<_> = (1..=133)
        .map(|i| format!("D{}:node{i}R5", 4 + i.to_string().len()))
        .collect();
    let mut a = world(&ids, 4755);
    for t in a.targets.values_mut() {
        for j in 0..25 {
            let key = match j {
                0 => BW.into(),
                1 => TR.into(),
                2 => CAP.into(),
                3 => WASTE.into(),
                4 => "USE dns".into(),
                5 => "port1 tx / min".into(),
                6 => "port1 rx / min".into(),
                7 => "port2 tx / min".into(),
                _ => format!("counter {j}"),
            };
            let mut s = Series::new(&key);
            let len = if j == 0 { WEEK } else { KEEP };
            for age in (0..len).rev() {
                let slot = a.slot - age;
                s.put(slot, value(slot, t.id as i32, j));
            }
            t.series.push(s);
        }
    }
    (ids, a)
}
pub(crate) fn update(a: &mut App, cycle: usize, frames: usize) {
    for _ in 0..18 {
        a.slot += 1;
        for frame in 0..frames {
            for index in (frame * 133 / frames)..((frame + 1) * 133 / frames) {
                let t = a.targets.get_mut(&a.order[index]).unwrap();
                for (j, s) in t.series.iter_mut().enumerate() {
                    if j == 0 || (j + t.id as usize + cycle) % 6 != 0 {
                        s.put(a.slot, value(a.slot, t.id as i32, j as i32));
                    }
                }
            }
            // Controlled busy trace: all callbacks reserved for collection.
            // Only the eager variant is allowed to prepare records here.
            prepare(a);
        }
    }
}
