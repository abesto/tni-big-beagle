//! UI behavior from the Lua suite, at the Rust → Godot drawing boundary.
use super::*;

use crate::tests::fixture::{clear_view, lock_host, FIELDS, FIT, LINES, WIDTH};

const MINUTE: i32 = 16 * 1440 + 720;
const SLOT: i32 = MINUTE / 5;
const RX: &str = "port1 rx / min";
const TX: &str = "port1 tx / min";

fn device(id: u64, kind: usize, readings: &[(&str, f64)]) -> Target {
    let mut t = Target {
        id,
        kind,
        link: kind == 5,
        name: if kind == 5 {
            "Link".into()
        } else {
            format!("R{id}")
        },
        addr: format!("@{id}"),
        ..Default::default()
    };
    for &(k, v) in readings {
        t.put(k, SLOT, Some(v));
    }
    t
}
fn host() -> Target {
    device(5, 6, &[(TR, 8.), (CAP, 40.), (BW, 20.)])
}
fn link() -> Target {
    device(10, 5, &[(TR, 8.), (CAP, 80.), (BW, 10.)])
}
fn app(devices: Vec<Target>) -> App {
    let mut a = App {
        minute: MINUTE,
        slot: SLOT,
        ..Default::default()
    };
    for t in devices {
        a.targets.insert(t.id, t);
    }
    a.ui.refresh = true;
    query("");
    a
}
fn add_program(t: &mut Target, release: &str, cost: f64, load: Option<f64>, output: Option<f64>) {
    let n = 1 + t.programs.iter().filter(|p| p.release == release).count();
    let prefix = format!("{release} [{n}] ");
    let name = if n == 1 {
        release.into()
    } else {
        format!("{release} #{n}")
    };
    t.put(&format!("{prefix}process_load"), SLOT, load);
    t.put(&format!("{prefix}output %"), SLOT, output.map(|v| 5. * v));
    t.put(&format!("{prefix}produced_last_tick"), SLOT, output);
    t.programs.push(Program {
        keys: Program::metric_keys(&prefix),
        release: release.into(),
        name,
        prefix,
        ordinal: n,
        cost,
        load: load.is_some(),
        out: output.is_some(),
        rate: output.map(|_| 20.),
        ..Default::default()
    });
}
fn draw(a: &mut App) {
    clear_view();
    a.render();
}
fn press(a: &mut App, action: i32) {
    a.action(action);
    draw(a);
}
fn text(slot: i32) -> String {
    FIELDS.with_borrow(|f| f[&slot].0.clone())
}
fn tip(slot: i32) -> String {
    FIELDS.with_borrow(|f| f[&slot].1.clone())
}
fn visible(slot: i32) -> bool {
    FIELDS.with_borrow(|f| f.contains_key(&slot))
}
fn strokes(card: i32, color: u32) -> Vec<(i32, i32, i32, i32, i32)> {
    LINES.with_borrow(|lines| {
        lines
            .iter()
            .filter(|s| s.0 == card && s.6 == color)
            .map(|&(_, x, y, w, h, weight, _)| (x, y, w, h, weight))
            .collect()
    })
}

#[test]
fn link_capacity_steps_and_session_start() {
    let _guard = lock_host();
    let mut t = device(10, 5, &[]);
    for (age, cap, pct) in [
        (4, 40., 120.),
        (3, 40., 100.),
        (2, 80., 20.),
        (0, 80., 100.),
    ] {
        t.put(CAP, SLOT - age, Some(cap));
        t.put(BW, SLOT - age, Some(pct));
        t.put(TR, SLOT - age, Some(cap * pct / 100.));
    }
    t.resize(SLOT - 2, false);
    let (v, _, full, n, coverage) = cells(&t, None, SLOT, 12, false);
    assert_eq!(
        (v[3], v[4], full, n, coverage),
        (Some(120.), Some(1.), 1, 2, 4)
    );
    assert_eq!(cells(&t, None, SLOT, 1, false).3, 1);
    let mut a = app(vec![t]);
    a.choose(10, TR.into());
    a.session_minute = Some(MINUTE - 9);
    draw(&mut a);
    assert_eq!(
        strokes(0, RED),
        vec![(0, 44, 720, 0, 1), (720, 44, 0, -42, 1), (720, 2, 48, 0, 1)]
    );
    assert_eq!(strokes(0, SKY), vec![(723, 2, 0, 83, 1)]);
    assert!(tip(485).contains("Session start D16 11:51"));
    assert!(tip(485).contains("Capacity changed to 80"));
    a.settings.bin = 2;
    a.session_minute = Some(MINUTE - 480);
    draw(&mut a);
    assert!(strokes(0, SKY).is_empty());
    assert_eq!(strokes(0, RED)[1].0, 744);
    let t = a.targets.get_mut(&10).unwrap();
    t.put(CAP, SLOT, Some(20.));
    t.resize(SLOT, true);
    assert_eq!(cells(t, None, SLOT, 12, false).3, 0);
    draw(&mut a);
    assert_eq!(strokes(0, RED).last().unwrap().1, 65);
}

#[test]
fn chart_scale_styles_and_gaps() {
    let _guard = lock_host();
    let mut t = host();
    for (age, v) in [(4, 0.), (3, 10.), (2, 5.), (0, 3.)] {
        t.put("trace", SLOT - age, Some(v));
    }
    for age in (0..48).rev() {
        t.put("dense", SLOT - age, Some((age % 2) as f64));
    }
    let mut a = app(vec![t]);
    a.choose(5, "trace".into());
    draw(&mut a);
    assert_eq!(text(34), "Auto");
    let bars = strokes(0, SEA);
    assert_eq!(bars.len(), 4);
    assert_eq!(bars[0].4, 2); // Minimum visible mark before Godot scales the layer.
    press(&mut a, 34);
    assert_eq!(text(34), "Bars");
    assert_eq!(strokes(0, SEA), bars);
    press(&mut a, 34);
    assert_eq!(text(34), "Lines");
    let lines = strokes(0, SEA);
    assert_eq!(lines.len(), 6);
    assert!(lines[1].3 < 0 && lines[3].3 > 0);
    assert_eq!(lines.last().unwrap().2, 3);
    press(&mut a, 34);
    assert_eq!(text(34), "Steps");
    let steps = strokes(0, SEA);
    assert_eq!(steps.iter().filter(|s| s.2 == 0).count(), 2);
    assert!(steps.iter().all(|s| s.0 != 46 * 16));
    assert_eq!(steps.last().unwrap().2, 16);
    a.choose(5, "dense".into());
    draw(&mut a);
    assert_eq!(strokes(0, SEA).iter().filter(|s| s.2 == 0).count(), 47);
    press(&mut a, 34);
    assert_eq!(strokes(0, SEA).len(), 48);
}

#[test]
fn chart_scale_axes_and_nominal() {
    let _guard = lock_host();
    let mut t = host();
    t.put("custom", SLOT, Some(0.25));
    add_program(&mut t, "dns", 1., None, Some(15.));
    let mut a = app(vec![t, link()]);
    a.choose(5, TR.into());
    for (start, mid) in [
        ("D16 08:05", "D16 10:05"),
        ("D16 04:05", "D16 08:05"),
        ("D15 12:05", "D16 00:05"),
    ] {
        draw(&mut a);
        assert_eq!((text(397), text(398)), (start.into(), mid.into()));
        assert_eq!(text(399), "D16 12:00");
        a.action(33);
    }
    a.minute += 2;
    draw(&mut a);
    assert_eq!(text(399), "D16 12:02");
    assert_eq!(text(392), "Nominal 40");
    assert!(text(394).ends_with("0 - 40"));
    a.targets.get_mut(&5).unwrap().put(TR, SLOT, Some(48.));
    draw(&mut a);
    assert!(text(394).ends_with("0 - 48"));
    assert_eq!(strokes(0, SEA)[0].1, 2);
    assert_eq!(strokes(0, RED)[0].1, 16);
    a.ui.pin = 10;
    draw(&mut a);
    assert!(text(396).contains("Nominal 80"));
    assert!(text(394).ends_with("0 - 80"));
    assert_eq!(strokes(0, RED)[0].1, 44);
    assert!(strokes(0, LILAC).iter().any(|s| s.1 == 2 && s.2 == 768));
    press(&mut a, 34);
    let bar = strokes(0, SEA)[0];
    assert!(bar.0 + bar.2 < strokes(0, LILAC)[0].0);
    a.ui.pin = 0;
    a.targets.get_mut(&5).unwrap().put(BW, SLOT, Some(120.));
    a.choose(5, BW.into());
    draw(&mut a);
    assert_eq!(text(392), "Nominal 100%");
    assert!(text(394).ends_with("0 - 120%"));
    a.choose(5, "custom".into());
    draw(&mut a);
    assert!(!visible(392) && strokes(0, RED).is_empty());
    assert!(text(394).ends_with("0 - 0.250"));
    a.choose(5, "dns [1] produced_last_tick".into());
    draw(&mut a);
    assert_eq!(text(392), "Nominal 20");
    let t = a.targets.get_mut(&5).unwrap();
    t.programs[0].rate = None;
    draw(&mut a);
    assert!(!visible(392) && text(394).ends_with("0 - 15"));
    for i in 1..=7 {
        add_program(
            a.targets.get_mut(&5).unwrap(),
            &format!("program {i}"),
            i as f64,
            Some(7.),
            None,
        );
    }
    a.choose(5, "program 1 [1] process_load".into());
    draw(&mut a);
    assert!(!visible(392) && text(394).ends_with("0 - 7"));
    assert_eq!(
        a.ui.order,
        [
            "program 1 [1] process_load",
            TR,
            "program 7 [1] process_load",
            "program 6 [1] process_load",
            "program 5 [1] process_load"
        ]
    );
}

#[test]
fn program_visibility() {
    let _guard = lock_host();
    let mut t = host();
    let mut other = device(42, 6, &[]);
    for target in [&mut t, &mut other] {
        add_program(target, "dns", 1., Some(13.), Some(15.));
    }
    add_program(&mut t, "dns", 1., Some(13.), Some(15.));
    add_program(&mut t, "dns-lite", 1., None, Some(1.));
    let mut a = app(vec![t, other]);
    press(&mut a, 8);
    assert_eq!(a.ui.total, 4);
    assert!(text(46).contains("2 hosts"));
    press(&mut a, 19);
    assert_eq!(a.ui.total, 2);
    query("DNS");
    draw(&mut a);
    assert_eq!(text(102), "dns");
    press(&mut a, 100);
    assert_eq!(text(103), "Hidden");
    press(&mut a, 31);
    assert!(text(46).contains("1 hosts"));
    assert_eq!(text(19), "Hidden 1");
    press(&mut a, 17);
    press(&mut a, 18);
    assert_eq!(a.ui.total, 1);
    assert!(text(102).starts_with("dns-lite"));
    assert!(a.targets[&42].find("dns [1] output %").is_some());
    a.targets.clear();
    press(&mut a, 19);
    assert_eq!(a.ui.total, 1);
    assert_eq!(text(102), "dns");
    press(&mut a, 100);
    press(&mut a, 31);
    assert!(a.settings.hidden.is_empty());
}

#[test]
fn chart_order() {
    let _guard = lock_host();
    let mut a = app(vec![
        device(5, 2, &[(BW, 20.), (TX, 10.), (RX, 5.)]),
        device(10, 5, &[(TX, 150.), (BW, 10.)]),
    ]);
    press(&mut a, 1);
    press(&mut a, 100);
    assert_eq!(a.ui.order, [BW, TX]);
    let t = a.targets.get_mut(&5).unwrap();
    t.put(RX, SLOT, Some(90.));
    t.put(TX, SLOT, Some(1.));
    t.put("port2 tx / min", SLOT, Some(120.));
    draw(&mut a);
    assert_eq!(a.ui.order, [BW, TX, "port2 tx / min"]);
    assert_eq!(text(402), "0 - 90");
    assert!(text(403).starts_with("RX 90 "));
    assert!(text(404).starts_with("TX 1 ") && text(404).contains("Peak* 10"));
    assert!(text(413).starts_with("RX --"));
    assert!(strokes(1, SEA)[0].1 < strokes(1, GOLD)[0].1);
    assert!(strokes(1, RED).is_empty());
    let before = tip(535);
    assert!(before.contains("RX") && before.contains("TX"));
    a.minute += 1;
    draw(&mut a);
    assert_ne!(tip(535), before);
    press(&mut a, 33);
    assert!(tip(404).contains("1/96 slots"));
    press(&mut a, 32);
    press(&mut a, 37);
    for (n, v) in [(3, 200.), (4, 300.)] {
        a.targets
            .get_mut(&5)
            .unwrap()
            .put(&format!("port{n} tx / min"), SLOT, Some(v));
        draw(&mut a);
    }
    assert_eq!(a.ui.order[1], TX);
    assert_eq!(a.ui.order[4], "port4 tx / min");
    press(&mut a, 31);
    a.choose(5, BW.into());
    draw(&mut a);
    assert_eq!(a.ui.order[1], "port4 tx / min");
    a.choose(5, RX.into());
    a.ui.pin = 10;
    draw(&mut a);
    assert_eq!(text(392), "0 - 150");
    assert_eq!(text(60), "TX 150");
    assert!(strokes(0, LILAC).is_empty());
    assert_eq!(strokes(0, PINK)[0].2, 16);
    press(&mut a, 34);
    let bar = strokes(0, GOLD)[0];
    assert!(bar.0 + bar.2 < strokes(0, PINK)[0].0);
    assert_eq!(strokes(0, PINK)[0].0, 47 * 16 + 10);
    a.choose(5, BW.into());
    draw(&mut a);
    assert!(!visible(60));
    assert!(!strokes(0, RED).is_empty());
    a.targets.get_mut(&5).unwrap().series.clear();
    a.choose(5, TR.into());
    draw(&mut a);
    assert!(a.ui.order.is_empty() && !visible(395));
    a.targets.get_mut(&5).unwrap().put(RX, SLOT, Some(42.));
    draw(&mut a);
    assert_eq!(a.ui.key, RX);
    a.targets.get_mut(&5).unwrap().put(BW, SLOT, Some(20.));
    draw(&mut a);
    assert_eq!(a.ui.order, [RX]);
    a.choose(5, TX.into());
    draw(&mut a);
    assert_eq!(a.ui.key, RX);
    assert_eq!(text(392), "0 - 150");
}

#[test]
fn pin_fallback() {
    let _guard = lock_host();
    let mut a = app(vec![device(5, 2, &[(RX, 42.)]), link()]);
    a.choose(5, RX.into());
    press(&mut a, 35);
    press(&mut a, 31);
    query("link");
    draw(&mut a);
    press(&mut a, 100);
    assert_eq!((a.ui.target, a.ui.pin), (10, 5));
    assert_eq!(a.ui.order[0], TR);
    assert!(text(396).contains("No series"));
    a.targets.get_mut(&10).unwrap().put(RX, SLOT, Some(23.));
    draw(&mut a);
    assert_eq!(a.ui.order[0], RX);
    assert!(visible(60));
    assert_eq!(text(392), "0 - 42");
    press(&mut a, 31);
    assert_eq!(a.ui.text, "link");
}

#[test]
fn network_order() {
    let _guard = lock_host();
    let mut a = app(vec![
        device(2, 2, &[(TR, 4.), (BW, 10.)]),
        device(3, 3, &[(TR, 10.), (BW, 25.)]),
        link(),
    ]);
    for (filter, id) in [(12, 2), (13, 3), (15, 10)] {
        press(&mut a, filter);
        press(&mut a, 100);
        assert_eq!(a.ui.target, id);
        assert_eq!(a.ui.order, [TR]);
        a.ui.key = BW.into();
        draw(&mut a);
        assert_eq!(a.ui.order, [BW]);
        press(&mut a, 31);
    }
}

#[test]
fn server_order() {
    let _guard = lock_host();
    let mut t = host();
    for (name, cost, load) in [
        ("small", 3., Some(100.)),
        ("middle", 6., Some(0.)),
        ("large", 7., None),
        ("tie", 6., Some(20.)),
    ] {
        add_program(&mut t, name, cost, load, Some(1.));
    }
    let mut a = app(vec![t]);
    a.choose(5, TR.into());
    for _ in 0..2 {
        draw(&mut a);
        assert_eq!(
            a.ui.order,
            [
                TR,
                "large [1] output %",
                "middle [1] process_load",
                "tie [1] process_load",
                "small [1] process_load"
            ]
        );
        assert_eq!(a.targets[&5].programs[0].release, "small");
    }
    a.targets.get_mut(&5).unwrap().programs.truncate(2);
    a.ui.order.clear(); // worker invalidates the ranking on a changed program list
    draw(&mut a);
    assert_eq!(
        a.ui.order,
        [TR, "middle [1] process_load", "small [1] process_load"]
    );
    a.ui.key = BW.into();
    draw(&mut a);
    assert_eq!(a.ui.order[0], BW);
    assert!(!a.ui.order.iter().any(|k| k == TR));
}

#[test]
fn dashboard_colors_and_coverage() {
    assert_eq!(pct(Some(99.99)), ">99%");
    assert_eq!(pct(None), "--");
    assert_eq!(heat(0, 0, false), MUTED);
    assert_eq!(heat(0, 10, true), MUTED);
    for programs in [false, true] {
        assert_eq!(heat(1, 4, programs), heat(5, 20, programs));
        let mut previous = 256;
        for n in [1, 5, 10, 25, 50, 75, 100] {
            let green = (heat(n, 100, programs) >> 8) & 255;
            assert!(green < previous);
            previous = green;
        }
    }
    let mut t = Target::default();
    for (offset, v) in [(0, 20.), (1, 20.), (2, 100.), (5, 0.)] {
        t.put(BW, SLOT + offset, Some(v));
    }
    let p = charts::plot(&t, BW, SLOT + 5, 1);
    assert_eq!(
        (p.n, p.full, p.peak, p.p95, p.avg),
        (4, 1, Some(100.), Some(100.), Some(35.))
    );
    assert_eq!((p.bins[47], p.bins[46]), (Some(0.), None));
    assert_eq!(charts::plot(&t, BW, SLOT + 5, 2).peak, Some(100.));
}

#[test]
fn startup_scan_waits_for_history() {
    let _guard = lock_host();
    let mut a = app(vec![host(), link()]);
    a.payload = vec![0; 40];
    a.offset = 10;
    press(&mut a, 11);
    assert_eq!(text(4), "Load 25%");
    assert_eq!(a.ui.total, 2);
    press(&mut a, 4);
    assert!(a.scan.is_none());
    a.offset = 41;
    draw(&mut a);
    assert_eq!(text(4), "Load 100%");
    a.blocked = true; // Import stopped, but the original payload is retained.
    draw(&mut a);
    assert_eq!(text(4), "Scan");
    a.blocked = false;
    a.payload.clear();
    draw(&mut a);
    assert_eq!(text(4), "Scan");
    press(&mut a, 4);
    assert!(a.scan.is_some());
}

#[test]
fn dashboard_layout_sort_and_paging() {
    let _guard = lock_host();
    let mut a = app(vec![host(), link()]);
    WIDTH.set(700);
    press(&mut a, 11);
    assert_eq!(text(103), "8 / 40");
    assert!(tip(23).contains("installed capacity"));
    assert!(tip(26).contains("wasted"));
    press(&mut a, 23);
    assert_eq!(a.ui.pages[0][0].id, 10);
    press(&mut a, 23);
    assert_eq!(a.ui.pages[0][0].id, 5);
    WIDTH.set(285);
    FIT.set(6);
    draw(&mut a);
    assert_eq!(a.ui.size, 6);
    assert!(!visible(22) && visible(23));
    a.settings.views[1].sort = 5;
    press(&mut a, 8);
    assert_eq!(a.view().sort, 2);
    assert!(!visible(26));
    WIDTH.set(445);
    FIT.set(20);
    press(&mut a, 7);
    assert_eq!(a.ui.size, 20);
    assert!(visible(25) && !visible(26));
    for label in &["1h", "3h", "12h", "1d", "1w", "2w"][..RANGES] {
        assert_eq!(text(20), format!("Range {label}"));
        press(&mut a, 20);
    }
    assert_eq!(text(24), "Peak");
    for size in [8, 16, 24, 36, 20] {
        press(&mut a, 29);
        assert_eq!(a.ui.size, size);
    }
    FIT.set(55);
    WIDTH.set(700);
    for id in 20..125 {
        a.targets.insert(id, device(id, 2, &[]));
    }
    press(&mut a, 30);
    assert_eq!(a.ui.size, 36);
    assert!(visible(26));
    assert_eq!((a.ui.total, a.ui.pages.len()), (107, 3));
    press(&mut a, 28);
    press(&mut a, 100);
    press(&mut a, 31);
    assert_eq!(a.ui.page, 1);
    press(&mut a, 12);
    assert_eq!(a.ui.total, 105);
    press(&mut a, 8);
    press(&mut a, 7);
    assert_eq!(a.view().filter, 2);
}

#[test]
fn lost_live_readings_keep_peaks_and_show_stale() {
    let _guard = lock_host();
    let mut t = host();
    t.put(TR, SLOT, None);
    assert_eq!(metric(&t, TR, SLOT), "old");
    assert_eq!(metric(&t, WASTE, SLOT), "--");
    assert_eq!(metric(&t, BW, SLOT + 2), "old");
    for (offset, value) in [(1, 100.), (2, 5.), (3, 25.)] {
        t.put(BW, SLOT + offset, Some(value));
    }
    let mut a = app(vec![t]);
    a.slot += 3;
    let width = WIDTH.replace(600);
    press(&mut a, 11);
    WIDTH.set(width);
    assert_eq!(text(103), "old");
    assert!(tip(106).contains("25%"));
    press(&mut a, 100);
    assert_eq!(text(393), "Stale");
    assert!(text(394).contains("8"));
}

#[test]
fn dashboard_navigation_program_rows_and_metrics() {
    let _guard = lock_host();
    let mut t = host();
    t.put("USE dns", SLOT, Some(3.));
    let mut a = app(vec![t, link()]);
    press(&mut a, 11);
    press(&mut a, 100);
    assert_eq!(text(40), "BIG BEAGLE  /  DEVICE");
    assert_eq!(text(393), "Now 8 / 40");
    assert_eq!(FIELDS.with_borrow(|f| f[&393].2), SEA);
    assert!(tip(391).contains("8 / 40") && tip(391).contains("20% used"));
    assert!(tip(394).contains("slots observed"));
    assert_eq!(text(401), "USE dns");
    assert_eq!(text(403), "Now 3");
    press(&mut a, 32);
    assert!(visible(37));
    assert_eq!(text(40), "BIG BEAGLE  /  METRICS");
    press(&mut a, 37);
    assert_eq!((a.ui.mode, a.ui.target), (1, 5));
    press(&mut a, 31);
    add_program(
        a.targets.get_mut(&5).unwrap(),
        "dns",
        1.,
        Some(13.),
        Some(15.),
    );
    press(&mut a, 8);
    assert_eq!(a.view().filter, 6);
    assert!(visible(101) && text(102).contains("R5"));
    assert_eq!(text(22), "Load");
    assert_eq!(
        [text(111), text(112), text(113), text(114)],
        ["13", "75%", "75%*", "0/1"]
    );
    press(&mut a, 100);
    assert_eq!(a.ui.order[0], TR);
    assert_eq!(a.ui.order[1], "dns [1] process_load");
    press(&mut a, 31);
    press(&mut a, 101);
    assert_eq!(a.ui.key, "dns [1] process_load");
    assert_eq!(text(391), "dns [1] load");
    press(&mut a, 32);
    query("process_load");
    draw(&mut a);
    assert_eq!(a.ui.total, 1);
    assert!(tip(102).contains("Raw game counter"));
    press(&mut a, 100);
    assert_eq!(a.ui.key, "dns [1] process_load");
    press(&mut a, 31);
    let t = a.targets.get_mut(&5).unwrap();
    add_program(t, "dns", 1., None, Some(0.));
    add_program(t, "inspector", 1., None, None);
    let p = t.programs.last_mut().unwrap();
    p.out = true;
    t.put("inspector [1] produced_last_tick", SLOT, Some(9.));
    add_program(t, "kernel", 1., None, None);
    press(&mut a, 30);
    assert_eq!(a.ui.total, 3);
    assert_eq!([text(110), text(118)], ["    dns", "    dns #2"]);
    press(&mut a, 17);
    assert!(!a.ui.pages[0][0].header);
    assert_eq!([text(104), text(112), text(120)], ["75%", "0%", "--"]);
    assert_eq!(text(119), "--");
    press(&mut a, 102);
    assert_eq!(a.ui.key, "inspector [1] produced_last_tick");
    press(&mut a, 31);
    press(&mut a, 18);
    assert_eq!(a.ui.total, 4);
    press(&mut a, 23);
    assert_eq!(text(104), "0%");
    press(&mut a, 7);
    assert_eq!(a.view().filter, 1);
    press(&mut a, 8);
    assert!(!a.view().desc);
}

#[test]
fn dashboard_host_pages_and_filtered_totals() {
    let _guard = lock_host();
    let mut first = host();
    let mut other = device(6, 6, &[]);
    let mut router = device(7, 2, &[]);
    add_program(&mut first, "dns-lite", 1., None, Some(15.));
    add_program(&mut first, "dns-server", 1., None, Some(1.));
    add_program(&mut other, "dns-server", 1., None, Some(9.));
    add_program(&mut router, "dns", 1., None, Some(5.));
    let mut a = app(vec![first, other, router]);
    FIT.set(3);
    press(&mut a, 8);
    assert_eq!((a.ui.total, a.ui.eligible_programs), (3, 4));
    assert_eq!(a.ui.pages.len(), 2);
    for (page, id, n) in [(&a.ui.pages[0], 5, 3), (&a.ui.pages[1], 6, 2)] {
        assert_eq!(page.len(), n);
        assert!(page[0].header && page.iter().all(|r| r.id == id));
    }
    FIT.set(2);
    draw(&mut a);
    assert_eq!(a.ui.pages.len(), 3);
    assert!(a.ui.pages.iter().all(|p| p.len() == 2 && p[0].header));
    press(&mut a, 17);
    query("lite");
    draw(&mut a);
    assert!(text(46).starts_with("1 / 4"));
}

#[test]
fn network_refresh_tracks_changes_without_resorting() {
    let _guard = lock_host();
    let mut a = app(vec![link()]);
    a.settings.views[0].filter = 1;
    draw(&mut a);
    assert_eq!(text(106), "0/1");
    let t = a.targets.get_mut(&10).unwrap();
    t.put(BW, SLOT, Some(100.));
    t.put(TR, SLOT, Some(80.));
    draw(&mut a);
    assert_eq!((text(103), text(106)), ("80 / 80".into(), "1/1".into()));
    let t = a.targets.get_mut(&10).unwrap();
    t.put(BW, SLOT, Some(50.));
    t.put(TR, SLOT, Some(40.));
    t.info = "Daily cost 97".into();
    draw(&mut a);
    assert_eq!(text(104), "50%");
    assert_eq!(text(105), "100%*");
    assert!(tip(106).contains("Daily cost 97"));
    a.settings.horizon = 5;
    draw(&mut a);
    assert!(tip(106).contains("1/4032"));
    a.targets.get_mut(&10).unwrap().resize(SLOT, true);
    draw(&mut a);
    assert_eq!(text(106), "--");
    assert!(tip(106).contains("after resize"));
    a.slot += 2;
    draw(&mut a);
    assert_eq!(text(104), "old");
    a.slot += a.width();
    draw(&mut a);
    assert_eq!(text(105), "--");
    assert!(!tip(106).contains("after resize"));
}

#[test]
fn cached_views_match_fresh_renders() {
    let _guard = lock_host();
    let mut server = host();
    add_program(&mut server, "dns", 4., Some(30.), Some(3.));
    let mut a = app(vec![
        server,
        link(),
        device(12, 2, &[(BW, 100.), (TR, 20.)]),
    ]);
    FIT.set(2);
    let check = |a: &mut App| {
        draw(a);
        let fields = FIELDS.with_borrow(Clone::clone);
        let lines = LINES.with_borrow(Clone::clone);
        a.ui.row_text.clear();
        a.ui.tips = Default::default();
        for t in a.targets.values_mut() {
            for s in &mut t.series {
                *s.plot_cache.get_mut() = None;
            }
        }
        draw(a);
        assert_eq!(fields, FIELDS.with_borrow(Clone::clone));
        assert_eq!(lines, LINES.with_borrow(Clone::clone));
    };
    a.settings.views[0].filter = 1;
    check(&mut a);
    a.ui.page = 1;
    check(&mut a);
    for action in [8, 17, 7] {
        a.action(action);
        check(&mut a);
    }
    for id in [5, 10, 12] {
        a.choose(id, TR.into());
        check(&mut a);
        a.minute += 1;
        a.session_minute = Some(a.minute);
        check(&mut a);
        a.minute += 1;
        check(&mut a);
        a.slot += 1;
        a.minute = a.slot * 5;
        check(&mut a);
        a.action(32);
        check(&mut a);
    }
}

#[test]
#[ignore]
fn network_refresh_cost() {
    let _guard = lock_host();
    let mut a = app((1..=89)
        .map(|id| {
            let mut t = device(id, if id % 3 == 0 { 5 } else { 2 }, &[]);
            for age in (0..WEEK).rev() {
                t.put(BW, SLOT - age, Some(((age + id as i32) % 110) as f64));
            }
            t.put(TR, SLOT, Some(10.));
            t.put(CAP, SLOT, Some(40.));
            t
        })
        .collect());
    a.settings.views[0].filter = 1;
    for h in [0, 3, 5] {
        a.settings.horizon = h;
        draw(&mut a);
        assert_eq!(a.ui.pages[0].len(), 20);
        for changes in [0, 3, 20] {
            let start = std::time::Instant::now();
            for i in 0..500 {
                for row in a.ui.pages[0].iter().take(changes) {
                    let t = a.targets.get_mut(&row.id).unwrap();
                    t.put(TR, SLOT, Some((i % 30) as f64));
                    t.put(BW, SLOT, Some((i % 30) as f64 * 2.5));
                }
                a.render();
            }
            println!(
                "{} slots, {changes} changed rows: {:.1} us/render",
                a.width(),
                start.elapsed().as_secs_f64() * 2000.
            );
        }
    }
}

#[test]
#[ignore]
fn detail_refresh_cost() {
    let _guard = lock_host();
    for kind in 2..=6 {
        let mut t = device(1, kind, &[]);
        for age in (0..KEEP).rev() {
            let slot = SLOT - age;
            for key in [
                TR,
                BW,
                WASTE,
                RX,
                TX,
                "port2 rx / min",
                "port2 tx / min",
                "port3 rx / min",
                "port3 tx / min",
            ] {
                t.put(key, slot, Some((age % 40) as f64));
            }
            t.put(CAP, slot, Some(if age > 24 { 40. } else { 80. }));
            let extra: &[&str] = match kind {
                4 => &["USE inspect-user-packets"],
                5 => &["Link average / tick", "Link day high"],
                6 => &[
                    "dns [1] process_load",
                    "web [1] process_load",
                    "voip [1] process_load",
                ],
                _ => &[],
            };
            for key in extra {
                t.put(key, slot, Some((age % 30) as f64));
            }
        }
        if kind == 6 {
            for p in ["dns", "web", "voip"] {
                add_program(&mut t, p, 3., Some(50.), Some(10.));
            }
        }
        let mut a = app(vec![t]);
        a.choose(1, TR.into());
        a.session_minute = Some(MINUTE - 10);
        a.settings.bin = 12;
        draw(&mut a);
        assert_eq!(a.ui.order.len(), 5);
        for phase in 0..3 {
            let start = std::time::Instant::now();
            for i in 0..200 {
                if phase == 1 {
                    a.minute = MINUTE + i % 5;
                }
                if phase == 2 {
                    a.slot = SLOT + i % 2;
                    a.minute = a.slot * 5;
                }
                LINES.with_borrow_mut(Vec::clear);
                a.render();
            }
            println!(
                "{} phase {phase}: {:.1} us",
                KINDS[kind],
                start.elapsed().as_secs_f64() * 5000.
            );
        }
    }
}
