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
        // Reject zero-sized allocations without changing state.
        if size == 0 {
            return None;
        }

        // First fit: find the first free block (in address order) large enough to hold `size`.
        // The `?` returns `None` immediately if no block fits, leaving the arena unchanged.
        let idx = self.free.iter().position(|b| b.len >= size)?;
        let start = self.free[idx].start;

        // Carve `size` bytes from the front of the chosen block.
        if self.free[idx].len == size {
            // Exact fit: remove the block from the free list completely.
            self.free.remove(idx);
        } else {
            // Split: advance the free block's start past the allocated bytes and shrink its length.
            self.free[idx].start += size;
            self.free[idx].len -= size;
        }

        // Record the live allocation by its starting offset so `release` can look up its size.
        self.live.insert(start, size);
        Some(start)
    }

    fn release(&mut self, start: usize) -> Result<(), &'static str> {
        // Remove the exact starting offset from `live`.
        // Fails for unknown offsets, interior offsets, or double frees without touching `free`.
        let len = self
            .live
            .remove(&start)
            .ok_or("unknown or already freed offset")?;

        // Find where the released block belongs so `free` stays sorted by `start`.
        let pos = self
            .free
            .iter()
            .position(|b| b.start > start)
            .unwrap_or(self.free.len());
        self.free.insert(pos, Block { start, len });

        // Coalesce with the right neighbor if their byte ranges touch.
        // Merging right first keeps `pos` valid for the left-neighbor check below.
        if pos + 1 < self.free.len()
            && self.free[pos].start + self.free[pos].len == self.free[pos + 1].start
        {
            self.free[pos].len += self.free[pos + 1].len;
            self.free.remove(pos + 1);
        }

        // Coalesce with the left neighbor if their byte ranges touch.
        if pos > 0 && self.free[pos - 1].start + self.free[pos - 1].len == self.free[pos].start {
            self.free[pos - 1].len += self.free[pos].len;
            self.free.remove(pos);
        }

        Ok(())
    }

    fn stats(&self) -> (usize, usize) {
        // Return (total free bytes, largest free block). Both are 0 when `free` is empty.
        let mut total = 0;
        let mut largest = 0;
        for block in &self.free {
            total += block.len;
            largest = largest.max(block.len);
        }
        (total, largest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_invariants(arena: &Arena) {
        let free_bytes: usize = arena.free.iter().map(|b| b.len).sum();
        let live_bytes: usize = arena.live.values().sum();
        assert_eq!(free_bytes + live_bytes, 64);

        for pair in arena.free.windows(2) {
            assert!(pair[0].start + pair[0].len < pair[1].start);
        }

        let mut owners = [0u8; 64];
        for block in &arena.free {
            assert!(block.len > 0);
            assert!(block.start + block.len <= 64);
            for offset in block.start..block.start + block.len {
                owners[offset] += 1;
            }
        }

        for (&start, &len) in &arena.live {
            assert!(len > 0);
            assert!(start + len <= 64);
            for offset in start..start + len {
                owners[offset] += 1;
            }
        }
        assert!(owners.iter().all(|&count| count == 1));
    }

    #[test]
    fn exact_fit_exhausts_the_arena() {
        let mut arena = Arena::new();
        assert_eq!(arena.alloc(64), Some(0));
        assert_eq!(arena.stats(), (0, 0));
        assert_eq!(arena.alloc(1), None);
        assert_eq!(arena.release(0), Ok(()));
        assert_eq!(arena.stats(), (64, 64));
    }

    #[test]
    fn split_carves_from_front() {
        let mut arena = Arena::new();
        assert_invariants(&arena);

        assert_eq!(arena.alloc(12), Some(0));
        assert_invariants(&arena);

        assert_eq!(arena.alloc(8), Some(12));
        assert_invariants(&arena);

        assert_eq!(arena.free, vec![Block { start: 20, len: 44 }]);
        assert_eq!(arena.stats(), (44, 44));
    }

    #[test]
    fn external_fragmentation_rejects_24_when_32_free() {
        let mut arena = Arena::new();
        let a = arena.alloc(16).unwrap();
        let _b = arena.alloc(16).unwrap();
        let c = arena.alloc(16).unwrap();
        let _d = arena.alloc(16).unwrap();
        assert_invariants(&arena);
    
        assert_eq!(arena.release(a), Ok(()));
        assert_invariants(&arena);
        assert_eq!(arena.release(c), Ok(()));
        assert_invariants(&arena);
    
        assert_eq!(arena.stats(), (32, 16));
    
        // Snapshot the arena before the failing request so we can prove state didn't change.
        let before = arena.clone();
        assert_eq!(arena.alloc(24), None);
        assert_eq!(arena, before);
        assert_invariants(&arena);
    }

    #[test]
    fn coalesce_both_neighbors_and_retry() {
        let mut arena = Arena::new();
        let a = arena.alloc(16).unwrap();
        let b = arena.alloc(16).unwrap();
        let c = arena.alloc(16).unwrap();
        let d = arena.alloc(16).unwrap();

        assert_eq!(arena.release(a), Ok(()));
        assert_eq!(arena.release(c), Ok(()));
        assert_eq!(arena.release(b), Ok(()));
        assert_invariants(&arena);

        assert_eq!(arena.free, vec![Block { start: 0, len: 48 }]);
        assert_eq!(arena.stats(), (48, 48));

        assert_eq!(arena.alloc(24), Some(0));
        assert_invariants(&arena);
        assert_eq!(arena.live.get(&d), Some(&16));
        assert_eq!(arena.stats(), (24, 24));
    }

    #[test]
    fn invalid_requests_preserve_state() {
        let mut arena = Arena::new();
        let a = arena.alloc(16).unwrap();
        assert_invariants(&arena);

        let before = arena.clone();
        assert_eq!(arena.alloc(0), None);
        assert_eq!(arena, before);

        assert_eq!(arena.alloc(65), None);
        assert_eq!(arena, before);

        assert!(arena.release(a + 4).is_err());
        assert_eq!(arena, before);

        assert_eq!(arena.release(a), Ok(()));
        assert_invariants(&arena);
        let after_release = arena.clone();
        assert!(arena.release(a).is_err());
        assert_eq!(arena, after_release);
        assert_invariants(&arena);
    }

    #[test]
    fn full_recovery_in_different_orders() {
        let orders = [
            [0, 16, 32, 48],
            [48, 32, 16, 0],
            [16, 32, 0, 48],
            [0, 32, 16, 48],
        ];

        for order in orders {
            let mut arena = Arena::new();
            for _ in 0..4 {
                assert!(arena.alloc(16).is_some());
                assert_invariants(&arena);
            }

            for offset in order {
                assert_eq!(arena.release(offset), Ok(()));
                assert_invariants(&arena);
            }

            assert_eq!(arena.free, vec![Block { start: 0, len: 64 }]);
            assert!(arena.live.is_empty());
            assert_eq!(arena.stats(), (64, 64));
        }
    }
}

fn print_state(step: &str, arena: &Arena, result: &str) {
    let ranges: Vec<String> = arena
        .free
        .iter()
        .map(|b| format!("[{}, {})", b.start, b.start + b.len))
        .collect();
    let (total_free, largest_hole) = arena.stats();
    println!(
        "{step:<22} | free={:<20} | total={total_free:>2} | largest={largest_hole:>2} | ret={result}",
        format!("[{}]", ranges.join(", "))
    );
}

fn main() {
    let mut arena = Arena::new();
    print_state("create arena", &arena, "-");

     let a = arena.alloc(16).unwrap();
    let b = arena.alloc(16).unwrap();
    let c = arena.alloc(16).unwrap();
    let d = arena.alloc(16).unwrap();
    print_state("Alloc A, B, C, D", &arena, &format!("({a}, {b}, {c}, {d})"));
 
    let res = arena.release(a);
    print_state("Free A", &arena, &format!("{res:?}"));
 
    let res = arena.release(c);
    print_state("Free C", &arena, &format!("{res:?}"));
 
    let res = arena.alloc(24);
    print_state("Request 24 bytes", &arena, &format!("{res:?}"));
 
    let res = arena.release(b);
    print_state("Free B & coalesce", &arena, &format!("{res:?}"));
 
    let e = arena.alloc(24);
    print_state("Retry 24 bytes as E", &arena, &format!("{e:?}"));
 
    let _ = arena.release(e.unwrap());
    let _ = arena.release(d);
    print_state("Free E and D", &arena, "Ok(())");
}
