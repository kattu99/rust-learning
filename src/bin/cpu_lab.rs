use std::env;
use std::hint::black_box;
use std::time::{Duration, Instant};
use std::thread::sleep;

fn run_chunk(mut acc: u64, iterations: u64) -> u64 {
    for _ in 0..iterations {
        acc = black_box(
            acc.wrapping_mul(6364136223846793005)
                .wrapping_add(1),
        );
    }
    acc
}

fn sleep_work() {
    sleep(Duration::from_secs(5));
}

fn cpu_work(iterations: u64) -> u64 {
    run_chunk(1, iterations)
}

fn mixed_work(iterations: u64) -> u64 {
    let chunks = 5;
    let mut acc = 1;
    let base = iterations / chunks;
    let rem = iterations % chunks;

    for i in 0..chunks {
        let count = base + u64::from(i < rem);
        acc = run_chunk(acc, count);
        sleep(Duration::from_millis(200));
    }
    acc
}

fn parse_iterations(arg: Option<&String>) -> u64 {
    match arg.and_then(|s| s.parse::<u64>().ok()) {
        Some(n) => n,
        None => {
            eprintln!("usage: cpu_lab <cpu N | sleep | mixed N>");
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(String::as_str);
    let start = Instant::now();

    match mode {
        Some("cpu") => {
            let n = parse_iterations(args.get(2));
            let checksum = cpu_work(n);
            println!(
                "mode=cpu iterations={n} checksum={checksum} elapsed={:.3}s",
                start.elapsed().as_secs_f64()
            );
        }
        Some("sleep") => {
            sleep_work();
            println!("mode=sleep elapsed={:.3}s", start.elapsed().as_secs_f64());
        }
        Some("mixed") => {
            let n = parse_iterations(args.get(2));
            let checksum = mixed_work(n);
            println!(
                "mode=mixed iterations={n} checksum={checksum} elapsed={:.3}s",
                start.elapsed().as_secs_f64()
            );
        }
        _ => {
            eprintln!("usage: cpu_lab <cpu N | sleep | mixed N>");
            std::process::exit(1);
        }
    }
}
