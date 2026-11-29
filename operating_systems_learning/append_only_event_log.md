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

Results from `cargo run --release` on an Apple Silicon Mac (arm64, 16 KiB pages). The page cache was warm for every read because the file had just been written. None of these reads is "cold."

### Writes


| mode       | records | elapsed_ms | write_calls | bytes     |
| ---------- | ------- | ---------- | ----------- | --------- |
| write_each | 100000  | 132.28     | 100000      | 2,788,890 |
| buf_writer | 100000  | 6.89       | 342         | 2,788,890 |

- **write_each:** one `write_all` per record. Each record (~28 bytes) fits in a single `write` syscall, so the result is 100,000 kernel entries. The bytes go only into the **page cache in RAM**. Nothing waits for the disk. The 132 ms (~1.3 µs per call) is almost all fixed **per-syscall overhead**: switching into kernel mode, looking up the fd, taking locks, extending the file, marking pages dirty, and switching back.
- **buf_writer:** the same bytes, but each `write_all` is a memcpy into `BufWriter`'s **8 KiB buffer in user space**. A syscall happens only when that buffer is full. 2,788,890 / 8,192 ≈ 340.4 → 341 full-buffer writes + 1 for the final `flush` = **342**. That is about 290 records per syscall, so it runs about 19x faster.
- **Why buffering reduces overhead:** a syscall costs roughly the same whether it moves 28 bytes or 8 KiB. Buffering pays that fixed cost once per 8 KiB instead of once per record. `write_all` alone does *not* group calls. It only retries short writes.


### Reads


| mode       | records | checksum  | elapsed_ms | read_calls                       | copies                                                       |
| ---------- | ------- | --------- | ---------- | -------------------------------- | ------------------------------------------------------------ |
| read_each  | 100000  | 144466720 | 57.20      | 200001                           | 1: page cache → `payload_buf`, via 2 syscalls per record     |
| buf_reader | 100000  | 144466720 | 0.86       | 342                              | 2: page cache → 8 KiB `BufReader` buffer → `payload_buf`     |
| mmap       | 100000  | 144466720 | 0.66       | 0 (1 `mmap` + ≤171 page faults) | none beyond the mapping: the slice *is* the page-cache pages |

`copies` is a short note: user-space buffer, kernel page cache, or none beyond the mapping.

- **All three agree** on 100,000 records and checksum 144466720. The decoding is identical; only the way bytes reach the decoder differs.
- **read_each:** the framing needs two reads per record: 4 bytes of length, then `len` payload bytes. You can't merge them, because you don't know the payload size until you've decoded the length. 2 × 100,000 + 1 final `read` returning 0 (EOF) = **200,001** syscalls. It is cheaper per call than `write` (~0.29 µs vs ~1.3 µs) because a read only *looks up* an existing cached page and copies out. A write has to *change* state: grow the file, mark pages dirty, update size and mtime.
- **buf_reader:** your code still makes 200,001 `read` calls, but on the `BufReader`. When its buffer is empty it makes **one** 8 KiB syscall ahead of time, then serves the next ~580 small reads from memory. 341 refills + 1 EOF = **342**, the mirror image of `BufWriter`.
- **mmap:** no `read` calls. `mmap` reserves 2.79 MB of virtual addresses backed by the file. The first touch of each 16 KiB page traps into the kernel (a page fault), and the kernel points your page-table entry at the **same physical page** the page cache already holds. After that, reading is plain memory loads with no copies. 2,788,890 / 16,384 → 171 pages, so at most ~171 faults (fewer if the kernel maps neighbouring pages at once).
- **mmap vs buf_reader:** the gap is small (0.66 vs 0.86 ms). Neither is limited by syscalls any more; it comes down to one extra memcpy against page-fault cost, and noise can flip it between runs. The robust result is that both are ~60–90x faster than `read_each`.
- **Where does buffering happen?** For every mode, in the **kernel page cache**. `BufReader` adds a second, user-space buffer. `mmap` removes the user-space copy entirely.
- **Records cross page and buffer boundaries.** Records are not aligned to 16 KiB pages or 8 KiB buffers. With `mmap`, the virtual range is contiguous, so a record split across two pages still looks like one slice. With `BufReader`, a field can be split across two refills, which is why `read_records` loops (`while read < 4`, `read_exact`) until the whole field arrives.


### Durability


| mode            | elapsed_ms | write_calls | sync_calls | visible after flush                                       | durable                                                |
| --------------- | ---------- | ----------- | ---------- | --------------------------------------------------------- | ------------------------------------------------------ |
| no_flush        | 6.68       | 341         | 0          | no: 2,788,190 of 2,788,890 bytes until drop (700 missing) | no                                                     |
| flush_end       | 6.62       | 342         | 0          | yes                                                       | no: dirty pages in RAM until kernel writeback          |
| sync_end        | 9.68       | 342         | 1          | yes                                                       | yes, once `sync_all` returns at the end                |
| sync_every_1000 | 396.86     | 400         | 100        | yes                                                       | yes, at every 1,000-record boundary (≤1,000 at risk) |

- **no_flush:** the last partly full buffer (700 bytes ≈ 25 records) was still in `BufWriter`'s **user-space** memory when we checked the file size, so no other reader could see it. `BufWriter`'s `Drop` flushed it later. That is why `after_drop` is complete and why there are 341 writes instead of 342. If the process had been killed before the drop (`kill -9`, `process::exit`, abort), those bytes would be lost. `Drop` also silently ignores errors from that final write.
- **flush_end:** `flush()` hands every byte to the kernel, and returns `Err` if a `write` fails, so `Ok` means the kernel accepted it all. The data is **visible** to every reader and survives a *process* crash. It is still only dirty pages in RAM, though, so a **power loss** before writeback can lose it. Flush means visible, not durable.
- **sync_end:** `flush()` then `sync_all()`. `sync_all` writes the file's dirty pages **and metadata** (size, mtime) to the device and **blocks until the device confirms**. On macOS Rust uses `F_FULLFSYNC`, which also empties the SSD's own write cache. One sync cost ~3 ms. The flush has to come first because `sync_all` only covers bytes the kernel already has.
- **sync_every_1000:** 100 syncs at ~3.9 ms each ≈ 390 ms, which is nearly all of the 397 ms. A sync's cost is a roughly **fixed device round-trip**, not per byte, so syncing 100x costs about 100x. The flush before each sync also pushes out a partly full buffer, so each 1,000-record batch (~27.9 KB = 3 full 8 KiB buffers + ~3.3 KiB) takes 4 writes instead of ~3.4: 4 × 100 = **400**.
- **What each mode promises / why sync hurts throughput:** durability is paid **per sync, not per byte**. That is why real systems batch commits (group commit) and treat "how often do we fsync" as the main setting that trades throughput against how much data can be lost.


### Recovery (skipped: expected results)

This part was not run. The table shows what a correct reader (`read_records` / `mmap_read` as written) should report. The last record is `job-99999,ok,1710099999\n` (4-byte length + 24-byte payload = 28 bytes).


| case                     | complete records | incomplete tail detected | bogus record accepted |
| ------------------------ | ---------------- | ------------------------ | --------------------- |
| cut inside payload       | 99,999 (expected) | yes (expected)          | no (expected)         |
| cut inside length prefix | 99,999 (expected) | yes (expected)          | no (expected)         |

**What you would have seen and why it matters:** after a `sync_end` write, `File::set_len` would chop off the end of the file. In the first case the last 4-byte length is intact but only part of its 24-byte payload remains, so `read_exact` hits `UnexpectedEof`. In the second case only 1–3 bytes of the final length prefix remain, so the `while read < 4` loop ends with `0 < read < 4`. Both cases should report **99,999 complete records**, `incomplete_tail = true`, and a checksum equal to the full checksum minus the last payload's bytes, with every earlier record unchanged. The point of the exercise is that a log's **last record is the only one that can be torn by a crash**, because appends never touch earlier bytes. A reader must therefore treat the file as "everything up to the last complete record, plus a possibly torn tail". It should keep the good prefix, report the tail instead of calling it success, and never turn leftover bytes into a smaller "valid" record. That is why framing has a length *and* a check (the trailing `\n`; real systems use a CRC). On reopen, a real log usually **truncates back to the last complete record** before appending, so new records never get written after garbage.


### Cloned file offset (optional)

Not run. Expected: `try_clone` duplicates the **file descriptor**, and both descriptors share one kernel **open-file description**, including its offset. Alternating reads would therefore walk forward through the file together (record 0 from the original, record 1 from the clone, and so on) instead of each one starting at record 0. Independent cursors need two separate `File::open` calls.


| observation                    | shared offset?   | what happened                                                        |
| ------------------------------ | ---------------- | -------------------------------------------------------------------- |
| alternate reads on `try_clone` | yes (expected)   | not run: the two handles would take turns advancing one shared offset |


## Diagrams

**Sizes used throughout**

| thing | size |
| --- | --- |
| one record | ~28 B (4 B length + ~24 B payload) |
| whole file | 2,788,890 B (~2.79 MB) |
| `BufWriter` / `BufReader` buffer | 8 KiB (8,192 B), ~290 records |
| page (Apple Silicon) | 16 KiB (16,384 B), ~585 records |
| pages in the file | 171 (last one partly used) |

### 1. The layers every byte passes through

```mermaid
flowchart TB
    subgraph US["Your process (user space)"]
        CODE["Your code<br/>buf / payload_buf<br/>~28 B per record"]
        BUF["BufWriter / BufReader<br/>8 KiB buffer"]
        MAP["mmap region<br/>2.79 MB of virtual addresses"]
    end
    subgraph K["Kernel"]
        PC["Page cache in RAM<br/>171 pages x 16 KiB<br/>clean or dirty"]
    end
    subgraph S["Storage"]
        SSD["SSD + its own write cache"]
    end
    CODE -- "memcpy: nanoseconds, no kernel" --> BUF
    CODE -- "read / write syscall<br/>~0.3 to 1.3 µs each" --> PC
    BUF -- "1 syscall per 8 KiB" --> PC
    MAP -. "page fault once per page,<br/>then plain memory loads" .-> PC
    PC -. "background writeback, later" .-> SSD
    PC == "sync_all = F_FULLFSYNC<br/>waits for the device" ==> SSD
```

| failure | what is lost |
| --- | --- |
| process killed | anything still in user-space buffers (`BufWriter`) |
| power loss | user-space buffers **and** dirty page-cache pages |

### 2. Record framing and page boundaries

```mermaid
flowchart LR
    subgraph REC["One record = 28 bytes"]
        direction LR
        L["Length prefix<br/>4 B, u32 little-endian<br/>18 00 00 00 = 24"] --> P["Payload, 24 B<br/>job-99999,ok,1710099999<br/>must end with a newline"]
    end
```

```mermaid
flowchart LR
    subgraph P0["Page 0: 16,384 B"]
        direction LR
        r0["r0"] --> r1["r1"] --> d0["... ~585 records ..."] --> ka["rK, first part"]
    end
    subgraph P1["Page 1: 16,384 B"]
        direction LR
        kb["rK, rest"] --> rn["rK+1"] --> d1["..."]
    end
    ka -. "one record split across pages,<br/>still contiguous virtual addresses" .-> kb
```

Records are not aligned to pages or 8 KiB buffers. `mmap` hides the split because the virtual range is contiguous. `BufReader` doesn't, which is why `read_records` loops until each field is complete.

### 3. Part 1, writes: write_each vs buf_writer

```mermaid
sequenceDiagram
    participant C as Your code
    participant K as Kernel (syscall)
    participant PC as Page cache (RAM)
    Note over C,PC: write_each: 100,000 syscalls, ~132 ms
    loop 100,000 records
        C->>K: write(28 B)
        K->>PC: copy 28 B, grow file, mark page dirty
        K-->>C: Ok(28)
    end
```

```mermaid
sequenceDiagram
    participant C as Your code
    participant B as BufWriter (8 KiB, user space)
    participant K as Kernel (syscall)
    participant PC as Page cache (RAM)
    Note over C,PC: buf_writer: 342 syscalls, ~7 ms
    loop 342 times
        loop ~290 records
            C->>B: write_all(28 B) is a memcpy, no kernel
        end
        B->>K: write(8 KiB)
        K->>PC: copy 8 KiB, mark pages dirty
    end
```

Neither mode waits for the disk. The 19x difference is only about how often you cross into the kernel.

### 4. Part 2, reads: the three paths at a glance

```mermaid
flowchart LR
    subgraph RE["read_each: 200,001 syscalls, 1 copy, ~57 ms"]
        direction LR
        A1[("Page cache")] -- "read() x2 per record" --> A2["payload_buf"]
    end
    subgraph BR["buf_reader: 342 syscalls, 2 copies, ~0.86 ms"]
        direction LR
        B1[("Page cache")] -- "read() 8 KiB" --> B2["BufReader 8 KiB"] -- "memcpy" --> B3["payload_buf"]
    end
    subgraph MM["mmap: 1 map + up to 171 faults, 0 copies, ~0.66 ms"]
        direction LR
        C1[("Page cache")] -. "page table points at it" .- C2["byte slice in your code"]
    end
```

#### read_each: two syscalls per record

```mermaid
sequenceDiagram
    participant C as read_records
    participant K as Kernel (syscall)
    participant PC as Page cache (warm)
    Note over C,PC: 2 x 100,000 + 1 EOF read = 200,001 syscalls
    loop 100,000 records
        C->>K: read(4 B length)
        K->>PC: look up page
        PC-->>C: copy 4 B
        C->>K: read_exact(24 B payload)
        K->>PC: look up page
        PC-->>C: copy 24 B
    end
    C->>K: read() at end of file
    K-->>C: returns 0 = clean EOF
```

#### buf_reader: one big read, many small memcpys

```mermaid
sequenceDiagram
    participant C as read_records
    participant B as BufReader (8 KiB, user space)
    participant K as Kernel (syscall)
    participant PC as Page cache (warm)
    Note over C,PC: 200,001 calls into BufReader, only 342 reach the kernel
    loop 342 refills
        B->>K: read(8 KiB)
        K->>PC: look up pages
        PC-->>B: first copy, 8 KiB
        loop ~580 small reads
            C->>B: read 4 B or 24 B
            B-->>C: second copy (memcpy), no kernel
        end
    end
```

#### mmap: page faults wire your page table to the cache

```mermaid
sequenceDiagram
    participant C as mmap_read
    participant CPU as CPU + page table
    participant K as Kernel
    participant PC as Page cache (warm)
    C->>K: Mmap::map(file), 1 syscall
    K-->>C: 2.79 MB of virtual addresses, nothing loaded yet
    loop each of up to 171 pages
        C->>CPU: load bytes[pos], first touch of this page
        CPU->>K: page fault
        K->>PC: find this file page
        K->>CPU: map virtual page to the same physical frame
        loop rest of the page
            C->>CPU: plain memory loads, no kernel, no copy
        end
    end
```

```mermaid
flowchart LR
    V["Your virtual page N<br/>inside the byte slice"] -- "page-table entry" --> F[("Physical RAM frame X")]
    PCN["Page cache entry<br/>for file page N"] --> F
```

One physical page appears in two places, the page cache and your address space, so nothing is copied. That's also why the file must not be changed while it's mapped: a truncated page would make the access fail with `SIGBUS`, which is why `Mmap::map` is `unsafe`.

### 5. Part 3, durability: where a byte is at each stage

```mermaid
flowchart LR
    W["write_all"] --> UB["BufWriter buffer<br/>user space<br/>invisible to other readers"]
    UB -- "flush() or drop" --> D["Page cache, dirty<br/>visible, not durable"]
    D == "sync_all()<br/>waits ~3 to 4 ms" ==> DUR["On the SSD<br/>durable"]
    D -. "background writeback, later" .-> DUR
    UB -. "process killed" .-> X1(("lost"))
    D -. "power loss" .-> X2(("lost"))
```

| mode | where the bytes end up | survives process crash | survives power loss |
| --- | --- | --- | --- |
| no_flush | last 700 B stay in `BufWriter` until drop | no (those 700 B) | no |
| flush_end | dirty page cache | yes | no |
| sync_end | SSD (one wait at the end) | yes | yes |
| sync_every_1000 | SSD (a wait every 1,000 records) | yes | yes, at most 1,000 records at risk mid-run |

### 6. Part 3, why sync_every_1000 is ~40x slower

```mermaid
pie showData
    title sync_every_1000 time breakdown in ms
    "100 sync_all calls, ~3.9 ms each" : 390
    "400 writes plus memcpys" : 7
```

```mermaid
sequenceDiagram
    participant C as Your code
    participant B as BufWriter
    participant PC as Page cache
    participant SSD as SSD
    loop 100 batches of 1,000 records
        C->>B: write_all x 1,000 (memcpy)
        B->>PC: 3 full 8 KiB writes
        C->>B: flush()
        B->>PC: 1 partial write, ~3.3 KiB
        C->>PC: sync_all()
        PC->>SSD: dirty pages + metadata, F_FULLFSYNC
        SSD-->>C: confirmed after ~3.9 ms wait
    end
    Note over C,SSD: 4 writes x 100 = 400 writes, 100 waits = ~390 ms
```

Each sync's cost is a fixed device wait, not a cost per byte. That's why real systems batch commits (group commit).

### 7. Part 4, recovery (expected): how read_records handles a torn tail

```mermaid
flowchart TD
    S(["Start of next record"]) --> RL["Read up to 4 bytes of length prefix"]
    RL --> Q1{"How many bytes arrived?"}
    Q1 -- "0" --> EOF(["Clean EOF, no tail"])
    Q1 -- "1 to 3" --> T1(["Torn tail: cut inside length<br/>incomplete_tail = true"])
    Q1 -- "4" --> DEC["len = u32::from_le_bytes"]
    DEC --> RP["read_exact: len payload bytes"]
    RP --> Q2{"All len bytes present?"}
    Q2 -- "no: UnexpectedEof" --> T2(["Torn tail: cut inside payload<br/>incomplete_tail = true"])
    Q2 -- "yes" --> Q3{"Ends with newline?"}
    Q3 -- "no" --> T3(["Invalid record<br/>incomplete_tail = true"])
    Q3 -- "yes" --> OK["records += 1<br/>checksum += payload bytes"]
    OK --> S
```

```mermaid
flowchart LR
    subgraph A["Case A: cut inside payload"]
        direction LR
        a1["Records 1 to 99,999<br/>kept"] --> a2["len = 24, intact"] --> a3["payload: 10 of 24 B<br/>cut here"]
    end
    subgraph B["Case B: cut inside length prefix"]
        direction LR
        b1["Records 1 to 99,999<br/>kept"] --> b2["len: 2 of 4 B<br/>cut here"]
    end
```

Both cases: **99,999 records**, `incomplete_tail = true`, no bogus record. Appends only touch the end of the file, so only the last record can be torn.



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

