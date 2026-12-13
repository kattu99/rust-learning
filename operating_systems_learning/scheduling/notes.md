# Lab 1: Multi-tenant Job Scheduler Simulator

Deterministic single-threaded CPU scheduler simulator (`src/ostep_exercises/scheduling/mod.rs`) implementing FIFO, Round Robin (`q=2`), Weighted Round Robin (`A, B, C, C` for `1:1:2`), and seeded Lottery scheduling (`1:1:2`).

## Measurements

### Same workload (`A=8, B=8, C=16`, all arriving at tick 0)

| Policy | Avg turnaround | Avg response | Avg wait | Backlogged window | Window shares (A / B / C) |
| --- | --- | --- | --- | --- | --- |
| FIFO | 18.67 | 8.00 | 8.00 | `0..8` | 100% / 0% / 0% |
| RR `q=2` | 24.67 | 2.00 | 14.00 | `0..20` | 40% / 30% / 30% |
| WRR `1:1:2` | 30.33 | 1.00 | 19.67 | `0..29` | 28% / 24% / 48% |
| Lottery (`seed=42`) | 28.33 | 5.33 | 17.67 | `0..26` | 27% / 12% / 62% |

Whole-run shares are always `25% / 25% / 50%` for every policy (since every job eventually finishes its requested ticks), which is why fairness must be measured over the **backlogged window** while all tenants are competing.

### Convoy workload (`long=10`, `s1=1`, `s2=1`, `s3=1`, all arriving at tick 0)

| Policy | Avg turnaround | Avg response | Avg wait |
| --- | --- | --- | --- |
| FIFO | 11.50 | 8.25 | 8.25 |
| RR `q=10` | 11.50 | 8.25 | 8.25 |
| RR `q=2` | 6.25 | 2.25 | 3.00 |
| RR `q=1` | 5.50 | 1.50 | 2.25 |

### WRR when C is idle (`A=16, B=16`)

- Timeline: `A B A B A B ...` (no idle ticks)
- Window `0..31`: tenant 0 = `52%`, tenant 1 = `48%` (preserves the `1:1` relative ratio between active tenants)

## Questions

### 1. Why does FIFO produce poor response time for short jobs behind a long job?

FIFO is **non-preemptive**: once `long` starts, nothing can take the CPU away until all 10 ticks finish. `s1`, `s2`, and `s3` sit in the queue unable to start until ticks 10, 11, and 12 (avg response `8.25` vs `1.50` under RR `q=1`). This is the **convoy effect**.

### 2. How does reducing the round-robin quantum affect responsiveness?

Smaller quantums improve responsiveness because each waiting job gets its first turn within at most `(N - 1) × q` ticks (`convoy` avg response dropped `8.25 → 2.25 → 1.50` as `q` went `10 → 2 → 1`). The tradeoff is turnaround on equal-ish workloads: on `same`, RR `q=2` raised avg turnaround from `18.67` (FIFO) to `24.67` because slicing stretches every job out instead of finishing them one by one.

### 3. What overhead would an extremely small quantum cause in a real OS?

Two costs dominate:
- **Direct context-switch cost:** every quantum boundary triggers a timer interrupt, traps into the kernel, saves the outgoing task's registers/PC/stack pointer, runs the scheduler, and restores the incoming task's state. When context-switch time is a large fraction of the quantum, CPU throughput collapses.
- **Indirect hardware cost (cache & TLB pollution):** switching tasks evicts the previous working set from L1/L2 caches, TLB, and branch predictors. With an overly tiny quantum, each task stalls on cold cache misses and gets preempted again right as its cache warms up.

### 4. Does weighted round robin deliver the intended allocation when one tenant has no work?

WRR does **not** leave the idle tenant's slots empty — it is **work-conserving**. In `WeightedRoundRobinScheduler::next_job`, empty queues are skipped immediately, so unused CPU is redistributed to active tenants in proportion to their weights (`C` idle → `A` and `B` get `50% / 50%`, preserving their `1:1` relative ratio; `A` idle → `B` and `C` get `33% / 67%`, preserving `1:2`).

### 5. Does lottery scheduling converge toward its ticket allocation?

Yes over **long runs** (by the Law of Large Numbers — over 4,000 ticks in the convergence test, shares land within ±3% of `25% / 25% / 50%`), but **not over short runs**. Random variance creates streaks: with `seed=42` on the 26-tick backlogged window, Tenant 1 got only `12%` despite holding `25%` of the tickets.

### 6. Can any policy starve a job?

Starvation means a runnable job is denied CPU **indefinitely** (never makes progress), not merely delayed:
- **FIFO:** cannot starve on finite jobs (every job ahead eventually finishes and new arrivals queue behind it), though a single infinite-loop job will starve everything behind it because there is no preemption.
- **RR:** cannot starve — every runnable job is guaranteed a turn within `N` slices.
- **WRR:** a tenant with weight `0` (missing from `pattern`) strictly starves forever (caught up front by `validate`/`accepts`); any tenant in `pattern` is guaranteed turns every cycle (though within a single tenant's FIFO queue, an infinite job would starve that tenant's later jobs).
- **Lottery:** `0` tickets strictly starves; with ≥ 1 ticket, starvation is avoided only **probabilistically** — there is no hard upper bound on wait time, since for any finite `k` ticks there remains a `(1 - p)^k` chance of never winning a draw.

## Takeaways: things I got wrong

- **Starvation ≠ waiting longer than expected:** FIFO causes bad response time (convoy effect), not starvation, as long as jobs are finite. True starvation means never getting CPU at all.
- **WRR doesn't leave slots idle for an absent tenant:** it is work-conserving — it skips empty queues and redistributes spare CPU in proportion to the remaining tenants' weights (unlike a hard CPU limit/cap, which is non-work-conserving).
- **Context-switch overhead isn't just saving/restoring registers:** evicting L1/L2 caches and TLB entries is often the bigger cost of a too-small quantum.
- **Per-job fairness ≠ per-tenant fairness:** plain RR lets a noisy tenant grab >70% of CPU simply by submitting more jobs, whereas WRR isolates tenants behind per-tenant queues.
- **Preemption separates response time from wait time:** under FIFO `response == wait` always; under RR a job can have `response = 0` and still accumulate wait ticks after being preempted (`turnaround == required_ticks + wait` always holds).
