mod walker;

use std::env;
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().collect();
    let results = walker::walk_parallel(Path::new(&args[1]), 4);
for file in &results {
    println!("{} ({} bytes)", file.name, file.size);
}
}
