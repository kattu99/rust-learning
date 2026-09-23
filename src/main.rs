mod ostep_exercises;
use std::time::Instant;


fn main() {
    /*
    let start_time = Instant::now();
    ostep_exercises::shared_counter::run_mutex_version();
    let end_time = Instant::now();
    println!("Mutex version took: {:?}", end_time.duration_since(start_time));

    let start_time = Instant::now();
    ostep_exercises::shared_counter::run_atomic_version();
    let end_time = Instant::now();
    println!("Atomic version took: {:?}", end_time.duration_since(start_time));

    let start_time = Instant::now();
    ostep_exercises::bounded_queue::run();
    let end_time = Instant::now();
    println!("Bounded queue took: {:?}", end_time.duration_since(start_time));

    let start_time = Instant::now();
    ostep_exercises::bounded_queue::run_multiple_workers();
    let end_time = Instant::now();
    println!("Multiple workers took: {:?}", end_time.duration_since(start_time));
    */

    ostep_exercises::scheduling::run();
}
