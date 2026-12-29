//! Device header, disappearing_device and recent-window cases from the Lua dashboard.
use super::*;
fn props(h: u32, pairs: &[(&str, u32)]) {
    PROPS.with_borrow_mut(|d| {
        for &(key, v) in pairs {
            d.insert((h, key.into()), v);
        }
    });
}
fn rescan(a: &mut App) {
    a.scan();
    while a.scan.is_some() {
        a.inventory();
    }
}
fn setup() -> App {
    ARRAYS.with_borrow_mut(|d| {
        d.insert(2, vec![1000]);
    });
    let mut a = App::default();
    a.action(11);
    rescan(&mut a);
    for t in a.targets.values_mut() {
        t.put(TR, 0, Some(8.));
    }
    a
}
fn draw(a: &mut App) {
    clear_view();
    a.render();
}
fn field_text(slot: i32) -> String {
    FIELDS.with_borrow(|f| f[&slot].0.clone())
}
#[test]
fn device_header() {
    let _guard = lock_host();
    let mut a = setup();
    props(
        1000,
        &[
            ("current_floor_num", 100),
            ("warranty_period_remaining", 105),
            ("condition", 100),
            ("asset_registration_day", 103),
            ("hardware_address", 401),
        ],
    );
    TEXT.with_borrow_mut(|d| d.insert(401, "AB12".into()));
    CLIPBOARD.set(true);
    a.ui.target = 1000;
    a.inspect_target(1000);
    a.browse(1);
    draw(&mut a);
    assert_eq!(field_text(52), "Floor F000 | Warranty 5 days left");
    FIELDS.with_borrow(|f| assert!(f[&52].1.contains("AB12") && f[&52].1.contains("day 3")));
    assert_eq!(field_text(36), "Copy");
    a.action(36);
    draw(&mut a);
    assert_eq!(COPIED.get(), 1000);
    assert_eq!(field_text(36), "Copied");
    COPIED.set(0);
    ARRAYS.with_borrow_mut(|d| d.insert(2, vec![998]));
    a.action(36);
    draw(&mut a);
    assert_eq!(COPIED.get(), 0);
    assert_eq!(field_text(36), "Failed");
    ARRAYS.with_borrow_mut(|d| d.insert(2, vec![1000]));
    props(
        1000,
        &[
            ("current_floor_num", 108),
            ("warranty_period_remaining", 100),
            ("condition", 102),
        ],
    );
    a.inspect_target(1000);
    draw(&mut a);
    assert_eq!(
        field_text(52),
        "Floor F008 | Warranty 0 days left | Fault: Overvoltage damage"
    );
    PROPS.with_borrow_mut(BTreeMap::clear);
    a.inspect_target(1000);
    CLIPBOARD.set(false);
    a.action(36);
    draw(&mut a);
    assert_eq!(field_text(36), "Failed");
    assert!(!FIELDS.with_borrow(|f| f.contains_key(&52)));
    a.ui.target = 1106;
    props(
        1106,
        &[
            ("outlet_a", 601),
            ("daily_cost", 126),
            ("setup_cost", 650),
            ("active", 101),
        ],
    );
    NUMBERS.with_borrow_mut(|d| d.insert(650, 150.));
    props(5, &[("sizes_1", 602), ("sizes_0", 602)]);
    ARRAYS.with_borrow_mut(|d| d.insert(602, vec![603, 604]));
    props(603, &[("link_installed_bw", 120)]);
    props(604, &[("link_installed_bw", 180), ("title", 605)]);
    for (kind, grade, title) in [
        (1, "OM4", "Fiber OM4"),
        (0, "cat5 copper", "cat5 copper"),
        (1, "wideband OM5 fiber", "wideband OM5 fiber"),
    ] {
        props(601, &[("link_type", 100 + kind)]);
        TEXT.with_borrow_mut(|d| d.insert(605, grade.into()));
        a.inspect_target(1106);
        draw(&mut a);
        assert_eq!(field_text(52), format!("{title} | Daily cost 26"));
        FIELDS.with_borrow(|f| {
            assert!(!f.contains_key(&36));
            assert!(f[&52].1.contains("Setup cost 150") && !f[&52].1.contains(grade));
        });
    }
}
#[test]
fn disappearing_device() {
    let _guard = lock_host();
    let mut a = setup();
    a.ui.target = 1000;
    a.browse(1);
    a.action(35);
    a.action(32);
    QUERY.set("cpu_load".into());
    draw(&mut a);
    assert!(field_text(40).contains("METRICS"));
    ARRAYS.with_borrow_mut(|d| d.insert(2, vec![]));
    rescan(&mut a);
    draw(&mut a);
    assert_eq!((a.ui.target, a.ui.pin, a.ui.mode), (0, 0, 0));
    assert!(field_text(40).contains("FLEET"));
    assert!(QUERY.with_borrow(String::is_empty));
    assert_eq!(a.targets.len(), 1);
    a.action(32); // late event from the detached metrics control
    a.action(37);
    draw(&mut a);
    assert_eq!(a.ui.mode, 0);
}
#[test]
fn dashboard_horizons() {
    let mut bw = Series::new(BW);
    let mut dns = Series::new("dns output %");
    for age in [
        4032, 4031, 2016, 2015, 288, 287, 144, 143, 36, 35, 12, 11, 0,
    ] {
        for v in [20., 100. + age as f64, 0.] {
            bw.put(4100 - age, v);
        }
        dns.put(4100 - age, 0.);
    }
    for (i, &width) in HORIZONS[..RANGES].iter().enumerate() {
        let count = 2 * (i + 1);
        assert_eq!(
            bw.recent(4100, width),
            (Some(99. + width as f64), count, count)
        );
        assert_eq!(dns.recent(4100, width), (Some(0.), 0, count));
    }
    let mut rolling = Series::new(BW);
    for slot in 1..=4100 {
        rolling.put(slot, (5000 - slot) as f64);
    }
    for &width in &HORIZONS[..RANGES] {
        assert_eq!(
            rolling.recent(4100, width),
            (Some((899 + width) as f64), width as usize, width as usize)
        );
    }
    rolling.put(4100, 6000.);
    assert_eq!(rolling.recent(4100, 12).0, Some(6000.));
    assert_eq!(rolling.recent(4112, 12), (None, 0, 0));
}
