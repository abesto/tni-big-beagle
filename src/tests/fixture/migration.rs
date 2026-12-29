use super::*;

fn load(slot: i32) -> App {
    let mut a = App {
        slot,
        last_slot: Some(slot),
        ..Default::default()
    };
    a.import();
    a.ids.insert("unrelated".into(), 1);
    a
}
fn finish(a: &mut App) {
    while !a.payload.is_empty() {
        let offset = a.offset;
        a.replay();
        assert!(!a.blocked && (a.payload.is_empty() || a.offset > offset));
    }
}
fn roundtrip(mut a: App) -> App {
    finish(&mut a);
    a.export();
    assert!(!a.truncated);
    let mut b = load(a.slot);
    assert_eq!(b.version, 6);
    assert_eq!(b.payload, a.encode());
    finish(&mut b);
    assert_eq!(b.encode(), a.encode());
    b
}

#[test]
fn text_to_blocks() {
    let _guard = lock_host();
    for (version, text) in [
        (1, "D3:BB0R5\tBandwidth %\t123\t130,,100"),
        (2, "D3:BB0R5\tBandwidth %\t123\t~130; |\tF-F,2:130,0:100"),
        (3, "D3:BB0R5\tconstant\t123\tC72:~0.125;\t"),
    ] {
        BYTES.set(vec![]);
        let key = format!("bb_history_v{version}");
        SAVE.set(BTreeMap::from([(key.clone(), text.to_string())]));
        let mut a = load(123);
        assert_eq!(a.version, version);
        a.export();
        SAVE.with_borrow(|s| assert_eq!(s[&key], text));
        let b = roundtrip(a);
        let s = &b.waiting["D3:BB0R5"][0];
        let (_, expected) = decode(text, version, 123).unwrap();
        assert_eq!(binary::encode(s), binary::encode(&expected));
    }
}
#[test]
fn whole_series_to_blocks() {
    let _guard = lock_host();
    let mut record = vec![1, b'x', 1, b'y'];
    record.extend(99i32.to_le_bytes());
    record.extend(100u16.to_le_bytes());
    record.push(0);
    let mut old = b"BBH4".to_vec();
    old.extend((record.len() as u16).to_le_bytes());
    old.extend(record);
    BYTES.set(old.clone());
    let mut a = load(99);
    a.export();
    BYTES.with_borrow(|b| assert_eq!(b, &old));
    let b = roundtrip(a);
    let s = &b.waiting["x"][0];
    for i in 0..100 {
        assert_eq!(s.at(i), Some(0.));
    }
    let record = BYTES.with_borrow(|b| b[6..].to_vec());
    for (offset, value) in [(10, 144u16), (12, 0), (12, 73)] {
        let mut invalid = record.clone();
        invalid[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
        assert!(binary::decode_saved(&invalid, 6).is_none());
    }
}

#[cfg(migration_test)]
#[test]
fn previous_writers() {
    let _guard = lock_host();
    for version in [4, 5] {
        for name in ["0", "1", "double-0", "double-1"] {
            let source = std::fs::read_to_string(format!("build/lua-{name}.txt")).unwrap();
            let old = std::fs::read(format!("build/legacy-{version}-{name}.bin")).unwrap();
            seed("stale text");
            BYTES.set(old.clone());
            let mut a = load(4755);
            assert_eq!(a.version, version);
            a.replay();
            assert!(a.offset > 4 && !a.payload.is_empty());
            a.export();
            BYTES.with_borrow(|b| assert_eq!(b, &old));
            let b = roundtrip(a);
            assert_eq!(
                b.waiting.values().map(Vec::len).sum::<usize>(),
                source.lines().count()
            );
            for line in source.lines() {
                let (id, expected) = decode(line, 3, 4755).unwrap();
                let s = b.waiting[id]
                    .iter()
                    .find(|s| s.key == expected.key)
                    .unwrap();
                assert_eq!(s.last, expected.last);
                for age in 0..KEEP {
                    assert_eq!(s.at(s.last - age), expected.at(expected.last - age));
                }
                for width in HORIZONS {
                    assert_eq!(
                        s.recent(s.last, width),
                        expected.recent(expected.last, width)
                    );
                }
                assert_eq!(binary::encode(s), binary::encode(&expected));
            }
        }
    }
}
