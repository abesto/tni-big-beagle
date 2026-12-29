use super::*;
pub(crate) fn world(ids: &[String], slot: i32) -> App {
    let mut a = App {
        slot,
        minute: slot * 5,
        last_slot: Some(slot),
        version: binary::VERSION,
        ..Default::default()
    };
    for (i, id) in ids.iter().enumerate() {
        let uid = i as u64 + 1;
        a.order.push(uid);
        a.targets.insert(
            uid,
            Target {
                id: uid,
                identity: id.clone(),
                ..Default::default()
            },
        );
    }
    a.index();
    a
}
