use std::env;
use std::io::{self, ErrorKind};
use std::net::UdpSocket;
use std::time::Instant;

fn main() -> io::Result<()> {
    let non_blocking = env::args().nth(1).as_deref() == Some("nonblock");

    let socket = UdpSocket::bin("[::1]:4960");
    socket.set_nonblocking(non_blocking)?;
    println!("Socket set to {} mode", if non_blocking { "non-blocking" } else { "blocking" });

    let mut buf = [0u8; 1024];
    let mut attempts: 

    let start = Instant::now();

    loop {
        attempts += 1;
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                println!("Received {} bytes from {}", n, from);
                break;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }

    Ok(())
}
