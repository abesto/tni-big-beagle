use super::*;
#[cfg(all(game_profile, not(test)))]
extern "C" {
    fn gd_pack_start() -> u64;
    fn gd_record_packed(start: u64, size: usize);
    fn gd_history_ready(
        version: u8,
        replay: bool,
        size: usize,
        budget: usize,
        speed: i32,
        paused: bool,
        truncated: bool,
    );
    fn gd_history_written();
}
// 3,008 full charts alone need over 13 MiB before fleet data and cached records.
const EXPANDED_LIMIT: usize = (if BINARY { 32 } else { 12 }) * 1024 * 1024;
const MAX_IDENTITIES: usize = 256;
const KEYS: [&str; 3] = ["bb_history_v1", "bb_history_v2", "bb_history_v3"];
const PREF: &str = "bb_settings_v1";
const STYLE: &str = "bb_chart_style_v1";
const HIDDEN: &str = "bb_hidden_programs_v1";
impl Settings {
    pub fn encode(&self) -> String {
        let mut out = format!(
            "{},{},{},{},{},{}",
            self.horizon + 1,
            self.bin,
            self.manual,
            self.programs as u8,
            self.group as u8,
            self.all as u8
        );
        for v in self.views {
            write!(out, ",{},{},{}", KINDS[v.filter], v.sort + 1, v.desc as u8).unwrap();
        }
        format!("{out},{}", self.budget + 1)
    }
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > 120 {
            return None;
        }
        let parts: Vec<_> = text.split(',').collect();
        if !(12..=13).contains(&parts.len()) {
            return None;
        }
        let num = |i: usize| parts[i].parse::<usize>().ok();
        let flag = |i: usize| match parts[i] {
            "0" => Some(false),
            "1" => Some(true),
            _ => None,
        };
        let mut s = Self::default();
        s.horizon = num(0)?.checked_sub(1)?;
        s.bin = num(1)?.try_into().ok()?;
        s.manual = num(2)?;
        if s.horizon >= RANGES
            || !(matches!(s.bin, 1 | 2 | 6) || BINARY && s.bin == 12)
            || !matches!(s.manual, 0 | 8 | 16 | 24 | 36)
        {
            return None;
        }
        s.programs = flag(3)?;
        s.group = flag(4)?;
        s.all = flag(5)?;
        for (j, i) in [6, 9].into_iter().enumerate() {
            let filter = KINDS.iter().position(|&k| k == parts[i])?;
            let sort = num(i + 1)?.checked_sub(1)?;
            if sort > 5 || j == 1 && !matches!(filter, 1 | 6) {
                return None;
            }
            s.views[j] = View {
                filter,
                sort,
                desc: flag(i + 2)?,
            };
        }
        if parts.len() == 13 {
            if let Some(n) = num(12).filter(|n| (1..=BUDGETS.len()).contains(n)) {
                s.budget = n - 1;
            }
        }
        Some(s)
    }
}
fn save(key: &str, v: &str) {
    unsafe { gd_save(key.as_ptr(), key.len(), v.as_ptr(), v.len()) }
}
impl App {
    pub fn import(&mut self) {
        let data = H(1);
        self.settings = Settings::parse(&data.get(PREF).s()).unwrap_or_default();
        let style = data.get(STYLE).s();
        self.settings.style = STYLES.iter().position(|&v| v == style).unwrap_or(0);
        self.settings.hidden = data
            .get(HIDDEN)
            .s()
            .lines()
            .filter(|v| valid(v))
            .map(String::from)
            .collect();
        if BINARY {
            // Prefer the current format if a migrated dictionary contains both.
            for (version, key, magic) in [
                #[cfg(block_history)]
                (6, "bb_history_v6", b"BBH6"),
                (4, "bb_history_v4", b"BBH4"),
                (5, "bb_history_v5", b"BBH5"),
            ] {
                let h = data.get(key).0;
                let len = unsafe { gd_binary(h, core::ptr::null_mut(), 0) };
                if (4..=LIMIT).contains(&len) {
                    let mut buf = vec![0; len];
                    if unsafe { gd_binary(h, buf.as_mut_ptr(), len) } == len
                        && buf.starts_with(magic)
                    {
                        self.payload = buf;
                        self.offset = 4;
                        self.version = version;
                        log(&format!("import {len} bytes v{version}"));
                        return;
                    }
                }
            }
        }
        for i in (0..3).rev() {
            self.payload = data.get(KEYS[i]).s().into_bytes();
            self.version = i as u8 + 1;
            if !self.payload.is_empty() {
                break;
            }
        }
        log(&format!(
            "import {} bytes v{}",
            self.payload.len(),
            self.version
        ));
    }
    fn restore(t: &mut Target, record: Series) -> usize {
        // Live samples can arrive before the saved capacity record.
        if t.link && record.key == CAP {
            // Saves from before resize tracking still have capacity observations.
            if let Some(latest) = record.at(record.last).filter(|v| *v > 0.) {
                let mut at = record.last;
                for slot in (0.max(record.last - KEEP + 1)..record.last).rev() {
                    if let Some(cap) = record.at(slot).filter(|v| *v > 0.) {
                        if cap != latest {
                            if at > t.full_since() {
                                t.resize(at, false);
                            }
                            break;
                        }
                        at = slot;
                    }
                }
            }
            if let Some(live) = t.find(CAP) {
                let first = (record.last.max(live.last - KEEP + 1)..=live.last)
                    .find(|&slot| live.at(slot).is_some());
                if let Some(slot) = first {
                    if record.at(record.last) != live.at(slot) && slot >= t.full_since() {
                        t.resize(slot, slot == record.last);
                    }
                }
            }
        }
        if let Some(s) = t.series.iter_mut().find(|s| s.key == record.key) {
            s.merge(record);
        } else if t.series.len() < 96 {
            t.series.push(record);
        } else {
            // Live samples may have filled the last slot during incremental replay.
            if !record.key.ends_with(" / sample") {
                if let Some(old) = t.series.iter_mut().find(|s| s.key.ends_with(" / sample")) {
                    *old = record;
                    return 1;
                }
                t.capped = true;
            }
            return 0;
        }
        1
    }
    fn attach_history(&mut self, id: &str) {
        let Some(t) = self.ids.get(id).and_then(|uid| self.targets.get_mut(uid)) else {
            return;
        };
        let Some(group) = self.waiting.remove(id) else {
            return;
        };
        for a in group {
            if a.last > self.slot - life(&a.key) {
                self.restored += Self::restore(t, a)
            }
        }
        self.ui.refresh = true;
    }
    pub fn replay(&mut self) {
        if self.blocked {
            return;
        }
        // Finish attaching earlier groups before routing more records to
        // newly discovered targets. Keep the original payload during this gap.
        if let Some(id) = self.late.pop_front() {
            self.attach_history(&id);
            if !self.late.is_empty() {
                return;
            }
        }
        if self.payload.is_empty() || self.ids.is_empty() || self.last_slot.is_none() {
            return;
        }
        for _ in 0..12 {
            if self.offset >= self.payload.len() {
                self.payload = Vec::new();
                self.offset = 0;
                self.ui.refresh = true;
                if !self.waiting.is_empty() {
                    self.retry = self.retry.min(self.tick + 60);
                }
                log(&format!(
                    "restored {} series, {} unmatched",
                    self.restored,
                    self.waiting.len()
                ));
                break;
            }
            let rest = &self.payload[self.offset..];
            let record = if self.version >= 4 {
                if rest.len() < 2 {
                    self.offset = self.payload.len();
                    continue;
                }
                let n = u16::from_le_bytes([rest[0], rest[1]]) as usize;
                self.offset += 2 + n;
                rest.get(2..2 + n)
                    .and_then(|bytes| binary::decode_saved(bytes, self.version))
                    .filter(|(_, a)| a.last <= self.slot && a.last > self.slot - life(&a.key))
            } else {
                let line = rest.split(|&b| b == b'\n').next().unwrap_or_default();
                self.offset += line.len() + 1;
                core::str::from_utf8(line)
                    .ok()
                    .and_then(|s| decode(s, self.version, self.slot))
            };
            if let Some((id, mut record)) = record {
                // Idle scheduling defers conversion of imported text too.
                if !cfg!(idle_encoding) {
                    record.pack();
                }
                self.imported_bytes += record.storage();
                if self.imported_bytes > EXPANDED_LIMIT {
                    self.blocked = true;
                    log("Replay memory limit reached, retaining original save payload");
                    return;
                }
                match self.ids.get(id) {
                    Some(0) => {}
                    Some(uid) => {
                        if let Some(t) = self.targets.get_mut(uid) {
                            self.restored += Self::restore(t, record);
                        }
                    }
                    None => {
                        if self.waiting.len() < MAX_IDENTITIES || self.waiting.contains_key(id) {
                            let g = self.waiting.entry(id.into()).or_default();
                            if g.len() < 96 && !g.iter().any(|s| s.key == record.key) {
                                g.push(record);
                            }
                        }
                    }
                }
            }
        }
    }
    pub fn index(&mut self) {
        self.ids.clear();
        for t in self.targets.values() {
            if valid(&t.identity) {
                self.ids
                    .entry(t.identity.clone())
                    .and_modify(|x| *x = 0)
                    .or_insert(t.id);
            }
        }
        self.waiting.retain(|_, series| {
            series.retain(|a| a.last > self.slot - life(&a.key));
            !series.is_empty()
        });
        self.late = self
            .waiting
            .keys()
            .filter(|id| self.ids.get(*id).is_some_and(|u| *u != 0))
            .cloned()
            .collect();
    }
    pub fn encode(&mut self) -> Vec<u8> {
        // A scan can finish between the last replay tick and a save.
        // Merge the queued history with live readings before selecting groups.
        while let Some(id) = self.late.pop_front() {
            self.attach_history(&id);
        }
        let retained = |series: &[Series]| series.iter().any(|a| a.last > self.slot - life(&a.key));
        let mut groups: Vec<(&str, &mut Vec<Series>)> = self
            .targets
            .values_mut()
            .filter(|t| {
                self.ids.get(&t.identity) == Some(&t.id) && !self.waiting.contains_key(&t.identity)
            })
            .map(|t| (t.identity.as_str(), &mut t.series))
            .filter(|(_, g)| retained(g))
            .take(MAX_IDENTITIES + 1)
            .collect();
        groups.extend(
            self.waiting
                .iter_mut()
                .filter(|(_, g)| retained(g))
                .map(|(id, g)| (id.as_str(), g))
                .take(MAX_IDENTITIES + 1 - groups.len()),
        );
        self.truncated = groups.len() > MAX_IDENTITIES;
        groups.truncate(MAX_IDENTITIES);
        let mut out = if BINARY {
            binary::MAGIC.to_vec()
        } else {
            Vec::new()
        };
        let cached: usize = groups
            .iter()
            .map(|(id, g)| {
                g.iter()
                    .map(|a| id.len() + 3 + a.packed.len())
                    .sum::<usize>()
            })
            .sum();
        out.reserve(cached.min(LIMIT));
        #[cfg(all(save_trials, wire_cache))]
        self.wire.reset(cached.min(LIMIT));
        let mut expanded = 0;
        for i in 0..96 {
            let mut more = false;
            for (id, all) in &mut groups {
                if let Some(a) = all.get_mut(i) {
                    more = true;
                    if a.last <= self.slot - life(&a.key) {
                        continue;
                    }
                    #[cfg(all(game_profile, not(test)))]
                    let start = if a.packed.is_empty() {
                        unsafe { gd_pack_start() }
                    } else {
                        0
                    };
                    a.pack();
                    #[cfg(all(game_profile, not(test)))]
                    unsafe {
                        gd_record_packed(start, a.packed.len())
                    }
                    let n = id.len() + 1 + a.packed.len();
                    expanded += a.storage();
                    if expanded > EXPANDED_LIMIT || out.len() + n + usize::from(BINARY) * 2 > LIMIT
                    {
                        self.truncated = true;
                        log("history cap reached");
                        return out;
                    }
                    if BINARY {
                        out.extend((n as u16).to_le_bytes());
                        out.push(id.len() as u8);
                    }
                    out.extend(id.as_bytes());
                    if !BINARY {
                        out.push(b'\t')
                    }
                    out.extend(&a.packed);
                    #[cfg(all(save_trials, wire_cache))]
                    self.wire.record(&out, a);
                }
            }
            if !more {
                break;
            }
        }
        out
    }
    pub fn export(&mut self) {
        // A save during replay preserves the original complete payload.
        let fresh;
        let (version, data) = if self.payload.is_empty() {
            fresh = self.encode();
            (if BINARY { binary::VERSION } else { 3 }, fresh.as_slice())
        } else {
            (self.version, self.payload.as_slice())
        };
        #[cfg(all(game_profile, not(test)))]
        unsafe {
            gd_history_ready(
                version,
                !self.payload.is_empty(),
                data.len(),
                BUDGETS[self.settings.budget],
                (self.speed.unwrap_or(-1.) * 1000.) as i32,
                self.paused,
                self.truncated,
            );
        }
        if version >= 4 {
            unsafe { gd_write_binary(data.as_ptr(), data.len()) }
        } else {
            for (i, k) in KEYS.iter().enumerate() {
                save(
                    k,
                    if i + 1 == version as usize {
                        core::str::from_utf8(data).unwrap()
                    } else {
                        ""
                    },
                );
            }
        }
        #[cfg(all(game_profile, not(test)))]
        unsafe {
            gd_history_written()
        }
        save(PREF, &self.settings.encode());
        save(STYLE, STYLES[self.settings.style]);
        save(
            HIDDEN,
            &self
                .settings
                .hidden
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n"),
        );
        log(&format!("saved {} bytes", data.len()));
    }
}
