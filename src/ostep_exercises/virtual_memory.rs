

// One reading of the kernel's view of this process. macOS has no /proc/self/*,
// so the numbers come from two syscalls in different halves of the XNU kernel:
// fault counts from BSD (getrusage), memory sizes from Mach (task_info).
use std::time::Duration;
use std::time::Instant;
use memmap2::MmapOptions;
use memmap2::MmapMut;


use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;


struct Snapshot {
    virtual_bytes: u64,
    resident_bytes: u64,
    minor_faults: i64,
    major_faults: i64,
}

// mach_task_self_ is deprecated in libc in favour of the mach2 crate.
#[allow(deprecated)]
fn capture() -> Snapshot {
    // C fills in a struct you own rather than returning one, so allocate it first.
    // zeroed() is the memset; sound here only because rusage is all integers,
    // and the type annotation is what tells the generic which struct to make.
    let mut usage: libc::rusage = unsafe {std::mem::zeroed()};
    // RUSAGE_SELF = this process, not reaped children. 0 = success, -1 = errno.
    // The fault counts it fills in are cumulative for the life of the process.
    if unsafe {libc::getrusage(libc::RUSAGE_SELF, &mut usage)} != 0 {
        panic!("Failed to get rusage");
    }

    let mut info: libc::mach_task_basic_info = unsafe {std::mem:: zeroed()};
    // In and out: we pass our buffer's size in 32-bit words, and task_info
    // overwrites it with how many words it actually returned.
    let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
    let kr = unsafe {
        libc::task_info(
            // A Mach port, not a pid: the handle for "the task I run in".
            libc::mach_task_self_,
            // Which shape of struct we want back. Must agree with the type of
            // `info` and with `count`, or the result is garbage.
            libc::MACH_TASK_BASIC_INFO,
            // task_info_t is an opaque word pointer, since one function serves
            // every flavour. Two casts because Rust will not go from &mut T to
            // an unrelated pointer type in one step.
            &mut info as *mut _ as libc::task_info_t,
            &mut count
        )
    };

    // Worth checking: on failure `info` keeps our zeros, which read as
    // plausible measurements rather than an obvious error.
    if kr != 0 {
        panic!("Failed to get task info");
    }

    // Copying out ends the unsafe part. mach_task_basic_info is packed, so a
    // copy like this is fine but taking a reference to a field (what println!
    // does) will not compile. Every later phase works on plain Rust integers.
    let virtual_bytes = info.virtual_size as u64;
    let resident_bytes = info.resident_size as u64;
    let minor_faults = usage.ru_minflt as i64;
    let major_faults = usage.ru_majflt as i64;
    Snapshot { virtual_bytes, resident_bytes, minor_faults, major_faults }
}

fn report(
    phase: &str,
    elapsed: Duration,
    baseline: &Snapshot,
    previous: &Snapshot,
    current: &Snapshot,
) {
    let virtual_bytes = current.virtual_bytes - baseline.virtual_bytes;
    let resident_bytes = current.resident_bytes - baseline.resident_bytes;
    let minor_faults = current.minor_faults - previous.minor_faults;
    let major_faults = current.major_faults - previous.major_faults;
    println!(
        "{}: virtual = {}, resident = {}, minor_faults = {}, major_faults = {}, elapsed = {:?}",
        phase, virtual_bytes, resident_bytes, minor_faults, major_faults, elapsed
    );
}

fn write_scan(map: &mut MmapMut, order: &[usize], page_size: usize) -> Duration {
    let start = Instant::now();
    for i in order {
        map[i * page_size] = 1;
    }
    let elapsed = start.elapsed();
    elapsed
}

pub fn run() {

    // Queried at runtime, not hardcoded: 4 KiB on Intel, 16 KiB on Apple Silicon.
    let page_size = unsafe {libc::sysconf(libc::_SC_PAGESIZE) } as usize;
    println!("Page size: {}", page_size);

    let region_bytes = 256 * 1024 * 1024; // 256 MB
    println!("page_size = {page_size}, pages = {}", region_bytes / page_size);

    // The zero for every later row. Non-zero already: the process has code,
    // stack and heap before we map anything.
    let baseline = capture();
    println!(
        "baseline: virtual = {}, resident = {}, minor_faults = {}, major_faults = {}",
        baseline.virtual_bytes,
        baseline.resident_bytes,
        baseline.minor_faults,
        baseline.major_faults
    );

    let start = Instant::now();
    let mut map = MmapOptions::new().len(region_bytes).map_anon().expect("map_anon failed");
    let elapsed = start.elapsed();
    let mapped = capture();
    report("map_anon", elapsed, &baseline, &mapped, &mapped);

    let page_count = region_bytes / page_size;
    let start = Instant::now();
    // First touch: one byte per page, so every iteration lands in a different
    // page and faults it in. Stepping by page_size rather than by 1 is the
    // point; `map[i]` would stay inside page 0 and fault exactly once.
    for i in 0..page_count {
        let byte = map[i * page_size];
        // The load is otherwise dead, and release LLVM would delete the whole
        // loop, reporting nanoseconds and no faults. black_box forces the read.
        std::hint::black_box(byte);
    }
    let elapsed = start.elapsed();
    let first_access = capture();
    report("first_read", elapsed, &baseline, &mapped, &first_access);

    let mut order: Vec<usize> = (0..page_count).rev().collect();
    let elapsed = write_scan(&mut map, &order, page_size);
    let first_write = capture();
    report("first_write", elapsed, &baseline, &first_access, &first_write);

    let elapsed = write_scan(&mut map, &order, page_size);
    let second_write = capture();
    report("second_write", elapsed, &baseline, &first_write, &second_write);

    let mut rng = StdRng::seed_from_u64(42);
    order.shuffle(&mut rng);
    let elapsed = write_scan(&mut map, &order, page_size);
    let third_write = capture();
    report("third_write", elapsed, &baseline, &second_write, &third_write);

    let start = Instant::now();
    drop(map);
    let elapsed = start.elapsed();
    let unmapped = capture();
    report("unmapped", elapsed, &baseline, &third_write, &unmapped);
}
