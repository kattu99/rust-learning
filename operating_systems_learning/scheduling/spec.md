# Scheduling: Multi-tenant job scheduler simulator

**Estimated time:** 3.5 hours

Build a deterministic, single-threaded simulator where jobs have:

- Arrival time
- Required CPU ticks
- Tenant
- Completion time

Implement four policies:

- FIFO
- Round Robin with a two-tick quantum
- Weighted tenant scheduling using an `A, B, C, C` pattern for a 1:1:2 allocation
- Lottery scheduling using tickets and a seeded random-number generator

Run identical workloads through each policy and report:

- Average turnaround time
- Average response time
- Wait time
- Per-tenant CPU allocation
- Execution timeline

**What it teaches:** preemption, time slices, responsiveness versus throughput, starvation, fairness, proportional-share scheduling, and reproducible simulations.

This is a scheduler simulation — not actual threads or OS context switching.

## Lab 1 specification: Scheduling simulator

### Data model

```rust
struct Job {
    id: String,
    tenant: TenantId,
    arrival_tick: u64,
    required_ticks: u64,
}
```

The simulator should produce something like:

```rust
struct JobResult {
    first_run_tick: u64,
    completion_tick: u64,
    total_wait_ticks: u64,
}
```

Use a logical clock. Do not use actual threads, sleeping, or wall-clock time.

### Required schedulers

- `FifoScheduler`
- `RoundRobinScheduler { quantum: 2 }`
- `WeightedRoundRobinScheduler`
- `LotteryScheduler { seed }`

Give them a common interface:

```rust
trait Scheduler {
    fn enqueue(&mut self, job: Job);
    fn next_job(&mut self) -> Option<JobId>;
}
```

### Workloads

Test at least these scenarios:

- One long job followed by several short jobs
- Jobs arriving at different times
- One tenant submitting far more work than the others
- Three tenants with target weights of 1:1:2
- A job arriving while another job is using its time slice

### Questions to answer

- Why does FIFO produce poor response time for short jobs behind a long job?
- How does reducing the round-robin quantum affect responsiveness?
- What overhead would an extremely small quantum cause in a real OS?
- Does weighted round robin deliver the intended allocation when one tenant has no work?
- Does lottery scheduling converge toward its ticket allocation?
- Can any policy starve a job?

### Completion criteria

The lab is complete when:

- All four policies run the same workload.
- New arrivals are handled at the correct logical tick.
- Round robin preempts jobs after two ticks.
- Weighted scheduling approximates 25% / 25% / 50% when all tenants are backlogged.
- Lottery results are repeatable with the same seed.
- Tests cover idle periods, simultaneous arrivals, and job completion mid-quantum.
- The program prints a timeline and summary metrics.
