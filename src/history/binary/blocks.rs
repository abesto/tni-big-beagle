//! BBH6. Complete chart blocks use BBH4's lossless value codec.
//! The final block stays editable. A rotating window can clip the oldest block.
use super::*;
use core::cell::RefCell;

#[cfg(not(native_history))]
compile_error!("block history requires native history");
#[cfg(all(
    not(any(test, budget_probe)),
    any(
        not(small_blocks),
        wire_cache,
        adaptive_history,
        not(fleet_packing),
        not(constant_blocks)
    )
))]
compile_error!(
    "the BBH6 game build requires 72-slot blocks with fleet packing and constant blocks"
);

pub(crate) const WIDTH: usize = if cfg!(small_blocks) {
    72
} else if cfg!(large_blocks) {
    288
} else {
    144
};

#[derive(Default)]
struct Block {
    n: usize,
    bytes: Vec<u8>,
    #[cfg(wire_cache)]
    encoded: [Vec<u8>; 3],
}
impl Block {
    // Only validated immutable block bytes enter the sealed queue.
    fn open(&self, dst: &mut [f64; WIDTH]) {
        let mut it = dst.iter_mut();
        decode_values(&mut Reader(&self.bytes), self.n, |v| {
            *it.next().unwrap() = v
        })
        .unwrap();
    }
}

#[derive(Default)]
pub(crate) struct Blocks {
    sealed: VecDeque<Block>,
    count: usize,
    skip: usize,
    #[cfg(clip_trial)]
    clipped: RefCell<Vec<u8>>,
    #[cfg(wire_cache)]
    clipped_bytes: core::cell::Cell<usize>,
    // Sequential chart reads need at most one decoded block at a time.
    cache: RefCell<Option<(usize, alloc::boxed::Box<[f64; WIDTH]>)>>,
}
impl Blocks {
    #[cfg(all(test, clip_trial))]
    pub(crate) fn clip_capacity(&self) -> usize {
        self.clipped.borrow().capacity()
    }

    pub(crate) fn len(&self) -> usize {
        self.count - self.skip
    }

    pub(crate) fn seal(&mut self, tail: &mut VecDeque<f64>) {
        while tail.len() > WIDTH {
            let chunk = tail.iter().take(WIDTH).copied();
            let mut bytes = Vec::new();
            write_iter(chunk, &mut bytes);
            tail.drain(..WIDTH);
            self.sealed.push_back(Block {
                n: WIDTH,
                bytes,
                ..Default::default()
            });
            self.count += WIDTH;
        }
        #[cfg(clip_trial)]
        let previous = self.skip;
        self.skip = (self.count + tail.len()).saturating_sub(KEEP as usize);
        // Check before popping. A rotation can produce the same final skip
        // with a different front block. Sealed block contents never change.
        #[cfg(clip_trial)]
        if self.skip != previous {
            self.clipped.get_mut().clear();
        }
        while self.sealed.front().is_some_and(|b| b.n <= self.skip) {
            let n = self.sealed.pop_front().unwrap().n;
            self.skip -= n;
            self.count -= n;
            if let Some((index, _)) = self.cache.get_mut() {
                *index = usize::MAX;
            }
        }
    }

    pub(crate) fn advance(&mut self, tail: &mut VecDeque<f64>, gap: i32, value: f64) {
        if gap >= KEEP {
            *self = Self::default();
            tail.clear();
        } else if gap == 0 {
            tail.pop_back();
        } else if !tail.is_empty() && gap > 1 {
            tail.resize(tail.len() + gap as usize - 1, f64::NAN);
        }
        tail.push_back(value);
        self.seal(tail);
    }

    pub(crate) fn back(&self, distance: usize) -> Option<f64> {
        let index = self.len().checked_sub(distance)? + self.skip;
        let first = self.sealed.front()?.n;
        let (block, offset) = if index < first {
            (0, index)
        } else {
            (1 + (index - first) / WIDTH, (index - first) % WIDTH)
        };
        let mut cache = self.cache.borrow_mut();
        let (index, values) =
            cache.get_or_insert_with(|| (usize::MAX, alloc::boxed::Box::new([0.; WIDTH])));
        if *index != block {
            self.sealed[block].open(values);
            *index = block;
        }
        let v = values[offset];
        v.is_finite().then_some(v)
    }

    pub(super) fn write(&self, tail: &VecDeque<f64>, out: &mut Vec<u8>) {
        // First length and width describe all boundaries. Never save expired data.
        let first = self.sealed.front().map_or(tail.len(), |b| b.n - self.skip);
        out.extend((WIDTH as u16).to_le_bytes());
        out.extend((first as u16).to_le_bytes());
        for (i, block) in self.sealed.iter().enumerate() {
            if i == 0 && self.skip != 0 {
                #[cfg(clip_trial)]
                {
                    let mut bytes = self.clipped.borrow_mut();
                    if bytes.is_empty() {
                        let mut clipped = [0.; WIDTH];
                        block.open(&mut clipped);
                        write_iter(clipped[self.skip..block.n].iter().copied(), &mut bytes);
                    }
                    out.extend_from_slice(&bytes);
                    continue;
                }
                #[cfg(not(clip_trial))]
                {
                    let mut clipped = [0.; WIDTH];
                    block.open(&mut clipped);
                    #[cfg(wire_cache)]
                    let start = out.len();
                    write_iter(clipped[self.skip..block.n].iter().copied(), out);
                    #[cfg(wire_cache)]
                    self.clipped_bytes.set(out.len() - start);
                }
            } else {
                out.extend_from_slice(&block.bytes);
            }
        }
        write_values(tail, out);
    }

    pub(super) fn read(
        &mut self,
        r: &mut Reader,
        mut left: usize,
        tail: &mut VecDeque<f64>,
    ) -> Option<()> {
        if r.size()? != WIDTH {
            return None;
        }
        let mut n = r.size()?;
        if !(1..=WIDTH.min(left)).contains(&n) {
            return None;
        }
        while left > n {
            let before = r.0;
            decode_values(r, n, |_| {})?;
            self.sealed.push_back(Block {
                n,
                bytes: before[..before.len() - r.0.len()].to_vec(),
                ..Default::default()
            });
            self.count += n;
            left -= n;
            n = left.min(WIDTH);
        }
        read_values(r, left, tail)
    }
}

#[cfg(wire_cache)]
impl Blocks {
    pub(crate) fn transport(
        &mut self,
        mut offset: usize,
        mut emit: impl FnMut(usize, &[u8], &mut [Vec<u8>; 3]),
    ) {
        for (i, block) in self.sealed.iter_mut().enumerate() {
            if i == 0 && self.skip > 0 {
                offset += self.clipped_bytes.get();
                continue;
            }
            emit(offset, &block.bytes, &mut block.encoded);
            offset += block.bytes.len();
        }
    }
    pub(crate) fn cached_bytes(&self) -> usize {
        self.sealed
            .iter()
            .flat_map(|b| &b.encoded)
            .map(Vec::capacity)
            .sum()
    }
}

#[test]
fn rolling_blocks_match_raw_window() {
    let mut a = Series::new(BW);
    let mut raw = VecDeque::new();
    let mut last = 0;
    for i in 0..2400 {
        let gap = match i {
            0 => 1,
            711 => KEEP,
            1500 => KEEP - 1,
            _ if i % 17 == 0 => 0,
            _ if i % 23 == 0 => 7,
            _ => 1,
        };
        let value = ((i * 19) % 137) as f64 / 3.;
        last += gap;
        a.put(last, value);
        if gap == 0 {
            let prev = raw.pop_back().flatten().unwrap_or(0f64);
            raw.push_back(Some(prev.max(value)));
        } else {
            advance(&mut raw, gap, KEEP, None);
            raw.push_back(Some(value));
        }
        if i % 29 == 0 || i % WIDTH == 0 || gap >= KEEP - 1 {
            let mut blob = vec![1, b'x'];
            blob.extend(encode(&a));
            let (_, b) = decode_record(&blob).unwrap();
            assert_eq!(a.chart_len(), raw.len());
            assert_eq!(b.recent(last, WEEK), a.recent(last, WEEK));
            for age in 0..=KEEP {
                let expected = raw.iter().rev().nth(age as usize).copied().flatten();
                assert_eq!(a.at(last - age), expected);
                assert_eq!(b.at(last - age), expected);
            }
            if i % 58 == 0 {
                a = b;
            }
        }
    }
}
