use super::*;
fn port(k: &str) -> Option<&str> {
    k.strip_suffix(" rx / min")
        .or_else(|| k.strip_suffix(" tx / min"))
}
fn link_limits(t: &Target, first: i32, bin: i32) -> Vec<(i32, f64)> {
    let mut steps = Vec::new();
    if t.link {
        if let Some(cap) = t.find(CAP) {
            for offset in 0..48 * bin {
                if let Some(v) = cap.at(first + offset).filter(|v| *v > 0.) {
                    if steps.last().is_none_or(|&(_, old)| old != v) {
                        steps.push((offset, v));
                    }
                }
            }
        }
    }
    steps
}

fn nominal(t: &Target, k: &str) -> Option<f64> {
    let latest = |key: &str| t.find(key)?.live;
    match k {
        TR | WASTE | "Link day high" | "Link average / tick" => latest(CAP),
        "Link average ratio" | "Link peak ratio" => Some(1.),
        "Device cpu_load" => latest("Device total_cpu_capacity"),
        "Memory used" => latest("Memory capacity"),
        _ if k.ends_with('%') => Some(100.),
        _ => t
            .programs
            .iter()
            .find(|p| k.strip_suffix("produced_last_tick") == Some(&p.prefix))
            .and_then(|p| p.rate),
    }
}
fn available_metric<'a>(t: &'a Target, first: &str) -> &'a str {
    t.find(first)
        .or_else(|| {
            let name = port(first)?;
            t.series.iter().find(|s| port(&s.key) == Some(name))
        })
        .or_else(|| t.find(TR))
        .or_else(|| t.find(BW))
        .or_else(|| t.series.first())
        .map_or(TR, |s| s.key.as_str())
}
fn order(t: &Target, primary: &str, slot: i32, list: &mut Vec<String>) {
    if list.first().is_some_and(|k| k != primary) || list.iter().any(|k| t.find(k).is_none()) {
        list.clear()
    }
    if list.len() == 5 {
        return;
    }
    let mut add = |k: &str| {
        if list.len() < 5
            && t.find(k).is_some()
            && !list
                .iter()
                .any(|s| s == k || port(k).is_some() && port(k) == port(s))
        {
            list.push(k.into());
        }
    };
    add(primary);
    if primary != BW {
        add(TR)
    }
    if t.kind == 6 {
        let mut ps: Vec<_> = t.programs.iter().collect();
        ps.sort_by(|a, b| b.cost.total_cmp(&a.cost));
        for p in ps {
            add(p.metric());
        }
    }
    add(WASTE);
    if t.kind != 6 {
        for a in &t.series {
            if a.key.contains("produced_last_tick") {
                add(&a.key);
            }
        }
    }
    for a in &t.series {
        if a.key.starts_with("USE ") {
            add(&a.key);
        }
    }
    add("Link average / tick");
    add("Link day high");
    let mut ports: Vec<_> = t.series.iter().filter(|a| port(&a.key).is_some()).collect();
    ports.sort_by(|a, b| {
        t.val(&b.key, slot)
            .unwrap_or(-1.)
            .total_cmp(&t.val(&a.key, slot).unwrap_or(-1.))
            .then(a.key.cmp(&b.key))
    });
    for a in ports {
        add(&a.key)
    }
}
pub(crate) struct PlotCache {
    slot: i32,
    bin: i32,
    plot: Plot,
}

// All five charts share these ranges. Format only the labels needed this frame.
struct Axis {
    slot: i32,
    minute: i32,
    bin: i32,
    labels: [String; 48],
}
impl Axis {
    fn new(slot: i32, minute: i32, bin: i32) -> Self {
        Self {
            slot,
            minute,
            bin,
            labels: core::array::from_fn(|_| String::new()),
        }
    }
    fn label(&mut self, i: usize) -> &str {
        let text = &mut self.labels[i];
        if text.is_empty() {
            let end = self.slot - (47 - i as i32) * self.bin;
            write!(
                text,
                "{} \u{2013} {}",
                stamp((end - self.bin + 1) * 5),
                stamp((end * 5 + 4).min(self.minute))
            )
            .unwrap();
        }
        text
    }
}

#[derive(Default)]
pub(super) struct Tips {
    clock: (i32, i32, i32),
    session: Option<i32>,
    steps: Vec<(i32, f64)>,
    columns: Vec<(String, [Option<f64>; 48])>,
    text: Vec<String>,
}

type Trace = (String, u32, Plot, Option<f64>, Option<f64>);
impl Tips {
    fn update(
        &mut self,
        axis: &mut Axis,
        series: &[Trace],
        session: Option<i32>,
        steps: &[(i32, f64)],
    ) {
        let (slot, minute, bin) = (axis.slot, axis.minute, axis.bin);
        let (prev_slot, prev_minute, prev_bin) = self.clock;
        let reset = prev_slot != slot
            || prev_bin != bin
            || self.session != session
            || self.steps != steps
            || self.columns.len() != series.len()
            || self
                .columns
                .iter()
                .zip(series)
                .any(|((name, _), trace)| *name != trace.0);
        self.text.resize_with(48, String::new);
        let first = slot - 48 * bin + 1;
        for (i, tip) in self.text.iter_mut().enumerate() {
            if !reset
                && (i != 47 || minute == prev_minute)
                && self
                    .columns
                    .iter()
                    .zip(series)
                    .all(|((_, bins), trace)| bins[i] == trace.2.bins[i])
            {
                continue;
            }
            let offset = i as i32 * bin;
            let start = first + offset;
            tip.clear();
            tip.push_str(axis.label(i));
            for (name, _, plot, _, _) in series {
                write!(tip, "\n{}  {}", name, fmt(plot.bins[i])).unwrap();
            }
            if let Some(m) = session.filter(|m| (start..start + bin).contains(&(m / 5))) {
                write!(tip, "\nSession start {}", stamp(m)).unwrap();
            }
            for &(at, v) in steps.iter().skip(1) {
                if (offset..offset + bin).contains(&at) {
                    write!(
                        tip,
                        "\n{}  Capacity changed to {}",
                        stamp((first + at) * 5),
                        fmt(Some(v))
                    )
                    .unwrap();
                }
            }
        }
        self.clock = (slot, minute, bin);
        self.session = session;
        if reset {
            self.steps.clear();
            self.steps.extend_from_slice(steps);
            self.columns
                .resize_with(series.len(), || (String::new(), [None; 48]));
        }
        for ((name, bins), trace) in self.columns.iter_mut().zip(series) {
            if reset {
                name.clone_from(&trace.0);
            }
            *bins = trace.2.bins;
        }
    }
}

#[derive(Clone)]
pub(super) struct Plot {
    pub bins: [Option<f64>; 48],
    pub peak: Option<f64>,
    pub avg: Option<f64>,
    pub p95: Option<f64>,
    pub n: usize,
    pub full: usize,
}
impl Plot {
    fn tip(&self, key: &str, bin: i32, unit: &str, resized: Option<(usize, usize)>) -> String {
        let mut text = format!(
            "{}/{} slots observed   Avg {}{unit}",
            self.n,
            48 * bin,
            fmt(self.avg)
        );
        if let Some((full, seen)) = resized {
            write!(text, "   Full since resize {full}/{seen}").unwrap();
        } else if fleet(key) {
            write!(text, "   Full {}/{}", self.full, self.n).unwrap();
        }
        text
    }
    fn partial(&self, bin: i32) -> &'static str {
        if self.n > 0 && self.n < (48 * bin) as usize {
            "*"
        } else {
            ""
        }
    }
}
pub(super) fn plot(t: &Target, k: &str, slot: i32, bin: i32) -> Plot {
    let source = t.find(k);
    if let Some(s) = source {
        if let Some(c) = s
            .plot_cache
            .borrow()
            .as_ref()
            .filter(|c| c.slot == slot && c.bin == bin)
        {
            return c.plot.clone();
        }
    }
    let mut data = Vec::with_capacity((48 * bin) as usize);
    let mut bins = [None::<f64>; 48];
    let mut full = 0;
    let tracks_full = fleet(k);
    if let Some(s) = source {
        for age in (slot - s.last).max(0)..48 * bin {
            if let Some(v) = s
                .at(slot - age)
                .filter(|v| k != "Link average / tick" || *v >= 0.)
            {
                let b = &mut bins[47 - (age / bin) as usize];
                *b = Some(b.unwrap_or(v).max(v));
                data.push(v);
                if tracks_full && v >= 100. {
                    full += 1;
                }
            }
        }
    }
    let n = data.len();
    let peak = data.iter().copied().reduce(f64::max);
    let p95 = (n > 0).then(|| {
        *data
            .select_nth_unstable_by((n * 95).div_ceil(100) - 1, f64::total_cmp)
            .1
    });
    let result = Plot {
        bins,
        peak,
        avg: (n > 0).then(|| data.iter().sum::<f64>() / n as f64),
        p95,
        n,
        full,
    };
    if let Some(s) = source {
        let fresh = PlotCache {
            slot,
            bin,
            plot: result.clone(),
        };
        let mut cache = s.plot_cache.borrow_mut();
        if let Some(old) = cache.as_deref_mut() {
            *old = fresh;
        } else {
            *cache = Some(alloc::boxed::Box::new(fresh));
        }
    }
    result
}
#[test]
fn chart_cache_tracks_peaks_time_and_replay() {
    let mut t = Target::default();
    t.put(BW, 50, Some(80.));
    assert_eq!(plot(&t, BW, 50, 1).bins[47], Some(80.));
    t.put(BW, 50, Some(40.));
    assert!(t.find(BW).unwrap().plot_cache.borrow().is_some());
    assert_eq!(plot(&t, BW, 50, 1).peak, Some(80.));
    t.put(BW, 50, Some(90.));
    assert!(t.find(BW).unwrap().plot_cache.borrow().is_none());
    assert_eq!(plot(&t, BW, 50, 1).peak, Some(90.));
    assert_eq!(plot(&t, BW, 51, 1).bins[46], Some(90.));
    assert_eq!(plot(&t, BW, 51, 2).bins[47], Some(90.));
    let mut old = Series::new(BW);
    old.put(49, 120.);
    t.series[0].merge(old);
    assert_eq!(plot(&t, BW, 51, 2).peak, Some(120.));
}
#[test]
fn tooltip_cache_tracks_reference_and_clock() {
    let mut tips = Tips::default();
    let mut traces = vec![(
        "Now".into(),
        SEA,
        plot(&Target::default(), BW, 50, 1),
        None,
        None,
    )];
    tips.update(&mut Axis::new(50, 250, 1), &traces, None, &[]);
    let initial = tips.text.clone();
    tips.update(&mut Axis::new(50, 250, 1), &traces, None, &[]);
    assert_eq!(initial, tips.text);
    tips.update(&mut Axis::new(50, 251, 1), &traces, None, &[]);
    assert_ne!(initial[47], tips.text[47]);
    traces[0].0 = "Reference".into();
    traces[0].2.bins[46] = Some(99.);
    tips.update(&mut Axis::new(50, 251, 1), &traces, None, &[]);
    assert!(tips.text[46].contains("Reference  99"));
}
#[test]
fn direction_specific_chart_stats() {
    let mut t = Target::default();
    t.put("A rx / min", 1, Some(120.));
    t.put("A tx / min", 1, Some(4.));
    t.put("A tx / min", 2, Some(8.));
    t.put(BW, 1, Some(100.));
    let rx = plot(&t, "A rx / min", 2, 1);
    let tx = plot(&t, "A tx / min", 2, 1);
    assert!(!rx.tip("A rx / min", 1, "", None).contains("Full"));
    assert!(tx
        .tip("A tx / min", 1, "", None)
        .contains("2/48 slots observed   Avg 6"));
    assert_eq!(tx.p95, Some(8.));
    assert!(plot(&t, BW, 2, 1)
        .tip(BW, 1, "%", None)
        .contains("Full 1/1"));
}
impl App {
    pub(crate) fn charts(&mut self) {
        let t = &self.targets[&self.ui.target];
        let u = &mut self.ui;
        let bin = self.settings.bin;
        let reference = self.targets.get(&u.pin).filter(|p| p.id != t.id);
        field(31, "< Back to fleet", SKY, "");
        field(32, "Metrics", WHITE, "Find a port, program or counter");
        field(
            34,
            STYLES[self.settings.style],
            WHITE,
            "Cycle Auto, Bars, Lines and Steps",
        );
        field(
            35,
            if u.pin == 0 {
                "Pin"
            } else if u.pin == t.id {
                "Unpin"
            } else {
                "Clear pin"
            },
            WHITE,
            "Pin a reference, then open another target with the same metric",
        );
        field(
            33,
            &format!("{}h", bin * 4),
            WHITE,
            "Cycle all device charts",
        );
        if !t.link {
            field(
                36,
                if u.copied <= self.tick {
                    "Copy"
                } else if u.copy_ok {
                    "Copied"
                } else {
                    "Failed"
                },
                WHITE,
                "Add this device to the game clipboard.",
            );
        }
        field(
            51,
            &t.title(),
            SEA,
            if t.capped {
                "Series limit reached"
            } else {
                &t.hint
            },
        );
        if !t.info.is_empty() {
            field(52, &t.info, MUTED, &t.hint);
        }
        let primary = available_metric(t, &u.key);
        // Keep a pinned port request alive while waiting for either direction.
        if primary != u.key
            && (u.pin == 0 || port(&u.key).is_none() || port(&u.key) == port(primary))
        {
            u.key = primary.into();
        }
        order(t, primary, self.slot, &mut u.order);
        if u.order.is_empty() {
            field(53, "Waiting for the first reading…", MUTED, "");
        }
        let first = self.slot - 48 * bin + 1;
        let session = self
            .session_minute
            .filter(|&m| m >= first * 5 && m <= self.minute);
        let limits = link_limits(t, first, bin);
        let mut axis = Axis::new(self.slot, self.minute, bin);
        for (index, key) in u.order.iter().enumerate() {
            let pair = port(key);
            let keys = if let Some(p) = pair {
                vec![format!("{p} rx / min"), format!("{p} tx / min")]
            } else {
                vec![key.clone()]
            };
            let mut series = vec![];
            for (j, target) in [Some(t), reference.filter(|_| index == 0)]
                .into_iter()
                .enumerate()
            {
                if let Some(host) = target {
                    if j == 1 && !keys.iter().any(|k| host.find(k).is_some()) {
                        continue;
                    }
                    for (i, k) in keys.iter().enumerate() {
                        let name = if pair.is_some() {
                            if i == 0 {
                                "RX"
                            } else {
                                "TX"
                            }
                        } else {
                            "Now"
                        };
                        let name = if j == 0 {
                            name.into()
                        } else {
                            format!("{} {name}", host.addr)
                        };
                        series.push((
                            name,
                            [SEA, GOLD, LILAC, PINK][j * 2 + i],
                            plot(host, k, self.slot, bin),
                            host.val(k, self.slot),
                            nominal(host, k),
                        ));
                    }
                }
            }
            let uses_capacity = matches!(
                key.as_str(),
                TR | WASTE | "Link day high" | "Link average / tick"
            );
            let steps = if uses_capacity {
                limits.as_slice()
            } else {
                &[]
            };
            let pin_steps = reference
                .filter(|_| index == 0 && uses_capacity && series.len() > 1)
                .map(|host| link_limits(host, first, bin))
                .unwrap_or_default();
            let limit = series[0].4;
            let pinned = series
                .get(1)
                .and_then(|s| s.4)
                .filter(|v| Some(*v) != limit || pin_steps != steps);
            let top = series
                .iter()
                .flat_map(|s| [s.2.peak, s.4])
                .flatten()
                .chain(steps.iter().chain(&pin_steps).map(|&(_, v)| v))
                .fold(0f64, f64::max);
            let scale = if top > 0. { top } else { 1. };
            let style = match self.settings.style {
                0 if series.len() == 1 => 1,
                0 => 3,
                x => x,
            };
            let n = 390 + index as i32 * 10;
            show(n);
            let unit = if key.contains('%') { "%" } else { "" };
            let title = pair.map_or_else(
                || {
                    key.replace(" produced_last_tick", " output / tick")
                        .replace(" process_load", " load")
                        .replace(" output %", " utilization %")
                },
                |p| format!("{p}   RX / TX per min"),
            );
            let hint = if matches!(key.as_str(), TR | BW | CAP | WASTE) || key.starts_with("Link ")
            {
                format!(
                    "{key}\n{} traversals/tick   |   {} used",
                    metric(t, TR, self.slot),
                    pct(t.val(BW, self.slot))
                )
            } else {
                metric_tip(key).into()
            };
            field(n + 1, &title, WHITE, &hint);
            if let Some(limit) = limit {
                field(
                    n + 2,
                    &format!("Nominal {}{unit}", fmt(Some(limit))),
                    MUTED,
                    "Current nominal maximum",
                );
            }
            if pair.is_some() {
                field(
                    n + 2,
                    &format!("0 - {}", fmt(Some(scale))),
                    MUTED,
                    "Shared RX and TX scale",
                );
                for j in 0..2 {
                    let (name, color, p, _, _) = &series[j];
                    field(
                        n + 3 + j as i32,
                        &format!(
                            "{name} {}   Peak{} {}   P95 {}",
                            metric(t, &keys[j], self.slot),
                            p.partial(bin),
                            fmt(p.peak),
                            fmt(p.p95)
                        ),
                        *color,
                        &p.tip(&keys[j], bin, "", None),
                    );
                }
            } else {
                let p = &series[0].2;
                let resized = (key == BW)
                    .then(|| t.resized_full(self.slot, 48 * bin))
                    .flatten();
                let tip = p.tip(key, bin, unit, resized);
                let now = if stale(t, key, self.slot) {
                    String::from("Stale")
                } else {
                    format!("Now {}", metric(t, key, self.slot))
                };
                field(
                    n + 3,
                    &now,
                    if key == TR {
                        tone(t.val(BW, self.slot))
                    } else if key.contains('%') {
                        tone(series[0].3)
                    } else {
                        SKY
                    },
                    &tip,
                );
                let star = p.partial(bin);
                field(
                    n + 4,
                    &format!(
                        "Peak{star} {}{unit}   P95 {}{unit}   |   0 - {}{unit}",
                        fmt(p.peak),
                        fmt(p.p95),
                        fmt(Some(scale))
                    ),
                    MUTED,
                    &tip,
                );
            }
            if let Some(host) = reference.filter(|_| index == 0) {
                show(n + 5);
                let label = if series.len() == keys.len() {
                    "No series".into()
                } else if pair.is_some() {
                    field(
                        60,
                        &format!("TX {}", metric(host, &keys[1], self.slot)),
                        PINK,
                        "",
                    );
                    format!("RX {}", metric(host, &keys[0], self.slot))
                } else {
                    let mut label = metric(host, key, self.slot);
                    if let Some(v) = series[1].4 {
                        write!(label, "   Nominal {}{unit}", fmt(Some(v))).unwrap();
                    }
                    label
                };
                field(
                    n + 6,
                    &format!("Pin  {label}   {}", host.title()),
                    LILAC,
                    &host.info,
                );
            }
            let base = 85;
            let line = |x, y, w, h, weight, c| unsafe {
                gd_line(index as i32, x - 16, y, w, h, weight, c)
            };
            let tips = &mut u.tips[index];
            tips.update(&mut axis, &series, session, steps);
            for (i, tip) in tips.text.iter().enumerate() {
                field(440 + index as i32 * 48 + i as i32, "", WHITE, tip);
            }
            for (j, (_, color, p, _, _)) in series.iter().enumerate() {
                let mut prev = None;
                for (i, b) in p.bins.iter().enumerate() {
                    let Some(v) = b else {
                        prev = None;
                        continue;
                    };
                    let x = 16 + i as i32 * 16;
                    let yy = base - (v / scale * 83.).clamp(0., 83.) as i32;
                    match style {
                        1 => {
                            let w = 14 / series.len() as i32;
                            line(
                                x + 1 + j as i32 * w,
                                yy,
                                w - 1,
                                0,
                                (base - yy).max(2),
                                *color,
                            );
                        }
                        2 => {
                            if let Some(last) = prev {
                                line(x - 8, last, 16, yy - last, 2, *color)
                            }
                            line(x + 7, yy, 3, 0, 3, *color);
                        }
                        _ => {
                            if let Some(last) = prev {
                                if yy != last {
                                    line(x, last, 0, yy - last, 2, *color)
                                }
                            }
                            line(x, yy, 16, 0, 2, *color);
                        }
                    }
                    prev = Some(yy);
                }
            }
            for (current, changes, color) in
                [(pinned, pin_steps.as_slice(), LILAC), (limit, steps, RED)]
            {
                let Some(v) = current else { continue };
                let y = |value: f64| base - (value / scale * 83.) as i32;
                let mut x = 16;
                let mut height = y(changes.first().map_or(v, |s| s.1));
                for &(at, value) in changes.iter().skip(1) {
                    let next = 16 + at * 16 / bin;
                    line(x, height, next - x, 0, 1, color);
                    line(next, height, 0, y(value) - height, 1, color);
                    height = y(value);
                    x = next;
                }
                line(x, height, 784 - x, 0, 1, color);
            }
            let start = first * 5;
            if let Some(m) = session {
                line(16 + (m - start) * 16 / (bin * 5), 2, 0, 83, 1, SKY);
            }
            for (j, m) in [start, start + 120 * bin, self.minute]
                .into_iter()
                .enumerate()
            {
                field(
                    n + 7 + j as i32,
                    &if m < 0 { " ".into() } else { stamp(m) },
                    MUTED,
                    "",
                );
            }
        }
    }
}
