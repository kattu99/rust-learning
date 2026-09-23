use std::fs;
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
}

// OWNERSHIP: `dir` is a borrowed reference (&Path) -- we don't take ownership,
// so the caller keeps it. Same for `sender` -- we borrow it (&) because
// walk_directory doesn't need to own the sender, just use it.
pub fn walk_directory(dir: &Path, sender: &mpsc::Sender<PathBuf>, filter: Option<&str>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries {
            let unwrapped = entry.unwrap();
            // .path() returns a new owned PathBuf -- `path` owns this value
            let path = unwrapped.path();
            if path.is_dir() {
                // Passing &path -- we lend a reference, keeping ownership here
                walk_directory(&path, sender, filter);
            } else {
                // .send() MOVES `path` into the channel -- ownership transfers
                // to whoever receives it. `path` is no longer usable after this.
                let should_send = match filter {
                    Some(name) => path.file_name().map_or(false, |f| f == name),
                    None => true,
                };
                if should_send {
                    sender.send(path).unwrap();
                }
            }
        }
    } 
}

fn analyze_file(path: &Path) -> io::Result<FileInfo> {
    let metadata = fs::metadata(path)?;
    Ok(FileInfo {
        name: path.to_string_lossy().to_string(),
        size: metadata.len(),
    })
}


pub fn walk_parallel(dir: &Path, num_threads: usize, filter: Option<&str>) -> Vec<FileInfo> {
    // `sender` and `receiver` are two owned halves of the channel
    let (sender, receiver) = mpsc::channel::<PathBuf>();

    // Arc (Atomic Reference Count) = shared ownership. Multiple threads can
    // co-own the same data. Mutex = only one thread can access it at a time.
    // Without Arc, Rust won't let you share data across threads.
    let receiver = Arc::new(Mutex::new(receiver));
    let results: Arc<Mutex<Vec<FileInfo>>> = Arc::new(Mutex::new(Vec::new()));
    let mut handles = Vec::new();

    for _ in 0..num_threads {
        // Arc::clone doesn't deep-copy the data -- it just increments the
        // reference count. Now both the original and this clone point to
        // the same Mutex<Receiver>. Each clone is an independent owner.
        let receiver = Arc::clone(&receiver);
        let results = Arc::clone(&results);

        // `move` tells the closure to TAKE OWNERSHIP of `receiver` and
        // `results`. Without `move`, the closure would try to borrow them,
        // which fails because the thread might outlive this function.
        let handle = thread::spawn(move || {
            loop {
                let path = {
                    // .lock() borrows the Mutex contents mutably. The lock
                    // guard is dropped at the end of this block, releasing
                    // the lock so other threads can acquire it.
                    let lock = receiver.lock().unwrap();
                    lock.recv()
                };
                match path {
                    // `path` is owned here -- it was moved out of the channel
                    Ok(path) => {
                        // &path -- we borrow it for analyze_file
                        if let Ok(info) = analyze_file(&path) {
                            // Lock results, push info (info is MOVED into the Vec)
                            results.lock().unwrap().push(info);
                        }
                        // `path` is dropped here -- memory freed
                    }
                    Err(_) => break,
                }
            }
        });
        handles.push(handle);
    }

    walk_directory(dir, &sender, filter);
    // Explicitly drop sender to close the channel. Without this, receivers
    // would wait forever since a sender still exists. Dropping transfers
    // ownership to... nothing. The value is destroyed.
    drop(sender);

    for handle in handles {
        // .join() waits for the thread to finish. We own the handle, so
        // we can consume it here.
        handle.join().unwrap();
    }

    // All Arc clones are gone (threads finished), so try_unwrap succeeds --
    // we reclaim sole ownership of the Mutex, then .into_inner() extracts
    // the Vec<FileInfo>, giving us full ownership of the results.
    Arc::try_unwrap(results).unwrap().into_inner().unwrap()
}
