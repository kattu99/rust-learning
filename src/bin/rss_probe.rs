use std::hint::black_box;
use std::io;

// 1,024 separate heap allocations × 64 KiB each = 64 MiB total payload.
// Each inner Vec is small enough that glibc's malloc typically serves it from the
// main heap (brk) rather than individual mmap() calls — letting us see whether
// the allocator retains freed memory for reuse or returns pages to the OS.
const NUM_BUFFERS: usize = 1024;
const BUF_SIZE: usize = 64 * 1024;

fn pause(stage: &str) {
    // Pause execution so we can inspect /proc/$PID/status at each lifecycle stage.
    println!("stage: {stage}");
    let mut line = String::new();
    let _ = io::stdin().read_line(&mut line);
}

fn fill(buffers: &mut Vec<Vec<u8>>) {
    // Allocate each buffer and write nonzero bytes (1) to every byte.
    // Writing nonzero values forces first-touch page faults so the OS backs the
    // virtual pages with real private physical RAM (VmRSS / RssAnon).
    for _ in 0..NUM_BUFFERS {
        buffers.push(vec![1u8; BUF_SIZE]);
    }
    // Prevent the optimizer in --release mode from eliminating unused buffers.
    black_box(buffers);
}

fn main() {
    println!("PID: {}", std::process::id());
    let mut buffers: Vec<Vec<u8>> = Vec::new();

    // Stage 1: Baseline before any 64 MiB allocation — shows process overhead alone.
    pause("1. Before (0 MiB live)");

    // Stage 2: 64 MiB of live, dirtied heap buffers — VmRSS and RssAnon should jump ~64 MiB.
    fill(&mut buffers);
    pause("2. Touched (64 MiB live)");

    // Stage 3: Drop every inner Vec<u8>, releasing 64 MiB back to the user-space allocator.
    // The outer Vec stays alive (capacity kept, len = 0) and the process stays running.
    // Watching VmRSS here reveals whether the allocator kept the pages or returned them to the OS.
    buffers.clear();
    black_box(&buffers);
    pause("3. Cleared (0 MiB live)");

    // Stage 4: Allocate and touch 64 MiB again.
    // If RSS stays near ~64 MiB (not ~128 MiB), the allocator is reusing freed space
    // rather than growing the live heap.
    fill(&mut buffers);
    pause("4. Refilled (64 MiB live)");
}
