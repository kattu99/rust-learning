# E1: `server.rs` vs `pollserver.rs` (threads vs event loop vs async)

Three ways to serve many clients at once. They differ in **who switches between
clients, and when**, and in **where each client's progress is remembered**.

## The two servers I built

**`server.rs`: a thread per client**
```
main thread:   loop { accept() -> spawn a thread -> back to accept() }
thread per client: write_all("Hello, world!") -> drop -> close
```
- Each client gets its own OS thread running simple top-to-bottom code.
- If a thread has to wait, it blocks, and only that thread stops.

**`pollserver.rs`: one thread, an event loop**
```
loop {
    build the list (listener + every client)
    poll()                  <- the only place it waits
    handle what's ready: accept / read / send to others / remove closed
}
```
- One thread handles everyone, so it may only wait in one place: `poll()`.

## Side by side

| | `server.rs` (threads) | `pollserver.rs` (event loop) |
|---|---|---|
| Threads with 3 connected clients | 4: main + 1 per client | 1 |
| Where it waits | main in `accept()`; each client thread asleep in its own `read`/`write` | only in `poll()` |
| CPU while idle | 0% (all asleep) | 0% (asleep in `poll`) |
| Memory per client | a whole thread with its own stack | a `TcpStream` + a couple of buffers |
| Code style | easy, top to bottom | harder: I track each client's state myself |
| Sharing data between clients | needs `Arc<Mutex<...>>` (or channels) | plain `Vec`: one thread, no locks |
| Client stops reading | only its thread blocks (unless it holds a shared lock) | everyone freezes, unless non-blocking + `POLLOUT` + outgoing buffers |
| Slow computation per message | other threads keep going, on other cores | everyone waits; it isn't calling `poll()` |
| A panic handling one client | only that thread dies | the whole server stops |
| 10,000 clients | 10,000 threads: heavy | fine in principle; switch `poll` to `kqueue`/`epoll` |

## Who owns (and closes) each socket

The rule: **whatever owns the `TcpStream` closes it when it lets go.**
- `server.rs`: `thread::spawn(move || ...)` moves `connection` into the thread.
  It's dropped (closed) when the closure finishes.
- `pollserver.rs`: `clients.push(stream)` moves it into the `Vec`.
  `clients.retain(...)` removes closed clients, and **that** drop closes them.
  The `Vec` itself never goes out of scope.
- `pfds` and `closed` only hold fd **numbers**. Dropping them closes nothing.

## Threads vs event loop vs async

| | Threads | Event loop | Async (tokio) |
|---|---|---|---|
| What I write | simple code per client | one loop + per-client state I track | simple code per client, with `.await` |
| What runs | one OS thread per client | one thread asleep in `poll`/`kqueue` | a few threads running an event loop + cheap tasks |
| Who switches clients | the OS, at any time | me, in my loop | the runtime, at each `.await` |
| Cost per client | a whole thread | a small struct | a small struct (the task) |

- **Async is not an alternative to an event loop; it's an event loop with nicer
  code.** The compiler turns each `async` block into a struct that stores its
  local variables and which `.await` it stopped at: the bookkeeping I wrote by
  hand as `pending`.
- Each `.await` is where my poll loop would have gone back to `poll()`.
- An async task only gives way at an `.await`, so blocking calls or heavy
  computation without an `.await` stall the event loop, just like my poll loop.

**The big idea: every server must remember where it got to with each client.**
- Threads: each thread's stack remembers it for free.
- Event loop: I store it by hand, per client (`pending`, outgoing buffers).
- Async: the compiler stores it for me.

## Why the event loop needs per-client buffers

A thread can block in `read_exact` / `write_all` mid-message; its progress is on
its stack. The event loop can't wait mid-message, so it must go back to `poll()`
and store the half-finished work somewhere:
- **Incoming:** reads from different clients interleave, so each client needs
  its own `pending` buffer for its half-received message.
- **Outgoing:** a slow client can't accept everything, so leftovers go in that
  client's own outgoing buffer.

## What my `pollserver.rs` actually does

- **Sending:** `write_all` on **blocking** sockets. It "handles" partial sends by
  waiting until everything is sent, so one client that stops reading freezes
  the whole chat.
- **Receiving:** it forwards each chunk as it arrives, without looking for
  message boundaries. That works because it's only a **relay**. If the server
  had to understand whole messages, it would need a `pending` buffer + framing
  (Part 9).
- So clients don't need to send everything up front; the server just never
  looks for boundaries.

## The proper fix for slow clients (three pieces, all needed)

1. **Non-blocking sockets:** `write` can never make the thread wait.
2. **`write`, keeping count:** I know exactly which bytes were accepted.
3. **An outgoing buffer per client + `POLLOUT`:** leftovers wait in that
   client's buffer, and `poll()` says when there's room again. Only ask for
   `POLLOUT` while the buffer is non-empty, or `poll()` spins (level-triggered).

| | some room | no room at all |
|---|---|---|
| blocking + `write_all` | writes what fits, waits for the rest | waits |
| blocking + `write` | writes what fits, returns the count | **still waits** |
| non-blocking + `write` | writes what fits, returns the count | returns `WouldBlock` at once |

`write` tells me how much was sent; non-blocking is what stops it waiting.

Note the direction: a client *sending to* the server never blocks it (a read on
a ready socket returns what's there). The problem is the server *sending to* a
client that isn't reading.

## When to choose which

- **Threads:** modest number of clients, or real CPU work per request; simple code.
- **Event loop:** many mostly-idle connections (chat, notifications); cheap sharing.
- **Async (tokio):** the usual choice for a real Rust network server.

Real world: Redis and nginx use event loops; PostgreSQL uses a process per
connection; most new Rust servers use tokio.

## Takeaways: the things I got wrong (read these first when reviewing)

1. **Blocked threads are asleep, not running.** With 3 idle clients, a
   thread-per-client server has 4 threads, and all of them are asleep (main in
   `accept()`, each client thread in its own `read()`), using 0% CPU. The kernel
   wakes only the thread whose socket gets data. The poll server has 1 thread,
   asleep in `poll()`, and it handles **all** clients, not one.

2. **Threads already share memory; what they need is safe access.** To share the
   client list between threads: `Arc<Mutex<Vec<TcpStream>>>` (`Arc` so every
   thread can hold it, `Mutex` so one thread changes it at a time), or channels.
   Not a file. The compiler refuses to share a plain `Vec` mutably across threads.
   The poll server needs no lock because only one thread touches the `Vec`.

3. **The close happens where the owner lets go, and there is a line for it.**
   - Poll server: `clients.retain(...)` removes the stream from the `Vec`, and
     that drop closes it. The `Vec` itself never goes out of scope.
   - Thread server: the stream was `move`d into the closure, so it closes when
     the closure finishes.

4. **Where progress is stored is the whole difference.** A thread can block
   mid-message because its stack remembers how far it got. The event loop must
   go back to `poll()` mid-message, so it stores that progress by hand
   (`pending` for incoming, an outgoing buffer for outgoing).

5. **`write` alone does not let the event loop move on.** On a blocking socket,
   `write` still waits when there's no room at all. Non-blocking mode is what
   makes it return at once (partial count or `WouldBlock`). `write` tells me how
   much was sent; non-blocking stops it waiting. I need both, plus a buffer.

6. **The risky direction is the server sending to a slow client**, not a client
   sending to the server. A read on a ready socket never blocks.

7. **Async = an event loop with compiler-written bookkeeping**, not a third,
   separate mechanism. `.await` = "not ready? park me, run someone else".
