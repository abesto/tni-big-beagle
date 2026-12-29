//! No wall-time extrapolation. Count guest instructions between fences.
use super::*;
extern "C" {
    fn report(interval: usize, dirty: usize, bytes: usize, reused: usize, updates: u64, save: u64);
}
fn count() -> u64 {
    let n;
    unsafe { core::arch::asm!("rdcycle {}",out(reg)n,options(nostack)) }
    n
}
#[cfg(encode_trial)]
#[no_mangle]
pub extern "C" fn probe() {
    let (_, mut a) = tower();
    a.defer_pack = true;
    core::hint::black_box(a.encode());
    for cycle in 0..13 {
        let begin = count();
        if cycle < 9 {
            update(&mut a, cycle, 640);
        } else {
            repeat_peak(&mut a, cycle);
        }
        let updates = count() - begin;
        let n = dirty(&a);
        let start = count();
        let raw = a.encode();
        let cost = count() - start;
        assert!(!a.truncated);
        unsafe { report(cycle, n, raw.len(), 0, updates, cost) }
        assert!(raw == a.encode());
    }
}
#[cfg(not(encode_trial))]
#[no_mangle]
pub extern "C" fn probe() {
    let (_, mut a) = tower();
    a.defer_pack = true;
    core::hint::black_box(save(&mut a));
    for cycle in 0..8 {
        let begin = count();
        update(&mut a, cycle, 640);
        let updates = count() - begin;
        let n = dirty(&a);
        let start = count();
        let (raw, wire) = save(&mut a);
        let cost = count() - start;
        verify(&raw, &wire);
        unsafe { report(cycle, n, raw.len(), extra(&a).0, updates, cost) }
    }
}
