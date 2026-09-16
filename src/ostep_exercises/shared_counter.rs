/*
Start four threads, each incrementing a shared counter one million times.

Implement it using Arc<Mutex<usize>>.
Implement another version using Arc<AtomicUsize> with Ordering::SeqCst.
Verify both finish at 4,000,000, and compare runtime in a release build.

Safe Rust prevents the ordinary unsynchronized shared-counter example from compiling. Understand that compiler error; you don’t need to introduce unsafe to reproduce the race.
*/

// Arc = "Atomically Reference Counted". A shared-ownership smart pointer: many
// owners point at one heap allocation, and the allocation is freed when the last
// owner goes away. The "atomically" part means the refcount itself is updated with
// atomic instructions, which is what makes it safe to share across threads.
// (Rc is the cheaper single-threaded sibling; the compiler will refuse to send it
// to another thread.)
//
// Mutex = the lock from your chapter notes. In Rust the lock *wraps* the data it
// protects rather than sitting next to it, so you cannot reach the counter without
// going through the lock. That's the type system enforcing the discipline for you.
use std::sync::{Arc, Mutex};
use std::thread;
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn run_mutex_version() {
    // Arc<Mutex<i32>>: read the nesting outside-in. Arc gives all four threads
    // shared access to the same Mutex; the Mutex gives exclusive access to the
    // integer inside. Note that `0` infers as i32 here, not usize as the exercise
    // asks; write `Mutex::new(0usize)` if you want to match the brief exactly.
    let counter = Arc::new(Mutex::new(0));

    // Holds the four JoinHandles so we can wait on the threads later. Element type
    // is inferred from the push() below.
    let mut handles = vec![];

    for _ in 0..4 {
        // Bump the refcount and get a second pointer to the *same* counter. This
        // is a new binding that shadows the outer `counter` for the rest of the
        // loop body. We need a fresh clone per thread because the closure below
        // takes ownership of whatever it captures, and the outer `counter` can
        // only be given away once.
        //
        // Arc::clone is cheap: it copies the pointer and increments a counter. It
        // does NOT copy the Mutex or the integer.
        let counter = Arc::clone(&counter);

        // thread::spawn starts an OS thread immediately and hands back a
        // JoinHandle, which is our receipt for waiting on it later.
        //
        // `move` forces the closure to take the captured `counter` by value
        // instead of borrowing it. Required here: a borrow would be tied to this
        // function's stack frame, and the compiler can't prove the thread dies
        // before that frame does.
        handles.push(thread::spawn(move || {
            for _ in 0..1_000_000 {
                // lock() is the `acquire()` from your notes. It blocks (parks the
                // thread) until the lock is free.
                //
                // It returns a Result because a Mutex becomes "poisoned" if some
                // thread panics while holding it — a signal that the data may be
                // in a half-updated state. unwrap() says "propagate that panic to
                // me", which is fine for an exercise.
                //
                // The Ok value is a MutexGuard, not the number itself. The guard
                // is proof of ownership of the lock, and it derefs to the inner
                // value.
                let mut num = counter.lock().unwrap();

                // `*num` dereferences through the guard to reach the i32.
                *num += 1;

                // No explicit unlock. `num` goes out of scope at the closing brace
                // of this loop iteration, its Drop impl runs, and that releases the
                // lock. This is RAII, and it's why Rust code can't forget to
                // release a lock on an early return or a panic.
                //
                // Consequence worth noticing: we acquire and release 1,000,000
                // times per thread rather than holding the lock across the whole
                // loop. That's 4M lock operations under heavy contention, which is
                // exactly why this version will lose the benchmark.
            }
        }));
    }

    // Iterating a Vec by value (not &handles) consumes it and yields owned
    // JoinHandles, which is necessary because join() takes `self`.
    for handle in handles {
        // Blocks until that thread finishes. This is what guarantees all the
        // increments are done before we print; without it main could exit early
        // and we'd see a number below 4,000,000.
        //
        // Result again: Err means that thread panicked.
        handle.join().unwrap();
    }

    // Same lock/guard dance to read the value. The temporary guard lives until the
    // end of this statement, then unlocks.
    println!("Result: {}", *counter.lock().unwrap());
}

pub fn run_atomic_version() {
    // No Mutex this time. AtomicUsize is a usize that the CPU can read-modify-write
    // in one indivisible instruction, so it needs no separate lock to protect it.
    // This is the hardware support your notes describe (fetch-and-add), exposed
    // directly as a type.
    //
    // Arc is still needed: atomicity of the value says nothing about who owns the
    // allocation or when it's freed.
    let counter = Arc::new(AtomicUsize::new(0));
    let mut handles = vec![];

    for _ in 0..4 {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            for _ in 0..1_000_000 {
                // Exactly the FETCH_AND_ADD from your notes: adds 1 and returns the
                // previous value, indivisibly. We ignore the return value here.
                //
                // Note this takes &self, not &mut self — no `mut` binding needed,
                // no guard handed back, nothing to unlock. On x86 this compiles to
                // roughly a single `lock xadd` instruction.
                //
                // Ordering is the memory-ordering guarantee: how much the compiler
                // and CPU are allowed to reorder surrounding memory operations.
                // SeqCst (sequentially consistent) is the strongest and least
                // surprising: every thread observes all SeqCst operations in one
                // single global order. For a bare counter, Ordering::Relaxed would
                // actually be correct and slightly faster, since we never use the
                // counter to synchronize access to *other* data.
                counter.fetch_add(1, Ordering::SeqCst);
            }
        }));
    }

    for handle in handles {
        handle.join().unwrap();
    }

    // Atomics are read with load() rather than a plain dereference, because the
    // read itself needs an ordering.
    println!("Result: {}", counter.load(Ordering::SeqCst));
}

// On the last part of the exercise: the reason you can't write the naive racy
// version in safe Rust is that sharing a plain `&mut usize` with four threads
// requires four simultaneous mutable borrows of one value, and the borrow checker
// allows only one. Relatedly, thread::spawn demands that everything the closure
// captures is Send, and that shared references to it are Sync — a bare integer
// behind a shared reference gives you no way to mutate it at all. Arc<Mutex<T>>
// and the atomics are precisely the types that satisfy those bounds, which is why
// the data race is a compile error rather than a wrong number at runtime.
