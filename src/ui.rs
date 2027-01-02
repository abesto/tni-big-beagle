use super::*;
mod charts;
pub(crate) use charts::PlotCache;
#[cfg(all(test, not(history_bench)))]
mod regression;
const WHITE: u32 = 0xffffff;
const SEA: u32 = 0x73ffeb;
const SKY: u32 = 0x9edbff;
const GOLD: u32 = 0xffc961;
const MUTED: u32 = 0xb8cce6;
const RED: u32 = 0xff857a;
const LILAC: u32 = 0xd6bdff;
const PINK: u32 = 0xff7ac7;
pub fn fmt(v: Option<f64>) -> String {
    let Some(x) = v else { return "--".into() };
    if x == x as i64 as f64 {
        return (x as i64).to_string();
    }
    if x.abs() >= 100. {
        format!("{x:.1}")
    } else if x.abs() >= 1. {
        format!("{x:.2}")
    } else {
        format!("{x:.3}")
    }
}
fn pct(v: Option<f64>) -> String {
    match v {
        Some(x) if x > 99. && x < 100. => ">99%".into(),
        Some(x) if x > 0. && x < 1. => "<1%".into(),
        Some(x) => format!("{x:.0}%"),
        None => "--".into(),
    }
}
fn tone(v: Option<f64>) -> u32 {
    match v {
        Some(x) if x >= 100. => RED,
        Some(x) if x >= 90. => GOLD,
        Some(_) => SEA,
        None => MUTED,
    }
}
fn heat(a: usize, n: usize, program: bool) -> u32 {
    if n == 0 || a == 0 {
        return MUTED;
    }
    let colors = if program {
        [SKY, LILAC, PINK]
    } else {
        [SEA, GOLD, 0xff544a]
    };
    let pct = ((100 * a + n / 2) / n).max(1);
    let x = (pct * 40000).isqrt() as f64 / 1000.;
    let i = usize::from(x > 1.);
    let frac = x - i as f64;
    let mut result = 0;
    for shift in [0, 8, 16] {
        let channel = |j: usize| ((colors[j] >> shift) & 255) as f64;
        result |= ((channel(i) * (1. - frac) + channel(i + 1) * frac + 0.5) as u32) << shift;
    }
    result
}
fn field(slot: i32, text: &str, color: u32, tip: &str) {
    unsafe {
        gd_field(
            slot,
            color,
            text.as_ptr(),
            text.len(),
            tip.as_ptr(),
            tip.len(),
        )
    }
}
fn show(slot: i32) {
    field(slot, "", WHITE, "")
}
fn metric_tip(key: &str) -> &str {
    match key {
        BW => "Share of traversal capacity used last tick.\nUsed / installed capacity x 100.",
        TR => "Traversal units used last device tick / capacity.",
        WASTE => "Traversal units the game flags as wasted last tick.\nThis does not measure spare capacity.",
        _ if key.ends_with(" process_load") => "Raw game counter for program load. Units are game-defined.",
        _ if key.ends_with(" produced_last_tick") => "Units this program produced last tick.",
        _ if key.ends_with(" output %") => "Last-tick output / nominal production x 100.",
        _ if key.starts_with("USE ") => "Units currently held in this device's reserve.",
        _ => key,
    }
}
fn stale(t: &Target, key: &str, slot: i32) -> bool {
    t.find(key)
        .is_some_and(|s| s.seen >= 0 && (s.live.is_none() || s.seen < slot - 1))
}
fn metric(t: &Target, key: &str, slot: i32) -> String {
    let v = t.val(key, slot);
    if v.is_none() && stale(t, key, slot) {
        return "old".into();
    }
    if key.contains('%') {
        return pct(v);
    }
    let cap = match key {
        TR => CAP,
        "Device cpu_load" => "Device total_cpu_capacity",
        "Memory used" => "Memory capacity",
        _ => return fmt(v),
    };
    format!("{} / {}", fmt(v), fmt(t.val(cap, slot)))
}
fn query(s: &str) {
    unsafe { gd_query(s.as_ptr(), s.len()) }
}
fn stamp(m: i32) -> String {
    format!(
        "D{} {:02}:{:02}",
        m.div_euclid(1440),
        m.div_euclid(60).rem_euclid(24),
        m.rem_euclid(60)
    )
}
#[derive(Default, Clone)]
struct Row {
    id: u64,
    prog: Option<String>,
    title: String,
    header: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Reading {
    Old,
    Number(Option<f64>),
    Used(Option<f64>, Option<f64>),
    Percent(Option<f64>, bool),
    Full(usize, usize),
}

impl Reading {
    fn render(self) -> String {
        match self {
            Self::Old => "old".into(),
            Self::Number(v) => fmt(v),
            Self::Used(v, cap) => format!("{} / {}", fmt(v), fmt(cap)),
            Self::Percent(v, false) => pct(v),
            Self::Percent(v, true) => format!("{}*", pct(v)),
            Self::Full(_, 0) => "--".into(),
            Self::Full(f, n) => format!("{f}/{n}"),
        }
    }
}

#[derive(Default)]
struct RowText {
    tip: String,
    details: String,
    cells: [(Option<Reading>, String); 5],
    summary: Option<(usize, usize, usize, i32, i32)>,
}

impl RowText {
    fn describe(&mut self, f: usize, n: usize, coverage: usize, width: i32, since: i32) {
        let summary = Some((f, n, coverage, width, since));
        if self.summary != summary {
            self.summary = summary;
            self.details.clear();
            write!(
                self.details,
                "{}\n{}/{} slots observed   |   {f} full",
                self.tip, coverage, width
            )
            .unwrap();
            if n > 0 {
                write!(self.details, " ({})", pct(Some(100. * f as f64 / n as f64))).unwrap();
            }
            if since > 0 {
                write!(
                    self.details,
                    "\nFull from {} after resize. Peak covers the selected range.",
                    stamp(since * 5)
                )
                .unwrap();
            }
        }
    }
}

#[derive(Default)]
pub struct Ui {
    pub target: u64,
    pub pin: u64,
    pub mode: u8,
    pub refresh: bool,
    status: bool,
    reset: bool,
    text: String,
    origin: String,
    origin_page: usize,
    page: usize,
    size: usize,
    pages: Vec<Vec<Row>>,
    row_text: Vec<RowText>,
    key: String,
    pub(super) order: Vec<String>,
    tips: [charts::Tips; 5],
    load: bool,
    copied: u64,
    copy_ok: bool,
    total: usize,
    eligible_programs: usize,
    hosts: usize,
}
#[cfg(test)]
impl Ui {
    pub(crate) fn row_count(&self) -> usize {
        self.pages.iter().map(Vec::len).sum()
    }
    pub(crate) fn selected_key(&self) -> &str {
        &self.key
    }
}
fn program<'a>(t: &'a Target, r: &Row) -> Option<&'a Program> {
    let k = r.prog.as_ref()?;
    t.programs.iter().find(|p| &p.prefix == k)
}
fn row_keys(p: Option<&Program>, load: bool) -> (&str, &str) {
    match p {
        Some(p) => (&p.keys[if load { 0 } else { 1 }], &p.keys[2]),
        None => (TR, BW),
    }
}
impl Target {
    fn resized_full(&self, slot: i32, width: i32) -> Option<(usize, usize)> {
        if !self.link || width == 0 {
            return None;
        }
        let since = self.full_since();
        if since == 0 || since <= slot - width {
            return None;
        }
        let (_, full, seen) = self.find(BW)?.recent(slot, (slot - since + 1).max(0));
        Some((full, seen))
    }
}
fn cells(
    t: &Target,
    p: Option<&Program>,
    slot: i32,
    width: i32,
    load: bool,
) -> ([Option<f64>; 6], Option<f64>, usize, usize, usize) {
    let value = |k: &str| t.val(k, slot);
    let (used, k) = row_keys(p, load);
    let cap = match p {
        Some(_) if load => None,
        Some(p) => p.rate,
        None => value(CAP),
    };
    let history = t.find(k);
    let (peak, mut full, mut n) = history.map(|a| a.recent(slot, width)).unwrap_or_default();
    let coverage = n;
    if p.is_none() {
        if let Some(counts) = t.resized_full(slot, width) {
            (full, n) = counts;
        }
    }
    (
        [
            None,
            value(used),
            value(k),
            peak,
            (n > 0).then_some(full as f64),
            value(if p.is_some() { BW } else { WASTE }),
        ],
        cap,
        full,
        n,
        coverage,
    )
}
impl App {
    fn restore_progress(&self) -> Option<usize> {
        let len = self.payload.len();
        (!self.blocked && len > 0).then(|| self.offset.min(len) * 100 / len)
    }
    fn width(&self) -> i32 {
        HORIZONS[self.settings.horizon]
    }
    pub(super) fn browse(&mut self, mode: u8) {
        if self.ui.mode == 0 {
            self.ui.origin = self.ui.text.clone();
            self.ui.origin_page = self.ui.page;
        }
        self.ui.mode = mode;
        self.ui.page = 0;
        self.ui.reset = true;
        self.ui.refresh = true;
        self.ui.text.clear();
        if mode == 0 {
            self.ui.target = 0;
            self.ui.text = self.ui.origin.clone();
            self.ui.page = self.ui.origin_page;
        }
        query(&self.ui.text);
    }
    fn choose(&mut self, id: u64, k: String) {
        if !self.targets.contains_key(&id) {
            return;
        }
        self.ui.target = id;
        self.ui.key = k;
        self.ui.order.clear();
        self.ui.copied = 0;
        self.browse(1);
        self.jobs.retain(|x| *x != id);
        self.jobs.push_front(id);
        self.inspect_target(id);
    }
    pub fn action(&mut self, action: i32) {
        if action == 0
            || (action == 4 && self.restore_progress().is_some())
            || (32..=37).contains(&action) && !self.targets.contains_key(&self.ui.target)
        {
            return;
        }
        let tab = self.settings.programs as usize;
        let v = &mut self.settings.views[tab];
        self.ui.reset = true;
        match action {
            1 => {
                self.ui.refresh = true;
                query(&self.ui.text);
                return;
            }
            2 => return,
            3 => self.ui.status = !self.ui.status,
            4 => {
                self.scan();
                return;
            }
            5 => self.settings.budget = (self.settings.budget + 1) % BUDGETS.len(),
            6 => self.paused = !self.paused,
            7 | 8 => {
                if self.settings.programs == (action == 8) {
                    v.filter = if action == 8 { 6 } else { 0 };
                }
                self.settings.programs = action == 8;
                self.ui.text.clear();
                query("");
            }
            10..=16 => v.filter = (action - 10) as usize,
            17 => self.settings.group = !self.settings.group,
            18 => self.settings.all = !self.settings.all,
            19 => {
                self.browse(3);
                return;
            }
            20 => self.settings.horizon = (self.settings.horizon + 1) % RANGES,
            21..=26 => {
                let i = (action - 21) as usize;
                v.desc = if v.sort == i { !v.desc } else { i != 0 };
                v.sort = i;
            }
            27 | 28 => {
                let n = self.ui.pages.len().max(1);
                self.ui.page = (self.ui.page + if action == 27 { n - 1 } else { 1 }) % n;
                return;
            }
            29 => {
                self.settings.manual = match self.settings.manual {
                    0 => 8,
                    8 => 16,
                    16 => 24,
                    24 => 36,
                    _ => 0,
                }
            }
            30 => {}
            31 => {
                self.browse(0);
                return;
            }
            32 => {
                self.browse(2);
                return;
            }
            33 => {
                self.settings.bin = match self.settings.bin {
                    1 => 2,
                    2 => 6,
                    6 if BINARY => 12,
                    _ => 1,
                }
            }
            34 => self.settings.style = (self.settings.style + 1) % 4,
            35 => self.ui.pin = if self.ui.pin != 0 { 0 } else { self.ui.target },
            36 => {
                self.ui.copy_ok = self
                    .targets
                    .get_mut(&self.ui.target)
                    .and_then(Target::resolve)
                    .is_some_and(|(o, _)| unsafe { gd_copy(o.0) });
                self.ui.copied = self.tick + 90;
                return;
            }
            37 => {
                self.browse(1);
                return;
            }
            100..=199 => {
                let Some(r) = self
                    .ui
                    .pages
                    .get(self.ui.page)
                    .and_then(|p| p.get((action - 100) as usize))
                    .cloned()
                else {
                    return;
                };
                if self.ui.mode == 3 {
                    if !self.settings.hidden.remove(&r.title) {
                        self.settings.hidden.insert(r.title);
                    }
                    self.ui.refresh = true;
                    self.ui.reset = false;
                    return;
                }
                if self.ui.mode == 2 {
                    self.choose(self.ui.target, r.title);
                    return;
                }
                if let Some(t) = self.targets.get(&r.id) {
                    let key = if self.settings.programs {
                        program(t, &r)
                            .filter(|p| p.load || p.out)
                            .map(Program::metric)
                            .unwrap_or(TR)
                    } else if self.ui.pin != 0 && !self.ui.key.is_empty() {
                        self.ui.key.as_str()
                    } else {
                        TR
                    };
                    self.choose(r.id, key.into());
                }
                return;
            }
            _ => return,
        }
        self.ui.page = 0;
        self.ui.refresh = true;
    }
    fn rebuild(&mut self) {
        let q = self.ui.text.to_lowercase();
        let view = self.view();
        let u = &self.ui;
        let mut rows = vec![];
        let mut load = false;
        let mut eligible_programs = 0;
        let matches = |s: &str| q.is_empty() || s.to_lowercase().contains(&q);
        if u.mode == 2 {
            if let Some(t) = self.targets.get(&u.target) {
                for a in &t.series {
                    if a.key != RESIZE && matches(&a.key) {
                        rows.push(Row {
                            id: t.id,
                            title: a.key.clone(),
                            ..Default::default()
                        });
                    }
                }
            }
        } else if u.mode == 3 {
            let mut names = self.settings.hidden.clone();
            for t in self.targets.values() {
                for p in &t.programs {
                    names.insert(p.release.clone());
                }
            }
            for title in names {
                if matches(&title) {
                    rows.push(Row {
                        title,
                        ..Default::default()
                    });
                }
            }
        } else {
            for t in self.targets.values() {
                let visible =
                    view.filter == 1 || view.filter == t.kind || view.filter == 0 && t.kind != 6;
                if self.settings.programs {
                    for p in &t.programs {
                        if self.settings.hidden.contains(&p.release)
                            || !(p.load || p.out || self.settings.all)
                        {
                            continue;
                        }
                        eligible_programs += 1;
                        if !visible || !matches(&format!("{} {}", p.name, t.title())) {
                            continue;
                        }
                        load |= p.load;
                        rows.push(Row {
                            id: t.id,
                            title: format!("{}  {}", p.name, t.addr),
                            prog: Some(p.prefix.clone()),
                            header: false,
                        });
                    }
                } else if visible {
                    let title = t.title();
                    if !matches(&title) {
                        continue;
                    }
                    rows.push(Row {
                        id: t.id,
                        title,
                        ..Default::default()
                    });
                }
            }
            let mut ranked: Vec<_> = rows
                .into_iter()
                .map(|r| {
                    let t = &self.targets[&r.id];
                    let rank = if view.sort == 0 {
                        None
                    } else {
                        cells(
                            t,
                            program(t, &r),
                            self.slot,
                            if matches!(view.sort, 3 | 4) {
                                self.width()
                            } else {
                                0
                            },
                            load,
                        )
                        .0[view.sort]
                    };
                    (r, rank)
                })
                .collect();
            ranked.sort_by(|(a, x), (b, y)| {
                use core::cmp::Ordering::*;
                let ord = match (x, y) {
                    (Some(x), Some(y)) => x.total_cmp(y),
                    (Some(_), None) => return Less,
                    (None, Some(_)) => return Greater,
                    _ if view.sort == 0 => a.title.cmp(&b.title),
                    _ => Equal,
                };
                (if view.desc { ord.reverse() } else { ord })
                    .then_with(|| a.title.cmp(&b.title))
                    .then(a.id.cmp(&b.id))
            });
            rows = ranked.into_iter().map(|(r, _)| r).collect();
        }
        let size = self.ui.size.max(2);
        let total = rows.len();
        let mut pages = vec![];
        if self.settings.programs && self.settings.group && self.ui.mode == 0 {
            let mut order = vec![];
            let mut groups: BTreeMap<u64, Vec<Row>> = BTreeMap::new();
            for r in rows {
                if !groups.contains_key(&r.id) {
                    order.push(r.id)
                }
                groups.entry(r.id).or_default().push(r);
            }
            self.ui.hosts = groups.len();
            let mut page = vec![];
            for id in order {
                let group = groups.remove(&id).unwrap();
                if !page.is_empty() && page.len() + group.len() + 1 > size {
                    pages.push(core::mem::take(&mut page));
                }
                for (i, r) in group.into_iter().enumerate() {
                    if page.len() == size {
                        pages.push(core::mem::take(&mut page));
                    }
                    if i == 0 || page.is_empty() {
                        page.push(Row {
                            id,
                            title: self.targets[&id].title(),
                            header: true,
                            ..Default::default()
                        });
                    }
                    page.push(r);
                }
            }
            if !page.is_empty() {
                pages.push(page);
            }
        } else {
            pages = rows.chunks(size).map(|s| s.to_vec()).collect();
        }
        self.ui.page = self.ui.page.min(pages.len().saturating_sub(1));
        self.ui.pages = pages;
        self.ui.total = total;
        self.ui.eligible_programs = eligible_programs;
        self.ui.load = load;
        self.ui.refresh = false;
    }
    pub fn render(&mut self) {
        let mode = if self.ui.mode == 1 && !self.targets.contains_key(&self.ui.target) {
            0
        } else {
            self.ui.mode
        };
        let programs = self.settings.programs;
        field(
            40,
            &format!(
                "BIG BEAGLE  /  {}",
                ["FLEET", "DEVICE", "METRICS", "PROGRAMS"][mode as usize]
            ),
            0xffab9c,
            "",
        );
        field(3, "Status", WHITE, "");
        let loading = self.restore_progress();
        if let Some(progress) = loading {
            field(
                4,
                &format!("Load {progress}%"),
                MUTED,
                "Scan resumes after history loads.",
            );
        } else {
            field(4, "Scan", GOLD, "");
        }
        field(2, "Quit", 0xff544a, "");
        let mut status = String::new();
        if self.blocked {
            status.push_str("History limit reached. Original data retained.")
        } else if self.truncated {
            status.push_str("Save limit reached. Some series omitted.")
        } else if let Some(progress) = loading {
            status = format!("Restoring history   {progress}%   {} series", self.restored);
        }
        if self.ui.status {
            if status.is_empty() {
                let state = if self.paused {
                    "Paused"
                } else if self.scan.is_some() {
                    "Scanning"
                } else if self.fast {
                    "By slot"
                } else {
                    "By tick"
                };
                status = format!(
                    "{state}   {} targets   {} queued   {} reads",
                    self.targets.len(),
                    self.jobs.len(),
                    self.last_reads
                );
            }
            write!(
                status,
                "\nHistory v{}   {} series restored   {} unmatched",
                self.version,
                self.restored,
                self.waiting.len()
            )
            .unwrap();
            show(42);
            field(
                5,
                &format!("Budget {}/s", BUDGETS[self.settings.budget]),
                WHITE,
                "Cycle estimated reads per real second.",
            );
            field(
                6,
                if self.paused {
                    "Resume sampling"
                } else {
                    "Pause sampling"
                },
                WHITE,
                "Missed readings stay empty.",
            );
        }
        if !status.is_empty() {
            field(
                41,
                &status,
                WHITE,
                &format!("{} samples • {} busy", self.observed, self.nonzero),
            );
        }
        if mode == 1 {
            show(50);
            self.charts();
        } else {
            show(43);
            self.table(mode);
        }
        unsafe { gd_finish(mode as i32, programs, self.ui.reset) }
        self.ui.reset = false;
    }
    fn table(&mut self, mode: u8) {
        let text = H(1).s();
        if text != self.ui.text {
            self.ui.text = text;
            self.ui.refresh = true;
            self.ui.page = 0;
            self.ui.reset = true;
        }
        let width = unsafe { gd_width() };
        let mask = [0, 315, 0, 375, 430, 505].map(|w| width >= w);
        let programs = self.settings.programs;
        let grouped = programs && self.settings.group && mode == 0;
        let simple = mode != 0;
        let view = &mut self.settings.views[programs as usize];
        if !simple && !mask[view.sort] {
            view.sort = 2;
            view.desc = true;
            self.ui.refresh = true;
        }
        let view = *view;
        let size = if self.settings.manual != 0 {
            self.settings.manual
        } else {
            unsafe { gd_fit() }.clamp(2, 36) as usize
        };
        if size != self.ui.size {
            self.ui.page = self.ui.page * self.ui.size / size;
            self.ui.size = size;
            self.ui.refresh = true;
        }
        if self.ui.refresh {
            self.rebuild();
        }
        let horizon = self.width();
        let u = &mut self.ui;
        let filter = KINDS[view.filter];
        if simple {
            if mode == 2 {
                field(37, "< Back to device", WHITE, "")
            } else {
                field(59, "< Back to fleet", WHITE, "")
            }
        } else {
            show(54);
            show(47);
            for (i, name) in ["Network", "Programs"].iter().enumerate() {
                field(
                    7 + i as i32,
                    name,
                    if i == programs as usize {
                        0x78ff78
                    } else {
                        WHITE
                    },
                    "",
                );
            }
            if programs {
                show(56);
                for (id, k) in [(44, 6), (45, 1)] {
                    field(
                        id,
                        KINDS[k],
                        if view.filter == k { LILAC } else { WHITE },
                        "",
                    );
                }
                field(
                    17,
                    if grouped { "Flat list" } else { "By host" },
                    WHITE,
                    "Switch between host groups and a global ranking.",
                );
                field(
                    18,
                    if self.settings.all {
                        "Show producers"
                    } else {
                        "Show all"
                    },
                    WHITE,
                    "Include running programs without output counters.",
                );
                let n = self.settings.hidden.len();
                field(
                    19,
                    &if n > 0 {
                        format!("Hidden {n}")
                    } else {
                        "Hide...".into()
                    },
                    if n > 0 { GOLD } else { WHITE },
                    "Hide programs across all hosts.",
                );
            } else {
                show(55);
                for (i, name) in KINDS.iter().enumerate().skip(1) {
                    field(
                        10 + i as i32,
                        name,
                        if i == view.filter { SEA } else { WHITE },
                        "",
                    );
                }
            }
            if mask[3] {
                field(
                    20,
                    &format!(
                        "Range {}",
                        ["1h", "3h", "12h", "1d", "1w", "2w"][self.settings.horizon]
                    ),
                    WHITE,
                    "Change Peak and Full together. * marks partial coverage.",
                );
            }
            let cols = if programs {
                [
                    "Program",
                    if u.load { "Load" } else { "Out/tick" },
                    "Util",
                    "Peak",
                    "Full",
                    "Net",
                ]
            } else {
                ["Name", "Used/max", "Net", "Peak", "Full", "Waste"]
            };
            for i in 0..6 {
                if !mask[i] {
                    continue;
                }
                let active = view.sort == i;
                let suffix = if !active {
                    ""
                } else if view.desc {
                    " v"
                } else {
                    " ^"
                };
                field(
                    21 + i as i32,
                    &format!("{}{suffix}", cols[i]),
                    if !active {
                        WHITE
                    } else if programs {
                        LILAC
                    } else {
                        SEA
                    },
                    match (programs, i) {
                        (false, 1) => metric_tip(TR),
                        (false, 2) | (true, 5) => metric_tip(BW),
                        (false, 5) => metric_tip(WASTE),
                        (true, 2) => metric_tip(" output %"),
                        _ => "Click to sort. Click again to reverse.",
                    },
                );
            }
        }
        let info = if mode == 3 {
            "Click to hide or show on all hosts".into()
        } else if mode == 2 {
            self.targets
                .get(&u.target)
                .map(Target::title)
                .unwrap_or_default()
        } else if grouped {
            let hosts = u.hosts;
            format!("{filter}   |   {hosts} hosts   |   {} programs", u.total)
        } else {
            let count = if programs {
                u.eligible_programs
            } else {
                self.targets.len()
            };
            let note = if programs {
                if u.load {
                    "Program load"
                } else {
                    "Output / nominal per tick"
                }
            } else if mask[4] {
                "Full = saturated / observed"
            } else {
                "Click a heading to sort"
            };
            format!("{} / {count}   {filter}   |   {note}", u.total)
        };
        field(46, &info, WHITE, "");
        field(27, "Prev", WHITE, "");
        field(28, "Next", WHITE, "");
        field(
            49,
            &format!("{} / {}", u.page + 1, u.pages.len().max(1)),
            WHITE,
            "",
        );
        field(
            29,
            &if self.settings.manual == 0 {
                format!("Auto {size}")
            } else {
                format!("{size} rows")
            },
            WHITE,
            "Rows per page: Auto, 8, 16, 24, 36.",
        );
        if width >= 340 {
            field(
                30,
                "Refresh",
                WHITE,
                "Reapply the current sort to live values.",
            );
        }
        let Some(page) = u.pages.get(u.page) else {
            field(48, "No matching readings", WHITE, "");
            return;
        };
        if u.row_text.len() < page.len() {
            u.row_text.resize_with(page.len(), RowText::default);
        }
        for (i, r) in page.iter().enumerate() {
            let base = 100 + 8 * i as i32;
            show(base);
            if r.header || (!grouped && i % 2 == 1) {
                show(base + 1);
            }
            let name = base + 2;
            if mode == 3 {
                let hidden = self.settings.hidden.contains(&r.title);
                field(name, &r.title, WHITE, "Toggle visibility on all hosts");
                field(
                    name + 1,
                    if hidden { "Hidden" } else { "Shown" },
                    if hidden { GOLD } else { SEA },
                    "",
                );
                continue;
            }
            let Some(t) = self.targets.get(&r.id) else {
                continue;
            };
            let p = program(t, r);
            if simple {
                field(name, &r.title, WHITE, metric_tip(&r.title));
                field(name + 1, &metric(t, &r.title, self.slot), SKY, &r.title);
                continue;
            }
            let text = &mut u.row_text[i];
            let host;
            let title = if programs {
                host = t.title();
                &host
            } else {
                &r.title
            };
            if text.tip.split_once('\n') != Some((title.as_str(), t.info.as_str())) {
                text.tip.clear();
                write!(text.tip, "{title}\n{}", t.info).unwrap();
                text.summary = None;
            }
            let indented;
            let label = if grouped && !r.header {
                indented = format!("    {}", p.map_or(&r.title, |p| &p.name));
                &indented
            } else {
                &r.title
            };
            field(name, label, if r.header { SEA } else { WHITE }, &text.tip);
            if r.header {
                let v = t.val(BW, self.slot);
                field(
                    name + 1,
                    &format!("Net {}", metric(t, BW, self.slot)),
                    tone(v),
                    &text.tip,
                );
                continue;
            }
            let (v, cap, f, n, coverage) = cells(t, p, self.slot, horizon, u.load);
            let (used, percent) = row_keys(p, u.load);
            let extra = if programs { BW } else { WASTE };
            let since = if t.link { t.full_since() } else { 0 };
            let since = if since > self.slot - horizon {
                since
            } else {
                0
            };
            text.describe(f, n, coverage, horizon, since);
            let current = |value: Option<f64>, key: &str, reading| {
                if value.is_none() && stale(t, key, self.slot) {
                    Reading::Old
                } else {
                    reading
                }
            };
            let readings = [
                current(
                    v[1],
                    used,
                    if programs && u.load {
                        Reading::Number(v[1])
                    } else {
                        Reading::Used(v[1], cap)
                    },
                ),
                current(v[2], percent, Reading::Percent(v[2], false)),
                Reading::Percent(v[3], coverage > 0 && coverage < horizon as usize),
                Reading::Full(f, n),
                current(
                    v[5],
                    extra,
                    if programs {
                        Reading::Percent(v[5], false)
                    } else {
                        Reading::Number(v[5])
                    },
                ),
            ];
            let colors = [
                WHITE,
                if programs { LILAC } else { tone(v[2]) },
                tone(v[3]),
                heat(f, n, programs),
                if programs {
                    tone(v[5])
                } else if v[5].unwrap_or(0.) > 0. {
                    GOLD
                } else {
                    SKY
                },
            ];
            for j in 1..6 {
                if mask[j] {
                    let (old, label) = &mut text.cells[j - 1];
                    let reading = readings[j - 1];
                    if *old != Some(reading) {
                        *label = reading.render();
                        *old = Some(reading);
                    }
                    field(name + j as i32, label, colors[j - 1], &text.details);
                }
            }
        }
    }
}
