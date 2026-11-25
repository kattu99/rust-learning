# E2: TCP vs UDP, side by side

My four Chapter 6 programs:

| | TCP (stream) | UDP (datagram) |
|---|---|---|
| Waits for others | `server.rs` | `listener.rs` |
| Reaches out | `client.rs` | `talker.rs` |

## Setting up

| Step | TCP | UDP |
|---|---|---|
| Socket type | `Type::STREAM` | `Type::DGRAM` |
| `bind()` on the waiting side | yes | yes |
| `listen()` | yes: creates the backlog of finished handshakes | no: no handshakes to queue |
| `accept()` | yes: a new socket per client | no: one socket for everyone |
| `connect()` | does the handshake | optional: only records the destination |
| `SO_REUSEADDR` needed | yes, because of `TIME_WAIT` | no `TIME_WAIT`, so no |
| `netstat` | states (`LISTEN`, `ESTABLISHED`, `TIME_WAIT`) | no state column |

## Sending and receiving

| | TCP | UDP |
|---|---|---|
| Calls | `write` / `read` | `send_to` / `recv_from` (address on every datagram) |
| Message boundaries | none: byte stream, needs framing | kept: one `recv_from` = one datagram |
| Message bigger than my buffer | rest waits in the receive queue | rest thrown away |
| Partial sends | possible | no: whole datagram or failure |
| Order | guaranteed | not guaranteed |
| Lost data | resent automatically (ACKs) | lost, silently |
| Flow control | yes: slow receiver makes the sender wait | no: datagrams dropped when the queue is full |
| `read` returns 0 | the other side closed (FIN) | someone sent an empty datagram |
| Broadcast | impossible | possible |

## When things go wrong

| Problem | TCP | UDP |
|---|---|---|
| Nothing listening | `Connection refused` | silent ("sent N bytes") |
| Other side vanishes | later `write`: `Broken pipe`; `read`: `Connection reset` | silent |
| Data lost on the way | resent, I never notice | silent, gone |
| Receiver not reading | my `write` waits / `WouldBlock` | silent drops |
| Wrong address family on my side | `Invalid argument` (my kernel) | `Invalid argument` (my kernel) |

Problems with **my own request** are always reported by **my kernel**.
Problems at the **other end** are reported by TCP (it always hears back) and
silent with UDP (it never hears back).

## Chapter 8 topics

- **Has the other side closed?** TCP: `read` returns `Ok(0)` (FIN) or an error
  (RST). UDP: no way to know; apps use heartbeats + a timeout.
- **Timeout on reads:** `socket.set_read_timeout(Some(Duration::from_secs(5)))?`
  on `TcpStream` or `UdpSocket`. A read that waits too long returns an error:
  `WouldBlock` on macOS, `TimedOut` on Windows.

## When to use which

- **TCP:** every byte matters, in order (web, SSH, files, databases, chat).
- **UDP:** late data is useless (games, voice/video), small request-reply (DNS),
  discovery by broadcast/multicast (DHCP, Bonjour).
- **QUIC / HTTP/3:** reliability built on top of UDP.

## Takeaways: the things I got wrong (read these first when reviewing)

Every TCP-vs-UDP difference comes from a **specific TCP mechanism**. When asked
"why", name the mechanism:

| Difference | TCP mechanism behind it |
|---|---|
| `Connection refused` | the **handshake** (SYN answered by RST) |
| no loss, in order | **ACKs and resending** |
| slow receiver makes the sender wait | **flow control** (window in each ACK) |
| needs `SO_REUSEADDR` | **`TIME_WAIT`** after the close |
| a lost packet delays later data | **in-order delivery** (head-of-line blocking) |
| needs framing | **byte stream**, no message boundaries |

1. **UDP needs no framing because it keeps message boundaries**, not because of
   anything about loss. One `recv_from` = exactly one whole datagram. TCP is a
   byte stream: a read can return half a message or several joined together.

2. **TCP's leftover bytes have already arrived.** When my buffer is too small,
   the rest sits in the receiver's kernel receive queue and the next `read`
   returns it. Nothing extra is sent.

3. **`Connection refused` comes from the handshake.** TCP's `connect` sends a SYN
   and waits for an answer; with no listener, the receiving kernel answers RST.
   UDP's `send_to` only hands the datagram to my kernel and never waits for a
   reply, so there is nothing to report the failure.

4. **UDP notices a vanished peer only with heartbeats + a timeout**, because it
   has no connection and no close signal.

5. **TCP protects a slow receiver; UDP doesn't** (I had this backwards). TCP's
   flow control stops the sender when the receiver is full, so nothing is lost.
   UDP keeps sending and the receiver's kernel silently drops what doesn't fit.

6. **`SO_REUSEADDR` exists because of `TIME_WAIT`.** After a close, the side that
   closed first keeps a ~30 s `TIME_WAIT` record on its port; on a server that
   blocks a quick restart's `bind()`. UDP has no connections, so no `TIME_WAIT`,
   and the port is free as soon as the program exits.

7. **Games use UDP because of head-of-line blocking in TCP.** If one TCP packet
   is lost, everything after it waits until it's resent, so position updates
   arrive late in a burst, already stale. With UDP the lost update is skipped
   and the next one replaces it.
