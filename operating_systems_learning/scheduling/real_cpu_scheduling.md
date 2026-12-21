# Real CPU scheduling on Linux

[OS Labs · B11](https://docs.google.com/spreadsheets/d/1RYdFtaE-NjqyfNzshB-WQVCa4A-YaFF0F_7nggqNpLo/edit#gid=23092302&range=B11) · [Chapter 6 PDF](https://pages.cs.wisc.edu/~remzi/OSTEP/cpu-mechanisms.pdf) · [Simulator notes](notes.md)

**Question:** A worker takes ten seconds to finish and uses five seconds of CPU. How can you tell whether it spent the other five seconds waiting for a CPU or asleep?

Allow about three hours with Linux ready. A good first session covers the reading, the Rust worker, and the baseline. Save the comparisons for a second session.

## 1. Read Chapter 6 — Limited Direct Execution

Allow 30–40 minutes. Your simulator chose which job should run every tick. Now ask how the kernel gets control back when a running program never calls it.

| Section | Focus | Check yourself |
| --- | --- | --- |
| §6.1 · Skim | Direct execution | Why let an application execute instructions directly on the CPU? |
| §6.2 · Read closely | User mode, kernel mode, traps and the trap table | Who chooses where a system call enters the kernel? |
| §6.3 · Read closely | Timer interrupts, preemption, saving and restoring registers | How can the OS switch away from a program stuck in an infinite loop? |

Skim the remaining sections on concurrency in the kernel and the chapter summary. Pay particular attention to the diagrams showing what the hardware saves and what the kernel saves.

### Five concepts to know before coding

| Concept | What happens |
| --- | --- |
| User mode | Application code runs with restricted privileges. The CPU enforces those restrictions. |
| Kernel mode | The OS can execute privileged instructions and manage hardware resources. |
| System call | An application requests a service through a controlled entry into the kernel. |
| Timer interrupt | A timer gives the kernel a chance to regain control even during a tight loop. |
| Context switch | The kernel saves one task’s execution state and restores another’s so it can resume. |

### Trace the CPU through two paths

1. **System call:** A requests a kernel service. The CPU enters the kernel through a controlled entry point. The kernel handles the request and can return directly to A.
2. **Preemption:** A timer interrupt transfers control to the kernel. If the scheduler picks B, the kernel saves A’s execution state and restores B’s. It can also choose to resume A.

Here is one possible timer interrupt on a single CPU. At the scheduling decision, trace both branches.

```text
A runs in user mode
        |
        v
Timer interrupt → hardware saves return state and enters the kernel
        |
        v
Kernel handles the interrupt and checks whether to reschedule
        |
        +── Continue A → return to A in user mode
        |
        +── Choose B   → save A’s remaining context
                         restore B’s context
                         resume B, eventually returning to user mode
```

### Seven questions to answer after reading

Close the PDF. Answer each question in your own words before starting the Linux setup.

1. Why can’t applications directly execute arbitrary privileged instructions? Give one example of what could go wrong.
2. How does the OS regain control of a CPU running an infinite loop that makes no system calls?
3. Who configures the timer interrupt? What causes it to fire?
4. What exactly needs to be saved during a context switch so the interrupted task can resume where it left off? Include the program counter, stack pointer, and registers in your explanation.
5. Can a timer interrupt occur without causing a context switch? Trace that path in the diagram.
6. Can a system call occur without causing a context switch? Give an example and explain which task returns to user mode.
7. What is the difference between a trap and a context switch? For each one, say what changes about the CPU’s privilege level or the identity of the running task.

## 2. Prepare the Linux guest

Run these commands in Bash inside a Linux VM. On Apple Silicon, an ARM64 Ubuntu guest is a natural fit. Two vCPUs let you run every comparison. One is enough for the shared-CPU experiment.

```bash
sudo apt update
sudo apt install time sysstat strace procps util-linux
uname -a
lscpu
nproc
getconf PAGESIZE
taskset -pc $$
rustc --version
cargo --version
```

Record the kernel, architecture, page size, vCPU count, and the allowed CPU list. Use the guest’s values even if you already measured these on macOS. The Rust crate uses edition 2024, so use Rust 1.85 or newer.

Run the rest of the lab from the root of your Linux copy of `rust-learning`. Keep the same shell open. Select CPUs from the allowed list. For example, if it says `0-3`, use:

```bash
CPU_A=0
CPU_B=1
```

If you have only one allowed CPU, set only `CPU_A` and skip the separate-CPU comparison.

## 3. Write one Rust worker

Allow 45–60 minutes. Create `src/bin/cpu_lab.rs`. Each invocation runs one single-threaded worker, so you can measure and pin each process independently.

```rust
use std::hint::black_box;
use std::thread;
use std::time::{Duration, Instant};

fn cpu_work(iterations: u64) -> u64 {
    todo!()
}

fn sleep_work() {
    todo!()
}

fn mixed_work(iterations: u64) -> u64 {
    todo!()
}

fn main() {
    // Parse the mode and optional iteration count.
    // Time the selected workload with Instant and print its result.
    todo!()
}
```

Implement this small command-line interface. The examples below assume these arguments.

| Mode | Behavior |
| --- | --- |
| `cpu N` | Run N iterations of arithmetic using wrapping_mul and wrapping_add. Pass the evolving value through black_box inside the loop and print the final checksum. |
| `sleep` | Sleep for five seconds using thread::sleep. |
| `mixed N` | Split the same N iterations across five chunks, sleeping 200 ms after each. Carry the accumulator across chunks and account for any remainder. |

Build only this binary. Pick an initial iteration count, then adjust it until the CPU run takes roughly five seconds. Doubling N should roughly double the time. Keep N fixed after calibration.

```bash
cargo build --release --bin cpu_lab
LAB=./target/release/cpu_lab
N=1000000000
taskset -c "$CPU_A" "$LAB" cpu "$N"
```

**Why fixed work?** A loop that stops after five seconds would do less work under contention. Equal iteration counts and checksums let you compare the time taken for the same computation.

## 4. Measure the workers

Allow 45–60 minutes. Predict wall time and CPU time before each run. If a result surprises you, repeat it twice. Keep other VM activity low. GNU time writes its measurements to the file named by `-o`. Each repeat replaces that file, so record results as you go.

### What to record from GNU time

| Field | Interpretation |
| --- | --- |
| User time | CPU seconds spent running application code |
| System time | CPU seconds spent in the kernel on behalf of the worker |
| Elapsed time | Wall-clock time from start to finish |
| Percent of CPU | 100 × (user time + system time) / elapsed time |
| Voluntary context switches | Times the worker gave up the CPU, often while waiting for an event |
| Involuntary context switches | Times the scheduler took the worker off the CPU while it could still run |

### A. Baseline, sleep, and mixed work

```bash
lab_results=$(mktemp -d)
echo "$lab_results"
taskset -c "$CPU_A" /usr/bin/time -v -o "$lab_results/alone" "$LAB" cpu "$N"
taskset -c "$CPU_A" /usr/bin/time -v -o "$lab_results/sleep" "$LAB" sleep
taskset -c "$CPU_A" /usr/bin/time -v -o "$lab_results/mixed" "$LAB" mixed "$N"
cat "$lab_results/alone" "$lab_results/sleep" "$lab_results/mixed"
```

After recording your predictions, compare them with these illustrative values for an otherwise idle guest.

| Run | CPU time | Elapsed time | CPU usage | Look for |
| --- | ---: | ---: | ---: | --- |
| CPU alone | ~5 s | ~5 s | ~100% | Baseline switch counts |
| Sleep | Near zero | ~5 s | Near zero | A voluntary switch when the worker sleeps |
| Mixed | ~5 s | ~6 s | ~83% | Repeated voluntary switches across the five sleeps |
| Two workers sharing one CPU, per worker | ~5 s | ~10 s | ~50% | More involuntary switches than the baseline |

Where is the sleeping worker during those five seconds? What makes it runnable again?

Compare the checksums for CPU and mixed work. How much extra wall time did the five sleeps add? What happened to CPU time?

### B. Two runnable workers on one logical CPU

```bash
taskset -c "$CPU_A" /usr/bin/time -v -o "$lab_results/shared-a" "$LAB" cpu "$N" &
first=$!
taskset -c "$CPU_A" /usr/bin/time -v -o "$lab_results/shared-b" "$LAB" cpu "$N" &
second=$!
wait "$first"
wait "$second"
cat "$lab_results/shared-a" "$lab_results/shared-b"
```

If the baseline was five seconds, each worker might now use about five CPU seconds over ten wall seconds. Compare each worker’s involuntary switches with the baseline. Linux makes its own scheduling decisions, so expect variation in how long each worker runs before being switched out.

### C. Two runnable workers on separate logical CPUs

```bash
taskset -c "$CPU_A" /usr/bin/time -v -o "$lab_results/separate-a" "$LAB" cpu "$N" &
first=$!
taskset -c "$CPU_B" /usr/bin/time -v -o "$lab_results/separate-b" "$LAB" cpu "$N" &
second=$!
wait "$first"
wait "$second"
cat "$lab_results/separate-a" "$lab_results/separate-b"
```

How close did each worker come to the baseline? Pinning controls placement inside the guest. The host still schedules the VM’s vCPUs.

### D. Inspect the run queue while the workers are alive

This separate observation run launches workers directly so `$!` identifies the worker instead of the timing wrapper. Use a second allowed CPU for the observer if available.

```bash
taskset -c "$CPU_A" "$LAB" cpu "$N" &
worker=$!
taskset -c "$CPU_A" "$LAB" cpu "$N" &
peer=$!
pidstat -u -w -p "$worker" 1 3
grep -E 'State|ctxt_switches' "/proc/$worker/status"
cat "/proc/$worker/schedstat"
wait "$worker"
wait "$peer"
```

When scheduler statistics are enabled, the three schedstat fields are CPU execution time in nanoseconds, runnable queue wait in nanoseconds, and timeslices. Divide the first two by 1,000,000,000 for seconds. These are cumulative observations taken mid-run. If queue wait stays zero under obvious contention, check whether the guest collects scheduler statistics.

Repeat with just the first worker, omitting the peer launch and its wait. Then inspect a sleeping process:

```bash
"$LAB" sleep &
sleeper=$!
sleep 0.2
grep -E 'State|ctxt_switches' "/proc/$sleeper/status"
cat "/proc/$sleeper/schedstat"
wait "$sleeper"
```

Linux state `R` covers both executing and ready to run. State `S` means interruptible sleep. A single state snapshot can miss transitions. Look for accumulated queue wait alongside the state and timing data.

Optional: trace the sleep separately with `strace -e trace=clock_nanosleep,nanosleep "$LAB" sleep`. Tracing changes timing, so use the earlier runs for the table.

## 5. Record results and explain them

**Guest:** Ubuntu 26.04.1 LTS (Lima `vz`, `aarch64`, 2 vCPUs) · **Kernel:** `7.0.0-44-generic` · **Allowed CPUs:** `0-1` · **Page size:** `4096` · **N:** `1800000000`

| Worker | Wall s | User s | System s | CPU % | Voluntary switches | Involuntary switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| CPU alone | 3.40 | 3.40 | 0.00 | 99% | 1 | 281 |
| Sleep | 5.00 | 0.00 | 0.00 | 0% | 2 | 1 |
| Mixed | 4.74 | 3.72 | 0.00 | 78% | 6 | 28 |
| Shared CPU A | 6.76 | 3.38 | 0.00 | 50% | 1 | 1780 |
| Shared CPU B | 6.76 | 3.37 | 0.00 | 49% | 1 | 1791 |
| Separate CPUs A | 3.56 | 3.54 | 0.02 | 99% | 1 | 298 |
| Separate CPUs B | 3.61 | 3.52 | 0.00 | 97% | 1 | 948 |

#### Live run-queue observations (Section 4D)

| Observation | `State` | `pidstat` %CPU / %wait | `schedstat` exec (s) | `schedstat` queue wait (s) | `schedstat` slices |
| --- | --- | --- | ---: | ---: | ---: |
| Contended (2 on CPU 0) | `R (running)` | 50.00% / 50.00% | 1.506 | 1.513 | 1054 |
| Alone (1 on CPU 0) | `R (running)` | 99.33% / 0.33% | 2.997 | 0.010 | 540 |
| Sleeping | `S (sleeping)` | — | 0.00047 | 0.00016 | 3 |

For a single-threaded worker, CPU time = user + system. CPU percentage is approximately 100 × CPU time / wall time. The gap between wall time and CPU time can include sleeping, I/O, and runnable queue wait. Switch counts tell you how often a task switched out. Use queue-wait measurements to estimate how long it waited for CPU.

### Final comprehension questions

1. **Which two runs had the biggest gaps between elapsed and CPU time? What accounts for each gap?**
   - **Sleep (`5.00 s` gap: `5.00 s` wall − `0.00 s` CPU):** The worker was blocked in state `S` (sleeping), voluntarily off the run queue waiting for its 5s timer to expire.
   - **Shared CPU A/B (`3.38 s` / `3.39 s` gap: `6.76 s` wall − `3.38 s` / `3.37 s` CPU):** Both workers stayed runnable (`R`) on the same vCPU (`CPU 0`). While one ran, the other waited in `CPU 0`'s run queue, with Linux preempting them back and forth.

2. **Which measurement distinguishes a worker waiting for CPU from one waiting for a timer?**
   - Direct measurement: **run-queue wait time** (`/proc/<pid>/schedstat` field 2 and `pidstat -u` `%wait`):
     - Waiting for a CPU (`Contended`): high queue wait (`1.513 s`, `50.00% %wait`).
     - Waiting for a timer (`Sleeping`): `~0` queue wait (`0.00016 s`), because a sleeping task is off the run queue.

3. **How did pinning affect involuntary switches and completion time?**
   - **Both pinned to the same CPU (`CPU 0` + `CPU 0`):** `taskset` prevented Linux from migrating a worker to `CPU 1`, so involuntary switches jumped from `281` to `1780` / `1791`, and completion time doubled from `3.40 s` to `6.76 s`.
   - **Pinned to separate CPUs (`CPU 0` + `CPU 1`):** Each worker got its own vCPU and ran in parallel, so involuntary switches dropped back down (`298` on `CPU 0`, `948` on `CPU 1`) and completion time returned near baseline (`3.56 s` / `3.61 s`).

4. **When a sleeping task’s timer expires, what must happen before it executes again?**
   - Timer interrupt fires → CPU enters kernel mode.
   - Wakeup: kernel marks the task runnable (`R`) and puts it back on a CPU's run queue.
   - The scheduler picks it from the run queue to run on a CPU.
   - Context switch & return to user mode: the kernel restores the task's saved execution context (registers, stack pointer, program counter) and returns from the `sleep` syscall back to user mode so the next instruction executes.

5. **How does the simulator’s two-tick quantum compare with what you can infer from Linux’s switch counters?**
   - Dividing CPU time by switches (`3.38 s ÷ 1780 ≈ 1.9 ms`, `1.506 s ÷ 1054 ≈ 1.4 ms`) shows Linux gave each worker roughly `~1.5–2 ms` per turn on average.
   - Unlike the simulator's fixed 2-tick quantum, Linux dynamically adjusts slices based on competing runnable tasks, virtual runtime/deadlines, background wakeups, and VM scheduling (`nvcswch/s` varied from `457/s` → `324/s` → `264/s`).

6. **If your Linux VM has four vCPUs, which layer schedules the Rust process and which layer schedules the vCPUs onto physical hardware?**
   - **Guest OS kernel (Linux inside the VM)** schedules the Rust process onto the VM's 4 vCPUs (the layer `taskset` controls).
   - **Host OS kernel + hypervisor (macOS + `Virtualization.framework`)** schedules those 4 vCPUs (backed by host threads) onto the physical Apple Silicon cores.

7. **Can a system call return to the same worker? Explain why counting calls in a trace gives a different measurement from counting context switches.**
   - **Yes**, a system call can return directly to the same worker. A system call only changes the CPU's privilege mode (`user → kernel → user`). If the request doesn't need to wait (e.g., `getpid()`, reading cached data, writing to a non-full buffer), the kernel handles it and returns straight back to the same process without switching tasks.
   - Why syscall counts (`strace`) ≠ context switch counts:
     - **High syscalls, low switches:** Many fast non-blocking syscalls can run without ever taking the worker off the CPU (mode switches, not task switches).
     - **Low/zero syscalls, high switches:** A pure CPU loop (like `cpu_lab cpu`) makes 0 syscalls while running, yet still gets preempted thousands of times (`1780` involuntary switches) by timer interrupts.

8. **A service has high latency and low CPU usage. Give two plausible causes and explain how you would distinguish CPU contention from waiting for I/O.**
   - **Two plausible causes:**
     - **CPU contention / throttling:** The service wants to run (`R`), but competing processes (or a tight cgroup CPU quota) leave it waiting in the run queue for CPU time.
     - **Blocked waiting on I/O, a lock, or a timer:** The service is off the run queue (`S` or `D`) waiting on a slow database query, upstream network call, disk read, or mutex.
   - **How to distinguish them (since low `%CPU` looks the same in both):**
     - **Check run-queue wait:** `pidstat -u` (`%wait`) and `/proc/<pid>/schedstat` field 2.
       - High `%wait` / growing queue wait → **CPU contention** (waiting in line for a core).
       - `~0%` `%wait` / `~0` queue wait → **waiting on I/O or a lock** (off the run queue).
     - **Check process state & context switches:** `/proc/<pid>/status` and `pidstat -w`.
       - **CPU contention:** `State: R` + high involuntary context switches (`nvcswch/s`).
       - **Waiting for I/O:** `State: S` (network/sleep/lock) or `D` (disk I/O) + voluntary context switches (`cswch/s`).
   - **Why it matters (different fixes):** Adding CPUs or isolating cores speeds up **CPU contention**, whereas **I/O waits** won't improve with more CPUs—you have to speed up the slow DB/network/disk dependency or lock contention.


### Takeaways — things I got wrong

- **My prediction:** Guessed `cpu` would be faster than `sleep` (and faster than `mixed`), initially thought `Sleep` had "no CPU" available, thought system calls trap to the host kernel and always switch to another worker, and thought `%CPU` alone distinguishes CPU contention from I/O wait.
- **What I observed:** `cpu` (`3.40 s` wall / `3.40 s` CPU, `99%`), `sleep` (`5.00 s` wall / `0.00 s` CPU, `0%`, `voluntary = 2`), `mixed` (`4.74 s` wall / `3.72 s` CPU, `78%`, `voluntary = 6`), and `Shared CPU A/B` (`6.76 s` wall / `3.38 s` CPU, `50%`, `involuntary = 1780`, `schedstat` queue wait = `1.513 s` / `50.00% %wait`).
- **The mechanism that explains the difference:**
  - Wall time includes time off the CPU (sleeping or waiting in a run queue), whereas CPU time only counts execution on a core. During `sleep`, the CPU was free—the worker voluntarily yielded (`S`) to wait on a timer.
  - A system call traps into the **guest** Linux kernel and only changes privilege mode (`user → kernel → user`), returning to the same worker unless it blocks; context switches change which task owns the CPU (and can happen with 0 syscalls via timer interrupts).
  - Low `%CPU` + high wall time looks identical for CPU contention and sleeping/I/O—**run-queue wait** (`/proc/<pid>/schedstat` field 2, `pidstat %wait`), process state (`R` vs `S`/`D`), and involuntary vs. voluntary switches are what actually distinguish them.

**Finish line:** Measured execution (`CPU alone`: `3.40 s` wall = `3.40 s` CPU, `99%`, `0.010 s` queue wait), runnable waiting (`Shared CPU A`: `6.76 s` wall vs. `3.38 s` CPU, `50% %wait`, `1.513 s` queue wait, `1780` involuntary switches), and sleep (`Sleep`: `5.00 s` wall vs. `0.00 s` CPU, `State: S`, `0.00016 s` queue wait, `2` voluntary switches). Two equally slow workers need different fixes because adding CPUs fixes run-queue contention (halving wall time from `6.76 s` → `3.56 s` in Separate CPUs), whereas adding CPUs does nothing for a worker blocked sleeping or waiting on I/O.

---

### Completion note (for supervisory agent)

- **Status:** Completed Sections 2, 3, 4 (A–D), and 5 (results table, all 8 comprehension questions, and takeaways) on 2026-12-19.
- **Linux guest set up:** Lima `2.3.1` (`vz` / Apple Virtualization.framework, `aarch64`, 2 vCPUs, 4 GiB RAM, 20 GiB disk) running Ubuntu 26.04.1 LTS (`Linux 7.0.0-44-generic`, 4 KiB pages), `~/rust-learning` mounted `rw` via `virtiofs`, Rust `1.100.1` installed with `CARGO_TARGET_DIR="$HOME/cargo-target"`, plus `gcc`, `strace`, `ss`, `tcpdump`, `time`, and `sysstat`. VM stopped cleanly after the lab.
- **Code written:** `src/bin/cpu_lab.rs` (`cpu`, `sleep`, and `mixed` modes; learner wrote `run_chunk`, `sleep_work`, `cpu_work`, `mixed_work`; agent assisted with `main()` CLI parsing and compile fixes). Verified identical checksums across `cpu` and `mixed` with non-divisible `N` (`1000003`) and calibrated `N = 1800000000`.
- **Hands-on measurements completed:** `/usr/bin/time -v` baselines (`alone`, `sleep`, `mixed`), same-CPU contention (`shared-a/b`), separate-CPU parallelism (`separate-a/b`), and live `pidstat -u -w` + `/proc/<pid>/status` + `/proc/<pid>/schedstat` observations (contended, alone, sleeping).
- **Comprehension check observations:** Good intuitive grasp of hypervisor vs. guest kernel scheduling (Q6), pinning effects (Q3), and run-queue wait vs. exec (Q2). Initial slips (corrected during review): conflating wall vs. CPU time in predictions, phrasing `sleep` as "no CPU," confusing syscalls/mode traps with task context switches and guest vs. host kernel (Q7), and initially giving only 1 cause and citing `%CPU` to distinguish contention from I/O (Q8).
- **Not yet done in this file:** Section 1's 7 OSTEP Chapter 6 reading questions (`lines 54–64`) and the optional `strace` sleep trace.