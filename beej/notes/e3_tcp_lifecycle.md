# E3: The life of a TCP connection

One connection from start to finish, with the Chapter 8 FAQ topics folded in.

## The three kernel queues

| Queue | Belongs to | Holds | Where I saw it |
|---|---|---|---|
| **Backlog** | a listening socket | finished handshakes waiting for `accept()` | `nc` "succeeded" against a server that never called `accept()` |
| **Send queue** | each connection | bytes accepted by `write`, not yet ACKed | `partial.rs` (`Send-Q`); `pollserver.rs` freezing on a slow client |
| **Receive queue** | each connection | bytes that arrived but haven't been read | `partial.rs` (`Recv-Q`); UDP listener losing `"second"` on exit |

## The timeline

### 0. Before anything is sent
- **Name lookup:** `to_socket_addrs()` (`getaddrinfo`) turns `localhost` into
  `::1` and `127.0.0.1`.
- **Route:** the routing table picks the interface. `::1` / `127.0.0.1` use
  `lo0` (loopback), so packets never leave the machine. That's how one computer
  is enough to test everything.

### 1. Server setup
`socket()` -> `set_reuse_address(true)` -> `bind(3490)` -> `listen()`.
State `LISTEN`, empty backlog.

### 2. The handshake (done entirely by the two kernels)
```
client   SYN       ->         "let's connect"
         <-  SYN+ACK
         ACK       ->         ESTABLISHED, put in the backlog
```
- The client's `connect()` returns here; the server program hasn't done anything.
- **Nothing listening:** the server kernel answers the SYN with **RST** ->
  `Connection refused`.
- **No answer at all** (machine off, firewall drops packets): no RST comes back,
  so the client kernel keeps resending SYN and `connect()` waits ~75 s on macOS.
  Fix: `connect_timeout`.

### 3. `accept()`
- Takes the finished connection **out of the backlog** and returns a **new
  socket** for it. It collects a connection; it doesn't create or approve it.
- The connection is identified by 4 values: (server IP, 3490, client IP, client
  port). The client port is **ephemeral**, picked by the client kernel
  (50655, 50656, ... increasing by one on macOS).

### 4. Sending data
1. `write` copies bytes into the **send queue** and returns how many it took
   (maybe fewer than offered: a partial send).
2. The kernel sends segments of at most **MSS** bytes.
3. The receiving kernel puts them in the **receive queue** and ACKs. Every ACK
   carries the **window**: how much room is left.
4. Bytes leave the send queue **only when ACKed** (an ACK means the receiver's
   kernel has them, not that its program has read them). Unacked bytes are
   resent.
5. Receive queue full -> window 0 -> sender stops -> send queue fills ->
   `write` waits (blocking) or returns `WouldBlock` (**flow control**).
6. `read` returns whatever is in the receive queue, up to the buffer size, with
   no regard for message boundaries -> **framing** needed.
7. `poll()`: `POLLIN` when the receive queue has data (or the peer closed),
   `POLLOUT` when the send queue has room.

### 5. Polite close (FIN)
```
A (closes first)                          B
FIN       ->      A: FIN_WAIT_1 ; B kernel ACKs ; B: CLOSE_WAIT (until B's program closes)
          <-  ACK  A: FIN_WAIT_2
          <-  FIN  B's program called close()      B: LAST_ACK
ACK       ->                                       B: gone
A: TIME_WAIT for 30 s (2 x MSL, MSL = 15 s on macOS), then gone
```
- B's program learns about A's FIN when `read` returns **0**.
- `shutdown(SHUT_WR)` sends only the FIN: a **half-close**, B can still reply.
- A FIN never forces the other side to close; its program decides when.

### 6. Abrupt close (RST)
Ends the connection on both sides immediately, no `TIME_WAIT`. Always sent by a
**kernel**, when a packet arrives that nobody can receive.

| Situation | Who sends RST | What the other side's program sees |
|---|---|---|
| SYN to a port with no listener | server kernel | client: `Connection refused` |
| data for a program that has exited | that machine's kernel | sender: next `write` -> `Broken pipe`; a `read` -> `Connection reset` |

### 7. `TIME_WAIT`
- On whoever **closed first** (the side that sent the last ACK).
- Two jobs: **resend the final ACK** if it was lost; **let stray packets
  expire** so they can't leak into a new connection with the same 4 values.
- It's only a record: the connection is closed, no data, no program.
- On a server the records sit on **its port**, so a quick restart's `bind()`
  fails with `Address already in use`. `SO_REUSEADDR` lets it bind anyway; safe
  because records match only their own 4 values.

## Chapter 8 topics

- **List open sockets:** `netstat -an` (states, `Recv-Q`, `Send-Q`);
  `lsof -nP -iTCP -sTCP:LISTEN` (which program owns each listener).
- **Routing table:** `netstat -rn`; `default` is the router, `lo0` is loopback.
- **Why reads return 1460 (or 536) bytes:** MSS = MTU - 40 bytes of IP+TCP
  headers. Wi-Fi/Ethernet MTU 1500 -> MSS **1460**; 536 is the cautious default.
  4000 bytes over Wi-Fi = 1460 + 1460 + 1080 = **3 segments**. Loopback MTU is
  16384, so local reads often get everything at once; test framing with a small
  buffer.
- **ICMP / ping:** see below.
- **Connect timeout:** `socket.connect_timeout(&SockAddr::from(*addr), Duration::from_secs(3))`
  (socket2; std's `TcpStream::connect_timeout` too). Beej's manual way:
  non-blocking `connect` + `poll()` for `POLLOUT` with a timeout.
- **Read/write timeouts:** `set_read_timeout` / `set_write_timeout` (see E2).

## ICMP

- A **control protocol carried inside IP**, next to TCP and UDP, sent
  automatically by **kernels and routers**.
- Carries **notes about delivery**, not application data: echo request/reply
  (`ping`), destination unreachable (port / host / network), time exceeded (TTL
  hit 0; how `traceroute` works), packet too big (MTU discovery).
- **Not TCP or UDP** because it has no ports and no connections: it's addressed
  to a machine's network stack, not a program.
- Port unreachable is the notice from the UDP Part 6 experiments; a connected UDP
  socket turns it into `Connection refused`. (TCP says "nothing listening" with
  its own RST instead.)
- `SOCK_RAW` is only how a program would build ICMP packets itself (needs root);
  it isn't what ICMP is.
- A failed ping doesn't prove a host is down: firewalls often drop ICMP.

## Takeaways: the things I got wrong (read these first when reviewing)

My pattern: I name the right **stage**, but leave out the specific **queue,
number, state, or error**. A complete answer names the mechanism.

1. **`nc` "succeeded" because of the backlog.** The kernel finished the handshake
   and parked the connection in the listening socket's backlog until `accept()`.

2. **MSS on Wi-Fi is 1460, not 532/536.** 4000 bytes = 3 segments. 536 is only
   the fallback. And an ACK means the receiver's **kernel** has the bytes, not
   that its program read them.

3. **A server that never closes a hung-up client leaves it in `CLOSE_WAIT`
   forever.** Each one leaks a file descriptor; the process hits its fd limit
   (`ulimit -n`), and `accept()` starts failing with `Too many open files`, so no
   new client can connect. The client sits in `FIN_WAIT_2`. In Rust, dropping the
   stream (e.g. `retain`) is what calls `close()`.

4. **`TIME_WAIT` isn't "still handling connections".** The connection is already
   closed; it's just a 30 s record. A restart fails because the **server** closed
   first, so the records are on **port 3490** and `bind(3490)` sees the port in
   use. `SO_REUSEADDR` allows the bind.

5. **RST: name the two situations and the error each side sees.**
   - SYN to a closed port -> server kernel RST -> client: `Connection refused`.
   - data for a program that's gone -> that kernel RST -> sender: `Broken pipe`
     on the next `write`, `Connection reset` on a `read`.
   - Always sent by a kernel; removes the connection on both sides; no `TIME_WAIT`.

6. **ICMP is not "kernel `SOCK_RAW` messages".** It's IP's control/error
   protocol, sent by kernels and routers, with no ports and no connections.
   `SOCK_RAW` is just the root-only way for a program to send it itself.

7. **Each queue caused a concrete problem, so name it:**
   - backlog: connections "succeed" before `accept()`;
   - receive queue: UDP `"second"` thrown away when the listener exited; TCP
     receiver not reading -> window 0;
   - send queue: full -> `write_all` blocks and freezes the poll server; `write`
     returns a partial count then `WouldBlock`.
