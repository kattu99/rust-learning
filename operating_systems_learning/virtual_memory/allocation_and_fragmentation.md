# Allocation and fragmentation in Rust

[Curriculum · rows 5–7](https://docs.google.com/spreadsheets/d/1RYdFtaE-NjqyfNzshB-WQVCa4A-YaFF0F_7nggqNpLo/edit#gid=23092305&range=A5:I7) · [Previous CPU lab](../scheduling/real_cpu_scheduling.md) · [Your virtual memory notes](notes.md)

**Can a 24-byte allocation fail when 32 bytes are free?** By the end, you’ll have a Rust test that reproduces it and a diagram explaining why. Then use the same reasoning to investigate a service whose RSS stays high after traffic drops.

Allow 3–4 hours. Read both chapters, then implement and test the arena simulator. The simulator runs on macOS or Linux. The optional RSS experiment uses your Lima guest.

## 1. Read Chapter 14 — Memory API

[Open Chapter 14](https://pages.cs.wisc.edu/~remzi/OSTEP/vm-api.pdf) · 20 minutes plus 10 minutes for questions

| Section | What to look for |
| --- | --- |
| §§14.1–14.3 | Follow one allocation from a request for bytes through its last use and release. Track the pointer variable and the storage it refers to separately. |
| §14.4 | Draw a leak, a dangling pointer and a double free. Decide which bytes the application can still reach in each case. |
| §14.5 | Identify when an allocator can reuse memory it already manages and when it might ask the OS for more. |
| Remaining sections | Skim the other allocation calls. Pay attention to what happens to old pointers if a buffer moves. |

### Trace one Rust allocation

Predict the length, capacity and ownership after each line. Think about the heap buffer separately from the small Vec value containing its pointer, length and capacity.

```rust
let mut bytes = Vec::<u8>::with_capacity(4096);
bytes.resize(4096, 7);
bytes.clear();
let moved = bytes;
drop(moved);
```

### Seven reading questions

Close the PDF and answer in your own words.

1. In C, a local variable holds the result of malloc(64). What happens to the variable and the allocated block when the function returns? How could the caller retain access?
2. What does malloc receive, and what does it return on success and failure? Why can reading the newly allocated bytes as initialized integers be a bug?
3. If free receives only a pointer, how might the allocator recover the block’s size? Sketch one possible layout.
4. Two C pointers refer to the same allocation. One is passed to free. What goes wrong if the other is dereferenced or freed?
5. In the Rust example, which operation removes the elements, which transfers ownership, and which releases the buffer to the allocator?
6. Why might a second allocation succeed without a system call? Connect this to the distinction between user mode and kernel mode from Chapter 6.
7. A service drops a large collection and its RSS barely moves. Give two explanations and one measurement that could help distinguish them.

**Checkpoint:** Draw the three layers below. Label the layer that knows which objects are live, which ranges are reusable, and which pages reside in RAM.

```text
Application  →  allocator  →  operating system
             ←             ←
```

## 2. Read Chapter 17 — Free-Space Management

[Open Chapter 17](https://pages.cs.wisc.edu/~remzi/OSTEP/vm-freespace.pdf) · 30 minutes plus 10 minutes for questions

| Section | What to look for |
| --- | --- |
| §17.1 | Identify the assumptions behind a fixed-size heap and variable-size requests. |
| §17.2 · Read closely | Follow each change to the free list during splitting, freeing and coalescing. Trace the location of allocator metadata. |
| §17.3 · Read closely | Run first fit, best fit and worst fit against the same list of holes. Consider both search cost and the leftovers. |
| §17.4 · Skim | Pick one idea from segregated lists or buddy allocation and explain which operation it simplifies. |

### Seven reading questions

1. How does internal fragmentation differ from external fragmentation? Give a numerical example of each.
2. A 40-byte free block starts at offset 8. If you allocate 12 bytes from its front, where does the remainder start and how large is it?
3. What condition lets two free ranges merge? Why is being neighbors in a list insufficient?
4. Why can moving a live block to close a gap break a C program? Which references would have to change?
5. Given free blocks of 24, 16 and 40 bytes in address order, which block does each policy select for a 12-byte request? Assume live blocks separate the holes.
6. How can keeping the free list sorted by address simplify freeing a block? What work does insertion require?
7. A 64-byte arena has 32 bytes free. What additional measurement would let you decide whether a 24-byte request can succeed in this lab?

## 3. Implement the Rust lab

Allow 60–90 minutes. From the root of rust-learning, create `src/bin/arena_lab.rs`. Simulate offsets in safe Rust. Use a 64-byte arena with half-open ranges (`[0, 16)` contains offsets 0 through 15), byte alignment, no headers, no growth, and no relocation of live blocks. The free list stores available ranges, and the map records live allocations by starting offset. Both use ordinary Rust collections.

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Block {
    start: usize,
    len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Arena {
    free: Vec<Block>,
    live: BTreeMap<usize, usize>,
}

impl Arena {
    fn new() -> Self {
        Self {
            free: vec![Block { start: 0, len: 64 }],
            live: BTreeMap::new(),
        }
    }

    fn alloc(&mut self, size: usize) -> Option<usize> {
        todo!()
    }

    fn release(&mut self, start: usize) -> Result<(), &'static str> {
        todo!()
    }

    fn stats(&self) -> (usize, usize) {
        // Return (total free bytes, largest free block).
        todo!()
    }
}

fn main() {
    // Replay the fragmentation trace:
    // 1. Allocate A, B, C, D (16 bytes each)
    // 2. Free A and C, then request 24 bytes (should fail)
    // 3. Free B (coalesce both sides), retry 24 bytes as E (should succeed at 0)
    // 4. Free E and D
    // Print the free ranges and stats after each step.
}
```

### A. Allocate using first fit

- Reject zero-sized requests. Find the first range in address order large enough for the entire request.
- Allocate from the front. Remove an exact fit or keep the smaller remainder. Record the live offset and size.
- Return Some(start) on success. Offset zero is a valid allocation. On failure return None and preserve all state.

### B. Release and coalesce

- Look up the exact live starting offset. Reject an unknown offset, an interior offset, or a repeated release before that offset is reused.
- Insert the released block in address order. Merge touching ranges on both sides. Freeing B between already-free A and C is the test that catches a one-sided merge.
- Compute total free bytes and the largest hole. Both are zero for a full arena.

### C. Write tests before running the full trace

Put a test module in the same file. Start with one test and run it as you implement each operation.

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_fit_exhausts_the_arena() {
        let mut arena = Arena::new();
        assert_eq!(arena.alloc(64), Some(0));
        assert_eq!(arena.stats(), (0, 0));
        assert_eq!(arena.alloc(1), None);
        assert_eq!(arena.release(0), Ok(()));
        assert_eq!(arena.stats(), (64, 64));
    }
}
```

Add tests for these cases.

| Case | Assertion |
| --- | --- |
| Split | Allocate 12, then 8. Check both offsets and the remaining range. |
| External fragmentation | After freeing A and C, 32 bytes are free, the largest hole is 16 and the 24-byte request fails. Clone the arena first and compare it afterward. |
| Both neighbors | Free B. Verify one 48-byte hole, a successful retry at offset 0 and D still live at offset 48. |
| Invalid requests | Reject allocations of 0 and 65 bytes, an interior release and a double release. Verify state after each failure. |
| Full recovery | Release all remaining live blocks in different orders. Each run ends with one free range [0, 64). |

After every operation, check that live bytes plus free bytes equal 64. Also check that each offset belongs to exactly one range. A missing byte and an overlapping byte can cancel out in the total.

```bash
cargo test --bin arena_lab
cargo run --bin arena_lab
```

## 4. Optional Linux observation — does RSS follow live bytes?

Allow 20–30 minutes. This experiment uses actual heap allocations. Your 64-byte simulator stores offsets and cannot measure physical memory use.

In a separate file, `src/bin/rss_probe.rs`, print std::process::id() and pause for Enter at each stage using std::io::stdin().read_line(). Keep one outer vector holding 1,024 separate Vec<u8> buffers. Use 64 KiB per buffer, for 64 MiB total payload.

1. Pause before allocating.
2. Fill each buffer with nonzero bytes so the pages are touched. Keep them live and pause.
3. Clear the outer vector to drop all inner buffers. Keep the process alive and pause.
4. Allocate and touch the same number of buffers again. Pause before exit.

Run `cargo run --release --bin rss_probe` in the guest. In a second guest terminal, set PID to the printed number. Repeat the grep command at every pause.

```bash
read -r -p "Worker PID: " PID
grep -E '^(VmSize|VmRSS|RssAnon):' "/proc/$PID/status"
```

| Stage | Live payload MiB | VmSize KiB | VmRSS KiB | RssAnon KiB |
| --- | ---: | ---: | ---: | ---: |
| Before | 0 | | | |
| Touched | 64 | | | |
| Cleared | 0 | | | |
| Refilled | 64 | | | |

An allocator can retain freed storage for reuse or return pages to the OS. Either outcome is valid. RSS includes other resident memory in the process. Record the observed direction and explain what the measurement alone leaves uncertain.

## 5. Final comprehension check

1. Which exact operation first produced enough total free space for 24 bytes? When did a contiguous range first become available after the arena filled?
2. What bug would you see if release merged only with the left neighbor?
3. Why did a failed request leave the arena unchanged? Which assertion demonstrates that?
4. Suppose a 64-byte arena has free holes `[0, 24)` and `[32, 48)` (with live blocks at `[24, 32)` and `[48, 64)`), and receives requests of `12` then `20` bytes. Why do first fit and best fit diverge here, and what would changing the request order do?
5. Which assumptions would change if each allocation required a header and 16-byte alignment?
6. How can a contiguous virtual allocation span nonadjacent physical frames? Connect this to your earlier paging lab.
7. A service frees most of its objects but its RSS stays high. What would you measure over repeated load cycles to distinguish reuse from a growing live heap?

### Takeaways — after running the lab

- **External fragmentation & coalescing (from the `arena_lab` trace):** Total free bytes alone cannot predict whether an allocation succeeds — after freeing A and C, 32 bytes are free across `[0, 16)` and `[32, 48)` (largest hole = 16), so a 24-byte request fails. Freeing B bridges the gap via two-sided coalescing into `[0, 48)`, letting the same 24-byte request succeed at offset 0.
- **Placement policy tradeoff (first fit vs. best fit):** From holes `[0, 24)` and `[32, 48)` under requests of `12` then `20`, first fit splits `[0, 24)` into `[12, 24)` and fails on `20`, while best fit uses `[32, 48)` and preserves `[0, 24)` so `20` fits. Earlier placement choices govern future fragmentation, and one trace only shows a single tradeoff — comparing policies broadly requires multiple request patterns.
- **What surprised me / what I got wrong:**
- **The mechanism that explains it:**
- **What I would check in a production service:**

### Completion note

- Date and environment:
- Reading questions answered:
- Tests passed and any unresolved cases:
- Evidence for the failed request and successful retry:
- Optional RSS observations:

**Finish line:** Reproduce the failure and recovery, pass the tests, and explain why object lifetime, allocator reuse and page residency can change independently.

**Next:** [Chapter 20 — Paging: Smaller Tables](https://pages.cs.wisc.edu/~remzi/OSTEP/vm-smalltables.pdf). Compare sparse and clustered mappings with the same number of live pages.
