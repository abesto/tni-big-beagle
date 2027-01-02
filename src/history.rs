use super::*;
use alloc::collections::VecDeque;
pub mod binary;
pub const BINARY: bool = cfg!(native_history);
pub const KEEP: i32 = if BINARY { 576 } else { 288 };
pub const WEEK: i32 = KEEP * 7;
pub const LIMIT: usize = 8 * 1024 * 1024;
pub const BW: &str = "Bandwidth %";
pub const TR: &str = "Traversals / tick";
pub const RESIZE: &str = "Link resize";
pub const CAP: &str = "Capacity / tick";
pub const WASTE: &str = "Wasted / tick";
pub fn fleet(k: &str) -> bool {
    k == BW || k.ends_with("output %")
}
pub fn life(k: &str) -> i32 {
    if fleet(k) || k == RESIZE {
        WEEK
    } else {
        KEEP
    }
}
pub fn valid(k: &str) -> bool {
    !k.is_empty() && k.len() <= 180 && !k.bytes().any(|b| b < 32 || b == 127)
}
#[derive(Default)]
pub struct Series {
    pub key: String,
    pub last: i32,
    pub live: Option<f64>,
    pub seen: i32,
    #[cfg(block_history)]
    pub(crate) blocks: binary::blocks::Blocks,
    chart: VecDeque<f64>,
    flags: VecDeque<u8>,
    // The selected range and a resized link's shorter Full window can alternate.
    counts: [core::cell::Cell<(u16, u16, u16)>; 2],
    peaks: VecDeque<(i32, f64)>,
    #[cfg(reuse_choice)]
    pub(crate) choice: core::cell::Cell<Option<(i32, usize)>>,
    pub packed: Vec<u8>,
    // Live values can change without changing the recorded maximum.
    pub plot_cache: core::cell::RefCell<Option<alloc::boxed::Box<ui::PlotCache>>>,
}
fn advance<T: Copy>(v: &mut VecDeque<T>, gap: i32, n: i32, empty: T) {
    if gap >= n || gap < 0 {
        v.clear();
    } else if gap > 0 {
        let drop = (v.len() as i32 + gap - n).max(0) as usize;
        v.drain(..drop);
        v.resize(v.len() + gap as usize - 1, empty);
    }
}
impl Series {
    pub fn new(key: &str) -> Self {
        Self {
            key: key.into(),
            last: -1,
            seen: -100,
            ..Self::default()
        }
    }
    pub fn put(&mut self, slot: i32, v: f64) {
        if !v.is_finite() || slot < self.last {
            return;
        }
        self.live = Some(v);
        self.seen = slot;
        let gap = slot - self.last;
        if gap == 0
            && self
                .chart
                .back()
                .is_some_and(|x| *x == v || (self.key != CAP && *x > v))
        {
            return;
        }
        #[cfg(block_history)]
        self.blocks.advance(&mut self.chart, gap, v);
        #[cfg(not(block_history))]
        {
            if self.last >= 0 {
                advance(&mut self.chart, gap, KEEP, f64::NAN);
            }
            if gap == 0 {
                self.chart.pop_back();
            }
            self.chart.push_back(v);
        }
        if fleet(&self.key) {
            let mark = if v >= 100. { b'F' } else { b'o' };
            // Slide the two active windows before the oldest flag is evicted.
            if gap == 1 || (gap == 0 && self.flags.back() != Some(&mark)) {
                for cache in &mut self.counts {
                    let (len, full, seen) = cache.get_mut();
                    if *len == 0 {
                        continue;
                    }
                    let leaving = if gap == 0 {
                        self.flags[self.flags.len() - 1]
                    } else {
                        self.flags[self.flags.len() - *len as usize]
                    };
                    *full = *full - u16::from(leaving == b'F') + u16::from(mark == b'F');
                    *seen = *seen - u16::from(leaving != b'-') + 1;
                }
            } else if gap != 0 {
                self.counts = Default::default();
            }
            if self.last >= 0 {
                advance(&mut self.flags, gap, WEEK, b'-');
            }
            if gap == 0 {
                self.flags.pop_back();
            }
            self.flags.push_back(mark);
            while self.peaks.front().is_some_and(|p| p.0 <= slot - WEEK) {
                self.peaks.pop_front();
            }
            while self.peaks.back().is_some_and(|p| p.1 <= v) {
                self.peaks.pop_back();
            }
            self.peaks.push_back((slot, v));
        }
        self.last = slot;
        self.packed.clear();
        *self.plot_cache.get_mut() = None;
    }
    pub fn recent(&self, slot: i32, width: i32) -> (Option<f64>, usize, usize) {
        if width == 0 {
            return (None, 0, 0);
        }
        let n = (width - (slot - self.last)).max(0) as usize;
        let n = n.min(self.flags.len());
        let (full, seen) = self.count_flags(n);
        (
            self.peaks.iter().find(|p| p.0 > slot - width).map(|p| p.1),
            full,
            seen,
        )
    }
    fn count_flags(&self, n: usize) -> (usize, usize) {
        for entry in &self.counts {
            let (len, full, seen) = entry.get();
            if len as usize == n {
                return (full as usize, seen as usize);
            }
        }
        let (mut full, mut seen) = (0, 0);
        for &mark in self.flags.iter().rev().take(n) {
            full += usize::from(mark == b'F');
            seen += usize::from(mark != b'-');
        }
        self.counts[1].set(self.counts[0].replace((n as u16, full as u16, seen as u16)));
        (full, seen)
    }
    fn chart_len(&self) -> usize {
        #[cfg(block_history)]
        {
            self.blocks.len() + self.chart.len()
        }
        #[cfg(not(block_history))]
        {
            self.chart.len()
        }
    }
    pub fn at(&self, slot: i32) -> Option<f64> {
        let i = self.chart.len() as i32 - 1 - (self.last - slot);
        #[cfg(block_history)]
        if i < 0 {
            return self.blocks.back((-i) as usize);
        }
        self.chart
            .get(i as usize)
            .copied()
            .filter(|v| v.is_finite())
    }
    pub fn merge(&mut self, old: Series) {
        let mut merged = old;
        // If replay is very late the fleet window can extend beyond the chart.
        // Keep the original monotone queue entries for that older portion.
        let start = self.last - self.chart_len() as i32 + 1;
        let older = self.flags.len().saturating_sub(self.chart_len());
        let mut peaks = self.peaks.iter().peekable();
        for (i, &mark) in self.flags.iter().take(older).enumerate() {
            let slot = start - older as i32 + i as i32;
            // A missing peak was dominated by a later one. Only its Full flag
            // can still affect a query. Include the save's final, partial slot.
            let v = if peaks.peek().is_some_and(|p| p.0 == slot) {
                peaks.next().unwrap().1
            } else {
                match mark {
                    b'F' => 100.,
                    b'o' => 0.,
                    _ => continue,
                }
            };
            merged.put(slot, v);
        }
        for slot in start..=self.last {
            if let Some(v) = self.at(slot) {
                merged.put(slot, v);
            }
        }
        merged.live = self.live;
        merged.seen = self.seen;
        *self = merged;
    }
    // Lower bound for a flat snapshot, without names, offsets or lengths.
    #[cfg(test)]
    pub fn raw_bytes(&self) -> usize {
        self.chart_len() * 8 + self.flags.len() + self.peaks.len() * 12
    }
    // Stable across decoding, independent of Vec growth and allocator rounding.
    pub fn storage(&self) -> usize {
        self.chart_len() * 8
            + self.flags.len()
            + self.peaks.len() * 16
            + self.packed.len()
            + self.key.len()
            + core::mem::size_of::<Self>()
    }
    pub fn pack(&mut self) {
        if !self.packed.is_empty() || self.chart.is_empty() {
            return;
        }
        if BINARY {
            let buffer = core::mem::take(&mut self.packed);
            self.packed = binary::encode_into(self, buffer);
            return;
        }
        let mut out = format!("{}\t{}\t", self.key, self.last);
        let mut dict: Vec<f64> = vec![];
        let mut raw = String::new();
        let mut codes = String::new();
        let mut gaps = 0;
        for &v in &self.chart {
            if !v.is_finite() {
                gaps += 1;
                continue;
            }
            if gaps > 0 {
                for s in [&mut raw, &mut codes] {
                    if gaps < 4 {
                        for _ in 0..gaps {
                            s.push(' ');
                        }
                    } else {
                        s.push('}');
                        s.push((33 + gaps / 90) as u8 as char);
                        s.push((33 + gaps % 90) as u8 as char);
                    }
                }
                gaps = 0;
            }
            token(&mut raw, v);
            if dict.len() <= 90 {
                let i = dict.iter().position(|x| *x == v).unwrap_or_else(|| {
                    dict.push(v);
                    dict.len() - 1
                });
                codes.push((33 + i) as u8 as char);
            }
        }
        if dict.len() == 1 && self.chart.len() > 5 && codes.bytes().all(|b| b == 33) {
            write!(out, "C{}:", self.chart.len()).unwrap();
            token(&mut out, dict[0]);
        } else if dict.len() <= 90 && raw.len() > codes.len() + dict.len() + 1 {
            let mut table = String::new();
            for v in &dict {
                token(&mut table, *v);
            }
            if table.len() + codes.len() + 1 < raw.len() {
                out.push('D');
                out.push((32 + dict.len()) as u8 as char);
                out += &table;
                out += &codes;
            } else {
                out.push('R');
                out += &raw;
            }
        } else {
            out.push('R');
            out += &raw;
        }
        out.push('\t');
        if !self.flags.is_empty() {
            let n = self.flags.len();
            let tail = (n - 1) % 4 + 1;
            write!(out, "{n}:{tail}").unwrap();
            for &b in self.flags.iter().skip(n - tail) {
                out.push(b as char);
            }
            let mut code = 0u8;
            for (i, b) in self.flags.iter().take(n - tail).enumerate() {
                code = 3 * code
                    + match b {
                        b'F' => 2,
                        b'o' => 1,
                        _ => 0,
                    };
                if i % 4 == 3 {
                    out.push((45 + code) as char);
                    code = 0;
                }
            }
            for &(s, v) in &self.peaks {
                write!(out, ",{}:{}", self.last - s, decimal(v)).unwrap();
            }
        }
        out.push('\n');
        self.packed = out.into_bytes();
    }
}
fn decimal(v: f64) -> String {
    let s = v.to_string();
    if s.len() <= 25 {
        s
    } else {
        format!("{v:.16e}")
    }
}
// Lua v3 accepts ratios. A continued fraction finds a compact candidate.
// Only use it when the Lua decoder reproduces the exact f64.
fn ratio_token(v: f64) -> Option<String> {
    if !(0.0..1e8).contains(&v) || v == v as u32 as f64 {
        return None;
    }
    let (mut a, mut b, mut c, mut d) = (0u64, 1u64, 1u64, 0u64);
    let mut x = v / 100.;
    for _ in 0..32 {
        let q = x as u64;
        if q >= 1_000_000 {
            break;
        }
        (a, b, c, d) = (b, a + q * b, d, c + q * d);
        if b >= 1_000_000 || d >= 1_000_000 {
            break;
        }
        if 100. * b as f64 / d as f64 == v {
            return Some(format!("{b}/{d}"));
        }
        x = 1. / (x - q as f64);
    }
    None
}
fn token(s: &mut String, v: f64) {
    if v == 100. {
        s.push('|')
    } else if v >= 0. && v <= 90. && v == v as u8 as f64 {
        s.push((33 + v as u8) as char)
    } else {
        s.push('~');
        let dec = decimal(v);
        let ratio = ratio_token(v);
        s.push_str(
            ratio
                .as_deref()
                .filter(|r| r.len() < dec.len())
                .unwrap_or(&dec),
        );
        s.push(';')
    }
}
fn number(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}
fn read_token(b: &mut &[u8]) -> Option<f64> {
    let (&c, next) = b.split_first()?;
    *b = next;
    match c {
        32 => Some(f64::NAN),
        33..=123 => Some((c - 33) as f64),
        124 => Some(100.),
        126 => {
            let n = b.iter().take(26).position(|&c| c == 59)?;
            let s = core::str::from_utf8(&b[..n]).ok()?;
            *b = &b[n + 1..];
            if let Some((a, d)) = s.split_once('/') {
                let d = number(d)?;
                if d <= 0. {
                    return None;
                }
                let v = 100. * number(a)? / d;
                v.is_finite().then_some(v)
            } else {
                number(s)
            }
        }
        _ => None,
    }
}
fn expand(text: &str, version: u8) -> Option<VecDeque<f64>> {
    let mut q = VecDeque::new();
    let mut b = text.as_bytes();
    let mut table = vec![f64::NAN];
    if version == 1 {
        for t in text.split(',') {
            if q.len() == 48 {
                return None;
            }
            q.push_back(if t.is_empty() { f64::NAN } else { number(t)? });
        }
        b = &[];
    } else if version == 3 {
        let (&mode, rest) = b.split_first()?;
        b = rest;
        match mode {
            b'C' => {
                let (len, s) = text[1..].split_once(':')?;
                let n = len.parse::<usize>().ok()?;
                if !(1..=KEEP as usize).contains(&n) {
                    return None;
                }
                b = s.as_bytes();
                q.resize(n, read_token(&mut b)?);
                if !b.is_empty() {
                    return None;
                }
            }
            b'D' => {
                let (&c, rest) = b.split_first()?;
                b = rest;
                if !(33..=122).contains(&c) {
                    return None;
                }
                for _ in 32..c {
                    table.push(read_token(&mut b)?);
                }
            }
            b'R' => {}
            _ => return None,
        }
    }
    while !b.is_empty() {
        if q.len() >= KEEP as usize {
            return None;
        }
        if b[0] == 125 && version == 3 {
            let n = (*b.get(1)? as i32 - 33) * 90 + *b.get(2)? as i32 - 33;
            if n < 4 || n + q.len() as i32 > KEEP {
                return None;
            }
            q.resize(q.len() + n as usize, f64::NAN);
            b = &b[3..];
        } else if table.len() > 1 {
            q.push_back(*table.get(b[0].checked_sub(32)? as usize)?);
            b = &b[1..];
        } else {
            q.push_back(read_token(&mut b)?);
        }
    }
    if !q.back()?.is_finite() {
        return None;
    }
    Some(q)
}
pub fn decode(line: &str, ver: u8, now: i32) -> Option<(&str, Series)> {
    if line.len() > 77000 {
        return None;
    }
    let mut parts = line.split('\t');
    let id = parts.next()?;
    let key = parts.next()?;
    let last = parts.next()?.parse::<i32>().ok()?;
    if !valid(id) || !valid(key) || last < 0 || last > now || last <= now - life(key) {
        return None;
    }
    let mut a = Series::new(key);
    let q = expand(parts.next()?, ver)?;
    if ver == 1 {
        let start = last - q.len() as i32 + 1;
        for (i, v) in q.into_iter().enumerate() {
            a.put(start + i as i32, v);
        }
    } else {
        a.chart = q;
        #[cfg(block_history)]
        a.blocks.seal(&mut a.chart);
        a.last = last;
        let flags = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        if fleet(key) {
            let mut f = flags.split(',');
            let marks = f.next()?;
            if ver == 2 {
                a.flags.extend(marks.bytes());
            } else {
                let (len, body) = marks.split_once(':')?;
                let n = len.parse::<usize>().ok()?;
                let size = body.as_bytes().first()?.checked_sub(48)? as usize;
                if !(1..=4).contains(&size)
                    || n < size
                    || n > WEEK as usize
                    || body.len() != 1 + size + (n - size).div_ceil(4)
                {
                    return None;
                }
                for &c in &body.as_bytes()[size + 1..] {
                    if !(45..=125).contains(&c) {
                        return None;
                    }
                    for d in [27, 9, 3, 1] {
                        a.flags.push_back(b"-oF"[((c - 45) / d % 3) as usize]);
                    }
                }
                a.flags.extend(&body.as_bytes()[1..=size]);
                a.flags.drain(..a.flags.len() - n);
            }
            if a.flags.len() > WEEK as usize || !a.flags.iter().all(|b| b"-oF".contains(b)) {
                return None;
            }
            let (mut prev, mut max) = (a.flags.len(), f64::INFINITY);
            for p in f {
                let (age, v) = p.split_once(':')?;
                let age = age.parse::<usize>().ok()?;
                let v = number(v)?;
                if age >= prev
                    || v >= max
                    || a.flags[a.flags.len() - 1 - age] != if v >= 100. { b'F' } else { b'o' }
                {
                    return None;
                }
                prev = age;
                max = v;
                a.peaks.push_back((last - age as i32, v));
            }
            if prev != 0 || a.peaks.is_empty() {
                return None;
            }
        } else if !flags.is_empty() {
            return None;
        }
    }
    a.chart.shrink_to_fit();
    a.flags.shrink_to_fit();
    a.live = None;
    a.seen = -100;
    if ver == 3 && !BINARY {
        a.packed = format!("{}\n", line.split_once('\t')?.1).into_bytes();
    }
    Some((id, a))
}

#[test]
fn rolling_counts_match_history_after_eviction_and_gaps() {
    let mut s = Series::new(BW);
    for slot in (0..WEEK + 40).chain([WEEK + 43, WEEK * 3]) {
        for value in [30., if slot % 3 == 0 { 110. } else { 60. }] {
            s.put(slot, value);
            for width in [288, WEEK] {
                let (_, full, seen) = s.recent(slot, width);
                let mut expected = (0, 0);
                for &flag in s.flags.iter().rev().take(width as usize) {
                    expected.0 += usize::from(flag == b'F');
                    expected.1 += usize::from(flag != b'-');
                }
                assert_eq!((full, seen), expected, "slot {slot}, width {width}");
            }
        }
    }
}
