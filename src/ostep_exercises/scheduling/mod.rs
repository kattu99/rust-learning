
// Implement scheduling.md 
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TenantId(pub u8);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct JobId(pub String);

impl fmt::Display for TenantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: JobId,
    pub tenant: TenantId,
    pub arrival_tick: u64,
    pub required_ticks: u64
}

#[derive(Clone, Debug)]
pub struct JobResult {
    pub first_run_tick: u64,
    pub completion_tick: u64,
    pub total_wait_ticks: u64,
}

trait Scheduler {
    fn enqueue(&mut self, job: Job);
    fn next_job(&mut self) -> Option<JobId>;
    fn complete(&mut self);
    fn accepts(&self, _tenant: TenantId) -> bool { true }
}

struct FifoScheduler {
    jobs: VecDeque<Job>,
}

impl FifoScheduler {
    fn new() -> Self {
        Self { jobs: VecDeque::new() }
    }
}

impl Scheduler for FifoScheduler {
    fn enqueue(&mut self, job: Job) {
        self.jobs.push_back(job);
    }

    fn next_job(&mut self) -> Option<JobId> {
        self.jobs.front().map(|job| job.id.clone())
    }

    fn complete(&mut self) {
        self.jobs.pop_front();
    }
}

struct RoundRobinScheduler {
    jobs: VecDeque<Job>,
    quantum: u64,
    slice_used: u64,
}

impl RoundRobinScheduler {
    fn new(quantum: u64) -> Self {
        Self { jobs: VecDeque::new(), quantum, slice_used: 0 }
    }
}

impl Scheduler for RoundRobinScheduler {
    fn enqueue(&mut self, job: Job) {
        self.jobs.push_back(job);
    }

    fn next_job(&mut self) -> Option<JobId> {
        // placeholder: still FIFO. next chunk replaces this.
        if self.jobs.is_empty() {
            return None;
        }

        if self.slice_used >= self.quantum {
            let job = self.jobs.pop_front().unwrap();
            self.jobs.push_back(job);
            self.slice_used = 0;
        }

        self.slice_used += 1;
        self.jobs.front().map(|job| job.id.clone())
    }

    fn complete(&mut self) {
        self.jobs.pop_front();
        self.slice_used = 0;
    }
}

struct WeightedRoundRobinScheduler {
    queues: HashMap<TenantId, VecDeque<Job>>,
    pattern: Vec<TenantId>,
    index: usize,
    running_tenant: Option<TenantId>,
}

impl WeightedRoundRobinScheduler {
    fn new() -> Self {
        let a = TenantId(0);
        let b = TenantId(1);
        let c = TenantId(2);
        Self { queues: HashMap::new(), pattern: vec![a, b, c, c], index: 0, running_tenant: None }
    }
}

impl Scheduler for WeightedRoundRobinScheduler {
    fn enqueue(&mut self, job: Job) {
        self.queues.entry(job.tenant).or_default().push_back(job);
    }

    fn next_job(&mut self) -> Option<JobId> {
        let n = self.pattern.len();
        for _ in 0..n {
            let tenant = self.pattern[self.index];
            self.index = (self.index + 1) % n;
            if let Some(job) = self.queues.get(&tenant).and_then(|q| q.front()) {
                self.running_tenant = Some(tenant);
                return Some(job.id.clone());
            }
        }
        self.running_tenant = None;
        None
    }

    fn accepts(&self, tenant: TenantId) -> bool {
        self.pattern.contains(&tenant)
    }

    fn complete(&mut self) {
        if let Some(tenant) = self.running_tenant.take() {
            if let Some(queue) = self.queues.get_mut(&tenant) {
                queue.pop_front();
            }
        }
    }
}

struct JobProgress {
    first_run_tick: Option<u64>,
    total_wait_ticks: u64,
}



struct Simulation {
    results: HashMap<JobId, JobResult>,
    timeline: Vec<Option<JobId>>,
}

struct JobMetrics {
    turnaround: u64,
    response: u64,
    wait: u64
}

struct Averages {
    turnaround: f64,
    response: f64,
    wait: f64,
}

fn averages(metrics: &[JobMetrics]) -> Averages {
    let n = metrics.len() as f64;

    let turnaround_sum: u64 = metrics.iter().map(|m| m.turnaround).sum();
    let response_sum: u64 = metrics.iter().map(|m| m.response).sum();
    let wait_sum: u64 = metrics.iter().map(|m| m.wait).sum();

    Averages {
        turnaround: turnaround_sum as f64 / n,
        response: response_sum as f64 / n,
        wait: wait_sum as f64 / n,
    }
}

fn tenant_cpu_ticks(
    workload: &[Job],
    timeline: &[Option<JobId>],
) -> HashMap<TenantId, u64> {
    let tenant_of: HashMap<JobId, TenantId> = workload
        .iter()
        .map(|job| (job.id.clone(), job.tenant))
        .collect();
    
    let mut ticks: HashMap<TenantId, u64> = HashMap::new();
    for running in timeline {
        if let Some(job_id) = running {
            let tenant = tenant_of.get(job_id).unwrap();
            let ticks = ticks.entry(*tenant).or_insert(0);
            *ticks += 1;
        }
    }
    ticks
}

fn backlog_window(workload: &[Job], results: &HashMap<JobId, JobResult>) -> (usize, usize) {
    let mut first_arrival: HashMap<TenantId, u64> = HashMap::new();

    let mut last_completion: HashMap<TenantId, u64> = HashMap::new();

    for job in workload {
        let arrival = first_arrival.entry(job.tenant).or_insert(job.arrival_tick);
        *arrival = (*arrival).min(job.arrival_tick);
        let done = last_completion.entry(job.tenant).or_insert(0);
        *done = (*done).max(results[&job.id].completion_tick);
    }
    let start = first_arrival.values().copied().max().unwrap_or(0);
    let end = last_completion.values().copied().min().unwrap_or(0);
    (start as usize, end as usize)
}

fn tenant_shares(
    ticks: &HashMap<TenantId, u64>,
) -> HashMap<TenantId, f64> {
    let total: u64 = ticks.values().copied().sum();
    ticks.iter().map(|(tenant, ticks)| (*tenant, *ticks as f64 / total as f64)).collect()
}

fn job(id: &str, tenant: u8, arrival: u64, required: u64) -> Job {
    Job {
        id: JobId(id.to_string()),
        tenant: TenantId(tenant),
        arrival_tick: arrival,
        required_ticks: required,
    }
}

struct Lcg {
    state: u64,
}

impl Lcg {
    fn new(seed: u64) -> Self {
        Self {state: seed}
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(1103515245).wrapping_add(1);
        self.state
    }

    fn below(&mut self, max: u64) -> u64 {
        let n = self.next();
        ((n as u128 * max as u128) >> 64) as u64
    }
}

struct LotteryScheduler {
    queues: HashMap<TenantId, VecDeque<Job>>,
    tickets: HashMap<TenantId, u64>,
    rng: Lcg,
    running_tenant: Option<TenantId>,
}

impl LotteryScheduler {
    fn new(seed: u64) -> Self {
        let mut tickets = HashMap::new();
        tickets.insert(TenantId(0), 1);
        tickets.insert(TenantId(1), 1);
        tickets.insert(TenantId(2), 2);
        Self { queues: HashMap::new(), tickets, rng: Lcg::new(seed), running_tenant: None }
    }
    
    fn tickets_for(&mut self, tenant: TenantId) -> u64 {
        *self.tickets.get(&tenant).unwrap_or(&0)
    }

    fn ready_tenants(&self) -> Vec<TenantId> {
        let mut tenants: Vec<TenantId> = self
            .queues
            .iter()
            .filter(|(_, queue)| !queue.is_empty())
            .map(|(tenant, _)| *tenant)
            .collect();
        tenants.sort_by_key(|tenant| tenant.0);
        tenants
    }
}

impl Scheduler for LotteryScheduler {
    fn enqueue(&mut self, job: Job) {
        self.queues.entry(job.tenant).or_default().push_back(job);
    }

    fn accepts(&self, tenant: TenantId) -> bool {
        self.tickets.get(&tenant).copied().unwrap_or(0) > 0
    }
    
    fn next_job(&mut self) -> Option<JobId> {
        let tenants = self.ready_tenants();
        let total: u64 = tenants.iter().map(|t| self.tickets_for(*t)).sum();
        if total == 0 {
            self.running_tenant = None;
            return None;
        }

        let mut draw = self.rng.below(total);
        for tenant in tenants {
            let t = self.tickets_for(tenant);
            if draw < t {
                let id = self.queues[&tenant].front().unwrap().id.clone();
                self.running_tenant = Some(tenant);
                return Some(id);
            }
            draw -= t;
        }
        self.running_tenant = None;
        None
    }

    fn complete(&mut self) {
        if let Some(tenant) = self.running_tenant.take() {
            if let Some(queue) = self.queues.get_mut(&tenant) {
                queue.pop_front();
            }
        }
    }
}


fn job_metrics(job: &Job, result: &JobResult) -> JobMetrics {
    JobMetrics {
        turnaround: result.completion_tick - job.arrival_tick,
        response: result.first_run_tick - job.arrival_tick,
        wait: result.total_wait_ticks,
    }
}

fn all_job_metrics(workload: &[Job], results: &HashMap<JobId, JobResult>) -> Vec<JobMetrics> {
    workload
        .iter()
        .map(|job| job_metrics(job, &results[&job.id]))
        .collect()
}

fn validate(scheduler: &impl Scheduler, workload: &[Job]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for job in workload {
        if job.required_ticks == 0 {
            return Err(format!("job {} has zero required ticks", job.id));
        }
        if !scheduler.accepts(job.tenant) {
            return Err(format!("job {}: tenant {} is never scheduled", job.id, job.tenant));
        }
        if !seen.insert(job.id.clone()) {
            return Err(format!("duplicate id {}", job.id));
        }
    }
    Ok(())
}

fn simulate(scheduler: &mut impl Scheduler, workload: &[Job]) -> Result<Simulation, String> {
    validate(&*scheduler, workload)?;
    let mut tick: u64 = 0;
    let mut remaining: HashMap<JobId, u64> = HashMap::new();
    let mut progress: HashMap<JobId, JobProgress> = HashMap::new();
    let mut results: HashMap<JobId, JobResult> = HashMap::new();

    let mut timeline: Vec<Option<JobId>> = Vec::new();

    while results.len() < workload.len() {
        for job in workload {
            if job.arrival_tick == tick {
                remaining.insert(job.id.clone(), job.required_ticks);
                progress.insert(
                    job.id.clone(),
                    JobProgress {
                        first_run_tick: None,
                        total_wait_ticks: 0,
                    },
                );
                scheduler.enqueue(job.clone());
            }
        }

        let running = scheduler.next_job();
        timeline.push(running.clone());

        for (id, job_progress) in progress.iter_mut() {
            if running.as_ref() != Some(id) {
                job_progress.total_wait_ticks += 1;
            }
        }

        if let Some(id) = running {
            let job_progress = progress.get_mut(&id).unwrap();
            if job_progress.first_run_tick.is_none() {
                job_progress.first_run_tick = Some(tick)
            }

            let left = remaining.get_mut(&id).unwrap();
            *left -= 1;

            if *left == 0 {
                remaining.remove(&id);
                let job_progress = progress.remove(&id).unwrap();
                results.insert(
                    id,
                    JobResult {
                        first_run_tick: job_progress.first_run_tick.unwrap(),
                        completion_tick: tick + 1,
                        total_wait_ticks: job_progress.total_wait_ticks,
                    },
                );
                scheduler.complete();
            }
        }

        tick += 1
    }

    Ok(Simulation { results, timeline })
}

fn timeline_line(timeline: &[Option<JobId>]) -> String {
    timeline
        .iter()
        .map(|slot| match slot {
            Some(id) => id.0.as_str(),
            None => "-",
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn run_compact(name: &str, scheduler: &mut impl Scheduler, workload: &[Job]) {
    let sim = match simulate(scheduler, workload) {
        Ok(sim) => sim,
        Err(e) => {
            println!("=== {name} ===\n  rejected: {e}\n");
            return;
        }
    };
    let metrics = all_job_metrics(workload, &sim.results);
    let avg = averages(&metrics);
    let cpu = tenant_cpu_ticks(workload, &sim.timeline);
    let shares = tenant_shares(&cpu);

    println!("=== {name} ===");
    println!(
        "  avg turnaround={:.2}  response={:.2}  wait={:.2}",
        avg.turnaround, avg.response, avg.wait
    );
    let mut tenants: Vec<_> = shares.into_iter().collect();
    tenants.sort_by_key(|(t, _)| t.0);
    let (start, end) = backlog_window(workload, &sim.results);
    let window_cpu = if start < end {
        Some(tenant_cpu_ticks(workload, &sim.timeline[start..end]))
    } else {
        None
    };
    for (tenant, share) in tenants {
        let ticks = cpu.get(&tenant).copied().unwrap_or(0);
        print!("  tenant {}: {ticks} ticks ({:.0}%)", tenant, share * 100.0);
        match &window_cpu {
            Some(w) => {
                let wt = w.get(&tenant).copied().unwrap_or(0);
                let pct = wt as f64 / (end - start) as f64 * 100.0;
                println!("  | window {start}..{end}: {wt} ticks ({pct:.0}%)");
            }
            None => println!("  | no backlogged window"),
        }
    }
    println!("  timeline: {}", timeline_line(&sim.timeline));
    println!();
}

pub fn run() {
    let same = vec![
        job("A", 0, 0, 8),
        job("B", 1, 0, 8),
        job("C", 2, 0, 16),
    ];
    let convoy = vec![
        job("long", 0, 0, 10),
        job("s1", 0, 0, 1),
        job("s2", 0, 0, 1),
        job("s3", 0, 0, 1),
    ];
    let c_idle = vec![
        job("A", 0, 0, 16),
        job("B", 1, 0, 16),
    ];

    println!("======== STEP 10: same workload, all four policies ========\n");
    run_compact("FIFO", &mut FifoScheduler::new(), &same);
    run_compact("RR q=2", &mut RoundRobinScheduler::new(2), &same);
    run_compact("WRR 1:1:2", &mut WeightedRoundRobinScheduler::new(), &same);
    run_compact("Lottery seed=42", &mut LotteryScheduler::new(42), &same);
    run_compact("Lottery seed=42 replay", &mut LotteryScheduler::new(42), &same);

    println!("======== STEP 12: RR quantum 1 vs 2 vs 10 (convoy) ========\n");
    run_compact("RR q=1", &mut RoundRobinScheduler::new(1), &convoy);
    run_compact("RR q=2", &mut RoundRobinScheduler::new(2), &convoy);
    run_compact("RR q=10", &mut RoundRobinScheduler::new(10), &convoy);
    run_compact("FIFO (no slice)", &mut FifoScheduler::new(), &convoy);

    println!("======== extra: WRR when C has no work ========\n");
    run_compact("WRR C idle", &mut WeightedRoundRobinScheduler::new(), &c_idle);

    println!("======== STEP 13: questions (answer from the runs above) ========");
    println!("1. Why does FIFO produce poor response time for short jobs behind a long job?");
    println!("2. How does reducing the round-robin quantum affect responsiveness?");
    println!("3. What overhead would an extremely small quantum cause in a real OS?");
    println!("4. Does weighted round robin deliver the intended allocation when one tenant has no work?");
    println!("5. Does lottery scheduling converge toward its ticket allocation?");
    println!("6. Can any policy starve a job?");

    println!("======== bad inputs ========\n");
    let unknown_tenant = vec![job("A", 0, 0, 2), job("X", 3, 0, 2)];
    let zero_tick = vec![job("Z", 0, 0, 0)];
    let dup = vec![job("A", 0, 0, 1), job("A", 1, 0, 1)];
    run_compact("FIFO unknown tenant (should run)", &mut FifoScheduler::new(), &unknown_tenant);
    run_compact("WRR unknown tenant", &mut WeightedRoundRobinScheduler::new(), &unknown_tenant);
    run_compact("Lottery unknown tenant", &mut LotteryScheduler::new(42), &unknown_tenant);
    run_compact("FIFO zero-tick", &mut FifoScheduler::new(), &zero_tick);
    run_compact("FIFO duplicate id", &mut FifoScheduler::new(), &dup);
}


#[cfg(test)]
mod tests {
    use super::*;

    fn timeline(scheduler: &mut impl Scheduler, workload: &[Job]) -> String {
        let sim = simulate(scheduler, workload).unwrap();
        timeline_line(&sim.timeline)
    }

    fn window_shares(scheduler: &mut impl Scheduler, workload: &[Job]) -> HashMap<TenantId, f64> {
        let sim = simulate(scheduler, workload).unwrap();
        let (start, end) = backlog_window(workload, &sim.results);
        tenant_shares(&tenant_cpu_ticks(workload, &sim.timeline[start..end]))
    }

    #[test]
    fn idle_until_first_arrival() {
        let workload = vec![job("A", 0, 2, 2)];
        assert_eq!(timeline(&mut FifoScheduler::new(), &workload), "- - A A");
    }

    #[test]
    fn idle_gap_between_jobs() {
        let workload = vec![job("A", 0, 0, 1), job("B", 0, 3, 1)];
        assert_eq!(timeline(&mut FifoScheduler::new(), &workload), "A - - B");        
    }

    #[test]
    fn simulataneous_arrivals_run_in_workload_order() {
        let workload = vec![
            job("A", 0, 0, 2),
            job("B", 0, 0, 2),
            job("C", 0, 0, 2)
        ];
        assert_eq!(
            timeline(&mut RoundRobinScheduler::new(2), &workload),
            "A A B B C C"
        );
    }

    #[test]
    fn round_robin_preempts_after_two_ticks() {
        let workload = vec![
            job("A", 0, 0, 4),
            job("B", 0, 0, 4)
        ];
        assert_eq!(timeline(&mut RoundRobinScheduler::new(2), &workload), "A A B B A A B B");
    }

    #[test]
    fn completion_mid_quantum_gives_next_job_a_fresh_slice() {
        let workload = vec![
            job("A", 0, 0, 1),
            job("B", 0, 0, 3),
            job("C", 0, 0, 2),
        ];
        assert_eq!(
            timeline(&mut RoundRobinScheduler::new(2), &workload),
            "A B B C C B"
        );
    }

    #[test]
    fn mid_slice_and_boundary_arrivals() {
        let workload = vec![
            job("A", 0, 0, 3),
            job("B", 0, 1, 2),
            job("C", 0, 2, 1),
        ];
        assert_eq!(
            timeline(&mut RoundRobinScheduler::new(2), &workload),
            "A A B B C A"
        );
    }

    #[test]
    fn preemption_separates_response_from_wait() {
        let workload = vec![
            job("A", 0, 0, 3),
            job("B", 0, 1, 2),
            job("C", 0, 2, 1),
        ];
        let sim = simulate(&mut RoundRobinScheduler::new(2), &workload).unwrap();
        let m = all_job_metrics(&workload, &sim.results);

        assert_eq!((m[0].turnaround, m[0].response, m[0].wait), (6, 0, 3));
        assert_eq!((m[1].turnaround, m[1].response, m[1].wait), (3, 1, 1));
        assert_eq!((m[2].turnaround, m[2].response, m[2].wait), (3, 2, 2));
    }

    #[test]
    fn wrr_contains_noisy_neighbor_while_rr_does_not() {
        let workload = vec![
            job("a1", 0, 0, 4),
            job("a2", 0, 0, 4),
            job("a3", 0, 0, 4),
            job("a4", 0, 0, 4),
            job("b1", 1, 0, 8),
            job("c1", 2, 0, 16),
        ];
 
        let rr = window_shares(&mut RoundRobinScheduler::new(2), &workload);
        assert!(rr[&TenantId(0)] > 0.70);
 
        let wrr = window_shares(&mut WeightedRoundRobinScheduler::new(), &workload);
        assert!((wrr[&TenantId(0)] - 0.25).abs() < 0.05);
        assert!((wrr[&TenantId(1)] - 0.25).abs() < 0.05);
        assert!((wrr[&TenantId(2)] - 0.50).abs() < 0.05);
    } 

    #[test]
    fn lottery_is_repeatable_and_converges_over_long_runs() {
        let short = vec![job("A", 0, 0, 8), job("B", 1, 0, 8), job("C", 2, 0, 16)];
        assert_eq!(
            timeline(&mut LotteryScheduler::new(42), &short),
            timeline(&mut LotteryScheduler::new(42), &short)
        );
 
        let long = vec![job("A", 0, 0, 1000), job("B", 1, 0, 1000), job("C", 2, 0, 2000)];
        let shares = window_shares(&mut LotteryScheduler::new(42), &long);
        assert!((shares[&TenantId(0)] - 0.25).abs() < 0.03);
        assert!((shares[&TenantId(1)] - 0.25).abs() < 0.03);
        assert!((shares[&TenantId(2)] - 0.50).abs() < 0.03);
    }
}
