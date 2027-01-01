use super::*;

#[test]
fn link_resize_starts_a_new_full_window() {
    let _guard = crate::tests::fixture::lock_host();
    let mut t = Target {
        link: true,
        ..Default::default()
    };
    t.network(H(1000), H(1000), 1, 0.);
    assert_eq!(t.full_since(), 0);
    t.network(H(1106), H(1000), 2, 1000.);
    assert_eq!(t.full_since(), 2);
    t.network(H(1106), H(1000), 3, 2000.);
    assert_eq!(t.full_since(), 2);
    t.network(H(1000), H(1000), 3, 3100.);
    assert_eq!(t.full_since(), 4);
    let cap = t.find(CAP).unwrap();
    assert_eq!(
        (cap.at(1), cap.at(2), cap.at(3)),
        (Some(40.), Some(80.), Some(40.))
    );
}

#[test]
fn capacity_expires_on_timeout_slot_change_or_missing_device() {
    let _guard = crate::tests::fixture::lock_host();
    let mut target = Target::default();
    // Alternate fixture handles to simulate a change in installed capacity.
    assert_eq!(target.bandwidth(H(1000), 1, 0.), Some(40.));
    assert_eq!(target.bandwidth(H(1106), 1, 999.), Some(40.));
    assert_eq!(target.bandwidth(H(1106), 1, 1000.), Some(80.));
    assert_eq!(target.bandwidth(H(1000), 2, 1001.), Some(40.));
    assert_eq!(target.bandwidth(H(0), 2, 1002.), None);
    assert_eq!(target.bandwidth(H(1106), 2, 1003.), Some(80.));
}

pub fn minute(clock: &str, day: i32, previous: i32, loop_day: bool) -> Option<i32> {
    let (h, m) = clock.split_once(':')?;
    let time = h.trim().parse::<i32>().ok()? * 60 + m.get(..2)?.parse::<i32>().ok()?;
    if previous % 1440 >= 1380 {
        let prev = previous / 1440;
        if day == prev + 1 && time >= 1380
            || day == prev && !(60..1440).contains(&time) && !loop_day
        {
            return Some(previous);
        }
    }
    Some(day * 1440 + time)
}
fn list(link: bool) -> H {
    if link {
        // Keep the same logical budget even when the bridge reuses this list.
        charge();
        charge();
        H(unsafe { gd_links() })
    } else {
        H(unsafe { gd_devices() })
    }
}
fn controller(o: H, link: bool) -> H {
    o.get(if link {
        "controller"
    } else {
        "logic_controller"
    })
}
fn identify(o: H, c: H, link: bool) -> (String, String, String) {
    let name = o
        .get(if link {
            "link_descript"
        } else {
            "product_name"
        })
        .s();
    let hw = if link {
        name.clone()
    } else {
        c.get("hardware_address").s()
    };
    let addr = if link {
        name.clone()
    } else {
        c.get("nw_or_hw_addr").s()
    };
    let id = if hw.is_empty() || name.is_empty() {
        String::new()
    } else {
        format!("{}{}:{hw}{name}", if link { 'L' } else { 'D' }, hw.len())
    };
    (name, addr, id)
}
fn num(o: H, k: &str) -> Option<f64> {
    if o.0 == 0 {
        return None;
    }
    charge();
    let value = unsafe { gd_number(o.0, k.as_ptr(), k.len()) };
    value.is_finite().then_some(value)
}
fn ratio(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    Some(100. * a? / b.filter(|x| *x > 0.)?)
}
impl Target {
    pub fn resolve(&mut self) -> Option<(H, H)> {
        let o = list(self.link).at(self.index);
        if self.id == 0 || o.id() != self.id {
            return None;
        }
        let c = controller(o, self.link);
        if c.0 == 0 && !self.link {
            self.capacity = None;
            self.left = None;
            self.check_at = 0.;
            return None;
        }
        Some((o, c))
    }
    fn describe(&mut self, o: H, c: H) {
        let mut parts = Vec::new();
        let mut notes = Vec::new();
        if self.link {
            let mut outlet = o.get("outlet_a");
            if outlet.0 == 0 {
                outlet = o.get("outlet_b")
            }
            let medium = num(outlet, "link_type").unwrap_or(-1.) as i32;
            let mut title = match medium {
                0 => "Copper",
                1 => "Fiber",
                _ => "Tower Link",
            }
            .to_string();
            if medium >= 0 {
                let sizes = H(unsafe { gd_sizes(o.get("link_controller").0, medium) });
                let cap = num(o, "installed_nbw");
                for i in 0..sizes.len().min(16) {
                    let size = sizes.at(i);
                    if cap.is_some() && num(size, "link_installed_bw") == cap {
                        let grade = size.get("title").s();
                        if grade.to_lowercase().contains(&title.to_lowercase()) {
                            title = grade
                        } else {
                            title.push(' ');
                            title += &grade
                        }
                        break;
                    }
                }
            }
            parts.push(title);
            if let Some(cost) = num(o, "daily_cost") {
                parts.push(format!("Daily cost {}", fmt(Some(cost))));
            }
            match num(o, "active") {
                Some(0.) => parts.push("Inactive".into()),
                Some(1.) => notes.push("Link active".into()),
                _ => (),
            }
            if let Some(cost) = num(o, "setup_cost") {
                notes.push(format!("Setup cost {}", fmt(Some(cost))));
            }
        } else {
            if let Some(floor) = num(o, "current_floor_num").filter(|x| *x >= 0.) {
                parts.push(format!("Floor F{:03}", floor as i32));
            }
            if let Some(days) = num(o, "warranty_period_remaining") {
                let days = days.max(0.);
                let unit = if days == 1. { "day" } else { "days" };
                parts.push(format!("Warranty {days} {unit} left"));
            }
            match num(o, "condition") {
                Some(0.) => notes.push("No hardware fault reported".into()),
                Some(1.) => parts.push("Fault: General failure".into()),
                Some(2.) => parts.push("Fault: Overvoltage damage".into()),
                _ => (),
            }
            if let Some(day) = num(o, "asset_registration_day").filter(|x| *x >= 0.) {
                notes.push(format!("Registered on day {day}"));
            }
            let hw = c.get("hardware_address").s();
            if !hw.is_empty() {
                notes.push(format!("Hardware address {hw}"));
            }
        }
        self.info = parts.join(" | ");
        self.hint = notes.join("\n");
    }
    fn bandwidth(&mut self, device: H, slot: i32, ms: f64) -> Option<f64> {
        if device.0 == 0 {
            self.capacity = None;
            return None;
        }
        if let Some((cached_slot, until, value)) = self.capacity {
            if cached_slot == slot && ms < until {
                charge(); // Same logical pacing even when skipping a physical read.
                return Some(value);
            }
        }
        let cap = num(device, "installed_nbw");
        self.capacity = cap.filter(|v| *v > 0.).map(|v| (slot, ms + 1000., v));
        cap
    }
    fn network(&mut self, o: H, c: H, slot: i32, ms: f64) -> bool {
        let u = num(c, "nbw_used_last_tick");
        let cap = self.bandwidth(if self.link { o } else { c }, slot, ms);
        let cap = if self.link {
            cap.filter(|v| *v > 0.)
        } else {
            cap
        };
        if self.link && cap.is_some() {
            if let Some(previous) = self.find(CAP) {
                let old = previous.at(previous.last);
                if old.is_some_and(|v| v > 0.) && old != cap {
                    self.resize(slot, previous.last == slot);
                }
            }
        }
        let wasted = num(c, "nbw_wasted_last_tick");
        for (i, (key, value)) in [(BW, ratio(u, cap)), (TR, u), (CAP, cap), (WASTE, wasted)]
            .into_iter()
            .enumerate()
        {
            // Import can change order and eviction can shift every index.
            self.network_indices[i] = self.put_at(key, slot, value, self.network_indices[i]);
        }
        self.net = Some(slot);
        u.is_some_and(|v| v > 0.)
    }
    // A timer is only a wake-up hint. Confirm the wrap before reading counters.
    fn timer_wrapped(&mut self, c: H, ms: f64) -> bool {
        let timer = c.get("tick_timer");
        let left = num(timer, "time_left");
        let previous = self.left;
        let deadline = self.check_at;
        self.left = left;
        self.check_at = match left {
            Some(secs) if secs > 0. => ms + 1000. * secs,
            _ => f64::INFINITY,
        };
        let Some((now, old)) = left.zip(previous) else {
            return false;
        };
        if now <= 0. {
            return false;
        }
        if now > old + 0.00001 {
            return true;
        }
        // Sampling just after a short countdown can miss the rising edge.
        // Check whether a whole period fits the elapsed time and current phase.
        deadline > 0.
            && ms >= deadline
            && now != old
            && num(timer, "wait_time").is_some_and(|period| {
                period > 0. && now + (ms - deadline) / 1000. + 0.001 >= period
            })
    }
    fn forget(series: &mut [Series], name: &str) {
        if name.is_empty() {
            return;
        }
        for a in series {
            if matches!(a.key.strip_prefix(name), Some(" rx / min" | " tx / min")) {
                a.live = None
            }
        }
    }
    fn ports(&mut self, c: H, min: i32, budget: usize) {
        let ports = c.get("network_ports");
        let keys = ports.keys();
        let count = keys.len();
        self.capped |= count > 16;
        let n = count.min(16);
        for p in self.ports.iter().skip(n) {
            Self::forget(&mut self.series, &p.name);
        }
        self.ports.resize_with(n, Default::default);
        for _ in 0..n {
            if reads() + 6 >= budget {
                break;
            }
            let i = self.start % n;
            self.start = (i + 1) % n;
            let k = keys.at(i);
            let p = ports.item(k);
            let name = k.s();
            let stamp = p.get("up_timestamp");
            let stamp_number = stamp.num();
            let stamp_text = if stamp_number.is_none() {
                stamp.s()
            } else {
                String::new()
            };
            let up = num(p, "is_up") != Some(0.);
            let mut port = core::mem::take(&mut self.ports[i]);
            let same_name = port.name == name;
            if !same_name || port.keys[0].is_empty() {
                Self::forget(&mut self.series, &port.name);
                port.keys = [format!("{name} tx / min"), format!("{name} rx / min")];
                port.name = name;
            }
            let same = same_name
                && match (port.stamp, stamp_number) {
                    (Some(a), Some(b)) => a.to_bits() == b.to_bits(),
                    (None, None) => port.stamp_text == stamp_text,
                    (Some(a), None) => a.to_string() == stamp_text,
                    (None, Some(b)) => port.stamp_text == b.to_string(),
                };
            port.stamp = stamp_number;
            port.stamp_text = stamp_text;
            for j in 0..2 {
                let key = &port.keys[j];
                let v = num(
                    p,
                    if j == 0 {
                        "total_tx_since_up"
                    } else {
                        "total_rx_since_up"
                    },
                )
                .filter(|_| up);
                let previous = core::mem::replace(&mut port.counts[j], v);
                if let (true, Some(a), Some(b)) = (same, previous, v) {
                    if b >= a && min == port.min {
                        port.counts[j] = Some(a);
                        continue;
                    }
                    if b >= a && min > port.min {
                        self.put(key, min / 5, Some((b - a) / (min - port.min) as f64));
                        continue;
                    }
                }
                if let Some(a) = self.series.iter_mut().find(|a| &a.key == key) {
                    a.live = None;
                }
            }
            port.min = min;
            self.ports[i] = port;
        }
    }
    fn extras(
        &mut self,
        obj: H,
        kind: &str,
        prefix: &str,
        slot: i32,
        fields: &mut BTreeMap<String, (usize, Vec<String>)>,
        quick: bool,
    ) {
        let (pos, keys) = fields.entry(kind.into()).or_default();
        if *pos < 320 && reads() < 100 {
            let props = obj.get("@props");
            let n = props.len().min(320);
            for i in *pos..n.min(*pos + 32) {
                let key = props.at(i).get("name").s();
                if ["load", "usage", "last_tick", "utiliz", "processed"]
                    .iter()
                    .any(|s| key.contains(s))
                    && !matches!(
                        key.as_str(),
                        "cpu_load"
                            | "current_load"
                            | "nbw_used_last_tick"
                            | "nbw_wasted_last_tick"
                            | "produced_last_tick"
                            | "process_load"
                    )
                    && num(obj, &key).is_some()
                {
                    keys.push(key);
                }
            }
            *pos = if *pos + 32 >= n { 320 } else { *pos + 32 };
        }
        if !quick {
            for k in keys.iter() {
                if reads() > 208 {
                    break;
                }
                self.put(&format!("{prefix}{k}"), slot, num(obj, k));
            }
        }
    }
    fn sample(
        &mut self,
        o: H,
        c: H,
        min: i32,
        quick: bool,
        fields: &mut BTreeMap<String, (usize, Vec<String>)>,
    ) -> bool {
        let slot = min / 5;
        let mut changed = false;
        // A detail pass replaces the live row, including quick program-only
        // passes. Network observations and rotating port rates age separately.
        for s in &mut self.series {
            if !matches!(s.key.as_str(), BW | TR | CAP | WASTE) && !s.key.ends_with(" / min") {
                s.live = None;
            }
        }
        if self.info.is_empty() {
            self.describe(o, c)
        }
        if !quick {
            if self.link {
                for (k, field) in [
                    ("Link average ratio", "average_load_ratio"),
                    ("Link peak ratio", "peak_load_ratio"),
                    ("Link day high", "highest_nbw_for_day"),
                    ("Link average / tick", "average_bw_per_tick"),
                ] {
                    self.put(
                        k,
                        slot,
                        num(o, field).filter(|v| k != "Link average / tick" || *v >= 0.),
                    );
                }
            }
            for (key, max, percent, a, b) in [
                (
                    "Device cpu_load",
                    "Device total_cpu_capacity",
                    "CPU allocation %",
                    "cpu_load",
                    "total_cpu_capacity",
                ),
                (
                    "Memory used",
                    "Memory capacity",
                    "Memory %",
                    "used_memory",
                    "total_mem_capacity",
                ),
            ] {
                let (x, y) = (num(c, a), num(c, b));
                self.put(key, slot, x);
                self.put(max, slot, y);
                self.put(percent, slot, ratio(x, y));
            }
            self.put("Device current_load", slot, num(c, "current_load"));
            self.extras(c, "controller", "Device ", slot, fields, false);
        }
        let programs = c.get("running_programs");
        let count = programs.len();
        if programs.0 != 0 {
            self.put("Running programs", slot, Some(count as f64));
        }
        self.capped |= count > 12;
        let mut ps = core::mem::take(&mut self.programs);
        changed |= ps.len() != count.min(12);
        ps.resize_with(count.min(12), Program::default);
        for i in 0..count.min(12) {
            let p = programs.at(i);
            let release = p.get("release_name").s();
            let nth = 1 + ps[..i]
                .iter()
                .filter(|v: &&Program| v.release == release)
                .count();
            let program = &mut ps[i];
            let mut cpu = None;
            if program.ordinal != nth || program.release != release {
                changed = true;
                program.ordinal = nth;
                program.prefix = format!("{release} [{nth}] ");
                program.keys = Program::metric_keys(&program.prefix);
                program.name = if nth > 1 {
                    format!("{release} #{nth}")
                } else {
                    release.clone()
                };
                program.release = release;
                program.cost = ["cpu_load", "gpu_load", "stack_size", "install_size"]
                    .iter()
                    .filter_map(|k| {
                        let value = num(p, k);
                        if *k == "cpu_load" {
                            cpu = Some(value);
                        }
                        value
                    })
                    .sum();
            }
            let load = num(p, "process_load");
            let output = num(p, "produced_last_tick");
            let rate = output
                .and_then(|_| num(p, "produce_factor"))
                .filter(|&v| v > 0. && num(p, "require_user_traffic") != Some(1.));
            self.put(&program.keys[0], slot, load);
            self.put(&program.keys[1], slot, output);
            self.put(&program.keys[2], slot, ratio(output, rate));
            if !quick {
                let value = match cpu {
                    Some(value) => {
                        charge();
                        value
                    }
                    _ => num(p, "cpu_load"),
                };
                self.put(&program.keys[3], slot, value);
            }
            self.extras(p, &program.release, &program.prefix, slot, fields, quick);
            changed |= (program.load, program.out, program.rate)
                != (load.is_some(), output.is_some(), rate);
            program.load = load.is_some();
            program.out = output.is_some();
            program.rate = rate;
        }
        self.programs = ps;
        if !quick {
            let stack = c.get("use_stack");
            let keys = stack.keys();
            let n = keys.len();
            self.capped |= n > 12;
            for i in 0..n.min(12) {
                let k = keys.at(i);
                self.put(&format!("USE {}", k.s()), slot, stack.item(k).num());
            }
            self.ports(c, min, 220);
            self.full = Some(slot);
        }
        self.detail = Some(slot);
        changed
    }
}
impl App {
    pub fn inspect_target(&mut self, id: u64) {
        if let Some(t) = self.targets.get_mut(&id) {
            if let Some((o, c)) = t.resolve() {
                t.describe(o, c)
            }
        }
    }
    pub(super) fn inventory(&mut self) {
        let scan = self.scan.as_mut().unwrap();
        let arr = list(scan.link);
        if arr.0 == 0 && (!scan.link || scan.misses < 3) {
            scan.misses = scan.misses.saturating_add(1);
            return;
        }
        let n = arr.len();
        for _ in 0..6 {
            if scan.index >= n {
                break;
            }
            let index = scan.index;
            scan.index += 1;
            let o = arr.at(index);
            let link = scan.link;
            let c = controller(o, link);
            let kind = if link {
                5
            } else {
                match num(o, "device_hardware_class").unwrap_or_default() as i32 {
                    1 => 3,
                    2 => 2,
                    4 => 4,
                    7 => 6,
                    _ => 1,
                }
            };
            if !link && c.0 == 0 {
                let id = o.id();
                if self
                    .targets
                    .get(&id)
                    .is_some_and(|old| !old.link && old.kind == kind)
                {
                    scan.offline.push((id, index));
                }
                continue;
            }
            if !link && kind != 2 && kind != 6 && num(c, "installed_nbw").unwrap_or_default() <= 0.
            {
                continue;
            }
            let id = o.id();
            if id == 0 {
                continue;
            }
            let (name, mut addr, identity) = identify(o, c, link);
            if addr.is_empty() {
                addr = format!("#{}", index + 1)
            }
            scan.items.push(Target {
                id,
                index,
                link,
                kind,
                name,
                addr,
                identity,
                ..Default::default()
            });
        }
        if scan.index < n {
            return;
        }
        if !scan.link {
            scan.link = true;
            scan.misses = 0;
            scan.index = 0;
            return;
        }
        let Scan { items, offline, .. } = self.scan.take().unwrap();
        let mut new = BTreeMap::new();
        let mut servers = vec![];
        let mut others = vec![];
        for mut t in items {
            if new.contains_key(&t.id) {
                continue;
            }
            if let Some(mut old) = self.targets.remove(&t.id) {
                if old.link == t.link
                    && old.kind == t.kind
                    && (t.name.is_empty() || old.name.is_empty() || old.name == t.name)
                    && (t.identity.is_empty()
                        || old.identity.is_empty()
                        || old.identity == t.identity)
                {
                    if !t.name.is_empty() {
                        old.name = t.name;
                    }
                    old.capacity = None;
                    old.addr = t.addr;
                    old.index = t.index;
                    if !t.identity.is_empty() {
                        old.identity = t.identity;
                    }
                    t = old;
                }
            }
            if t.kind == 6 {
                servers.push(t.id)
            } else {
                others.push(t.id)
            }
            new.insert(t.id, t);
        }
        let n = new.len();
        // Keep history for devices still present but omit them from the sweep
        // until a later scan finds their controllers again.
        for (id, index) in offline {
            if let Some(mut old) = self.targets.remove(&id) {
                old.index = index;
                old.capacity = None;
                old.left = None;
                old.check_at = 0.;
                new.insert(id, old);
            }
        }
        self.targets = new;
        self.order = vec![0; n];
        for (i, &id) in servers.iter().enumerate() {
            self.order[i * n / servers.len()] = id;
        }
        let mut other = others.into_iter();
        for id in &mut self.order {
            if *id == 0 {
                *id = other.next().unwrap();
            }
        }
        self.index();
        self.ui.refresh = true;
        if !self.targets.contains_key(&self.ui.target) {
            self.ui.target = 0;
            if matches!(self.ui.mode, 1 | 2) {
                self.browse(0);
            }
        }
        if !self.targets.contains_key(&self.ui.pin) {
            self.ui.pin = 0;
        }
        self.retry = self.tick
            + if n == 0 {
                30
            } else if self.targets.len() > n || self.ids.len() < n {
                120
            } else if self.waiting.is_empty() {
                3600
            } else {
                900
            };
        if n > 0 {
            log(&format!(
                "inventory {n} targets • {} servers • {} identities",
                servers.len(),
                self.ids.len()
            ));
        }
    }
    pub(super) fn sample_network(&mut self, id: u64) -> Option<(u64, H, H, usize)> {
        if self.jobs.contains(&id) {
            return None;
        }
        let focus = self.ui.target == id || self.ui.pin == id;
        let Some(t) = self.targets.get_mut(&id) else {
            return None;
        };
        let by_slot = self.fast && !focus;
        if t.net == Some(self.slot) && (by_slot || self.clock_ms < t.check_at) {
            return None;
        }
        let before = reads();
        let Some((o, c)) = t.resolve() else {
            self.scan();
            return None;
        };
        let cost = reads() - before;
        let wrapped = if by_slot {
            false
        } else {
            self.timer_checks += 1;
            t.timer_wrapped(c, self.clock_ms)
        };
        if t.net != Some(self.slot) || wrapped {
            if t.network(o, c, self.slot, self.clock_ms) {
                self.nonzero += 1;
            }
            self.observed += 1;
            if focus {
                self.jobs.push_front(id)
            } else if t.kind == 6
                && (t.detail != Some(self.slot) || self.jobs.is_empty() && self.passes % 4 == 0)
            {
                if t.detail != Some(self.slot) {
                    let at = self
                        .jobs
                        .iter()
                        .position(|j| {
                            *j != self.ui.target
                                && *j != self.ui.pin
                                && self.targets.get(j).is_some_and(|x| x.kind != 6)
                        })
                        .unwrap_or(self.jobs.len());
                    self.jobs.insert(at, id);
                } else {
                    self.jobs.push_back(id)
                }
            }
        }
        Some((id, o, c, cost))
    }
    fn work(&mut self) {
        if self.scan.is_some() {
            self.inventory();
        }
        let n = self.order.len();
        if n == 0 {
            return;
        }
        if self.last_slot != Some(self.slot) {
            #[cfg(game_profile)]
            if let Some(prev) = self.last_slot {
                if prev > self.baseline.3 / 5 && self.slot > prev {
                    self.coverage.0 += self.order.len() * (self.slot - prev) as usize;
                    self.coverage.1 += self
                        .targets
                        .values()
                        .filter(|t| t.net == Some(prev))
                        .count();
                    self.coverage.2 += self
                        .targets
                        .values()
                        .filter(|t| t.detail == Some(prev))
                        .count();
                }
            }
            self.fast = self.last_slot.is_some_and(|s| {
                self.slot > s + 1 || self.sweep.saturating_sub(self.start as usize) < n
            });
            self.last_slot = Some(self.slot);
            self.start = self.sweep as u64;
        }
        // Only this callback can reuse the handles checked by resolve().
        let mut resolved = [None; 6];
        if reads() < 128 {
            for entry in resolved.iter_mut().take(n) {
                let id = self.order[self.sweep % n];
                self.sweep += 1;
                *entry = self.sample_network(id);
            }
        }
        if self.jobs.len() < 4 {
            for _ in 0..6.min(n) {
                let id = self.order[self.background % n];
                self.background += 1;
                let t = &self.targets[&id];
                if t.net.is_some() && t.detail != Some(self.slot) && !self.jobs.contains(&id) {
                    self.jobs.push_back(id);
                    break;
                }
            }
        }
        if reads() < 100 || self.passes % 4 == 0 && reads() < 150 {
            if let Some(id) = self.jobs.pop_front() {
                if let Some(t) = self.targets.get_mut(&id) {
                    let cached = resolved.iter().flatten().find(|entry| entry.0 == id);
                    let pair = if let Some(&(_, o, c, cost)) = cached {
                        // Preserve pacing and detail limits in logical reads.
                        unsafe {
                            READS += cost;
                        }
                        Some((o, c))
                    } else {
                        t.resolve()
                    };
                    if let Some((o, c)) = pair {
                        if t.net != Some(self.slot) {
                            if !self.fast || id == self.ui.target || id == self.ui.pin {
                                self.timer_checks += 1;
                                t.timer_wrapped(c, self.clock_ms);
                            }
                            if t.network(o, c, self.slot, self.clock_ms) {
                                self.nonzero += 1
                            }
                            self.observed += 1;
                        }
                        let quick = (self.fast || t.full == Some(self.slot))
                            && t.kind == 6
                            && id != self.ui.target
                            && id != self.ui.pin
                            && t.full.is_some_and(|s| self.slot - s < 4);
                        if id == self.ui.target && t.detail != Some(self.slot) {
                            t.describe(o, c)
                        }
                        self.details += 1;
                        if t.sample(o, c, self.minute, quick, &mut self.fields) {
                            if id == self.ui.target {
                                self.ui.order.clear()
                            }
                            self.ui.refresh |= self.settings.programs;
                        }
                    } else {
                        self.scan();
                    }
                }
            }
        }
    }
    pub fn tick(&mut self, ms: f64) {
        #[cfg(idle_encoding)]
        let replaying = !self.payload.is_empty() || !self.late.is_empty();
        #[cfg(idle_encoding)]
        {
            // Budget throttling alone does not mean the collector has caught up.
            self.defer_pack = replaying
                || !(self.paused || (ms + 0.001 < self.next && self.idle_until_sample(ms)));
        }
        self.tick += 1;
        if self.tick % 600 == 0 {
            let n = self
                .targets
                .values()
                .filter(|t| t.net == Some(self.slot))
                .count();
            log(&format!(
                "tick {} min {} • {}/{} in slot • {} reads • {} network ({} nonzero) • {} queued",
                self.tick,
                self.minute,
                n,
                self.targets.len(),
                self.read_sum,
                self.observed,
                self.nonzero,
                self.jobs.len()
            ));
        }
        if self.last_slot.is_some() {
            self.replay();
        }
        if self.paused || ms + 0.001 < self.next {
            return;
        }
        unsafe { READS = 0 }
        let clock = H(1).get("game_time_str").s();
        let Some(day) = num(H(1), "n_days") else {
            return;
        };
        let Some(now) = minute(
            &clock,
            day as i32,
            self.minute,
            self.minute % 1440 >= 1380 && num(H(1), "loop_day") == Some(1.),
        ) else {
            return;
        };
        // During startup the empty world may briefly report a later day.
        // No history has been applied yet, so keep the original import intact.
        if now < self.minute
            && !(self.targets.is_empty() && self.last_slot.is_none() && !self.payload.is_empty())
        {
            let settings = core::mem::take(&mut self.settings);
            *self = Self {
                settings,
                ..Default::default()
            };
            self.scan();
        }
        if self.session_minute.is_none() || now < self.minute {
            self.session_minute = Some(now);
        }
        self.minute = now;
        self.slot = now / 5;
        if self.tick >= self.retry && self.scan.is_none() {
            self.scan()
        }
        self.clock_ms = ms;
        let speed = num(H(1), "time_mult");
        if self.speed != speed {
            self.speed = speed;
            self.wake_ms = 0.;
            for t in self.targets.values_mut() {
                t.check_at = 0.;
            }
        }
        let clock_reads = reads();
        // Once the whole fleet is current, leave the bridge alone until a
        // device is due, a slot rolls over or explicit work arrives.
        let resting = self.scan.is_none()
            && self.jobs.is_empty()
            && self.last_slot == Some(self.slot)
            && self.clock_ms < self.wake_ms;
        if !resting {
            self.work();
        }
        let idle = reads() == clock_reads;
        if !idle {
            self.passes += 1;
            self.wake_ms = 0.;
        } else if !resting && self.jobs.is_empty() && self.scan.is_none() {
            // Offline targets keep their history but have no pending observations.
            self.wake_ms = self
                .order
                .iter()
                .map(|id| {
                    let t = &self.targets[id];
                    if t.detail != Some(self.slot) || t.net != Some(self.slot) {
                        0.
                    } else if self.fast && t.id != self.ui.target && t.id != self.ui.pin {
                        f64::INFINITY
                    } else {
                        t.check_at
                    }
                })
                .fold(f64::INFINITY, f64::min);
        }

        #[cfg(idle_encoding)]
        {
            self.defer_pack = replaying || !idle || !self.idle_until_sample(ms);
        }
        self.last_reads = reads();
        self.read_sum += self.last_reads;
        // Keep fractional credit but never bank a whole poll across a stall.
        if self.next + 1000. / 60. <= ms + 0.001 {
            self.next = ms;
        }
        let budget = BUDGETS[self.settings.budget];
        let hz = if self.wake_ms > ms && speed.is_some_and(|v| v > 0. && v <= 0.25) {
            10.
        } else if budget >= 4000 {
            60.
        } else {
            30.
        };
        self.next += (1000. * self.last_reads as f64 / budget as f64).max(1000. / hz);
    }
    #[cfg(idle_encoding)]
    fn idle_until_sample(&self, ms: f64) -> bool {
        self.scan.is_none()
            && self.jobs.is_empty()
            && self.last_slot == Some(self.slot)
            && self.wake_ms > ms
    }
    pub fn flush_dirty(&mut self) {
        #[cfg(idle_encoding)]
        if self.defer_pack {
            return;
        }
        let n = self.order.len();
        // Export always finishes outstanding records. Limit speculative work
        // while sampling churns through the same charts every few frames.
        let limit = if BINARY && !self.paused { 2 } else { 12 };
        let mut dirty = 0;
        for _ in 0..n.min(8) {
            let id = self.order[self.pack_cursor % n];
            let series = &mut self.targets.get_mut(&id).unwrap().series;
            while self.pack_series < series.len() && dirty < limit {
                let a = &mut series[self.pack_series];
                if a.packed.is_empty() {
                    a.pack();
                    #[cfg(all(test, idle_encoding))]
                    {
                        self.prepared += 1;
                    }
                    dirty += 1
                }
                self.pack_series += 1;
            }
            if self.pack_series >= series.len() {
                self.pack_series = 0;
                self.pack_cursor += 1;
            }
            if dirty == limit {
                break;
            }
        }
    }
}

#[cfg(test)]
#[path = "perf.rs"]
mod perf;
