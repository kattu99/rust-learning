# Lab 3: Append-only event log (Rust on macOS)

**Estimated time:** 3 hours

A background-job service records each completed job and must read that history back. Build one small append-only log and measure how the same bytes behave under different write, read, and durability choices.

This is a measurement lab. Run a release build (`cargo run --release`) so the compiler does not distort timings.

**What it teaches:** syscall overhead, user-space buffering, the page cache, durability versus visibility, record framing, partial writes, crash recovery, and why “written” does not mean “durable.”

## Setup

- Put the log in `src/ostep_exercises/event_log.rs` and call `ostep_exercises::event_log::run()` from `main`.
- Use only the standard library for `File`, `BufWriter`, `BufReader`, and `sync_all`. Use `memmap2` for the read-only mapping (already a dependency).
- Write **100,000** short records. Time each mode with `std::time::Instant`.
- Count `read` and `write` calls with a thin wrapper around the file. That count is the user-space call count `BufReader` / `BufWriter` change. On macOS there is no `strace`; confirm a couple of runs with `fs_usage` or `dtrace` if you want kernel syscall counts.
- Do not label a read “cold” unless you actually dropped the page cache first. Repeated reads of a file you just wrote will hit the cache. `purge` needs root and is optional.
- Keep the file unchanged while a memory mapping is live.



## Record format

Each record is length-prefixed, and the payload is one newline-terminated job line:

```text
<u32 little-endian length><payload bytes that end with \n>
```

Example payload: `job-42,ok,1710000000\n`. The length covers the payload only, including the newline.

A record is complete only when all three are true:

1. The 4-byte length is fully present.
2. That many payload bytes follow it.
3. The payload ends with `\n` and its length matches the prefix.

Anything less is an incomplete tail, not a record. A short or truncated prefix must not be decoded as a smaller valid record.

## Part 1 — Writes (45 min)

Write the same 100,000 records two ways. Use `write_all` in both, so a short write is retried rather than silently truncated.


| mode         | what you do                                                            |
| ------------ | ---------------------------------------------------------------------- |
| `write_each` | one `write_all` of the framed record on `File`                         |
| `buf_writer` | the same bytes through `BufWriter<File>`, then `flush` once at the end |


Report elapsed time and write-call count for each.

**Question:** Why does buffering reduce overhead?

## Part 2 — Reads (45 min)

Read the log three ways. All three must report the same record count and the same checksum (wrapping sum of every payload byte).


| mode         | what you do                                                             |
| ------------ | ----------------------------------------------------------------------- |
| `read_each`  | small direct reads: 4-byte length, then exactly that many payload bytes |
| `buf_reader` | the same framing through `BufReader<File>`                              |
| `mmap`       | read-only memory map; walk the bytes in the mapping, no writes          |


**Question:** Where does buffering happen, and what copying does each approach require?

If time is left: `File::try_clone` the handle and alternate one record from the original and one from the clone. Do they share the current file offset?

## Part 3 — Durability (45 min)

Write the log again in four modes. Flush the `BufWriter` before any `sync_all` on that file.


| mode              | what you do                                      | what it promises                                                                                 |
| ----------------- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------ |
| `no_flush`        | buffered writes, no explicit `flush` before drop | bytes may still sit in the `BufWriter` until drop/close                                          |
| `flush_end`       | `flush` once at the end                          | bytes are handed to the OS; they are visible to a later reader of the file; they are not durable |
| `sync_end`        | `flush`, then `sync_all` once at the end         | data and metadata are pushed toward stable storage                                               |
| `sync_every_1000` | `flush` and `sync_all` every 1,000 records       | the same promise, applied 100 times instead of once                                              |


On macOS, `File::sync_all` uses `F_FULLFSYNC`. That is a real durability barrier and it is slow.

**Question:** What does each mode promise, and why does synchronization affect throughput?

Killing the process tests process failure. It does not test power-loss durability.

## Part 4 — Recovery (45 min)

After a normal `sync_end` write:

1. Truncate the file so the final record is cut in half (payload only partly present).
2. Truncate again so the cut lands inside the final 4-byte length.

The reader must:

- return every complete record
- detect the incomplete tail and report it (do not treat it as success)
- refuse to interpret the leftover bytes as a valid record
- leave every earlier record unchanged

**Question:** What should the reader do if the last record was only partially written?

## Reporting

Fill this in after you run it.

### Writes


| mode       | records | elapsed_ms | write_calls | bytes |
| ---------- | ------- | ---------- | ----------- | ----- |
| write_each | 100000  |            |             |       |
| buf_writer | 100000  |            |             |       |




### Reads


| mode       | records | checksum | elapsed_ms | read_calls | copies |
| ---------- | ------- | -------- | ---------- | ---------- | ------ |
| read_each  |         |          |            |            |        |
| buf_reader |         |          |            |            |        |
| mmap       |         |          |            |            |        |


`copies` is a short note: user-space buffer, kernel page cache, or none beyond the mapping.

### Durability


| mode            | elapsed_ms | write_calls | sync_calls | visible after flush | durable |
| --------------- | ---------- | ----------- | ---------- | ------------------- | ------- |
| no_flush        |            |             | 0          |                     |         |
| flush_end       |            |             | 0          |                     |         |
| sync_end        |            |             | 1          |                     |         |
| sync_every_1000 |            |             | 100        |                     |         |




### Recovery


| case                     | complete records | incomplete tail detected | bogus record accepted |
| ------------------------ | ---------------- | ------------------------ | --------------------- |
| cut inside payload       |                  |                          |                       |
| cut inside length prefix |                  |                          |                       |




### Cloned file offset (optional)


| observation                    | shared offset? | what happened |
| ------------------------------ | -------------- | ------------- |
| alternate reads on `try_clone` |                |               |




## Predictions to write down first

- About how many `write` calls will `write_each` make, and about how many will `buf_writer` make?
- Which read path copies payload bytes into a user-space buffer, and which one only faults pages?
- Will the second read of the same file be much cheaper than the first? What would you have to do before calling the first one “cold”?
- Which durability mode should dominate the elapsed time, and why?
- After a mid-record truncate, what record count and checksum should you see?



## Distinctions

- `BufWriter::flush` moves buffered bytes to the underlying file. It does not make them durable.
- Flush before `sync_all` on that file. `sync_all` only pushes bytes the kernel already has.
- `write_all` hides short writes. It does not group syscalls. Buffering is what groups them.
- The page cache can make a later read look cheap. That speed is not a property of `BufReader` or `mmap` by itself.
- A crash that kills the process drops unsynced user-space buffers and may drop unsynced kernel cache. A power loss is the case `sync_all` is about.
- Do not write the file, truncate it, or grow it while you are reading through the mapping.
- Duplicated descriptors from `try_clone` share one kernel file offset. Independent cursors need two separate `File::open` calls.



## Completion criteria

- `write_each` and `buf_writer` write the same bytes; the buffered run issues far fewer write calls.
- Direct reads, `BufReader`, and read-only `mmap` agree on record count and checksum.
- The four durability modes are timed, and the write-up states what each one actually promises.
- Both truncate cases keep every complete record, report the incomplete tail, and accept no bogus record.
- The file is not modified during the mapped read.
- Results and explanations are written into the tables above after you run it.

