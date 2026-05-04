use std::collections::HashMap;

struct FileEntry {
    path: String,
    hash: String,
}

struct Snapshot {
    id: u32,
    message: String,
    files: Vec<FileEntry>,
}

struct Repo {
    snapshots: Vec<Snapshot>,
    tracked_paths: Vec<String>,
}