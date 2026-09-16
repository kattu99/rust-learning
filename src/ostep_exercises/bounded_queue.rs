/*
Build your own queue using this structure:

struct State<T> {
    items: VecDeque<T>,
    closed: bool,
}

struct BoundedQueue<T> {
    state: Mutex<State<T>>,
    not_empty: Condvar,
    not_full: Condvar,
    capacity: usize,
}

Implement these operations yourself:

fn push(&self, item: T) -> Result<(), T>;
fn pop(&self) -> Option<T>;
fn close(&self);

Required behavior:

push waits while full, but returns the item as an error if closed.
pop waits while empty and open.
After closure, consumers drain remaining items; pop returns None when closed and empty.
close wakes all waiting producers and consumers.
Use while to recheck predicates after waking.

Rust’s important detail: Condvar::wait takes your mutex guard, releases the lock while waiting, and returns a guard after reacquiring it.

3. Multiple workers and shutdown — 45–60 minutes

Add three producers with distinct ID ranges and three consumers.
Have each consumer collect IDs into its own local vector and return it when joined.
Main joins producers, closes the queue, then joins consumers.
Combine and sort the returned vectors; verify every expected ID appears exactly once.
Repeat with capacities 1, 8, and 1024.

Safe Rust helps prevent data races, but you can still create deadlocks, missed notifications, and incorrect shutdown behavior.

*/

use std::collections::VecDeque;
use std::sync::{Mutex, Condvar};
use std::thread;
use std::sync::Arc;

struct State<T> {
    items: VecDeque<T>,
    closed: bool,
}

struct BoundedQueue<T> {
    state: Mutex<State<T>>,
    not_empty: Condvar,
    not_full: Condvar,
    capacity: usize,
}

impl<T> BoundedQueue<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            state: Mutex::new(State {
                items: VecDeque::new(),
                closed: false,
            }),
            not_empty: Condvar::new(),
            not_full: Condvar::new(),
            capacity,
        }
    }

    pub fn publish(&self, item: T) -> Result<(), T> {
        let mut state = self.state.lock().unwrap();
        // Wait while full *and still open*. If we ignore `closed` here, a
        // producer parked on a full queue never notices shutdown and deadlocks.
        while state.items.len() >= self.capacity && !state.closed {
            state = self.not_full.wait(state).unwrap();
        }
        if state.closed {
            return Err(item);
        }
        state.items.push_back(item);
        self.not_empty.notify_all();
        Ok(())
    }

    pub fn consume(&self) -> Option<T> {
        let mut state = self.state.lock().unwrap();
        while state.items.is_empty() && !state.closed {
            state = self.not_empty.wait(state).unwrap();
        }
        let item = state.items.pop_front()?;
        self.not_full.notify_all();
        Some(item)
    }

    pub fn close(&self) {
        let mut state = self.state.lock().unwrap();
        state.closed = true;
        self.not_empty.notify_all();
        self.not_full.notify_all();
    }
}

pub fn run() {
    let queue = Arc::new(BoundedQueue::new(10));

    let producer_queue = Arc::clone(&queue);
    let consumer_queue = Arc::clone(&queue);

    let producer = thread::spawn(move || {
        for i in 0..10 {
            producer_queue.publish(i).unwrap();
        }
        producer_queue.close();
    });

    let consumer = thread::spawn(move || {
        while let Some(item) = consumer_queue.consume() {
            println!("Consumed: {}", item);
        }
    });

    producer.join().unwrap();
    consumer.join().unwrap();
}

const PRODUCER_COUNT: usize = 3;
const CONSUMER_COUNT: usize = 3;
const IDS_PER_PRODUCER: usize = 1000;

pub fn run_multiple_workers() {
    for capacity in [1, 8, 1024] {
        run_multiple_workers_with_capacity(capacity);
    }
}

fn run_multiple_workers_with_capacity(capacity: usize) {
    let queue = Arc::new(BoundedQueue::new(capacity));
    let mut producers = vec![];
    let mut consumers = vec![];

    for producer_id in 0..PRODUCER_COUNT {
        let queue = Arc::clone(&queue);
        let start = producer_id * IDS_PER_PRODUCER;
        let end = start + IDS_PER_PRODUCER;
        producers.push(thread::spawn(move || {
            for id in start..end {
                queue.publish(id).expect("queue closed before producers finished");
            }
        }));
    }

    for _ in 0..CONSUMER_COUNT {
        let queue = Arc::clone(&queue);
        // Each consumer owns its Vec. No extra lock: the join handle *is* the
        // channel that hands the collected IDs back to main.
        consumers.push(thread::spawn(move || {
            let mut ids = Vec::new();
            while let Some(id) = queue.consume() {
                ids.push(id);
            }
            ids
        }));
    }

    // Join producers first so every ID is in the queue (or already consumed).
    // Close next so waiting consumers observe "closed and empty" instead of
    // parking forever. Only then join consumers — joining them before close
    // deadlocks if the queue drains before the last publish.
    for producer in producers {
        producer.join().unwrap();
    }
    queue.close();

    let mut all_ids = Vec::new();
    for consumer in consumers {
        all_ids.extend(consumer.join().unwrap());
    }
    all_ids.sort();

    let expected: Vec<usize> = (0..PRODUCER_COUNT * IDS_PER_PRODUCER).collect();
    assert_eq!(
        all_ids, expected,
        "capacity {capacity}: expected every id exactly once"
    );
    println!(
        "Multiple workers (capacity {capacity}): {} ids verified",
        all_ids.len()
    );
}
    