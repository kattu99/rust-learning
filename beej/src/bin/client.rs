use std::io::{self, Read};
use std::env;
use std::process::exit;
use std::net::{SocketAddr, ToSocketAddrs};
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use std::os::fd::AsRawFd;



const PORT: u16 = 3490;
const MAX_DATA_SIZE: usize = 100;

struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("  [drop] {}", self.0);
    }
}


fn main() -> io::Result<()> {
    let _a = Noisy("first in main");
    let _b = Noisy("second in main");
    for i in 0..2 {
        let _n = Noisy("loop iteration");
        println!("loop {i} body done");
    }
    let early = Noisy("dropped early");
    drop(early);
    println!("after the early drop");

    let args: Vec<String> = env::args().collect();
    if args.len() != 2 {
        eprintln!("Usage: {} <hostname>", args[0]);
        exit(1);
    }
    let hostname = &args[1];
    
    let addrs: Vec<SocketAddr> = (hostname.as_str(), PORT).to_socket_addrs()?.collect();

    println!("cleint will connect to {} server at port {} with {} addresses", hostname, PORT, addrs.len());

    let mut connected: Option<Socket> = None;
    for addr in &addrs {
        let socket = match Socket::new(Domain::for_address(*addr), Type::STREAM, Some(Protocol::TCP)) {
            Ok(socket) => socket,
            Err(e) => {
                eprintln!("Error creating socket: {}", e);
                continue;
            }
        };

        println!("connecting to {} (fd {})", addr, socket.as_raw_fd());

        if let Err(e) = socket.connect(&SockAddr::from(*addr)) {
            eprintln!("client: connect to {addr}: {e}");
            continue;
        }

        connected = Some(socket);
        break; 
    }

    let Some(mut socket) = connected else {
        eprintln!("client: failed to connect to any address");
        exit(2);
    };

    println!("client: connected from {:?} to {:?}",
        socket.local_addr()?.as_socket(),
        socket.peer_addr()?.as_socket());

    let mut buffer = [0; MAX_DATA_SIZE];
    let n = socket.read(&mut buffer)?;
    if n == 0 {
        eprintln!("client: connection closed by server");
        exit(3);
    }
    println!("client: received {} bytes", n);
    println!("client: data: {:?}", &buffer[..n]);

    Ok(())
}
