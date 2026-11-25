# Curriculum handoff: progress, skills and gaps

Prepared 2026-11-22 for a curriculum agent comparing this learner's progress
against a **platform / infrastructure engineer** curriculum. Everything below is
based on the code and notes in this repo (`~/rust-learning`) and on quiz answers
given during guided sessions.

## 1. Summary

- **Completed:** Beej's Guide to Network Programming, chapters 2–8, re-implemented
  in Rust (12 programs), plus a 3-part synthesis stage (servers, TCP vs UDP, TCP
  lifecycle). Notes and "things I got wrong" takeaways are in `beej/notes/`.
- **Partly done:** an OSTEP-based OS lab series in Rust (5 labs; 2 complete,
  1 complete with a known bug, 2 partial). Untouched since 2026-09-23.
- **Language:** Rust (intermediate-beginner, improving), some C (read and
  compile; one C program), Python project present but not reviewed.
- **Environment:** macOS on Apple Silicon (16 KiB pages). Linux-specific tooling
  (`/proc`, `strace`, `ss`, `epoll`) has not been used hands-on.

## 2. Networking: Beej's guide (done)

Crate: `beej/` (socket2 0.6.5 + libc 0.2). Run with `cargo run --bin <name>`.

| Program | Beej section | Concepts practised |
|---|---|---|
| `server.rs` | 6.1 | socket/bind/listen/accept, `SO_REUSEADDR`, dual-stack IPv6 (`::ffff:` mapped addrs), thread per client, `move` closures |
| `client.rs` | 6.2 | `getaddrinfo` via `to_socket_addrs`, try each address, `connect`, `Drop` order |
| `listener.rs` / `talker.rs` | 6.3 | UDP, `recv_from`/`send_to`, `IPV6_V6ONLY`, connected UDP sockets, silent failures |
| `blocking.rs` | 7.1 | blocking vs non-blocking, `WouldBlock`, busy-wait cost (measured 0% vs 99% CPU) |
| `poll.rs` | 7.2 | `libc::poll`, `pollfd`, `events`/`revents` bitmasks, `unsafe` FFI |
| `pollserver.rs` | 7.2 | single-threaded event-loop chat server: accept, read, broadcast, disconnect handling |
| `select.rs` | 7.3 | `select`, `fd_set`, `FD_SETSIZE` limit, why `kqueue`/`epoll` replaced it |
| `partial.rs` | 7.4 | forced real partial sends, send/receive queues, flow control |
| `serialize.rs` | 7.5 | big-endian packing, length-prefixed strings, safe unpacking with `Option` |
| `framing.rs` | 7.6 | length-prefix framing over a TCP stream, reassembly buffer, incomplete tail |
| `broadcaster.rs` | 7.7 | UDP broadcast, `SO_BROADCAST` (**currently does not compile**, see §5) |

Notes in `beej/notes/`: `socket.md`, `ip_address.md`, `system_calls.md`,
`e1_server_designs.md`, `e2_tcp_vs_udp.md`, `e3_tcp_lifecycle.md`. The `e1`–`e3`
files end with "Takeaways: the things I got wrong".

### Concepts covered (and demonstrated with experiments)

- **TCP lifecycle:** 3-way handshake, backlog, `accept`, ephemeral ports, 4-tuple,
  FIN/ACK close, half-close (`shutdown(SHUT_WR)`), RST, `TIME_WAIT` (2 × MSL),
  `CLOSE_WAIT`; observed with `netstat`. tcpdump commands provided but needed sudo.
- **Kernel queues:** backlog, send queue, receive queue; flow control (window),
  partial sends, `WouldBlock`.
- **TCP vs UDP:** byte stream vs datagram boundaries, reliability/ordering,
  failure reporting (refused / broken pipe / reset vs silent), head-of-line
  blocking, why games/voice use UDP, QUIC.
- **I/O multiplexing:** blocking vs non-blocking, `poll`, `select`,
  level-triggered readiness, `POLLIN`/`POLLOUT`/`POLLHUP`, `kqueue`/`epoll`
  (conceptual only).
- **Server architectures:** thread-per-client vs event loop vs async (tokio
  conceptually); per-client state; slow-client problem and its fix
  (non-blocking + outgoing buffer + `POLLOUT`, designed but not implemented).
- **Data on the wire:** byte order, serialization, framing, never trusting
  network input.
- **Addressing:** IPv4/IPv6, subnets and broadcast addresses, NAT, private
  ranges, loopback, MTU/MSS, routing table, ICMP/ping/traceroute (conceptual).
- **Timeouts:** `connect_timeout`, `set_read_timeout` (explained; one optional
  experiment).

### Not done from the networking track

- `server.c` in C (zombies / `SIGCHLD` / `SIGPIPE` experiments): optional, skipped.
- Capstone: non-blocking `pollserver` with per-client outgoing buffers, `POLLOUT`
  and framing: designed, deliberately skipped.

## 3. Operating systems labs (OSTEP-style, partial)

Code in `src/ostep_exercises/`, notes in `operating_systems_learning/`. Last
changed 2026-09-23. **No tests exist anywhere in the repo.**

| Lab | Status | Notes |
|---|---|---|
| Shared counter (Mutex vs atomic) | Done | correct; release-build timing not recorded |
| Bounded queue (Mutex + Condvar, shutdown) | Done | correct, multi-producer/consumer verified at 3 capacities; strongest lab |
| Virtual memory explorer (mmap, faults, RSS) | Done, **known bug** | excellent write-up; `report("map_anon", ..., &mapped, &mapped)` at `virtual_memory.rs:122` makes the mmap fault delta always 0 |
| Scheduling simulator (FIFO, RR, WRR, lottery) | ~70% | no tests; workloads all arrive at tick 0 (no idle/staggered/mid-slice cases); tenant-share metric measured over whole run so it can't show fairness; 6 questions unanswered; hangs on 0-tick jobs / unknown tenants |
| Append-only event log | ~25% | only Part 1 (write_each vs BufWriter) done; reads, durability (`sync_all`), crash recovery and all result tables not done |

## 4. Learning profile

**Strengths**
- Good systems intuition and measurement habits (the VM lab write-up reconciles
  fault counts with RSS to the byte).
- Grasps big-picture architecture quickly (event loops, flow control,
  level-triggered readiness, why async exists).
- Asks good "why" follow-ups and pushes until a concept is clear.

**Recurring weak spots (seen across many quizzes)**
1. **Incomplete answers:** names the right area or stage but omits the specific
   mechanism, queue, number, state or error (e.g. "the handshake" without "the
   backlog holds it"; "MSS" without 1460).
2. **Answers "what" but not "why":** often skips the second half of two-part
   questions.
3. **Sometimes restates the explanation verbatim** instead of in own words.
4. **Directionality / which-side reasoning:** e.g. initially reversed "TCP
   protects a slow receiver, UDP doesn't"; confused which side gets `TIME_WAIT`;
   mixing "my kernel reports it" vs "their end fails silently".
5. **Rust ownership specifics:** which variable owns a resource vs just holds a
   number (`clients` vs `pfds`/`closed`), where `Drop` closes things,
   references vs values (`*addr`, `&fd`), views vs copies (`&buf[..n]` vs
   `.to_vec()`), what `unsafe` actually promises.
6. **Small syntax slips:** typos (`Vec<u8<`, `as_mut_prt`), Python syntax in Rust
   (`'''`), misplaced code blocks (loop placed after `poll()` instead of before).

**What works**
- Guided "tour" format: concepts -> original C -> Rust -> line-by-line syntax ->
  experiments -> 5–8 "explain the why" questions -> feedback.
- Learner types the code themselves; editor autocomplete/AI completions are
  disabled in this project (`.vscode/settings.json`).
- Concise, medium-length explanations; simple analogies (restaurant/waiter,
  water pipe, whiteboard vs photo) when stuck.
- Notes files with a "things I got wrong" section for review.

## 5. Loose ends in the repo

- `beej/src/bin/broadcaster.rs` doesn't compile: `'''` docstring (use `//`),
  `std::process:exit` (needs `::`), and
  `send_to(..., "255.255.255.255:{}".parse::<u16>()?)` (should be
  `("255.255.255.255", SERVER_PORT)`). This breaks `cargo build` for the crate.
- `src/ostep_exercises/virtual_memory.rs:122` fault-delta bug (see §3).
- `src/main.rs` runs the event-log lab in a debug build; lab instructions ask for
  `--release`.
- macOS toolchain quirk: the Command Line Tools linker can't read the MacOSX27
  SDK, so `.cargo/config.toml` pins `SDKROOT` to `MacOSX26.5.sdk`.
- `snapshot_proj/` (Rust CLI using clap/serde/walkdir/rayon) and `python_app/`
  exist but were not reviewed in these sessions.

## 6. Gaps relative to a platform / infra curriculum

Not yet covered in this repo (for the curriculum agent to sequence):
- **Linux hands-on:** `/proc`, `strace`, `ss`, `epoll`, namespaces, cgroups,
  systemd, file descriptors limits in practice.
- **Above the socket layer:** DNS in depth, HTTP/1.1–2–3, TLS and certificates,
  load balancers and proxies (L4 vs L7), connection pooling, keepalives.
- **Async Rust in practice:** tokio, building a real async server (conceptual
  understanding is in place).
- **Testing discipline:** no unit/integration tests written yet anywhere.
- **Containers and orchestration:** Docker internals, Kubernetes networking.
- **Observability:** metrics, logs, tracing; latency percentiles.
- **Distributed systems basics:** replication, consensus, failure detection
  (heartbeats/timeouts were introduced conceptually in E2).
- **Durability/storage:** `fsync` semantics and crash recovery (event-log lab
  Parts 3–4 would cover this).

## 7. Suggested immediate next steps (in this repo)

1. Fix `broadcaster.rs` so the `beej` crate builds again.
2. Finish the event-log lab Parts 2–4 (reads + checksums, `sync_all`
   durability, truncation recovery): bridges networking framing to storage.
3. Add tests to the scheduling simulator (idle periods, staggered arrivals,
   mid-quantum completion) and fix its fairness metric: builds the missing
   testing habit.
4. Optional capstone: non-blocking `pollserver` with outgoing buffers + `POLLOUT`
   + framing, or rewrite it with tokio to connect the event-loop model to async.
