// Host-only census of guest ROM sites fetched since the last frame boundary.
// The interpreter may handle whole operations in helpers. These counts are
// workload descriptors, not counts of retired Xtensa instructions.
thread_local! {
    static SEEN: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn finish_frame() {
    COUNTS.with_borrow_mut(|counts| {
        SEEN.with_borrow_mut(|seen| {
            let total: u64 = seen.iter().map(|&i| counts[i]).sum();
            println!("P {} {}", total, seen.len());
            for index in seen.drain(..) {
                counts[index] = 0;
            }
        });
    });
}
