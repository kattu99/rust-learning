// pollserver: one thread that serves many TCP clients at once, using poll()
// instead of a thread per client (compare server.rs). So far it accepts
// clients and prints whatever they send; Part 5 will pass messages on to
// everyone else, turning it into a chat server.

use std::net::{IpAddr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
// AsRawFd gives us `.as_raw_fd()`: the plain integer file descriptor behind a
// socket, which is what poll() needs.
use std::os::fd::AsRawFd;
// Read gives TcpStream its `.read()` method. Trait methods can only be called
// when the trait is imported.
use std::io::{self, Read, Write};

use socket2::{Domain, Protocol, Socket, Type};

const PORT: u16 = 9034;
const BACKLOG: i32 = 10;

fn main() -> io::Result<()> {
    // ---- Setup: open the "front door" (same steps as server.rs) ----

    // "::" means every address on this machine, on port 9034.
    let addr = SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), PORT);
    // socket(): a TCP socket, IPv6 because addr is IPv6.
    let socket = Socket::new(Domain::for_address(addr), Type::STREAM, Some(Protocol::TCP))?;
    // Allow a quick restart even while old connections sit in TIME_WAIT.
    socket.set_reuse_address(true)?;
    // Accept IPv4 clients too; they show up as ::ffff:127.0.0.1.
    socket.set_only_v6(false)?;
    // bind(): claim port 9034.
    socket.bind(&addr.into())?;
    // listen(): from now on the kernel completes handshakes for us and queues
    // finished connections in the backlog until we accept() them.
    socket.listen(BACKLOG)?;
    // Hand the same kernel socket to std's TcpListener, whose accept() gives
    // back a TcpStream (with read/write built in) and a plain SocketAddr.
    let listener: TcpListener = socket.into();
    println!("Server listening on {}", addr);

    // The "guest book": every connected client. The Vec OWNS each TcpStream,
    // and that's what keeps the connections open. Declared outside the loop
    // so it survives from one round to the next.
    let mut clients: Vec<TcpStream> = Vec::new();

    // ---- The main loop: one trip round = one wake-up from poll() ----
    loop {
        // Start a fresh "watch list" for this round. Entry 0 is always the
        // listening socket. POLLIN on the listener means "wake me when a new
        // client is waiting to be accepted". revents starts at 0; the kernel
        // fills it in when poll() returns.
        let mut pfds = vec![libc::pollfd {
            fd: listener.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        }];

        // Add one entry per connected client, in the same order as `clients`,
        // so pfds[i + 1] always describes clients[i]. POLLIN on a client means
        // "wake me when this client sends data or hangs up". This only copies
        // each socket's fd number into the list; the sockets stay owned by
        // `clients`.
        for client in &clients {
            pfds.push(libc::pollfd {
                fd: client.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }

        // Sleep here, at 0% CPU, until at least one entry is ready. -1 means
        // no timeout: wait as long as it takes. The pointer and the length
        // both come from `pfds`, so they always match; that's the promise the
        // `unsafe` block makes. Returns how many entries have revents set.
        let num_events = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, -1) };
        // poll() itself failed (C reports errors as -1 plus errno).
        if num_events < 0 {
            return Err(io::Error::last_os_error());
        }

        // ---- Is someone new at the front door? ----
        // POLLIN on the listener: a finished connection is waiting in the
        // backlog, so accept() will return at once instead of blocking.
        if pfds[0].revents & libc::POLLIN != 0 {
            match listener.accept() {
                // We get the client's own new socket (`stream`) and its
                // address (`peer`).
                Ok((stream, peer)) => {
                    println!(
                        "pollserver: new connection from {} {} {}",
                        peer.ip(),
                        stream.as_raw_fd(),
                        clients.len() + 1
                    );
                    // Move the stream into the guest book so it isn't dropped
                    // (dropping it would close the connection). It isn't in
                    // this round's pfds, so it's watched from next round on.
                    clients.push(stream);
                }
                // One failed accept shouldn't stop the server: log it and
                // carry on.
                Err(e) => {
                    eprintln!("pollserver: accept failed: {}", e);
                }
            }
        }

        // ---- Has any existing client said something (or left)? ----

        // fds of clients that closed or broke this round. They're removed
        // after the loop, so the two lists stay lined up while we walk them.
        let mut closed: Vec<i32> = Vec::new();
        // Where each read puts its bytes. Reused for every client.
        let mut buf = [0u8; 256];

        let mut messages: Vec<(i32, Vec<u8>)> = Vec::new();

        // pfds[1..] skips entry 0 (the listener). zip pairs each remaining
        // pollfd with its client: (pfds[1], clients[0]), (pfds[2], clients[1]),
        // ... A client accepted just above is last in `clients` and has no
        // pfds entry yet, so zip simply stops before it. iter_mut() because
        // read() needs to borrow each stream mutably.
        for (pfd, client) in pfds[1..].iter().zip(clients.iter_mut()) {
            // Nothing happened on this client: skip it. We check POLLHUP as
            // well as POLLIN because the kernel may report a hang-up on its
            // own, and an unhandled ready fd would make poll() spin.
            if pfd.revents & (libc::POLLIN | libc::POLLHUP) == 0 {
                continue;
            }
            // The socket is ready, so this read won't block. Its result tells
            // us what happened.
            match client.read(&mut buf) {
                // 0 bytes: the client's FIN arrived. It has closed. (This arm
                // must come before Ok(n), which would also match 0.)
                Ok(0) => {
                    println!("pollserver: client disconnected");
                    closed.push(pfd.fd);
                }
                // n bytes of data. Only the first n bytes of buf are this
                // message, hence &buf[..n]. Anything that didn't fit stays in
                // the kernel and makes the socket ready again next round.
                Ok(n) => {
                    println!(
                        "pollserver: socket {} sent {} bytes: {:?}",
                        pfd.fd,
                        n,
                        String::from_utf8_lossy(&buf[..n])
                    );
                    messages.push((pfd.fd, buf[..n].to_vec()));
                }
                // The connection broke (for example a reset). Treat it like a
                // close, or it would report the same error every round.
                Err(e) => {
                    eprintln!("pollserver: read failed: {}", e);
                    closed.push(pfd.fd);
                }
            } 
        }

        for (sender, data) in &messages {
            for client in clients.iter_mut() {
                let fd = client.as_raw_fd();
                if fd == *sender || closed.contains(&fd) {
                    continue;
                }
                if let Err(e) = client.write_all(data) {
                    eprintln!("pollserver: write failed: {}", e);
                    closed.push(fd);
                }
            }
        }
        
        // Keep only the clients whose fd isn't in `closed`. The ones removed
        // are dropped, and dropping a TcpStream closes its socket. Next
        // round's pfds is rebuilt from this updated list, so they're no
        // longer watched.
        clients.retain(|c| !closed.contains(&c.as_raw_fd()));

    }
}


/*
1. Why does the loop use pfds[1..] and not all of pfds?

The pfds[1] is the listener socket so it doesn't need to be checked for client data

2. A client closing and a client sending data both show up as "ready to read". How does the server tell them apart?
It's based on the POLLHUP or the POLLIN bit being set here


3. Why collect closed fds in a list and remove them after the loop, instead of removing each one as soon as its read returns 0?
It would break the iterator if we removed items from a vector while iterating over it.

4. Experiment 2: what happened, and why? Which idea from Part 2 is this?
The socket is in the list, the closed socket is ready so it never sleeps again?

5. Experiment 3: nothing was lost, even though the buffer was too small. Why not, and how is that different from the UDP listener's 150-byte datagram?
The TCP stream is a continuous flow of bytes, so it will keep sending data until the buffer is full and then it will wait for the next read. basically, the kernel has it in 
its kernel buffer and there's something available to be read, so it will keep reading until the buffer is empty. UDP on the other hand just discards the bytes

6. Which line actually closes a disconnected client's socket? There's no close() anywhere.
The drop when you have closed go out of scope it calls drop on the Vec and everything under the hood


*/
