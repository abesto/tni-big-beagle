use super::*;
thread_local! {
    pub(crate) static QUERY:RefCell<String>=Default::default();
    pub(crate) static COPIED:Cell<u32>=Cell::new(0);
    pub(crate) static CLIPBOARD:Cell<bool>=Cell::new(false);
    pub(crate) static FIELDS:RefCell<BTreeMap<i32,(String,String,u32)>>=Default::default();
    pub(crate) static LINES:RefCell<Vec<(i32,i32,i32,i32,i32,i32,u32)>>=Default::default();
    pub(crate) static WIDTH:Cell<i32>=Cell::new(450);
    pub(crate) static FIT:Cell<i32>=Cell::new(20);
}
pub(crate) fn clear_view() {
    LINES.with_borrow_mut(Vec::clear);
    FIELDS.with_borrow_mut(BTreeMap::clear);
}
#[no_mangle]
extern "C" fn gd_width() -> i32 {
    WIDTH.get()
}
#[no_mangle]
extern "C" fn gd_fit() -> i32 {
    FIT.get()
}
#[no_mangle]
extern "C" fn gd_finish(_: i32, _: bool, _: bool) {}
#[cfg(not(history_bench))]
#[no_mangle]
extern "C" fn gd_line(card: i32, x: i32, y: i32, w: i32, h: i32, weight: i32, color: u32) {
    LINES.with_borrow_mut(|v| v.push((card, x, y, w, h, weight, color)));
}
#[cfg(not(history_bench))]
#[no_mangle]
extern "C" fn gd_field(slot: i32, color: u32, p: *const u8, n: usize, t: *const u8, m: usize) {
    let read = |ptr, len| {
        String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec()).unwrap()
    };
    FIELDS.with_borrow_mut(|v| v.insert(slot, (read(p, n), read(t, m), color)));
}
