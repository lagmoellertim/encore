//! The voice ring and drift resampler never allocate in push or pull.
//!
//! A counting allocator records heap allocations made on the test thread between the markers.

use encore_audio::{DriftResampler, VoiceRing};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: Delegates directly to `std::alloc::System`, which satisfies `GlobalAlloc`'s contract.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNTING.try_with(|c| {
            if c.get() {
                let _ = ALLOCS.try_with(|a| a.set(a.get() + 1));
            }
        });
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn push_and_pull_never_allocate() {
    const SR: u32 = 48_000;
    let ring = VoiceRing::new(8192);
    let mut rs = DriftResampler::new(SR, SR, 2048);
    let block = vec![0.25f32; 2 * 256];
    let burst = vec![0.5f32; 2 * 8192];
    let mut out = vec![0f32; 2 * 256];
    ring.push(&vec![0.25f32; 2 * 4096]);

    ALLOCS.with(|a| a.set(0));
    COUNTING.with(|c| c.set(true));
    for i in 0..2000 {
        ring.push(&block);
        // Every so often a push larger than the free space, so the drop path runs too.
        if i % 500 == 0 {
            ring.push(&burst);
        }
        rs.pull(&ring, &mut out);
    }
    COUNTING.with(|c| c.set(false));

    assert_eq!(
        ALLOCS.with(|a| a.get()),
        0,
        "push or pull allocated on the audio path"
    );
}
