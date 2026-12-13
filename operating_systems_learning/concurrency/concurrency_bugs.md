# Concurrency Bugs (OSTEP Chapter 32)

## Deadlock

The biggest source of bugs in concurrency code is the deadlock problem: all entities end up waiting for one another and hence making no progress - the system halts. Examples of deadlocks are everywhere:

Deadlocks stem from having resource dependency cycles in the dependency graph. The simplest form of such cycle:

```text
thread T1:               thread T2:
    acquire(lock_A);         acquire(lock_B);
    acquire(lock_B);         acquire(lock_A);
    ...                      ...
```

T1's code order results in `lock_B` depending on `lock_A` while T2's code order results in the opposite, forming a cycle. If T2 gets scheduled and acquires `lock_B` right after T1 acquires `lock_A`, they are stuck. In real-world code, the code logic will be much more complicated and encapsulated, so deadlock problems are way harder to identify.

### Dining philosophers

The famous dining philosophers problem is a great thought experiment for demonstrating deadlocks: philosophers sit around a table with forks between them, each philosopher spends time to think or eat; when one attempts to eat, must grab the fork on their left and on their right.

If every philosopher always grabs the fork on the left before grabbing the fork on the right, there could be deadlocks: each philosopher grabs the fork on their left at roughly the same time and none is able to grab the fork on their right. A classic solution is to break the dependency: let one specific philosopher always grab the fork on the right before grabbing the fork on the left.

### Conditions for deadlock

There has also been a long line of research on deadlocks. Theoretically, four conditions need to hold for a deadlock to occur:

- **Mutual exclusion:** threads claim exclusive control of resources that they have acquired
- **Hold-and-wait:** threads hold resources allocated to them while waiting for additional resources
- **No preemption:** resources cannot be forcibly removed from holders
- **Circular wait:** there exists a circular chain of threads s.t. each holds some resources being requested by the next thread in chain

### Approaches

Accordingly, to tackle the deadlocks problem, we could take the following approaches, trying to break some of the conditions (see Chapter 32 of the book for detailed examples):

- **Prevention (in advance)**
  - *Avoid circular wait:* sort the locks in a partial order, and whenever the code wants to acquire locks, adhere to this order
  - *Avoid hold-and-wait:* acquire all locks at once, atomically, through e.g. always acquiring a meta-lock
  - *Allow preemption:* use a `trylock()` interface on `lock_B` and revert `lock_A` if B is not available at the time
  - *Avoid mutual exclusion:* use lock-free data structures with the help of powerful hardware atomic instructions
- **Avoidance (at run-time) via scheduling:** don't schedule threads that could deadlock with each other at the same time
- **Recovery (after detection):** allow deadlocks to occur but reserve the ability to revert system state (rolling back or just rebooting)

## Non-deadlock bugs

Apart from deadlocks, most of the other bugs are due to forgetting to apply synchronization, according to Lu et al.'s study:

- **Atomicity violation:** a code region is intended to be atomic, but the atomicity is not enforced (e.g., by locking)
- **Order violation:** logic A should always be executed before B, but the order is not enforced (e.g., by condition variables)
