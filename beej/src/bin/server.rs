use std::io::{self, Write};
use std::thread;

use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use socket2::{Domain, Socket, Type, Protocol};

const PORT: u16 = 3490;
const BACKLOG: i32 = 10;

fn main() -> io::Result<()> {
    let addr = SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), PORT);

    println!("Listening on {}", addr);

    let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;

    socket.set_reuse_address(true)?;
    socket.set_only_v6(false)?;
    socket.bind(&addr.into())?;
    socket.listen(BACKLOG)?;
    println!("Socket bound and listening");

    loop {
        let (mut connection, peer) = match socket.accept() {
            Ok((conn, addr)) => (conn, addr),
            Err(e) => {
                eprintln!("Failed to accept connection: {}", e);
                continue;
            }
        };

        match peer.as_socket() {
            Some(addr) => println!("Connection from ip={} port={}", addr.ip(), addr.port()),
            None => println!("Connection from unknown address"),
        }
        
        thread::spawn(move || {
            if let Err(e) = connection.write_all(b"Hello, world!") {
                eprintln!("Failed to write to connection: {}", e);
            }
        });
    }
}

