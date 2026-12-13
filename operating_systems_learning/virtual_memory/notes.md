# Lab 2: Virtual-memory explorer (Rust on macOS)

Reserve a 256 MiB anonymous region with `memmap2` (`mmap` under the hood). Touch pages in phases and print process stats after each one.

This is a measurement lab, not a scheduler simulation. Run a release build (`cargo run --release`) so the compiler does not distort fault timing.

## Setup

- Add `memmap2` and `rand` to `Cargo.toml`.
- Put the explorer in `src/ostep_exercises/virtual_memory.rs` and call `ostep_exercises::virtual_memory::run()` from `main`.
- Do not hardcode a 4 KiB page size. Apple Silicon is often 16 KiB. Use `libc::sysconf(_SC_PAGESIZE)` or `memmap2`'s page size.
- Wrap unused reads in `std::hint::black_box` so LLVM cannot delete them.
- Do not use `Vec<u8>` for the region. The allocator may commit or touch pages and hide the demand-paging story.

macOS has no `/proc/self/*`. Snapshot after every phase with:

- Faults: `libc::getrusage(RUSAGE_SELF)` → `ru_minflt` / `ru_majflt`
- Virtual size and RSS: Mach `task_info` (`MACH_TASK_BASIC_INFO` or `TASK_VM_INFO`)

Anonymous memory should produce **minor** faults (page already in RAM or a zero-fill). Major faults mean disk I/O (swap or a file-backed page).

## Phases

1. Record baseline process statistics.
2. Create the mapping without accessing it (`MmapOptions::new().len(256 * 1024 * 1024).map_anon()`).
3. Read one byte from each page.
4. Write one byte to each page.
5. Repeat the write scan.
6. Visit the same pages in a seeded random order (`StdRng::seed_from_u64(42)`).
7. Drop the mapping to unmap the region.

`random_scan` runs after the pages are already hot. It is a locality test, not a second first-touch test. Sequential and shuffled scans must use the same page set.

## Reporting

After every phase, report:

| phase | elapsed_ms | virtual_mb | rss_mb | minor_faults | major_faults |
| --- | --- | --- | --- | --- | --- |
| mapped | | | | | |
| first_read | | | | | |
| first_write | | | | | |
| second_write | | | | | |
| random_scan | | | | | |

## Predictions to make before running it

Write these down first, then compare to the table.

- How much will virtual memory increase immediately after `mmap`?
- Will RSS increase by the full 256 MiB immediately?
- Will reading and writing untouched pages behave identically?
- Which scan should generate the most page faults?
- Why should the second scan be faster?
- Will random order change the number of faults, elapsed time, or both?

Expected shape on macOS:

- `mapped`: virtual size jumps by ~256 MiB; RSS barely moves; few new faults.
- `first_read` / `first_write`: first-touch minor faults appear. On macOS, read and write are often closer than on Linux (both can allocate a private zero-filled page).
- `second_write`: much faster, almost no new faults. Pages are already resident and writable.
- `random_scan`: similar fault delta to `second_write`, usually slower wall time (worse cache/TLB locality).

## What you miss by not running this on Linux

The high-level story still holds on macOS: lazy allocation, first-touch faults, a cheap second scan, random order costing time not faults. The Linux-only details you will not see:

- **`/proc` as the source of truth.** Linux labs read `VmSize` / `VmRSS` from `/proc/self/status` and `minflt` / `majflt` from `/proc/self/stat`. Those counters match OSTEP and most textbook write-ups exactly. Mach `task_info` and `getrusage` measure the same ideas with different names and slightly different accounting.
- **The shared zero page.** On Linux, the first *read* of an untouched anonymous page often maps a single shared zero page. RSS may barely grow on `first_read`, then jump on `first_write` when copy-on-write allocates a private page. macOS typically allocates a private zero-filled page on first access, so read vs write looks more similar.
- **Cleaner fault deltas.** Linux minor-fault counts for a sequential first-touch scan are usually close to “one fault per page.” macOS compressor, memory accounting, and page size (16 KiB vs 4 KiB) make the numbers noisier and harder to match to a formula.
- **Overcommit and `MAP_NORESERVE`.** Linux will happily let you `mmap` more virtual memory than RAM+swap. That makes the “virtual size up, RSS flat” demonstration very sharp. macOS is stricter about reserving and may jetsam under pressure, so a 256 MiB map is fine but huge overcommit experiments are less trustworthy.
- **`/proc/self/smaps` and `pagemap`.** Linux can show per-mapping RSS, dirty pages, and even which virtual pages have a physical frame. macOS `vmmap` is the closest analog, but it is an external tool, not something you parse from inside the process as easily.

You are not missing the core lesson: the process sees a large contiguous address space, and the kernel backs it with physical pages only when you touch them.

## Completion criteria

- Mapping alone increases virtual address usage without immediately committing every physical page.
- First-touch behavior is visible in the fault counts.
- Read and write behavior is compared.
- Sequential and shuffled results use the same pages.
- Random order is seeded and reproducible.
- Results and explanations are captured in this file after you run it.


## My Takewaways & Results: 
- mmap reserves address space; it does not allocate memory. +256 MiB virtual, +0 resident, 0 faults, 2.75 µs. The 4-microsecond timing is itself the proof — zeroing 256 MiB would take ~25 ms.
- First touch is where RAM actually arrives. 16,384 minor faults for 16,384 pages, exactly one per page, +256 MiB resident, 24.9 ms — about 1.4 µs per fault for a kernel trap plus zeroing 16 KiB.
- In macOS a read commits a private writable page. There's no shared zero page, so first_write added zero region faults; the 9 it reported were the order vector. On Linux this row would look different: RSS stays flat on the read and the commit happens on the write via copy-on-write.
- The counters reconcile exactly. Those 9 faults correspond to 147,456 resident bytes, precisely 9 × 16 KiB. Fault counts and residency agree to the byte when you isolate a small allocation.
- Zero major faults for the whole run, even after dirtying 256 MiB. Anonymous memory has no backing store to read from, and nothing was ever evicted. A nonzero count here would have meant swap or compressor pressure.
- Page size is 16 KiB, not 4 KiB. 256 MiB is 16,384 pages, so every fault count here is a quarter of what the Linux-based textbooks report for the same region size.
- The second scan is ~8× faster with zero faults (519 µs vs 4.18 ms). That entire gap is kernel fault handling and page zeroing, not the cost of the stores.
- Once pages are resident, the cost is address translation, not data access. Touching one byte per page means only ~1 MiB of cache lines plus 128 KiB of page-table entries, which fits in L2. The residual ~26 ns per access is TLB miss and page-table walk.
- Random order cost neither faults nor time (322 µs vs 519 µs sequential). A 16 KiB stride already defeats the prefetcher in both orders, and the region's entire page table fits in L2, so there was no locality left to lose. Demonstrating the locality penalty needs a working set that exceeds the caches — this one-byte-per-page probe is too small.
- Only deltas are meaningful. Absolute virtual size reads ~415 GiB because it includes the dyld shared cache reservation, and baseline minor faults varied 3,485–3,671 across runs since they're a lifetime tally of dyld and allocator work before main.
- Teardown is asymmetric with setup but batched: 2.75 µs to map, 24.9 ms to fault in, 2.6 ms to munmap. Same 16,384 pages each way; unmapping is ~10× cheaper per page because one syscall processes the whole range instead of 16,384 separate traps.
- Measurement hygiene that mattered: release build plus black_box, or LLVM deletes the read loop entirely; index by i * page_size, since map[i] would stay inside page 0 and fault once; and no Vec<u8> for the region, because the allocator would touch the pages before the phases began.