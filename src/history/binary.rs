//! BBH4, BBH5 and BBH6. All lengths and floating point values are little endian.
//! Each record has an outer u16 byte count, then one-byte-length-prefixed
//! identity and metric names. Chart gaps live in a presence bitmap.
//! Integer columns and palette indices are bit packed least significant bit first.
use super::*;
#[cfg(clip_trial)]
#[cfg(not(all(save_trials, block_history, small_blocks, any(test, budget_probe))))]
compile_error!("BBH6 experiments require the offline 72-slot harness");
#[cfg(block_history)]
pub(super) mod blocks;
#[cfg(any(fleet_packing, constant_blocks))]
mod fast;
#[cfg(block_history)]
pub const MAGIC: &[u8] = b"BBH6";
#[cfg(adaptive_history)]
pub(super) mod adaptive;
#[cfg(adaptive_history)]
pub const MAGIC: &[u8] = b"BBH5";
#[cfg(not(any(block_history, adaptive_history)))]
pub const MAGIC: &[u8] = b"BBH4";
pub const VERSION: u8 = MAGIC[3] - b'0';
fn bits(max: usize) -> usize {
    (usize::BITS - max.leading_zeros()) as usize
}

fn pack(out: &mut Vec<u8>, values: impl Iterator<Item = usize>, width: usize) {
    if width == 0 {
        return;
    }
    let (mut buf, mut n) = (0usize, 0);
    for v in values {
        buf |= v << n;
        n += width;
        while n >= 8 {
            out.push(buf as u8);
            buf >>= 8;
            n -= 8;
        }
    }
    if n != 0 {
        out.push(buf as u8)
    }
}

#[cfg(test)]
pub fn encode(a: &Series) -> Vec<u8> {
    encode_into(a, Vec::new())
}
pub(super) fn encode_into(a: &Series, mut out: Vec<u8>) -> Vec<u8> {
    out.clear();
    out.push(a.key.len() as u8);
    out.extend(a.key.as_bytes());
    out.extend(a.last.to_le_bytes());
    #[cfg(adaptive_history)]
    adaptive::write(a, &mut out);
    #[cfg(not(adaptive_history))]
    out.extend((a.chart_len() as u16).to_le_bytes());
    #[cfg(block_history)]
    a.blocks.write(&a.chart, &mut out);
    #[cfg(not(any(block_history, adaptive_history)))]
    write_values(&a.chart, &mut out);
    write_fleet(a, &mut out);
    out
}

// Compute the equivalent BBH4 size outside the timed save path.
#[cfg(all(test, history_bench))]
pub(crate) fn whole_size(a: &Series) -> usize {
    let values = (0..a.chart_len() as i32)
        .rev()
        .map(|age| a.at(a.last - age).unwrap_or(f64::NAN))
        .collect();
    let mut out = Vec::new();
    write_values(&values, &mut out);
    write_fleet(a, &mut out);
    1 + a.key.len() + 4 + 2 + out.len()
}

fn write_values(chart: &VecDeque<f64>, out: &mut Vec<u8>) {
    write_iter(chart.iter().copied(), out)
}

fn write_iter(chart: impl ExactSizeIterator<Item = f64> + Clone, out: &mut Vec<u8>) {
    #[cfg(constant_blocks)]
    if fast::constant(chart.clone(), out) {
        return;
    }
    let values = chart.clone().filter(|x| x.is_finite());
    let mut count = 0;
    let mut max = 0u16;
    let mut integers = true;
    for x in values.clone() {
        count += 1;
        if integers && x.to_bits() != 0 {
            let n = x as u16;
            max = max.max(n);
            integers = (n as f64).to_bits() == x.to_bits();
        }
    }
    let gaps = count != chart.len();
    let width = if integers { bits(max as usize) } else { 64 };
    // Preserve first-occurrence order. The table is at most half full.
    let mut palette = [0u64; 64];
    let mut indices = [0u8; KEEP as usize];
    let mut size = 0;
    let mut indexed = width > 1;
    if indexed {
        let mut table = [0u8; 128];
        for (i, x) in values.clone().enumerate() {
            let key = x.to_bits();
            let mut h = ((key ^ (key >> 32)).wrapping_mul(0x9e3779b97f4a7c15) >> 57) as usize;
            while table[h] != 0 && palette[table[h] as usize - 1] != key {
                h = (h + 1) & 127;
            }
            if table[h] == 0 {
                // Each additional entry can only increase the encoded size.
                if size == 64 || 8 + 64 * (size + 1) + bits(size) * count >= width * count {
                    indexed = false;
                    break;
                }
                palette[size] = key;
                size += 1;
                table[h] = size as u8;
            }
            indices[i] = table[h] - 1;
        }
    }
    out.push((if indexed { 65 } else { width as u8 }) | if gaps { 128 } else { 0 });
    if gaps {
        pack(out, chart.map(|x| x.is_finite() as usize), 1)
    }
    if indexed {
        out.push(size as u8);
        for x in &palette[..size] {
            out.extend(x.to_le_bytes())
        }
        pack(
            out,
            indices[..count].iter().map(|&i| i as usize),
            bits(size - 1),
        );
    } else if integers {
        pack(out, values.map(|x| x as usize), width)
    } else {
        for x in values {
            out.extend(x.to_le_bytes())
        }
    }
}
fn write_fleet(a: &Series, out: &mut Vec<u8>) {
    if fleet(&a.key) {
        out.extend((a.flags.len() as u16).to_le_bytes());
        #[cfg(fleet_packing)]
        fast::flags(&a.flags, out);
        #[cfg(not(fleet_packing))]
        {
            let mut byte = 0;
            for (i, b) in a.flags.iter().enumerate() {
                byte = byte * 3
                    + match b {
                        b'F' => 2,
                        b'o' => 1,
                        _ => 0,
                    };
                if i % 5 == 4 || i + 1 == a.flags.len() {
                    out.push(byte);
                    byte = 0;
                }
            }
        }
        out.extend((a.peaks.len() as u16).to_le_bytes());
        for &(slot, v) in &a.peaks {
            out.extend(((a.last - slot) as u16).to_le_bytes());
            out.extend(v.to_le_bytes());
        }
    }
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (v, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(v)
    }
    fn byte(&mut self) -> Option<usize> {
        Some(self.take(1)?[0] as usize)
    }
    fn size(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as usize)
    }
    fn name(&mut self) -> Option<&'a str> {
        let n = self.byte()?;
        core::str::from_utf8(self.take(n)?)
            .ok()
            .filter(|v| valid(v))
    }
    fn value(&mut self) -> Option<f64> {
        let x = f64::from_le_bytes(self.take(8)?.try_into().ok()?);
        x.is_finite().then_some(x)
    }
}

#[cfg(test)]
pub fn decode_record(bytes: &[u8]) -> Option<(&str, Series)> {
    decode_saved(bytes, VERSION)
}

pub fn decode_saved(bytes: &[u8], version: u8) -> Option<(&str, Series)> {
    let mut r = Reader(bytes);
    let id = r.name()?;
    let key = r.name()?;
    let mut a = Series::new(key);
    a.last = i32::from_le_bytes(r.take(4)?.try_into().ok()?);
    let n = r.size()?;
    let (n, mode) = if version == 5 {
        (n & 0x3fff, n >> 14)
    } else {
        (n, 0)
    };
    if a.last < 0 || !(1..=KEEP as usize).contains(&n) {
        return None;
    }
    match version {
        #[cfg(block_history)]
        6 => a.blocks.read(&mut r, n, &mut a.chart)?,
        4 | 5 => {
            if mode == 0 {
                read_values(&mut r, n, &mut a.chart)?;
            } else {
                // BBH5 used consecutive chunks without a clipped leading block.
                let width = 72 << (mode - 1);
                if n <= width {
                    return None;
                }
                for first in (0..n).step_by(width) {
                    read_values(&mut r, width.min(n - first), &mut a.chart)?;
                }
            }
            #[cfg(block_history)]
            a.blocks.seal(&mut a.chart);
        }
        _ => return None,
    }
    if !a.chart.back()?.is_finite() {
        return None;
    }
    read_fleet(&mut r, key, &mut a)?;
    if !r.0.is_empty() {
        return None;
    }
    // Only reuse bytes that are already valid in the writer's format.
    if version == VERSION || (!cfg!(block_history) && mode == 0) {
        a.packed = bytes[1 + id.len()..].to_vec();
    }
    Some((id, a))
}

fn read_values(r: &mut Reader, n: usize, chart: &mut VecDeque<f64>) -> Option<()> {
    chart.reserve_exact(n);
    decode_values(r, n, |v| chart.push_back(v))
}

// Stream the bitmap and indices directly into the destination. No heap scratch
// space is needed even for palettes or legacy whole-series records.
fn decode_values(r: &mut Reader, n: usize, mut emit: impl FnMut(f64)) -> Option<()> {
    let tag = r.byte()?;
    let mask = if tag & 128 != 0 {
        Some(r.take(n.div_ceil(8))?)
    } else {
        None
    };
    let mut palette = [0.; 64];
    let mut size = 0;
    let width = match tag & 127 {
        w @ 0..=16 | w @ 64 => w,
        65 => {
            size = r.byte()?;
            if !(1..=64).contains(&size) {
                return None;
            }
            for x in &mut palette[..size] {
                *x = r.value()?;
            }
            bits(size - 1)
        }
        _ => return None,
    };
    let (mut buf, mut available) = (0usize, 0usize);
    for i in 0..n {
        if mask.is_some_and(|m| m[i / 8] & (1 << (i % 8)) == 0) {
            emit(f64::NAN);
        } else if width == 64 {
            emit(r.value()?);
        } else {
            while available < width {
                buf |= r.byte()? << available;
                available += 8;
            }
            let value = buf & ((1 << width) - 1);
            buf >>= width;
            available -= width;
            emit(if size == 0 {
                value as f64
            } else {
                *palette[..size].get(value)?
            });
        }
    }
    Some(())
}

fn read_fleet(r: &mut Reader, key: &str, a: &mut Series) -> Option<()> {
    if fleet(key) {
        let n = r.size()?;
        if !(1..=WEEK as usize).contains(&n) {
            return None;
        }
        a.flags.reserve_exact(n);
        for at in (0..n).step_by(5) {
            let mut code = r.byte()?;
            let len = 5.min(n - at);
            let mut group = [0; 5];
            for b in group[..len].iter_mut().rev() {
                *b = b"-oF"[code % 3];
                code /= 3;
            }
            if code != 0 {
                return None;
            }
            a.flags.extend(&group[..len]);
        }
        let peaks = r.size()?;
        if peaks == 0 || peaks > n {
            return None;
        }
        let (mut prev, mut max) = (n, f64::INFINITY);
        for _ in 0..peaks {
            let age = r.size()?;
            let v = r.value()?;
            if age >= prev
                || v >= max
                || a.flags[n - 1 - age] != if v >= 100. { b'F' } else { b'o' }
            {
                return None;
            }
            a.peaks.push_back((a.last - age as i32, v));
            prev = age;
            max = v;
        }
        if prev != 0 {
            return None;
        }
    }
    Some(())
}
